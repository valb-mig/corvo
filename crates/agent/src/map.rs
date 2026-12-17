use agent_client_protocol_schema::v1::{
    AvailableCommand, AvailableCommandInput, ContentBlock, Error, Meta, PermissionOption,
    PermissionOptionKind, SessionConfigKind, SessionConfigOption, SessionConfigOptionCategory,
    SessionConfigSelectOptions, SessionModeState, StopReason, ToolCall, ToolCallContent,
    ToolCallStatus, ToolCallUpdateFields, ToolKind,
};
use corvo_domain::{Answer, Choice, Command, Diff, End, Options, Pick, Status, Step, StepKind};
use serde_json::Value;

pub const MODE: &str = "\u{0}mode";
pub const PLAN: &str = "plan";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Patch {
    pub kind: Option<StepKind>,
    pub title: Option<String>,
    pub status: Option<Status>,
    pub target: Option<String>,
    pub diffs: Option<Vec<Diff>>,
    pub output: Option<String>,
    pub printed: Option<String>,
    pub background: Option<bool>,
}

impl Patch {
    pub fn apply(&self, step: &mut Step) {
        if let Some(kind) = self.kind {
            step.set_kind(kind);
        }
        if let Some(title) = &self.title {
            step.set_title(title.clone());
        }
        if let Some(status) = self.status {
            step.set_status(status);
        }
        if let Some(target) = &self.target {
            step.set_target(Some(target.clone()));
        }
        if let Some(diffs) = &self.diffs {
            step.set_diffs(diffs.clone());
        }
        if let Some(output) = &self.output {
            step.set_output(output.clone());
        }
        if let Some(printed) = &self.printed {
            step.set_output(format!("{}{printed}", step.output()));
        }
        if let Some(background) = self.background {
            step.set_background(background && step.kind() == StepKind::Run);
        }
    }

    pub fn step(&self, id: &str) -> Step {
        let mut step = Step::new(id, StepKind::Other, "");
        self.apply(&mut step);
        step
    }
}

pub fn call(call: &ToolCall) -> Patch {
    let meta = call.meta.as_ref();
    Patch {
        kind: Some(kind(&call.kind)),
        title: Some(call.title.clone()),
        status: Some(status(&call.status)),
        target: target(
            call.locations.first().map(|at| &at.path),
            call.raw_input.as_ref(),
        ),
        diffs: Some(diffs(&call.content)),
        output: Some(output(&call.content, call.raw_output.as_ref())),
        printed: printed(meta),
        background: background(call.raw_input.as_ref(), meta),
    }
}

pub fn update(fields: &ToolCallUpdateFields, meta: Option<&Meta>) -> Patch {
    let diffs = fields.content.as_deref().map(diffs);
    let output = fields
        .content
        .as_deref()
        .map(|content| output(content, fields.raw_output.as_ref()))
        .filter(|text| !text.is_empty());
    Patch {
        kind: fields.kind.as_ref().map(kind),
        title: fields.title.clone(),
        status: fields.status.as_ref().map(status),
        target: target(
            fields
                .locations
                .as_ref()
                .and_then(|locations| locations.first())
                .map(|at| &at.path),
            fields.raw_input.as_ref(),
        ),
        diffs: diffs.filter(|diffs| !diffs.is_empty()),
        output,
        printed: printed(meta),
        background: background(fields.raw_input.as_ref(), meta),
    }
}

fn kind(kind: &ToolKind) -> StepKind {
    match kind {
        ToolKind::Read => StepKind::Read,
        ToolKind::Edit => StepKind::Edit,
        ToolKind::Delete => StepKind::Delete,
        ToolKind::Move => StepKind::Move,
        ToolKind::Search => StepKind::Search,
        ToolKind::Execute => StepKind::Run,
        ToolKind::Think => StepKind::Think,
        ToolKind::Fetch => StepKind::Fetch,
        _ => StepKind::Other,
    }
}

fn status(status: &ToolCallStatus) -> Status {
    match status {
        ToolCallStatus::Pending => Status::Pending,
        ToolCallStatus::InProgress => Status::Running,
        ToolCallStatus::Completed => Status::Done,
        _ => Status::Failed,
    }
}

fn target(path: Option<&std::path::PathBuf>, input: Option<&Value>) -> Option<String> {
    if let Some(path) = path {
        return Some(path.display().to_string());
    }
    let input = input?;
    ["command", "file_path", "path", "pattern", "url"]
        .iter()
        .find_map(|key| input.get(key))
        .and_then(|value| match value {
            Value::String(text) => Some(text.clone()),
            Value::Array(parts) => Some(
                parts
                    .iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(" "),
            ),
            _ => None,
        })
}

