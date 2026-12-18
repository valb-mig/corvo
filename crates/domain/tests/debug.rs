use corvo_domain::debug::{Next, Stage};

#[test]
fn a_build_that_ends_well_runs_corvo() {
    let mut stage = Stage::Building;
    assert_eq!(stage.exited(Some(0)), Next::Run);
    assert_eq!(stage, Stage::Running);
}

#[test]
fn a_build_that_fails_keeps_its_errors_in_sight() {
    let mut stage = Stage::Building;
    assert_eq!(stage.exited(Some(101)), Next::Keep);
    assert_eq!(stage, Stage::Failed);
}

#[test]
fn a_build_stopped_by_a_signal_closes() {
    let mut stage = Stage::Building;
    assert_eq!(stage.exited(None), Next::Close);
}

#[test]
fn corvo_closed_or_stopped_closes() {
    for code in [Some(0), None] {
        let mut stage = Stage::Running;
        assert_eq!(stage.exited(code), Next::Close);
    }
}

#[test]
fn corvo_that_crashes_keeps_its_output_in_sight() {
    let mut stage = Stage::Running;
    assert_eq!(stage.exited(Some(101)), Next::Keep);
    assert_eq!(stage, Stage::Crashed);
}

#[test]
fn only_a_build_or_a_run_has_a_program_running() {
    assert_eq!(Stage::Building.program(), Some("cargo"));
    assert_eq!(Stage::Running.program(), Some("corvo"));
    assert_eq!(Stage::Failed.program(), None);
    assert_eq!(Stage::Crashed.program(), None);
}
