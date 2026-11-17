//! The views that pin what an expert built as cards: on a board of named cells, in lanes,
//! along a fishbone, in the rows and columns of a matrix. And the one that sets it as a
//! document. Each is drawn from what
//! [`tacit::output`] lays out, by code that knows a family of layout and no expert.
use super::*;
use tacit::expert::Cell;
use tacit::output::{Board, Fishbone, Head, Lanes, Matrix, Tile};

/// The inks of a view's parts, in the order its expert binds them: the first cell of a board,
/// the first kind of card in a lane and the first bone of a fishbone are green, the second
/// red, and so on round.
const PARTS: [Color; 7] = [GREEN, RED, BLUE, GOLD, VIOLET, TEAL, MUTED];
/// The widest these views are drawn.
const WIDE: f32 = 1240.0;
/// The narrowest a cell of a board stands beside another, a lane beside a lane and a bone
/// beside a bone. A page with less room than that lists them under one another.
const NARROW: f32 = 156.0;
/// How tall a cause of a fishbone stands, and how far it is to the next.
const PILL: f32 = 36.0;
const RUNG: f32 = PILL + 6.0;
/// How tall the name of a bone stands.
const CHIP: f32 = 34.0;
/// How tall a card of a matrix stands, how far it is to the next, and how far the first
/// stands in from the edge of its row. Its cards are of one size, so that a thread knows
/// where its ends are.
const TAG: f32 = 62.0;
const RUN: f32 = 8.0;
const EDGE: f32 = 10.0;
/// The street between two columns of a matrix, where its threads run.
const ALLEY: f32 = 22.0;
/// How tall the line stands that says what the cards of a cell come to.
const SUM: f32 = 18.0;
/// The narrowest a column of a matrix is drawn. A page with less room lists its cells.
const SLIM: f32 = 112.0;

/// How wide a view is drawn: the page, less the margin it stands in from on either side.
fn room(page: &Page) -> f32 {
    (page.width - 16.0).clamp(280.0, WIDE)
}
fn part(at: usize) -> Color {
    PARTS[at % PARTS.len()]
}

/// A node as a card to press: what it says and what is known of it, and once it is picked
/// the words it rests on. `named` says its kind too, where its place does not.
fn card(page: &Page, node: &Node, ink: Color, named: bool) -> El {
    let picked = page.picked == Some(node.id.as_str());
    let id = node.id.clone();
    let shell = col().gap(3.0).px(11.0).py(8.0);
    let mut card = kit::leaf(shell, ink, if picked { 1.0 } else { 0.0 })
        .key(format!("node-{}", node.id))
        .role("button")
        .label(node.label.as_str())
        .focusable(true)
        .on_press(move |s: &mut State| s.pick(&id));
    if named {
        card = card.child(kit::eyebrow(titled(&node.kind).to_uppercase(), ink));
    }
    card = card.child(
        text(&node.label)
            .font(TextStyle::new(13.0, 600.0))
            .color(INK)
            .wrap(),
    );
    let facts = facts(page, node);
    if !facts.is_empty() {
        card = card.child(label(facts.join(" · "), 12.0, INK));
    }
    if !node.body.is_empty() {
        // A card keeps to a few lines until it is picked.
        let body = label(&node.body, 12.0, MUTED);
        card = card.child(if picked { body } else { body.max_lines(3) });
    }
    for line in linked(page.artifact, node) {
        card = card.child(label(line, 11.5, BLUE));
    }
    let marks = marks(page, node);
    if !marks.is_empty() {
        card = card.child(row().gap(8.0).flex_wrap().children(marks));
    }
    if picked {
        card = card.child(sources(page, node));
    }
    card
}

/// Cards under a name, on paper dyed with one ink.
fn panel(key: String, title: &str, ink: Color, cards: Vec<El>) -> El {
    let head = row()
        .center_y()
        .gap(8.0)
        .child(
            text(title.to_uppercase())
                .font(TextStyle::new(10.5, 700.0).tracking(0.8))
                .color(ink)
                .wrap()
                .grow(1.0)
                .min_w(0.0),
        )
        .child(kit::caption(cards.len().to_string(), 11.0, 600.0, ink));
    let mut panel = kit::bough(col().key(key).gap(6.0).padding(10.0), ink).child(head);
    if cards.is_empty() {
        panel = panel.child(label("Nothing was said.", 12.0, MUTED));
    }
    panel.children(cards)
}

