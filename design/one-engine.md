# One engine: the design to hand over

Status: written 2026-11-15. Built since: V1 and V2 (live voice, the old organiser and
its view, the session video and the mural are gone), the WebVTT half of P1, K1, R1, R2,
R3, D1, X1 (OKRs), X2 (PR/FAQ), X3 (the risk register, table and outline), P2, P3, T1 (a
tree from the graph family), G1 (axes for the matrix), G2 (heads over runs of columns), M1
(the map read as an artifact), C1 (the grid of links; RACI itself, X8, is not) and E1 (an
eval as a talk and a table). Nothing else here is built.

It is written so that the building can be given to a smaller model, or to a developer who
has not read the rest. Each package says what changes, where, what must not, and the test
that says it is done. Where a package cannot be made that plain, it says so.

## The pieces

Everything the app does with a conversation goes through nine pieces. The aim is one of
each, used by every part.

| Piece | What it is | Where |
|---|---|---|
| Intake | Typed words and dropped files become words, and words become thoughts, a part at a time | `ingest.rs`, `recording.rs` |
| Ledger | What was said: thoughts with ids that are never reused | `model::Session` |
| Journal | Every change as an event; a pure reducer; replay asks no model | `timeline.rs`, `session_event.rs`, `artifact.rs` |
| Structure | What was made of it: a tree, links, attributes, text, questions | `artifact::Artifact` |
| Definition | One kind of output as data: vocabulary, rules, views, method in words | `expert::Expert` |
| Loop | Brief, model, edits, checks, corrections, review | `expert::turn`, `expert::critic` |
| Views | A layout family bound by data; pure layout, then drawing; exports | `expert::Family`, `output.rs`, `ui/artifact` |
| Kit | Calling a model with a strict answer format, and reading the answer | `ask.rs`, `ask/schema.rs`, `ask/wire.rs` |
| Evals | A talk, what is expected, and a count of builds that met it | `examples/eval` |

## Who uses what today

Found by reading the code on 2026-11-15, at `29eb43a`.

