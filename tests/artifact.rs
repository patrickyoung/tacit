use std::collections::BTreeMap;
use tacit::artifact::{self, Artifact, ArtifactEvent, Link, Node, Op, Question, replay, step};
use tacit::artifact::{Agreement, MAX_REMOVED, MAX_SIGNED};
use tacit::artifact::{MAX_ABOUT, MAX_DIRECTION, MAX_DIRECTIONS, MAX_REMARK, MAX_REMARKS, Remark};

fn node(id: &str, kind: &str, label: &str, parent: Option<&str>, cites: &[u64]) -> Node {
    Node {
        id: id.into(),
        kind: kind.into(),
        label: label.into(),
        parent: parent.map(Into::into),
        cites: cites.to_vec(),
        ..Default::default()
    }
}
fn add(id: &str, kind: &str, label: &str, parent: Option<&str>, cites: &[u64]) -> Op {
    Op::Add(node(id, kind, label, parent, cites))
}
fn attrs(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect()
}
fn set(id: &str, pairs: &[(&str, &str)]) -> Op {
    Op::Edit {
        id: id.into(),
        kind: None,
        label: None,
        body: None,
        attrs: attrs(pairs),
        cites: None,
        follows: None,
    }
}
fn relabel(id: &str, label: &str) -> Op {
    Op::Edit {
        id: id.into(),
        kind: None,
        label: Some(label.into()),
        body: None,
        attrs: BTreeMap::new(),
        cites: None,
        follows: None,
    }
}
fn moved(id: &str, parent: Option<&str>) -> Op {
    Op::Move {
        id: id.into(),
        parent: parent.map(Into::into),
    }
}
fn order(ids: &[&str]) -> Op {
    Op::Order {
        ids: ids.iter().map(|id| id.to_string()).collect(),
    }
}
fn remove(id: &str) -> Op {
    Op::Remove { id: id.into() }
}
fn link(from: &str, to: &str, kind: &str, label: &str) -> Op {
    Op::Link(Link {
        from: from.into(),
        to: to.into(),
        kind: kind.into(),
        label: label.into(),
    })
}
fn depends(from: &str, to: &str) -> Op {
    link(from, to, "depends_on", "")
}
fn unlink(from: &str, to: &str) -> Op {
    Op::Unlink {
        from: from.into(),
        to: to.into(),
        kind: "depends_on".into(),
    }
}
fn ask(id: &str, about: &[&str], text: &str) -> Op {
    Op::Ask(Question {
        id: id.into(),
        about: about.iter().map(|id| id.to_string()).collect(),
        text: text.into(),
        cites: vec![],
        follows: vec![],
    })
}
fn settle(id: &str) -> Op {
    Op::Settle { id: id.into() }
}
fn title(title: &str) -> Op {
    Op::Title {
        title: title.into(),
    }
}
fn fresh() -> Artifact {
    Artifact {
        expert: "planner".into(),
        ..Default::default()
    }
}
/// A small plan: a goal, two phases, three tasks, a dependency and an open question.
fn plan() -> Artifact {
    replay(
        &fresh(),
        &[
            title("Shop launch"),
            add("launch", "goal", "Open the shop in December", None, &[1]),
            add("premises", "phase", "Premises", Some("launch"), &[]),
            add("stock", "phase", "Stock", Some("launch"), &[]),
            add(
                "sign-lease",
                "task",
                "Sign the lease",
                Some("premises"),
                &[2, 3],
            ),
            add(
                "fit-out",
                "task",
                "Fit out the shop",
                Some("premises"),
                &[4],
            ),
            add(
                "order-stock",
                "task",
                "Order the first stock",
                Some("stock"),
                &[5],
            ),
            depends("fit-out", "sign-lease"),
            ask("who-fits-out", &["fit-out"], "Who is fitting out the shop?"),
        ],
    )
    .unwrap()
}
fn read(a: &Artifact) -> Vec<(usize, &str)> {
    a.outline()
        .into_iter()
        .map(|(depth, node)| (depth, node.id.as_str()))
        .collect()
}
fn under<'a>(a: &'a Artifact, parent: Option<&'a str>) -> Vec<&'a str> {
    a.children(parent).map(|node| node.id.as_str()).collect()
}
fn refusal(a: &Artifact, op: &Op) -> String {
    step(&mut a.clone(), op).unwrap_err()
}
fn built(ops: Vec<Op>, seen: u64) -> ArtifactEvent {
    ArtifactEvent::Built {
        expert: "planner".into(),
        method: 1,
        ops,
        seen,
        note: String::new(),
    }
}
fn restored(artifact: Option<&Artifact>) -> ArtifactEvent {
    ArtifactEvent::Restored {
        artifact: artifact.cloned().map(Box::new),
        reason: "undo".into(),
    }
}

#[test]
fn a_plan_reads_as_an_outline_with_parents_before_children() {
    let plan = plan();
    assert_eq!(plan.title, "Shop launch");
    assert_eq!(
        read(&plan),
        [
            (0, "launch"),
            (1, "premises"),
            (2, "sign-lease"),
            (2, "fit-out"),
            (1, "stock"),
            (2, "order-stock")
        ]
    );
    assert_eq!(under(&plan, None), ["launch"]);
    assert_eq!(under(&plan, Some("premises")), ["sign-lease", "fit-out"]);
    assert_eq!(plan.node("fit-out").unwrap().cites, [4]);
    assert!(plan.node("gone").is_none());

    // The reading follows the tree and not how the nodes are held: a child may be held
    // before its parent.
    let mut held = plan.clone();
    held.nodes.reverse();
    held.validate().unwrap();
    assert_eq!(
        read(&held),
        [
            (0, "launch"),
            (1, "stock"),
            (2, "order-stock"),
            (1, "premises"),
            (2, "fit-out"),
            (2, "sign-lease")
        ]
    );
}

#[test]
fn a_node_is_added_last_among_its_siblings_and_only_once() {
    let mut plan = plan();
    let before = plan.clone();
    // The same node again, exactly as it stands, changes nothing.
    let again = add(
        "sign-lease",
        "task",
        "Sign the lease",
        Some("premises"),
        &[2, 3],
    );
    step(&mut plan, &again).unwrap();
    assert_eq!(plan, before);

    let taken = add("sign-lease", "task", "Sign a lease", Some("premises"), &[2]);
    assert!(refusal(&plan, &taken).contains("already exists"));
    let orphan = add("insure", "task", "Insure the shop", Some("paperwork"), &[]);
    assert_eq!(refusal(&plan, &orphan), "There is no node paperwork");

    let insure = add("insure", "task", "Insure the shop", Some("premises"), &[6]);
    step(&mut plan, &insure).unwrap();
    assert_eq!(
        under(&plan, Some("premises")),
        ["sign-lease", "fit-out", "insure"]
    );
    plan.validate().unwrap();
}

