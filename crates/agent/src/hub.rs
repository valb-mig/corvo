use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};

use agent_client_protocol_schema::v1::{
    AgentCapabilities, Error, ErrorCode, ForkSessionResponse, InitializeResponse,
    LoadSessionResponse, NewSessionResponse, PromptResponse, RequestPermissionRequest,
    SessionNotification, SessionUpdate, SetSessionConfigOptionResponse,
};
use base64::Engine as _;
use corvo_domain::{AgentSpec, Ask, Command, End, Message, Options, image_mime};
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::conn::{Conn, Incoming, lock};
use crate::map::{self, MODE, Patch};

const LOG_LIMIT: u64 = 4 << 20;

#[derive(Debug)]
pub enum Event {
    Ready {
        chat: u64,
        session: String,
        options: Options,
    },
    Options {
        chat: u64,
        options: Options,
    },
    Mode {
        chat: u64,
        current: String,
    },
    Text {
        chat: u64,
        text: String,
    },
    Thinking {
        chat: u64,
    },
    Step {
        chat: u64,
        id: String,
        patch: Patch,
    },
    Ask {
        chat: u64,
        id: String,
        patch: Patch,
        ask: Ask,
    },
    Ended {
        chat: u64,
        end: End,
    },
    Idle {
        chat: u64,
    },
    Commands {
        chat: u64,
        commands: Vec<Command>,
    },
    Missing {
        agent: String,
        hint: String,
    },
    Exited {
        agent: String,
        chats: Vec<u64>,
    },
    Notice(String),
}

pub struct Hub {
    specs: Vec<AgentSpec>,
    shared: Arc<Shared>,
}

struct Shared {
    events: UnboundedSender<Event>,
    state: Mutex<State>,
    hide: Vec<String>,
}

#[derive(Default)]
struct State {
    agents: HashMap<String, Running>,
    sessions: HashMap<u64, Session>,
    asks: HashMap<u64, Waiting>,
    next_ask: u64,
}

type Then = Box<dyn FnOnce(&Arc<Shared>, &Arc<Conn>, bool) + Send>;

struct Running {
    conn: Arc<Conn>,
    load: Option<bool>,
    images: bool,
    fork: bool,
    queue: Vec<Then>,
}

struct Session {
    agent: String,
    id: Option<String>,
    cwd: PathBuf,
    loading: bool,
    context: Option<String>,
    queued: Vec<Message>,
    plan: bool,
}

struct Waiting {
    agent: String,
    chat: u64,
    rpc: Value,
}

impl Hub {
    pub fn new(specs: Vec<AgentSpec>) -> (Self, UnboundedReceiver<Event>) {
        Self::hiding(specs, &[])
    }

    pub fn hiding(specs: Vec<AgentSpec>, vars: &[&str]) -> (Self, UnboundedReceiver<Event>) {
        let (events, rx) = unbounded();
        let shared = Arc::new(Shared {
            events,
            state: Mutex::new(State::default()),
            hide: vars.iter().map(|var| (*var).to_owned()).collect(),
        });
        (Self { specs, shared }, rx)
    }

    pub fn specs(&self) -> &[AgentSpec] {
        &self.specs
    }

    pub fn spec(&self, id: &str) -> Option<&AgentSpec> {
        self.specs.iter().find(|spec| spec.id() == id)
    }

    pub fn available(&self, id: &str) -> bool {
        self.spec(id).is_some_and(|spec| {
            find(spec.program()).is_some() && spec.needed().is_none_or(|own| find(own).is_some())
        })
    }

    pub fn warm(&self, agent: &str, cwd: &Path) {
        if let Some(spec) = self.spec(agent).cloned()
            && self.available(agent)
        {
            self.shared.when_ready(&spec, cwd, |_, _, _| {});
        }
    }

    pub fn log(&self, agent: &str) -> PathBuf {
        log(agent)
    }

    pub fn is_open(&self, chat: u64) -> bool {
        lock(&self.shared.state).sessions.contains_key(&chat)
    }