/// How many cells a cut board stands side by side at its widest.
fn across(tile: &Tile) -> usize {
    let wide = |(_, tile): &(u8, Tile)| across(tile);
    match tile {
        Tile::Cell(_) => 1,
        Tile::Row(row) => row.iter().map(wide).sum(),
        Tile::Column(column) => column.iter().map(wide).max().unwrap_or(1),
    }
}
/// A cut board as boxes in boxes: a row shares its width out, and a column that stands in a
/// row (`stretched`) shares out the height the row gives it.
fn tiled(tile: &Tile, cell: &dyn Fn(usize) -> El, stretched: bool) -> El {
    match tile {
        Tile::Cell(at) => cell(*at),
        Tile::Row(parts) => {
            let share = |(share, tile): &(u8, Tile)| {
                let piece = tiled(tile, cell, true);
                piece.w(0.0).grow(f32::from(*share)).min_w(0.0)
            };
            row()
                .items_stretch()
                .gap(GUTTER)
                .children(parts.iter().map(share))
        }
        Tile::Column(parts) => {
            let share = |(share, tile): &(u8, Tile)| {
                let piece = tiled(tile, cell, false);
                match stretched {
                    true => piece.grow(f32::from(*share)),
                    false => piece,
                }
            };
            col().gap(GUTTER).children(parts.iter().map(share))
        }
    }
}

/// The artifact as a board: each cell of the grid holds the nodes of its kinds as cards.
pub(super) fn board(page: &Page, board: &Board, sheet: El) -> El {
    let cell = |at: usize| {
        let (cell, nodes): &(&Cell, Vec<&Node>) = &board.cells[at];
        let (ink, named) = (part(at), cell.kinds.len() > 1);
        let cards = nodes.iter().map(|node| card(page, node, ink, named));
        panel(format!("cell-{at}"), cell.title, ink, cards.collect())
    };
    let width = room(page);
    let laid = match &board.tile {
        Some(tile) if width / across(tile) as f32 >= NARROW => tiled(tile, &cell, false),
        // A page too narrow for the grid reads the cells one after another.
        _ => col().gap(GUTTER).children((0..board.cells.len()).map(cell)),
    };
    sheet.child(laid.key("board").w(width).mt(10.0).ml(8.0))
}

/// The artifact in lanes: a lane for each node of the lane kinds, holding the cards under it.
pub(super) fn lanes(page: &Page, lanes: &Lanes, kinds: &[&str], mut sheet: El) -> El {
    if lanes.lanes.is_empty() && lanes.loose.is_empty() && lanes.over.is_empty() {
        return sheet.child(nothing("lanes-empty"));
    }
    let ink = |node: &Node| {
        let at = kinds.iter().position(|kind| *kind == node.kind);
        part(at.unwrap_or(0))
    };
    let named = kinds.len() > 1;
    let width = room(page);
    // Lanes stand side by side while each has room to be read in, and wrap below when not.
    let count = lanes.lanes.len().max(1) as f32;
    let wide = ((width - (count - 1.0) * GUTTER) / count).clamp(230.0_f32.min(width), 420.0);
    // What the lanes are of stands over them: the first as wide as it reads, the rest beside
    // one another.
    if !lanes.over.is_empty() {
        let mut over = row()
            .key("lanes-over")
            .w(width)
            .flex_wrap()
            .items_start()
            .gaps(8.0, 8.0)
            .mt(10.0)
            .ml(8.0);
        for held in &lanes.over {
            over = over.child(card(page, held, hue(page.expert, &held.kind), true).max_w(wide));
        }
        sheet = sheet.child(over);
    }
    let mut laid = row()
        .key("lanes")
        .w(width)
        .flex_wrap()
        .items_start()
        .gaps(GUTTER, GUTTER)
        .mt(10.0)
        .ml(8.0);
    for lane in &lanes.lanes {
        let mut column = col()
            .key(format!("lane-{}", lane.head.id))
            .w(wide)
            .gap(6.0)
            .padding(8.0)
            .radius(18.0)
            .fill(kit::wash(0.9))
            .child(card(page, lane.head, INK, false).fill(kit::tint(INK, 0.07)));
        if lane.cards.is_empty() {
            column = column.child(label("Nothing was said for it.", 12.0, MUTED).px(6.0));
        }
        for held in &lane.cards {
            column = column.child(card(page, held, ink(held), named));
        }
        laid = laid.child(column);
    }
    sheet = sheet.child(laid);
    if !lanes.loose.is_empty() {
        sheet = sheet.child(heading("IN NO LANE"));
        for held in &lanes.loose {
            sheet = sheet.child(node(page, 0, held, None));
        }
    }
    sheet
}

