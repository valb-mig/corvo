use std::collections::HashMap;
use std::io;

use crate::Options;

pub trait OptionStore {
    fn load(&self) -> io::Result<HashMap<String, Options>>;
    fn save(&self, known: &HashMap<String, Options>) -> io::Result<()>;
}
