# The next experts

Status: written 2026-11-15. Nothing here is built. The engine pieces below are set out as
types and work packages in `design/one-engine.md`, which is the one to build from. It
follows `design/artifacts.md`, which sets out the twelve experts and nine layout families
that are. Ids and artifact names below are proposals: once an expert ships its names are journaled and never change.

## What a team has, and what it lacks

Tacit now carries a team from a conversation to a plan (planner), a program increment
(increment planner), a product roadmap (roadmapper), a process, minutes, a decision, a
SWOT, a lean canvas, a retrospective, a fishbone, an architecture and a brief.

What a product team works with in between is missing. It sets goals, finds what customers
need, chooses among what it could build, slices the work, and says who decides. Eight
experts cover that, and four of them join the roadmap in one chain:

    OKRs → opportunity tree → roadmap → story map → PI plan
    what we are after → what customers need → what people will be able to do
        → what is built first → who delivers it when

The other four stand beside the chain: prioritisation chooses among any of its items, the
risk register asks what could sink them, RACI says who decides, and the PR/FAQ tells the
whole of it to someone outside the room.

## The batch

| Expert | Made of | Read as | Would not hand over | The engine lacks |
|---|---|---|---|---|
| **OKRs** (`okrs`) | objective (owner); key result under it (from, to, owner, confidence); initiative, the work, kept apart under a key result | Outline; lanes, an objective to a lane; table of key results | An objective with fewer than two key results; a key result with no target or no owner; more than five objectives, or five key results under one; an initiative that serves no key result | A rule that wants no more than a number |
| **PR/FAQ, or a one-pager** (`prfaq`) | headline; summary; problem; solution; quote (who said it); how to start; question (asked by a customer or by us) with its answer as text | Document; outline; table of questions | No headline, or two; no problem; no solution; a question with no answer; a quote nobody is named for | A rule that wants text under a node |
| **Pre-mortem and risk register** (`risks`) | risk (likelihood, impact, owner, response: avoid, reduce, transfer or accept); sign, how it would be seen coming; action (owner, due) | Table, the register; outline; a heat map of likelihood against impact | A risk with no owner, no response, or no likelihood and impact; an action nobody owns; a risk that is likely and severe with no action | Nothing for the table. The heat map needs a board placed by attributes |
| **Opportunity solution tree** (`opportunities`) | one outcome (measure); opportunity, a customer's need, under it or under another (heard from); solution under an opportunity; test under a solution (assumes, result) | Outline; the tree, drawn as a tree | No outcome, or two; an opportunity nothing answers; an opportunity with one solution only; a solution with no test | A drawing of the tree as a tree |
| **Prioritisation** (`ranking`) | candidate (reach, impact, confidence, effort) | Table in the order of its score; impact against effort, two by two | A candidate that lacks one of the four; every candidate rated the same; a number nobody said | A value code works out, a table that sorts, a number that is not whole, a board placed by attributes |
| **User story map** (`story-map`) | activity, in order; step under it; story under a step; release; a story is `in` a release | The map: steps across under their activities, releases down, stories where they meet; table by release; outline | A step with no story; a story in no release; a first release that leaves an activity with nothing | A matrix whose column is the card's parent and whose row is a link; heads over groups of columns |
| **Customer journey map** (`journey`) | one persona; stage, in order; under a stage: action, thought, feeling (mood), pain, opportunity | The journey: a stage to a column, a row to each kind; table of pains; outline | No persona, or two; a stage where nothing is done; a pain no opportunity eases | A matrix whose row is the card's kind; a rule that counts what sits under a node by kind |
| **RACI, or DACI** (`responsibilities`) | work, a task or a decision; party, a person or a role; four kinds of link from work to party (responsible, accountable, consulted, informed; or driver, approver, contributor, informed) | The grid: work down, parties across, a letter where a link joins them; table; outline | Work nobody is accountable for, or two are; work nobody does; a party no work names | A matrix whose cells hold links and not cards; a rule that counts links |

Three things hold for all eight, as they do for the twelve:

- Each rests on what was said. A PR/FAQ is the hard case: the form wants a customer's
  voice. A quote is only words somebody said; where nobody spoke one, the expert asks who
  would say what, and writes none.
- Each has one thing only the method text and the second reader can hold it to, because
  it is about wording: a key result worded as work to do, an opportunity worded as a
  solution, a story worded as a task. No rule in code is planned for these.
- A number that is worked out is worked out by code. The model never gives a score.

## What the engine lacks, each built once

Seven pieces. None belongs to one expert.

1. **More that a rule can want.** `Wants` says an attribute, a parent, a number of things
   under a node, a link, at least one, exactly one. It cannot yet say: no more than a
   number; text under the node; a number of things of one kind under it; a number of links;
   or any of these only where an attribute has some value ("likely and severe"). Each is a
   variant, with its line in `Expert::check`. The same step turns the checks still written
   by hand in the writer, the planner and the decision analyst into rules.
2. **Axes for the matrix.** What chooses a card's row is fixed (its parent) and so is what
   chooses its column (a link). Let each be one of four: the parent, a link, the card's
   kind, the value of an attribute. The story map, the journey, the heat map and the two by
   two are then four bindings of one family. A head becomes a node or a word.