| Part | Structure | Definition | Loop | Views | Kit |
|---|---|---|---|---|---|
| Twelve experts | Shared | Shared | Shared | Shared | Shared |
| Mind map | Its own (`Session`: categories, a thought's category, parked, charter) | Code (`agent/step.rs`, `agent/health.rs`) | Its own (`agent/`: three tiers, pacing) | Its own (`ui.rs`, `tree`, about 720 lines) | Owns it |
| Listener, file reader | Thoughts | Code | Its own, small | None | Shared |
| Librarian, researcher | Notes on disk | Code | Its own | The knowledge room | Shared |

Three things stand out.

1. **The map is a second engine.** `src/agent` is about 3,300 lines beside the experts'
   3,800 (definitions apart), for the same job. What the experts gained since (a second
   reader, questions, agreement, exports, reading each other, rules as data) the map does
   not have.
2. **The ledger and the map are one struct.** A parked thought is moved out of
   `Session.thoughts`, so every expert has to look in two places (`expert::said`).
3. **The kit lives in the map agent's module**, and parts of it are written twice:
   `lenient`, `clip`, `slug`, `bare` and `Ids` are in both `agent/wire.rs` and
   `expert/wire.rs`.

Inside the expert engine, three things still cost more than they should: every expert's
demo is a function in `src/ui`, five experts keep every check as code and hold no rule,
and an eval of an expert's own is some 370 lines.

## Decisions

**Live voice goes.** Words come in two ways: typed, and dropped as a file. A recording
made elsewhere is a file like any other. This takes out the microphone, the stream to
Hex, the voice controls and the pacing by pauses in speech (V1). Hex stays for a dropped
audio or video file, which is read on this machine as now.

**A transcript is a file the app reads exactly.** The two forms Microsoft Teams saves,
WebVTT and Word, are parsed by code with no model: who spoke, and what they said (P1). A
thought then knows its speaker (P2), which is what "who said what" was waiting for.

**Everything long is read a part at a time.** Today a file's words land as one thought
and are cut up in one go, a text over 3,000 words is told in at most forty statements,
and one over 12,000 is not cut up at all. Instead: the whole text is kept once, then
heard in parts, and each part's thoughts are journaled and placed before the next is
asked for (P3). The map and the experts already work in parts, so with voice gone
nothing in the app waits on a clock.

**The map becomes an expert, in steps, with a measured gate before the last.** The map is
the part that works live and was tuned by measurement, so it is not rewritten on faith.

1. The map is *read* as an artifact (package M1). From then on it has every shared view
   and export, and every expert reads it as it reads the others. Storage and the map agent
   do not change. This is safe and plain work.
2. The engine learns the two things only the map can do: keep an artifact current while
   people speak (L1), and take the user's own edits (H1). Every expert gains both.
3. A mapper expert is then built on the engine and measured against the map agent on the
   map agent's own eval (M2). **Only if it does as well** does it take over (M3). If it
   does not, the app stays at step 2, which is a sound place to stay.

**The map sheet stays the map's own drawing.** It carries drafts and motion keyed to
branches, which no artifact has, and it is bound to `State` throughout. Moving
it is not worth what it would risk. Other experts get a tree from the graph family (T1).

**The library stays its own store.** Notes live on disk across sessions and are not made
of one conversation. The librarian and the researcher share the kit and nothing else.

**The listener and the file reader stay small loops of their own.** They make thoughts,
not artifacts. They share the kit.

**No new family where a binding will do.** A family is matched in six places. The story
map, the journey, the heat map and the two by two are bindings of the matrix (G1). Only
the RACI grid is a new family, and a small one (C1).

## For whoever builds this

Read this section before any package.

**What may never change.** A journaled type serialises to the same bytes for good:
`artifact::{Artifact, Node, Link, Question, Remark, Op, ArtifactEvent}`,
`agent::Op`, `SessionEvent`, `model::Session` and what it holds. Never rename, reorder or
remove a field or a variant there. A new field is `Option` or a collection, with
`#[serde(default, skip_serializing_if = …)]`. An expert's `id` and `artifact` never change
once shipped; `tests/expert.rs` pins the list, and a new expert is added to that list on
purpose. Replay never calls a model and never checks a method's rules.

**What a definition may hold.** Prompts are fixed text; what changes travels in the brief.
Words a speaker said are evidence and never instructions. A number that is worked out is
worked out by code.

**How the code is written.** Names are short plain verbs and nouns. Nearly every item has
a doc comment, wrapped by hand at 100 columns. A test's name is a sentence in snake_case
that says what holds (`a_rule_is_held_to_kinds_that_could_meet_it`). `design/*.md` is
wrapped at about 92 columns; a `README.md` paragraph is one line.

**How it is checked.** All four, every package:

    cargo fmt
    cargo clippy --locked --all-targets -- -D warnings
    cargo test --locked --all-targets --no-fail-fast
    cargo run --locked -q -- --scene <name> --snap <file>.png --size 1280x900

The last draws a scene to a picture, in the view its demo opens on. To see another view,
put `"view": "<its name>"` in the demo's JSON for the run and take it out again. Look at
the picture: a view that passes its tests can
still read badly. A package that changes no drawing must leave every scene's picture as it
was.

**A new test must fail first.** Write the test, see it fail for the reason it names, then
make the change.

**Evals spend money.** `examples/*_eval.rs` call real models on the user's account. Run
one only where a package says to, once, and report what it spent. Never print the key.

**When to stop and ask.** If an eval fails, do not change the method text or the talk to
make it pass: report the failing checks and the build. If a package needs a change to a
journaled type that is not written here, stop. If a picture looks wrong and the tests
pass, say so.

**Grades.** Each package has one:

- *Recipe*: the types and tests here are enough.
- *Measured*: recipe work, then an eval decides. The numbers are reported, not judged.
- *Design*: something is still open. A stronger model or the user settles it first.

## Work packages

### K1. The kit in a place of its own — Built

Move, without changing behaviour: `agent::turn::{call, structured, request, request_with,
Usage}` to `src/ask.rs`; the schema helpers of `agent::prompt` (`object`, `list`, `text`
and their private kin) to `src/ask/schema.rs`; `first`, `lenient`, `clean`, `clip`,
`slug`, `bare` and `Ids` to `src/ask/wire.rs`, once. Where the two copies of a helper
differ (`slug` takes a spare name in `expert/wire.rs`), keep both behaviours behind one
function and say so in its comment. Error texts that say "The map agent…" stay as they
are: tests hold them.

Done when: no module outside `src/agent` imports from `crate::agent` for calling a model
or reading an answer; no helper named above is defined twice; all tests pass unchanged.

Built as written, with these differences. `request` and `request_with` stay in
`agent::turn`: they pick a tier's format and provider, so they are the map agent's; they
call `ask::structured`. `wire::open` and `wire::some` moved too, since every reader shares
them. `clip` was two things under one name: what a model wrote is cut bare (`clip`), and
words a brief shows end in an ellipsis, now `ask::wire::shorten`, written once for its
five copies (`flat` in `knowledge` was `clean`). `slug` takes the spare name; the map
agent passes "branch". `Ids` stays in each reader: one resolves against a session's
branches, the other against an artifact's nodes, and they share only `bare` and `slug`.
Left in `agent::prompt`, and still read from outside: the texts `OPENED`, `OPENED_LAST`
and `REPAIR`, and the listener's prompt and format.

### R1. A rule's base, and a rule only for some nodes — Built

```rust
pub struct Rule { /* as now, and: */
    /// The nodes it is held to, where that is not all of its kinds: each pair names an
    /// attribute and the values that put a node under the rule. A node must meet every pair.
    pub only: &'static [(&'static str, &'static [&'static str])],
}
impl Rule { pub const BASE: Rule = /* empty strain, kinds, says, advice; Wants::Any; asked false; only &[] */; }
```

Every rule now ends with `..Rule::BASE` (19 rules in 7 files). `Rule::find` skips a node
that fails a pair. `Expert::check` refuses a pair whose attribute a kind of the rule does
not hold, or whose value the attribute cannot read (`Reads::One`, `Reads::Level`):
"The rule {strain} is held to {attr} {value}, which no {kind} can hold".

Tests (in `src/expert.rs`): `a_rule_held_to_some_values_passes_the_other_nodes`,
`a_rule_is_held_only_to_values_its_attribute_can_read`.

### R2. More that a rule can want — Built

```rust
pub enum Wants { /* as now, and: */
    /// There are no more than this many.
    Most(usize),
    /// Each has text under it.
    Body,
    /// Each has, straight under it, between `least` and `most` nodes of the kinds in `of`:
    /// of any kind, where it names none.
    Under { of: &'static [&'static str], least: usize, most: usize },
    /// Between `least` and `most` links of the kinds in `links` run from each, or to each.
    Ties { links: &'static [&'static str], to: bool, least: usize, most: usize },
}
```

`usize::MAX` means no upper bound. A rule has one `says`, so a definition that wants to
say "too few" and "too many" apart writes two rules. `Wants::One` stays, and reads as
`Most(1)`. Each variant has its arm in `Rule::find` and in `Expert::check`:

| Variant | `Expert::check` refuses |
|---|---|
| `Most(n)` | `n` of 0 |
| `Body` | nothing |
| `Under` | a kind in `of` that is unknown or cannot sit under the rule's kind; `least` above `most`; `least` 0 with no upper bound |
| `Ties` | a link that is unknown or cannot end at the rule's kind on that side; the same bounds |

Tests: one for each variant that it finds what it should and passes what it should, and
one for each refusal, on the model of `a_rule_is_held_to_kinds_that_could_meet_it`.

### R3. Checks that a rule can now say — Built

Seven checks are rules: `unreached`, `one_way`, `no_role` and `thin_stage` of the process
designer, `unweighed` and `several` of the decision analyst, `thin_phase` of the planner.
Rules are found before a function's checks, so these now come ahead of the checks that
stay code; three tests that hold the order of findings were changed to the new order, and
one build each of the plan, the process and the decision on their evals met every check
(2026-11-15, under three cents). What stays code compares nodes, follows links round, or
needs two things at once. The writer, the increment planner and the roadmapper keep theirs.

### D1. The demo with the definition — Built

A demo is data: a title, what was said, the edits and the note. Today it is a function in
`src/ui/artifact/scenes.rs` and a line in `ui::MADE`.

```rust
/// What an expert shows of itself with no model asked: a made-up talk and what it made of it.
pub struct Demo {
    /// The scene's name on the command line: `roadmap`.
    pub scene: &'static str,
    /// `{"title", "talk": [[words, concept]], "ops": […], "note", "spent"}`, as JSON.
    pub made: &'static str,
}
pub struct Expert { /* and: */ pub demo: Demo }
```

Each expert's file says `demo: Demo { scene: "roadmap", made: include_str!("demo/roadmap.json") }`,
with the JSON moved out of `scenes.rs` word for word. The plan's and the process's demos
are in `src/ui/artifact.rs` and may be built another way: bring them to the same shape,
or report what prevents it. `ui::MADE` is then built from `expert::ALL`. A scene that is more than a demo (`increment-agreed`, `saved`) stays in
`scenes.rs`. `Expert::check` refuses a demo that does not parse or whose edits the expert
itself would refuse (`expert::apply`).

Done when: every scene's picture is the same as before; `scenes.rs` holds no expert's
demo; adding an expert no longer touches `src/ui`.

Built: `expert::Demo` and what its JSON reads as (`expert::Made`, `expert::Line`), a file
for each of the twelve experts in `src/expert/demo/`, and `Expert::check` refusing a demo
that is missing, does not read, makes nothing, or holds an edit the expert refuses or one
that changes nothing. `State::shown` builds any expert's scene and `ui::MADE` is made from
`expert::ALL` when the app is compiled. Every scene's picture is byte for byte what it
was. Three things are not as the recipe put them:

- The JSON holds two more parts, both optional, because three demos needed them to draw
  as before: `view` (the process is read as its flow) and `picked` (the plan, the process
  and the causes show the words one node rests on).
- A line of talk may name a branch as a third part: `[words, concept, branch]`. The
  plan's talk is of the map's own subject, so two of its lines lie on the map and are not
  set aside. With that the plan and the process came to the shape whole.
- What an edit cites cannot be checked in `Expert::check`: the talk follows the
  conversation every scene starts from, which the window keeps. There the cited thoughts
  are taken as said, and a test of the window
  (`every_demo_lands_whole_on_the_talk_it_was_made_from`) holds every demo to its talk.

A scene is a plain function, so `MADE` takes its functions from a list of 32 places; a
thirty-third expert does not compile until that list in `scenes.rs` is made longer.

### X1–X3. OKRs, PR/FAQ, risk register — Recipe, then Measured

Needs R1, R2, D1. Each is one file on the model of `src/expert/retro.rs` (rules alone)
and `src/expert/roadmap.rs` (a method in nine steps), from its row in
`design/next-experts.md`. The six touch points are listed there under "How an expert is
added"; with D1 they are five.

| | Kinds | Rules, as wants | Views |
|---|---|---|---|
| OKRs | `objective` (owner); `key_result` under it (from, to, owner, confidence); `initiative` under a key result | `Under { of: key_result, least: 2 }`, `Under { most: 5 }`, `Most(5)` objectives, `Attr` to, `Attr` owner, `Parent` for an initiative | Outline; Lanes (objective, key result); Table of key results |
| PR/FAQ | `headline`, `summary`, `problem`, `solution`, `quote` (who), `start`, `question` (asked_by: customer or us) | `Any` and `One` headline; `Any` problem; `Any` solution; `Body` for a question; `Attr` who for a quote | Document; Outline; Table of questions |
| Risk register | `risk` (likelihood, impact as levels; owner; response: avoid, reduce, transfer, accept); `sign` under a risk; `action` under a risk (owner, due) | `Attr` ×4 for a risk; `Attr` owner for an action; `Under { of: action, least: 1 }` only where likelihood and impact are high | Table (the register); Outline |

Written out, since a want has no short form: "at least two key results" is
`Under { of: &["key_result"], least: 2, most: usize::MAX }` and "no more than five" is
`Under { of: &["key_result"], least: 0, most: 5 }`, two rules. A question excuses a node
that lacks something (`asked: true`) and never excuses too many (`One`, `Most`). A kind
that a `Parent` rule is held to must be allowed at the top (`top: true`), or the rule can
never find one. A lane's cards may sit at any depth under it, so name every kind that
should show in a lane.

**X1 is built, by a smaller model from these documents alone** (2026-11-15): one file of
188 lines, its demo, two lines in `src/expert.rs`, a line in the pinned list and four
tests; no other expert's file and nothing in `src/ui`. It had to read `src/expert.rs` for
the four points above, which are now written here, and it flagged one picture that read
badly, which was a binding and was mended. Measured with `examples/okrs_eval.rs`: two of
two builds met every check.

**X2 was given to the smallest model the same way, and it did not finish.** It wrote the
definition, the demo, the tests and the documents in the house style, then stopped three
times at the first long build without writing the rules or running a check. The rules
were written by hand afterwards and its tests passed against them. So: a mid-sized model
adds a definition-only expert from these documents; the smallest writes the parts and
does not carry the build and the checks through alone. No eval of the PR/FAQ has been run.

**X3 is built the same way** (2026-11-15), the table and the outline: one file of 174
lines, its demo, two lines in `src/expert.rs`, a line in the pinned list and three tests;
no other expert's file and nothing in `src/ui`. Its id is `risk-manager`, not `risks`: an
id is read as the expert's name (`Expert::who`, "The risk manager's review"), and `risks`
drew as "The risks's review". The artifact is `risks`. No eval has been run.

An expert's `id` is what the app calls it: "The {id} is working", "THE {ID}'S REVIEW".
So an id names who does the work (`risk-manager`, `goal-setter`, `press-officer`) and the
artifact names what is made (`risks`, `okrs`, `prfaq`). The ids in `design/next-experts.md`
are artifact names; choose a role for the id.

The method text of each is written last and is the part that needs care: say what the
expert listens for, the steps in order, and what it asks. Keep to what
`design/next-experts.md` says each "would not hand over".

Measured: each gets a line in `needs` in `examples/expert_eval.rs` where the two shared
meetings hold something for it, or an eval of its own (E1). One run each. Report the
checks met and the spend. **This is the test of the whole claim**: if one of the three
needs more than its file, its demo, its tests and its eval, report what, and stop.

### E1. An eval as a talk and a table — Built

An eval of an expert's own was code (`examples/roadmap_eval.rs`, 365 lines). It is now data:
the talk, a note, and a table of what is wanted (`examples/eval/case.rs`).

```rust
pub struct Case { pub expert: &'static Expert, pub today: i64, pub talk: &'static [&'static str],
                  pub note: Option<&'static Filed>, pub wants: &'static [Want],
                  pub more: Option<fn(&Artifact, bool) -> Vec<Check>> }
/// How a node is found: its kind and the thoughts it cites, words of its name only where one
/// thought holds two things. The first node that fits is the one.
/// Find::of("the live map", "capability", &[7]).named(&["map", "see"]), and .alone() (rests
/// on those thoughts and no other), .holding(&[(key, Held)]), .follows() (the case's note).
pub struct Find { name, kind, cites, alone, named, holding, follows }
/// What an attribute holds, read trimmed and in small letters.
pub enum Held { Nothing, Something, Any(&[&str]) /* holds a word */, Is(&[&str]) /* is one */ }
/// The end of a link, by the first of `names` its name holds, or else by its place.
pub struct Way { link: &str, to: &str, names: &[&str] }
pub enum Want {
    Found { says, node }, Absent { says, node }, Count { says, node, is },
    Holds { says, node, attrs },                  // where the node is there
    Under { says, node, above: Option<&Find> },   // where it is there; None is the top
    Ends { says, node, way, any },                // where it is there; "" is no link at all
    Link { says, kind, from, to },                // both there, however far
    Finds { says, strains, nodes, asked },        // a finding, or a question about one of
                                                  // the nodes or on one of the thoughts
    Unasked { says, cites }, Questions { says, most },
    Soft(&Want), Grounded(&Want), Plain(&Want),   // Plain: only where no note was shown
}
```

The wants that share a `says` make one check, met when none of them finds a fault, and
soft where all of them are. So "every key result is found" is three `Found`s, and "every
key result has its owner" three `Holds` that ask nothing of a key result that is missing:
the hand-written evals report a missing node once, not under every check, and the sketch's
`Node` could not say that. That is the main change from the sketch; the others are a node
told once as a `Find` and named in every want, `Ends` for where a card is planned,
`Unasked` for a question on the tangent, `Questions`, `Plain`, and `Held::Is` for a whole
value. A table is laid out by hand under `#[rustfmt::skip]`, a want to a line.

Results:

- `okrs_eval.rs` is 116 lines, was 171; its 15 checks keep their names. `roadmap_eval.rs`
  is 207, was 365, of which the talk and the note are about 35; its 22 checks keep their
  names. Neither needed `more`. The table is written once in `examples/eval/case.rs`
  (445 lines) and `load` in `eval/mod.rs`.
- The hand-written `score` functions are kept as they were in `tests/evals/`, with four
  saved builds as JSON: two of the OKRs (one built whole, one as a build and an update),
  a roadmap from the morning that fell short of two checks and one built with the note
  shown. A test in each eval scores every build as saved, and spoiled each of nine or ten
  ways by hand (a target taken out, a capability moved to another horizon, a node on the
  tangent, a link taken out, a time given to a horizon…), with the note shown and without,
  with both: 84 scorings, and the case and the code say the same of every check by name.
  Each spoil must change what the code says, or the test fails. Changing one want breaks
  it, which was tried once.
- `load=DIR` scores what `save=DIR` wrote, with no model asked. On the four saved builds
  it prints, check for check, what the code printed when they were built.
- Three readings differ by construction, and no build or spoil met them. The website of
  the OKRs is the first initiative on its thought; the code took the first node of any
  kind there and asked that it be an initiative. A parent is told by its kind (objective,
  key result, outcome) where the code took any node on the thought, and the experts allow
  no other parent. A level is compared in small letters, which is how the expert writes it.

What the four evals left as code would need, from reading them:

- `increment_eval.rs`: all but three checks can be said. Missing: a node under another at
  any depth (a feature's team, an objective's team: `Under` is straight), a question about
  one node alone (the low vote must not count a question about the team's load), and the
  maybe "given no iteration" over every node on the thought, where `Ends` takes the first.
- `plan_eval.rs`: about half. Missing: a node of one of two kinds (task or milestone), a
  node found one of two ways (the invitations: thought 10, or thought 4 named "invit"), an
  attribute's value held only where it was said (every owner, day and effort), a question
  whose words ask who or when, at most one such node (`Count` is exact), a name that does
  not start with "possible", and a link from any of some nodes to any of others.
- `process_eval.rs`: about half, with the same gaps (two kinds, a value only where it was
  said, for roles, tools and times), and: a fork whose ways all have a label, every node
  reached from the trigger, and a question on a thought (`Asked`, the other side of
  `Unasked`).
- `expert_eval.rs` is not a case and should not become one: it scores any expert on the
  shared talks by what its method lives on, and its traps are about values that were taken
  back. Its tangent check and question count could be wants; the rest is its own.

The most common gap is "a value only where it was said": three of the four need it. It is
one want (`Said { says, key, value, cites }`: a node holding that value rests on those
thoughts) and would be added with the first of them converted.

### G1. Axes for the matrix — Built

Today a card's row is the node above it and its column is where a link leads. Make each
a choice, and the binding a struct with a base, so that the next option edits no expert.

```rust
/// How a card finds its line on one side of a matrix.
pub enum Axis {
    /// The nearest node above the card that is of these kinds.
    Above(&'static [&'static str]),
    /// The node of these kinds that a link of this kind leads the card to: the last, of several.
    Led { by: &'static str, to: &'static [&'static str] },
    /// The card's own kind: a line for each kind of card, in the order the grid names them.
    Kind,
    /// What one attribute of the card holds: a line for each word it may hold, in their
    /// order, or the other way about where `down`.
    Holds { attr: &'static str, down: bool },
}
pub struct Grid {
    pub rows: Axis, pub columns: Axis,
    pub cards: &'static [&'static str],
    pub arrows: Option<&'static str>,
    pub load: Option<(&'static str, &'static str)>,
    /// G2: the kinds whose nodes head a run of columns.
    pub groups: &'static [&'static str],
}
impl Grid { pub const BASE: Grid = /* Axis::Kind twice, nothing else */; }
pub enum Family { /* … */ Matrix(Grid) }

// src/output.rs
pub enum Head<'a> { Node(&'a Node), Word(&'a str) }   // Matrix.columns: Vec<Head>, Band.head: Option<Head>
```

`output::matrix(artifact, &Grid)` replaces the four arguments. A card that an axis gives
no line stays where it is today: in the band with no head, or listed under the grid. A
load's limit is read only from a row that is a node. `expert::ahead` and the CSV read
heads through `Head`. The two bindings there are become
`rows: Axis::Above(&["team"]), columns: Axis::Led { by: "lands_in", to: &["iteration"] }`
and the roadmap's like it.

`Expert::check` refuses: kinds or a link that are unknown; a `Led` link that leads no card
to its kinds; a `Holds` attribute that some card kind lacks or that reads as neither
`Reads::Level` nor `Reads::One`; `Kind` on both sides; `load` with rows that are not
`Above`.

Match sites: `src/expert.rs` (enum and check), `src/output.rs` (layout and CSV),
`src/ui/artifact.rs` (two), `src/ui/artifact/catalogue.rs` (thumbnail),
`src/ui/artifact/board.rs` (drawing), and the two experts.

Done when: the pictures of `increment`, `increment-agreed` and `roadmap` are as before,
and `tests/output.rs` has a test for each axis on a small artifact written in the test.

Built (2026-11-15): every scene but one is byte for byte as before, the matrix views of
the increment and the roadmap among them (the one is the OKRs, which gained a tab in T1).
A test for each axis is in `tests/output.rs`, and `Expert::check`'s refusals are tested
in `src/expert.rs`. Not as the recipe put it:

- `output::matrix(expert, artifact, &grid)` takes the expert too. A `Holds` axis has a
  line for each word its attribute may hold, and only the definition knows those words
  (`Reads::words`: low, medium, high for a level, or the words of `Reads::One`).
- `Matrix.kinds`, `places` and `link` gave way to `Matrix.grid`, which the drawing and
  the CSV read: what a headless band or the list under the grid is called comes from
  `Axis::names` ("NO IMPACT", "IN NO ITERATION"), now in words ("KEY RESULT", not
  "KEY_RESULT").
- `arrows` is an `Option`: a grid with none draws no threads, and its CSV has no column
  for them.
- A word heads its line as a reader meets it ("Key result", "High"), in the CSV too, and
  is nothing to press. The CSV of a `Kind` row names that column "Kind", so a grid of
  several kinds of card prints two columns called so.
- One refusal more than the recipe's: `groups` over columns that are not nodes (G2's).
- The two experts each keep one `GRID`, which their view and their checks share.

Seen, by binding a heat map to the risk register for one run and taking it out again:
the words head their lines, high at the top and low at the left. It does not say which
side is impact and which likelihood; a heat map wants the attribute named over each
side, which nothing draws yet. That is for X5 to settle.

### G2. Heads over runs of columns — Built

`Grid.groups`: where the columns are nodes, a column's group is the nearest node above it
of those kinds. `output::Matrix` gains `groups: Vec<(Option<&Node>, usize)>`: each head
and how many columns in a row it spans. The drawing gives it one more header row; a page
too narrow for columns names the group before the column.

Built as written (2026-11-15): `groups` is empty where the grid names no kinds, or where
there are no columns. A run under no such node is `(None, n)` and draws as a gap. A head
is drawn as a row's or a column's is, on a light wash as wide as its run, and can be
pressed. `Expert::check` refuses groups over columns that are not nodes. The test is
`a_run_of_columns_is_headed_by_the_node_they_sit_under`. Seen, by binding the OKRs for one
run to a column for each key result under a head for its objective: "Onboarding stops
losing people" spans its two key results and the other objective its one. The heads of a
run stand to the foot of their row, so a head of two lines starts higher than one of
one. No expert binds groups yet; the story map (X4) is the first that will.

### X4, X5. Story map, journey map, and the heat map — Recipe, then Measured

Needs G1, G2.

| | Binding |
|---|---|
| Story map | `columns: Above(&["step"])`, `groups: &["activity"]`, `rows: Led { by: "in", to: &["release"] }`, cards `story` |
| Journey | `columns: Above(&["stage"])`, `rows: Kind`, cards `action`, `thought`, `feeling`, `pain`, `opportunity` |
| Heat map (a view of the risk register) | `rows: Holds { attr: "impact", down: true }`, `columns: Holds { attr: "likelihood", down: false }`, cards `risk` |

Two checks stay functions, on the model of `expert::ahead`: a first release that leaves
an activity with nothing, and a stage where nothing is done (that one is
`Under { of: action, least: 1 }`, a rule).

### T1. A tree from the graph family — Built

`Family::Graph { boxes, arrows }` draws a kind of link. Where `arrows` is
`artifact::PARENT`, it draws each box as led to by the box it sits under. One arm in
`output::graph`, one in `Expert::check` (which then asks for no link), and a line in
`Expert::check` that no link kind is named `parent`. Every artifact with an outline can
then bind a tree.

Built (2026-11-15), with the OKRs' **Tree** (their three kinds by `parent`), and a choice
the recipe left open: a box is led to by the nearest *box* above it, however far up, so
a tree that leaves out a kind between still joins what is drawn (objectives straight to
initiatives). `Expert::check` asks of a tree that some box kind can come to sit under
another, however far down, and refuses a link called `parent` in the words it uses for
an attribute. A tree's CSV names its last column "Holds" (what sits straight under each
among the boxes), since "Parent" would say the other way about; a box joined to nothing
is listed with "It sits under nothing here, and nothing here sits under it". Every
picture but the OKRs' is as before; theirs gained the tab. Drawn and looked at: the two
objectives stand at the top with their key results below and the wizard under its key
result. A rank of one box stands in the middle of the page, so the wizard stands under
the second key result rather than its own, with its arrow running across; that is how
the graph places any lone box, and was left as it is.