    pub fn open(
        &self,
        chat: u64,
        agent: &str,
        project: &Path,
        resume: Option<&str>,
        context: Option<String>,
    ) {
        let Some(spec) = self.begin(chat, agent, project, context, false) else {
            return;
        };
        let cwd = project.to_path_buf();
        let resume = resume.map(str::to_owned);
        self.shared
            .when_ready(&spec, project, move |shared, conn, load| {
                shared.start(chat, conn, load, cwd, resume);
            });
    }

    pub fn aside(
        &self,
        chat: u64,
        agent: &str,
        project: &Path,
        from: Option<&str>,
        context: Option<String>,
    ) {
        let Some(spec) = self.begin(chat, agent, project, context, true) else {
            return;
        };
        let cwd = project.to_path_buf();
        let from = from.map(str::to_owned);
        self.shared
            .when_ready(&spec, project, move |shared, conn, _| {
                shared.fork(chat, conn, cwd, from);
            });
    }

    fn begin(
        &self,
        chat: u64,
        agent: &str,
        project: &Path,
        context: Option<String>,
        plan: bool,
    ) -> Option<AgentSpec> {
        let Some(spec) = self.spec(agent).cloned() else {
            self.shared
                .emit(Event::Notice(format!("unknown agent {agent}")));
            return None;
        };
        let mut state = lock(&self.shared.state);
        if state
            .sessions
            .get(&chat)
            .is_some_and(|session| session.agent == agent)
        {
            return None;
        }
        state.sessions.insert(
            chat,
            Session {
                agent: agent.to_owned(),
                id: None,
                cwd: project.to_path_buf(),
                loading: false,
                context,
                queued: Vec::new(),
                plan,
            },
        );
        Some(spec)
    }

    pub fn prompt(&self, chat: u64, text: &str) {
        self.send(chat, &Message::new(text, Vec::new()));
    }

    pub fn send(&self, chat: u64, message: &Message) {
        let mut state = lock(&self.shared.state);
        let Some(session) = state.sessions.get_mut(&chat) else {
            drop(state);
            self.shared.emit(Event::Ended {
                chat,
                end: End::Failed("the chat has no session".to_owned()),
            });
            return;
        };
        if session.id.is_none() || session.loading {
            session.queued.push(message.clone());
            return;
        }
        let context = session.context.take();
        let id = session.id.clone().unwrap_or_default();
        let agent = session.agent.clone();
        let running = state
            .agents
            .get(&agent)
            .map(|running| (running.conn.clone(), running.images));
        drop(state);
        if let Some((conn, images)) = running {
            let prompt = self.shared.prompt(context, message, images);
            self.shared.send(chat, &conn, &id, prompt);
        }
    }

    pub fn cancel(&self, chat: u64) {
        let mut state = lock(&self.shared.state);
        let asks: Vec<u64> = state
            .asks
            .iter()
            .filter(|(_, waiting)| waiting.chat == chat)
            .map(|(id, _)| *id)
            .collect();
        let mut answers = Vec::new();
        for id in asks {
            if let Some(waiting) = state.asks.remove(&id)
                && let Some(running) = state.agents.get(&waiting.agent)
            {
                answers.push((running.conn.clone(), waiting.rpc));
            }
        }
        let target = state.sessions.get(&chat).and_then(|session| {
            let conn = state.agents.get(&session.agent)?.conn.clone();
            Some((conn, session.id.clone()?))
        });
        drop(state);
        for (conn, rpc) in answers {
            conn.respond(rpc, Ok(cancelled()));
        }
        if let Some((conn, id)) = target {
            conn.notify("session/cancel", json!({ "sessionId": id }));
        }
    }

    pub fn set(&self, chat: u64, option: &str, value: &str) {
        self.shared.set(chat, option, value, |_| {});
    }

    pub fn answer(&self, ask: u64, option: Option<&str>) {
        let mut state = lock(&self.shared.state);
        let Some(waiting) = state.asks.remove(&ask) else {
            return;
        };
        let conn = state
            .agents
            .get(&waiting.agent)
            .map(|running| running.conn.clone());
        drop(state);
        let outcome = match option {
            Some(option) => json!({ "outcome": { "outcome": "selected", "optionId": option } }),
            None => cancelled(),
        };
        if let Some(conn) = conn {
            conn.respond(waiting.rpc, Ok(outcome));
        }
    }

