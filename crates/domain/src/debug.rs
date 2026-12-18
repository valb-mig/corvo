#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Building,
    Running,
    Failed,
    Crashed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    Run,
    Keep,
    Close,
}

impl Stage {
    pub fn exited(&mut self, code: Option<i32>) -> Next {
        let (stage, next) = match (*self, code) {
            (Stage::Building, Some(0)) => (Stage::Running, Next::Run),
            (Stage::Building, Some(_)) => (Stage::Failed, Next::Keep),
            (Stage::Running, Some(0) | None) | (Stage::Building, None) => (*self, Next::Close),
            (Stage::Running, Some(_)) => (Stage::Crashed, Next::Keep),
            (stage, _) => (stage, Next::Keep),
        };
        *self = stage;
        next
    }

    pub fn program(self) -> Option<&'static str> {
        match self {
            Stage::Building => Some("cargo"),
            Stage::Running => Some("corvo"),
            Stage::Failed | Stage::Crashed => None,
        }
    }
}
