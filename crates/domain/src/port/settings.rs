use std::io;

use crate::Settings;

pub trait SettingStore {
    fn load(&self) -> io::Result<Settings>;
    fn save(&self, settings: &Settings) -> io::Result<()>;
}
