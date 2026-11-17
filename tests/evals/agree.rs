//! What a hand-written scorer and the case that took its place make of the same artifacts: the
//! builds an eval saved, and those builds spoiled by hand. The two must say the same of every
//! check, or a want is missing or wrong.
use crate::eval::Check;
use tacit::artifact::{Artifact, Node};

/// What each check came to, by name: whether a run that misses it falls short, and whether it
/// was met.
pub type Verdicts = Vec<(&'static str, bool, bool)>;

/// An artifact as a build saved it.
pub fn read(json: &str) -> Artifact {
    serde_json::from_str(json).expect("a saved artifact reads")
}

/// Fails unless the code and the case say the same of every check. Prints what they said, as
/// a table, and returns it.
pub fn agree(build: &str, code: Vec<Check>, case: Vec<Check>) -> Verdicts {
    let code: Verdicts = code.iter().map(Check::verdict).collect();
    let case: Verdicts = case.iter().map(Check::verdict).collect();
    println!("\n{build}");
    for (at, (name, must, pass)) in code.iter().enumerate() {
        let mark = |pass: bool| match (pass, must) {
            (true, _) => "pass",
            (false, true) => "FAIL",
            (false, false) => "miss",
        };
        let said = case.get(at).map_or("none", |said| mark(said.2));
        println!("  {} {said}  {name}", mark(*pass));
    }
    assert_eq!(
        code, case,
        "{build}: the case does not say what the code said"
    );
    code
}

/// The first node of this kind that rests on this thought.
pub fn on<'a>(artifact: &'a mut Artifact, kind: &str, thought: u64) -> &'a mut Node {
    let mut nodes = artifact.nodes.iter_mut();
    let found = nodes.find(|node| node.kind == kind && node.cites.contains(&thought));
    found.unwrap_or_else(|| panic!("no {kind} on thought {thought}"))
}

/// The id of the first node of this kind that rests on this thought.
pub fn id(artifact: &mut Artifact, kind: &str, thought: u64) -> String {
    on(artifact, kind, thought).id.clone()
}

/// A node of this kind, named so and resting on these thoughts, at the top.
pub fn node(id: &str, kind: &str, label: &str, cites: &[u64]) -> Node {
    Node {
        id: id.into(),
        kind: kind.into(),
        label: label.into(),
        cites: cites.to_vec(),
        ..Node::default()
    }
}

/// A way to spoil a build, and what it is called.
pub type Spoil = (&'static str, fn(&mut Artifact));

/// Holds the code and the case to the same verdicts on each build as saved and on each build
/// spoiled each way, with the note shown and without. A spoil must change what the code says,
/// shown or not, or it proves nothing.
pub fn hold(
    builds: &[(&str, &str)],
    spoils: &[Spoil],
    code: fn(&Artifact, bool) -> Vec<Check>,
    case: &dyn Fn(&Artifact, bool) -> Vec<Check>,
) {
    let said = |artifact: &Artifact, build: String, shown: bool| {
        let build = build + if shown { ", note shown" } else { "" };
        agree(&build, code(artifact, shown), case(artifact, shown))
    };
    for (name, json) in builds {
        let built = read(json);
        let was = [false, true].map(|shown| said(&built, name.to_string(), shown));
        for (how, spoil) in spoils {
            let mut spoiled = built.clone();
            spoil(&mut spoiled);
            let is = [false, true].map(|shown| said(&spoiled, format!("{name}, {how}"), shown));
            assert_ne!(was, is, "{name}: that {how} changes nothing");
        }
    }
}
