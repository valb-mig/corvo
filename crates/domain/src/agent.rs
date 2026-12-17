#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentSpec {
    id: String,
    name: String,
    program: String,
    args: Vec<String>,
    needs: Option<String>,
    install: String,
}

impl AgentSpec {
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        program: impl Into<String>,
        args: &[&str],
        install: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            program: program.into(),
            args: args.iter().map(|arg| (*arg).to_owned()).collect(),
            needs: None,
            install: install.into(),
        }
    }

    pub fn needs(mut self, program: impl Into<String>) -> Self {
        self.needs = Some(program.into());
        self
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn program(&self) -> &str {
        &self.program
    }

    pub fn args(&self) -> &[String] {
        &self.args
    }

    pub fn needed(&self) -> Option<&str> {
        self.needs.as_deref()
    }

    pub fn install(&self) -> &str {
        &self.install
    }
}

pub fn agents() -> Vec<AgentSpec> {
    vec![
        AgentSpec::new(
            "claude",
            "Claude Code",
            "npx",
            &[
                "--prefer-offline",
                "-y",
                "@agentclientprotocol/claude-agent-acp",
            ],
            "Node with npx, and Claude Code logged in",
        )
        .needs("claude"),
        AgentSpec::new(
            "opencode",
            "opencode",
            "opencode",
            &["acp"],
            "curl -fsSL https://opencode.ai/install | bash",
        ),
        AgentSpec::new(
            "gemini",
            "Gemini CLI",
            "gemini",
            &["--experimental-acp"],
            "npm i -g @google/gemini-cli",
        ),
        AgentSpec::new(
            "codex",
            "Codex",
            "npx",
            &["--prefer-offline", "-y", "@zed-industries/codex-acp"],
            "Node with npx, and Codex logged in",
        )
        .needs("codex"),
    ]
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    pub model: Option<Choice>,
    pub effort: Option<Choice>,
    pub mode: Option<Choice>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub id: String,
    pub current: String,
    pub values: Vec<Pick>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pick {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Command {
    pub name: String,
    pub description: String,
    pub hint: Option<String>,
}

impl Choice {
    pub fn current(&self) -> Option<&Pick> {
        self.values.iter().find(|pick| pick.id == self.current)
    }

    pub fn name(&self) -> &str {
        self.current().map_or(&self.current, |pick| &pick.name)
    }
}

impl Pick {
    pub fn is_risky(&self) -> bool {
        let words = format!("{} {}", self.id, self.name).to_lowercase();
        [
            "bypass",
            "yolo",
            "full access",
            "full-access",
            "dangerous",
            "skip permissions",
        ]
        .iter()
        .any(|word| words.contains(word))
    }
}