#[test]
fn an_edit_changes_what_it_names_and_leaves_the_rest() {
    let mut plan = plan();
    step(
        &mut plan,
        &set("fit-out", &[("owner", "Sam"), ("due", "2026-12-04")]),
    )
    .unwrap();
    let node = plan.node("fit-out").unwrap();
    assert_eq!(node.label, "Fit out the shop");
    assert_eq!(node.cites, [4]);
    assert_eq!(
        node.attrs,
        attrs(&[("due", "2026-12-04"), ("owner", "Sam")])
    );

    // An empty value clears an attribute, and new citations stand in place of the old.
    let edit = Op::Edit {
        id: "fit-out".into(),
        kind: Some("milestone".into()),
        label: Some("The shop is fitted out".into()),
        body: Some("Shelving, till and signage.".into()),
        attrs: attrs(&[("owner", ""), ("effort", "")]),
        cites: Some(vec![4, 9]),
        follows: None,
    };
    step(&mut plan, &edit).unwrap();
    let node = plan.node("fit-out").unwrap();
    assert_eq!(node.kind, "milestone");
    assert_eq!(node.label, "The shop is fitted out");
    assert_eq!(node.body, "Shelving, till and signage.");
    assert_eq!(node.attrs, attrs(&[("due", "2026-12-04")]));
    assert_eq!(node.cites, [4, 9]);
    assert_eq!(node.parent.as_deref(), Some("premises"));
    plan.validate().unwrap();

    assert_eq!(
        refusal(&plan, &relabel("gone", "Gone")),
        "There is no node gone"
    );
    assert!(refusal(&plan, &relabel("fit-out", "")).contains("needs a label"));
}

#[test]
fn a_move_carries_everything_under_it_and_never_into_itself() {
    let mut plan = plan();
    step(&mut plan, &moved("premises", Some("stock"))).unwrap();
    assert_eq!(
        read(&plan),
        [
            (0, "launch"),
            (1, "stock"),
            (2, "order-stock"),
            (2, "premises"),
            (3, "sign-lease"),
            (3, "fit-out")
        ]
    );
    assert!(refusal(&plan, &moved("stock", Some("fit-out"))).contains("sits under it"));
    assert!(refusal(&plan, &moved("stock", Some("stock"))).contains("sits under it"));
    assert_eq!(
        refusal(&plan, &moved("stock", Some("gone"))),
        "There is no node gone"
    );

    step(&mut plan, &moved("premises", None)).unwrap();
    assert_eq!(
        read(&plan),
        [
            (0, "launch"),
            (1, "stock"),
            (2, "order-stock"),
            (0, "premises"),
            (1, "sign-lease"),
            (1, "fit-out")
        ]
    );
    // Where it already is: nothing changes, not even its place among its siblings.
    let before = plan.clone();
    step(&mut plan, &moved("launch", None)).unwrap();
    assert_eq!(plan, before);
    plan.validate().unwrap();
}

#[test]
fn an_order_reseats_the_nodes_it_names_and_leaves_the_rest() {
    let mut plan = plan();
    step(&mut plan, &order(&["stock", "premises"])).unwrap();
    assert_eq!(
        read(&plan),
        [
            (0, "launch"),
            (1, "stock"),
            (2, "order-stock"),
            (1, "premises"),
            (2, "sign-lease"),
            (2, "fit-out")
        ]
    );
    // A node that has gone is passed over, and one named twice sits where it was first named.
    step(
        &mut plan,
        &order(&["fit-out", "gone", "sign-lease", "fit-out"]),
    )
    .unwrap();
    assert_eq!(under(&plan, Some("premises")), ["fit-out", "sign-lease"]);
    assert_eq!(under(&plan, Some("launch")), ["stock", "premises"]);
    assert_eq!(plan.nodes.len(), 6);
    plan.validate().unwrap();
}

#[test]
fn removing_a_node_takes_what_is_under_it_and_what_points_there() {
    let mut plan = plan();
    step(&mut plan, &depends("order-stock", "sign-lease")).unwrap();
    step(
        &mut plan,
        &ask("how-much", &[], "How much stock is ordered?"),
    )
    .unwrap();
    let both = ask("by-when", &["sign-lease", "order-stock"], "By when?");
    step(&mut plan, &both).unwrap();
    step(&mut plan, &remove("premises")).unwrap();
    assert_eq!(
        read(&plan),
        [(0, "launch"), (1, "stock"), (2, "order-stock")]
    );
    assert!(plan.links.is_empty());
    // A question goes with the last node it was about: one about the whole plan stays, and
    // one about two nodes is now about the one that is left.
    let asked = |q: &Question| (q.id.clone(), q.about.clone());
    assert_eq!(
        plan.questions.iter().map(asked).collect::<Vec<_>>(),
        [
            ("how-much".to_string(), vec![]),
            ("by-when".to_string(), vec!["order-stock".to_string()])
        ]
    );
    plan.validate().unwrap();
    assert_eq!(
        refusal(&plan, &remove("premises")),
        "There is no node premises"
    );
}

#[test]
fn a_link_is_one_per_pair_and_kind() {
    let mut plan = plan();
    let before = plan.clone();
    step(&mut plan, &depends("fit-out", "sign-lease")).unwrap();
    assert_eq!(plan, before);

    // Said again with a label, the label changes and the link is still one.
    step(
        &mut plan,
        &link("fit-out", "sign-lease", "depends_on", "needs the keys"),
    )
    .unwrap();
    assert_eq!(plan.links.len(), 1);
    assert_eq!(plan.links[0].label, "needs the keys");

    // The other way round and another kind are other links. Whether a kind may loop is
    // for the expert that uses it.
    step(&mut plan, &depends("sign-lease", "fit-out")).unwrap();
    step(&mut plan, &link("fit-out", "sign-lease", "relates_to", "")).unwrap();
    assert_eq!(plan.links.len(), 3);
    plan.validate().unwrap();

    assert!(refusal(&plan, &depends("fit-out", "fit-out")).contains("cannot link to itself"));
    assert_eq!(
        refusal(&plan, &depends("fit-out", "gone")),
        "There is no node gone"
    );

    step(&mut plan, &unlink("fit-out", "sign-lease")).unwrap();
    assert_eq!(plan.links.len(), 2);
    assert_eq!(
        refusal(&plan, &unlink("fit-out", "sign-lease")),
        "There is no depends_on link from fit-out to sign-lease"
    );
}

