//! What the conversation could become: every expert on one page, each with a small drawing
//! of what it makes, what that is for, and where it stands: not built, built, or behind what
//! was said since. This is where a build is asked for. Nothing here asks a model until a
//! card's button is pressed.
use super::*;

/// One ink for each expert, in the order they are listed.
const TONES: [Color; 6] = [GREEN, BLUE, GOLD, VIOLET, RED, TEAL];
/// The narrowest a card is laid out.
const CARD: f32 = 218.0;
/// How tall the drawing on a card stands.
const SKETCH: f32 = 82.0;
/// How tall a card stands.
const TALL: f32 = 236.0;
/// How tall the page's heading stands over its cards, with the room left under them.
const HEAD: f32 = 118.0;

impl State {
    /// Whether the page of what could be made is on the stage.
    pub(in crate::ui) fn making(&self) -> bool {
        self.desk.making && self.replay.is_none()
    }
    /// Opens the page of what could be made, in the place the map has.
    pub(in crate::ui) fn open_catalogue(&mut self) {
        if self.replay.is_some() {
            return;
        }
        self.close_artifact();
        self.sessions_open = false;
        self.room.open = false;
        self.story = false;
        self.desk.making = true;
    }
    /// A scene as a user with a key meets it, with the tools that ask an expert for more.
    /// Nothing is ever sent from a scene: the worker's other ends are let go.
    pub fn staffed(mut self) -> Self {
        let (send, _) = std::sync::mpsc::channel();
        let (_, receive) = std::sync::mpsc::channel();
        self.builder = Some(worker::Worker { send, receive });
        self
    }
    /// The page of what could be made, as a first conversation finds it.
    pub fn make_demo() -> Self {
        let mut s = Self::plan_demo().staffed();
        s.open_catalogue();
        s
    }
}

/// The view an expert is known by: its first that is neither a list nor a table, or else
/// its first.
fn signature(expert: &Expert) -> Option<&'static View> {
    let plain = |view: &&View| matches!(view.family, Family::Outline | Family::Table { .. });
    let telling = expert.views.iter().find(|view| !plain(view));
    telling.or(expert.views.first())
}

/// A filled box.
fn block(shape: Shape, [x, y]: [f32; 2], [w, h]: [f32; 2], ink: Color) -> Shape {
    shape.fill(vec![[x, y], [x + w, y], [x + w, y + h], [x, y + h]], ink)
}
/// The edge of a box.
fn frame(shape: Shape, [x, y]: [f32; 2], [w, h]: [f32; 2], ink: Color) -> Shape {
    let around = vec![[x, y], [x + w, y], [x + w, y + h], [x, y + h], [x, y]];
    shape.stroke(around, 1.25, ink)
}
/// A box with its edge.
fn tile(shape: Shape, at: [f32; 2], size: [f32; 2], ink: Color) -> Shape {
    frame(
        block(shape, at, size, ink.alpha(0.16)),
        at,
        size,
        ink.alpha(0.7),
    )
}