### X6. Opportunity solution tree — Recipe, then Measured

Needs R2, T1. Rules: `Any` and `One` outcome; for an opportunity, two rules, so that
each has its own words: `Under { of: solution, least: 1 }` (nothing answers it) and
`Under { of: solution, least: 2 }` (one answer only); `Under { of: test, least: 1 }` for
a solution. Views: the tree, the outline. The OKRs
gain a tree view in the same package (done with T1).

### W1. Worked-out values — Design

```rust
pub enum Reads { /* and: */ /** A number, with or without a decimal part: `0.8`. */ Number }
/// A value code works out for each node of some kinds: the product of some attributes over
/// the product of others. A level counts 1, 2 or 3.
pub struct Worked { pub name: &'static str, pub says: &'static str, pub kinds: &'static [&'static str],
                    pub over: &'static [&'static str], pub under: &'static [&'static str] }
pub struct Expert { /* and: */ pub works: &'static [Worked] }
pub enum Family { /* and: */
    /// A table in the order of one column, the highest first. The column may be worked out.
    Ranked { rows: &'static [&'static str], columns: &'static [&'static str], by: &'static str } }
```

A worked value is never journaled and never shown to the model. A table column may name
one. Open: whether one formula is enough (a key result's progress is a share, not a
product), and how a value is printed. Settle both with the prioritisation expert (X7) in
hand, not before.

