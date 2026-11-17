# Artifacts: one conversation, many outputs

Status: design settled 2026-11-13. All eighteen steps of the build order are built: twelve
experts, nine layout families, the page of what could be made, the expert's review, a
second reader of what an expert builds, experts that read each other's work, and the
user's agreement of an artifact, kept in the journal. Where the build chose differently
from the first design, this text says what was built. No step changes the mind map, its
agent, or an existing journal.

## The idea

Tacit records a conversation as thoughts. An **expert** turns those thoughts into an
**artifact**: a plan, a process, a document, an architecture. The mind map is the first
artifact, not the product.

    speech, text, files → thoughts → expert → edits → journal → structure → views, exports

Three rules carry over from the map unchanged:

- The journal is the record. An artifact changes only by journaled edits, and replay never
  calls a model.
- Models propose, code decides. Every edit is checked before it lands.
- Model work runs off the UI thread. The UI persists first, then shows.

## What stays as it is

| Part | Why it is left alone |
|---|---|
| `Session`, `SessionEvent`, the map agent (`src/agent/`) | Tuned and measured. Its structure is the map and its journal format is fixed. |
| Thoughts | Already a ledger others can cite: ids are never reused (`Restored` keeps `next_id`), and a merged thought keeps its id in `retired` with `replaced_by`. |
| Listener, file reading, knowledge base, artwork, video | Artifacts read what these already produce. |

Artifacts sit beside the session, the way artwork does (`SessionArtwork` is in the
`Projection`, not in `Session`).

## The structure

One structure holds every artifact except the mural. An outline, a table, a document, a flow
chart and a timeline are all drawings of it: a tree, links across it, attributes, and text.

```rust
// src/artifact.rs. Pure: no clocks, models or UI.
pub struct Artifact {
    pub expert: String,            // who keeps it: "planner"
    pub title: String,
    pub nodes: Vec<Node>,          // siblings in display order
    pub links: Vec<Link>,
    pub questions: Vec<Question>,  // what the method needs and nobody said
    pub seen: u64,                 // thoughts with a lower id are already folded in
    pub directions: Vec<String>,   // standing guidance: what the user asked for, oldest first
}
pub struct Node {
    pub id: String,                // short slug, unique, never changes (as branches are named)
    pub kind: String,              // from the expert's vocabulary: "task"
    pub label: String,
    pub body: String,              // longer text: a paragraph, a description
    pub attrs: BTreeMap<String, String>, // "owner" → "Sam"
    pub parent: Option<String>,
    pub cites: Vec<u64>,           // the thoughts it rests on
    pub follows: Vec<String>,      // the notes of the user's it follows, by id (see Grounding)
    pub kept: BTreeSet<String>,    // the parts the user decided: "label", "owner"
}
pub struct Link { pub from: String, pub to: String, pub kind: String, pub label: String }
pub struct Question {
    pub id: String,
    pub about: Vec<String>,        // the nodes it concerns
    pub text: String,
    pub cites: Vec<u64>,
    pub follows: Vec<String>,      // the notes that call for what it asks
}
```

### Edits

```rust
pub enum Op {                      // serde tag = "op", as the map's
    Add(Node),
    Edit   { id, kind, label, body, attrs, cites, follows }, // each optional; an empty value clears an attribute
    Move   { id, parent },
    Order  { ids },                // siblings, in the order wanted
    Remove { id },                 // with everything under it
    Link(Link),
    Unlink { from, to, kind },
    Ask(Question),
    Settle { id },                 // answered or withdrawn
    Title  { title },
    Keep   { id, parts },          // the user decided these parts; with none named, all it holds
    Release { id },                // the user hands the node back to its expert
}
```

### Events

```rust
pub enum ArtifactEvent {           // serde tag = "kind", as SessionEvent
    /// One turn of an expert: edits that all applied. The first one creates the artifact.
    Built    { expert: String, method: u32, ops: Vec<Op>, seen: u64, note: String },
    /// Undo, and discard (`None`).
    Restored { artifact: Option<Box<Artifact>>, reason: String },
    /// One turn made on the user's instruction, which then joins the standing guidance.
    Guided   { expert: String, method: u32, instruction: String, ops: Vec<Op>, note: String },
    /// What a second reader found, in place of what one found before. Empty: put away.
    Reviewed { expert: String, remarks: Vec<Remark> },
    /// The user's word that the artifact stands as it is, or (`agreed` false) is open again.
    Agreed   { expert: String, agreed: bool, note: String },
}

pub struct Remark { strain: String, about: Vec<String>, text: String, cites: Vec<u64> }

// Artifact.agreed: what was agreed, and what `Built` and `Guided` turns touched since.
pub struct Agreement { note: String, changed: BTreeSet<String>, removed: Vec<String> }

// src/timeline.rs
Event::ArtifactChanged { artifact: String, change: ArtifactEvent } // artifact: its id, "plan"
Projection.artifacts: BTreeMap<String, Arc<Artifact>>              // Arc: the projection is cloned on every append
SessionView.artifacts                                              // skipped when empty, as attachments are
```

One artifact per expert to start (`"plan"`, `"process"`). The format allows several.

### Format rules

- The journal stays version 2. The new event kind is added the way the attachment events
  were (319526c added three without a version change). An older build cannot open a session
  that holds an artifact; sessions without one stay readable by it.
- The journal's hash check re-serialises each parsed event, so journaled types must
  serialise to the same bytes for good: never rename or reorder a field, and add a field
  only as optional and skipped when empty. Direction arrived that way (the `Guided` event,
  `Artifact.directions`, `Node.kept`), and so did grounding (`follows`, on a node and on a
  question).
- Attribute values are strings. No floats in the journal.

### Three layers of rules

| Layer | Checked | What |
|---|---|---|
| Structure | Always, in the reducer, so also at replay | Ids unique, parents exist, no loop in the tree, links and questions point at nodes that exist, generous size limits. |
| Method | In a live turn only, never at replay | Which kinds exist, what may sit under what, which attributes a kind has and how they parse, whether a kind of link may loop, and that a content node cites a thought the expert was shown or follows a note it opened. |
| Authority | In a live turn only, never at replay | An expert's own turn leaves what the user decided as it is. Only a turn the user directs keeps or releases. |

A vocabulary can then change without breaking an old session. `method` (the definition's
version) is journaled for the record only. The map is different: it replays through its
method rules (`step::wide`, label lengths), so those can no longer be tightened.

## Experts

An expert is a definition, not an agent. One loop does the work for all of them:

    brief → model → edits → checks → corrections

New knowledge over the same loop is a new expert. A different loop or different tools is a
new agent: the researcher, the artist and the librarian stay agents.

A definition has six parts, and names the outputs its structure can be drawn as. These are
the first two of the twelve built:

