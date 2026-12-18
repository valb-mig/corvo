<p align="center">
  <img src="assets/icon/corvo.svg" width="96" alt="corvo">
</p>

<h1 align="center">corvo</h1>

<p align="center">
  A small, fast code editor for Linux, written in Rust on top of
  <a href="https://github.com/longbridge/gpui-kit">GPUI Kit</a>.
</p>

<p align="center">
  <a href="https://github.com/valb-mig/corvo/actions/workflows/check.yml"><img src="https://github.com/valb-mig/corvo/actions/workflows/check.yml/badge.svg" alt="check"></a>
</p>

---

corvo opens a **workspace**: a set of project folders linked side by side, with one of them in
front. Each workspace gets five windows that share the same projects: a home that maps them, the
code, git, a chat with coding agents, and a terminal.

## Windows

### Home

- Every linked project drawn as a graph of cards: folders with their size and path, files grouped
  in piles when a folder holds many of them, changed files in sight.
- Each project profiled at a glance: languages, stack badges, framework (Laravel, Next.js, Django,
  Rails, Tauri, and more), containers and packages.
- `Ctrl+K` finds files across every project, to show on the graph or open.
- Drag to pick cards, hold `Space` to move the view; cards and camera glide instead of jumping.

### Code

- Editor with tabs, breadcrumbs, a file tree and the active file's outline nested under its row.
- Language servers per linked project: completion, hover and go to definition (`F12`). Servers
  start on demand, stop a minute after their last file closes and, under systemd, run inside a
  memory cap.
- Syntax from tree-sitter, justfiles included.
- Make, rename (`F2`) and trash (`Delete`) files; find in a file and search the project
  (`Ctrl+Shift+F`).
- Git changes shown in the gutter, the tree, the tabs and the home.

### Git

Git only, over the `git` command; no forge account needed.

| Screen     | Key     | What it does                                                    |
| ---------- | ------- | --------------------------------------------------------------- |
| Changes    | `Alt+1` | Stage by file, hunk or line, and commit                         |
| History    | `Alt+2` | Log with the graph of branches                                  |
| Branches   | `Alt+3` | Branches and tags, each compared to a base as a pull request is |
| Stash      | `Alt+4` | Stashes                                                         |
| Worktrees  | `Alt+5` | Worktrees, with the agents working in each                      |
| Conflicts  | `Alt+6` | Resolve conflicts in place                                      |

`Alt+Up` and `Alt+Down` move between the repositories of the workspace.

### Chat

