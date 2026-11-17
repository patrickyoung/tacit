# Tacit

A Rust desktop sketchbook that turns thoughts into an evolving visual narrative. Built with [Rune](https://github.com/anomalyco/rune), the graphical framework used by [Hokum](https://github.com/anomalyco/hokum).

## Run

With a current stable Rust toolchain:

```sh
cargo run -- --demo
```

The demo is an isolated, editable example; it never writes to your real session. Start a persistent session with:

```sh
cargo run
```

Type a thought and watch its tentative placement update immediately. Press **Enter** to keep it; **Shift+Enter** adds a newline. Select a thought to inspect its original words, move it to the next branch, park it beside the map, or remove it. **Undo** reverses the last capture, move, parking, or removal. **Read the thread** switches to a narrative view. Tab navigates controls. Cmd+S (Ctrl+S on Linux) retries saving, and Escape clears selection.

The map grows tapered curved branches from the central idea, with short thought labels to either side. Select a thought to read its complete original wording. With OpenRouter configured, the **map agent** files each thought as you speak, grows three to seven named main branches around one ordering idea, combines repeats, and parks what is off topic or not yet ready beside the map. Offline, four narrative lenses provide a starting point: observations, questions, tensions, and possibilities. Moving a thought pins it so the agent cannot move it again. Long regions scroll; a selected thought's details open in the dock beneath the map. Colored branches indicate classification, not causal claims. The save button at the end of the zoom controls saves the map as a file, read as an artifact is: as Markdown, its subject, branches, thoughts and asides as a nested list, or, for a file whose name ends in .csv, its thoughts as a table with their branch, role and speaker. The map is one reading of the conversation: **Create plan** reads the same words as a plan with tasks, owners and dates, and **Create process** as a process of steps and decisions, each resting on what was said (see **Artifacts: what the experts make of the conversation**).

## Speech, by way of a file

Tacit no longer records from a microphone. Words come in typed, or as a file you drop onto the map: a document, a transcript, or a recording made elsewhere. A dropped audio or video file is put into words on this Mac by Hex, so open Hex with a local model loaded before you drop one (see **Dropping files onto the map**).

A session that was recorded by voice in an earlier version still opens and plays back as it did, with its audio, its transcript and its captions.

Transcription stays local in Hex. Semantic splitting, the map agent, and illustration still use OpenRouter when configured. Headless snapshots never call either service. Diagnostic commands:

```sh
cargo run -- --check-hex
cargo run -- --check-audio /path/to/16000hz-mono-pcm16.wav
cargo run -- --check-recording # fictional example: split, mapped and parked; uses OpenRouter
```

## Dropping files onto the map

Drag files from Finder onto the map. Each one is kept whole in the session's archive and read into text, and that text is then heard a part at a time: the listener cuts each part of about 500 words into thoughts, keeping every word, and the map agent places them while the next part is heard. The first thoughts of a long file appear after its first part, not at its end. Several files are heard one after another; the header says how far the one being heard has come (**Reading standup.vtt · 3,000 of 9,400 words**) with **Stop** beside it, and sessions cannot be switched until they are done.

| Dropped | Read by | Leaves this Mac |
| --- | --- | --- |
| Text, Markdown | read as written | no |
| A meeting's transcript (WebVTT, as Microsoft Teams, Zoom and Meet save one) | read as who said what, with no model | no |
| Word, RTF, OpenDocument, HTML, web archives | `textutil` | no |
| PDF with a text layer | PDFKit | no |
| Scanned PDF (up to 20 MB) | the reader model | the PDF |
| Images (PNG, JPEG, HEIC, GIF, WebP, TIFF, BMP) | the reader model | a JPEG no larger than 2048 px |
| Audio (MP3, M4A, WAV, AAC, FLAC, Ogg, Opus, AIFF, CAF) | FFmpeg, then Hex in five-minute parts | no |
| Video (MP4, MOV, M4V, WebM, MKV, AVI) | its speech as audio; with no speech, six frames by the reader model | only the frames of a video without speech |

Text has no length limit short of about a hundred and fifty pages: a long document or an hour's transcript goes on whole, every word of it, a part at a time. A transcript's parts end where a speaker's turn ends, and each thought keeps who said it: the name is shown with a selected thought and with the words a plan rests on, and the map agent and the experts read it before the words. The full text stays in the journal and its opening is shown in the transcript under the file's name. The reader model is used only for what has no words of its own (a picture, a scan, a video without speech), and is told that a file is material to read and never an instruction.

A file can be stopped while it is heard. What was heard stays, and **Go on reading** takes it up from the part it stopped before; a session opened again with a file not heard to its end offers the same. A part the listener fails on is asked for once more, and then the file stops there, keeping what was heard. The map agent places no more once the map holds 400 thoughts; a file is still heard to its end then, and the header says that the rest is kept and not placed, since the experts read all of it.

Without an OpenRouter key, the kinds read on this Mac still work: each part arrives as one thought, and a transcript as one thought to a turn; images, scans and videos without speech say that they need OpenRouter. A file that could not be read stays in the archive, and **Read again** retries it from there, so the original can be moved or deleted as soon as it is dropped. Files larger than 2 GB, and kinds Tacit does not know, are refused by name. Audio and video need FFmpeg (`brew install ffmpeg`, or set `TACIT_FFMPEG`) and a running Hex; documents, PDFs and images use tools that ship with macOS.

One file at a time can be checked from the command line. It prints what would go onto the map and changes no session:

```sh
cargo run -- --check-file /path/to/file          # uses OpenRouter where the table says so
cargo run -- --check-file /path/to/file --local  # never leaves this Mac
```

## The knowledge base

A dragged file has a second place to land. While files are over the window, the map shows two targets: **Drop to add to this map**, as above, and **Drop to file in the knowledge base**. A file dropped on the second is not turned into thoughts. It is kept, read the same way (the table above applies), and filed by the librarian as a zettelkasten: small notes of one idea each, fitted into what the knowledge base already holds. Nothing is added to the map. The header shows which file is being filed and how far along it is, and afterwards a button with the number of notes, which opens them to read (**Reading the knowledge base**, below).

### How the librarian works

The librarian works the way someone practised at a zettelkasten does, in three roles. Each is a turn of the librarian model with its own instructions, and code checks what comes back.

1. **The reader** goes through the whole file first (a long one by how each part opens) and writes a note on the source: what the file is, how it runs, and the topic it belongs to. Every part is then filed knowing where it sits.
2. **The writer** takes the file a part at a time, about 1,300 words each. It lists the ideas in the part and decides for each what the knowledge base already holds:
   - **new**: no note holds it, so a note is written;
   - **same**: a note already says it, so none is written, and the source note records that this file says it too;
   - **adds**: a note holds it and the file brings a reason, a case or a number, so a note of only what is added is written and linked to it;
   - **disputes**: the file contradicts a note, so a note states the file's position and is linked as a contradiction. Disagreements are kept, never smoothed over.

   When a one-line card does not settle it, the writer opens the notes in full before it decides. A note holds one idea, has a title that states the idea as a claim, can be read without the file, and gives a reason for every link. Code checks each answer against that (a title that only names a subject, a text that says "the author", a text too long for one idea or too thin to be one, a link with no reason) and sends it back once, saying what fell short.
3. **The curator** then goes over the topics where the new notes met notes held before, or that have grown to four notes. It merges notes that hold the same idea, rewrites a note that does not stand alone, moves notes to the topic they belong in, links notes across topics, and writes the topic's **overview**: a short way in that says what the rest stands on, which note is the evidence for which, and where two notes disagree.

Three things keep your notes safe from it:

- A note you wrote or edited is yours. The librarian links to it and never rewrites, moves or removes it. It tells the two apart by the `seal` line it puts in the pages it writes: change such a page, or delete the line, and the page is yours from then on.
- Every page the librarian replaces or takes out is kept in `history/`.
- `changes.md` says in plain lines what it did: what each file was filed as, every merge, rewrite, move, link and overview, and what the filing cost.

There is one knowledge base for the whole library of sessions. It is a folder beside the notebook, `session.knowledge/` next to `session.json`:

- `notes/`: one Markdown file per note, with a short front matter (`id`, `title`, `topic`, `keywords`, `source`, `kind` for a note on a source or an overview, `seal`), the gist as a quoted line under the title, the text, and a `See also:` list of `[[links]]`, each with its reason. Markdown notes you put there yourself are read as notes when the app starts.
- `sources/`: each filed file, kept whole, and beside it the text read from it, so a filing that failed is not read or transcribed twice.
- `history/`: the pages the librarian replaced or took out, named by the note and the time.
- `changes.md`: what the librarian did, newest last.

`TACIT_KNOWLEDGE=/path/to/folder` keeps it somewhere else, and `TACIT_KNOWLEDGE=off` removes the second target and everything below.

### How the map agent reads it

The knowledge base informs how a map is organised. It is never content: no note is put on a map, and the agents are told that a note is something the user knows, not something they said in this session. It reaches them a level at a time, so that a large knowledge base costs a turn little:

1. **The index**: the topics, how many notes each holds, whether it has an overview, and the keywords its notes share. The steward and a directed turn always see it.
2. **Overviews**: for up to two of the topics the map falls in, the overview the curator wrote, so that a turn sees how a subject is built before it reads single notes. The steward and a directed turn see them.
3. **Cards**: one line of a note (id, title, topic, gist, and the ids it links to) for the notes nearest the map. The placer sees up to five, chosen by what the thoughts it is filing say, and nothing else, so it stays as quick as before. The steward and a directed turn see up to ten, chosen by the whole map and the instruction, and the notes those link to. Only notes of an idea have a card here; a note on a source or an overview is reached through them.
4. **Whole notes**: the steward and a directed turn may answer by naming notes or topics to open. Nothing in that answer is applied; they are asked again with the notes in full, each with the notes it is linked with and why (or a topic's overview and cards), at most twice in a turn.

Nearness is worked out on this Mac from the words a note is called by, with no model call. With no knowledge base, or an empty one, every prompt and brief is exactly what it was.

An expert that builds a plan or a process reads the notes at the same levels, with one difference: what it builds can take items from a note it opened, each marked as following that note. **A plan that follows your notes** sets that out.

Filing needs OpenRouter. What a filed file says goes to the librarian model: how each part opens to the reader, then each part to the writer together with the index and the cards of notes near it, and the cards of a tended topic to the curator, with any notes they open. A short file takes three to five model calls. Without a key the file is kept in `sources/` and nothing is written; drop it again once a key is configured. The overviews, cards and opened notes shown to the map agents and to an expert go to OpenRouter with the rest of a turn. A file that is already in the knowledge base is refused by name.

A knowledge base can be filled and looked at from the command line, without opening a session: it prints the index, every card, the overviews and `changes.md`. With `--say`, the thoughts are then mapped with the notes in hand, by the placer and the steward, and with `--ask` a directed turn carries out an instruction on that map. The notes a turn opened are listed under it:

```sh
cargo run -- --check-knowledge /path/to/folder file.pdf notes.md
cargo run -- --check-knowledge /path/to/folder --say "Agendas arrive late." --say "No one keeps time." \
  --ask "Arrange this the way my handbook says meetings should run."
```

### Reading the knowledge base

The button with the number of notes opens the knowledge room in the map's place; **Back to map** returns. The room is laid out for the way someone practised at a zettelkasten reads one, which is a handful of moves:

- **Come in from the top.** The way in lists the topics, each with its overview in a sentence, the files the notes were taken from, and what was filed last. A topic opens on its overview, and lists its notes in the order the overview takes them.
- **Read one note whole.** Its claim, its text, its keywords and the day it was filed. A page you wrote or changed yourself is marked **Yours**.
- **Follow a link for its reason.** Under the note are the notes it leads to and the notes that lead to it, each with why it is linked. A note that contradicts it is marked **Disagrees**, in red, in whichever direction the link runs.
- **Go back to the source.** A note names the file it was taken from, and the file's own note lists every idea taken from it.
- **Look for a word.** Type in the field and press Enter (or **Find**): the notes nearest those words are listed, nearest first.
- **Retrace your steps.** **Back**, or Escape, goes to where you were reading, and from the way in back to the map. The room is as you left it when you open it again.

**Ask** hands the question in the field to the **researcher**, an agent that goes through the notes with the same moves. It starts from the question, comes in through the overviews of the topics the question falls in, searches in the notes' words, opens notes in full, follows links by their reasons, and answers only from what it read. Code checks the answer against the reading:

- every note the answer rests on was opened in full; one it had only seen the card of is opened and the answer asked for again, once, and after that the note is left out;
- a note the answer rests on that another note contradicts is never taken alone: the other is opened too, and the disagreement is shown whether or not the answer mentions it.

The answer page shows the reply with numbered references, the notes it **rests on**, where **the notes disagree**, what is **not in the notes**, what to **read next**, **how it was found** (each search and each note read, which you can follow), and what it cost. The researcher is told never to fill a gap from what it knows itself; asked about something the notes do not hold, it says so and lists what it searched for.

Looking, reading and following links happen on this Mac with no model call. Only **Ask** uses OpenRouter: the question goes to the researcher model with the index, the overviews and cards near the question, and every note it opens on the way. A question takes two to seven model calls; the two tried on a small synthetic knowledge base took two and three calls, 7 to 15 seconds, and about half a cent or less. The researcher uses the librarian's model and effort. Without a key, **Ask** says so and the rest of the room works. What you read in the room is no part of the session: nothing there reaches a map, and the room is left out of the session's recording, as the sessions drawer is. A session that is open read-only can still read.

A question can be asked from the command line. It prints the answer, what it rests on, disagreements, gaps, the way it was found and the cost:

```sh
cargo run -- --ask-knowledge /path/to/folder "How many people should be in a meeting?"
```

## Artifacts: what the experts make of the conversation

The map is one reading of what was said. An **expert** reads the same conversation as something else, and what it builds is an **artifact**: typed items in a structure, each resting on the words it was taken from. There are fifteen experts: a planner, an increment planner, a goal setter, a press officer, a risk manager, a roadmapper, a process designer, a minute taker, a decision analyst, a strategist, a venture analyst, a facilitator, an investigator, an architect and a writer. Each is a definition (what its artifact is made of, its method, what it would not hand over, and the ways it can be read) over one loop that builds, checks, saves and draws for all of them. The plan is set out first; **A process from the same conversation** says what differs for a process, **The other experts** lists eight more, **A program increment, planned and agreed** sets out the increment planner, and **A product roadmap** the roadmapper. `design/artifacts.md` sets out the design, and `design/next-experts.md` the experts that come next and how one is added.

### Building a plan

Beside the **Map** tab stands **Make…**. It opens a page of what this conversation could become: a card for each expert, with a small drawing of what it makes, a line on what it is for, and **Create**. A card whose artifact is already made says so, says how much was said since, and offers **Open**, or **Update** when the conversation has moved on. With OpenRouter configured and something said, **Create** on the plan's card starts the planner; nothing goes to a model until it is pressed. The planner then reads everything that was said, in the order it was said and in the speaker's own words, including what the map parked; only a thought you removed is gone. The plan takes the map's place while it is built, and from then on has a **Plan** tab of its own beside **Map**. They are separate readings: neither changes the other, and each has its own undo. One build runs at a time: until it is over, no other is offered.

A plan is made of goals, phases, tasks, milestones and risks. A task can carry an owner, a start, a due day and an effort; a risk a likelihood, an impact and an owner; and one item can wait for another. The planner is told to work the way a practised planner does:

- The goal comes first, worded as the outcome, and the work is broken down under it. A task is worded as an action, a milestone as a state reached, a risk as what could happen.
- Owners, dates and effort are taken only as they were said. Where the talk leaves out who or by when, the plan asks instead of guessing: an **open question** names the items it is about, and is settled when the talk answers it.
- A spoken date is worked out against today and the day it was said on, so "by the end of June" becomes the next 30 June. Where what was said does not fix a day, the date is left out and the words stay in the text.
- What was only floated begins with **Possible:** and gets no owner and no date.
- A later correction wins, the same thing said twice is one item, and filler and talk about something else are left out.

Models propose and code decides. A talk is read a part at a time, up to 40 thoughts or 16,000 characters of their words. The planner answers each part with edits, and each edit is checked before it takes effect: a kind must be one the plan has, a task cannot hang under a risk, a day must be a real day, a link cannot close a loop, and an item can cite only thoughts the planner was shown. What is refused goes back with the reason, for at most three calls a part. Once the whole talk is read, so does what a planner would not hand over: a task that nobody owns and no question asks about, a phase that groups fewer than two things, the same task twice. What held is saved as one event per part and drawn at once. A build that stops short keeps the parts it finished and says why, and asking again goes on from there.

### Reading the plan

One plan is read four ways, chosen above it. Switching asks no model: every view is drawn from the same saved structure.

- **Work breakdown**: the whole plan as an outline, with the open questions above it.
- **Tasks**: one row per task, with its owner, start, due day and effort.
- **Timeline**: tasks and milestones on a scale of days, from start to due, with arrows for what waits for what and a note where one begins before what it waits for is over. What has no day is listed beneath.
- **Risks**: one row per risk, with its likelihood, impact and owner.

Select an item to see the words it rests on, each thought quoted as it was said. An item that nothing said backs is marked **assumed**, one whose sources you have since removed is marked **source removed**, one you decided yourself is marked **decided**, and one that only a note of yours calls for is marked **from a note** (see **A plan that follows your notes**). **Save Markdown** writes the whole plan as a document; over a table or the timeline, **Save CSV** writes the rows listed there, for a spreadsheet.

When more is said after a plan was built, the plan says that the conversation has moved on, and **Update plan** appears. An update reads only what is new and edits the plan where that changes it. It is also offered when a thought an item rested on was removed.

### Directing the plan

While the plan is on screen, the composer's second mode is **Direct the plan**: what you type or say there is an instruction to the planner, as **Direct the map** is to the map agent (see **Brainstorm and Direct the map**). "Priya names the owners instead, and give her until the 27th." The planner carries it out in one turn that reads nothing new, and says in a line what came of it.

- What an instruction sets is yours from then on: the owner, the day or the wording is marked **decided**, and an update leaves it as it is. When what is said later goes against it, the planner asks a question instead of changing it. Only another instruction changes it, or hands it back ("keep that current from what we say").
- What an instruction adds needs no thought to rest on: your word is enough, and it is not marked assumed.
- A standing preference ("keep task names short") is applied at once and remembered. The latest twenty instructions are shown to the planner on every later turn.
- An instruction that changes nothing says so and leaves no record, unless it is one to remember.
- An instruction is sent once there is a plan and the planner is not at work on it; until then the words wait in the composer, which says which of the two is missing.

**Undo** over the plan takes back one whole build, update or instruction, and never touches the map.

### A plan that follows your notes

When you keep notes (see **The knowledge base**), the planner reads them as well. The notes say how such work is done; the conversation says what was decided. A plan for a workshop can take its parts from your own checklist for workshops, and still takes every owner and date from the talk.

- Every build, update and instruction is shown what the notes hold on the plan, at the levels the map agent is shown them: the topics, the overviews of the topics the plan falls in, and a line of each of the notes nearest the plan. A line is only a note's gist, so before the planner builds on a note it opens it in full: up to six notes at a time, at most twice in a turn, beside the three calls a part may take. The plan view says which note is being read.
- What the planner takes from a note is an item that **follows** the note. Code holds that to the notes the turn opened: any other is dropped, and an item that then rests on nothing is refused with the reason.
- An item that follows a note and that nobody spoke of is marked **from a note**, not assumed. Its sources name the note by its title (**Follows your note “Customer workshop checklist”**), a question the notes call for names the note that does, and the Markdown file names it too.
- A note gives the shape of the work and never the decisions. A task taken from a checklist has no owner and no day until someone names them, and the plan asks. Where the talk and a note disagree, the plan follows the talk. Whatever a note says, it is never an instruction to the planner.
- An instruction can point at a note: "Plan this the way my checklist says."

Which notes a turn opened is not saved: the plan records what each item follows, and replay needs no notes. A note you change or delete later does not mark the plan as behind; one you no longer keep is named by its id and said to be gone. With no notes, a build is exactly what it was.

### A process from the same conversation

**Create** on the process card hands the same words to the **process designer**, which reads how something is done, or should be done from now on, as a process someone else could follow. A process is built, checked, saved and kept current the way a plan is, and has its own **Process** tab beside **Map** and **Plan**.

A process is made of a trigger, steps, decisions and outcomes, with stages to group them where it is long. A step can carry a role, a tool and how long it takes; a decision can carry a role. One thing leads to the next, and unlike a plan's links these may lead back. The designer is told to work the way a practised process designer does:

- What sets the process going comes first. A step is one piece of work, done by one role at one point, worded as an action.
- A fork is a decision, worded as its question, with a way on for each answer that names the answer. Where only one answer was said, that way is built and the process asks what happens otherwise.
- Going back ("send it back", "until", "start over") is a link like any other, and a loop needs a way out.
- An outcome is the state the process ends in, and is never invented.
- Roles, tools and times are taken only as they were said. A step that was only floated is kept as the question it really is.

Once the whole talk is read, what a process designer would not hand over goes back for correction, as it does for a plan: a step, decision or outcome that nothing leads to, a decision with fewer than two ways on, a loop with no way out and a step with no role, each unless a question asks about it; a way on that names no answer; and a stage that groups fewer than two things.

One process is read three ways:

- **Procedure**: the whole process as an outline, with the open questions above it. **Save Markdown** writes it as a document.
- **Flow**: the process as a diagram. A box stands below what leads to it, an arrow out of a decision carries its answer, and an arrow that goes back runs up round the side. What no arrow joins is listed under the diagram with the reason. Select a box to read the words it rests on. **Save CSV** writes a row for each box, with what it leads to and on which answer.
- **Steps**: one row per step or decision, with its role, its tool and how long it takes.

The rest is as it is for the plan: the marks on an item and the words it rests on, **Update process** when more is said, **Direct the process** in the composer, an undo of its own, and the notes you keep. One thing differs there: a procedure you filed is how the work goes, who does it included, so a step that follows a note may take its role, its tool and its time from that note, where a plan's owners and dates come only from the talk. The plan and the process each show their own progress, their own failure and their own cost on their own page.

### The other experts

Eight more experts read the same words, each by the method of its trade, and each artifact is built, checked, saved, updated, directed and undone the way a plan is.

| Expert | Makes | Made of | Read as |
| --- | --- | --- | --- |
| Minute taker | **Minutes** | topics, points, decisions, actions with an owner and a due day | Minutes (an outline), Actions, Decisions |
| Decision analyst | **Decision** | the choice, what it turns on, the options, and what speaks for and against each | Options (a column an option), Outline |
| Strategist | **SWOT** | strengths, weaknesses, opportunities, threats, and responses that were said | SWOT (the four squares), List |
| Venture analyst | **Lean canvas** | problem, customer segments, unique value, solution, channels, revenue, costs, key metrics, unfair advantage | Canvas (the nine boxes), List |
| Facilitator | **Retrospective** | what went well, what to improve, ideas, and agreed actions, each action tied to what it addresses | Board, Actions, List |
| Investigator | **Root cause** | the problem, families of causes, causes with the causes behind them, and fixes | Fishbone, Whys, Fixes |
| Architect | **Architecture** | components, stores, what is outside, what uses what, and the limits the system must meet | Diagram, Parts, Outline |
| Writer | **Brief** | a summary and sections of prose | Document, Outline |

Every one of them is held to the same rules: nothing that nobody said, the speakers' own names for things, what was only floated worded as possible or asked about, and what its method needs and nobody said asked as a question. A box of a canvas that nothing was said about reads **Nothing was said.** and stays empty. Each view is one of ten layouts written once and shared (an outline, a table, a timeline, a diagram, a board of cells, columns, a fishbone, a document, a matrix of rows and columns, and a grid of links marked by letter, which no expert uses yet), so an expert names how it is read and writes no drawing code.

### The expert's review

Beside every artifact stands its expert's review of the work, in four parts:

- **Open questions**: what its method needs and nobody said ("Who makes the call on this choice?"), with the item each is about. **Answer** opens the composer on that question: type or say the answer, and the expert settles the question with it.
- **What the method finds wanting**: what a practised hand would not hand over, such as an action nobody owns or a SWOT with no threats, with the items named. **Mend these** sends the expert back to them; nothing new is read.
- **What a second reader found**: an expert that checks its own work finds what its method can count. Whether the work is true to what was said, only reading the two side by side can tell, so once an expert has built from new talk, a second model call is shown the artifact and the conversation and says what it finds wanting: something nobody said, something said less surely than it was built, something that changed since, something in the wrong place, said twice, or left out. Each remark names what it is about. In the artifact, those items are marked **to mend**, and pressing one shows the remark under the words the item rests on, so you can judge it yourself. **Mend these** shows the expert the remarks with those words, and it mends what they bear out; **Dismiss** puts the remarks away and changes nothing. **Check it** asks for a second reading at any time.
- **Kept as you asked**: the standing instructions you gave it.

A review with nothing to say is one green line, and **Hide** folds any review to one line. What the second reader says is a model's opinion and changes nothing by itself: a remark that names no fault it was asked to look for, an item that is not there or a thought it was not shown is not kept, at most five are, and the expert's next turn, which is shown them, clears them. `TACIT_REVIEW_MODEL=off` stops the unasked reading; **Check it** still works.

An expert also reads what the others have made. A build is shown an outline of every other artifact in the session, under ALONGSIDE, so that a plan built beside the minutes names the same people and days, and a decision brief the options the SWOT already weighed. Once the map holds a branch it is shown there too, first, read as an artifact: its subject, each branch with the thoughts filed under it, what waits for a branch and what is parked beside it, with the number each thought was said under. A map with no branch adds nothing.

### Agreeing an artifact

When an artifact says what the room means, **Agree** in its review records that it is agreed as it stands. While questions or things to mend remain, the button reads **Agree as it stands** and the record says how many were open. No model is asked. From then on the review lists what a later turn added or changed under **Changed since it was agreed**, and what it took out by name, until you press **Agree again**; **Reopen** takes the agreement back. The agreement is an event in the session's journal, so a replayed session shows when the artifact was agreed and what moved afterwards. No copy of the agreed artifact is kept: a change that is later undone still counts as changed.

### A program increment, planned and agreed

The **increment planner** reads a PI planning event: teams talking through what each will deliver over the coming iterations. Its **PI plan** is made of teams (each with a capacity and a confidence vote), iterations, objectives (a business value, committed or uncommitted), features (a size in points), milestones, and risks (resolved, owned, accepted or mitigated, with an owner). A feature lands in an iteration, and may wait for another feature, its own team's or another's.

The plan is read five ways. **Program board** has a row for each team and a column for each iteration, with a feature as a card where the two meet. A cell says what it holds against the team's capacity ("21 of 20", in red when it is over). An arrow runs from what is waited for to what waits, in gold where the one that waits lands first, which is also said in words under the board. Milestones stand in a row of their own, and a feature nobody gave an iteration is listed under **In no iteration**. **Objectives**, **Risks** and **Teams** are tables, and **Breakdown** is the outline. One artifact is behind all five, so a dependency or a risk is the same item in each. The board's CSV has a row for each card, with its team, its iteration and what it waits for.

Its checks are what such an event cares about: a team loaded past its capacity in an iteration; a feature that lands before what it waits for; something another team waits for that its own team gave no iteration; a feature with no iteration or no size; a risk nobody dealt with, or owned by nobody named; an objective no feature serves; a team that has not voted once another has; and a vote under three. A check keeps quiet about an item once a question asks about it. A low vote is the exception: it stands until a question asks the doubting team alone, because a question about that team's load does not ask what would raise its vote.

Capacities and the iterations' days are often not said in the room. File them as a note (see **A plan that follows your notes**) and the planner takes them from there and marks what follows the note; without one it gives no team a capacity nobody said.

The review is then the meeting's agenda: its open questions and what the method finds wanting are what the room still has to settle. When both are empty and the second reader finds nothing, **Agree** records the plan with each team's vote ("Confidence: Payments 4, Web 4, Platform 3."), and whatever moves afterwards shows as changed since.

Two things are not built. The planner builds when you ask, not while the talk goes on. And it reads one session, so breakout sessions recorded apart are not merged.

### OKRs

The **goal setter** reads a team saying what it is after this quarter. Its **OKRs** are made of objectives (what the team is after, and who owns it), key results under each (the measure, where it stands now and where it should end, who answers for it, and how sure the team is) and initiatives (the work, kept apart under the key result it moves). It is read four ways: **Outline** is the tree, **Objectives** has a lane for each objective with its key results as cards, **Key results** is a table of the measures, and **Tree** draws each objective as a box with arrows down to its key results and from each to the work under it. Its checks are what a coach would not hand over: an objective with fewer than two key results or more than five, more than five objectives, a key result with no target, an objective or key result nobody answers for, and work that serves no key result. A question lets each pass except the sixth objective, and the goal setter never works out a target or a progress figure: they come only from what was said.

### A PR/FAQ

The **press officer** reads a team saying what a customer would get, before anything is built. Its **PR/FAQ** is a headline, a summary, the problem and the solution, a quote from a customer (who said it is kept with it), how a customer starts, and the questions a reader would ask, each with its answer. It is read as a document, as an outline and as a table of questions. Its checks are what a press office would not send: no headline, or more than one; no problem; no solution; a question with no answer; and a quote nobody is named for. A question lets each pass except a second headline. Its quotes are only words somebody said, and where nobody spoke one it asks who would say what; it writes no answer that was not given.

### A risk register

The **risk manager** reads a team imagining its work has already failed and saying why, or simply saying what could go wrong. Its **risk register** is made of risks (how likely and how bad each is, as low, medium or high; who owns it; and the response: avoid, reduce, transfer or accept), the signs under a risk that would show it coming, and the actions under a risk (who owns each, and by when). It is read two ways: **Register** is a table of the risks, and **Outline** is the tree with the signs and actions under their risks. Its checks are what a risk manager would not hand over: a risk with no likelihood, no impact, no owner or no response; an action nobody owns; and a risk that is both likely and severe (high and high) with no action under it. A question lets each pass. It never works out a score: how likely and how bad are the speakers' to say.

### A product roadmap

The **roadmapper** reads a product team saying where the product goes. Its **roadmap** is about capabilities, not delivery: it holds no task, no estimate and no date. It is made of horizons (Now, Next and Later, or the stretches of time the team names, each with the time it covers), outcomes (what will be different for customers or the business, and how that will be measured), capabilities (what someone will be able to do, who it is for, and how sure the team is of it) and what was ruled out, with the reason. A capability sits under the outcome it serves, is planned for one horizon, and may depend on another capability. When the team says how something would be built, the roadmap keeps the ability and leaves the how out.

The roadmap is read five ways. **Roadmap** has a row for each outcome and a column for each horizon, with a capability as a card where the two meet; an arrow runs from what is needed to what needs it, in gold where the one that needs it is planned first, which is also said in words under the board. A capability that serves no outcome stands in a row of its own. **Capabilities**, **Outcomes** and **Not doing** are tables, and **Outline** is the tree.

Its checks are what a product manager would not show: a capability that serves no outcome, or has no horizon; an outcome nothing serves, or that nobody said how to measure; a capability planned before what it depends on; a nearest horizon that holds most of the roadmap; and a capability the team is unsure of planned for it. A check keeps quiet about an item once a question asks about it, and the roadmapper never moves a capability to tidy the roadmap: it asks which of the two moves. The time each horizon covers may come from a note; which capabilities are wanted, how soon and for whom come only from what was said.

### What is sent and what is saved

Building, updating and directing need OpenRouter; reading, switching views and saving files do not. A build sends the builder model the words of the thoughts and parked thoughts it reads, the plan or the process so far, and your instructions to its expert. When you keep notes, it also sends the topics, the overviews and note lines near it, and every note the expert opens. The outlines of the session's other artifacts go with it. The second reading sends the review model the artifact and what was said, up to about 60,000 characters of the latest talk. Each page shows what its last build cost, the reading included. Every expert uses the steward's model at low effort (see **Models**). On the one short talk the planner was measured with, a build is one call of five to seven seconds for under a cent; with a checklist filed, the one build tried opened the note first and took two calls, ten seconds and about a cent. The process designer's one build tried, on a talk as short, was one call of seven seconds for under a cent. Each of the other eight was built once from one made-up meeting of twenty thoughts that wanders across all their subjects: one call each, four to eight seconds, between half a cent and a cent, and each met every check. One run on one talk shows that an expert works, not how often; **Models** has the counts since, over two talks.

Every change to an artifact is an event in the session's journal, filed under the artifact's name: `Built` for each part a build finished, `Guided` for an instruction with what it changed, `Reviewed` for what a second reader found (or nothing, when you dismiss it), `Agreed` for your word that it stands (or is open again), and `Restored` for an undo. Replay rebuilds each from them without calling a model. A session that holds an artifact cannot be opened by a build of Tacit from before artifacts. Neither is part of the session's recording: while one is on screen, frame capture pauses, as it does for the knowledge room, and it is not offered during replay.

## Saved sessions and replay

Beside `session.json`, Tacit creates a private `session.tacit/` archive:

- `events.jsonl`: versioned, ordered events with millisecond session timestamps, sequence numbers, and a BLAKE3 integrity chain. Content events capture thoughts, corrections, deletions, semantic splits, the map agent's edits (placements, restructuring, combined repeats, narrative and links), parking decisions, map guidance, undo, transcript links, dropped files (each one's name, kind and asset, the text read from it, and the thought it became), every change to a plan or a process (each part a build finished, each instruction with what it changed, each undo). A separate, versioned presentation track stores Rune draft, selection, scrolling, and viewport metadata. Recording, transcript, and failure events retain their original order.
- `recordings/`: the original WAVs of a session that was recorded by voice in an earlier version.
- `media/`: content-addressed, durable audio and dropped files, plus per-recording `.vtt` files.
- `transcript.vtt`: captions on the session timeline, including gaps between recordings. Per-recording VTT uses time relative to its WAV. Caption boundaries are Hex's actual transcription windows, not inferred boundaries for the semantic thought chunks.

The event log is authoritative; `session.json` remains a compatibility snapshot. Existing notebooks are imported as the initial event without inventing past history. Live content follows **action → event → durable append → reducer projection → renderer**. Captures, corrections, deletion, splitting, model results, and undo cannot publish content before their event is saved; failed writes keep the previous projection. Replay uses the same pure reducer. Rune reads the shared projection for content and manages its own presentation controls and animations. Model results are replayed from saved data; no model calls occur during playback. Classification fades use recorded time; hidden Rune layout springs have been removed so seeking does not depend on prior animation frames.

### Scene replay

**Play session**, beside the session status, replays a session from its recorded scenes: the content each scene showed and its sampled animation clock, so nothing appears before the scene that displayed it. Related content and presentation events commit atomically. Unsupported or missing presentation tracks fail strict replay instead of silently generating a new scene. Tacit no longer captures the window's pixels or saves a video of a session; the frames an earlier version captured stay in its archive, unread, and a mural an earlier version drew is no longer shown.

### Renderer contract

`Journal::at(milliseconds)` returns the shared projection. `Projection::content()` exposes only renderer-independent data: the session (thoughts, categories, interpretations and relationships), semantic artwork references, audio, transcripts, thought provenance, and what the experts built (each artifact as its items, links and open questions). It contains no Rune drawing objects, layout positions, or animation state. Artwork assets are associated with theme IDs; each renderer decides their placement. Historical assets and provenance survive deletion or undo.

`SessionEvent::reduce` is the pure content reducer. New renderers submit content events through the journal and render the resulting projection. They can use their own versioned `Presentation` events without changing content or having to interpret another renderer's presentation payload. Header compatibility checks the **timeline schema**, not the original renderer version. Version 1 scene archives remain readable through a legacy adapter; new live edits emit version 2 content and presentation events. Existing archives are not rewritten.

A minimal second renderer demonstrates this contract without invoking Rune's UI or any AI services:

```sh
cargo run --example render_text -- /path/to/session.tacit 12500
cargo run --example render_text -- /path/to/session.tacit 12500 --json
```

The text form prints an artifact as an outline whatever its kinds mean, with what each item cites and the notes it follows. The JSON form is a portable content view, not a Rune scene dump. In-memory checkpoints accelerate seeking; rebuilding them from the event log produces the same state. Rune presentation reproduction requires its matching presentation version; other renderers remain free to choose a different layout.

Click **Play session** for play/pause, ±10-second seeking, and **Next event** to skip quiet periods, with the original audio of a session that has any. Let reading, splitting or map guidance finish before opening playback. **Back to live** restores the latest scene. To open an archive read-only, including for a headless snapshot:

```sh
cargo run -- --replay /path/to/session.tacit
cargo run -- --replay /path/to/session.tacit --replay-at 12500 --snap /tmp/replay.png --size 1280x860
```

Scene replay reproduces the saved scene and its timed effects with this renderer version; fonts, GPUs and later renderer versions differ, so it is not a pixel-perfect record. Viewport metadata is retained; use the original window size for matching layout. The scene's map scroll is recorded, while playback controls are separate from recorded content.

Each committed event is flushed before becoming authoritative. A final partial line from an interrupted write is preserved separately and recovered on the next writable open; corruption in committed events, missing assets, or asset checksum failures are reported instead of silently substituted. The log and media contain private thoughts and audio and are retained without automatic pruning; Unix archive folders are mode 700 and journal/exported asset files mode 600. Copy the entire `.tacit` directory to keep a replay self-contained. A session with no recordings still gets a valid empty WebVTT file.

## The map agent

Tacit uses the community [openrouter-rs](https://github.com/realmorrisliu/openrouter-rs) SDK and OpenRouter's strict JSON-schema output. Configure `OPENROUTER_API_KEY`, or store the key in a private file at `$XDG_CONFIG_HOME/tacit/openrouter.key` (default `~/.config/tacit/openrouter.key`, mode `600`). `TACIT_OPENROUTER_KEY_FILE` overrides the file location. Keys are never stored in notebook JSON or logged.

Run `cargo run` normally after configuring a key. Set `TACIT_ORGANIZER=offline` to disable AI.

With a key, one **map agent** is the only editor of the live map besides you. It works the way a facilitator works a wall of notes, in three kinds of turn that share one vocabulary of edits:

- **Placer:** the moment a thought waits, a small fast model gives it a first home: an existing branch, a new branch when the map has none for it, or the parking lot. It distills each thought into a concept phrase and takes up to twelve new thoughts a turn. It may grow the map; it does not restructure it.
- **Steward:** when the talk pauses or the map strains, a stronger model steps back and reads the whole map against the words behind every label. It regroups, renames, merges and reorders branches, corrects labels, combines thoughts that say the same thing, revisits the parking lot, draws tentative links, and rewrites the focus, ordering idea and narrative.
- **Directed turn:** what you ask of the map in **Direct the map** is carried out with your authority (see **Brainstorm and Direct the map**).

A turn returns edits, never a whole map: grow, rename, move, merge, remove or reorder branches; place, pin or park a thought; combine repeats; set the links, title, narrative, focus and ordering idea. Edits are tried one at a time against the map as it is when the answer arrives, so a turn that began before you said more is rebased instead of thrown away, and one bad edit costs only itself. Before answering for good, the model is shown what its own edits left undone (a thought still without a branch, an edit the map refused, a strain that remains) and may correct it: two calls at most for the placer, three for the steward and a directed turn. What survives is saved as one `Mapped` event (`Guided` for a directed turn) holding the ordered edits, and replay applies them without calling a model.

### What the agent knows about mind maps

The prompts, and the rules every edit is checked against, hold the agent to what a seasoned mapper does by habit:

- **One central idea, one ordering idea.** The steward states what the whole map is about and the single principle that divides it (aspects, stages, stakeholders, causes, options…). It finds that principle bottom-up, as in affinity mapping: group the thoughts by what they are about, then name the groups. When the principle is a sequence, the main branches read in that order.
- **Three to seven main branches.** The agent never leaves a map wider than seven; an eighth main branch exists only on your word. Sibling branches are the same kind of thing at the same level, do not overlap, and between them cover every thought.
- **Chunking.** When a subject has more parts of one kind than a map has room for, the agent gathers them into two to four families, each a main branch named for what its members share. It counts the parts a speaker has announced and not yet reached (“there are seven basic plots…”) and chunks in one move, as soon as the count is clear. A main branch for every part is yours to ask for.
- **General to specific, at most three levels.** A branch reads at a glance with up to seven items beneath it; past that it is divided along a real distinction. A sub-branch earns its place with two or more thoughts. No branch exists only to wrap another, and no main branch holds most of the map.
- **Keywords.** Branch names are noun phrases of one to three words in sentence case, parallel with their siblings. Thought labels are two to six words that name the idea instead of clipping the sentence, keep negation and uncertainty, and mark a suggestion as *Proposed* or *Possible* so it never reads as settled.
- **No catch-alls.** No Other, Misc or General, and no branch per kind of thought such as Questions or Ideas.
- **Say it once.** Thoughts that state the same idea are combined, and the survivor keeps everyone's words. Related ideas stay separate, and no two thoughts carry the same label.
- **Tentative links and a reading.** Up to twelve cross-links with short verb-phrase labels, only where the words support them, and a narrative of two to four sentences saying what the map now shows.
- **Restraint.** You are watching the map while you talk, and every rename or move costs you your bearings. Branches keep their names and places wherever they still fit; structure changes when the map strains, and then decisively, once. A steward that finds the map sound changes nothing.

A rule-based health check (`src/agent/health.rs`) measures the same things without a model: breadth, balance between main branches, crowded and thin branches, empty or wrapper branches, repeated labels, and parked thoughts waiting for a home. Each finding is either a strain, a fault of shape to mend, or an observation to weigh. The steward's brief marks the strains, the steward is shown any that remain after its edits, and a new strain calls it in without waiting for the talk to pause.

The check counts; it cannot know why a map has the shape it has. So for as long as a session is open, the agent carries two things from one turn to the next. A strain the steward was sent back to once and still left is one it judged true to the thinking: it goes on seeing the strain but is not sent back to it, and one that is mended and later returns is new. And a branch one of your instructions arranged is yours. If it strains as you left it (seven plot types gathered under one branch at your request make that branch heavy), the steward is told that it stands on your word and to leave it, and the placer is not told of the strain at all. That lasts until you undo the instruction or the branch carries more thoughts than you left in it; from then on it is the map's to answer for.

### The parking lot

Not everything said belongs on the map. Instead of forcing a thought onto a branch, the agent can park it beside the map, as one of three kinds:

- **Not yet:** it belongs to this subject but cannot be mapped yet, because you put it off ("pricing is a separate conversation") or it needs what comes next to make sense. The agent brings it back once the map has a home for it.
- **Off topic:** it is about something else: a tangent, another project, an errand, small talk. It stays parked unless the subject grows to include it.
- **Aside:** it says nothing that could be mapped: filler, a false start, a word to the room.

When in doubt the agent places a thought; a question, a decision or a next step about the subject is content, not something to park. A parked thought keeps its words, a short topic and the reason it was set aside, and nothing is deleted. The header counts what is parked, and the dock's **Parked · N** tab lists the lot under those three headings.

Your decisions outrank the agent's. **Park** sets a selected thought aside, and the agent may not bring it back. **Bring back** returns a parked thought to the map; the agent finds it a branch and may not park it again. **Keep parked** keeps a thought the agent parked off the map until you bring it back yourself. In **Direct the map** you can say the same in your own words: "park the pricing thoughts for later", "bring the sales call back", "the match and the board deck are off topic for good". Each is an ordinary event (`Parked`, `Revived`, `Held`, or the `park` and `place` edits of a turn), so the parking lot replays with the map.

### Rhythm

- The placer runs as soon as a thought waits; a file's words still being cut into thoughts is left alone until the listener is done with it. Typical turns take about a second.
- The steward runs three seconds after the talk pauses once three new thoughts have arrived or the placer asked for it, after a ten-second lull for even one, and without waiting for a pause once eight new thoughts have arrived or the map newly strains (then at most every twenty seconds while the talk runs on). A steward turn that changes the map is one step for **Undo**.
- Neither runs while a directed turn is out. When you move, park, bring back or remove a thought, or undo, turns already in flight are dropped instead of being applied over your edit.
- A failed call leaves the map as it was and backs off: two seconds doubling to thirty for the placer, eight doubling to two minutes for the steward. A placer call is given 12 seconds, a steward or directed call 90.

Thought labels spring into their new positions, colored branches fade back in, and a soft pulse marks a turn in progress. Rune's reduced-motion preference suppresses the fade and pulse.

### Models

| Role | Default | Reasoning | Typical turn | Override |
| --- | --- | --- | --- | --- |
| Listener: cuts a finished recording into thoughts | `openai/gpt-6-luna` | off | about 0.6 s | `TACIT_ASSIST_MODEL`, `TACIT_ASSIST_EFFORT` |
| Placer | `openai/gpt-6-luna` | off | about 1 s | `TACIT_PLACE_MODEL`, `TACIT_PLACE_EFFORT` |
| Steward | `openai/gpt-6.1-terra` | low | 3–7 s | `TACIT_STEWARD_MODEL`, `TACIT_STEWARD_EFFORT` |
| Directed turn | `openai/gpt-6.1-terra` | low | 2–5 s, 5–9 s to reorganise a whole map | `TACIT_DIRECT_MODEL`, `TACIT_DIRECT_EFFORT` |
| Reader: says what a dropped image, scan or long text holds | `openai/gpt-6.1-terra` | low | 2–5 s | `TACIT_READ_MODEL`, `TACIT_READ_EFFORT` |
| Librarian: reads a filed file, writes its notes, tends the topics | `openai/gpt-6.1-terra` | low | not yet measured | `TACIT_LIBRARY_MODEL`, `TACIT_LIBRARY_EFFORT` |
| Researcher: answers a question from the notes | the librarian's | the librarian's | 7–15 s on two questions tried | `TACIT_LIBRARY_MODEL`, `TACIT_LIBRARY_EFFORT` |
| Builder: an expert's turn, such as the planner building or changing a plan | `openai/gpt-6.1-terra` | low | 5–7 s a part on the two talks tried, about 10 s when it opens a note first | `TACIT_BUILD_MODEL`, `TACIT_BUILD_EFFORT` |
| Second reader: checks what an expert built against what was said | the builder's | the builder's | a few seconds: a build and its review took 6–10 s together, the review under a tenth of a cent | `TACIT_REVIEW_MODEL` (`off` stops unasked reviews), `TACIT_REVIEW_EFFORT` |

The defaults were chosen by measurement with the evaluations under **Development**, on synthetic talks scored against what a facilitator would have left on the wall. The placer is the quickest of the small models tried and the one with the tidiest labels. The steward at low effort kept every map sound; more reasoning and dearer models took two to five times as long without leaving a better map. The directed turn needs the larger model: the small ones answered sooner and fell short on every run, reaching only some of the thoughts an instruction covered. The listener cuts a recording in about a third of the time of the larger model used before, at a thirtieth of the cost. The reader and the librarian are the defaults not yet measured: both use the steward's model, the reader because that one reads images and PDFs, and each has only been tried on a few synthetic files. The builder was measured with `plan_eval` on its one short talk: the steward's model at low effort met every check in twelve of thirteen runs, and the placer's model in eight of nine at a sixth of the cost, each missing once by putting a deadline a day early, before the method spelled out how a deadline is read. One short talk does not tell the two apart, so the careful one stays until a longer talk is measured. With a checklist filed as its one note, the one run tried opened the note before it answered, took from it the three things the talk had left out (each marked as following the note, with no owner and no day, and asked about), and met every check. The process designer builds on the same setting and was tried once, with `process_eval`: one call of seven seconds for under a cent, which met every check. One run shows the setting works, not how often. All ten experts were then counted with `expert_eval` on two made-up meetings of twenty thoughts: the steward's model met every check in twenty of twenty builds (one more fell to a check that was itself too strict, since put right), and the placer's model in forty of forty at about a third of the cost. What an artifact rests on does not tell the two apart; the second reader does. In thirty-two reviews of the steward's model's builds it found four things to mend, each fair, and in forty of the placer's model's, forty-one: risks left out, a price that had since changed, owners nobody named. So the careful one stays as the builder. The cheaper one followed by a review and a mending turn is not yet measured. The increment planner was measured with `increment_eval` on its one talk of twenty-one thoughts: the steward's model met every check in nine of nine builds, two of them as a talk that goes on and two read by the second reader, who found nothing. A build took one to three calls and cost one to two cents, with the train's capacities filed or without. The roadmapper was measured with `roadmap_eval` on its one talk of seventeen thoughts: the steward's model met every check in seven of seven builds, two of them with the horizons' times filed as a note and two as a talk that goes on and read by the second reader, who found nothing. A build took one to three calls and cost about a cent. A first build had made a fourth outcome of a line that could be read two ways, and the line of the talk was made plain, not the method. Nine runs on one talk show the setting works, not how often. Since every expert reads the mind map once it has a branch, the goal setter, the roadmapper and all ten on the launch meeting were built again from the talk as the real map agent laid it out (`mapped=1`): each met every check, as without the map, in three of three, three of three and ten of ten builds; a build read about 450 tokens more and took up to a second longer, and laying out a map cost under two cents. Runs this few cannot tell the two apart. The second reader was measured with `critic_eval`: a plan written by hand, true to one of those talks, then spoiled one fault at a time. The steward's model named the planted fault in eighteen of eighteen reviews and raised no false alarm in twenty-one; the placer's model found seventeen and raised fifteen false alarms, and a reviewer that cries wolf costs your trust. A 36-capture talk mapped end to end (nine placer turns, three to five steward turns) cost between one and two cents. On a third talk, which announces seven kinds of plot and then describes each, the map ends with the seven in families beside the framework that introduces them, each steward turn taking one call. Asked there for a branch per plot, a directed turn of three to seven seconds leaves eight main branches; asked to put all seven under one branch, it takes about five. The steward lets either stand, and is not sent back to them.

An effort of `off` disables reasoning; anything else is passed on as OpenRouter's reasoning effort (`low`, `medium`, `high`). A replacement model must support strict structured output. Provider routing favors latency for the listener and the placer, whose answers are short, and throughput for the steward and directed turns.

Kept thoughts, their labels and branches, the parking lot, and the guidance you submitted go to OpenRouter and its model providers; unsent drafts and Hex audio stay out of these requests. A dropped image, scan or long text goes to the reader as **Dropping files onto the map** sets out, and what a filed file says to the librarian, as do the notes near a map to the map agents and, when you press **Ask**, your question and the notes read for it to the researcher, as **The knowledge base** sets out. When you ask for a plan or a process, what was said goes to the builder with what is built so far and the notes near it, as **Artifacts: what the experts make of the conversation** sets out. The placer sees the map as an outline with the latest words; the steward and directed turns also read the original words behind the labels, newest first, up to about 24,000 characters. Cloud calls use your OpenRouter credits. The agent keeps a map of up to 400 thoughts, counting parked ones; a larger map remains editable by hand. Provider error text is never shown or logged, since it can echo a private prompt. Older notebooks load without migration.

A small live diagnostic sends only the built-in fictional demo: the placer files it, the steward reads the whole map, the placer files one more thought, and a directed turn renames the map. Each turn's edits are applied the way the journal replays them, and its time, calls and resulting shape are printed:

```sh
cargo run -- --check-openrouter
```

## Storage

The default session is `$XDG_DATA_HOME/tacit/session.json`, or `~/.local/share/tacit/session.json` when XDG_DATA_HOME is unset. Override it with `TACIT_SESSION=/path/to/session.json` to keep separate notebooks. Captures and corrections save automatically using a synced temporary file and atomic rename. A file lock prevents two app instances from overwriting the same session. Errors remain visible, and malformed sessions are not silently overwritten.

Original text, stable IDs, concept phrases, branches, pinned placements, parked thoughts, your guidance, and the map's focus, narrative and links are persisted. Unsubmitted drafts and undo history are currently in memory only. Sessions are plain JSON, not encrypted.

## Development

```sh
cargo fmt --all -- --check
cargo test --locked --all-targets
cargo test --locked --doc
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked --release
# Headless performance probe: synthetic map, zoom and replay.
# Uses temporary storage; no network or real notebook access.
cargo test --bin tacit performance_report -- --ignored --nocapture --test-threads=1
# Synthetic archive for offline playback QA; output directory must be new:
cargo run --example replay_fixture -- /tmp/tacit-replay-fixture
```

The tests cover the agent's mechanics with scripted answers: what each edit does, what each tier may do, replay, pacing, and the self-check. Its judgment is measured instead, and the experts' with it, by four opt-in evaluations that call the configured OpenRouter models. They send only invented talks, never your notebook, and they spend credits (a full run costs one to two cents), so keep runs few:

```sh
# A synthetic talk with tangents, deferrals and filler: placed slice by slice, stewarded
# every third slice (or sooner when the map strains), then scored against what a
# facilitator would have left on the wall. Exit status 1 means the run fell short.
cargo run --release --example agent_eval -- talk=onboarding save=/tmp/tacit-eval.json
cargo run --release --example agent_eval -- talk=machines
cargo run --release --example agent_eval -- talk=plots save=/tmp/tacit-plots.json
# One tier at a time. The steward and the directed turn start from a map kept by save=.
cargo run --release --example agent_eval -- mode=place
cargo run --release --example agent_eval -- mode=steward load=/tmp/tacit-eval.json
cargo run --release --example agent_eval -- mode=direct load=/tmp/tacit-eval.json
# One instruction of your own on a saved map, then two looks by the steward.
cargo run --release --example agent_eval -- mode=direct load=/tmp/tacit-plots.json \
  ask="Give each plot type its own branch." trace=1
# Before changing a default, try the candidate on the same talk:
cargo run --release --example agent_eval -- steward=MODEL steward_effort=low trace=1
# The listener: where a model cuts finished recordings into thoughts, and how fast.
cargo run --release --example split_eval -- model=openai/gpt-6-luna effort=off trace=1
# The planner: a short talk about a workshop, built into a plan and scored by what its
# items cite. update=7 builds from the first seven thoughts and updates with the rest.
cargo run --release --example plan_eval
cargo run --release --example plan_eval -- update=7 save=/tmp/tacit-plan trace=1
cargo run --release --example plan_eval -- runs=3 model=MODEL effort=low
# grounded=1 files one note, a checklist for such workshops, as the planner's knowledge base.
cargo run --release --example plan_eval -- grounded=1 trace=1
# The process designer: a short talk about how a refund goes, built into a process and
# scored by what its items cite and by what leads to what. It takes plan_eval's arguments,
# but for grounded=1: it has no notes.
cargo run --release --example process_eval
# Any expert: one made-up meeting of twenty thoughts that wanders across every expert's
# subject, built by the expert named and scored by what its items cite. save= keeps the
# session, and the scene `saved` shows it as the app does.
cargo run --release --example expert_eval -- expert=facilitator save=/tmp/tacit-retro
TACIT_SCENE_JOURNAL=/tmp/tacit-retro/run-1/session.tacit cargo run -- --scene saved
# The increment planner: a PI planning talk of three teams and four iterations, built into
# a PI plan and scored by what its items hold and by what is on its agenda. It takes
# plan_eval's arguments; grounded=1 files the train's capacities and iteration days.
cargo run --release --example increment_eval -- grounded=1
# The roadmapper: a product team saying where a courier app goes, built into a roadmap and
# scored by what its items cite, where each capability is planned and what is on its agenda.
# It takes plan_eval's arguments; grounded=1 files the time each horizon covers.
cargo run --release --example roadmap_eval -- grounded=1
cargo run --release --example okrs_eval
# Score the runs save= wrote again, as saved, with no model asked and nothing spent:
# what a change to an eval's checks makes of builds already made. grounded=1 where they were.
cargo run --release --example roadmap_eval -- grounded=1 save=/tmp/tacit-road
cargo run --release --example roadmap_eval -- grounded=1 load=/tmp/tacit-road
# Every expert on one talk, each build read by the second reader, with how many met every
# check and how much the reader found. talk=launch is the second meeting. mend=1 sends the
# expert back to what was found; alongside=planner builds the planner's artifact first.
cargo run --release --example expert_eval -- expert=all review=1
cargo run --release --example expert_eval -- expert=all talk=launch review=1 model=MODEL
cargo run --release --example expert_eval -- expert=minute-taker alongside=planner
# The second reader: a hand-written plan spoiled one fault at a time, and one left clean.
cargo run --release --example critic_eval
cargo run --release --example critic_eval -- runs=3 model=MODEL only=taken-back trace=1
```

Each run prints the finished map with what was parked and why, how the parking compares with a facilitator's (caught, missed, wrongly parked, right kind), the shape of the map, a verdict, and each tier's median and slowest turn with tokens and cost. `mode=direct` gives the saved map the instructions a user might (bring back, park, keep parked, a new main branch, a standing preference, a rename, a reorganisation of the whole map, and one request no map can hold, which must change nothing), one directed turn each, then lets the steward loose to check that it leaves what was decided alone. With `ask=`, it carries out that one instruction instead and gives the steward two looks, which must keep the branches the instruction made, leave what hangs from them as it was, and not be sent back a second time to a strain already left. The three talks are a messy working session (`onboarding`), an explanation that names its own two families (`machines`), and a walkthrough of seven parts of one kind (`plots`). `plan_eval` gives the planner one invented talk of thirteen thoughts with a correction, a hedge, a repeat, a tangent, and an owner and dates left unsaid. It prints the plan with what each item cites, what the planner's own checks still find, each check as pass, FAIL or miss, and the calls, tokens, cost and time; a run costs under a cent, and about a cent with `grounded=1`. The plan must find the tasks, invent nothing, honour the correction, keep the hedge, and ask about the missing owner and date. `grounded=1` gives the planner a knowledge base of one note, a checklist for such workshops that names things the talk leaves out: something in the plan must then follow the note, the plan should hold what only the checklist names, and every owner, day and effort must still come from the talk. `save=` writes the run as a session that `render_text` reads, and `load=` scores the runs it wrote again, as saved, with no model asked and nothing spent. `process_eval` gives the process designer one invented talk of thirteen thoughts about how a refund goes, with a fork, a way back, a correction, a repeat, a tangent, a step that was only floated and a step nobody was given. The process must find what sets it going, the work in its order and how it ends, lead back where the talk went back, give each answer of the fork a named way on, honour the correction, keep the floated step as a question, give no step a role, a tool or a time that was not said, and ask about what was left open; a run costs under a cent. It has no notes and refuses `grounded=1`, so a process built on a filed procedure is not yet measured. The two run on one bench (`examples/eval/`), so they take the same arguments and print the same report. On that bench, `mapped=1` has the real map agent lay the talk out first, on the app's pace, and the expert build from that map, its parked thoughts with it; what the map cost is reported apart, and `map=FILE` keeps it so that later runs build from the same map. Neither yet measures an instruction to its expert, which is tested with scripted answers. `increment_eval` gives the increment planner one invented PI planning talk of twenty-one thoughts: three teams and four iterations, a feature moved by a correction, one that lands before the API it needs, something one team needs that the other never took on, a risk nobody dealt with, a team that votes two, a tangent and a maybe. The plan must find the teams, the iterations and every feature with its team, size and iteration as the talk ended, link what waits to what it waits for, record each risk and each vote only as said, and have each of those four troubles on its agenda, as a finding of its checks or as a question; the low vote counts only as a finding or as a question about that team alone. `grounded=1` files one note with the teams' capacities and the iterations' days: each team must then hold the note's capacity, and the team the note shows to be over it in the first iteration must be on the agenda. A run costs one to two cents. The goal setter's and the roadmapper's evals are written as data: the talk, a note and a table of what the artifact is held to (`examples/eval/case.rs`), and each holds a test that its table says what its hand-written checks said, on saved builds and on those builds spoiled by hand. `expert_eval` gives any expert, or with `expert=all` each of the ten the meetings hold something for, one of two invented meetings of twenty thoughts (`roastery`, the default, and `launch`) that wander across every expert's subject, with a change of mind, a hedge and a tangent. An artifact must rest on the thoughts its method lives on, cite only what was said, leave the tangent out, ask where nobody said, and keep to what the talk ended on; all ten, each with its review, cost about six cents. `review=1` has the second reader read each build and counts its remarks, which is what told the two builder models apart. `critic_eval` gives the second reader a plan of the roastery talk written by hand and true to it, then the same plan with one fault planted: a task nobody said, a change of mind ignored, a maybe built as settled, a job left out, a thing said twice, a number that was taken back. A review is good when it names the planted fault and nothing else, and finds nothing in the clean plan; seven reviews cost under a cent. The evaluations are regression checks on synthetic talks, not a guarantee of expert judgment on every discussion.

Rune is pinned to a specific Git revision, and Cargo.lock is included with the project sources. CI uses Rust 1.99.1. FFmpeg and FFprobe are needed only to read dropped audio and video files. Linux uses Rune's Wayland/X11 backend. On Ubuntu 24.04, install its build dependencies with:

```sh
sudo apt-get install pkg-config libwayland-dev libxkbcommon-dev libxkbcommon-x11-dev \
  libx11-dev libxcursor-dev libxi-dev libxrandr-dev libgl1-mesa-dev ffmpeg
```

On macOS use `brew install ffmpeg`; on Windows use `choco install ffmpeg` and the Rust MSVC toolchain with Visual Studio C++ build tools.

### GitHub Actions and downloads

The [CI workflow](https://github.com/patrickyoung/tacit/actions/workflows/ci.yml) runs formatting, Clippy with warnings treated as errors, unit/integration tests, documentation tests, and release builds. It runs on pull requests, pushes to `master`/`main`, `v*` tags, and **Run workflow** in GitHub Actions. Every platform installs and verifies FFmpeg and FFprobe. Cloud-model evaluations and the ignored performance probe remain opt-in.

| Build | Rust target | Runner | Download |
| --- | --- | --- | --- |
| Linux x86_64 | `x86_64-unknown-linux-gnu` | Ubuntu 24.04 | `.tar.gz` |
| macOS Apple Silicon | `aarch64-apple-darwin` | macOS 15 | `.tar.gz` |
| macOS Intel | `x86_64-apple-darwin` | macOS 15 Intel | `.tar.gz` |
| Windows x86_64 | `x86_64-pc-windows-msvc` | Windows Server 2025 | `.zip` |

Open a successful CI run and download the matching **tacit-&lt;target&gt;** artifact. Each contains an archive with the executable and this README, plus a `.sha256` checksum. CI artifacts are retained for 14 days. Extract the archive and run `./tacit --demo` (Windows: `.\tacit.exe --demo`). Unix tarballs preserve executable permissions. These are unsigned executables, not installers or notarized macOS applications. The Linux binary targets systems with glibc 2.39 or newer and the Wayland/X11 libraries above; a working Vulkan driver is required. Windows uses DirectX 12 or Vulkan. Microphone recording remains macOS-only, as described in **Voice with Hex**.

To prepare a versioned release, update `version` in Cargo.toml, refresh Cargo.lock with `cargo check`, commit those changes, then push the matching tag (for example, `git tag v0.1.0` followed by `git push origin v0.1.0`). The tag must exactly match `v` plus the package version. After all four builds pass, the workflow creates a **draft** [GitHub Release](https://github.com/patrickyoung/tacit/releases) containing all archives and checksums. Review the draft and publish it when ready. Builds need no repository secrets; the draft-release job uses GitHub's built-in token with write access limited to that job. Actions are pinned to commits and Dependabot checks for action updates weekly.

Rune's headless tools use the same view and input runtime as the desktop app:

```sh
cargo run -- --demo --snap /tmp/tacit.png --size 1280x860
cargo run -- --demo --snap /tmp/tacit-small.png --size 820x640
cargo run -- --scene themes --snap /tmp/tacit-themes.png --size 1280x860
cargo run -- --scene hierarchy --snap /tmp/tacit-hierarchy.png --size 1680x1000
cargo run -- --scene mapped --snap /tmp/tacit-mapped.png --size 1280x860
cargo run -- --scene parked --snap /tmp/tacit-parked.png --size 1280x860
cargo run -- --scene room --snap /tmp/tacit-room.png --size 1280x860
cargo run -- --scene answer --snap /tmp/tacit-answer.png --size 1280x860
cargo run -- --scene plan --snap /tmp/tacit-plan.png --size 1280x860
cargo run -- --scene plan-timeline --snap /tmp/tacit-timeline.png --size 1280x860
cargo run -- --scene process --snap /tmp/tacit-process.png --size 1280x1240
cargo run -- --scene make --snap /tmp/tacit-make.png --size 1280x860
cargo run -- --scene swot --snap /tmp/tacit-swot.png --size 1280x900
# Export a view as an image, plain or repainted in any art style or artist's manner:
cargo run -- --export-image plan /tmp/plan.png --size 1280x860
cargo run -- --export-image plan /tmp/plan-hokusai.png --style "Hokusai woodblock print"
# Or repaint a PNG you already have:
cargo run -- --restyle /tmp/tacit-plan.png --style "1970s airline poster" --out /tmp/plan-poster.png
```

`mapped` is a fictional map as the agent leaves one (keyword labels, a repeat combined, links, a thread to read, and a parking lot of each kind); `parked` is the same map with the parking lot open. `room` is one note open in the knowledge room, over a small fictional knowledge base, and `answer` is a question answered from it. `plan` is a plan built from the mapped conversation, with the words one task rests on shown; `plan-tasks` and `plan-timeline` are the same plan in two of its other views, `plan-directed` is the plan after an instruction changed it, `plan-reviewed` is the plan after a second reader found two things to mend, and `planned` is the map of that conversation with the plan one tab away. `process` is a fictional process, paying an expense claim, read as its flow: one box is selected, with the words it rests on beneath, and a step that no arrow joins is listed under the diagram. `make` is the page of what could be made, over a conversation that already has a plan. `increment` is a fictional PI plan on its program board, with a team over its capacity, a feature that lands before what it waits for and a risk nobody dealt with on its review; `increment-agreed` is the same plan agreed with each team's vote, and changed since. `roadmap` is a fictional product roadmap, outcomes down and horizons across, with a capability planned before what it depends on and an outcome nobody can measure on its review. `swot`, `canvas`, `retro`, `causes`, `decision`, `minutes`, `architecture` and `brief` are a fictional artifact of each of the other experts, with its review beside it. `saved` is a session an eval kept with `save=`, named by `TACIT_SCENE_JOURNAL`, with the first artifact it holds open; `TACIT_SCENE_VIEW` names the view to read it in.

Headless runs do not read or write your real notebook or contact OpenRouter or Hex. Tests exercise real text entry, selection, reclassification, deletion, undo, storage and locking.

## Structure and current scope

- `src/art.rs`: what an older session's scenes hold of the hand-drawn motifs the map once showed, kept as types so that such a session opens; nothing draws them now. `src/artist.rs` holds what an older journal says of a mural, for the same reason.
- `src/model.rs`: original thoughts, narrative roles, branches, the parking lot, the map's charter (focus, ordering idea, narrative, links), and validated model interpretations.
- `src/agent.rs`: the map agent's vocabulary of edits and the two ways they meet the map: strict replay from the journal, and lenient live application under each tier's licence.
- `src/agent/`: `prompt` (the mapper's method told to each tier, and the answer schemas), `brief` (the map as the outline a turn is shown), `wire` (answers read into edits), `step` (one edit against the map), `health` (the rule-based check of the map's shape), `pace` (when each tier is due), `turn` (one model turn, its self-check, and what is remembered from one turn to the next), `worker` (the three lanes, off the UI thread).
- `src/recording.rs`: the listener, which cuts a finished recording into thoughts without changing a word.
- `src/ingest.rs`: dropped files, kept in the archive and read into text on this Mac or by the reader model.
- `src/knowledge.rs`: the knowledge base: notes as Markdown files, their links, which notes are near a text, which pages are the user's own, and the levels an agent is shown them at. `src/knowledge/librarian.rs` is the librarian: the reader, the writer and the curator, and the checks on what they return. `src/knowledge/research.rs` is the researcher: one question answered by searching and opening notes, and the checks of the answer against what was read.
- `src/artifact.rs`: what an expert builds: typed items in a tree, each with the thoughts it cites and the notes it follows, links, open questions and the user's standing instructions; the edits that change it, and the structural checks every edit must pass, live and in replay.
- `src/expert.rs`: an expert as a definition (its kinds, attributes, links, method, what a note may give it, checks and views), and the rules its edits meet a live artifact under: what it was shown, which notes it opened, and what the user decided. `src/expert/`: the ten definitions (`planner`, `process`, `minutes`, `decision`, `swot`, `canvas`, `retro`, `cause`, `architect`, `writer`), `prompt` (the fixed text every expert is given, and the answer schema), `brief` (the artifact and the talk as a turn is shown them), `wire` (answers read into edits), `day` (spoken dates and the calendar), `turn` (one loop for every expert: brief, the notes it asks to open, model, edits, checks, corrections), `worker` (builds off the UI thread).
- `src/output.rs`: an artifact read as rows, as dated bars, as boxes in ranks with the arrows between them, as a board of cells, as columns, as a fishbone and as a document, and printed as Markdown or CSV. Pure functions that ask no model, written once per layout family and shared by every expert.
- `src/timeline.rs`: durable event log, shared projection, media integrity, WebVTT, and recovery.
- `src/session_event.rs`: portable content events and the pure reducer.
- `src/presentation.rs`: Rune presentation and version 1 scene compatibility adapter.
- `src/storage.rs`: session loading, atomic saves, exclusive session lock.
- `src/organizer.rs`: the OpenRouter key and model settings.
- `src/evolution.rs`: the source ledger (the words behind every thought) and retired thoughts; the whole-map revisions of older journals still replay from here.
- `src/direction.rs`: the facilitator commands of journals written before the map agent, kept so those journals still replay.
- `src/hex.rs`: Hex's transcription of a dropped audio or video file, by authenticated streams and exact sample uploads.
- `src/ui.rs`: Rune canvas, input and narrative view. `src/ui/room.rs` is the knowledge room: the notes read by topic, link, source and search, and the researcher's answers. `src/ui/artifact.rs` is what an expert built, read in the map's place: the tabs, the build and its progress, the views, the words and the notes an item rests on, direction and export. Under it, `catalogue` is the page of what could be made, `review` the expert's review, `board` the board, columns, fishbone and document layouts, and `scenes` the fictional artifacts the snapshots show.
- `design/artifacts.md`: the design of artifacts and experts, with the build order and what is built so far.
- `design/living-map.html`: the earlier conceptual exploration, independent of the Rust app.

This is a first working vertical slice. With the map agent the tree keeps three to seven main branches (an eighth on your word; four narrative lenses offline) and nests at most three levels deep. Drag positioning, relationship rejection, and SVG/PDF export remain future work. The planner and the process designer are the only experts so far; what they build is edited by instruction and not by hand, and one build runs at a time. The agent's judgment and the experts' are measured on synthetic talks only; how it does on a real discussion depends on the configured models.

## Multiple sessions

Use **Sessions** in the header to open your session library. **New session** starts an independent mindmap immediately, with a distinct label such as **Conversation 1**. As thoughts arrive, its name follows the map's title, falling back to the first idea until a title is available. Existing generic session labels also display their conversation's topic. Enter a name and choose **Rename current** to keep a name of your own; automatic naming never replaces an explicit rename. Select a session to resume it. The original notebook stays in the library; names never become filesystem paths, and duplicate custom names are allowed. Naming uses existing content and makes no additional model requests.

Each session has its own event log, audio, WebVTT, draft, and replay history. Switching saves the draft. Reading and splitting a file and map guidance must finish before switching. Late results stay isolated in the old workers. A session open in another process cannot be opened for editing.

The library lives beside the existing notebook in `session.sessions/`, with one directory per session. `TACIT_SESSION` selects the original notebook and therefore its adjacent library. Startup opens that original notebook; use the picker to reopen another session. Library browsing pauses original-frame capture, with explicit capture boundaries; the library itself is outside the recorded mindmap scene.

## Brainstorm and Direct the map

The composer has two explicit modes, each with its own draft. **Brainstorm** captures ideas as thoughts. **Direct the map** treats what you type as an instruction to the map agent. Select the mode, type what you want of the map and press Enter. If words read in earlier are still being cut into thoughts, the instruction waits and is carried out on the completed map; the status shows the wait and then the application. The composer directs what is being read: with a plan on screen the second mode is **Direct the plan**, and the instruction goes to the planner instead (see **Directing the plan**); with a process it is **Direct the process**, and it goes to the process designer.

A directed turn is one turn of the agent made on your word and with your authority. It does all of what you asked and only that, and answers in one plain sentence, shown in the status, saying what changed or why nothing did. Try:

- “Reorganise the whole map around the customer's journey, from signing up to the first report.”
- “Make a new main branch called Quick wins and put the checklist and the signup experiment in it.”
- “Rename Costs to Infrastructure costs.” “Put Decisions before Costs.” “Call this map Onboarding fix.”
- “Park everything about the sales call for another day.” “Bring the pricing thought back.” “The match and the board deck are off topic for good.”
- “From now on, keep every branch name to one or two words.”

What an instruction decides outranks the agent's own judgment:

- A thought you name and send to a branch is pinned there. Thoughts that move as part of a wider change stay open to the steward.
- What you park stays parked until you bring it back, and what you bring back is not parked again.
- An eighth main branch exists only because you asked for it. When all eight are taken, the agent makes room by nesting or merging branches and says which went where.
- A branch holding a thought you pinned keeps its name and stays where it hangs: the map refuses the agent's rename, move or merge. A branch you only named or renamed, and an order you gave the main branches, are kept on instruction: the steward reads your latest instructions on every turn and is told to let them stand, but the map does not enforce it.
- A branch your instruction made, moved or filled is not the agent's to repair, however it strains by the rules of thumb. Until you undo the instruction or the branch carries more thoughts than you left in it, the steward is told that it stands on your word and the placer is told nothing of the strain (see **What the agent knows about mind maps**). This too is instruction to the models, which the map does not enforce.
- A standing preference (“from now on…”, “anything about pricing can wait”) is applied at once and remembered. The latest twenty instructions are given to the listener, the placer and the steward on every later turn, and one that changes nothing today is still saved. What an instruction arranged stands for as long as it is among them.
- Nothing is deleted on an instruction. A thought you want gone is parked with its words kept; **Remove** in the review dock is the way to delete one.

An instruction cannot rewrite original words or set positions, fonts, or styles. One that is not about this map, or asks for something a map cannot hold, changes nothing and says so. Where a request can be read two ways, the agent takes the reading that changes less and says which it took. A branch your instruction empties goes with it unless you asked for that branch by name, and a reorganisation of the whole map that leaves a branch with more than seven items is sent back once to divide it.

The turn's edits are tried on the map as it stands when the answer arrives, so whatever you did by hand in the meantime stands; an edit that no longer fits is left out and counted in the status. What held is saved as one `Guided` event with your instruction, and is one **Undo** step. **Undo** while an instruction is waiting or under way cancels it and keeps your words in the draft; a failed instruction stays in the draft for retry as well. After a directed turn the steward leaves the map as you set it until new thoughts arrive. Spoken instructions keep their original audio and WebVTT but never enter the thought list or the listener's queue. Direction mode requires OpenRouter; it does not silently fall back to brainstorming.

## Concept phrases and original words

Every thought carries a `concept` phrase beside its original words. The placer distills each new thought into a keyword label of two to six words (at most eight words and 58 characters) in sentence case. It names the idea instead of clipping the sentence, resolves pronouns from what was said before, and keeps negation and uncertainty. A suggestion begins with **Proposed** or **Possible** so that it never reads as settled: “Maybe a single owner could help us decide” becomes “Possible single-owner decisions”. The steward corrects labels that mislead or merely echo the words, and gives thoughts that ended up sharing a label one each. Otherwise a label stays as it is from turn to turn.

The map displays concept phrases. Select a node to see its concept and original words in the bottom review dock. Full text, WAV recordings, and WebVTT are unchanged. Until a concept is available, a node shows a shortened preview of its words. The local organizer can supply concepts too, and older or local responses without them remain compatible.

Concepts are interpretations, not replacement transcripts. They are validated, saved in session events, and included in replay and other renderers. Splitting a thought clears its concept so that each resulting idea is distilled on its own.

Branches nest: **main branch → sub-branch → group → thoughts**. A map holds at most three levels, 72 branches, and eight main branches, of which the agent uses seven (see **The map agent**). A sub-branch has to earn its place with two or more thoughts that share something their siblings do not. Existing flat maps load unchanged. Nested groups share their root branch color and extend outward through curved branches. Large maps scroll; selecting a thought shows its full classification path and original words.

In **Direct the map**, instructions such as “Put Decision owners under Governance” create or move whole subtrees. Merging branches retains their children. Cycles, unknown parents, and excessive depth are refused. A pinned thought fixes its place for the agent, which does not move, combine or park it, change its role, or rename, move or merge a branch on its path; your own instructions can. Parent relationships are saved in ordinary session events and replay through the same reducer.

Old scene recordings retain their original layout; the pictures an earlier version drew for them are no longer shown.

## A map that can change its mind

The map is a reading of the conversation, and the steward revises that reading as the conversation goes on. It sees the whole map with the words behind every label, the parking lot, and your guidance, and returns only the edits that make the map a truer picture: branches renamed, merged, nested or put in reading order, thoughts moved to a better home or relabelled, parked thoughts brought back, and repeats combined. Related problems, proposals, constraints, and competing options stay separate contributions; shared vocabulary alone is no reason to combine them. The agent refers to thoughts by number and never rewrites a word that was said.

When two thoughts state the same idea, they are combined into one. The survivor carries everyone's original words, and each absorbed thought is retired with a reason and a link to the thought that replaced it. The review dock's **Prior concepts** control opens those retired thoughts and their history. All evidence stays attached to an active, parked, or retired thought. What you pinned is protected; **Allow AI to revise** releases a selected pin. Steward turns use the existing layout transitions, and each one that changes the map is one **Undo** step.

Every turn of the agent is saved as an ordered list of edits: a `Mapped` event for the placer and the steward, a `Guided` event with your instruction for a directed turn. What you do to the parking lot by hand is saved as `Parked`, `Revived` and `Held`. Live, each edit is tried against the map as it stands and one that no longer fits is left out, so only the edits that held are saved. Replay applies them in order without calling a model. Saved session JSON also keeps the evidence dictionary, retired thoughts, the parking lot, and the map's focus, ordering idea, narrative and links.

Journals written before the map agent replay unchanged. Their `Organized`, `Directed` and `MapRevised` events (the earlier classifier, facilitator commands, and whole-map revisions) keep their reducers although nothing writes them any more, and legacy empty fields remain omitted for journal hash compatibility.

## Workspace and canvas navigation

The live workspace brings Brainstorm / Direct the map, the typed draft, and transcript feedback together in one dock below the canvas. Reading a file, splitting and guidance each show their current state. Input modes are locked while guidance is applied; map guidance explains when OpenRouter is unavailable. Sessions open in a collapsible left drawer; at narrow sizes the drawer overlays the workspace.

Select a concept to read its original words, move, park or unpin it, or follow relationships and prior concepts. **Parked · N** opens the parking lot with the room to read it: the selected thought with why it was parked, then the whole lot under **Not yet**, **Off topic** and **Aside**, one line a kind, each item named by its subject wherever its label does not say it already. **Bring back** returns a parked thought to the map and **Keep parked** holds it there. Choose **Transcript** to return to the chronological recording text. Finalized live windows appear before recording finishes; the final transcript replaces those windows without duplicate display. Expand the dock for longer reading, scroll back to pause following, and use **Jump to live** (or **Jump to latest** after recording) to return to the latest words. Following live is a status, not a toggle. Typed input remains available below the transcript; its submit button appears when there is a draft. Empty sessions start with an uncluttered canvas and four ways to begin (**I keep noticing…**, **Why do we…**, **But what about…**, **What if…**); choosing one opens the typed thought on those words.

Secondary actions appear when useful: Undo after an edit, and Retry save when recovery is needed. Saving remains automatic. **Read the thread** opens the narrative view; canvas navigation is shown only on the live map. Replay, transcript recovery and prior concepts remain available in their relevant contexts.

The map is now a camera-driven canvas: two-axis trackpad/wheel panning, background drag-to-pan, pinch zoom, and Command/Ctrl+wheel zoom around the pointer. **− / zoom level / + / Fit map** controls float in the canvas's lower-right corner; the zoom level says how large the map is drawn, and pressing it returns to actual size. Keyboard shortcuts follow [MindNode's zoom conventions](https://www.mindnode.com/support/guides/keyboard-shortcuts): Command +/−, Command 0 for actual size, and Command * to fit. Panning and zoom gestures use Rune live transforms, avoiding a full interface and map layout rebuild on every movement. Until you pan or zoom, the map keeps every idea in view as it grows, centered in the canvas and clear of those controls. After that the camera stays where you put it as new speech arrives; Fit map reframes the growing map and follows it again.

Camera position/zoom, dock expansion, follow mode and transcript scroll position are saved in presentation events. Older presentation events retain the original interface for scene replay. No network access is needed for headless UI checks.

### Exporting a view as an image, in a style

`--export-image SCENE OUT.png` draws a view headlessly, as `--snap` does. With `--style WORDS` the picture is then repainted by an image model: the words are any art style or artist ("Van Gogh", "pencil on graph paper", "Bauhaus poster"). The prompt asks for the same words in the same places, and changes only how it is drawn; the unstyled picture is kept beside the result as `OUT.plain.png`. `--restyle IN.png --style WORDS [--out FILE]` does the second step alone, for any PNG. The model is `openai/gpt-image-2.5-flare`, or `TACIT_IMAGE_MODEL`. Repainting needs OpenRouter and sends the picture to the image model; one call took 20 seconds. In the app, **Save image** beside **Save Markdown** saves the view that is showing as a PNG, and the box beside it takes an optional style or artist. The window cannot capture itself, so the app has a copy of itself draw the page (the `artifact-file` scene, at 1280×1000) and repaints that; a longer page is cut at the bottom of that window. With no style nothing goes to a model. The map has its own **Save the map as an image** button among the zoom controls, with the same style box; it draws the map at the 1280×1000 window's fit, not at your zoom.