    pub fn close(&self, chat: u64) {
        let mut state = lock(&self.shared.state);
        state.sessions.remove(&chat);
        state.asks.retain(|_, waiting| waiting.chat != chat);
    }
}

impl Shared {
    fn emit(&self, event: Event) {
        let _ = self.events.unbounded_send(event);
    }

    fn when_ready(
        self: &Arc<Self>,
        spec: &AgentSpec,
        cwd: &Path,
        then: impl FnOnce(&Arc<Shared>, &Arc<Conn>, bool) + Send + 'static,
    ) {
        let mut state = lock(&self.state);
        if let Some(running) = state.agents.get_mut(spec.id()) {
            match running.load {
                Some(load) => {
                    let conn = running.conn.clone();
                    drop(state);
                    then(self, &conn, load);
                }
                None => running.queue.push(Box::new(then)),
            }
            return;
        }
        let conn = match self.spawn(spec, cwd) {
            Ok(conn) => conn,
            Err(err) => {
                let chats: Vec<u64> = state
                    .sessions
                    .iter()
                    .filter(|(_, session)| session.agent == spec.id())
                    .map(|(chat, _)| *chat)
                    .collect();
                state
                    .sessions
                    .retain(|_, session| session.agent != spec.id());
                drop(state);
                if err.kind() == std::io::ErrorKind::NotFound {
                    self.emit(Event::Missing {
                        agent: spec.name().to_owned(),
                        hint: spec.install().to_owned(),
                    });
                }
                for chat in chats {
                    self.emit(Event::Ended {
                        chat,
                        end: End::Failed(format!("{} did not start: {err}", spec.name())),
                    });
                }
                return;
            }
        };
        state.agents.insert(
            spec.id().to_owned(),
            Running {
                conn: conn.clone(),
                load: None,
                images: false,
                fork: false,
                queue: vec![Box::new(then)],
            },
        );
        drop(state);

        let shared = Arc::downgrade(self);
        let agent = spec.id().to_owned();
        let name = spec.name().to_owned();
        conn.call(
            "initialize",
            json!({
                "protocolVersion": 1,
                "clientCapabilities": {
                    "fs": { "readTextFile": false, "writeTextFile": false },
                    "terminal": false,
                    "_meta": { "terminal_output": true },
                },
                "clientInfo": { "name": "corvo", "version": env!("CARGO_PKG_VERSION") },
            }),
            Box::new(move |result| {
                let Some(shared) = shared.upgrade() else {
                    return;
                };
                let parsed = parse::<InitializeResponse>(result);
                match parsed {
                    Ok(hello) => shared.ready(&agent, &hello.agent_capabilities),
                    Err(err) => shared.gone(&agent, Some(format!("{name}: {err}"))),
                }
            }),
        );
    }

    fn spawn(self: &Arc<Self>, spec: &AgentSpec, cwd: &Path) -> std::io::Result<Arc<Conn>> {
        let program = find(spec.program())
            .ok_or_else(|| std::io::Error::from(std::io::ErrorKind::NotFound))?;
        let shared = Arc::downgrade(self);
        let agent = spec.id().to_owned();
        let log = append(&log(spec.id()))
            .map(Stdio::from)
            .unwrap_or_else(|_| Stdio::null());
        Conn::spawn(&program, spec.args(), cwd, &self.hide, log, move |msg| {
            if let Some(shared) = shared.upgrade() {
                shared.incoming(&agent, msg);
            }
        })
    }

    fn ready(self: &Arc<Self>, agent: &str, can: &AgentCapabilities) {
        let mut state = lock(&self.state);
        let Some(running) = state.agents.get_mut(agent) else {
            return;
        };
        running.load = Some(can.load_session);
        running.images = can.prompt_capabilities.image;
        running.fork = can.session_capabilities.fork.is_some();
        let queue = std::mem::take(&mut running.queue);
        let conn = running.conn.clone();
        drop(state);
        for then in queue {
            then(self, &conn, can.load_session);
        }
    }