3. **Heads over groups of columns**, for the story map's activities over its steps.
4. **Cells that hold links.** A RACI's cell is the kind of link between its row and its
   column, shown as a letter.
5. **The tree drawn as a tree.** The graph family draws links; let it draw parentage. Every
   artifact with an outline then has a tree view, the OKRs among them.
6. **Worked-out values.** A column that code computes from a node's attributes, a table
   that sorts by it, and a reading for a number that is not whole. Prioritisation needs it;
   a key result's progress and a risk's exposure would use it.
7. **References from one artifact to another.** An expert already reads the session's
   other artifacts (ALONGSIDE) and agrees with them in wording. Let a node follow another
   artifact's node, as it follows a note. Then the chain is checked and not only read: a
   key result nothing on the roadmap serves, a capability no story builds.

## Order

By what each costs, cheapest first, with the chain's head in the first step:

| Step | Engine | Experts |
|---|---|---|
| A | Piece 1 | OKRs, PR/FAQ, risk register (table and outline). Three definitions and no layout code. |
| B | Pieces 2 and 3 | User story map, customer journey map; the heat map as one more view of the risk register. |
| C | Piece 5 | Opportunity solution tree; a tree view of the OKRs comes with it. |
| D | Piece 6 | Prioritisation. |
| E | Piece 4 | RACI and DACI, two definitions in one file. |
| F | Piece 7 | The chain, checked from end to end. |

Step A is the test of the claim that an expert is now a file. If one of the three needs
more than its own file and the touch points below, that is the next thing to mend.

## How an expert is added

The roadmapper took six touch points. Since the demo moved in with the definition (D1 in
`design/one-engine.md`) there are five, and none of them is in `src/ui`:

1. `src/expert/<name>.rs`: the definition. Attributes, kinds, links, views, the method in
   words, what a note may give, the rules, and a `checks` function only for what a rule
   cannot say. It ends with `..Expert::BASE`. With it, `src/expert/demo/<artifact>.json`:
   its demo as data, a made-up talk and what the expert made of it, named in the
   definition as `demo: Demo { scene, made: include_str!(…) }`. The talk follows the
   conversation every scene starts from, so its first line is thought 14.
   `Expert::check` refuses a demo that is missing, does not read, or holds an edit the
   expert itself would refuse.
2. `src/expert.rs`: `pub mod <name>;` and a line in `ALL`. Its place there is its place on
   the Make page, and its scene (`--scene <name>`) comes from there too: `ui::MADE` is
   made from `ALL`, and a test draws every view of every demo at every width.
3. `tests/expert.rs`: its id and artifact name in the pinned list, on purpose, and a test
   for each rule and check.
4. An eval. `examples/expert_eval.rs` serves an expert the shared meetings hold something
   for (a line for it in `needs`). Otherwise an eval of its own, which is data (E1): a
   `Case` with the talk, a note where it has one, and a table of `Want`s, on the model of
   `examples/okrs_eval.rs` (116 lines) or `examples/roadmap_eval.rs` (207). Each node the
   talk speaks of is told once as a `Find` (its kind and the thoughts it cites), and each
   want names the check it is part of; the wants that share a name make one check. Where
   a check cannot be said as wants, `more` takes a function for it, and that is a want
   missing: say so. `load=DIR` scores what `save=DIR` wrote without asking a model, so a
   table can be put right against a saved build for nothing.
5. A section in `README.md` and a line in `design/artifacts.md`.

What comes with no code: its card and thumbnail on the Make page, its tab, every view of a
family that exists, Markdown and CSV, the review, the second reader, direction, grounding,
reading the other artifacts, agreement, the journal and replay.

What it cost, for the record:

| | Its file | Other code | Other experts' files edited |
|---|---|---|---|
| Increment planner | 383 lines | A new family, about 500 lines | Ten |
| Roadmapper | 274 lines | A row's name in the matrix reads whole | None |

A new family is the dear part and stays so: it is matched in six places (`Family`,
`Expert::check`, the layout and the export in `src/output.rs`, the drawing and the
thumbnail in `src/ui/artifact`). Pieces 2 to 5 are there so that the next six experts need
bindings and not families.

## What would make the next one cheaper

- **The demo with the definition.** Built. A demo is a talk, edits and a note: data. It
  is kept with the expert's file, the old touch point 3 is gone and `MADE` is made from
  `ALL`.
- **An eval as a talk and a table.** Built (E1 in `design/one-engine.md`): the OKRs and
  the roadmap evals are tables with no code, and say what the code said on every saved
  and spoiled build. Next, the wants the older evals need before they convert: a value
  held only where it was said (owners, days, roles, tools), a node of one of two kinds, a
  node under another at any depth, a question on a thought or in words that ask who or
  when, and a count with a range.
- **Rules for what is still code** (piece 1). Four experts keep no check function today,
  and each check a rule can say takes one more off the list.
- **A definition read from a file.** Once an expert is rules alone it holds no code. With
  owned strings in `Expert`, such a definition can be read at start, and a user can write
  one. Families stay in code.
- **The map on the expert engine.** Still the largest step left, and unchanged by this.