#[test]
fn a_question_is_reworded_by_asking_again_and_goes_when_settled() {
    let mut plan = plan();
    let reworded = "Who fits out the shop, and by when?";
    step(&mut plan, &ask("who-fits-out", &["fit-out"], reworded)).unwrap();
    assert_eq!(plan.questions.len(), 1);
    assert_eq!(plan.questions[0].text, reworded);
    assert_eq!(
        refusal(&plan, &ask("when", &["fit-out", "gone"], "When?")),
        "There is no node gone"
    );

    step(&mut plan, &settle("who-fits-out")).unwrap();
    assert!(plan.questions.is_empty());
    assert_eq!(
        refusal(&plan, &settle("who-fits-out")),
        "There is no question who-fits-out"
    );
}

#[test]
fn what_breaks_the_structure_is_refused_with_a_reason() {
    let plan = plan();
    let long = "x".repeat(artifact::MAX_LABEL + 1);
    let many: Vec<(String, String)> = (0..=artifact::MAX_ATTRS)
        .map(|n| (format!("extra_{n}"), "yes".to_string()))
        .collect();
    let many: Vec<(&str, &str)> = many.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    let refused = [
        (
            add("Sign Lease", "task", "Sign", None, &[]),
            "lowercase slug",
        ),
        (add("", "task", "Sign", None, &[]), "lowercase slug"),
        (
            add("sign", "a task", "Sign", None, &[]),
            "one lowercase word",
        ),
        (add("sign", "task", "", None, &[]), "needs a label"),
        (add("sign", "task", " Sign ", None, &[]), "needs a label"),
        (
            add("sign", "task", "Sign\nthe lease", None, &[]),
            "needs a label",
        ),
        (add("sign", "task", &long, None, &[]), "needs a label"),
        (
            add("sign", "task", "Sign", None, &[2, 2]),
            "cites each thought once",
        ),
        (set("fit-out", &[("Owner", "Sam")]), "one lowercase word"),
        (set("fit-out", &[("owner", " Sam ")]), "must be one line"),
        (set("fit-out", &many), "attributes"),
        (title(""), "one short line"),
        (title("Two\nlines"), "one short line"),
        (
            link("fit-out", "launch", "Depends On", ""),
            "one lowercase word",
        ),
        (link("fit-out", "launch", "depends_on", "a\nb"), "one line"),
        (ask("Who?", &[], "Who?"), "lowercase slug"),
        (ask("who", &[], ""), "must be one line"),
        (
            ask("who", &["fit-out", "fit-out"], "Who?"),
            "names each node it is about once",
        ),
    ];
    for (op, reason) in refused {
        let error = refusal(&plan, &op);
        assert!(error.contains(reason), "{op:?}: {error}");
        // Strictly, one such edit refuses the whole turn.
        let turn = [relabel("launch", "Open the shop"), op];
        assert!(replay(&plan, &turn).is_err());
    }
}

#[test]
fn the_tree_is_only_so_deep() {
    let mut a = fresh();
    for level in 0..artifact::MAX_DEPTH {
        let parent = level.checked_sub(1).map(|above| format!("level-{above}"));
        let id = format!("level-{level}");
        step(&mut a, &add(&id, "phase", "Deeper", parent.as_deref(), &[])).unwrap();
    }
    let deepest = format!("level-{}", artifact::MAX_DEPTH - 1);
    let deeper = add("too-deep", "task", "Deeper still", Some(&deepest), &[]);
    assert!(refusal(&a, &deeper).contains("levels deep"));

    // A move is held to the same depth, for everything it carries.
    step(&mut a, &add("aside", "phase", "Aside", None, &[])).unwrap();
    step(
        &mut a,
        &add("aside-task", "task", "A task", Some("aside"), &[]),
    )
    .unwrap();
    let above = format!("level-{}", artifact::MAX_DEPTH - 2);
    assert!(refusal(&a, &moved("aside", Some(&above))).contains("levels deep"));
    step(&mut a, &moved("aside-task", Some(&above))).unwrap();
    a.validate().unwrap();
}

#[test]
fn an_artifact_and_a_turn_are_only_so_large() {
    let mut a = fresh();
    for n in 0..artifact::MAX_NODES {
        step(
            &mut a,
            &add(&format!("task-{n}"), "task", "A task", None, &[]),
        )
        .unwrap();
    }
    a.validate().unwrap();
    let more = add("one-more", "task", "One more", None, &[]);
    assert!(refusal(&a, &more).contains("at most"));

    let turn = vec![title("Shop launch"); artifact::MAX_OPS + 1];
    assert_eq!(
        replay(&plan(), &turn).unwrap_err(),
        "Too many edits in one turn"
    );
    assert!(replay(&plan(), &turn[..artifact::MAX_OPS]).is_ok());
}

#[test]
fn a_snapshot_must_keep_the_structure() {
    type Damage = fn(&mut Artifact);
    let plan = plan();
    let broken: [(&str, Damage); 10] = [
        ("which is not a node", |a| a.links[0].to = "gone".into()),
        ("share the ID", |a| a.nodes.push(a.nodes[3].clone())),
        ("inside itself", |a| {
            a.nodes[0].parent = Some("fit-out".into())
        }),
        ("no node gone to hold", |a| {
            a.nodes[1].parent = Some("gone".into())
        }),
        ("linked twice", |a| a.links.push(a.links[0].clone())),
        ("which is not a node", |a| {
            a.questions[0].about = vec!["gone".into()]
        }),
        ("share the ID", |a| a.questions.push(a.questions[0].clone())),
        ("lowercase slug", |a| a.expert = "The Planner".into()),
        ("one short line", |a| a.title = "Two\nlines".into()),
        ("needs a label", |a| a.nodes[2].label.clear()),
    ];
    for (reason, damage) in broken {
        let mut damaged = plan.clone();
        damage(&mut damaged);
        let error = damaged.validate().unwrap_err();
        assert!(error.contains(reason), "{error}");
        assert!(restored(Some(&damaged)).reduce(Some(&plan)).is_err());
    }
}

#[test]
fn the_first_build_creates_the_artifact_and_each_one_reads_further() {
    let goal = add("launch", "goal", "Open the shop", None, &[1]);
    let first = built(vec![goal], 4).reduce(None).unwrap().unwrap();
    assert_eq!(first.expert, "planner");
    assert_eq!(first.seen, 4);
    assert_eq!(read(&first), [(0, "launch")]);

    // A part that changed nothing still moves the reading on, and never back.
    let second = built(vec![], 9).reduce(Some(&first)).unwrap().unwrap();
    assert_eq!(second.nodes, first.nodes);
    assert_eq!(second.seen, 9);
    assert!(built(vec![], 9).reduce(Some(&second)).is_ok());
    assert!(built(vec![], 8).reduce(Some(&second)).is_err());

    let other = |expert: &str| ArtifactEvent::Built {
        expert: expert.into(),
        method: 1,
        ops: vec![],
        seen: 9,
        note: String::new(),
    };
    let kept = other("process-designer").reduce(Some(&second));
    assert_eq!(kept.unwrap_err(), "This artifact is kept by planner");
    assert!(other("The Planner").reduce(None).is_err());
}

