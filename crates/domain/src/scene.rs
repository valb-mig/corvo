use crate::keymap::Command;

// A window that comes over the home, or the home itself.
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

    // The command that brings it in front, for its keys.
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

// A window the shell brings over the home and puts away. The code is not one of them: it comes
// and goes on its own, as when a file is opened, and these are put away when it comes.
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

// The palette open: the window in front's own, the home's with only the home, or corvo's, over
// whatever is in front.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Palette {
    Window,
    Corvo,
}

// What a toggle of the palette did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Toggled {
    Opened,
    Closed,
    // The other palette was open, and this one took its place.
    Switched,
}

// What is over the home: one window at most, and the palette.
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

    // The window in front: the code while it is shown, else the window over the home, else the
    // home.
    pub fn front(&self, code: bool) -> Front {
        match self.over {
            _ if code => Front::Code,
            Some(over) => over.into(),
            None => Front::Home,
        }
    }

    // Whether a window is over the home, the code counted.
    pub fn over_home(&self, code: bool) -> bool {
        code || self.over.is_some()
    }

    // Brings a window over the home, in place of the one there.
    pub fn bring(&mut self, over: Over) {
        self.over = Some(over);
    }

    // Puts a window away, back to the home, if it is the one over it; the palette closes either
    // way. Whether it was over the home.
    pub fn close(&mut self, over: Over) -> bool {
        self.palette = None;
        let was = self.is(over);
        if was {
            self.over = None;
        }
        was
    }

    // Puts away whatever window is over the home, leaving the palette, as when the code comes.
    // The window put away.
    pub fn clear(&mut self) -> Option<Over> {
        self.over.take()
    }

    pub fn palette(&self) -> Option<Palette> {
        self.palette
    }

    // Opens the palette, or closes it when it is the one open; with the other one open, this one
    // takes its place.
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

    // Closes the palette. Whether it was open.
    pub fn close_palette(&mut self) -> bool {
        self.palette.take().is_some()
    }
}
