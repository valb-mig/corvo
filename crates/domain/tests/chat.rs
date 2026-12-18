use std::cell::RefCell;
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use corvo_domain::port::ChatStore;
use corvo_domain::{
    Answer, Ask, Chat, Chats, Diff, Draft, End, Entry, Message, Pick, Run, Status, Step, StepKind,
    Uuid, ago, image_mime, tally,
};

fn chat() -> Chat {
    Chat::new(1, "claude", "/p", 100)
}

fn edit(id: &str, path: &str, old: &str, new: &str) -> Step {
    let mut step = Step::new(id, StepKind::Edit, format!("Edit {path}"));
    step.set_diffs(vec![Diff {
        path: PathBuf::from(path),
        old: Some(old.to_owned()),
        new: new.to_owned(),
    }]);
    step.set_status(Status::Done);
    step
}

#[test]
fn first_message_names_the_chat() {
    let mut chat = chat();
    assert_eq!(chat.title(), "New chat");
    chat.ask(
        "troca o ícone da status bar por um de código e roda os testes",
        110,
    );
    assert_eq!(chat.title(), "troca o ícone da status bar por um de có…");
    chat.end(End::Done, 120);
    chat.ask("outra coisa", 130);
    assert_eq!(chat.turns(), 2);
    assert!(chat.title().starts_with("troca"));
}

#[test]
fn a_message_of_images_alone_is_named_after_them() {
    let mut chat = chat();
    chat.ask_with("  ", vec![PathBuf::from("/k/1.png")], 110);
    assert_eq!(chat.title(), "Image");
    assert_eq!(
        chat.last_ask(),
        Some(&Message::new("", vec![PathBuf::from("/k/1.png")]))
    );

    let mut chat = self::chat();
    chat.ask_with(
        "",
        vec![PathBuf::from("/a.png"), PathBuf::from("/b.png")],
        110,
    );
    assert_eq!(chat.title(), "Images");

    let mut chat = self::chat();
    chat.ask_with(" olha isso ", vec![PathBuf::from("/a.png")], 110);
    assert_eq!(chat.title(), "olha isso");
    assert_eq!(chat.last_ask().unwrap().text, "olha isso");
}

#[test]
fn images_are_told_by_where_they_are_in_plain_text() {
    let message = Message::new("o que é?", vec![PathBuf::from("/k/1.png")]);
    assert_eq!(
        message.plain(),
        "o que é?\n\nImages attached, read them from disk:\n- /k/1.png"
    );
    assert_eq!(Message::new("só texto", Vec::new()).plain(), "só texto");

    let mut chat = chat();
    chat.ask_with("", vec![PathBuf::from("/k/1.png")], 110);
    chat.end(End::Done, 120);
    assert_eq!(
        chat.transcript(),
        "Dev: Images attached, read them from disk:\n- /k/1.png\n\n"
    );
}

#[test]
fn agents_take_the_common_image_types() {
    assert_eq!(image_mime(&PathBuf::from("/a/shot.PNG")), Some("image/png"));
    assert_eq!(image_mime(&PathBuf::from("b.jpg")), Some("image/jpeg"));
    assert_eq!(image_mime(&PathBuf::from("c.webp")), Some("image/webp"));
    assert_eq!(image_mime(&PathBuf::from("d.svg")), None);
    assert_eq!(image_mime(&PathBuf::from("e")), None);
}

#[test]
fn words_in_pieces_make_one_text() {
    let mut chat = chat();
    chat.ask("oi", 110);
    let reply = chat.reply_mut().unwrap();
    reply.say("Pron");
    reply.say("to.");
    reply.step(Step::new("t1", StepKind::Read, "Read a.rs"));
    reply.say("Fim");
    assert_eq!(reply.parts().len(), 3);
}

#[test]
fn news_of_a_step_replaces_it() {
    let mut chat = chat();
    chat.ask("oi", 110);
    let reply = chat.reply_mut().unwrap();
    reply.step(Step::new("t1", StepKind::Run, "cargo test"));
    let mut done = Step::new("t1", StepKind::Run, "cargo test");
    done.set_status(Status::Done);
    reply.step(done);
    assert_eq!(reply.steps().count(), 1);
    assert_eq!(reply.steps().next().unwrap().status(), Status::Done);
}