/// A family of layout in a few strokes, `w` wide and [`SKETCH`] tall: enough to tell a
/// board from a timeline before anything is built.
fn sketch(family: &Family, w: f32, ink: Color) -> Shape {
    let (h, pad) = (SKETCH, 12.0);
    let (wide, tall) = (w - 2.0 * pad, h - 2.0 * pad);
    let faint = ink.alpha(0.4);
    let mut shape = Shape::new();
    match family {
        Family::Outline => {
            for (row, (depth, long)) in [(0, 0.5), (1, 0.62), (1, 0.44), (0, 0.56), (1, 0.38)]
                .into_iter()
                .enumerate()
            {
                let (x, y) = (pad + depth as f32 * 14.0, pad + 4.0 + row as f32 * 12.5);
                shape = block(shape, [x, y - 2.5], [5.0, 5.0], ink);
                let end = x + 11.0 + wide * long;
                shape = shape.stroke(vec![[x + 11.0, y], [end.min(w - pad), y]], 2.0, faint);
            }
        }
        Family::Table { .. } => {
            shape = tile(shape, [pad, pad], [wide, tall], ink);
            shape = block(shape, [pad, pad], [wide, tall / 4.0], ink.alpha(0.3));
            for row in 1..4 {
                let y = pad + tall * row as f32 / 4.0;
                shape = shape.stroke(vec![[pad, y], [pad + wide, y]], 1.0, faint);
            }
            for x in [0.4, 0.7] {
                let x = pad + wide * x;
                shape = shape.stroke(vec![[x, pad], [x, pad + tall]], 1.0, faint);
            }
        }
        Family::Timeline { .. } => {
            let bars = [(0.0, 0.34), (0.2, 0.3), (0.4, 0.26), (0.58, 0.42)];
            for (row, (from, long)) in bars.into_iter().enumerate() {
                let y = pad + row as f32 * 13.0;
                let at = [pad + wide * from, y];
                shape = block(shape, at, [wide * long, 8.0], ink.alpha(0.75));
            }
            let floor = h - pad + 2.0;
            shape = shape.stroke(vec![[pad, floor], [pad + wide, floor]], 1.25, faint);
            for tick in 0..=4 {
                let x = pad + wide * tick as f32 / 4.0;
                shape = shape.stroke(vec![[x, floor - 3.0], [x, floor]], 1.25, faint);
            }
        }
        Family::Graph { .. } => {
            let size = [wide * 0.26, 18.0];
            let mid = pad + tall / 2.0 - 9.0;
            let (first, second) = (pad + wide * 0.37, pad + wide * 0.74);
            let boxes = [
                [pad, mid],
                [first, pad],
                [first, pad + tall - 18.0],
                [second, mid],
            ];
            for (from, to) in [(0, 1), (0, 2), (1, 3), (2, 3)] {
                let (a, b): ([f32; 2], [f32; 2]) = (boxes[from], boxes[to]);
                let line = vec![[a[0] + size[0], a[1] + 9.0], [b[0], b[1] + 9.0]];
                shape = shape.stroke(line, 1.5, faint);
            }
            for at in boxes {
                shape = tile(shape, at, size, ink);
            }
        }
        Family::Board { cells } => {
            let across = cells.iter().map(|cell| cell.at.0 + cell.size.0).max();
            let down = cells.iter().map(|cell| cell.at.1 + cell.size.1).max();
            let (across, down) = (across.unwrap_or(1).max(1), down.unwrap_or(1).max(1));
            let (step, rise) = (wide / f32::from(across), tall / f32::from(down));
            for cell in *cells {
                let at = [
                    pad + f32::from(cell.at.0) * step,
                    pad + f32::from(cell.at.1) * rise,
                ];
                let size = [
                    f32::from(cell.size.0) * step - 3.0,
                    f32::from(cell.size.1) * rise - 3.0,
                ];
                shape = tile(shape, at, size, ink);
            }
        }
        Family::Lanes { .. } => {
            let lane = (wide - 12.0) / 3.0;
            for (index, cards) in [3, 2, 3].into_iter().enumerate() {
                let x = pad + index as f32 * (lane + 6.0);
                shape = block(shape, [x, pad], [lane, tall], ink.alpha(0.1));
                shape = block(
                    shape,
                    [x + 4.0, pad + 4.0],
                    [lane - 8.0, 6.0],
                    ink.alpha(0.8),
                );
                for card in 0..cards {
                    let y = pad + 15.0 + card as f32 * 13.0;
                    shape = tile(shape, [x + 4.0, y], [lane - 8.0, 9.0], ink);
                }
            }
        }
        Family::Fishbone { .. } => {
            let mid = h / 2.0;
            let head = pad + wide - 26.0;
            shape = shape.stroke(vec![[pad, mid], [head, mid]], 2.5, ink.alpha(0.7));
            shape = block(shape, [head, mid - 10.0], [26.0, 20.0], ink.alpha(0.85));
            for bone in 0..3 {
                let joint = pad + wide * (0.22 + 0.22 * bone as f32);
                for side in [-1.0, 1.0] {
                    let tip = [joint - 16.0, mid + side * (tall / 2.0 - 1.0)];
                    shape = shape.stroke(vec![tip, [joint, mid]], 1.5, faint);
                    let rib = [tip[0] + 6.0, mid + side * tall / 4.0];
                    shape = shape.stroke(vec![[rib[0] - 13.0, rib[1]], rib], 1.25, faint);
                }
            }
        }
        Family::Matrix(_) => {
            let (names, rows, columns) = (wide * 0.14, 3, 4);
            let cell = [(wide - names) / columns as f32, tall / rows as f32];
            for row in 0..rows {
                let y = pad + row as f32 * cell[1];
                let name = [names - 5.0, cell[1] - 4.0];
                shape = block(shape, [pad, y + 2.0], name, ink.alpha(0.3));
                if row > 0 {
                    shape = shape.stroke(vec![[pad, y], [pad + wide, y]], 1.0, faint);
                }
            }
            let size = [cell[0] - 10.0, cell[1] - 8.0];
            let at = |column: usize, row: usize| {
                let x = pad + names + column as f32 * cell[0];
                [x, pad + row as f32 * cell[1] + 4.0]
            };
            for (column, row) in [(0, 0), (1, 0), (1, 1), (2, 2), (3, 1)] {
                shape = tile(shape, at(column, row), size, ink);
            }
            // A thread from a card to the one in the next column that waits for it.
            for (from, to) in [((1, 1), (2, 2)), ((2, 2), (3, 1))] {
                let (a, b) = (at(from.0, from.1), at(to.0, to.1));
                let (ay, by) = (a[1] + size[1] / 2.0, b[1] + size[1] / 2.0);
                let turn = a[0] + size[0] + 5.0;
                let thread = vec![[a[0] + size[0], ay], [turn, ay], [turn, by], [b[0], by]];
                shape = shape.stroke(thread, 1.25, ink);
            }
        }
        Family::Cross { .. } => {
            // A name to each row, a head to each column, and a letter's mark in some cells.
            let (names, rows, columns) = (wide * 0.3, 4, 5);
            let cell = [(wide - names) / columns as f32, tall / (rows + 1) as f32];
            for column in 0..columns {
                let x = pad + names + column as f32 * cell[0];
                let head = [cell[0] - 6.0, cell[1] - 6.0];
                shape = block(shape, [x + 3.0, pad + 2.0], head, ink.alpha(0.3));
            }
            for row in 1..=rows {
                let y = pad + row as f32 * cell[1];
                shape = shape.stroke(vec![[pad, y], [pad + wide, y]], 1.0, faint);
                shape = block(shape, [pad, y + 3.0], [names - 8.0, cell[1] - 6.0], faint);
            }
            let mark = cell[1] - 8.0;
            for (column, row) in [(0, 1), (1, 1), (2, 2), (1, 3), (4, 3), (3, 4)] {
                let x = pad + names + column as f32 * cell[0] + (cell[0] - mark) / 2.0;
                let y = pad + row as f32 * cell[1] + 4.0;
                shape = tile(shape, [x, y], [mark, mark], ink);
            }
        }
        Family::Document => {
            let page = [wide * 0.62, tall + 8.0];
            let at = [pad + (wide - page[0]) / 2.0, pad - 4.0];
            shape = tile(shape, at, page, ink);
            let (left, right) = (at[0] + 8.0, at[0] + page[0] - 8.0);
            let title = vec![
                [left, at[1] + 10.0],
                [left + (right - left) * 0.6, at[1] + 10.0],
            ];
            shape = shape.stroke(title, 3.0, ink.alpha(0.8));
            for (line, long) in [1.0, 0.92, 1.0, 0.7, 0.96, 0.5].into_iter().enumerate() {
                let y = at[1] + 21.0 + line as f32 * 7.0;
                shape = shape.stroke(
                    vec![[left, y], [left + (right - left) * long, y]],
                    1.25,
                    faint,
                );
            }
        }
    }
    shape
}