/// The fishbone drawn: the effect at the head, the spine running into it, a bone for each
/// family slanting toward the head, and the causes along their bone.
fn skeleton(page: &Page, fish: &Fishbone, width: f32) -> El {
    let slots = fish.bones.len().div_ceil(2).max(1);
    let head_w = (width * 0.24).clamp(120.0, 230.0);
    let spine = width - head_w - 10.0;
    let slot = spine / slots as f32;
    // The bones above the spine are the first, the third and so on; the rest hang below.
    let rows = |below: bool| {
        let side = fish.bones.iter().skip(usize::from(below)).step_by(2);
        side.map(|bone| bone.causes.len()).max()
    };
    let side = |rows: Option<usize>| match rows {
        Some(rows) => CHIP + 8.0 + rows as f32 * RUNG + 6.0,
        None => 0.0,
    };
    let head_h = 84.0_f32;
    let (above, below) = (side(rows(false)), side(rows(true)));
    let mid = above.max(head_h / 2.0);
    let tall = mid + below.max(head_h / 2.0);

    let mut lines = Shape::new();
    let mut parts = vec![];
    // The spine, with a tail fin where it begins.
    let tail = vec![[0.0, mid - 9.0], [0.0, mid + 9.0], [13.0, mid]];
    lines = lines
        .stroke(vec![[6.0, mid], [spine + 10.0, mid]], 3.0, MUTED)
        .fill(tail, MUTED);
    for (at, bone) in fish.bones.iter().enumerate() {
        let (ink, down) = (part(at), at % 2 == 1);
        let left = (at / 2) as f32 * slot;
        let slant = (slot * 0.26).min(64.0);
        // The bone runs from under its name to the spine, a slant nearer the head.
        let chip = if down {
            mid + below - CHIP
        } else {
            mid - above
        };
        let outer = [left + 26.0, if down { chip } else { chip + CHIP }];
        let joint = [left + 26.0 + slant, mid];
        lines = lines.stroke(vec![outer, joint], 2.0, ink);
        let along =
            |y: f32| outer[0] + (joint[0] - outer[0]) * (y - outer[1]) / (joint[1] - outer[1]);
        let id = bone.head.id.clone();
        let name = kit::chip(bone.head.label.as_str(), ink, slot - 14.0)
            .key(format!("row-{}", bone.head.id))
            .role("button")
            .label(bone.head.label.as_str())
            .focusable(true)
            .on_press(move |s: &mut State| s.pick(&id));
        parts.push(name.absolute(left + 4.0, chip));
        for (rung, (deep, cause)) in bone.causes.iter().enumerate() {
            let step = 8.0 + rung as f32 * RUNG;
            let top = match down {
                true => chip - step - PILL,
                false => chip + CHIP + step,
            };
            let level = top + PILL / 2.0;
            // A cause behind a cause stands in from it.
            let from = along(level) + 12.0 + (*deep).min(3) as f32 * 12.0;
            let wide = (left + slot - 8.0 - from).max(40.0);
            lines = lines.stroke(vec![[along(level), level], [from, level]], 1.25, ink);
            let picked = page.picked == Some(cause.id.as_str());
            // As wide as its pill and no wider, so a long cause takes a second line.
            let says = text(cause.label.as_str())
                .font(TextStyle::new(11.5, 500.0))
                .color(INK)
                .w(wide - 18.0)
                .max_lines(2)
                .wrap()
                .help_when_truncated(cause.label.as_str());
            let shell = row().size(wide, PILL).px(9.0).center_y();
            let pill = entry(format!("row-{}", cause.id), cause, shell).child(says);
            let pill = kit::leaf(pill, ink, if picked { 1.0 } else { 0.0 });
            parts.push(pill.absolute(from, top));
        }
    }
    // The effect, where every bone leads.
    let ink = RED;
    let says = fish
        .head
        .map_or("What went wrong?", |head| head.label.as_str());
    let mut head = col()
        .size(head_w, head_h)
        .px(12.0)
        .gap(2.0)
        .justify_center()
        .radius(16.0)
        .fill(ink)
        .shadow(6.0, 18.0, ink.alpha(0.25))
        .child(
            text(says)
                .font(TextStyle::new(13.0, 600.0))
                .color(WHITE)
                .max_lines(4)
                .wrap()
                .help_when_truncated(says),
        );
    if let Some(node) = fish.head {
        let id = node.id.clone();
        head = head
            .key(format!("row-{}", node.id))
            .role("button")
            .label(says)
            .focusable(true)
            .on_press(move |s: &mut State| s.pick(&id));
    }
    parts.push(head.absolute(spine + 10.0, mid - head_h / 2.0));
    let lines = canvas(lines)
        .key("fishbone-bones")
        .size(width, tall)
        .absolute(0.0, 0.0)
        .inert();
    col()
        .key("fishbone")
        .size(width, tall)
        .mt(14.0)
        .ml(8.0)
        .child(lines)
        .children(parts)
}

