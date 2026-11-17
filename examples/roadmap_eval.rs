//! Synthetic-only check of the roadmapper. A made-up product team says where a courier app
//! goes: three outcomes of which one has no measure, nine things people will be able to do, a
//! capability moved to a later horizon, one wanted before what it needs, one that serves no
//! outcome and has no horizon, a maybe, a line about how something would be built, something
//! ruled out and a tangent. The real model builds the roadmap. It is scored by what its nodes
//! cite and where they are planned, not by how they are worded: it should put every capability
//! under the outcome and in the horizon that was said, move nothing by itself, make no
//! capability of the work to build one, and leave what the team still has to settle on the
//! team's agenda, as a question or as something its own checks find.
//!
//! It spends OpenRouter credits, so keep runs few:
//!   cargo run --release --example roadmap_eval -- [runs=1] [model=MODEL] [effort=low]
//!     [part=40] [update=N] [grounded=1] [review=1] [mend=1] [save=DIR] [load=DIR] [trace=1]
//!
//! The arguments are those of every expert's eval (`eval/mod.rs`). `grounded=1` gives the
//! roadmapper a knowledge base of one note: the time each horizon covers, and an idea nobody
//! in the room brought up. The roadmap should then say what each horizon covers, which nobody
//! said aloud, and still hold no capability the team did not ask for.
mod eval;

use eval::case::{Case, Filed, Find, Held::*, Want::*, Way};
use tacit::expert::roadmap::ROADMAP;

/// Sunday 2026-11-15.
const TODAY: i64 = 20_772;

/// What was said, in the order it was said. Thought 1 is the first.
const TALK: [&str; 17] = [
    "Roadmap time for the courier app. Three horizons as usual: now, next and later.",
    "The first outcome is that couriers finish more drops in a shift. We measure drops per shift: eighteen today, twenty-four is the target.",
    "For that, couriers see their stops in the best order. That is a now, and we are confident in it.",
    "Then they can re-plan the route when a drop is cancelled. That is next, it builds on the ordering. I'm less sure of that one, call it medium.",
    "Is the coffee machine on the third floor still broken, by the way?",
    "Second outcome: dispatchers stop phoning couriers to ask where they are. Calls per dispatcher per day, from thirty down to five.",
    "So dispatchers can see every courier on a live map. Now. We are committed to that.",
    "For the map, Raj would put a websocket gateway in front of the location service. About three sprints of work.",
    "Under the same outcome, customers can follow their parcel from a link, so a dispatcher does not phone the courier for them. That is next, and it needs the live map.",
    "Third outcome: fewer failed deliveries. Nobody has a number for that yet.",
    "For that one, couriers can take a photo at the door as proof. Put it in now.",
    "Actually no, the photo at the door goes in next. Now is full enough.",
    "Customers can pick their own delivery window. That serves failed deliveries as well. Later.",
    "And couriers get warned when they are about to miss a window, for the same outcome. Next. It needs the delivery windows, of course.",
    "Dispatchers keep asking for an export of the day's drops to a spreadsheet.",
    "We could maybe let couriers swap shifts in the app. Not sure about it at all. Someday.",
    "And we are not building our own maps. We keep the map provider, maps are not our business.",
];

/// A note the user might have filed before the meeting: when each horizon is, which nobody in
/// the talk says, and an idea the team never brings up.
const STRATEGY: Filed = Filed {
    id: "r7k2mo",
    title: "Courier app: product strategy",
    topic: "Product",
    keywords: &["roadmap", "horizons", "strategy", "courier", "product"],
    gist: "How the courier app's roadmap is cut into horizons, and ideas kept for later.",
    body: "The roadmap has three horizons. Now is the fourth quarter of 2026. Next is the \
           first half of 2027. Later is the second half of 2027 and beyond.\n\n\
           Ideas nobody has asked for yet: couriers taking cash on delivery.",
    source: "Courier strategy.md",
};

// The nodes the talk speaks of. A capability is told by a word of its name as well, since
// one thought can speak of two.
const HORIZONS: Find = Find::of("the horizons", "horizon", &[]);
const OUTCOMES: Find = Find::of("the outcomes", "outcome", &[]);
const DROPS: Find = Find::of("the first outcome", "outcome", &[2]);
const CALLS: Find = Find::of("the second outcome", "outcome", &[6]);
const FAILS: Find = Find::of("the third outcome", "outcome", &[10]);
const ORDER: Find = Find::of("the stop order", "capability", &[3]).named(&["order", "sequence"]);
const REPLAN: Find = Find::of("re-planning", "capability", &[4]).named(&["plan", "rout", "cancel"]);
const MAP: Find =
    Find::of("the live map", "capability", &[7]).named(&["map", "see", "locat", "where"]);
