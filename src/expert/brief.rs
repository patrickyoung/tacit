//! What a turn is shown: the artifact as it stands, as an outline an expert can read at a
//! glance, and the thoughts to read now. Everything that changes between turns is here; the
//! method and the answer format are the fixed prompt (`super::prompt`), which describes these
//! sections by name.
use super::{Calendar, Expert, Finding, day, kept};
use crate::artifact::{Artifact, Node, Remark};
use std::fmt::Write;
use std::sync::Arc;

/// Characters of one thought's words a brief shows.
pub const SPOKEN: usize = 6000;
/// Characters of an earlier instruction a brief repeats.
const TOLD: usize = 400;
/// Characters a brief gives to all the other experts' artifacts, and to any one of them.
const ALONGSIDE: usize = 8000;
const BESIDE: usize = 2000;
/// Characters of a node's text a brief shows of another expert's artifact.
const GIST: usize = 160;

/// The thoughts one turn reads.
pub struct Reading<'a> {
    /// What to read now, by number.
    pub new: &'a [(u64, &'a str)],
    /// The last thoughts already built in, for following what the new ones refer to.
    pub recent: &'a [(u64, &'a str)],
    /// How many thoughts wait for a later part.
    pub later: usize,
    /// What the user asks for now. A turn that carries it out reads nothing new.
    pub instruction: Option<&'a str>,
    /// What the user's knowledge base holds on the work, as a section of its own
    /// (`crate::agent::brief::levels`). Empty when they keep no notes, and the brief is then
    /// what it was without one.
    pub knowledge: &'a str,
    /// What the other experts made of the same conversation, as a section of its own
    /// ([`alongside`]). Empty when nothing else is built, and the brief is then what it was.
    pub alongside: &'a str,
    /// What a second reader found on checking the artifact against what was said
    /// (`super::critic`), for the turn that answers it.
    pub review: &'a [Remark],
}

fn clip(text: &str, max: usize) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= max {
        return flat;
    }
    let mut cut: String = flat.chars().take(max).collect();
    cut.push('…');
    cut
}
fn cites(out: &mut String, cites: &[u64]) {
    if !cites.is_empty() {
        out.push_str(" · cites");
    }
    for id in cites {
        let _ = write!(out, " #{id}");
    }
}
/// The notes a node or a question follows. Said only to a turn that is shown the knowledge
/// base: no other can read a note, or follow one.
fn follows(out: &mut String, follows: &[String], informed: bool) {
    if !informed || follows.is_empty() {
        return;
    }
    out.push_str(" · follows");
    for id in follows {
        let _ = write!(out, " [{id}]");
    }
}
/// One node of the outline: `[id] kind: label`, what it holds, what it rests on, what the user
/// decided about it, and its text beneath. The text is shown whole: an expert that writes prose
/// must see what it wrote.
fn node(out: &mut String, expert: &Expert, depth: usize, node: &Node, informed: bool) {
    let pad = "  ".repeat(depth);
    let _ = write!(out, "{pad}[{}] {}: {}", node.id, node.kind, node.label);
    // The attributes in the order the kind names them, then any it no longer knows.
    let known = expert.kind(&node.kind).map_or(&[][..], |kind| kind.attrs);
    let named = known.iter().map(|attr| attr.name);
    let named = named.filter_map(|name| Some((name, node.attrs.get(name)?)));
    let knows = |name: &str| known.iter().any(|attr| attr.name == name);
    let other = node.attrs.iter().filter(|(name, _)| !knows(name));
    for (name, value) in named.chain(other.map(|(name, value)| (name.as_str(), value))) {
        let _ = write!(out, " · {name} {value}");
    }
    cites(out, &node.cites);
    follows(out, &node.follows, informed);
    if !node.kept.is_empty() {
        let _ = write!(out, " · kept {}", kept(node).join(", "));
    }
    out.push('\n');
    if !node.body.is_empty() {
        let _ = writeln!(out, "{pad}  {:?}", node.body);
    }
}

/// The artifact as it stands, for whoever reads it whole: its title and outline, its links, its
/// open questions and the user's standing guidance.
pub fn standing(out: &mut String, expert: &Expert, artifact: &Artifact, informed: bool) {
    match artifact.title.as_str() {
        "" => out.push_str("Title: (none yet)\n"),
        title => {
            let _ = writeln!(out, "Title: {title}");
        }
    }
    if artifact.nodes.is_empty() {
        out.push_str("Nothing yet.\n");
    }
    for (depth, each) in artifact.outline() {
        node(out, expert, depth, each, informed);
    }
    if !artifact.links.is_empty() {
        out.push_str("\nLINKS\n");
    }
    for link in &artifact.links {
        let _ = write!(out, "{} {} {}", link.from, link.kind, link.to);
        if !link.label.is_empty() {
            let _ = write!(out, " ({})", link.label);
        }
        out.push('\n');
    }
    if !artifact.questions.is_empty() {
        out.push_str("\nOPEN QUESTIONS\n");
    }
    for question in &artifact.questions {
        let _ = write!(out, "[{}] {}", question.id, question.text);
        if !question.about.is_empty() {
            let _ = write!(out, " · about {}", question.about.join(", "));
        }
        cites(out, &question.cites);
        follows(out, &question.follows, informed);
        out.push('\n');
    }
    if !artifact.directions.is_empty() {
        out.push_str("\nGUIDANCE\n");
    }
    for direction in &artifact.directions {
        let _ = writeln!(out, "- {}", clip(direction, TOLD));
    }
}

