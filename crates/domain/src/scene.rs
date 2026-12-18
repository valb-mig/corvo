use crate::keymap::Command;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Front {
    Home,
    Code,
    Chat,
    Git,
    Terminal,
}

impl Front {
    pub const ALL: [Front; 5] = [
        Front::Home,
        Front::Code,
        Front::Chat,
        Front::Git,
        Front::Terminal,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Front::Home => "Home",
            Front::Code => "Code",
            Front::Chat => "Chat",
            Front::Git => "Git",
            Front::Terminal => "Terminal",
        }
    }

    pub fn command(self) -> Option<Command> {
        match self {
            Front::Home => None,
            Front::Code => Some(Command::ShowCode),
            Front::Chat => Some(Command::ShowChat),
            Front::Git => Some(Command::ShowGit),
            Front::Terminal => Some(Command::ShowTerminal),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Over {
    Chat,
    Git,
    Terminal,
}

impl From<Over> for Front {
    fn from(over: Over) -> Self {
        match over {
            Over::Chat => Front::Chat,
            Over::Git => Front::Git,
            Over::Terminal => Front::Terminal,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Palette {
    Window,
    Corvo,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Toggled {
    Opened,
    Closed,
    Switched,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Scene {
    over: Option<Over>,
    palette: Option<Palette>,
}

impl Scene {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn over(&self) -> Option<Over> {
        self.over
    }

    pub fn is(&self, over: Over) -> bool {
        self.over == Some(over)
    }

    pub fn front(&self, code: bool) -> Front {
        match self.over {
            _ if code => Front::Code,
            Some(over) => over.into(),
            None => Front::Home,
        }
    }

    pub fn over_home(&self, code: bool) -> bool {
        code || self.over.is_some()
    }

    pub fn bring(&mut self, over: Over) {
        self.over = Some(over);
    }

    pub fn close(&mut self, over: Over) -> bool {
        self.palette = None;
        let was = self.is(over);
        if was {
            self.over = None;
        }
        was
    }

    pub fn clear(&mut self) -> Option<Over> {
        self.over.take()
    }

    pub fn palette(&self) -> Option<Palette> {
        self.palette
    }

    pub fn toggle_palette(&mut self, palette: Palette) -> Toggled {
        match self.palette {
            None => {
                self.palette = Some(palette);
                Toggled::Opened
            }
            Some(open) if open == palette => {
                self.palette = None;
                Toggled::Closed
            }
            Some(_) => {
                self.palette = Some(palette);
                Toggled::Switched
            }
        }
    }

    pub fn close_palette(&mut self) -> bool {
        self.palette.take().is_some()
    }
}