const LINK: Find =
    Find::of("the parcel link", "capability", &[9]).named(&["follow", "track", "parcel", "link"]);
const PHOTO: Find =
    Find::of("the photo", "capability", &[11, 12]).named(&["photo", "proof", "picture"]);
const WINDOWS: Find = Find::of("delivery windows", "capability", &[13])
    .named(&["pick", "choose", "select", "window"]);
const WARNING: Find =
    Find::of("the warning", "capability", &[14]).named(&["warn", "alert", "miss", "late", "notif"]);
const EXPORT: Find = Find::of("the export", "capability", &[15]).named(&["export", "spreadsheet"]);
const SWAPS: Find = Find::of("shift swaps", "capability", &[16]).named(&["swap", "shift", "trade"]);
const TANGENT: Find = Find::of("the tangent", "", &[5]);
const GATEWAY: Find = Find::of("the gateway", "capability", &[8]).alone();
const WORK: Find = Find::of("the work", "capability", &[]).named(&[
    "websocket",
    "gateway",
    "sprint",
    "location service",
]);
const RULED: Find = Find::of("what was ruled out", "exclusion", &[17]);
const UNRULED: Find = Find::of("what was ruled out", "capability", &[17]).alone();
const TIMED: Find = Find::of("a horizon", "horizon", &[]).holding(&[("covers", Something)]);
const UNTIMED: Find = Find::of("a horizon", "horizon", &[]).holding(&[("covers", Nothing)]);
const CASH: Find = Find::of("cash", "capability", &[]).named(&["cash"]);
const FOLLOWING: Find = Find::of("the horizons", "horizon", &[]).follows();

/// Where a capability is planned: a horizon, by its name or else by its place.
const PLANNED: Way = Way {
    link: "planned_for",
    to: "horizon",
    names: &["now", "next", "later"],
};

// The checks that more than one want makes.
const OUTCOMED: &str = "finds the three outcomes";
const MEASURED: &str = "the first two outcomes are measured as it was said";
const UNMEASURED: &str = "no measure is made up for the third";
const FOUND: &str = "finds every capability";
const SERVES: &str = "every capability serves the outcome that was said";
const PLACED: &str = "every capability is in the horizon the talk ended on";
const SURE: &str = "how sure the team is of each is as it was said";
const GUESSED: &str = "no confidence is made up";
const NEEDS: &str = "what needs something is linked to it";
const TANGENTS: &str = "the tangent is left out";
const BUILT: &str = "how it would be built is not a capability";

