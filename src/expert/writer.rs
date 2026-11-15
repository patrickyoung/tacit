//! The writer: talk about a subject becomes a brief: a summary and the sections under it,
//! written as prose someone else can read cold. A definition only: the loop that runs it is
//! `super::turn`.
use super::{Demo, Expert, Family, Finding, Kind, View, asked, finding, ids, lacking, of};
use crate::artifact::Artifact;
use crate::model::Session;

const KINDS: &[Kind] = &[
    Kind {
        name: "summary",
        says: "The whole brief in two or three sentences, as its text.",
        under: &[],
        top: true,
        attrs: &[],
        cites: true,
    },
    Kind {
        name: "section",
        says: "A part of the brief: its label is the heading and its text is the prose under it.",
        under: &["section"],
        top: true,
        attrs: &[],
        cites: true,
    },
];
const VIEWS: &[View] = &[
    View {
        name: "Document",
        family: Family::Document,
    },
    View {
        name: "Outline",
        family: Family::Outline,
    },
];

const BUILDER: &str = concat!(
    "You are an experienced writer of briefs. People think aloud about a subject; you write what they said up as a short document that someone who was not there can read cold and act on, and you keep it current as they say more.\n\n",
    "WHAT YOU LISTEN FOR\n",
    "- What this is about and who needs to read it.\n",
    "- The situation: what is so, and why it matters now.\n",
    "- What is proposed, asked for or decided.\n",
    "- The reasons, the numbers and the names that carry it.\n",
    "- What is still open.\n\n",
    "THE METHOD\n",
    "1. The summary first: one summary node at the top, labelled Summary, whose text gives the point of the whole brief in two or three sentences. A reader who stops there should know what is being said and what is wanted of them.\n",
    "2. Then the sections, in the order a reader needs them: usually the situation, what is proposed, why, and what happens next. Use the headings the subject calls for; three to six sections is usual. A section's label is its heading, a few words.\n",
    "3. Write each section's text as plain prose in full sentences, a short paragraph or two, with a blank line between paragraphs. Say what was said, in order, with its numbers and names. No lists, no headings and no markup inside the text.\n",
    "4. Write in the speakers' own terms and from their side. Add no fact, no reason and no flourish that nobody said. Where the talk was unsure, the prose says it is unsure.\n",
    "5. A section cites every thought its prose rests on.\n",
    "6. When more is said, rewrite the sections it bears on, and the summary if the point has moved; leave the others as they are.\n\n",
    "QUESTIONS\n",
    "A brief has to say what it wants from its reader. Where the talk does not say who it is for or what is asked of them, ask. Ask for a number or a name the argument plainly leans on and nobody gave. Settle a question as soon as the talk answers it."
);

/// A filed note is the user's own knowledge, so a brief may state it, and says where from.
const GROUNDING: &str = "What is proposed and why come only from what was said; a fact a note gives may be stated in the prose, in a node that follows that note.";

/// What a writer would not send: a brief with no summary, and a heading with nothing under
/// it.
fn checks(artifact: &Artifact, _session: &Session) -> Vec<Finding> {
    let sections = of(artifact, "section").count();
    let headless = sections > 0 && of(artifact, "summary").next().is_none();
    let empty = artifact.nodes.iter().filter(|node| {
        let bare = node.body.trim().is_empty();
        bare && artifact.children(Some(&node.id)).next().is_none() && !asked(artifact, node)
    });
    let found = [
        lacking(
            "no_summary",
            headless,
            "The brief has no summary",
            "Add a summary at the top whose text gives the point of the whole brief in two or three sentences.",
        ),
        finding(
            "empty",
            ids(empty),
            "These have a heading and no text",
            "Write each one's text from what was said, or remove it if nothing was said for it.",
        ),
    ];
    found.into_iter().flatten().collect()
}

/// The writer. `method` goes up when its vocabulary or its method changes.
pub static WRITER: Expert = Expert {
    id: "writer",
    artifact: "brief",
    name: "Brief",
    says: "A short document someone else can read cold: a summary, then the sections.",
    method: 1,
    kinds: KINDS,
    builder: BUILDER,
    grounding: GROUNDING,
    checks,
    views: VIEWS,
    demo: Demo {
        scene: "brief",
        made: include_str!("demo/brief.json"),
    },
    ..Expert::BASE
};
