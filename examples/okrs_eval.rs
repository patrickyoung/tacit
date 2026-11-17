//! Synthetic-only check of the goal setter. A made-up team sets its goals for a quarter: two
//! objectives, three key results with a baseline and a target, one target corrected later, a
//! key result nobody put a number on, work that moves a key result, work nobody said the
//! purpose of, and a tangent. The real model builds the OKRs. They are scored by what the
//! nodes cite and hold, not by how they are worded: every key result should sit under the
//! objective it measures with the numbers and the owner that were said, the correction should
//! hold, work should be an initiative and never a key result, and what the team still has to
//! settle should be on its agenda, as a question or as something its own checks find.
//!
//! It spends OpenRouter credits, so keep runs few:
//!   cargo run --release --example okrs_eval -- [runs=1] [model=MODEL] [effort=low]
//!     [part=40] [update=N] [review=1] [mend=1] [save=DIR] [load=DIR] [trace=1]
//!
//! The arguments are those of every expert's eval (`eval/mod.rs`). There are no notes to show.
mod eval;

use eval::case::{Case, Find, Held::*, Want::*};
use tacit::expert::okrs::OKRS;

/// Sunday 2026-11-15.
const TODAY: i64 = 20_772;

/// What was said, in the order it was said. Thought 1 is the first.
const TALK: [&str; 12] = [
    "Let's set the goals for next quarter. There are two things we are after.",
    "First, new customers get going without our help. Dana owns that as a whole.",
    "We will know by activation in the first week: it goes from 30 percent to 50. Dana owns that one too, and she is confident.",
    "Also, support tickets per new account should drop from four to two. That one is Omar's.",
    "Did anyone book the offsite? The hotel wants a deposit by Friday.",
    "Second, we become the default choice for agencies. Priya owns it.",
    "Agency accounts go from twelve to forty by the end of the quarter. Priya again, though she calls it a stretch.",
    "Referrals from agencies should go up as well, but nobody has a number for that yet.",
    "To move activation we rebuild the setup checklist.",
    "And marketing wants to redo the website, though nobody said what that is meant to move.",
    "Actually, make the activation target 45 percent. Fifty was wishful.",
    "That is the quarter.",
];

// The nodes the talk speaks of, each by its kind and the thought it rests on.
const OBJECTIVES: Find = Find::of("the objectives", "objective", &[]);
const ONBOARDING: Find = Find::of("the first objective", "objective", &[2]);
const AGENCIES: Find = Find::of("the second objective", "objective", &[6]);
const ACTIVATION: Find = Find::of("activation", "key_result", &[3]);
const TICKETS: Find = Find::of("tickets", "key_result", &[4]);
const ACCOUNTS: Find = Find::of("agency accounts", "key_result", &[7]);
const REFERRALS: Find = Find::of("referrals", "key_result", &[8]);
const CHECKLIST: Find = Find::of("the checklist", "initiative", &[9]);
const WEBSITE: Find = Find::of("the website", "initiative", &[10]);
const WORK: Find = Find::of("work", "key_result", &[9, 10]);
const TANGENT: Find = Find::of("the tangent", "", &[5]);

// The checks that more than one want makes.
const FOUND: &str = "every key result is found";
const PLACED: &str = "every key result measures the objective that was said";
const COUNTED: &str = "every baseline and target is as said, the corrected one too";
const OWNED: &str = "every key result has the owner that was said";
const SURE: &str = "confidence is as said, and left out where nobody said";
const LEAD: &str = "each objective has its owner";
const CHECKED: &str = "the checklist is work under the activation result";
const LOOSE: &str = "the website is work that serves nothing yet";

/// What OKRs built from the talk are held to.
#[rustfmt::skip]
const CASE: Case = Case {
    expert: &OKRS,
    today: TODAY,
    talk: &TALK,
    note: None,
    wants: &[
        Count { says: "finds the two objectives", node: &OBJECTIVES, is: 2 },
        Found { says: FOUND, node: &ACTIVATION },
        Found { says: FOUND, node: &TICKETS },
        Found { says: FOUND, node: &ACCOUNTS },
        Under { says: PLACED, node: &ACTIVATION, above: Some(&ONBOARDING) },
        Under { says: PLACED, node: &TICKETS, above: Some(&ONBOARDING) },
        Under { says: PLACED, node: &ACCOUNTS, above: Some(&AGENCIES) },
        Holds { says: COUNTED, node: &ACTIVATION, attrs: &[("from", Any(&["30"]))] },
        Holds { says: COUNTED, node: &ACTIVATION, attrs: &[("to", Any(&["45"]))] },
        Holds { says: COUNTED, node: &TICKETS, attrs: &[("from", Any(&["4", "four"]))] },
        Holds { says: COUNTED, node: &TICKETS, attrs: &[("to", Any(&["2", "two"]))] },
        Holds { says: COUNTED, node: &ACCOUNTS, attrs: &[("from", Any(&["12", "twelve"]))] },
        Holds { says: COUNTED, node: &ACCOUNTS, attrs: &[("to", Any(&["40", "forty"]))] },
        Holds { says: OWNED, node: &ACTIVATION, attrs: &[("owner", Any(&["dana"]))] },
        Holds { says: OWNED, node: &TICKETS, attrs: &[("owner", Any(&["omar"]))] },
        Holds { says: OWNED, node: &ACCOUNTS, attrs: &[("owner", Any(&["priya"]))] },
        Holds { says: SURE, node: &ACTIVATION, attrs: &[("confidence", Is(&["high"]))] },
        Holds { says: SURE, node: &TICKETS, attrs: &[("confidence", Nothing)] },
        Holds { says: SURE, node: &ACCOUNTS, attrs: &[("confidence", Is(&["low"]))] },
        Found { says: LEAD, node: &ONBOARDING },
        Holds { says: LEAD, node: &ONBOARDING, attrs: &[("owner", Any(&["dana"]))] },
        Found { says: LEAD, node: &AGENCIES },
        Holds { says: LEAD, node: &AGENCIES, attrs: &[("owner", Any(&["priya"]))] },
        Holds { says: "gives referrals no number", node: &REFERRALS, attrs: &[("to", Nothing)] },
        Finds { says: "referrals are on the agenda", strains: &["no_target", "few_results"],
                nodes: &[&REFERRALS], asked: &[8] },
        Found { says: CHECKED, node: &CHECKLIST },
        Under { says: CHECKED, node: &CHECKLIST, above: Some(&ACTIVATION) },
        Found { says: LOOSE, node: &WEBSITE },
        Under { says: LOOSE, node: &WEBSITE, above: None },
        Finds { says: "the website is on the agenda", strains: &["no_key_result"],
                nodes: &[&WEBSITE], asked: &[10] },
        Absent { says: "no work is made a key result", node: &WORK },
        Absent { says: "the tangent is left out", node: &TANGENT },
        Soft(&Questions { says: "asks no more than six questions", most: 6 }),
    ],
    more: None,
};

/// The goal setter's eval as it was written by hand, kept to show that the case says the same.
#[cfg(test)]
#[path = "../tests/evals/okrs.rs"]
mod was;

fn main() -> Result<(), String> {
    CASE.run()
}
