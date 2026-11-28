# Keys

| Key            | Command                                   | Scope  |
| -------------- | ----------------------------------------- | ------ |
| `ctrl-s`       | Save                                      | global |
| `ctrl-z`       | Undo                                      | editor |
| `ctrl-y`       | Redo                                      | editor |
| `ctrl-space`   | Show completions                          | editor |
| `f12`          | Go to definition                          | editor |
| `ctrl-shift-e` | Open the code                             | global |
| `ctrl-shift-g` | Open or close the git window              | global |
| `ctrl-shift-c` | Open or close the chat window             | global |
| `ctrl-shift-j` | Open or close the terminal window         | global |
| `ctrl-k`       | Open or close the window's palette, or on the home the search of the projects' files | global |
| `ctrl-enter`   | In the home's palette, open the file in the code | palette |
| `escape`       | Close the palette, or put the window away | global |
| `ctrl-b`       | Open or close the window's panel          | global |
| `alt-1`…`alt-6` | Show a screen of the git window          | global |
| `alt-up` / `alt-down` | Show the repository above or below in the git window | global |
| `ctrl-enter`   | Commit what is staged                     | git    |
| `space` (held) | Drag to move the graph instead of picking | home   |
| `up` / `down`  | Pick the workspace above or below         | list   |
| `enter`        | Open the workspace picked                 | list   |
| `delete`       | Remove the workspace picked (asks first)  | list   |
| `f2`           | Rename the workspace picked               | list   |
| `ctrl-n`       | Put the cursor in the new workspace field | list   |

`ctrl-click` also goes to definition. Bindings live in `corvo_domain::keymap::Keymap` and reach GPUI through `corvo_ui::keys`.