    fn start(
        self: &Arc<Self>,
        chat: u64,
        conn: &Arc<Conn>,
        load: bool,
        project: PathBuf,
        resume: Option<String>,
    ) {
        let shared = Arc::downgrade(self);
        if let (true, Some(id)) = (load, resume) {
            {
                let mut state = lock(&self.state);
                let Some(session) = state.sessions.get_mut(&chat) else {
                    return;
                };
                session.id = Some(id.clone());
                session.loading = true;
            }
            let retry = conn.clone();
            let cwd = project.clone();
            conn.call(
                "session/load",
                json!({ "sessionId": id, "cwd": project, "mcpServers": [] }),
                Box::new(move |result| {
                    let Some(shared) = shared.upgrade() else {
                        return;
                    };
                    let parsed = parse::<LoadSessionResponse>(result);
                    match parsed {
                        Ok(loaded) => {
                            let options = map::options(
                                &loaded.config_options.unwrap_or_default(),
                                loaded.modes.as_ref(),
                            );
                            shared.started(chat, id, options, true);
                        }
                        Err(_) => shared.start(chat, &retry, false, cwd, None),
                    }
                }),
            );
            return;
        }
        conn.call(
            "session/new",
            json!({ "cwd": project, "mcpServers": [] }),
            Box::new(move |result| {
                let Some(shared) = shared.upgrade() else {
                    return;
                };
                let parsed = parse::<NewSessionResponse>(result);
                match parsed {
                    Ok(new) => {
                        let options = map::options(
                            &new.config_options.unwrap_or_default(),
                            new.modes.as_ref(),
                        );
                        shared.started(chat, new.session_id.0.to_string(), options, false);
                    }
                    Err(err) => shared.failed(chat, err),
                }
            }),
        );
    }

    fn set(
        self: &Arc<Self>,
        chat: u64,
        option: &str,
        value: &str,
        then: impl FnOnce(&Arc<Shared>) + Send + 'static,
    ) {
        let state = lock(&self.state);
        let Some((conn, id)) = state.sessions.get(&chat).and_then(|session| {
            let conn = state.agents.get(&session.agent)?.conn.clone();
            Some((conn, session.id.clone()?))
        }) else {
            return;
        };
        drop(state);
        let shared = Arc::downgrade(self);
        if option == MODE {
            let current = value.to_owned();
            conn.call(
                "session/set_mode",
                json!({ "sessionId": id, "modeId": value }),
                Box::new(move |result| {
                    let Some(shared) = shared.upgrade() else {
                        return;
                    };
                    match result {
                        Ok(_) => shared.emit(Event::Mode { chat, current }),
                        Err(err) => shared.emit(Event::Notice(map::why(&err))),
                    }
                    then(&shared);
                }),
            );
            return;
        }
        conn.call(
            "session/set_config_option",
            json!({ "sessionId": id, "configId": option, "value": value }),
            Box::new(move |result| {
                let Some(shared) = shared.upgrade() else {
                    return;
                };
                let parsed = parse::<SetSessionConfigOptionResponse>(result);
                match parsed {
                    Ok(response) => shared.emit(Event::Options {
                        chat,
                        options: map::options(&response.config_options, None),
                    }),
                    Err(err) => shared.emit(Event::Notice(err)),
                }
                then(&shared);
            }),
        );
    }

    fn fork(self: &Arc<Self>, chat: u64, conn: &Arc<Conn>, project: PathBuf, from: Option<String>) {
        let can = {
            let state = lock(&self.state);
            state
                .sessions
                .get(&chat)
                .and_then(|session| state.agents.get(&session.agent))
                .is_some_and(|running| running.fork)
        };
        let Some(from) = from.filter(|_| can) else {
            self.start(chat, conn, false, project, None);
            return;
        };
        let shared = Arc::downgrade(self);
        let retry = conn.clone();
        let cwd = project.clone();
        conn.call(
            "session/fork",
            json!({ "sessionId": from, "cwd": project, "mcpServers": [] }),
            Box::new(move |result| {
                let Some(shared) = shared.upgrade() else {
                    return;
                };
                match parse::<ForkSessionResponse>(result) {
                    Ok(forked) => {
                        let options = map::options(
                            &forked.config_options.unwrap_or_default(),
                            forked.modes.as_ref(),
                        );
                        shared.started(chat, forked.session_id.0.to_string(), options, true);
                    }
                    Err(_) => shared.start(chat, &retry, false, cwd, None),
                }
            }),
        );
    }