| Part | Planner | Process designer |
|---|---|---|
| Listens for | Outcomes, deliverables, tasks, who, by when, how long, order ("before", "once", "blocked by"), risks, constraints. | What sets it going, the work in order, who does it, with what and how long, forks ("if", "unless", "otherwise"), going back ("again", "until", "send it back"), where it ends, rules. |
| Method | The goal first. Break work down until one person can finish each task. Order by what depends on what. Dates and owners only as said. | The trigger first. One step is one piece of work, done by one role at one point. A fork is a decision, with a way on for each answer that names the answer. Going back is a link like any other, and a loop needs a way out. Roles, tools and times only as said. |
| Vocabulary | Kinds: goal, phase, task, milestone, risk. Attributes: owner, start, due, effort, likelihood, impact. Links: depends_on. | Kinds: trigger, stage, step, decision, outcome. Attributes: role, tool, takes. Links: then, which may lead back. |
| Checks | Task without an owner; task without a date where others have one; a loop in dependencies; a phase holding fewer than two things; the same task twice; something left at the top beside the goal. | A step, decision or outcome nothing leads to; a decision with fewer than two ways on; a way on that names no answer; a loop with no way out; a step without a role; a stage holding fewer than two things. |
| Questions | Who owns it, by when, how long, what done means, which comes first. | Who does each step, and what happens at each fork. |
| Eval | A made-up planning talk with a correction, a hedge, a dependency said in passing, a tangent, a repeat, and a task nobody owns. | A made-up talk about how a refund goes, with a fork, a way back, a correction, a repeat, a tangent, a step that was only floated, and a step nobody was given. |
| Outputs | Work breakdown (outline), task table, timeline, risk list. Markdown and CSV. | Procedure (outline), flow (graph), step table. Markdown and CSV. |

The other eight are definitions of the same shape, each in a file of its own under
`src/expert/`:

| Expert | Artifact | Kinds | Would not hand over | Outputs |
|---|---|---|---|---|
| Minute taker | minutes | topic, point, decision, action | An action nobody owns; a topic holding fewer than two things. | Minutes (outline), actions and decisions (tables). |
| Decision analyst | decision | decision, criterion, option, pro, con | One option only; an option nothing speaks for or against; several decisions at once. | Options (lanes), outline. |
| Strategist | swot | strength, weakness, opportunity, threat, response | A square nothing was said for. | SWOT (board), list. |
| Venture analyst | canvas | problem, segment, proposition, solution, channel, revenue, cost, metric, advantage | No customer, no problem, or no offer. | Canvas (board), list. |
| Facilitator | retro | win, pain, idea, action; an idea or action addresses a pain | A pain nothing addresses; an action nobody owns. | Board, actions (table), list. |
| Investigator | causes | problem, category, cause, fix | No problem or several; a family with no cause; no fix. | Fishbone, whys (outline), fixes (table). |
| Architect | architecture | system, component, store, external, constraint; one uses another | A part nothing talks to; a system grouping fewer than two parts. | Diagram (graph), parts (table), outline. |
| Writer | brief | summary, section | No summary; a section with no prose. | Document, outline. |

None of them needed a change to the loop, the journal or the answer shape. Four needed a
layout no expert had asked for yet, and each of those is a family written once (see
Families). One eval serves these ten: `examples/expert_eval.rs` builds any expert named from
one made-up meeting that wanders across every expert's subject, and scores it by what its
items cite.

The eleventh is the increment planner (`src/expert/increment.rs`), for a PI planning event.
Its artifact, `increment`, holds teams (capacity, confidence), iterations (start, end),
objectives (value, commitment), features (size), milestones and risks (ROAM, owner); a
feature `lands_in` an iteration and `depends_on` another. It is read as a program board
(matrix), objectives, risks and teams (tables) and a breakdown (outline). It would not hand
over a team loaded past its capacity in an iteration, a feature that lands before what it
waits for, something another team waits for that lands in no iteration, a feature with no
iteration or no size, a risk nobody dealt with or owned by nobody named, an objective no
feature serves, a team without a vote once another has voted, or a vote under three. It
needed the Matrix family, two more readings of an attribute, and nothing of the loop. The
shared meetings are no planning event, so it has an eval of its own
(`examples/increment_eval.rs`).

A check keeps quiet about a node once a question asks about it: the question is then what
the room settles. A low vote is held to more, because a team is asked about for many
reasons: it stands until a question is about the doubting teams and nothing else. The
eval showed why. A question about every team's capacity had hidden one team's vote of two.

Its review is the event's agenda: open questions and findings are what the room still has
to settle, and with both empty and nothing from the second reader the plan is ready to
agree. The agreement's line carries each team's vote (`Expert.signs` names the kind that
votes and the attribute it votes with), so the agreed plan is a fixed point in the journal
and later changes show as changed since.

The twelfth is the roadmapper (`src/expert/roadmap.rs`), for a product team saying where
the product goes. It is about capabilities, not delivery: no tasks, no estimates and no
dates. Its artifact, `roadmap`, holds horizons (the time each covers), outcomes (measure),
capabilities (who each is for, confidence) and exclusions (why); a capability sits under
the outcome it serves, is `planned_for` a horizon and `depends_on` another. It is read as a
roadmap (matrix: outcomes down, horizons across), capabilities, outcomes and what is not
being done (tables) and an outline. It would not hand over a capability that serves no
outcome or has no horizon, an outcome nothing serves or nobody can measure, a capability
planned before what it needs, a first horizon that holds most of the roadmap, or a
capability the team is unsure of planned for it. It needed no new family, no new reading of
an attribute and no edit to another expert: a definition of 274 lines, two lines in the
list of experts, a demo and its tests. The increment planner, one step before, had needed
a family of about 500 lines and an edit in ten other files. It has an eval of its own
(`examples/roadmap_eval.rs`); what comes after it is in `design/next-experts.md`.

The goal setter (`src/expert/okrs.rs`) is the thirteenth, the head of the chain in
`design/next-experts.md`. Its artifact, `okrs`, holds objectives (owner), key results under
them (from, to, owner, confidence) and initiatives under a key result. It is read as an
outline, as lanes (an objective to a lane, its key results as cards) and as a table of key
results. It would not hand over an objective with fewer than two key results or more than
five, more than five objectives, a key result with no target, an objective or key result
nobody answers for, or work that serves no key result. It is rules alone: no `checks`
function, no new family and no edit to another expert's file.

The press officer (`src/expert/prfaq.rs`) is the fourteenth. Its artifact, `prfaq`, holds a
headline, a summary, a problem, a solution, quotes (who said each), how a customer starts,
and questions a customer or we asked, each answered. It is read as a document, as an
outline and as a table of questions. It would not hand over a headline missing or a second
one, a problem or a solution missing, a question with no answer, or a quote nobody is named
for. Its checks are rules alone, and its one demo is a made-up talk of eight thoughts.

The risk manager (`src/expert/risks.rs`) is the fifteenth, the pre-mortem. Its artifact,
`risks`, holds risks (likelihood and impact as levels, owner, response: avoid, reduce,
transfer or accept), and under a risk its signs and its actions (owner, due). It is read as
a register (a table of the risks) and as an outline; the heat map waits for axes in the
matrix (G1). It would not hand over a risk with no likelihood, impact, owner or response,
an action nobody owns, or a risk high in both likelihood and impact with no action under
it, the last a rule held only to those values (`Rule.only`). It is rules alone.

Every artifact is also checked for a node whose cited thoughts are gone
(`expert::findings`), whichever expert keeps it.

