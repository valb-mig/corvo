# corvo

A small, fast code editor written in Rust on top of [GPUI Kit](https://github.com/longbridge/gpui-kit).

## Run

```sh
cargo run
```

## Docs

- [Workspaces](docs/workspaces.md): the list corvo opens on, and what a workspace links
- [Window](docs/window.md): the code over the home, its palette and panel, the status bar and the title bar
- [Home](docs/home.md): the tree of a workspace's projects and folders, its cards and groups
- [Outline](docs/outline.md): the symbols of the active file, in the tree
- [Git](docs/git.md): what changed, in the tree, the editor and the home, and the git window
- [Language servers](docs/language-servers.md): completion, diagnostics and go to definition, and what to install
- [Terminal](docs/terminal.md): the terminal window and the project's scripts
- [Agents](docs/agents.md): the agent bar, the chats, and the agents over ACP
- [Keys](docs/keys.md): every binding

## Crates

| Crate             | Role                                                   |
| ----------------- | ------------------------------------------------------ |
| `crates/domain`   | Domain objects and ports, no UI or framework code      |
| `crates/fs`       | Local file system adapter for the `Fs` port            |
| `crates/git`      | Git adapter for the `Git` port, over the `git` command |
| `crates/lsp`      | Language server client: processes, JSON-RPC, protocol  |
| `crates/agent`    | Agent client over ACP: processes, JSON-RPC, sessions   |
| `crates/syntax`   | Code outline from tree-sitter for the `Syntax` port    |
| `crates/terminal` | Terminal: shell on a pseudoterminal, emulator, keys    |
| `crates/ui`       | Design system over GPUI Kit                            |
| `crates/corvo`    | The application: composition and panes                 |

## Requirements

Rust with edition 2024 support, Vulkan drivers, and Wayland or X11 development libraries.