#[test]
fn ending_keeps_how_long_it_took_and_what_changed() {
    let mut chat = chat();
    chat.ask("muda", 110);
    let reply = chat.reply_mut().unwrap();
    reply.step(edit("a", "src/a.rs", "x\ny\n", "x\nz\nw\n"));
    reply.step(edit("b", "src/a.rs", "1\n", "2\n"));
    reply.step(edit("c", "src/b.rs", "", "new\n"));
    assert!(chat.is_working());
    chat.end(End::Done, 158);
    let reply = chat.last_reply().unwrap();
    assert!(!chat.is_working());
    assert_eq!(reply.secs(), 48);
    assert_eq!(reply.summary(), "2 files changed");
    assert_eq!(reply.steps().next().unwrap().lines(), (2, 1));
}

#[test]
fn a_question_from_the_agent_waits_on_the_dev() {
    let mut chat = chat();
    chat.ask("commita", 110);
    let mut step = Step::new("t1", StepKind::Run, "git commit");
    step.set_ask(Some(Ask {
        id: 7,
        options: vec![Answer {
            id: "allow".into(),
            name: "Allow".into(),
            allow: true,
        }],
    }));
    chat.reply_mut().unwrap().step(step);
    assert!(chat.is_waiting());
    chat.reply_mut()
        .unwrap()
        .step_mut("t1")
        .unwrap()
        .set_ask(None);
    assert!(!chat.is_waiting());
}

#[test]
fn switching_agent_marks_the_chat_once() {
    let mut chat = chat();
    chat.switch("codex");
    assert!(
        chat.entries().is_empty(),
        "nothing to mark before a message"
    );
    chat.ask("oi", 110);
    chat.end(End::Done, 111);
    chat.set_session(Some("s1".into()));
    chat.switch("gemini");
    chat.switch("opencode");
    assert_eq!(chat.agent(), "opencode");
    assert_eq!(chat.session(), None);
    assert_eq!(
        chat.entries().last(),
        Some(&Entry::Switch("opencode".into()))
    );
    assert_eq!(
        chat.entries()
            .iter()
            .filter(|entry| matches!(entry, Entry::Switch(_)))
            .count(),
        1
    );
}

#[test]
fn a_snippet_stays_on_one_line() {
    let mut chat = chat();
    chat.ask("oi", 110);
    chat.reply_mut()
        .unwrap()
        .say("cargo test\n\tcargo build\nmeson");
    chat.end(End::Done, 120);
    let (text, at) = chat.snippet("build").unwrap();
    assert!(!text.contains('\n') && !text.contains('\t'));
    assert_eq!(&text.chars().skip(at).take(5).collect::<String>(), "build");
}

#[test]
fn search_finds_title_messages_and_answers() {
    let mut chat = chat();
    chat.ask("ajusta a status bar", 110);
    chat.reply_mut()
        .unwrap()
        .say("Pronto: o card de estrutura fica no pé da sidebar.");
    chat.end(End::Done, 120);
    assert!(chat.matches("STATUS"));
    assert!(chat.matches("estrutura"));
    assert!(!chat.matches("grafo"));
    assert_eq!(chat.snippet("status"), None, "already in the title");
    let (text, at) = chat.snippet("estrutura").unwrap();
    assert!(text.starts_with('…'));
    assert_eq!(
        &text.chars().skip(at).take(9).collect::<String>(),
        "estrutura"
    );
}

#[test]
fn a_chat_left_working_settles_as_stopped() {
    let mut chat = chat();
    chat.ask("roda", 110);
    let mut step = Step::new("t1", StepKind::Run, "cargo test");
    step.set_status(Status::Running);
    chat.reply_mut().unwrap().step(step);
    chat.settle();
    assert!(!chat.is_working());
    let reply = chat.last_reply().unwrap();
    assert_eq!(reply.end(), Some(&End::Stopped));
    assert_eq!(reply.steps().next().unwrap().status(), Status::Failed);
}

#[test]
fn transcript_tells_who_said_what() {
    let mut chat = chat();
    chat.ask("oi", 110);
    chat.reply_mut().unwrap().say("olá");
    chat.end(End::Done, 111);
    chat.switch("codex");
    let text = chat.transcript();
    assert!(text.contains("Dev: oi"));
    assert!(text.contains("claude: olá"));
    assert!(text.contains("(switched to codex)"));
}

#[test]
fn ago_is_short() {
    assert_eq!(ago(100, 130), "now");
    assert_eq!(ago(0, 12 * 60), "12m");
    assert_eq!(ago(0, 3 * 3600), "3h");
    assert_eq!(ago(0, 2 * 86_400), "2d");
    assert_eq!(ago(0, 21 * 86_400), "3w");
}

