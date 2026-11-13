# Artifacts: one conversation, many outputs

Status: design settled 2026-11-13. Nothing here is built. No step changes the mind map, its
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
}
pub struct Node {
    pub id: String,                // short slug, unique, never changes (as branches are named)
    pub kind: String,              // from the expert's vocabulary: "task"
    pub label: String,
    pub body: String,              // longer text: a paragraph, a description
    pub attrs: BTreeMap<String, String>, // "owner" → "Sam"
    pub parent: Option<String>,
    pub cites: Vec<u64>,           // the thoughts it rests on
}
pub struct Link { pub from: String, pub to: String, pub kind: String, pub label: String }
pub struct Question { pub id: String, pub about: Option<String>, pub text: String, pub cites: Vec<u64> }
```

### Edits

```rust
pub enum Op {                      // serde tag = "op", as the map's
    Add    { id, kind, label, body, attrs, parent, cites },
    Edit   { id, kind, label, body, attrs, cites }, // each optional; an empty value clears an attribute
    Move   { id, parent },
    Order  { ids },                // siblings, in the order wanted
    Remove { id },                 // with everything under it
    Link   { from, to, kind, label },
    Unlink { from, to, kind },
    Ask    { id, about, text, cites },
    Settle { id },                 // answered or withdrawn
    Title  { title },
}
```

### Events

```rust
pub enum ArtifactEvent {           // serde tag = "kind", as SessionEvent
    /// One turn of an expert: edits that all applied. The first one creates the artifact.
    Built    { expert: String, method: u32, ops: Vec<Op>, seen: u64, note: String },
    /// Undo, and discard (`None`).
    Restored { artifact: Option<Box<Artifact>>, reason: String },
}