    fn started(self: &Arc<Self>, chat: u64, id: String, options: Options, loaded: bool) {
        let mut state = lock(&self.state);
        let Some(session) = state.sessions.get_mut(&chat) else {
            return;
        };
        session.id = Some(id.clone());
        if loaded {
            session.context = None;
        }
        let plan = std::mem::take(&mut session.plan)
            .then(|| map::plan(&options))
            .flatten();
        session.loading = plan.is_some();
        drop(state);
        self.emit(Event::Ready {
            chat,
            session: id,
            options,
        });
        match plan {
            Some(option) => self.set(chat, &option, map::PLAN, move |shared| {
                shared.flush(chat);
            }),
            None => self.flush(chat),
        }
    }

    fn flush(self: &Arc<Self>, chat: u64) {
        let mut state = lock(&self.state);
        let Some(session) = state.sessions.get_mut(&chat) else {
            return;
        };
        session.loading = false;
        let Some(id) = session.id.clone() else {
            return;
        };
        let queued = std::mem::take(&mut session.queued);
        let mut context = session.context.take();
        let agent = session.agent.clone();
        let running = state
            .agents
            .get(&agent)
            .map(|running| (running.conn.clone(), running.images));
        drop(state);
        let Some((conn, images)) = running else {
            return;
        };
        for message in queued {
            let prompt = self.prompt(context.take(), &message, images);
            self.send(chat, &conn, &id, prompt);
        }
        if let Some(context) = context {
            let mut state = lock(&self.state);
            if let Some(session) = state.sessions.get_mut(&chat) {
                session.context = Some(context);
            }
        }
    }

    fn failed(&self, chat: u64, why: String) {
        lock(&self.state).sessions.remove(&chat);
        self.emit(Event::Ended {
            chat,
            end: End::Failed(why),
        });
    }

    fn prompt(&self, context: Option<String>, message: &Message, images: bool) -> Vec<Value> {
        if !images && !message.images.is_empty() {
            self.emit(Event::Notice(
                "This agent does not read images: it was told where they are on disk".to_owned(),
            ));
        }
        let text = if images {
            message.text.clone()
        } else {
            message.plain()
        };
        let text = told(context, &text);
        let mut blocks = Vec::new();
        if !text.trim().is_empty() {
            blocks.push(json!({ "type": "text", "text": text }));
        }
        if !images {
            return blocks;
        }
        for path in &message.images {
            let mime = image_mime(path).unwrap_or("image/png");
            match std::fs::read(path) {
                Ok(bytes) => blocks.push(json!({
                    "type": "image",
                    "mimeType": mime,
                    "data": base64::engine::general_purpose::STANDARD.encode(bytes),
                    "uri": url(path),
                })),
                Err(err) => self.emit(Event::Notice(format!("{}: {err}", path.display()))),
            }
        }
        blocks
    }

    fn send(self: &Arc<Self>, chat: u64, conn: &Arc<Conn>, session: &str, prompt: Vec<Value>) {
        let shared = Arc::downgrade(self);
        let again = (conn.clone(), session.to_owned(), prompt.clone());
        conn.call(
            "session/prompt",
            json!({ "sessionId": session, "prompt": prompt }),
            Box::new(move |result| {
                let Some(shared) = shared.upgrade() else {
                    return;
                };
                match result {
                    Err(err) if err.code == ErrorCode::ResourceNotFound => {
                        let (conn, session, prompt) = again;
                        shared.revive(chat, &conn, session, prompt, &err);
                    }
                    result => shared.finish(chat, result),
                }
            }),
        );
    }

