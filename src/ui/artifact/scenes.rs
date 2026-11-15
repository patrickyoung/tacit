//! Scenes of what each expert builds, so every kind of output can be looked at and
//! photographed without a model: a short talk, and what its expert would make of it.
use super::*;

/// A scene by the name `--scene` knows it by, and what it makes of the window's state.
pub type Scene = (&'static str, fn(&mut State));
/// The demo of the expert at this place in `expert::ALL`, built and open. A scene is a plain
/// function, so each place has one of its own.
fn at<const I: usize>(s: &mut State) {
    *s = State::shown(expert::ALL[I]).staffed();
}
/// A scene function for each place there could be: more experts than these do not compile,
/// and the list is then made longer.
#[rustfmt::skip]
const AT: [fn(&mut State); 32] = [
    at::<0>, at::<1>, at::<2>, at::<3>, at::<4>, at::<5>, at::<6>, at::<7>,
    at::<8>, at::<9>, at::<10>, at::<11>, at::<12>, at::<13>, at::<14>, at::<15>,
    at::<16>, at::<17>, at::<18>, at::<19>, at::<20>, at::<21>, at::<22>, at::<23>,
    at::<24>, at::<25>, at::<26>, at::<27>, at::<28>, at::<29>, at::<30>, at::<31>,
];
/// A scene for every expert there is, in the order of `expert::ALL`: what it makes, built and
/// open, under the name its demo gives. It is made from that list, so a new expert's scene
/// comes with its definition: the window lists these, and every view of each is held to its
/// page.
pub const MADE: &[Scene] = &{
    let mut made = [("", AT[0]); expert::ALL.len()];
    let mut place = 0;
    while place < made.len() {
        made[place] = (expert::ALL[place].demo.scene, AT[place]);
        place += 1;
    }
    made
};

/// What was said after the increment's demo: the room settles what was open, every team says
/// how sure it is, and Platform then loses a person.
const LATER: &[(&str, &str)] = &[
    (
        "Platform takes the secrets store in iteration one, it is five points.",
        "Platform takes the secrets store",
    ),
    (
        "Then the Apple Pay button moves to iteration three.",
        "Apple Pay moves",
    ),
    (
        "The step-up goes to iteration four, so Payments is not over.",
        "Step-up moves",
    ),
    (
        "We accept the risk that the pilot merchants have not signed.",
        "Risk accepted",
    ),
    (
        "Fist of five: Payments four, Web four, Platform three.",
        "The confidence vote",
    ),
    (
        "Platform lost a person: we are down to twenty points, and the load test rig slips to iteration four.",
        "Platform lost a person",
    ),
];

impl State {
    /// A session where the talk turned to `topic` and this was said about it, a thought to a
    /// line with what the map would call it. A line is set aside under the topic, or lies on
    /// the branch of the map it names. The first of them is thought 14.
    fn talked(topic: &str, lines: &[expert::Line]) -> Self {
        let mut s = Self::mapped_demo();
        s.selected = None;
        let session = &mut s.projection.session;
        let mut ops = vec![];
        for line in lines {
            let (thought, concept) = (session.next_id, &line.concept);
            ops.push(match &line.branch {
                Some(branch) => serde_json::json!({"op": "place", "thought": thought,
                    "branch": branch, "concept": concept, "role": "Possibility"}),
                None => serde_json::json!({"op": "park", "thought": thought,
                    "kind": "off_topic", "topic": topic, "concept": concept,
                    "reason": "A different subject from how the team meets and decides."}),
            });
            session.add(&line.words);
        }
        let ops: Vec<tacit::agent::Op> = serde_json::from_value(ops.into()).expect("scene edits");
        *session = tacit::agent::replay(session, &ops).expect("scene map");
        s
    }
    /// What an expert shows of itself: the talk of its demo, and what it made of it, open in
    /// the output the demo names, with the words shown that the node it picks rests on.
    pub fn shown(expert: &'static Expert) -> Self {
        Self::showing(expert, &[])
    }
    /// The same where `later` was said too, as words and what the map calls them, before the
    /// expert built: a scene that goes on from a demo cites those lines in its further turns.
    fn showing(expert: &'static Expert, later: &[(&str, &str)]) -> Self {
        let mut made = expert.demo.read().expect("scene demo");
        made.talk
            .extend(later.iter().map(|(words, concept)| expert::Line {
                words: (*words).into(),
                concept: (*concept).into(),
                branch: None,
            }));
        let mut s = Self::talked(&made.title, &made.talk);
        s.made(expert, made.ops, &made.note, &made.spent);
        if let Some(view) = &made.view {
            let index = expert.views.iter().position(|each| each.name == view);
            s.desk.views.insert(expert.artifact, index.unwrap_or(0));
        }
        if made.picked.is_some() {
            s.desk.picked = made.picked;
        }
        s
    }
    /// A plan built from the mapped conversation, with the words one task rests on shown.
    pub fn plan_demo() -> Self {
        Self::shown(&expert::planner::PLANNER)
    }
    /// A session an eval saved with `save=DIR`, named by `TACIT_SCENE_JOURNAL`, read at its end
    /// with the first artifact it holds open: what a real model built, as the app shows it.
    /// `TACIT_SCENE_VIEW` names the output to read it in. Without a journal it is the plain
    /// demo.
    pub fn saved_demo() -> Self {
        let mut s = Self::demo();
        let saved = std::env::var_os("TACIT_SCENE_JOURNAL")
            .and_then(|path| tacit::timeline::Journal::read(&PathBuf::from(path)).ok())
            .and_then(|journal| journal.at(journal.duration()).ok());
        let Some(saved) = saved else {
            return s;
        };
        s.projection = saved;
        s.selected = None;
        let held = s
            .projection
            .artifacts
            .keys()
            .find_map(|name| expert::keeper(name));
        if let Some(expert) = held {
            let asked = std::env::var("TACIT_SCENE_VIEW").unwrap_or_default();
            let named = |each: &View| each.name.eq_ignore_ascii_case(&asked);
            if let Some(index) = expert.views.iter().position(named) {
                s.desk.views.insert(expert.artifact, index);
            }
            s.open_artifact(expert);
        }
        s.staffed()
    }
    /// The same increment after the room settled what was open and every team said how sure
    /// it was: agreed, and then changed by what Platform said next. The review says what
    /// changed since, and the board marks it.
    pub fn agreed_demo() -> Self {
        let expert = &expert::increment::INCREMENT;
        let mut s = Self::showing(expert, LATER);
        let edits = |ops| serde_json::from_value(ops).expect("scene edits");
        let settled = serde_json::json!([
            {"op": "edit", "id": "secrets", "attrs": {"size": "5"}, "cites": [23, 28]},
            {"op": "link", "from": "secrets", "to": "it-1", "kind": "lands_in"},
            {"op": "settle", "id": "secrets-taken"},
            {"op": "unlink", "from": "apple-pay", "to": "it-1", "kind": "lands_in"},
            {"op": "link", "from": "apple-pay", "to": "it-3", "kind": "lands_in"},
            {"op": "unlink", "from": "step-up", "to": "it-3", "kind": "lands_in"},
            {"op": "link", "from": "step-up", "to": "it-4", "kind": "lands_in"},
            {"op": "edit", "id": "unsigned", "attrs": {"roam": "accepted"}, "cites": [27, 31]},
            {"op": "edit", "id": "payments", "attrs": {"confidence": "4"}, "cites": [15, 32]},
            {"op": "edit", "id": "web", "attrs": {"confidence": "4"}, "cites": [15, 32]},
            {"op": "edit", "id": "platform", "attrs": {"confidence": "3"}, "cites": [15, 32]},
        ]);
        let note = "Settled what was open and took in how sure each team is.";
        s.made(
            expert,
            edits(settled),
            note,
            "2 model calls and 9870 tokens, $0.0221",
        );
        s.agree(expert, true);
        let slipped = serde_json::json!([
            {"op": "unlink", "from": "load-rig", "to": "it-3", "kind": "lands_in"},
            {"op": "link", "from": "load-rig", "to": "it-4", "kind": "lands_in"},
            {"op": "edit", "id": "load-rig", "cites": [22, 33]},
            {"op": "edit", "id": "platform", "attrs": {"capacity": "20"}, "cites": [15, 32, 33]},
        ]);
        let note =
            "Moved the load test rig to iteration four and took Platform down to twenty points.";
        s.made(
            expert,
            edits(slipped),
            note,
            "3 model calls and 14120 tokens, $0.0317",
        );
        s
    }
}