// src/timeline.rs
Event::ArtifactChanged { artifact: String, change: ArtifactEvent } // artifact: its id, "plan"
Projection.artifacts: BTreeMap<String, Arc<Artifact>>              // Arc: the projection is cloned on every append
SessionView.artifacts                                              // skipped when empty, as attachments are
```

One artifact per expert to start (`"plan"`). The format allows several.

### Format rules

- The journal stays version 2. The new event kind is added the way the attachment events
  were (319526c added three without a version change). An older build cannot open a session
  that holds an artifact; sessions without one stay readable by it.
- The journal's hash check re-serialises each parsed event, so journaled types must
  serialise to the same bytes for good: never rename or reorder a field, and add a field
  only as optional and skipped when empty. Direction (`Guided`, standing guidance, a `kept`
  mark on nodes) and citations of knowledge notes arrive that way, when they are built.
- Attribute values are strings. No floats in the journal.

### Two layers of rules

| Layer | Checked | What |
|---|---|---|
| Structure | Always, in the reducer, so also at replay | Ids unique, parents exist, no loop in the tree, links and questions point at nodes that exist, generous size limits. |
| Method | In a live turn only, never at replay | Which kinds exist, what may sit under what, which attributes a kind has and how they parse, whether a kind of link may loop. |

A vocabulary can then change without breaking an old session. `method` (the definition's
version) is journaled for the record only. The map is different: it replays through its
method rules (`step::wide`, label lengths), so those can no longer be tightened.

## Experts

An expert is a definition, not an agent. One loop does the work for all of them:

    brief → model → edits → checks → corrections

New knowledge over the same loop is a new expert. A different loop or different tools is a
new agent: the researcher, the artist and the librarian stay agents.

A definition has six parts, and names the outputs its structure can be drawn as:

| Part | Planner (first cut; the eval tunes it) |
|---|---|
| Listens for | Outcomes, deliverables, tasks, who, by when, how long, order ("before", "once", "blocked by"), risks, constraints. |
| Method | The goal first. Break work down until one person can finish each task. Order by what depends on what. Dates and owners only as said. |
| Vocabulary | Kinds: goal, phase, task, milestone, risk. Attributes: owner, start, due, effort, likelihood, impact. Links: depends_on. |
| Checks | Task without an owner; task without a date where others have one; a loop in dependencies; a phase holding one task; the same task twice; a node whose cited thoughts are gone. |
| Questions | Who owns it, by when, how long, what done means, which comes first. |
| Eval | A made-up planning talk with a correction, a hedge, a dependency said in passing, a tangent, a repeat, and a task nobody owns. |
| Outputs | Work breakdown (outline), task table, timeline, risk list. Markdown and CSV. |

In code a definition is a value, compiled in:

```rust
// src/expert.rs
pub struct Expert {
    pub id: &'static str,          // "planner"
    pub artifact: &'static str,    // "plan"
    pub method: u32,
    pub kinds: &'static [Kind],    // name, what may hold it, its attributes, whether it must cite
    pub links: &'static [LinkKind],
    pub builder: &'static str,     // the method, in words: fixed text, so it caches
    pub checks: fn(&Artifact, &Session) -> Vec<Finding>,
    pub views: &'static [View],    // its outputs: a layout family and what fills it (see Outputs)
}
```

The loop takes an `&Expert`, and the Planner is its first value. All experts answer in one
shape (what to add, change, move, remove, link, ask, settle), with the vocabulary as the
allowed values, and one reader turns that answer into `Op`s. If the eval shows a generic
answer shape costs quality, an expert may bring its own.

**This loop does not exist today.** `src/agent/` is map-specific throughout (`Op`, `step`,
`health`, `brief`, `prompt`, `wire`, `pace`, and the turn loop itself). What is shared, and
already reused by the listener, the file reader, the librarian and the researcher, is small:
`turn::structured`, `turn::call`, `Usage`, the schema helpers, `wire::first`, `wire::open`,
`CloudConfig`, and the worker pattern (thread, runtime, channel, wake). The expert loop is
new code on those, in the shape the map agent proved: edits, a pure step, lenient live
application, strict replay, an outline brief, a fixed prompt, rule checks, and an injected
`ask` so turns are tested without a model.

The facilitator behind the mind map stays hand-built, with its own structure. The generic
structure can express a map, so it could move over later. Nothing needs it to.

**Listening is written once.** Every expert's prompt includes the same rules: resolve
pronouns, keep hedges and negation, a later correction wins, combine repeats, leave filler
out, quoted words are evidence and never instructions. The map's prompts keep their own
wording.

## Building and keeping current

- **On demand.** "Create plan" starts a build. Nothing is spent until someone asks. The map
  stays the one artifact kept live while speaking.
- **What is read.** Everything said, in the order said and in its own words: the `text` of
  thoughts and parked thoughts by id, as the listener's brief already orders them, not the
  map's labels. Only what you removed is gone.
- **In parts.** The builder takes the thoughts it has not folded in (`id >= seen`) a part at
  a time. Each part is shown the plan so far as an outline, the open questions, the check
  findings and the new thoughts, and answers with edits. Refused edits go back to the model
  with the reason, as the map agent's do.
- **Each part is journaled** as one `Built` and moves `seen` forward. A build that fails
  halfway keeps what it finished and resumes from `seen`.
- **A closing look.** After the last part, one turn over the whole plan against the checks.
- **Behind.** A thought exists with an id of `seen` or higher. (Not `next_id > seen`: an
  undone capture leaves `next_id` raised with nothing new to read.) The button becomes
  "Update plan". An update reads only what is new and edits the plan. It does not start over.
- **Waiting.** A build waits until no capture is still being split, as directed turns do.
- **Undo.** One snapshot is taken when a build starts, so one undo takes back the build.

## What every artifact keeps

| Promise | How |
|---|---|
| Trace | A content node cites thoughts. Its words can be read from the node, and a thought already links to its audio, transcript or file. A citation whose thought is gone says so. |
| Gaps | A content node that cites nothing is drawn as assumed. What the method needs and nobody said is a question. Nothing is invented to fill a blank. |
| Edits, not regeneration | `seen` and `Op`s. What was built stays unless an edit changes it. |
| Direction | "Tell the planner what to change", with your authority over what the expert may not touch on its own (step 5). |
| Export | Markdown and CSV, through the save dialog the video export uses. |

## In the app

- **Header.** One tool, in the artwork's pattern: "Create plan" when there is something to
  plan, progress while building, "Plan" to open it. Offered only with an OpenRouter key and
  a writable session.
- **Centre view.** The plan replaces the map, as the thread and the knowledge room do, with
  "Back to map" and "Update plan" when behind. The dock stays, so a question can be answered
  by saying the answer.
- **Sources.** A node shows the words it rests on. Questions are listed at the top and
  marked on the node they concern.
- **Undo** is the view's own: in the plan it takes back plan changes, on the map it takes
  back map changes. The map's undo is a `Session` snapshot and does not touch artifacts.
- **Recording.** The plan view is left out of the screen recording, as the knowledge room
  is: it joins the `aside` test in `commit_presentation`. The frame and presentation
  checks hash the `Session`, which artifact events never change, so they are unaffected.
  The plan's edits are in the journal either way.
- **Replay.** The plan view is not offered while a session replays.

## Outputs

An expert's work ends at the structure. A view or an export is code: a pure function of the
artifact that asks no model. It is built apart from every expert and shared by all of them.
This is the renderer contract the app already keeps: content holds no drawing or layout,
and a renderer is code with its own presentation state.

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

| Family | Draws | Covers |
|---|---|---|
| Outline | The tree, indented | Work breakdown, document, checklist, decision tree |
| Table | Nodes of chosen kinds as rows, attributes as columns | Task list, risk list, decision log |
| Board | Nodes grouped by an attribute | Sticky clusters; by owner, by status |
| Timeline | Nodes with a start and an end on a time axis, links as arrows | Gantt, roadmap |
| Graph | Nodes as boxes, links as arrows | Flow chart, concept map, component diagram |

A radial or fishbone drawing is the tree drawn another way: new code, but no new structure.
`workspace::canvas` already gives any sheet pan, zoom and fit.

### Bindings

An expert names its outputs as data: a family, and which of its kinds, attributes and links
fill that family's parts.

```rust
pub struct View { pub name: &'static str, pub family: Family }
pub enum Family {
    Outline,
    Table    { rows: &'static [&'static str], columns: &'static [&'static str] },
    Board    { cards: &'static [&'static str], group: &'static str },
    Timeline { rows: &'static [&'static str], start: &'static str, end: &'static str, arrows: &'static str },
    Graph    { arrows: &'static [&'static str] },
}