#[test]
fn a_turn_with_one_bad_edit_is_refused_whole() {
    let plan = plan();
    let before = plan.clone();
    let insure = add("insure", "task", "Insure the shop", Some("premises"), &[6]);
    let turn = built(vec![insure.clone(), remove("gone")], 20);
    assert_eq!(
        turn.reduce(Some(&plan)).unwrap_err(),
        "There is no node gone"
    );
    assert_eq!(plan, before);
    let next = built(vec![insure], 20)
        .reduce(Some(&plan))
        .unwrap()
        .unwrap();
    assert_eq!(next.nodes.len(), plan.nodes.len() + 1);
}

#[test]
fn restoring_puts_back_a_snapshot_and_none_discards() {
    let plan = plan();
    let cut = built(vec![remove("stock")], 30);
    let later = cut.reduce(Some(&plan)).unwrap().unwrap();
    assert_eq!(later.seen, 30);
    // What it had read goes back with it, so the plan is behind again.
    let undone = restored(Some(&plan)).reduce(Some(&later)).unwrap();
    assert_eq!(undone.as_ref(), Some(&plan));
    assert_eq!(restored(None).reduce(Some(&plan)).unwrap(), None);
    assert_eq!(restored(None).reduce(None).unwrap(), None);
    assert_eq!(restored(Some(&plan)).reduce(None).unwrap(), Some(plan));
}

/// The journal's hash check serialises each parsed event again, so this text is the format.
/// A change that fails this test stops saved sessions from opening.
#[test]
fn journaled_edits_serialise_to_the_same_bytes_for_good() {
    let ops = [
        r#"{"op":"add","id":"launch","kind":"goal","label":"Open the shop"}"#,
        r#"{"op":"add","id":"sign-lease","kind":"task","label":"Sign the lease","body":"Two years, with a break.","attrs":{"due":"2026-12-04","owner":"Sam"},"parent":"launch","cites":[2,3]}"#,
        r#"{"op":"edit","id":"sign-lease","label":"Sign a lease","attrs":{"owner":""},"cites":[2,3,7]}"#,
        r#"{"op":"edit","id":"sign-lease","kind":"milestone","body":""}"#,
        r#"{"op":"move","id":"sign-lease"}"#,
        r#"{"op":"move","id":"sign-lease","parent":"launch"}"#,
        r#"{"op":"order","ids":["sign-lease","launch"]}"#,
        r#"{"op":"remove","id":"sign-lease"}"#,
        r#"{"op":"link","from":"fit-out","to":"sign-lease","kind":"depends_on"}"#,
        r#"{"op":"link","from":"fit-out","to":"sign-lease","kind":"depends_on","label":"needs the keys"}"#,
        r#"{"op":"unlink","from":"fit-out","to":"sign-lease","kind":"depends_on"}"#,
        r#"{"op":"ask","id":"when","text":"When does the shop open?"}"#,
        r#"{"op":"ask","id":"who-fits-out","about":["fit-out"],"text":"Who fits out the shop?","cites":[4]}"#,
        r#"{"op":"settle","id":"who-fits-out"}"#,
        r#"{"op":"title","title":"Shop launch"}"#,
        r#"{"op":"add","id":"fit-out","kind":"task","label":"Fit out the shop","parent":"launch","cites":[4],"kept":["label","owner"]}"#,
        r#"{"op":"keep","id":"sign-lease"}"#,
        r#"{"op":"keep","id":"sign-lease","parts":["due","label","owner"]}"#,
        r#"{"op":"release","id":"sign-lease"}"#,
        r#"{"op":"add","id":"insure","kind":"task","label":"Take out insurance","parent":"launch","follows":["k4d1aa"]}"#,
        r#"{"op":"add","id":"till","kind":"task","label":"Set up a till","parent":"launch","cites":[4],"follows":["k4d1aa","k9e0b2"],"kept":["label"]}"#,
        r#"{"op":"edit","id":"sign-lease","cites":[2],"follows":["k4d1aa"]}"#,
        r#"{"op":"edit","id":"sign-lease","follows":[]}"#,
        r#"{"op":"ask","id":"who-insures","about":["insure"],"text":"Who takes out the insurance?","follows":["k4d1aa"]}"#,
        r#"{"op":"ask","id":"who-pays","text":"Who pays?","cites":[4],"follows":["k4d1aa","k9e0b2"]}"#,
    ];
    for journaled in ops {
        let op: Op = serde_json::from_str(journaled).unwrap();
        assert_eq!(serde_json::to_string(&op).unwrap(), journaled);
    }
    let events = [
        format!(
            r#"{{"kind":"built","expert":"planner","method":1,"ops":[{}],"seen":12,"note":"Read thoughts 1 to 11"}}"#,
            ops.join(",")
        ),
        r#"{"kind":"restored","artifact":{"expert":"planner","title":"Shop launch","nodes":[{"id":"launch","kind":"goal","label":"Open the shop"},{"id":"fit-out","kind":"task","label":"Fit out the shop","attrs":{"owner":"Sam"},"parent":"launch","cites":[4]}],"links":[{"from":"fit-out","to":"launch","kind":"depends_on"}],"questions":[{"id":"when","text":"When does the shop open?"}],"seen":12},"reason":"undo"}"#.to_string(),
        r#"{"kind":"restored","artifact":{"expert":"planner","title":"","nodes":[],"links":[],"questions":[],"seen":0},"reason":"undo"}"#.to_string(),
        r#"{"kind":"restored","artifact":null,"reason":"discard"}"#.to_string(),
        format!(
            r#"{{"kind":"guided","expert":"planner","method":1,"instruction":"Lena signs the lease, not Sam.","ops":[{}],"note":"Lena now signs"}}"#,
            ops.join(",")
        ),
        r#"{"kind":"guided","expert":"planner","method":1,"instruction":"Keep every label short.","ops":[],"note":""}"#.to_string(),
        r#"{"kind":"restored","artifact":{"expert":"planner","title":"Shop launch","nodes":[{"id":"launch","kind":"goal","label":"Open the shop","kept":["label"]}],"links":[],"questions":[],"seen":12,"directions":["Lena signs the lease, not Sam."]},"reason":"undo"}"#.to_string(),
        r#"{"kind":"restored","artifact":{"expert":"planner","title":"Shop launch","nodes":[{"id":"launch","kind":"goal","label":"Open the shop","cites":[1]},{"id":"insure","kind":"task","label":"Take out insurance","parent":"launch","follows":["k4d1aa"]},{"id":"till","kind":"task","label":"Set up a till","parent":"launch","cites":[4],"follows":["k4d1aa","k9e0b2"],"kept":["label"]}],"links":[],"questions":[{"id":"who-insures","about":["insure"],"text":"Who takes out the insurance?","follows":["k4d1aa"]},{"id":"who-pays","text":"Who pays?","cites":[4],"follows":["k9e0b2"]}],"seen":12},"reason":"undo"}"#.to_string(),
        r#"{"kind":"reviewed","expert":"planner","remarks":[{"strain":"stale","about":["fit-out"],"text":"Fit out the shop is Sam's; Lena took it over.","cites":[4,7]},{"strain":"missed","text":"Nothing holds the till that was asked for.","cites":[5]},{"strain":"doubled","about":["launch","fit-out"],"text":"These are one thing said twice."}]}"#.to_string(),
        r#"{"kind":"reviewed","expert":"planner","remarks":[]}"#.to_string(),
        r#"{"kind":"agreed","expert":"planner","agreed":true,"note":"Confidence: Payments 4, Web 3. Agreed with 1 open question."}"#.to_string(),
        r#"{"kind":"agreed","expert":"planner","agreed":true}"#.to_string(),
        r#"{"kind":"agreed","expert":"planner","agreed":false}"#.to_string(),
        r#"{"kind":"restored","artifact":{"expert":"planner","title":"Shop launch","nodes":[{"id":"launch","kind":"goal","label":"Open the shop","cites":[1]}],"links":[],"questions":[],"seen":12,"agreed":{"note":"Agreed with 1 open question.","changed":["launch"],"removed":["Fit out the shop"]}},"reason":"undo"}"#.to_string(),
        r#"{"kind":"restored","artifact":{"expert":"planner","title":"Shop launch","nodes":[{"id":"launch","kind":"goal","label":"Open the shop","cites":[1]}],"links":[],"questions":[],"seen":12,"agreed":{}},"reason":"undo"}"#.to_string(),
        r#"{"kind":"restored","artifact":{"expert":"planner","title":"Shop launch","nodes":[{"id":"launch","kind":"goal","label":"Open the shop in December","cites":[1]}],"links":[],"questions":[],"seen":12,"directions":["Keep every label short."],"remarks":[{"strain":"unsaid","about":["launch"],"text":"Nobody said December.","cites":[1]}]},"reason":"undo"}"#.to_string(),
    ];
    for journaled in events {
        let event: ArtifactEvent = serde_json::from_str(&journaled).unwrap();
        assert_eq!(serde_json::to_string(&event).unwrap(), journaled);
    }
}