/// Where an expert's artifact stands, in a line, and whether that is something to act on.
fn standing(s: &State, expert: &'static Expert) -> (String, Color) {
    let session = &s.projection.session;
    if s.desk.works(expert) {
        return (format!("{} is working…", expert.who()), GOLD);
    }
    match s.artifact(expert) {
        None => ("Not made yet".to_owned(), MUTED),
        Some(artifact) => {
            let unread = expert::said(session).range(artifact.seen..).count();
            match (unread, expert::stale(artifact, session)) {
                (0, false) => (
                    format!("Made · {}", count(artifact.nodes.len(), "item")),
                    GREEN,
                ),
                (0, true) => ("Made · rests on words since removed".to_owned(), GOLD),
                (unread, _) => (
                    format!("Made · {} said since", count(unread, "thing")),
                    GOLD,
                ),
            }
        }
    }
}

/// One expert: what it makes, drawn; what that is for; where it stands; and the way to ask.
/// On a `short` page the name and the ask come before the drawing, so a row the page cuts
/// off can still be read and asked for without scrolling.
fn card(s: &State, expert: &'static Expert, ink: Color, wide: f32, short: bool) -> El {
    let name = expert.noun();
    let inner = wide - 24.0;
    let mut drawing = el()
        .size(inner, SKETCH)
        .radius(10.0)
        .fill(kit::tint(ink, 0.07));
    if let Some(view) = signature(expert) {
        drawing = drawing.child(
            canvas(sketch(&view.family, inner, ink))
                .size(inner, SKETCH)
                .inert(),
        );
    }
    let views: Vec<&str> = expert.views.iter().map(|view| view.name).collect();
    let (stands, tone) = standing(s, expert);
    let made = s.artifact(expert).is_some() || s.desk.works(expert);
    let foot = row()
        .center_y()
        .gap(6.0)
        .child(kit::dot(tone))
        .child(kit::caption(stands, 11.5, 500.0, MUTED).truncate());
    // The name, and beside it the way to have it made: high on the card, where a short
    // window still shows it.
    let mut head = row().center_y().gap(6.0).min_h(32.0).child(
        kit::caption(expert.name, 15.0, 650.0, INK)
            .grow(1.0)
            .min_w(0.0)
            .truncate(),
    );
    if let Some(update) = asking(s, expert) {
        let (title, help) = match update {
            false => (
                "Create",
                format!(
                    "{} reads what was said and builds a {name} from it. What was said goes to the model.",
                    expert.who()
                ),
            ),
            true => (
                "Update",
                format!(
                    "{} brings the {name} up to date with the conversation. What was said since goes to the model.",
                    expert.who()
                ),
            ),
        };
        let key = format!("build-{}", expert.artifact);
        head = head.child(
            kit::tool(Some(Icon::Spark), title, &key, move |s| s.build(expert))
                .fill(kit::tint(ink, 0.13))
                .help(help),
        );
    } else if made {
        let key = format!("open-{}", expert.artifact);
        head = head.child(
            kit::tool(None, "Open", &key, move |s| s.open_artifact(expert))
                .fill(kit::tint(ink, 0.13))
                .help(format!("Read the {name}")),
        );
    }
    let about = col()
        .gap(3.0)
        .child(
            label(expert.says, 12.5, MUTED)
                .wrap()
                .max_lines(3)
                .min_h(48.0),
        )
        .child(kit::caption(views.join(" · "), 11.0, 500.0, ink).truncate());
    let card = kit::card(col().key(format!("make-{}", expert.artifact)))
        .w(wide)
        .gap(6.0)
        .padding(12.0);
    let mut card = match short {
        true => card.child(head).child(drawing),
        false => card.child(drawing).child(head),
    };
    card = card.child(about).child(foot);
    if made {
        // What is made is read by pressing anywhere on its card.
        card = card
            .role("button")
            .label(format!("Open the {name}"))
            .focusable(true)
            .hover(kit::tint(ink, 0.04))
            .on_press(move |s: &mut State| s.open_artifact(expert));
    }
    card
}