// One of the Planner's
View { name: "Timeline", family: Family::Timeline {
    rows: &["task", "milestone"], start: "start", end: "due", arrows: "depends_on" } }
```

A new expert needs bindings and no view code. A new family is written once, and every
expert can then bind to it. Exports follow the families: Markdown prints the tree, CSV
prints a table.

### Rules for a view

- **It draws any valid structure.** Replay does not check a method's rules, so a view cannot
  assume them. What it cannot place, such as a task with no date or a date it cannot read,
  it lists apart.
- **It never changes content.** Editing by hand in a view is not in this plan. When it
  comes, a gesture becomes an `Op`, journaled like an expert's.
- **Its own state is not content.** Which view is showing, its sort order and its camera
  are UI state.
- **Tests, not evals.** A view is tested like the reducer. Only experts need evals.

### The mind map

The families draw the generic structure, and the map is a `Session`. A read-only adapter
(themes to nodes, thoughts to nodes that cite themselves, relationships to links) would let
every family draw the map with no change to how the map is stored. It is not in this plan.

## Uploads

| Role | State |
|---|---|
| Material: becomes thoughts | Exists ("Drop to add to the map"). A builder reads it like speech. |
| Grounding: informs the method | Exists as the knowledge base. Reaches experts at step 6. |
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

## Build order

Each step ends with tests and leaves the app working.

| Step | What | Done when |
|---|---|---|
| 1 | Structure and journal: `src/artifact.rs`; the event, `Projection.artifacts` and `SessionView.artifacts` in `src/timeline.rs`; `examples/render_text.rs` prints artifacts. | A journal with artifact events replays to the same artifact. A journal without them opens exactly as before. An invalid event changes nothing. |
| 2 | The loop and the Planner: `src/expert.rs`, `src/expert/planner.rs`; a builder model setting in `CloudConfig`; scripted-model tests; `examples/plan_eval.rs`. | The eval talk becomes a plan that finds the tasks, invents nothing, honours the correction, keeps the hedge, and asks about the missing owner and date. |
| 3 | In the app, on demand: worker, header tool, outline view with sources and questions, undo, left out of the recording (`src/ui/artifact.rs`). | Talk, "Create plan", a plan. Talk more, "Update plan" adds without redoing. Undo takes it back. The map is untouched. |
| 4 | A second and third output, and export: task table, timeline, Markdown, CSV. | One plan is shown three ways and no model was asked again. |
| 5 | Direction: `Guided`, standing guidance, `kept`. | An instruction changes the plan, and a later update leaves what you decided alone. |
| 6 | Grounding: the knowledge base briefs the builder; notes are cited. | A plan built with a filed checklist follows it and says where it did. |
| 7 | The second expert, as a definition only. The process designer is the better test: it leans on links and a graph layout, which the planner barely uses. | Whatever needed new code shows what the definition lacked. Fix the definition. |

Steps 1 to 3 give the first usable artifact.

## Defaults chosen, open to change

| Question | Chosen | Why |
|---|---|---|
| First expert | Planner | It exercises kinds, attributes, dependencies, questions, and several outputs from one structure. |
| What experts read | Everything said, including what the map parked | An aside for the map can be a task for the plan. |
| Artifact views in the recording | Left out for now | The knowledge room's precedent; the edits are journaled regardless. |
| Undo | Per view | A map undo should not take back plan work. |
| Builder model | The steward's, until the eval measures a better one | Models here are chosen by measurement. |

## Later, not in this plan

- Keeping a second artifact live while speaking (needs the pacing generalised).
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
- `turn::call` words its errors as "The map agent…". Give it neutral wording or a name
  before an expert reuses it.
- serde's `rc` feature is off, so `SessionView` cannot serialise an `Arc<Artifact>` as it
  stands. Let the view borrow the artifacts, as it borrows everything else.
- A citation is resolved in this order: a live thought, a parked one, a retired one through
  `replaced_by`, then the words kept in `Projection.source_words` under `thought-{id}`.
  After that it is shown as removed and reported by the checks.
- The builder's model settings follow the others: `TACIT_BUILD_MODEL`, `TACIT_BUILD_EFFORT`.
- A timeline needs nothing new from Rune. The map sheet already places elements with
  `.absolute` and draws with `.line`, `.stroke_path` and `.fill_path`.
- With the second expert, the header's one tool becomes a chooser.
- Dates: the builder's brief carries the day, so "next Friday" can be resolved. The
  attribute holds the day (`2026-12-04`) and the citation keeps the words as said.