#[test]
fn modes_that_skip_asking_are_risky() {
    let pick = |id: &str, name: &str| Pick {
        id: id.into(),
        name: name.into(),
        description: None,
    };
    assert!(pick("bypassPermissions", "Bypass Permissions").is_risky());
    assert!(pick("yolo", "YOLO").is_risky());
    assert!(!pick("acceptEdits", "Accept Edits").is_risky());
}

#[derive(Clone, Default)]
struct Memory(Rc<RefCell<Vec<(Uuid, Chat)>>>);

impl ChatStore for Memory {
    fn load(&self, workspace: Uuid) -> io::Result<Vec<Chat>> {
        Ok(self
            .0
            .borrow()
            .iter()
            .filter(|(ws, _)| *ws == workspace)
            .map(|(_, chat)| chat.clone())
            .collect())
    }

    fn save(&self, workspace: Uuid, chat: &Chat) -> io::Result<()> {
        let mut items = self.0.borrow_mut();
        items.retain(|(ws, kept)| !(*ws == workspace && kept.id() == chat.id()));
        items.push((workspace, chat.clone()));
        Ok(())
    }

    fn remove(&self, workspace: Uuid, id: u64) -> io::Result<()> {
        self.0
            .borrow_mut()
            .retain(|(ws, kept)| !(*ws == workspace && kept.id() == id));
        Ok(())
    }

    fn keep_image(&self, _: Uuid, id: u64, bytes: &[u8], ext: &str) -> io::Result<PathBuf> {
        Ok(PathBuf::from(format!("/kept/{id}/{}.{ext}", bytes.len())))
    }

    fn save_draft(&self, workspace: Uuid, id: u64, draft: &Draft) -> io::Result<()> {
        for (ws, chat) in self.0.borrow_mut().iter_mut() {
            if *ws == workspace && chat.id() == id {
                chat.set_draft(draft.clone());
            }
        }
        Ok(())
    }