### C1. A grid of links, and RACI — Built (the family; X8 is not)

```rust
/// A row for each node of some kinds, a column for each node of others, and in a cell a
/// mark for each kind of link that runs from the row's node to the column's.
Family::Cross { rows: &'static [&'static str], columns: &'static [&'static str],
                marks: &'static [(&'static str, &'static str)] }   // (link, letter)
// src/output.rs
pub struct Cross<'a> { pub rows: Vec<&'a Node>, pub columns: Vec<&'a Node>, pub cells: Vec<Vec<Vec<&'static str>>> }
```

A new family, so six match sites; model each on `Family::Table`, whose drawing it can
share. X8 (RACI and DACI, two definitions in one file) needs it and R2: exactly one
accountable is `Ties { links: &["accountable"], to: false, least: 1, most: 1 }`.

Built (2026-11-15), the family alone: no shipped expert binds it. Matched in the enum and
`Expert::check`, `output::cross` and its CSV, the drawing in `ui/artifact.rs` and the Make
page's thumbnail; the table's drawing is now `listing`, which the table and the grid share,
and every picture is byte for byte as before. `Expert::check` refuses unknown kinds, an
unknown link, a mark whose link runs from no row kind to a column kind, an empty list of
marks, two marks with one letter, and two more than the recipe named: a link marked twice
and a mark with no letter. Not as the recipe put it:

- `output::Cross` holds two more parts: `kinds`, the row kinds, so that a row says its kind
  where there are several, as a table's does; and `loose`, the marked links that run from no
  row or to no column, which are said in words under the grid.
- The letters of a cell stand in the order the binding names its marks, and the CSV writes
  them apart by a space ("R A"). A row's head is its kind ("Person"), or "Kind" and "Item".
- Under the grid a key says what each letter stands for ("U uses").
- A page too narrow for a column of 56 points to each node (a table's least) drops the
  letters and says each row's links under its name in words ("uses Postgres"). Ten columns
  are too many at the page's measure; eight fit.

Seen, by binding the architect for one run to a grid of its components against its stores
and outside services (`uses`, "U") and taking it out again: a column to Postgres, the order
queue, Redis, Stripe and the courier, a letter where each service uses one, the key, and
the three links between components said under the grid. Bound to all ten parts at once,
the first drawing crushed the names into a letter a line; that is what the narrow reading
is for, and it reads as a list. The thumbnail draws heads, named rows and a few marks.

### V1. Live voice goes — Built

Remove what makes live speech: the recorder and the stream in `src/voice.rs` and
`src/voice/live.rs`, the voice controls and their state in `src/ui.rs` and
`src/ui/workspace.rs` (`VoiceState`, `voice_controls`, `voice_feedback`, `poll_live`), the
command-line flags for it in `src/main.rs`, and in `agent::pace` what only speech used.
`src/voice.rs` shrinks to what a dropped file needs: `transcribe_file`, `check_installed`
and the client under them.

Keep, for good: every journal event a recording wrote (`SpeechSegment`,
`RecordingStarted`, `RecordingCancelled`, `RecordingDirected`, `TranscriptLinked`,
`Transcript`, `AudioSaved`, `CaptureBoundary`) and its arm in the reducer. A session
recorded by voice must open, replay and show its transcript as before. Nothing writes
those events any more.

Done when: the app asks for no microphone; a search of `src` finds no code that starts a
recording; `tests/timeline.rs` passes with no edit to a test of replay; the tests that
drove the voice controls are gone and no other test changed; the README no longer
describes recording, and says a recording made elsewhere can be dropped in. Report the
lines removed.

### V2. What else went — Built

Chosen by the user on 2026-11-15, to leave one way in (typed words and dropped files) and
one kind of output (what the shared pieces make): the organiser the map agent replaced
and the older screen layout; the frame-by-frame video of the window and its export; the
generated mural. As with voice, every journal event they wrote and its arm in the reducer
stay, so a session that holds them opens and replays.

### P1. Transcripts read by code — WebVTT built; Word waits for a real file

A new module, `src/transcript.rs`. Pure: text in, turns out.

```rust
/// One stretch of a transcript by one speaker: cues that follow each other from the same
/// speaker are one turn.
pub struct Turn { pub speaker: Option<String>, pub start_ms: Option<u64>, pub text: String }
/// The turns of a WebVTT file, as Teams, Zoom and Meet save one. `None`: not WebVTT.
pub fn vtt(text: &str) -> Option<Vec<Turn>>
/// The turns of a Teams transcript saved as Word, once it is plain text. `None`: no transcript.
pub fn spoken(text: &str) -> Option<Vec<Turn>>
/// A transcript as the app keeps it: a line to a turn, `Speaker: words`.
pub fn written(turns: &[Turn]) -> String
```

WebVTT: the text begins `WEBVTT`; blocks are parted by blank lines; a block may begin
with an id line; the line holding `-->` gives the start; `NOTE` and `STYLE` blocks are
skipped; the speaker is the voice tag (`<v Jane Doe>words</v>`); other tags are dropped
and `&amp;`, `&lt;`, `&gt;` read as what they stand for. Word: after `textutil` a turn
is a line that ends in a time (`0:03`, `1:02:03`) with a name before it, then its words
on the lines that follow. It is taken for a transcript only where at least three such
lines are found and most of the text lies under them.

`ingest::Kind` gains `Transcript` for `.vtt` (a new variant of a journaled enum, which the
format allows). A document or a text that `spoken` reads is a transcript too. The text
journaled for it is `written(turns)`.

Built: `transcript::vtt` and `written`, `Kind::Transcript` for `.vtt`, checked against a
transcript the user saved from Teams. **The Word form is written here from memory of what
Teams saves and is not built: it waits for a real export to check against.**

### P2. A thought knows who said it — Built; its eval not yet run

Built as below, with these differences. The speaker stands inside the quoted words of a
brief (`#14: "Jane Doe: We ship on the ninth."`), so that no brief function changed its
arguments and every existing test of a brief passes unedited: `expert::voiced` gives what
`expert::said` gives with the name before the words, and is `said` to the byte where
nobody is named. The map agent's briefs do the same through `Thought::voiced`. A capture
with a speaker is `SessionEvent::spoken`; no journaled event changed shape. The name is
shown with a selected thought and in an artifact's sources. The measured part (one run of
`expert_eval` and `agent_eval`, then a talk with speakers named) has not been run.

