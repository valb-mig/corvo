# corvo

A small, fast code editor written in Rust on top of [GPUI Kit](https://github.com/longbridge/gpui-kit).

## Run

```sh
cargo run
```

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
