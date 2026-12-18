use std::path::{Path, PathBuf};
use std::sync::Once;
use std::time::{Duration, Instant};

use corvo_agent::{Event, Hub, MODE};
use corvo_domain::{AgentSpec, End, Message, Status, StepKind};
use futures::channel::mpsc::UnboundedReceiver;

fn start(spec: AgentSpec) -> (Hub, UnboundedReceiver<Event>) {
    static CACHE: Once = Once::new();
    CACHE.call_once(|| unsafe {
        std::env::set_var(
            "XDG_CACHE_HOME",
            std::env::temp_dir().join("corvo-test-cache"),
        );
    });
    Hub::new(vec![spec])
}

fn hub() -> (Hub, UnboundedReceiver<Event>) {
    fake(&[])
}

fn fake(flags: &[&str]) -> (Hub, UnboundedReceiver<Event>) {
    let fake = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake_agent.py");
    let fake = fake.to_string_lossy().into_owned();
    let mut args = vec!["-I", &fake];
    args.extend_from_slice(flags);
    start(AgentSpec::new(
        "fake",
        "Fake",
        "python3",
        &args,
        "pip install fake",
    ))
}

fn image(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("corvo-hub-{}-{name}", std::process::id()));
    std::fs::write(&path, [1u8, 2, 3, 4, 5, 6]).unwrap();
    path
}

fn reply(events: &mut UnboundedReceiver<Event>) -> String {
    loop {
        match next(events) {
            Event::Text { text, .. } => return text,
            Event::Ready { .. } | Event::Notice(_) => {}
            other => panic!("no text: {other:?}"),
        }
    }
}

fn project() -> PathBuf {
    std::env::temp_dir()
}