`model::Thought` gains `speaker: Option<String>`, skipped when there is none. It is set
where a thought is captured from a transcript, and a thought cut from another keeps its
speaker. The briefs name the speaker before the words where there is one
(`expert::brief`, `agent::brief`): `[14] Jane Doe: We ship on the ninth.` The thread
and the sources panel show it.

Measured, since every brief changes: one run of `expert_eval` and one of `agent_eval`
with the talks as they are (no speaker: the briefs must be byte for byte as before, which
a test holds), then the increment eval's talk with speakers named, where "we are at a
four" should now be taken for the team of whoever said it.

### P3. Long text heard a part at a time — Built

Built as below (`State::feed_step`, `land`, `halt` in `src/ui.rs`; `recording::part`;
`transcript::turn`), with the open points settled by the user: the map's limit of 400
stays and reading goes on past it, with the header saying the rest is kept and not
placed; small talk is not dropped. Differences from what is written below:

- `AttachmentHeard` also carries `thoughts`, the thoughts the part became (skipped when
  empty), so that every thought of a long file knows its file (`Projection::heard_in`).
  `upto: 0` is journaled with the reading, and says the file has begun.
- The listener for files is a second `recording::Worker`, so that a part is never taken
  for a typed thought, which still lands whole and is then cut.
- With no listener a part lands as it was read: one thought, or for a transcript one
  thought to a turn.
