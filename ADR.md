# Architecture decisions

## ADR-001: tree-sitter-just copied into `vendor/`

- **Status:** superseded by ADR-002
- **Date:** 2026-11-29
- **Commit:** `61f3e28`

corvo highlights justfiles with the `tree-sitter-just` grammar, as gpui-component has none for just.
Its crates.io release (0.2.0) asks for `tree-sitter ~0.25.5` in its dependencies, though only its
tests use it. `tree-sitter` links a native library, so cargo allows one version of it per build, and
corvo is on 0.26: the build failed to resolve.

The crate was copied into `vendor/` with `tree-sitter` moved to its dev-dependencies, and taken by
path. Being on a path, cargo and clippy checked it as corvo's own code, so its C warnings and a
clippy lint had to be silenced too.

## ADR-002: no third-party code copied into the repository

- **Status:** accepted
- **Date:** 2026-11-30

### Context

`vendor/` kept about 364K of someone else's code in the repository, plus changes of ours to carry
on every update, only for justfile highlighting. Upstream has an open pull request,
casey/tree-sitter-just#210, that makes the same change ADR-001 made: `tree-sitter` goes to its
dev-dependencies.

### Decision

Dependencies come from crates.io, or from git pinned to a commit; none is copied into the
repository. `tree-sitter-just` is taken from git at the commit of #210
(`7ead8c37b1d55231c677f66862d3cb87411bf115`), and `vendor/` is gone.

### Consequences

- The grammar is the same: `parser.c` and the Rust bindings at that commit match the copy byte for
  byte, and the justfile tests pass.
- The silenced warnings need nothing of ours: cargo caps lints for dependencies not on a path.
- The first build needs the network to fetch the commit; `Cargo.lock` pins it.
- corvo depends on a commit not yet merged. If #210 is merged and released, the dependency becomes
  `tree-sitter-just = "<version>"`. If it is closed instead, the commit stays reachable at
  `refs/pull/210/head` on GitHub, but a new release of the grammar would need a fork.
- Upstream's manifests say MIT while its `LICENSE` is Apache-2.0. With no copy here, that is
  upstream's to fix.
