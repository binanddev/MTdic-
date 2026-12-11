use std::{
    fs::{self, File},
    io::{self, BufRead, BufReader, BufWriter, Seek, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, Mutex,
    },
    thread,
};

use rusqlite::{functions::FunctionFlags, Connection};
use serde::{Deserialize, Serialize};

use crate::{
    dictionary::{self, AppResult},
    kokoro::{BatchSpeech, Cache, Device, GPU_UNAVAILABLE},
};

pub mod colab;

const GIB: u64 = 1024 * 1024 * 1024;
pub const WORKER_FLAG: &str = "--kokoro-batch";
const SCOPE_ERROR: &str =
    "Không thể áp giới hạn RAM cho tác vụ Kokoro. Cần phiên Ubuntu có systemd và cgroup v2.";
const WORKER_ERROR: &str =
    "Tạo âm thanh đã dừng. Các MP3 đã lưu vẫn có thể phát. Bạn có thể chạy lại để tiếp tục.";
const SCAN_ERROR: &str = "Không thể kiểm tra các mục cần tạo âm thanh. Hãy thử lại.";

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Stage {
    #[default]
    Idle,
    Scanning,
    Ready,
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
    words: u64,
    examples: u64,
    generated: u64,
    skipped: u64,
    failed: u64,
    peak_bytes: Option<u64>,
    error: Option<String>,
    device: Option<Device>,
    workers: usize,
}

#[derive(Serialize)]
pub struct Status {
    supported: bool,
    installed: bool,
    gpu_installed: bool,
    available_bytes: Option<u64>,
    progress: Progress,
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum Request {
    Scan,
    Start { options: Options },
}

#[derive(Clone, Copy, Deserialize, Serialize)]
pub struct Options {
    ram_gib: u64,
    device: Device,
}

impl Options {
    fn limits(self) -> AppResult<(u64, u64)> {
        if !matches!(self.ram_gib, 4 | 6 | 8 | 12) {
            return Err("Giới hạn RAM không hợp lệ.".into());
        }
        let max = self.ram_gib * GIB;
        Ok((max * 3 / 4, max))
    }

    fn cpu_workers(self, cores: usize, total: u64) -> usize {
        let ram_workers = match self.ram_gib {
            6 => 2,
            8 => 3,
            12 => 4,
            _ => 1,
        };
        let available_workers = available_memory().map_or(ram_workers, |bytes| {
            ((bytes.saturating_sub(GIB) / (3 * GIB / 2)) as usize).max(1)
        });
        ram_workers
            .min(available_workers)
            .min((cores / 2).max(1))
            .min(total as usize)
    }
}

fn available_memory() -> Option<u64> {
    fs::read_to_string("/proc/meminfo")
        .ok()?
        .lines()
        .find_map(|line| {
            Some(
                line.strip_prefix("MemAvailable:")?
                    .split_whitespace()
                    .next()?
                    .parse::<u64>()
                    .ok()?
                    * 1024,
            )
        })
}

struct Plan {
    queue: File,
    total: u64,
    words: u64,
    examples: u64,
}

#[derive(Default)]
struct State {
    progress: Progress,
    plan: Option<Plan>,
}

#[derive(Clone, Default)]
pub struct Job(Arc<Mutex<State>>);

impl Job {
    pub fn status(&self, data: &Path) -> Status {
        Status {
            supported: crate::kokoro::SUPPORTED,
            installed: crate::kokoro::resources::installed(data).is_some(),
            gpu_installed: crate::kokoro::gpu_installed(data),
            available_bytes: available_memory(),
            progress: self.0.lock().unwrap().progress.clone(),
        }
    }