/// The artifact as a fishbone. Under the drawing it reads the part that is picked, and lists
/// the causes that sit on no bone.
pub(super) fn fishbone(page: &Page, fish: &Fishbone, mut sheet: El) -> El {
    if fish.head.is_none() && fish.bones.is_empty() && fish.loose.is_empty() {
        return sheet.child(nothing("fishbone-empty"));
    }
    let width = room(page);
    let slots = fish.bones.len().div_ceil(2).max(1) as f32;
    let room = (width - (width * 0.24).clamp(120.0, 230.0) - 10.0) / slots;
    if !fish.bones.is_empty() && room >= NARROW + 30.0 {
        sheet = sheet.child(skeleton(page, fish, width));
        // A part of the drawing cannot grow, so what a picked one rests on is read under it.
        let heads = fish
            .head
            .into_iter()
            .chain(fish.bones.iter().map(|bone| bone.head));
        let causes = fish.bones.iter().flat_map(|bone| &bone.causes);
        let mut drawn = heads.chain(causes.map(|(_, cause)| *cause));
        if let Some(picked) = drawn.find(|node| page.picked == Some(node.id.as_str())) {
            sheet = sheet.child(node(page, 0, picked, None).mt(10.0));
        }
    } else {
        // A page too narrow for the drawing reads the bones one after another.
        let mut bones = col().key("fishbone").w(width).gap(GUTTER).mt(10.0).ml(8.0);
        if let Some(head) = fish.head {
            bones = bones.child(card(page, head, RED, true));
        }
        for (at, bone) in fish.bones.iter().enumerate() {
            let ink = part(at);
            let cause = |(deep, cause): &(usize, &Node)| {
                card(page, cause, ink, false).ml((*deep).min(3) as f32 * 14.0)
            };
            let cards = bone.causes.iter().map(cause).collect();
            bones = bones.child(panel(
                format!("bone-{}", bone.head.id),
                &bone.head.label,
                ink,
                cards,
            ));
        }
        sheet = sheet.child(bones);
    }
    if !fish.loose.is_empty() {
        sheet = sheet.child(heading("ON NO BONE"));
        for (deep, cause) in &fish.loose {
            sheet = sheet.child(node(page, *deep, cause, None));
        }
    }
    sheet
}

