use std::{
    fs,
    io::{self, BufRead, BufReader, BufWriter, Seek, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{Arc, Mutex},
};

use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

use crate::{
    dictionary::{self, AppResult},
    kokoro::{BatchSpeech, Cache},
};

const GIB: u64 = 1024 * 1024 * 1024;
const TARGET: u64 = 3 * GIB;
const LIMIT: u64 = 4 * GIB;
pub const WORKER_FLAG: &str = "--kokoro-batch";
const SCOPE_ERROR: &str =
    "Không thể áp giới hạn RAM cho tác vụ Kokoro. Cần phiên Ubuntu có systemd và cgroup v2.";
const WORKER_ERROR: &str =
    "Tạo âm thanh đã dừng. Các MP3 đã lưu vẫn có thể phát. Bạn có thể chạy lại để tiếp tục.";

#[derive(Clone, Copy, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Stage {
    #[default]
    Idle,
    Scanning,
    Preparing,
    Running,
    Finished,
    Error,
}

impl Stage {
    fn active(self) -> bool {
        matches!(self, Self::Scanning | Self::Preparing | Self::Running)
    }
}

#[derive(Clone, Default, Deserialize, Serialize)]
pub struct Progress {
    stage: Stage,
    total: u64,
    generated: u64,
    skipped: u64,
    failed: u64,
    peak_bytes: Option<u64>,
    error: Option<String>,
}

#[derive(Serialize)]
pub struct Status {
    supported: bool,
    available_bytes: Option<u64>,
    progress: Progress,
}

#[derive(Clone, Default)]
pub struct Job(Arc<Mutex<Progress>>);

impl Job {
    pub fn status(&self) -> Status {
        Status {
            supported: crate::kokoro::SUPPORTED,
            available_bytes: fs::read_to_string("/proc/meminfo").ok().and_then(|info| {
                info.lines().find_map(|line| {
                    line.strip_prefix("MemAvailable:")?
                        .split_whitespace()
                        .next()?
                        .parse::<u64>()
                        .ok()
                        .map(|kib| kib * 1024)
                })
            }),
            progress: self.0.lock().unwrap().clone(),
        }
    }

    pub fn start(&self, data: PathBuf) {
        {
            let mut progress = self.0.lock().unwrap();
            if progress.stage.active() {
                return;
            }
            *progress = Progress {
                stage: Stage::Scanning,
                ..Progress::default()
            };
        }
        let job = self.clone();
        tauri::async_runtime::spawn_blocking(move || {
            if let Err(error) = job.run(&data) {
                eprintln!("Kokoro batch failed: {error}");
                let mut progress = job.0.lock().unwrap();
                progress.stage = Stage::Error;
                progress.error = Some(error.to_string());
            }
        });
    }

    fn run(&self, data: &Path) -> AppResult<()> {
        let mut child = Command::new("/usr/bin/systemd-run")
            .args(["--user", "--scope", "--quiet", "--expand-environment=no"])
            .arg(format!("--property=MemoryHigh={TARGET}"))
            .arg(format!("--property=MemoryMax={LIMIT}"))
            .arg("--property=MemorySwapMax=0")
            .arg(std::env::current_exe()?)
            .arg(WORKER_FLAG)
            .arg(data)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|_| SCOPE_ERROR)?;
        let stdout = child.stdout.take().expect("piped worker output");
        let mut received = false;
        let mut terminal = None;
        for line in BufReader::new(stdout).lines() {
            let Ok(line) = line else { break };
            if let Ok(progress) = serde_json::from_str::<Progress>(&line) {
                received = true;
                if progress.stage.active() {
                    *self.0.lock().unwrap() = progress;
                } else {
                    terminal = Some(progress);
                }
            }
        }
        let status = child.wait()?;
        if let Some(progress) = terminal.filter(|progress| {
            matches!(progress.stage, Stage::Error)
                || (status.success() && matches!(progress.stage, Stage::Finished))
        }) {
            *self.0.lock().unwrap() = progress;
            return Ok(());
        }
        Err(if received { WORKER_ERROR } else { SCOPE_ERROR }.into())
    }
}

fn memory_scope() -> AppResult<PathBuf> {
    let group = fs::read_to_string("/proc/self/cgroup")?
        .lines()
        .find_map(|line| line.strip_prefix("0::/").map(str::to_owned))
        .ok_or(SCOPE_ERROR)?;
    let directory = Path::new("/sys/fs/cgroup").join(group);
    let read = |name| {
        fs::read_to_string(directory.join(name))
            .ok()
            .and_then(|value| value.trim().parse::<u64>().ok())
    };
    if !read("memory.max").is_some_and(|limit| limit <= LIMIT)
        || !read("memory.high").is_some_and(|high| high <= TARGET)
        || read("memory.swap.max") != Some(0)
    {
        return Err(SCOPE_ERROR.into());
    }
    Ok(directory)
}

