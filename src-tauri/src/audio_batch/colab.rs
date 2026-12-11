use std::{io::Write, path::Path};

use serde::{Deserialize, Serialize};

use crate::{
    dictionary::{self, AppResult},
    kokoro::Cache,
    transfer,
};

const NOTEBOOK: &[u8] = include_bytes!("../../../scripts/MTdic-Colab-Audio.ipynb");
const FORMAT: &str = "mtdic-colab-audio-v1";

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    ExportMissing,
    SaveNotebook,
    ImportZip,
}

#[derive(Serialize)]
struct MissingAudio {
    format: &'static str,
    texts: Vec<String>,
}

pub fn run(data: &Path, action: Action, path: &Path) -> AppResult<usize> {
    match action {
        Action::SaveNotebook => {
            save(path, |file| Ok(file.write_all(NOTEBOOK)?))?;
            Ok(0)
        }
        Action::ExportMissing => {
            let db = dictionary::prepare(&data.join("dictionary.sqlite3"))?;
            let cache = Cache::new(data);
            let mut texts = Vec::new();
            super::visit_missing(&db, &cache, |text, _, _| {
                texts.push(text.to_owned());
                Ok(())
            })?;
            let count = texts.len();
            if count > 0 {
                let items = MissingAudio { format: FORMAT, texts };
                save(path, |file| Ok(serde_json::to_writer(file, &items)?))?;
            }
            Ok(count)
        }
        Action::ImportZip => {
            let mut db = dictionary::prepare(&data.join("dictionary.sqlite3"))?;
            transfer::import_colab_audio(&mut db, path, &Cache::new(data))
        }
    }
}

fn save(path: &Path, write: impl FnOnce(&mut std::fs::File) -> AppResult<()>) -> AppResult<()> {
    let directory = path
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let mut file = tempfile::NamedTempFile::new_in(directory)?;
    write(file.as_file_mut())?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    Ok(())
}