fn next(events: &mut UnboundedReceiver<Event>) -> Event {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Ok(event) = events.try_recv() {
            return event;
        }
        assert!(Instant::now() < deadline, "no event from the agent");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn opens_a_session_with_the_picks_the_agent_offers() {
    let (hub, mut events) = hub();
    hub.open(1, "fake", &project(), None, None);
    let Event::Ready {
        chat,
        session,
        options,
    } = next(&mut events)
    else {
        panic!("not ready");
    };
    assert_eq!((chat, session.as_str()), (1, "s1"));
    assert_eq!(options.model.unwrap().current, "opus");
    assert_eq!(options.effort.unwrap().name(), "high");
    let mode = options.mode.unwrap();
    assert_eq!((mode.id.as_str(), mode.current.as_str()), (MODE, "default"));
    assert!(mode.values[1].is_risky());
}

#[test]
fn a_message_before_the_session_waits_for_it() {
    let (hub, mut events) = hub();
    hub.open(1, "fake", &project(), None, None);
    hub.prompt(1, "hi");
    assert!(matches!(next(&mut events), Event::Ready { .. }));
    let Event::Text { text, .. } = next(&mut events) else {
        panic!("no text");
    };
    assert_eq!(text, "echo: hi");
    assert!(matches!(
        next(&mut events),
        Event::Ended {
            chat: 1,
            end: End::Done
        }
    ));
}

#[test]
fn steps_come_with_what_they_touch() {
    let (hub, mut events) = hub();
    hub.open(1, "fake", &project(), None, None);
    hub.prompt(1, "run it");
    next(&mut events);
    next(&mut events);
    let Event::Step { id, patch, .. } = next(&mut events) else {
        panic!("no step");
    };
    let step = patch.step(&id);
    assert_eq!(step.kind(), StepKind::Run);
    assert_eq!(step.target(), Some("cargo test"));
    assert_eq!(step.output(), "test result: ok");
    assert_eq!(step.status(), Status::Done);
}

#[test]
fn a_question_waits_on_the_dev() {
    let (hub, mut events) = hub();
    hub.open(1, "fake", &project(), None, None);
    hub.prompt(1, "ask first");
    next(&mut events);
    next(&mut events);
    let Event::Step { id, patch, .. } = next(&mut events) else {
        panic!("no step");
    };
    let mut step = patch.step(&id);
    assert_eq!(step.diffs()[0].new, "b\n");
    assert_eq!(step.target(), Some("/p/a.rs"));
    let Event::Ask { id, ask, .. } = next(&mut events) else {
        panic!("no question");
    };
    assert_eq!(id, "t1");
    assert!(ask.options[0].allow && !ask.options[1].allow);

    hub.answer(ask.id, Some("yes"));
    let Event::Step { patch, .. } = next(&mut events) else {
        panic!("no news of the step");
    };
    patch.apply(&mut step);
    assert_eq!(step.status(), Status::Done);
    assert!(matches!(
        next(&mut events),
        Event::Ended { end: End::Done, .. }
    ));
}

#[test]
fn cancelling_answers_the_open_question() {
    let (hub, mut events) = hub();
    hub.open(1, "fake", &project(), None, None);
    hub.prompt(1, "ask first");
    next(&mut events);
    next(&mut events);
    next(&mut events);
    assert!(matches!(next(&mut events), Event::Ask { .. }));
    hub.cancel(1);
    let Event::Step { patch, .. } = next(&mut events) else {
        panic!("no news of the step");
    };
    assert_eq!(patch.status, Some(Status::Failed));
}

#[test]
fn picks_reach_the_agent() {
    let (hub, mut events) = hub();
    hub.open(1, "fake", &project(), None, None);
    next(&mut events);
    hub.set(1, "model", "sonnet");
    let Event::Options { options, .. } = next(&mut events) else {
        panic!("no options");
    };
    assert_eq!(options.model.unwrap().current, "sonnet");
    hub.set(1, MODE, "bypassPermissions");
    let Event::Mode { current, .. } = next(&mut events) else {
        panic!("no mode");
    };
    assert_eq!(current, "bypassPermissions");
}

#[test]
fn a_new_agent_is_told_the_conversation_once() {
    let (hub, mut events) = hub();
    hub.open(2, "fake", &project(), None, Some("Dev: oi\n\n".into()));
    hub.prompt(2, "one");
    next(&mut events);
    let Event::Text { text, .. } = next(&mut events) else {
        panic!("no text");
    };
    assert!(text.contains("You are joining") && text.contains("Dev: oi") && text.ends_with("one"));
    next(&mut events);
    hub.prompt(2, "two");
    let Event::Text { text, .. } = next(&mut events) else {
        panic!("no text");
    };
    assert_eq!(text, "echo: two");
}

#[test]
fn a_session_loads_back_without_replaying_it() {
    let (hub, mut events) = hub();
    hub.open(
        3,
        "fake",
        &project(),
        Some("s9"),
        Some("Dev: oi\n\n".into()),
    );
    let Event::Ready { session, .. } = next(&mut events) else {
        panic!("not ready");
    };
    assert_eq!(session, "s9");
    hub.prompt(3, "x");
    let Event::Text { text, .. } = next(&mut events) else {
        panic!("no text");
    };
    assert_eq!(text, "echo: x", "a loaded session needs no telling");
}

#[test]
fn a_lost_session_starts_anew_and_is_told() {
    let (hub, mut events) = hub();
    hub.open(
        4,
        "fake",
        &project(),
        Some("lost"),
        Some("Dev: oi\n\n".into()),
    );
    hub.prompt(4, "x");
    let Event::Ready { session, .. } = next(&mut events) else {
        panic!("not ready");
    };
    assert_eq!(session, "s1");
    let Event::Text { text, .. } = next(&mut events) else {
        panic!("no text");
    };
    assert!(text.contains("You are joining"));
}

fn ended(events: &mut UnboundedReceiver<Event>) -> End {
    loop {
        if let Event::Ended { end, .. } = next(events) {
            return end;
        }
    }
}

#[test]
fn a_session_the_agent_lost_loads_back_and_the_message_goes_through() {
    let (hub, mut events) = hub();
    hub.open(1, "fake", &project(), None, None);
    hub.prompt(1, "evict");
    assert_eq!(ended(&mut events), End::Done);
    hub.prompt(1, "again");
    let Event::Ready { session, .. } = next(&mut events) else {
        panic!("not loaded back");
    };
    assert_eq!(session, "s1");
    assert_eq!(reply(&mut events), "echo: again");
    assert_eq!(ended(&mut events), End::Done);
}

#[test]
fn a_lost_session_the_agent_cannot_load_is_let_go() {
    let (hub, mut events) = fake(&["--no-load"]);
    hub.open(1, "fake", &project(), None, None);
    hub.prompt(1, "evict");
    assert_eq!(ended(&mut events), End::Done);
    hub.prompt(1, "again");
    let End::Failed(why) = ended(&mut events) else {
        panic!("not failed");
    };
    assert!(why.contains("lost this chat's session"), "{why}");
    assert!(why.contains("s1"), "{why}");
    assert!(!hub.is_open(1));
}

#[test]
fn a_failure_says_what_the_agent_sent_with_it() {
    let (hub, mut events) = hub();
    hub.open(1, "fake", &project(), None, None);
    hub.prompt(1, "overload");
    assert_eq!(
        ended(&mut events),
        End::Failed("Internal error: the model is overloaded".to_owned())
    );
}

#[test]
fn the_agent_log_keeps_every_run() {
    let fake = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake_agent.py");
    let fake = fake.to_string_lossy().into_owned();
    let spec = AgentSpec::new("logged", "Logged", "python3", &["-I", &fake], "");
    let (first, _) = start(spec.clone());
    let log = first.log("logged");
    let _ = std::fs::remove_file(&log);
    first.warm("logged", &project());
    let (second, _) = start(spec);
    second.warm("logged", &project());
    let runs = || {
        std::fs::read_to_string(&log)
            .unwrap_or_default()
            .matches("--- started by corvo")
            .count()
    };
    let deadline = Instant::now() + Duration::from_secs(10);
    while runs() < 2 {
        assert!(Instant::now() < deadline, "the log lost a run");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn an_agent_whose_own_program_is_missing_is_not_there() {
    let (hub, _) = start(
        AgentSpec::new("ghost", "Ghost", "python3", &[], "npm i -g ghost")
            .needs("corvo-no-such-agent"),
    );
    assert!(!hub.available("ghost"));
}

#[test]
fn a_missing_agent_says_how_to_install_it() {
    let (hub, mut events) = start(AgentSpec::new(
        "ghost",
        "Ghost",
        "corvo-no-such-agent",
        &[],
        "npm i -g ghost",
    ));
    assert!(!hub.available("ghost"));
    hub.open(1, "ghost", &project(), None, None);
    let Event::Missing { agent, hint } = next(&mut events) else {
        panic!("not missing");
    };
    assert_eq!((agent.as_str(), hint.as_str()), ("Ghost", "npm i -g ghost"));
    assert!(matches!(
        next(&mut events),
        Event::Ended {
            end: End::Failed(_),
            ..
        }
    ));
}

#[test]
fn images_go_to_an_agent_that_reads_them() {
    let (hub, mut events) = fake(&["--images"]);
    hub.open(1, "fake", &project(), None, None);
    let shot = image("shot.png");
    hub.send(1, &Message::new("look", vec![shot]));
    assert_eq!(reply(&mut events), "echo: look [image/png 8]");
}

#[test]
fn an_agent_that_reads_no_images_is_told_where_they_are() {
    let (hub, mut events) = hub();
    hub.open(1, "fake", &project(), None, None);
    let shot = image("plain.jpg");
    hub.send(1, &Message::new("look", vec![shot.clone()]));
    let mut told = false;
    let text = loop {
        match next(&mut events) {
            Event::Notice(why) => told = why.contains("does not read images"),
            Event::Text { text, .. } => break text,
            _ => {}
        }
    };
    assert!(told, "the dev hears of it");
    assert_eq!(
        text,
        format!(
            "echo: look\n\nImages attached, read them from disk:\n- {}",
            shot.display()
        )
    );
}

#[test]
fn a_command_left_in_the_background_ends_after_the_turn_and_the_agent_goes_on() {
    let (hub, mut events) = hub();
    hub.open(1, "fake", &project(), None, None);
    hub.prompt(1, "background build");
    assert!(matches!(next(&mut events), Event::Ready { .. }));
    assert!(matches!(next(&mut events), Event::Text { .. }));
    let Event::Step { id, patch, .. } = next(&mut events) else {
        panic!("no step: the client shows no terminals");
    };
    let mut step = patch.step(&id);
    loop {
        match next(&mut events) {
            Event::Step { patch, .. } => patch.apply(&mut step),
            Event::Ended { end: End::Done, .. } => break,
            other => panic!("not the step nor its end: {other:?}"),
        }
    }
    assert_eq!(step.output(), "Command running in background with ID: b1");
    assert!(step.in_background());

    let Event::Step { patch, .. } = next(&mut events) else {
        panic!("no news of the command");
    };
    patch.apply(&mut step);
    assert!(!step.in_background());
    let Event::Text { text, .. } = next(&mut events) else {
        panic!("the agent did not go on");
    };
    assert_eq!(text, "build done");
    assert!(matches!(next(&mut events), Event::Idle { chat: 1 }));
}

fn told(events: &mut UnboundedReceiver<Event>) -> String {
    loop {
        if let Event::Text { text, .. } = next(events) {
            return text;
        }
    }
}

#[test]
fn a_side_question_forks_the_session_and_asks_in_plan_mode() {
    let (hub, mut events) = hub();
    hub.open(1, "fake", &project(), None, None);
    hub.prompt(1, "main");
    assert_eq!(told(&mut events), "echo: main");
    hub.aside(
        2,
        "fake",
        &project(),
        Some("s1"),
        Some("Dev: main\n\n".into()),
    );
    hub.prompt(2, "why?");
    let session = loop {
        if let Event::Ready {
            chat: 2, session, ..
        } = next(&mut events)
        {
            break session;
        }
    };
    assert_eq!(session, "f2");
    assert_eq!(
        told(&mut events),
        "echo (plan): why?",
        "a fork needs no telling"
    );
}

#[test]
fn a_side_question_on_an_agent_without_forks_is_told_the_conversation() {
    let (hub, mut events) = fake(&["--no-fork"]);
    hub.aside(
        2,
        "fake",
        &project(),
        Some("s9"),
        Some("Dev: main\n\n".into()),
    );
    hub.prompt(2, "why?");
    let text = told(&mut events);
    assert!(
        text.starts_with("echo (plan): ") && text.contains("Dev: main") && text.ends_with("why?")
    );
}

#[test]
fn a_side_question_of_a_chat_without_a_session_still_asks_in_plan_mode() {
    let (hub, mut events) = hub();
    hub.aside(2, "fake", &project(), None, Some("Dev: main\n\n".into()));
    hub.prompt(2, "why?");
    let text = told(&mut events);
    assert!(text.starts_with("echo (plan): ") && text.ends_with("why?"));
}

#[test]
fn the_agent_says_which_commands_it_takes() {
    let (hub, mut events) = fake(&["--commands"]);
    hub.open(1, "fake", &project(), None, None);
    let commands = loop {
        if let Event::Commands { chat: 1, commands } = next(&mut events) {
            break commands;
        }
    };
    assert_eq!(commands[0].name, "compact");
    assert_eq!(commands[0].hint.as_deref(), Some("instructions"));
    assert_eq!(commands[1].hint, None);
}
