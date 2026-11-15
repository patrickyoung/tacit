mod artifact;
mod kit;
mod room;
mod workspace;
use rune::{
    Color, Cx, El, Key, KeyEvent, LineCap, Path, ScrollSpec, Shape, TextEdit, TextStyle, Tx,
    canvas, col, el, row, text, text_input,
};
use std::path::PathBuf;
use tacit::{
    art::{self, Garden, Style},
    generated_art::{self, Gallery},
    model::{Role, Session, classify},
    session_event::SessionEvent,
    storage,
    voice::{self, Command as VoiceCommand, Event as VoiceEvent},
};

// Linear-light values. sRGB: paper #F4F1EA, ink #17211C, muted #5A645E, line #DDD7CA,
// surface #FFFDF8, green #17794A, gold #B45F0E, blue #2F5FD6, red #D0323E. Every text
// colour keeps at least 4.5:1 against the surface.
const PAPER: Color = Color {
    r: 0.904661,
    g: 0.879622,
    b: 0.822786,
    a: 1.0,
};
const INK: Color = Color {
    r: 0.008568,
    g: 0.015209,
    b: 0.011612,
    a: 1.0,
};
const MUTED: Color = Color {
    r: 0.102242,
    g: 0.127438,
    b: 0.111932,
    a: 1.0,
};
const LINE: Color = Color {
    r: 0.723055,
    g: 0.679542,
    b: 0.590619,
    a: 1.0,
};
const WHITE: Color = Color {
    r: 1.0,
    g: 0.982251,
    b: 0.938686,
    a: 1.0,
};
const GREEN: Color = Color {
    r: 0.008568,
    g: 0.191202,
    b: 0.068478,
    a: 1.0,
};
const GOLD: Color = Color {
    r: 0.456411,
    g: 0.114435,
    b: 0.004391,
    a: 1.0,
};
const BLUE: Color = Color {
    r: 0.028426,
    g: 0.114435,
    b: 0.672443,
    a: 1.0,
};
const RED: Color = Color {
    r: 0.630757,
    g: 0.031896,
    b: 0.048172,
    a: 1.0,
};
const VIOLET: Color = Color {
    r: 0.1945,
    g: 0.0497,
    b: 0.552,
    a: 1.0,
};
const TEAL: Color = Color {
    r: 0.0044,
    g: 0.1945,
    b: 0.2384,
    a: 1.0,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum VoiceState {
    Checking,
    Ready,
    Starting,
    Recording,
    Finishing,
    Cancelling,
    Unavailable,
}

/// A dropped file on its way onto the map.
struct FileJob {
    id: u64,
    name: String,
    kind: tacit::ingest::Kind,
    /// Its entry in the journal, once the file is kept.
    attachment: Option<String>,
    /// Whether the journal already holds what the file says.
    read: bool,
    note: String,
}
/// A dropped file on its way into the knowledge base.
struct Filing {
    id: u64,
    name: String,
    note: String,
}
struct Replay {
    at_ms: u64,
    playing: bool,
    last_tick: Option<(f64, u64)>,
    last_projected: Option<u64>,
}
pub struct State {
    pub projection: tacit::timeline::Projection,
    library_base: Option<PathBuf>,
    session_entries: Vec<tacit::sessions::Entry>,
    session_name: String,
    session_name_edit: TextEdit,
    sessions_open: bool,
    wake: Option<rune::Waker>,
    journal: Option<tacit::timeline::Journal>,
    archive_only: bool,
    replay: Option<Replay>,
    pixel_replay: bool,
    pixel_image: Option<(String, rune::Image)>,
    last_pixels: Option<([u8; 32], tacit::timeline::PixelFrame)>,
    video_export: Option<std::sync::mpsc::Receiver<Result<PathBuf, String>>>,
    video_destination_pending: bool,
    saved_video: Option<PathBuf>,
    replay_audio: Option<(String, rune::Player)>,
    replay_images: std::collections::HashMap<String, rune::Image>,
    image_cache: rune::ImageCache,
    art_assets: std::collections::HashMap<rune::ImageId, String>,
    modern_ui: bool,
    camera_zoom: rune::Live<f32>,
    camera_pan: rune::Live<[f32; 2]>,
    zoom_readout: rune::LiveText,
    map_size: std::cell::Cell<[f32; 2]>,
    framing: std::cell::Cell<workspace::Framing>,
    /// What the following camera last framed: the map, the canvas and the window.
    framed: std::cell::Cell<Option<[[f32; 2]; 3]>>,
    /// The camera is bound to a spring, to follow the map as it grows.
    gliding: std::cell::Cell<bool>,
    /// Which way each stroke of the map ran, and how often it has turned over.
    bearings: std::cell::RefCell<std::collections::HashMap<String, (bool, u32)>>,
    /// The maps a `file` scene has yet to show, and the second each is due.
    steps: std::collections::VecDeque<(f64, Session)>,
    drag_pan: [f32; 2],
    transcript_expanded: bool,
    transcript_following: bool,
    transcript_scroll: rune::Live<[f32; 2]>,
    map_scroll: rune::Live<[f32; 2]>,
    story_scroll: rune::Live<[f32; 2]>,
    inspector_scroll: rune::Live<[f32; 2]>,
    viewport: [f32; 2],
    map_viewport: [f32; 2],
    reduced_motion: bool,
    active_recording: Option<String>,
    live_text: String,
    art: Garden,
    gallery: Gallery,
    art_style: Style,
    art_active: bool,
    pub draft: TextEdit,
    direction_mode: bool,
    direction_draft: TextEdit,
    queued_direction: Option<String>,
    direction_status: String,
    selected: Option<u64>,
    history: Vec<Session>,
    path: Option<PathBuf>,
    _lease: Option<std::fs::File>,
    status: String,
    read_only: bool,
    story: bool,
    /// The map agent, when OpenRouter is configured; `worker` is the local model otherwise.
    agent: Option<tacit::agent::Worker>,
    pace: tacit::agent::pace::Pace,
    worker: Option<tacit::organizer::Worker>,
    settled_at: f64,
    busy: bool,
    pulse: f32,
    revision: u64,
    requested: Option<u64>,
    observed: u64,
    due: f64,
    organizer_status: String,
    previewed_draft: String,
    revealed_selection: Option<u64>,
    recording_worker: Option<tacit::recording::Worker>,
    pending_recordings: std::collections::BTreeSet<u64>,
    ingest: Option<tacit::ingest::Worker>,
    /// Dropped files not yet on the map, in the order they are read.
    reading: Vec<FileJob>,
    next_file: u64,
    drop_over: bool,
    /// What went wrong with a dropped file, and the attachment to read again if it was kept.
    file_notice: String,
    file_retry: Option<String>,
    /// The knowledge base the map agents read from, and the librarian that files into it.
    librarian: Option<tacit::knowledge::librarian::Worker>,
    library: Option<std::sync::Arc<tacit::knowledge::Library>>,
    knowledge_root: Option<PathBuf>,
    /// Dropped files not yet filed as notes, in the order they are filed.
    filing: Vec<Filing>,
    know_over: bool,
    /// Where the notes are read, and the researcher that answers questions from them.
    room: room::Room,
    researcher: Option<tacit::knowledge::research::Worker>,
    /// What experts build from the conversation, and the worker that builds it.
    desk: artifact::Desk,
    builder: Option<tacit::expert::worker::Worker>,
    voice_worker: Option<voice::Worker>,
    voice_state: VoiceState,
    voice_status: String,
    voice_started: f64,
    voice_seconds: u64,
}
impl State {
    pub fn load() -> Self {
        if let Some(index) = rune::extra_args()
            .iter()
            .position(|a| a == "--capture-demo")
        {
            let Some(path) = rune::extra_args().get(index + 1) else {
                return Self {
                    read_only: true,
                    status: "--capture-demo needs a new session path".into(),
                    ..Self::empty()
                };
            };
            let path = std::path::PathBuf::from(path);
            let mut state = Self::demo();
            if tacit::timeline::root_for(&path).exists() {
                state.read_only = true;
                state.status = "Capture fixture path already exists".into();
                return state;
            }
            match tacit::timeline::Journal::open(&path, state.projection.session.clone()) {
                Ok(journal) => {
                    state.projection = journal.projection.clone();
                    state.journal = Some(journal);
                }
                Err(error) => {
                    state.read_only = true;
                    state.status = error.to_string();
                }
            }
            return state;
        }
        if rune::extra_args().iter().any(|a| a == "--demo") {
            return Self::demo();
        }
        let args = rune::extra_args();
        if let Some(index) = args.iter().position(|a| a == "--replay") {
            let loaded = args
                .get(index + 1)
                .ok_or_else(|| std::io::Error::other("--replay needs a session path"))
                .and_then(|path| tacit::timeline::Journal::read(std::path::Path::new(path)));
            return match loaded {
                Ok(journal) => {
                    if let Err(error) = journal.validate_replay() {
                        return Self {
                            read_only: true,
                            status: format!("Cannot replay exactly: {error}"),
                            ..Self::empty()
                        };
                    }
                    let at_ms = args
                        .iter()
                        .position(|a| a == "--replay-at")
                        .and_then(|i| args.get(i + 1))
                        .and_then(|s| s.parse::<u64>().ok())
                        .unwrap_or(0)
                        .min(journal.duration())
                        .max(journal.first_frame_ms().unwrap());
                    let scene = journal
                        .replay_scene_at(at_ms)
                        .expect("validated presentation");
                    let mut s = Self {
                        journal: Some(journal),
                        read_only: true,
                        archive_only: true,
                        pixel_replay: args.iter().any(|a| a == "--replay-pixels"),
                        replay: Some(Replay {
                            at_ms,
                            playing: false,
                            last_tick: None,
                            last_projected: None,
                        }),
                        status: "Saved session · read-only replay".into(),
                        ..Self::empty()
                    };
                    s.restore_scene(scene, at_ms as f64 / 1000.0);
                    s
                }
                Err(e) => Self {
                    read_only: true,
                    status: format!("Cannot replay: {e}"),
                    ..Self::empty()
                },
            };
        }
        if rune::is_headless() {
            return Self::empty();
        }
        let path = storage::default_path();
        match Self::open_session(path.clone()) {
            Ok(mut state) => {
                state.library_base = Some(path);
                state.refresh_sessions();
                state
            }
            Err(e) => Self {
                library_base: Some(path),
                status: format!("Could not open session: {e}. Archive retained."),
                read_only: true,
                ..Self::empty()
            },
        }
    }
    fn open_session(path: PathBuf) -> std::io::Result<Self> {
        let lease = storage::lock(&path)?;
        let legacy = if tacit::timeline::root_for(&path)
            .join("events.jsonl")
            .exists()
        {
            Session::default()
        } else {
            storage::load(&path)?
        };
        let journal = tacit::timeline::Journal::open(&path, legacy)?;
        let scene = journal.projection.scene();
        let now = journal.now_ms() as f64 / 1000.0;
        let mut state = Self {
            journal: Some(journal),
            path: Some(path),
            _lease: Some(lease),
            status: "Saved on this device".into(),
            ..Self::empty()
        };
        state.restore_scene(scene, now);
        state
            .gallery
            .set_session_identity(state.path.as_ref().unwrap());
        Ok(state)
    }
    fn refresh_sessions(&mut self) {
        let Some(base) = &self.library_base else {
            return;
        };
        match tacit::sessions::list(base) {
            Ok(entries) => {
                if let Some(entry) = entries.iter().find(|e| Some(&e.path) == self.path.as_ref()) {
                    self.session_name = entry.name.clone();
                }
                self.session_entries = entries;
            }
            Err(e) => self.status = format!("Cannot list sessions: {e}"),
        }
    }
    fn can_switch_session(&mut self) -> bool {
        if matches!(
            self.voice_state,
            VoiceState::Starting
                | VoiceState::Recording
                | VoiceState::Finishing
                | VoiceState::Cancelling
        ) || !self.pending_recordings.is_empty()
            || !self.reading.is_empty()
            || !self.filing.is_empty()
            || self.video_busy()
            || self.directing()
            || self.queued_direction.is_some()
        {
            self.status =
                "Finish recording, transcription, reading or filing files, map guidance, or video export before switching sessions".into();
            return false;
        }
        true
    }
    fn switch_session(&mut self, path: PathBuf) {
        if self.path.as_ref() == Some(&path) {
            self.sessions_open = false;
            return;
        }
        if !self.can_switch_session() {
            return;
        }
        // Open and lock the destination before releasing the current session.
        let mut next = match Self::open_session(path) {
            Ok(next) => next,
            Err(e) => {
                self.status = format!("Cannot open session: {e}");
                return;
            }
        };
        if self.replay.is_none() && !self.read_only {
            self.sessions_open = false;
            self.record_presentation("switch session");
            if self.read_only {
                return;
            }
        }
        if let Some(journal) = &mut self.journal
            && let Err(e) = journal.end_pixels()
        {
            self.status = format!("Cannot close capture: {e}");
            return;
        }
        next.library_base = self.library_base.clone();
        next.refresh_sessions();
        if let Some(wake) = self.wake.clone() {
            setup(&mut next, wake);
        }
        // Dropping the old workers also isolates late AI results from the new session.
        *self = next;
    }
    fn create_session(&mut self) {
        if !self.can_switch_session() {
            return;
        }
        let Some(base) = &self.library_base else {
            return;
        };
        let created = if self.session_name_edit.text.trim().is_empty() {
            tacit::sessions::create_automatic(base)
        } else {
            tacit::sessions::create(base, &self.session_name_edit.text)
        };
        match created {
            Ok(entry) => self.switch_session(entry.path),
            Err(e) => self.status = format!("Cannot create session: {e}"),
        }
    }
    fn rename_session(&mut self) {
        let (Some(base), Some(path)) = (&self.library_base, &self.path) else {
            return;
        };
        if self.read_only {
            return;
        }
        match tacit::sessions::rename(base, path, &self.session_name_edit.text) {
            Ok(()) => {
                self.refresh_sessions();
                self.status = "Session renamed".into();
            }
            Err(e) => self.status = format!("Cannot rename session: {e}"),
        }
    }
    fn empty() -> Self {
        Self {
            projection: Default::default(),
            library_base: None,
            session_entries: vec![],
            session_name: String::new(),
            session_name_edit: TextEdit::new(""),
            sessions_open: false,
            wake: None,
            journal: None,
            archive_only: false,
            replay: None,
            pixel_replay: false,
            pixel_image: None,
            video_export: None,
            video_destination_pending: false,
            saved_video: None,
            last_pixels: None,
            replay_audio: None,
            replay_images: Default::default(),
            art_assets: Default::default(),
            image_cache: rune::ImageCache::new(std::sync::Arc::new(|| {})),
            modern_ui: true,
            camera_zoom: rune::Live::new(1.0),
            camera_pan: rune::Live::new([0.0; 2]),
            zoom_readout: rune::LiveText::new("100%"),
            map_size: std::cell::Cell::new([1100.0, 600.0]),
            framing: std::cell::Cell::new(workspace::Framing::Follow),
            framed: Default::default(),
            gliding: Default::default(),
            bearings: Default::default(),
            steps: Default::default(),
            drag_pan: [0.0; 2],
            transcript_expanded: false,
            transcript_following: true,
            transcript_scroll: rune::Live::new([0.0; 2]),
            map_scroll: rune::Live::new([0.0; 2]),
            story_scroll: rune::Live::new([0.0; 2]),
            inspector_scroll: rune::Live::new([0.0; 2]),
            viewport: [1280.0, 860.0],
            map_viewport: [0.0; 2],
            reduced_motion: false,
            active_recording: None,
            live_text: String::new(),
            art: Garden::default(),
            gallery: Gallery::default(),
            art_style: Style::default(),
            art_active: false,
            draft: TextEdit::new(""),
            direction_mode: false,
            direction_draft: TextEdit::new(""),
            queued_direction: None,
            direction_status: "Guide the categories, structure, and placement of your ideas".into(),
            selected: None,
            history: vec![],
            path: None,
            _lease: None,
            status: "Demo · changes are not saved".into(),
            read_only: false,
            story: false,
            agent: None,
            pace: Default::default(),
            worker: None,
            settled_at: -10.0,
            busy: false,
            pulse: 0.0,
            revision: 0,
            requested: None,
            observed: 0,
            due: 0.0,
            organizer_status: "Offline · local rules".into(),
            previewed_draft: String::new(),
            revealed_selection: None,
            recording_worker: None,
            pending_recordings: Default::default(),
            ingest: None,
            reading: vec![],
            next_file: 1,
            drop_over: false,
            file_notice: String::new(),
            file_retry: None,
            librarian: None,
            library: None,
            knowledge_root: None,
            filing: vec![],
            know_over: false,
            room: room::Room::default(),
            researcher: None,
            desk: Default::default(),
            builder: None,
            voice_worker: None,
            voice_state: VoiceState::Unavailable,
            voice_status: "Hex is not connected".into(),
            voice_started: 0.0,
            voice_seconds: 0,
        }
    }
    pub fn themed_demo() -> Self {
        let mut s = Self::demo();
        s.projection.session.categories = [
            ("time", "Time to think"),
            ("decisions", "Clear ownership"),
            ("belonging", "Being included"),
        ]
        .into_iter()
        .map(|(id, name)| tacit::model::Category {
            parent: None,
            motif: None,
            illustration: None,
            id: id.into(),
            name: name.into(),
        })
        .collect();
        for (thought, category) in s.projection.session.thoughts.iter_mut().zip([
            "time",
            "decisions",
            "belonging",
            "decisions",
            "belonging",
            "time",
        ]) {
            thought.category = Some(category.into());
        }
        s.organizer_status = "✦ Whole map refined · your words preserved".into();
        s.art = Garden::settled(&s.projection.session);
        s
    }
    pub fn hierarchy_demo() -> Self {
        let mut s = Self::themed_demo();
        for (id, name, parent) in [
            ("meetings", "Meeting design", "time"),
            ("focus", "Protected focus", "meetings"),
            ("owners", "Decision owners", "decisions"),
        ] {
            s.projection
                .session
                .categories
                .push(tacit::model::Category {
                    id: id.into(),
                    name: name.into(),
                    parent: Some(parent.into()),
                    motif: None,
                    illustration: None,
                });
        }
        s.projection.session.thoughts[0].category = Some("focus".into());
        s.projection.session.thoughts[5].category = Some("meetings".into());
        s.projection.session.thoughts[3].category = Some("owners".into());
        s.art = Garden::settled(&s.projection.session);
        s
    }
    /// A map as the agent leaves it: keyword labels, a repeat combined with the thought it
    /// repeats, cross-links, a thread to read, and a parking lot of each kind.
    /// A map saved as JSON by `agent_eval frames=DIR`, named by `TACIT_SCENE_SESSION`, shown
    /// as a snapshot. Without one it is the plain demo. `TACIT_SCENE_STORY` names a directory
    /// written by `story_video` instead, and its maps are shown in turn, each at its time on
    /// the timeline.
    pub fn file_demo() -> Self {
        let mut s = Self::demo();
        let read = |path: PathBuf| std::fs::read_to_string(path).ok();
        if let Some(dir) = std::env::var_os("TACIT_SCENE_STORY").map(PathBuf::from) {
            let timeline = read(dir.join("timeline.json"))
                .and_then(|text| serde_json::from_str::<Vec<serde_json::Value>>(&text).ok());
            for step in timeline.unwrap_or_default() {
                let map = step["file"].as_str().and_then(|file| read(dir.join(file)));
                if let Some(session) = map.and_then(|text| serde_json::from_str(&text).ok()) {
                    s.steps
                        .push_back((step["at"].as_f64().unwrap_or(0.0), session));
                }
            }
            s.projection.session = s.steps.pop_front().map(|step| step.1).unwrap_or_default();
            return s;
        }
        let saved = std::env::var_os("TACIT_SCENE_SESSION")
            .and_then(|path| read(path.into()))
            .and_then(|text| serde_json::from_str(&text).ok());
        if let Some(session) = saved {
            s.projection.session = session;
        }
        s
    }
    pub fn mapped_demo() -> Self {
        let mut s = Self::demo();
        let session = &mut s.projection.session;
        for text in [
            "We spend too long in meetings.",
            "We could collect updates beforehand so that time is used for decisions.",
            "On another topic, our hosting costs have doubled.",
            "We should audit unused servers.",
            "Coming back to meetings, having one owner for each decision would help too.",
            "Hybrid days might change all of this.",
            "Hang on, is this still recording?",
        ] {
            session.add(text);
        }
        let place = |thought: u64, branch: &str, concept: &str, role: &str| {
            serde_json::json!({"op": "place", "thought": thought, "branch": branch,
                "concept": concept, "role": role})
        };
        let park = |thought: u64, kind: &str, topic: &str, concept: &str, reason: &str| {
            serde_json::json!({"op": "park", "thought": thought, "kind": kind, "topic": topic,
                "concept": concept, "reason": reason})
        };
        let ops = serde_json::json!([
            {"op": "focus", "focus": "Making room for meaningful work",
                "principle": "What crowds the week, then what would give the time back"},
            {"op": "branch", "id": "load", "name": "Meeting load"},
            {"op": "branch", "id": "inclusion", "name": "Inclusion"},
            {"op": "branch", "id": "ownership", "name": "Decision ownership"},
            {"op": "branch", "id": "preparation", "name": "Preparation"},
            place(1, "load", "Calendars fill up", "Observation"),
            place(7, "load", "Meetings run long", "Observation"),
            place(5, "inclusion", "Everyone invited", "Observation"),
            place(3, "inclusion", "Need to feel included", "Tension"),
            place(2, "ownership", "Who decides?", "Question"),
            place(4, "ownership", "One owner per decision", "Possibility"),
            place(6, "preparation", "Input before meetings", "Possibility"),
            place(8, "preparation", "Updates beforehand", "Possibility"),
            {"op": "combine", "into": 4, "from": [11], "concept": "One owner per decision"},
            park(9, "off_topic", "Hosting costs", "Hosting costs doubled",
                "A different subject from how the team meets and decides."),
            park(10, "off_topic", "Hosting costs", "Audit unused servers",
                "A different subject from how the team meets and decides."),
            park(12, "later", "Hybrid days", "Hybrid days",
                "No branch is about where people work yet."),
            park(13, "aside", "Recording check", "Recording check",
                "Housekeeping, with nothing to map."),
            {"op": "links", "links": [
                {"from": 5, "to": 3, "label": "driven by"},
                {"from": 2, "to": 4, "label": "answered by"}]},
            {"op": "narrative", "narrative": "Meetings take more of the week than they give \
                back [1][7], partly because everyone is invited just in case [5] so that nobody \
                feels left out [3]. Two things would give the time back: settling who decides \
                [2][4], and doing the preparation beforehand [6][8]."},
        ]);
        let ops: Vec<tacit::agent::Op> = serde_json::from_value(ops).expect("scene edits");
        *session = tacit::agent::replay(session, &ops).expect("scene map");
        s.organizer_status = "✦ Combined a repeated call for one owner per decision".into();
        s.art = Garden::settled(&s.projection.session);
        s
    }
    /// The same map with the parking lot open on what was parked last.
    pub fn parked_demo() -> Self {
        let mut s = Self::mapped_demo();
        s.selected = s.projection.session.parked.last().map(|p| p.thought.id);
        s
    }
    /// Files held over the map while an earlier one is read and another has failed.
    pub fn dropping_demo() -> Self {
        let mut s = Self::mapped_demo();
        s.selected = None;
        s.drop_over = true;
        s.reading.push(FileJob {
            id: 1,
            name: "Offsite recording.mp3".into(),
            kind: tacit::ingest::Kind::Audio,
            attachment: None,
            read: false,
            note: "Transcribing with Hex · part 2 of 5".into(),
        });
        s.file_notice = "Reading images needs OpenRouter · Whiteboard.heic is kept".into();
        s
    }
    /// A file held over the knowledge base while an earlier one is filed as notes.
    pub fn knowledge_demo() -> Self {
        use tacit::knowledge::{Library, Note, librarian};
        let mut s = Self::mapped_demo();
        s.selected = None;
        s.know_over = true;
        // A librarian nobody answers: the scene only shows where a file would go.
        let (send, _) = std::sync::mpsc::channel();
        let (_, receive) = std::sync::mpsc::channel();
        s.librarian = Some(librarian::Worker { send, receive });
        s.knowledge_root = Some(PathBuf::from("session.knowledge"));
        let notes = (1..=37).map(|n| Note {
            id: format!("note-{n}"),
            title: format!("Note {n}"),
            topic: "Decision making".into(),
            ..Note::default()
        });
        s.library = Some(std::sync::Arc::new(Library::of(notes.collect())));
        s.filing.push(Filing {
            id: 1,
            name: "Team handbook.pdf".into(),
            note: "Writing notes · part 2 of 4".into(),
        });
        s
    }
    pub fn generated_demo() -> Self {
        let mut s = Self::themed_demo();
        s.gallery.load_demo(&s.projection.session);
        s
    }
    pub fn art_demo() -> Self {
        let mut s = Self::themed_demo();
        s.art = Garden::default();
        s
    }
    pub fn demo() -> Self {
        Self {
            art: Garden::settled(&Session::demo()),
            projection: tacit::timeline::Projection {
                session: Session::demo(),
                ..Default::default()
            },
            ..Self::empty()
        }
    }
    fn voice_command(&mut self, command: VoiceCommand) {
        let command = if command == VoiceCommand::Cancel && !self.direction_mode {
            VoiceCommand::Finish
        } else {
            command
        };
        if self.read_only && !matches!(command, VoiceCommand::Finish | VoiceCommand::Cancel) {
            return;
        }
        let allowed = match command {
            VoiceCommand::Check => matches!(
                self.voice_state,
                VoiceState::Ready | VoiceState::Unavailable
            ),
            VoiceCommand::Start => {
                self.voice_state == VoiceState::Ready
                    && !self.directing()
                    && !self.desk.directed()
                    && self.queued_direction.is_none()
            }
            VoiceCommand::Retry(_) => matches!(
                self.voice_state,
                VoiceState::Ready | VoiceState::Unavailable
            ),
            VoiceCommand::Finish | VoiceCommand::Cancel => {
                self.voice_state == VoiceState::Recording
            }
        };
        if !allowed {
            return;
        }
        if self
            .voice_worker
            .as_ref()
            .is_none_or(|w| w.send.send(command.clone()).is_err())
        {
            self.voice_state = VoiceState::Unavailable;
            self.voice_status = "Hex connection is unavailable; restart Tacit.".into();
            return;
        }
        (self.voice_state, self.voice_status) = match command {
            VoiceCommand::Check => (VoiceState::Checking, "Connecting to Hex…".into()),
            VoiceCommand::Start => (VoiceState::Starting, "Opening the microphone…".into()),
            VoiceCommand::Finish => (
                VoiceState::Finishing,
                "Microphone stopping · transcribing with Hex…".into(),
            ),
            VoiceCommand::Cancel => (VoiceState::Cancelling, "Discarding recording…".into()),
            VoiceCommand::Retry(_) => (VoiceState::Finishing, "Transcribing saved audio…".into()),
        };
    }
    fn receive_voice(&mut self, event: VoiceEvent, now: f64) {
        match event {
            VoiceEvent::Partial { id, text } => {
                if self.active_recording.as_ref() == Some(&id)
                    && !self
                        .projection
                        .transcripts
                        .iter()
                        .any(|(key, _, _)| key == &id)
                {
                    self.live_text = text;
                }
            }
            VoiceEvent::Segment { id, segment, cue } => {
                if self.active_recording.as_ref() != Some(&id)
                    || self.read_only
                    || self
                        .projection
                        .transcripts
                        .iter()
                        .any(|(key, _, _)| key == &id)
                {
                    return;
                }
                if self.projection.direction_recordings.contains(&id) {
                    self.live_text = cue.text;
                } else {
                    self.receive_speech_segment(&id, segment, cue);
                }
            }
            VoiceEvent::LiveStatus { id, message } => {
                if self.active_recording.as_ref() == Some(&id) {
                    self.live_text = message.clone();
                    self.voice_status = message;
                }
            }
            VoiceEvent::Started { id, started } => {
                if self.modern_ui {
                    self.selected = None;
                }
                self.live_text.clear();
                self.active_recording = Some(id.clone());
                let start_ms = self.journal.as_ref().map_or(0, |j| {
                    j.now_ms()
                        .saturating_sub(started.elapsed().as_millis() as u64)
                });
                let mut events = vec![tacit::timeline::Event::RecordingStarted {
                    id: id.clone(),
                    start_ms,
                }];
                if self.direction_mode {
                    self.desk.spoken = Some((id.clone(), self.reading_artifact()));
                    events.push(tacit::timeline::Event::RecordingDirected { id });
                }
                self.timeline_event(tacit::timeline::Event::Transaction { events });
            }
            VoiceEvent::AudioSaved(recording) => {
                let result = (|| -> std::io::Result<()> {
                    let Some(journal) = &mut self.journal else {
                        return Ok(());
                    };
                    let asset = journal.import(&recording.path, "wav")?;
                    let audio = tacit::timeline::Audio {
                        id: recording.id.clone(),
                        asset,
                        start_ms: journal
                            .entries
                            .iter()
                            .flat_map(|e| e.event.leaves())
                            .find_map(|e| match e {
                                tacit::timeline::Event::RecordingStarted { id, start_ms }
                                    if id == &recording.id =>
                                {
                                    Some(*start_ms)
                                }
                                _ => None,
                            })
                            .unwrap_or_else(|| {
                                journal
                                    .now_ms()
                                    .saturating_sub(recording.started.elapsed().as_millis() as u64)
                            }),
                        duration_ms: recording.duration_ms(),
                        sample_rate: recording.sample_rate,
                        samples: recording.samples,
                    };
                    journal.append(
                        journal.now_ms(),
                        tacit::timeline::Event::AudioSaved { audio },
                    )?;
                    journal.export_vtt()?;
                    self.projection = journal.projection.clone();
                    Ok(())
                })();
                if let Err(error) = result {
                    self.read_only = true;
                    self.status = format!("Audio archive failed: {error}");
                }
            }
            VoiceEvent::TimedTranscript { id, text, cues } => {
                if self.read_only {
                    return;
                }
                if self
                    .projection
                    .transcripts
                    .iter()
                    .any(|(key, _, _)| key == &id)
                {
                    self.voice_state = VoiceState::Ready;
                    self.active_recording = None;
                    self.live_text.clear();
                    return;
                }
                if self.projection.speech_segments.contains_key(&id)
                    && !self.projection.direction_recordings.contains(&id)
                {
                    let existing = self.projection.speech_segments.get(&id).unwrap().clone();
                    let consistent = existing.values().all(|segment| cues.contains(&segment.cue));
                    if consistent {
                        for cue in &cues {
                            if !self
                                .projection
                                .speech_segments
                                .get(&id)
                                .is_some_and(|s| s.values().any(|old| &old.cue == cue))
                            {
                                let next = self
                                    .projection
                                    .speech_segments
                                    .get(&id)
                                    .and_then(|s| s.keys().max())
                                    .copied()
                                    .unwrap_or(0)
                                    + 1;
                                self.receive_speech_segment(&id, next, cue.clone());
                            }
                        }
                    }
                    if self
                        .dispatch(tacit::timeline::Event::Transcript {
                            recording: id.clone(),
                            cues,
                            text,
                        })
                        .is_err()
                    {
                        return;
                    }
                    if let Some(j) = &self.journal
                        && let Err(error) = j.export_vtt()
                    {
                        self.status = format!("WebVTT export failed: {error}");
                    }
                    self.active_recording = None;
                    self.voice_state = VoiceState::Ready;
                    self.live_text.clear();
                    // The complete transcript is new editorial context even when every
                    // live window was already mapped. Invalidate an in-flight review.
                    self.revision += 1;
                    self.voice_status = if consistent {
                        "Recording saved · live concepts retained".into()
                    } else {
                        "Final transcription differs from live windows. Full transcript and audio saved; live concepts retained without duplication.".into()
                    };
                    self.save();
                    return;
                }
                self.active_recording = None;
                self.live_text.clear();
                let mut events = vec![tacit::timeline::Event::Transcript {
                    recording: id.clone(),
                    cues,
                    text: text.clone(),
                }];
                if self.projection.direction_recordings.contains(&id) {
                    if self
                        .dispatch(tacit::timeline::Event::Transaction { events })
                        .is_err()
                    {
                        return;
                    }
                    if let Some(j) = &self.journal
                        && let Err(error) = j.export_vtt()
                    {
                        self.status = format!("WebVTT export failed: {error}");
                    }
                    self.voice_state = VoiceState::Ready;
                    self.direction_mode = true;
                    self.direction_draft = TextEdit::new(&text);
                    self.submit_spoken(&id);
                    return;
                }
                let thought_id = self.projection.session.next_id;
                let has_words = !text.trim().is_empty();
                if has_words {
                    events.push(tacit::timeline::Event::SessionChanged {
                        change: SessionEvent::capture(&self.projection.session, &text),
                    });
                    events.push(tacit::timeline::Event::TranscriptLinked {
                        recording: id,
                        thought_id,
                    });
                    self.checkpoint();
                }
                if self
                    .dispatch(tacit::timeline::Event::Transaction { events })
                    .is_err()
                {
                    return;
                }
                if let Some(j) = &self.journal
                    && let Err(error) = j.export_vtt()
                {
                    self.status = format!("WebVTT export failed: {error}");
                }
                self.voice_state = VoiceState::Ready;
                if has_words {
                    self.selected = Some(thought_id);
                    self.save();
                    self.schedule_recording_split(thought_id, &text);
                } else {
                    self.voice_status = "No speech heard. Try again.".into();
                }
            }
            VoiceEvent::Ready => {
                self.voice_state = VoiceState::Ready;
                self.voice_status = "Hex ready · transcription stays local".into();
            }
            VoiceEvent::Recording => {
                self.voice_state = VoiceState::Recording;
                self.voice_started = now;
                self.voice_seconds = 0;
                self.voice_status = "Listening with Hex".into();
            }
            VoiceEvent::Transcript(words) => {
                if self.direction_mode && !self.read_only {
                    self.voice_state = VoiceState::Ready;
                    self.direction_draft = TextEdit::new(&words);
                    self.submit_direction();
                    return;
                }
                self.voice_state = VoiceState::Ready;
                if words.trim().is_empty() {
                    self.voice_status = "No speech heard. Try again.".into();
                } else {
                    if self.read_only {
                        return;
                    }
                    self.checkpoint();
                    let id = self.projection.session.next_id;
                    if self
                        .dispatch_session(SessionEvent::capture(&self.projection.session, &words))
                        .is_err()
                    {
                        return;
                    }
                    self.selected = Some(id);
                    self.save();
                    self.schedule_recording_split(id, &words);
                }
            }
            VoiceEvent::Cancelled => {
                self.live_text.clear();
                if let Some(id) = self.active_recording.take() {
                    self.timeline_event(tacit::timeline::Event::RecordingCancelled { id });
                }
                self.voice_state = VoiceState::Ready;
                self.voice_status = "Recording discarded".into();
            }
            VoiceEvent::Error(message) => {
                self.timeline_event(tacit::timeline::Event::Failure {
                    operation: "recording/transcription".into(),
                    message: message.clone(),
                });
                self.voice_state = VoiceState::Unavailable;
                self.voice_status = message;
            }
        }
    }
    fn receive_speech_segment(&mut self, recording: &str, segment: u64, cue: tacit::timeline::Cue) {
        if self.read_only || self.replay.is_some() {
            return;
        }
        if let Some(existing) = self
            .projection
            .speech_segments
            .get(recording)
            .and_then(|s| s.get(&segment))
        {
            if existing.cue != cue {
                self.voice_status =
                    "Conflicting live segment ignored; final transcript will be saved".into();
            }
            return;
        }
        let thought_id = self.projection.session.next_id;
        let text = cue.text.clone();
        let events = vec![
            tacit::timeline::Event::SessionChanged {
                change: SessionEvent::capture(&self.projection.session, &text),
            },
            tacit::timeline::Event::SpeechSegment {
                recording: recording.into(),
                segment,
                cue,
                thought_id,
            },
        ];
        // Reject malformed/replayed windows without disabling a healthy journal.
        if self
            .projection
            .clone()
            .apply(&tacit::timeline::Event::Transaction {
                events: events.clone(),
            })
            .is_err()
        {
            self.voice_status = "Invalid live segment ignored; audio remains recorded".into();
            return;
        }
        self.checkpoint();
        if self
            .dispatch(tacit::timeline::Event::Transaction { events })
            .is_err()
        {
            return;
        }
        self.live_text.clear();
        if !self.modern_ui {
            self.selected = Some(thought_id);
        }
        self.save();
        self.schedule_recording_split(thought_id, &text);
    }
    fn toggle_direction(&mut self) {
        if self.replay.is_some() || self.read_only {
            return;
        }
        if matches!(
            self.voice_state,
            VoiceState::Starting
                | VoiceState::Recording
                | VoiceState::Finishing
                | VoiceState::Cancelling
        ) {
            self.direction_status = "Finish this recording before changing input mode".into();
            self.voice_status = self.direction_status.clone();
            return;
        }
        self.direction_mode = !self.direction_mode;
    }
    /// The map agent is carrying out something the user asked of the map.
    fn directing(&self) -> bool {
        self.agent.is_some() && self.pace.flying(tacit::agent::Tier::Direct)
    }
    /// Queue what the user asked of the map. The next frame hands it to the agent, once
    /// nothing spoken is still on its way to becoming a thought.
    fn submit_direction(&mut self) {
        if self.read_only || self.replay.is_some() || self.directing() {
            return;
        }
        let instruction = self.direction_draft.text.trim().to_owned();
        if instruction.is_empty() {
            return;
        }
        // Over an artifact, what the user asks is for its expert.
        if let Some(expert) = self.reading_artifact() {
            self.direct_artifact(expert, instruction);
            return;
        }
        if self.agent.is_none() {
            self.direction_status =
                "Map direction needs OpenRouter; your instruction is kept here".into();
            return;
        }
        self.queued_direction = Some(instruction);
        self.direction_status = if self.pending_recordings.is_empty() {
            "Applying your guidance to the map…"
        } else {
            "Finishing captured thoughts, then applying your guidance…"
        }
        .into();
    }
    /// Ask the agent for a turn of `tier` on the map as it stands. False: the agent is gone.
    fn ask(&mut self, tier: tacit::agent::Tier, instruction: Option<String>, now: f64) -> bool {
        // A directed turn is awaited under the epoch its own asking opens.
        self.pace.sent(tier, &self.projection.session, now);
        let request = tacit::agent::worker::Request {
            epoch: self.pace.epoch(),
            session: self.projection.session.clone(),
            holds: self.pending_recordings.clone(),
            instruction,
            knowledge: self.library.clone(),
        };
        if self.agent.as_ref().is_some_and(|a| a.ask(tier, request)) {
            return true;
        }
        self.pace.dropped(tier);
        self.agent = None;
        self.organizer_status = "Map agent stopped · editing by hand remains available".into();
        false
    }
    /// Hand the queued instruction to the agent. True when it left the queue.
    fn start_queued_direction(&mut self, now: f64) -> bool {
        if self.read_only
            || self.replay.is_some()
            || self.directing()
            || !self.pending_recordings.is_empty()
        {
            return false;
        }
        let Some(instruction) = self.queued_direction.take() else {
            return false;
        };
        if self.ask(tacit::agent::Tier::Direct, Some(instruction), now) {
            self.direction_status = "Applying your guidance to the map…".into();
            self.organizer_status = "✦ Following your guidance…".into();
        } else {
            self.direction_status = "The map agent stopped; your instruction is kept here".into();
        }
        true
    }
    /// The agent's answer to an instruction. Whatever the user did by hand meanwhile stands:
    /// the answer's edits are tried on the map as it is now.
    fn receive_direction(&mut self, response: tacit::agent::worker::Response, now: f64) {
        use tacit::agent::{self, Tier};
        // Cancelled by an undo, or not the instruction now in flight: nobody waits for it.
        if !self.pace.awaited(response.epoch) {
            return;
        }
        let turn = match response.result {
            Ok(turn) => turn,
            Err(error) => {
                self.pace.failed(Tier::Direct, now);
                self.direction_status = error;
                self.organizer_status = AGENT_IDLE.into();
                return;
            }
        };
        let instruction = response.instruction.unwrap_or_default();
        let outcome = agent::apply(
            &self.projection.session,
            &turn.ops,
            Tier::Direct,
            &self.pending_recordings,
        );
        let unmet = turn.unmet + outcome.rejected.len();
        let changed = !outcome.ops.is_empty();
        // Guidance that changes nothing today is still journaled when it says how the map is
        // to be kept from now on.
        if changed || turn.remember {
            self.checkpoint();
            let change = SessionEvent::Guided {
                instruction: instruction.clone(),
                ops: outcome.ops,
                note: turn.note.clone(),
            };
            if let Err(error) = self.dispatch_session(change) {
                self.history.pop();
                self.pace.failed(Tier::Direct, now);
                self.direction_status = error;
                self.organizer_status = AGENT_IDLE.into();
                return;
            }
            self.settled_at = now;
            if self.direction_draft.text.trim() == instruction {
                self.direction_draft = TextEdit::new("");
            }
            self.save();
        }
        // What the user asked for stands until new brainstorming content arrives.
        self.pace
            .landed(Tier::Direct, &self.projection.session, false, now);
        let mut said = match (turn.note.trim(), changed, turn.remember) {
            ("", true, _) => "Guidance applied to the map".to_owned(),
            ("", false, true) => "Noted for how the map is kept from now on".to_owned(),
            ("", false, false) => "Nothing on the map needed to change".to_owned(),
            (note, ..) => note.to_owned(),
        };
        if unmet > 0 {
            let edits = if unmet == 1 { "edit" } else { "edits" };
            said += &format!(" · {unmet} {edits} did not fit the map");
        }
        self.direction_status = said;
        self.organizer_status = if changed {
            "✦ Map follows your guidance"
        } else {
            AGENT_IDLE
        }
        .into();
    }
    fn schedule_recording_split(&mut self, id: u64, words: &str) {
        let mut context = self.projection.session.clone();
        context.thoughts.retain(|t| t.id != id);
        context.interpretation = None;
        let request = tacit::recording::Request {
            id,
            text: words.trim().to_owned(),
            context,
        };
        if self
            .recording_worker
            .as_ref()
            .is_some_and(|w| w.send.send(request).is_ok())
        {
            self.pending_recordings.insert(id);
            self.voice_status = "Recording saved · separating ideas in context…".into();
        } else {
            self.voice_status = "Full recording kept · automatic splitting needs OpenRouter".into();
        }
    }
    /// The dropped file a thought was read from, by the name it was dropped under.
    fn file_of(&self, thought: u64) -> Option<&str> {
        let (id, _) = self
            .projection
            .attachment_links
            .iter()
            .find(|(_, linked)| **linked == thought)?;
        let attachment = self.projection.attachments.iter().find(|a| &a.id == id)?;
        Some(&attachment.name)
    }
    /// Files dropped onto the map. Each is kept in the archive, read into text, and then goes
    /// the way of anything said: captured whole, separated into thoughts, placed on the map.
    fn drop_files(&mut self, files: &[PathBuf]) {
        self.drop_over = false;
        if self.replay.is_some() || self.read_only {
            return;
        }
        self.file_notice.clear();
        self.file_retry = None;
        for path in files {
            let name = file_name(path);
            let Some(kind) = tacit::ingest::Kind::of(path) else {
                self.file_notice = format!("Tacit cannot read {name} yet");
                continue;
            };
            if self.projection.session.thoughts.len() >= tacit::agent::MAX_THOUGHTS {
                self.file_notice = format!("The map is full · {name} was not added");
                break;
            }
            let job = self.next_file;
            let request = tacit::ingest::Request {
                job,
                name: name.clone(),
                kind,
                path: path.clone(),
                media: self.journal.as_ref().map(|j| j.root.join("media")),
                text: None,
            };
            if !self
                .ingest
                .as_ref()
                .is_some_and(|w| w.send.send(request).is_ok())
            {
                self.file_notice = format!("Files cannot be read here · {name} was not added");
                break;
            }
            self.next_file += 1;
            self.reading.push(FileJob {
                id: job,
                name,
                kind,
                attachment: None,
                read: false,
                note: String::new(),
            });
        }
    }
    /// Files dropped into the knowledge base. Each is kept there and filed as notes the map
    /// agents read from. Nothing of it goes onto the map.
    fn file_knowledge(&mut self, files: &[PathBuf]) {
        self.drop_over = false;
        self.know_over = false;
        if self.replay.is_some() || self.read_only {
            return;
        }
        self.file_notice.clear();
        self.file_retry = None;
        for path in files {
            let name = file_name(path);
            let Some(kind) = tacit::ingest::Kind::of(path) else {
                self.file_notice = format!("Tacit cannot read {name} yet");
                continue;
            };
            let job = self.next_file;
            let request = tacit::knowledge::librarian::Request {
                job,
                name: name.clone(),
                kind,
                path: path.clone(),
            };
            if !self
                .librarian
                .as_ref()
                .is_some_and(|w| w.send.send(request).is_ok())
            {
                self.file_notice =
                    format!("The knowledge base is not open here · {name} was not filed");
                break;
            }
            self.next_file += 1;
            self.filing.push(Filing {
                id: job,
                name,
                note: String::new(),
            });
        }
    }
    fn receive_knowledge(&mut self, response: tacit::knowledge::librarian::Response) {
        use tacit::knowledge::librarian::Outcome;
        let job = self.filing.iter().position(|j| j.id == response.job);
        match (response.outcome, job) {
            // Every turn asked from here on is informed by the knowledge base as it now is.
            (Outcome::Library(library), _) => self.library = Some(library),
            (Outcome::Progress(note), Some(job)) => self.filing[job].note = note,
            (Outcome::Filed(filed), Some(job)) => {
                let name = self.filing.remove(job).name;
                match filed {
                    Ok(0) => {
                        self.status = format!("{name} says nothing the knowledge base did not hold")
                    }
                    Ok(1) => self.status = format!("{name} is one note in the knowledge base"),
                    Ok(notes) => {
                        self.status = format!("{name} is {notes} notes in the knowledge base")
                    }
                    Err(error) => {
                        self.file_retry = None;
                        self.file_notice = error;
                    }
                }
            }
            _ => {}
        }
    }
    /// The notes are plain files: show the folder they are kept in.
    fn show_knowledge(&mut self) {
        let Some(root) = &self.knowledge_root else {
            return;
        };
        let notes = root.join("notes");
        #[cfg(target_os = "macos")]
        let opener = "open";
        #[cfg(target_os = "windows")]
        let opener = "explorer";
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        let opener = "xdg-open";
        // Explorer reports failure even when it opens the folder.
        match std::process::Command::new(opener).arg(&notes).status() {
            Ok(status) if status.success() || cfg!(target_os = "windows") => {}
            _ => self.status = format!("Notes are kept in {}", notes.display()),
        }
    }
    fn refuse_files(&mut self, files: &[PathBuf]) {
        self.drop_over = false;
        self.know_over = false;
        if let Some(path) = files.first() {
            self.file_retry = None;
            self.file_notice = format!(
                "Tacit cannot read {} yet · drop text, documents, PDFs, images, audio or video",
                file_name(path)
            );
        }
    }
    /// Read a kept file again after a failure: its original is in the archive.
    fn retry_file(&mut self) {
        let Some(id) = self.file_retry.take() else {
            return;
        };
        let Some((attachment, path)) = self.journal.as_ref().and_then(|j| {
            let attachment = j.projection.attachments.iter().find(|a| a.id == id)?;
            Some((attachment.clone(), j.original(attachment)?))
        }) else {
            self.file_notice = "The file is no longer in this session's archive".into();
            return;
        };
        // A file whose words are already in the journal is not read a second time.
        let text = self.projection.readings.get(&id).map(|t| t.to_string());
        let read = text.is_some();
        let job = self.next_file;
        let request = tacit::ingest::Request {
            job,
            name: attachment.name.clone(),
            kind: attachment.kind,
            path,
            media: None,
            text,
        };
        if self
            .ingest
            .as_ref()
            .is_some_and(|w| w.send.send(request).is_ok())
        {
            self.next_file += 1;
            self.file_notice.clear();
            self.reading.push(FileJob {
                id: job,
                name: attachment.name,
                kind: attachment.kind,
                attachment: Some(attachment.id),
                read,
                note: String::new(),
            });
        }
    }
    fn receive_file(&mut self, response: tacit::ingest::Response) {
        use tacit::ingest::Outcome;
        let Some(index) = self.reading.iter().position(|j| j.id == response.job) else {
            return;
        };
        if self.read_only || self.replay.is_some() {
            self.reading.remove(index);
            return;
        }
        match response.outcome {
            // A file read again is already in the journal.
            Outcome::Stored(_) if self.reading[index].attachment.is_some() => {}
            Outcome::Stored(asset) => {
                let job = &self.reading[index];
                let taken = |n: &usize| {
                    let id = format!("attachment-{n}");
                    self.projection.attachments.iter().any(|a| a.id == id)
                };
                let number = (self.projection.attachments.len() + 1..)
                    .find(|n| !taken(n))
                    .unwrap_or_default();
                let id = format!("attachment-{number}");
                let attachment = tacit::timeline::Attachment {
                    id: id.clone(),
                    name: job.name.clone(),
                    kind: job.kind,
                    asset,
                };
                if self
                    .dispatch(tacit::timeline::Event::AttachmentSaved { attachment })
                    .is_ok()
                {
                    self.reading[index].attachment = Some(id);
                } else {
                    self.reading.remove(index);
                }
            }
            Outcome::Progress(note) => self.reading[index].note = note,
            Outcome::Text(text) => {
                let job = &self.reading[index];
                let Some(attachment) = job.attachment.clone().filter(|_| !job.read) else {
                    return;
                };
                if self
                    .dispatch(tacit::timeline::Event::AttachmentRead { attachment, text })
                    .is_ok()
                {
                    self.reading[index].read = true;
                    self.reading[index].note = "Telling it in brief".into();
                } else {
                    self.reading.remove(index);
                }
            }
            Outcome::Read(Ok(reading)) => {
                let job = self.reading.remove(index);
                self.capture_file(job, reading);
            }
            Outcome::Read(Err(message)) => {
                let job = self.reading.remove(index);
                self.timeline_event(tacit::timeline::Event::Failure {
                    operation: "attachment/reading".into(),
                    message: message.clone(),
                });
                self.file_notice = message;
                self.file_retry = job.attachment;
            }
        }
    }
    fn capture_file(&mut self, job: FileJob, reading: tacit::ingest::Reading) {
        let mut events = vec![];
        if let Some(attachment) = job.attachment.as_ref().filter(|_| !job.read) {
            events.push(tacit::timeline::Event::AttachmentRead {
                attachment: attachment.clone(),
                text: reading.text,
            });
        }
        // What the file says is kept even when the map has no room left for it.
        let room = self.projection.session.thoughts.len() < tacit::agent::MAX_THOUGHTS
            && !reading.thought.trim().is_empty();
        let thought_id = self.projection.session.next_id;
        if room {
            events.push(tacit::timeline::Event::SessionChanged {
                change: SessionEvent::capture(&self.projection.session, &reading.thought),
            });
            if let Some(attachment) = &job.attachment {
                events.push(tacit::timeline::Event::AttachmentLinked {
                    attachment: attachment.clone(),
                    thought_id,
                });
            }
            self.checkpoint();
        }
        if self
            .dispatch(tacit::timeline::Event::Transaction { events })
            .is_err()
        {
            return;
        }
        if !room {
            self.file_notice = format!("The map is full · {} was read but not added", job.name);
            return;
        }
        self.selected = Some(thought_id);
        self.save();
        self.schedule_recording_split(thought_id, &reading.thought);
        self.voice_status = if self.pending_recordings.contains(&thought_id) {
            format!("{} read · separating ideas in context…", job.name)
        } else {
            format!(
                "{} read as one thought · automatic splitting needs OpenRouter",
                job.name
            )
        };
    }
    fn receive_recording(&mut self, response: tacit::recording::Response) {
        if !self.pending_recordings.remove(&response.id) || self.read_only {
            return;
        }
        let Some(_index) = self
            .projection
            .session
            .thoughts
            .iter()
            .position(|t| t.id == response.id && t.text == response.text && !t.pinned)
        else {
            return;
        };
        match response.result {
            // Already one thought: nothing to split, and nothing for undo to step over.
            Ok(chunks) if chunks.len() == 1 && chunks[0] == response.text => {
                self.voice_status = match self.file_of(response.id) {
                    Some(name) => format!("{name} added as one thought"),
                    None => "Recording saved as one thought".into(),
                };
            }
            Ok(chunks)
                if !chunks.is_empty()
                    && chunks.iter().all(|c| !c.trim().is_empty())
                    && chunks.concat() == response.text =>
            {
                self.checkpoint();
                let count = chunks.len();
                let source = self.file_of(response.id).unwrap_or("Recording").to_owned();
                if self
                    .dispatch_session(SessionEvent::Split {
                        source_id: response.id,
                        original: response.text.clone(),
                        chunks: chunks.clone(),
                    })
                    .is_err()
                {
                    return;
                }
                self.voice_status = format!("{source} → {count} thoughts · organizing in context");
                self.save();
            }
            Err(error) => {
                self.voice_status = match self.file_of(response.id) {
                    Some(name) => format!("{error} · {name} kept as one thought"),
                    None => format!("{error} · full recording kept"),
                }
            }
            _ => self.voice_status = "Invalid split · full recording kept".into(),
        }
    }
    /// Persist first, then publish the reducer's projection to the renderer.
    fn dispatch(&mut self, event: tacit::timeline::Event) -> Result<(), String> {
        if self.replay.is_some() || self.read_only {
            return Err("Session is read-only".into());
        }
        let result = if let Some(journal) = &mut self.journal {
            journal
                .append(journal.now_ms(), event)
                .map(|()| journal.projection.clone())
        } else {
            let mut next = self.projection.clone();
            next.apply(&event).map(|()| next)
        };
        match result {
            Ok(next) => {
                self.projection = next;
                Ok(())
            }
            Err(error) => {
                let message =
                    format!("Timeline write failed: {error}. Editing stopped to protect replay.");
                self.read_only = true;
                self.status = message.clone();
                Err(message)
            }
        }
    }
    fn dispatch_session(&mut self, change: SessionEvent) -> Result<(), String> {
        // Invalid/stale model output is rejected without disabling a healthy journal.
        change.reduce(&self.projection.session)?;
        self.dispatch(tacit::timeline::Event::SessionChanged { change })
    }
    fn timeline_event(&mut self, event: tacit::timeline::Event) {
        let _ = self.dispatch(event);
    }

    fn record_presentation(&mut self, _reason: &str) {
        let _ = self.commit_presentation(None);
    }
    fn commit_presentation(
        &mut self,
        pixels: Option<tacit::timeline::PixelFrame>,
    ) -> Result<(), String> {
        // What is read in the knowledge room or in an artifact is not part of the session's
        // recording.
        let aside = self.sessions_open || self.room.open || self.desk.open.is_some();
        if aside || self.replay.is_some() || self.read_only || self.journal.is_none() {
            return Ok(());
        }
        let result = (|| -> std::io::Result<()> {
            let journal = self.journal.as_mut().unwrap();
            let mut artwork = Vec::new();
            for layer in &self.gallery.layers {
                let asset = if let Some(asset) = self.art_assets.get(&layer.image.id()) {
                    asset.clone()
                } else {
                    let bytes = layer.encoded.as_ref().ok_or_else(|| {
                        std::io::Error::other("Illustration source bytes unavailable")
                    })?;
                    let asset = journal.import_bytes(bytes, "png")?;
                    self.art_assets.insert(layer.image.id(), asset.clone());
                    asset
                };
                artwork.push(tacit::timeline::Artwork {
                    mural: layer.mural.clone(),
                    key: layer.key.clone(),
                    fingerprint: layer.fingerprint.clone(),
                    slot: layer.slot,
                    asset,
                    born: layer.born,
                    retired: layer.retired,
                });
            }
            let mut garden = self.art.clone();
            garden.now = 0.0;
            let scene = tacit::timeline::Scene {
                mural_layout: self.gallery.mural_layout,
                workspace: self.modern_ui.then(|| tacit::presentation::Workspace {
                    camera: tacit::camera::Camera {
                        zoom: self.camera_zoom.get(),
                        pan: self.camera_pan.get(),
                    },
                    expanded: self.transcript_expanded,
                    following: self.transcript_following,
                    transcript_scroll: self.transcript_scroll.get(),
                }),
                session: self.projection.session.clone(),
                render_time: Some(self.art.now),
                session_title: self.session_name.clone(),
                direction_mode: self.direction_mode,
                direction_draft: self.direction_draft.text.clone(),
                direction_status: self.direction_status.clone(),
                live_text: self.live_text.clone(),
                draft: self.draft.text.clone(),
                selected: self.selected,
                style: self.art_style,
                story: self.story,
                garden,
                artwork,
                busy: self.busy,
                settled_at: self.settled_at,
                organizer_status: self.organizer_status.clone(),
                voice_status: self.voice_status.clone(),
                art_status: self.gallery.status.clone(),
                map_scroll: self.map_scroll.get(),
                story_scroll: self.story_scroll.get(),
                inspector_scroll: self.inspector_scroll.get(),
                viewport: self.viewport,
                map_viewport: self.map_viewport,
                reduced_motion: self.reduced_motion,
            };
            if let Some(frame) = pixels {
                journal.present_pixels(journal.now_ms(), scene, frame)?;
            } else {
                journal.present_scene(journal.now_ms(), scene)?;
            }
            // Presentation commits cannot change session content.
            self.projection = journal.projection.clone();
            Ok(())
        })();
        if let Err(error) = result {
            self.read_only = true;
            self.status =
                format!("Timeline write failed: {error}. Editing stopped to protect replay.");
            if let Some(journal) = &self.journal {
                self.projection = journal.projection.clone();
            }
            return Err(self.status.clone());
        }
        Ok(())
    }
    fn restore_scene(&mut self, scene: tacit::timeline::Scene, now: f64) {
        let projection = self.journal.as_ref().map(|journal| {
            if self.replay.is_some() {
                journal
                    .at((now * 1000.0).round() as u64)
                    .expect("validated timeline")
            } else {
                journal.projection.clone()
            }
        });
        self.restore_projected_scene(scene, now, projection);
    }
    fn restore_projected_scene(
        &mut self,
        scene: tacit::timeline::Scene,
        now: f64,
        projection: Option<tacit::timeline::Projection>,
    ) {
        self.modern_ui = self.replay.is_none() || scene.workspace.is_some();
        if let Some(w) = &scene.workspace {
            self.camera_zoom.set(w.camera.zoom);
            self.camera_pan.set(w.camera.pan);
            self.framing.set(workspace::Framing::Restored);
            self.transcript_expanded = w.expanded;
            self.transcript_following = w.following;
            self.transcript_scroll.set(w.transcript_scroll);
        }
        self.session_name = scene.session_title.clone();
        self.live_text = scene.live_text.clone();
        self.direction_mode = scene.direction_mode;
        self.direction_draft = TextEdit::new(&scene.direction_draft);
        self.direction_status = scene.direction_status.clone();
        let render_now = if self.replay.is_some() {
            scene.render_time.unwrap_or(now)
        } else {
            now
        };
        if let Some(projection) = projection {
            self.projection = projection;
        } else {
            self.projection.session = scene.session.clone();
        }
        if self.replay.is_some() {
            self.projection.session = scene.session;
        }
        self.viewport = scene.viewport;
        self.map_viewport = scene.map_viewport;
        let pixel_gap = self.projection.pixel_capture_active == Some(false)
            && self
                .journal
                .as_ref()
                .is_some_and(|j| (now * 1000.0).round() < j.duration() as f64);
        if self.replay.is_some() && self.pixel_replay && !pixel_gap {
            if let Some(frame) = &self.projection.pixel_frame {
                if self
                    .pixel_image
                    .as_ref()
                    .is_none_or(|(asset, _)| asset != &frame.asset)
                {
                    let loaded = (|| -> std::io::Result<rune::Image> {
                        let path = self.journal.as_ref().unwrap().asset(&frame.asset)?;
                        let image = self.image_cache.load(std::fs::read(path)?);
                        image
                            .wait()
                            .map_err(|e| std::io::Error::other(e.to_string()))?;
                        Ok(image)
                    })();
                    match loaded {
                        Ok(image) => self.pixel_image = Some((frame.asset.clone(), image)),
                        Err(error) => {
                            self.pixel_image = None;
                            self.status = format!("Original frame unavailable: {error}");
                            if let Some(r) = &mut self.replay {
                                r.playing = false;
                            }
                        }
                    }
                }
            } else {
                self.pixel_image = None;
            }
        }
        if self.pixel_replay && pixel_gap {
            self.pixel_image = None;
        }
        self.draft = TextEdit::new(scene.draft);
        self.selected = scene.selected;
        self.art_style = if self.replay.is_some() {
            scene.style
        } else {
            scene.style.current()
        };
        self.story = scene.story;
        self.art = scene.garden;
        self.art.now = render_now;
        self.gallery.now = render_now;
        self.gallery.mural_layout = self.replay.is_none() || scene.mural_layout;
        self.reduced_motion = scene.reduced_motion;
        self.busy = scene.busy;
        self.settled_at = scene.settled_at;
        self.pulse = ((render_now * 3.0).sin() as f32 + 1.0) / 2.0;
        self.organizer_status = scene.organizer_status;
        self.voice_status = scene.voice_status;
        self.gallery.status = scene.art_status;
        self.gallery.layers = scene
            .artwork
            .into_iter()
            .filter_map(|a| {
                // Live editing resumes from the archived pixels, even if the PNG cache
                // was pruned. Replay reuses decoded handles without reading bytes per frame.
                let encoded = if self.replay.is_none() && a.mural.is_some() && a.retired.is_none() {
                    self.journal
                        .as_ref()
                        .and_then(|j| j.asset(&a.asset).ok())
                        .and_then(|p| std::fs::read(p).ok())
                        .map(std::sync::Arc::new)
                } else {
                    None
                };
                let image = if let Some(image) = self.replay_images.get(&a.asset) {
                    image.clone()
                } else {
                    let path = self.journal.as_ref()?.asset(&a.asset).ok()?;
                    let bytes = std::fs::read(path).ok()?;
                    let image = self.image_cache.load(bytes);
                    if rune::is_headless() {
                        let _ = image.wait();
                    }
                    self.replay_images.insert(a.asset.clone(), image.clone());
                    image
                };
                self.art_assets.insert(image.id(), a.asset.clone());
                Some(generated_art::Layer {
                    encoded,
                    mural: a.mural,
                    key: a.key,
                    fingerprint: a.fingerprint,
                    slot: a.slot,
                    image,
                    born: a.born,
                    retired: a.retired,
                })
            })
            .collect();
    }
    fn video_busy(&self) -> bool {
        self.video_destination_pending || self.video_export.is_some()
    }
    fn first_video_frame_ms(&self) -> Option<u64> {
        self.journal.as_ref()?.entries.iter().find_map(|entry| {
            entry
                .event
                .leaves()
                .any(|event| matches!(event, tacit::timeline::Event::Pixels { .. }))
                .then_some(entry.at_ms)
        })
    }
    fn replay_start_ms(&self) -> u64 {
        self.pixel_replay
            .then(|| self.first_video_frame_ms())
            .flatten()
            .or_else(|| self.journal.as_ref()?.first_frame_ms())
            .unwrap_or(0)
    }
    fn can_play_session(&self) -> bool {
        self.journal.is_some()
            && (self.replay.is_some() || !self.read_only)
            && !self.voice_in_progress()
            && self.pending_recordings.is_empty()
            && !self.directing()
            && self.queued_direction.is_none()
            && self.desk.busy().is_none()
            && !self.video_busy()
    }
    fn play_session(&mut self) {
        if !self.can_play_session() {
            return;
        }
        if self.replay.is_none() {
            self.toggle_replay();
        }
        if let Some(replay) = &mut self.replay {
            replay.playing = true;
            replay.last_tick = None;
        }
    }
    fn choose_video_file(&mut self, tx: &mut Tx) {
        if !self.can_play_session() || self.first_video_frame_ms().is_none() {
            return;
        }
        let title: String = self
            .session_name
            .chars()
            .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
            .take(64)
            .collect();
        let title = if title.trim().is_empty() {
            "Tacit session"
        } else {
            title.trim()
        };
        let options = rune::FileDialogOptions {
            title: "Save session video".into(),
            file_name: Some(format!("{title}-{}.mkv", tacit::timeline::unix_ms())),
            ..Default::default()
        }
        .filter("Lossless video", &["mkv"]);
        self.video_destination_pending = true;
        tx.save_file(options, |s: &mut State, result, _| {
            s.video_destination_pending = false;
            match result {
                Ok(Some(path)) => s.export_video_to(path),
                Ok(None) => {}
                Err(error) => s.status = format!("Cannot choose a video destination: {error}"),
            }
        });
    }
    fn export_video_to(&mut self, mut output: PathBuf) {
        if !self.can_play_session() || self.first_video_frame_ms().is_none() {
            return;
        }
        if output.extension().is_none() {
            output.set_extension("mkv");
        }
        if output.extension().and_then(|s| s.to_str()) != Some("mkv") {
            self.status = "Choose an .mkv filename for the lossless video".into();
            return;
        }
        if output.exists() {
            self.status = "That file already exists · choose a new video filename".into();
            return;
        }
        // Freeze the journal before the worker reads it. Live capture stays paused
        // until export completes, so the audio and pixels share a stable endpoint.
        if self.replay.is_none() {
            self.toggle_replay();
        }
        if self.replay.is_none() {
            return;
        }
        let Some(journal) = &self.journal else {
            return;
        };
        let source = journal.root.clone();
        let (send, receive) = std::sync::mpsc::channel();
        self.video_export = Some(receive);
        self.status = "Saving video with original audio…".into();
        let wake = self.wake.clone();
        std::thread::spawn(move || {
            let result = tacit::timeline::Journal::read(&source)
                .and_then(|journal| tacit::video_archive::export(&journal, &output))
                .map(|()| output)
                .map_err(|e| e.to_string());
            let _ = send.send(result);
            if let Some(wake) = wake {
                wake();
            }
        });
    }
    fn show_saved_video(&mut self) {
        let Some(path) = &self.saved_video else {
            return;
        };
        #[cfg(target_os = "macos")]
        let result = std::process::Command::new("open")
            .arg("-R")
            .arg(path)
            .status();
        #[cfg(target_os = "windows")]
        let result = std::process::Command::new("explorer")
            .arg(format!("/select,{}", path.display()))
            .status();
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        let result = std::process::Command::new("xdg-open")
            .arg(path.parent().unwrap_or(path))
            .status();
        match result {
            Ok(status) if status.success() => {}
            _ => {
                self.status = format!(
                    "Video saved at {} · could not open its folder",
                    path.display()
                )
            }
        }
    }
    pub fn capturing_pixels(&self) -> bool {
        let aside = self.sessions_open || self.room.open || self.desk.open.is_some();
        self.journal.is_some() && !self.read_only && self.replay.is_none() && !aside
    }
    pub fn capture_failed(&mut self, error: String) {
        self.timeline_event(tacit::timeline::Event::Failure {
            operation: "original video capture".into(),
            message: error.clone(),
        });
        self.read_only = true;
        self.status = format!("Original video capture failed: {error}. Editing stopped.");
    }
    pub fn record_pixels(
        &mut self,
        size: (u32, u32),
        scale: f32,
        pixels: &[u8],
    ) -> Result<(), String> {
        if !self.capturing_pixels() {
            return Err("Original pixel capture is not active".into());
        }
        self.journal
            .as_mut()
            .ok_or("No archive for original pixels")?
            .begin_pixels()
            .map_err(|e| e.to_string())?;
        let raw_hash = *blake3::hash(pixels).as_bytes();
        let asset = if let Some((previous, frame)) = &self.last_pixels
            && previous == &raw_hash
            && (frame.width, frame.height) == size
        {
            frame.asset.clone()
        } else {
            let bytes = tacit::video_archive::png_bytes(size.0, size.1, pixels)
                .map_err(|e| e.to_string())?;
            self.journal
                .as_ref()
                .ok_or("No archive for original pixels")?
                .import_bytes(&bytes, "png")
                .map_err(|e| e.to_string())?
        };
        let frame = tacit::timeline::PixelFrame {
            asset,
            width: size.0,
            height: size.1,
            scale,
            content_hash: tacit::timeline::content_hash(&self.projection.session)
                .map_err(|e| e.to_string())?,
        };
        self.commit_presentation(Some(frame.clone()))?;
        self.last_pixels = Some((raw_hash, frame));
        Ok(())
    }
    fn prepare_replay(&mut self) -> std::io::Result<()> {
        let journal = self
            .journal
            .as_ref()
            .ok_or_else(|| std::io::Error::other("No session archive"))?;
        journal.validate_replay()?;
        if journal.entries.iter().flat_map(|e| e.event.leaves()).any(|e| matches!(e, tacit::timeline::Event::Failure { operation, .. } if operation == "original video capture")) {
            self.status = "Original video is incomplete · available frames can be inspected".into();
        }
        for art in &journal.projection.artwork {
            if !self.replay_images.contains_key(&art.asset) {
                let bytes = std::fs::read(journal.asset(&art.asset)?)?;
                let image = self.image_cache.load(bytes);
                image.wait().map_err(|error| {
                    std::io::Error::other(format!(
                        "Cannot decode replay artwork {}: {error}",
                        art.asset
                    ))
                })?;
                self.replay_images.insert(art.asset.clone(), image);
            }
        }
        Ok(())
    }
    fn toggle_replay(&mut self) {
        if self.archive_only || self.video_busy() {
            return;
        }
        if matches!(
            self.voice_state,
            VoiceState::Recording
                | VoiceState::Starting
                | VoiceState::Finishing
                | VoiceState::Cancelling
        ) || !self.pending_recordings.is_empty()
            || self.directing()
            || self.queued_direction.is_some()
            || self.desk.busy().is_some()
        {
            return;
        }
        if self.replay.take().is_some() {
            if let Some((_, player)) = self.replay_audio.take() {
                player.pause();
            }
            let scene = self.journal.as_ref().map(|j| j.projection.scene());
            if let Some(scene) = scene {
                self.restore_scene(
                    scene,
                    self.journal.as_ref().unwrap().now_ms() as f64 / 1000.0,
                );
            }
            self.read_only = false;
            self.pixel_image = None;
            self.voice_state = VoiceState::Unavailable;
            self.voice_status = "Replay ended · reconnect Hex to record".into();
        } else if self.journal.is_some() && !self.read_only {
            if let Err(error) = self.journal.as_mut().unwrap().end_pixels() {
                self.capture_failed(error.to_string());
                return;
            }
            self.record_presentation("replay boundary");
            if self.read_only {
                return;
            }
            if let Err(error) = self.prepare_replay() {
                self.status = format!("Cannot replay: {error}");
                return;
            }
            self.gallery.suspend();
            self.pixel_replay = self.first_video_frame_ms().is_some();
            self.replay = Some(Replay {
                at_ms: self.replay_start_ms(),
                playing: false,
                last_tick: None,
                last_projected: None,
            });
            self.read_only = true;
        }
        if let Some(wake) = &self.wake {
            wake();
        }
    }
    fn seek_replay(&mut self, delta: i64) {
        let end = self.journal.as_ref().map_or(0, |j| j.duration());
        let start = self.replay_start_ms();
        if let Some(replay) = &mut self.replay {
            replay.at_ms = replay
                .at_ms
                .saturating_add_signed(delta)
                .min(end)
                .max(start);
            replay.last_tick = None;
        }
        if let Some((_, player)) = self.replay_audio.take() {
            player.pause();
        }
    }
    fn next_replay_event(&mut self) {
        if let (Some(journal), Some(replay)) = (&self.journal, &mut self.replay) {
            replay.at_ms = journal
                .entries
                .iter()
                .find(|e| e.at_ms > replay.at_ms)
                .map_or(journal.duration(), |e| e.at_ms);
            replay.last_tick = None;
            if let Some((_, player)) = self.replay_audio.take() {
                player.pause();
            }
        }
    }
    fn replay_caption(&self) -> String {
        let (Some(j), Some(r)) = (&self.journal, &self.replay) else {
            return String::new();
        };
        j.projection
            .transcripts
            .iter()
            .find_map(|(id, cues, _)| {
                let audio = j.projection.audio.iter().find(|a| &a.id == id)?;
                let time = r.at_ms.checked_sub(audio.start_ms)?;
                cues.iter()
                    .find(|c| time >= c.start_ms && time < c.end_ms)
                    .map(|c| c.text.clone())
            })
            .unwrap_or_else(|| "Session replay · original audio and saved model results".into())
    }
    fn recover_transcripts(&mut self) {
        let Some(j) = &self.journal else {
            return;
        };
        let pending:Vec<_>=j.entries.iter().enumerate().filter_map(|(index,e)| {
            let tacit::timeline::Event::Transcript{recording,text,..}=&e.event else{return None;};
            if j.projection.direction_recordings.contains(recording) || j.projection.speech_segments.contains_key(recording) || text.trim().is_empty() || j.entries.iter().any(|e|matches!(&e.event,tacit::timeline::Event::TranscriptLinked{recording:id,..} if id==recording)){return None;}
            let mut before = tacit::timeline::Projection::default();
            for entry in &j.entries[..index] { before.apply(&entry.event).ok()?; }
            let expected = before.session.next_id;
            Some((recording.clone(),text.clone(),expected))
        }).collect();
        for (recording, text, expected) in pending {
            let id = if self
                .projection
                .session
                .thoughts
                .iter()
                .any(|t| t.id == expected && t.text == text.trim())
            {
                Some(expected)
            } else {
                let direction_mode = self.direction_mode;
                self.direction_mode = false; // This legacy transcript was captured as brainstorming.
                self.receive_voice(
                    VoiceEvent::Transcript(text),
                    self.journal.as_ref().unwrap().now_ms() as f64 / 1000.0,
                );
                self.direction_mode = direction_mode;
                self.selected
            };
            if let Some(thought_id) = id {
                self.timeline_event(tacit::timeline::Event::TranscriptLinked {
                    recording,
                    thought_id,
                });
            }
        }
        if self.direction_draft.text.trim().is_empty()
            && let Some(j) = &self.journal
            && let Some((_, _, text)) = j.projection.transcripts.iter().rev().find(|(id, _, text)| {
                j.projection.direction_recordings.contains(id) && !j.entries.iter().flat_map(|e| e.event.leaves()).any(|e| {
                    matches!(e, tacit::timeline::Event::SessionChanged { change: SessionEvent::Directed { instruction, .. } | SessionEvent::Guided { instruction, .. } } | tacit::timeline::Event::ArtifactChanged { change: tacit::artifact::ArtifactEvent::Guided { instruction, .. }, .. } if instruction.trim() == text.trim())
                })
            }) {
                self.direction_mode = true;
                self.direction_draft = TextEdit::new(text);
                self.direction_status = "Saved spoken direction recovered. Apply it when ready.".into();
        }
    }
    fn retry_transcript(&mut self) {
        let Some(j) = &self.journal else {
            return;
        };
        let Some(audio) = j.projection.audio.iter().rev().find(|a| {
            !j.projection
                .transcripts
                .iter()
                .any(|(id, _, _)| id == &a.id)
        }) else {
            return;
        };
        // Retained originals have recording IDs as filenames, independent of the content-addressed copy.
        let path = j.root.join("recordings").join(format!("{}.wav", audio.id));
        self.voice_command(VoiceCommand::Retry(path));
    }
    fn checkpoint(&mut self) {
        self.revision += 1;
        self.history.push(self.projection.session.clone());
        if self.history.len() > 100 {
            self.history.remove(0);
        }
    }
    fn save(&mut self) {
        self.record_presentation("map edit or model result");
        if self.read_only {
            return;
        }
        if let Some(path) = &self.path {
            self.status = match storage::save(path, &self.projection.session) {
                Ok(()) => {
                    if let Some(base) = &self.library_base {
                        match tacit::sessions::update_automatic_name(
                            base,
                            path,
                            &self.projection.session,
                        ) {
                            Ok(name) => {
                                self.session_name = name.clone();
                                if let Some(entry) =
                                    self.session_entries.iter_mut().find(|e| &e.path == path)
                                {
                                    entry.name = name;
                                }
                            }
                            Err(e) => {
                                self.status = format!(
                                    "Session saved, but its name could not be updated: {e}"
                                );
                                return;
                            }
                        }
                    }
                    "Saved on this device".into()
                }
                Err(e) => format!("Not saved: {e}. Use Retry save."),
            };
        }
    }
    fn capture(&mut self) {
        if self.direction_mode {
            self.submit_direction();
            return;
        }
        if self.read_only || self.draft.text.trim().is_empty() {
            return;
        }
        self.checkpoint();
        let id = self.projection.session.next_id;
        if self
            .dispatch_session(SessionEvent::capture(
                &self.projection.session,
                &self.draft.text,
            ))
            .is_err()
        {
            return;
        }
        self.selected = Some(id);
        self.draft = TextEdit::new("");
        self.save();
    }
    fn move_selected(&mut self) {
        if self.read_only {
            return;
        }
        if let Some(id) = self.selected {
            self.checkpoint();
            let Ok(change) = SessionEvent::correct_placement(&self.projection.session, id) else {
                return;
            };
            if self.dispatch_session(change).is_err() {
                return;
            }
            self.pace.take_over(&self.projection.session);
            self.save();
        }
    }
    /// One edit of the user's own to the selected thought. `own`: it changes the map itself,
    /// so the agent's turns in flight no longer speak for it.
    fn edit_selected(&mut self, change: impl FnOnce(u64) -> SessionEvent, own: bool) {
        if self.read_only {
            return;
        }
        if let Some(id) = self.selected {
            self.checkpoint();
            if self.dispatch_session(change(id)).is_err() {
                return;
            }
            if own {
                self.pace.take_over(&self.projection.session);
            }
            self.save();
        }
    }
    fn unpin_selected(&mut self) {
        self.edit_selected(|id| SessionEvent::Unpinned { id }, false);
    }
    /// Set the selected thought beside the map. It stays selected, so it can come straight back.
    fn park_selected(&mut self) {
        self.edit_selected(|id| SessionEvent::Parked { id }, true);
    }
    /// Return a parked thought to the map, where the agent finds it a branch.
    fn revive_selected(&mut self) {
        self.edit_selected(|id| SessionEvent::Revived { id }, true);
    }
    /// Keep a parked thought off the map until the user says otherwise.
    fn hold_selected(&mut self) {
        self.edit_selected(|id| SessionEvent::Held { id }, false);
    }
    fn remove_selected(&mut self) {
        if self.read_only {
            return;
        }
        if let Some(id) = self.selected.take() {
            self.checkpoint();
            if self.dispatch_session(SessionEvent::Removed { id }).is_err() {
                return;
            }
            self.pace.take_over(&self.projection.session);
            self.save();
        }
    }
    fn undo(&mut self) {
        if self.read_only {
            return;
        }
        // In an artifact, undo is the artifact's own and the map is left alone.
        if self.reading_artifact().is_some() {
            self.undo_artifact();
            return;
        }
        // Guidance that has not reached the map is the latest thing to take back. An answer
        // still on its way finds nobody waiting for it.
        if self.queued_direction.take().is_some() || self.directing() {
            self.pace.dropped(tacit::agent::Tier::Direct);
            self.direction_status = "Guidance cancelled; your instruction is kept here".into();
            if self.agent.is_some() {
                self.organizer_status = AGENT_IDLE.into();
            }
            return;
        }
        self.pending_recordings.clear();
        if let Some(previous) = self.history.pop() {
            self.revision += 1;
            if self
                .dispatch_session(SessionEvent::Restored {
                    session: Box::new(previous),
                    reason: "undo".into(),
                })
                .is_err()
            {
                return;
            }
            self.pace.take_over(&self.projection.session);
            self.selected = None;
            self.save();
        }
    }
}
fn label(content: impl Into<String>, size: f32, color: Color) -> El {
    text(content)
        .font(TextStyle::new(size, 400.0))
        .color(color)
        .wrap()
}
fn button(content: &str, key: &str, action: impl Fn(&mut State) + 'static) -> El {
    label(content, 12.0, INK)
        .key(key)
        .role("button")
        .focusable(true)
        .px(12.0)
        .py(8.0)
        .radius(16.0)
        .hover(kit::wash(1.6))
        .on_press(action)
}
fn enabled(control: El, available: bool) -> El {
    if available {
        control
    } else {
        control.inert().focusable(false).opacity(0.45)
    }
}
fn color(role: Role) -> Color {
    match role {
        Role::Observation => GREEN,
        Role::Question => BLUE,
        Role::Tension => RED,
        Role::Possibility => GOLD,
    }
}
// Small, meaningful line drawings: seeds, a branching path, opposing forces, and a bridge.
fn illustration(role: Role) -> Shape {
    let c = color(role);
    let mut shape = Shape::new();
    match role {
        Role::Observation => {
            let stem = Path::new().move_to([34.0, 55.0]).cubic_to(
                [32.0, 36.0],
                [36.0, 26.0],
                [42.0, 11.0],
            );
            let leaf =
                Path::new()
                    .move_to([35.0, 37.0])
                    .cubic_to([8.0, 38.0], [9.0, 16.0], [35.0, 37.0]);
            let leaf2 =
                Path::new()
                    .move_to([36.0, 29.0])
                    .cubic_to([60.0, 28.0], [64.0, 9.0], [36.0, 29.0]);
            shape = shape
                .stroke_path(&stem, 1.7, LineCap::Round, c)
                .stroke_path(&leaf, 1.4, LineCap::Round, c)
                .stroke_path(&leaf2, 1.4, LineCap::Round, c)
                .line([14.0, 56.0], [55.0, 54.0], 1.4, LineCap::Round, c);
        }
        Role::Question => {
            let path = Path::new().move_to([32.0, 57.0]).cubic_to(
                [31.0, 39.0],
                [13.0, 32.0],
                [13.0, 12.0],
            );
            let branch =
                Path::new()
                    .move_to([29.0, 42.0])
                    .cubic_to([31.0, 24.0], [56.0, 30.0], [56.0, 9.0]);
            shape = shape
                .stroke_path(&path, 1.7, LineCap::Round, c)
                .stroke_path(&branch, 1.7, LineCap::Round, c)
                .stroke(vec![[7.0, 18.0], [13.0, 10.0], [20.0, 18.0]], 1.7, c)
                .stroke(vec![[49.0, 16.0], [56.0, 8.0], [62.0, 16.0]], 1.7, c);
        }
        Role::Tension => {
            shape = shape
                .stroke(
                    vec![[6.0, 17.0], [6.0, 48.0], [25.0, 48.0], [25.0, 17.0]],
                    1.6,
                    c,
                )
                .stroke(
                    vec![[45.0, 17.0], [45.0, 48.0], [64.0, 48.0], [64.0, 17.0]],
                    1.6,
                    c,
                )
                .line([17.0, 31.0], [54.0, 31.0], 1.4, LineCap::Round, c)
                .stroke(vec![[23.0, 26.0], [17.0, 31.0], [23.0, 36.0]], 1.4, c)
                .stroke(vec![[48.0, 26.0], [54.0, 31.0], [48.0, 36.0]], 1.4, c);
        }
        Role::Possibility => {
            let arch =
                Path::new()
                    .move_to([6.0, 44.0])
                    .cubic_to([20.0, 5.0], [51.0, 5.0], [65.0, 44.0]);
            shape = shape.stroke_path(&arch, 1.7, LineCap::Round, c).line(
                [7.0, 44.0],
                [64.0, 44.0],
                1.6,
                LineCap::Round,
                c,
            );
            for x in [19.0, 30.0, 41.0, 52.0] {
                shape = shape.line([x, 24.0], [x, 44.0], 1.1, LineCap::Round, c);
            }
            shape = shape.stroke(
                vec![
                    [4.0, 53.0],
                    [20.0, 51.0],
                    [36.0, 54.0],
                    [53.0, 51.0],
                    [66.0, 53.0],
                ],
                1.0,
                c,
            );
        }
    }
    shape.view_box(72.0, 64.0)
}
fn branch_name(role: Role) -> &'static str {
    match role {
        Role::Observation => "Noticing",
        Role::Question => "Wondering",
        Role::Tension => "Tensions",
        Role::Possibility => "Possibilities",
    }
}
fn short_label(text: &str) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= 58 {
        flat
    } else {
        format!("{}…", flat.chars().take(55).collect::<String>())
    }
}
/// A title as one line, or as two of similar length that can each be centered.
fn balanced(title: &str) -> Vec<String> {
    let words: Vec<&str> = title.split_whitespace().collect();
    let total = title.chars().count();
    if total <= 28 || words.len() < 2 {
        return vec![title.into()];
    }
    let mut seen = 0;
    let split = (1..words.len())
        .min_by_key(|&at| {
            seen += words[at - 1].chars().count() + 1;
            (2 * seen).abs_diff(total + 1)
        })
        .unwrap_or(1);
    vec![words[..split].join(" "), words[split..].join(" ")]
}
fn curve(mut shape: Shape, start: [f32; 2], end: [f32; 2], ink: Color, thick: f32) -> Shape {
    let dx = end[0] - start[0];
    let c1 = [start[0] + dx * 0.48, start[1]];
    let c2 = [end[0] - dx * 0.30, end[1]];
    let at = |t: f32| {
        let u = 1.0 - t;
        [
            u * u * u * start[0]
                + 3.0 * u * u * t * c1[0]
                + 3.0 * u * t * t * c2[0]
                + t * t * t * end[0],
            u * u * u * start[1]
                + 3.0 * u * u * t * c1[1]
                + 3.0 * u * t * t * c2[1]
                + t * t * t * end[1],
        ]
    };
    for i in 0..36 {
        let t = i as f32 / 36.0;
        shape = shape.line(
            at(t),
            at((i + 1) as f32 / 36.0),
            thick * (1.0 - t * 0.65),
            LineCap::Round,
            ink,
        );
    }
    shape
}
struct TreeEntry {
    id: Option<u64>,
    words: String,
    theme: Option<String>,
    parent: Option<String>,
    depth: usize,
}
fn theme_entries(session: &Session, theme: &str, depth: usize, entries: &mut Vec<TreeEntry>) {
    for t in session
        .thoughts
        .iter()
        .filter(|t| t.category.as_deref() == Some(theme))
    {
        entries.push(TreeEntry {
            id: Some(t.id),
            words: t.map_label().into(),
            theme: None,
            parent: Some(theme.into()),
            depth,
        });
    }
    if depth + 1 >= tacit::model::MAX_CATEGORY_DEPTH {
        return;
    }
    for c in session
        .categories
        .iter()
        .filter(|c| c.parent.as_deref() == Some(theme))
    {
        entries.push(TreeEntry {
            id: None,
            words: c.name.clone(),
            theme: Some(c.id.clone()),
            parent: Some(theme.into()),
            depth: depth + 1,
        });
        theme_entries(session, &c.id, depth + 1, entries);
    }
}
fn tree(s: &State, cx: &Cx<State>) -> El {
    let depth = s
        .projection
        .session
        .categories
        .iter()
        .map(|c| {
            s.projection
                .session
                .category_path(Some(&c.id))
                .len()
                .saturating_sub(1)
        })
        .max()
        .unwrap_or(0);
    let indent = depth as f32 * 88.0;
    let mural = s.gallery.mural_layout;
    let width = if mural {
        1300.0 + indent * 2.0
    } else if s.modern_ui {
        1100.0 + indent * 2.0
    } else if s.replay.is_some() && s.map_viewport[0] > 0.0 {
        s.map_viewport[0]
    } else {
        cx.layout_size("map").map_or(920.0, |size| size[0])
    }
    .max(if depth > 0 {
        920.0 + indent * 2.0
    } else {
        700.0
    });
    // Themes carry stable IDs; the original narrative lenses remain the offline fallback.
    let mut groups: Vec<(Option<String>, String, Role)> =
        if s.projection.session.categories.is_empty() {
            Role::ALL
                .into_iter()
                .map(|r| (None, branch_name(r).into(), r))
                .collect()
        } else {
            s.projection
                .session
                .categories
                .iter()
                .filter(|c| c.parent.is_none())
                .enumerate()
                .map(|(i, c)| (Some(c.id.clone()), c.name.clone(), Role::ALL[i % 4]))
                .collect()
        };
    if !s.projection.session.categories.is_empty()
        && (s
            .projection
            .session
            .thoughts
            .iter()
            .any(|t| t.category.is_none())
            || !s.draft.text.trim().is_empty())
    {
        groups.push((None, "Taking root".into(), Role::Observation));
    }
    let matches = |t: &tacit::model::Thought, group: usize| {
        if s.projection.session.categories.is_empty() {
            t.role == groups[group].2
        } else {
            t.category == groups[group].0
        }
    };
    let draft_group = if s.projection.session.categories.is_empty() {
        Role::ALL
            .iter()
            .position(|r| *r == classify(&s.draft.text))
            .unwrap_or(0)
    } else {
        groups.len() - 1
    };
    let entries: Vec<Vec<TreeEntry>> = (0..groups.len())
        .map(|i| {
            let mut entries = Vec::new();
            if let Some(theme) = &groups[i].0 {
                theme_entries(&s.projection.session, theme, 0, &mut entries);
            } else {
                entries.extend(
                    s.projection
                        .session
                        .thoughts
                        .iter()
                        .filter(|t| matches(t, i))
                        .map(|t| TreeEntry {
                            id: Some(t.id),
                            words: t.map_label().into(),
                            theme: None,
                            parent: None,
                            depth: 0,
                        }),
                );
            }
            if !s.draft.text.trim().is_empty() && i == draft_group {
                entries.push(TreeEntry {
                    id: None,
                    words: s.draft.text.clone(),
                    theme: None,
                    parent: groups[i].0.clone(),
                    depth: 0,
                });
            }
            entries
        })
        .collect();
    let counts: Vec<usize> = entries.iter().map(Vec::len).collect();
    let mut offsets = Vec::new();
    let mut height = 0.0f32;
    for pair in counts.chunks(2) {
        offsets.push(height + 55.0);
        height += (pair.iter().copied().max().unwrap_or(1).max(2) as f32 * 72.0 + 100.0).max(230.0);
    }
    height = height.max(if mural { 640.0 } else { 460.0 });
    let center = [width / 2.0, height / 2.0];
    let leaf_w = (width * 0.27).min(255.0);
    let mural_w = (width - 2.0 * (leaf_w + indent + 80.0)).clamp(360.0, 640.0);
    let mural_h = mural_w * 2.0 / 3.0;
    let mural_art = mural
        && s.art_style != Style::Off
        && s.gallery.layers.iter().any(|l| {
            l.key == generated_art::CENTRAL_KEY
                && l.mural.is_some()
                && if cx.is_reduced_motion() {
                    l.retired.is_none()
                } else {
                    l.opacity(s.gallery.now) > 0.0
                }
        });
    let reserve_art = mural_art && s.replay.is_none();
    // Where the lowest idea ends: framing follows the ideas, not the paper beneath them.
    let extent = counts
        .iter()
        .enumerate()
        .map(|(group, count)| offsets[group / 2] + (*count).max(1) as f32 * 72.0 - 18.0)
        .fold(0.0, f32::max);
    // Until a mural arrives, the central idea is the hub every theme grows from.
    let hub = (mural && !mural_art).then(|| {
        [
            center[0],
            if counts.is_empty() {
                center[1]
            } else {
                (9.0 + extent) / 2.0
            },
        ]
    });
    let mut strokes = Vec::new();
    let mut labels = Vec::new();
    for (group, (id, name, role)) in groups.iter().enumerate() {
        let role = *role;
        let left = group % 2 == 0;
        // Toward the middle of the map, where every branch comes from.
        let inward = if left { 1.0 } else { -1.0 };
        let first_y = offsets[group / 2];
        let top = first_y < center[1];
        let ink = color(role);
        let n = counts[group].max(1);
        let fork_y = first_y + ((n - 1) as f32 * 72.0) / 2.0 + 27.0;
        let fork_x = if left {
            leaf_w + 55.0 + indent
        } else {
            width - leaf_w - 55.0 - indent
        };
        let start = if let Some(hub) = hub {
            hub
        } else if reserve_art {
            // Transparent faces and objects must not expose branch strokes: each theme buds
            // beside the mural, level with its own ideas.
            [
                center[0]
                    + if left {
                        -mural_w / 2.0 - 12.0
                    } else {
                        mural_w / 2.0 + 12.0
                    },
                fork_y,
            ]
        } else if mural {
            center
        } else {
            [
                center[0] + if left { -64.0 } else { 64.0 },
                center[1] + if top { -24.0 } else { 24.0 },
            ]
        };
        // Places and strokes are keyed by the branch they belong to: a node that changes
        // branch pops out of one and into the other instead of crossing the map.
        let theme = id.clone().unwrap_or_else(|| format!("lens-{group}"));
        strokes.push(kit::span(
            &s.bearings,
            format!("branch-{group}-{theme}"),
            (start, [fork_x, fork_y]),
            |shape, from, to| curve(shape, from, to, ink, 9.0),
        ));
        let leaf_x = if left {
            12.0 + indent
        } else {
            width - leaf_w - 12.0 - indent
        };
        let mut heading = row()
            .key(format!("theme-heading-{theme}"))
            .gap(8.0)
            .center_y();
        if !mural {
            heading = heading.child(canvas(illustration(role)).size(38.0, 34.0));
        }
        labels.push(kit::place(
            format!("place-{group}-theme-{theme}"),
            [leaf_x, first_y - 46.0],
            heading.child(kit::chip(
                name,
                ink,
                leaf_w - if mural { 0.0 } else { 46.0 },
            )),
        ));
        // Each card meets its twig at a bud on the edge that faces the middle of the map.
        let port = |x: f32, y: f32| [if left { x + leaf_w + 4.0 } else { x - 4.0 }, y + 27.0];
        // Twigs bend inside the clear channel beside their parent's cards, then run straight
        // to their own, so no stroke ever crosses a neighbor's paper.
        let twig = |key: String,
                    (from, reach): ([f32; 2], f32),
                    to: [f32; 2],
                    ink: Color,
                    (thick, bud): (f32, f32)| {
            kit::span(
                &s.bearings,
                format!("twig-{group}-{key}"),
                (from, to),
                |shape, from, to| {
                    let knee = [from[0] - inward * reach, to[1]];
                    let mut shape = curve(shape, from, knee, ink, thick);
                    if (knee[0] - to[0]).abs() >= 0.5 {
                        shape = shape.line(knee, to, thick * 0.37, LineCap::Round, ink);
                    }
                    if bud > 0.0 {
                        shape = shape.line(
                            [to[0] - 0.25, to[1]],
                            [to[0] + 0.25, to[1]],
                            bud,
                            LineCap::Round,
                            ink,
                        );
                    }
                    shape
                },
            )
        };
        let fork = ([fork_x, fork_y], 39.0);
        let entries = &entries[group];
        let mut anchors = std::collections::HashMap::new();
        if let Some(id) = &groups[group].0 {
            anchors.insert(id.clone(), fork);
        }
        if entries.is_empty() {
            labels.push(kit::place(
                format!("place-{group}-empty"),
                [leaf_x, first_y],
                row()
                    .key(format!("empty-branch-{group}"))
                    .w(leaf_w)
                    .h(54.0)
                    .px(14.0)
                    .center_y()
                    .radius(14.0)
                    .fill(ink.alpha(0.05))
                    .border(1.0, ink.alpha(0.16))
                    .child(label("Let a thought take root…", 13.0, MUTED)),
            ));
            strokes.push(twig(
                "empty".into(),
                fork,
                port(leaf_x, first_y),
                ink.alpha(0.4),
                (2.5, 0.0),
            ));
        }
        for (index, entry) in entries.iter().enumerate() {
            let id = entry.id;
            let words = &entry.words;
            let leaf_x = leaf_x - inward * entry.depth as f32 * 88.0;
            let y = first_y + index as f32 * 72.0;
            let end = port(leaf_x, y);
            let parent = entry
                .parent
                .as_ref()
                .and_then(|id| anchors.get(id))
                .copied()
                .unwrap_or(fork);
            // A draft already holds the place of the thought it will become.
            let name = match &entry.theme {
                Some(theme) => format!("theme-{theme}"),
                None => format!("thought-{}", id.unwrap_or(s.projection.session.next_id)),
            };
            strokes.push(twig(
                name.clone(),
                parent,
                end,
                ink,
                if entry.theme.is_some() {
                    (5.0 - entry.depth as f32, 9.0)
                } else if depth == 0 {
                    (3.5, 7.0)
                } else {
                    (2.5, 7.0)
                },
            ));
            let place = format!("place-{group}-{name}");
            if let Some(theme) = &entry.theme {
                // Its own thoughts peel off the incoming branch just before it lands.
                anchors.insert(theme.clone(), ([end[0] + inward * 30.0, end[1]], 30.0));
                labels.push(kit::place(
                    place,
                    [leaf_x, y],
                    kit::bough(
                        col()
                            .key(format!("theme-heading-{theme}"))
                            .w(leaf_w)
                            .h(54.0)
                            .px(14.0)
                            .gap(1.0)
                            .justify_center(),
                        ink,
                    )
                    .child(kit::eyebrow(
                        if entry.depth == 1 {
                            "SUBTHEME"
                        } else {
                            "CONCEPT GROUP"
                        },
                        ink.alpha(0.72),
                    ))
                    .child(kit::caption(words, 15.0, 600.0, ink).truncate()),
                ));
                continue;
            }
            let selected = id.is_some() && id == s.selected;
            let pinned = id.is_some_and(|id| {
                s.projection
                    .session
                    .thoughts
                    .iter()
                    .any(|t| t.id == id && t.pinned)
            });
            let note = match id {
                None => "Growing · Enter to keep".to_string(),
                Some(_) if s.modern_ui => String::from(if pinned { "Pinned" } else { "" }),
                Some(id) => format!("{:02}{}", id, if pinned { " · pinned" } else { "" }),
            };
            let mut node = kit::leaf(
                col()
                    .key(id.map_or_else(|| "draft-preview".into(), |id| format!("thought-{id}")))
                    // A kept draft becomes its thought on the spot; the place it holds does the
                    // arriving and the leaving.
                    .transition(rune::Transition::none())
                    .instant_changes()
                    .w(leaf_w)
                    .h(54.0)
                    .px(14.0)
                    .gap(1.0)
                    .justify_center(),
                ink,
                if selected {
                    1.0
                } else if id.is_none() {
                    0.45
                } else {
                    0.0
                },
            )
            .role("button")
            .focusable(id.is_some())
            .child(
                label(
                    short_label(words),
                    13.5,
                    if id.is_some() { INK } else { MUTED },
                )
                .font(TextStyle::new(13.5, 500.0))
                .wrap_anywhere()
                .max_lines(2),
            );
            if !note.is_empty() {
                node = node.child(kit::caption(note, 10.0, 600.0, ink));
            }
            if let Some(id) = id {
                node = node.on_press(move |s: &mut State| {
                    if s.replay.is_none() {
                        s.selected = Some(id);
                    }
                });
            }
            labels.push(kit::place(place, [leaf_x, y], node));
        }
    }
    // Rounded, overlapping cloud lobes leave a calm interior for the title.
    let p = |x: f32, y: f32| [center[0] + x, center[1] + y];
    let cloud = Path::new()
        .move_to(p(-82.0, -43.0))
        .cubic_to(p(-88.0, -73.0), p(-54.0, -88.0), p(-32.0, -70.0))
        .cubic_to(p(-18.0, -103.0), p(33.0, -100.0), p(45.0, -69.0))
        .cubic_to(p(77.0, -83.0), p(105.0, -61.0), p(96.0, -33.0))
        .cubic_to(p(127.0, -17.0), p(122.0, 25.0), p(96.0, 36.0))
        .cubic_to(p(103.0, 69.0), p(66.0, 88.0), p(43.0, 73.0))
        .cubic_to(p(25.0, 96.0), p(-18.0, 96.0), p(-37.0, 75.0))
        .cubic_to(p(-66.0, 91.0), p(-99.0, 70.0), p(-94.0, 42.0))
        .cubic_to(p(-126.0, 30.0), p(-126.0, -13.0), p(-101.0, -27.0))
        .cubic_to(p(-100.0, -38.0), p(-92.0, -43.0), p(-82.0, -43.0))
        .close();
    let cloud_paper = || {
        canvas(
            Shape::new()
                .fill_path(&cloud, WHITE)
                .stroke_path(&cloud, 2.5, LineCap::Round, GOLD),
        )
        .absolute(0.0, 0.0)
        .size(width, height)
    };
    let synthesis_size = (width - 2.0 * (leaf_w + indent + 26.0)).clamp(250.0, 420.0);
    let synthesis_coverage = if cx.is_reduced_motion() {
        if s.gallery
            .layers
            .iter()
            .any(|l| l.key == generated_art::CENTRAL_KEY && l.retired.is_none())
        {
            1.0
        } else {
            0.0
        }
    } else {
        s.gallery.coverage(generated_art::CENTRAL_KEY)
    };
    // Let the synthesis take visual priority where the inner theme margins overlap it.
    let theme_visibility = |x: f32, y: f32, size: f32| {
        let half = synthesis_size / 2.0;
        if x < center[0] + half
            && x + size > center[0] - half
            && y < center[1] + half
            && y + size > center[1] - half
        {
            1.0 - 0.85 * synthesis_coverage
        } else {
            1.0
        }
    };
    let mut sheet = el().key("tree-sheet").w(width).h(height);
    let mut art_layer = el()
        .key("background-art")
        .absolute(0.0, 0.0)
        .size(width, height);
    if s.art_style != Style::Off && !mural {
        let size = (width / 2.0 - leaf_w - 94.0 - indent).clamp(56.0, 124.0);
        for layer in &s.art.layers {
            if cx.is_reduced_motion() && layer.retiring() {
                continue;
            }
            let slot = layer.concept.slot;
            let left = slot % 2 == 0;
            let x = if left {
                leaf_w + 25.0 + indent
            } else {
                width - leaf_w - 25.0 - size - indent
            };
            let y = offsets.get(slot / 2).copied().unwrap_or(height - 180.0)
                - if slot < 2 { 20.0 } else { 70.0 };
            let pigment = if s.art_style == Style::Ink {
                INK
            } else {
                color(Role::ALL[slot % 4])
            };
            let accent = color(Role::ALL[(slot + 1) % 4]);
            let progress = if cx.is_reduced_motion() {
                1.0
            } else {
                layer.reveal(s.art.now)
            };
            let opacity = if cx.is_reduced_motion() {
                1.0
            } else {
                layer.opacity(s.art.now)
            };
            art_layer = art_layer.child(
                canvas(art::draw(
                    layer.concept.motif,
                    s.art_style,
                    pigment,
                    accent,
                    size,
                    progress,
                ))
                .key(format!("theme-art-{}", layer.serial))
                .absolute(x, y)
                .size(size, size)
                .opacity(
                    opacity
                        * (1.0 - s.gallery.coverage(&layer.concept.key))
                        * theme_visibility(x, y, size),
                ),
            );
        }
    }
    if s.art_style != Style::Off {
        let size = (width / 2.0 - leaf_w - 94.0 - indent).clamp(56.0, 140.0);
        for layer in &s.gallery.layers {
            if mural {
                if layer.key != generated_art::CENTRAL_KEY
                    || layer.mural.is_none()
                    || (cx.is_reduced_motion() && layer.retired.is_some())
                {
                    continue;
                }
                // Crossfade complete scenes; a strip reveal would break continuity.
                let alpha = if cx.is_reduced_motion() {
                    1.0
                } else {
                    layer.opacity(s.gallery.now) * layer.progress(s.gallery.now)
                };
                art_layer = art_layer.child(
                    el().key(format!("generated-{}-{}", layer.key, layer.fingerprint))
                        .absolute(center[0] - mural_w / 2.0, center[1] - mural_h / 2.0)
                        .size(mural_w, mural_h)
                        .opacity(alpha)
                        .pixels(layer.image.pixels()),
                );
                continue;
            }
            if cx.is_reduced_motion() && layer.retired.is_some() {
                continue;
            }
            let slot = layer.slot;
            let x = if slot % 2 == 0 {
                leaf_w + 25.0 + indent
            } else {
                width - leaf_w - 25.0 - size - indent
            };
            let y = offsets.get(slot / 2).copied().unwrap_or(height - 180.0)
                - if slot < 2 { 20.0 } else { 70.0 };
            let central = layer.key == generated_art::CENTRAL_KEY;
            let size = if central { synthesis_size } else { size };
            let (x, y) = if central {
                (center[0] - size / 2.0, center[1] - size / 2.0)
            } else {
                (x, y)
            };
            let progress = if cx.is_reduced_motion() {
                1.0
            } else {
                layer.progress(s.gallery.now)
            };
            let opacity = if cx.is_reduced_motion() {
                1.0
            } else {
                layer.opacity(s.gallery.now)
            };
            let art = el()
                .key(format!("generated-{}-{}", layer.key, layer.fingerprint))
                .absolute(x, y)
                .size(size, size)
                .opacity(
                    opacity * progress.min(0.4) / 0.4
                        * if central {
                            0.82
                        } else {
                            theme_visibility(x, y, size)
                        },
                )
                .child(
                    el().absolute(0.0, 0.0)
                        .size(size, size * progress)
                        .clip_fade(0.0, 0.0, 0.0, if progress < 1.0 { 16.0 } else { 0.0 })
                        .child(
                            el().pixels(layer.image.pixels())
                                .absolute(0.0, 0.0)
                                .size(size, size),
                        ),
                );
            art_layer = art_layer.child(art);
        }
    }
    let mut branches = el().key("tree-branches").size(width, height);
    for stroke in strokes {
        branches = branches.child(stroke);
    }
    if !mural {
        branches = branches.child(cloud_paper().key("tree-cloud"));
    }
    sheet = if mural {
        sheet.child(branches).child(art_layer)
    } else {
        sheet.child(art_layer).child(branches)
    };
    if !mural && synthesis_coverage > 0.0 && s.art_style != Style::Off {
        // Keep the title legible over the synthesis artwork.
        sheet = sheet.child(cloud_paper().key("synthesis-title-mask"));
    }
    for node in labels {
        sheet = sheet.child(node);
    }
    let seeking = s.busy && !cx.is_reduced_motion();
    let eyebrow = row()
        .gap(6.0)
        .center_y()
        .child(kit::icon(kit::Icon::Spark, 11.0, GOLD))
        .child(kit::eyebrow(
            if s.busy {
                "FINDING CONNECTIONS"
            } else {
                "THE CENTRAL IDEA"
            },
            GOLD,
        ))
        .opacity(if seeking { 0.55 + 0.45 * s.pulse } else { 1.0 });
    sheet = sheet.child(if let Some(hub) = hub {
        // The card hugs its title; the box around it only centres the card on the hub.
        let mut card = col()
            .px(26.0)
            .py(15.0)
            .gap(3.0)
            .center()
            .radius(26.0)
            .fill(WHITE)
            .border(1.5, GOLD.alpha(0.55))
            .shadow(1.0, 2.0, INK.alpha(0.05))
            .shadow(10.0, 30.0, GOLD.alpha(0.22))
            .child(eyebrow.mb(3.0));
        for line in balanced(&short_label(&s.projection.session.title)) {
            card = card.child(kit::caption(line, 18.0, 600.0, INK).truncate());
        }
        col()
            .key("central-idea")
            .absolute(hub[0] - 190.0, hub[1] - 60.0)
            .size(380.0, 120.0)
            .center()
            // The hub moves with the branches that start from it.
            .motion(kit::SNAP)
            .motion_intent(rune::MotionIntent::OVERSHOOT)
            .child(card.max_w(380.0))
    } else if mural {
        col()
            .key("central-idea")
            .absolute(center[0] - mural_w / 2.0, center[1] - mural_h / 2.0 - 76.0)
            .size(mural_w, 60.0)
            .center()
            .gap(6.0)
            .child(
                kit::caption(short_label(&s.projection.session.title), 20.0, 600.0, INK).truncate(),
            )
            .child(eyebrow)
    } else {
        col()
            .key("central-idea")
            .absolute(center[0] - 78.0, center[1] - 62.0)
            .w(156.0)
            .h(124.0)
            .center()
            .gap(5.0)
            .child(canvas(illustration(Role::Observation)).size(32.0, 26.0))
            .child(
                label(short_label(&s.projection.session.title), 16.0, INK)
                    .font(TextStyle::new(16.0, 600.0)),
            )
            .child(
                label(
                    if s.busy {
                        "✦  FINDING CONNECTIONS"
                    } else {
                        "THE CENTRAL IDEA"
                    },
                    9.0,
                    GOLD,
                )
                .opacity(if s.busy && !cx.is_reduced_motion() {
                    0.55 + 0.45 * s.pulse
                } else {
                    1.0
                }),
            )
    });
    if s.modern_ui {
        // Frame the ideas and what they grow from, not the unused paper below them.
        let focus = if let Some(hub) = hub {
            extent.max(hub[1] + 60.0) + 9.0
        } else if mural {
            extent.max(center[1] + mural_h / 2.0) + 9.0
        } else {
            height
        };
        return workspace::canvas(s, sheet, [width, focus.min(height)]);
    }
    let map = col()
        .key("map")
        .on_layout(|s: &mut State, rect| {
            if s.replay.is_none() {
                s.map_viewport = [rect[2], rect[3]];
            }
        })
        .on_scroll_offset({
            let offset = s.map_scroll.clone();
            move |pos| {
                offset.set(pos.offset);
            }
        })
        .w(0.0)
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .h_full()
        .child(sheet)
        .scroll(ScrollSpec {
            stick_bottom: false,
        });
    if s.replay.is_some() && s.map_viewport.iter().all(|v| *v > 0.0) {
        map.w(s.map_viewport[0])
            .min_w(s.map_viewport[0])
            .max_w(s.map_viewport[0])
            .h(s.map_viewport[1])
            .min_h(s.map_viewport[1])
            .max_h(s.map_viewport[1])
            .grow(0.0)
    } else {
        map
    }
}
fn save_video_button(s: &State) -> El {
    let has_video = s.first_video_frame_ms().is_some();
    enabled(
        kit::tool(
            Some(kit::Icon::Save),
            if s.video_export.is_some() {
                "Saving video…"
            } else {
                "Save video"
            },
            "export-video",
            |_| {},
        )
        .on_press_tx(State::choose_video_file)
        .help(if has_video {
            "Choose where to save the original video and audio. Live capture pauses while saving."
        } else {
            "This session has no recorded video frames. Scene playback is still available."
        }),
        has_video && s.can_play_session(),
    )
}
fn saved_video_button(s: &State) -> El {
    if let Some(path) = &s.saved_video {
        kit::tool(
            Some(kit::Icon::Folder),
            if cfg!(target_os = "macos") {
                "Show in Finder"
            } else {
                "Show in folder"
            },
            "show-video",
            State::show_saved_video,
        )
        .help(path.display().to_string())
    } else {
        el()
    }
}
fn session_video_controls(s: &State) -> El {
    if s.journal.is_none() || s.replay.is_some() || s.archive_only {
        return el();
    }
    row()
        .gap(2.0)
        .center_y()
        .child(enabled(
            kit::tool(
                Some(kit::Icon::Play),
                if s.first_video_frame_ms().is_some() {
                    "Play video"
                } else {
                    "Play session"
                },
                "replay",
                State::play_session,
            )
            .help(if s.can_play_session() {
                "Watch this session from the beginning with its original audio."
            } else {
                "Finish recording, transcription or map guidance before playback."
            }),
            s.can_play_session(),
        ))
        .child(save_video_button(s))
        .child(saved_video_button(s))
}
fn replay_controls(s: &State) -> El {
    let replay = s.replay.as_ref().unwrap();
    let end = s.journal.as_ref().map_or(0, |j| j.duration());
    // How much of the session has played, as a share of the track.
    let played = if end == 0 {
        0.0
    } else {
        (replay.at_ms as f32 / end as f32).clamp(0.0, 1.0)
    };
    let transport = row()
        .gap(4.0)
        .center_y()
        .child(kit::tool(
            Some(kit::Icon::Rewind),
            "−10s",
            "replay-back",
            |s| s.seek_replay(-10000),
        ))
        .child(kit::primary(
            Some(if replay.playing {
                kit::Icon::Pause
            } else {
                kit::Icon::Play
            }),
            if replay.playing { "Pause" } else { "Play" },
            "replay-play",
            INK,
            |s| {
                let end = s.journal.as_ref().map_or(0, |j| j.duration());
                let start = s.replay_start_ms();
                if let Some(r) = &mut s.replay {
                    if r.at_ms >= end {
                        r.at_ms = start;
                    }
                    r.playing = !r.playing;
                    r.last_tick = None;
                }
            },
        ))
        .child(kit::tool(
            Some(kit::Icon::Forward),
            "+10s",
            "replay-forward",
            |s| s.seek_replay(10000),
        ))
        .child(kit::tool(
            Some(kit::Icon::Next),
            "Next event",
            "replay-next",
            State::next_replay_event,
        ))
        .child(
            kit::caption(
                format!(
                    "{} / {}",
                    tacit::timeline::timestamp(replay.at_ms),
                    tacit::timeline::timestamp(end)
                ),
                12.5,
                600.0,
                INK,
            )
            .ml(8.0),
        );
    let actions = row()
        .gap(2.0)
        .center_y()
        .child(if s.first_video_frame_ms().is_some() {
            kit::tool(
                Some(kit::Icon::Film),
                if s.pixel_replay {
                    "Scene replay"
                } else {
                    "Video playback"
                },
                "replay-renderer",
                |s| {
                    s.pixel_replay = !s.pixel_replay;
                    s.seek_replay(0);
                    if let Some(replay) = &mut s.replay {
                        replay.last_projected = None;
                    }
                },
            )
        } else {
            kit::caption("Scene playback · no recorded video", 11.5, 500.0, MUTED).px(8.0)
        })
        .child(save_video_button(s))
        .child(saved_video_button(s))
        .child(if s.archive_only {
            kit::caption("Saved archive", 11.5, 500.0, MUTED).px(8.0)
        } else {
            enabled(
                kit::tool(
                    Some(kit::Icon::Back),
                    "Back to live",
                    "back-live",
                    State::toggle_replay,
                ),
                !s.video_busy(),
            )
        });
    kit::card(col().key("replay-controls"))
        .gap(10.0)
        .padding(12.0)
        .child(
            row()
                .gap(8.0)
                .center_y()
                .flex_wrap()
                .child(transport)
                .child(el().grow(1.0))
                .child(actions),
        )
        .child(
            row()
                .h(4.0)
                .mx(6.0)
                .radius(2.0)
                .fill(kit::wash(1.6))
                .clip_rounded(2.0)
                .child(el().w(0.0).grow(played).h_full().fill(GREEN))
                .child(el().w(0.0).grow(1.0 - played)),
        )
        .child(
            label(s.replay_caption(), 11.5, MUTED)
                .px(6.0)
                .wrap_anywhere(),
        )
}
fn sessions_button(s: &State) -> El {
    if s.library_base.is_none() {
        return el();
    }
    kit::tool(Some(kit::Icon::Sidebar), "Sessions", "sessions", |s| {
        if !s.read_only
            && s.replay.is_none()
            && let Some(journal) = &mut s.journal
            && let Err(e) = journal.end_pixels()
        {
            s.status = format!("Cannot pause capture: {e}");
            return;
        }
        s.refresh_sessions();
        s.session_name_edit = TextEdit::new(&s.session_name);
        s.sessions_open = !s.sessions_open;
    })
}
fn sessions_view(s: &State) -> El {
    let mut items = col().gap(8.0).grow(1.0).min_h(0.0).scroll(ScrollSpec {
        stick_bottom: false,
    });
    for (index, entry) in s.session_entries.iter().enumerate() {
        let path = entry.path.clone();
        let current = s.path.as_ref() == Some(&path);
        items = items.child(
            button(
                &format!(
                    "{}{}",
                    entry.name,
                    if current { "  ·  current" } else { "" }
                ),
                &format!("session-{index}"),
                move |s| s.switch_session(path.clone()),
            )
            .fill(if current { LINE } else { WHITE }),
        );
    }
    col()
        .w_full()
        .h_full()
        .padding(28.0)
        .gap(18.0)
        .fill(PAPER)
        .child(
            row()
                .center_y()
                .child(label("Your sessions", 28.0, INK).grow(1.0))
                .child(button("Back", "sessions-back", |s| s.sessions_open = false)),
        )
        .child(label(
            "Separate thoughts, recordings, artwork, and replay history for every session.",
            14.0,
            MUTED,
        ))
        .child(items)
        .child(
            text_input(&s.session_name_edit, TextStyle::new(16.0, 400.0))
                .key("session-name")
                .h(44.0)
                .color(INK)
                .placeholder("Session name", MUTED)
                .on_edit(|s: &mut State| &mut s.session_name_edit),
        )
        .child(
            row()
                .gap(12.0)
                .child(button(
                    "New session",
                    "session-create",
                    State::create_session,
                ))
                .child(button(
                    "Rename current",
                    "session-rename",
                    State::rename_session,
                )),
        )
        .child(label(s.status.clone(), 12.0, MUTED))
}
fn legacy_view(s: &State, cx: &mut Cx<State>) -> El {
    if s.sessions_open {
        return sessions_view(s);
    }
    if s.replay.is_some() {
        cx.reduced_motion(s.reduced_motion);
    }
    let reduced_motion = cx.is_reduced_motion();
    let wide = if s.replay.is_some() {
        s.viewport[0] >= 1080.0
    } else {
        cx.layout_size("root").is_none_or(|size| size[0] >= 1080.0)
    };
    let header = row()
        .w_full()
        .center_y()
        .gap(16.0)
        .child(label("tacit", 32.0, INK).font(TextStyle::new(32.0, 500.0).tracking(-1.5)))
        .child(
            label(
                if !s.session_name.is_empty() {
                    &s.session_name
                } else {
                    "A FIELD GUIDE TO YOUR THINKING"
                },
                10.0,
                MUTED,
            )
            .grow(1.0),
        )
        .child(sessions_button(s))
        .child(button(
            if s.story {
                "Show map"
            } else {
                "Read the thread"
            },
            "toggle-story",
            |s| {
                if s.replay.is_none() {
                    s.story = !s.story;
                }
            },
        ))
        .child(button(s.art_style.label(), "art-style", |s| {
            if s.replay.is_none() {
                s.art_style = s.art_style.toggle();
            }
        }))
        .child(button("Undo", "undo", State::undo));
    let title = col()
        .gap(8.0)
        .child(label("Let your thoughts branch out.", 20.0, INK))
        .child(label(
            format!(
                "{} thoughts  /  one living tree  /  follow a branch",
                s.projection.session.thoughts.len()
            ),
            12.0,
            MUTED,
        ));
    let main = if s.story {
        col().key("story").on_scroll_offset({let offset=s.story_scroll.clone();move |p|{offset.set(p.offset);}}).grow(1.0).min_h(0.0).gap(20.0).padding(26.0)
            .child(label("THE THREAD SO FAR", 11.0, GREEN))
            .child(label(s.projection.session.narrative(), 23.0, INK).selectable(true))
            .child(label(if s.projection.session.interpretation.is_some() { "A model interpretation. Bracketed numbers refer to your original thoughts; relationships remain hypotheses." } else { "A reading order assembled from your words, not an inferred causal explanation." }, 12.0, MUTED))
            .scroll(ScrollSpec { stick_bottom: false })
    } else {
        tree(s, cx)
    };
    let mut workspace = row().h(0.0).grow(1.0).min_h(0.0).gap(28.0).child(main);
    if wide {
        workspace = workspace
            .child(el().w(1.0).h_full().fill(LINE))
            .child(inspector(s));
    }
    let draft_role = classify(&s.draft.text);
    let mut voice_controls = row().gap(8.0).center_y().child(
        label(
            if s.voice_state == VoiceState::Recording {
                format!(
                    "● Listening  {:02}:{:02}",
                    s.voice_seconds / 60,
                    s.voice_seconds % 60
                )
            } else {
                s.voice_status.clone()
            },
            12.0,
            if s.voice_state == VoiceState::Recording {
                RED
            } else {
                MUTED
            },
        )
        .grow(1.0)
        .min_w(0.0),
    );
    voice_controls = match s.voice_state {
        VoiceState::Ready => voice_controls.child(
            button("Listen", "voice-start", |s| {
                s.voice_command(VoiceCommand::Start)
            })
            .fill(PAPER),
        ),
        VoiceState::Recording => voice_controls
            .child(if s.direction_mode {
                button("Cancel", "voice-cancel", |s| {
                    s.voice_command(VoiceCommand::Cancel)
                })
            } else {
                el()
            })
            .child(
                button(
                    if s.direction_mode {
                        "Stop & direct"
                    } else {
                        "Finish recording"
                    },
                    "voice-stop",
                    |s| s.voice_command(VoiceCommand::Finish),
                )
                .fill(PAPER),
            ),
        VoiceState::Unavailable => {
            voice_controls.child(button("Reconnect Hex", "voice-check", |s| {
                s.voice_command(VoiceCommand::Check)
            }))
        }
        _ => voice_controls,
    };
    let composer = col()
        .key("composer")
        .child(
            row()
                .center_y()
                .gap(12.0)
                .child(button(
                    if s.direction_mode {
                        "Brainstorm"
                    } else {
                        "Brainstorm ✓"
                    },
                    "mode-brainstorm",
                    |s| {
                        if s.direction_mode {
                            s.toggle_direction();
                        }
                    },
                ))
                .child(button(
                    if s.direction_mode {
                        "Direct the map ✓"
                    } else {
                        "Direct the map"
                    },
                    "mode-direct",
                    |s| {
                        if !s.direction_mode {
                            s.toggle_direction();
                        }
                    },
                ))
                .child(label(
                    if s.direction_mode {
                        "Instructions change the map; they never become thoughts."
                    } else {
                        "Capture ideas · switch to Direct the map for editing instructions"
                    },
                    12.0,
                    MUTED,
                )),
        )
        .child(voice_controls)
        .child(if s.live_text.is_empty() {
            el()
        } else {
            col()
                .gap(3.0)
                .child(label(
                    "LIVE TRANSCRIPT · provisional until the speech segment finishes",
                    10.0,
                    MUTED,
                ))
                .child(
                    label(s.live_text.clone(), 14.0, INK)
                        .key("live-transcript")
                        .max_h(56.0)
                        .scroll(ScrollSpec { stick_bottom: true }),
                )
        })
        .gap(8.0)
        .padding(14.0)
        .fill(WHITE)
        .border(1.0, LINE)
        .radius(12.0)
        .child(
            row()
                .gap(12.0)
                .center_y()
                .child(
                    text_input(
                        if s.direction_mode {
                            &s.direction_draft
                        } else {
                            &s.draft
                        },
                        TextStyle::new(16.0, 400.0),
                    )
                    .key("thought-input")
                    .grow(1.0)
                    .min_w(0.0)
                    .h(44.0)
                    .color(INK)
                    .placeholder(
                        if s.direction_mode {
                            "Move the budget thoughts into Costs; put Decisions first…"
                        } else {
                            "A thought, a question, a loose thread…"
                        },
                        MUTED,
                    )
                    .on_edit(|s: &mut State| {
                        if s.direction_mode {
                            &mut s.direction_draft
                        } else {
                            &mut s.draft
                        }
                    })
                    .on_submit(|s: &mut State, _| s.capture()),
                )
                .child(
                    button(
                        if s.direction_mode {
                            if s.directing() {
                                "Considering…"
                            } else {
                                "Apply direction ↗"
                            }
                        } else {
                            "Keep thought ↗"
                        },
                        "capture",
                        State::capture,
                    )
                    .fill(PAPER),
                ),
        )
        .child(label(
            if s.direction_mode {
                s.direction_status.clone()
            } else if s.draft.text.trim().is_empty() {
                "Enter to keep  ·  Shift+Enter for a new line  ·  your words stay yours".into()
            } else if !s.projection.session.categories.is_empty() {
                "Taking root · keep this thought to find its theme".into()
            } else {
                format!(
                    "Finding a home: {}  ·  suggestion from local rules",
                    draft_role.label()
                )
            },
            11.0,
            MUTED,
        ));
    let mut root = col()
        .key("root")
        .on_layout(move |s: &mut State, rect| {
            if s.replay.is_none() {
                s.viewport = [rect[2], rect[3]];
                s.reduced_motion = reduced_motion;
            }
        })
        .w_full()
        .h_full()
        .padding(28.0)
        .gap(22.0)
        .fill(PAPER)
        .child(header)
        .child(title)
        .child(workspace);
    if !wide {
        root = root.child(compact_inspector(s));
    }
    let composer = if s.replay.is_some() {
        replay_controls(s)
    } else {
        composer
    };
    root.child(composer).child(
        row()
            .w_full()
            .gap(10.0)
            .center_y()
            .child(
                label(
                    format!(
                        "{}  ·  {}{}",
                        s.status,
                        s.organizer_status,
                        if s.gallery.status.is_empty() {
                            String::new()
                        } else {
                            format!("  ·  {}", s.gallery.status)
                        }
                    ),
                    11.0,
                    MUTED,
                )
                .grow(1.0),
            )
            .child(if s.gallery.worker.is_some() {
                button("Retry art", "retry-art", |s| {
                    if s.replay.is_none() {
                        s.gallery.compose()
                    }
                })
            } else {
                el()
            })
            .child(if s.journal.is_some() && !s.archive_only {
                button(
                    if s.replay.is_some() {
                        "Back to live"
                    } else {
                        "Replay"
                    },
                    "replay",
                    State::toggle_replay,
                )
            } else {
                el()
            })
            .child(
                if s.replay.is_none()
                    && s.journal.as_ref().is_some_and(|j| {
                        j.projection.audio.iter().any(|a| {
                            !j.projection
                                .transcripts
                                .iter()
                                .any(|(id, _, _)| id == &a.id)
                        })
                    })
                {
                    button(
                        "Retry transcript",
                        "retry-transcript",
                        State::retry_transcript,
                    )
                } else {
                    el()
                },
            )
            .child(if s.replay.is_none() {
                button("Retry save", "save", State::save)
            } else {
                el()
            }),
    )
}
fn inspector(s: &State) -> El {
    let mut panel = col()
        .key("inspector")
        .on_scroll_offset({
            let offset = s.inspector_scroll.clone();
            move |p| {
                offset.set(p.offset);
            }
        })
        .w(230.0)
        .h_full()
        .gap(16.0)
        .child(label("IN THE MARGIN", 10.0, MUTED))
        .child(label("Follow the thought.", 22.0, INK));
    if let Some(t) = s
        .projection
        .session
        .thoughts
        .iter()
        .chain(s.projection.session.retired.iter().map(|r| &r.thought))
        .find(|t| Some(t.id) == s.selected)
    {
        panel = panel
            .child(label("CONCEPT", 10.0, color(t.role)))
            .child(
                label(
                    t.concept.as_deref().unwrap_or("Concept not yet distilled"),
                    22.0,
                    INK,
                )
                .key("selected-concept")
                .selectable(true),
            )
            .child(label(
                format!("ORIGINAL WORDS · {:02}", t.id),
                10.0,
                color(t.role),
            ))
            .child(
                label(t.text.clone(), 18.0, INK)
                    .key("selected-original")
                    .wrap_anywhere()
                    .selectable(true),
            )
            .child(label(s.projection.session.placement_path(t), 12.0, MUTED))
            .child(
                if s.read_only
                    || s.projection
                        .session
                        .retired
                        .iter()
                        .any(|r| r.thought.id == t.id)
                {
                    el()
                } else {
                    button("Move to next branch", "move", State::move_selected)
                },
            )
            .child(
                if s.read_only
                    || s.projection
                        .session
                        .retired
                        .iter()
                        .any(|r| r.thought.id == t.id)
                {
                    el()
                } else {
                    button("Remove thought", "remove", State::remove_selected)
                },
            );
    } else {
        panel = panel.child(label(
            "Select a thought to inspect its original words or change where it belongs.",
            14.0,
            MUTED,
        ));
    }
    if let Some(retired) = s
        .projection
        .session
        .retired
        .iter()
        .find(|r| Some(r.thought.id) == s.selected)
    {
        panel = panel
            .child(label("PRIOR CONCEPT", 10.0, MUTED))
            .child(label(retired.reason.clone(), 14.0, INK));
        for id in &retired.replaced_by {
            let id = *id;
            panel = panel.child(button(
                &format!("Follow replacement {id}"),
                &format!("replacement-{id}"),
                move |s| s.selected = Some(id),
            ));
        }
    } else if !s.read_only
        && s.projection
            .session
            .thoughts
            .iter()
            .any(|t| Some(t.id) == s.selected && t.pinned)
    {
        panel = panel.child(button("Allow AI to revise", "unpin", State::unpin_selected));
    }
    if !s.projection.session.retired.is_empty() {
        panel = panel.child(label("HOW THE MAP EVOLVED", 10.0, MUTED));
        for retired in s.projection.session.retired.iter().rev() {
            let id = retired.thought.id;
            panel = panel.child(button(
                &retired
                    .thought
                    .concept
                    .clone()
                    .unwrap_or_else(|| format!("Prior thought {id}")),
                &format!("retired-{id}"),
                move |s| s.selected = Some(id),
            ));
        }
    }
    let selected_theme = s
        .projection
        .session
        .thoughts
        .iter()
        .chain(s.projection.session.retired.iter().map(|r| &r.thought))
        .find(|t| Some(t.id) == s.selected)
        .and_then(|t| t.category.as_ref())
        .and_then(|id| {
            s.projection
                .session
                .category_path(Some(id))
                .first()
                .map(|c| format!("theme-{}", c.id))
        });
    if s.art_style != Style::Off
        && let Some(art) = s.gallery.layers.iter().rev().find(|l| {
            l.retired.is_none()
                && if s.gallery.mural_layout {
                    l.mural.is_some() && l.key == generated_art::CENTRAL_KEY
                } else {
                    selected_theme.as_ref().is_none_or(|key| &l.key == key)
                }
        })
    {
        panel = panel.child(label("VISUAL THREAD", 10.0, MUTED)).child(
            el().key("art-detail").pixels(art.image.pixels()).size(
                230.0,
                if s.gallery.mural_layout {
                    230.0 * 2.0 / 3.0
                } else {
                    230.0
                },
            ),
        );
    }
    if let Some(i) = &s.projection.session.interpretation {
        panel = panel.child(label("POSSIBLE CONNECTIONS", 10.0, MUTED));
        for relation in &i.relationships {
            let from = relation.from;
            let to = relation.to;
            panel = panel
                .child(label(
                    format!("{from:02} → {to:02}  {}", relation.label),
                    12.0,
                    GREEN,
                ))
                .child(
                    row()
                        .gap(2.0)
                        .child(button("Source", &format!("source-{from}-{to}"), move |s| {
                            s.selected = Some(from)
                        }))
                        .child(button("Target", &format!("target-{from}-{to}"), move |s| {
                            s.selected = Some(to)
                        })),
                );
        }
    }
    panel
        .child(el().grow(1.0))
        .child(label("An open reading", 15.0, GREEN))
        .child(label(
            "Follow a colored branch from the central idea to your own words.",
            12.0,
            MUTED,
        ))
        .child(label(
            if s.projection.session.categories.is_empty() {
                "Local rules suggest a starting point. You have the final say."
            } else {
                "Themes are suggestions. Move a thought to pin its place."
            },
            12.0,
            MUTED,
        ))
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
}
fn compact_inspector(s: &State) -> El {
    if s.projection
        .session
        .retired
        .iter()
        .any(|r| Some(r.thought.id) == s.selected)
    {
        return inspector(s).max_h(240.0);
    }
    let mut r = row().gap(10.0).center_y();
    if let Some(retired) = s.projection.session.retired.last() {
        let id = retired.thought.id;
        r = r.child(button("Prior concepts", "concept-history", move |s| {
            s.selected = Some(id)
        }));
    }
    if let Some(t) = s
        .projection
        .session
        .thoughts
        .iter()
        .chain(s.projection.session.retired.iter().map(|r| &r.thought))
        .find(|t| Some(t.id) == s.selected)
    {
        r = r
            .child(
                label(
                    format!(
                        "Selected {:02} · {}",
                        t.id,
                        s.projection.session.placement_path(t)
                    ),
                    11.0,
                    MUTED,
                )
                .grow(1.0),
            )
            .child(button("Move lens", "move", State::move_selected))
            .child(button("Remove", "remove", State::remove_selected));
    } else {
        r = r.child(label(
            "Select a branch to inspect its full thought or change its home.",
            11.0,
            MUTED,
        ));
    }
    if let Some(t) = s
        .projection
        .session
        .thoughts
        .iter()
        .chain(s.projection.session.retired.iter().map(|r| &r.thought))
        .find(|t| Some(t.id) == s.selected)
    {
        col()
            .gap(6.0)
            .child(r)
            .child(
                label(
                    t.concept.as_deref().unwrap_or("Concept not yet distilled"),
                    15.0,
                    INK,
                )
                .key("selected-concept")
                .selectable(true),
            )
            .child(
                label(t.text.clone(), 13.0, INK)
                    .key("selected-original")
                    .wrap_anywhere()
                    .selectable(true)
                    .max_h(64.0)
                    .scroll(ScrollSpec {
                        stick_bottom: false,
                    }),
            )
    } else {
        r
    }
}
pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    if s.replay.is_some() && s.pixel_replay {
        workspace::video(s, cx)
    } else if !s.modern_ui {
        legacy_view(s, cx)
    } else {
        workspace::view(s, cx)
    }
}
pub fn on_key(s: &mut State, event: &KeyEvent, tx: &mut Tx) -> bool {
    let reading = s.room.open || s.reading_artifact().is_some() || s.making();
    if s.modern_ui && s.replay.is_none() && !s.story && !reading {
        match event.key {
            Key::Command('+') | Key::Command('=') => {
                s.zoom_center(1.2);
                tx.instant();
                return true;
            }
            Key::Command('-') => {
                s.zoom_center(1.0 / 1.2);
                tx.instant();
                return true;
            }
            Key::Command('0') => {
                s.zoom_center(1.0 / s.camera_zoom.get());
                tx.instant();
                return true;
            }
            Key::Command('*') => {
                s.fit_map();
                tx.instant();
                return true;
            }
            _ => {}
        }
    }
    match event.key {
        Key::Command('s') => {
            s.save();
            true
        }
        Key::Escape => {
            if s.sessions_open {
                s.sessions_open = false;
                return true;
            }
            if s.reading_notes() {
                s.room_back();
                return true;
            }
            if s.making() {
                s.close_artifact();
                return true;
            }
            if s.reading_artifact().is_some() {
                // The dock stays under an artifact, so a recording may be under way.
                if s.voice_state == VoiceState::Recording {
                    s.voice_command(VoiceCommand::Cancel);
                } else {
                    s.artifact_back();
                }
                return true;
            }
            if s.replay.is_some() {
                return true;
            }
            if s.voice_state == VoiceState::Recording {
                s.voice_command(VoiceCommand::Cancel);
            }
            s.selected = None;
            true
        }
        _ => false,
    }
}

/// A dropped file's name as it is shown and journaled: its last component, kept short.
fn file_name(path: &std::path::Path) -> String {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    if name.chars().count() > 60 {
        let start: String = name.chars().take(40).collect();
        let end: String = name.chars().skip(name.chars().count() - 16).collect();
        format!("{start}…{end}")
    } else if name.trim().is_empty() {
        "file".into()
    } else {
        name
    }
}
pub fn setup(s: &mut State, wake: rune::Waker) {
    s.wake = Some(wake.clone());
    s.image_cache = rune::ImageCache::new(wake.clone());
    if s.replay.is_some() {
        s.replay_images.clear();
        if let Err(error) = s.prepare_replay() {
            s.status = format!("Cannot replay exactly: {error}");
            s.replay = None;
            s.read_only = true;
            return;
        }
    }
    if let Some(j) = &s.journal {
        let at = s.replay.as_ref().map_or(j.now_ms(), |r| r.at_ms);
        let scene = if s.replay.is_some() {
            j.replay_scene_at(at).expect("validated presentation")
        } else {
            j.scene_at(at)
        };
        s.restore_scene(scene, at as f64 / 1000.0);
    }
    if s.replay.is_none() {
        s.refresh_sessions();
        s.live_text.clear();
    }
    if s.read_only || rune::is_headless() {
        return;
    }
    s.recover_transcripts();
    let voice_wake = wake.clone();
    let audio_root = s
        .journal
        .as_ref()
        .map(|j| j.root.join("recordings"))
        .unwrap_or_else(|| tacit::timeline::root_for(&storage::default_path()).join("recordings"));
    s.voice_worker = Some(voice::Worker::start(audio_root, move || voice_wake()));
    s.voice_command(VoiceCommand::Check);
    // Text, documents, audio and video are read on this machine, so files can be dropped
    // with no model at all. Images and long files then say that they need one.
    let files = |s: &mut State, config: Option<tacit::organizer::CloudConfig>| {
        // One knowledge base serves every session of the library.
        let knowledge = s.library_base.as_deref().and_then(tacit::knowledge::root);
        if let Some(root) = &knowledge {
            let (reader, woken) = (config.clone(), wake.clone());
            let (config, wake) = (config.clone(), wake.clone());
            let librarian = tacit::knowledge::librarian::Worker::start;
            s.librarian = Some(librarian(root.clone(), config, move || wake()));
            // Questions asked of the notes are answered beside the filing, not after it.
            let researcher = tacit::knowledge::research::Worker::start;
            s.researcher = Some(researcher(reader, move || woken()));
        }
        s.knowledge_root = knowledge;
        let wake = wake.clone();
        s.ingest = Some(tacit::ingest::Worker::start(config, move || wake()));
    };
    let backend = std::env::var("TACIT_ORGANIZER").unwrap_or_default();
    if backend == "offline" {
        files(s, None);
        return;
    }
    let cloud = if backend == "ollama" {
        Ok(None)
    } else {
        tacit::organizer::CloudConfig::from_env()
    };
    match cloud {
        Ok(Some(config)) => {
            s.organizer_status = AGENT_IDLE.into();
            if std::env::var("TACIT_IMAGE_ART").as_deref() != Ok("off") {
                s.gallery.worker = Some(generated_art::Worker::start(config.clone(), wake.clone()));
                s.gallery.status = "Art · ready to compose a mural".into();
            }
            let recording_wake = wake.clone();
            s.recording_worker = Some(tacit::recording::Worker::start(config.clone(), move || {
                recording_wake()
            }));
            files(s, Some(config.clone()));
            let builder_wake = wake.clone();
            s.builder = Some(tacit::expert::worker::Worker::start(
                Some(config.clone()),
                move || builder_wake(),
            ));
            s.agent = Some(tacit::agent::Worker::start(config, move || wake()));
            return;
        }
        Err(error) => {
            s.organizer_status = error;
            files(s, None);
            return;
        }
        Ok(None) => files(s, None),
    }
    if let Ok(model) = std::env::var("TACIT_MODEL")
        && !model.trim().is_empty()
    {
        s.organizer_status = format!("Local model: {model}");
        s.worker = Some(tacit::organizer::Worker::start(model, move || wake()));
    }
}
pub fn poll(s: &mut State, frame_now: f64, tx: &mut Tx) -> bool {
    let mut export_changed = false;
    if let Some(receiver) = &s.video_export {
        match receiver.try_recv() {
            Ok(result) => {
                match result {
                    Ok(path) => {
                        s.status = format!("Video saved: {}", path.display());
                        s.saved_video = Some(path);
                    }
                    Err(error) => s.status = format!("Video export failed: {error}"),
                }
                s.video_export = None;
                export_changed = true;
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                s.status = "Video export stopped unexpectedly".into();
                s.video_export = None;
                export_changed = true;
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                tx.wake_after(std::time::Duration::from_millis(100))
            }
        }
    }
    if s.replay.is_some() {
        let replay = s.replay.as_mut().unwrap();
        if replay.playing {
            if let Some((start, at_ms)) = replay.last_tick {
                replay.at_ms = at_ms.saturating_add(((frame_now - start).max(0.0) * 1000.0) as u64);
            } else {
                replay.last_tick = Some((frame_now, replay.at_ms));
            }
            if let (Some((id, player)), Some(journal)) = (&s.replay_audio, &s.journal)
                && let Some(audio) = journal.projection.audio.iter().find(|a| &a.id == id)
                && replay.at_ms >= audio.start_ms
                && replay.at_ms < audio.start_ms + audio.duration_ms
            {
                match player.state() {
                    rune::PlayerState::Playing => {
                        replay.at_ms = audio.start_ms + (player.time() * 1000.0).round() as u64;
                        replay.last_tick = Some((frame_now, replay.at_ms));
                    }
                    rune::PlayerState::Loading => {
                        replay.at_ms = replay
                            .last_projected
                            .unwrap_or(audio.start_ms)
                            .max(audio.start_ms);
                        replay.last_tick = Some((frame_now, replay.at_ms));
                    }
                    rune::PlayerState::Failed(error) => {
                        replay.playing = false;
                        s.status = format!("Replay stopped: audio unavailable: {error}");
                    }
                    _ => {}
                }
            }
            let end = s.journal.as_ref().map_or(0, |j| j.duration());
            if replay.at_ms >= end {
                replay.at_ms = end;
                replay.playing = false;
            }
            tx.wake_after(std::time::Duration::from_millis(16));
        }
        if !replay.playing {
            replay.last_tick = None;
        }
        let (at, playing) = (replay.at_ms, replay.playing);
        let changed = replay.last_projected != Some(at);
        replay.last_projected = Some(at);
        let projected_scene = if changed {
            s.journal.as_ref().map(|j| {
                let projection = j.at(at).expect("validated timeline");
                let scene = projection.replay_scene().expect("validated presentation");
                (projection, scene)
            })
        } else {
            None
        };
        if let Some((projection, scene)) = projected_scene {
            let scroll = scene.map_scroll;
            let story_scroll = scene.story_scroll;
            let inspector_scroll = scene.inspector_scroll;
            let workspace = scene.workspace.clone();
            s.restore_projected_scene(scene, at as f64 / 1000.0, Some(projection));
            tx.scroll_to_instant("map", scroll[0], scroll[1]);
            tx.scroll_to_instant("story", story_scroll[0], story_scroll[1]);
            tx.scroll_to_instant("inspector", inspector_scroll[0], inspector_scroll[1]);
            if let Some(w) = &workspace {
                tx.scroll_to_instant(
                    "transcript-scroll",
                    w.transcript_scroll[0],
                    w.transcript_scroll[1],
                );
            }
        }
        let audio = s
            .journal
            .as_ref()
            .and_then(|j| {
                j.projection.audio.iter().find(|a| {
                    at.saturating_add(1000) >= a.start_ms && at < a.start_ms + a.duration_ms
                })
            })
            .cloned();
        if let Some(audio) = audio {
            if s.replay_audio
                .as_ref()
                .is_none_or(|(id, _)| id != &audio.id)
            {
                if let Some((_, p)) = s.replay_audio.take() {
                    p.pause();
                }
                if let Some(path) = s.journal.as_ref().and_then(|j| j.asset(&audio.asset).ok()) {
                    let player = rune::Player::audio(path);
                    player.seek(at.saturating_sub(audio.start_ms) as f64 / 1000.0);
                    s.replay_audio = Some((audio.id, player));
                }
            }
            if let Some((_, p)) = &s.replay_audio {
                if let rune::PlayerState::Failed(error) = p.state() {
                    s.status = format!("Replay audio unavailable: {error}");
                }
                let desired = at.saturating_sub(audio.start_ms) as f64 / 1000.0;
                if (p.time() - desired).abs() > 0.15 {
                    p.seek(desired);
                }
                if playing && at >= audio.start_ms {
                    if !p.is_playing() {
                        p.play();
                    }
                } else {
                    p.pause();
                }
            }
        } else if let Some((_, p)) = s.replay_audio.take() {
            p.pause();
        }
        return changed || playing || export_changed;
    }
    let now = s
        .journal
        .as_ref()
        .map_or(frame_now, |j| j.now_ms() as f64 / 1000.0);
    let mut changed = poll_live(s, now, tx);
    while s.steps.front().is_some_and(|step| step.0 <= frame_now) {
        s.projection.session = s.steps.pop_front().expect("a step is due").1;
        changed = true;
    }
    // The compositor commits the final layout and original pixels together. Polling
    // before layout must not serialize and sync a second presentation for that frame.
    if !s.capturing_pixels() {
        s.record_presentation("scene changed");
    }
    changed || export_changed
}
fn poll_live(s: &mut State, now: f64, tx: &mut Tx) -> bool {
    let art_deadline = if s.gallery.mural_layout {
        None
    } else {
        s.art.update(&s.projection.session, now)
    };
    let image_changed = s
        .gallery
        .update(&s.projection.session, s.art_style, s.busy, now, tx);
    let mut changed = image_changed || s.art_active || art_deadline.is_some();
    s.art_active = art_deadline.is_some();
    if s.art_style != Style::Off
        && !s.story
        && let Some(delay) = art_deadline
    {
        tx.wake_after(std::time::Duration::from_secs_f64(delay));
    }
    while let Some(event) = s
        .voice_worker
        .as_ref()
        .and_then(|w| w.receive.try_recv().ok())
    {
        // Words on their way are not a pause, even before they land as a thought.
        if matches!(
            event,
            VoiceEvent::Partial { .. } | VoiceEvent::Segment { .. }
        ) {
            s.pace.speaking(now);
        }
        s.receive_voice(event, now);
        changed = true;
    }
    if s.voice_state == VoiceState::Recording {
        let elapsed = (now - s.voice_started).max(0.0) as u64;
        if elapsed != s.voice_seconds {
            s.voice_seconds = elapsed;
            changed = true;
        }
        tx.wake_after(std::time::Duration::from_millis(500));
    }
    if s.previewed_draft != s.draft.text {
        s.previewed_draft.clone_from(&s.draft.text);
        s.pace.speaking(now);
        if !s.modern_ui && !s.draft.text.trim().is_empty() {
            tx.scroll_into_view("draft-preview");
        }
        changed = true;
    }
    if s.revealed_selection != s.selected {
        s.revealed_selection = s.selected;
        if s.modern_ui && s.selected.is_some() {
            tx.scroll_to_instant("transcript-scroll", 0.0, 0.0);
        }
        if !s.modern_ui
            && let Some(id) = s.selected
        {
            tx.scroll_into_view(format!("thought-{id}"));
        }
        changed = true;
    }
    while let Some(response) = s
        .recording_worker
        .as_ref()
        .and_then(|w| w.receive.try_recv().ok())
    {
        s.receive_recording(response);
        changed = true;
    }
    while let Some(response) = s.ingest.as_ref().and_then(|w| w.receive.try_recv().ok()) {
        s.receive_file(response);
        changed = true;
    }
    while let Some(response) = s.librarian.as_ref().and_then(|w| w.receive.try_recv().ok()) {
        s.receive_knowledge(response);
        changed = true;
    }
    while let Some(response) = s
        .researcher
        .as_ref()
        .and_then(|w| w.receive.try_recv().ok())
    {
        s.receive_research(response);
        changed = true;
    }
    while let Some(response) = s.builder.as_ref().and_then(|w| w.receive.try_recv().ok()) {
        s.receive_build(response);
        changed = true;
    }
    changed |= s.start_waiting_build();
    // Guidance waits for the agent, and without one nothing would ever take it from the queue.
    if (s.read_only || s.agent.is_none()) && s.queued_direction.take().is_some() {
        s.direction_status = "The map agent is not running; your instruction is kept here".into();
        changed = true;
    }
    if s.busy {
        s.pulse = ((now * 3.0).sin() as f32 + 1.0) / 2.0;
        changed = true;
    }
    changed |= if s.agent.is_some() {
        attend(s, now, tx)
    } else if s.worker.is_some() {
        organize_locally(s, now, tx)
    } else {
        std::mem::take(&mut s.busy)
    };
    if s.busy {
        tx.wake_after(std::time::Duration::from_millis(33));
    }
    changed
}
/// The map agent's side of a frame: take in the turns that came back, then ask for the next.
fn attend(s: &mut State, now: f64, tx: &mut Tx) -> bool {
    use tacit::agent::{self, Tier, brief, pace::Due};
    let mut changed = false;
    while !s.read_only
        && let Some(response) = s.agent.as_ref().and_then(|a| a.receive.try_recv().ok())
    {
        changed = true;
        let tier = response.tier;
        if tier == Tier::Direct {
            s.receive_direction(response, now);
            continue;
        }
        let turn = match response.result {
            Ok(turn) if s.pace.current(response.epoch) => turn,
            // Briefed before the user took the map into their own hands.
            Ok(_) => {
                s.pace.dropped(tier);
                if !s.directing() {
                    s.organizer_status = AGENT_IDLE.into();
                }
                continue;
            }
            Err(error) => {
                s.pace.failed(tier, now);
                s.organizer_status = error;
                continue;
            }
        };
        let waiting =
            |s: &State| brief::waiting(&s.projection.session, &s.pending_recordings).len();
        let before = waiting(s);
        // The speaker may have said more since the turn was briefed, so its edits are tried
        // against the map as it is now.
        let outcome = agent::apply(
            &s.projection.session,
            &turn.ops,
            tier,
            &s.pending_recordings,
        );
        let said = report(&s.projection.session, tier, &outcome.ops, &turn.note);
        if !outcome.ops.is_empty() {
            // Filing keeps up with the speaker. A restructure is a step they can undo.
            if tier == Tier::Steward {
                s.checkpoint();
            }
            let change = SessionEvent::Mapped {
                ops: outcome.ops,
                pass: tier.name().into(),
                note: turn.note,
            };
            if let Err(error) = s.dispatch_session(change) {
                if tier == Tier::Steward {
                    s.history.pop();
                }
                s.pace.failed(tier, now);
                s.organizer_status = error;
                continue;
            }
            s.settled_at = now;
            s.save();
        }
        s.pace
            .landed(tier, &s.projection.session, waiting(s) < before, now);
        if turn.escalate.is_some() {
            s.pace.call();
        }
        s.organizer_status = said;
    }
    if s.read_only {
        // Nothing more can be written, so no turn is worth paying for.
        (s.agent, s.busy) = (None, false);
        return true;
    }
    changed |= s.start_queued_direction(now);
    let directing = s.directing();
    match s
        .pace
        .due(&s.projection.session, &s.pending_recordings, now)
    {
        Due::Ask(tier) => {
            if s.ask(tier, None, now) {
                s.organizer_status = match tier {
                    Tier::Place => "Finding a home for your thoughts…",
                    _ => "✦ Stepping back · refining the whole map…",
                }
                .into();
            }
            changed = true;
        }
        Due::At(at) => tx.wake_after(std::time::Duration::from_secs_f64((at - now).max(0.01))),
        Due::Rest => {
            if agent::at_limit(&s.projection.session) && s.organizer_status != agent::AT_LIMIT {
                s.organizer_status = agent::AT_LIMIT.into();
                changed = true;
            }
        }
    }
    if directing && !s.directing() {
        // Its lane went quiet for good, and the pace gave up on it.
        s.direction_status = "The map agent did not answer; your instruction is kept here".into();
        s.organizer_status = AGENT_IDLE.into();
        changed = true;
    }
    let busy = s.agent.is_some() && s.pace.busy();
    changed |= busy != s.busy;
    s.busy = busy;
    changed
}
/// The agent's status line when it has nothing to report.
const AGENT_IDLE: &str = "Map agent · files each thought, steps back in the pauses";
/// What a turn's edits did to the map as it stood in `before`, for the status line.
fn report(
    before: &Session,
    tier: tacit::agent::Tier,
    ops: &[tacit::agent::Op],
    note: &str,
) -> String {
    use tacit::agent::{Op, Tier};
    if tier == Tier::Steward {
        return match (ops.is_empty(), note.trim()) {
            (true, _) => "Stepped back · the map holds as it is".into(),
            (false, "") => "✦ Map refined".into(),
            (false, note) => format!("✦ {note}"),
        };
    }
    let parked = |id: &u64| before.parked.iter().any(|p| p.thought.id == *id);
    let (mut filed, mut back, mut aside) = (0, 0, 0);
    for op in ops {
        match op {
            Op::Place { thought, .. } if parked(thought) => back += 1,
            Op::Place { .. } => filed += 1,
            Op::Park { .. } => aside += 1,
            _ => {}
        }
    }
    let thoughts = |n: usize| format!("{n} thought{}", if n == 1 { "" } else { "s" });
    let mut said = [
        (filed, format!("filed {}", thoughts(filed))),
        (back, format!("brought {} back", thoughts(back))),
        (aside, format!("parked {}", thoughts(aside))),
    ]
    .into_iter()
    .filter_map(|(count, part)| (count > 0).then_some(part))
    .collect::<Vec<_>>()
    .join(" · ");
    if said.is_empty() {
        return "Still weighing where these belong…".into();
    }
    said[..1].make_ascii_uppercase();
    said
}
/// The local model's side of a frame: one pass over the whole map after each change.
fn organize_locally(s: &mut State, now: f64, tx: &mut Tx) -> bool {
    let mut changed = false;
    while let Some(response) = s.worker.as_ref().and_then(|w| w.receive.try_recv().ok()) {
        if response.revision != s.revision {
            continue;
        }
        s.busy = false;
        match response.result.and_then(|interpretation| {
            s.dispatch_session(SessionEvent::Organized {
                interpretation,
                pass: "fast".into(),
            })
        }) {
            Ok(()) => {
                s.organizer_status = "Organized by local model · suggestions".into();
                s.settled_at = now;
                s.save();
            }
            Err(e) => s.organizer_status = format!("{e} · keeping local organization"),
        }
        changed = true;
    }
    if s.observed != s.revision {
        s.observed = s.revision;
        s.due = now + 0.18;
        s.busy = false;
    }
    if s.requested != Some(s.revision) && !s.projection.session.thoughts.is_empty() {
        if now >= s.due {
            let request = tacit::organizer::Request {
                revision: s.revision,
                session: s.projection.session.clone(),
            };
            if s.worker
                .as_ref()
                .is_some_and(|w| w.send.send(request).is_ok())
            {
                s.organizer_status = "Finding a home for your thoughts…".into();
                s.busy = true;
            } else {
                s.organizer_status = "Organizer stopped · local rules remain available".into();
            }
            s.requested = Some(s.revision);
            changed = true;
        } else {
            tx.wake_after(std::time::Duration::from_secs_f64((s.due - now).max(0.01)));
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Mods, Runtime};
    fn runtime(size: (f32, f32)) -> Runtime<State> {
        let mut rt = Runtime::new(
            State::demo(),
            view,
            size,
            Env {
                system_dark: false,
                scale: 1.0,
            },
        );
        rt.poll = Some(poll);
        rt.frame(0.0);
        rt
    }
    fn click(rt: &mut Runtime<State>, key: &str) {
        // Let newly inserted controls finish their entry animation before hit testing.
        rt.frame(1.0);
        // What is not made yet is asked for on the page of what could be made.
        if key.starts_with("build-") && rt.find(key).is_none() && rt.find("make").is_some() {
            click(rt, "make");
            // The page has only just come in, and so have its cards.
            rt.frame(1.5);
        }
        // A card below the fold is scrolled to, as a reader would.
        let card = key.starts_with("build-") || key.starts_with("open-");
        if card && rt.find("catalogue-page").is_some() {
            let (_, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
            let page = tests::rect(rt, "catalogue-page");
            let below = y + 40.0 - (page[1] + page[3]);
            if below > 0.0 {
                let over = (page[0] + page[2] / 2.0, page[1] + page[3] / 2.0);
                let wheel = rune::WheelEvent::new(0.0, -below);
                rt.wheel_event(wheel.at(over.0, over.1).precise(true));
                rt.frame(1.5);
            }
        }
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0);
    }
    #[test]
    fn live_speech_is_incremental_idempotent_and_direction_safe() {
        let mut s = State::empty();
        let id = "recording-live".to_owned();
        s.receive_voice(
            VoiceEvent::Started {
                id: id.clone(),
                started: std::time::Instant::now(),
            },
            0.0,
        );
        s.receive_voice(
            VoiceEvent::Partial {
                id: id.clone(),
                text: "An unfinished".into(),
            },
            0.1,
        );
        assert!(s.projection.session.thoughts.is_empty());
        assert_eq!(s.live_text, "An unfinished");
        let cue = tacit::timeline::Cue {
            start_ms: 0,
            end_ms: 2000,
            text: "An idea about gardens.".into(),
        };
        s.receive_voice(
            VoiceEvent::Segment {
                id: id.clone(),
                segment: 0,
                cue: cue.clone(),
            },
            2.0,
        );
        assert_eq!(s.projection.session.thoughts.len(), 1);
        assert!(s.live_text.is_empty());
        let snapshot = serde_json::to_value(&s.projection.session).unwrap();
        s.receive_voice(
            VoiceEvent::Segment {
                id: id.clone(),
                segment: 0,
                cue: cue.clone(),
            },
            2.1,
        );
        assert_eq!(
            serde_json::to_value(&s.projection.session).unwrap(),
            snapshot
        );
        // Provenance survives removal, so reconnection cannot resurrect the source.
        s.projection.session.thoughts.clear();
        s.receive_voice(
            VoiceEvent::Segment {
                id,
                segment: 0,
                cue: cue.clone(),
            },
            2.2,
        );
        assert!(s.projection.session.thoughts.is_empty());
        s.direction_mode = true;
        s.receive_voice(
            VoiceEvent::Started {
                id: "recording-direct".into(),
                started: std::time::Instant::now(),
            },
            3.0,
        );
        s.receive_voice(
            VoiceEvent::Segment {
                id: "recording-direct".into(),
                segment: 0,
                cue,
            },
            4.0,
        );
        assert!(s.projection.session.thoughts.is_empty());
        assert!(!s.directing());
    }

    fn mural_fixture() -> tacit::artist::Mural {
        tacit::artist::Mural {
            identity: "fixture-session".into(),
            content: "fixture-content".into(),
            render_policy: "fixture-policy".into(),
            direction: tacit::artist::Direction {
                story: "A team struggles to decide who owns a decision".into(),
                connections: vec![tacit::artist::VisualConnection {
                    thought_ids: vec![2],
                    depiction: "Colleagues hesitate over an unclaimed work item".into(),
                }],
                scene: "Colleagues pause over an unclaimed decision in a modern workspace".into(),
                anchors: vec!["The shared project display".into()],
                change: "Show the unresolved handoff, keeping the decision visibly pending".into(),
            },
            evidence: "fixture-evidence".into(),
            artist_model: tacit::artist::MODEL.into(),
            image_model: generated_art::MODEL.into(),
            parent: Some("previous-scene".into()),
        }
    }
    #[test]
    fn mural_has_an_unobstructed_center_and_legacy_replay_keeps_its_title_cloud() {
        for (size, mural) in [(1680.0, 1000.0), (820.0, 640.0)]
            .into_iter()
            .flat_map(|size| [(size, true), (size, false)])
        {
            let mut rt = runtime(size);
            rt.state = State::hierarchy_demo();
            rt.state.gallery.mural_layout = mural;
            let image = rt.state.image_cache.rgba(1, 1, vec![100, 160, 200, 255]);
            image.wait().unwrap();
            rt.state.gallery.layers.push(generated_art::Layer {
                mural: mural.then(mural_fixture),
                encoded: None,
                key: generated_art::CENTRAL_KEY.into(),
                fingerprint: "fixture".into(),
                slot: 0,
                image,
                born: -10.0,
                retired: None,
            });
            rt.frame(1.0);
            let art = rt.find("generated-map-synthesis-fixture").unwrap();
            let title = rt.find("central-idea").unwrap();
            assert!((art.0 - title.0).abs() < 1.0);
            if mural {
                assert!(title.1 < art.1 - 60.0);
                assert!(rt.find("synthesis-title-mask").is_none());
                assert!(rt.find("theme-art-0").is_none());
            } else {
                assert!((art.1 - title.1).abs() < 1.0);
                assert!(rt.find("synthesis-title-mask").is_some());
            }
            assert!(rt.find("thought-1").is_some());
        }
    }

    #[test]
    fn nested_groups_render_once_and_keep_their_parent_order() {
        for size in [(1680.0, 1000.0), (820.0, 640.0)] {
            let mut rt = runtime(size);
            rt.state = State::hierarchy_demo();
            rt.frame(1.0);
            let root = rt.find("theme-heading-time").unwrap();
            let sub = rt.find("theme-heading-meetings").unwrap();
            let group = rt.find("theme-heading-focus").unwrap();
            assert!(root.0 > sub.0 && sub.0 > group.0);
            assert!(root.1 < sub.1 && sub.1 < group.1);
            let mut entries = Vec::new();
            theme_entries(&rt.state.projection.session, "time", 0, &mut entries);
            assert_eq!(entries.iter().filter(|e| e.id == Some(1)).count(), 1);
            assert_eq!(entries.iter().find(|e| e.id == Some(1)).unwrap().depth, 2);
            assert!(rt.find("thought-1").is_some());
        }
    }

    #[test]
    fn selected_concept_and_original_are_available_in_both_layouts() {
        for size in [(1280.0, 860.0), (820.0, 640.0)] {
            let mut rt = runtime(size);
            let original = rt.state.projection.session.thoughts[0].text.clone();
            rt.state.projection.session.thoughts[0].concept = Some("Meeting overload".into());
            rt.frame(1.0);
            click(&mut rt, "thought-1");
            assert!(rt.find("selected-concept").is_some());
            assert!(rt.find("selected-original").is_some());
            assert_eq!(
                rt.state.projection.session.thoughts[0].map_label(),
                "Meeting overload"
            );
            assert_eq!(rt.state.projection.session.thoughts[0].text, original);
        }
    }
    #[test]
    fn direction_speech_never_becomes_a_thought_and_keeps_the_brainstorm_draft() {
        let mut s = State::empty();
        s.direction_mode = true;
        s.draft = TextEdit::new("An unfinished idea");
        s.receive_voice(VoiceEvent::Transcript("Put decisions first".into()), 1.0);
        assert!(s.projection.session.thoughts.is_empty());
        assert_eq!(s.draft.text, "An unfinished idea");
        assert_eq!(s.direction_draft.text, "Put decisions first");
        // No provider: retain instruction, never fall back to capture.
        assert!(!s.directing() && s.queued_direction.is_none());
        s.voice_state = VoiceState::Recording;
        s.toggle_direction();
        assert!(s.direction_mode);
    }
    #[test]
    fn spoken_guidance_resumes_once_after_splitting_and_refines_the_latest_map() {
        use std::sync::mpsc;
        let mut s = State::empty();
        let recording = "Hosting costs doubled. We could remove unused replicas.";
        s.draft = TextEdit::new(recording);
        s.capture();
        s.draft = TextEdit::new("New hires need mentors.");
        s.capture();
        s.pending_recordings.extend([1, 2]);
        let (send, _split_requests) = mpsc::channel();
        let (split_results, receive) = mpsc::channel();
        s.recording_worker = Some(tacit::recording::Worker { send, receive });
        let (_placing, _stewarding, mut requests, answer) = lanes(&mut s);
        s.direction_mode = true;
        let instruction = "Could you separate hiring from infrastructure costs?";
        s.receive_voice(VoiceEvent::Transcript(instruction.into()), 1.0);
        assert_eq!(s.queued_direction.as_deref(), Some(instruction));
        assert_eq!(s.direction_draft.text, instruction);
        assert_eq!(s.projection.session.thoughts.len(), 2);
        poll_live(&mut s, 1.5, &mut Tx::default());
        assert!(!s.directing());
        assert!(requests.try_recv().is_err());

        split_results
            .send(tacit::recording::Response {
                id: 1,
                text: recording.into(),
                result: Ok(vec![
                    "Hosting costs doubled. ".into(),
                    "We could remove unused replicas.".into(),
                ]),
            })
            .unwrap();
        poll_live(&mut s, 2.0, &mut Tx::default());
        assert!(requests.try_recv().is_err());
        // Failed splitting also finishes the wait, using the retained full thought.
        split_results
            .send(tacit::recording::Response {
                id: 2,
                text: "New hires need mentors.".into(),
                result: Err("Synthetic split failure".into()),
            })
            .unwrap();
        poll_live(&mut s, 3.0, &mut Tx::default());
        let request = requests.try_recv().unwrap();
        assert_eq!(request.instruction.as_deref(), Some(instruction));
        assert_eq!(request.session, s.projection.session);
        assert_eq!(request.session.thoughts.len(), 3);
        assert!(s.queued_direction.is_none());
        assert!(s.directing());
        assert!(!s.can_switch_session());
        let before = request.session.clone();
        let mut ops = vec![grow("hiring", "Hiring"), grow("cloud-costs", "Cloud costs")];
        let home = |id| if id == 2 { "hiring" } else { "cloud-costs" };
        ops.extend(before.thoughts.iter().map(|t| file(t.id, home(t.id))));
        let note = "Separated hiring from infrastructure costs.";
        answer.send(directed(&request, ops, note)).unwrap();
        poll_live(&mut s, 4.0, &mut Tx::default());
        assert!(requests.try_recv().is_err());
        assert!(!s.directing());
        assert!(s.direction_draft.text.is_empty());
        assert_eq!(s.direction_status, note);
        assert_eq!(s.projection.session.categories.len(), 2);
        assert_eq!(s.projection.session.directions, [instruction]);
        assert!(
            s.projection
                .session
                .thoughts
                .iter()
                .all(|t| t.category.is_some() && !t.pinned && t.text != instruction)
        );
        s.undo();
        assert_eq!(s.projection.session, before);
    }
    #[test]
    fn undo_cancels_queued_guidance_and_keeps_its_draft() {
        let mut s = State::empty();
        s.pending_recordings.insert(1);
        s.direction_draft = TextEdit::new("Refine these categories");
        let (_placing, _stewarding, mut requests, _answer) = lanes(&mut s);
        s.submit_direction();
        assert!(s.queued_direction.is_some());
        s.undo();
        assert!(s.queued_direction.is_none());
        // The capture it waited for finishes: nothing is left to send.
        s.pending_recordings.clear();
        poll_live(&mut s, 1.0, &mut Tx::default());
        assert_eq!(s.direction_draft.text, "Refine these categories");
        assert!(requests.try_recv().is_err());
        assert!(!s.directing());
    }
    #[test]
    fn undo_takes_back_guidance_in_flight_and_a_late_answer_changes_nothing() {
        let mut s = State::empty();
        s.draft = TextEdit::new("Hosting costs doubled");
        s.capture();
        let (_placing, _stewarding, mut requests, answer) = lanes(&mut s);
        let words = "Start a branch for costs";
        let first = instruct(&mut s, &mut requests, words, 1.0);
        assert!(s.directing() && !s.can_switch_session());
        let before = s.projection.session.clone();
        s.undo();
        // The instruction is what undo took back, not the thought before it.
        assert!(!s.directing());
        assert_eq!(s.projection.session, before);
        assert_eq!(s.direction_draft.text, words);
        let ops = || vec![grow("costs", "Costs"), file(1, "costs")];
        answer.send(directed(&first, ops(), "Done")).unwrap();
        poll_live(&mut s, 2.0, &mut Tx::default());
        assert_eq!(s.projection.session, before);
        // Asked again, it is a new turn: the first answer still counts for nothing.
        let second = instruct(&mut s, &mut requests, words, 3.0);
        answer.send(directed(&first, ops(), "Done")).unwrap();
        poll_live(&mut s, 4.0, &mut Tx::default());
        assert!(s.directing());
        assert_eq!(s.projection.session, before);
        answer.send(directed(&second, ops(), "")).unwrap();
        poll_live(&mut s, 5.0, &mut Tx::default());
        assert!(!s.directing());
        assert_eq!(s.projection.session.categories.len(), 1);
        assert_eq!(s.direction_status, "Guidance applied to the map");
        assert!(s.direction_draft.text.is_empty());
    }
    #[test]
    fn guidance_parks_holds_and_brings_thoughts_back_on_the_users_word() {
        use tacit::agent::{Op, Tier};
        use tacit::model::ParkKind;
        let mut s = State::empty();
        for words in [
            "Signup asks for fourteen fields",
            "Pricing tiers confuse buyers",
            "The coffee machine is broken",
        ] {
            s.draft = TextEdit::new(words);
            s.capture();
        }
        let (mut placing, _stewarding, mut requests, answer) = lanes(&mut s);
        let park = |thought, kind, topic: &str| Op::Park {
            thought,
            kind,
            topic: topic.into(),
            reason: "Not what this session is about".into(),
            concept: Some(format!("Concept {thought}")),
        };
        let parked = |s: &State, id| {
            let lot = s.projection.session.parked.iter();
            lot.filter(|p| p.thought.id == id)
                .map(|p| (p.kind, p.held))
                .next()
        };
        // The agent files one thought and sets two aside on its own judgement.
        poll_live(&mut s, 1.0, &mut Tx::default());
        let asked = placing.try_recv().unwrap();
        let ops = vec![
            grow("signup", "Signup"),
            file(1, "signup"),
            park(2, ParkKind::Later, "Pricing"),
            park(3, ParkKind::OffTopic, "Office"),
        ];
        answer
            .send(turned(asked.epoch, Tier::Place, ops, ""))
            .unwrap();
        poll_live(&mut s, 2.0, &mut Tx::default());
        assert_eq!(parked(&s, 2), Some((ParkKind::Later, false)));
        assert_eq!(parked(&s, 3), Some((ParkKind::OffTopic, false)));
        let agents = s.projection.session.clone();

        let words = "Bring pricing back, keep the coffee machine out, and leave signup for later";
        let request = instruct(&mut s, &mut requests, words, 3.0);
        assert!(request.holds.is_empty());
        let ops = vec![
            grow("pricing", "Pricing"),
            file(2, "pricing"),
            park(3, ParkKind::OffTopic, "Office"),
            park(1, ParkKind::Later, "Signup"),
        ];
        answer
            .send(directed(&request, ops, "Pricing is back on the map"))
            .unwrap();
        poll_live(&mut s, 4.0, &mut Tx::default());
        let session = &s.projection.session;
        let back = session.thoughts.iter().find(|t| t.id == 2).unwrap();
        assert!(back.kept && back.category.as_deref() == Some("pricing"));
        // What the user decided is held against the agent's own later turns.
        assert_eq!(parked(&s, 3), Some((ParkKind::OffTopic, true)));
        assert_eq!(parked(&s, 1), Some((ParkKind::Later, true)));
        assert_eq!(s.direction_status, "Pricing is back on the map");
        assert_eq!(s.organizer_status, "✦ Map follows your guidance");
        // One step back is the parking lot as the agent left it.
        s.undo();
        assert_eq!(s.projection.session, agents);
    }
    #[test]
    fn final_transcript_only_adds_missing_live_windows() {
        let mut s = State::empty();
        s.active_recording = Some("live".into());
        s.projection.audio.push(tacit::timeline::Audio {
            id: "live".into(),
            asset: "audio.wav".into(),
            start_ms: 0,
            duration_ms: 2000,
            sample_rate: 16000,
            samples: 32000,
        });
        let first = tacit::timeline::Cue {
            start_ms: 0,
            end_ms: 1000,
            text: "Plant gardens.".into(),
        };
        let second = tacit::timeline::Cue {
            start_ms: 1000,
            end_ms: 2000,
            text: "Fund libraries.".into(),
        };
        s.receive_speech_segment("live", 0, first.clone());
        let finish = || VoiceEvent::TimedTranscript {
            id: "live".into(),
            text: "Plant gardens. Fund libraries.".into(),
            cues: vec![first.clone(), second.clone()],
        };
        s.receive_voice(finish(), 2.0);
        assert_eq!(s.projection.session.thoughts.len(), 2);
        assert_eq!(s.projection.transcripts.len(), 1);
        assert_eq!(s.projection.speech_segments["live"].len(), 2);
        s.receive_voice(finish(), 2.1);
        assert_eq!(s.projection.session.thoughts.len(), 2);
        assert_eq!(s.projection.transcripts.len(), 1);
    }

    #[test]
    fn recorded_direction_intent_survives_mode_changes_and_is_not_transcript_linked() {
        let mut s = State::empty();
        s.projection.audio.push(tacit::timeline::Audio {
            id: "instruction".into(),
            asset: "audio.wav".into(),
            start_ms: 0,
            duration_ms: 1000,
            sample_rate: 16000,
            samples: 16000,
        });
        s.projection
            .apply(&tacit::timeline::Event::RecordingDirected {
                id: "instruction".into(),
            })
            .unwrap();
        s.direction_mode = false;
        s.receive_voice(
            VoiceEvent::TimedTranscript {
                id: "instruction".into(),
                text: "Rename the map".into(),
                cues: vec![tacit::timeline::Cue {
                    start_ms: 0,
                    end_ms: 1000,
                    text: "Rename the map".into(),
                }],
            },
            1.0,
        );
        assert!(s.projection.session.thoughts.is_empty());
        assert!(s.projection.transcript_links.is_empty());
        assert_eq!(s.projection.transcripts.len(), 1);
        assert!(s.direction_mode);
        assert_eq!(s.direction_draft.text, "Rename the map");
    }
    #[test]
    fn guidance_is_journaled_replayable_undoable_and_lands_once() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = State::open_session(dir.path().join("session.json")).unwrap();
        s.draft = TextEdit::new("A real idea");
        s.capture();
        let (_placing, _stewarding, mut requests, answer) = lanes(&mut s);
        let instruction = "Call this map Research";
        let request = instruct(&mut s, &mut requests, instruction, 1.0);
        let before = s.projection.session.clone();
        let response = || {
            let title = tacit::agent::Op::Title {
                title: "Research".into(),
            };
            directed(&request, vec![title], "Renamed the map to Research")
        };
        answer.send(response()).unwrap();
        poll_live(&mut s, 2.0, &mut Tx::default());
        assert_eq!(s.projection.session.title, "Research");
        assert_eq!(s.projection.session.thoughts, before.thoughts);
        assert_eq!(s.projection.session.directions, [instruction]);
        assert_eq!(s.direction_status, "Renamed the map to Research");
        let j = s.journal.as_ref().unwrap();
        assert_eq!(j.at(j.duration()).unwrap().session, s.projection.session);
        let changed = s.projection.session.clone();
        // The same answer again: nobody is waiting for it any more.
        answer.send(response()).unwrap();
        poll_live(&mut s, 3.0, &mut Tx::default());
        assert_eq!(s.projection.session, changed);
        s.undo();
        assert_eq!(s.projection.session, before);
    }
    #[test]
    fn switching_sessions_preserves_drafts_and_keeps_histories_separate() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().join("session.json");
        let other = tacit::sessions::create(&base, "Second").unwrap();
        let mut state = State::open_session(base.clone()).unwrap();
        state.library_base = Some(base.clone());
        state.draft = TextEdit::new("First thought");
        state.capture();
        state.draft = TextEdit::new("Unfinished draft");
        state.switch_session(other.path.clone());
        assert_eq!(state.path.as_ref(), Some(&other.path));
        assert!(state.projection.session.thoughts.is_empty());
        assert!(state.history.is_empty());
        state.draft = TextEdit::new("Second thought");
        state.capture();
        state.switch_session(base.clone());
        assert_eq!(state.draft.text, "Unfinished draft");
        assert_eq!(state.projection.session.thoughts.len(), 1);
        assert_eq!(state.projection.session.thoughts[0].text, "First thought");
        state.voice_state = VoiceState::Recording;
        state.switch_session(other.path.clone());
        assert_eq!(state.path.as_ref(), Some(&base));
        state.voice_state = VoiceState::Ready;
        let _lock = storage::lock(&other.path).unwrap();
        state.switch_session(other.path);
        assert_eq!(state.path.as_ref(), Some(&base));
        assert_eq!(state.draft.text, "Unfinished draft");
    }

    #[test]
    fn new_session_does_not_inherit_the_rename_field_and_gets_a_topic() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().join("session.json");
        let mut rt = runtime((820.0, 640.0));
        rt.state = State::open_session(base.clone()).unwrap();
        rt.state.library_base = Some(base.clone());
        rt.state.refresh_sessions();
        rt.state.sessions_open = true;
        rt.state.session_name_edit = TextEdit::new("The previous conversation");
        rt.invalidate();
        click(&mut rt, "session-create");
        assert_ne!(rt.state.path.as_ref(), Some(&base));
        assert_eq!(rt.state.session_name, "Conversation 1");
        assert!(rt.state.projection.session.thoughts.is_empty());
        rt.state.draft = TextEdit::new("How should we improve onboarding?");
        rt.state.capture();
        assert_eq!(rt.state.session_name, "How should we improve onboarding?");
        let first = rt.state.path.clone();
        click(&mut rt, "sessions");
        click(&mut rt, "session-create");
        assert_ne!(rt.state.path, first);
        assert!(rt.state.session_name.starts_with("Conversation "));
        rt.state.switch_session(first.unwrap());
        assert_eq!(rt.state.session_name, "How should we improve onboarding?");
    }
    #[test]
    fn failed_journal_write_never_publishes_a_live_edit() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("session.json");
        let journal = tacit::timeline::Journal::open(&path, Session::default()).unwrap();
        drop(journal);
        let mut state = State::empty();
        // The OS rejects writes to this read-only file, exercising the real commit boundary.
        state.journal = Some(tacit::timeline::Journal::read(&path).unwrap());
        state.draft = TextEdit::new("Keep this draft if saving fails");
        let before = state.projection.clone();
        state.capture();
        assert_eq!(state.projection, before);
        assert_eq!(state.draft.text, "Keep this draft if saving fails");
        assert!(state.read_only);
        assert_eq!(
            tacit::timeline::Journal::read(&path).unwrap().projection,
            before
        );
    }
    #[test]
    fn live_capture_and_correction_render_the_committed_projection() {
        let dir = tempfile::tempdir().unwrap();
        let mut state = State::empty();
        state.journal = Some(
            tacit::timeline::Journal::open(&dir.path().join("session.json"), Session::default())
                .unwrap(),
        );
        state.draft = TextEdit::new("An idea");
        state.capture();
        state.move_selected();
        let journal = state.journal.as_ref().unwrap();
        assert_eq!(state.projection, journal.projection);
        assert_eq!(journal.at(journal.duration()).unwrap(), state.projection);
        assert!(journal.entries.iter().any(|e| matches!(
            &e.event,
            tacit::timeline::Event::SessionChanged {
                change: SessionEvent::Captured { .. }
            }
        )));
        assert!(
            !journal
                .entries
                .iter()
                .any(|e| matches!(&e.event, tacit::timeline::Event::Scene { .. }))
        );
    }
    #[test]
    fn regenerated_art_with_the_same_prompt_retains_each_actual_image() {
        use base64::Engine as _;
        for key in ["theme-one", generated_art::CENTRAL_KEY] {
            let dir = tempfile::tempdir().unwrap();
            let mut state = State::empty();
            state.journal = Some(
                tacit::timeline::Journal::open(
                    &dir.path().join("session.json"),
                    Session::default(),
                )
                .unwrap(),
            );
            let mut assets = Vec::new();
            for encoded in [
                "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGP4z8DwHwAFAAH/iZk9HQAAAABJRU5ErkJggg==",
                "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGNgYPj/HwADAgH/5ncLrgAAAABJRU5ErkJggg==",
            ] {
                let bytes = base64::engine::general_purpose::STANDARD
                    .decode(encoded)
                    .unwrap();
                let image = state.image_cache.load(bytes.clone());
                image.wait().unwrap();
                state.gallery.layers = vec![generated_art::Layer {
                    mural: (key == generated_art::CENTRAL_KEY).then(mural_fixture),
                    key: key.into(),
                    fingerprint: "same-prompt".into(),
                    slot: 0,
                    image,
                    encoded: Some(std::sync::Arc::new(bytes.clone())),
                    born: 0.0,
                    retired: None,
                }];
                state.record_presentation("art arrived");
                assert!(!state.read_only);
                let j = state.journal.as_ref().unwrap();
                assert_eq!(j.projection.scene().artwork[0].key, key);
                assert_eq!(
                    j.projection.artwork.last().unwrap().scope
                        == tacit::timeline::ArtworkScope::Map,
                    key == generated_art::CENTRAL_KEY
                );
                let asset = j.projection.scene().artwork[0].asset.clone();
                assert_eq!(std::fs::read(j.asset(&asset).unwrap()).unwrap(), bytes);
                assets.push(asset);
            }
            let saved = state.journal.as_ref().unwrap().projection.scene();
            state.gallery.layers.clear();
            state.restore_scene(saved, 10.0);
            if key == generated_art::CENTRAL_KEY {
                let layer = &state.gallery.layers[0];
                assert_eq!(layer.mural, Some(mural_fixture()));
                assert!(layer.encoded.is_some());
                let reopened =
                    tacit::timeline::Journal::read(&state.journal.as_ref().unwrap().root).unwrap();
                assert_eq!(
                    reopened.projection.scene().artwork[0].mural,
                    Some(mural_fixture())
                );
                assert_eq!(
                    reopened.projection.artwork.last().unwrap().mural,
                    Some(mural_fixture())
                );
            }
            assert_ne!(assets[0], assets[1]);
            state.journal.as_ref().unwrap().validate_assets().unwrap();
        }
    }
    #[test]
    fn replay_uses_saved_projection_and_cannot_edit_live_history() {
        let dir = tempfile::tempdir().unwrap();
        let mut rt = runtime((1280.0, 860.0));
        rt.state.journal = Some(
            tacit::timeline::Journal::open(
                &dir.path().join("session.json"),
                rt.state.projection.session.clone(),
            )
            .unwrap(),
        );
        rt.state.draft = TextEdit::new("A saved idea");
        rt.state.capture();
        rt.state.art_style = Style::Marker;
        rt.state.record_presentation("style");
        let expected = rt.state.projection.session.clone();
        rt.state.toggle_replay();
        let count = rt.state.journal.as_ref().unwrap().entries.len();
        rt.state.seek_replay(i64::MAX);
        rt.frame(0.0);
        assert_eq!(rt.state.projection.session, expected);
        assert_eq!(rt.state.art_style, Style::Marker);
        rt.state.undo();
        rt.state.draft = TextEdit::new("must not be saved");
        rt.state.capture();
        rt.frame(0.1);
        assert_eq!(rt.state.projection.session, expected);
        assert_eq!(rt.state.journal.as_ref().unwrap().entries.len(), count);
        rt.state.toggle_replay();
        assert!(!rt.state.read_only);
        assert_eq!(rt.state.projection.session, expected);
        assert_eq!(rt.state.art_style, Style::Ink);
    }
    fn video_runtime(dir: &std::path::Path, size: (f32, f32)) -> Runtime<State> {
        let mut rt = runtime(size);
        rt.state.session_name = "Make room for meaningful work".into();
        rt.state.journal = Some(
            tacit::timeline::Journal::open(
                &dir.join("session.json"),
                rt.state.projection.session.clone(),
            )
            .unwrap(),
        );
        rt.state
            .record_pixels((2, 2), 1.0, &[255, 0, 0, 255].repeat(4))
            .unwrap();
        let journal = rt.state.journal.as_mut().unwrap();
        let asset = journal
            .import_bytes(
                &tacit::video_archive::png_bytes(2, 2, &[0, 0, 255, 255].repeat(4)).unwrap(),
                "png",
            )
            .unwrap();
        let frame = tacit::timeline::PixelFrame {
            asset,
            width: 2,
            height: 2,
            scale: 1.0,
            content_hash: tacit::timeline::content_hash(&journal.projection.session).unwrap(),
        };
        journal
            .present_pixels(journal.now_ms() + 20_000, journal.projection.scene(), frame)
            .unwrap();
        rt.state.projection = journal.projection.clone();
        rt.invalidate();
        rt.frame(1.0);
        rt
    }
    #[test]
    fn video_actions_play_original_frames_and_restore_live_at_both_sizes() {
        for size in [(820.0, 640.0), (1280.0, 860.0)] {
            let dir = tempfile::tempdir().unwrap();
            let mut rt = video_runtime(dir.path(), size);
            let expected = rt.state.projection.session.clone();
            for key in ["replay", "export-video"] {
                let rect = rt
                    .elements()
                    .iter()
                    .find(|e| e.key.as_deref() == Some(key))
                    .map(|e| e.rect)
                    .unwrap();
                assert!(
                    rect[0] >= 0.0
                        && rect[1] >= 0.0
                        && rect[0] + rect[2] <= size.0 + 1.0
                        && rect[1] + rect[3] <= size.1 + 1.0,
                    "{key} must remain visible at {size:?}: {rect:?}"
                );
            }
            click(&mut rt, "replay");
            rt.frame(1.0); // Playback projection runs on the frame after the action.
            assert!(rt.state.pixel_replay);
            assert!(rt.state.replay.as_ref().unwrap().playing);
            let first_asset = rt.state.pixel_image.as_ref().unwrap().0.clone();
            assert!(!rt.state.capturing_pixels());
            click(&mut rt, "replay-play");
            assert!(!rt.state.replay.as_ref().unwrap().playing);
            click(&mut rt, "replay-forward");
            click(&mut rt, "replay-forward");
            rt.frame(1.0);
            assert_ne!(rt.state.pixel_image.as_ref().unwrap().0, first_asset);
            click(&mut rt, "replay-back");
            rt.frame(1.0);
            assert_eq!(rt.state.pixel_image.as_ref().unwrap().0, first_asset);
            click(&mut rt, "replay-renderer");
            assert!(!rt.state.pixel_replay);
            click(&mut rt, "replay-renderer");
            assert!(rt.state.pixel_replay);
            click(&mut rt, "back-live");
            assert!(rt.state.replay.is_none());
            assert!(rt.state.capturing_pixels());
            assert_eq!(rt.state.projection.session, expected);
        }
    }
    #[test]
    fn save_video_dialog_can_cancel_and_reject_existing_files_without_stopping_capture() {
        let dir = tempfile::tempdir().unwrap();
        let mut rt = video_runtime(dir.path(), (820.0, 640.0));
        click(&mut rt, "export-video");
        let (kind, options) = rt.file_dialog().unwrap();
        assert_eq!(kind, rune::FileDialogKind::Save);
        assert!(
            options
                .file_name
                .as_ref()
                .unwrap()
                .starts_with("Make room for meaningful work-")
        );
        assert!(!rt.state.can_switch_session());
        rt.resolve_file_dialog(None).unwrap();
        rt.frame(1.0);
        assert!(rt.state.capturing_pixels());
        assert!(rt.state.replay.is_none());
        assert!(!rt.state.video_busy());
        let existing = dir.path().join("keep.mkv");
        std::fs::write(&existing, b"keep this file").unwrap();
        click(&mut rt, "export-video");
        rt.resolve_file_dialog(Some(existing.clone())).unwrap();
        rt.frame(1.0);
        assert_eq!(std::fs::read(existing).unwrap(), b"keep this file");
        assert!(rt.state.status.contains("already exists"));
        assert!(rt.state.capturing_pixels());
        assert!(!rt.state.video_busy());
    }
    #[test]
    fn save_video_from_live_exports_to_chosen_path_and_can_return_to_voice() {
        if std::process::Command::new("ffmpeg")
            .arg("-version")
            .output()
            .is_err()
        {
            eprintln!("ffmpeg unavailable; UI codec integration test skipped");
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let mut rt = video_runtime(dir.path(), (820.0, 640.0));
        click(&mut rt, "export-video");
        let destination = dir.path().join("my session video");
        rt.resolve_file_dialog(Some(destination.clone())).unwrap();
        rt.frame(1.0);
        assert!(rt.state.replay.is_some());
        assert!(!rt.state.capturing_pixels());
        if rt.state.video_export.is_some() {
            rt.state.toggle_replay();
            assert!(
                rt.state.replay.is_some(),
                "capture must stay closed during export"
            );
        }
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while rt.state.video_export.is_some() && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(10));
            rt.frame(1.0);
        }
        assert!(!rt.state.video_busy(), "export timed out");
        let output = destination.with_extension("mkv");
        assert_eq!(
            rt.state.saved_video.as_ref(),
            Some(&output),
            "{}",
            rt.state.status
        );
        assert!(std::fs::metadata(&output).unwrap().len() > 0);
        assert!(rt.find("show-video").is_some());
        let probe = std::process::Command::new("ffprobe")
            .args([
                "-v",
                "error",
                "-select_streams",
                "v",
                "-show_entries",
                "stream=codec_name,width,height",
                "-of",
                "csv=p=0",
            ])
            .arg(&output)
            .output()
            .unwrap();
        assert!(probe.status.success());
        assert_eq!(String::from_utf8(probe.stdout).unwrap().trim(), "ffv1,2,2");
        click(&mut rt, "back-live");
        assert!(rt.state.capturing_pixels());
        assert!(rt.find("replay").is_some());
        assert!(rt.find("export-video").is_some());
    }
    #[test]
    fn video_controls_respect_voice_work_and_scene_only_archives() {
        let dir = tempfile::tempdir().unwrap();
        let mut rt = video_runtime(dir.path(), (820.0, 640.0));
        for voice in [
            VoiceState::Starting,
            VoiceState::Recording,
            VoiceState::Finishing,
            VoiceState::Cancelling,
        ] {
            rt.state.voice_state = voice;
            rt.invalidate();
            click(&mut rt, "replay");
            click(&mut rt, "export-video");
            assert!(rt.state.replay.is_none());
            assert!(rt.file_dialog().is_none());
        }
        rt.state.voice_state = VoiceState::Ready;
        rt.state.journal = Some(
            tacit::timeline::Journal::open(
                &dir.path().join("older-session.json"),
                rt.state.projection.session.clone(),
            )
            .unwrap(),
        );
        rt.invalidate();
        click(&mut rt, "export-video");
        assert!(rt.file_dialog().is_none());
        click(&mut rt, "replay");
        assert!(rt.state.replay.is_some());
        assert!(!rt.state.pixel_replay);
        assert!(rt.find("replay-renderer").is_none());
        // Read-only archives retain export controls whenever original frames exist.
        let mut rt = video_runtime(&dir.path().join("read-only"), (820.0, 640.0));
        rt.state.toggle_replay();
        rt.state.archive_only = true;
        rt.invalidate();
        click(&mut rt, "export-video");
        assert!(rt.file_dialog().is_some());
        assert!(rt.find("back-live").is_none());
        rt.resolve_file_dialog(None).unwrap();
        rt.frame(1.0);
    }
    #[test]
    fn the_session_video_keeps_the_frame_of_the_scene_it_stands_in_for() {
        let place = |rt: &Runtime<State>, key: &str| {
            rt.elements()
                .iter()
                .find(|e| e.key.as_deref() == Some(key) && !e.exiting)
                .map(|e| e.target)
                .unwrap_or_else(|| panic!("missing {key}"))
        };
        for size in [(820.0, 640.0), (1280.0, 860.0)] {
            let dir = tempfile::tempdir().unwrap();
            let mut rt = video_runtime(dir.path(), size);
            click(&mut rt, "replay");
            rt.frame(1.0);
            click(&mut rt, "replay-play");
            rt.frame(1.0);
            assert!(rt.state.pixel_replay);
            assert!(!rt.state.replay.as_ref().unwrap().playing);
            // Trading the video for the scene moves neither the controls nor the status.
            let chrome = ["replay-play", "status-bar"];
            let video = chrome.map(|key| place(&rt, key));
            click(&mut rt, "replay-renderer");
            rt.frame(1.0);
            assert!(!rt.state.pixel_replay);
            assert_eq!(chrome.map(|key| place(&rt, key)), video, "{size:?}");
            click(&mut rt, "replay-renderer");
            rt.frame(1.0);
            // The sessions arrive over the video the way they do over the map.
            rt.state.sessions_open = true;
            rt.invalidate();
            rt.frame(1.0);
            rt.frame(1.0);
            let drawer = place(&rt, "session-drawer");
            assert!(
                drawer[0] >= 0.0 && drawer[0] + drawer[2] <= size.0,
                "{drawer:?}"
            );
            assert_eq!(rt.find("sessions-scrim").is_some(), size.0 < 1080.0);
            click(&mut rt, "sessions-back");
            assert!(!rt.state.sessions_open);
            rt.frame(1.0);
            // A stretch with no captured pixels says so from the middle of the stage.
            rt.state.pixel_image = None;
            rt.invalidate();
            rt.frame(1.0);
            let gap = place(&rt, "video-gap");
            let words = rt
                .elements()
                .iter()
                .find(|e| {
                    e.text.as_deref() == Some("No original pixels were captured at this time.")
                })
                .map(|e| e.target)
                .unwrap();
            let middle = |r: [f32; 4]| [r[0] + r[2] / 2.0, r[1] + r[3] / 2.0];
            assert!(
                (middle(words)[0] - middle(gap)[0]).abs() < 1.0,
                "{words:?} {gap:?}"
            );
            assert!(
                words[1] > gap[1] && words[1] + words[3] < gap[1] + gap[3],
                "{words:?} {gap:?}"
            );
            assert!(gap[1] + gap[3] <= place(&rt, "replay-play")[1], "{gap:?}");
        }
    }
    #[test]
    fn a_long_thought_grows_the_composer_and_keeps_send_within_reach() {
        let mut rt = runtime((820.0, 640.0));
        click(&mut rt, "thought-input");
        let rect = |rt: &Runtime<State>, key: &str| {
            rt.elements()
                .iter()
                .find(|e| e.key.as_deref() == Some(key))
                .map(|e| e.rect)
                .unwrap_or_else(|| panic!("missing {key}"))
        };
        let line = rect(&rt, "thought-lines")[3];
        rt.key(KeyEvent {
            key: Key::Text("What if every recurring meeting had to earn its place? ".repeat(12)),
            mods: Mods::default(),
        });
        rt.frame(1.0);
        rt.frame(1.0);
        let lines = rect(&rt, "thought-lines");
        assert!(
            lines[3] > line * 3.5 && lines[3] <= line * 4.0 + 0.5,
            "a long thought shows four lines, then scrolls: {line} -> {}",
            lines[3]
        );
        let map = rect(&rt, "map");
        assert!(map[3] >= 200.0, "the map keeps its room: {map:?}");
        let send = rect(&rt, "capture");
        assert!(send[1] + send[3] <= 640.0 && send[0] + send[2] <= 820.0);
        click(&mut rt, "capture");
        assert_eq!(rt.state.projection.session.thoughts.len(), 7);
        assert!(rt.state.draft.text.is_empty());
        rt.frame(1.0);
        assert!((rect(&rt, "thought-lines")[3] - line).abs() < 0.5);
    }

    #[test]
    fn typing_previews_then_enter_captures_without_losing_original_words() {
        let mut rt = runtime((1280.0, 860.0));
        click(&mut rt, "thought-input");
        rt.key(KeyEvent {
            key: Key::Text("What if we listened first?".into()),
            mods: Mods::default(),
        });
        rt.frame(0.0);
        assert_eq!(rt.state.projection.session.thoughts.len(), 6);
        assert!(rt.find("draft-preview").is_some());
        rt.key(KeyEvent {
            key: Key::Enter,
            mods: Mods::default(),
        });
        rt.frame(1.0);
        assert_eq!(rt.state.projection.session.thoughts.len(), 7);
        assert_eq!(
            rt.state.projection.session.thoughts[6].role,
            Role::Possibility
        );
        assert!(rt.state.draft.text.is_empty());
        click(&mut rt, "undo");
        assert_eq!(rt.state.projection.session.thoughts.len(), 6);
    }
    #[test]
    fn a_starter_opens_the_first_thought_in_its_lens() {
        let open = |state: State, size| {
            let mut rt = Runtime::new(
                state,
                view,
                size,
                Env {
                    system_dark: false,
                    scale: 1.0,
                },
            );
            rt.poll = Some(poll);
            rt.frame(0.0);
            rt
        };
        for (role, _, stem) in workspace::STARTERS {
            assert_eq!(tacit::model::classify(stem), role, "{stem:?}");
        }
        for size in [(820.0, 640.0), (1280.0, 860.0)] {
            let mut rt = open(State::empty(), size);
            assert!(rt.find("empty-map").is_some());
            // Guidance has nothing to organize yet, so a starter returns to brainstorming.
            click(&mut rt, "mode-direct");
            assert!(rt.state.direction_mode);
            click(&mut rt, "starter-possibility");
            assert!(!rt.state.direction_mode);
            assert_eq!(rt.state.draft.text, "What if ");
            assert!(rt.find("empty-map").is_none());
            assert!(rt.find("draft-preview").is_some());
            // The composer holds the keyboard, so the thought continues without another click.
            rt.key(KeyEvent {
                key: Key::Text("we met outside?".into()),
                mods: Mods::default(),
            });
            rt.key(KeyEvent {
                key: Key::Enter,
                mods: Mods::default(),
            });
            rt.frame(1.0);
            let thoughts = &rt.state.projection.session.thoughts;
            assert_eq!(thoughts.len(), 1);
            assert_eq!(thoughts[0].text, "What if we met outside?");
            assert_eq!(thoughts[0].role, Role::Possibility);
        }
        let archive = State {
            read_only: true,
            ..State::empty()
        };
        let rt = open(archive, (820.0, 640.0));
        assert!(rt.find("empty-map").is_some());
        assert!(rt.find("starters").is_none());
    }
    #[test]
    fn selection_correction_delete_and_undo_work_at_minimum_size() {
        let mut rt = runtime((820.0, 640.0));
        click(&mut rt, "thought-1");
        click(&mut rt, "move");
        assert_eq!(rt.state.projection.session.thoughts[0].role, Role::Question);
        assert!(rt.state.projection.session.thoughts[0].pinned);
        click(&mut rt, "remove");
        assert_eq!(rt.state.projection.session.thoughts.len(), 5);
        click(&mut rt, "undo");
        assert_eq!(rt.state.projection.session.thoughts.len(), 6);
        click(&mut rt, "toggle-story");
        assert!(rt.find("story").is_some());
    }
    #[test]
    fn stale_model_results_are_discarded_and_failures_preserve_the_session() {
        use std::sync::mpsc;
        let mut state = State::demo();
        let (request_tx, _requests) = mpsc::channel();
        let (response_tx, response_rx) = mpsc::channel();
        state.worker = Some(tacit::organizer::Worker {
            send: request_tx,
            receive: response_rx,
        });
        state.revision = 2;
        state.observed = 2;
        state.requested = Some(2);
        let before = state.projection.session.clone();
        let proposal = tacit::model::Interpretation {
            categories: vec![],
            title: "Outdated title".into(),
            narrative: "Outdated interpretation".into(),
            assignments: before
                .thoughts
                .iter()
                .map(|t| tacit::model::Assignment {
                    concept: t.concept.clone(),
                    id: t.id,
                    category: None,
                    role: Role::Question,
                })
                .collect(),
            relationships: vec![],
        };
        response_tx
            .send(tacit::organizer::Response {
                revision: 1,
                result: Ok(proposal),
            })
            .unwrap();
        assert!(!poll(&mut state, 1.0, &mut Tx::default()));
        assert_eq!(state.projection.session, before);
        response_tx
            .send(tacit::organizer::Response {
                revision: 2,
                result: Err("test timeout".into()),
            })
            .unwrap();
        assert!(poll(&mut state, 2.0, &mut Tx::default()));
        assert_eq!(state.projection.session, before);
        assert!(state.organizer_status.contains("test timeout"));
    }
    type Asked = tokio::sync::mpsc::UnboundedReceiver<tacit::agent::worker::Request>;
    type Answer = std::sync::mpsc::Sender<tacit::agent::worker::Response>;
    /// A map agent whose lanes the test reads and answers by hand: the placer's, the
    /// steward's, and the one for what the user asks of the map.
    fn lanes(s: &mut State) -> (Asked, Asked, Asked, Answer) {
        let (place, placing) = tokio::sync::mpsc::unbounded_channel();
        let (steward, stewarding) = tokio::sync::mpsc::unbounded_channel();
        let (direct, directing) = tokio::sync::mpsc::unbounded_channel();
        let (answer, receive) = std::sync::mpsc::channel();
        s.agent = Some(tacit::agent::Worker {
            place,
            steward,
            direct,
            receive,
        });
        (placing, stewarding, directing, answer)
    }
    /// The same for a test in which nobody gives the map an instruction.
    fn agent(s: &mut State) -> (Asked, Asked, Answer) {
        let (placing, stewarding, _, answer) = lanes(s);
        (placing, stewarding, answer)
    }
    fn turned(
        epoch: u64,
        tier: tacit::agent::Tier,
        ops: Vec<tacit::agent::Op>,
        note: &str,
    ) -> tacit::agent::worker::Response {
        let turn = tacit::agent::Turn {
            tier,
            ops,
            note: note.into(),
            escalate: None,
            remember: false,
            refused: vec![],
            unmet: 0,
            garbled: false,
            opened: vec![],
            usage: Default::default(),
        };
        tacit::agent::worker::Response {
            epoch,
            tier,
            instruction: None,
            result: Ok(turn),
        }
    }
    /// The agent's answer to the instruction a request carried.
    fn directed(
        request: &tacit::agent::worker::Request,
        ops: Vec<tacit::agent::Op>,
        note: &str,
    ) -> tacit::agent::worker::Response {
        let mut response = turned(request.epoch, tacit::agent::Tier::Direct, ops, note);
        response.instruction = request.instruction.clone();
        response
    }
    /// Type an instruction and let a frame hand it to the agent.
    fn instruct(
        s: &mut State,
        asked: &mut Asked,
        words: &str,
        at: f64,
    ) -> tacit::agent::worker::Request {
        s.direction_draft = TextEdit::new(words);
        s.submit_direction();
        poll_live(s, at, &mut Tx::default());
        asked.try_recv().unwrap()
    }
    fn grow(id: &str, name: &str) -> tacit::agent::Op {
        tacit::agent::Op::Branch {
            id: id.into(),
            name: name.into(),
            parent: None,
        }
    }
    fn file(thought: u64, branch: &str) -> tacit::agent::Op {
        tacit::agent::Op::Place {
            thought,
            branch: branch.into(),
            concept: Some(format!("Concept {thought}")),
            role: None,
        }
    }
    #[test]
    fn the_agent_files_thoughts_at_once_parks_and_steps_back_in_the_pause() {
        use tacit::agent::{Op, Tier};
        let mut s = State::empty();
        let (mut placing, mut stewarding, answer) = agent(&mut s);
        let mut tx = Tx::default();
        poll(&mut s, 0.0, &mut tx);
        assert!(placing.try_recv().is_err());
        for words in [
            "Meetings eat the whole morning",
            "Nobody knows who decides",
            "My bike needs a new chain",
        ] {
            s.draft = TextEdit::new(words);
            s.capture();
        }
        poll(&mut s, 1.0, &mut tx);
        let request = placing.try_recv().expect("asked the moment thoughts wait");
        assert_eq!(request.session, s.projection.session);
        assert!(s.busy && stewarding.try_recv().is_err());
        let park = Op::Park {
            thought: 3,
            kind: tacit::model::ParkKind::Later,
            topic: "Commute".into(),
            reason: "Nothing on the map is about getting to work yet".into(),
            concept: Some("Bike repair".into()),
        };
        let ops = vec![
            grow("time", "Time"),
            file(1, "time"),
            grow("decisions", "Decisions"),
            file(2, "decisions"),
            park,
        ];
        answer
            .send(turned(request.epoch, Tier::Place, ops, ""))
            .unwrap();
        poll(&mut s, 2.0, &mut tx);
        let session = &s.projection.session;
        assert_eq!(session.thoughts[0].category.as_deref(), Some("time"));
        assert_eq!((session.thoughts.len(), session.parked.len()), (2, 1));
        assert_eq!(s.organizer_status, "Filed 2 thoughts · parked 1 thought");
        assert!(!s.busy);
        // Filing keeps up with the speaker; only the three captures are steps to undo.
        assert_eq!(s.history.len(), 3);

        // The steward waits for the talk to pause.
        poll(&mut s, 3.0, &mut tx);
        assert!(stewarding.try_recv().is_err());
        poll(&mut s, 4.1, &mut tx);
        let request = stewarding.try_recv().expect("asked once the talk pauses");
        assert!(s.busy && placing.try_recv().is_err());
        let ops = vec![
            grow("commute", "Commute"),
            file(3, "commute"),
            Op::Narrative {
                narrative: "Mornings go to meetings, and nobody owns decisions.".into(),
            },
        ];
        answer
            .send(turned(
                request.epoch,
                Tier::Steward,
                ops,
                "Brought the commute back",
            ))
            .unwrap();
        poll(&mut s, 5.0, &mut tx);
        assert!(s.projection.session.parked.is_empty());
        assert_eq!(s.projection.session.thoughts.len(), 3);
        assert_eq!(s.organizer_status, "✦ Brought the commute back");
        assert!(!s.busy);

        // A restructure is one step to undo, and the steward then leaves the map alone.
        s.undo();
        assert_eq!(s.projection.session.parked.len(), 1);
        assert!(tacit::agent::brief::narrative(&s.projection.session).is_empty());
        poll(&mut s, 30.0, &mut tx);
        assert!(placing.try_recv().is_err() && stewarding.try_recv().is_err());
    }
    #[test]
    fn turns_from_before_a_user_edit_are_dropped_and_failures_keep_the_map() {
        use tacit::agent::Tier;
        let mut s = State::demo();
        let (mut placing, _stewarding, answer) = agent(&mut s);
        let mut tx = Tx::default();
        poll(&mut s, 0.0, &mut tx);
        let request = placing.try_recv().unwrap();
        // The user takes the map into their own hands while the turn is in flight.
        s.selected = Some(1);
        s.move_selected();
        let before = s.projection.session.clone();
        let ops = vec![grow("time", "Time"), file(2, "time")];
        answer
            .send(turned(request.epoch, Tier::Place, ops, ""))
            .unwrap();
        poll(&mut s, 1.0, &mut tx);
        assert_eq!(s.projection.session, before);
        // The map as it now stands is asked about instead.
        let request = placing.try_recv().unwrap();
        assert_eq!(request.session, before);
        assert_ne!(request.epoch, 0);
        answer
            .send(tacit::agent::worker::Response {
                epoch: request.epoch,
                tier: Tier::Place,
                instruction: None,
                result: Err("test timeout".into()),
            })
            .unwrap();
        poll(&mut s, 2.0, &mut tx);
        assert_eq!(s.projection.session, before);
        assert!(s.organizer_status.contains("test timeout"));
        assert!(!s.busy);
        // A failure waits before it asks again.
        poll(&mut s, 2.5, &mut tx);
        assert!(placing.try_recv().is_err());
        poll(&mut s, 4.1, &mut tx);
        assert!(placing.try_recv().is_ok());
    }
    #[test]
    fn a_capture_still_being_split_waits_for_its_thoughts() {
        use tacit::agent::Tier;
        let mut s = State::empty();
        let (mut placing, _stewarding, answer) = agent(&mut s);
        let mut tx = Tx::default();
        let words = "Meetings eat the morning. Budgets are frozen.";
        s.receive_voice(VoiceEvent::Transcript(words.into()), 0.0);
        s.pending_recordings.insert(1);
        poll(&mut s, 0.0, &mut tx);
        assert!(placing.try_recv().is_err());
        assert!(!s.busy);
        s.receive_recording(tacit::recording::Response {
            id: 1,
            text: words.into(),
            result: Ok(vec![
                "Meetings eat the morning. ".into(),
                "Budgets are frozen.".into(),
            ]),
        });
        poll(&mut s, 1.0, &mut tx);
        let request = placing.try_recv().unwrap();
        assert_eq!(request.session.thoughts.len(), 2);
        assert!(request.holds.is_empty());
        // The speaker goes on while the turn is out: its edits land on the newer map.
        s.draft = TextEdit::new("Hiring is paused");
        s.capture();
        let ops = vec![grow("time", "Time"), file(1, "time"), file(2, "time")];
        answer
            .send(turned(request.epoch, Tier::Place, ops, ""))
            .unwrap();
        poll(&mut s, 2.0, &mut tx);
        let filed = |s: &State| {
            let thoughts = s.projection.session.thoughts.iter();
            thoughts.filter(|t| t.category.is_some()).count()
        };
        assert_eq!((filed(&s), s.projection.session.thoughts.len()), (2, 3));
        assert_eq!(placing.try_recv().unwrap().session.thoughts.len(), 3);
    }
    #[test]
    fn the_parking_lot_is_the_users_to_fill_keep_and_empty() {
        use tacit::model::ParkKind;
        let mut rt = runtime((1280.0, 1000.0));
        click(&mut rt, "thought-1");
        assert!(rt.find("revive").is_none() && rt.find("parking-lot").is_none());
        click(&mut rt, "park");
        let session = &rt.state.projection.session;
        assert_eq!((session.thoughts.len(), session.parked.len()), (5, 1));
        assert!(session.parked[0].held);
        // It stays in view beside the map, with its way back.
        assert_eq!(rt.state.selected, Some(1));
        for key in ["revive", "remove", "parking-lot", "parked-1"] {
            assert!(rt.find(key).is_some(), "{key}");
        }
        for key in ["move", "park", "hold"] {
            assert!(rt.find(key).is_none(), "{key}");
        }
        click(&mut rt, "show-transcript");
        click(&mut rt, "thought-2");
        click(&mut rt, "park");
        // The lot opens with the room to read all of it, so there is nothing left to expand.
        assert!(rt.find("transcript-expand").is_none());
        click(&mut rt, "parked-1");
        assert_eq!(rt.state.selected, Some(1));
        // The lot opens from the transcript on whatever was parked last.
        click(&mut rt, "show-transcript");
        click(&mut rt, "parking-lot");
        assert_eq!(rt.state.selected, Some(2));
        click(&mut rt, "revive");
        let session = &rt.state.projection.session;
        let back = session.thoughts.last().unwrap();
        assert_eq!((back.id, back.kept, &back.category), (2, true, &None));
        assert_eq!(session.parked.len(), 1);
        assert!(rt.find("park").is_some() && rt.find("revive").is_none());
        // Parking and bringing back are steps to undo like any other edit.
        click(&mut rt, "undo");
        assert_eq!(rt.state.projection.session.parked.len(), 2);
        click(&mut rt, "parking-lot");
        click(&mut rt, "remove");
        let session = &rt.state.projection.session;
        assert_eq!((session.thoughts.len(), session.parked.len()), (4, 1));

        // What the agent parked "not yet" can be kept off the map for good.
        let park = tacit::agent::Op::Park {
            thought: 3,
            kind: ParkKind::Later,
            topic: "Commute".into(),
            reason: "No branch is about getting to work yet".into(),
            concept: Some("Bike repair".into()),
        };
        let parked = SessionEvent::Mapped {
            ops: vec![park],
            pass: "place".into(),
            note: String::new(),
        };
        rt.state.dispatch_session(parked).unwrap();
        rt.state.selected = Some(3);
        rt.invalidate();
        click(&mut rt, "hold");
        let kept = rt.state.projection.session.parked.last().unwrap();
        assert_eq!((kept.kind, kept.held), (ParkKind::OffTopic, true));
        assert!(rt.find("hold").is_none() && rt.find("revive").is_some());
    }
    #[test]
    fn the_parking_lot_opens_with_every_kind_in_view() {
        use tacit::model::ParkKind;
        let scene = State::mapped_demo();
        let session = &scene.projection.session;
        let roots = session.categories.iter().filter(|c| c.parent.is_none());
        assert_eq!((session.thoughts.len(), roots.count()), (8, 4));
        assert!(session.thoughts.iter().all(|t| t.category.is_some()));
        let kinds: Vec<_> = session.parked.iter().map(|p| p.kind).collect();
        let off = ParkKind::OffTopic;
        assert_eq!(kinds, [off, off, ParkKind::Later, ParkKind::Aside]);
        // What was said twice is kept with the thought it repeats, not drawn twice.
        let repeat = session.retired.last().unwrap();
        assert_eq!((repeat.thought.id, &repeat.replaced_by[..]), (11, &[4][..]));
        assert!(session.narrative().contains("[2][4]"));

        let env = Env {
            system_dark: false,
            scale: 1.0,
        };
        let mut rt = Runtime::new(State::parked_demo(), view, (1280.0, 860.0), env);
        rt.poll = Some(poll);
        rt.frame(0.0);
        rt.frame(1.0);
        assert_eq!(rt.state.selected, Some(13));
        let elements = rt.elements();
        let found = |key: &str| {
            let found = elements.iter().find(|e| e.key.as_deref() == Some(key));
            found.unwrap_or_else(|| panic!("missing {key}"))
        };
        let place = found("selected-place").text.as_deref();
        assert_eq!(place, Some("Parked · Aside · Recording check"));
        // A subject is named beside a thought only where the thought does not say it already.
        let room = found("transcript-scroll").rect;
        for (key, title) in [
            ("parked-12", "Hybrid days"),
            ("parked-10", "Hosting costs › Audit unused servers"),
            ("parked-9", "Hosting costs doubled"),
            ("parked-13", "Recording check"),
        ] {
            let pill = found(key);
            assert_eq!(pill.label.as_deref(), Some(title));
            let (below, floor) = (pill.rect[1] + pill.rect[3], room[1] + room[3]);
            assert!(below <= floor, "{key} is out of view");
        }
        // The room is the lot's for as long as it is open, and the transcript's own after.
        assert!(rt.find("transcript-expand").is_none());
        click(&mut rt, "show-transcript");
        assert!(rt.find("transcript-expand").is_some());
        let closed = rt.elements();
        let closed = closed
            .iter()
            .find(|e| e.key.as_deref() == Some("transcript-scroll"));
        assert!(closed.unwrap().rect[3] < room[3]);
    }
    #[test]
    fn the_agent_honours_what_the_user_keeps_parked_and_what_they_bring_back() {
        use tacit::agent::{Op, Tier};
        use tacit::model::ParkKind;
        let mut s = State::empty();
        let (mut placing, mut stewarding, answer) = agent(&mut s);
        let mut tx = Tx::default();
        poll(&mut s, 0.0, &mut tx);
        for words in [
            "Meetings eat the whole morning",
            "My bike needs a new chain",
        ] {
            s.draft = TextEdit::new(words);
            s.capture();
        }
        poll(&mut s, 1.0, &mut tx);
        let request = placing.try_recv().unwrap();
        let park = || Op::Park {
            thought: 2,
            kind: ParkKind::Later,
            topic: "Commute".into(),
            reason: "Nothing on the map is about getting to work yet".into(),
            concept: Some("Bike repair".into()),
        };
        let ops = vec![grow("time", "Time"), file(1, "time"), park()];
        answer
            .send(turned(request.epoch, Tier::Place, ops, ""))
            .unwrap();
        poll(&mut s, 2.0, &mut tx);
        assert_eq!(s.projection.session.parked[0].kind, ParkKind::Later);

        // Kept parked: the steward may no longer bring it back.
        s.selected = Some(2);
        s.hold_selected();
        let kept = &s.projection.session.parked[0];
        assert_eq!((kept.kind, kept.held), (ParkKind::OffTopic, true));
        poll(&mut s, 12.0, &mut tx);
        let request = stewarding.try_recv().expect("asked in the lull");
        let ops = vec![
            grow("commute", "Commute"),
            file(2, "commute"),
            Op::Narrative {
                narrative: "Mornings go to meetings.".into(),
            },
        ];
        answer
            .send(turned(request.epoch, Tier::Steward, ops, ""))
            .unwrap();
        poll(&mut s, 13.0, &mut tx);
        let session = &s.projection.session;
        assert_eq!((session.thoughts.len(), session.parked.len()), (1, 1));
        assert_eq!(session.categories.len(), 1);
        assert_eq!(
            tacit::agent::brief::narrative(session),
            "Mornings go to meetings."
        );

        // Brought back: it waits for a branch, and the agent may not park it again.
        s.revive_selected();
        poll(&mut s, 14.0, &mut tx);
        let request = placing
            .try_recv()
            .expect("asked about the returned thought");
        assert!(request.session.thoughts.iter().any(|t| t.id == 2 && t.kept));
        answer
            .send(turned(request.epoch, Tier::Place, vec![park()], ""))
            .unwrap();
        poll(&mut s, 15.0, &mut tx);
        assert!(s.projection.session.parked.is_empty());
        poll(&mut s, 17.1, &mut tx);
        let request = placing.try_recv().expect("asked again after a breath");
        let ops = vec![grow("commute", "Commute"), file(2, "commute")];
        answer
            .send(turned(request.epoch, Tier::Place, ops, ""))
            .unwrap();
        poll(&mut s, 18.0, &mut tx);
        let back = s.projection.session.thoughts.last().unwrap();
        assert_eq!((back.id, back.category.as_deref()), (2, Some("commute")));
    }
    #[test]
    fn artwork_is_composed_only_when_someone_asks() {
        let mut rt = runtime((820.0, 640.0));
        let title = |rt: &Runtime<State>, key: &str| {
            rt.elements()
                .iter()
                .find(|e| e.key.as_deref() == Some(key) && !e.exiting)
                .and_then(|e| e.label.clone())
        };
        // With no way to compose and nothing composed, there is no artwork to offer.
        for key in ["art-compose", "art-progress", "art-style"] {
            assert!(rt.find(key).is_none(), "{key}");
        }
        let (send, requests) = std::sync::mpsc::channel();
        let (responses, receive) = std::sync::mpsc::channel();
        rt.state.gallery.worker = Some(generated_art::Worker { send, receive });
        rt.invalidate();
        // Hiding the artwork withdraws whatever was asked, which the worker hears as well.
        let sent = || requests.try_iter().flatten().next();
        let failure = |request: &generated_art::Request| generated_art::Response {
            id: request.id,
            result: Err("Mural generation failed; check image model, credits and key".into()),
        };
        // A conversation composes nothing by itself, however long it is left.
        rt.frame(1.0);
        rt.frame(120.0);
        assert!(sent().is_none());
        assert_eq!(title(&rt, "art-compose").as_deref(), Some("Create artwork"));
        assert!(rt.find("art-style").is_none());
        click(&mut rt, "art-compose");
        assert!(rt.find("art-progress").is_some() && rt.find("art-compose").is_none());
        rt.frame(1.0);
        let request = sent().unwrap();
        assert!(request.base.is_none());
        // One ask is one composition, however long it takes.
        rt.frame(120.0);
        assert!(sent().is_none());
        assert!(rt.find("art-progress").is_some());
        let image = rt.state.image_cache.rgba(1, 1, vec![100, 160, 200, 255]);
        image.wait().unwrap();
        responses
            .send(generated_art::Response {
                id: request.id,
                result: Ok(generated_art::Update {
                    artifact: generated_art::Artifact {
                        fingerprint: "first-scene".into(),
                        encoded: Some(std::sync::Arc::new(vec![0])),
                        mural: tacit::artist::Mural {
                            identity: request.identity.clone(),
                            content: request.evidence.content.clone(),
                            render_policy: request.render_policy.clone(),
                            artist_model: request.artist_model.clone(),
                            image_model: request.model.clone(),
                            parent: None,
                            ..mural_fixture()
                        },
                    },
                    image: Some(image),
                }),
            })
            .unwrap();
        rt.frame(1.0);
        // The scene shows everything said so far, so all that is left is to put it away.
        for key in ["art-compose", "art-progress"] {
            assert!(rt.find(key).is_none(), "{key}");
        }
        assert_eq!(title(&rt, "art-style").as_deref(), Some("Hide artwork"));
        click(&mut rt, "thought-input");
        rt.key(KeyEvent {
            key: Key::Text("A greenhouse on the roof".into()),
            mods: Mods::default(),
        });
        rt.key(KeyEvent {
            key: Key::Enter,
            mods: Mods::default(),
        });
        rt.frame(1.0);
        rt.frame(120.0);
        // The conversation has moved past the mural, which waits to be asked again.
        assert!(sent().is_none());
        assert_eq!(title(&rt, "art-compose").as_deref(), Some("Update artwork"));
        // Artwork that is out of sight has nothing to bring up to date.
        click(&mut rt, "art-style");
        assert_eq!(title(&rt, "art-style").as_deref(), Some("Show artwork"));
        assert!(rt.find("art-compose").is_none());
        click(&mut rt, "art-style");
        click(&mut rt, "art-compose");
        rt.frame(1.0);
        let request = sent().unwrap();
        assert_eq!(request.base.as_ref().unwrap().fingerprint, "first-scene");
        // A failure keeps the mural, says what happened, and leaves the next move to a person.
        responses.send(failure(&request)).unwrap();
        rt.frame(1.0);
        rt.frame(120.0);
        assert!(sent().is_none());
        assert!(rt.find("art-notice").is_some() && rt.find("art-progress").is_none());
        assert_eq!(title(&rt, "art-compose").as_deref(), Some("Update artwork"));
        click(&mut rt, "retry-art");
        assert!(rt.find("art-notice").is_none() && rt.find("art-progress").is_some());
        rt.frame(1.0);
        responses.send(failure(&sent().unwrap())).unwrap();
        rt.frame(1.0);
        click(&mut rt, "art-dismiss");
        assert!(rt.find("art-notice").is_none());
        rt.frame(120.0);
        assert!(sent().is_none());
        assert_eq!(rt.state.gallery.layers.len(), 1);
        // A session that cannot be changed is not offered new artwork either.
        rt.state.read_only = true;
        rt.invalidate();
        rt.frame(1.0);
        assert!(rt.find("art-compose").is_none() && rt.find("art-style").is_some());
    }
    #[test]
    fn ink_art_toggles_without_changing_the_map() {
        let mut rt = runtime((820.0, 640.0));
        let image = rt.state.image_cache.rgba(1, 1, vec![100, 160, 200, 255]);
        image.wait().unwrap();
        rt.state.gallery.layers.push(generated_art::Layer {
            mural: Some(mural_fixture()),
            encoded: None,
            key: generated_art::CENTRAL_KEY.into(),
            fingerprint: "fixture".into(),
            slot: 0,
            image,
            born: -10.0,
            retired: None,
        });
        rt.invalidate();
        let before = rt.state.projection.session.clone();
        let ids = rt
            .state
            .art
            .layers
            .iter()
            .map(|l| l.serial)
            .collect::<Vec<_>>();
        assert_eq!(rt.state.art_style, Style::Ink);
        for expected in [Style::Off, Style::Ink] {
            click(&mut rt, "art-style");
            assert!(rt.state.art_style == expected);
            assert_eq!(rt.state.projection.session, before);
        }
        rt.state.draft = TextEdit::new("Draft text does not trigger background redraws");
        rt.frame(10.0);
        assert_eq!(
            ids,
            rt.state
                .art
                .layers
                .iter()
                .map(|l| l.serial)
                .collect::<Vec<_>>()
        );
        assert!(!rt.state.art_active);
    }
    #[test]
    fn recording_split_keeps_order_is_undoable_and_ignores_cancelled_results() {
        let mut state = State::empty();
        state.receive_voice(
            VoiceEvent::Transcript("Meetings help. Budgets hurt.".into()),
            0.0,
        );
        let id = state.selected.unwrap();
        state.pending_recordings.insert(id);
        state.projection.session.add("A later typed thought");
        state.receive_recording(tacit::recording::Response {
            id,
            text: "Meetings help. Budgets hurt.".into(),
            result: Ok(vec!["Meetings help. ".into(), "Budgets hurt.".into()]),
        });
        assert_eq!(
            state
                .projection
                .session
                .thoughts
                .iter()
                .map(|t| t.text.as_str())
                .collect::<Vec<_>>(),
            vec!["Meetings help.", "Budgets hurt.", "A later typed thought"]
        );
        state.projection.session.validate().unwrap();
        state.undo();
        assert_eq!(
            state.projection.session.thoughts[0].text,
            "Meetings help. Budgets hurt."
        );
        state.pending_recordings.insert(id);
        state.undo();
        let before = state.projection.session.clone();
        state.receive_recording(tacit::recording::Response {
            id,
            text: "Meetings help. Budgets hurt.".into(),
            result: Ok(vec!["Meetings help. ".into(), "Budgets hurt.".into()]),
        });
        assert_eq!(state.projection.session, before);
    }
    #[test]
    fn invalid_split_or_removed_recording_never_loses_words() {
        let mut state = State::empty();
        state.receive_voice(VoiceEvent::Transcript("Full original words".into()), 0.0);
        let id = state.selected.unwrap();
        state.pending_recordings.insert(id);
        state.receive_recording(tacit::recording::Response {
            id,
            text: "Full original words".into(),
            result: Ok(vec!["Made up text".into()]),
        });
        assert_eq!(
            state.projection.session.thoughts[0].text,
            "Full original words"
        );
        state.pending_recordings.insert(id);
        state.remove_selected();
        state.receive_recording(tacit::recording::Response {
            id,
            text: "Full original words".into(),
            result: Ok(vec!["Full original words".into()]),
        });
        assert!(state.projection.session.thoughts.is_empty());
    }
    #[test]
    fn voice_result_preserves_typed_draft_and_saves_recording() {
        let mut state = State::demo();
        state.draft = TextEdit::new("My typed thought.");
        let before = state.projection.session.clone();
        state.receive_voice(VoiceEvent::Transcript("My spoken thought.".into()), 0.0);
        assert_eq!(state.draft.text, "My typed thought.");
        assert_eq!(
            state.projection.session.thoughts.len(),
            before.thoughts.len() + 1
        );
        assert_eq!(state.voice_state, VoiceState::Ready);
        state.capture();
        assert_eq!(
            state.projection.session.thoughts.len(),
            before.thoughts.len() + 2
        );
    }
    #[test]
    fn voice_controls_record_stop_and_cancel_without_duplicate_commands() {
        use std::sync::mpsc;
        let mut rt = runtime((1280.0, 860.0));
        let (send, commands) = mpsc::channel();
        let (events, receive) = mpsc::channel();
        rt.state.voice_worker = Some(voice::Worker { send, receive });
        events.send(VoiceEvent::Ready).unwrap();
        rt.frame(0.0);
        click(&mut rt, "voice-start");
        assert_eq!(commands.try_recv().unwrap(), VoiceCommand::Start);
        rt.state.voice_command(VoiceCommand::Start);
        assert!(commands.try_recv().is_err());
        events.send(VoiceEvent::Recording).unwrap();
        rt.frame(0.0);
        click(&mut rt, "mode-direct");
        assert!(!rt.state.direction_mode, "Recording locks the input mode");
        assert!(
            rt.elements()
                .iter()
                .filter(|e| { matches!(e.key.as_deref(), Some("mode-direct" | "mode-brainstorm")) })
                .all(|e| e.inert && !e.focusable)
        );
        // A storage failure must never take away the microphone's stop control.
        rt.state.read_only = true;
        rt.invalidate();
        rt.frame(0.0);
        assert!(rt.find("thought-input").is_none());
        click(&mut rt, "voice-stop");
        assert_eq!(commands.try_recv().unwrap(), VoiceCommand::Finish);
        rt.state.read_only = false;
        events
            .send(VoiceEvent::Transcript("A thought".into()))
            .unwrap();
        rt.frame(0.0);
        click(&mut rt, "voice-start");
        let _ = commands.try_recv();
        events.send(VoiceEvent::Recording).unwrap();
        rt.frame(0.0);
        rt.state.voice_command(VoiceCommand::Cancel);
        assert_eq!(commands.try_recv().unwrap(), VoiceCommand::Finish);
        rt.state.voice_state = VoiceState::Recording;
        rt.state.direction_mode = true;
        click(&mut rt, "voice-cancel");
        assert_eq!(commands.try_recv().unwrap(), VoiceCommand::Cancel);
        events.send(VoiceEvent::Cancelled).unwrap();
        assert_eq!(rt.state.draft.text, "");
        assert!(
            rt.state
                .projection
                .session
                .thoughts
                .iter()
                .any(|t| t.text == "A thought")
        );
    }
    #[test]
    fn modern_canvas_pans_both_axes_and_zooms_without_editing_content() {
        let mut rt = runtime((1280.0, 860.0));
        // Rune's debug stale-view audit deliberately commits some live-only events.
        rt.check_live_only(false);
        rt.frame(1.0);
        assert!(rt.state.map_viewport[0] > 800.0);
        assert!(rt.find("inspector").is_none());
        let before = rt.state.projection.session.clone();
        let pan = rt.state.camera_pan.get();
        let (x, y) = rt.find("map").unwrap();
        rt.wheel_event(rune::WheelEvent::new(90.0, -60.0).at(x, y).precise(true));
        rt.frame(1.1);
        assert_eq!(rt.state.camera_pan.get(), [pan[0] + 90.0, pan[1] - 60.0]);
        let zoom = rt.state.camera_zoom.get();
        let commits = rt.stats.commits;
        rt.magnify_event(rune::MagnifyEvent::new(0.25).at(x, y));
        rt.frame(1.2);
        assert!((rt.state.camera_zoom.get() - zoom * 1.25).abs() < 0.001);
        assert_eq!(
            rt.stats.commits, commits,
            "pinching must not rebuild the view"
        );
        rt.wheel_event(rune::WheelEvent::new(0.0, 10.0).at(x, y).mods(Mods {
            cmd: true,
            ..Mods::default()
        }));
        rt.frame(1.0 / 60.0);
        assert_eq!(
            rt.stats.commits, commits,
            "wheel zoom must not rebuild the view"
        );
        assert_eq!(rt.state.projection.session, before);
        click(&mut rt, "zoom-fit");
        assert!(rt.state.camera().valid());
        rt.check_live_only(true);
        rt.magnify_event(rune::MagnifyEvent::new(-0.1).at(x, y));
        rt.frame(1.0);
        assert!(rt.live_only_warnings().is_empty());
    }
    #[test]
    fn zoomed_concepts_remain_selectable_without_rebuilding_the_view() {
        let mut rt = runtime((1280.0, 860.0));
        rt.check_live_only(false);
        rt.frame(1.0);
        let (x, y) = rt.find("thought-1").unwrap();
        let commits = rt.stats.commits;
        rt.magnify_event(rune::MagnifyEvent::new(0.15).at(x, y));
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.stats.commits, commits);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.selected, Some(1));
    }
    #[test]
    fn the_zoom_control_says_how_large_the_map_is_drawn() {
        let mut rt = runtime((820.0, 640.0));
        rt.check_live_only(false);
        // A small window takes one more pass to settle: the map is first laid out for a larger one.
        rt.frame(1.0);
        rt.frame(1.0);
        let shown = |rt: &Runtime<State>| rt.state.zoom_readout.get().to_string();
        let drawn = |rt: &Runtime<State>| format!("{:.0}%", rt.state.camera_zoom.get() * 100.0);
        // Fitted into a small window, the demo is drawn smaller than life and says so.
        assert_eq!(shown(&rt), drawn(&rt));
        assert_ne!(shown(&rt), "100%");
        // A pinch does not rebuild the view, and the control keeps up with it all the same.
        let (fitted, commits) = (shown(&rt), rt.stats.commits);
        let (x, y) = rt.find("map").unwrap();
        rt.magnify_event(rune::MagnifyEvent::new(0.25).at(x, y));
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.stats.commits, commits);
        assert_eq!(shown(&rt), drawn(&rt));
        assert_ne!(shown(&rt), fitted);
        let pinched = shown(&rt);
        click(&mut rt, "zoom-out");
        assert_eq!(shown(&rt), drawn(&rt));
        assert_ne!(shown(&rt), pinched);
        // The reading is also the way back to actual size.
        click(&mut rt, "zoom-reset");
        assert_eq!(rt.state.camera_zoom.get(), 1.0);
        assert_eq!(shown(&rt), "100%");
        click(&mut rt, "zoom-fit");
        assert_eq!(shown(&rt), fitted);
    }
    #[test]
    fn the_map_keeps_every_idea_in_view_until_someone_chooses_a_view() {
        // The ideas that are not wholly inside the map.
        let cut_off = |rt: &Runtime<State>| {
            let elements = rt.elements();
            let map = elements
                .iter()
                .find(|e| e.key.as_deref() == Some("map"))
                .unwrap()
                .rect;
            elements
                .iter()
                .filter(|e| {
                    !e.exiting
                        && e.key
                            .as_deref()
                            .and_then(|key| key.strip_prefix("thought-"))
                            .is_some_and(|id| id.parse::<u64>().is_ok())
                })
                .filter(|e| {
                    e.rect[0] < map[0] - 0.5
                        || e.rect[1] < map[1] - 0.5
                        || e.rect[0] + e.rect[2] > map[0] + map[2] + 0.5
                        || e.rect[1] + e.rect[3] > map[1] + map[3] + 0.5
                })
                .filter_map(|e| e.key.clone())
                .collect::<Vec<_>>()
        };
        let say = |rt: &mut Runtime<State>, words: &str| {
            click(rt, "thought-input");
            rt.key(KeyEvent {
                key: Key::Text(words.into()),
                mods: Mods::default(),
            });
            rt.key(KeyEvent {
                key: Key::Enter,
                mods: Mods::default(),
            });
            rt.frame(1.0);
            rt.frame(1.0);
        };
        for size in [(820.0, 640.0), (1280.0, 860.0)] {
            let mut rt = runtime(size);
            // Rune's debug stale-view audit deliberately commits some live-only events.
            rt.check_live_only(false);
            rt.frame(1.0);
            assert_eq!(cut_off(&rt), Vec::<String>::new());
            // Left alone, the camera pulls back as the map grows.
            for words in [
                "Could the standup become a shared note instead?",
                "Nobody remembers what last week's review decided",
                "Protect two mornings a week for deep work",
            ] {
                say(&mut rt, words);
                assert_eq!(cut_off(&rt), Vec::<String>::new(), "after {words:?}");
            }
            // A view someone chose stays where they put it, whatever arrives.
            let (x, y) = rt.find("map").unwrap();
            rt.wheel_event(rune::WheelEvent::new(-260.0, -140.0).at(x, y).precise(true));
            rt.frame(1.0);
            assert_ne!(cut_off(&rt), Vec::<String>::new());
            let held = rt.state.camera();
            say(&mut rt, "What would we lose without the weekly sync?");
            assert!(rt.state.camera() == held);
            // Fit map shows everything again, and goes back to following.
            click(&mut rt, "zoom-fit");
            assert_eq!(cut_off(&rt), Vec::<String>::new());
            say(&mut rt, "Try one meeting-free Friday as an experiment");
            assert_eq!(cut_off(&rt), Vec::<String>::new());
            assert!(rt.state.camera() != held);
        }
    }
    #[test]
    fn the_fitted_map_sits_mid_canvas_and_clear_of_the_zoom_control() {
        // A short, wide canvas has room beside the zoom control. The map must not lean into it.
        for size in [
            (820.0, 640.0),
            (1280.0, 700.0),
            (1280.0, 860.0),
            (1680.0, 1000.0),
        ] {
            let mut rt = runtime(size);
            rt.check_live_only(false);
            rt.frame(1.0);
            rt.frame(1.0);
            let elements = rt.elements();
            let rect = |key: &str| {
                elements
                    .iter()
                    .find(|e| e.key.as_deref() == Some(key))
                    .unwrap()
                    .rect
            };
            let (map, hub, zoom) = (rect("map"), rect("central-idea"), rect("map-navigation"));
            assert!(
                (hub[0] + hub[2] / 2.0 - map[0] - map[2] / 2.0).abs() < 1.0,
                "{size:?}: {hub:?} is off the middle of {map:?}"
            );
            for idea in elements.iter().filter(|e| {
                e.key.as_deref().is_some_and(|key| {
                    key == "central-idea"
                        || key
                            .strip_prefix("thought-")
                            .is_some_and(|id| id.parse::<u64>().is_ok())
                })
            }) {
                let [x, y, w, h] = idea.rect;
                assert!(
                    x + w <= zoom[0] || y + h <= zoom[1],
                    "{size:?}: {:?} runs under the zoom control",
                    idea.key
                );
            }
        }
    }
    #[test]
    fn the_fitted_map_starts_below_the_tabs_that_float_over_it() {
        // The tabs stand over the top left corner of the map, as wide as there are things to
        // read or to ask for. The fitted map gives them their row and keeps to the middle.
        for size in [
            (820.0, 640.0),
            (1280.0, 700.0),
            (1280.0, 860.0),
            (1680.0, 1000.0),
        ] {
            for planned in [false, true] {
                let mut rt = runtime(size);
                if planned {
                    rt.state = State::planned_demo();
                }
                let _planner = builder(&mut rt.state);
                rt.check_live_only(false);
                rt.invalidate();
                rt.frame(1.0);
                rt.frame(1.0);
                // A plan to ask for, or a plan to read.
                assert_eq!(offer(&mut rt, "build-plan").is_some(), !planned);
                assert!(rt.find("make").is_some());
                assert_eq!(rt.find("view-plan").is_some(), planned);
                let elements = rt.elements();
                let rect = |key: &str| {
                    elements
                        .iter()
                        .find(|e| e.key.as_deref() == Some(key))
                        .unwrap()
                        .rect
                };
                let (map, hub, tabs) = (rect("map"), rect("central-idea"), rect("artifacts"));
                assert!(
                    tabs[0] > map[0] && tabs[0] + tabs[2] < map[0] + map[2] && tabs[1] > map[1],
                    "{size:?}: {tabs:?} leaves {map:?}"
                );
                assert!(
                    (hub[0] + hub[2] / 2.0 - map[0] - map[2] / 2.0).abs() < 1.0,
                    "{size:?}: {hub:?} is off the middle of {map:?}"
                );
                for idea in elements.iter().filter(|e| {
                    e.key.as_deref().is_some_and(|key| {
                        key == "central-idea"
                            || key.starts_with("theme-heading-")
                            || key
                                .strip_prefix("thought-")
                                .is_some_and(|id| id.parse::<u64>().is_ok())
                    })
                }) {
                    let [x, y, _, _] = idea.rect;
                    assert!(
                        x >= tabs[0] + tabs[2] || y >= tabs[1] + tabs[3],
                        "{size:?}: {:?} starts under the tabs",
                        idea.key
                    );
                }
            }
        }
    }
    #[test]
    fn displayed_pixels_and_presentation_commit_once_and_replay_together() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("session.json");
        let mut state = State::empty();
        state.journal = Some(tacit::timeline::Journal::open(&path, Session::default()).unwrap());
        state.journal.as_mut().unwrap().begin_pixels().unwrap();
        let before = state.journal.as_ref().unwrap().entries.len();
        state.draft = TextEdit::new("A draft recorded with its pixels");
        state.camera_zoom.set(1.25);
        poll(&mut state, 0.0, &mut Tx::default());
        assert_eq!(state.journal.as_ref().unwrap().entries.len(), before);
        let pixels = [255, 0, 0, 255];
        state.record_pixels((1, 1), 2.0, &pixels).unwrap();
        let journal = state.journal.as_ref().unwrap();
        assert_eq!(journal.entries.len(), before + 1);
        assert_eq!(state.projection, journal.projection);
        let expected = journal.projection.clone();
        assert_eq!(expected.replay_scene().unwrap().draft, state.draft.text);
        assert_eq!(
            expected
                .replay_scene()
                .unwrap()
                .workspace
                .unwrap()
                .camera
                .zoom,
            1.25
        );
        assert_eq!(expected.pixel_frame.as_ref().unwrap().scale, 2.0);
        let asset = expected.pixel_frame.as_ref().unwrap().asset.clone();
        // Reusing identical image bytes must still save a new presentation and timestamp.
        state.draft = TextEdit::new("A changed draft");
        state.art.now += 1.0;
        state.record_pixels((1, 1), 1.0, &pixels).unwrap();
        let journal = state.journal.as_ref().unwrap();
        assert_eq!(journal.entries.len(), before + 2);
        assert_eq!(
            journal.projection.pixel_frame.as_ref().unwrap().asset,
            asset
        );
        let loaded = tacit::timeline::Journal::read(&path).unwrap();
        assert_eq!(loaded.projection, state.projection);
        loaded.validate_replay().unwrap();
        assert_eq!(
            loaded.projection.replay_scene().unwrap().draft,
            "A changed draft"
        );
    }
    #[test]
    fn drawer_and_transcript_controls_work_at_both_window_sizes() {
        for size in [(820.0, 640.0), (1280.0, 860.0)] {
            let mut rt = runtime(size);
            rt.state.sessions_open = true;
            rt.frame(1.0);
            assert!(rt.find("session-drawer").is_some());
            assert!(rt.find("map").is_some());
            click(&mut rt, "sessions-back");
            assert!(!rt.state.sessions_open);
            click(&mut rt, "transcript-expand");
            assert!(rt.state.transcript_expanded);
            assert!(rt.find("transcript-follow").is_none());
            let (x, y) = rt.find("transcript-scroll").unwrap();
            rt.wheel_event(rune::WheelEvent::new(0.0, 80.0).at(x, y).precise(true));
            rt.frame(1.0);
            assert!(!rt.state.transcript_following);
            click(&mut rt, "transcript-follow");
            assert!(rt.state.transcript_following);
            assert!(rt.find("transcript-follow").is_none());
        }
    }

    #[test]
    fn sessions_float_over_a_narrow_window_and_sit_beside_a_wide_one() {
        let rect = |rt: &Runtime<State>, key: &str| {
            rt.elements()
                .iter()
                .find(|e| e.key.as_deref() == Some(key))
                .map(|e| e.rect)
                .unwrap_or_else(|| panic!("missing {key}"))
        };
        let open = |rt: &mut Runtime<State>| {
            rt.state.sessions_open = true;
            rt.invalidate();
            rt.frame(1.0);
            rt.frame(1.0);
        };
        let mut rt = runtime((820.0, 640.0));
        rt.frame(1.0);
        let map = rect(&rt, "map");
        open(&mut rt);
        let drawer = rect(&rt, "session-drawer");
        assert!(
            drawer[0] >= 0.0 && drawer[0] + drawer[2] <= 820.0,
            "{drawer:?}"
        );
        assert!(
            drawer[1] >= 0.0 && drawer[1] + drawer[3] <= 640.0,
            "{drawer:?}"
        );
        let beneath = rect(&rt, "map");
        assert!(
            map.iter().zip(beneath).all(|(a, b)| (a - b).abs() < 0.5),
            "a floating drawer leaves the map alone: {map:?} -> {beneath:?}"
        );
        rt.key(KeyEvent {
            key: Key::Escape,
            mods: Mods::default(),
        });
        rt.frame(1.0);
        assert!(!rt.state.sessions_open, "Escape puts the sessions away");
        open(&mut rt);
        let selected = rt.state.selected;
        let (x, y) = (drawer[0] + drawer[2] + 120.0, drawer[1] + drawer[3] / 2.0);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0);
        assert!(!rt.state.sessions_open, "so does a press beside them");
        assert_eq!(
            rt.state.selected, selected,
            "which reaches nothing underneath"
        );

        let mut rt = runtime((1280.0, 860.0));
        open(&mut rt);
        let (drawer, workspace) = (rect(&rt, "session-drawer"), rect(&rt, "workspace"));
        assert!(
            workspace[0] >= drawer[0] + drawer[2],
            "a wide window has room for both: {drawer:?} {workspace:?}"
        );
        assert!(rt.find("sessions-scrim").is_none());
    }

    #[test]
    fn a_new_session_name_is_offered_once_typed_and_kept_with_enter() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().join("session.json");
        let mut rt = runtime((820.0, 640.0));
        rt.state = State::open_session(base.clone()).unwrap();
        rt.state.library_base = Some(base);
        rt.state.refresh_sessions();
        rt.invalidate();
        click(&mut rt, "sessions");
        assert!(rt.state.sessions_open);
        assert!(
            rt.find("session-rename").is_none(),
            "the name it already has needs no confirming"
        );
        rt.state.session_name_edit = TextEdit::new("Quarterly retro");
        rt.invalidate();
        rt.frame(1.0);
        assert!(rt.find("session-rename").is_some());
        click(&mut rt, "session-name");
        rt.key(KeyEvent {
            key: Key::Enter,
            mods: Mods::default(),
        });
        rt.frame(1.0);
        assert_eq!(rt.state.session_name, "Quarterly retro");
        assert!(
            rt.state
                .session_entries
                .iter()
                .any(|e| e.name == "Quarterly retro")
        );
        assert!(
            rt.find("session-rename").is_none(),
            "the confirmation leaves once the name is kept"
        );
    }

    #[test]
    fn the_first_thought_opens_the_dock_without_moving_what_was_there() {
        let mut rt = Runtime::new(
            State::empty(),
            view,
            (1280.0, 860.0),
            Env {
                system_dark: false,
                scale: 1.0,
            },
        );
        rt.poll = Some(poll);
        rt.frame(0.0);
        rt.frame(1.0);
        let rect = |rt: &Runtime<State>, key: &str| {
            rt.elements()
                .iter()
                .find(|e| e.key.as_deref() == Some(key))
                .map(|e| e.rect)
                .unwrap_or_else(|| panic!("missing {key}"))
        };
        let path = |rt: &Runtime<State>, key: &str| {
            rt.elements()
                .iter()
                .find(|e| e.key.as_deref() == Some(key))
                .map(|e| e.path.clone())
                .unwrap_or_else(|| panic!("missing {key}"))
        };
        click(&mut rt, "thought-input");
        rt.key(KeyEvent {
            key: Key::Text("What if we met less?".into()),
            mods: Mods::default(),
        });
        rt.frame(1.0);
        rt.frame(1.0);
        assert!(rt.find("dock-detail").is_none());
        assert!(rt.find("undo").is_none());
        let (bar, bar_path) = (rect(&rt, "dock-bar"), path(&rt, "dock-bar"));
        let story = rect(&rt, "toggle-story");
        rt.key(KeyEvent {
            key: Key::Enter,
            mods: Mods::default(),
        });
        rt.frame(1.0);
        rt.frame(1.0);
        assert_eq!(rt.state.projection.session.thoughts.len(), 1);
        // The transcript arrives above the bar, which stays the element it was.
        assert!(rt.find("dock-detail").is_some());
        assert_eq!(path(&rt, "dock-bar"), bar_path);
        let after = rect(&rt, "dock-bar");
        assert!(
            bar.iter().zip(after).all(|(a, b)| (a - b).abs() < 0.5),
            "the composer bar keeps its place: {bar:?} -> {after:?}"
        );
        // Undo joins the header before the tools already there, so none of them move.
        let (undo, now) = (rect(&rt, "undo"), rect(&rt, "toggle-story"));
        assert!(undo[0] + undo[2] <= now[0], "{undo:?} {now:?}");
        assert!(
            story.iter().zip(now).all(|(a, b)| (a - b).abs() < 0.5),
            "{story:?} -> {now:?}"
        );
    }

    #[test]
    fn the_header_keeps_every_tool_whole_in_the_smallest_window() {
        const NAME: &str = "A conversation whose name is far too long to sit beside every tool";
        // The widths of the header's tools, left to right, which must follow one another inside
        // the window.
        let row = |rt: &Runtime<State>, keys: &[&str]| {
            let elements = rt.elements();
            let rect = |key: &str| {
                elements
                    .iter()
                    .find(|e| e.key.as_deref() == Some(key) && !e.exiting)
                    .map(|e| e.rect)
                    .unwrap_or_else(|| panic!("missing {key}"))
            };
            let window = rect("workspace");
            let name = elements
                .iter()
                .find(|e| e.text.as_deref() == Some(NAME))
                .map(|e| e.rect)
                .unwrap();
            let sessions = rect("sessions");
            // The name gives way to the tools, and still says which conversation this is.
            assert!(name[0] >= sessions[0] + sessions[2] && name[2] >= 48.0);
            let mut edge = name[0] + name[2];
            keys.iter()
                .map(|key| {
                    let tool = rect(key);
                    assert!(tool[0] >= edge - 0.5, "{key} is over its neighbor");
                    edge = tool[0] + tool[2];
                    assert!(
                        edge <= window[0] + window[2] + 0.5,
                        "{key} leaves the window"
                    );
                    tool[2]
                })
                .collect::<Vec<_>>()
        };
        // Everything the header can hold at once: a thought the mural does not show and that can
        // be undone, artwork to hide, the other sessions, and a name too long to sit beside them.
        // A plan to ask for adds nothing here: it is asked for on the stage.
        let widths = |size| {
            let mut rt = runtime(size);
            let _planner = builder(&mut rt.state);
            let (send, _requests) = std::sync::mpsc::channel();
            let (_responses, receive) = std::sync::mpsc::channel();
            rt.state.gallery.worker = Some(generated_art::Worker { send, receive });
            let image = rt.state.image_cache.rgba(1, 1, vec![100, 160, 200, 255]);
            image.wait().unwrap();
            rt.state.gallery.layers.push(generated_art::Layer {
                mural: Some(mural_fixture()),
                encoded: Some(std::sync::Arc::new(vec![0])),
                key: generated_art::CENTRAL_KEY.into(),
                fingerprint: "fixture".into(),
                slot: 0,
                image,
                born: -10.0,
                retired: None,
            });
            rt.state.library_base = Some(PathBuf::from("unused-library/session.json"));
            rt.state.session_name = NAME.into();
            rt.invalidate();
            click(&mut rt, "thought-input");
            rt.key(KeyEvent {
                key: Key::Text("One more idea".into()),
                mods: Mods::default(),
            });
            rt.key(KeyEvent {
                key: Key::Enter,
                mods: Mods::default(),
            });
            rt.frame(1.0);
            rt.frame(1.0);
            assert!(offer(&mut rt, "build-plan").is_some());
            let mut all = row(&rt, &["art-compose", "art-style", "undo", "toggle-story"]);
            click(&mut rt, "art-compose");
            rt.frame(1.0);
            all.extend(row(
                &rt,
                &["art-progress", "art-style", "undo", "toggle-story"],
            ));
            all
        };
        // No tool is squeezed to make room in a small window.
        let (small, roomy) = (widths((820.0, 640.0)), widths((1280.0, 860.0)));
        assert!(
            small.iter().zip(&roomy).all(|(a, b)| (a - b).abs() < 0.5),
            "{small:?} {roomy:?}"
        );
    }

    #[test]
    fn unavailable_guidance_preserves_the_draft_and_explains_the_requirement() {
        let mut rt = runtime((820.0, 640.0));
        let before = rt.state.projection.session.clone();
        click(&mut rt, "mode-direct");
        click(&mut rt, "thought-input");
        rt.key(KeyEvent {
            key: Key::Text("Put decisions first".into()),
            mods: Mods::default(),
        });
        rt.frame(1.0);
        assert!(rt.find("voice-start").is_none());
        assert!(rt.find("voice-check").is_none());
        let elements = rt.elements();
        let submit = elements
            .iter()
            .find(|e| e.key.as_deref() == Some("capture"))
            .unwrap();
        assert!(submit.inert && !submit.focusable);
        assert!(
            elements
                .iter()
                .any(|e| e.key.as_deref() == Some("voice-feedback")
                    && e.text.as_deref().is_some_and(|t| t.contains("OpenRouter")))
        );
        rt.key(KeyEvent {
            key: Key::Enter,
            mods: Mods::default(),
        });
        rt.frame(1.0);
        assert_eq!(rt.state.direction_draft.text, "Put decisions first");
        assert_eq!(rt.state.projection.session, before);
        assert!(rt.state.queued_direction.is_none());
        click(&mut rt, "mode-brainstorm");
        assert!(rt.state.draft.text.is_empty());
        assert_eq!(rt.state.direction_draft.text, "Put decisions first");
    }

    #[test]
    fn workspace_removes_inapplicable_actions_without_hiding_recovery() {
        let mut rt = runtime((820.0, 640.0));
        for key in [
            "capture",
            "save",
            "undo",
            "art-compose",
            "art-progress",
            "art-style",
            "art-notice",
            "retry-art",
            "art-dismiss",
            "voice-check",
        ] {
            assert!(
                rt.find(key).is_none(),
                "{key} has no action in the idle demo"
            );
        }
        click(&mut rt, "toggle-story");
        assert!(rt.find("map-navigation").is_none());
        assert!(rt.find("thought-input").is_some());
        click(&mut rt, "toggle-story");
        assert!(rt.find("zoom-fit").is_some());

        rt.state.path = Some(PathBuf::from("unused-recovery-path.json"));
        rt.state.status = "Not saved: disk full. Use Retry save.".into();
        rt.invalidate();
        rt.frame(1.0);
        assert!(rt.find("save").is_some());
        rt.state.read_only = true;
        rt.invalidate();
        rt.frame(1.0);
        assert!(rt.find("save").is_none());
        assert!(rt.find("thought-input").is_none());
        assert!(
            rt.elements()
                .iter()
                .any(|e| e.key.as_deref() == Some("session-status")
                    && e.text.as_deref().is_some_and(|t| t.contains("disk full")))
        );
    }
    #[test]
    fn live_voice_keeps_transcript_review_visible() {
        let mut rt = runtime((820.0, 640.0));
        rt.state.selected = None;
        rt.state.receive_speech_segment(
            "current",
            1,
            tacit::timeline::Cue {
                start_ms: 0,
                end_ms: 1000,
                text: "A fresh spoken idea".into(),
            },
        );
        rt.frame(1.0);
        assert_eq!(rt.state.selected, None);
        assert!(rt.find("live-segment-current-1").is_some());
        assert!(rt.find("selected-original").is_none());
    }

    #[test]
    #[ignore = "manual headless performance probe; no network or microphone"]
    fn performance_report() {
        use std::{hint::black_box, time::Instant};
        let mut state = State::themed_demo();
        for n in 0..154 {
            state.projection.session.add(&format!(
                "Idea {n}: {}",
                "Protect time for focused work and shared decisions. ".repeat(10)
            ));
        }
        let session = state.projection.session.clone();
        state.art = Garden::settled(&session);
        let mut rt = Runtime::new(
            state,
            view,
            (1280.0, 860.0),
            Env {
                system_dark: false,
                scale: 1.0,
            },
        );
        rt.frame(0.0);
        rt.frame(1.0);
        let (x, y) = rt.find("map").unwrap();
        let started = Instant::now();
        for n in 0..120 {
            rt.magnify_event(
                rune::MagnifyEvent::new(if n % 2 == 0 { 0.01 } else { -0.01 }).at(x, y),
            );
            rt.frame(1.0 / 60.0);
        }
        println!(
            "PERF zoom_ms_per_frame {:.3}",
            started.elapsed().as_secs_f64() * 1000.0 / 120.0
        );

        let (send, _requests) = std::sync::mpsc::channel();
        let (_responses, receive) = std::sync::mpsc::channel();
        let mut gallery = Gallery::default();
        gallery.worker = Some(generated_art::Worker { send, receive });
        gallery.update(&session, Style::Ink, false, 0.0, &mut Tx::default());
        let started = Instant::now();
        for _ in 0..1000 {
            black_box(gallery.update(&session, Style::Ink, false, 1.0, &mut Tx::default()));
        }
        println!(
            "PERF art_planning_ms_per_tick {:.3}",
            started.elapsed().as_secs_f64()
        );

        let dir = tempfile::tempdir().unwrap();
        rt.state.journal = Some(
            tacit::timeline::Journal::open(&dir.path().join("session.json"), session).unwrap(),
        );
        let mut pixels = [232, 227, 207, 255].repeat(1280 * 860);
        let started = Instant::now();
        for n in 0..40 {
            pixels[n * 4] = n as u8;
            poll(&mut rt.state, n as f64 / 60.0, &mut Tx::default());
            rt.state.record_pixels((1280, 860), 1.0, &pixels).unwrap();
        }
        println!(
            "PERF archive_ms_per_frame {:.3}",
            started.elapsed().as_secs_f64() * 1000.0 / 40.0
        );
        let journal = rt.state.journal.as_ref().unwrap();
        let at = journal.duration();
        let started = Instant::now();
        for _ in 0..100 {
            black_box(journal.replay_scene_at(at).unwrap());
        }
        println!(
            "PERF replay_ms_per_seek {:.3}",
            started.elapsed().as_secs_f64() * 1000.0 / 100.0
        );
    }
    fn file_worker(
        s: &mut State,
    ) -> (
        std::sync::mpsc::Receiver<tacit::ingest::Request>,
        std::sync::mpsc::Sender<tacit::ingest::Response>,
    ) {
        let (send, requests) = std::sync::mpsc::channel();
        let (responses, receive) = std::sync::mpsc::channel();
        s.ingest = Some(tacit::ingest::Worker { send, receive });
        (requests, responses)
    }
    #[test]
    fn files_dragged_over_the_map_are_offered_a_place_and_taken_when_dropped() {
        use tacit::ingest::{Kind, Outcome, Reading, Response};
        let mut rt = runtime((1280.0, 860.0));
        let (requests, responses) = file_worker(&mut rt.state);
        let before = rt.state.projection.session.thoughts.len();
        let at = rt.find("drop-zone");
        assert!(at.is_some() && rt.find("drop-hint").is_none());
        let plan = PathBuf::from("/nowhere/Quarterly plan.PDF");
        rt.drag_files(vec![plan.clone()], at);
        rt.frame(0.1);
        rt.frame(0.2);
        assert!(rt.state.drop_over);
        assert_eq!(rt.drop_hovered().as_deref(), Some("drop-zone"));
        assert!(rt.find("drop-hint").is_some());
        rt.drag_files_leave();
        rt.frame(0.3);
        rt.frame(0.4);
        assert!(!rt.state.drop_over && rt.find("drop-hint").is_none());

        // A file Tacit cannot read is named, and the ones it can are taken all the same.
        rt.drop_files(
            vec![
                plan.clone(),
                PathBuf::from("/nowhere/archive.zip"),
                PathBuf::from("/nowhere/standup.mp3"),
            ],
            at,
        );
        rt.frame(0.5);
        rt.frame(0.6);
        assert!(!rt.state.drop_over);
        let first = requests.try_recv().unwrap();
        assert_eq!(
            (first.job, first.name.as_str(), first.kind, &first.path),
            (1, "Quarterly plan.PDF", Kind::Pdf, &plan)
        );
        // No archive in this window, so there is nowhere to keep the file but where it is.
        assert!(first.media.is_none());
        let second = requests.try_recv().unwrap();
        assert_eq!((second.job, second.kind), (2, Kind::Audio));
        assert!(requests.try_recv().is_err());
        assert!(
            rt.state
                .file_notice
                .starts_with("Tacit cannot read archive.zip yet")
        );
        assert!(rt.find("file-progress").is_some() && rt.find("file-notice").is_some());
        assert!(rt.find("retry-file").is_none());
        assert!(!rt.state.can_switch_session());
        click(&mut rt, "file-dismiss");
        assert!(rt.state.file_notice.is_empty() && rt.find("file-notice").is_none());
        // Nothing reaches the map until a file has been read.
        assert_eq!(rt.state.projection.session.thoughts.len(), before);

        for outcome in [
            Outcome::Stored("aa.pdf".into()),
            Outcome::Progress("page 2".into()),
            Outcome::Read(Ok(Reading {
                text: "We ship the importer in March.\nThe budget is 40,000 dollars.".into(),
                thought: "We ship the importer in March. The budget is 40,000 dollars.".into(),
            })),
        ] {
            responses.send(Response { job: 1, outcome }).unwrap();
        }
        poll_live(&mut rt.state, 2.0, &mut Tx::default());
        let s = &rt.state;
        assert_eq!(s.reading.len(), 1);
        assert_eq!(s.projection.session.thoughts.len(), before + 1);
        let thought = s.projection.session.thoughts.last().unwrap();
        assert_eq!(
            thought.text,
            "We ship the importer in March. The budget is 40,000 dollars."
        );
        assert_eq!(s.selected, Some(thought.id));
        assert_eq!(s.file_of(thought.id), Some("Quarterly plan.PDF"));
        assert_eq!(s.projection.attachments[0].asset, "aa.pdf");
        assert_eq!(
            s.voice_status,
            "Quarterly plan.PDF read as one thought · automatic splitting needs OpenRouter"
        );
        // The recording that could not be read says so, and offers nothing to read again:
        // without an archive there is no copy of it.
        responses
            .send(Response {
                job: 2,
                outcome: Outcome::Read(Err("No speech was found in standup.mp3".into())),
            })
            .unwrap();
        poll_live(&mut rt.state, 3.0, &mut Tx::default());
        rt.frame(3.1);
        assert!(rt.state.reading.is_empty() && rt.find("file-progress").is_none());
        assert_eq!(rt.state.file_notice, "No speech was found in standup.mp3");
        assert!(rt.find("file-notice").is_some() && rt.find("retry-file").is_none());
        assert_eq!(rt.state.projection.session.thoughts.len(), before + 1);
        // A late answer for a file nobody is waiting on changes nothing.
        responses
            .send(Response {
                job: 2,
                outcome: Outcome::Stored("bb.mp3".into()),
            })
            .unwrap();
        poll_live(&mut rt.state, 4.0, &mut Tx::default());
        assert_eq!(rt.state.projection.attachments.len(), 1);
        // The transcript shows what the file said under the file's name.
        rt.state.selected = None;
        rt.frame(5.0);
        assert!(rt.find("file-attachment-1").is_some());
    }
    /// A librarian whose requests the test reads and answers by hand.
    fn librarian(
        s: &mut State,
    ) -> (
        std::sync::mpsc::Receiver<tacit::knowledge::librarian::Request>,
        std::sync::mpsc::Sender<tacit::knowledge::librarian::Response>,
    ) {
        let (send, requests) = std::sync::mpsc::channel();
        let (responses, receive) = std::sync::mpsc::channel();
        s.librarian = Some(tacit::knowledge::librarian::Worker { send, receive });
        s.knowledge_root = Some(PathBuf::from("/nowhere/session.knowledge"));
        (requests, responses)
    }
    fn noted(id: &str, title: &str) -> tacit::knowledge::Note {
        tacit::knowledge::Note {
            id: id.into(),
            title: title.into(),
            topic: "Meetings".into(),
            gist: format!("{title}."),
            body: format!("{title}, as the handbook has it."),
            ..Default::default()
        }
    }
    #[test]
    fn files_dropped_on_the_knowledge_base_are_filed_as_notes_and_kept_off_the_map() {
        use tacit::ingest::Kind;
        use tacit::knowledge::Library;
        use tacit::knowledge::librarian::{Outcome, Response};
        let mut rt = runtime((1280.0, 860.0));
        let (reading, _read) = file_worker(&mut rt.state);
        let (requests, responses) = librarian(&mut rt.state);
        let before = rt.state.projection.session.clone();
        let zone = rt.find("drop-zone");
        assert!(rt.find("drop-knowledge").is_none() && rt.find("knowledge").is_none());
        let handbook = PathBuf::from("/nowhere/Team handbook.pdf");
        // The drag comes in over the map, which offers both places to let go.
        rt.drag_files(vec![handbook.clone()], zone);
        rt.frame(0.1);
        rt.frame(0.2);
        assert!(rt.state.drop_over && !rt.state.know_over);
        let know = rt.find("drop-knowledge");
        assert!(know.is_some() && rt.find("drop-hint").is_some());
        rt.drag_files_to(know);
        rt.frame(0.3);
        rt.frame(0.4);
        assert!(rt.state.know_over && !rt.state.drop_over);
        assert_eq!(rt.drop_hovered().as_deref(), Some("drop-knowledge"));
        assert!(rt.find("drop-hint").is_some() && rt.find("drop-knowledge").is_some());
        rt.drag_files_to(zone);
        rt.frame(0.5);
        rt.frame(0.6);
        assert!(rt.state.drop_over && !rt.state.know_over);
        assert_eq!(rt.drop_hovered().as_deref(), Some("drop-zone"));
        rt.drag_files_to(know);
        rt.frame(0.7);
        rt.frame(0.8);
        rt.drop_files(
            vec![handbook.clone(), PathBuf::from("/nowhere/retro.mp3")],
            know,
        );
        rt.frame(0.9);
        rt.frame(1.0);
        assert!(!rt.state.know_over && !rt.state.drop_over);
        assert!(rt.find("drop-knowledge").is_none() && rt.find("drop-hint").is_none());
        let first = requests.try_recv().unwrap();
        assert_eq!(
            (first.job, first.name.as_str(), first.kind, &first.path),
            (1, "Team handbook.pdf", Kind::Pdf, &handbook)
        );
        let second = requests.try_recv().unwrap();
        assert_eq!((second.job, second.kind), (2, Kind::Audio));
        // Nothing of it is read for the map.
        assert!(reading.try_recv().is_err() && rt.state.reading.is_empty());
        assert!(rt.find("knowledge-progress").is_some() && rt.find("file-progress").is_none());
        assert!(!rt.state.can_switch_session());

        let notes = vec![
            noted("agendas-go-out-a-day-ahead", "Agendas go out a day ahead"),
            noted("one-owner-per-decision", "One owner per decision"),
        ];
        for outcome in [
            Outcome::Progress("Writing notes · part 1 of 2".into()),
            Outcome::Library(std::sync::Arc::new(Library::of(notes))),
            Outcome::Filed(Ok(2)),
        ] {
            responses.send(Response { job: 1, outcome }).unwrap();
        }
        rt.frame(2.0);
        rt.frame(2.1);
        assert_eq!(rt.state.filing.len(), 1);
        assert_eq!(
            rt.state.status,
            "Team handbook.pdf is 2 notes in the knowledge base"
        );
        assert_eq!(rt.state.library.as_ref().map(|l| l.len()), Some(2));
        assert!(rt.find("knowledge").is_some() && rt.find("knowledge-progress").is_some());
        // A file that could not be filed says so, and the notes there stay.
        let failed = Outcome::Filed(Err("No speech was found in retro.mp3".into()));
        responses
            .send(Response {
                job: 2,
                outcome: failed,
            })
            .unwrap();
        rt.frame(3.0);
        rt.frame(3.1);
        assert!(rt.state.filing.is_empty() && rt.find("knowledge-progress").is_none());
        assert_eq!(rt.state.file_notice, "No speech was found in retro.mp3");
        assert!(rt.find("file-notice").is_some() && rt.find("retry-file").is_none());
        assert_eq!(rt.state.library.as_ref().map(|l| l.len()), Some(2));
        assert!(rt.state.can_switch_session());
        // The map is as it was: knowledge informs it and is never put on it.
        assert_eq!(rt.state.projection.session, before);
        assert!(rt.state.projection.attachments.is_empty());
    }
    #[test]
    fn a_window_with_no_knowledge_base_offers_only_the_map() {
        let mut rt = runtime((1280.0, 860.0));
        let _files = file_worker(&mut rt.state);
        let zone = rt.find("drop-zone");
        rt.drag_files(vec![PathBuf::from("/nowhere/plan.pdf")], zone);
        rt.frame(0.1);
        rt.frame(0.2);
        assert!(rt.find("drop-hint").is_some() && rt.find("drop-knowledge").is_none());
        // And a drop with no librarian to take it says so rather than losing the file silently.
        rt.state
            .file_knowledge(&[PathBuf::from("/nowhere/plan.pdf")]);
        assert_eq!(
            rt.state.file_notice,
            "The knowledge base is not open here · plan.pdf was not filed"
        );
        assert!(rt.state.filing.is_empty());
    }
    /// A window whose knowledge base holds the room's shelf of notes.
    fn reader() -> Runtime<State> {
        let mut rt = runtime((1280.0, 860.0));
        // Escape is the app's key here, as it is in the window.
        rt.on_key = Some(on_key);
        rt.state.knowledge_root = Some(PathBuf::from("/nowhere/session.knowledge"));
        rt.state.library = Some(std::sync::Arc::new(room::shelf()));
        rt.frame(0.1);
        rt
    }
    /// A researcher whose questions the test reads and answers by hand.
    fn researcher(
        s: &mut State,
    ) -> (
        std::sync::mpsc::Receiver<tacit::knowledge::research::Request>,
        std::sync::mpsc::Sender<tacit::knowledge::research::Response>,
    ) {
        let (send, requests) = std::sync::mpsc::channel();
        let (responses, receive) = std::sync::mpsc::channel();
        s.researcher = Some(tacit::knowledge::research::Worker { send, receive });
        (requests, responses)
    }
    fn press(rt: &mut Runtime<State>, key: Key) {
        rt.key(KeyEvent {
            key,
            mods: Mods::default(),
        });
        rt.frame(1.0);
    }
    #[test]
    fn the_notes_are_read_by_topic_and_along_their_links() {
        use room::Place;
        let mut rt = reader();
        let before = rt.state.projection.session.clone();
        click(&mut rt, "knowledge");
        // The room takes the map's place, and the capture dock goes with the map.
        assert!(rt.state.reading_notes() && rt.find("room").is_some());
        assert!(rt.find("map").is_none() && rt.find("thought-input").is_none());
        assert_eq!(rt.state.room.place(), &Place::Entry);
        assert!(rt.find("room-file-s9ada4").is_some() && rt.find("room-latest-k8f862").is_some());

        // In by a topic, whose overview comes before its notes.
        click(&mut rt, "room-topic-0");
        assert_eq!(rt.state.room.place(), &Place::Topic("Meetings".into()));
        assert!(rt.find("room-overview").is_some());
        click(&mut rt, "room-in-kefba9");
        assert_eq!(rt.state.room.place(), &Place::Note("kefba9".into()));
        assert!(rt.find("room-title").is_some() && rt.find("room-body").is_some());
        // A note shows where it leads and what leads to it, the disputing note among them.
        assert!(rt.find("room-to-kde39a").is_some() && rt.find("room-from-k8f862").is_some());
        click(&mut rt, "room-from-k8f862");
        assert_eq!(rt.state.room.place(), &Place::Note("k8f862".into()));
        // And back to the file it was taken from, which lists what else came from it.
        click(&mut rt, "room-source");
        assert_eq!(rt.state.room.place(), &Place::Note("s37e59".into()));
        assert!(rt.find("room-taken-k07098").is_some() && rt.find("room-source").is_none());

        // Back retraces the way, by the button and by Escape, and then leaves the room.
        click(&mut rt, "room-back");
        assert_eq!(rt.state.room.place(), &Place::Note("k8f862".into()));
        for place in [
            Place::Note("kefba9".into()),
            Place::Topic("Meetings".into()),
            Place::Entry,
        ] {
            press(&mut rt, Key::Escape);
            assert_eq!(rt.state.room.place(), &place);
        }
        assert!(rt.state.reading_notes());
        press(&mut rt, Key::Escape);
        assert!(!rt.state.reading_notes() && rt.find("room").is_none());
        assert!(rt.find("map").is_some() && rt.find("thought-input").is_some());
        // Reading changed nothing on the map.
        assert_eq!(rt.state.projection.session, before);

        // The header's way in is also the way out, and the room is where it was left.
        click(&mut rt, "knowledge");
        assert_eq!(rt.state.room.place(), &Place::Entry);
        click(&mut rt, "knowledge");
        assert!(!rt.state.reading_notes());
        // A note that has since gone from the knowledge base says so.
        rt.state.open_room();
        rt.state.room_go(Place::Note("gone".into()));
        rt.frame(2.0);
        assert!(rt.find("room-gone").is_some());
    }
    #[test]
    fn the_notes_are_searched_here_and_asked_through_the_researcher() {
        use room::Place;
        use tacit::knowledge::research::{Finding, Outcome, Point, Response};
        let mut rt = reader();
        let (requests, responses) = researcher(&mut rt.state);
        click(&mut rt, "knowledge");
        // With nothing written there is nothing to look for or ask.
        click(&mut rt, "room-find");
        click(&mut rt, "room-ask");
        assert_eq!(rt.state.room.place(), &Place::Entry);

        // Enter looks for the words on this machine: no question goes to a model.
        click(&mut rt, "room-input");
        press(&mut rt, Key::Text("incident reviews".into()));
        press(&mut rt, Key::Enter);
        assert_eq!(
            rt.state.room.place(),
            &Place::Found("incident reviews".into())
        );
        assert!(rt.find("room-hit-k8f862").is_some() && rt.find("room-nothing").is_none());
        assert!(requests.try_recv().is_err());
        // Escape first leaves the field, as it does everywhere, and then steps back. The
        // words stay in the field.
        press(&mut rt, Key::Escape);
        assert_eq!(
            rt.state.room.place(),
            &Place::Found("incident reviews".into())
        );
        press(&mut rt, Key::Escape);
        assert_eq!(rt.state.room.place(), &Place::Entry);
        assert_eq!(rt.state.room.edit.text, "incident reviews");
        click(&mut rt, "room-find");
        click(&mut rt, "room-hit-k8f862");
        assert_eq!(rt.state.room.place(), &Place::Note("k8f862".into()));
        rt.state.room.edit = TextEdit::new("zebra crossing");
        click(&mut rt, "room-find");
        assert!(rt.find("room-nothing").is_some());

        // Asking sends the question and the notes as they stand to the researcher.
        rt.state.room.edit = TextEdit::new("How many people should be in a meeting?");
        click(&mut rt, "room-ask");
        let asked = requests.try_recv().unwrap();
        assert_eq!(asked.question, "How many people should be in a meeting?");
        assert_eq!(
            asked.library.len(),
            rt.state.library.as_ref().unwrap().len()
        );
        assert_eq!(rt.state.room.place(), &Place::Answer);
        assert!(rt.find("room-progress").is_some() && rt.find("room-reply").is_none());
        // One question at a time: a second press while it is answered asks nothing.
        click(&mut rt, "room-ask");
        assert!(requests.try_recv().is_err());

        let finding = |reply: &str| {
            Outcome::Found(Ok(Box::new(Finding {
                question: asked.question.clone(),
                reply: reply.into(),
                points: vec![Point {
                    note: "kefba9".into(),
                    says: "Sets the limit of six.".into(),
                }],
                read: 1,
                ..Finding::default()
            })))
        };
        // An answer to some other question is not this one's.
        let stale = Response {
            job: asked.job + 7,
            outcome: finding("Stale."),
        };
        responses.send(stale).unwrap();
        let progress = Outcome::Progress("Reading 2 notes".into());
        let job = asked.job;
        responses
            .send(Response {
                job,
                outcome: progress,
            })
            .unwrap();
        rt.frame(2.0);
        rt.frame(2.1);
        assert_eq!(rt.state.room.progress, "Reading 2 notes");
        assert!(rt.state.room.finding.is_none() && rt.find("room-progress").is_some());
        let outcome = finding("At most six [1].");
        responses.send(Response { job, outcome }).unwrap();
        rt.frame(3.0);
        rt.frame(3.1);
        assert!(rt.find("room-progress").is_none() && rt.find("room-reply").is_some());
        assert_eq!(
            rt.state.room.finding.as_ref().unwrap().reply,
            "At most six [1]."
        );
        // The answer leads to the note it rests on, and Back returns to the answer.
        click(&mut rt, "room-basis-1");
        assert_eq!(rt.state.room.place(), &Place::Note("kefba9".into()));
        click(&mut rt, "room-back");
        assert!(rt.find("room-reply").is_some() && rt.find("room-cost").is_some());

        // A question that could not be answered says why, and one asked where there is
        // nobody to ask says that.
        click(&mut rt, "room-ask");
        let again = requests.try_recv().unwrap();
        assert!(again.job != job && rt.state.room.finding.is_none());
        let failed = Outcome::Found(Err("The notes could not be read through".into()));
        let failed = Response {
            job: again.job,
            outcome: failed,
        };
        responses.send(failed).unwrap();
        rt.frame(4.0);
        rt.frame(4.1);
        assert!(rt.find("room-failure").is_some() && rt.find("room-reply").is_none());
        assert_eq!(rt.state.room.failure, "The notes could not be read through");
        rt.state.researcher = None;
        click(&mut rt, "room-ask");
        assert!(rt.state.room.asking.is_none() && rt.find("room-failure").is_some());
        assert_eq!(
            rt.state.room.failure,
            "Asking is not available here · search and the notes are still here"
        );
    }
    #[test]
    fn there_is_no_room_without_notes_or_while_a_session_replays() {
        let mut s = State::demo();
        s.knowledge_root = Some(PathBuf::from("/nowhere/session.knowledge"));
        // Nothing filed: nothing to read.
        s.open_room();
        assert!(!s.reading_notes());
        s.library = Some(std::sync::Arc::new(tacit::knowledge::Library::of(vec![])));
        s.open_room();
        assert!(!s.reading_notes());
        s.library = Some(std::sync::Arc::new(room::shelf()));
        // What is read is no part of the session, so the room is not recorded with it.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("session.json");
        s.journal = Some(tacit::timeline::Journal::open(&path, Session::default()).unwrap());
        assert!(s.capturing_pixels());
        s.open_room();
        assert!(s.reading_notes() && !s.capturing_pixels());
        s.close_room();
        assert!(s.capturing_pixels());
        // A session that cannot be edited can still read: reading changes nothing.
        s.close_room();
        s.read_only = true;
        s.open_room();
        assert!(s.reading_notes());
        // The room keeps no more of the way back than it can hold.
        for step in 0..200 {
            s.room_go(room::Place::Found(format!("word {step}")));
        }
        assert_eq!(s.room.trail.len(), 64);
        s.room_go(room::Place::Found("word 199".into()));
        assert_eq!(s.room.trail.len(), 64, "going where one stands is no step");
    }
    #[test]
    fn every_turn_is_asked_with_the_knowledge_base_as_it_stands() {
        use tacit::knowledge::Library;
        use tacit::knowledge::librarian::{Outcome, Response};
        let mut s = State::empty();
        let (mut placing, _stewarding, answer) = agent(&mut s);
        let (_requests, responses) = librarian(&mut s);
        let mut tx = Tx::default();
        s.draft = TextEdit::new("Meetings eat the whole morning");
        s.capture();
        poll(&mut s, 1.0, &mut tx);
        let request = placing
            .try_recv()
            .expect("asked the moment a thought waits");
        assert!(request.knowledge.is_none(), "nothing is known yet");
        // The librarian says what the knowledge base holds when it opens.
        let library = Library::of(vec![noted("one-owner", "One owner per decision")]);
        let outcome = Outcome::Library(std::sync::Arc::new(library));
        responses.send(Response { job: 0, outcome }).unwrap();
        poll(&mut s, 2.0, &mut tx);
        assert_eq!(s.library.as_ref().map(|l| l.len()), Some(1));
        let ops = vec![grow("time", "Time"), file(1, "time")];
        let placed = turned(request.epoch, tacit::agent::Tier::Place, ops, "");
        answer.send(placed).unwrap();
        poll(&mut s, 2.5, &mut tx);
        s.draft = TextEdit::new("Nobody knows who decides");
        s.capture();
        poll(&mut s, 3.0, &mut tx);
        let request = placing.try_recv().expect("asked again");
        let known = request.knowledge.expect("the turn is informed");
        assert!(known.get("one-owner").is_some());
    }
    #[test]
    fn a_dropped_file_is_kept_read_and_split_like_a_recording() {
        use tacit::ingest::{Kind, Outcome, Reading, Response};
        use tacit::timeline::{Event, Journal};
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("session.json");
        let mut s = State::empty();
        s.journal = Some(Journal::open(&path, Session::default()).unwrap());
        let media = s.journal.as_ref().unwrap().root.join("media");
        let (requests, responses) = file_worker(&mut s);
        let (send, splits) = std::sync::mpsc::channel();
        let (split_results, receive) = std::sync::mpsc::channel();
        s.recording_worker = Some(tacit::recording::Worker { send, receive });
        let source = dir.path().join("notes.md");
        std::fs::write(
            &source,
            "Hosting costs doubled. We could remove unused replicas.",
        )
        .unwrap();

        s.drop_files(std::slice::from_ref(&source));
        let request = requests.try_recv().unwrap();
        assert_eq!(request.kind, Kind::Text);
        assert_eq!(request.media.as_deref(), Some(media.as_path()));
        // The worker keeps the file, then reads it: here both are done by hand.
        let asset = tacit::timeline::store(&media, &source, "md").unwrap();
        responses
            .send(Response {
                job: request.job,
                outcome: Outcome::Stored(asset.clone()),
            })
            .unwrap();
        poll_live(&mut s, 1.0, &mut Tx::default());
        assert_eq!(s.projection.attachments[0].id, "attachment-1");
        assert_eq!(s.reading[0].attachment.as_deref(), Some("attachment-1"));
        assert!(s.projection.session.thoughts.is_empty());

        // The first reading fails. The file is kept, so it can be read again.
        responses
            .send(Response {
                job: request.job,
                outcome: Outcome::Read(Err("Synthetic reading failure".into())),
            })
            .unwrap();
        poll_live(&mut s, 2.0, &mut Tx::default());
        assert_eq!(s.file_notice, "Synthetic reading failure");
        assert_eq!(s.file_retry.as_deref(), Some("attachment-1"));
        assert!(s.reading.is_empty() && s.projection.session.thoughts.is_empty());
        assert!(matches!(
            &s.journal.as_ref().unwrap().entries.last().unwrap().event,
            Event::Failure { operation, .. } if operation == "attachment/reading"
        ));
        s.retry_file();
        let again = requests.try_recv().unwrap();
        assert_eq!(again.path, media.join(&asset));
        assert!(again.media.is_none() && again.job != request.job);
        assert!(s.file_notice.is_empty() && s.file_retry.is_none());
        let words = "Hosting costs doubled. We could remove unused replicas.";
        for outcome in [
            Outcome::Stored(asset.clone()),
            Outcome::Read(Ok(Reading {
                text: words.into(),
                thought: words.into(),
            })),
        ] {
            responses
                .send(Response {
                    job: again.job,
                    outcome,
                })
                .unwrap();
        }
        poll_live(&mut s, 3.0, &mut Tx::default());
        // Kept once, read, captured and linked.
        assert_eq!(s.projection.attachments.len(), 1);
        assert_eq!(&*s.projection.readings["attachment-1"], words);
        assert_eq!(s.projection.attachment_links["attachment-1"], 1);
        assert_eq!(s.projection.session.thoughts[0].text, words);
        assert_eq!(s.history.len(), 1);
        // From here it is a recording: the listener separates it in the map's context.
        let split = splits.try_recv().unwrap();
        assert_eq!((split.id, split.text.as_str()), (1, words));
        assert!(s.pending_recordings.contains(&1));
        assert_eq!(
            s.voice_status,
            "notes.md read · separating ideas in context…"
        );
        split_results
            .send(tacit::recording::Response {
                id: 1,
                text: words.into(),
                result: Ok(vec![
                    "Hosting costs doubled. ".into(),
                    "We could remove unused replicas.".into(),
                ]),
            })
            .unwrap();
        poll_live(&mut s, 4.0, &mut Tx::default());
        assert_eq!(s.projection.session.thoughts.len(), 2);
        assert_eq!(
            s.voice_status,
            "notes.md → 2 thoughts · organizing in context"
        );
        assert!(s.can_switch_session());

        // A long file's words reach the journal before it is told in brief, so a failure
        // after that costs only the telling, and reading it again starts from those words.
        let talk = dir.path().join("talk.mp3");
        std::fs::write(&talk, "not really sound").unwrap();
        s.drop_files(std::slice::from_ref(&talk));
        let request = requests.try_recv().unwrap();
        assert!(request.text.is_none());
        let asset = tacit::timeline::store(&media, &talk, "mp3").unwrap();
        for outcome in [
            Outcome::Stored(asset),
            Outcome::Text("Everything said in the talk.".into()),
            Outcome::Read(Err(
                "The file reader did not answer · talk.mp3 is kept".into()
            )),
        ] {
            responses
                .send(Response {
                    job: request.job,
                    outcome,
                })
                .unwrap();
        }
        poll_live(&mut s, 5.0, &mut Tx::default());
        assert_eq!(
            &*s.projection.readings["attachment-2"],
            "Everything said in the talk."
        );
        assert_eq!(s.file_retry.as_deref(), Some("attachment-2"));
        assert_eq!(s.projection.session.thoughts.len(), 2);
        s.retry_file();
        let again = requests.try_recv().unwrap();
        assert_eq!(again.text.as_deref(), Some("Everything said in the talk."));
        responses
            .send(Response {
                job: again.job,
                outcome: Outcome::Read(Ok(Reading {
                    text: "Everything said in the talk.".into(),
                    thought: "The talk in brief.".into(),
                })),
            })
            .unwrap();
        poll_live(&mut s, 6.0, &mut Tx::default());
        assert_eq!(s.projection.session.thoughts.len(), 3);
        assert_eq!(s.projection.attachment_links["attachment-2"], 3);
        // The journal holds the words once, not again with the capture.
        let events = s.journal.as_ref().unwrap().root.join("events.jsonl");
        let written = std::fs::read_to_string(events).unwrap();
        assert_eq!(written.matches("Everything said in the talk.").count(), 1);
        splits.try_recv().unwrap();
        s.pending_recordings.clear();
        // All of it replays from the journal alone.
        let replayed = Journal::read(&path).unwrap();
        assert_eq!(replayed.projection.session, s.projection.session);
        assert_eq!(replayed.projection.attachments, s.projection.attachments);
        assert_eq!(replayed.projection.readings, s.projection.readings);

        // A session that only replays takes no files.
        s.read_only = true;
        s.drop_files(std::slice::from_ref(&source));
        assert!(requests.try_recv().is_err() && s.reading.is_empty());
    }
    type Asks = std::sync::mpsc::Receiver<tacit::expert::worker::Request>;
    type Tells = std::sync::mpsc::Sender<tacit::expert::worker::Response>;
    /// A builder whose requests the test reads and answers by hand.
    fn builder(s: &mut State) -> (Asks, Tells) {
        let (send, requests) = std::sync::mpsc::channel();
        let (responses, receive) = std::sync::mpsc::channel();
        s.builder = Some(tacit::expert::worker::Worker { send, receive });
        (requests, responses)
    }
    /// A part as an expert sends it: these edits, with every thought numbered below `seen`
    /// read.
    fn part(ops: serde_json::Value, seen: u64) -> tacit::expert::worker::Outcome {
        tacit::expert::worker::Outcome::Built(tacit::expert::Part {
            ops: serde_json::from_value(ops).unwrap(),
            seen,
            ..Default::default()
        })
    }
    /// A first plan from the six thoughts of the demo, in the two parts it is built in.
    fn first_plan() -> Vec<tacit::expert::worker::Outcome> {
        let opening = serde_json::json!([
            {"op": "title", "title": "Fewer, better meetings"},
            {"op": "add", "id": "fewer", "kind": "goal",
                "label": "Halve the time spent in meetings", "cites": [1]},
        ]);
        let rest = serde_json::json!([
            {"op": "add", "id": "owners", "kind": "task", "parent": "fewer",
                "label": "Name one owner for each decision",
                "attrs": {"owner": "Dana", "due": "2026-11-20"}, "cites": [4]},
            {"op": "ask", "id": "who", "about": ["owners"],
                "text": "Who names the owners?", "cites": [4]},
        ]);
        vec![part(opening, 4), part(rest, 7)]
    }
    /// Presses the ask with this key and answers as its expert would: these parts, and then
    /// the end.
    fn answered(
        rt: &mut Runtime<State>,
        key: &str,
        (requests, responses): &(Asks, Tells),
        parts: Vec<tacit::expert::worker::Outcome>,
    ) -> tacit::expert::worker::Request {
        use tacit::expert::worker::{Outcome, Response};
        click(rt, key);
        let asked = requests.try_recv().expect("a build was asked for");
        let done = Outcome::Done {
            failure: None,
            spent: String::new(),
        };
        for outcome in parts.into_iter().chain([done]) {
            let job = asked.job;
            responses.send(Response { job, outcome }).unwrap();
        }
        rt.frame(2.0);
        rt.frame(2.1);
        asked
    }
    /// Asks for the plan and answers as the planner would: these parts, and then the end.
    fn plan(
        rt: &mut Runtime<State>,
        planner: &(Asks, Tells),
        parts: Vec<tacit::expert::worker::Outcome>,
    ) -> tacit::expert::worker::Request {
        answered(rt, "build-plan", planner, parts)
    }
    /// Asks for the process and answers as the designer would: these parts, and then the end.
    fn process(
        rt: &mut Runtime<State>,
        designer: &(Asks, Tells),
        parts: Vec<tacit::expert::worker::Outcome>,
    ) -> tacit::expert::worker::Request {
        answered(rt, "build-process", designer, parts)
    }
    /// A first process from the six thoughts of the demo, in one part.
    fn first_process() -> Vec<tacit::expert::worker::Outcome> {
        let ops = serde_json::json!([
            {"op": "title", "title": "Deciding in a meeting"},
            {"op": "add", "id": "raised", "kind": "trigger", "label": "A decision is raised",
                "cites": [1]},
            {"op": "add", "id": "decide", "kind": "step", "label": "Decide it in the meeting",
                "attrs": {"role": "Chair"}, "cites": [2]},
            {"op": "add", "id": "decided", "kind": "outcome",
                "label": "The decision is written down", "cites": [3]},
            {"op": "link", "from": "raised", "to": "decide", "kind": "then"},
            {"op": "link", "from": "decide", "to": "decided", "kind": "then"},
        ]);
        vec![part(ops, 7)]
    }
    /// Whether these words are on screen.
    /// Whether a build is offered: on the page being read, or on the page of what could be
    /// made. `Some` when it is, as `find` would say of a key on screen.
    fn offer(rt: &mut Runtime<State>, key: &str) -> Option<()> {
        rt.frame(1.0);
        if rt.find(key).is_some() {
            return Some(());
        }
        rt.find("make")?;
        let (open, picked) = (rt.state.reading_artifact(), rt.state.desk.picked.clone());
        rt.state.open_catalogue();
        rt.invalidate();
        rt.frame(1.0);
        let found = rt.find(key).map(|_| ());
        match open {
            Some(expert) => rt.state.open_artifact(expert),
            None => rt.state.close_artifact(),
        }
        rt.state.desk.picked = picked;
        rt.invalidate();
        rt.frame(1.0);
        found
    }
    fn shows(rt: &Runtime<State>, words: &str) -> bool {
        let elements = rt.elements();
        let mut texts = elements.iter().filter(|e| !e.exiting);
        texts.any(|e| e.text.as_deref().is_some_and(|text| text.contains(words)))
    }
    fn say(rt: &mut Runtime<State>, words: &str) {
        click(rt, "thought-input");
        press(rt, Key::Text(words.into()));
        press(rt, Key::Enter);
    }
    #[test]
    fn a_plan_is_built_when_asked_and_read_in_place_of_the_map() {
        use tacit::expert::worker::{Outcome, Response};
        let mut rt = runtime((1280.0, 860.0));
        // With nobody to build it, nothing offers a plan.
        assert!(offer(&mut rt, "build-plan").is_none());
        let (requests, responses) = builder(&mut rt.state);
        rt.invalidate();
        let before = rt.state.projection.session.clone();
        click(&mut rt, "build-plan");
        // The plan takes the map's place at once. The dock stays, for what is said next.
        assert!(rt.find("artifact").is_some() && rt.find("map").is_none());
        assert!(rt.find("thought-input").is_some());
        let asked = requests.try_recv().unwrap();
        assert_eq!(asked.expert.id, "planner");
        assert!(asked.session == before && asked.current.is_none());
        assert!(asked.calendar.today.is_some());
        assert!(rt.find("artifact-progress").is_some() && rt.find("artifact-doing").is_some());
        assert!(offer(&mut rt, "build-plan").is_none() && rt.find("undo").is_none());
        // One build at a time: asking again asks nothing.
        rt.state.build(asked.expert);
        assert!(requests.try_recv().is_err());

        let job = asked.job;
        let tell = |outcome| responses.send(Response { job, outcome }).unwrap();
        // What some other build finished is not this one's.
        let stale = part(serde_json::json!([{"op": "title", "title": "Stale"}]), 3);
        let stale = Response {
            job: job + 7,
            outcome: stale,
        };
        responses.send(stale).unwrap();
        tell(Outcome::Doing("Reading part 1 of 2".into()));
        rt.frame(2.0);
        rt.frame(2.1);
        assert!(shows(&rt, "Reading part 1 of 2…"));
        assert!(rt.state.artifact(asked.expert).is_none());
        // Each part is in the plan as soon as it is finished.
        let mut parts = first_plan();
        tell(parts.remove(0));
        rt.frame(3.0);
        rt.frame(3.1);
        assert!(rt.find("node-fewer").is_some() && rt.find("artifact-progress").is_some());
        tell(parts.remove(0));
        tell(Outcome::Done {
            failure: None,
            spent: "2 model calls and 900 tokens, $0.0021".into(),
        });
        rt.frame(4.0);
        rt.frame(4.1);
        assert!(rt.find("artifact-progress").is_none() && rt.find("artifact-doing").is_none());
        assert!(rt.find("node-owners").is_some() && rt.find("question-who").is_some());
        assert!(shows(&rt, "Fewer, better meetings") && shows(&rt, "$0.0021"));
        assert!(shows(&rt, "owner Dana · due 20 Nov 2026"));
        let built = rt.state.artifact(asked.expert).unwrap();
        assert_eq!(
            (built.nodes.len(), built.questions.len(), built.seen),
            (2, 1, 7)
        );
        // Everything said has been read, so nothing offers to read it again.
        assert!(offer(&mut rt, "build-plan").is_none() && rt.find("artifact-behind").is_none());
        // The map is untouched, and the two are one press apart.
        assert_eq!(rt.state.projection.session, before);
        click(&mut rt, "view-map");
        assert!(rt.find("map").is_some() && rt.find("artifact").is_none());
        assert!(offer(&mut rt, "build-plan").is_none());
        click(&mut rt, "view-plan");
        assert!(rt.find("artifact").is_some() && rt.find("map").is_none());
    }
    #[test]
    fn talking_more_updates_a_plan_and_undo_takes_back_one_build() {
        let mut rt = runtime((1280.0, 860.0));
        let planner = builder(&mut rt.state);
        rt.invalidate();
        let expert = plan(&mut rt, &planner, first_plan()).expert;
        let first = rt.state.artifact(expert).cloned().unwrap();
        // The map's undo is the map's: a thought taken back there leaves the plan as it was,
        // and with nothing new to read.
        click(&mut rt, "view-map");
        say(&mut rt, "One more idea");
        assert_eq!(rt.state.projection.session.thoughts.len(), 7);
        click(&mut rt, "undo");
        assert_eq!(rt.state.projection.session.thoughts.len(), 6);
        assert_eq!(rt.state.artifact(expert), Some(&first));
        click(&mut rt, "view-plan");
        assert!(offer(&mut rt, "build-plan").is_none() && rt.find("artifact-behind").is_none());

        // What is said under the plan leaves it behind, and an update reads only that.
        say(&mut rt, "Sam will run the server audit");
        let said = rt.state.projection.session.clone();
        assert!(rt.find("artifact-behind").is_some());
        let more = serde_json::json!([
            {"op": "add", "id": "audit", "kind": "task", "parent": "fewer",
                "label": "Audit the servers", "attrs": {"owner": "Sam"}, "cites": [8]},
        ]);
        let update = plan(&mut rt, &planner, vec![part(more, 9)]);
        assert_eq!(update.current.as_ref(), Some(&first));
        assert_eq!(update.session, said);
        assert_eq!(rt.state.artifact(expert).unwrap().nodes.len(), 3);
        assert!(offer(&mut rt, "build-plan").is_none() && rt.find("artifact-behind").is_none());

        // One undo takes back the update. What was said stays said, so the plan is behind.
        click(&mut rt, "undo");
        assert_eq!(rt.state.artifact(expert), Some(&first));
        assert_eq!(rt.state.projection.session, said);
        assert!(rt.find("artifact-behind").is_some() && offer(&mut rt, "build-plan").is_some());
        // The next takes back the first build whole, both of its parts. Nothing is left to
        // read, so the map is back.
        click(&mut rt, "undo");
        assert!(rt.state.artifact(expert).is_none());
        assert!(rt.find("map").is_some() && rt.find("artifact").is_none());
        assert!(offer(&mut rt, "build-plan").is_some() && rt.find("view-plan").is_none());
        assert_eq!(rt.state.projection.session, said);
        // And undo is the map's again.
        click(&mut rt, "undo");
        assert_eq!(rt.state.projection.session.thoughts.len(), 6);
    }
    #[test]
    fn a_build_that_stops_short_says_why_and_keeps_what_it_finished() {
        use tacit::expert::worker::{Outcome, Response};
        let mut rt = runtime((1280.0, 860.0));
        let (requests, responses) = builder(&mut rt.state);
        rt.invalidate();
        // Nothing was finished: the reason stands where the plan would be, and there is
        // nothing to take back.
        click(&mut rt, "build-plan");
        let asked = requests.try_recv().unwrap();
        let outcome = Outcome::Done {
            failure: Some("The planner needs OpenRouter".into()),
            spent: String::new(),
        };
        let job = asked.job;
        responses.send(Response { job, outcome }).unwrap();
        rt.frame(2.0);
        rt.frame(2.1);
        assert!(rt.find("artifact-failure").is_some() && rt.find("artifact-progress").is_none());
        assert!(shows(&rt, "The planner needs OpenRouter"));
        assert!(rt.state.artifact(asked.expert).is_none() && rt.find("undo").is_none());

        // Asking again is offered beside the reason, and puts the reason away.
        click(&mut rt, "build-plan");
        let again = requests.try_recv().unwrap();
        assert!(again.job != job && rt.find("artifact-failure").is_none());
        // This time one part is finished before the model gives out.
        let job = again.job;
        let outcome = first_plan().remove(0);
        responses.send(Response { job, outcome }).unwrap();
        let outcome = Outcome::Done {
            failure: Some("The planner is unavailable".into()),
            spent: "1 model call and 400 tokens, $0.0010".into(),
        };
        responses.send(Response { job, outcome }).unwrap();
        rt.frame(3.0);
        rt.frame(3.1);
        assert!(rt.find("artifact-failure").is_some() && rt.find("node-fewer").is_some());
        assert_eq!(rt.state.artifact(again.expert).unwrap().seen, 4);
        // The rest is still to read, and what was kept can be taken back.
        assert!(offer(&mut rt, "build-plan").is_some());
        click(&mut rt, "undo");
        assert!(rt.state.artifact(again.expert).is_none() && rt.find("map").is_some());

        // A builder that is gone says so, once, and then nothing offers to build.
        drop(requests);
        click(&mut rt, "build-plan");
        assert!(rt.state.builder.is_none() && rt.find("artifact-progress").is_none());
        assert!(shows(&rt, "The planner has stopped"));
        assert!(offer(&mut rt, "build-plan").is_none());
    }
    #[test]
    fn a_part_the_plan_cannot_take_ends_the_build_and_harms_nothing() {
        use std::sync::atomic::Ordering;
        use tacit::expert::worker::Response;
        let mut rt = runtime((1280.0, 860.0));
        let (requests, responses) = builder(&mut rt.state);
        rt.invalidate();
        click(&mut rt, "build-plan");
        let asked = requests.try_recv().unwrap();
        let orphan = serde_json::json!([
            {"op": "add", "id": "lost", "kind": "task", "parent": "nowhere",
                "label": "Belongs to nothing", "cites": [2]},
        ]);
        let mut parts = first_plan();
        // A good part, one that fits nowhere, and one sent before the builder heard to stop.
        for outcome in [parts.remove(0), part(orphan, 5), parts.remove(0)] {
            let job = asked.job;
            responses.send(Response { job, outcome }).unwrap();
        }
        rt.frame(2.0);
        rt.frame(2.1);
        assert!(
            asked.stop.load(Ordering::Relaxed),
            "nothing more is asked of the model"
        );
        assert!(rt.find("artifact-failure").is_some() && rt.find("artifact-progress").is_none());
        assert!(shows(&rt, "The plan refused a change"));
        // The session can still be edited, and the part before it is kept.
        assert!(!rt.state.read_only);
        let built = rt.state.artifact(asked.expert).unwrap();
        assert_eq!((built.nodes.len(), built.seen), (1, 4));
    }
    #[test]
    fn a_plan_is_built_only_where_it_can_be_kept_and_read_wherever_it_is() {
        use tacit::timeline::Journal;
        // Nothing said: nothing to plan.
        let mut rt = runtime((1280.0, 860.0));
        rt.state = State::empty();
        let _nobody = builder(&mut rt.state);
        rt.invalidate();
        rt.frame(0.1);
        assert!(rt.state.can_build() && offer(&mut rt, "build-plan").is_none());

        // A plan built in a session that is kept is in its journal, part by part.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("session.json");
        let mut rt = runtime((1280.0, 860.0));
        let session = rt.state.projection.session.clone();
        rt.state.journal = Some(Journal::open(&path, session).unwrap());
        let planner = builder(&mut rt.state);
        rt.invalidate();
        let expert = plan(&mut rt, &planner, first_plan()).expert;
        let built = rt.state.artifact(expert).cloned().unwrap();
        let kept = Journal::read(&path).unwrap();
        assert_eq!(kept.projection.artifacts.get(expert.artifact), Some(&built));
        let changes = kept.entries.iter().flat_map(|entry| entry.event.leaves());
        let parts =
            changes.filter(|event| matches!(event, tacit::timeline::Event::ArtifactChanged { .. }));
        assert_eq!(parts.count(), 2);

        // While the session replays, the plan is neither shown nor offered.
        click(&mut rt, "view-map");
        rt.state.toggle_replay();
        assert!(rt.state.replay.is_some());
        rt.invalidate();
        rt.frame(1.0);
        assert!(rt.find("artifacts").is_none());
        rt.state.open_artifact(expert);
        rt.state.build(expert);
        assert!(rt.state.reading_artifact().is_none() && planner.0.try_recv().is_err());
        rt.state.toggle_replay();
        assert!(rt.state.replay.is_none());
        rt.invalidate();
        rt.frame(1.0);

        // A session that cannot be edited still reads its plan, and builds nothing.
        say(&mut rt, "Sam will run the server audit");
        click(&mut rt, "view-plan");
        assert!(offer(&mut rt, "build-plan").is_some());
        rt.state.read_only = true;
        rt.invalidate();
        rt.frame(1.0);
        assert!(rt.find("artifact").is_some() && rt.find("node-owners").is_some());
        assert!(offer(&mut rt, "build-plan").is_none() && rt.find("undo").is_none());
        rt.state.build(expert);
        rt.state.undo();
        assert!(planner.0.try_recv().is_err());
        assert_eq!(rt.state.artifact(expert), Some(&built));
        // So does one with nobody to build.
        let mut rt = runtime((1280.0, 860.0));
        rt.state = State::plan_demo();
        rt.state.close_artifact();
        rt.invalidate();
        rt.frame(0.1);
        assert!(offer(&mut rt, "build-plan").is_none());
        click(&mut rt, "view-plan");
        assert!(rt.find("artifact").is_some() && offer(&mut rt, "build-plan").is_none());
    }
    #[test]
    fn a_build_waits_for_what_was_just_said_and_starts_without_taking_the_screen() {
        let mut rt = runtime((1280.0, 860.0));
        let (requests, _responses) = builder(&mut rt.state);
        // A recording is still being split into thoughts.
        rt.state.pending_recordings.insert(1);
        rt.invalidate();
        click(&mut rt, "build-plan");
        assert!(requests.try_recv().is_err());
        assert!(rt.find("artifact-progress").is_some());
        assert!(shows(&rt, "Hearing the last of what was said…"));
        // Meanwhile the map is read again, and one more thing is said.
        click(&mut rt, "view-map");
        say(&mut rt, "Sam will run the server audit");
        assert!(rt.find("map").is_some() && requests.try_recv().is_err());
        rt.state.pending_recordings.clear();
        rt.frame(2.0);
        rt.frame(2.1);
        // The build reads the conversation as it is when the wait ends, and the map stays.
        let asked = requests.try_recv().unwrap();
        assert_eq!(asked.session, rt.state.projection.session);
        assert_eq!(asked.session.thoughts.len(), 7);
        assert!(rt.find("map").is_some() && rt.find("artifact").is_none());
        // Its tab over the map says it is under way, and is the way to watch it.
        assert!(rt.find("artifact-progress").is_some());
        click(&mut rt, "view-plan");
        assert!(rt.find("artifact").is_some() && rt.find("artifact-doing").is_some());
        // A session cannot be replayed while a plan is being built into it.
        assert!(!rt.state.can_play_session());
    }
    #[test]
    fn a_plan_is_left_out_of_the_recording_and_escape_steps_out_of_it() {
        // What is read is no part of the session, so the plan is not recorded with it.
        let mut s = State::plan_demo();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("session.json");
        s.journal = Some(tacit::timeline::Journal::open(&path, Session::default()).unwrap());
        assert!(s.reading_artifact().is_some() && !s.capturing_pixels());
        s.close_artifact();
        assert!(s.capturing_pixels());

        // Escape first puts away the words a task rests on, and then leaves for the map.
        let mut rt = reader();
        rt.state.projection = State::plan_demo().projection;
        rt.invalidate();
        click(&mut rt, "view-plan");
        rt.state.pick("one-owner");
        rt.invalidate();
        rt.frame(1.0);
        assert!(rt.find("sources-one-owner").is_some());
        press(&mut rt, Key::Escape);
        assert!(rt.find("sources-one-owner").is_none() && rt.find("artifact").is_some());
        press(&mut rt, Key::Escape);
        assert!(rt.find("map").is_some() && rt.find("artifact").is_none());
        // The plan and the knowledge room take each other's place.
        click(&mut rt, "view-plan");
        click(&mut rt, "knowledge");
        assert!(rt.find("room").is_some() && rt.find("artifact").is_none());
        assert!(rt.find("artifacts").is_none());
        press(&mut rt, Key::Escape);
        assert!(rt.find("map").is_some());
        rt.state.open_room();
        rt.state.open_artifact(&tacit::expert::planner::PLANNER);
        rt.frame(1.0);
        assert!(rt.find("artifact").is_some() && rt.find("room").is_none());
    }
    #[test]
    fn a_plan_shows_the_words_each_part_of_it_rests_on() {
        let mut rt = runtime((1280.0, 860.0));
        let planner = builder(&mut rt.state);
        rt.invalidate();
        let parts = serde_json::json!([
            {"op": "add", "id": "fewer", "kind": "goal",
                "label": "Halve the time spent in meetings", "cites": [1]},
            {"op": "add", "id": "prepare", "kind": "phase", "parent": "fewer",
                "label": "Before the first week"},
            {"op": "add", "id": "owners", "kind": "task", "parent": "prepare",
                "label": "Name one owner for each decision", "cites": [2, 4]},
            {"op": "add", "id": "rooms", "kind": "task", "parent": "prepare",
                "label": "Book smaller rooms"},
            {"op": "ask", "id": "who", "about": ["owners", "rooms"],
                "text": "Who names the owners?", "cites": [4]},
        ]);
        let expert = plan(&mut rt, &planner, vec![part(parts, 7)]).expert;
        // Nobody said the last task: it is marked as the planner's own. A phase gathers what
        // is under it, and needs nobody's words.
        assert!(shows(&rt, "assumed") && !shows(&rt, "source removed"));
        let said = tacit::expert::said(&rt.state.projection.session);
        let (second, fourth) = (said[&2].to_owned(), said[&4].to_owned());
        click(&mut rt, "node-owners");
        assert!(rt.find("sources-owners").is_some());
        assert!(shows(&rt, &format!("#2 “{second}”")) && shows(&rt, &format!("#4 “{fourth}”")));
        assert!(shows(&rt, "? Who names the owners?"));
        // One node's sources at a time, and a second press puts them away.
        click(&mut rt, "node-rooms");
        assert!(rt.find("sources-owners").is_none() && rt.find("sources-rooms").is_some());
        assert!(shows(&rt, "The planner assumed it."));
        click(&mut rt, "node-prepare");
        assert!(shows(&rt, "This gathers what is under it."));
        click(&mut rt, "node-prepare");
        assert!(rt.find("sources-prepare").is_none() && rt.state.desk.picked.is_none());

        // Words taken off the map are shown as removed, and what rested on them alone
        // says so. That is something an update can mend.
        assert!(offer(&mut rt, "build-plan").is_none());
        for id in [1, 2] {
            rt.state.selected = Some(id);
            rt.state.remove_selected();
        }
        rt.state.pick("owners");
        rt.invalidate();
        rt.frame(3.0);
        assert!(shows(&rt, &format!("#2 “{second}” · since removed")));
        assert!(shows(&rt, &format!("#4 “{fourth}”")) && !shows(&rt, &format!("#4 “{fourth}” ·")));
        assert!(shows(&rt, "source removed") && rt.find("artifact-behind").is_some());
        assert!(offer(&mut rt, "build-plan").is_some());
        assert_eq!(rt.state.artifact(expert).unwrap().nodes.len(), 4);
    }
    #[test]
    fn an_expert_is_asked_with_the_knowledge_base_as_it_stands() {
        use tacit::knowledge::Library;
        let mut rt = runtime((1280.0, 860.0));
        let planner = builder(&mut rt.state);
        rt.invalidate();
        // With no notes kept, a plan is built without any.
        let first = plan(&mut rt, &planner, first_plan());
        assert!(first.knowledge.is_none());
        // A note filed since goes with the next turn, an update and an instruction alike.
        let library = Library::of(vec![noted("one-owner", "One owner per decision")]);
        rt.state.library = Some(std::sync::Arc::new(library));
        rt.invalidate();
        let knows = |asked: &tacit::expert::worker::Request| {
            let known = asked.knowledge.as_ref().expect("the turn is informed");
            known.get("one-owner").is_some()
        };
        say(&mut rt, "Sam will run the server audit");
        let more = serde_json::json!([
            {"op": "add", "id": "audit", "kind": "task", "parent": "fewer",
                "label": "Audit the servers", "attrs": {"owner": "Sam"}, "cites": [8]},
        ]);
        assert!(knows(&plan(&mut rt, &planner, vec![part(more, 9)])));
        assert!(knows(&direct(&mut rt, &planner, "Give the audit two days")));
    }
    #[test]
    fn a_plan_names_the_notes_of_the_users_that_it_follows() {
        use tacit::knowledge::Library;
        let dir = tempfile::tempdir().unwrap();
        let mut rt = runtime((1280.0, 860.0));
        let planner = builder(&mut rt.state);
        let library = Library::of(vec![noted("one-owner", "One owner per decision")]);
        rt.state.library = Some(std::sync::Arc::new(library));
        rt.invalidate();
        let parts = serde_json::json!([
            {"op": "title", "title": "Fewer, better meetings"},
            {"op": "add", "id": "fewer", "kind": "goal",
                "label": "Halve the time spent in meetings", "cites": [1]},
            {"op": "add", "id": "owners", "kind": "task", "parent": "fewer",
                "label": "Name one owner for each decision", "follows": ["one-owner"]},
            {"op": "add", "id": "agenda", "kind": "task", "parent": "fewer",
                "label": "Send an agenda a day ahead", "cites": [4], "follows": ["one-owner"]},
            {"op": "ask", "id": "who", "about": ["owners"],
                "text": "Who names the owners?", "follows": ["one-owner"]},
        ]);
        let expert = plan(&mut rt, &planner, vec![part(parts, 7)]).expert;
        // Nobody said the first task: a note of the user's calls for it. It is marked so, and
        // not as the planner's own. What was said as well has no mark.
        assert!(reads(&rt, "node-owners", "from a note") && !shows(&rt, "assumed"));
        assert!(!reads(&rt, "node-agenda", "from a note"));
        // The note is named as the user filed it: by its title.
        let title = "“One owner per decision”";
        let called = |note: &str| format!("Called for by your note {note}");
        let follows = |note: &str| format!("Follows your note {note}");
        assert!(reads(&rt, "question-who", &called(title)));
        click(&mut rt, "node-owners");
        assert!(reads(&rt, "sources-owners", &follows(title)));
        let unsaid = "Nobody said this: your notes call for it.";
        assert!(reads(&rt, "sources-owners", unsaid));
        click(&mut rt, "node-agenda");
        let fourth = tacit::expert::said(&rt.state.projection.session)[&4].to_owned();
        assert!(reads(&rt, "sources-agenda", &format!("#4 “{fourth}”")));
        assert!(reads(&rt, "sources-agenda", &follows(title)) && !shows(&rt, unsaid));
        // The file the plan is saved as names it too.
        let save = |rt: &mut Runtime<State>, name: &str| {
            click(rt, "export-artifact");
            rt.resolve_file_dialog(Some(dir.path().join(name))).unwrap();
            rt.frame(3.0);
            std::fs::read_to_string(dir.path().join(name)).unwrap()
        };
        let task = "  - **Task:** Name one owner for each decision";
        let saved = save(&mut rt, "kept.md");
        assert!(
            saved.contains(&format!("{task} · *follows {title}*\n")),
            "{saved}"
        );

        // A note the user no longer keeps is named as it was followed.
        rt.state.library = Some(std::sync::Arc::new(Library::of(vec![])));
        rt.invalidate();
        rt.frame(4.0);
        let gone = "[one-owner], which you no longer keep";
        assert!(reads(&rt, "sources-agenda", &follows(gone)));
        assert!(reads(&rt, "question-who", &called(gone)));
        assert!(reads(&rt, "node-owners", "from a note"));
        let saved = save(&mut rt, "gone.md");
        assert!(
            saved.contains(&format!("{task} · *follows a note*\n")),
            "{saved}"
        );
        // With no knowledge base open, all that is known of the note is what it was called.
        rt.state.library = None;
        rt.invalidate();
        rt.frame(5.0);
        assert!(reads(&rt, "sources-agenda", &follows("[one-owner]")));
        assert!(reads(&rt, "question-who", &called("[one-owner]")));
        assert!(!shows(&rt, "no longer keep"));
        assert_eq!(rt.state.artifact(expert).unwrap().nodes.len(), 3);
    }
    #[test]
    fn the_plan_in_the_demo_is_built_whole_from_what_its_conversation_says() {
        let s = State::plan_demo();
        let expert = &tacit::expert::planner::PLANNER;
        let built = s.artifact(expert).unwrap();
        assert_eq!(
            (built.nodes.len(), built.links.len(), built.questions.len()),
            (6, 1, 3)
        );
        // Every node rests on words that are still in the conversation, and all of it is read.
        let said = tacit::expert::said(&s.projection.session);
        let cited = built.nodes.iter().flat_map(|node| &node.cites);
        assert!(cited.clone().count() > 0 && cited.clone().all(|id| said.contains_key(id)));
        assert!(!tacit::expert::stale(built, &s.projection.session));
        assert!(tacit::expert::findings(expert, built, &s.projection.session).is_empty());
        assert_eq!(s.desk.picked.as_deref(), Some("one-owner"));
    }
    /// Where the element with this key is drawn.
    fn rect(rt: &Runtime<State>, key: &str) -> [f32; 4] {
        let elements = rt.elements();
        let mut shown = elements.iter().filter(|e| !e.exiting);
        let found = shown.find(|e| e.key.as_deref() == Some(key));
        found.unwrap_or_else(|| panic!("missing {key}")).rect
    }
    /// What is on screen inside the element with this key.
    fn within(rt: &Runtime<State>, key: &str) -> Vec<rune::ElementInfo> {
        let elements = rt.elements();
        let mut shown = elements.iter().filter(|e| !e.exiting);
        let found = shown.find(|e| e.key.as_deref() == Some(key));
        let under = format!("{}/", found.unwrap_or_else(|| panic!("missing {key}")).path);
        let inside = elements.iter().filter(|e| !e.exiting);
        inside
            .filter(|e| e.path.starts_with(&under))
            .cloned()
            .collect()
    }
    /// Whether these words are on screen inside the element with this key.
    fn reads(rt: &Runtime<State>, key: &str, words: &str) -> bool {
        let inside = within(rt, key);
        let mut texts = inside.iter().filter_map(|e| e.text.as_deref());
        texts.any(|text| text.contains(words))
    }
    /// The output an artifact is read in, by the key of its tab.
    fn chosen(rt: &Runtime<State>) -> Vec<String> {
        let elements = rt.elements();
        let tabs = elements.iter().filter(|e| e.item_selected && !e.exiting);
        let keys = tabs.filter_map(|e| e.key.clone());
        keys.filter(|key| key.starts_with("output-")).collect()
    }
    #[test]
    fn a_plan_is_read_as_a_table_and_on_a_timeline_and_no_model_is_asked_again() {
        let mut rt = runtime((1280.0, 860.0));
        rt.state = State::plan_demo();
        let (requests, _responses) = builder(&mut rt.state);
        rt.invalidate();
        rt.frame(0.1);
        rt.frame(0.2);
        let before = rt.state.projection.clone();
        // First the outline: all that is in the plan, the open questions, and the words the
        // picked task rests on.
        for key in [
            "node-fewer-meetings",
            "node-left-out",
            "question-hybrid-days",
        ] {
            assert!(rt.find(key).is_some(), "{key}");
        }
        assert!(rt.find("sources-one-owner").is_some());
        assert!(rt.find("table").is_none() && rt.find("timeline").is_none());

        // The tasks as a table: a row for each task, and for nothing else.
        click(&mut rt, "output-1");
        assert!(rt.find("table").is_some() && rt.find("node-fewer-meetings").is_none());
        for task in ["one-owner", "gather-input", "audit-servers"] {
            assert!(rt.find(&format!("row-{task}")).is_some(), "{task}");
        }
        assert!(rt.find("row-left-out").is_none() && rt.find("row-fewer-meetings").is_none());
        // Each value stands under the name of its column, and a day reads as a day.
        let left = |rt: &Runtime<State>, words: &str| {
            let cells = within(rt, "table");
            let cell = cells.iter().find(|e| e.text.as_deref() == Some(words));
            cell.unwrap_or_else(|| panic!("missing {words}")).rect[0]
        };
        for (column, value) in [
            ("Owner", "Dana"),
            ("Owner", "Sam"),
            ("Start", "23 Nov 2026"),
            ("Due", "20 Nov 2026"),
            ("Due", "4 Dec 2026"),
            ("Effort", "2 days"),
        ] {
            let (head, cell) = (left(&rt, column), left(&rt, value));
            assert!((head - cell).abs() < 0.5, "{value} is not under {column}");
        }
        assert!(left(&rt, "Owner") < left(&rt, "Start") && left(&rt, "Start") < left(&rt, "Due"));
        // The task that was picked is still the one whose sources are read. The questions are
        // counted and listed over every view, in the planner's review.
        assert!(rt.find("sources-one-owner").is_some());
        assert!(rt.find("question-hybrid-days").is_some() && shows(&rt, "3 open questions"));

        // The same plan on a timeline: a bar from a task's first day through its last, and a
        // marker on the day of a task that has only the one. With the review put away the
        // chart has the whole page.
        click(&mut rt, "review-fold");
        assert!(rt.find("question-hybrid-days").is_none() && shows(&rt, "3 open questions"));
        click(&mut rt, "output-2");
        assert!(rt.find("timeline").is_some() && rt.find("table").is_none());
        let track = rect(&rt, "timeline-arrows");
        let (bar, mark) = (rect(&rt, "bar-gather-input"), rect(&rt, "mark-one-owner"));
        // Fifteen days share the track, 20 November to 4 December. The bar holds the last
        // twelve and the marker stands in the middle of the first, in the lane above.
        let day = track[2] / 15.0;
        assert!((bar[0] - (track[0] + 3.0 * day)).abs() < 1.0);
        assert!((bar[2] - 12.0 * day).abs() < 1.0);
        assert!((mark[0] + mark[2] / 2.0 - (track[0] + day / 2.0)).abs() < 1.0);
        assert!(mark[1] < bar[1]);
        assert!(reads(&rt, "row-one-owner", "Task  due 20 Nov 2026"));
        assert!(reads(
            &rt,
            "row-gather-input",
            "Task  23 Nov – 4 Dec 2026  1 question"
        ));
        // A task with no day is listed apart, and why. Nothing here begins too early.
        assert!(reads(&rt, "apart-audit-servers", "No dates"));
        assert!(rt.find("row-audit-servers").is_none());
        let keyed = |rt: &Runtime<State>, begins: &str| {
            let elements = rt.elements();
            let mut keys = elements.iter().filter_map(|e| e.key.as_deref());
            keys.any(|key| key.starts_with(begins))
        };
        assert!(!keyed(&rt, "early-") && !keyed(&rt, "loose-"));
        // A lane cannot grow, so the picked task is read in full under the chart.
        let chart = rect(&rt, "timeline");
        assert!(rect(&rt, "node-one-owner")[1] >= chart[1] + chart[3]);
        assert!(rt.find("sources-one-owner").is_some());
        // A press on a lane picks it, on its bar and under the arrows too: they lie over the
        // lanes and are only drawn.
        let over = within(&rt, "timeline");
        let mut drawn = over.iter().filter(|e| e.inert);
        assert!(drawn.any(|e| e.key.as_deref() == Some("timeline-arrows")));
        let (x, y) = rt.find("row-gather-input").unwrap();
        assert!(bar[0] < x && x < bar[0] + bar[2] && bar[1] < y && y < bar[1] + bar[3]);
        click(&mut rt, "row-gather-input");
        assert_eq!(rt.state.desk.picked.as_deref(), Some("gather-input"));
        assert!(rt.find("sources-gather-input").is_some());
        assert!(rt.find("sources-one-owner").is_none());

        // The risks are a table of their own. No task is listed there, so none stays picked.
        click(&mut rt, "output-3");
        assert!(rt.find("row-left-out").is_some() && rt.find("row-gather-input").is_none());
        assert!(rt.state.desk.picked.is_none());
        assert_eq!(chosen(&rt), ["output-3"]);
        // The view is the one the plan is read in when it is come back to.
        click(&mut rt, "view-map");
        assert!(rt.find("map").is_some() && rt.find("artifact").is_none());
        click(&mut rt, "view-plan");
        assert!(rt.find("row-left-out").is_some());
        assert_eq!(chosen(&rt), ["output-3"]);

        // All of it was read from the plan as it stood: nothing was asked and nothing changed.
        assert!(requests.try_recv().is_err());
        assert_eq!(rt.state.projection, before);
    }
    #[test]
    fn a_timeline_says_what_it_cannot_draw_and_what_begins_too_early() {
        let mut rt = runtime((1280.0, 860.0));
        let planner = builder(&mut rt.state);
        rt.invalidate();
        let ops = serde_json::json!([
            {"op": "add", "id": "calm", "kind": "goal", "label": "Calmer weeks", "cites": [1]},
            {"op": "add", "id": "learn", "kind": "phase", "parent": "calm",
                "label": "Learn what the meetings are for"},
            {"op": "add", "id": "ask", "kind": "task", "parent": "learn",
                "label": "Ask the team leads",
                "attrs": {"start": "2026-11-16", "due": "2026-11-27"}, "cites": [2]},
            {"op": "add", "id": "rules", "kind": "milestone", "parent": "learn",
                "label": "Rules agreed", "attrs": {"due": "2026-12-14"}, "cites": [3]},
            {"op": "add", "id": "train", "kind": "task", "parent": "calm",
                "label": "Train the facilitators",
                "attrs": {"start": "2026-12-07", "due": "2026-12-18"}, "cites": [4]},
            {"op": "add", "id": "audit", "kind": "task", "parent": "calm",
                "label": "Audit unused servers",
                "attrs": {"owner": "Sam", "effort": "2 days"}, "cites": [5]},
            {"op": "add", "id": "offsite", "kind": "task", "parent": "calm",
                "label": "Book the offsite",
                "attrs": {"start": "2027-03-10", "due": "2027-03-01"}, "cites": [6]},
            {"op": "link", "from": "rules", "to": "ask", "kind": "depends_on"},
            {"op": "link", "from": "train", "to": "rules", "kind": "depends_on"},
            {"op": "link", "from": "audit", "to": "ask", "kind": "depends_on"},
            {"op": "link", "from": "ask", "to": "learn", "kind": "depends_on"},
        ]);
        plan(&mut rt, &planner, vec![part(ops, 7)]);
        click(&mut rt, "output-2");
        // Thirty-three days share the track, 16 November to 18 December. What has its days
        // stands on them, a lane each in the order of the outline: the first task from the
        // first day, the milestone on its one day, the last task through the last day.
        let track = rect(&rt, "timeline-arrows");
        let day = track[2] / 33.0;
        let (ask, train) = (rect(&rt, "bar-ask"), rect(&rt, "bar-train"));
        let rules = rect(&rt, "mark-rules");
        assert!((ask[0] - track[0]).abs() < 1.0 && (ask[2] - 12.0 * day).abs() < 1.0);
        assert!((rules[0] + rules[2] / 2.0 - (track[0] + 28.5 * day)).abs() < 1.0);
        assert!((train[0] - (track[0] + 21.0 * day)).abs() < 1.0);
        assert!((train[0] + train[2] - (track[0] + track[2])).abs() < 1.0);
        assert!(ask[1] < rules[1] && rules[1] < train[1]);
        assert!((track[3] - 3.0 * (train[1] - rules[1])).abs() < 1.0);
        // The training begins a week before the rules it waits for are agreed. The chart
        // draws that arrow in another ink, and it is said in words under it.
        let early = "Train the facilitators begins before Rules agreed is over";
        assert!(rt.find("early-train-rules").is_some() && shows(&rt, early));
        assert!(rt.find("early-rules-ask").is_none());
        // A task with no day, and one whose days cannot both be right, are listed apart with
        // the reason. What one of them waits for is said with it.
        assert!(reads(&rt, "apart-audit", "No dates"));
        assert!(reads(&rt, "apart-audit", "depends on Ask the team leads"));
        let backwards = "start 10 Mar 2027 is after due 1 Mar 2027";
        assert!(reads(&rt, "apart-offsite", backwards));
        for key in ["row-audit", "bar-audit", "row-offsite", "bar-offsite"] {
            assert!(rt.find(key).is_none(), "{key}");
        }
        // A link to what has no lane cannot be an arrow. It is said in words, once.
        let loose = "Ask the team leads depends on Learn what the meetings are for";
        assert!(rt.find("loose-ask-learn").is_some() && shows(&rt, loose));
        assert!(rt.find("loose-audit-ask").is_none());
    }
    #[test]
    fn a_plan_is_saved_as_the_file_its_view_prints() {
        let dir = tempfile::tempdir().unwrap();
        let mut rt = runtime((1280.0, 860.0));
        rt.state = State::plan_demo();
        rt.invalidate();
        rt.frame(0.1);
        rt.frame(0.2);
        let before = rt.state.projection.clone();
        let expert = &tacit::expert::planner::PLANNER;
        let files = |dir: &std::path::Path| {
            let entries = std::fs::read_dir(dir).unwrap();
            let names = entries.map(|entry| entry.unwrap().file_name());
            let mut names: Vec<String> = names.map(|name| name.into_string().unwrap()).collect();
            names.sort();
            names
        };
        let save = |rt: &mut Runtime<State>, path: std::path::PathBuf| {
            click(rt, "export-artifact");
            rt.resolve_file_dialog(Some(path)).unwrap();
            rt.frame(1.0);
        };

        // The outline is saved as Markdown, under the plan's title.
        click(&mut rt, "export-artifact");
        let (kind, options) = rt.file_dialog().unwrap();
        assert_eq!(kind, rune::FileDialogKind::Save);
        assert_eq!(options.title, "Save the plan");
        assert_eq!(
            options.file_name.as_deref(),
            Some("Giving the week back.md")
        );
        assert_eq!(
            options.filters,
            [("Markdown".to_owned(), vec!["md".to_owned()])]
        );
        // Choosing nowhere saves nothing and says nothing.
        let status = rt.state.status.clone();
        rt.resolve_file_dialog(None).unwrap();
        rt.frame(1.0);
        assert!(files(dir.path()).is_empty() && rt.state.status == status);
        // A name given without an ending gets the one such a file has.
        save(&mut rt, dir.path().join("plan"));
        assert_eq!(rt.state.status, "Saved plan.md");
        let saved = std::fs::read_to_string(dir.path().join("plan.md")).unwrap();
        let artifact = rt.state.artifact(expert).unwrap();
        assert_eq!(
            saved,
            tacit::output::print(expert, artifact, &expert.views[0], None)
        );
        assert!(saved.starts_with("# Giving the week back\n\n## Open questions\n\n- By when"));
        let task = "  - **Task:** Name one owner for each decision · owner Dana · due 2026-11-20\n";
        assert!(saved.contains("\n## Work breakdown\n\n") && saved.contains(task));

        // A table is saved as CSV, named for the view as well. It takes the place of a file
        // that was there, and begins with the mark a spreadsheet reads as UTF-8.
        click(&mut rt, "output-1");
        click(&mut rt, "export-artifact");
        let (_, options) = rt.file_dialog().unwrap();
        assert_eq!(
            options.file_name.as_deref(),
            Some("Giving the week back - Tasks.csv")
        );
        assert_eq!(
            options.filters,
            [("CSV".to_owned(), vec!["csv".to_owned()])]
        );
        let tasks = dir.path().join("tasks.csv");
        std::fs::write(&tasks, "an older list").unwrap();
        rt.resolve_file_dialog(Some(tasks.clone())).unwrap();
        rt.frame(1.0);
        assert_eq!(rt.state.status, "Saved tasks.csv");
        let above = "Give meeting time back to the work";
        let lines = [
            "\u{feff}Task,Under,Owner,Start,Due,Effort".to_owned(),
            format!("Name one owner for each decision,{above},Dana,,2026-11-20,"),
            format!(
                "Collect updates and input before each meeting,{above},,2026-11-23,2026-12-04,"
            ),
            "Audit unused servers,Bring hosting costs back down,Sam,,,2 days".to_owned(),
            String::new(),
        ];
        assert_eq!(std::fs::read_to_string(&tasks).unwrap(), lines.join("\r\n"));
        // The timeline is saved as the rows it places, with what each waits for.
        click(&mut rt, "output-2");
        save(&mut rt, dir.path().join("when.csv"));
        let when = std::fs::read_to_string(dir.path().join("when.csv")).unwrap();
        assert!(when.starts_with("\u{feff}Kind,Item,Under,Start,Due,Depends on\r\n"));
        assert!(when.contains(",2026-11-23,2026-12-04,Name one owner for each decision\r\n"));
        // Each file is written whole, and nothing is left beside them.
        assert_eq!(files(dir.path()), ["plan.md", "tasks.csv", "when.csv"]);

        // A file that cannot be put in its place is said, and leaves nothing half written.
        let held = dir.path().join("held.csv");
        std::fs::create_dir(&held).unwrap();
        std::fs::write(held.join("kept.txt"), "kept").unwrap();
        save(&mut rt, held.clone());
        let status = &rt.state.status;
        assert!(status.starts_with("Could not save held.csv: "), "{status}");
        assert_eq!(
            files(dir.path()),
            ["held.csv", "plan.md", "tasks.csv", "when.csv"]
        );
        assert_eq!(files(&held), ["kept.txt"]);

        // A session that is only replayed can be taken away as a file too. Saving reads the
        // plan and changes nothing in it.
        rt.state.read_only = true;
        rt.invalidate();
        save(&mut rt, dir.path().join("again.csv"));
        assert_eq!(rt.state.status, "Saved again.csv");
        assert_eq!(rt.state.projection, before);
    }
    /// Where the page an artifact is read on stands, in a window this wide. The page scrolls
    /// one way only, so it must keep to the window: what is too wide for it could not be
    /// scrolled to, it would push the page past the window's edge.
    fn page(rt: &Runtime<State>, window: f32) -> [f32; 4] {
        let page = rect(rt, "artifact-page");
        assert!(
            page[0] >= 0.0 && page[0] + page[2] <= window,
            "{page:?} in {window}"
        );
        page
    }
    /// The window is given another size, as when its edge is dragged.
    fn resize(rt: &mut Runtime<State>, size: (f32, f32)) {
        rt.set_viewport(size, 1.0);
        rt.frame(5.0);
        rt.frame(5.1);
    }
    #[test]
    fn every_view_of_a_plan_keeps_inside_the_smallest_window() {
        let mut rt = runtime((820.0, 640.0));
        let planner = builder(&mut rt.state);
        rt.invalidate();
        // Words that give a line nowhere to break, and lines with more to say than fits.
        let unbroken = "Reviewtheweeklyplanningmeeting".repeat(4);
        let unbroken_risk = "Nobodyreadsthenotesafterwards".repeat(4);
        let owner = "Whoeverendsupowningtheweeklyplanningmeetingafterthemerger".repeat(5);
        let impact = "Decisionsaremadeagainwithoutthepeoplewhocarrythemout";
        let asked = "Whosecalendaristheonethateveryoneelseissupposedtofollowfromnowon".repeat(6);
        let spoken = "Nobodyknowswhichcalendaristherightoneanymore".repeat(10);
        let moved = "Move every recurring meeting of the department onto the new shared calendar \
            and retire the old one";
        let which = "Which of the two calendars does the department keep?";
        say(&mut rt, &spoken);
        let ops = serde_json::json!([
            {"op": "title", "title": "Calmer weeks"},
            {"op": "add", "id": "calm", "kind": "goal",
                "label": "Calmer weeks for the whole department", "cites": [1]},
            {"op": "add", "id": "long", "kind": "task", "parent": "calm", "label": unbroken,
                "attrs": {"owner": owner}, "cites": [2]},
            {"op": "add", "id": "years", "kind": "task", "parent": "calm", "label": moved,
                "attrs": {"owner": "Dana", "start": "2026-11-23", "due": "2027-03-26",
                    "effort": "2-3 weeks"},
                "cites": [3, 7]},
            {"op": "add", "id": "day", "kind": "milestone", "parent": "calm",
                "label": "The first week without a status meeting, agreed by every team lead \
                    in the department",
                "attrs": {"due": "2026-12-04"}, "cites": [4]},
            {"op": "add", "id": "once", "kind": "task", "parent": "calm",
                "label": "Tell everyone",
                "attrs": {"start": "2026-12-07", "due": "2026-12-07"}},
            {"op": "add", "id": "gone", "kind": "task", "parent": "calm",
                "label": "Close the old booking system for good",
                "attrs": {"start": "2026-12-21", "due": "2027-01-15"}, "cites": [5]},
            {"op": "add", "id": "unread", "kind": "risk", "parent": "calm",
                "label": unbroken_risk,
                "attrs": {"likelihood": "high", "impact": impact, "owner": owner},
                "cites": [6]},
            {"op": "add", "id": "bare", "kind": "task", "parent": "calm",
                "label": "Find a room", "cites": [6]},
            {"op": "link", "from": "day", "to": "years", "kind": "depends_on"},
            {"op": "link", "from": "long", "to": "years", "kind": "depends_on"},
            {"op": "link", "from": "years", "to": "calm", "kind": "depends_on"},
            {"op": "ask", "id": "which", "about": ["years"], "text": which, "cites": [3]},
            {"op": "ask", "id": "whose", "about": ["years", "long", "gone"], "text": asked,
                "cites": [3]},
        ]);
        plan(&mut rt, &planner, vec![part(ops, 8)]);
        // What one task rested on is taken off the map, and another task's sources are read.
        rt.state.selected = Some(5);
        rt.state.remove_selected();
        rt.state.pick("years");
        rt.invalidate();
        rt.frame(3.0);
        assert!(shows(&rt, "source removed") && shows(&rt, "assumed"));
        assert!(rt.find("artifact-behind").is_some() && rt.find("sources-years").is_some());

        // A page this narrow has no column for the planner's review: it is one line over
        // what is read until it is asked for. Open, it is over every view.
        assert!(rt.find("question-whose").is_none() && shows(&rt, "2 open questions"));
        click(&mut rt, "review-fold");
        assert!(rt.find("question-whose").is_some());
        for (index, view) in tacit::expert::planner::PLANNER.views.iter().enumerate() {
            click(&mut rt, &format!("output-{index}"));
            let name = view.name;
            let page = page(&rt, 820.0);
            let inside = within(&rt, "artifact-page");
            assert!(inside.len() > 20, "{name} shows {}", inside.len());
            // Nothing runs past either side of the page.
            for e in &inside {
                let [x, _, wide, _] = e.rect;
                let fits = x >= page[0] - 0.5 && x + wide <= page[0] + page[2] + 0.5;
                assert!(fits, "{name}: {:?} {:?} {:?}", e.key, e.text, e.rect);
            }
            // How tall these words stand, where they are the whole of a text.
            let tall = |words: &str| {
                let found = inside.iter().find(|e| e.text.as_deref() == Some(words));
                found.map(|e| e.rect[3])
            };
            // A word too long for its line is broken to fit: it takes more than one line of
            // its type, which is under twenty points tall. Each view has its own such words.
            let alone = [
                unbroken.as_str(),
                unbroken_risk.as_str(),
                asked.as_str(),
                owner.as_str(),
                impact,
            ];
            let stand: Vec<usize> = (0..alone.len())
                .filter(|at| tall(alone[*at]).is_some())
                .collect();
            let expected: &[usize] = match name {
                "Work breakdown" => &[0, 1, 2],
                "Tasks" => &[0, 2, 3],
                "Timeline" => &[0, 2],
                _ => &[1, 2, 3, 4],
            };
            assert_eq!(stand, expected, "{name}");
            for at in stand.into_iter().filter(|at| *at < 3) {
                let tall = tall(alone[at]).unwrap_or_default();
                assert!(tall > 27.0, "{name}: {tall} for {}", alone[at]);
            }
            // In a table a value stands as tall as its row. Broken to fit its column, the
            // long one makes the row taller than the name beside it does.
            let named = tall(&unbroken).or(tall(&unbroken_risk));
            if let (Some(value), Some(named)) = (tall(&owner), named) {
                assert!(value > named + 27.0, "{name}: {value} beside {named}");
            }
            // A long word among others is broken as well. Left whole it would hang past the
            // end of a line of its own, two lines in all: broken, it fills more than that.
            // What the picked task rests on is read in every view that lists tasks.
            let line = tall(&format!("? {which}"));
            assert_eq!(line.is_some(), name != "Risks", "{name}");
            let held = format!("owner {owner}");
            let listed = matches!(name, "Work breakdown" | "Timeline");
            assert_eq!(tall(&held).is_some(), listed, "{name}");
            if let Some(line) = line {
                let mixed = [format!("#7 “{spoken}”"), format!("? {asked}"), held];
                for words in mixed.iter().take(if listed { 3 } else { 2 }) {
                    let tall = tall(words).unwrap_or_else(|| panic!("{name}: missing {words}"));
                    assert!(tall > 2.5 * line, "{name}: {tall} over {line} for {words}");
                }
            }
            if rt.find("timeline").is_none() {
                continue;
            }
            // On the timeline a lane's words end where its days begin, however long they are.
            let days = rect(&rt, "timeline-arrows")[0];
            let lanes = within(&rt, "timeline");
            let rows = lanes.iter().filter(|e| {
                let key = e.key.as_deref();
                key.is_some_and(|key| key.starts_with("row-"))
            });
            let mut words = 0;
            for row in rows {
                let under = format!("{}/", row.path);
                let texts = lanes.iter().filter(|e| e.text.is_some());
                for e in texts.filter(|e| e.path.starts_with(&under)) {
                    words += 1;
                    let ends = e.rect[0] + e.rect[2];
                    assert!(ends <= days + 0.5, "{:?} ends at {ends}", e.text);
                }
            }
            // Four lanes, each with a name and what is known of it.
            assert_eq!(words, 8);
            // Words a lane has no room for are cut short, and are then read whole where the
            // pointer rests. Words that fit are left as they are.
            let whole = |words: &str| {
                let found = lanes.iter().find(|e| e.text.as_deref() == Some(words));
                let found = found.unwrap_or_else(|| panic!("missing {words}"));
                found.help.clone()
            };
            let known = "Task  21 Dec 2026 – 15 Jan 2027  source removed  1 question";
            assert_eq!(whole(moved).as_deref(), Some(moved));
            assert_eq!(whole(known).as_deref(), Some(known));
            assert_eq!(whole("Tell everyone"), None);
            assert_eq!(whole("Task  7 Dec 2026  assumed"), None);
        }

        // The window is made wide, where the chart is given more room than the small one
        // has, and then as small as it goes again. The page comes back with the window: the
        // chart that was drawn for the wide one does not hold it open.
        click(&mut rt, "output-2");
        resize(&mut rt, (1280.0, 860.0));
        assert!(rect(&rt, "timeline")[2] > 820.0);
        resize(&mut rt, (820.0, 640.0));
        let page = page(&rt, 820.0);
        let chart = rect(&rt, "timeline");
        assert!(chart[0] + chart[2] <= page[0] + page[2] + 0.5, "{chart:?}");
    }
    #[test]
    fn a_view_with_nothing_to_list_says_so() {
        let mut rt = runtime((1280.0, 860.0));
        let planner = builder(&mut rt.state);
        rt.invalidate();
        // A plan of one goal has no task to list, nothing to place and no risk.
        let goal = serde_json::json!([
            {"op": "add", "id": "calm", "kind": "goal", "label": "Calmer weeks", "cites": [1]},
        ]);
        plan(&mut rt, &planner, vec![part(goal, 7)]);
        assert!(rt.find("node-calm").is_some());
        click(&mut rt, "output-1");
        assert!(rt.find("table-empty").is_some() && rt.find("table").is_none());
        click(&mut rt, "output-2");
        assert!(rt.find("timeline-empty").is_some() && rt.find("timeline").is_none());
        click(&mut rt, "output-3");
        assert!(rt.find("table-empty").is_some() && shows(&rt, "Nothing to list here yet."));

        // With one task that has no day, the timeline has a row and no day to draw it on.
        say(&mut rt, "Somebody has to find a room");
        let task = serde_json::json!([
            {"op": "add", "id": "room", "kind": "task", "parent": "calm",
                "label": "Find a room", "cites": [7]},
        ]);
        plan(&mut rt, &planner, vec![part(task, 8)]);
        click(&mut rt, "output-2");
        assert!(rt.find("timeline-undated").is_some() && rt.find("timeline").is_none());
        assert!(shows(&rt, "Nothing here has a day to stand on yet."));
        assert!(reads(&rt, "apart-room", "No dates"));
        click(&mut rt, "output-1");
        assert!(rt.find("row-room").is_some() && rt.find("table-empty").is_none());
    }
    /// What the composer says under its field.
    fn feedback(rt: &Runtime<State>) -> String {
        let elements = rt.elements();
        let mut shown = elements.iter().filter(|e| !e.exiting);
        let found = shown.find(|e| e.key.as_deref() == Some("voice-feedback"));
        found.and_then(|e| e.text.clone()).unwrap_or_default()
    }
    /// Types what to change in what is read and sends it. Gives back what its expert was asked.
    fn direct(
        rt: &mut Runtime<State>,
        (requests, _): &(Asks, Tells),
        words: &str,
    ) -> tacit::expert::worker::Request {
        if !rt.state.direction_mode {
            click(rt, "mode-direct");
        }
        say(rt, words);
        requests.try_recv().expect("an expert was asked")
    }
    /// What an expert answers an instruction with: these edits, and what it says came of them.
    fn guided(
        asked: &tacit::expert::worker::Request,
        ops: serde_json::Value,
        note: &str,
    ) -> tacit::expert::Part {
        tacit::expert::Part {
            ops: serde_json::from_value(ops).unwrap(),
            seen: asked.current.as_ref().map_or(0, |built| built.seen),
            note: note.into(),
            instruction: asked.instruction.clone(),
            remember: false,
        }
    }
    /// An expert's answer to an instruction arrives: this part, and then the end.
    fn land(
        rt: &mut Runtime<State>,
        (_, responses): &(Asks, Tells),
        asked: &tacit::expert::worker::Request,
        part: tacit::expert::Part,
    ) {
        use tacit::expert::worker::{Outcome, Response};
        let done = Outcome::Done {
            failure: None,
            spent: String::new(),
        };
        for outcome in [Outcome::Built(part), done] {
            let job = asked.job;
            responses.send(Response { job, outcome }).unwrap();
        }
        rt.frame(2.0);
        rt.frame(2.1);
    }
    /// A recording of what to change begins, over what is read now.
    fn speak(rt: &mut Runtime<State>, id: &str) {
        rt.state.direction_mode = true;
        let started = std::time::Instant::now();
        let id = id.to_owned();
        rt.state.receive_voice(
            VoiceEvent::Started {
                id: id.clone(),
                started,
            },
            3.0,
        );
        rt.state.projection.audio.push(tacit::timeline::Audio {
            id,
            asset: "audio.wav".into(),
            start_ms: 0,
            duration_ms: 1000,
            sample_rate: 16000,
            samples: 16000,
        });
        rt.invalidate();
        rt.frame(3.0);
    }
    /// The recording ends, and its words arrive.
    fn heard(rt: &mut Runtime<State>, id: &str, words: &str) {
        let cue = tacit::timeline::Cue {
            start_ms: 0,
            end_ms: 1000,
            text: words.into(),
        };
        let event = VoiceEvent::TimedTranscript {
            id: id.into(),
            text: words.into(),
            cues: vec![cue],
        };
        rt.state.receive_voice(event, 4.0);
        rt.invalidate();
        rt.frame(4.0);
        rt.frame(4.1);
    }
    #[test]
    fn the_composer_directs_what_is_read_the_map_or_the_plan_in_its_place() {
        let mut rt = runtime((1280.0, 860.0));
        let planner = builder(&mut rt.state);
        rt.invalidate();
        rt.frame(0.1);
        let field = |rt: &Runtime<State>| {
            let elements = rt.elements();
            let field = elements
                .iter()
                .find(|e| e.key.as_deref() == Some("thought-input"));
            field.and_then(|e| e.label.clone()).unwrap_or_default()
        };
        assert!(shows(&rt, "Direct the map") && !shows(&rt, "Direct the plan"));
        assert_eq!(field(&rt), "Type a thought");

        // With the plan read in the map's place, what is asked is asked of the plan.
        plan(&mut rt, &planner, first_plan());
        assert!(shows(&rt, "Direct the plan") && !shows(&rt, "Direct the map"));
        click(&mut rt, "mode-direct");
        assert_eq!(field(&rt), "Type plan guidance");
        let ask = "Say what to change in the plan. What you decide stays as you put it.";
        assert_eq!(feedback(&rt), ask);

        // Back at the map, it is asked of the map again, which here has nobody to ask.
        click(&mut rt, "view-map");
        assert!(shows(&rt, "Direct the map") && !shows(&rt, "Direct the plan"));
        assert_eq!(field(&rt), "Type map guidance");
        let lacks = "Map guidance needs OpenRouter. You can still capture ideas in Brainstorm.";
        assert_eq!(feedback(&rt), lacks);
    }
    #[test]
    fn an_instruction_changes_the_plan_and_what_it_decided_is_marked_and_taken_back_as_one() {
        use tacit::artifact::ArtifactEvent;
        use tacit::timeline::{Event, Journal};
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("session.json");
        let mut rt = runtime((1280.0, 860.0));
        let session = rt.state.projection.session.clone();
        rt.state.journal = Some(Journal::open(&path, session).unwrap());
        let planner = builder(&mut rt.state);
        rt.invalidate();
        let expert = plan(&mut rt, &planner, first_plan()).expert;
        let first = rt.state.artifact(expert).cloned().unwrap();
        let talk = rt.state.projection.session.clone();
        assert!(shows(&rt, "owner Dana") && !shows(&rt, "decided"));

        // What is typed over the plan goes to the planner, with the plan as it stands.
        let words = "Priya names the owners";
        let asked = direct(&mut rt, &planner, words);
        assert_eq!(asked.instruction.as_deref(), Some(words));
        assert_eq!(asked.current.as_ref(), Some(&first));
        // While the planner works the words wait where they were typed, and nothing more
        // is asked of anyone.
        let applying = "Applying your guidance to the plan…";
        assert_eq!(feedback(&rt), applying);
        assert!(rt.find("artifact-progress").is_some());
        assert!(shows(&rt, "Changing the plan as you asked…"));
        assert!(shows(&rt, "Applying guidance…") && rt.find("voice-start").is_none());
        press(&mut rt, Key::Enter);
        click(&mut rt, "mode-brainstorm");
        assert!(rt.state.direction_mode && planner.0.try_recv().is_err());
        assert_eq!(rt.state.direction_draft.text, words);
        assert_eq!(feedback(&rt), applying);

        let note = "Priya now names the owners, so nobody has to be asked.";
        let ops = serde_json::json!([
            {"op": "edit", "id": "owners", "attrs": {"owner": "Priya"}},
            {"op": "settle", "id": "who"},
            {"op": "keep", "id": "owners", "parts": ["owner"]},
        ]);
        land(&mut rt, &planner, &asked, guided(&asked, ops, note));
        let changed = rt.state.artifact(expert).cloned().unwrap();
        assert_eq!(changed.node("owners").unwrap().attrs["owner"], "Priya");
        assert_eq!(changed.directions, [words]);
        // An instruction reads nothing new, and the conversation is as it was.
        assert_eq!(changed.seen, first.seen);
        assert_eq!(rt.state.projection.session, talk);
        assert!(shows(&rt, "owner Priya") && rt.find("question-who").is_none());
        // Carried out, the instruction leaves the composer, which says what came of it.
        assert_eq!(rt.state.direction_draft.text, "");
        assert_eq!(feedback(&rt), note);
        assert!(rt.find("artifact-progress").is_none());
        // What the user decided is marked, and says so where its sources are read.
        assert!(shows(&rt, "decided"));
        click(&mut rt, "node-owners");
        assert!(shows(
            &rt,
            "Decided by you: owner. An update leaves that as it is."
        ));

        // The journal holds the instruction as it was given, and replays to the same plan.
        let kept = Journal::read(&path).unwrap();
        assert_eq!(
            kept.projection.artifacts.get(expert.artifact),
            Some(&changed)
        );
        let leaves = kept.entries.iter().flat_map(|entry| entry.event.leaves());
        let changes = leaves.filter_map(|event| match event {
            Event::ArtifactChanged { change, .. } => Some(change),
            _ => None,
        });
        let last = changes.last();
        assert!(matches!(
            last,
            Some(ArtifactEvent::Guided { instruction, .. }) if instruction == words
        ));

        // One undo takes back the whole instruction: what it changed and what it decided.
        click(&mut rt, "undo");
        assert_eq!(rt.state.artifact(expert), Some(&first));
        assert!(shows(&rt, "owner Dana") && !shows(&rt, "decided"));
        assert!(rt.find("question-who").is_some());
        let ask = "Say what to change in the plan. What you decide stays as you put it.";
        assert_eq!(feedback(&rt), ask);
    }
    #[test]
    fn an_instruction_that_changes_nothing_says_so_and_is_kept_only_to_be_remembered() {
        use tacit::timeline::{Event, Journal};
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("session.json");
        let mut rt = runtime((1280.0, 860.0));
        let session = rt.state.projection.session.clone();
        rt.state.journal = Some(Journal::open(&path, session).unwrap());
        let planner = builder(&mut rt.state);
        rt.invalidate();
        let expert = plan(&mut rt, &planner, first_plan()).expert;
        let first = rt.state.artifact(expert).cloned().unwrap();
        let journaled = || {
            let kept = Journal::read(&path).unwrap();
            let leaves = kept.entries.iter().flat_map(|entry| entry.event.leaves());
            let changes = leaves.filter(|event| matches!(event, Event::ArtifactChanged { .. }));
            changes.count()
        };
        assert_eq!(journaled(), 2);
        let nothing = || serde_json::json!([]);

        // The planner finds nothing to change: nothing is recorded, and the words stay
        // where they can be put another way.
        let words = "Dana names the owners";
        let asked = direct(&mut rt, &planner, words);
        land(&mut rt, &planner, &asked, guided(&asked, nothing(), ""));
        assert_eq!(rt.state.artifact(expert), Some(&first));
        assert_eq!(journaled(), 2);
        assert_eq!(rt.state.direction_draft.text, words);
        assert_eq!(feedback(&rt), "Nothing in the plan needed to change");
        // Sent again as they stand, they are answered again: what the planner says is shown.
        click(&mut rt, "thought-input");
        press(&mut rt, Key::Enter);
        let again = planner.0.try_recv().expect("the planner was asked again");
        assert_eq!(again.instruction.as_deref(), Some(words));
        let said = "Dana already names the owners.";
        land(&mut rt, &planner, &again, guided(&again, nothing(), said));
        assert_eq!((feedback(&rt), journaled()), (said.to_owned(), 2));

        // How the plan is to be kept changes nothing now, and is recorded all the same.
        rt.state.direction_draft = TextEdit::new("");
        rt.invalidate();
        let rule = "From now on give every task an owner";
        let asked = direct(&mut rt, &planner, rule);
        let noted = tacit::expert::Part {
            remember: true,
            ..guided(&asked, nothing(), "")
        };
        land(&mut rt, &planner, &asked, noted);
        let told = rt.state.artifact(expert).cloned().unwrap();
        assert_eq!(told.directions, [rule]);
        assert_eq!(told.nodes, first.nodes);
        assert_eq!(journaled(), 3);
        assert_eq!(rt.state.direction_draft.text, "");
        assert_eq!(feedback(&rt), "Noted for how the plan is kept from now on");

        // Only what was recorded is there to take back: the rule, and then the plan.
        click(&mut rt, "undo");
        assert_eq!(rt.state.artifact(expert), Some(&first));
        click(&mut rt, "undo");
        assert_eq!(rt.state.artifact(expert), None);
    }
    #[test]
    fn an_instruction_the_planner_cannot_carry_out_stays_to_be_sent_again() {
        use tacit::expert::worker::{Outcome, Response};
        let mut rt = runtime((1280.0, 860.0));
        let planner = builder(&mut rt.state);
        rt.invalidate();
        let expert = plan(&mut rt, &planner, first_plan()).expert;
        let first = rt.state.artifact(expert).cloned().unwrap();
        let fails = |rt: &mut Runtime<State>, job| {
            let failure = Some("The planner is unavailable".to_owned());
            let spent = String::new();
            let outcome = Outcome::Done { failure, spent };
            planner.1.send(Response { job, outcome }).unwrap();
            rt.frame(2.0);
            rt.frame(2.1);
        };

        // The model gives out before it answers: the plan is as it was, and so are the words.
        let words = "Priya names the owners";
        let asked = direct(&mut rt, &planner, words);
        fails(&mut rt, asked.job);
        assert_eq!(rt.state.artifact(expert), Some(&first));
        let kept = "The plan was not changed; your instruction is kept here";
        assert_eq!(feedback(&rt), kept);
        assert!(rt.find("artifact-failure").is_some() && shows(&rt, "The planner is unavailable"));
        assert!(rt.find("artifact-progress").is_none());
        assert_eq!(rt.state.direction_draft.text, words);
        // The composer is free again.
        click(&mut rt, "mode-brainstorm");
        assert!(!rt.state.direction_mode);
        click(&mut rt, "mode-direct");

        // Sent again as they stand, the words are carried out and the reason is put away.
        click(&mut rt, "thought-input");
        press(&mut rt, Key::Enter);
        let again = planner.0.try_recv().expect("the planner was asked again");
        assert!(rt.find("artifact-failure").is_none());
        // A change that was recorded stands, whatever goes wrong after it.
        let note = "Priya now names the owners.";
        let ops = serde_json::json!([
            {"op": "edit", "id": "owners", "attrs": {"owner": "Priya"}},
            {"op": "keep", "id": "owners", "parts": ["owner"]},
        ]);
        let outcome = Outcome::Built(guided(&again, ops, note));
        let job = again.job;
        planner.1.send(Response { job, outcome }).unwrap();
        fails(&mut rt, job);
        assert!(shows(&rt, "owner Priya") && rt.find("artifact-failure").is_some());
        assert_eq!(feedback(&rt), note);
        assert_eq!(rt.state.direction_draft.text, "");

        // The instruction that failed left nothing to take back: one undo gives the plan
        // as it was built, and the next takes the plan away.
        click(&mut rt, "undo");
        assert_eq!(rt.state.artifact(expert), Some(&first));
        click(&mut rt, "undo");
        assert_eq!(rt.state.artifact(expert), None);
    }
    #[test]
    fn a_typed_instruction_is_sent_only_once_there_is_a_plan_at_rest_to_change() {
        use tacit::expert::worker::{Outcome, Response};
        let mut rt = runtime((1280.0, 860.0));
        let planner = builder(&mut rt.state);
        rt.invalidate();
        let words = "Priya names the owners";
        let tells = |rt: &mut Runtime<State>, job, outcome| {
            planner.1.send(Response { job, outcome }).unwrap();
            rt.frame(2.0);
            rt.frame(2.1);
        };
        // Enter in the composer. True when the words stayed where they were and nobody was asked.
        let stays = |rt: &mut Runtime<State>| {
            click(rt, "thought-input");
            press(rt, Key::Enter);
            rt.state.direction_draft.text == words && planner.0.try_recv().is_err()
        };

        // A first build that makes nothing leaves no plan: the composer says what comes first,
        // and goes on saying it when Enter is pressed.
        click(&mut rt, "build-plan");
        let job = planner.0.try_recv().unwrap().job;
        let failure = Some("The planner is unavailable".to_owned());
        let spent = String::new();
        tells(&mut rt, job, Outcome::Done { failure, spent });
        click(&mut rt, "mode-direct");
        click(&mut rt, "thought-input");
        press(&mut rt, Key::Text(words.into()));
        let first = "Create the plan first, then say what to change.";
        assert_eq!(feedback(&rt), first);
        assert!(stays(&mut rt));
        assert_eq!(feedback(&rt), first);

        // While the plan is being built, the planner is not asked for anything else.
        click(&mut rt, "build-plan");
        let building = planner.0.try_recv().unwrap();
        let job = building.job;
        tells(&mut rt, job, first_plan().remove(0));
        assert!(rt.state.artifact(building.expert).is_some());
        let busy = "The plan is being built. Say what to change when it is done.";
        assert_eq!(feedback(&rt), busy);
        assert!(stays(&mut rt));
        assert_eq!(feedback(&rt), busy);

        // Built, the plan can be changed: the words are sent as they stand.
        let failure = None;
        let spent = String::new();
        tells(&mut rt, job, Outcome::Done { failure, spent });
        let ask = "Say what to change in the plan. What you decide stays as you put it.";
        assert_eq!(feedback(&rt), ask);
        click(&mut rt, "thought-input");
        press(&mut rt, Key::Enter);
        let asked = planner.0.try_recv().expect("the planner was asked");
        assert_eq!(asked.instruction.as_deref(), Some(words));
        assert_eq!(feedback(&rt), "Applying your guidance to the plan…");
    }
    #[test]
    fn what_is_typed_goes_to_whoever_keeps_what_is_read() {
        let mut rt = runtime((1280.0, 860.0));
        let (_placing, _stewarding, mut map, _answer) = lanes(&mut rt.state);
        let planner = builder(&mut rt.state);
        rt.invalidate();
        let expert = plan(&mut rt, &planner, first_plan()).expert;

        // Over the plan the planner is asked, and the map's agent hears nothing of it.
        let asked = direct(&mut rt, &planner, "Priya names the owners");
        assert!(map.try_recv().is_err() && rt.state.queued_direction.is_none());
        let settled = serde_json::json!([{"op": "settle", "id": "who"}]);
        land(&mut rt, &planner, &asked, guided(&asked, settled, ""));
        assert_eq!(feedback(&rt), "Guidance applied to the plan");
        let changed = rt.state.artifact(expert).cloned().unwrap();
        assert!(changed.questions.is_empty());

        // Over the map the same composer asks the map's agent, and the planner hears nothing.
        click(&mut rt, "view-map");
        let words = "Group what was said about owners";
        say(&mut rt, words);
        // The map's agent is handed it by the next frame.
        rt.frame(3.0);
        let request = map.try_recv().expect("the map's agent was asked");
        assert_eq!(request.instruction.as_deref(), Some(words));
        assert!(planner.0.try_recv().is_err());
        assert_eq!(rt.state.artifact(expert), Some(&changed));
    }
    #[test]
    fn what_is_said_over_one_work_is_not_carried_out_over_another() {
        let mut rt = runtime((1280.0, 860.0));
        let (_placing, _stewarding, mut map, _answer) = lanes(&mut rt.state);
        let planner = builder(&mut rt.state);
        rt.invalidate();
        plan(&mut rt, &planner, first_plan());
        let words = "Priya names the owners";

        // Begun over the plan and ended over the map: the map's agent is not asked to do it.
        speak(&mut rt, "first");
        click(&mut rt, "view-map");
        heard(&mut rt, "first", words);
        let kept = "That was said over the plan; your instruction is kept here";
        assert_eq!(feedback(&rt), kept);
        assert_eq!(rt.state.direction_draft.text, words);
        assert!(map.try_recv().is_err() && rt.state.queued_direction.is_none());
        assert!(planner.0.try_recv().is_err());

        // Begun over the map and ended over the plan: the planner is not asked to do it.
        let sort = "Group what was said about owners";
        speak(&mut rt, "second");
        click(&mut rt, "view-plan");
        heard(&mut rt, "second", sort);
        let kept = "That was said over the map; your instruction is kept here";
        assert_eq!(feedback(&rt), kept);
        assert_eq!(rt.state.direction_draft.text, sort);
        assert!(planner.0.try_recv().is_err() && map.try_recv().is_err());

        // Begun and ended over the plan, it is the planner's to carry out.
        speak(&mut rt, "third");
        heard(&mut rt, "third", words);
        let asked = planner.0.try_recv().expect("the planner was asked");
        assert_eq!(asked.instruction.as_deref(), Some(words));
        assert_eq!(feedback(&rt), "Applying your guidance to the plan…");
        assert!(map.try_recv().is_err() && rt.state.queued_direction.is_none());
    }
    #[test]
    fn a_spoken_instruction_that_cannot_be_carried_out_waits_in_the_composer_and_says_why() {
        use tacit::expert::worker::{Outcome, Response};
        let mut rt = runtime((1280.0, 860.0));
        let planner = builder(&mut rt.state);
        rt.invalidate();
        let words = "Priya names the owners";
        let waits = |rt: &Runtime<State>| {
            rt.state.direction_draft.text == words && planner.0.try_recv().is_err()
        };

        // Said while the plan is being built for the first time.
        click(&mut rt, "build-plan");
        let building = planner.0.try_recv().unwrap();
        speak(&mut rt, "first");
        heard(&mut rt, "first", words);
        let kept = "The plan is still being built; your instruction is kept here";
        assert_eq!(feedback(&rt), kept);
        assert!(waits(&rt));
        // The build ends with nothing made, and what was said of it no longer holds.
        let failure = Some("The planner is unavailable".to_owned());
        let spent = String::new();
        let outcome = Outcome::Done { failure, spent };
        let job = building.job;
        planner.1.send(Response { job, outcome }).unwrap();
        rt.frame(2.0);
        rt.frame(2.1);
        assert_eq!(
            feedback(&rt),
            "Create the plan first, then say what to change."
        );

        // Said again with no plan to change.
        speak(&mut rt, "second");
        heard(&mut rt, "second", words);
        let kept = "There is no plan to change yet; your instruction is kept here";
        assert_eq!(feedback(&rt), kept);
        assert!(waits(&rt));

        // Said over a plan with nobody to change it: the composer says what is missing.
        plan(&mut rt, &planner, first_plan());
        rt.state.builder = None;
        speak(&mut rt, "third");
        heard(&mut rt, "third", words);
        let lacks = "Plan guidance needs OpenRouter. You can still capture ideas in Brainstorm.";
        assert_eq!(feedback(&rt), lacks);
        assert!(shows(&rt, "Plan guidance unavailable"));
        assert_eq!(rt.state.direction_draft.text, words);
    }
    #[test]
    fn a_process_is_asked_for_beside_the_plan_and_each_is_read_under_its_own_tab() {
        let mut rt = runtime((1280.0, 860.0));
        let desk = builder(&mut rt.state);
        rt.invalidate();
        rt.frame(0.1);
        let (planner, designer) = (
            &tacit::expert::planner::PLANNER,
            &tacit::expert::process::DESIGNER,
        );
        // Each expert is asked for by its own tool, and nothing is read but the map.
        for key in ["build-plan", "build-process"] {
            assert!(offer(&mut rt, key).is_some(), "{key}");
        }
        for key in ["view-plan", "view-process"] {
            assert!(rt.find(key).is_none(), "{key}");
        }
        // The process is built by the designer, from nothing, and read in place of the map.
        let asked = process(&mut rt, &desk, first_process());
        assert_eq!(asked.expert.id, "process-designer");
        assert!(asked.current.is_none());
        let built = &rt.state.projection.artifacts;
        assert!(built.contains_key("process") && !built.contains_key("plan"));
        assert!(shows(&rt, "Deciding in a meeting") && rt.find("node-decide").is_some());
        // It has its tab now. The plan is still to ask for.
        assert!(rt.find("view-process").is_some() && offer(&mut rt, "build-process").is_none());
        assert!(offer(&mut rt, "build-plan").is_some() && rt.find("view-plan").is_none());
        // The plan is built by the planner, from nothing: it is no update of the process.
        let asked = plan(&mut rt, &desk, first_plan());
        assert_eq!(asked.expert.id, "planner");
        assert!(asked.current.is_none());
        assert!(rt.find("view-plan").is_some() && rt.find("view-process").is_some());
        assert!(rt.find("node-owners").is_some() && rt.find("node-decide").is_none());
        // Each is read under its own tab, and neither changed the other.
        click(&mut rt, "view-process");
        assert!(rt.find("node-decide").is_some() && rt.find("node-owners").is_none());
        assert_eq!(rt.state.artifact(designer).unwrap().nodes.len(), 3);
        assert_eq!(rt.state.artifact(planner).unwrap().nodes.len(), 2);
        // What a step rests on is read under it. Left for the other tab, it is put away: it
        // is not waiting there when the process is read again.
        click(&mut rt, "node-decide");
        assert!(rt.find("sources-decide").is_some());
        click(&mut rt, "view-plan");
        assert!(rt.state.desk.picked.is_none());
        click(&mut rt, "view-process");
        assert!(rt.find("node-decide").is_some() && rt.find("sources-decide").is_none());
        // Undo takes back the build of what is read, and leaves the other's.
        click(&mut rt, "undo");
        assert!(rt.state.artifact(designer).is_none() && rt.state.artifact(planner).is_some());
        assert!(rt.find("map").is_some() && rt.find("artifact").is_none());
        assert!(offer(&mut rt, "build-process").is_some() && rt.find("view-process").is_none());
        click(&mut rt, "view-plan");
        assert!(rt.find("node-owners").is_some());
    }
    #[test]
    fn what_one_expert_does_and_spends_is_said_on_its_own_page() {
        use tacit::expert::worker::{Outcome, Response};
        let mut rt = runtime((1280.0, 860.0));
        let desk = builder(&mut rt.state);
        rt.invalidate();
        let tell = |rt: &mut Runtime<State>, job: u64, outcome: Outcome| {
            desk.1.send(Response { job, outcome }).unwrap();
            rt.frame(2.0);
            rt.frame(2.1);
        };
        let done = |failure: Option<&str>, spent: &str| Outcome::Done {
            failure: failure.map(str::to_owned),
            spent: spent.into(),
        };

        // The process is being built, and is read under its tab meanwhile. The planner has
        // built nothing and is not at work, so it has no tab. One build runs at a time,
        // whichever expert's, so no plan is asked for either.
        click(&mut rt, "build-process");
        let job = desk.0.try_recv().unwrap().job;
        assert!(rt.find("view-process").is_some() && rt.find("artifact-doing").is_some());
        assert!(rt.find("view-plan").is_none() && offer(&mut rt, "build-plan").is_none());
        // It is built, and its page says what that cost.
        tell(&mut rt, job, first_process().remove(0));
        tell(
            &mut rt,
            job,
            done(None, "1 model call and 900 tokens, $0.0021"),
        );
        assert!(shows(&rt, "$0.0021") && rt.find("artifact-progress").is_none());
        // More is said. The process is behind now, and its page offers to bring it up to date.
        say(&mut rt, "Somebody sends the minutes round");
        assert!(rt.find("artifact-behind").is_some() && offer(&mut rt, "build-process").is_some());
        // The plan is asked for from there. Its page says what the planner is doing, and
        // nothing of what the process cost.
        click(&mut rt, "build-plan");
        let job = desk.0.try_recv().unwrap().job;
        assert!(rt.find("artifact-doing").is_some() && !shows(&rt, "$0.0021"));
        // The process's page is not the planner's to speak on. The tab of the plan says it
        // is being built, and no update of the process is offered meanwhile.
        click(&mut rt, "view-process");
        assert!(rt.find("artifact-doing").is_none() && rt.find("artifact-progress").is_some());
        assert!(shows(&rt, "$0.0021") && rt.find("node-decide").is_some());
        assert!(rt.find("artifact-behind").is_some() && offer(&mut rt, "build-process").is_none());

        // The plan's build stops short after one part. The process's page says nothing of
        // it, and offers its update again.
        tell(&mut rt, job, first_plan().remove(0));
        let lost = "The planner lost its connection";
        let cost = "2 model calls and 5000 tokens, $0.0100";
        tell(&mut rt, job, done(Some(lost), cost));
        assert!(rt.find("artifact-failure").is_none() && rt.find("artifact-progress").is_none());
        assert!(shows(&rt, "$0.0021") && !shows(&rt, "$0.0100"));
        assert!(offer(&mut rt, "build-process").is_some());
        // The plan's page says why it stopped short, and what the plan cost.
        click(&mut rt, "view-plan");
        assert!(rt.find("artifact-failure").is_some() && rt.find("node-fewer").is_some());
        assert!(shows(&rt, lost));
        assert!(shows(&rt, "$0.0100") && !shows(&rt, "$0.0021"));

        // The process is brought up to date. The plan keeps what its own last build came to.
        click(&mut rt, "view-process");
        let more = serde_json::json!([
            {"op": "add", "id": "minutes", "kind": "step", "label": "Send the minutes round",
                "cites": [7]},
            {"op": "link", "from": "decide", "to": "minutes", "kind": "then"},
        ]);
        process(&mut rt, &desk, vec![part(more, 8)]);
        assert!(rt.find("node-minutes").is_some() && rt.find("artifact-failure").is_none());
        click(&mut rt, "view-plan");
        assert!(rt.find("artifact-failure").is_some() && shows(&rt, "$0.0100"));
        // It keeps it when that update is taken back as well: undo is of what is read.
        click(&mut rt, "view-process");
        click(&mut rt, "undo");
        assert!(rt.find("node-decide").is_some() && rt.find("node-minutes").is_none());
        click(&mut rt, "view-plan");
        assert!(rt.find("artifact-failure").is_some() && shows(&rt, "$0.0100"));
    }
    #[test]
    fn the_composer_says_whose_build_it_waits_for_whatever_is_read() {
        use tacit::expert::worker::{Outcome, Response};
        let mut rt = runtime((1280.0, 860.0));
        let desk = builder(&mut rt.state);
        rt.invalidate();
        let designer = process(&mut rt, &desk, first_process()).expert;
        let words = "Whoever raised it decides";

        // The plan is being built while the process is read. One build runs at a time, so
        // the composer over the process names the build it waits for.
        click(&mut rt, "build-plan");
        let building = desk.0.try_recv().unwrap();
        click(&mut rt, "view-process");
        click(&mut rt, "mode-direct");
        let waits = "The plan is being built. Say what to change when it is done.";
        assert_eq!(feedback(&rt), waits);
        // What is said of the process meanwhile is kept, and nobody is asked.
        speak(&mut rt, "first");
        heard(&mut rt, "first", words);
        let kept = "The plan is still being built; your instruction is kept here";
        assert_eq!(feedback(&rt), kept);
        assert!(rt.state.direction_draft.text == words && desk.0.try_recv().is_err());

        // The plan is done. What was kept is the designer's to carry out, on the process.
        let done = Outcome::Done {
            failure: None,
            spent: String::new(),
        };
        for outcome in first_plan().into_iter().chain([done]) {
            let job = building.job;
            desk.1.send(Response { job, outcome }).unwrap();
        }
        rt.frame(2.0);
        rt.frame(2.1);
        let ready = "Say what to change in the process. What you decide stays as you put it.";
        assert_eq!(feedback(&rt), ready);
        click(&mut rt, "thought-input");
        press(&mut rt, Key::Enter);
        let asked = desk.0.try_recv().expect("the designer was asked");
        assert_eq!(asked.expert.id, "process-designer");
        assert_eq!(asked.instruction.as_deref(), Some(words));
        assert_eq!(asked.current.as_ref(), rt.state.artifact(designer));
        assert_eq!(feedback(&rt), "Applying your guidance to the process…");

        // Over the plan the composer names that build, and what came of the instruction is
        // not said there: the plan was not what it changed.
        click(&mut rt, "view-plan");
        let waits = "The process is being built. Say what to change when it is done.";
        assert_eq!(feedback(&rt), waits);
        let ops = serde_json::json!([
            {"op": "edit", "id": "decide", "attrs": {"role": "Whoever raised it"}},
        ]);
        let part = guided(&asked, ops, "The one who raised it now decides.");
        let job = asked.job;
        let outcome = Outcome::Built(part);
        desk.1.send(Response { job, outcome }).unwrap();
        rt.frame(2.0);
        rt.frame(2.1);
        assert_eq!(feedback(&rt), waits);
        let changed = rt.state.artifact(designer).unwrap().node("decide").unwrap();
        assert_eq!(changed.attrs["role"], "Whoever raised it");
        assert_eq!(rt.state.direction_draft.text, "");

        // Something is said of the plan while the designer still has its build in hand. It
        // is kept, and nobody is asked.
        let other = "Dana owns the notes";
        speak(&mut rt, "second");
        heard(&mut rt, "second", other);
        let kept = "The process is still being built; your instruction is kept here";
        assert_eq!(feedback(&rt), kept);
        assert!(rt.state.direction_draft.text == other && desk.0.try_recv().is_err());
        // The designer is done. That it was at work is no longer said over the plan, and
        // what was said of the plan is still the composer's to send.
        let outcome = Outcome::Done {
            failure: None,
            spent: String::new(),
        };
        desk.1.send(Response { job, outcome }).unwrap();
        rt.frame(5.0);
        rt.frame(5.1);
        let ready = "Say what to change in the plan. What you decide stays as you put it.";
        assert_eq!(feedback(&rt), ready);
        assert_eq!(rt.state.direction_draft.text, other);

        // What is said over the plan is not carried out over the process.
        speak(&mut rt, "third");
        click(&mut rt, "view-process");
        heard(&mut rt, "third", words);
        let kept = "That was said over the plan; your instruction is kept here";
        assert_eq!(feedback(&rt), kept);
        assert!(rt.state.direction_draft.text == words && desk.0.try_recv().is_err());
    }
    #[test]
    fn the_process_in_the_demo_is_built_whole_from_what_its_conversation_says() {
        let s = State::process_demo();
        let expert = &tacit::expert::process::DESIGNER;
        let built = s.artifact(expert).unwrap();
        assert_eq!(
            (built.nodes.len(), built.links.len(), built.questions.len()),
            (10, 9, 2)
        );
        // Every node but the stage, which gathers its steps, rests on words that are still in
        // the conversation, and all of it is read.
        let said = tacit::expert::said(&s.projection.session);
        let cited = built.nodes.iter().flat_map(|node| &node.cites);
        assert!(cited.clone().all(|id| said.contains_key(id)));
        let bare = built.nodes.iter().filter(|node| node.cites.is_empty());
        let bare: Vec<_> = bare.map(|node| node.id.as_str()).collect();
        assert_eq!(bare, ["checking"]);
        assert!(!tacit::expert::stale(built, &s.projection.session));
        assert!(tacit::expert::findings(expert, built, &s.projection.session).is_empty());
        assert_eq!(s.desk.picked.as_deref(), Some("check-receipts"));
    }
    #[test]
    fn a_process_is_drawn_as_boxes_under_what_leads_to_them() {
        let mut rt = runtime((1280.0, 860.0));
        rt.state = State::process_demo();
        rt.invalidate();
        rt.frame(0.1);
        rt.frame(0.2);
        // The demo's process is read as its flow.
        assert!(rt.find("graph").is_some() && rt.find("graph-arrows").is_some());
        assert_eq!(chosen(&rt), ["output-1"]);
        // What an arrow joins is a box. The stage is none, nor is the step nothing leads to.
        let place = |id: &str| rect(&rt, &format!("row-{id}"));
        let down = [
            "claim-in",
            "check-receipts",
            "complete",
            "over-500",
            "sign-off",
            "pay",
            "paid",
        ];
        for id in ["checking", "file"] {
            assert!(rt.find(&format!("row-{id}")).is_none(), "{id}");
        }
        // A box stands under what leads to it.
        for pair in down.windows(2) {
            let (above, below) = (place(pair[0]), place(pair[1]));
            assert!(below[1] >= above[1] + above[3], "{pair:?}");
        }
        // The two ways on from one decision stand side by side, under it. The one an arrow
        // runs back up from stands last, on the side where that arrow runs.
        let (back, on) = (place("send-back"), place("over-500"));
        assert!((back[1] - on[1]).abs() < 0.5 && on[0] + on[2] <= back[0]);
        // No box covers another, and none leaves the diagram.
        let diagram = rect(&rt, "graph");
        let mut boxes = down.map(place).to_vec();
        boxes.push(back);
        for (index, a) in boxes.iter().enumerate() {
            let across = a[0] >= diagram[0] && a[0] + a[2] <= diagram[0] + diagram[2] + 0.5;
            let along = a[1] >= diagram[1] && a[1] + a[3] <= diagram[1] + diagram[3] + 0.5;
            assert!(across && along, "{a:?} in {diagram:?}");
            for b in &boxes[index + 1..] {
                let beside = a[0] + a[2] <= b[0] || b[0] + b[2] <= a[0];
                let over = a[1] + a[3] <= b[1] || b[1] + b[3] <= a[1];
                assert!(beside || over, "{a:?} {b:?}");
            }
        }
        // The answer an arrow is for is written on it. An arrow that is for none says nothing.
        assert!(reads(&rt, "flow-complete-send-back", "no"));
        assert!(reads(&rt, "flow-complete-over-500", "yes"));
        assert!(reads(&rt, "flow-over-500-sign-off", "yes"));
        assert!(reads(&rt, "flow-over-500-pay", "no"));
        assert!(rt.find("flow-claim-in-check-receipts").is_none());
        // A box says what is known of it: who does it and with what, and what is asked of it.
        assert!(reads(&rt, "row-check-receipts", "Finance clerk"));
        assert!(reads(&rt, "row-check-receipts", "Ledger"));
        assert!(reads(&rt, "row-pay", "1 question"));
        // The step no arrow joins is listed under the diagram, with the reason.
        assert!(shows(&rt, "NOT IN THE DIAGRAM"));
        assert!(reads(
            &rt,
            "apart-file",
            "No “then” joins it to anything here"
        ));
        assert!(rect(&rt, "apart-file")[1] >= diagram[1] + diagram[3]);
        // So are the words the picked step rests on: a box has no room for them.
        assert!(rect(&rt, "node-check-receipts")[1] >= diagram[1] + diagram[3]);
        let rests = "checks the receipts against the ledger";
        assert!(reads(&rt, "sources-check-receipts", rests));
    }
    #[test]
    fn a_box_that_is_pressed_shows_the_words_it_rests_on_under_the_diagram() {
        let mut rt = runtime((1280.0, 860.0));
        rt.state = State::process_demo();
        rt.invalidate();
        rt.frame(0.1);
        rt.frame(0.2);
        let under = |rt: &Runtime<State>, key: &str| {
            let diagram = rect(rt, "graph");
            rect(rt, key)[1] >= diagram[1] + diagram[3]
        };
        // Another box is pressed, and its words take the place of the first one's.
        click(&mut rt, "row-complete");
        assert_eq!(rt.state.desk.picked.as_deref(), Some("complete"));
        assert!(rt.find("node-check-receipts").is_none() && under(&rt, "node-complete"));
        assert!(reads(
            &rt,
            "sources-complete",
            "If the receipts are not complete"
        ));
        // Pressed again, it lets them go.
        click(&mut rt, "row-complete");
        assert!(rt.state.desk.picked.is_none() && rt.find("node-complete").is_none());
        // A step that rests on two things said, with a question asked of it, shows them all.
        rt.state.pick("pay");
        rt.invalidate();
        rt.frame(3.0);
        for words in [
            "Under 500 we just pay it.",
            "Payments go out with the Friday run",
            "? Who makes the payment in the Friday run?",
        ] {
            assert!(reads(&rt, "sources-pay", words), "{words}");
        }
    }
    #[test]
    fn what_is_picked_stays_picked_in_a_flow_only_where_it_is_a_box() {
        let mut rt = runtime((1280.0, 860.0));
        rt.state = State::process_demo();
        rt.invalidate();
        rt.frame(0.1);
        rt.frame(0.2);
        // A step is a box of the flow: picked in the procedure, it is still picked in the flow.
        click(&mut rt, "output-0");
        assert!(rt.find("sources-check-receipts").is_some());
        click(&mut rt, "output-1");
        assert_eq!(rt.state.desk.picked.as_deref(), Some("check-receipts"));
        assert!(rt.find("sources-check-receipts").is_some());
        // A stage is no box. The flow has nowhere to show what is under it, so it is let go.
        click(&mut rt, "output-0");
        click(&mut rt, "node-checking");
        assert_eq!(rt.state.desk.picked.as_deref(), Some("checking"));
        click(&mut rt, "output-1");
        assert!(rt.state.desk.picked.is_none());
    }
    #[test]
    fn a_link_a_diagram_cannot_draw_is_said_in_words_under_it() {
        let mut rt = runtime((1280.0, 860.0));
        let designer = builder(&mut rt.state);
        rt.invalidate();
        // What follows the meeting is a stage, which is no box: no arrow can end on it.
        let ops = serde_json::json!([
            {"op": "title", "title": "Deciding in a meeting"},
            {"op": "add", "id": "raised", "kind": "trigger", "label": "A decision is raised",
                "cites": [1]},
            {"op": "add", "id": "decide", "kind": "step", "label": "Decide it in the meeting",
                "cites": [2]},
            {"op": "add", "id": "after", "kind": "stage", "label": "After the meeting"},
            {"op": "add", "id": "tell", "kind": "step", "label": "Tell the team", "cites": [3]},
            {"op": "link", "from": "raised", "to": "decide", "kind": "then"},
            {"op": "link", "from": "decide", "to": "after", "kind": "then"},
            {"op": "link", "from": "tell", "to": "after", "kind": "then"},
        ]);
        process(&mut rt, &designer, vec![part(ops, 7)]);
        click(&mut rt, "output-1");
        // What an arrow joins is drawn.
        assert!(rt.find("row-raised").is_some() && rt.find("row-decide").is_some());
        // A link from a box to what is no box is said in words, once.
        let loose = "Decide it in the meeting then After the meeting";
        assert!(rt.find("loose-decide-after").is_some() && shows(&rt, loose));
        // A step with no arrow to another box is listed apart with the reason. Its entry
        // says what it leads to, so that is not said again.
        assert!(rt.find("row-tell").is_none());
        assert!(reads(
            &rt,
            "apart-tell",
            "No “then” joins it to anything here"
        ));
        assert!(reads(&rt, "apart-tell", "then After the meeting"));
        assert!(rt.find("loose-tell-after").is_none());
    }
    #[test]
    fn a_flow_with_no_box_to_draw_says_so() {
        let mut rt = runtime((1280.0, 860.0));
        let designer = builder(&mut rt.state);
        rt.invalidate();
        // A process of one stage has nothing an arrow could join, and no step to list.
        let ops = serde_json::json!([
            {"op": "title", "title": "Deciding in a meeting"},
            {"op": "add", "id": "before", "kind": "stage", "label": "Before the meeting"},
        ]);
        process(&mut rt, &designer, vec![part(ops, 7)]);
        assert!(rt.find("node-before").is_some());
        click(&mut rt, "output-1");
        assert!(rt.find("graph-empty").is_some() && rt.find("graph").is_none());
        assert!(shows(&rt, "Nothing to list here yet."));
        click(&mut rt, "output-2");
        assert!(rt.find("table-empty").is_some() && rt.find("table").is_none());
    }
    #[test]
    fn a_flow_is_saved_as_a_table_of_what_leads_to_what() {
        let mut rt = runtime((1280.0, 860.0));
        rt.state = State::process_demo();
        rt.invalidate();
        rt.frame(0.1);
        rt.frame(0.2);
        let expert = &tacit::expert::process::DESIGNER;
        let dir = tempfile::tempdir().unwrap();
        let before = rt.state.projection.clone();

        // The flow is what is read, so the flow is what is saved: as CSV, named for the view.
        click(&mut rt, "export-artifact");
        let (kind, options) = rt.file_dialog().unwrap();
        assert_eq!(kind, rune::FileDialogKind::Save);
        assert_eq!(options.title, "Save the process");
        assert_eq!(
            options.file_name.as_deref(),
            Some("Paying an expense claim - Flow.csv")
        );
        assert_eq!(
            options.filters,
            [("CSV".to_owned(), vec!["csv".to_owned()])]
        );
        let flow = dir.path().join("flow.csv");
        rt.resolve_file_dialog(Some(flow.clone())).unwrap();
        rt.frame(1.0);
        assert_eq!(rt.state.status, "Saved flow.csv");
        // The file is what the view prints, after the mark a spreadsheet reads as UTF-8: a
        // row for each box, with what it leads to and the answer that leads there.
        let saved = std::fs::read_to_string(&flow).unwrap();
        let artifact = rt.state.artifact(expert).unwrap();
        let printed = tacit::output::print(expert, artifact, &expert.views[1], None);
        assert_eq!(saved.strip_prefix('\u{feff}'), Some(printed.as_str()));
        assert!(printed.starts_with("Kind,Item,Under,Then\r\n"));
        let ways = "Decision,Are the receipts complete?,Checking the claim,\
            Send the claim back (no); Is the claim over 500? (yes)\r\n";
        assert!(printed.contains(ways), "{printed}");
        // A step that leads nowhere has its row all the same.
        assert!(
            printed.contains("Step,File the receipts,,\r\n"),
            "{printed}"
        );
        // Saving asked no model and changed nothing.
        assert_eq!(rt.state.projection, before);
    }
    #[test]
    fn every_view_of_a_process_keeps_inside_the_smallest_window() {
        let mut rt = runtime((820.0, 640.0));
        let designer = builder(&mut rt.state);
        rt.invalidate();
        // One decision with sixteen ways on: more boxes side by side than the page has room
        // for at any width a box would choose. Names with no place to break, an answer far
        // longer than its arrow, and a step that nothing joins.
        let mut ops = vec![
            serde_json::json!({"op": "title", "title": "Sorting what comes in"}),
            serde_json::json!({"op": "add", "id": "in", "kind": "trigger",
                "label": "Something comes in", "cites": [1]}),
            serde_json::json!({"op": "add", "id": "which", "kind": "decision",
                "label": "Which desk takes it?", "attrs": {"role": "Front desk"},
                "cites": [2]}),
            serde_json::json!({"op": "link", "from": "in", "to": "which", "kind": "then"}),
        ];
        let long = "Reconciletheclaimagainsttheledger".repeat(4);
        for number in 1..=16 {
            let id = format!("desk-{number}");
            let label = match number {
                1 => long.clone(),
                _ => format!("Desk {number} deals with it"),
            };
            ops.push(
                serde_json::json!({"op": "add", "id": id, "kind": "step", "label": label,
                "attrs": {"role": "Clerk", "tool": "Ledger", "takes": "10 minutes"},
                "cites": [3]}),
            );
            ops.push(serde_json::json!({"op": "link", "from": "which", "to": id,
                "kind": "then", "label": format!("desk {number}")}));
        }
        let again = "again, once every missing receipt has been found and sent in";
        ops.push(
            serde_json::json!({"op": "link", "from": "desk-16", "to": "which",
            "kind": "then", "label": again}),
        );
        ops.push(
            serde_json::json!({"op": "add", "id": "archive", "kind": "step",
            "label": "Archiveeverythingthatwassentin".repeat(4), "cites": [4]}),
        );
        ops.push(
            serde_json::json!({"op": "ask", "id": "whose", "about": ["desk-1"],
            "text": "Whose desk is the first one?", "cites": [3]}),
        );
        process(&mut rt, &designer, vec![part(ops.into(), 7)]);
        rt.state.pick("desk-1");
        rt.invalidate();
        rt.frame(3.0);

        for (index, view) in tacit::expert::process::DESIGNER.views.iter().enumerate() {
            click(&mut rt, &format!("output-{index}"));
            let name = view.name;
            let page = page(&rt, 820.0);
            let inside = within(&rt, "artifact-page");
            assert!(inside.len() > 20, "{name} shows {}", inside.len());
            // Nothing runs past either side of the page.
            for e in &inside {
                let [x, _, wide, _] = e.rect;
                let fits = x >= page[0] - 0.5 && x + wide <= page[0] + page[2] + 0.5;
                assert!(fits, "{name}: {:?} {:?} {:?}", e.key, e.text, e.rect);
            }
            if rt.find("graph").is_none() {
                continue;
            }
            // The page scrolls one way only. So the sixteen are squeezed into its width:
            // side by side still, and no one over the next. A squeezed box keeps most of
            // its place: the room between two is squeezed with them.
            let desks = (1..=16).map(|number| rect(&rt, &format!("row-desk-{number}")));
            let desks: Vec<_> = desks.collect();
            for pair in desks.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                assert!(
                    (a[1] - b[1]).abs() < 0.5 && a[0] + a[2] <= b[0],
                    "{a:?} {b:?}"
                );
                assert!(a[2] >= (b[0] - a[0]) * 0.75, "{a:?} {b:?}");
            }
            // A name with no place to break is broken to fit its box: it takes both of the
            // lines a box has, of a type under twenty points tall.
            let first = within(&rt, "row-desk-1");
            let named = first.iter().find(|e| e.text.as_deref() == Some(&*long));
            let tall = named.expect("the first desk's name").rect[3];
            assert!(tall > 27.0, "{tall}");
            // An answer stands where its arrow leaves the decision. However near the next
            // arrow is, no answer covers the next one.
            let answers = (1..=16).map(|number| rect(&rt, &format!("flow-which-desk-{number}")));
            let mut answers: Vec<_> = answers.collect();
            answers.sort_by(|a, b| a[0].total_cmp(&b[0]));
            for pair in answers.windows(2) {
                assert!(pair[0][0] + pair[0][2] <= pair[1][0] + 0.5, "{pair:?}");
            }
        }

        // The window is made wide, where the sixteen are given more room than the small one
        // has, and then as small as it goes again. The page comes back with the window: the
        // diagram that was drawn for the wide one does not hold it open.
        click(&mut rt, "output-1");
        resize(&mut rt, (1280.0, 860.0));
        assert!(rect(&rt, "graph")[2] > 820.0);
        resize(&mut rt, (820.0, 640.0));
        let small = page(&rt, 820.0);
        let graph = rect(&rt, "graph");
        assert!(
            graph[0] + graph[2] <= small[0] + small[2] + 0.5,
            "{graph:?}"
        );

        // With more said, the bar holds the map, the process and the way to what else could
        // be made, and the page offers to bring the process up to date. All of it keeps
        // inside the window.
        say(&mut rt, "And then somebody archives it");
        for key in ["view-map", "view-process", "make", "build-process"] {
            assert!(rt.find(key).is_some(), "{key}");
        }
        let stage = rect(&rt, "artifact");
        for e in within(&rt, "artifact") {
            let [x, _, wide, _] = e.rect;
            let fits = x >= stage[0] - 0.5 && x + wide <= stage[0] + stage[2] + 0.5;
            assert!(fits, "{:?} {:?} {:?}", e.key, e.text, e.rect);
        }
    }
    /// A retrospective from the six thoughts of the demo: a win, a pain nothing addresses, an
    /// action nobody owns and a question about something else.
    fn first_retro() -> Vec<tacit::expert::worker::Outcome> {
        let ops = serde_json::json!([
            {"op": "title", "title": "The last sprint"},
            {"op": "add", "id": "pairing", "kind": "win", "label": "Pairing caught bugs early",
                "cites": [1]},
            {"op": "add", "id": "handoffs", "kind": "pain", "label": "Hand-offs lost a day each",
                "cites": [2]},
            {"op": "add", "id": "checklist", "kind": "action",
                "label": "Write a hand-off checklist", "cites": [3]},
            {"op": "ask", "id": "when", "about": ["pairing"],
                "text": "How often will the team pair?", "cites": [1]},
        ]);
        vec![part(ops, 7)]
    }
    #[test]
    fn the_page_of_what_could_be_made_offers_every_expert_and_builds_the_one_asked() {
        let mut rt = runtime((1280.0, 860.0));
        // Escape is the app's key here, as it is in the window.
        rt.on_key = Some(on_key);
        let experts = builder(&mut rt.state);
        rt.invalidate();
        click(&mut rt, "make");
        rt.frame(1.5);
        assert!(rt.find("catalogue").is_some() && rt.find("map").is_none());
        // Every expert has a card that names what it makes and offers to make it.
        for each in tacit::expert::ALL {
            let card = format!("make-{}", each.artifact);
            assert!(reads(&rt, &card, each.name), "{card}");
            assert!(reads(&rt, &card, "Create"), "{card}");
            assert!(
                rt.find(&format!("open-{}", each.artifact)).is_none(),
                "{card}"
            );
        }
        // The page cuts its second row off, and still both rows can be asked from here. A
        // row under those is a scroll away.
        let page = rect(&rt, "catalogue-page");
        let reached = |rt: &Runtime<State>, artifact: &str| {
            let ask = rect(rt, &format!("build-{artifact}"));
            ask[1] >= page[1] && ask[1] + ask[3] <= page[1] + page[3]
        };
        let (near, far) = tacit::expert::ALL.split_at(10);
        for each in near {
            assert!(reached(&rt, each.artifact), "{}", each.artifact);
        }
        assert!(far.iter().all(|each| !reached(&rt, each.artifact)));
        let over = (page[0] + page[2] / 2.0, page[1] + page[3] / 2.0);
        let wheel = rune::WheelEvent::new(0.0, -600.0);
        rt.wheel_event(wheel.at(over.0, over.1).precise(true));
        rt.frame(1.5);
        for each in far {
            assert!(reached(&rt, each.artifact), "{}", each.artifact);
        }
        // Escape puts the page away, and the map is where it was.
        press(&mut rt, Key::Escape);
        assert!(rt.find("catalogue").is_none() && rt.find("map").is_some());

        // What is asked for is built by its own expert and read in the page's place.
        let before = rt.state.projection.session.clone();
        let asked = answered(&mut rt, "build-retro", &experts, first_retro());
        assert_eq!(asked.expert.id, "facilitator");
        assert!(asked.session == before && asked.current.is_none());
        assert!(rt.find("catalogue").is_none() && rt.find("board").is_some());
        assert!(rt.find("view-retro").is_some() && rt.find("view-plan").is_none());
        assert!(reads(&rt, "cell-0", "Pairing caught bugs early"));
        assert!(reads(&rt, "cell-1", "Hand-offs lost a day each"));
        assert!(reads(&rt, "cell-3", "Write a hand-off checklist"));
        assert_eq!(
            within(&rt, "cell-2")
                .iter()
                .filter(|e| e.key.is_some())
                .count(),
            0
        );

        // Back on the page, what is made is opened from its card; the rest are still offered.
        click(&mut rt, "make");
        rt.frame(1.5);
        assert!(rt.find("open-retro").is_some() && rt.find("build-retro").is_none());
        assert!(rt.find("build-plan").is_some());
        click(&mut rt, "open-retro");
        assert!(rt.find("board").is_some() && rt.find("catalogue").is_none());
        // Something more is said: the card offers to bring what is made up to date.
        click(&mut rt, "view-map");
        say(&mut rt, "Reviews waited two days for a reader");
        click(&mut rt, "make");
        rt.frame(1.5);
        assert!(reads(&rt, "make-retro", "Update") && rt.find("build-retro").is_some());
    }
    #[test]
    fn an_expert_says_what_it_finds_wanting_and_mends_it_when_asked() {
        let mut rt = runtime((1280.0, 860.0));
        let experts = builder(&mut rt.state);
        rt.invalidate();
        let facilitator = answered(&mut rt, "build-retro", &experts, first_retro()).expert;
        // A page this wide gives the review a column of its own, open beside the board.
        let (review, board) = (rect(&rt, "review"), rect(&rt, "board"));
        assert!(review[0] >= board[0] + board[2], "{review:?} {board:?}");
        assert!(reads(&rt, "review", "THE FACILITATOR’S REVIEW"));
        assert!(reads(&rt, "review", "1 open question · 2 things to mend"));
        assert!(reads(&rt, "question-when", "How often will the team pair?"));
        // What the method finds is said of the things by name: an id means nothing here.
        assert!(reads(
            &rt,
            "finding-unaddressed",
            "Nothing addresses these pains"
        ));
        assert!(reads(
            &rt,
            "finding-unaddressed",
            "Hand-offs lost a day each"
        ));
        assert!(reads(&rt, "finding-no_owner", "Write a hand-off checklist"));
        assert!(!reads(&rt, "review", "handoffs") && !reads(&rt, "review", "checklist:"));

        // Asked to mend, the expert is sent what it built and nothing new to read.
        click(&mut rt, "mend");
        let asked = experts
            .0
            .try_recv()
            .expect("the facilitator was asked to mend");
        assert_eq!(asked.expert.id, "facilitator");
        assert_eq!(
            asked.current.as_deref(),
            rt.state.artifact(facilitator).map(|a| &**a)
        );
        assert!(asked.instruction.is_none());
        // While it works there is nothing to press twice.
        rt.frame(1.0);
        assert!(rt.find("mend").is_none() && rt.find("answer-when").is_none());
        let mended = serde_json::json!([
            {"op": "link", "from": "checklist", "to": "handoffs", "kind": "addresses"},
        ]);
        land(&mut rt, &experts, &asked, guided(&asked, mended, ""));
        assert!(rt.find("finding-unaddressed").is_none() && rt.find("finding-no_owner").is_some());
        assert!(reads(&rt, "review", "1 open question · 1 thing to mend"));

        // The review is put away and brought back, and is remembered either way.
        click(&mut rt, "review-fold");
        assert!(rt.find("question-when").is_none() && rt.find("mend").is_none());
        assert!(reads(&rt, "review", "1 open question · 1 thing to mend"));
        click(&mut rt, "view-map");
        click(&mut rt, "view-retro");
        assert!(rt.find("question-when").is_none());
        click(&mut rt, "review-fold");
        assert!(rt.find("question-when").is_some() && rt.find("mend").is_some());
    }
    #[test]
    fn what_a_second_reader_finds_is_read_then_mended_or_put_away() {
        use tacit::artifact::Remark;
        use tacit::expert::worker::{Outcome, Response};
        let mut rt = runtime((1280.0, 860.0));
        let experts = builder(&mut rt.state);
        rt.invalidate();
        let stale = Remark {
            strain: "stale".into(),
            about: vec!["owners".into()],
            text: "Dana stepped back: Lee names the owners.".into(),
            cites: vec![4],
        };
        let missed = Remark {
            strain: "missed".into(),
            about: vec![],
            text: "Nothing holds the Friday review.".into(),
            cites: vec![2],
        };
        // What a worker says of a job, and then that the job is over.
        let tell =
            |rt: &mut Runtime<State>, job: u64, said: Vec<Outcome>, failure: Option<&str>| {
                let done = Outcome::Done {
                    failure: failure.map(str::to_owned),
                    spent: String::new(),
                };
                for outcome in said.into_iter().chain([done]) {
                    experts.1.send(Response { job, outcome }).unwrap();
                }
                rt.frame(2.0);
                rt.frame(2.1);
            };
        // A plan with nothing open, and the review of it, which arrives before the build ends.
        let mut parts = first_plan();
        parts.push(part(serde_json::json!([{"op": "settle", "id": "who"}]), 7));
        parts.push(Outcome::Reviewed(vec![stale.clone(), missed.clone()]));
        let built = plan(&mut rt, &experts, parts);
        let planner = built.expert;
        assert!(!built.check && built.others.is_empty());
        let made = |rt: &Runtime<State>| rt.state.artifact(planner).cloned().unwrap();
        // The review is part of the artifact: journaled, and read where the plan is.
        assert_eq!(made(&rt).remarks, [stale.clone(), missed]);
        assert!(reads(&rt, "review", "2 things to mend"));
        assert!(reads(&rt, "review", "WHAT A SECOND READER FOUND"));
        assert!(reads(
            &rt,
            "remark-0",
            "Dana stepped back: Lee names the owners."
        ));
        // Under each: what kind of fault it is, and the name of what it is in.
        let named = "Changed since · Name one owner for each decision";
        assert!(reads(&rt, "remark-0", named));
        assert!(reads(&rt, "remark-1", "Left out") && !reads(&rt, "review", "owners ·"));
        // A review that stands is mended or put away. It is not asked for again.
        assert!(rt.find("mend").is_some() && rt.find("dismiss").is_some());
        assert!(rt.find("check").is_none());
        // What it is in is marked where it is read, and says why beside the words it rests on.
        assert!(reads(&rt, "node-owners", "to mend"));
        click(&mut rt, "node-owners");
        let why = "≠ Dana stepped back: Lee names the owners.";
        assert!(reads(&rt, "sources-owners", why));
        click(&mut rt, "node-owners");

        // Asked to mend, the expert is sent its plan with the review, and its turn ends it.
        click(&mut rt, "mend");
        let asked = experts.0.try_recv().expect("the planner was asked to mend");
        assert!(!asked.check && asked.instruction.is_none());
        assert_eq!(
            asked.current.as_ref().map(|plan| plan.remarks.len()),
            Some(2)
        );
        let mended = serde_json::json!([
            {"op": "edit", "id": "owners", "attrs": {"owner": "Lee"}},
        ]);
        land(&mut rt, &experts, &asked, guided(&asked, mended, ""));
        assert!(made(&rt).remarks.is_empty() && rt.find("remark-0").is_none());
        assert!(!shows(&rt, "to mend"));
        assert_eq!(made(&rt).node("owners").unwrap().attrs["owner"], "Lee");
        assert!(reads(&rt, "review", "nothing open, and its checks pass"));

        // With no review standing, a second reader can be asked for. Nothing is built.
        click(&mut rt, "check");
        let asked = experts.0.try_recv().expect("a second reader was asked for");
        assert!(asked.check && asked.instruction.is_none());
        assert_eq!(asked.current, Some(made(&rt)));
        rt.frame(1.0);
        assert!(rt.find("check").is_none() && rt.find("artifact-doing").is_some());
        tell(
            &mut rt,
            asked.job,
            vec![Outcome::Reviewed(vec![stale.clone()])],
            None,
        );
        assert_eq!(made(&rt).remarks, std::slice::from_ref(&stale));
        assert!(reads(&rt, "review", "1 thing to mend") && rt.find("remark-0").is_some());
        // Put away, the review is gone and the plan is as it was: no one is asked anything.
        let before = made(&rt);
        click(&mut rt, "dismiss");
        assert!(experts.0.try_recv().is_err());
        assert!(made(&rt).remarks.is_empty() && rt.find("remark-0").is_none());
        assert_eq!(
            (&made(&rt).nodes, made(&rt).seen),
            (&before.nodes, before.seen)
        );

        // A reader that finds no fault changes nothing, and the review says it was read.
        let before = made(&rt);
        click(&mut rt, "check");
        let asked = experts.0.try_recv().expect("a second reader was asked for");
        tell(&mut rt, asked.job, vec![Outcome::Reviewed(vec![])], None);
        assert_eq!(made(&rt), before);
        let sound = "nothing open, its checks pass and a second reader found no fault";
        assert!(reads(&rt, "review", sound));
        // A remark about what is no longer there is an opinion of something else: dropped.
        click(&mut rt, "check");
        let asked = experts.0.try_recv().expect("a second reader was asked for");
        let gone = Remark {
            about: vec!["gone".into()],
            ..stale.clone()
        };
        tell(
            &mut rt,
            asked.job,
            vec![Outcome::Reviewed(vec![gone])],
            None,
        );
        assert_eq!(made(&rt), before);
        assert!(!reads(&rt, "review", sound));
        // A check that failed says why, and leaves the plan alone.
        click(&mut rt, "check");
        let asked = experts.0.try_recv().expect("a second reader was asked for");
        let why = "The planner's reviewer returned an unreadable answer";
        tell(&mut rt, asked.job, vec![], Some(why));
        assert_eq!(made(&rt), before);
        assert!(reads(&rt, "artifact-failure", why));

        // The next expert is sent what this one made, to agree with it.
        let asked = process(&mut rt, &experts, first_process());
        let beside: Vec<&str> = asked.others.iter().map(|made| &*made.expert).collect();
        assert_eq!(beside, ["planner"]);
        // Where nothing can be built, no reader can be asked for either.
        click(&mut rt, "view-plan");
        assert!(rt.find("check").is_some());
        rt.state.builder = None;
        rt.invalidate();
        rt.frame(3.0);
        assert!(rt.find("review").is_some() && rt.find("check").is_none());
    }
    #[test]
    fn a_question_is_answered_where_it_is_asked_and_what_is_kept_is_listed() {
        let mut rt = runtime((1280.0, 860.0));
        let experts = builder(&mut rt.state);
        rt.invalidate();
        let facilitator = answered(&mut rt, "build-retro", &experts, first_retro()).expert;
        assert!(!rt.state.direction_mode && rt.find("kept-0").is_none());
        // Answering turns the composer to the retrospective, with the question written in.
        click(&mut rt, "answer-when");
        let opening = "Answer to “How often will the team pair?”: ";
        assert!(rt.state.direction_mode && rt.state.direction_draft.focused);
        assert_eq!(rt.state.direction_draft.text, opening);
        // What is typed after it goes to the expert whole, as an instruction about its work.
        press(&mut rt, Key::Text("twice a week, from now on".into()));
        press(&mut rt, Key::Enter);
        let asked = experts
            .0
            .try_recv()
            .expect("the facilitator was told the answer");
        let told = format!("{opening}twice a week, from now on");
        assert_eq!(asked.expert.id, "facilitator");
        assert_eq!(asked.instruction.as_deref(), Some(&*told));
        let settled = serde_json::json!([
            {"op": "settle", "id": "when"},
            {"op": "add", "id": "pair", "kind": "action", "label": "Pair twice a week",
                "attrs": {"owner": "The team"}, "cites": [1]},
        ]);
        let answer = tacit::expert::Part {
            remember: true,
            ..guided(&asked, settled, "")
        };
        land(&mut rt, &experts, &asked, answer);
        // The question is settled, and what was said to hold from now on is kept in sight.
        assert!(rt.find("question-when").is_none() && rt.find("node-pair").is_some());
        assert!(reads(&rt, "review", "KEPT AS YOU ASKED") && reads(&rt, "kept-0", &told));
        assert!(reads(&rt, "review", "2 things to mend"));
        assert_eq!(rt.state.artifact(facilitator).unwrap().directions, [told]);

        // Nothing can be answered where nothing can be built: the review still reads.
        rt.state.builder = None;
        rt.invalidate();
        rt.frame(3.0);
        assert!(rt.find("review").is_some() && rt.find("mend").is_none());
        assert!(rt.find("finding-no_owner").is_some());
    }
    /// A scene at this size, as `--scene` shows it, with an expert to ask.
    fn staged(scene: State, size: (f32, f32)) -> Runtime<State> {
        let env = Env {
            system_dark: false,
            scale: 1.0,
        };
        let mut rt = Runtime::new(scene.staffed(), view, size, env);
        rt.poll = Some(poll);
        rt.frame(0.0);
        rt.frame(1.0);
        rt
    }
    /// Every word on screen at or inside the element with this key, a space between.
    fn told(rt: &Runtime<State>, key: &str) -> String {
        let elements = rt.elements();
        let mut shown = elements.iter().filter(|e| !e.exiting);
        let found = shown.find(|e| e.key.as_deref() == Some(key));
        let found = found.unwrap_or_else(|| panic!("missing {key}"));
        let inside = within(rt, key);
        let texts = std::iter::once(found).chain(&inside);
        let texts: Vec<&str> = texts.filter_map(|e| e.text.as_deref()).collect();
        texts.join(" ")
    }
    /// The increment as the journal has it.
    fn increment(rt: &Runtime<State>) -> &tacit::artifact::Artifact {
        &rt.state.projection.artifacts["increment"]
    }
    #[test]
    fn a_program_board_lays_each_feature_where_its_team_and_its_iteration_meet() {
        let rt = staged(State::increment_demo(), (1280.0, 900.0));
        assert!(rt.find("matrix").is_some() && chosen(&rt) == ["output-0"]);
        // A column to an iteration, in order across the page.
        let columns = ["it-1", "it-2", "it-3", "it-4"].map(|id| rect(&rt, &format!("column-{id}")));
        assert!(
            columns
                .windows(2)
                .all(|pair| pair[0][0] + pair[0][2] <= pair[1][0] + 0.5)
        );
        // A row to a team, in order down it, under the row of what is no team's.
        let rows =
            ["none", "payments", "web", "platform"].map(|id| rect(&rt, &format!("row-{id}")));
        assert!(
            rows.windows(2).all(|pair| pair[0][1] < pair[1][1]),
            "{rows:?}"
        );
        // A card lies under its iteration and in its team's row.
        let lies = |card: &str, column: usize, row: usize| {
            let [x, y, wide, _] = rect(&rt, &format!("node-{card}"));
            let [left, _, across, _] = columns[column];
            let under = x >= left - 0.5 && x + wide <= left + across + 0.5;
            let below = rows.get(row + 1).is_none_or(|next| y < next[1]);
            assert!(under && y >= rows[row][1] && below, "{card}");
        };
        lies("beta", 2, 0);
        lies("vault", 0, 1);
        lies("refunds", 2, 1);
        lies("step-up", 2, 1);
        lies("checkout", 1, 2);
        lies("apple-pay", 0, 2);
        lies("load-rig", 2, 3);
        // A cell says what its features come to against what its team can carry.
        let loads = [
            ("load-payments-it-1", "13 of 20"),
            ("load-payments-it-3", "21 of 20"),
            ("load-web-it-2", "21 of 30"),
            ("load-platform-it-3", "8 of 24"),
        ];
        for (key, load) in loads {
            assert_eq!(told(&rt, key), load);
        }
        // An empty cell comes to nothing, and says nothing.
        assert!(rt.find("load-payments-it-4").is_none());
        assert!(rt.find("load-none-it-3").is_none());
        // What lands before the thing it waits for is said in words, and nothing else is.
        let early = told(&rt, "early-apple-pay-token-api");
        assert!(
            early.contains("Apple Pay button comes before Tokenisation API"),
            "{early}"
        );
        let elements = rt.elements();
        let keys = elements.iter().filter_map(|e| e.key.as_deref());
        assert_eq!(keys.filter(|key| key.starts_with("early-")).count(), 1);
        // What no team has given an iteration is under the board, and not on it.
        assert!(shows(&rt, "IN NO ITERATION"));
        let [_, y, _, _] = rect(&rt, "node-secrets");
        assert!(y > rows[3][1] + rows[3][3] - 0.5);
    }
    #[test]
    fn an_artifact_is_agreed_as_it_stands_and_opened_again_and_no_model_is_asked() {
        let mut rt = staged(State::increment_demo(), (1280.0, 900.0));
        let (requests, _responses) = builder(&mut rt.state);
        rt.state.fold_review(true);
        rt.invalidate();
        rt.frame(2.0);
        // With a question open and things to mend, agreeing is still the room's to do.
        assert!(reads(&rt, "agree", "Agree as it stands"));
        assert!(rt.find("reopen").is_none() && rt.find("agreed").is_none());
        assert_eq!(increment(&rt).agreed, None);
        click(&mut rt, "agree");
        rt.frame(3.0);
        // The agreement is journaled with how the plan stood.
        let agreed = increment(&rt).agreed.clone().unwrap();
        assert_eq!(
            agreed.note,
            "Agreed with 1 open question and 3 things to mend."
        );
        assert!(agreed.stands());
        let summary = told(&rt, "review-summary");
        assert!(summary.starts_with("agreed · 1 open question"), "{summary}");
        assert!(told(&rt, "agreed").contains(&agreed.note));
        assert!(rt.find("agree").is_none() && rt.find("changed-since").is_none());
        // Opened again, it is as it was.
        click(&mut rt, "reopen");
        rt.frame(4.0);
        assert_eq!(increment(&rt).agreed, None);
        assert!(rt.find("agree").is_some() && rt.find("agreed").is_none());
        assert!(!told(&rt, "review-summary").contains("agreed"));
        assert!(requests.try_recv().is_err());
    }
    #[test]
    fn what_changed_since_an_agreement_is_marked_until_it_is_agreed_again() {
        let mut rt = staged(State::agreed_demo(), (1280.0, 900.0));
        rt.state.fold_review(true);
        rt.invalidate();
        rt.frame(2.0);
        // The teams voted, and the agreement is kept with their votes.
        let agreed = increment(&rt).agreed.clone().unwrap();
        assert_eq!(agreed.note, "Confidence: Payments 4, Web 4, Platform 3.");
        let changed: Vec<&str> = agreed.changed.iter().map(String::as_str).collect();
        assert_eq!(changed, ["load-rig", "platform"]);
        // The review says how much moved since, and what.
        let summary = told(&rt, "review-summary");
        assert!(summary.starts_with("agreed · 2 changes since"), "{summary}");
        assert!(told(&rt, "agreed").contains(&agreed.note));
        assert!(told(&rt, "changed-since").contains("Load test rig · Platform"));
        assert!(rt.find("removed-since").is_none());
        // So does each thing that moved, wherever it is read.
        for view in ["output-0", "output-4"] {
            click(&mut rt, view);
            rt.frame(3.0);
            assert!(
                told(&rt, "node-load-rig").contains("changed since"),
                "{view}"
            );
            assert!(!told(&rt, "node-vault").contains("changed since"), "{view}");
        }
        // Agreed again, the plan stands as it now is.
        assert!(reads(&rt, "agree", "Agree again"));
        click(&mut rt, "agree");
        rt.frame(4.0);
        let agreed = increment(&rt).agreed.clone().unwrap();
        assert!(agreed.stands());
        assert!(
            agreed
                .note
                .starts_with("Confidence: Payments 4, Web 4, Platform 3.")
        );
        assert!(!shows(&rt, "changed since") && rt.find("changed-since").is_none());
        assert!(rt.find("agree").is_none() && rt.find("reopen").is_some());
    }
    #[test]
    fn every_view_of_every_artifact_keeps_inside_its_page_at_any_width() {
        type Scene = (&'static str, fn() -> State);
        let scenes: [Scene; 11] = [
            ("planner", State::plan_demo),
            ("increment-planner", State::increment_demo),
            ("process-designer", State::process_demo),
            ("minute-taker", State::minutes_demo),
            ("decision-analyst", State::decision_demo),
            ("strategist", State::swot_demo),
            ("venture-analyst", State::canvas_demo),
            ("facilitator", State::retro_demo),
            ("investigator", State::causes_demo),
            ("architect", State::architecture_demo),
            ("writer", State::brief_demo),
        ];
        // Every expert there is has a scene here: a new one is shown, or this says so.
        let shown: Vec<&str> = scenes.iter().map(|(id, _)| *id).collect();
        let all: Vec<&str> = tacit::expert::ALL.iter().map(|each| each.id).collect();
        assert_eq!(shown, all);
        for (id, scene) in scenes {
            let expert = tacit::expert::find(id).unwrap();
            for window in [(820.0, 640.0), (1280.0, 900.0)] {
                let mut rt = staged(scene(), window);
                assert_eq!(rt.state.reading_artifact().map(|open| open.id), Some(id));
                // The review is read too, wherever this width puts it.
                rt.state.fold_review(true);
                rt.invalidate();
                rt.frame(2.0);
                for (index, view) in expert.views.iter().enumerate() {
                    click(&mut rt, &format!("output-{index}"));
                    let name = format!("{} of the {} at {}", view.name, expert.artifact, window.0);
                    let page = page(&rt, window.0);
                    let inside = within(&rt, "artifact-page");
                    assert!(inside.len() > 20, "{name} shows {}", inside.len());
                    assert!(rt.find("review").is_some(), "{name}");
                    for e in &inside {
                        let [x, _, wide, _] = e.rect;
                        let fits = x >= page[0] - 0.5 && x + wide <= page[0] + page[2] + 0.5;
                        assert!(fits, "{name}: {:?} {:?} {:?}", e.key, e.text, e.rect);
                    }
                }
            }
        }
    }
    #[test]
    fn the_page_of_what_could_be_made_keeps_inside_the_smallest_window() {
        let mut rt = staged(State::plan_demo(), (820.0, 640.0));
        rt.state.open_catalogue();
        rt.invalidate();
        rt.frame(2.0);
        rt.frame(3.5);
        let page = rect(&rt, "catalogue-page");
        assert!(page[0] >= 0.0 && page[0] + page[2] <= 820.0, "{page:?}");
        let inside = within(&rt, "catalogue-page");
        assert!(inside.len() > 40, "{}", inside.len());
        for e in &inside {
            let [x, _, wide, _] = e.rect;
            let fits = x >= page[0] - 0.5 && x + wide <= page[0] + page[2] + 0.5;
            assert!(fits, "{:?} {:?} {:?}", e.key, e.text, e.rect);
        }
        // The plan is made in this scene: its card opens it, and every other card offers.
        assert!(rt.find("open-plan").is_some() && rt.find("build-plan").is_none());
        for each in tacit::expert::ALL.iter().skip(1) {
            assert!(
                rt.find(&format!("make-{}", each.artifact)).is_some(),
                "{}",
                each.id
            );
        }
    }
}