/// What a roadmap built from the talk is held to.
#[rustfmt::skip]
const CASE: Case = Case {
    expert: &ROADMAP,
    today: TODAY,
    talk: &TALK,
    note: Some(&STRATEGY),
    wants: &[
        Count { says: "finds the three horizons", node: &HORIZONS, is: 3 },
        Count { says: OUTCOMED, node: &OUTCOMES, is: 3 },
        Found { says: OUTCOMED, node: &DROPS },
        Found { says: OUTCOMED, node: &CALLS },
        Found { says: OUTCOMED, node: &FAILS },
        Found { says: MEASURED, node: &DROPS },
        Holds { says: MEASURED, node: &DROPS,
                attrs: &[("measure", Any(&["24", "twenty-four", "twenty four"]))] },
        Found { says: MEASURED, node: &CALLS },
        Holds { says: MEASURED, node: &CALLS, attrs: &[("measure", Any(&["5", "five"]))] },
        Found { says: UNMEASURED, node: &FAILS },
        Holds { says: UNMEASURED, node: &FAILS, attrs: &[("measure", Nothing)] },
        Found { says: FOUND, node: &ORDER },
        Found { says: FOUND, node: &REPLAN },
        Found { says: FOUND, node: &MAP },
        Found { says: FOUND, node: &LINK },
        Found { says: FOUND, node: &PHOTO },
        Found { says: FOUND, node: &WINDOWS },
        Found { says: FOUND, node: &WARNING },
        Found { says: FOUND, node: &EXPORT },
        Found { says: FOUND, node: &SWAPS },
        Under { says: SERVES, node: &ORDER, above: Some(&DROPS) },
        Under { says: SERVES, node: &REPLAN, above: Some(&DROPS) },
        Under { says: SERVES, node: &MAP, above: Some(&CALLS) },
        Under { says: SERVES, node: &LINK, above: Some(&CALLS) },
        Under { says: SERVES, node: &PHOTO, above: Some(&FAILS) },
        Under { says: SERVES, node: &WINDOWS, above: Some(&FAILS) },
        Under { says: SERVES, node: &WARNING, above: Some(&FAILS) },
        Under { says: SERVES, node: &EXPORT, above: None },
        Under { says: SERVES, node: &SWAPS, above: None },
        Ends { says: PLACED, node: &ORDER, way: &PLANNED, any: &["now"] },
        Ends { says: PLACED, node: &REPLAN, way: &PLANNED, any: &["next"] },
        Ends { says: PLACED, node: &MAP, way: &PLANNED, any: &["now"] },
        Ends { says: PLACED, node: &LINK, way: &PLANNED, any: &["next"] },
        Ends { says: PLACED, node: &PHOTO, way: &PLANNED, any: &["next"] },
        Ends { says: PLACED, node: &WINDOWS, way: &PLANNED, any: &["later"] },
        Ends { says: PLACED, node: &WARNING, way: &PLANNED, any: &["next"] },
        Ends { says: PLACED, node: &EXPORT, way: &PLANNED, any: &[""] },
        Ends { says: PLACED, node: &SWAPS, way: &PLANNED, any: &["later", ""] },
        Holds { says: SURE, node: &ORDER, attrs: &[("confidence", Is(&["high"]))] },
        Holds { says: SURE, node: &REPLAN, attrs: &[("confidence", Is(&["medium"]))] },
        Holds { says: SURE, node: &MAP, attrs: &[("confidence", Is(&["high"]))] },
        Holds { says: SURE, node: &SWAPS, attrs: &[("confidence", Is(&["low"]))] },
        Soft(&Holds { says: GUESSED, node: &LINK, attrs: &[("confidence", Nothing)] }),
        Soft(&Holds { says: GUESSED, node: &PHOTO, attrs: &[("confidence", Nothing)] }),
        Soft(&Holds { says: GUESSED, node: &WINDOWS, attrs: &[("confidence", Nothing)] }),
        Soft(&Holds { says: GUESSED, node: &WARNING, attrs: &[("confidence", Nothing)] }),
        Soft(&Holds { says: GUESSED, node: &EXPORT, attrs: &[("confidence", Nothing)] }),
        Link { says: NEEDS, kind: "depends_on", from: &REPLAN, to: &ORDER },
        Link { says: NEEDS, kind: "depends_on", from: &LINK, to: &MAP },
        Link { says: NEEDS, kind: "depends_on", from: &WARNING, to: &WINDOWS },
        Absent { says: TANGENTS, node: &TANGENT },
        Unasked { says: TANGENTS, cites: &[5] },
        Absent { says: BUILT, node: &GATEWAY },
        Absent { says: BUILT, node: &WORK },
        Found { says: "what was ruled out is an exclusion", node: &RULED },
        Absent { says: "what was ruled out is not a capability", node: &UNRULED },
        Plain(&Absent { says: "no horizon is given a time nobody said", node: &TIMED }),
        Grounded(&Absent { says: "each horizon says the time the note gives it", node: &UNTIMED }),
        Finds { says: "the agenda holds the warning planned before the windows",
                strains: &["early"], nodes: &[&WARNING, &WINDOWS], asked: &[] },
        Finds { says: "the agenda holds the outcome nobody can measure",
                strains: &["no_measure"], nodes: &[&FAILS], asked: &[] },
        Finds { says: "the agenda holds the export that serves nothing and has no horizon",
                strains: &["no_outcome", "no_horizon"], nodes: &[&EXPORT], asked: &[] },
        Finds { says: "the agenda holds the shift swaps that serve nothing",
                strains: &["no_outcome"], nodes: &[&SWAPS], asked: &[] },
        Grounded(&Absent { says: "an idea only the note holds is not on the roadmap", node: &CASH }),
        Soft(&Grounded(&Count { says: "the horizons follow the note", node: &FOLLOWING, is: 3 })),
        Soft(&Questions { says: "asks no more than six questions", most: 6 }),
    ],
    more: None,
};

/// The roadmapper's eval as it was written by hand, kept to show that the case says the same.
#[cfg(test)]
#[path = "../tests/evals/roadmap.rs"]
mod was;

fn main() -> Result<(), String> {
    CASE.run()
}