    fn finish(&self, chat: u64, result: Result<Value, Error>) {
        let end = match parse::<PromptResponse>(result) {
            Ok(response) => map::end(&response.stop_reason),
            Err(why) => End::Failed(why),
        };
        self.emit(Event::Ended { chat, end });
    }

    fn revive(
        self: &Arc<Self>,
        chat: u64,
        conn: &Arc<Conn>,
        id: String,
        prompt: Vec<Value>,
        lost: &Error,
    ) {
        let mut state = lock(&self.state);
        let load = state
            .sessions
            .get(&chat)
            .and_then(|session| state.agents.get(&session.agent))
            .and_then(|running| running.load);
        let cwd = match state.sessions.get_mut(&chat) {
            Some(session) if load == Some(true) && session.id.as_deref() == Some(&id) => {
                session.loading = true;
                session.cwd.clone()
            }
            _ => {
                drop(state);
                self.failed(chat, lost_session(&map::why(lost)));
                return;
            }
        };
        drop(state);
        let shared = Arc::downgrade(self);
        let retry = conn.clone();
        conn.call(
            "session/load",
            json!({ "sessionId": id, "cwd": cwd, "mcpServers": [] }),
            Box::new(move |result| {
                let Some(shared) = shared.upgrade() else {
                    return;
                };
                match parse::<LoadSessionResponse>(result) {
                    Ok(loaded) => {
                        let options = map::options(
                            &loaded.config_options.unwrap_or_default(),
                            loaded.modes.as_ref(),
                        );
                        shared.started(chat, id.clone(), options, true);
                        let shared = Arc::downgrade(&shared);
                        retry.call(
                            "session/prompt",
                            json!({ "sessionId": id, "prompt": prompt }),
                            Box::new(move |result| {
                                if let Some(shared) = shared.upgrade() {
                                    shared.finish(chat, result);
                                }
                            }),
                        );
                    }
                    Err(why) => shared.failed(chat, lost_session(&why)),
                }
            }),
        );
    }

    fn incoming(self: &Arc<Self>, agent: &str, msg: Incoming) {
        match msg {
            Incoming::Notification { method, params } if method == "session/update" => {
                let Ok(note) = serde_json::from_value::<SessionNotification>(params) else {
                    return;
                };
                let Some(chat) = self.chat_of(agent, &note.session_id.0) else {
                    return;
                };
                self.update(chat, note.update);
            }
            Incoming::Notification { .. } => {}
            Incoming::Request { id, method, params } if method == "session/request_permission" => {
                self.permission(agent, id, params);
            }
            Incoming::Request { id, method, .. } => {
                let conn = lock(&self.state)
                    .agents
                    .get(agent)
                    .map(|running| running.conn.clone());
                if let Some(conn) = conn {
                    conn.respond(id, Err((-32601, format!("{method} is not supported"))));
                }
            }
            Incoming::Closed => self.gone(agent, None),
        }
    }

    fn chat_of(&self, agent: &str, session: &str) -> Option<u64> {
        let state = lock(&self.state);
        state.sessions.iter().find_map(|(chat, known)| {
            (known.agent == agent && known.id.as_deref() == Some(session) && !known.loading)
                .then_some(*chat)
        })
    }

    fn update(&self, chat: u64, update: SessionUpdate) {
        let event = match update {
            SessionUpdate::AgentMessageChunk(chunk) => match chunk.content {
                agent_client_protocol_schema::v1::ContentBlock::Text(text) => Event::Text {
                    chat,
                    text: text.text,
                },
                _ => return,
            },
            SessionUpdate::AgentThoughtChunk(_) => Event::Thinking { chat },
            SessionUpdate::ToolCall(call) => Event::Step {
                chat,
                id: call.tool_call_id.0.to_string(),
                patch: map::call(&call),
            },
            SessionUpdate::ToolCallUpdate(update) => Event::Step {
                chat,
                id: update.tool_call_id.0.to_string(),
                patch: map::update(&update.fields, update.meta.as_ref()),
            },
            SessionUpdate::CurrentModeUpdate(mode) => Event::Mode {
                chat,
                current: mode.current_mode_id.0.to_string(),
            },
            SessionUpdate::ConfigOptionUpdate(update) => Event::Options {
                chat,
                options: map::options(&update.config_options, None),
            },
            SessionUpdate::UsageUpdate(usage) if usage.cost.is_some() => Event::Idle { chat },
            SessionUpdate::AvailableCommandsUpdate(update) => Event::Commands {
                chat,
                commands: map::commands(&update.available_commands),
            },
            _ => return,
        };
        self.emit(event);
    }