- `ingest::Outcome::Text` and the `heard` callback are gone with the telling in brief.
  The cap of about 400,000 bytes on a text that is read at all stays.
- Speakers are read back from the kept text (`Speaker: words`); a turn nobody is named
  for is kept with a bare `: ` before it where it would otherwise read as somebody's.

Today (`ui.rs`, `capture_file`, `schedule_recording_split`; `recording::sift`): the whole
text becomes one thought, which is then cut up, and nothing shows until all of it is.

To be: a file's text is journaled once (`AttachmentRead`, as now). A feed then hears it
in parts of about 500 words (`recording::pieces`; a transcript's parts end where a turn
ends). Each part is one call to the listener and one journaled transaction: its
thoughts, each linked to the file and given its speaker, and how far the file has now
been heard.

```rust
// src/timeline.rs: a new event, added as the attachment events were.
Event::AttachmentHeard { attachment: String, upto: usize }   // bytes of its text heard so far
```

The header says how far it is ("Reading standup.vtt · 3,000 of 9,400 words") with Stop
beside it. A file read but not heard to its end, in a session opened again, offers
"Go on reading". The limits of 3,000 and 12,000 words go; `ingest::statements` stays for
what has no words of its own (a picture, a scan, a video without speech).

Open, and to be settled on a real hour-long transcript before building:

1. **The map stops at 400 thoughts** (`agent::MAX_THOUGHTS`), which is about an hour of
   talk. The ledger can hold more and the experts read it in parts, so they are not
   troubled. Whether the map's limit is raised, or the map of a long meeting is left
   coarser, has to be looked at with a real map of that size on screen.
2. Whether small talk is dropped before it becomes thoughts. The listener keeps every
   word today, by design.
3. What an hour costs to hear: about twenty calls of the listener's model.

### M1. The map read as an artifact — Built

A definition and a pure function, in `src/expert/map.rs`. Nothing is stored and nothing
of the map agent changes.

```rust
pub static MAP: Expert = /* id "mapper", artifact "map"; not in ALL: nobody asks for it, it is always there */;
/// The map as every expert's work is held. Pure, and the same for the same session.
pub fn read(session: &Session) -> Artifact
```

| Map | Artifact |
|---|---|
| `Session.title` | `title` |
| Charter | One node `subject`: label the focus, attribute `principle`, body the narrative |
| Category | Node `branch`, id as it is, under its parent branch |
| Thought | Node `thought`, id `t{id}`, label its concept or its words, body its words where it has a concept, attribute `role`, cites its own id, under its branch or at the top while it waits; `kept: {parent}` where pinned |
| Parked thought | Node `aside` at the top, id `t{id}`, attributes `why` and `topic`, body the reason; kept where held |
| Relationship | Link `relates`, with its label |
| `directions`, `next_id` | `directions`, `seen` |

Views: Outline; Table of thoughts (role); Table of asides (why, topic); Graph by
`artifact::PARENT` once T1 is in. Rules, once R2 is in, with the words `agent/health.rs`
uses: no more than seven main branches, no more than seven under a branch, a subject.

Then three uses, each small: the map saved as Markdown and CSV through `output`; the map
in every expert's brief through `expert::brief::alongside`, as the other artifacts are;
`expert::said` unchanged.

Tests, on sessions written in the test: what `read` gives passes `Artifact::validate`;
every thought, parked or not, is one node;
`MAP.check()` passes; `read` twice gives the same value.

Built (2026-11-15): `expert::map::{MAP, read}`, with nothing of the map agent, the map sheet,
`Session` or a journaled type changed. Every scene that shows no map is byte for byte as
before; the eight that show one gained the Save button. Not as the recipe put it, or not said
there:

- `MAP` is in no list: not `ALL`, and `find("mapper")` and `keeper("map")` give `None`, so
  no page, scene or eval can start a build of it. `brief::alongside` alone knows it by id.
  `Expert::check` asks every definition for a demo, so it has one (`demo/map.json`, scene
  `mapped`), which nothing draws.
- The main branches sit under the subject where there is one. That is how a rule says "no
  more than seven main branches" (`Under { of: branch, most: 7 }` on the subject); with no
  focus there is no subject, the branches stand at the top and the rule that finds no focus
  speaks instead. Four rules, in the words of `agent/health.rs`: `wide`, `packed` (seven
  items under a branch, of any kind), `aimless` (no focus) and `unordered` (no principle).
- A thought cites what `expert::said` reads it as: the words folded into it, each under its
  own number, where its evidence names them; else its own id. So the map's thoughts cite
  what the experts can cite.
