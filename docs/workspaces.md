# Workspaces

corvo opens on the list of workspaces. A workspace links any number of project folders, none required.

The workspaces stand down the left, each with how many projects it links and the logos of the three languages with the most files across them; the field at the bottom adds one. A click or `↑`/`↓` picks a workspace and shows it on the right; `Enter`, its **Open** or a double click opens it. The one picked last is picked again the next time the list comes up, and with none yet the cursor waits in the field.

On the right, the workspace picked shows its projects, two to a row, each card with its folder, its stack badge, the share of each language in a bar and a legend, its branch with how many files changed in its repository, and how many files of code were counted, with a `+` when the project is too big to look all over (the count stops after 8000 entries, as the status bar's does). The line under the name sums them up: the projects, their stacks, and the files changed. A click on a card, which says so while the mouse is on it, opens the workspace with only that project on its home, isolated. The last card links a folder. A project whose folder is gone says so, with **Locate…** to point it at where it went (it keeps its place among the others) and **Unlink**.

The stack badge is the project's marker (see [Home](home.md)); a project with none of its own, as a monorepo, gets one badge for each folder right under it that has one (`engine/ Python`, `web/ Node`). The languages are counted in the background, as the status bar counts them, for every project when the list comes up, and kept while the window is open, so going back to the list counts nothing again; the branches are read again for the workspace picked each time it is picked.

**Rename**, `F2` or a double click on the name turns it into a field: `Enter` or clicking away keeps it, `Escape` leaves it as it was, and a blank name changes nothing. **Remove** or `Delete` asks first, telling how many chats go with the workspace; `Enter` or **Remove** removes it, `Escape` or **Cancel** keeps it. The project folders are never touched.

Workspaces are saved to `$XDG_CONFIG_HOME/corvo/workspaces.json` (`~/.config/corvo/workspaces.json` by default), each with how its home was left (see [Home](home.md)), along with the one picked last on the list.