/// A card of a matrix: what it says in two lines at most, and under that what is known of it
/// and the first thing there is to remark on.
fn tag(page: &Page, node: &Node, wide: f32) -> El {
    let picked = page.picked == Some(node.id.as_str());
    let ink = hue(page.expert, &node.kind);
    let id = node.id.clone();
    let mut known = row().gap(6.0).child(
        kit::caption(facts(page, node).join(" · "), 11.0, 500.0, MUTED)
            .truncate()
            .grow(1.0)
            .min_w(0.0),
    );
    if let Some((remark, ink)) = remarks(page, node).into_iter().next() {
        known = known.child(kit::caption(remark, 11.0, 600.0, ink));
    }
    let shell = col().size(wide, TAG).gap(2.0).px(10.0).py(6.0);
    kit::leaf(shell, ink, if picked { 1.0 } else { 0.0 })
        .key(format!("node-{}", node.id))
        .role("button")
        .label(node.label.as_str())
        .focusable(true)
        .on_press(move |s: &mut State| s.pick(&id))
        .child(
            text(&node.label)
                .font(TextStyle::new(12.5, 600.0))
                .color(INK)
                .wrap()
                .max_lines(2)
                .grow(1.0),
        )
        .child(known)
}

/// What heads a row or a column of a matrix: a node as `named` draws it, or a word, which is
/// its name alone and nothing to press.
fn headed(page: &Page, key: String, head: Head, shell: El, long: bool) -> El {
    let node = match head {
        Head::Node(node) => node,
        Head::Word(_) => {
            let name = head.name();
            let name = text(&name)
                .font(TextStyle::new(13.0, 600.0))
                .color(INK)
                .wrap()
                .max_lines(if long { 3 } else { 2 })
                .help_when_truncated(name.as_str());
            return shell.key(key).child(name);
        }
    };
    named(page, key, node, shell, long)
}
/// What names a row or a column of a matrix: what it is called, and what is known of it, a
/// fact to a line where `long` is not set and to two lines where it is.
fn named(page: &Page, key: String, node: &Node, shell: El, long: bool) -> El {
    let name = text(&node.label)
        .font(TextStyle::new(13.0, 600.0))
        .color(INK)
        .wrap()
        .max_lines(if long { 3 } else { 2 })
        .help_when_truncated(node.label.as_str());
    let mut head = entry(key, node, shell.gap(1.0)).child(name);
    for fact in facts(page, node) {
        let line = kit::caption(fact.as_str(), 11.0, 500.0, MUTED);
        head = head.child(match long {
            true => line.wrap().max_lines(2).help_when_truncated(fact),
            false => line.truncate(),
        });
    }
    if let Some((remark, ink)) = remarks(page, node).into_iter().next() {
        head = head.child(kit::caption(remark, 11.0, 600.0, ink));
    }
    match page.picked == Some(node.id.as_str()) {
        true => head.fill(kit::wash(1.4)),
        false => head,
    }
}

/// How tall the name of a row wants to stand in a column `wide`: its name in three lines at
/// most and each fact in two, guessed from how many letters a line holds. A row whose cards
/// stand lower than that is drawn that tall, so that a row named by a sentence reads whole.
fn stands(page: &Page, head: Head, wide: f32) -> f32 {
    let lines = |letters: usize, each: f32, most: usize| {
        let held = ((wide - 20.0) / each).max(1.0);
        ((letters as f32 / held).ceil() as usize).clamp(1, most) as f32
    };
    // A word is a name alone.
    let node = match head {
        Head::Node(node) => node,
        Head::Word(_) => return lines(head.name().chars().count(), 7.6, 3) * 17.0,
    };
    let facts = facts(page, node);
    let known: f32 = facts
        .iter()
        .map(|fact| lines(fact.chars().count(), 6.2, 2))
        .sum();
    let remark = if remarks(page, node).is_empty() {
        0.0
    } else {
        15.0
    };
    lines(node.label.chars().count(), 7.6, 3) * 17.0 + known * 15.0 + remark
}