    pub fn request(&self, data: PathBuf, request: Request) -> AppResult<()> {
        let mut state = self.0.lock().unwrap();
        if state.progress.stage.active() {
            return Ok(());
        }
        let job = self.clone();
        match request {
            Request::Scan => {
                *state = State {
                    progress: Progress {
                        stage: Stage::Scanning,
                        ..Progress::default()
                    },
                    plan: None,
                };
                tauri::async_runtime::spawn_blocking(move || match scan(&data) {
                    Ok(plan) => {
                        let mut state = job.0.lock().unwrap();
                        state.progress = Progress {
                            stage: Stage::Ready,
                            total: plan.total,
                            words: plan.words,
                            examples: plan.examples,
                            ..Progress::default()
                        };
                        state.plan = Some(plan);
                    }
                    Err(error) => {
                        eprintln!("Kokoro batch scan failed: {error}");
                        job.fail(SCAN_ERROR.into());
                    }
                });
            }
            Request::Start { options } => {
                options.limits()?;
                if crate::kokoro::resources::installed(&data).is_none() {
                    return Err(crate::kokoro::NOT_INSTALLED.into());
                }
                let Some(plan) = state.plan.take() else {
                    return Ok(());
                };
                if plan.total == 0 {
                    state.plan = Some(plan);
                    return Ok(());
                }
                state.progress = Progress {
                    stage: Stage::Preparing,
                    total: plan.total,
                    ..Progress::default()
                };
                tauri::async_runtime::spawn_blocking(move || {
                    if let Err(error) = job.run(&data, plan, options) {
                        eprintln!("Kokoro batch failed: {error}");
                        job.fail(error.to_string());
                    }
                });
            }
        }
        Ok(())
    }

    fn fail(&self, error: String) {
        let mut state = self.0.lock().unwrap();
        state.progress.stage = Stage::Error;
        state.progress.error = Some(error);
    }

    fn run(&self, data: &Path, plan: Plan, options: Options) -> AppResult<()> {
        let (target, limit) = options.limits()?;
        let mut child = Command::new("/usr/bin/systemd-run")
            .args(["--user", "--scope", "--quiet", "--expand-environment=no"])
            .arg(format!("--property=MemoryHigh={target}"))
            .arg(format!("--property=MemoryMax={limit}"))
            .arg("--property=MemorySwapMax=0")
            .arg(std::env::current_exe()?)
            .arg(WORKER_FLAG)
            .arg(data)
            .arg(serde_json::to_string(&options)?)
            .arg(plan.total.to_string())
            .stdin(Stdio::from(plan.queue))
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|_| SCOPE_ERROR)?;

        let stdout = child.stdout.take().expect("piped worker output");
        let mut received = false;
        let mut terminal = None;
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let Ok(progress) = serde_json::from_str::<Progress>(&line) {
                received = true;
                if progress.stage.active() {
                    self.0.lock().unwrap().progress = progress;
                } else {
                    terminal = Some(progress);
                }
            }
        }
        let status = child.wait()?;
        if let Some(progress) = terminal.filter(|progress| {
            progress.stage == Stage::Error
                || (status.success() && progress.stage == Stage::Finished)
        }) {
            self.0.lock().unwrap().progress = progress;
            return Ok(());
        }
        Err(if received { WORKER_ERROR } else { SCOPE_ERROR }.into())
    }
}

fn scan(data: &Path) -> AppResult<Plan> {
    let db = dictionary::prepare(&data.join("dictionary.sqlite3"))?;
    db.execute_batch("PRAGMA temp_store = FILE;")?;
    let cache = Cache::new(data);
    let mut queue = tempfile::tempfile_in(data)?;
    let (mut total, mut words, mut examples) = (0, 0, 0);
    {
        let mut snapshot = BufWriter::new(&mut queue);
        visit_missing(&db, &cache, |text, word_count, example_count| {
            serde_json::to_writer(&mut snapshot, text)?;
            snapshot.write_all(b"\n")?;
            total += 1;
            words += word_count;
            examples += example_count;
            Ok(())
        })?;
        snapshot.flush()?;
    }
    queue.rewind()?;
    Ok(Plan {
        queue,
        total,
        words,
        examples,
    })
}

pub(crate) fn visit_missing(
    db: &Connection,
    cache: &Cache,
    mut visit: impl FnMut(&str, u64, u64) -> AppResult<()>,
) -> AppResult<()> {
    db.create_scalar_function(
        "batch_trim",
        1,
        FunctionFlags::SQLITE_DETERMINISTIC,
        |ctx| Ok(ctx.get::<String>(0)?.trim().to_owned()),
    )?;
    let mut candidates = db.prepare(
            "SELECT text, SUM(is_word), COUNT(*) - SUM(is_word) FROM (
                SELECT batch_trim(word) AS text, 1 AS is_word FROM words
                WHERE NOT EXISTS (SELECT 1 FROM audio_assets WHERE name = words.audio_file)
                UNION ALL
                SELECT batch_trim(sentence) AS text, 0 AS is_word FROM examples
            ) AS items
            WHERE text <> ''
            AND NOT EXISTS (SELECT 1 FROM pronunciation_audio AS saved WHERE saved.text = items.text)
            GROUP BY text",
    )?;
    let mut rows = candidates.query([])?;
    while let Some(row) = rows.next()? {
        let text: String = row.get(0)?;
        if !cache.contains(&text)? {
            let word_count = u64::try_from(row.get::<_, i64>(1)?)?;
            let example_count = u64::try_from(row.get::<_, i64>(2)?)?;
            visit(&text, word_count, example_count)?;
        }
    }
    Ok(())
}