fn keep(id: &str, parts: &[&str]) -> Op {
    Op::Keep {
        id: id.into(),
        parts: parts.iter().map(|part| part.to_string()).collect(),
    }
}
fn release(id: &str) -> Op {
    Op::Release { id: id.into() }
}
/// The parts of a node the user decided, in the order they are journaled.
fn kept<'a>(a: &'a Artifact, id: &str) -> Vec<&'a str> {
    let node = a.node(id).unwrap();
    node.kept.iter().map(String::as_str).collect()
}
fn guided(instruction: &str, ops: Vec<Op>) -> ArtifactEvent {
    ArtifactEvent::Guided {
        expert: "planner".into(),
        method: 1,
        instruction: instruction.into(),
        ops,
        note: String::new(),
    }
}

#[test]
fn what_the_user_decided_is_kept_by_part_until_it_is_released() {
    let mut plan = plan();
    step(&mut plan, &set("sign-lease", &[("owner", "Sam")])).unwrap();
    step(&mut plan, &keep("sign-lease", &["owner"])).unwrap();
    assert_eq!(kept(&plan, "sign-lease"), ["owner"]);
    // Keeping more adds to what is kept, and keeping a part again changes nothing.
    step(&mut plan, &keep("sign-lease", &["label", "owner"])).unwrap();
    assert_eq!(kept(&plan, "sign-lease"), ["label", "owner"]);
    let before = plan.clone();
    step(&mut plan, &keep("sign-lease", &["owner"])).unwrap();
    assert_eq!(plan, before);

    // With no part named a node is kept in all it holds. Its place is always one of them,
    // also at the top of the tree; its text is one only when it has some.
    step(&mut plan, &keep("fit-out", &[])).unwrap();
    assert_eq!(kept(&plan, "fit-out"), ["kind", "label", "parent"]);
    step(&mut plan, &keep("launch", &[])).unwrap();
    assert_eq!(kept(&plan, "launch"), ["kind", "label", "parent"]);
    let described = Op::Edit {
        id: "order-stock".into(),
        kind: None,
        label: None,
        body: Some("Two pallets to start with.".into()),
        attrs: attrs(&[("due", "2026-12-01")]),
        cites: None,
        follows: None,
    };
    step(&mut plan, &described).unwrap();
    step(&mut plan, &keep("order-stock", &[])).unwrap();
    assert_eq!(
        kept(&plan, "order-stock"),
        ["body", "due", "kind", "label", "parent"]
    );

    // The structure records what was decided. Holding it still is the live turn's work, so a
    // journaled edit of a kept part replays as it was made.
    step(&mut plan, &set("sign-lease", &[("owner", "Lena")])).unwrap();
    assert_eq!(plan.node("sign-lease").unwrap().attrs["owner"], "Lena");
    assert_eq!(kept(&plan, "sign-lease"), ["label", "owner"]);
    // A node added again exactly as it stands is still no change, kept or not.
    let before = plan.clone();
    let again = add(
        "fit-out",
        "task",
        "Fit out the shop",
        Some("premises"),
        &[4],
    );
    step(&mut plan, &again).unwrap();
    assert_eq!(plan, before);

    step(&mut plan, &release("sign-lease")).unwrap();
    assert!(kept(&plan, "sign-lease").is_empty());
    assert_eq!(plan.node("sign-lease").unwrap().attrs["owner"], "Lena");
    assert_eq!(kept(&plan, "fit-out"), ["kind", "label", "parent"]);
    let before = plan.clone();
    step(&mut plan, &release("sign-lease")).unwrap();
    assert_eq!(plan, before);

    assert_eq!(
        refusal(&plan, &keep("paperwork", &[])),
        "There is no node paperwork"
    );
    assert_eq!(
        refusal(&plan, &release("paperwork")),
        "There is no node paperwork"
    );
    assert_eq!(
        refusal(&plan, &keep("fit-out", &["Due date"])),
        "Part \"Due date\" must be one lowercase word such as depends_on"
    );
    // A node keeps no more parts than it can hold: its own four and every attribute.
    let many: Vec<String> = (0..26).map(|n| format!("part-{n}")).collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    assert_eq!(
        refusal(&plan, &keep("fit-out", &many)),
        "Node fit-out keeps more parts than a node holds"
    );
    step(&mut plan, &keep("fit-out", &many[..25])).unwrap();
    assert_eq!(kept(&plan, "fit-out").len(), artifact::MAX_ATTRS + 4);
    plan.validate().unwrap();
}