#[derive(Deserialize, Serialize)]
struct Item {
    id: String,
    text: String,
    example: bool,
}

fn still_missing(db: &Connection, item: &Item) -> AppResult<bool> {
    let sql = if item.example {
        "SELECT EXISTS(SELECT 1 FROM examples WHERE id = ?1 AND sentence = ?2
         AND NOT EXISTS (SELECT 1 FROM pronunciation_audio WHERE text = ?2))"
    } else {
        "SELECT EXISTS(SELECT 1 FROM words WHERE id = ?1 AND word = ?2
         AND NOT EXISTS (SELECT 1 FROM pronunciation_audio WHERE text = ?2)
         AND NOT EXISTS(SELECT 1 FROM audio_assets WHERE name = words.audio_file))"
    };
    Ok(db.query_row(sql, params![item.id, item.text], |row| row.get(0))?)
}

fn publish_progress(output: &mut impl Write, progress: &Progress) -> AppResult<()> {
    serde_json::to_writer(&mut *output, progress)?;
    output.write_all(b"\n")?;
    output.flush()?;
    Ok(())
}

pub fn worker(data: &Path) -> AppResult<()> {
    let mut output = io::stdout().lock();
    let mut progress = Progress {
        stage: Stage::Scanning,
        ..Progress::default()
    };
    publish_progress(&mut output, &progress)?;
    if let Err(error) = process_items(data, &mut progress, &mut output) {
        eprintln!("Kokoro batch worker failed: {error}");
        progress.stage = Stage::Error;
        progress.error = Some(match error.to_string().as_str() {
            SCOPE_ERROR => SCOPE_ERROR.to_owned(),
            crate::kokoro::NOT_INSTALLED => crate::kokoro::NOT_INSTALLED.to_owned(),
            _ => WORKER_ERROR.to_owned(),
        });
        publish_progress(&mut output, &progress)?;
        return Err(error);
    }
    Ok(())
}

fn process_items(data: &Path, progress: &mut Progress, output: &mut impl Write) -> AppResult<()> {
    let scope = memory_scope().map_err(|_| SCOPE_ERROR)?;
    let cache = Cache::new(data);
    let _lock = cache.lock()?;
    let db = dictionary::prepare(&data.join("dictionary.sqlite3"))?;
    let mut queue = tempfile::tempfile_in(data)?;
    {
        // Snapshot only missing items to disk, releasing the SQLite read lock before synthesis.
        let mut snapshot = BufWriter::new(&mut queue);
        let mut candidates = db.prepare(
            "SELECT id, word, 0 FROM words
             WHERE NOT EXISTS (SELECT 1 FROM audio_assets WHERE name = words.audio_file)
             AND NOT EXISTS (SELECT 1 FROM pronunciation_audio WHERE text = words.word)
             UNION ALL
             SELECT id, sentence, 1 FROM examples
             WHERE NOT EXISTS (SELECT 1 FROM pronunciation_audio WHERE text = examples.sentence)",
        )?;
        let mut rows = candidates.query([])?;
        while let Some(row) = rows.next()? {
            let item = Item {
                id: row.get(0)?,
                text: row.get(1)?,
                example: row.get(2)?,
            };
            if !item.text.trim().is_empty() && !cache.contains(&item.text)? {
                serde_json::to_writer(&mut snapshot, &item)?;
                snapshot.write_all(b"\n")?;
                progress.total += 1;
            }
        }
        snapshot.flush()?;
    }

    queue.rewind()?;
    let mut speech = None;
    for line in BufReader::new(queue).lines() {
        let item: Item = serde_json::from_str(&line?)?;
        if cache.contains(&item.text)? || !still_missing(&db, &item)? {
            progress.skipped += 1;
        } else {
            if speech.is_none() {
                progress.stage = Stage::Preparing;
                publish_progress(output, progress)?;
                speech = Some(BatchSpeech::start(data)?);
            }
            progress.stage = Stage::Running;
            match speech
                .as_mut()
                .expect("started Kokoro")
                .render(&cache, &item.text)?
            {
                Some(mp3) if still_missing(&db, &item)? => {
                    cache.publish(mp3, &item.text)?;
                    progress.generated += 1;
                }
                Some(_) => progress.skipped += 1,
                None => progress.failed += 1,
            }
        }
        progress.peak_bytes = fs::read_to_string(scope.join("memory.peak"))
            .ok()
            .and_then(|value| value.trim().parse().ok());
        publish_progress(output, progress)?;
    }
    drop(speech);
    progress.stage = Stage::Finished;
    publish_progress(output, progress)
}
