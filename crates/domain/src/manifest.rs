use std::path::Path;

use serde_json::Value;

use crate::port::Fs;

// The manifests at the root of a project and the packages each depends on, by the names the
// frameworks are known by: a crate's `_` read as `-`, a Python package lowercased, a Go module
// with no `/v2` on the end. What the project keeps of its own, as a crate from a path or a
// package from a folder, is no package.

const SIZE: usize = 512 * 1024;

// How a manifest's packages are read.
type Read = fn(&str) -> Vec<Package>;

// Each manifest, in the order they are shown, and how its packages are read.
const FILES: &[(&str, Read)] = &[
    ("composer.json", composer),
    ("package.json", package),
    ("Cargo.toml", cargo),
    ("pyproject.toml", pyproject),
    ("requirements.txt", requirements),
    ("Pipfile", pipfile),
    ("Gemfile", gemfile),
    ("go.mod", gomod),
    ("pubspec.yaml", pubspec),
    ("mix.exs", mix),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Package {
    name: String,
    version: Option<String>,
    dev: bool,
}

impl Package {
    fn new(name: impl Into<String>, version: Option<String>, dev: bool) -> Self {
        Self {
            name: name.into(),
            version: version.filter(|version| !version.is_empty() && version != "*"),
            dev,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    // The versions it takes, as the manifest writes them: `^11.0`, `>=5.0`.
    pub fn version(&self) -> Option<&str> {
        self.version.as_deref()
    }

    // Needed only to build, test or work on the project.
    pub fn is_dev(&self) -> bool {
        self.dev
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Manifest {
    file: &'static str,
    packages: Vec<Package>,
}

impl Manifest {
    // Its name at the root: `package.json`, `Cargo.toml`.
    pub fn file(&self) -> &'static str {
        self.file
    }

    // In the order the manifest has them.
    pub fn packages(&self) -> &[Package] {
        &self.packages
    }
}

// The manifests at the root of a project, those that name no package left out.
pub fn manifests(fs: &dyn Fs, root: &Path) -> Vec<Manifest> {
    FILES
        .iter()
        .filter_map(|&(file, read_packages)| {
            let packages = read_packages(&read(fs, &root.join(file))?);
            (!packages.is_empty()).then_some(Manifest { file, packages })
        })
        .collect()
}

fn read(fs: &dyn Fs, path: &Path) -> Option<String> {
    let bytes = fs.read(path).ok()?;
    if bytes.len() > SIZE {
        return None;
    }
    String::from_utf8(bytes).ok()
}

// The first text in quotes.
fn quoted(text: &str) -> Option<String> {
    text.split(['"', '\'']).nth(1).map(str::to_owned)
}

// The packages of these objects of a JSON manifest, each object dev or not.
fn json(text: &str, tables: &[(&str, bool)]) -> Vec<Package> {
    let Ok(Value::Object(manifest)) = serde_json::from_str(text) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for &(key, dev) in tables {
        if let Some(Value::Object(names)) = manifest.get(key) {
            found.extend(names.iter().map(|(name, version)| {
                Package::new(name.clone(), version.as_str().map(str::to_owned), dev)
            }));
        }
    }
    found
}

fn package(text: &str) -> Vec<Package> {
    let mut found = json(text, &[("dependencies", false), ("devDependencies", true)]);
    found.retain(|package| {
        let version = package.version().unwrap_or_default();
        !["file:", "link:", "workspace:"]
            .iter()
            .any(|local| version.starts_with(local))
    });
    found
}

// What composer asks of the platform, as `php` or `ext-json`, is no package: those all have a
// vendor.
fn composer(text: &str) -> Vec<Package> {
    let mut found = json(text, &[("require", false), ("require-dev", true)]);
    found.retain(|package| package.name.contains('/'));
    found
}

// The crates of a Cargo.toml's tables of dependencies, a workspace's own among them.
fn cargo(text: &str) -> Vec<Package> {
    let crate_name = |name: &str| name.trim().trim_matches('"').replace('_', "-");
    let dev = |header: &str| header.contains("dev-dependencies") || header.contains("build-");
    let mut found: Vec<Package> = Vec::new();
    // In a table of dependencies, whether a dev one.
    let mut table: Option<bool> = None;
    // In `[dependencies.serde]`, a table of one crate, its version on a line of its own.
    let mut one = false;
    for line in text.lines().map(str::trim) {
        if let Some(header) = line.strip_prefix('[') {
            let header = header.trim_end_matches(']');
            table = header.ends_with("dependencies").then(|| dev(header));
            one = false;
            if let Some((head, name)) = header.split_once("dependencies.") {
                found.push(Package::new(crate_name(name), None, dev(head)));
                one = true;
            }
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if one {
            match key.trim() {
                "version" => {
                    if let Some(last) = found.last_mut() {
                        last.version = quoted(value);
                    }
                }
                "path" => {
                    found.pop();
                    one = false;
                }
                _ => {}
            }
            continue;
        }
        if let Some(dev) = table
            && !key.starts_with('#')
            && !value.contains("path")
        {
            let name = key.split('.').next().unwrap_or_default();
            found.push(Package::new(crate_name(name), cargo_version(value), dev));
        }
    }
    found
}

// `"1"`, or `{ version = "0.10", features = [...] }`; none for a crate from a path or the
// workspace.
fn cargo_version(value: &str) -> Option<String> {
    let value = value.trim();
    if value.starts_with(['"', '\'']) {
        return quoted(value);
    }
    let (_, rest) = value.split_once("version")?;
    quoted(rest.trim_start().strip_prefix('=')?)
}

// A requirement as PEP 508 writes it, `fastapi[standard]>=0.110; python_version > "3.8"`: the
// name, lowercased, and the versions it takes.
fn requirement(text: &str, dev: bool) -> Option<Package> {
    let text = text.split(';').next().unwrap_or_default().trim();
    let end = text
        .find(|c: char| !(c.is_ascii_alphanumeric() || "-_.".contains(c)))
        .unwrap_or(text.len());
    let (name, rest) = text.split_at(end);
    if name.is_empty() {
        return None;
    }
    let rest = match rest.trim_start().strip_prefix('[') {
        Some(extras) => extras.split_once(']').map_or("", |(_, rest)| rest),
        None => rest,
    };
    let version = rest.trim().trim_matches(['(', ')']).to_owned();
    Some(Package::new(name.to_lowercase(), Some(version), dev))
}

fn requirements(text: &str) -> Vec<Package> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with(['#', '-']))
        .filter_map(|line| requirement(line, false))
        .collect()
}

// The dependencies of `[project]`, its optional ones and its groups, and those of Poetry.
fn pyproject(text: &str) -> Vec<Package> {
    let mut found = Vec::new();
    let mut table = "";
    // In a list of requirements, whether a dev one.
    let mut list: Option<bool> = None;
    let take = |line: &str, dev: bool, found: &mut Vec<Package>| {
        for quoted in line.split(['"', '\'']).skip(1).step_by(2) {
            found.extend(requirement(quoted, dev));
        }
    };
    for line in text.lines().map(str::trim) {
        if let Some(dev) = list {
            let end = close(line);
            take(&line[..end.unwrap_or(line.len())], dev, &mut found);
            if end.is_some() {
                list = None;
            }
            continue;
        }
        if let Some(header) = line.strip_prefix('[') {
            table = header.trim_end_matches(']');
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim().trim_matches('"');
        let opens = match table {
            "project" if key == "dependencies" => Some(false),
            "project.optional-dependencies" | "dependency-groups" => Some(true),
            _ => None,
        };
        if let Some(dev) = opens {
            let Some((_, items)) = value.split_once('[') else {
                continue;
            };
            let end = close(items);
            take(&items[..end.unwrap_or(items.len())], dev, &mut found);
            if end.is_none() {
                list = Some(dev);
            }
        } else if table.starts_with("tool.poetry")
            && table.ends_with("dependencies")
            && key != "python"
        {
            let dev = table != "tool.poetry.dependencies";
            found.push(Package::new(key.to_lowercase(), cargo_version(value), dev));
        }
    }
    found
}

// Where a list ends: its `]` outside quotes, not one of the extras of a requirement in it.
fn close(line: &str) -> Option<usize> {
    let mut quote = None;
    for (at, c) in line.char_indices() {
        match (quote, c) {
            (None, '"' | '\'') => quote = Some(c),
            (Some(open), _) if c == open => quote = None,
            (None, ']') => return Some(at),
            _ => {}
        }
    }
    None
}

// `[packages]` and `[dev-packages]`.
fn pipfile(text: &str) -> Vec<Package> {
    let mut found = Vec::new();
    let mut table: Option<bool> = None;
    for line in text.lines().map(str::trim) {
        if let Some(header) = line.strip_prefix('[') {
            table = match header.trim_end_matches(']') {
                "packages" => Some(false),
                "dev-packages" => Some(true),
                _ => None,
            };
            continue;
        }
        if let (Some(dev), Some((key, value))) = (table, line.split_once('=')) {
            let key = key.trim().trim_matches('"');
            if !key.is_empty() && !key.starts_with('#') {
                found.push(Package::new(key.to_lowercase(), cargo_version(value), dev));
            }
        }
    }
    found
}

// `gem "rails", "~> 7.1"`, those in a `group :development, :test do` block dev.
fn gemfile(text: &str) -> Vec<Package> {
    let mut found = Vec::new();
    let mut group = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with("group ") && line.ends_with(" do") {
            group = true;
        } else if line == "end" {
            group = false;
        } else if let Some(rest) = line.strip_prefix("gem ") {
            let mut parts = rest.split(['"', '\'']).skip(1).step_by(2);
            if let Some(name) = parts.next() {
                let version = parts.next().map(str::to_owned);
                found.push(Package::new(name, version, group));
            }
        }
    }
    found
}

// The modules a go.mod requires, those it needs only for what it requires left out.
fn gomod(text: &str) -> Vec<Package> {
    let mut found = Vec::new();
    let mut block = false;
    for line in text.lines().map(str::trim) {
        let required = match line {
            "require (" => {
                block = true;
                continue;
            }
            ")" => {
                block = false;
                continue;
            }
            _ if block => line,
            _ => match line.strip_prefix("require ") {
                Some(rest) => rest,
                None => continue,
            },
        };
        if required.contains("// indirect") {
            continue;
        }
        let mut parts = required.split_whitespace();
        let (Some(module), version) = (parts.next(), parts.next()) else {
            continue;
        };
        let module = match module.rsplit_once("/v") {
            Some((base, major)) if major.parse::<u32>().is_ok() => base,
            _ => module,
        };
        found.push(Package::new(module, version.map(str::to_owned), false));
    }
    found
}

// The keys under `dependencies:` and `dev_dependencies:`, each with its version when it says one.
fn pubspec(text: &str) -> Vec<Package> {
    let mut found = Vec::new();
    let mut table: Option<bool> = None;
    for line in text.lines() {
        if !line.starts_with(' ') {
            table = match line.trim_end() {
                "dependencies:" => Some(false),
                "dev_dependencies:" => Some(true),
                _ => None,
            };
            continue;
        }
        let Some(dev) = table else {
            continue;
        };
        let Some(rest) = line
            .strip_prefix("  ")
            .filter(|rest| !rest.starts_with(' '))
        else {
            continue;
        };
        if let Some((name, version)) = rest.split_once(':') {
            let version = version.trim().trim_matches(['"', '\'']).to_owned();
            found.push(Package::new(name.trim(), Some(version), dev));
        }
    }
    found
}

// `{:phoenix, "~> 1.7"}`, dev when `only:` a dev or test build.
fn mix(text: &str) -> Vec<Package> {
    let mut found = Vec::new();
    for part in text.split("{:").skip(1) {
        let part = part.split('}').next().unwrap_or_default();
        let Some((name, rest)) = part.split_once(',') else {
            continue;
        };
        let dev = rest
            .split_once("only:")
            .is_some_and(|(_, only)| only.contains(":dev") || only.contains(":test"));
        found.push(Package::new(name.trim(), quoted(rest), dev));
    }
    found
}