#[test]
fn an_instruction_is_carried_out_and_joins_the_standing_guidance() {
    let plan = built(vec![], 12).reduce(Some(&plan())).unwrap().unwrap();
    let told = "Lena signs the lease, not Sam.";
    let lena = vec![
        set("sign-lease", &[("owner", "Lena")]),
        keep("sign-lease", &["owner"]),
    ];
    let next = guided(told, lena.clone())
        .reduce(Some(&plan))
        .unwrap()
        .unwrap();
    assert_eq!(next.node("sign-lease").unwrap().attrs["owner"], "Lena");
    assert_eq!(kept(&next, "sign-lease"), ["owner"]);
    assert_eq!(next.directions, [told]);
    // Nothing new was read, so the plan is as far behind as it was.
    assert_eq!(next.seen, 12);

    // A standing preference changes no node and is remembered all the same.
    let rule = "Keep every label under five words.";
    let ruled = guided(rule, vec![]).reduce(Some(&next)).unwrap().unwrap();
    assert_eq!(ruled.directions, [told, rule]);
    assert_eq!((&ruled.nodes, ruled.seen), (&next.nodes, 12));
    // Only the newest are kept, in the order they were given.
    let mut long = ruled.clone();
    for n in 0..MAX_DIRECTIONS {
        let rule = guided(&format!("Rule {n}"), vec![]);
        long = rule.reduce(Some(&long)).unwrap().unwrap();
    }
    assert_eq!(long.directions.len(), MAX_DIRECTIONS);
    assert_eq!(long.directions[0], "Rule 0");
    assert_eq!(long.directions[MAX_DIRECTIONS - 1], "Rule 19");
    long.validate().unwrap();
    let as_long = "x".repeat(MAX_DIRECTION);
    let longest = guided(&as_long, vec![]).reduce(Some(&plan)).unwrap();
    assert_eq!(longest.unwrap().directions, [as_long]);

    // An instruction is journaled as it was given, or not at all.
    let absent = "An instruction must be present and under 8000 characters";
    let padded = "An instruction is kept as it was given, without padding";
    let too_long = "x".repeat(MAX_DIRECTION + 1);
    for (instruction, reason) in [
        ("", absent),
        ("  ", absent),
        (too_long.as_str(), absent),
        (" Lena signs. ", padded),
        ("Lena signs.\n", padded),
    ] {
        let turn = guided(instruction, lena.clone());
        assert_eq!(turn.reduce(Some(&plan)).unwrap_err(), reason);
    }
    // Only a build makes an artifact, and only its own expert changes it.
    assert_eq!(
        guided(told, vec![]).reduce(None).unwrap_err(),
        "There is no artifact yet for an instruction to change"
    );
    let other = ArtifactEvent::Guided {
        expert: "process-designer".into(),
        method: 1,
        instruction: told.into(),
        ops: vec![],
        note: String::new(),
    };
    assert_eq!(
        other.reduce(Some(&plan)).unwrap_err(),
        "This artifact is kept by planner"
    );
    // An edit that does not fit refuses the whole turn, the instruction with it.
    let misfit = guided(told, vec![set("paperwork", &[("owner", "Lena")])]);
    assert_eq!(
        misfit.reduce(Some(&plan)).unwrap_err(),
        "There is no node paperwork"
    );

    let crowded = "An artifact keeps at most 20 instructions, each as it was given";
    let mut one_more = long.clone();
    one_more.directions.push("Rule 20".into());
    assert_eq!(one_more.validate().unwrap_err(), crowded);
    let mut loose = plan.clone();
    loose.directions.push(" Lena signs. ".into());
    assert_eq!(loose.validate().unwrap_err(), crowded);
}

/// A node that now follows these notes and is otherwise as it was.
fn follows(id: &str, notes: &[&str]) -> Op {
    Op::Edit {
        id: id.into(),
        kind: None,
        label: None,
        body: None,
        attrs: BTreeMap::new(),
        cites: None,
        follows: Some(notes.iter().map(|note| note.to_string()).collect()),
    }
}

#[test]
fn a_node_and_a_question_say_which_notes_they_follow() {
    let mut plan = plan();
    // Nobody said it: a note the user keeps calls for it, named by the id it is filed under.
    let insure = Node {
        follows: vec!["k4d1aa".into()],
        ..node("insure", "task", "Take out insurance", Some("launch"), &[])
    };
    step(&mut plan, &Op::Add(insure.clone())).unwrap();
    assert_eq!(plan.node("insure").unwrap().follows, ["k4d1aa"]);
    // The same node again changes nothing; the same id following another note is another node.
    let before = plan.clone();
    step(&mut plan, &Op::Add(insure.clone())).unwrap();
    assert_eq!(plan, before);
    let other = Node {
        follows: vec!["k9e0b2".into()],
        ..insure.clone()
    };
    assert!(refusal(&plan, &Op::Add(other)).contains("already exists"));

    // An edit names every note the node now follows; one that names none leaves them be.
    step(&mut plan, &follows("insure", &["k9e0b2", "k4d1aa"])).unwrap();
    assert_eq!(plan.node("insure").unwrap().follows, ["k9e0b2", "k4d1aa"]);
    step(&mut plan, &relabel("insure", "Insure the shop")).unwrap();
    assert_eq!(plan.node("insure").unwrap().follows, ["k9e0b2", "k4d1aa"]);
    step(&mut plan, &follows("insure", &[])).unwrap();
    assert!(plan.node("insure").unwrap().follows.is_empty());

    // A note is named once, by an id that is one word, and a node follows only so many.
    let bad = "Node insure follows each note once, named by its id, and at most 20 of them";
    let many: Vec<String> = (0..21).map(|note| format!("k{note}")).collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    let long = "k".repeat(201);
    for notes in [
        &["k4d1aa", "k4d1aa"][..],
        &[""],
        &["Shop opening checklist"],
        &["k4d1aa\n"],
        &["k4d1\u{7}aa"],
        &[long.as_str()],
        &many,
    ] {
        assert_eq!(refusal(&plan, &follows("insure", notes)), bad, "{notes:?}");
        let added = Node {
            id: "till".into(),
            follows: notes.iter().map(|note| note.to_string()).collect(),
            ..insure.clone()
        };
        let bad = bad.replace("insure", "till");
        assert_eq!(refusal(&plan, &Op::Add(added)), bad, "{notes:?}");
    }
    step(&mut plan, &follows("insure", &many[..20])).unwrap();
    step(&mut plan, &follows("insure", &["k".repeat(200).as_str()])).unwrap();

    // A question follows a note on the same terms, and asking again says anew what it follows.
    let who = |notes: &[&str]| {
        Op::Ask(Question {
            id: "who-insures".into(),
            about: vec!["insure".into()],
            text: "Who takes out the insurance?".into(),
            cites: vec![],
            follows: notes.iter().map(|note| note.to_string()).collect(),
        })
    };
    step(&mut plan, &who(&["k4d1aa"])).unwrap();
    assert_eq!(plan.questions[1].follows, ["k4d1aa"]);
    step(&mut plan, &who(&["k9e0b2"])).unwrap();
    assert_eq!(plan.questions[1].follows, ["k9e0b2"]);
    assert_eq!(
        refusal(&plan, &who(&["k4d1aa", "k4d1aa"])),
        "Question who-insures follows each note once, named by its id, and at most 20 of them"
    );
    // A snapshot is held to the same.
    plan.validate().unwrap();
    let mut twice = plan.clone();
    twice.nodes[0].follows = vec!["k4d1aa".into(), "k4d1aa".into()];
    assert!(
        twice
            .validate()
            .unwrap_err()
            .contains("follows each note once")
    );
}

