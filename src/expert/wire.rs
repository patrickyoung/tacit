//! What an expert's model writes, and how it becomes edits. Every expert answers in one shape
//! (`super::prompt::schema`). It is read the generous way, because a refused edit costs
//! another round trip: a null is an empty value, a thought's number may come quoted or with
//! its `#`, an id may come in the brackets the brief shows it in, a node may be named by its
//! label, an estimate may come with its "about", a note may be named by its title, and a
//! thought that was never shown is not cited, as a note that was never opened is not followed.
//! What is kept is the user's to say, so an answer is heard on it only in a turn made on their
//! instruction.
use super::{Expert, Kind, Reads, Shown, day};
use crate::agent::wire::first;
use crate::artifact::{self, Artifact, Link, Node, Op, Question};
use crate::knowledge::id_of;
use serde::{Deserialize, Deserializer};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

fn lenient<'de, D: Deserializer<'de>, T: Deserialize<'de> + Default>(d: D) -> Result<T, D::Error> {
    Ok(Option::<T>::deserialize(d)?.unwrap_or_default())
}
/// The thoughts cited, however they were written: `12`, `"12"` or `"#12"`, one or a list. One
/// that cannot be read is passed over, and one named twice counts once.
fn numbers<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<u64>, D::Error> {
    let number = |value: &Value| match value {
        Value::Number(number) => number.as_u64(),
        Value::String(text) => text.trim().trim_start_matches('#').parse().ok(),
        _ => None,
    };
    let written = Value::deserialize(d)?;
    let each = match &written {
        Value::Array(all) => all.as_slice(),
        one => std::slice::from_ref(one),
    };
    let mut numbers = vec![];
    for id in each.iter().filter_map(number) {
        if !numbers.contains(&id) {
            numbers.push(id);
        }
    }
    Ok(numbers)
}
/// A yes or a no, however it was written. Anything else is a no.
fn yes<'de, D: Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::Bool(yes) => yes,
        Value::String(text) => text.trim().eq_ignore_ascii_case("true"),
        _ => false,
    })
}
/// The ids of nodes or of notes, one or a list.
fn ids<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    let text = |value: Value| match value {
        Value::String(text) => Some(text),
        _ => None,
    };
    Ok(match Value::deserialize(d)? {
        Value::Array(all) => all.into_iter().filter_map(text).collect(),
        one => text(one).into_iter().collect(),
    })
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Pair {
    #[serde(deserialize_with = "lenient")]
    name: String,
    #[serde(deserialize_with = "lenient")]
    value: String,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct Add {
    #[serde(deserialize_with = "numbers")]
    cites: Vec<u64>,
    #[serde(deserialize_with = "ids")]
    follows: Vec<String>,
    #[serde(deserialize_with = "lenient")]
    id: String,
    #[serde(deserialize_with = "lenient")]
    kind: String,
    #[serde(deserialize_with = "lenient")]
    label: String,
    #[serde(deserialize_with = "lenient")]
    set: Vec<Pair>,
    #[serde(deserialize_with = "lenient")]
    text: String,
    under: Option<String>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct Change {
    #[serde(deserialize_with = "numbers")]
    cites: Vec<u64>,
    #[serde(deserialize_with = "ids")]
    follows: Vec<String>,
    #[serde(deserialize_with = "lenient")]
    id: String,
    #[serde(deserialize_with = "lenient")]
    kind: String,
    label: Option<String>,
    #[serde(deserialize_with = "lenient")]
    set: Vec<Pair>,
    text: Option<String>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct Shift {
    #[serde(deserialize_with = "lenient")]
    id: String,
    under: Option<String>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct Nodes {
    #[serde(deserialize_with = "lenient")]
    add: Vec<Add>,
    #[serde(deserialize_with = "lenient")]
    change: Vec<Change>,
    #[serde(deserialize_with = "ids")]
    keep: Vec<String>,
    #[serde(rename = "move", deserialize_with = "lenient")]
    moves: Vec<Shift>,
    #[serde(deserialize_with = "lenient")]
    order: Vec<Vec<String>>,
    #[serde(deserialize_with = "ids")]
    release: Vec<String>,
    #[serde(deserialize_with = "lenient")]
    remove: Vec<String>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct Asked {
    #[serde(deserialize_with = "ids")]
    about: Vec<String>,
    #[serde(deserialize_with = "numbers")]
    cites: Vec<u64>,
    #[serde(deserialize_with = "ids")]
    follows: Vec<String>,
    #[serde(deserialize_with = "lenient")]
    id: String,
    #[serde(deserialize_with = "lenient")]
    text: String,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct Questions {
    #[serde(deserialize_with = "lenient")]
    ask: Vec<Asked>,
    #[serde(deserialize_with = "lenient")]
    settle: Vec<String>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct Joined {
    #[serde(deserialize_with = "lenient")]
    from: String,
    #[serde(deserialize_with = "lenient")]
    kind: String,
    #[serde(deserialize_with = "lenient")]
    label: String,
    #[serde(deserialize_with = "lenient")]
    to: String,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct Relations {
    #[serde(deserialize_with = "lenient")]
    link: Vec<Joined>,
    #[serde(deserialize_with = "lenient")]
    unlink: Vec<Joined>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct Answer {
    aim: Option<String>,
    #[serde(deserialize_with = "lenient")]
    nodes: Nodes,
    #[serde(deserialize_with = "lenient")]
    questions: Questions,
    #[serde(deserialize_with = "lenient")]
    relations: Relations,
    #[serde(deserialize_with = "yes")]
    remember: bool,
    title: Option<String>,
}

fn clean(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
fn some(text: Option<String>) -> Option<String> {
    text.map(|text| clean(&text))
        .filter(|text| !text.is_empty())
}
fn clip(text: &str, max: usize) -> String {
    let cut: String = clean(text).chars().take(max).collect();
    cut.trim_end().to_owned()
}
/// A node's longer text: its lines kept, cut where an artifact stops holding it.
fn body(text: &str) -> String {
    let cut: String = text.trim().chars().take(artifact::MAX_BODY).collect();
    cut.trim_end().to_owned()
}
/// A kind, an attribute or a link's kind as a vocabulary spells its words.
fn word(text: &str) -> String {
    text.trim().to_lowercase()
}
/// A name as an id is written, or `spare` when nothing of it can be one.
fn slug(text: &str, spare: &str) -> String {
    let mut out = String::new();
    for c in text.trim().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    out.truncate(60);
    let out = out.trim_end_matches('-');
    if out.is_empty() {
        spare.into()
    } else {
        out.into()
    }
}
/// The id inside `[sign-lease] task: Sign the lease`, `[sign-lease]` or `sign-lease`.
fn bare(id: &str) -> String {
    let id = id.trim();
    let inner = id.strip_prefix('[').and_then(|rest| rest.split_once(']'));
    inner
        .map_or(id, |(inner, _)| inner)
        .trim_matches(['[', ']', '#', ' '])
        .to_owned()
}

/// A span as the vocabulary writes it: in lower case, and without the "about" an estimate is
/// said with, so that `About a week` is `1 week`. What does not come to a span stays as it was
/// written, for its refusal to name.
fn span(value: &str) -> String {
    let value = value.to_lowercase();
    let mut plain = value.trim_start_matches(['~', ' ']);
    for hedge in ["about ", "around ", "roughly ", "approximately "] {
        plain = plain.strip_prefix(hedge).unwrap_or(plain);
    }
    let plain = match plain.split_once(' ') {
        Some(("a" | "an" | "one", unit)) => format!("1 {unit}"),
        _ => plain.to_owned(),
    };
    if day::span(&plain) { plain } else { value }
}

/// A whole number as it is held: `8 points` is `8`. What opens with no number stays as it was
/// written, for its refusal to name.
fn count(value: &str) -> String {
    let first = value.split_whitespace().next().unwrap_or_default();
    match crate::expert::count(first) {
        Some(count) => count.to_string(),
        None => value.to_owned(),
    }
}

/// What an answer sets on a node: the values its kind holds, by name, and those it will not.
type Set = (BTreeMap<String, String>, Vec<(String, String)>);
/// What an answer sets on a node of some kind, tidied: one line each, and in lower case where
/// the vocabulary reads a level or a span. A value the kind will not hold is kept apart, to
/// travel as an edit of its own: its refusal then names the value, and does not take the node
/// or the rest of a change with it.
fn set(expert: &Expert, kind: &str, pairs: &[Pair]) -> Set {
    let kind = expert.kind(kind);
    let (mut held, mut apart) = (BTreeMap::new(), vec![]);
    for pair in pairs {
        let name = word(&pair.name);
        let reads = kind
            .and_then(|kind| kind.attr(&name))
            .map(|attr| attr.reads);
        let value = match reads {
            Some(Reads::Level | Reads::One(_)) => {
                clip(&pair.value, artifact::MAX_VALUE).to_lowercase()
            }
            Some(Reads::Count) => count(&clip(&pair.value, artifact::MAX_VALUE)),
            Some(Reads::Span) => span(&clip(&pair.value, artifact::MAX_VALUE)),
            _ => clip(&pair.value, artifact::MAX_VALUE),
        };
        // An empty value clears, whatever the kind. A kind there is not is refused whole.
        let holds = |kind: &Kind| value.is_empty() || kind.holds(&name, &value).is_ok();
        if name.is_empty() {
            continue;
        }
        if kind.is_none_or(holds) {
            held.insert(name, value);
        } else {
            apart.push((name, value));
        }
    }
    (held, apart)
}
/// A change to one attribute and nothing else.
fn only(id: &str, name: String, value: String) -> Op {
    Op::Edit {
        id: id.to_owned(),
        kind: None,
        label: None,
        body: None,
        attrs: BTreeMap::from([(name, value)]),
        cites: None,
        follows: None,
    }
}

/// The names an answer may use for a node: the ids that stand, and those it gives new nodes.
struct Ids<'a> {
    artifact: &'a Artifact,
    /// What the answer called a new node, and the id it gets.
    new: BTreeMap<String, String>,
}
impl<'a> Ids<'a> {
    fn new(artifact: &'a Artifact, add: &[Add]) -> Self {
        let mut new = BTreeMap::new();
        for raw in add.iter().map(|node| bare(&node.id)) {
            if !raw.is_empty() && artifact.node(&raw).is_none() {
                let id = slug(&raw, "node");
                new.insert(raw, id);
            }
        }
        Self { artifact, new }
    }
    /// The id a new node gets: the one it was given, or its label when it was given none. One
    /// that is already taken is left for the step to refuse, which says to edit that node.
    fn fresh(&self, node: &Add) -> String {
        let raw = bare(&node.id);
        slug(if raw.is_empty() { &node.label } else { &raw }, "node")
    }
    fn at(&self, id: &str) -> String {
        let raw = bare(id);
        if raw.is_empty() || self.artifact.node(&raw).is_some() {
            return raw;
        }
        if let Some(new) = self.new.get(&raw) {
            return new.clone();
        }
        let guess = slug(&raw, "");
        if self.artifact.node(&guess).is_some() || self.new.values().any(|new| *new == guess) {
            return guess;
        }
        // A model sometimes answers with the node's label instead of its id.
        let named = |node: &&Node| node.label.eq_ignore_ascii_case(&raw);
        let mut named = self.artifact.nodes.iter().filter(named);
        match (named.next(), named.next()) {
            (Some(only), None) => only.id.clone(),
            _ => raw,
        }
    }
    fn parent(&self, id: &Option<String>) -> Option<String> {
        let id = id.as_deref().map(|id| self.at(id));
        id.filter(|id| !id.is_empty())
    }
}

/// What an expert answered: its edits in the order to try them, and what it says it is doing.
#[derive(Clone, Debug, PartialEq)]
pub struct Reply {
    pub ops: Vec<Op>,
    pub aim: String,
    /// The user's instruction is a standing one: keep it as guidance even if nothing changed.
    pub remember: bool,
}

/// The words every answer is written under. Something else in braces, such as a provider's
/// error, is not an answer: read as one, it would pass a part by with nothing built from it.
const KEYS: [&str; 5] = ["aim", "nodes", "questions", "relations", "title"];
/// Characters of an expert's account of its turn.
const AIM: usize = 400;

/// An answer as edits to `artifact`, or nothing when it is not an answer at all. Whether each
/// edit may be made is not judged here: the turn tries them (`super::apply`).
pub fn read(raw: &str, expert: &Expert, artifact: &Artifact, shown: &Shown) -> Option<Reply> {
    let written: serde_json::Map<String, Value> = first(raw)?;
    if !KEYS.iter().any(|key| written.contains_key(*key)) {
        return None;
    }
    let answer: Answer = serde_json::from_value(Value::Object(written)).ok()?;
    let (nodes, questions, relations) = (answer.nodes, answer.questions, answer.relations);
    let ids = Ids::new(artifact, &nodes.add);
    // A thought that was never shown, or that is not there, is not cited: a node that then
    // rests on nothing is refused for that, which says what to do about it.
    let cited = |cites: &[u64]| -> Vec<u64> {
        let known = cites.iter().copied().filter(|id| shown.cite(*id).is_ok());
        known.collect()
    };
    // A note that was not opened is not followed, for the same reason. One is named by its id,
    // however that is written: as its line shows it, `[id] Title`, or as an overview links it,
    // `[[id|Title]]`.
    let followed = |follows: &[String]| -> Vec<String> {
        let opened = |id: &&String| shown.notes.is_some_and(|notes| notes.contains(*id));
        let mut notes: Vec<String> = vec![];
        for name in follows {
            let named = [bare(name), id_of(name)];
            if let Some(id) = named.iter().find(opened).filter(|id| !notes.contains(id)) {
                notes.push(id.clone());
            }
        }
        notes.truncate(artifact::MAX_FOLLOWS);
        notes
    };
    let mut ops = vec![];
    let title = some(answer.title).map(|title| clip(&title, artifact::MAX_TITLE));
    if let Some(title) = title.filter(|title| *title != artifact.title) {
        ops.push(Op::Title { title });
    }
    for add in &nodes.add {
        let (id, kind) = (ids.fresh(add), word(&add.kind));
        let (mut attrs, apart) = set(expert, &kind, &add.set);
        attrs.retain(|_, value| !value.is_empty());
        ops.push(Op::Add(Node {
            id: id.clone(),
            label: clip(&add.label, artifact::MAX_LABEL),
            body: body(&add.text),
            parent: ids.parent(&add.under),
            cites: cited(&add.cites),
            follows: followed(&add.follows),
            kind,
            attrs,
            kept: BTreeSet::new(),
        }));
        ops.extend(
            apart
                .into_iter()
                .map(|(name, value)| only(&id, name, value)),
        );
    }
    for change in nodes.change {
        let id = ids.at(&change.id);
        if id.is_empty() {
            continue;
        }
        let old = artifact.node(&id);
        // Only what differs is an edit, so an answer that repeats a node changes nothing.
        let kind = Some(word(&change.kind)).filter(|kind| !kind.is_empty() && kind != "keep");
        let kind = kind.filter(|kind| old.is_none_or(|old| old.kind != *kind));
        let label = some(change.label).map(|label| clip(&label, artifact::MAX_LABEL));
        let label = label.filter(|label| old.is_none_or(|old| old.label != *label));
        // Empty text keeps the text, as null does: a model fills in "" where it means nothing.
        let text = change.text.map(|text| body(&text));
        let text = text.filter(|text| !text.is_empty() && old.is_none_or(|old| old.body != *text));
        // What it holds is read as its kind reads it: the kind it becomes, or the one it is.
        let reads = kind.as_deref().or(old.map(|old| old.kind.as_str()));
        let (mut attrs, apart) = set(expert, reads.unwrap_or_default(), &change.set);
        // An empty value clears, and there is nothing to clear where nothing is held.
        attrs.retain(|name, value| match old.map(|old| old.attrs.get(name)) {
            Some(Some(held)) => *held != *value,
            Some(None) => !value.is_empty(),
            None => true,
        });
        // A change adds to what a node rests on, and lets go of what no longer stands.
        let held = |id: &u64| old.is_some_and(|old| old.cites.contains(id));
        let new: Vec<u64> = cited(&change.cites)
            .into_iter()
            .filter(|id| !held(id))
            .collect();
        let cites: Option<Vec<u64>> = (!new.is_empty()).then(|| {
            let kept = old.iter().flat_map(|old| &old.cites).copied();
            let kept = kept.filter(|id| shown.said.contains_key(id));
            kept.chain(new).collect()
        });
        // So does it add to the notes a node follows.
        let held = |id: &String| old.is_some_and(|old| old.follows.contains(id));
        let new: Vec<String> = followed(&change.follows)
            .into_iter()
            .filter(|id| !held(id))
            .collect();
        let follows: Option<Vec<String>> = (!new.is_empty()).then(|| {
            let kept = old.iter().flat_map(|old| &old.follows).cloned();
            kept.chain(new).collect()
        });
        let nothing = kind.is_none() && label.is_none() && text.is_none();
        let nothing = nothing && cites.is_none() && follows.is_none();
        if !nothing || !attrs.is_empty() {
            ops.push(Op::Edit {
                id: id.clone(),
                kind,
                label,
                body: text,
                attrs,
                cites,
                follows,
            });
        }
        ops.extend(
            apart
                .into_iter()
                .map(|(name, value)| only(&id, name, value)),
        );
    }
    for shift in &nodes.moves {
        let (id, parent) = (ids.at(&shift.id), ids.parent(&shift.under));
        if !id.is_empty() {
            ops.push(Op::Move { id, parent });
        }
    }
    let gone = nodes.remove.iter().map(|id| ids.at(id));
    ops.extend(gone.filter(|id| !id.is_empty()).map(|id| Op::Remove { id }));
    // Reading order is settled last, among the nodes the other edits leave standing.
    for order in &nodes.order {
        let order = order.iter().map(|id| ids.at(id));
        let order: Vec<String> = order.filter(|id| !id.is_empty()).collect();
        if order.len() > 1 {
            ops.push(Op::Order { ids: order });
        }
    }
    // A link turned round is taken off before it is put on, or the new one would close a loop.
    let ends = |link: &Joined| (ids.at(&link.from), ids.at(&link.to), word(&link.kind));
    for link in &relations.unlink {
        let (from, to, kind) = ends(link);
        if !from.is_empty() && !to.is_empty() {
            ops.push(Op::Unlink { from, to, kind });
        }
    }
    for link in &relations.link {
        let (from, to, kind) = ends(link);
        let label = clip(&link.label, artifact::MAX_LINK_LABEL);
        if !from.is_empty() && !to.is_empty() {
            ops.push(Op::Link(Link {
                from,
                to,
                kind,
                label,
            }));
        }
    }
    let open = |id: &str| artifact.questions.iter().find(|question| question.id == id);
    // A question keeps the id it was asked under; a new one is named by what it was called,
    // or by what it asks.
    let name = |id: &str, asks: &str| {
        let raw = bare(id);
        if open(&raw).is_some() {
            return raw;
        }
        slug(if raw.is_empty() { asks } else { &raw }, "question")
    };
    for ask in questions.ask {
        let mut text = clip(&ask.text, artifact::MAX_QUESTION);
        let id = name(&ask.id, &text);
        let mut about: Vec<String> = vec![];
        for node in ask.about.iter().map(|id| ids.at(id)) {
            if !node.is_empty() && !about.contains(&node) {
                about.push(node);
            }
        }
        about.truncate(artifact::MAX_ABOUT);
        let (mut cites, mut follows) = (cited(&ask.cites), followed(&ask.follows));
        // Asking again rewords: what it is about and what it rests on stay unless said anew.
        if let Some(old) = open(&id) {
            if about.is_empty() {
                about.clone_from(&old.about);
            }
            if cites.is_empty() {
                cites.clone_from(&old.cites);
            }
            if follows.is_empty() {
                follows.clone_from(&old.follows);
            }
            if text.is_empty() {
                text.clone_from(&old.text);
            }
        }
        ops.push(Op::Ask(Question {
            id,
            about,
            text,
            cites,
            follows,
        }));
    }
    let settled = questions.settle.iter().filter(|id| !bare(id).is_empty());
    ops.extend(settled.map(|id| Op::Settle { id: name(id, "") }));
    // What is kept is said last, of each node as the other edits leave it. A node handed back
    // is free, whatever else the answer says of it.
    if shown.user {
        let kept = nodes.keep.iter().map(|id| ids.at(id));
        let parts = BTreeSet::new;
        ops.extend(
            kept.filter(|id| !id.is_empty())
                .map(|id| Op::Keep { id, parts: parts() }),
        );
        let freed = nodes.release.iter().map(|id| ids.at(id));
        ops.extend(
            freed
                .filter(|id| !id.is_empty())
                .map(|id| Op::Release { id }),
        );
    }
    Some(Reply {
        ops,
        aim: clip(&answer.aim.unwrap_or_default(), AIM),
        remember: shown.user && answer.remember,
    })
}
