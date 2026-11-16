use tacit::{
    model::{Role, Session, classify},
    storage,
};
#[test]
fn captures_words_and_interprets_possibilities_before_questions() {
    let mut s = Session::default();
    assert_eq!(s.add("  "), None);
    s.add("What if we invited fewer people?");
    assert_eq!(s.thoughts[0].text, "What if we invited fewer people?");
    assert_eq!(s.thoughts[0].role, Role::Possibility);
    assert_eq!(classify("The butterfly is blue."), Role::Observation);
    assert_eq!(classify("But everyone wants a voice."), Role::Tension);
}
#[test]
fn corrections_are_pinned_and_survive_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nested/session.json");
    let mut s = Session::demo();
    s.move_thought(1);
    assert!(s.thoughts[0].pinned);
    storage::save(&path, &s).unwrap();
    assert_eq!(storage::load(&path).unwrap(), s);
}
#[test]
fn corrupt_or_future_sessions_are_not_silently_reset() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("session.json");
    std::fs::write(&path, b"not json").unwrap();
    assert!(storage::load(&path).is_err());
    let s = Session {
        version: 2,
        ..Session::default()
    };
    assert!(storage::save(&path, &s).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), b"not json");
}

#[test]
fn a_second_writer_cannot_open_the_same_session() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("session.json");
    let lease = storage::lock(&path).unwrap();
    assert!(storage::lock(&path).is_err());
    drop(lease);
    assert!(storage::lock(&path).is_ok());
}

#[test]
fn a_thought_nobody_is_named_for_is_stored_as_it_always_was() {
    use tacit::session_event::SessionEvent;
    let mut s = Session::default();
    s.add("We ship in March.");
    let role = serde_json::to_string(&s.thoughts[0].role).unwrap();
    // The journal's hash is over these bytes: a thought with no speaker has none to store.
    let stored = format!(
        r#"{{"id":1,"text":"We ship in March.","role":{role},"pinned":false,"category":null}}"#
    );
    assert_eq!(serde_json::to_string(&s.thoughts[0]).unwrap(), stored);
    let read: tacit::model::Thought = serde_json::from_str(&stored).unwrap();
    assert_eq!((read.speaker.as_deref(), &read), (None, &s.thoughts[0]));
    // Who said it is stored where a transcript named them, and not as an empty name.
    let said = SessionEvent::spoken(
        &s,
        "The review is done by Wednesday. Then we pilot.",
        Some(" Priya Shah "),
    );
    let s = said.reduce(&s).unwrap();
    assert_eq!(s.thoughts[1].speaker.as_deref(), Some("Priya Shah"));
    assert!(
        serde_json::to_string(&s.thoughts[1])
            .unwrap()
            .contains(r#""speaker":"Priya Shah","id":2"#)
    );
    let nobody = SessionEvent::spoken(&s, "And lunch.", Some("  "));
    assert_eq!(nobody, SessionEvent::capture(&s, "And lunch."));
    // What is cut from a thought was said by whoever said it.
    let cut = SessionEvent::Split {
        source_id: 2,
        original: "The review is done by Wednesday. Then we pilot.".into(),
        chunks: vec![
            "The review is done by Wednesday. ".into(),
            "Then we pilot.".into(),
        ],
    };
    let s = cut.reduce(&s).unwrap();
    let voices: Vec<_> = s.thoughts.iter().map(|t| t.speaker.as_deref()).collect();
    assert_eq!(voices, [None, Some("Priya Shah"), Some("Priya Shah")]);
    assert_eq!(s.thoughts[2].voiced(), "Priya Shah: Then we pilot.");
    assert_eq!(s.thoughts[0].voiced(), "We ship in March.");
}
