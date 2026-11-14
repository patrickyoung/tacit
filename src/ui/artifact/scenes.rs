//! Scenes of what each expert builds, so every kind of output can be looked at and
//! photographed without a model: a short talk, and what its expert would make of it.
use super::*;

impl State {
    /// A session where the talk turned to `topic` and this was said about it, a thought to a
    /// line with what the map would call it. The first of them is thought 14.
    fn talked(topic: &str, lines: &[(&str, &str)]) -> Self {
        let mut s = Self::mapped_demo();
        s.selected = None;
        let session = &mut s.projection.session;
        let mut ops = vec![];
        for (text, concept) in lines {
            ops.push(serde_json::json!({"op": "park", "thought": session.next_id,
                "kind": "off_topic", "topic": topic, "concept": concept,
                "reason": "A different subject from how the team meets and decides."}));
            session.add(text);
        }
        let ops: Vec<tacit::agent::Op> = serde_json::from_value(ops.into()).expect("scene edits");
        *session = tacit::agent::replay(session, &ops).expect("scene map");
        s.art = Garden::settled(&s.projection.session);
        s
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
        s.art = Garden::settled(&s.projection.session);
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

    /// A SWOT of a small coffee roaster, with one answer to it already said.
    pub fn swot_demo() -> Self {
        let mut s = Self::talked(
            "The roastery",
            &[
                (
                    "Our regulars love the single-origin roasts, we sell out most weekends.",
                    "Roasts sell out",
                ),
                (
                    "We have one roaster and only Maya can run it.",
                    "Only Maya roasts",
                ),
                (
                    "Subscriptions are growing, more people want beans sent to their door.",
                    "Subscriptions growing",
                ),
                (
                    "The chain down the road sells beans cheaper than we ever could.",
                    "Chain sells cheaper",
                ),
                ("Shipping costs keep rising.", "Shipping costs rise"),
                ("We should train Jo on the roaster.", "Train Jo to roast"),
                (
                    "We have eleven thousand followers on Instagram and we never sell through it.",
                    "Unused following",
                ),
                (
                    "Green coffee is up thirty percent this year.",
                    "Green coffee up 30%",
                ),
            ],
        );
        let ops = serde_json::json!([
            {"op": "title", "title": "Where the roastery stands"},
            {"op": "add", "id": "loved-roasts", "kind": "strength",
                "label": "Single-origin roasts the regulars love",
                "body": "They sell out most weekends.", "cites": [14]},
            {"op": "add", "id": "following", "kind": "strength",
                "label": "Eleven thousand followers on Instagram", "cites": [20]},
            {"op": "add", "id": "one-roaster", "kind": "weakness",
                "label": "One roaster, and only Maya can run it", "cites": [15]},
            {"op": "add", "id": "no-social-sales", "kind": "weakness",
                "label": "Nothing is sold through Instagram", "cites": [20]},
            {"op": "add", "id": "subscriptions", "kind": "opportunity",
                "label": "Subscriptions are growing",
                "body": "More people want beans sent to their door.", "cites": [16]},
            {"op": "add", "id": "sell-to-followers", "kind": "opportunity",
                "label": "Sell to the following that is already there", "cites": [20]},
            {"op": "add", "id": "cheap-chain", "kind": "threat",
                "label": "The chain down the road sells beans cheaper", "cites": [17]},
            {"op": "add", "id": "shipping", "kind": "threat",
                "label": "Shipping costs keep rising", "cites": [18]},
            {"op": "add", "id": "green-coffee", "kind": "threat",
                "label": "Green coffee is up thirty percent this year", "cites": [21]},
            {"op": "add", "id": "train-jo", "kind": "response",
                "label": "Train Jo on the roaster",
                "body": "Answers the weakness that only Maya can roast.", "cites": [19, 15]},
            {"op": "ask", "id": "second-roaster", "about": ["one-roaster", "subscriptions"],
                "text": "Can one roaster keep up if subscriptions keep growing?",
                "cites": [15, 16]},
            {"op": "ask", "id": "price", "about": ["cheap-chain", "green-coffee"],
                "text": "Nobody said what to do about price. Hold it, or raise it?",
                "cites": [17, 21]},
        ]);
        let note = "Set out the roastery's strengths, weaknesses, opportunities and threats.";
        s.made(
            &expert::swot::SWOT,
            ops,
            note,
            "1 model call and 2960 tokens, $0.0064",
        );
        s
    }

    /// A lean canvas of an exercise-video app for physiotherapists.
    pub fn canvas_demo() -> Self {
        let mut s = Self::talked(
            "The physio app",
            &[
                (
                    "Patients do not do their exercises at home, that is the real problem.",
                    "Exercises not done",
                ),
                (
                    "The printed sheets we hand out get lost within a week.",
                    "Sheets get lost",
                ),
                (
                    "The physio films each exercise once and the plan is sent to the patient's phone.",
                    "Filmed plan on the phone",
                ),
                (
                    "It is for solo physios and small clinics, not hospitals.",
                    "Solo physios, small clinics",
                ),
                (
                    "Twenty nine a month per physio, first month free.",
                    "29 a month",
                ),
                (
                    "We reach them through the association newsletter and the two big conferences.",
                    "Newsletter and conferences",
                ),
                (
                    "What we watch is how many patients finish their plan.",
                    "Plans finished",
                ),
                (
                    "The costs are video hosting and one developer.",
                    "Hosting and a developer",
                ),
                (
                    "Sam already has a library of four hundred filmed exercises nobody else has.",
                    "Sam's exercise library",
                ),
                (
                    "And it reminds the patient every morning.",
                    "Morning reminder",
                ),
            ],
        );
        let ops = serde_json::json!([
            {"op": "title", "title": "Exercise plans patients follow"},
            {"op": "add", "id": "not-done", "kind": "problem",
                "label": "Patients do not do their exercises at home", "cites": [14]},
            {"op": "add", "id": "sheets-lost", "kind": "problem",
                "label": "Printed sheets get lost within a week", "cites": [15]},
            {"op": "add", "id": "physios", "kind": "segment",
                "label": "Solo physios and small clinics", "body": "Not hospitals.",
                "cites": [17]},
            {"op": "add", "id": "followed-plan", "kind": "proposition",
                "label": "A plan the patient can see, on the phone they carry",
                "body": "Their own physio shows each exercise.", "cites": [16]},
            {"op": "add", "id": "film-once", "kind": "solution",
                "label": "Film each exercise once, send the plan to the phone", "cites": [16]},
            {"op": "add", "id": "reminder", "kind": "solution",
                "label": "A reminder every morning", "cites": [23]},
            {"op": "add", "id": "newsletter", "kind": "channel",
                "label": "The association newsletter", "cites": [19]},
            {"op": "add", "id": "conferences", "kind": "channel",
                "label": "The two big conferences", "cites": [19]},
            {"op": "add", "id": "monthly", "kind": "revenue",
                "label": "29 a month per physio", "body": "The first month is free.",
                "cites": [18]},
            {"op": "add", "id": "hosting", "kind": "cost", "label": "Video hosting",
                "cites": [21]},
            {"op": "add", "id": "developer", "kind": "cost", "label": "One developer",
                "cites": [21]},
            {"op": "add", "id": "finished", "kind": "metric",
                "label": "Patients who finish their plan", "cites": [20]},
            {"op": "add", "id": "library", "kind": "advantage",
                "label": "Sam's library of four hundred filmed exercises",
                "body": "Nobody else has it.", "cites": [22]},
            {"op": "ask", "id": "who-pays", "about": ["monthly", "physios"],
                "text": "Does a clinic pay for each of its physios, or once?", "cites": [17, 18]},
        ]);
        let note = "Set the physio app out as a lean canvas.";
        s.made(
            &expert::canvas::CANVAS,
            ops,
            note,
            "1 model call and 3120 tokens, $0.0069",
        );
        s
    }

    /// A retrospective of a sprint, with one action already owned.
    pub fn retro_demo() -> Self {
        let mut s = Self::talked(
            "The last sprint",
            &[
                ("The release went out on time for once.", "Release on time"),
                (
                    "Pairing on the payment bug really worked, we should do more of that.",
                    "Pairing worked",
                ),
                (
                    "Staging was down for two days and nobody owned it.",
                    "Staging down, no owner",
                ),
                (
                    "Sales sent three urgent requests in the middle of the sprint.",
                    "Urgent sales requests",
                ),
                (
                    "Maybe sales requests should go through Priya.",
                    "Requests through Priya",
                ),
                (
                    "Leo will write down who owns staging by Friday.",
                    "Leo names a staging owner",
                ),
                ("Standups keep running over.", "Standups run over"),
                ("We could try a timer.", "Try a timer"),
            ],
        );
        let ops = serde_json::json!([
            {"op": "title", "title": "Sprint 42, looked back on"},
            {"op": "add", "id": "on-time", "kind": "win",
                "label": "The release went out on time", "cites": [14]},
            {"op": "add", "id": "pairing", "kind": "win",
                "label": "Pairing on the payment bug worked", "cites": [15]},
            {"op": "add", "id": "staging-down", "kind": "pain",
                "label": "Staging was down for two days", "body": "Nobody owned it.",
                "cites": [16]},
            {"op": "add", "id": "urgent-requests", "kind": "pain",
                "label": "Three urgent sales requests mid-sprint", "cites": [17]},
            {"op": "add", "id": "long-standups", "kind": "pain",
                "label": "Standups keep running over", "cites": [20]},
            {"op": "add", "id": "pair-more", "kind": "idea", "label": "Pair more often",
                "cites": [15]},
            {"op": "add", "id": "through-priya", "kind": "idea",
                "label": "Sales requests go through Priya", "cites": [18]},
            {"op": "add", "id": "timer", "kind": "idea", "label": "Try a timer in standup",
                "cites": [21]},
            {"op": "add", "id": "staging-owner", "kind": "action",
                "label": "Write down who owns staging",
                "attrs": {"owner": "Leo", "due": "2026-11-20"}, "cites": [19]},
            {"op": "link", "from": "staging-owner", "to": "staging-down", "kind": "addresses"},
            {"op": "link", "from": "through-priya", "to": "urgent-requests",
                "kind": "addresses"},
            {"op": "link", "from": "timer", "to": "long-standups", "kind": "addresses"},
            {"op": "ask", "id": "priya-agreed", "about": ["through-priya"],
                "text": "Did the team agree that sales requests go through Priya, and does Priya know?",
                "cites": [18]},
        ]);
        let note = "Sorted the sprint into what went well, what to improve, ideas and actions.";
        s.made(
            &expert::retro::RETRO,
            ops,
            note,
            "1 model call and 2710 tokens, $0.0059",
        );
        s
    }

    /// A fishbone of why a newsletter went out twice.
    pub fn causes_demo() -> Self {
        let mut s = Self::talked(
            "The double send",
            &[
                (
                    "The newsletter went to the whole list twice on Tuesday.",
                    "Newsletter sent twice",
                ),
                (
                    "The send job timed out and the retry sent everything again.",
                    "Retry sent again",
                ),
                (
                    "There is no check that a send already happened.",
                    "No sent check",
                ),
                (
                    "The list doubled after the import and nobody resized the worker.",
                    "Worker not resized",
                ),
                (
                    "The alert for the timeout goes to a channel we archived.",
                    "Alert to dead channel",
                ),
                (
                    "The runbook says to retry, it does not say to check first.",
                    "Runbook says retry",
                ),
                (
                    "Ana will add a sent marker this week.",
                    "Ana adds a sent marker",
                ),
                ("We had about two hundred unsubscribes.", "200 unsubscribes"),
            ],
        );
        let ops = serde_json::json!([
            {"op": "title", "title": "Why the newsletter went out twice"},
            {"op": "add", "id": "sent-twice", "kind": "problem",
                "label": "The newsletter went to the whole list twice",
                "body": "On Tuesday. About two hundred people unsubscribed.",
                "cites": [14, 21]},
            {"op": "add", "id": "tools", "kind": "category", "label": "Tools",
                "parent": "sent-twice"},
            {"op": "add", "id": "process", "kind": "category", "label": "Process",
                "parent": "sent-twice"},
            {"op": "add", "id": "monitoring", "kind": "category", "label": "Monitoring",
                "parent": "sent-twice"},
            {"op": "add", "id": "retry-resent", "kind": "cause",
                "label": "The retry sent everything again", "parent": "tools", "cites": [15]},
            {"op": "add", "id": "no-check", "kind": "cause",
                "label": "No check that a send already happened", "parent": "retry-resent",
                "cites": [16]},
            {"op": "add", "id": "timed-out", "kind": "cause", "label": "The send job timed out",
                "parent": "tools", "cites": [15]},
            {"op": "add", "id": "not-resized", "kind": "cause",
                "label": "Worker not resized when the list doubled", "parent": "timed-out",
                "cites": [17]},
            {"op": "add", "id": "runbook", "kind": "cause",
                "label": "The runbook says retry, not check first", "parent": "process",
                "cites": [19]},
            {"op": "add", "id": "dead-channel", "kind": "cause",
                "label": "The timeout alert goes to an archived channel",
                "parent": "monitoring", "cites": [18]},
            {"op": "add", "id": "sent-marker", "kind": "fix", "label": "Add a sent marker",
                "attrs": {"owner": "Ana", "due": "2026-11-20"}, "parent": "no-check",
                "cites": [20]},
            {"op": "ask", "id": "move-alert", "about": ["dead-channel"],
                "text": "Who moves the timeout alert to a channel someone reads?",
                "cites": [18]},
            {"op": "ask", "id": "fix-runbook", "about": ["runbook"],
                "text": "Nobody said the runbook will be changed. Should it be?",
                "cites": [19]},
        ]);
        let note = "Traced the double send back to its causes, family by family.";
        s.made(
            &expert::cause::CAUSE,
            ops,
            note,
            "1 model call and 3050 tokens, $0.0067",
        );
        s.desk.picked = Some("no-check".into());
        s
    }

    /// A decision laid out: three ways to host a service, and what speaks for each.
    pub fn decision_demo() -> Self {
        let mut s = Self::talked(
            "Hosting the new service",
            &[
                (
                    "We need to decide how to host the new service by the end of the month, Raj makes the call.",
                    "Hosting decision",
                ),
                (
                    "Managed Kubernetes gives us autoscaling and the team already knows it.",
                    "Kubernetes: known, scales",
                ),
                (
                    "But it is about three thousand a month.",
                    "Kubernetes costs 3000",
                ),
                (
                    "Serverless would cost almost nothing at our volume.",
                    "Serverless is cheap",
                ),
                (
                    "Cold starts would hurt checkout though, and we would be locked to one vendor.",
                    "Cold starts, lock-in",
                ),
                (
                    "What matters is the first-year cost and that nobody is woken at night.",
                    "Cost and quiet nights",
                ),
                (
                    "A single VM is the simplest, but then somebody is on call and nobody wants that.",
                    "A VM means on call",
                ),
            ],
        );
        let ops = serde_json::json!([
            {"op": "title", "title": "How to host the new service"},
            {"op": "add", "id": "hosting", "kind": "decision",
                "label": "How do we host the new service?",
                "attrs": {"decider": "Raj", "due": "2026-11-30"}, "cites": [14]},
            {"op": "add", "id": "first-year-cost", "kind": "criterion",
                "label": "First-year cost", "parent": "hosting", "cites": [19]},
            {"op": "add", "id": "quiet-nights", "kind": "criterion",
                "label": "Nobody is woken at night", "parent": "hosting", "cites": [19]},
            {"op": "add", "id": "kubernetes", "kind": "option", "label": "Managed Kubernetes",
                "parent": "hosting", "cites": [15]},
            {"op": "add", "id": "autoscaling", "kind": "pro", "label": "Autoscaling",
                "parent": "kubernetes", "cites": [15]},
            {"op": "add", "id": "team-knows", "kind": "pro",
                "label": "The team already knows it", "parent": "kubernetes", "cites": [15]},
            {"op": "add", "id": "three-thousand", "kind": "con",
                "label": "About three thousand a month", "parent": "kubernetes",
                "cites": [16]},
            {"op": "add", "id": "serverless", "kind": "option", "label": "Serverless",
                "parent": "hosting", "cites": [17]},
            {"op": "add", "id": "almost-free", "kind": "pro",
                "label": "Costs almost nothing at our volume", "parent": "serverless",
                "cites": [17]},
            {"op": "add", "id": "cold-starts", "kind": "con",
                "label": "Cold starts would hurt checkout", "parent": "serverless",
                "cites": [18]},
            {"op": "add", "id": "lock-in", "kind": "con", "label": "Locked to one vendor",
                "parent": "serverless", "cites": [18]},
            {"op": "add", "id": "single-vm", "kind": "option", "label": "A single VM",
                "parent": "hosting", "cites": [20]},
            {"op": "add", "id": "simplest", "kind": "pro", "label": "The simplest",
                "parent": "single-vm", "cites": [20]},
            {"op": "add", "id": "on-call", "kind": "con",
                "label": "Somebody is on call, and nobody wants that", "parent": "single-vm",
                "cites": [20]},
            {"op": "ask", "id": "how-cold", "about": ["cold-starts"],
                "text": "How long is a cold start, and how long can checkout wait?",
                "cites": [18]},
        ]);
        let note = "Laid out the three ways to host the service and what was said of each.";
        s.made(
            &expert::decision::DECISION,
            ops,
            note,
            "1 model call and 3240 tokens, $0.0071",
        );
        s
    }

    /// The minutes of a short meeting: what was decided, and who does what.
    pub fn minutes_demo() -> Self {
        let mut s = Self::talked(
            "The Monday meeting",
            &[
                (
                    "So we agreed the office move is January, not December.",
                    "Move in January",
                ),
                (
                    "Tom will get three quotes from movers by next Wednesday.",
                    "Tom gets mover quotes",
                ),
                ("The old lease ends in February.", "Lease ends February"),
                (
                    "We are opening a second support role.",
                    "Second support role",
                ),
                ("Rita writes the job ad.", "Rita writes the ad"),
                (
                    "I am not sure the budget covers a senior person.",
                    "Budget for a senior?",
                ),
            ],
        );
        let ops = serde_json::json!([
            {"op": "title", "title": "Monday meeting"},
            {"op": "add", "id": "office-move", "kind": "topic", "label": "The office move"},
            {"op": "add", "id": "january", "kind": "decision",
                "label": "The office moves in January, not December", "parent": "office-move",
                "cites": [14]},
            {"op": "add", "id": "quotes", "kind": "action",
                "label": "Get three quotes from movers",
                "attrs": {"owner": "Tom", "due": "2026-11-18"}, "parent": "office-move",
                "cites": [15]},
            {"op": "add", "id": "lease", "kind": "point",
                "label": "The old lease ends in February", "parent": "office-move",
                "cites": [16]},
            {"op": "add", "id": "support-role", "kind": "topic", "label": "Support hiring"},
            {"op": "add", "id": "second-role", "kind": "decision",
                "label": "Open a second support role", "parent": "support-role",
                "cites": [17]},
            {"op": "add", "id": "job-ad", "kind": "action", "label": "Write the job ad",
                "attrs": {"owner": "Rita"}, "parent": "support-role", "cites": [18]},
            {"op": "ask", "id": "senior-budget", "about": ["second-role"],
                "text": "Does the budget cover a senior person?", "cites": [19]},
            {"op": "ask", "id": "ad-when", "about": ["job-ad"],
                "text": "By when does Rita write the job ad?", "cites": [18]},
        ]);
        let note = "Took the minutes: two decisions, two actions and what stayed open.";
        s.made(
            &expert::minutes::MINUTES,
            ops,
            note,
            "1 model call and 2480 tokens, $0.0054",
        );
        s
    }

    /// An architecture: the parts of an order system and what passes between them.
    pub fn architecture_demo() -> Self {
        let mut s = Self::talked(
            "The order system",
            &[
                (
                    "The web app talks to an API gateway, nothing else is public.",
                    "Gateway in front",
                ),
                (
                    "Behind the gateway there is an orders service and a catalog service.",
                    "Orders and catalog",
                ),
                (
                    "Orders writes to Postgres and puts an event on the queue for every order.",
                    "Orders: Postgres, queue",
                ),
                (
                    "A fulfilment worker reads the queue and calls the courier's API.",
                    "Fulfilment worker",
                ),
                (
                    "Catalog reads from Postgres and caches in Redis.",
                    "Catalog caches in Redis",
                ),
                (
                    "Payments go to Stripe, straight from the orders service.",
                    "Stripe from orders",
                ),
                ("Everything has to stay in the EU region.", "EU only"),
                (
                    "Checkout has to answer in under 300 milliseconds.",
                    "Checkout under 300 ms",
                ),
            ],
        );
        let ops = serde_json::json!([
            {"op": "title", "title": "The order system"},
            {"op": "add", "id": "web-app", "kind": "component", "label": "Web app",
                "cites": [14]},
            {"op": "add", "id": "gateway", "kind": "component", "label": "API gateway",
                "body": "The only public part.", "cites": [14]},
            {"op": "add", "id": "orders", "kind": "component", "label": "Orders service",
                "cites": [15, 16]},
            {"op": "add", "id": "catalog", "kind": "component", "label": "Catalog service",
                "cites": [15, 18]},
            {"op": "add", "id": "worker", "kind": "component", "label": "Fulfilment worker",
                "cites": [17]},
            {"op": "add", "id": "postgres", "kind": "store", "label": "Postgres",
                "attrs": {"tech": "PostgreSQL"}, "cites": [16, 18]},
            {"op": "add", "id": "queue", "kind": "store", "label": "Order queue",
                "cites": [16, 17]},
            {"op": "add", "id": "redis", "kind": "store", "label": "Redis cache",
                "attrs": {"tech": "Redis"}, "cites": [18]},
            {"op": "add", "id": "stripe", "kind": "external", "label": "Stripe", "cites": [19]},
            {"op": "add", "id": "courier", "kind": "external", "label": "Courier API",
                "cites": [17]},
            {"op": "add", "id": "eu-only", "kind": "constraint",
                "label": "Everything stays in the EU region", "cites": [20]},
            {"op": "add", "id": "fast-checkout", "kind": "constraint",
                "label": "Checkout answers in under 300 ms", "parent": "orders",
                "cites": [21]},
            {"op": "link", "from": "web-app", "to": "gateway", "kind": "uses"},
            {"op": "link", "from": "gateway", "to": "orders", "kind": "uses"},
            {"op": "link", "from": "gateway", "to": "catalog", "kind": "uses"},
            {"op": "link", "from": "orders", "to": "postgres", "kind": "uses",
                "label": "writes"},
            {"op": "link", "from": "orders", "to": "queue", "kind": "uses",
                "label": "order events"},
            {"op": "link", "from": "orders", "to": "stripe", "kind": "uses",
                "label": "payments"},
            {"op": "link", "from": "worker", "to": "queue", "kind": "uses", "label": "reads"},
            {"op": "link", "from": "worker", "to": "courier", "kind": "uses"},
            {"op": "link", "from": "catalog", "to": "postgres", "kind": "uses",
                "label": "reads"},
            {"op": "link", "from": "catalog", "to": "redis", "kind": "uses",
                "label": "caches"},
            {"op": "ask", "id": "worker-owner", "about": ["worker"],
                "text": "Who owns the fulfilment worker?", "cites": [17]},
            {"op": "ask", "id": "queue-tech", "about": ["queue"],
                "text": "Which queue is it? Nobody named one.", "cites": [16]},
        ]);
        let note = "Drew the parts of the order system and what passes between them.";
        s.made(
            &expert::architect::ARCHITECT,
            ops,
            note,
            "1 model call and 3380 tokens, $0.0074",
        );
        s
    }

    /// A brief written from the talk: a proposal to pilot a four-day week.
    pub fn brief_demo() -> Self {
        let mut s = Self::talked(
            "The four-day week",
            &[
                (
                    "I want to pilot a four-day week in support, starting in January.",
                    "Pilot a four-day week",
                ),
                (
                    "Burnout is the top reason people leave, five of the last seven said so.",
                    "Burnout drives leaving",
                ),
                (
                    "Monday to Thursday, with a rota so that Fridays are still covered.",
                    "Rota covers Fridays",
                ),
                (
                    "We measure response time and customer satisfaction against this quarter.",
                    "Measure against this quarter",
                ),
                (
                    "Three months, then we decide whether to keep it.",
                    "Three months, then decide",
                ),
                (
                    "Helen has to sign off the rota change by mid December.",
                    "Helen signs off the rota",
                ),
            ],
        );
        let ops = serde_json::json!([
            {"op": "title", "title": "A four-day week in support: a pilot"},
            {"op": "add", "id": "summary", "kind": "summary", "label": "Summary",
                "body": "Support pilots a four-day week from January for three months. The team works Monday to Thursday and a rota keeps Fridays covered. Response time and customer satisfaction are measured against this quarter, and then it is decided whether to keep it.",
                "cites": [14, 16, 17, 18]},
            {"op": "add", "id": "why-now", "kind": "section", "label": "Why now",
                "body": "Burnout is the top reason people leave support. Five of the last seven who left said so.",
                "cites": [15]},
            {"op": "add", "id": "proposal", "kind": "section", "label": "What is proposed",
                "body": "A four-day week in support, starting in January.\n\nThe team works Monday to Thursday. A rota keeps Fridays covered, so customers see no change.",
                "cites": [14, 16]},
            {"op": "add", "id": "measure", "kind": "section", "label": "How we will know",
                "body": "Response time and customer satisfaction, measured against this quarter. The pilot runs three months, and then it is decided whether to keep it.",
                "cites": [17, 18]},
            {"op": "add", "id": "needs", "kind": "section", "label": "What we need",
                "body": "Helen signs off the rota change by mid December.", "cites": [19]},
            {"op": "ask", "id": "which-day", "about": ["needs"],
                "text": "Which day in December is the rota change needed by?", "cites": [19]},
            {"op": "ask", "id": "who-decides", "about": ["measure"],
                "text": "Who decides after three months whether to keep it?", "cites": [18]},
        ]);
        let note = "Wrote the proposal up as a brief of a summary and four sections.";
        s.made(
            &expert::writer::WRITER,
            ops,
            note,
            "1 model call and 2890 tokens, $0.0063",
        );
        s
    }
}