fn printed(meta: Option<&Meta>) -> Option<String> {
    meta?
        .get("terminal_output")?
        .get("data")?
        .as_str()
        .map(str::to_owned)
}

fn background(input: Option<&Value>, meta: Option<&Meta>) -> Option<bool> {
    if meta.is_some_and(|meta| meta.contains_key("terminal_exit")) {
        return Some(false);
    }
    input?
        .get("run_in_background")?
        .as_bool()
        .filter(|asked| *asked)
}

fn diffs(content: &[ToolCallContent]) -> Vec<Diff> {
    content
        .iter()
        .filter_map(|item| match item {
            ToolCallContent::Diff(diff) => Some(Diff {
                path: diff.path.clone(),
                old: diff.old_text.clone(),
                new: diff.new_text.clone(),
            }),
            _ => None,
        })
        .collect()
}

fn output(content: &[ToolCallContent], raw: Option<&Value>) -> String {
    let text: Vec<&str> = content
        .iter()
        .filter_map(|item| match item {
            ToolCallContent::Content(content) => match &content.content {
                ContentBlock::Text(text) => Some(text.text.as_str()),
                _ => None,
            },
            _ => None,
        })
        .collect();
    if !text.is_empty() {
        return text.join("\n");
    }
    match raw {
        Some(Value::String(text)) => text.clone(),
        _ => String::new(),
    }
}

pub fn options(config: &[SessionConfigOption], modes: Option<&SessionModeState>) -> Options {
    let mut options = Options::default();
    for option in config {
        let SessionConfigKind::Select(select) = &option.kind else {
            continue;
        };
        let values = match &select.options {
            SessionConfigSelectOptions::Ungrouped(values) => values.iter().collect::<Vec<_>>(),
            SessionConfigSelectOptions::Grouped(groups) => {
                groups.iter().flat_map(|group| &group.options).collect()
            }
            _ => continue,
        };
        let choice = Choice {
            id: option.id.0.to_string(),
            current: select.current_value.0.to_string(),
            values: values
                .into_iter()
                .map(|value| Pick {
                    id: value.value.0.to_string(),
                    name: value.name.clone(),
                    description: value.description.clone(),
                })
                .collect(),
        };
        let slot = match &option.category {
            Some(SessionConfigOptionCategory::Model) => &mut options.model,
            Some(SessionConfigOptionCategory::ThoughtLevel) => &mut options.effort,
            Some(SessionConfigOptionCategory::Mode) => &mut options.mode,
            _ => continue,
        };
        if slot.is_none() {
            *slot = Some(choice);
        }
    }
    if options.mode.is_none()
        && let Some(modes) = modes
        && !modes.available_modes.is_empty()
    {
        options.mode = Some(Choice {
            id: MODE.to_owned(),
            current: modes.current_mode_id.0.to_string(),
            values: modes
                .available_modes
                .iter()
                .map(|mode| Pick {
                    id: mode.id.0.to_string(),
                    name: mode.name.clone(),
                    description: mode.description.clone(),
                })
                .collect(),
        });
    }
    options
}

pub fn plan(options: &Options) -> Option<String> {
    let mode = options.mode.as_ref()?;
    (mode.current != PLAN && mode.values.iter().any(|pick| pick.id == PLAN))
        .then(|| mode.id.clone())
}

pub fn commands(available: &[AvailableCommand]) -> Vec<Command> {
    available
        .iter()
        .map(|command| Command {
            name: command.name.clone(),
            description: command.description.clone(),
            hint: match &command.input {
                Some(AvailableCommandInput::Unstructured(input)) => Some(input.hint.clone()),
                _ => None,
            },
        })
        .collect()
}

pub fn answers(options: &[PermissionOption]) -> Vec<Answer> {
    options
        .iter()
        .map(|option| Answer {
            id: option.option_id.0.to_string(),
            name: option.name.clone(),
            allow: matches!(
                option.kind,
                PermissionOptionKind::AllowOnce | PermissionOptionKind::AllowAlways
            ),
        })
        .collect()
}

pub fn end(reason: &StopReason) -> End {
    match reason {
        StopReason::EndTurn => End::Done,
        StopReason::Cancelled => End::Stopped,
        StopReason::MaxTokens => End::Failed("the reply hit the token limit".to_owned()),
        StopReason::MaxTurnRequests => End::Failed("the turn hit its step limit".to_owned()),
        StopReason::Refusal => End::Failed("the agent refused".to_owned()),
        _ => End::Done,
    }
}

pub fn why(err: &Error) -> String {
    let said = if err.message.is_empty() {
        err.code.to_string()
    } else {
        err.message.clone()
    };
    let data = match &err.data {
        None | Some(Value::Null) => return said,
        Some(Value::String(text)) => text.clone(),
        Some(data) => data.to_string(),
    };
    format!("{said}: {data}")
}
