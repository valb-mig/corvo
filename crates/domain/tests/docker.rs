use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use corvo_domain::port::Fs;
use corvo_domain::{Docker, Node, docker};

// Files by path; a folder is there while some file is under it.
struct Disk(BTreeMap<PathBuf, String>);

impl Fs for Disk {
    fn list(&self, dir: &Path) -> io::Result<Vec<Node>> {
        let mut nodes: Vec<Node> = Vec::new();
        for path in self.0.keys() {
            let Ok(rest) = path.strip_prefix(dir) else {
                continue;
            };
            let mut parts = rest.components();
            let Some(first) = parts.next() else {
                continue;
            };
            let child = dir.join(first);
            let node = if parts.next().is_some() {
                Node::dir(child)
            } else {
                Node::file(child)
            };
            if !nodes.contains(&node) {
                nodes.push(node);
            }
        }
        Ok(nodes)
    }

    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        self.0
            .get(path)
            .map(|text| text.clone().into_bytes())
            .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
    }

    fn write(&self, _: &Path, _: &str) -> io::Result<()> {
        Ok(())
    }
}

fn found(files: &[(&str, &str)]) -> Docker {
    let disk = Disk(
        files
            .iter()
            .map(|(path, text)| (Path::new("/p").join(path), (*text).to_owned()))
            .collect(),
    );
    docker(&disk, Path::new("/p"))
}

const COMPOSE: &str = "\
name: shop

services:
  app:
    build:
      context: .
      dockerfile: docker/php/Dockerfile
    ports:
      - \"127.0.0.1:5174:5174\"
    environment:
      - HOME=/tmp

  nginx:
    image: nginx:alpine
    ports:
      - \"127.0.0.1:${APP_PORT:-8090}:80\"

  api:
    build: ./api
    ports:
      - 3000:3000

  worker:
    build:
      context: ${WORKER_PATH:-../worker}

  postgres:
    image: 'postgres:16-alpine'
    environment:
      POSTGRES_DB: shop

volumes:
  pgdata:
";

#[test]
fn a_project_with_nothing_for_containers_has_no_docker() {
    assert!(found(&[("src/main.rs", ""), ("README.md", "")]).is_empty());
}

#[test]
fn compose_services_tell_what_they_run_and_publish() {
    let docker = found(&[("docker-compose.yml", COMPOSE)]);
    assert_eq!(docker.compose(), Some("docker-compose.yml"));
    // Each as `name runs ports`.
    let services: Vec<String> = docker
        .services()
        .iter()
        .map(|service| {
            let runs = service
                .image()
                .map(str::to_owned)
                .or_else(|| service.build());
            let mut line = format!("{} {}", service.name(), runs.unwrap_or_default());
            for port in service.ports() {
                line = format!("{line} {port}");
            }
            line
        })
        .collect();
    assert_eq!(
        services,
        [
            "app docker/php/Dockerfile 127.0.0.1:5174:5174",
            "nginx nginx:alpine 127.0.0.1:8090:80",
            "api api/Dockerfile 3000:3000",
            "worker ../worker/Dockerfile",
            "postgres postgres:16-alpine",
        ]
    );
}

#[test]
fn dockerfiles_and_nginx_configs_are_found_in_the_folders_kept_for_them() {
    let docker = found(&[
        ("Dockerfile", ""),
        ("docker/php/Dockerfile", ""),
        ("docker/nginx/default.conf", ""),
        ("docker/php/php.ini", ""),
        // Elsewhere, only the root is looked at.
        ("src/Dockerfile.dev", ""),
        ("config/app.conf", ""),
    ]);
    assert_eq!(docker.compose(), None);
    assert_eq!(
        docker.dockerfiles(),
        ["Dockerfile", "docker/php/Dockerfile"]
    );
    assert_eq!(docker.nginx(), ["docker/nginx/default.conf"]);
}