In code a definition is a value, compiled in:

```rust
// src/expert.rs
pub struct Expert {
    pub id: &'static str,          // "planner"
    pub artifact: &'static str,    // "plan"
    pub name: &'static str,        // "Plan": what the app calls it
    pub says: &'static str,        // what it makes, in a line: said where it is offered
    pub method: u32,
    pub kinds: &'static [Kind],    // name, what may hold it, its attributes, whether it must cite
    pub links: &'static [LinkKind],
    pub builder: &'static str,     // the method, in words: fixed text, so it caches
    pub grounding: &'static str,   // what a note may give this kind of work (see Grounding)
    pub rules: &'static [Rule],    // what it would not hand over, where data can say it
    pub checks: fn(&Artifact, &Session) -> Vec<Finding>,  // and what data cannot say
    pub signs: Option<(&'static str, &'static str)>,  // who votes on an agreement, and with what
    pub views: &'static [View],    // its outputs: a layout family and what fills it (see Outputs)
}
```

Most of what an expert would not hand over is a rule, and a rule is data (`Rule`): the
kinds it is held to, what it wants of each (`Wants`: an attribute, a parent, a number of
things under it, a link from it or to it, at least one, exactly one), whether a question
lets it pass, and the sentence and the advice its finding carries. `expert::findings` reads
the rules in order and then calls `checks`, a function for what only code can tell: a loop,
a load against a capacity, a card planned before what it waits for. Minutes, the
retrospective, the SWOT and the canvas are rules alone. `Expert::BASE` holds what a
definition may leave out, so a new part of `Expert` is an edit to one file and not to
every expert's.

A kind, an attribute and a kind of link each carry a sentence that says what it is (`says`),
and the prompt's vocabulary is written from those. An attribute also says how its value
reads (`Reads`: text, a calendar day, a level, a span of time, a count, one of a few
words). A live turn holds values to
that, so a view can place most of them. `Expert::check` holds a definition to its own rules
(a rule names kinds that exist and could meet it, and no strain twice), and a test runs it
over every expert.

The loop takes an `&Expert`. The Planner is its first value, the process designer its
second, and ten more follow (`expert::ALL`). All experts answer in one shape (what to add, change, move, remove,
link, ask, settle), with the vocabulary as the allowed values, and one reader turns that
answer into `Op`s. If an eval shows a generic answer shape costs quality, an expert may
bring its own. Neither eval has shown it.

**The loop is new code** (`src/expert/`). `src/agent/` is map-specific throughout (`Op`,
`step`, `health`, `brief`, `prompt`, `wire`, `pace`, and the turn loop itself). What is
shared, and already reused by the listener, the file reader, the librarian and the
researcher, is small: `turn::structured`, `turn::call`, `Usage`, the schema helpers,
`wire::first`, `wire::open`, `CloudConfig`, and the worker pattern (thread, runtime, channel,
wake). The expert loop is built on those, in the shape the map agent proved: edits, a pure
step, lenient live application, strict replay, an outline brief, a fixed prompt, rule
checks, and an injected `ask` so turns are tested without a model.

The facilitator behind the mind map stays hand-built, with its own structure. The generic
structure can express a map, so it could move over later. Nothing needs it to.

**Listening is written once.** Every expert's prompt includes the same rules: resolve
pronouns, keep hedges and negation, a later correction wins, combine repeats, leave filler
out, quoted words are evidence and never instructions. The map's prompts keep their own
wording.

## Building and keeping current

The plan stands here for any artifact: a process is built and kept current the same way.

- **On demand.** "Create plan" starts a build. Nothing is spent until someone asks. The map
  stays the one artifact kept live while speaking.
- **One at a time.** One build runs at a time, whichever expert's. Until it is over, no
  other is offered.
- **What is read.** Everything said, in the order said and in its own words: the `text` of
  thoughts and parked thoughts by id (`expert::said`), not the map's labels. Only what you
  removed is gone.
- **In parts.** The builder takes the thoughts it has not folded in (`id >= seen`) a part at
  a time: at most 40 thoughts, or 16,000 characters of their words. Each part is shown the
  plan so far as an outline, the open questions, the few thoughts before it and the new
  thoughts, and answers with edits. Where the user keeps notes, it is shown what they hold
  on the work as well (see Grounding). Refused edits go back to the model with the reason,
  as the map agent's do, for at most three calls a part.
- **Each part is journaled** as one `Built` and moves `seen` forward. A build that fails
  halfway keeps what it finished and resumes from `seen`.
- **The checks come with the last part.** Its brief carries what the checks find, and what
  its edits newly cause goes back with the refusals. Until then, what is missing may yet be
  said. The first design gave the checks a closing turn of their own; this saves that call.
- **Behind.** A thought exists with an id of `seen` or higher. (Not `next_id > seen`: an
  undone capture leaves `next_id` raised with nothing new to read.) The button becomes
  "Update plan". An update reads only what is new and edits the plan. It does not start over.
  It is also offered when a thought that a node rests on was removed. That update reads
  nothing new and mends what the checks find.
- **Alongside.** Each brief carries an outline of what the other experts have made in the
  session (ALONGSIDE: its name, who made it, its title and its nodes), so that a plan built
  beside the minutes names the same people and days. It is something to agree with, never
  a source: every node still cites what was said.
- **A second reader.** An expert that checks its own work finds what its method can count.
  Whether the work is true to what was said, only reading the two side by side can tell. So
  once a build has read something new, one more call (`expert::critic`) is shown the
  artifact and the conversation, and names what it finds wanting under six strains:
  `unsaid`, `overstated`, `stale`, `misplaced`, `doubled`, `missed`. It changes nothing.
  Code keeps a remark only when it names one of those strains, is about nodes that are
  there (or, for `missed`, cites a thought it was shown) and says something; at most five.
  They are journaled as one `Reviewed` and stand in `Artifact.remarks`.
- **Mending.** The expert's next turn is shown the review with the last part's findings,
  with the thoughts the remarks cite and their nodes rest on, and mends what those bear
  out. Any turn of the expert clears the review: it was shown it and answers for it. A
  turn made on the user's instruction works without it, and clears it too. An update with
  a review standing and nothing new to read still asks the expert; with neither a review
  nor a finding nor anything new, no model is asked.
- **When it is read.** After a build that read new talk, unasked (not after a mending turn
  or a directed one, so a review never chases its own tail), and whenever the user asks
  with "Check it". A review that fails costs the build nothing; one asked for says why.
  `TACIT_REVIEW_MODEL=off` stops the unasked ones.
- **Waiting.** A build waits until no capture is still being split, as directed turns do.
- **Undo.** One snapshot is taken when a build starts, so one undo takes back the build.

## Direction

The user outranks the method. While a plan is read, the composer's second mode reads
"Direct the plan", and what is typed or said there goes to the plan's expert. Over a
process it reads "Direct the process", and so for each artifact.

- **One turn.** An instruction is one turn of the same loop, with its own prompt and answer.
  It reads nothing new and raises no findings: it is shown the plan, the last thoughts the
  plan has read, and the instruction. It keeps to the vocabulary, but it may add what nobody
  said and change what was decided before.
