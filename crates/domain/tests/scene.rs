use corvo_domain::keymap::Command;
use corvo_domain::{Front, Over, Palette, Scene, Toggled};

#[test]
fn starts_on_the_home_with_no_palette() {
    let scene = Scene::new();
    assert_eq!(scene.over(), None);
    assert_eq!(scene.palette(), None);
    assert_eq!(scene.front(false), Front::Home);
    assert!(!scene.over_home(false));
}

#[test]
fn one_window_at_a_time_over_the_home() {
    let mut scene = Scene::new();
    scene.bring(Over::Chat);
    scene.bring(Over::Git);
    assert_eq!(scene.over(), Some(Over::Git));
    assert!(!scene.is(Over::Chat));
    assert_eq!(scene.front(false), Front::Git);
    assert!(scene.over_home(false));
}

#[test]
fn the_code_shown_is_in_front_of_any_window() {
    let mut scene = Scene::new();
    assert_eq!(scene.front(true), Front::Code);
    assert!(scene.over_home(true));
    scene.bring(Over::Terminal);
    assert_eq!(scene.front(true), Front::Code);
}

#[test]
fn closing_a_window_closes_the_palette_and_leaves_another_window() {
    let mut scene = Scene::new();
    scene.bring(Over::Git);
    scene.toggle_palette(Palette::Window);

    assert!(!scene.close(Over::Chat));
    assert_eq!(scene.over(), Some(Over::Git));
    assert_eq!(scene.palette(), None);

    scene.toggle_palette(Palette::Window);
    assert!(scene.close(Over::Git));
    assert_eq!(scene.over(), None);
    assert_eq!(scene.palette(), None);
}

#[test]
fn clearing_puts_the_window_away_and_leaves_the_palette() {
    let mut scene = Scene::new();
    scene.bring(Over::Chat);
    scene.toggle_palette(Palette::Corvo);

    assert_eq!(scene.clear(), Some(Over::Chat));
    assert_eq!(scene.clear(), None);
    assert_eq!(scene.palette(), Some(Palette::Corvo));
}

#[test]
fn the_palette_opens_closes_and_gives_way_to_the_other() {
    let mut scene = Scene::new();
    assert_eq!(scene.toggle_palette(Palette::Window), Toggled::Opened);
    assert_eq!(scene.toggle_palette(Palette::Corvo), Toggled::Switched);
    assert_eq!(scene.palette(), Some(Palette::Corvo));
    assert_eq!(scene.toggle_palette(Palette::Corvo), Toggled::Closed);
    assert_eq!(scene.palette(), None);

    assert!(!scene.close_palette());
    scene.toggle_palette(Palette::Window);
    assert!(scene.close_palette());
    assert_eq!(scene.palette(), None);
}

#[test]
fn every_window_but_the_home_has_a_command_to_bring_it() {
    for front in Front::ALL {
        assert_eq!(front.command().is_none(), front == Front::Home, "{front:?}");
    }
    assert_eq!(Front::Git.command(), Some(Command::ShowGit));
    assert_eq!(Front::from(Over::Terminal), Front::Terminal);
}
