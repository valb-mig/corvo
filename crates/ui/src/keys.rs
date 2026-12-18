use std::rc::Rc;

use corvo_domain::keymap::{Binding, Command, Keymap, Scope};
use gpui_kit::base::actions::Confirm;
use gpui_kit::component::input::{GoToDefinition, Paste, Redo, ShowCompletions, Undo};
use gpui_kit::{Action, App, KeyBinding, KeyBindingContextPredicate, actions};

actions!(
    corvo,
    [
        Save,
        ShowCode,
        ShowGit,
        ShowChat,
        ShowTerminal,
        OpenPalette,
        OpenCommands,
        GrowCode,
        ShrinkCode,
        Dismiss,
        TogglePanel,
        PickPrevious,
        PickNext,
        OpenPicked,
        RemovePicked,
        RenamePicked,
        NewWorkspace,
        FindInFiles,
        GitChanges,
        GitHistory,
        GitBranches,
        GitStash,
        GitWorktrees,
        GitConflicts,
        GitPreviousRepo,
        GitNextRepo,
        StartDebug,
        RestartDebug,
        StopDebug,
        EditQueued,
        DropCommand
    ]
);

pub const QUEUE: &str = "AgentQueue";

pub const COMMANDS: &str = "AgentCommands";

pub const PICKED: &str = "AgentCommand";

pub const WORKSPACES: &str = "Workspaces";

pub fn bind(keymap: &Keymap, cx: &mut App) {
    let mut bindings: Vec<_> = keymap
        .bindings()
        .iter()
        .filter_map(|b| binding(b, cx))
        .collect();
    bindings.push(KeyBinding::new(
        "up",
        EditQueued,
        Some(&format!("{QUEUE} > Input")),
    ));
    let menu = format!("{COMMANDS} > Input");
    bindings.push(KeyBinding::new("up", PickPrevious, Some(&menu)));
    bindings.push(KeyBinding::new("down", PickNext, Some(&menu)));
    bindings.push(KeyBinding::new("tab", OpenPicked, Some(&menu)));
    bindings.push(KeyBinding::new("enter", OpenPicked, Some(&menu)));
    bindings.push(KeyBinding::new("escape", Dismiss, Some(&menu)));
    bindings.push(KeyBinding::new(
        "backspace",
        DropCommand,
        Some(&format!("{PICKED} > Input")),
    ));
    bindings.push(KeyBinding::new(
        "ctrl-enter",
        Confirm { secondary: true },
        Some("Command"),
    ));
    bindings.push(KeyBinding::new("shift-insert", Paste, Some("Input")));
    cx.bind_keys(bindings);
}

fn binding(b: &Binding, cx: &App) -> Option<KeyBinding> {
    let context = context(b.scope())
        .and_then(|ctx| KeyBindingContextPredicate::parse(ctx).ok())
        .map(Rc::new);
    KeyBinding::load(b.chord(), action(b.command()), context, false, None, cx).ok()
}

fn action(command: Command) -> Box<dyn Action> {
    match command {
        Command::Save => Box::new(Save),
        Command::Undo => Box::new(Undo),
        Command::Redo => Box::new(Redo),
        Command::Complete => Box::new(ShowCompletions),
        Command::Definition => Box::new(GoToDefinition),
        Command::ShowCode => Box::new(ShowCode),
        Command::ShowGit => Box::new(ShowGit),
        Command::ShowChat => Box::new(ShowChat),
        Command::ShowTerminal => Box::new(ShowTerminal),
        Command::OpenPalette => Box::new(OpenPalette),
        Command::OpenCommands => Box::new(OpenCommands),
        Command::GrowCode => Box::new(GrowCode),
        Command::ShrinkCode => Box::new(ShrinkCode),
        Command::Dismiss => Box::new(Dismiss),
        Command::TogglePanel => Box::new(TogglePanel),
        Command::PickPrevious => Box::new(PickPrevious),
        Command::PickNext => Box::new(PickNext),
        Command::OpenPicked => Box::new(OpenPicked),
        Command::RemovePicked => Box::new(RemovePicked),
        Command::RenamePicked => Box::new(RenamePicked),
        Command::NewWorkspace => Box::new(NewWorkspace),
        Command::FindInFiles => Box::new(FindInFiles),
        Command::GitChanges => Box::new(GitChanges),
        Command::GitHistory => Box::new(GitHistory),
        Command::GitBranches => Box::new(GitBranches),
        Command::GitStash => Box::new(GitStash),
        Command::GitWorktrees => Box::new(GitWorktrees),
        Command::GitConflicts => Box::new(GitConflicts),
        Command::GitPreviousRepo => Box::new(GitPreviousRepo),
        Command::GitNextRepo => Box::new(GitNextRepo),
        Command::StartDebug => Box::new(StartDebug),
        Command::RestartDebug => Box::new(RestartDebug),
        Command::StopDebug => Box::new(StopDebug),
    }
}

fn context(scope: Scope) -> Option<&'static str> {
    match scope {
        Scope::Global => None,
        Scope::Editor => Some("Input && mode == editor"),
        Scope::Tree => Some(gpui_kit::base::tree_key_context()),
        Scope::Workspaces => Some(WORKSPACES),
    }
}
