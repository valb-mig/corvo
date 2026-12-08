use std::path::Path;

use crate::port::Fs;
use crate::{Docker, Manifest, built_on, docker, manifests};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Anatomy {
    frameworks: Vec<&'static str>,
    manifests: Vec<Manifest>,
    docker: Docker,
}

impl Anatomy {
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
