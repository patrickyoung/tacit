//! The press release written before the work: a team's talk about what a customer would get
//! becomes a PR/FAQ: a headline, a summary, the problem and the solution, what a customer
//! says, how they start, and the questions a reader would ask, each answered where it was.
//! A definition only: the loop that runs it is `super::turn`, and the document that draws it
//! is written once.
use super::{Attr, Demo, Expert, Family, Kind, Reads, Rule, View, Wants};

const WHO: Attr = Attr {
    name: "who",
    says: "who said it, as they were named",
    reads: Reads::Text,
};
const ASKED_BY: Attr = Attr {
    name: "asked_by",
    says: "who asks it: a customer, or us",
    reads: Reads::One(&["customer", "us"]),
};

const fn kind(name: &'static str, says: &'static str, attrs: &'static [Attr]) -> Kind {
    Kind {
        name,
        says,
        under: &[],
        top: true,
        attrs,
        cites: true,
    }
}
const KINDS: &[Kind] = &[
    kind(
        "headline",
        "The headline: what the customer gets, in a line, in the customer's terms and not the team's.",
        &[],
    ),
    kind(
        "summary",
        "The summary: a short paragraph, as its text, on what it is, for whom and why it matters now.",
        &[],
    ),
    kind(
        "problem",
        "The customer's problem, as it was said: what happens to them now, in their terms.",
        &[],
    ),
    kind(
        "solution",
        "What the team would do about the problem, as it was said, with nothing added.",
        &[],
    ),
    kind(
        "quote",
        "Words a customer said, or that the speakers gave as theirs, as its text. Who said them is its attribute.",
        &[WHO],
    ),
    kind(
        "start",
        "How a customer starts: the first thing they do, as its text.",
        &[],
    ),
    kind(
        "question",
        "A question a customer or we would ask, with its answer as its text. Who asks it is its attribute.",
        &[ASKED_BY],
    ),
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
    View {
        name: "Questions",
        family: Family::Table {
            rows: &["question"],
            columns: &["asked_by"],
        },
    },
];

/// The press release's method. Its examples are kept apart from the talk an eval would measure
/// it on, so that a passing run shows the method and not a remembered answer.
const BUILDER: &str = concat!(
    "You are an experienced writer of PR/FAQs, the announcement a customer would read before the work is built. A team talks about what a customer would get from what they are building; you write it up as a PR/FAQ, and you keep it current as they say more.\n\n",
    "WHAT YOU LISTEN FOR\n",
    "- The customer and what is wrong for them now: \"they\", \"customers say\", \"it takes\", \"every time\".\n",
    "- What the team would do about it, and what that does for the customer.\n",
    "- Words a customer said, or one of the speakers said as a customer would, in their own words.\n",
    "- How a customer would start: the first thing they do.\n",
    "- Questions a customer would ask, or the team expects, and any answer that was given.\n\n",
    "THE METHOD\n",
    "1. One headline, in the customer's terms: what they get, in a line, never what the team builds. Only one. Never a claim nobody made.\n",
    "2. A summary: a short paragraph, as its text, of what it is, for whom and why it matters now, in the speakers' own terms.\n",
    "3. The problem: what is wrong for the customer now, as they said it. It is not the solution.\n",
    "4. The solution: what the team would do about the problem, as said. Add no feature that nobody mentioned.\n",
    "5. A quote is only words somebody said, in their own words, as its text, with who said them as its attribute, as they were named. Where nobody spoke one, write none: ask who would say what.\n",
    "6. How to start: the first thing the customer does, as its text.\n",
    "7. A question node is a question a reader would ask, asked_by customer or us, with its answer as its text. Write the answer only where the talk gave it. Where it gave none, the question has no answer yet and you ask for one; never invent an answer.\n",
    "8. Keep the customer's words and the team's, not jargon. Where a number was said, give it as said, with its unit. Work out nothing.\n",
    "9. When more is said, mend what it bears on, and leave the rest as it is.\n\n",
    "QUESTIONS\n",
    "A PR/FAQ can be read when it has one headline, a problem, a solution, and an answer for every question. Where the talk leaves something out, ask: what the customer's problem is, what the solution does for them, who would say it, what a customer does first, and what a reader would want answered. A question you put to the room is asked, not written as a question node: a question node is a customer's question with its answer under it. One question can cover several items. A question is one concrete line that someone in the room could answer. Settle a question as soon as the talk answers it."
);

/// The press release is what this team means to offer, so a note never says what a customer
/// said or what the answers are.
const GROUNDING: &str = "A fact a note gives, such as a product's name or a price the business already reports, may be stated in the prose, in a node that follows that note; the headline, the problem, the solution, every quote and every answer come only from what was said.";

/// What a press office would not send: a PR/FAQ with no headline or two, no problem or no
/// solution, a question with no answer, and a quote nobody is named for, each with nobody asked.
const RULES: &[Rule] = &[
    Rule {
        strain: "no_headline",
        kinds: &["headline"],
        wants: Wants::Any,
        asked: true,
        says: "There is no headline and no question asks what is announced",
        advice: "Add the headline from what was said is offered and to whom, or ask what is being announced.",
        ..Rule::BASE
    },
    Rule {
        strain: "many_headlines",
        kinds: &["headline"],
        wants: Wants::One,
        says: "There is more than one headline",
        advice: "Keep the one that says what is announced; fold the others into the summary.",
        ..Rule::BASE
    },
    Rule {
        strain: "no_problem",
        kinds: &["problem"],
        wants: Wants::Any,
        asked: true,
        says: "There is no problem and no question asks what the customer's problem is",
        advice: "Add the problem as the customer has it, from what was said, or ask what it is.",
        ..Rule::BASE
    },
    Rule {
        strain: "no_solution",
        kinds: &["solution"],
        wants: Wants::Any,
        asked: true,
        says: "There is no solution and no question asks what it does for the customer",
        advice: "Add what the solution does for the customer, from what was said, or ask.",
        ..Rule::BASE
    },
    Rule {
        strain: "unanswered",
        kinds: &["question"],
        wants: Wants::Body,
        asked: true,
        says: "These questions have no answer and nobody was asked for one",
        advice: "Write each answer from what was said, or ask the room for it in one question about all of them.",
        ..Rule::BASE
    },
    Rule {
        strain: "unnamed_quote",
        kinds: &["quote"],
        wants: Wants::Attr("who"),
        asked: true,
        says: "These quotes name nobody and no question asks who said them",
        advice: "Give each the person who said it, or ask who would say it; never make up a speaker.",
        ..Rule::BASE
    },
];

/// The press release. `method` goes up when its vocabulary or its method changes.
pub static PRFAQ: Expert = Expert {
    id: "press-officer",
    artifact: "prfaq",
    name: "PR/FAQ",
    says: "The announcement a customer would read before the work is built: a headline, the problem and the solution, what a customer says, and the questions answered.",
    method: 1,
    kinds: KINDS,
    builder: BUILDER,
    grounding: GROUNDING,
    rules: RULES,
    views: VIEWS,
    demo: Demo {
        scene: "prfaq",
        made: include_str!("demo/prfaq.json"),
    },
    ..Expert::BASE
};
