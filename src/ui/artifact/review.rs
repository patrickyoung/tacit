//! What an expert makes of its own work, said where the work is read: what nobody said, as
//! questions the user can answer; what its method finds wanting, which it can be asked to
//! mend; and what the user told it to keep to. It is also where the user agrees the artifact,
//! and reads what has changed since. It stands over every view of the artifact.
use super::*;
use tacit::expert::{Finding, critic};

impl State {
    /// Whether what is told to the composer can be turned to the artifact being read.
    fn can_answer(&self) -> bool {
        !self.read_only && self.replay.is_none() && !self.desk.directed()
    }
    /// Opens the composer on an answer to an open question. What is typed or said there goes
    /// to the artifact's expert, who settles the question with it.
    pub(super) fn answer(&mut self, id: &str) {
        let Some(expert) = self.reading_artifact() else {
            return;
        };
        let asked = |artifact: &Arc<Artifact>| {
            let asked = artifact.questions.iter().find(|asked| asked.id == id);
            asked.map(|asked| asked.text.clone())
        };
        let Some(asked) = self.artifact(expert).and_then(asked) else {
            return;
        };
        if !self.direction_mode {
            self.toggle_direction();
        }
        if !self.can_answer() || !self.direction_mode {
            return;
        }
        self.direction_draft
            .replace_text(format!("Answer to “{asked}”: "));
        self.direction_draft.focused = true;
        self.draft.focused = false;
        self.desk.told.clear();
    }
    /// Puts the review away, or brings it back: `open` is how it is to stand. This is the
    /// app's to remember and no part of the artifact.
    pub(in crate::ui) fn fold_review(&mut self, open: bool) {
        if let Some(expert) = self.reading_artifact() {
            self.desk.reviews.insert(expert.artifact, open);
        }
    }
    /// Whether this expert's review is open: as the user last chose. Where they did not, it
    /// is open when it has a column of its own, or when there is nothing else yet to read.
    fn reviewing(&self, expert: &'static Expert) -> bool {
        let bare = || {
            self.artifact(expert)
                .is_none_or(|made| made.nodes.is_empty())
        };
        let chosen = self.desk.reviews.get(expert.artifact).copied();
        chosen.unwrap_or_else(|| roomy() || bare())
    }
}

/// A finding as a reader meets it: what is wanting, and the names of what it is about. The
/// expert is told the same with the nodes' ids, which mean nothing on a page.
fn wanting(artifact: &Artifact, finding: &Finding) -> (String, String) {
    let says = match finding.nodes.is_empty() {
        true => finding.fact.trim_end_matches('.'),
        false => finding.fact.rsplit_once(": ").map_or("", |(says, _)| says),
    };
    (says.to_owned(), names(artifact, &finding.nodes))
}

/// The names of the nodes a line of the review is about: the first few, and how many more.
fn names(artifact: &Artifact, ids: &[String]) -> String {
    let named = ids.iter().filter_map(|id| artifact.node(id));
    let mut names: Vec<&str> = named.map(|node| node.label.as_str()).collect();
    let more = names.len().saturating_sub(4);
    names.truncate(4);
    match more {
        0 => names.join(" · "),
        more => format!("{} and {more} more", names.join(" · ")),
    }
}

/// One line of the review: a mark, what it says, and under that what it is about.
fn line(key: String, mark: &str, ink: Color, says: &str, about: &str) -> El {
    let mut words = col().gap(2.0).grow(1.0).min_w(0.0).child(
        text(says)
            .font(TextStyle::new(13.0, 400.0))
            .color(INK)
            .wrap_anywhere(),
    );
    if !about.is_empty() {
        words = words.child(label(about, 12.0, MUTED).wrap_anywhere());
    }
    row()
        .key(key)
        .gap(8.0)
        .px(12.0)
        .py(5.0)
        .child(kit::caption(mark, 12.0, 700.0, ink))
        .child(words)
}

