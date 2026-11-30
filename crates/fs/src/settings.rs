use std::io;
use std::path::PathBuf;

use corvo_domain::port::SettingStore;
use corvo_domain::{CodeSize, Settings};
use serde::{Deserialize, Serialize};

// What the dev set, in one file; a setting it lacks loads as its default.
#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
struct File {
    #[serde(skip_serializing_if = "Option::is_none")]
    code_size: Option<f32>,
}

pub struct JsonSettings {
    path: PathBuf,
}

impl JsonSettings {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn config() -> io::Result<Self> {
        Ok(Self::new(crate::store::config_dir()?.join("settings.json")))
    }
}

impl SettingStore for JsonSettings {
    fn load(&self) -> io::Result<Settings> {
        let text = match std::fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(Settings::default()),
            Err(err) => return Err(err),
        };
        let file: File = serde_json::from_str(&text).map_err(|err| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("{}: {err}", self.path.display()),
            )
        })?;
        Ok(Settings {
            code_size: file.code_size.map(CodeSize::new).unwrap_or_default(),
        })
    }

    fn save(&self, settings: &Settings) -> io::Result<()> {
        let file = File {
            code_size: Some(settings.code_size.px()),
        };
        let text = serde_json::to_string_pretty(&file).map_err(io::Error::other)?;
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = self.path.with_extension("json.tmp");
        std::fs::write(&tmp, text)?;
        std::fs::rename(tmp, &self.path)
    }
}