/// The matrix drawn: the columns named across the top, a band for each row with its name at
/// the left, the cards where the two meet, and over them the threads. A thread leaves the card
/// that is waited for and runs along the streets between columns, and over the card it comes
/// to, into the card that waits: so it crosses no card. `None` where there is no column to
/// draw, or the page is too narrow for them.
fn grid(page: &Page, matrix: &Matrix, width: f32) -> Option<El> {
    let load = matrix.grid.load;
    let count = matrix.columns.len();
    let labelled = matrix.rows.iter().any(|band| band.head.is_some());
    let names = match labelled {
        true => (width * 0.16).clamp(104.0, 176.0),
        false => 0.0,
    };
    let wide = (width - names - (count + 1) as f32 * ALLEY) / count.max(1) as f32;
    if count == 0 || wide < SLIM {
        return None;
    }
    let wide = wide.min(300.0);
    // Where a column begins, and the middle of the street before it.
    let left = |at: usize| names + ALLEY + at as f32 * (wide + ALLEY);
    let street = |at: usize| left(at) - ALLEY / 2.0;
    let across = left(count);
    let mut heads = row().pl(names + ALLEY).gap(ALLEY).items_end();
    for column in &matrix.columns {
        let shell = col().w(wide).px(10.0).py(6.0);
        let key = format!("column-{}", column.id());
        heads = heads.child(headed(page, key, *column, shell, false));
    }
    // A run of columns under one node is headed by it, over their own heads.
    let mut runs = row().pl(names + ALLEY).gap(ALLEY).items_end();
    for (head, long) in &matrix.groups {
        let span = *long as f32 * wide + (*long - 1) as f32 * ALLEY;
        runs = runs.child(match head {
            Some(head) => {
                let shell = col()
                    .w(span)
                    .px(10.0)
                    .py(6.0)
                    .radius(10.0)
                    .fill(kit::wash(0.6));
                named(page, format!("group-{}", head.id), head, shell, false)
            }
            None => el().w(span),
        });
    }
    let strip = if load.is_some() { SUM } else { 0.0 };
    let mut bands = el();
    // Where each card stands: its column, its corner, and the way that runs over it.
    let mut spots = BTreeMap::new();
    let mut top = 0.0;
    for band in &matrix.rows {
        let most = band.cells.iter().map(Vec::len).max().unwrap_or(0).max(1) as f32;
        let cards = strip + most * TAG + (most - 1.0) * RUN;
        let name = band.head.map_or(0.0, |head| stands(page, head, names));
        let high = 2.0 * EDGE + cards.max(name);
        let paper = el().size(across, high).radius(16.0).fill(kit::wash(0.9));
        bands = bands.child(paper.absolute(0.0, top));
        if let Some(head) = band.head {
            let shell = col().size(names, high).px(10.0).py(EDGE);
            let head = headed(page, format!("row-{}", head.id()), head, shell, true);
            bands = bands.child(head.absolute(0.0, top));
        } else if labelled {
            // Cards that are in no row have a band of their own, which says so.
            let none = match matrix.grid.rows.names() {
                [only] => format!("NO {}", words(only).to_uppercase()),
                _ => "NO ROW".to_owned(),
            };
            let none = kit::eyebrow(none, MUTED).key("row-none");
            bands = bands.child(none.absolute(10.0, top + EDGE + 2.0));
        }
        for (at, cell) in band.cells.iter().enumerate() {
            // What the cell comes to, in the other ink once it is more than its row allows. A
            // row that is no node allows nothing.
            let held = load.and_then(|(sums, _)| band.load(at, sums));
            let head = band.head.and_then(Head::node);
            if let (Some(held), Some((_, limit)), Some(head)) = (held, load, head) {
                let allowed = head.attrs.get(limit).and_then(|value| expert::count(value));
                let (says, ink) = match allowed {
                    Some(allowed) if held > allowed => (format!("{held} of {allowed}"), RED),
                    Some(allowed) => (format!("{held} of {allowed}"), MUTED),
                    None => (held.to_string(), MUTED),
                };
                let says = kit::caption(says, 11.0, 600.0, ink).key(format!(
                    "load-{}-{}",
                    head.id,
                    matrix.columns[at].id()
                ));
                bands = bands.child(says.absolute(left(at) + 10.0, top + EDGE));
            }
            for (slot, card) in cell.iter().enumerate() {
                let y = top + EDGE + strip + slot as f32 * (TAG + RUN);
                let over = match slot {
                    0 => top + EDGE / 2.0,
                    _ => y - RUN / 2.0,
                };
                spots.insert(card.id.as_str(), (at, [left(at), y], over));
                bands = bands.child(tag(page, card, wide).absolute(left(at), y));
            }
        }
        top += high + RUN;
    }
    let tall = (top - RUN).max(0.0);
    let mut threads = Shape::new();
    for (nth, thread) in matrix.threads.iter().enumerate() {
        let ends = (
            spots.get(thread.from.id.as_str()),
            spots.get(thread.to.id.as_str()),
        );
        let (Some(&(ready, a, _)), Some(&(lands, b, over))) = ends else {
            continue;
        };
        // Threads that share a street run side by side.
        let aside = (nth % 5) as f32 * 3.0 - 6.0;
        let (ay, by) = (a[1] + TAG / 2.0, b[1] + TAG / 2.0);
        // It leaves by the side that faces the card that waits, and comes in by the side that
        // faces back. Two cards of one column are joined round the street after it.
        let (from, out) = match lands >= ready {
            true => (a[0] + wide, street(ready + 1) + aside),
            false => (a[0], street(ready) + aside),
        };
        let (to, into, tip) = match lands > ready {
            true => (b[0], street(lands) + aside, -1.0),
            false => (b[0] + wide, street(lands + 1) + aside, 1.0),
        };
        let mut points = vec![[from, ay], [out, ay]];
        if (out - into).abs() > 0.5 {
            points.extend([[out, over], [into, over]]);
        }
        points.extend([[into, by], [to + tip * 4.0, by]]);
        // A thread into a card that comes before what it waits for says so.
        let ink = if thread.early { GOLD } else { MUTED };
        let head = vec![
            [to, by],
            [to + tip * 6.0, by - 3.5],
            [to + tip * 6.0, by + 3.5],
        ];
        threads = threads.stroke(points, 1.25, ink).fill(head, ink);
    }
    // The threads are only drawn: a press, the pointer and a reader of the screen pass
    // through them to the card.
    let threads = canvas(threads)
        .key("matrix-threads")
        .size(across, tall)
        .absolute(0.0, 0.0)
        .inert();
    let bands = bands.size(across, tall).child(threads);
    let mut drawn = col().key("matrix").w(across).gap(4.0);
    if !matrix.groups.is_empty() {
        drawn = drawn.child(runs);
    }
    Some(drawn.child(heads).child(bands))
}

