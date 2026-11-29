use std::path::Path;

use crate::port::Fs;
use crate::{Docker, Manifest, built_on, docker, manifests};

// What a project is made of past its languages, read off the main thread: the frameworks it is
// built on, the packages its manifests name, and how it runs in containers.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Anatomy {
    frameworks: Vec<&'static str>,
    manifests: Vec<Manifest>,
    docker: Docker,
}

impl Anatomy {
    // The one that shapes the project most first.
    pub fn frameworks(&self) -> &[&'static str] {
        &self.frameworks
    }

    pub fn manifests(&self) -> &[Manifest] {
        &self.manifests
    }

    pub fn docker(&self) -> &Docker {
        &self.docker
    }
}

pub fn anatomy(fs: &dyn Fs, root: &Path) -> Anatomy {
    let manifests = manifests(fs, root);
    Anatomy {
        frameworks: built_on(&manifests),
        manifests,
        docker: docker(fs, root),
    }
}