Talks to coding agents over the [Agent Client Protocol](https://agentclientprotocol.com). Only
the agents installed show in the picker.

| Agent       | How corvo starts it                              | Needs                                    |
| ----------- | ------------------------------------------------ | ---------------------------------------- |
| Claude Code | `npx @agentclientprotocol/claude-agent-acp`      | Node with npx, Claude Code logged in     |
| opencode    | `opencode acp`                                   | `curl -fsSL https://opencode.ai/install \| bash` |
| Gemini CLI  | `gemini --experimental-acp`                      | `npm i -g @google/gemini-cli`            |
| Codex       | `npx @zed-industries/codex-acp`                  | Node with npx, Codex logged in           |

- Send images: pasted, dropped or picked.
- Each chat keeps its own draft on disk; messages sent while the agent works wait in a queue.
- Model, effort and mode pickers, when the agent offers them.
- Steps fold under a line that tells what they did; background commands keep running between
  turns.

### Terminal

- A shell on a pseudoterminal, read by alacritty's emulator.
- The scripts of every linked project listed under it, ready to run: justfile recipes,
  `package.json` and `composer.json` scripts, Makefile targets.

## Install

### Requirements

- Rust 1.99, pinned in [`rust-toolchain.toml`](rust-toolchain.toml). rustup and CI use it; Arch's
  own `rust` package has no rustup and ignores the file, so the pin follows the version pacman ships
- Vulkan drivers
- Wayland or X11 development libraries
- `git`
- [`just`](https://github.com/casey/just), for the recipes below (optional)

The first build fetches a pinned commit of `tree-sitter-just` over the network (see
[ADR-002](ADR.md)).

### Run from source

```sh
just dev      # or: cargo run
```

### Install for the user

```sh
just install
```

Builds a release binary into `~/.local/bin/corvo`, plus the icon and a desktop entry, so the
launcher and Wayland find it by its app id.

Opened from a launcher or a dock, with no terminal, corvo takes the environment of your login
shell (`$SHELL -l -i`), so it finds the agents, language servers and tools that your shell's files
put on `PATH`, as a terminal does. Set `CORVO_NO_SHELL_ENV=1` to keep the environment it was
started with.

### Language servers

Optional. corvo lists the ones it can't find under an alert, each with a way to install it.

| Language              | Server                         | Install hint                              |
| --------------------- | ------------------------------ | ----------------------------------------- |
| Rust                  | `rust-analyzer`                | `sudo pacman -S rust-analyzer`            |
| PHP                   | `phpactor`                     | GitHub releases                           |
| Java                  | `jdtls`                        | `yay -S jdtls`                            |
| Kotlin                | `kotlin-lsp`                   | GitHub releases                           |
| Python                | `pyright-langserver`           | `npm i -g pyright`                        |
| JavaScript/TypeScript | `tsc --lsp`                    | `npm i -g typescript`                     |
| TOML                  | `taplo`                        | `sudo pacman -S taplo-cli`                |
| JSON, HTML, CSS       | `vscode-*-language-server`     | `npm i -g vscode-langservers-extracted`   |
| Bash                  | `bash-language-server`         | `npm i -g bash-language-server`           |
| YAML                  | `yaml-language-server`         | `npm i -g yaml-language-server`           |

## Keys

| Keys                                | Action                                                   |
| ----------------------------------- | -------------------------------------------------------- |
| `Ctrl+Shift+E`                      | Code window                                              |
| `Ctrl+Shift+G`                      | Git window                                               |
| `Ctrl+Shift+C`                      | Chat window                                              |
| `Ctrl+Shift+J`                      | Terminal window                                          |
| `Ctrl+K`                            | Palette of the window in front                           |
| `Ctrl+Shift+P`                      | corvo's palette: workspaces, projects, windows, commands |
| `Ctrl+B`                            | Toggle the side panel                                    |
| `Ctrl+Shift+F`                      | Search the project's files                               |
| `Ctrl+S`                            | Save                                                     |
| `Ctrl+Z` / `Ctrl+Y`                 | Undo / redo                                              |
| `Ctrl+Space`                        | Completion                                               |
| `F12`                               | Go to definition                                         |
| `Ctrl+Shift+Plus` / `Minus`         | Code font a pixel bigger / smaller                       |
| `F5` / `Ctrl+Shift+F5` / `Shift+F5` | Debug corvo: start / rebuild and restart / stop          |
| `Escape`                            | Dismiss                                                  |

On the list of workspaces: `Ctrl+N` makes one, `F2` renames, `Delete` removes.

## Where corvo keeps things

Under `$XDG_CONFIG_HOME/corvo`, or `~/.config/corvo`:

| Path              | What                                     |
| ----------------- | ---------------------------------------- |
| `workspaces.json` | Workspaces and their linked projects     |
| `settings.json`   | Settings, such as the code font size     |
| `agents.json`     | What each agent offers, kept between runs |
| `chats/`          | Chats, drafts and their images           |

`CORVO_CONFIG_DIR` puts all of it in another folder.

## Development

```sh
just check    # rustfmt, clippy with -D warnings, and the tests
just sweep    # drop build artifacts untouched for two weeks (needs cargo-sweep)
```

The `just` recipes clean `target/` on their own when `rustc` changes. CI runs `rustfmt --check`
and `just check` on every push to `main` and every pull request. Clippy's lints are denied in the
workspace manifest too, so a bare `cargo clippy` holds the same line; rustc's own warnings stay
warnings while working, and only `just check` denies them.

Dependencies build optimized and keep only line tables for debug info: enough to follow a backtrace
through them without weighing on every link. CI builds once and throws the build away, so it turns
off incremental state and debug info.

Justfiles are highlighted with `tree-sitter-just`'s own queries, in `crates/ui/src/editor/just/`,
with its captures renamed to the ones gpui-component's themes colour. A capture with no colour
falls back to its first word only: `constant.builtin.boolean` would be a constant, not a boolean.
Recipe bodies and backticks are highlighted as bash: `just` runs them with `sh` unless the
justfile sets another shell. A recipe with a shebang of its own is left as it is.

### Debugging corvo in corvo

With corvo's own repository in front, or a worktree of it, `F5` (or **Debug** in the status bar,
or `Ctrl+Shift+P`) builds it with `cargo build -p corvo` into that checkout's `target/` and opens
the build in a second corvo. The build and what the second corvo prints show in a terminal named
`corvo debug`; the status bar tells whether it builds, runs, failed to build or crashed, and a
click on it opens that terminal. `Ctrl+Shift+F5` rebuilds and restarts it, `Shift+F5` stops it,
and closing the first corvo or its workspace stops it too.

The second corvo has an orange status bar and a `debug` badge in its title bar. It keeps its things
in `corvo-debug/`, beside `corvo/`, so it opens the same workspaces without the locks of the first
one and leaves its chats alone: its `workspaces.json` and `settings.json` start as copies of the
first one's, and its chats start empty.

### Crates

Ports and adapters: `domain` holds the model and the ports, the other crates adapt the outside
world to them, and `corvo` puts it all together.

| Crate             | Role                                                   |
| ----------------- | ------------------------------------------------------ |
| `crates/domain`   | Domain objects and ports, no UI or framework code      |
| `crates/fs`       | Local file system adapter for the `Fs` port            |
| `crates/git`      | Git adapter for the `Git` port, over the `git` command |
| `crates/lsp`      | Language server client: processes, JSON-RPC, protocol  |
| `crates/agent`    | Agent client over ACP: processes, JSON-RPC, sessions   |
| `crates/syntax`   | Code outline from tree-sitter for the `Syntax` port    |
| `crates/terminal` | Terminal: shell on a pseudoterminal, emulator, keys    |
| `crates/ui`       | Components and widgets over GPUI Kit                   |
| `crates/corvo`    | The application: composition and panes                 |

Architecture decisions live in [ADR.md](ADR.md).

## License

[MIT](LICENSE)