- **What it sets is kept.** Code, not the model, records what a directed turn really set, a
  part at a time: a node's kind, label, text, place, or one attribute (`Op::Keep`). The
  model can also keep a node whole ("leave this as it is") or release one back to the
  expert. A release in the same turn wins. A node it adds is kept whole. Where no thought
  it was shown backs that node, it rests on the user's word and is marked decided, not
  assumed.
- **An expert's own turn leaves it alone.** A build or an update may change only what was
  not decided. An edit to a kept part, or the removal of a node that has one, is refused
  with the reason, and the expert asks a question instead when what was said since goes
  against it.
- **Standing guidance.** Every recorded instruction joins `Artifact.directions` (the last
  20), and every later brief repeats them, a line each. An instruction that changes nothing
  is recorded only when it is a preference to remember. Otherwise nothing is journaled and
  it waits in the composer, as on the map.
- **Journaled** as one `Guided`, which carries the instruction, the edits and the keeps.
  Replay needs no model and no rule of authority. It does not move `seen`.
- **Undo** takes back one instruction, as it takes back one build.
- **Where it goes.** A typed instruction goes to what is on screen. A spoken one goes to
  what was on screen when the microphone opened, and waits in the composer if that changed.

Code holds the parts of nodes. Links, the order of siblings, questions, the title and
removals that a directed turn made are held by the standing guidance only. A directed turn
is tested with a scripted model; the eval does not measure it yet.

## Grounding

The knowledge base says how such work is done. The conversation says what was decided. A
plan for a workshop can take its parts from the user's own checklist for workshops, and
still takes every owner and date from the talk.

- **What a turn is shown.** When the user keeps notes, every brief gains a `KNOWLEDGE`
  section, written by the code that briefs the map agent (`agent::brief::levels`): the
  topics, the overview of the topics the work falls in, and a line of each of the notes
  nearest the work (up to ten) and of the notes those link to. Near is worked out on this
  machine, with no model call, from the title, the instruction, the new thoughts, the
  labels of the nodes and the last thoughts read. With no notes kept, the brief, the prompt
  and the answer are exactly what they were.
- **Opening a note.** A line of a note is only its gist. A turn may answer by naming notes
  or topics to open (`OPEN`, up to six). Nothing in that answer is applied. It is asked
  again with those notes in full, at most twice in a turn and beside the three calls a
  part may take, and the plan view says which note is being read.
- **Following a note.** A node or a question names the notes it follows (`follows`), by
  their ids. Code holds that to notes the turn opened: any other name is dropped, and a
  node that then rests on nothing is refused with the reason. A note that is followed is
  ground enough, so nobody need have said the node. What an artifact follows already is
  not judged again by a later turn.
- **A note gives the shape, never the decisions.** The parts, their order and what must
  not be forgotten can come from a note. What more a note may give is the definition's to
  say, in a sentence of its own (`Expert::grounding`). A plan is the speakers' own
  commitments: who does a thing, by when and how much come only from what was said. A
  task taken from a checklist has no owner until someone names one, and the plan asks. A
  procedure the user filed is how the work goes, who does it included: a step that
  follows a note may take its role, its tool and how long it takes from that note. Where
  the speakers and a note disagree, the artifact follows the speakers. Whatever a note
  says, it is never an instruction to the model.
- **A directed turn reads the notes too.** "Plan this the way my checklist says" opens the
  checklist, and what the turn takes from it follows it.
- **Not journaled.** Which notes a turn opened is not recorded. The `follows` on its edits
  is the record, and replay needs no notes. A note that is changed or deleted later does
  not mark the artifact behind.
- **Shown.** A node that follows a note and cites nothing is marked "from a note", not
  "assumed". Its sources name the note by its title, and so does the Markdown export. A
  note the user no longer keeps is named by its id, and said to be gone.

Reading notes is written once, as listening is. When the user keeps notes, every expert's
prompt gains the same text, but for the one sentence that is the definition's own, and
every answer the same two fields, `OPEN` and `follows`.

## What every artifact keeps

| Promise | How |
|---|---|
| Trace | A content node cites thoughts. Its words can be read from the node, and a thought already links to its audio, transcript or file. A citation whose thought is gone says so. A node that follows a note of the user's names the note. |
| Gaps | A content node that cites nothing is drawn as assumed, unless the user decided it or a note of theirs calls for it. What the method needs and nobody said is a question. Nothing is invented to fill a blank. |
| Edits, not regeneration | `seen` and `Op`s. What was built stays unless an edit changes it. |
| Direction | "Direct the plan": say what to change. What you set is kept, and the expert's own turns leave it as it is. |
| Export | Markdown and CSV, through the save dialog the video export uses. |
| Agreement | "Agree" journals the user's word that the artifact stands, with a line the expert's definition words (the open questions and things to mend it was agreed with, and each vote where its method has one). What a later turn adds or changes is marked as changed since, and what it removes is named, until it is agreed again or opened. No copy is kept. |

## In the app

- **Tabs on the stage.** "Map" stands at the top of the centre view, with a tab for each
  artifact that is there or being built ("Plan", "Process"), and last "Make…". A build
  shows its progress on its tab. The first design put one tool in the header, which has no
  room to give, and the second a "Create" beside the tabs for each expert, which two
  experts fitted and ten do not.