fn memory_scope(options: Options) -> AppResult<PathBuf> {
    let (target, limit) = options.limits()?;
    let group = fs::read_to_string("/proc/self/cgroup")?
        .lines()
        .find_map(|line| line.strip_prefix("0::/").map(str::to_owned))
        .ok_or(SCOPE_ERROR)?;
    let directory = Path::new("/sys/fs/cgroup").join(group);
    let read = |name| {
        fs::read_to_string(directory.join(name))
            .ok()?
            .trim()
            .parse::<u64>()
            .ok()
    };
    if !read("memory.max").is_some_and(|value| value <= limit)
        || !read("memory.high").is_some_and(|value| value <= target)
        || read("memory.swap.max") != Some(0)
    {
        return Err(SCOPE_ERROR.into());
    }
    Ok(directory)
}

fn publish_progress(output: &mut impl Write, progress: &Progress) -> AppResult<()> {
    serde_json::to_writer(&mut *output, progress)?;
    output.write_all(b"\n")?;
    output.flush()?;
    Ok(())
}

pub fn worker(data: &Path, options: Options, total: u64) -> AppResult<()> {
    let mut output = io::stdout().lock();
    let mut progress = Progress {
        total,
        stage: Stage::Preparing,
        ..Progress::default()
    };
    publish_progress(&mut output, &progress)?;
    if let Err(error) = process_items(data, options, &mut progress, &mut output) {
        eprintln!("Kokoro batch worker failed: {error}");
        progress.stage = Stage::Error;
        progress.error = Some(
            match error.to_string().as_str() {
                SCOPE_ERROR => SCOPE_ERROR,
                GPU_UNAVAILABLE => GPU_UNAVAILABLE,
                crate::kokoro::GPU_NOT_INSTALLED => crate::kokoro::GPU_NOT_INSTALLED,
                crate::kokoro::NOT_INSTALLED => crate::kokoro::NOT_INSTALLED,
                _ => WORKER_ERROR,
            }
            .to_owned(),
        );
        publish_progress(&mut output, &progress)?;
        return Err(error);
    }
    Ok(())
}

enum ItemResult {
    Generated,
    Skipped,
    Failed,
}

