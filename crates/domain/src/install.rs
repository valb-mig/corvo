#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Install {
    Run(String),
    Link(String),
}

impl Install {
    pub fn of(hint: &str) -> Self {
        let hint = hint.trim();
        if hint.starts_with("https://") || hint.starts_with("http://") {
            Self::Link(hint.to_owned())
        } else {
            Self::Run(hint.to_owned())
        }
    }

    pub fn command(&self) -> Option<&str> {
        match self {
            Self::Run(command) => Some(command),
            Self::Link(_) => None,
        }
    }
}

pub fn batch<'a>(commands: impl IntoIterator<Item = &'a str>) -> Option<String> {
    let mut runs: Vec<(String, Vec<String>)> = Vec::new();
    for command in commands {
        let command = command.trim();
        if command.is_empty() {
            continue;
        }
        let (installer, package) = match split(command) {
            Some((installer, package)) => (installer.to_owned(), Some(package.to_owned())),
            None => (command.to_owned(), None),
        };
        let at = runs.iter().position(|(known, packages)| {
            *known == installer && (package.is_some() || packages.is_empty())
        });
        match (at, package) {
            (Some(at), Some(package)) => {
                if !runs[at].1.contains(&package) {
                    runs[at].1.push(package);
                }
            }
            (Some(_), None) => {}
            (None, package) => runs.push((installer, package.into_iter().collect())),
        }
    }
    let line = runs
        .into_iter()
        .map(|(installer, packages)| {
            if packages.is_empty() {
                installer
            } else {
                format!("{installer} {}", packages.join(" "))
            }
        })
        .collect::<Vec<_>>()
        .join("; ");
    (!line.is_empty()).then_some(line)
}

fn split(command: &str) -> Option<(&str, &str)> {
    if command.contains(['|', '&', ';', '<', '>', '$', '`', '(', ')', '"', '\'']) {
        return None;
    }
    let (installer, package) = command.rsplit_once(char::is_whitespace)?;
    let installer = installer.trim_end();
    if installer.is_empty() || package.starts_with('-') {
        return None;
    }
    Some((installer, package))
}