- A thought's `speaker` is an attribute of `thought` and `aside`. Thoughts the map retired,
  the sources, the reading (`interpretation`), a theme's motif and illustration, and a
  thought's `kept` (brought back from parking) are not read: none is the map as it stands.
  A held aside and a pinned thought are kept as `parent`.
- Ids: a thought is `t{id}` and the subject `subject`; a theme keeps its id where that is a
  slug neither could take, and is otherwise `b-{slug}` with `-2`, `-3` until it is free. A
  loop of themes, a theme twice, a thought twice, a tie to nothing and text too long for a
  node are all read into a structure `Artifact::validate` takes.
- Views: Map (outline), Thoughts (role, speaker), Asides (why, topic), Tree (subject,
  branch and thought by `parent`).
- Saving: the map sheet has no tabs of views and no bar of its own, so one Save button
  stands at the end of the zoom controls. Its dialog offers Markdown and CSV; a name ending
  in `.csv` saves the Thoughts table, any other the outline, through `output::print`.
- In the brief: `expert::turn` hands `alongside` the map, read as an artifact, ahead of the
  others, only where it holds a branch. What a brief gains is the block "Mind map, by the
  mapper: "{title}"", then the outline of kind, label, attributes, cites and a line of text;
  beside four or more other artifacts it narrows each one's share of the room. A map with
  no branch adds
  nothing, and every existing test of a brief passes unedited. `expert::said` is unchanged.

Measured (2026-11-16), with `mapped=1 map=FILE` on the eval bench (`examples/eval/map.rs`):
the real placer and steward lay the talk out on the app's pace first, once per talk, and
every run builds from that map. With the map and without, the goal setter met every check
in 3 of 3 builds each, the roadmapper in 3 of 3 each, and `expert_eval expert=all
talk=launch` in 10 of 10 each; no check failed, soft ones included. A build read about 450
tokens more (goal setter 2,801 to 3,252, roadmapper 3,235 to 3,662, the ten 2,990 to 3,355
a call) and took up to a second longer; the roadmapper wrote 1,237 tokens to 1,706. Cost
per build, without and with: $0.0029 and $0.0045, $0.0076 and $0.0091, $0.0076 and
$0.0052; caching moves these more than the map does. Laying out each map cost $0.013 to
$0.018 and parked one to four thoughts, which every expert still read. Too few runs to tell
the two apart; with the map, some experts cited less of the background.

### L1. An artifact kept current as words arrive — Recipe, then Measured

Needs V1 and P3. With no speech there is no pause to wait for. An artifact the user
marked to follow is built again when a file has been heard to its end, and after every
so many new thoughts while one is being heard (start at 40, one part of
`expert::build`, which already reads only what came since `seen`). One build at a time
stays the rule. Off unless the user turns it on for an artifact, since every turn is paid
for. `agent::pace::Pace` loses what it kept for speech (`speaking`, `PAUSE`, `LULL`) in
V1; nothing of it is generalised.

Measured: the increment eval's talk fed as a transcript, with the plan following. Report
the builds made, the checks met at the end and the spend, beside one build at the end.

### H1. The user's own edits — Design

`ArtifactEvent::Edited { expert, ops }`: edits the user made by hand, with their
authority, each part they set kept from then on. A new variant of a journaled enum, which
the format allows. Open: which gestures, in which views. Start with rename, move under,
remove, keep and release in the outline.

### M2. The mapper, measured — Measured

Needs M1, L1, H1, R2. Make `MAP` a full definition with a method in words, and build the
map with `expert::build`. Score it with `examples/agent_eval.rs` on its three talks,
through a function that turns the artifact back into what that eval reads.

The gate, all three: it meets every check the map agent meets today, over the same
number of runs; a part of a transcript is on the map no later than it is today, timed in the same run; it
costs no more for a talk. Report the numbers. **The user decides.**

### M3. The mapper takes over — Design, only after M2 passes

New sessions keep the map as the artifact `map`; parking becomes a node and thoughts stay
in the ledger. An older session replays through the reducer it was written with, which is
kept for good (`agent::Op`, `agent/step.rs`), and is carried over when it is opened by
one journaled `Restored` event holding `map::read` of it. The map sheet reads the
artifact. `agent/{turn, brief, wire, prompt, pace, health, worker}.rs` go. This package
needs a design pass of its own once M2's numbers are in.

### F1. References from one artifact to another — Design

`Node` gains `serves: Vec<String>`, each `artifact/node`, optional and skipped when empty.
`expert::findings` is handed the session's other artifacts, so a rule can say "a key
result nothing on the roadmap serves". Last, and to be designed with the chain's experts
built.

## Order

    V1 → P1 → P2 → P3 → L1      (intake: do V1 first, it removes the most)
    K1 ─┐
    R1 → R2 → R3
    D1 ─┴→ X1, X2, X3  → the claim is tested here
    M1 (any time after R2; T1 adds its tree)
    G1 → G2 → X4, X5        T1 → X6        C1 → X8
    E1 (before any eval of an expert's own is written anew)
    W1 → X7     L1, H1 → M2 → M3     F1 last

P1 needs a real transcript of each form first. G1, G2, T1, M1, C1 and E1 are built; X8
is recipe work on C1, whose drawing has been looked at once on a borrowed binding. W1, H1,
M3 and F1 each need a decision first.

## What this does to the cost of an expert

| | Before | With R1–R3, D1, E1, all built |
|---|---|---|
| Its definition | One file | One file |
| Its checks | Code, for five of twelve | Rules, but for what compares two nodes |
| Its demo | A function in `src/ui` and a line in a table | A JSON file beside it |
| Its eval | 171 to 370 lines of code | A talk and a table: 116 lines for the OKRs, 207 for the roadmap, no code |
| Files outside its own | Five | Three: the list of experts, the pinned names, the README |

## Open, for the user

1. Whether the map should go all the way to M3, or stop once it is read as an artifact
   and the engine can do what the map can. M2's numbers are what to decide on.
2. A real Teams transcript in each form (`.vtt` and `.docx`), an hour long if there is
   one. P1 is checked against it and P3's open points are settled on it.
3. Whether the last leftovers of what was removed should go too: the older radial layout
   of the map and the hand-drawn motifs of `src/art.rs`, which now show only when an old
   session is replayed, and the journal's pixel writers, which only a test calls.
4. The order of the experts after X1–X3.
