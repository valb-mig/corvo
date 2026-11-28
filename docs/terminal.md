# Terminal

The terminal window (`ctrl-shift-j`, or the terminal button of the status bar) takes turns with the code, the chats and git over the home. It holds the screen of the terminal picked; its panel, floating on the right (`ctrl-b` or the bar's button), lists the terminals of the workspace, each with its name and what runs in it (`Running cargo`, a green dot beside it) or the folder it is in, and a **+** for a new one. Opened with none, a terminal starts in the project in front. A click on a terminal shows it; right click it, or hover for its **×**, to **Rename** or **Close** it, which hangs up on its shell. A terminal goes when its shell ends (`exit`, `ctrl-d`). The window's palette finds a terminal by its name, starts a new one, or runs a script.

Each terminal runs the dev's shell (`$SHELL`) on a pseudoterminal, read by the emulator of [Alacritty](https://github.com/alacritty/alacritty) (`alacritty_terminal`, Apache-2.0), so colors, full screen programs (vim, less, htop) and the shell's own line editing work as in any terminal. The keys go to the program, but the window's own (`Esc`, `ctrl-k`, `ctrl-b`, `ctrl-s`, `ctrl-shift-…`) keep their place: `Esc` puts the window away. `Tab` and `ctrl-c` go to the program too. A drag picks text, a double click a word, a triple click lines, and what is picked is copied as the mouse lets go; `ctrl-shift-v` or `shift-insert` pastes. The wheel goes back through what scrolled off the top, ten thousand lines, and typing brings the screen back down; in a full screen program it sends the arrows.

**Scripts** in the status bar lists the scripts at the root of the project in front, under the file each comes from, and a click runs one in a terminal of its own, named after it, the terminal window coming over the home to show it. The command is typed in the shell once it is ready, so the terminal stays after the script ends, with the script in its history. The scripts come from:

| File                                  | Each                                  | Runs with                                                                               |
| ------------------------------------- | ------------------------------------- | --------------------------------------------------------------------------------------- |
| `justfile`, `Justfile`, `.justfile`   | recipe, but private ones              | `just <recipe>`                                                                         |
| `package.json`                        | script, but `pre`/`post` hooks        | `pnpm`, `yarn`, `bun` or `npm run <script>`, by the lock file, then by `packageManager` |
| `composer.json`                       | script, but composer events           | `composer run <script>`                                                                 |
| `Makefile`, `makefile`, `GNUmakefile` | target, but special ones and patterns | `make <target>`                                                                         |

Beside each, what it does: the comment above a recipe, a `## comment` after a target, composer's `scripts-descriptions`, or else what it runs. A recipe that needs arguments is typed without running, for the dev to finish. The list is read when the project in front changes, when files change on disk, and each time it opens.

Leaving the workspace or closing the window while a terminal runs something other than its shell asks first, naming what runs where; leaving stops it.