fn remark(strain: &str, about: &[&str], text: &str, cites: &[u64]) -> Remark {
    Remark {
        strain: strain.into(),
        about: about.iter().map(|id| id.to_string()).collect(),
        text: text.into(),
        cites: cites.to_vec(),
    }
}
fn reviewed(remarks: Vec<Remark>) -> ArtifactEvent {
    ArtifactEvent::Reviewed {
        expert: "planner".into(),
        remarks,
    }
}
/// What a second reader might find in the small plan: a job that changed hands, and a thing
/// said that nothing holds.
fn review() -> Vec<Remark> {
    vec![
        remark("stale", &["fit-out"], "Lena took this over from Sam.", &[4]),
        remark(
            "missed",
            &[],
            "Nothing holds the till that was asked for.",
            &[5],
        ),
    ]
}

#[test]
fn a_review_stands_in_place_of_the_last_and_changes_nothing_else() {
    let plan = plan();
    let found = reviewed(review()).reduce(Some(&plan)).unwrap().unwrap();
    assert_eq!(found.remarks, review());
    let untouched = Artifact {
        remarks: vec![],
        ..found.clone()
    };
    assert_eq!(untouched, plan);
    // The next review is of the artifact as it stands: what the last one found is gone.
    let again = vec![remark("doubled", &["premises", "stock"], "One thing.", &[])];
    let next = reviewed(again.clone()).reduce(Some(&found)).unwrap();
    assert_eq!(next.unwrap().remarks, again);
    // Putting a review away is a review that finds nothing.
    let away = reviewed(vec![]).reduce(Some(&found)).unwrap();
    assert_eq!(away, Some(plan.clone()));
    // An artifact nobody reviewed is journaled as it always was.
    let bytes = serde_json::to_string(&plan).unwrap();
    assert!(!bytes.contains("remarks"), "{bytes}");
}

#[test]
fn the_expert_s_next_turn_answers_for_the_review_and_clears_it() {
    let found = reviewed(review()).reduce(Some(&plan())).unwrap().unwrap();
    // A turn that changes nothing was still shown the review.
    let checked = built(vec![], found.seen).reduce(Some(&found)).unwrap();
    assert_eq!(checked, Some(plan()));
    // A turn may remove the node a remark is about: the remark goes first.
    let cut = built(vec![remove("fit-out")], found.seen);
    let cut = cut.reduce(Some(&found)).unwrap().unwrap();
    assert!(cut.remarks.is_empty() && cut.node("fit-out").is_none());
    let told = guided("Lena fits out the shop.", vec![]);
    let told = told.reduce(Some(&found)).unwrap().unwrap();
    assert!(told.remarks.is_empty());
    assert_eq!(told.directions, ["Lena fits out the shop."]);
    // Undoing that turn puts the review back with the rest.
    let undone = restored(Some(&found)).reduce(Some(&told)).unwrap();
    assert_eq!(undone, Some(found));
}

#[test]
fn a_review_is_of_an_artifact_its_expert_keeps() {
    let nothing = reviewed(review()).reduce(None).unwrap_err();
    assert!(nothing.contains("no artifact yet"), "{nothing}");
    let other = ArtifactEvent::Reviewed {
        expert: "minute-taker".into(),
        remarks: review(),
    };
    let error = other.reduce(Some(&plan())).unwrap_err();
    assert!(error.contains("kept by planner"), "{error}");
}

#[test]
fn a_remark_that_breaks_the_review_is_refused_with_a_reason() {
    let plan = plan();
    let fine = remark("stale", &["fit-out"], "Lena took this over.", &[4]);
    let long = "x".repeat(MAX_REMARK + 1);
    let many: Vec<String> = (0..=MAX_ABOUT).map(|n| format!("n{n}")).collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    let broken = [
        (
            "which is not a node",
            remark("stale", &["gone"], "Gone.", &[]),
        ),
        (
            "names its strain",
            remark("", &["fit-out"], "No strain.", &[]),
        ),
        ("names its strain", remark("stale", &["fit-out"], "", &[])),
        ("one line", remark("stale", &["fit-out"], "Two\nlines", &[])),
        ("one line", remark("stale", &["fit-out"], &long, &[])),
        ("one line", remark("stale", &["fit-out"], " padded ", &[])),
        (
            "one line",
            remark(&"s".repeat(25), &["fit-out"], "Long strain.", &[]),
        ),
        (
            "each node it is about once",
            remark("doubled", &["fit-out", "fit-out"], "Twice.", &[]),
        ),
        (
            "each node it is about once",
            remark("doubled", &many, "Many.", &[]),
        ),
        (
            "cites each thought once",
            remark("stale", &["fit-out"], "Twice.", &[4, 4]),
        ),
    ];
    for (reason, bad) in broken {
        let error = reviewed(vec![fine.clone(), bad])
            .reduce(Some(&plan))
            .unwrap_err();
        assert!(error.contains(reason), "{reason}: {error}");
    }
    let full = vec![fine.clone(); MAX_REMARKS];
    assert!(reviewed(full.clone()).reduce(Some(&plan)).is_ok());
    let over = [full, vec![fine]].concat();
    let error = reviewed(over).reduce(Some(&plan)).unwrap_err();
    assert!(error.contains("at most 8 things"), "{error}");
    // A snapshot is held to the same.
    let mut damaged = plan.clone();
    damaged.remarks = vec![remark("stale", &["gone"], "Gone.", &[])];
    assert!(restored(Some(&damaged)).reduce(Some(&plan)).is_err());
}

