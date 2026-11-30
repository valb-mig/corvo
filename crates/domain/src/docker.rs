use std::path::Path;

use crate::port::Fs;

// How a project runs in containers, by the files it keeps for them: the services of its compose
// file, its Dockerfiles, and the configs of an nginx in front of it.

const SIZE: usize = 512 * 1024;

const COMPOSE: [&str; 4] = [
    "compose.yaml",
    "compose.yml",
    "docker-compose.yml",
    "docker-compose.yaml",
];

// The folders at the root kept for containers, looked into for Dockerfiles and nginx configs,
// and how far down.
const FOLDERS: [&str; 3] = ["docker", ".docker", "nginx"];
const DEPTH: usize = 3;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Docker {
    compose: Option<&'static str>,
    services: Vec<Service>,
    dockerfiles: Vec<String>,
    nginx: Vec<String>,
}

impl Docker {
    pub fn is_empty(&self) -> bool {
        self.compose.is_none() && self.dockerfiles.is_empty() && self.nginx.is_empty()
    }

    // The compose file at the root, as named there.
    pub fn compose(&self) -> Option<&'static str> {
        self.compose
    }

    // In the order the compose file has them.
    pub fn services(&self) -> &[Service] {
        &self.services
    }

    // Each by its path from the root.
    pub fn dockerfiles(&self) -> &[String] {
        &self.dockerfiles
    }

    // Each by its path from the root.
    pub fn nginx(&self) -> &[String] {
        &self.nginx
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Service {
    name: String,
    image: Option<String>,
    context: Option<String>,
    dockerfile: Option<String>,
    ports: Vec<String>,
}

impl Service {
    fn new(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            image: None,
            context: None,
            dockerfile: None,
            ports: Vec::new(),
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    // The image it runs, as `postgres:16-alpine`.
    pub fn image(&self) -> Option<&str> {
        self.image.as_deref()
    }

    // The Dockerfile it is built from, by its path from the root, a variable with a default read
    // as its default.
    pub fn build(&self) -> Option<String> {
        if self.context.is_none() && self.dockerfile.is_none() {
            return None;
        }
        let context = self.context.as_deref().unwrap_or(".");
        let context = context.trim_start_matches("./").trim_end_matches('/');
        let file = self.dockerfile.as_deref().unwrap_or("Dockerfile");
        Some(match context {
            "" | "." => file.to_owned(),
            _ => format!("{context}/{file}"),
        })
    }

    // The ports it publishes, `host:container`, a variable with a default read as its default.
    pub fn ports(&self) -> &[String] {
        &self.ports
    }
}

pub fn docker(fs: &dyn Fs, root: &Path) -> Docker {
    let mut docker = Docker::default();
    if let Some((file, text)) = COMPOSE
        .iter()
        .find_map(|file| read(fs, &root.join(file)).map(|text| (*file, text)))
    {
        docker.compose = Some(file);
        docker.services = services(&text);
    }
    look(fs, root, root, 0, false, &mut docker);
    docker
}

fn read(fs: &dyn Fs, path: &Path) -> Option<String> {
    let bytes = fs.read(path).ok()?;
    if bytes.len() > SIZE {
        return None;
    }
    String::from_utf8(bytes).ok()
}

// Looks for Dockerfiles and nginx configs in a folder and down those kept for containers; under
// a folder named nginx, every `.conf` is one of its configs.
fn look(fs: &dyn Fs, root: &Path, dir: &Path, depth: usize, nginx: bool, docker: &mut Docker) {
    let Ok(mut children) = fs.list(dir) else {
        return;
    };
    children.sort_by(|a, b| a.name().cmp(b.name()));
    for node in children {
        let name = node.name().to_lowercase();
        if node.is_dir() {
            if depth < DEPTH && (depth > 0 || FOLDERS.contains(&name.as_str())) {
                let nginx = nginx || name == "nginx";
                look(fs, root, node.path(), depth + 1, nginx, docker);
            }
            continue;
        }
        let path = node.path().strip_prefix(root).unwrap_or(node.path());
        let path = path.to_string_lossy().into_owned();
        if dockerfile(&name) {
            docker.dockerfiles.push(path);
        } else if name == "nginx.conf" || (nginx && name.ends_with(".conf")) {
            docker.nginx.push(path);
        }
    }
}

fn dockerfile(name: &str) -> bool {
    name == "dockerfile"
        || name == "containerfile"
        || name.starts_with("dockerfile.")
        || name.ends_with(".dockerfile")
}

// The services of a compose file: each key of the `services:` map, with its image, what it is
// built from and the ports it publishes.
fn services(text: &str) -> Vec<Service> {
    let mut found: Vec<Service> = Vec::new();
    let mut inside = false;
    // How far in a service's name is, and its own keys.
    let mut names: Option<usize> = None;
    let mut keys: Option<usize> = None;
    // The key of the service the lines further in are under.
    let mut under = "";
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let depth = line.len() - line.trim_start().len();
        if depth == 0 {
            inside = trimmed == "services:";
            names = None;
            continue;
        }
        if !inside {
            continue;
        }
        let at = *names.get_or_insert(depth);
        if depth <= at {
            if let Some(name) = trimmed.strip_suffix(':') {
                found.push(Service::new(unquote(name)));
            }
            keys = None;
            under = "";
            continue;
        }
        let Some(service) = found.last_mut() else {
            continue;
        };
        let own = *keys.get_or_insert(depth);
        if depth == own {
            let (key, value) = trimmed.split_once(':').unwrap_or((trimmed, ""));
            let value = unquote(value);
            under = key.trim();
            match under {
                "image" => service.image = Some(value.to_owned()),
                "build" if !value.is_empty() => service.context = Some(defaults(value)),
                _ => {}
            }
            continue;
        }
        match under {
            "build" => {
                if let Some(value) = trimmed.strip_prefix("context:") {
                    service.context = Some(defaults(unquote(value)));
                } else if let Some(value) = trimmed.strip_prefix("dockerfile:") {
                    service.dockerfile = Some(defaults(unquote(value)));
                }
            }
            "ports" => {
                if let Some(port) = trimmed.strip_prefix('-') {
                    service.ports.push(defaults(unquote(port)));
                }
            }
            _ => {}
        }
    }
    found
}

fn unquote(text: &str) -> &str {
    text.trim().trim_matches(['"', '\''])
}

// `${APP_PORT:-8090}` read as `8090`; a variable with no default stays as it is.
fn defaults(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find("${") {
        let Some(len) = rest[start..].find('}') else {
            break;
        };
        let var = &rest[start + 2..start + len];
        out.push_str(&rest[..start]);
        match var.split_once(":-").or_else(|| var.split_once('-')) {
            Some((_, default)) => out.push_str(default),
            None => out.push_str(&rest[start..=start + len]),
        }
        rest = &rest[start + len + 1..];
    }
    out.push_str(rest);
    out
}
