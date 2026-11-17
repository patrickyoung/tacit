//! The mind map read as an artifact: what the map agent keeps in the session, held as every
//! expert's work is held, so that it has every shared view and export and every expert reads
//! it as it reads the others. Nothing is stored and nothing of the map agent changes: the map
//! is read again from the session whenever it is wanted ([`read`]).
//!
//! A definition only, and one that is never built: no model is asked for a map through the
//! expert loop. So it is not among `super::ALL`, and `super::find` and `super::keeper` do not
//! know it either: the Make page, the scenes and the evals follow those, and nobody makes the
//! map. It is always there.
use super::{Attr, Demo, Expert, Family, Kind, LinkKind, Reads, Rule, View, Wants};
use crate::agent::{MAX_ROOTS, health::SPAN};
use crate::artifact::{self, Artifact, Link, Node};
use crate::ask::wire::{clip, shorten, slug};
use crate::model::{MAX_CATEGORY_DEPTH, ParkKind, Role, Session, Thought};
use std::collections::{BTreeMap, BTreeSet};

/// The id of the node that holds what the map is about.
pub const SUBJECT: &str = "subject";

const SPEAKER: Attr = Attr {
    name: "speaker",
    says: "who said it, where what was read names them",
    reads: Reads::Text,
};
const KINDS: &[Kind] = &[
    Kind {
        name: "subject",
        says: "What the map is about: its focus, with the one ordering idea its main branches share and the reading of the whole as its text.",
        under: &[],
        top: true,
        attrs: &[Attr {
            name: "principle",
            says: "the one ordering idea its main branches share",
            reads: Reads::Text,
        }],
        cites: false,
    },
    Kind {
        name: "branch",
        says: "A theme of the map: a main branch under the subject, or a sub-branch under another branch.",
        under: &["subject", "branch"],
        top: true,
        attrs: &[],
        cites: false,
    },
    Kind {
        name: "thought",
        says: "One thing said, under its branch, or at the top while it waits for one. Its label is the map's name for it and its text the words, where the two differ.",
        under: &["branch"],
        top: true,
        attrs: &[
            Attr {
                name: "role",
                says: "what it does in the talk",
                reads: Reads::One(&["observation", "question", "tension", "possibility"]),
            },
            SPEAKER,
        ],
        cites: true,
    },
    Kind {
        name: "aside",
        says: "A thought waiting beside the map, with why it waits and the topic it is kept under. Its text is the reason.",
        under: &[],
        top: true,
        attrs: &[
            Attr {
                name: "why",
                says: "why it waits",
                reads: Reads::One(&["later", "off_topic", "aside"]),
            },
            Attr {
                name: "topic",
                says: "the keyword the asides about one subject share",
                reads: Reads::Text,
            },
            SPEAKER,
        ],
        cites: true,
    },
];
const LINKS: &[LinkKind] = &[LinkKind {
    name: "relates",
    says: "The map ties the first thought to the second, in the words of its label.",
    from: &["thought"],
    to: &["thought"],
    loops: true,
}];
const VIEWS: &[View] = &[
    View {
        name: "Map",
        family: Family::Outline,
    },
    View {
        name: "Thoughts",
        family: Family::Table {
            rows: &["thought"],
            columns: &["role", "speaker"],
        },
    },
    View {
        name: "Asides",
        family: Family::Table {
            rows: &["aside"],
            columns: &["why", "topic"],
        },
    },
    View {
        name: "Tree",
        family: Family::Graph {
            boxes: &["subject", "branch", "thought"],
            arrows: artifact::PARENT,
        },
    },
];

/// The map agent's own checklist (`crate::agent::health`), in its words, as far as rules can
/// say it: three to seven main branches, about seven items to a branch, and a stated focus and
/// ordering principle.
const RULES: &[Rule] = &[
    Rule {
        strain: "wide",
        kinds: &["subject"],
        wants: Wants::Under {
            of: &["branch"],
            least: 0,
            most: MAX_ROOTS,
        },
        says: "More main branches hang from this than the three to seven a map reads best with",
        advice: "Merge two only if they cover the same part of the subject.",
        ..Rule::BASE
    },
    Rule {
        strain: "packed",
        kinds: &["branch"],
        wants: Wants::Under {
            of: &[],
            least: 0,
            most: SPAN,
        },
        says: "These branches have more than seven items directly under them",
        advice: "Group them into two or three sub-branches named for what they share.",
        ..Rule::BASE
    },
    Rule {
        strain: "aimless",
        kinds: &["subject"],
        wants: Wants::Any,
        says: "The map has no stated focus yet",
        advice: "Say in a line what the map is about.",
        ..Rule::BASE
    },
    Rule {
        strain: "unordered",
        kinds: &["subject"],
        wants: Wants::Attr("principle"),
        says: "The map has no stated ordering principle yet",
        advice: "Find the one ordering idea that divides the subject into three to seven.",
        ..Rule::BASE
    },
];