fn agreed(agreed: bool, note: &str) -> ArtifactEvent {
    ArtifactEvent::Agreed {
        expert: "planner".into(),
        agreed,
        note: note.into(),
    }
}
/// The ids an agreement marks as changed since.
fn changed(artifact: &Artifact) -> Vec<&str> {
    let agreed = artifact.agreed.as_ref().unwrap();
    agreed.changed.iter().map(String::as_str).collect()
}

#[test]
fn an_agreement_is_the_user_s_word_and_changes_nothing_else() {
    let plan = plan();
    let note = "Agreed with 1 open question.";
    let stands = agreed(true, note).reduce(Some(&plan)).unwrap().unwrap();
    let kept = stands.agreed.clone().unwrap();
    assert!(kept.note == note && kept.stands());
    let untouched = Artifact {
        agreed: None,
        ..stands.clone()
    };
    assert_eq!(untouched, plan);
    // With nothing open there is nothing to say of it, and it is agreed all the same.
    let bare = agreed(true, "").reduce(Some(&plan)).unwrap().unwrap();
    assert_eq!(bare.agreed, Some(Agreement::default()));
    // A review is no change to what was agreed.
    let found = reviewed(review()).reduce(Some(&stands)).unwrap().unwrap();
    assert_eq!(found.agreed, stands.agreed);
    // Opened again, it is as it was before anyone agreed.
    let open = agreed(false, "").reduce(Some(&stands)).unwrap();
    assert_eq!(open, Some(plan.clone()));
    // An artifact nobody agreed is journaled as it always was.
    let bytes = serde_json::to_string(&plan).unwrap();
    assert!(!bytes.contains("agreed"), "{bytes}");
}

#[test]
fn what_a_turn_changes_after_an_agreement_is_marked_until_it_is_agreed_again() {
    let stands = agreed(true, "").reduce(Some(&plan())).unwrap().unwrap();
    // A turn that changes nothing leaves the agreement standing.
    let same = built(vec![], stands.seen).reduce(Some(&stands)).unwrap();
    assert_eq!(same.as_ref(), Some(&stands));
    // What a turn rewords, adds or links is changed. A link is its first end's.
    let turn = vec![
        relabel("sign-lease", "Sign a two-year lease"),
        add("till", "task", "Set up a till", Some("stock"), &[5]),
        depends("order-stock", "sign-lease"),
    ];
    let next = built(turn, stands.seen).reduce(Some(&stands)).unwrap();
    let next = next.unwrap();
    assert_eq!(changed(&next), ["order-stock", "sign-lease", "till"]);
    assert!(!next.agreed.as_ref().unwrap().stands());
    // So is what the user has moved, or given another value.
    let told = vec![
        moved("till", Some("premises")),
        set("launch", &[("due", "2026-12-01")]),
    ];
    let next = guided("The till is part of the premises.", told)
        .reduce(Some(&next))
        .unwrap()
        .unwrap();
    assert_eq!(
        changed(&next),
        ["launch", "order-stock", "sign-lease", "till"]
    );
    // What is taken out is named, and is no longer counted as changed.
    let cut = built(vec![remove("till"), remove("fit-out")], next.seen);
    let cut = cut.reduce(Some(&next)).unwrap().unwrap();
    assert_eq!(changed(&cut), ["launch", "order-stock", "sign-lease"]);
    let gone = &cut.agreed.as_ref().unwrap().removed;
    assert_eq!(gone, &["Fit out the shop", "Set up a till"]);
    // No copy of what was agreed is kept: a change put back is still a change.
    let back = built(vec![relabel("sign-lease", "Sign the lease")], cut.seen);
    let back = back.reduce(Some(&cut)).unwrap().unwrap();
    assert_eq!(changed(&back), ["launch", "order-stock", "sign-lease"]);
    // Undoing a turn puts back what was marked before it.
    let undone = restored(Some(&next)).reduce(Some(&cut)).unwrap();
    assert_eq!(undone, Some(next));
    // Agreed again, it stands as it now is.
    let again = agreed(true, "Agreed with nothing open.");
    let again = again.reduce(Some(&back)).unwrap().unwrap();
    let kept = again.agreed.clone().unwrap();
    assert!(kept.stands() && kept.note == "Agreed with nothing open.");
    // An artifact nobody agreed marks nothing.
    let open = built(vec![remove("fit-out")], 9).reduce(Some(&plan()));
    assert_eq!(open.unwrap().unwrap().agreed, None);
}

#[test]
fn an_agreement_is_refused_where_there_is_nothing_to_agree_or_to_open() {
    let plan = plan();
    let nothing = agreed(true, "").reduce(None).unwrap_err();
    assert!(nothing.contains("no artifact yet"), "{nothing}");
    let other = ArtifactEvent::Agreed {
        expert: "minute-taker".into(),
        agreed: true,
        note: String::new(),
    };
    let error = other.reduce(Some(&plan)).unwrap_err();
    assert!(error.contains("kept by planner"), "{error}");
    let empty = agreed(true, "").reduce(Some(&fresh())).unwrap_err();
    assert!(empty.contains("nothing in it yet to agree"), "{empty}");
    // Only what is agreed is opened again, and nothing is said in opening it.
    let stands = agreed(true, "").reduce(Some(&plan)).unwrap().unwrap();
    let opened = "Only what is agreed is opened again";
    let error = agreed(false, "").reduce(Some(&plan)).unwrap_err();
    assert!(error.contains(opened), "{error}");
    let error = agreed(false, "Why").reduce(Some(&stands)).unwrap_err();
    assert!(error.contains(opened), "{error}");
    // What it is kept with is one line of no great length.
    let long = "n".repeat(MAX_SIGNED + 1);
    for note in ["Two\nlines", " padded ", long.as_str()] {
        let error = agreed(true, note).reduce(Some(&plan)).unwrap_err();
        assert!(error.contains("one line"), "{note}: {error}");
    }
    assert!(agreed(true, &long[1..]).reduce(Some(&plan)).is_ok());
    // A snapshot is held to the same.
    let broken = [
        Agreement {
            changed: ["gone".to_owned()].into(),
            ..Default::default()
        },
        Agreement {
            removed: vec!["Gone".to_owned(); MAX_REMOVED + 1],
            ..Default::default()
        },
        Agreement {
            removed: vec!["Two\nlines".to_owned()],
            ..Default::default()
        },
    ];
    for agreement in broken {
        let mut damaged = stands.clone();
        damaged.agreed = Some(agreement);
        assert!(restored(Some(&damaged)).reduce(Some(&plan)).is_err());
    }
}
