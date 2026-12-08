#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PatchHunk {
    pub old_start: usize,
    pub new_start: usize,
    pub scope: String,
    pub lines: Vec<String>,
}

impl PatchHunk {
    pub fn first_change(&self) -> Option<(bool, usize)> {
        let (mut old, mut new) = (self.old_start, self.new_start);
        for line in &self.lines {
            match line.as_bytes().first() {
                Some(b'+') => return Some((true, new)),
                Some(b'-') => return Some((false, old)),
                Some(b'\\') => {}
                _ => {
                    old += 1;
                    new += 1;
                }
            }
        }
        None
    }

    pub fn holds(&self, new_side: bool, line: usize) -> bool {
        let (mut old, mut new) = (self.old_start, self.new_start);
        for text in &self.lines {
            let here = match text.as_bytes().first() {
                Some(b'+') => {
                    new += 1;
                    new_side && new - 1 == line
                }
                Some(b'-') => {
                    old += 1;
                    !new_side && old - 1 == line
                }
                Some(b'\\') => false,
                _ => {
                    old += 1;
                    new += 1;
                    (if new_side { new } else { old }) - 1 == line
                }
            };
            if here {
                return true;
            }
        }
        false
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Patch {
    pub head: Vec<String>,
    pub hunks: Vec<PatchHunk>,
}

impl Patch {
    pub fn parse(text: &str) -> Self {
        let mut head = Vec::new();
        let mut hunks: Vec<PatchHunk> = Vec::new();
        for line in text.lines() {
            if let Some(rest) = line.strip_prefix("@@ -") {
                let (ranges, scope) = rest.split_once(" @@").unwrap_or((rest, ""));
                let mut sides = ranges.split(" +");
                let start = |side: Option<&str>| {
                    side.and_then(|s| s.split(',').next())
                        .and_then(|n| n.parse().ok())
                        .unwrap_or(0)
                };
                let old_start = start(sides.next());
                let new_start = start(sides.next());
                hunks.push(PatchHunk {
                    old_start,
                    new_start,
                    scope: scope.trim().to_owned(),
                    lines: Vec::new(),
                });
            } else if let Some(hunk) = hunks.last_mut() {
                hunk.lines.push(line.to_owned());
            } else {
                head.push(line.to_owned());
            }
        }
        Self { head, hunks }
    }

    pub fn hunk(&self, ix: usize) -> Option<String> {
        let hunk = self.hunks.get(ix)?;
        Some(self.write(&[cut(hunk, |_, _| true, false)?]))
    }

    pub fn lines(&self, picked: impl Fn(bool, usize) -> bool, reverse: bool) -> Option<String> {
        let hunks: Vec<String> = self
            .hunks
            .iter()
            .filter_map(|hunk| cut(hunk, &picked, reverse))
            .collect();
        (!hunks.is_empty()).then(|| self.write(&hunks))
    }

    fn write(&self, hunks: &[String]) -> String {
        let mut out = String::new();
        for line in &self.head {
            out.push_str(line);
            out.push('\n');
        }
        for hunk in hunks {
            out.push_str(hunk);
        }
        out
    }
}

fn cut(hunk: &PatchHunk, picked: impl Fn(bool, usize) -> bool, reverse: bool) -> Option<String> {
    let (mut old, mut new) = (hunk.old_start, hunk.new_start);
    let mut body = Vec::new();
    let (mut old_len, mut new_len, mut changes) = (0, 0, 0);
    for line in &hunk.lines {
        match line.as_bytes().first() {
            Some(b'+') => {
                if picked(true, new) {
                    body.push(line.clone());
                    new_len += 1;
                    changes += 1;
                } else if reverse {
                    body.push(format!(" {}", &line[1..]));
                    old_len += 1;
                    new_len += 1;
                }
                new += 1;
            }
            Some(b'-') => {
                if picked(false, old) {
                    body.push(line.clone());
                    old_len += 1;
                    changes += 1;
                } else if !reverse {
                    body.push(format!(" {}", &line[1..]));
                    old_len += 1;
                    new_len += 1;
                }
                old += 1;
            }
            Some(b'\\') => body.push(line.clone()),
            _ => {
                body.push(line.clone());
                old_len += 1;
                new_len += 1;
                old += 1;
                new += 1;
            }
        }
    }
    if changes == 0 {
        return None;
    }
    let mut out = format!(
        "@@ -{},{} +{},{} @@\n",
        hunk.old_start, old_len, hunk.new_start, new_len
    );
    for line in body {
        out.push_str(&line);
        out.push('\n');
    }
    Some(out)
}
