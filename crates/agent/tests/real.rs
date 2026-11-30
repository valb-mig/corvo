// Talks to the real Claude Code adapter, so it needs Node, network and a Claude Code login, and
// spends a few tokens. Run it by hand: `cargo test -p corvo-agent --test real -- --ignored`.

use std::time::{Duration, Instant};

use corvo_agent::{Event, Hub};
use corvo_domain::{End, Status, Step, StepKind, agents};

#[test]
#[ignore]
fn claude_code_answers_through_acp() {
    let (hub, mut events) = Hub::new(agents());
    let project = std::env::temp_dir();
    hub.open(1, "claude", &project, None, None);
    hub.prompt(1, "Reply with just the word: pong. Do not use any tool.");

    let deadline = Instant::now() + Duration::from_secs(180);
    let (mut ready, mut text) = (false, String::new());
    loop {
        assert!(Instant::now() < deadline, "no end from Claude Code");
        let Ok(event) = events.try_recv() else {
            std::thread::sleep(Duration::from_millis(50));
            continue;
        };
        match event {
            Event::Ready { options, .. } => {
                ready = true;
                assert!(options.model.is_some(), "Claude Code offers models");
                assert!(options.mode.is_some(), "Claude Code offers modes");
            }
            Event::Text { text: piece, .. } => text.push_str(&piece),
            Event::Ended { end, .. } => {
                assert_eq!(end, End::Done);
                break;
            }
            Event::Missing { .. } | Event::Exited { .. } => panic!("Claude Code did not run"),
            _ => {}
        }
    }
    assert!(ready);
    assert!(text.to_lowercase().contains("pong"), "said: {text}");
}

// A command left in the background ends after the turn: its terminal exits, and Claude Code goes
// on by itself, with no prompt, until its turn is spent.
#[test]
#[ignore]
fn claude_code_comes_back_when_a_command_in_the_background_ends() {
    let (hub, mut events) = Hub::new(agents());
    let project = std::env::temp_dir();
    hub.open(1, "claude", &project, None, None);
    hub.prompt(
        1,
        "Use the Bash tool with run_in_background set to true to run: sleep 5; echo finished. \
         Then end your turn at once, saying only: started. When you are told the command \
         finished, reply with just the word: back. Use no other tool.",
    );

    let deadline = Instant::now() + Duration::from_secs(240);
    let (mut command, mut ended, mut exited, mut text) = (None, false, false, String::new());
    loop {
        assert!(Instant::now() < deadline, "Claude Code did not come back");
        let Ok(event) = events.try_recv() else {
            std::thread::sleep(Duration::from_millis(50));
            continue;
        };
        match event {
            Event::Ask { ask, .. } => {
                let allow = ask.options.iter().find(|answer| answer.allow);
                hub.answer(ask.id, allow.map(|answer| answer.id.as_str()));
            }
            Event::Step { id, patch, .. } if patch.background == Some(true) => command = Some(id),
            Event::Step { id, patch, .. }
                if patch.background == Some(false) && command.as_ref() == Some(&id) =>
            {
                assert!(ended, "the command ended before the turn");
                exited = true;
            }
            Event::Ended { end, .. } => {
                assert_eq!(end, End::Done);
                ended = true;
            }
            Event::Text { text: piece, .. } if ended => text.push_str(&piece),
            Event::Idle { .. } if exited => break,
            Event::Missing { .. } | Event::Exited { .. } => panic!("Claude Code did not run"),
            _ => {}
        }
    }
    assert!(command.is_some(), "no command went to the background");
    assert!(
        text.to_lowercase().contains("back"),
        "said on its own: {text}"
    );
}

// What a command prints comes apart from its step, to a client that shows terminals.
#[test]
#[ignore]
fn claude_code_tells_what_a_command_printed() {
    let (hub, mut events) = Hub::new(agents());
    let project = std::env::temp_dir();
    hub.open(1, "claude", &project, None, None);
    hub.prompt(
        1,
        "Use the Bash tool to run: echo corvo-printed. Then reply with just the word: ok. Use no \
         other tool.",
    );

    let deadline = Instant::now() + Duration::from_secs(180);
    let mut command: Option<Step> = None;
    loop {
        assert!(Instant::now() < deadline, "no end from Claude Code");
        let Ok(event) = events.try_recv() else {
            std::thread::sleep(Duration::from_millis(50));
            continue;
        };
        match event {
            Event::Ask { ask, .. } => {
                let allow = ask.options.iter().find(|answer| answer.allow);
                hub.answer(ask.id, allow.map(|answer| answer.id.as_str()));
            }
            Event::Step { id, patch, .. } => match &mut command {
                Some(step) if step.id() == id => patch.apply(step),
                Some(_) => {}
                None => command = Some(patch.step(&id)),
            },
            Event::Ended { end, .. } => {
                assert_eq!(end, End::Done);
                break;
            }
            Event::Missing { .. } | Event::Exited { .. } => panic!("Claude Code did not run"),
            _ => {}
        }
    }
    let step = command.expect("no command");
    assert_eq!(step.kind(), StepKind::Run);
    assert_eq!(step.status(), Status::Done);
    assert!(!step.in_background());
    assert!(
        step.output().contains("corvo-printed"),
        "printed: {:?}",
        step.output()
    );
}