    fn remove_image(&self, _: Uuid, _: u64, _: &Path) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn chats_keep_only_what_has_messages() {
    let store = Memory::default();
    let mut chats = Chats::load(Uuid::from_u128(7), Box::new(store.clone())).unwrap();
    let id = chats.create("claude", &PathBuf::from("/p"), 100);
    chats.save(id).unwrap();
    assert!(store.0.borrow().is_empty());
    chats.active_mut().unwrap().ask("oi", 110);
    chats.save(id).unwrap();
    assert_eq!(store.0.borrow().len(), 1);

    let again = Chats::load(Uuid::from_u128(7), Box::new(store.clone())).unwrap();
    assert_eq!(again.active_id(), Some(id));
    assert!(!again.active().unwrap().is_working(), "settled on load");
    assert!(
        Chats::load(Uuid::from_u128(8), Box::new(store))
            .unwrap()
            .is_empty()
    );
}

#[test]
fn a_new_chat_drops_the_empty_one_picked() {
    let mut chats = Chats::load(Uuid::from_u128(1), Box::new(Memory::default())).unwrap();
    chats.create("claude", &PathBuf::from("/p"), 100);
    let id = chats.create("claude", &PathBuf::from("/p"), 101);
    assert_eq!(chats.len(), 1);
    assert_eq!(chats.active_id(), Some(id));
}

#[test]
fn archiving_or_deleting_the_picked_chat_moves_on() {
    let store = Memory::default();
    let mut chats = Chats::load(Uuid::from_u128(1), Box::new(store.clone())).unwrap();
    let old = chats.create("claude", &PathBuf::from("/p"), 100);
    chats.active_mut().unwrap().ask("um", 100);
    let new = chats.create("codex", &PathBuf::from("/p"), 200);
    chats.active_mut().unwrap().ask("dois", 200);

    chats.archive(new, true).unwrap();
    assert_eq!(chats.active_id(), Some(old));
    assert!(chats.get(new).unwrap().is_archived());

    chats.rename(old, "  Primeiro  ").unwrap();
    assert_eq!(chats.get(old).unwrap().title(), "Primeiro");
    chats.delete(old).unwrap();
    assert_eq!(chats.active_id(), None, "only an archived chat is left");
    assert_eq!(store.0.borrow().len(), 1);
}

#[test]
fn a_side_question_hangs_under_its_chat_and_leaves_it_picked() {
    let store = Memory::default();
    let mut chats = Chats::load(Uuid::from_u128(1), Box::new(store.clone())).unwrap();
    let main = chats.create("claude", &PathBuf::from("/p"), 100);
    chats.active_mut().unwrap().ask("um", 100);
    let side = chats.aside(main, 200).unwrap();
    chats.get_mut(side).unwrap().ask("e isso?", 200);
    chats.save(side).unwrap();

    assert_eq!(chats.active_id(), Some(main));
    assert_eq!(chats.get(side).unwrap().agent(), "claude");
    assert_eq!(chats.get(side).unwrap().parent(), Some(main));
    assert!(chats.aside(99, 200).is_none());

    chats.save(main).unwrap();
    let again = Chats::load(Uuid::from_u128(1), Box::new(store)).unwrap();
    assert_eq!(
        again.active_id(),
        Some(main),
        "a side question is never the one picked"
    );
}

fn read(id: &str, path: &str) -> Step {
    let mut step = Step::new(id, StepKind::Read, format!("Read {path}"));
    step.set_target(Some(path.to_owned()));
    step
}

#[test]
fn a_reply_reads_as_words_and_the_steps_between_them() {
    let mut chat = chat();
    chat.ask("perfila o palette", 100);
    let reply = chat.reply_mut().unwrap();
    reply.say("Vou medir.");
    reply.step(Step::new("t1", StepKind::Run, "cargo build"));
    reply.say("\n\n");
    reply.step(read("t2", "/p/a.rs"));
    reply.say("Achei.");
    reply.step(Step::new("t3", StepKind::Run, "cargo test"));

    let runs = chat.last_reply().unwrap().runs();
    assert_eq!(runs.len(), 4, "blank words don't part two steps");
    assert_eq!(runs[0], Run::Text(0, "Vou medir."));
    match &runs[1] {
        Run::Steps(at, steps) => {
            assert_eq!(*at, 1);
            let ids: Vec<&str> = steps.iter().map(|step| step.id()).collect();
            assert_eq!(ids, ["t1", "t2"]);
        }
        other => panic!("expected steps, got {other:?}"),
    }
    assert_eq!(runs[2], Run::Text(4, "Achei."));
    assert!(matches!(&runs[3], Run::Steps(5, steps) if steps.len() == 1));
}

#[test]
fn steps_tally_up_by_kind_in_the_order_they_came() {
    let steps = [
        Step::new("t1", StepKind::Run, "cargo build"),
        read("t2", "/p/a.rs"),
        Step::new("t3", StepKind::Run, "cargo test"),
        read("t4", "/p/a.rs"),
        read("t5", "/p/b.rs"),
        edit("t6", "/p/a.rs", "a", "b"),
        edit("t7", "/p/a.rs", "b", "c"),
        Step::new("t8", StepKind::Search, "grep palette"),
    ];
    let steps: Vec<&Step> = steps.iter().collect();
    assert_eq!(
        tally(&steps),
        [
            "Ran 2 commands",
            "read 2 files",
            "edited 1 file",
            "searched once"
        ]
    );

    let one = Step::new("t1", StepKind::Fetch, "Fetch https://zed.dev");
    assert_eq!(tally(&[&one]), ["Fetched 1 page"]);
    assert!(tally(&[]).is_empty());
}

#[test]
fn the_agent_goes_on_by_itself_in_a_reply_of_its_own() {
    let mut chat = chat();
    chat.ask("builda", 110);
    chat.end(End::Done, 120);
    chat.resume(200);
    assert!(chat.is_working());
    assert_eq!(chat.turns(), 1, "the dev wrote nothing");
    let reply = chat.reply_mut().unwrap();
    assert!(reply.is_unasked());
    reply.say("O build terminou.");
    chat.resume(210);
    assert_eq!(chat.entries().len(), 3, "one reply comes in at a time");
    chat.end(End::Done, 230);
    assert_eq!(chat.last_reply().unwrap().secs(), 30);
}

#[test]
fn a_reply_taken_up_with_nothing_to_show_goes() {
    let mut chat = chat();
    chat.ask("builda", 110);
    chat.end(End::Done, 120);
    chat.resume(200);
    chat.end(End::Done, 210);
    assert_eq!(chat.entries().len(), 2);
    assert!(!chat.last_reply().unwrap().is_unasked());
}

fn backgrounded(chat: &mut Chat) {
    chat.ask("builda", 110);
    let mut step = Step::new("t1", StepKind::Run, "cargo build");
    step.set_background(true);
    step.set_status(Status::Running);
    chat.reply_mut().unwrap().step(step);
    assert_eq!(chat.background().count(), 0, "it still runs as a step");
    let step = chat.reply_mut().unwrap().step_mut("t1").unwrap();
    step.set_status(Status::Done);
    chat.end(End::Done, 120);
    assert_eq!(chat.background().count(), 1);
}

#[test]
fn a_command_left_in_the_background_is_told_until_it_ends() {
    let mut chat = chat();
    backgrounded(&mut chat);
    assert!(chat.step_mut("t1").unwrap().in_background());
    chat.step_mut("t1").unwrap().set_background(false);
    assert_eq!(chat.background().count(), 0);
}

#[test]
fn nothing_tells_of_the_background_once_the_agent_is_gone() {
    let mut chat = chat();
    backgrounded(&mut chat);
    chat.forget_background();
    assert_eq!(chat.background().count(), 0);

    let mut chat = self::chat();
    backgrounded(&mut chat);
    chat.settle();
    assert_eq!(chat.background().count(), 0, "nor once the app closed");
}

#[test]
fn a_reply_copies_as_its_words_without_its_steps() {
    let mut chat = chat();
    chat.ask("roda", 110);
    let reply = chat.reply_mut().unwrap();
    reply.say("Vou rodar os testes.\n");
    reply.step(Step::new("t1", StepKind::Run, "cargo test"));
    reply.say("  ");
    reply.step(Step::new("t2", StepKind::Read, "Read a.rs"));
    reply.say("Passaram.");
    assert_eq!(reply.text(), "Vou rodar os testes.\n\nPassaram.");
    assert_eq!(chat.step("t2").unwrap().title(), "Read a.rs");
    assert!(chat.step("t3").is_none());
}

#[test]
fn a_draft_comes_back_with_its_chat() {
    let store = Memory::default();
    let mut chats = Chats::load(Uuid::from_u128(3), Box::new(store.clone())).unwrap();
    let id = chats.create("claude", &PathBuf::from("/p"), 100);
    chats.active_mut().unwrap().ask("oi", 110);
    chats.save(id).unwrap();
    let draft = Draft {
        text: "and then".to_owned(),
        images: vec![PathBuf::from("/kept/1/9.png")],
    };

    chats.set_draft(id, draft.clone()).unwrap();

    let again = Chats::load(Uuid::from_u128(3), Box::new(store)).unwrap();
    assert_eq!(again.get(id).unwrap().draft(), &draft);
}

#[test]
fn a_chat_not_sent_to_keeps_its_draft_only_while_open() {
    let store = Memory::default();
    let mut chats = Chats::load(Uuid::from_u128(4), Box::new(store.clone())).unwrap();
    let id = chats.create("claude", &PathBuf::from("/p"), 100);
    let draft = Draft {
        text: "first words".to_owned(),
        images: Vec::new(),
    };

    chats.set_draft(id, draft.clone()).unwrap();

    assert_eq!(chats.get(id).unwrap().draft(), &draft);
    assert!(store.0.borrow().is_empty());
}

#[test]
fn a_draft_of_blanks_is_empty() {
    let blank = Draft {
        text: "  \n ".to_owned(),
        images: Vec::new(),
    };
    assert!(blank.is_empty());
    assert!(
        !Draft {
            text: String::new(),
            images: vec![PathBuf::from("/a.png")],
        }
        .is_empty()
    );
}

#[test]
fn messages_queued_go_as_one_in_order() {
    let mut chat = chat();
    chat.queue(Message::new("first", vec![PathBuf::from("/a.png")]));
    chat.queue(Message::new("  ", Vec::new()));
    chat.queue(Message::new("second", vec![PathBuf::from("/b.png")]));

    let one = chat.take_queued().unwrap();

    assert_eq!(one.text, "first\n\nsecond");
    assert_eq!(
        one.images,
        [PathBuf::from("/a.png"), PathBuf::from("/b.png")]
    );
    assert!(chat.queued().is_empty());
    assert!(chat.take_queued().is_none());
}

#[test]
fn the_last_message_queued_comes_back_to_be_written_again() {
    let mut chat = chat();
    chat.queue(Message::new("first", Vec::new()));
    chat.queue(Message::new("second", Vec::new()));

    assert_eq!(chat.unqueue_last().unwrap().text, "second");
    assert_eq!(chat.remove_queued(5), None);
    assert_eq!(chat.remove_queued(0).unwrap().text, "first");
    assert!(chat.queued().is_empty());
}
