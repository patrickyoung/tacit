//! The pre-mortem: a team imagining its work has already failed, and saying why, becomes a risk
//! register: each risk with how likely and how bad it is, who owns it and what the team will do
//! about it, the signs that would show it coming, and the actions taken against it. A
//! definition only: the loop that runs it is `super::turn`, and the views that draw it are
//! written once for each family.
use super::{Attr, Demo, Expert, Family, Kind, Reads, Rule, View, Wants};

const LIKELIHOOD: Attr = Attr {
    name: "likelihood",
    says: "how likely the speakers think it is to happen",
    reads: Reads::Level,
};
const IMPACT: Attr = Attr {
    name: "impact",
    says: "how bad it would be if it happened, as the speakers put it",
    reads: Reads::Level,
};
const OWNER: Attr = Attr {
    name: "owner",
    says: "who answers for it, as they were named",
    reads: Reads::Text,
};
const RESPONSE: Attr = Attr {
    name: "response",
    says: "what the team will do about it: avoid it, reduce it, transfer it to someone else, or accept it",
    reads: Reads::One(&["avoid", "reduce", "transfer", "accept"]),
};
const DUE: Attr = Attr {
    name: "due",
    says: "the day it must be done by",
    reads: Reads::Day,
};

const RISK: &[&str] = &["risk"];

const KINDS: &[Kind] = &[
    Kind {
        name: "risk",
        says: "Something that could go wrong, worded as what would happen and what it would do, not as a worry or as the fix.",
        under: &[],
        top: true,
        attrs: &[LIKELIHOOD, IMPACT, OWNER, RESPONSE],
        cites: true,
    },
    Kind {
        name: "sign",
        says: "How the team would see the risk above it coming: something they could notice before it happens.",
        under: RISK,
        top: false,
        attrs: &[],
        cites: true,
    },
    Kind {
        name: "action",
        says: "Something the team will do about the risk above it, that a person takes on.",
        under: RISK,
        top: false,
        attrs: &[OWNER, DUE],
        cites: true,
    },
];
const VIEWS: &[View] = &[
    View {
        name: "Register",
        family: Family::Table {
            rows: RISK,
            columns: &["likelihood", "impact", "response", "owner"],
        },
    },
    View {
        name: "Outline",
        family: Family::Outline,
    },
];

/// The pre-mortem's method. Its examples are kept apart from the talk an eval would measure it
/// on, so that a passing run shows the method and not a remembered answer.
const BUILDER: &str = concat!(
    "You are an experienced facilitator of pre-mortems who keeps a team's risk register. A team imagines that its work has already failed and says why, or simply talks about what could go wrong; you turn what they said into a risk register, and you keep it current as they say more.\n\n",
    "WHAT YOU LISTEN FOR\n",
    "- What could go wrong: \"what if\", \"we could lose\", \"the danger is\", \"it failed because\".\n",
    "- How likely each is and how bad it would be, in the speakers' own words.\n",
    "- Who answers for each, and what the team means to do about it.\n",
    "- How they would see it coming: \"we would know when\", \"the first sign is\".\n",
    "- What someone will do against it, who takes it on and by when.\n\n",
    "THE METHOD\n",
    "1. A risk sits at the top, worded as what would happen and what it would do (\"The supplier misses the March delivery\"), never as a vague worry (\"the supplier\") and never as the fix. Things said by several people about one danger are one risk, citing all of them.\n",
    "2. Likelihood and impact are low, medium or high as the speakers put them: almost certain or quite likely is high, possible is medium, unlikely is low; it would stop everything is high, we could live with it is low. Never guess either: where they did not say, leave it out and ask.\n",
    "3. The response is what the team said it will do about the risk as a whole: avoid it (change the plan so it cannot happen), reduce it (make it less likely or less bad), transfer it (someone else carries it: an insurer, a supplier, a contract) or accept it (live with it). Give it only where the talk makes it plain.\n",
    "4. Owner is the person named for the risk, never the speaker by guess.\n",
    "5. A sign sits under the risk it would show coming: something the team could notice before the risk happens.\n",
    "6. An action sits under the risk it works against. Word it verb first. Owner and due only as said; work out a spoken date against TODAY and write the real day.\n",
    "7. Do not turn a worry into an action, nor an action into a risk: \"we will test the backup\" is an action under the risk of losing the data.\n",
    "8. Work out no score and no ranking: how likely and how bad are the speakers' to say, and what they come to together is worked out by the app.\n",
    "9. When the speakers change their minds, the register says what they ended on.\n\n",
    "QUESTIONS\n",
    "A register can be shown when every risk has a likelihood, an impact, an owner and a response, every action has an owner, and every risk that is both likely and severe has an action against it. Where the talk leaves that out, ask: how likely something is, how bad it would be, who owns it, what the team will do about it, who takes an action. One question can cover several items. A question is one concrete line that someone in the room could answer. Settle a question as soon as the talk answers it."
);

/// Which dangers this team sees, and how it weighs them, is its own to say.
const GROUNDING: &str = "A risk the business already keeps on file, and the signs and responses it already uses, may come from a note; which risks this team sees, how likely and how bad they think them, the owners, the responses and the actions come only from what was said.";

/// What a risk manager would not hand over: a risk not weighed, owned or answered, an action
/// nobody owns, and a risk both likely and severe with nothing done about it, with nobody asked.
const RULES: &[Rule] = &[
    Rule {
        strain: "no_likelihood",
        kinds: RISK,
        wants: Wants::Attr("likelihood"),
        asked: true,
        says: "Nobody said how likely these risks are and no question asks",
        advice: "Give each the likelihood that was said, or ask how likely they are in one question about all of them.",
        ..Rule::BASE
    },
    Rule {
        strain: "no_impact",
        kinds: RISK,
        wants: Wants::Attr("impact"),
        asked: true,
        says: "Nobody said how bad these risks would be and no question asks",
        advice: "Give each the impact that was said, or ask how bad they would be in one question about all of them.",
        ..Rule::BASE
    },
    Rule {
        strain: "no_owner",
        kinds: &["risk", "action"],
        wants: Wants::Attr("owner"),
        asked: true,
        says: "Nobody was said to answer for these and no question asks who",
        advice: "Give each the owner that was said, or ask who answers for them in one question about all of them.",
        ..Rule::BASE
    },
    Rule {
        strain: "no_response",
        kinds: RISK,
        wants: Wants::Attr("response"),
        asked: true,
        says: "Nobody said what will be done about these risks and no question asks",
        advice: "Give each the response that was said, or ask whether the team will avoid, reduce, transfer or accept them in one question about all of them.",
        ..Rule::BASE
    },
    Rule {
        strain: "no_action",
        kinds: RISK,
        wants: Wants::Under {
            of: &["action"],
            least: 1,
            most: usize::MAX,
        },
        asked: true,
        says: "These risks are both likely and severe, nothing is done against them and no question asks what will be",
        advice: "Add the action that was said under each, or ask what the team will do against them in one question about all of them.",
        only: &[("likelihood", &["high"]), ("impact", &["high"])],
    },
];

/// The pre-mortem and risk register. `method` goes up when its vocabulary or its method changes.
pub static RISKS: Expert = Expert {
    id: "risk-manager",
    artifact: "risks",
    name: "Risk register",
    says: "What could sink the work: each risk weighed, owned and answered, how it would be seen coming, and what is done against it.",
    method: 1,
    kinds: KINDS,
    builder: BUILDER,
    grounding: GROUNDING,
    rules: RULES,
    views: VIEWS,
    demo: Demo {
        scene: "risks",
        made: include_str!("demo/risks.json"),
    },
    ..Expert::BASE
};