const BUILDER: &str = "The map is not built by an expert. The map agent keeps it as the talk goes on, and it is read from the session as it stands: its subject, its branches, each thought under its branch, the asides waiting beside it and what the map ties together.";
const GROUNDING: &str = "Every thought on the map is something said; the subject and the branches are the map agent's own grouping of it.";

/// The map, as an artifact is defined. It is read, never built.
pub static MAP: Expert = Expert {
    id: "mapper",
    artifact: "map",
    name: "Mind map",
    says: "The map of the conversation: its subject, its branches and every thought on them.",
    method: 1,
    kinds: KINDS,
    links: LINKS,
    builder: BUILDER,
    grounding: GROUNDING,
    rules: RULES,
    views: VIEWS,
    demo: Demo {
        scene: "mapped",
        made: include_str!("demo/map.json"),
    },
    ..Expert::BASE
};

/// The map as every expert's work is held. Pure, and the same for the same session.
///
/// Whatever the session holds, what comes back is a structure `Artifact::validate` takes: a
/// branch keeps its id where that is a node's id no thought and no subject could take, and is
/// otherwise renamed `b-…`; text is cut to what a node holds; what the structure could not
/// hold (a loop of branches, a thought twice, a link to nothing) is left where it does no harm
/// or left out.
pub fn read(session: &Session) -> Artifact {
    let mut nodes: Vec<Node> = vec![];
    let charter = session.charter.as_ref();
    let focus = charter.map(|charter| clip(&charter.focus, artifact::MAX_LABEL));
    let subject = focus.filter(|focus| !focus.is_empty()).map(|focus| {
        let charter = charter.expect("a focus is the charter's");
        let mut attrs = BTreeMap::new();
        let principle = clip(&charter.principle, artifact::MAX_VALUE);
        if !principle.is_empty() {
            attrs.insert("principle".to_owned(), principle);
        }
        Node {
            id: SUBJECT.into(),
            kind: "subject".into(),
            label: focus,
            body: cut(charter.narrative.trim(), artifact::MAX_BODY),
            attrs,
            ..Node::default()
        }
    });
    let main = subject.as_ref().map(|subject| subject.id.clone());
    nodes.extend(subject);

    // Each theme's id as a node's: its own where it can be, and else one made from it.
    let categories = &session.categories;
    let thoughtish = |id: &str| {
        let number = id.strip_prefix('t').unwrap_or_default();
        !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit())
    };
    let free = |id: &str| id != SUBJECT && !thoughtish(id) && artifact::slug("", id).is_ok();
    let mut used = BTreeSet::new();
    let mut ids: Vec<Option<String>> = categories
        .iter()
        .map(|c| (free(&c.id) && used.insert(c.id.clone())).then(|| c.id.clone()))
        .collect();
    for (at, id) in ids.iter_mut().enumerate() {
        if id.is_none() {
            let base = format!("b-{}", slug(&categories[at].id, "branch"));
            let base = base[..base.len().min(50)].trim_end_matches('-').to_owned();
            let mut made = base.clone();
            for count in 2.. {
                if used.insert(made.clone()) {
                    break;
                }
                made = format!("{base}-{count}");
            }
            *id = Some(made);
        }
    }
    let ids: Vec<String> = ids.into_iter().flatten().collect();
    // A theme is found by its id as the session spells it: the first that has it.
    let index = |raw: &str| categories.iter().position(|c| c.id == raw);
    // A theme sits under its parent where its line up to a main theme is as the map allows:
    // short, and no loop. Otherwise it stands as a main theme itself.
    let rooted = |at: usize| {
        let (mut at, mut seen) = (at, BTreeSet::from([at]));
        loop {
            match categories[at].parent.as_deref().map(index) {
                None => return true,
                Some(None) => return false,
                Some(Some(up)) if !seen.insert(up) || seen.len() > MAX_CATEGORY_DEPTH => {
                    return false;
                }
                Some(Some(up)) => at = up,
            }
        }
    };
    for (at, category) in categories.iter().enumerate() {
        let up = category.parent.as_deref().and_then(index);
        let parent = match up.filter(|_| rooted(at)) {
            Some(up) => Some(ids[up].clone()),
            None => main.clone(),
        };
        let name = clip(&category.name, artifact::MAX_LABEL);
        nodes.push(Node {
            id: ids[at].clone(),
            kind: "branch".into(),
            label: if name.is_empty() {
                ids[at].clone()
            } else {
                name
            },
            parent,
            ..Node::default()
        });
    }

    // Every thought, on the map or waiting beside it, once.
    let mut placed = BTreeSet::new();
    for thought in &session.thoughts {
        if nodes.len() >= artifact::MAX_NODES || !placed.insert(thought.id) {
            continue;
        }
        let mut node = said(session, thought);
        node.kind = "thought".into();
        node.attrs.insert("role".into(), role(thought.role).into());
        if thought.concept.is_some() {
            node.body = cut(&thought.text, artifact::MAX_BODY);
        }
        let at = thought.category.as_deref().and_then(index);
        node.parent = at.map(|at| ids[at].clone());
        // Where the user placed it, it stays.
        if thought.pinned && node.parent.is_some() {
            node.kept.insert(artifact::PARENT.into());
        }
        nodes.push(node);
    }
    for parked in &session.parked {
        let thought = &parked.thought;
        if nodes.len() >= artifact::MAX_NODES || !placed.insert(thought.id) {
            continue;
        }
        let mut node = said(session, thought);
        node.kind = "aside".into();
        node.attrs.insert("why".into(), why(parked.kind).into());
        let topic = clip(&parked.topic, artifact::MAX_VALUE);
        if !topic.is_empty() {
            node.attrs.insert("topic".into(), topic);
        }
        node.body = cut(parked.reason.trim(), artifact::MAX_BODY);
        // The user decided it stays aside.
        if parked.held {
            node.kept.insert(artifact::PARENT.into());
        }
        nodes.push(node);
    }

    // What the map ties together, between two thoughts it holds, once for each pair.
    let mut links = vec![];
    let mut tied = BTreeSet::new();
    let ties = charter.map_or(&[][..], |charter| charter.links.as_slice());
    for tie in ties {
        let (from, to) = (format!("t{}", tie.from), format!("t{}", tie.to));
        let held = |id: &str| nodes.iter().any(|node| node.id == id);
        if from == to || !held(&from) || !held(&to) || !tied.insert((tie.from, tie.to)) {
            continue;
        }
        if links.len() < artifact::MAX_LINKS {
            let label = clip(&tie.label, artifact::MAX_LINK_LABEL);
            let kind = "relates".into();
            links.push(Link {
                from,
                to,
                kind,
                label,
            });
        }
    }

    // What the user asked of the map, as they put it, the latest that an artifact keeps.
    let directions = session.directions.iter();
    let directions = directions.filter_map(|told| {
        artifact::direction(&cut(told.trim(), artifact::MAX_DIRECTION))
            .ok()
            .map(str::to_owned)
    });
    let mut directions: Vec<String> = directions.collect();
    let over = directions.len().saturating_sub(artifact::MAX_DIRECTIONS);
    directions.drain(..over);

    Artifact {
        expert: MAP.id.into(),
        title: clip(&session.title, artifact::MAX_TITLE),
        nodes,
        links,
        seen: session.next_id,
        directions,
        ..Artifact::default()
    }
}