fn process_items(
    data: &Path,
    options: Options,
    progress: &mut Progress,
    output: &mut impl Write,
) -> AppResult<()> {
    let scope = memory_scope(options).map_err(|_| SCOPE_ERROR)?;
    let cache = Cache::new(data);
    let _lock = cache.lock()?;
    let queue = Mutex::new(BufReader::new(File::open("/proc/self/fd/0")?).lines());
    let cores = thread::available_parallelism().map_or(2, usize::from);
    let cpu_workers = options.cpu_workers(cores, progress.total).max(1);
    let threads = (cores / cpu_workers).clamp(1, 4);
    let speech = BatchSpeech::start(data, options.device, threads)?;
    let device = speech.device;
    let workers = if device == Device::Gpu {
        1
    } else {
        cpu_workers
    };
    progress.device = Some(device);
    progress.workers = workers;
    progress.stage = Stage::Running;
    publish_progress(output, progress)?;

    let (send, recv) = mpsc::sync_channel(workers);
    let stopped = AtomicBool::new(false);
    thread::scope(|scope_threads| {
        let queue = &queue;
        let cache = &cache;
        let stopped = &stopped;
        let mut first = Some(speech);
        for _ in 0..workers {
            let send = send.clone();
            let initial = first.take();
            scope_threads.spawn(move || {
                let run = || -> AppResult<()> {
                    let mut speech = initial
                        .map_or_else(|| BatchSpeech::start(data, Device::Cpu, threads), Ok)?;
                    while !stopped.load(Ordering::Relaxed) {
                        let line = queue.lock().unwrap().next();
                        let Some(line) = line else { break };
                        let text: String = serde_json::from_str(&line?)?;
                        let result = match render_item(&mut speech, cache, &text) {
                            Err(error)
                                if options.device == Device::Auto
                                    && speech.device == Device::Gpu
                                    && error.to_string() == GPU_UNAVAILABLE =>
                            {
                                eprintln!("Kokoro GPU stopped during synthesis; retrying on CPU");
                                drop(speech);
                                speech = BatchSpeech::start(data, Device::Cpu, threads)?;
                                render_item(&mut speech, cache, &text)?
                            }
                            result => result?,
                        };
                        if send.send(Ok((result, speech.device))).is_err() {
                            break;
                        }
                    }
                    Ok(())
                };
                if let Err(error) = run() {
                    stopped.store(true, Ordering::Relaxed);
                    let _ = send.send(Err(error));
                }
            });
        }
        drop(send);
        let mut failure = None;
        for result in recv {
            let (item, device) = match result {
                Ok(value) => value,
                Err(error) => {
                    failure.get_or_insert(error);
                    continue;
                }
            };
            progress.device = Some(device);
            match item {
                ItemResult::Generated => progress.generated += 1,
                ItemResult::Skipped => progress.skipped += 1,
                ItemResult::Failed => progress.failed += 1,
            }
            progress.peak_bytes = fs::read_to_string(scope.join("memory.peak"))
                .ok()
                .and_then(|value| value.trim().parse().ok());
            if failure.is_none() {
                if let Err(error) = publish_progress(output, progress) {
                    stopped.store(true, Ordering::Relaxed);
                    failure = Some(error);
                }
            }
        }
        failure.map_or(Ok(()), Err)
    })?;
    progress.stage = Stage::Finished;
    publish_progress(output, progress)
}

fn render_item(speech: &mut BatchSpeech, cache: &Cache, text: &str) -> AppResult<ItemResult> {
    // Only audio saved after the preview can be found here. The plan excludes existing audio.
    if cache.contains(text)? {
        return Ok(ItemResult::Skipped);
    }
    if let Some(mp3) = speech.render(cache, text)? {
        cache.publish(mp3, text)?;
        Ok(ItemResult::Generated)
    } else {
        Ok(ItemResult::Failed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_deduplicates_and_replans_after_saving() -> AppResult<()> {
        let directory = tempfile::tempdir()?;
        let data = directory.path();
        let db = dictionary::prepare(&data.join("dictionary.sqlite3"))?;
        db.execute_batch(
            "DELETE FROM words;
             INSERT INTO audio_assets(name, data) VALUES ('local.mp3', X'01');
             INSERT INTO words(id, word, pos, ipa, meaning, audio_file, created_at, updated_at)
             VALUES ('a', 'repeat', 'v', '', '', NULL, 0, 0),
                    ('b', 'repeat', 'n', '', '', NULL, 0, 0),
                    ('c', 'attached', 'n', '', '', 'local.mp3', 0, 0),
                    ('d', 'imported', 'n', '', '', NULL, 0, 0),
                    ('e', 'cached', 'n', '', '', NULL, 0, 0);
             INSERT INTO pronunciation_audio(text, data) VALUES ('imported', X'01');
             INSERT INTO examples(id, word_id, sentence)
             VALUES ('x', 'a', ' repeat '), ('y', 'b', 'a new sentence'), ('z', 'd', ' imported ');",
        )?;
        let cache = Cache::new(data);
        let _lock = cache.lock()?;
        let save = |text| -> AppResult<()> {
            let mut mp3 = tempfile::NamedTempFile::new_in(data)?;
            mp3.write_all(b"ID3")?;
            mp3.write_all(&[0; 128])?;
            cache.publish(mp3, text)
        };
        save("cached")?;
        let plan = scan(data)?;
        assert_eq!((plan.total, plan.words, plan.examples), (2, 2, 2));
        let planned_text = BufReader::new(plan.queue)
            .lines()
            .map(|line| -> AppResult<String> { Ok(serde_json::from_str(&line?)?) })
            .collect::<AppResult<Vec<_>>>()?;
        assert_eq!(planned_text, ["a new sentence", "repeat"]);

        save("repeat")?;
        let remaining = scan(data)?;
        assert_eq!(
            (remaining.total, remaining.words, remaining.examples),
            (1, 0, 1)
        );
        Ok(())
    }
}
