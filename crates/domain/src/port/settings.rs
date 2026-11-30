use std::io;

use crate::Settings;

// Where what the dev set is kept; nothing kept loads as the defaults.
pub trait SettingStore {
    fn load(&self) -> io::Result<Settings>;
    fn save(&self, settings: &Settings) -> io::Result<()>;
}