/// A thought as a node: its id, its name on one line, who said it, and what it rests on, as
/// an expert reads it (`super::said`): the words folded into it, each under its own number,
/// or else its own.
fn said(session: &Session, thought: &Thought) -> Node {
    let label = match shorten(thought.map_label(), artifact::MAX_LABEL - 1) {
        label if label.is_empty() => shorten(&thought.text, artifact::MAX_LABEL - 1),
        label => label,
    };
    let folded: Option<Vec<u64>> = thought
        .evidence
        .iter()
        .map(|key| {
            let id = key.strip_prefix("thought-")?.parse().ok()?;
            session.sources.contains_key(key).then_some(id)
        })
        .collect();
    let mut cites = match folded {
        Some(folded) if !folded.is_empty() => folded,
        _ => vec![thought.id],
    };
    let mut seen = BTreeSet::new();
    cites.retain(|id| seen.insert(*id));
    cites.truncate(artifact::MAX_CITES);
    let mut attrs = BTreeMap::new();
    let speaker = clip(
        thought.speaker.as_deref().unwrap_or_default(),
        artifact::MAX_VALUE,
    );
    if !speaker.is_empty() {
        attrs.insert(SPEAKER.name.to_owned(), speaker);
    }
    Node {
        id: format!("t{}", thought.id),
        label: if label.is_empty() {
            format!("#{}", thought.id)
        } else {
            label
        },
        attrs,
        cites,
        ..Node::default()
    }
}
/// Text cut to what a node holds.
fn cut(text: &str, most: usize) -> String {
    let cut: String = text.chars().take(most).collect();
    cut.trim_end().to_owned()
}
fn role(role: Role) -> &'static str {
    match role {
        Role::Observation => "observation",
        Role::Question => "question",
        Role::Tension => "tension",
        Role::Possibility => "possibility",
    }
}
fn why(kind: ParkKind) -> &'static str {
    match kind {
        ParkKind::Later => "later",
        ParkKind::OffTopic => "off_topic",
        ParkKind::Aside => "aside",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Category, Charter, Relationship};

    fn branch(id: &str, name: &str, parent: Option<&str>) -> Category {
        Category {
            parent: parent.map(Into::into),
            illustration: None,
            motif: None,
            id: id.into(),
            name: name.into(),
        }
    }
    /// A map with something of everything: a subject, a main branch with a sub-branch, thoughts
    /// placed, one pinned, one waiting, one said by someone named and one folded from two, two
    /// asides, one of them held, a tie between two thoughts and an instruction.
    fn mapped() -> Session {
        let mut session = Session {
            title: "Make room for meaningful work".into(),
            ..Session::default()
        };
        for text in [
            "Our calendars keep filling with meetings.",
            "Why is it unclear who can decide?",
            "What if each decision had one owner?",
            "Hybrid days might change all of this.",
            "Hang on, did everyone get the invite?",
            "We invite everyone\njust in case.",
        ] {
            session.add(text);
        }
        session.categories = vec![
            branch("load", "Meeting load", None),
            branch("ownership", "Decision ownership", None),
            branch("owners", "Owners", Some("ownership")),
        ];
        let place = |session: &mut Session, id: u64, category: &str, concept: &str| {
            let thought = session.thoughts.iter_mut().find(|t| t.id == id).unwrap();
            thought.category = Some(category.into());
            thought.concept = Some(concept.into());
        };
        place(&mut session, 1, "load", "Calendars fill up");
        place(&mut session, 2, "ownership", "Who decides?");
        place(&mut session, 3, "owners", "One owner per decision");
        session.thoughts[2].pinned = true;
        session.thoughts[0].speaker = Some("Dana".into());
        session.thoughts[1].evidence = vec!["thought-2".into(), "thought-7".into()];
        session
            .sources
            .insert("thought-2".into(), "Who decides?".into());
        session
            .sources
            .insert("thought-7".into(), "Nobody knows who decides.".into());
        session.next_id = 8;
        session
            .park(4, ParkKind::Later, "Hybrid", "No home for it yet", false)
            .unwrap();
        session
            .park(5, ParkKind::Aside, "Invites", "Housekeeping", true)
            .unwrap();
        session.charter = Some(Charter {
            focus: "Making room for meaningful work".into(),
            principle: "What crowds the week, then what gives it back".into(),
            narrative: "Meetings crowd the week.\n\nOwners would give it back.".into(),
            links: vec![Relationship {
                from: 3,
                to: 2,
                label: "answers".into(),
            }],
        });
        session.directions = vec!["  Keep it to three branches.  ".into()];
        session.validate().unwrap();
        session
    }

    #[test]
    fn the_map_reads_as_an_artifact_the_structure_takes() {
        let map = read(&mapped());
        map.validate().unwrap();
        assert_eq!(map.expert, "mapper");
        assert_eq!(map.title, "Make room for meaningful work");
        assert_eq!(map.seen, 8);
        assert_eq!(map.directions, ["Keep it to three branches."]);
        // The subject, the branches under it, and each thought where the map has it.
        let at = |id: &str| {
            let node = map.node(id).unwrap();
            (node.kind.as_str(), node.parent.as_deref())
        };
        assert_eq!(at(SUBJECT), ("subject", None));
        assert_eq!(at("load"), ("branch", Some(SUBJECT)));
        assert_eq!(at("owners"), ("branch", Some("ownership")));
        assert_eq!(at("t1"), ("thought", Some("load")));
        assert_eq!(at("t6"), ("thought", None));
        assert_eq!(at("t4"), ("aside", None));
        let subject = map.node(SUBJECT).unwrap();
        assert_eq!(subject.label, "Making room for meaningful work");
        assert_eq!(
            subject.attrs["principle"],
            "What crowds the week, then what gives it back"
        );
        assert!(subject.body.starts_with("Meetings crowd the week."));
        // A thought is named as the map names it, with its words beneath; one that has no
        // other name is its words, on one line.
        let calendars = map.node("t1").unwrap();
        assert_eq!(calendars.label, "Calendars fill up");
        assert_eq!(calendars.body, "Our calendars keep filling with meetings.");
        assert_eq!(calendars.attrs["role"], "observation");
        assert_eq!(calendars.attrs["speaker"], "Dana");
        assert_eq!(calendars.cites, [1]);
        let invited = map.node("t6").unwrap();
        assert_eq!(invited.label, "We invite everyone just in case.");
        assert!(invited.body.is_empty());
        // A thought folded from two rests on both, as an expert reads them.
        assert_eq!(map.node("t2").unwrap().cites, [2, 7]);
        let later = map.node("t4").unwrap();
        assert_eq!(later.attrs["why"], "later");
        assert_eq!(later.attrs["topic"], "Hybrid");
        assert_eq!(later.body, "No home for it yet");
        assert_eq!(later.cites, [4]);
        let tie = Link {
            from: "t3".into(),
            to: "t2".into(),
            kind: "relates".into(),
            label: "answers".into(),
        };
        assert_eq!(map.links, [tie]);
    }
    #[test]
    fn every_thought_parked_or_not_is_one_node() {
        let session = mapped();
        let map = read(&session);
        let parked = session.parked.iter().map(|parked| &parked.thought);
        let all: Vec<&Thought> = session.thoughts.iter().chain(parked).collect();
        assert_eq!(all.len(), 6);
        for thought in all {
            let id = format!("t{}", thought.id);
            let nodes = map.nodes.iter().filter(|node| node.id == id);
            assert_eq!(nodes.count(), 1, "{id}");
        }
        let said = |node: &&Node| matches!(node.kind.as_str(), "thought" | "aside");
        assert_eq!(map.nodes.iter().filter(said).count(), 6);
    }
    #[test]
    fn a_pinned_thought_is_kept_in_its_place() {
        let map = read(&mapped());
        let pinned = map.node("t3").unwrap();
        assert_eq!(pinned.parent.as_deref(), Some("owners"));
        assert_eq!(pinned.kept, BTreeSet::from([artifact::PARENT.to_owned()]));
        assert!(map.node("t1").unwrap().kept.is_empty());
    }
    #[test]
    fn a_held_aside_is_kept() {
        let map = read(&mapped());
        let held = map.node("t5").unwrap();
        assert_eq!(held.kind, "aside");
        assert_eq!(held.kept, BTreeSet::from([artifact::PARENT.to_owned()]));
        assert!(map.node("t4").unwrap().kept.is_empty());
    }
    #[test]
    fn the_map_is_read_the_same_every_time() {
        let session = mapped();
        assert_eq!(read(&session), read(&session));
        assert_eq!(read(&Session::default()), read(&Session::default()));
    }
    #[test]
    fn the_definition_of_the_map_checks() {
        MAP.check().unwrap();
        // Nobody makes the map: it is known to no list of what can be made.
        assert!(super::super::ALL.iter().all(|expert| expert.id != MAP.id));
        assert!(super::super::find(MAP.id).is_none());
        assert!(super::super::keeper(MAP.artifact).is_none());
    }
    #[test]
    fn ids_never_collide_whatever_a_session_holds() {
        // Branch ids the session allows and an artifact does not, and ids a thought or the
        // subject would take.
        let mut session = mapped();
        session.categories = vec![
            branch("t1", "Thought-like", None),
            branch(SUBJECT, "Subject-like", None),
            branch("Big Theme!", "Shouting", Some("t1")),
            branch("b-big-theme", "Taken already", None),
            branch("b-t1", "Taken too", None),
            branch("ünïcode", "Unicode", None),
            branch("x".repeat(60).as_str(), "Long", None),
        ];
        for thought in &mut session.thoughts {
            thought.category = Some("Big Theme!".into());
            thought.pinned = false;
        }
        session.validate().unwrap();
        let map = read(&session);
        map.validate().unwrap();
        let ids: BTreeSet<&str> = map.nodes.iter().map(|node| node.id.as_str()).collect();
        assert_eq!(ids.len(), map.nodes.len());
        assert_eq!(map.nodes.len(), 1 + 7 + 6);
        // A thought keeps its id, and the branch that would have taken it is renamed; the
        // thoughts still sit under the branch they were filed under, and it under its parent.
        assert_eq!(map.node("t1").unwrap().kind, "thought");
        assert_eq!(map.node(SUBJECT).unwrap().kind, "subject");
        let shouting = map
            .nodes
            .iter()
            .find(|node| node.label == "Shouting")
            .unwrap();
        assert_eq!(map.node("t2").unwrap().parent, Some(shouting.id.clone()));
        let parent = shouting.parent.as_deref().and_then(|id| map.node(id));
        assert_eq!(parent.map(|node| node.label.as_str()), Some("Thought-like"));

        // A session that was never checked: a theme twice, a loop of themes, a thought filed
        // under a theme there is not, and the same thought twice.
        let mut broken = mapped();
        broken.categories = vec![
            branch("a", "A", Some("b")),
            branch("b", "B", Some("a")),
            branch("a", "A again", None),
        ];
        broken.thoughts[0].category = Some("nowhere".into());
        let twice = broken.thoughts[1].clone();
        broken.thoughts.push(twice);
        let map = read(&broken);
        map.validate().unwrap();
        assert_eq!(map.node("t1").unwrap().parent, None);
    }
    #[test]
    fn the_rules_find_too_many_main_branches_and_a_crowded_branch() {
        let mut session = mapped();
        session.categories = (1..=8)
            .map(|at| branch(&format!("theme-{at}"), &format!("Theme {at}"), None))
            .collect();
        for _ in 0..8 {
            session.add("Another thing about the first theme.");
        }
        for thought in &mut session.thoughts {
            thought.category = Some("theme-1".into());
            thought.pinned = false;
        }
        session.validate_midway().unwrap();
        let map = read(&session);
        let found = super::super::findings(&MAP, &map, &session);
        let notes: Vec<String> = found.iter().map(|finding| finding.note()).collect();
        assert_eq!(
            notes,
            [
                "More main branches hang from this than the three to seven a map reads best with: subject. Merge two only if they cover the same part of the subject.",
                "These branches have more than seven items directly under them: theme-1. Group them into two or three sub-branches named for what they share.",
            ]
        );
        // A map with no focus says so, and one with no ordering idea says that.
        session.charter = None;
        let map = read(&session);
        let found = super::super::findings(&MAP, &map, &session);
        let strains: Vec<&str> = found.iter().map(|finding| finding.strain).collect();
        assert_eq!(strains, ["packed", "aimless"]);
        session.charter = Some(Charter {
            focus: "Meetings".into(),
            ..Charter::default()
        });
        let map = read(&session);
        let found = super::super::findings(&MAP, &map, &session);
        let strains: Vec<&str> = found.iter().map(|finding| finding.strain).collect();
        assert_eq!(strains, ["wide", "packed", "unordered"]);
        // The map in the shape the agent aims for finds nothing.
        let fine = mapped();
        assert!(super::super::findings(&MAP, &read(&fine), &fine).is_empty());
    }
    #[test]
    fn an_empty_session_reads_as_an_empty_map() {
        let map = read(&Session::default());
        map.validate().unwrap();
        assert!(map.nodes.is_empty() && map.links.is_empty());
        assert_eq!(map.title, "A thought taking shape");
    }
}