/// One remark of a review, as the expert it is made to reads it: its strain, the nodes it is
/// about by id, what it says and the thoughts that show it.
fn remark(out: &mut String, remark: &Remark) {
    let _ = write!(out, "- {}", remark.strain);
    if !remark.about.is_empty() {
        let _ = write!(out, ", about {}", remark.about.join(", "));
    }
    let _ = write!(out, ": {}", remark.text);
    cites(out, &remark.cites);
    out.push('\n');
}

/// What the other experts made of the same conversation, as a section of a brief: each
/// artifact by what it is and its title, then its nodes as an outline of kind, label,
/// attributes and the thoughts cited. No ids: another expert's node is nothing to link to. The
/// section has a size, shared out evenly, and an artifact too long for its share says how much
/// more it holds. Empty when nothing else is built.
pub fn alongside(expert: &Expert, others: &[Arc<Artifact>]) -> String {
    let made = |other: &&Arc<Artifact>| other.expert != expert.id && !other.nodes.is_empty();
    let others: Vec<(&Expert, &Artifact)> = others
        .iter()
        .filter(made)
        .filter_map(|other| Some((super::find(&other.expert)?, other.as_ref())))
        .collect();
    if others.is_empty() {
        return String::new();
    }
    let share = (ALONGSIDE / others.len()).min(BESIDE);
    let mut out = String::from("\nALONGSIDE\n");
    for (keeper, other) in others {
        let who = keeper.who().to_lowercase();
        let _ = writeln!(out, "{}, by {who}: {:?}", keeper.name, other.title);
        let (mut used, mut shown) = (0, 0);
        for (depth, each) in other.outline() {
            let mut line = format!("{}- {}: {}", "  ".repeat(depth), each.kind, each.label);
            for (name, value) in &each.attrs {
                let _ = write!(line, " · {name} {value}");
            }
            cites(&mut line, &each.cites);
            if !each.body.is_empty() {
                let _ = write!(line, " · {:?}", clip(&each.body, GIST));
            }
            used += line.chars().count() + 1;
            if used > share && shown > 0 {
                break;
            }
            let _ = writeln!(out, "{line}");
            shown += 1;
        }
        match other.nodes.len() - shown {
            0 => {}
            more => {
                let _ = writeln!(out, "(and {more} more)");
            }
        }
    }
    out
}

/// The brief for one turn. `findings` is what the method finds wanting in the artifact as it
/// stands; the caller leaves it empty while more of the conversation is still to come, and in a
/// turn on the user's instruction, which ends with that instruction and nothing new to read.
pub fn write(
    expert: &Expert,
    artifact: &Artifact,
    findings: &[Finding],
    calendar: &Calendar,
    reading: &Reading,
) -> String {
    let informed = !reading.knowledge.is_empty();
    let mut out = String::from("TODAY\n");
    match calendar.today {
        Some(today) => out.push_str(&day::full(today)),
        None => out.push_str(
            "Not known. Where a day depends on it, leave the day out and keep the words in the text.",
        ),
    }
    let _ = writeln!(out, "\n\nTHE {} SO FAR", expert.name.to_uppercase());
    standing(&mut out, expert, artifact, informed);
    if !findings.is_empty() {
        out.push_str("\nFINDINGS\n");
    }
    for finding in findings {
        let _ = writeln!(out, "- {}", finding.note());
    }
    if !reading.review.is_empty() {
        out.push_str("\nREVIEW\n");
    }
    for each in reading.review {
        remark(&mut out, each);
    }
    out.push_str(reading.knowledge);
    out.push_str(reading.alongside);
    if !reading.recent.is_empty() {
        out.push_str("\nRECENT\n");
    }
    for (id, words) in reading.recent {
        let _ = writeln!(out, "#{id}: {:?}", clip(words, SPOKEN));
    }
    if let Some(instruction) = reading.instruction {
        let _ = writeln!(out, "\nINSTRUCTION\n{}", instruction.trim());
        return out;
    }
    out.push_str("\nNEW THOUGHTS\n");
    match (reading.new.is_empty(), reading.review.is_empty()) {
        (false, _) => {}
        (true, true) => {
            out.push_str("None. Mend what the findings name and change nothing else.\n");
        }
        (true, false) => out.push_str(
            "None. Mend what the findings name and what the review is right about, and change nothing else.\n",
        ),
    }
    // A day is said once, above the first thought of it: most talk happens on the day it is
    // built from, and then no day is said at all.
    let mut at = calendar.today;
    for (id, words) in reading.new {
        let said = calendar.said.get(id).copied();
        if let Some(day) = said.filter(|day| Some(*day) != at) {
            let _ = writeln!(out, "Said on {}:", day::full(day));
            at = Some(day);
        }
        let _ = writeln!(out, "#{id}: {:?}", clip(words, SPOKEN));
    }
    match reading.later {
        0 => {}
        1 => out.push_str("(1 more thought follows in a later part. Ask nothing yet.)\n"),
        later => {
            let _ = writeln!(
                out,
                "({later} more thoughts follow in a later part. Ask nothing yet.)"
            );
        }
    }
    out
}