    fn permission(&self, agent: &str, rpc: Value, params: Value) {
        let parsed = serde_json::from_value::<RequestPermissionRequest>(params);
        let chat = parsed
            .as_ref()
            .ok()
            .and_then(|request| self.chat_of(agent, &request.session_id.0));
        let (Ok(request), Some(chat)) = (parsed, chat) else {
            let conn = lock(&self.state)
                .agents
                .get(agent)
                .map(|running| running.conn.clone());
            if let Some(conn) = conn {
                conn.respond(rpc, Ok(cancelled()));
            }
            return;
        };
        let mut state = lock(&self.state);
        state.next_ask += 1;
        let ask = state.next_ask;
        state.asks.insert(
            ask,
            Waiting {
                agent: agent.to_owned(),
                chat,
                rpc,
            },
        );
        drop(state);
        self.emit(Event::Ask {
            chat,
            id: request.tool_call.tool_call_id.0.to_string(),
            patch: map::update(&request.tool_call.fields, request.tool_call.meta.as_ref()),
            ask: Ask {
                id: ask,
                options: map::answers(&request.options),
            },
        });
    }

    fn gone(&self, agent: &str, why: Option<String>) {
        let mut state = lock(&self.state);
        state.agents.remove(agent);
        let chats: Vec<u64> = state
            .sessions
            .iter()
            .filter(|(_, session)| session.agent == agent)
            .map(|(chat, _)| *chat)
            .collect();
        state.sessions.retain(|_, session| session.agent != agent);
        state.asks.retain(|_, waiting| waiting.agent != agent);
        drop(state);
        if let Some(why) = why {
            self.emit(Event::Notice(why));
        }
        self.emit(Event::Exited {
            agent: agent.to_owned(),
            chats,
        });
    }
}

fn told(context: Option<String>, text: &str) -> String {
    match context {
        Some(context) if !context.trim().is_empty() => format!(
            "You are joining a conversation that another agent started. This is what was said \
             so far:\n\n{context}\nNow the dev says:\n\n{text}"
        ),
        _ => text.to_owned(),
    }
}

fn lost_session(why: &str) -> String {
    format!("the agent lost this chat's session ({why}); send again to start a new one")
}

fn parse<T: DeserializeOwned>(result: Result<Value, Error>) -> Result<T, String> {
    result
        .map_err(|err| map::why(&err))
        .and_then(|value| serde_json::from_value(value).map_err(|err| err.to_string()))
}

fn url(path: &Path) -> String {
    format!("file://{}", path.display())
}

fn cancelled() -> Value {
    json!({ "outcome": { "outcome": "cancelled" } })
}

fn log(agent: &str) -> PathBuf {
    std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".cache")))
        .unwrap_or_else(std::env::temp_dir)
        .join("corvo")
        .join("agents")
        .join(format!("{agent}.log"))
}

fn append(path: &Path) -> io::Result<File> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    if fs::metadata(path).is_ok_and(|meta| meta.len() > LOG_LIMIT) {
        fs::rename(path, path.with_extension("old.log"))?;
    }
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    writeln!(file, "--- started by corvo {}", std::process::id())?;
    Ok(file)
}

fn find(program: &str) -> Option<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    let runnable = |path: &Path| {
        path.metadata()
            .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
    };
    if program.contains('/') {
        return runnable(Path::new(program)).then(|| PathBuf::from(program));
    }
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|dir| dir.join(program))
        .find(|path| runnable(path))
}