/// The artifact as a matrix: a row for each node of its row kinds, a column for each of its
/// column kinds, and the cards where they meet. Under it, in words, what a thread in the other
/// ink means, the cards that are in no column, and the links it cannot draw.
pub(super) fn matrix(page: &Page, matrix: &Matrix, mut sheet: El) -> El {
    let held = || {
        matrix
            .rows
            .iter()
            .flat_map(|band| band.cells.iter().flatten())
    };
    if matrix.columns.is_empty() && matrix.loose.is_empty() {
        return sheet.child(nothing("matrix-empty"));
    }
    match grid(page, matrix, room(page)) {
        Some(grid) => sheet = sheet.child(grid.mt(10.0).ml(8.0)),
        // A page too narrow for the columns reads the cells one after another.
        None => {
            // Each column's run, where the columns are headed in runs.
            let runs = matrix.groups.iter();
            let over: Vec<Option<&Node>> =
                runs.flat_map(|(head, long)| vec![*head; *long]).collect();
            for band in &matrix.rows {
                for (column, cell) in matrix.columns.iter().zip(&band.cells) {
                    if cell.is_empty() {
                        continue;
                    }
                    // A page too narrow for the columns names the run before the column.
                    let at = matrix.columns.iter().position(|each| each == column);
                    let run = at.and_then(|at| over.get(at).copied().flatten());
                    let column = match run {
                        Some(run) => format!("{} · {}", run.label, column.name()),
                        None => column.name(),
                    };
                    let over = match band.head {
                        Some(head) => format!("{} · {column}", head.name()),
                        None => column,
                    };
                    sheet = sheet.child(heading(&over.to_uppercase()));
                    for card in cell {
                        sheet = sheet.child(node(page, 0, card, None));
                    }
                }
            }
        }
    }
    // What a thread in the other ink says, in words.
    let early = matrix.threads.iter().filter(|thread| thread.early);
    let early = early.map(|thread| {
        let (waits, waited) = (thread.to, thread.from);
        let link = words(matrix.grid.arrows.unwrap_or_default());
        let line = format!(
            "{} comes before {}, which it {link}",
            waits.label, waited.label
        );
        label(line, 12.5, GOLD)
            .key(format!("early-{}-{}", waits.id, waited.id))
            .max_w(MEASURE)
            .px(12.0)
            .py(2.0)
            .wrap_anywhere()
    });
    let early: Vec<El> = early.collect();
    if !early.is_empty() {
        sheet = sheet.child(col().mt(6.0).children(early));
    }
    // A card cannot grow, so what a picked one rests on is read under the matrix.
    let heads = matrix.rows.iter().filter_map(|band| band.head);
    let heads = heads.chain(matrix.columns.iter().copied());
    let runs = matrix.groups.iter().filter_map(|(head, _)| *head);
    let drawn = heads
        .filter_map(Head::node)
        .chain(runs)
        .chain(held().copied());
    for picked in drawn.filter(|node| page.picked == Some(node.id.as_str())) {
        sheet = sheet.child(node(page, 0, picked, None).mt(8.0));
    }
    // A link from a card that is listed here is said in its entry.
    let listed = |link: &&&Link| !matrix.loose.iter().any(|card| card.id == link.from);
    let slack: Vec<_> = matrix.slack.iter().filter(listed).collect();
    if matrix.loose.is_empty() && slack.is_empty() {
        return sheet;
    }
    let column = match matrix.grid.columns.names() {
        [only] => words(only).to_uppercase(),
        _ => "COLUMN".to_owned(),
    };
    sheet = sheet.child(heading(&format!("IN NO {column}")));
    for card in &matrix.loose {
        sheet = sheet.child(node(page, 0, card, None));
    }
    for link in slack {
        sheet = sheet.child(unjoined(page, link));
    }
    sheet
}