/// The expert's review of what it built: its open questions, each with the way to answer it,
/// what its method and a second reader find wanting with the way to have that mended, and the
/// user's standing guidance. With it, whether it lists anything: put away or with nothing to
/// say, it is one line.
pub(super) fn review(s: &State, expert: &'static Expert, artifact: &Artifact) -> (El, bool) {
    let findings = expert::findings(expert, artifact, &s.projection.session);
    let remarks = &artifact.remarks;
    let (asked, wants) = (artifact.questions.len(), findings.len() + remarks.len());
    let who = expert.who();
    let mut counts = vec![];
    if asked > 0 {
        counts.push(count(asked, "open question"));
    }
    if wants > 0 {
        counts.push(format!("{} to mend", count(wants, "thing")));
    }
    let clear = counts.is_empty();
    let mut summary = match (clear, s.desk.checked(expert, artifact)) {
        (true, true) => "nothing open, its checks pass and a second reader found no fault".into(),
        (true, false) => "nothing open, and its checks pass".to_owned(),
        (false, _) => counts.join(" · "),
    };
    let agreed = artifact.agreed.as_ref();
    // Agreed, it says so first, and how much has changed since.
    let since = agreed.map(|agreed| agreed.changed.len() + agreed.removed.len());
    match since {
        Some(0) => summary = format!("agreed · {summary}"),
        Some(since) => summary = format!("agreed · {} since · {summary}", count(since, "change")),
        None => {}
    }
    let settled = clear && since.is_none_or(|since| since == 0);
    let folded = !s.reviewing(expert);
    let listed = !clear || !artifact.directions.is_empty() || agreed.is_some();
    let open = listed && !folded;
    let summary = kit::caption(summary, 12.0, 500.0, MUTED).key("review-summary");
    let who_says = kit::eyebrow(format!("{}’S REVIEW", who.to_uppercase()), INK);
    let mut head = row()
        .center_y()
        .gap(8.0)
        .pl(12.0)
        .pr(4.0)
        .min_h(32.0)
        .child(kit::dot(if settled { GREEN } else { GOLD }));
    // Put away, the review is one line: who, and how much there is. Open, the count has a
    // line of its own, so a narrow card never cuts it short.
    head = match open {
        true => head.child(who_says.grow(1.0).min_w(0.0).truncate()),
        false => head
            .child(who_says)
            .child(summary.clone().grow(1.0).min_w(0.0).truncate()),
    };
    let free = s.can_build() && s.desk.busy().is_none();
    // A second reader can be asked for whenever there is something to read and no review of
    // it stands. With nothing listed, the one line is where it is asked.
    let check = (free && remarks.is_empty() && !artifact.nodes.is_empty()).then(|| {
        let help = format!(
            "A second reader checks the {} against what was said. Nothing is changed; the conversation goes to the model.",
            expert.noun()
        );
        kit::tool(None, "Check it", "check", move |s| s.check(expert)).help(help)
    });
    // The user's word that it stands needs no model: it is theirs to give whenever there is
    // something to agree, and to give again once that has changed.
    let writable = !s.read_only && s.replay.is_none() && s.desk.busy().is_none();
    let wanted = !artifact.nodes.is_empty() && since.is_none_or(|since| since > 0);
    let agree = (writable && wanted).then(|| {
        let title = match (agreed.is_some(), clear) {
            (true, _) => "Agree again",
            (false, true) => "Agree",
            (false, false) => "Agree as it stands",
        };
        let help = format!(
            "Records that the {} is agreed as it stands. What changes later is marked as changed since. No model is asked.",
            expert.noun()
        );
        kit::tool(None, title, "agree", move |s| s.agree(expert, true))
            .fill(kit::tint(GREEN, 0.14))
            .help(help)
    });
    let reopen = (writable && agreed.is_some()).then(|| {
        let help = format!(
            "Records that the {} is open again. Nothing in it changes.",
            expert.noun()
        );
        kit::tool(None, "Reopen", "reopen", move |s| s.agree(expert, false)).help(help)
    });
    if listed {
        let title = if folded { "Show" } else { "Hide" };
        head = head.child(kit::tool(None, title, "review-fold", move |s| {
            s.fold_review(folded)
        }));
    } else {
        head = head.children(check.clone()).children(agree.clone());
    }
    let mut panel = kit::card(col().key("review"))
        .max_w(MEASURE)
        .ml(8.0)
        .mt(10.0)
        .py(4.0)
        .child(head);
    if !open {
        return (panel, false);
    }
    panel = panel.child(summary.pl(28.0).pr(12.0).pb(4.0));
    // What can be done about it stands under the count, where a long review never hides it.
    let mut tools = row().px(6.0).pb(2.0).gap(4.0);
    if wants > 0 && free {
        let help = format!(
            "{who} looks again at what was found. Nothing new is read; the {} goes to the model.",
            expert.noun()
        );
        let mend = kit::tool(Some(Icon::Retry), "Mend these", "mend", move |s| {
            s.build(expert)
        });
        tools = tools.child(mend.help(help));
    }
    if !remarks.is_empty() && free {
        let help = "Puts away what the second reader found. Nothing is changed.";
        let dismiss = kit::tool(None, "Dismiss", "dismiss", move |s| {
            s.dismiss_review(expert)
        });
        tools = tools.child(dismiss.help(help));
    }
    if let Some(check) = check {
        tools = tools.child(check);
    }
    if free && (wants > 0 || !artifact.nodes.is_empty()) {
        panel = panel.child(tools);
    }
    if agree.is_some() || reopen.is_some() {
        let signing = row().px(6.0).pb(2.0).gap(4.0);
        panel = panel.child(signing.children(agree).children(reopen));
    }
    if let Some(agreed) = agreed {
        panel = panel.child(heading("AGREED"));
        let says = match agreed.note.is_empty() {
            true => "Agreed with nothing open.",
            false => agreed.note.as_str(),
        };
        panel = panel.child(line("agreed".into(), "✓", GREEN, says, ""));
        if !agreed.changed.is_empty() {
            let changed: Vec<String> = agreed.changed.iter().cloned().collect();
            let about = names(artifact, &changed);
            let says = "Changed since it was agreed";
            panel = panel.child(line("changed-since".into(), "±", GOLD, says, &about));
        }
        if !agreed.removed.is_empty() {
            let about = agreed.removed.join(" · ");
            let says = "Taken out since it was agreed";
            panel = panel.child(line("removed-since".into(), "−", GOLD, says, &about));
        }
    }
    for asked in &artifact.questions {
        let answer = (s.can_answer() && free).then(|| {
            let id = asked.id.clone();
            let key = format!("answer-{}", asked.id);
            kit::tool(None, "Answer", &key, move |s| s.answer(&id))
                .fill(kit::tint(GOLD, 0.16))
                .help(format!(
                    "Type or say the answer below. {who} settles the question with it."
                ))
        });
        panel = panel.child(question(s.library.as_deref(), artifact, asked, answer));
    }
    if !findings.is_empty() {
        panel = panel.child(heading("WHAT THE METHOD FINDS WANTING"));
        for finding in &findings {
            let (says, about) = wanting(artifact, finding);
            let key = format!("finding-{}", finding.strain);
            panel = panel.child(line(key, "!", RED, &says, &about));
        }
    }
    if !remarks.is_empty() {
        panel = panel.child(heading("WHAT A SECOND READER FOUND"));
        for (index, remark) in remarks.iter().enumerate() {
            // What kind of fault it is, and what it is in, stand under what the reader says.
            let mut about = critic::label(&remark.strain).to_owned();
            let named = names(artifact, &remark.about);
            if !named.is_empty() {
                about = format!("{about} · {named}");
            }
            let key = format!("remark-{index}");
            panel = panel.child(line(key, "≠", GOLD, &remark.text, &about));
        }
    }
    if !artifact.directions.is_empty() {
        panel = panel.child(heading("KEPT AS YOU ASKED"));
        for (index, direction) in artifact.directions.iter().enumerate() {
            panel = panel.child(line(format!("kept-{index}"), "›", GREEN, direction, ""));
        }
    }
    (panel.pb(8.0), true)
}