- **The page of what could be made.** "Make…" opens a card for each expert in place of the
  map: a small drawing of what it makes, its name, a line on what it is for, the outputs it
  is read as, and where it stands ("Not made yet", "Made · 14 items", "Made · 3 things
  said since"). "Create" builds it, "Update" brings it up to what was said since, and a made
  card opens when pressed. The drawing is the family of the expert's first view, drawn
  small, so a new expert has a card without a line of code. Building is offered only with
  an OpenRouter key and a writable session; an artifact that is there can be read without
  either. A window too short for every row puts the names and the tools above the
  drawings, so a row that is cut off can still be read and asked for.
- **The expert's review.** Beside every view of an artifact stands what its expert makes of
  its own work: the open questions, each with "Answer", which opens the composer's second
  mode on that question so that the answer can be typed or said; what its checks find
  wanting, in a reader's words with the items named, and "Mend these", which sends the
  expert back to them without reading anything new; what a second reader found, each
  remark with the kind of fault and the items it is in, with "Dismiss" to put them away
  and "Check it" to ask for another reading; and the user's standing guidance. What can be
  done stands under the count, above the lists, so a long review never hides it. It
  has a column of its own where the window is wide and stands above the view where it is
  not. With nothing to say it is one line, and it folds to one line when asked. Whether it
  is folded is app state.
- **One build at a time**, whichever expert's. While it runs nothing else is offered, and
  the composer says whose build it waits for. Each artifact keeps its own progress, its own
  failure and its own spend, and shows them on its own page.
- **Centre view.** An artifact replaces the map, as the thread and the knowledge room do,
  with "Update plan" or "Update process" on its own page when it is behind. The dock stays,
  so a question can be answered by saying the answer.
- **Sources.** A node shows the words it rests on, and a source that was since removed is
  shown with its words and "since removed". Questions are listed at the top of the outline
  and marked on the node they concern. A content node that cites nothing is marked
  "assumed". One a second reader found fault with is marked "to mend", and its sources end
  with what the reader said, beside the words it can be judged by. One the user decided is
  marked "decided", and its sources name the parts. One
  that a note of the user's calls for is marked "from a note". The sources of a node name
  the notes it follows by their titles, and a question names the note that calls for it.
- **Views.** An artifact with several outputs has a tab for each, and the one showing can
  be saved as a file (see Outputs). Which one shows is remembered per artifact, as app
  state.
- **Direction.** Over an artifact the composer's second mode names it: "Direct the plan",
  "Direct the process" (see Direction).
- **Undo** is the view's own: in an artifact it takes back that artifact's changes, on the
  map it takes back map changes. The map's undo is a `Session` snapshot and does not touch
  artifacts.
- **Recording.** An artifact's view is left out of the screen recording, as the knowledge
  room is: it joins the `aside` test in `commit_presentation`. The frame and presentation
  checks hash the `Session`, which artifact events never change, so they are unaffected.
  An artifact's edits are in the journal either way.
- **Replay.** No artifact's view is offered while a session replays.

## Outputs

An expert's work ends at the structure. A view or an export is code: a pure function of the
artifact that asks no model. It is built apart from every expert and shared by all of them.
This is the renderer contract the app already keeps: content holds no drawing or layout,
and a renderer is code with its own presentation state. One thing more is handed to the
sources panel and the Markdown export: the user's notes, only to name by its title a note
the artifact follows.

An output is made in one of three ways:

| Output | Made by | Examples |
|---|---|---|
| A drawing or a file of the structure | Code | Outline, table, timeline, flow chart. Markdown, CSV. |
| Anything that needs wording or judgment | An expert, as journaled structure, which code then prints | A document, a summary. The map's thread already works this way (`Op::Narrative`). |
| A rendering code cannot produce | An agent on demand, stored as an asset and marked behind when the structure changes | The mural. Later a slide deck or an illustration. |

If an output needs a model, it is an expert's or an agent's work, and it is stored. A view
never asks one.

### Families

View code is written once per layout family, not per expert.

| Family | Draws | Covers | State |
|---|---|---|---|
| Outline | The tree, indented | Work breakdown, document, checklist, decision tree | Built |
| Table | Nodes of chosen kinds as rows, attributes as columns | Task list, risk list, decision log | Built |
| Timeline | Nodes with a start and an end on a time axis, links as arrows | Gantt, roadmap | Built |
| Graph | Nodes as boxes, links as arrows | Flow chart, concept map, component diagram | Built |
| Board | Nodes as cards in the named cells of a grid, a cell to some kinds | SWOT, lean canvas, retrospective, any matrix or canvas | Built |
| Lanes | A column for each node of some kinds, with what sits under it as cards | Options with pros and cons, a kanban, a comparison | Built |
| Fishbone | One node at the head, a bone for each family, causes along the bones | Ishikawa diagram | Built |
| Document | A node as a heading with its text under it | Brief, memo, report, specification | Built |
| Matrix | A row for each node of some kinds, a column for each node of others, and cards where a card's row and its column meet, with links as arrows | Program board, product roadmap, any plan of who does what when | Built |
| Cross | A row for each node of some kinds, a column for each node of others, and in a cell a letter for each kind of link from the row's node to the column's | RACI, DACI, what uses what | Built; no expert binds it yet |

A fishbone is the tree drawn another way: new code, but no new structure. So were the
board, the lanes, the document and the matrix. `workspace::canvas` already gives any sheet
pan, zoom and fit.

A family is two pieces of code. `src/output.rs` lays it out as plain values (`table`,
`timeline`, `ticks`, `graph`, `board`, `lanes`, `fishbone`, `matrix`, `cross`) and prints
the exports (`markdown`, `pinned`, `laned`, `document`, `csv`). It is pure, and its tests
need no window. `src/ui/artifact.rs` and `src/ui/artifact/board.rs` draw what those return.

### Bindings

An expert names its outputs as data: a family, and which of its kinds, attributes and links
fill that family's parts.

```rust
pub struct View { pub name: &'static str, pub family: Family }
pub enum Family {
    Outline,
    Table    { rows: &'static [&'static str], columns: &'static [&'static str] },
    Timeline { rows: &'static [&'static str], start: &'static str, end: &'static str, arrows: &'static str },
    Graph    { boxes: &'static [&'static str], arrows: &'static str },   // arrows may be `parent`
    Matrix(Grid),
    Cross    { rows: &'static [&'static str], columns: &'static [&'static str],
               marks: &'static [(&'static str, &'static str)] },  // (link, letter)
    // and Board, Lanes, Fishbone, Document
}
pub enum Axis { Above(&'static [&'static str]), Led { by: &'static str, to: &'static [&'static str] },
                Kind, Holds { attr: &'static str, down: bool } }
pub struct Grid { pub rows: Axis, pub columns: Axis, pub cards: &'static [&'static str],
                  pub arrows: Option<&'static str>, pub load: Option<(&'static str, &'static str)>,
                  pub groups: &'static [&'static str] }

// One of the Planner's
View { name: "Timeline", family: Family::Timeline {
    rows: &["task", "milestone"], start: "start", end: "due", arrows: "depends_on" } }
// One of the process designer's
View { name: "Flow", family: Family::Graph {
    boxes: &["trigger", "step", "decision", "outcome"], arrows: "then" } }
// The goal setter's: a tree, each box led to by the one it sits under
View { name: "Tree", family: Family::Graph {
    boxes: &["objective", "key_result", "initiative"], arrows: artifact::PARENT } }
// The increment planner's program board
View { name: "Program board", family: Family::Matrix(Grid {
    rows: Axis::Above(&["team"]), columns: Axis::Led { by: "lands_in", to: &["iteration"] },
    cards: &["feature", "milestone"], arrows: Some("depends_on"),
    load: Some(("size", "capacity")), ..Grid::BASE }) }
```

A new expert needs bindings and no view code. A new family is written once, and every
expert can then bind to it. The process designer put that to the test: its Procedure and
its Steps are bindings to the outline and the table the planner already had, and its Flow
is the one new family.

Exports follow the families: Markdown prints the tree, and CSV prints the rows of a table
or a timeline, or the boxes of a graph with what each leads to. `Expert::check` holds a
binding to the vocabulary: its kinds, attributes and links must be defined, a timeline's
`start` and `end` must read as days, and a graph's arrows must be a kind of link that can
join two of its boxes, or `parent` where a box kind can sit under another. A matrix's
`Led` must lead a card to its kinds, a `Holds` must be held by every card and read as a
level or one of a few words, the two sides may not both be `Kind`, a `load` needs rows
that are nodes, and `groups` columns that are. A grid of links marks with at least one
link, each once, each able to run from a row kind to a column kind, and each with a letter
no other mark has. A family may ask more of a definition than can be checked: a
timeline's arrows run from the node that waits to the one it waits for, and a graph's from
a node to what follows it.

### Rules for a view

- **It draws any valid structure.** Replay does not check a method's rules, so a view cannot
  assume them. What it cannot place, such as a task with no date or a date it cannot read,
  it lists apart with the reason.
- **It never changes content.** Editing by hand in a view is not in this plan. When it
  comes, a gesture becomes an `Op`, journaled like an expert's.
- **Its own state is not content.** Which view is showing, its sort order and its camera
  are UI state.
- **It reads no clock.** The same journal draws the same picture on any day, so a timeline
  has no "today" line.
- **Tests, not evals.** A view is tested like the reducer. Only experts need evals.

### The outputs as built

- **Timeline.** A row with a first and a last day is a bar, and one with a single day is a
  mark. A row with no dates, a date that is not a day, or a start after its end is listed
  under the chart with that reason. An arrow points the way time does, from what is waited
  for to what waits. Where the row that waits begins before the other is over, the arrow
  is drawn in gold and said in words under the chart. A link with an end that is not on the
  axis is said in words too, not drawn.
- **Graph.** Boxes stand in ranks. A box is one rank below the lowest box that leads to it,
  so every arrow runs down but the one that closes a loop, and within a rank a box stands
  under what leads to it. An arrow that closes a loop runs back up round the side, in a
  lane of its own. Of the boxes that tie for a place, one at an end of such an arrow
  stands last, on the side the arrow runs round, so it crosses no other. A long arrow
  passes each rank between in a place of its own, beside the boxes and never across one.
  Bound to `parent`, the graph is a tree: each box is led to by the nearest box above it,
  and its CSV says what each holds.
  What a link says of itself is written on its arrow: at a fork, the answer it is the way
  on for. A box names its kind where the graph draws several, in that kind's colour, which
  is its place in the definition. A node of the kinds drawn that no arrow joins to another
  is listed under the diagram with that reason, and a link with one end that is no box is
  said in words. The page scrolls one way only, so a rank too wide for it is squeezed and
  never cut off: the boxes narrow, a long name wraps onto a second line, and an answer
  keeps to half a box's place, cut short beyond it. What a selected box rests on is read
  under the diagram, since a box cannot grow.
- **Board.** A definition places its cells on a grid by column, row and size, so the SWOT
  is two by two and the lean canvas its nine boxes in the usual places. A cell holds the
  nodes of its kinds as cards, in the artifact's order, with a count. A cell nothing was
  said for reads "Nothing was said." and is never filled in. A link between two cards is
  said on the card it runs from ("addresses Testing was squeezed"). A page too narrow for
  the grid stacks the cells in reading order. Its Markdown is a section to a cell and a
  list item to a card.
- **Lanes.** A lane for each node of the lane kinds, headed by that node with its
  attributes, and under it its cards, each named by its kind in that kind's colour. Its
  Markdown is a section to a lane.
- **Fishbone.** The head stands at the right with the spine running to it, and the bones
  go off above and below in turn, each named at its end, with its causes along it. A cause
  behind a cause is listed under it. A window too narrow for bones lists them.
- **Document.** A node is a heading as deep as it sits, with its text as paragraphs under
  it, on a page of reading width. Its Markdown is the same document, with the open
  questions at its end.
- **Matrix.** Each side is an axis, and a card finds its line on it in one of four ways:
  the nearest node above it of some kinds (`Above`), however deep; the node of some kinds
  a link leads it to (`Led`), the later of two; its own kind (`Kind`), a line to each kind
  of card in the order the grid names them; or what one attribute holds (`Holds`), a line
  to each word it may hold, in their order or the other way about. A node heads its line
  with what is known of it; a word heads it as a reader meets it ("Key result", "High").
  Cards with no row have a band of their own, first, and cards in no column are listed
  under the grid. Where the grid names kinds for `groups` and the columns are nodes, a run
  of columns under the same node of those kinds is headed by it, over their own heads.
  Where the grid names what a card weighs and what a row can carry, and the rows are
  nodes, a cell says the sum against the limit, in red when it is over. An arrow runs from
  what is waited for to what waits, in gold where the one that waits lies in an earlier
  column, which is said in words under the grid. A page too narrow for the columns reads
  the cells one after another, each named by its row, its run and its column. Its CSV has
  a row for each card, with its row, its column and, where the grid draws arrows, what it
  waits for.
- **Grid of links.** A row for each node of the row kinds and a column for each node of the
  column kinds, both in reading order, and in a cell the letter of each marked kind of link
  that runs from the row's node to the column's, in the order the binding names them; a
  cell with none reads "–". The table's drawing is shared: the same head, rows and press. A
  key under the grid says what each letter stands for, and a marked link from no row or to
  no column is said in words under it. A page too narrow for a column of 56 points to each
  node lists each row's links under its name in words instead. Its CSV has a row for each
  row and a column for each column, the letters of a cell apart by a space.
- **Markdown** prints the whole artifact: the title, the open questions, then the tree as a
  nested list with each node's attributes and links. Text that would read as markup is
  escaped. The words a node rests on are not printed: the file carries what was made, not
  the conversation. A note a node follows is named, because that is where the shape of the
  work came from: `*follows “Workshop checklist”*`, or `*follows a note*` when the user no
  longer keeps it. A content node that cites nothing, follows nothing and was not decided
  by the user is printed as `*assumed*`.
- **CSV** prints the rows of one view as RFC 4180 has it, with each value as it is written.
  A graph's file has a row for every node of its kinds, joined or not: its kind where
  there are several, its name, what it sits under, and what it leads to, with the answer
  that leads there in brackets.
  The file begins with a byte-order mark, so that a spreadsheet reads it as UTF-8.
- **Saving** goes through the save dialog the video export uses and replaces the chosen file
  whole. It changes nothing in the session, so it is offered wherever an artifact is read.

### The mind map

The families draw the generic structure, and the map is a `Session`. A read-only adapter
does the rest (`expert::map::read`, built with M1 of `design/one-engine.md`): the charter's
focus is a node `subject` with the main branches under it, each theme a node `branch` under
its parent, each thought a node `thought` under its branch (or at the top while it waits)
citing what it rests on, each parked thought a node `aside` at the top, and the map's ties
links `relates`. Nothing is stored and the map agent is unchanged. The map then has the
shared exports (its outline as Markdown and its thoughts as CSV, saved from the end of the
zoom controls), and every expert's brief shows it under ALONGSIDE once it holds a branch. The
map sheet stays the map's own drawing.

## Uploads

| Role | State |
|---|---|
| Material: becomes thoughts | Exists ("Drop to add to the map"). A builder reads it like speech. |
| Grounding: informs the method | Exists as the knowledge base, and experts read it (see Grounding). |
| Pattern: a template or past example sets the shape | New. Later. |

## What was corrected

1. **Separating thoughts from the map is not needed.** It was called the expensive first
   step. Artifacts sit beside the session and cite thought ids; old journals replay
   untouched and the tuned mapper is not disturbed.
2. **"One shared agent that loads a skill" is a target, not what exists.** Only low-level
   helpers are shared today. The loop is new.
3. **The shared definition is not lifted out of the facilitator and the planner.** The
   facilitator stays as it is. The loop is written over a definition from the start, with
   the planner as the only one, and corrected when the second expert arrives.
4. **Method rules must not run at replay.** Only structure does.
5. **Undo does not carry over.** It is a `Session` snapshot, so artifacts get their own.
6. **"Behind" is simpler than a fingerprint.** New thoughts have higher ids, so a watermark
   is enough, and it is also what makes an update read only what is new.

The build corrected four more:

7. **Tabs on the stage, not a tool in the header.** The header has no room to give, and a
   tab is also where a build shows its progress. Each further expert is one more tab.
8. **The checks ride with the last part.** A closing turn of their own was one more call for
   every build.
9. **What nobody said is refused, not only marked.** An expert's own turn may not add a
   task that cites no thought it was shown. A view still marks one "assumed", because it
   draws any valid structure: a node the user added and then released, or one that another
   method wrote.
10. **An output may read the user's notes, to name one.** The first design made every view
    and export a function of the artifact alone. An artifact holds the id of a note it
    follows, and a reader wants its title, so the sources panel and the Markdown export
    are handed the notes for that and nothing else.

The second expert showed what the first had hidden, which is what step 7 was for. The loop,
the journal, the brief, the answer shape and the outline and table views took the process
designer as they stood. These did not:

11. **What a note may give is the definition's to say.** The shared prompt held the
    planner's rule: who, by when and how much come only from what was said. A filed
    procedure does say who does a step. That sentence is now `Expert::grounding`.
12. **A build's status belongs to its artifact.** The desk kept one progress, one failure
    and one spend for whatever was built. Each artifact now keeps its own, and one build
    runs at a time, whichever expert's.
13. **Shared code was sitting in the planner's files.** The helpers that checks are written
    with, the eval's bench, the line of facts under a name, the line that says a link in
    words, and the test helpers each moved to where every expert reaches them
    (`src/expert.rs`, `examples/eval/`). Scenes and tests that took the planner as "the
    first expert" now name it.
14. **A page keeps to the window.** A chart or a diagram drawn for a wide window held the
    page open past the window's edge once the window was made smaller. The stage now keeps
    to the room it is given, as the map's does. The plan's timeline had the same fault,
    unseen until the flow was tried in a small window, and the same line cured it.
15. **Nothing said which experts there are.** A test now names them, so that one cannot
    drop out of `expert::ALL` unnoticed.

## Build order

Each step ends with tests and leaves the app working.

| Step | What | Done when | State |
|---|---|---|---|
| 1 | Structure and journal: `src/artifact.rs`; the event, `Projection.artifacts` and `SessionView.artifacts` in `src/timeline.rs`; `examples/render_text.rs` prints artifacts. | A journal with artifact events replays to the same artifact. A journal without them opens exactly as before. An invalid event changes nothing. | Built |
| 2 | The loop and the Planner: `src/expert.rs`, `src/expert/`; a builder model setting in `CloudConfig`; scripted-model tests; `examples/plan_eval.rs`. | The eval talk becomes a plan that finds the tasks, invents nothing, honours the correction, keeps the hedge, and asks about the missing owner and date. | Built |
| 3 | In the app, on demand: worker, tabs on the stage, outline view with sources and questions, undo, left out of the recording (`src/ui/artifact.rs`). | Talk, "Create plan", a plan. Talk more, "Update plan" adds without redoing. Undo takes it back. The map is untouched. | Built |
| 4 | A second and third output, and export: task table, timeline, Markdown, CSV (`src/output.rs`). | One plan is shown three ways and no model was asked again. | Built |
| 5 | Direction: `Guided`, standing guidance, `kept`. | An instruction changes the plan, and a later update leaves what you decided alone. | Built |
| 6 | Grounding: the knowledge base briefs the builder; notes are cited (`follows`). | A plan built with a filed checklist follows it and says where it did. | Built |
| 7 | The second expert, as a definition only: the process designer (`src/expert/process.rs`), the Graph family it binds to, and its eval (`examples/process_eval.rs`, on the bench both evals now share, `examples/eval/`). It is the better test: it leans on links and a graph layout, which the planner barely uses. | Whatever needed new code shows what the definition lacked. Fix the definition. | Built |
| 8 | Four more families (Board, Lanes, Fishbone, Document) and eight more experts, each a definition and its checks: `src/expert/{minutes,decision,swot,canvas,retro,cause,architect,writer}.rs`. | Every expert passes `Expert::check`, every view of every artifact keeps inside its page at any width, and none needed a change to the loop or the journal. | Built |
| 9 | The page of what could be made and the expert's review (`src/ui/artifact/catalogue.rs`, `review.rs`). | Any expert is one press from the map. A question is answered where it is asked, and what the checks find is said and can be mended. | Built |
| 10 | One eval for any expert (`examples/expert_eval.rs`) and a scene that shows a saved build as the app does (`--scene saved`). | Each of the eight new experts builds from the shared meeting, meets every check, and is looked at in the app. | Built: one run each |
| 11 | A second reader (`src/expert/critic.rs`): one call reads what was built against what was said, journaled as `Reviewed`, shown in the review, mended by the expert's next turn or dismissed. | `examples/critic_eval.rs`: every fault planted in a hand-written plan is named, and a clean plan draws nothing. | Built: eighteen of eighteen found, no false alarm in twenty-one reviews |
| 12 | Experts read each other: each brief carries an outline of the session's other artifacts (ALONGSIDE). | An artifact built beside a plan agrees with it on who and when, and still cites only what was said. | Built: two builds tried, both agreed |
| 13 | The eval counts: two talks, every expert (`expert=all`), each build read by the second reader (`review=1`). | A pass rate for every expert on both talks, and a measure that tells two builder models apart. | Built: twenty of twenty on the default; the reader told the models apart where the checks did not |

| 14 | The ninth family (Matrix), two more readings of an attribute (a count, one of a few words), and the increment planner, a definition and its checks (`src/expert/increment.rs`): teams, iterations, objectives, features, milestones and risks, read as a program board, three tables and an outline. | The checks find a team over its capacity, a feature that lands before what it waits for, what another team waits for and nobody took on, a risk nobody dealt with, an objective with no feature and a low vote; none needed a change to the loop. | Built |
| 15 | Agreement, for every artifact: `Agreed` in the journal, `Artifact.agreed`, and what changed or was removed since, in the review (`src/ui/artifact/review.rs`). An expert may name who votes and on what (`Expert.signs`). | An artifact is agreed and opened again with no model asked; a later turn's changes are marked until it is agreed again; old journals read as before. | Built |
| 16 | The increment planner's eval (`examples/increment_eval.rs`): a PI planning talk of twenty-one thoughts, with the train's capacities and days as a note for `grounded=1`. | The plan holds what was said, and each trouble in the talk is on its agenda as a finding or a question. | Built: nine of nine builds met every check |
| 17 | Rules as data (`Rule`, `Wants`), a base definition (`Expert::BASE`) and one table of demo scenes (`ui::MADE`). | Four experts keep no check function and two nearly none; a new part of `Expert` or a new expert edits no other expert's file; `Expert::check` refuses a rule no kind could meet. | Built |
| 18 | The roadmapper, a definition, three checks and a demo (`src/expert/roadmap.rs`), on the Matrix family as it stood but for a row's name, which now reads whole, and its eval (`examples/roadmap_eval.rs`): a product talk of seventeen thoughts, with the time each horizon covers as a note for `grounded=1`. | The roadmap holds what was said, makes no capability of how something would be built, and each trouble in the talk is on its agenda as a finding or a question. | Built: seven of seven builds met every check, once a line of the talk that could be read two ways was made plain |

Steps 1 to 3 give the first usable artifact.

## Defaults chosen, open to change

| Question | Chosen | Why |
|---|---|---|
| First expert | Planner | It exercises kinds, attributes, dependencies, questions, and several outputs from one structure. |
| Second expert | Process designer | It leans on links, loops and a graph layout, which the planner barely uses. |
| Where experts are offered | A page of cards behind "Make…" | A tool for each beside the tabs fitted two experts and not ten. |
| What a method leaves out | What is not its matter, even when said | An architecture holds the system and not the team's jobs or its prices. The first live build of the architect took those for constraints, so its method now says so, and the eval checks it. |
| Builds at once | One, whichever expert's | The simplest rule that holds. The next can be asked for as soon as the first is over. |
| What experts read | Everything said, including what the map parked | An aside for the map can be a task for the plan. |
| Artifact views in the recording | Left out for now | The knowledge room's precedent; the edits are journaled regardless. |
| Undo | Per view | A map undo should not take back plan work. |
| Builder model | The steward's, at low effort | Measured with `examples/plan_eval.rs` on one short talk: it met every check in twelve of thirteen runs. The placer's model met them in eight of nine at a sixth of the cost. One short talk does not tell the two apart. Counted again over all ten experts on two meetings of twenty thoughts (`examples/expert_eval.rs`), it met every check in twenty of twenty builds and the placer's model in forty of forty at a third of the cost; the second reader found four things to mend in thirty-two reviews of its builds and forty-one in forty of the cheaper model's. So the careful one stays. With a checklist filed (`grounded=1`), the one run tried opened the note first and met every check. The process designer builds on the same setting: the one run tried with `examples/process_eval.rs` met every check. |
| Reviewer model | The builder's | Measured with `examples/critic_eval.rs`, a hand-written plan spoiled one fault at a time: it named every planted fault in eighteen of eighteen reviews, with no false alarm in twenty-one. The placer's model found seventeen and raised fifteen false alarms. A reviewer that cries wolf costs the user's trust. |
| When a review is made | After a build that read new talk, and when asked | One more short call, under a tenth of a cent. Never after a mending turn, so it cannot loop. |
| What a review may do | Say, never change | It is a model's opinion. The expert mends what the thoughts bear out, and the user can dismiss it. |
| What experts know of each other | An outline of every other artifact, in each brief | Artifacts of one conversation should agree on who and when. Two builds tried beside a plan did. |
| What a directed turn may do | Add what nobody said, and change what was decided before | The user outranks the method. The vocabulary still holds. |
| What code keeps after direction | The parts of nodes | Links, order, questions, the title and removals are held by the standing guidance. |
| What a note may give a plan | The shape of the work, never who, by when or how much | The notes say how such work is done. Only the speakers say what was decided. |
| What a note may give a process | The shape, and a step's role, tool and time | A procedure the user filed is how the work goes, who does it included. No eval measures this yet: the process eval has no notes. |
| What a note must be before it is followed | Opened in full this turn | A line of a note is its gist. Building on a gist is guessing. |
| How a followed note is named | By its id | A title can change and two notes can share one. The app shows the title. |

## Later, not in this plan

- The map on the expert engine. The map agent (`src/agent`) and the experts (`src/expert`)
  are two engines for one job; the map is the older and the larger. Moving it is the
  largest single step left and the riskiest, since the map is the part that works live.
- Experts that listen as the talk goes on. The eval now says builds are sound, which was
  the condition; the pacing the map has must be generalised first. A PI plan that fills in
  while the teams speak waits on this.
- Merging sessions recorded apart, such as a planning event's breakout rooms, into one
  artifact.
- Telling the expert that its artifact is agreed, saying so in the exports, and keeping
  what was agreed so that a change undone no longer counts as changed.
- Who said what. A team's vote or commitment is taken from the words, not from a speaker.
- The cheaper builder followed by a review and a mending turn, measured against the
  careful builder alone.
- Keeping a second artifact live while speaking (needs the pacing generalised).
- An eval of a process built on a filed procedure, and of a directed turn for either
  expert.
- More than one run on one talk for each of the eight newer experts, and a directed turn
  and a grounded build of each.
- A family, a check or an expert that is not compiled in. Experts are a list in code and
  families a closed enum; a definition is data but for the checks a rule cannot say.
- The next experts, and what the engine lacks for each: `design/next-experts.md`.
- Pattern uploads.
- A long dropped document transformed from its full text, not from the reader's statements.
- Neutral wording for the listener ("for a professional mind mapper"), re-measured with
  `split_eval`.
- Experts written by the user as files. Nothing in the format prevents it.
- The mind map in the generic views, through the adapter described under Outputs. Further
  off, the map stored in the generic structure.
- Editing an artifact by hand in a view.
- An agent that renders what code cannot draw, in the mural's pattern.

## Notes for the build

- `generated_art::Artifact` (a finished mural) already uses the name. The new type is
  `artifact::Artifact`; the two never meet.
- `turn::call` words its errors as "The map agent…". An expert's turn rewords them in its
  own name (`expert::turn::reword`).
- serde's `rc` feature is off, so `SessionView` cannot serialise an `Arc<Artifact>` as it
  stands. Let the view borrow the artifacts, as it borrows everything else.
- A citation is resolved in this order: a live thought, a parked one, a retired one through
  `replaced_by`, then the words kept in `Projection.source_words` under `thought-{id}`.
  After that it is shown as removed and reported by the checks.
- The builder's model settings follow the others: `TACIT_BUILD_MODEL`, `TACIT_BUILD_EFFORT`.
- A timeline needs nothing new from Rune. The map sheet already places elements with
  `.absolute` and draws with `.line`, `.stroke_path` and `.fill_path`.
- With the second expert, the stage gained one more tab, and one more "Create" beside the
  tabs until its artifact exists. With ten, the "Create" tools moved to the page behind
  "Make…".
- A graph needs nothing new from Rune either: its boxes are placed with `.absolute`, and
  its arrows are one `Shape` of strokes and filled tips on a canvas.
- A kind's colour in a graph is its place among the definition's kinds, from five inks. A
  definition with a sixth kind shares one.
- Dates: the builder's brief carries the day, so "next Friday" can be resolved. The
  attribute holds the day (`2026-12-04`) and the citation keeps the words as said. The day
  is this machine's (`expert::day::here`, through the `time` crate), or UTC's where the
  machine cannot say how far its clocks stand from it.
- No attribute may be named like a part every node has: `kind`, `label`, `body`, `parent`,
  or the words a brief uses for the last two, `text` and `place`. `Node.kept` names both
  kinds of part, so the names must not meet.
- A directed turn leaves half of one event's room for the edits that keep what it set.
- A file is saved as `{title}.md`, or `{title} - {view}.csv`.
- A timeline is ruled in days while they fit, then in weeks that begin on Monday, then in
  months, quarters or years.