/// The artifact as a document: a heading to a node, as deep as it sits, with its text under
/// it, on a sheet of paper. Pressing a part shows the words it rests on.
pub(super) fn document(page: &Page, sheet: El) -> El {
    let mut paper = kit::card(col().key("document"))
        .max_w(MEASURE)
        .px(26.0)
        .py(22.0)
        .gap(2.0)
        .mt(10.0)
        .ml(8.0);
    for (depth, node) in page.artifact.outline() {
        let size = match depth {
            0 => 17.0,
            1 => 14.5,
            _ => 13.0,
        };
        let shell = col().gap(6.0).px(10.0).py(7.0);
        let mut part = entry(format!("node-{}", node.id), node, shell).child(
            text(&node.label)
                .font(TextStyle::new(size, 700.0))
                .color(INK)
                .wrap(),
        );
        let paragraphs = node.body.split("\n\n").map(str::trim);
        for paragraph in paragraphs.filter(|paragraph| !paragraph.is_empty()) {
            part = part.child(label(paragraph, 13.5, INK));
        }
        let facts = facts(page, node);
        if !facts.is_empty() {
            part = part.child(label(facts.join(" · "), 12.0, MUTED));
        }
        let marks = marks(page, node);
        if !marks.is_empty() {
            part = part.child(row().gap(8.0).flex_wrap().children(marks));
        }
        if page.picked == Some(node.id.as_str()) {
            part = part.child(sources(page, node));
        }
        paper = paper.child(part.mt(if depth == 0 { 6.0 } else { 0.0 }));
    }
    sheet.child(paper)
}