/// Every expert, in the place the map has on screen.
pub(in crate::ui) fn view(s: &State) -> El {
    let session = &s.projection.session;
    let thoughts = session.thoughts.len() + session.parked.len();
    let mut reads = format!("the whole conversation ({})", count(thoughts, "thought"));
    if let Some(library) = s.library.as_deref().filter(|held| !held.notes().is_empty()) {
        reads = format!("{reads} and your {}", count(library.notes().len(), "note"));
    }
    let mut about = format!(
        "Each expert reads {reads}, builds one of these from it, asks about what nobody said, and checks its own work. Nothing is sent to a model until you choose."
    );
    if !s.can_build() {
        about.push_str(" Building needs OpenRouter and a session that can be written to.");
    }
    // The page as it was last laid out. Before it has been, a column to read in.
    let size = rune::memo::layout_size("catalogue-page");
    let width = size.map_or(MEASURE, |size| size[0] - 24.0);
    let columns = ((width + GUTTER) / (CARD + GUTTER)).floor().clamp(1.0, 5.0);
    // A page that cannot show every card whole cuts a row off: its cards lead with their
    // names, so the row it cuts still says what it offers.
    let rows = (expert::ALL.len() as f32 / columns).ceil();
    let whole = HEAD + rows * (TALL + GUTTER) - GUTTER;
    let short = size.is_some_and(|size| size[1] < whole);
    let wide = ((width - GUTTER * (columns - 1.0)) / columns).floor();
    let mut cards = row()
        .key("catalogue-cards")
        .flex_wrap()
        .items_start()
        .gaps(GUTTER, GUTTER)
        .mt(14.0)
        .ml(8.0);
    for (index, &expert) in expert::ALL.iter().enumerate() {
        let ink = TONES[index % TONES.len()];
        cards = cards.child(card(s, expert, ink, wide, short));
    }
    let page = col()
        .key("catalogue-page")
        .grow(1.0)
        .min_h(0.0)
        .gap(2.0)
        .px(4.0)
        .pb(24.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(kit::eyebrow("MAKE", GREEN).pl(12.0))
        .child(reading("What should this conversation become?", 21.0, INK).pl(12.0))
        .child(
            reading(about, 12.5, MUTED)
                .key("catalogue-about")
                .max_w(MEASURE)
                .pl(12.0)
                .mt(2.0),
        )
        .child(cards);
    let mut bar = row().center_y().gap(6.0).min_h(40.0);
    if let Some(tabs) = switcher(s) {
        bar = bar.child(tabs);
    }
    kit::stage(col().key("catalogue"))
        .w(0.0)
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .padding(INSET)
        .gap(10.0)
        .child(bar)
        .child(page)
}
