//! Outputs: what a view draws and what an export prints. An output is code, written once
//! for a layout family and shared by every expert. An expert only names what of its
//! vocabulary fills one ([`crate::expert::Family`]).
//!
//! Each is a pure function of the artifact. No model is asked and nothing is changed. Any
//! valid structure is drawn, whatever method made it: what cannot be placed, such as a task
//! with no date, a date that cannot be read or a step that nothing is linked to, is listed
//! apart with the reason. Which view is showing is the app's state, not content.
//!
//! The app draws what these return (`ui::artifact`). The exports follow the families:
//! Markdown prints what reads as a page (the tree, a board, lanes, a document), CSV prints a
//! table, and what is placed by rows (a timeline, a graph, a matrix).
use crate::artifact::{Artifact, Link, Node, PARENT};
use crate::expert::{Axis, Cell, Expert, Family, Grid, View, count, day};
use crate::knowledge::Library;
use std::collections::{BTreeMap, BTreeSet};

/// A definition's name as a reader meets it: "depends_on" reads "depends on".
pub fn words(name: &str) -> String {
    name.replace('_', " ")
}
/// The same, opening a line: "Depends on".
pub fn titled(name: &str) -> String {
    let name = words(name);
    let mut letters = name.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => name,
    }
}

/// The nodes of some kinds, in reading order.
fn listed<'a>(artifact: &'a Artifact, kinds: &[&str]) -> Vec<&'a Node> {
    let read = artifact.outline().into_iter().map(|(_, node)| node);
    read.filter(|node| kinds.contains(&node.kind.as_str()))
        .collect()
}
fn under<'a>(artifact: &'a Artifact, node: &Node) -> Option<&'a Node> {
    node.parent.as_deref().and_then(|id| artifact.node(id))
}
/// What heads the columns that name a row: its kind too, where the rows are of several.
fn naming(kinds: &[&str]) -> Vec<String> {
    match kinds {
        [only] => vec![titled(only), "Under".into()],
        _ => vec!["Kind".into(), "Item".into(), "Under".into()],
    }
}
/// A row's name in those columns.
fn named(kinds: &[&str], node: &Node, under: Option<&Node>) -> Vec<String> {
    let under = under.map_or(String::new(), |under| under.label.clone());
    match kinds {
        [_] => vec![node.label.clone(), under],
        _ => vec![titled(&node.kind), node.label.clone(), under],
    }
}

/// A table: a row for each node of some kinds, an attribute to a column.
pub struct Table<'a> {
    /// The kinds its rows are of. With more than one, a row says which it is.
    pub kinds: &'a [&'a str],
    /// The attributes its columns hold.
    pub columns: &'a [&'a str],
    /// In reading order.
    pub rows: Vec<Row<'a>>,
}
pub struct Row<'a> {
    pub node: &'a Node,
    /// What it sits under.
    pub under: Option<&'a Node>,
    /// What it holds in each column, as it is written.
    pub values: Vec<Option<&'a str>>,
}
pub fn table<'a>(
    artifact: &'a Artifact,
    kinds: &'a [&'a str],
    columns: &'a [&'a str],
) -> Table<'a> {
    let row = |node: &'a Node| Row {
        node,
        under: under(artifact, node),
        values: columns
            .iter()
            .map(|name| node.attrs.get(*name).map(String::as_str))
            .collect(),
    };
    Table {
        kinds,
        columns,
        rows: listed(artifact, kinds).into_iter().map(row).collect(),
    }
}
impl Table<'_> {
    /// What heads each column where the table is printed.
    pub fn heads(&self) -> Vec<String> {
        let mut heads = naming(self.kinds);
        heads.extend(self.columns.iter().map(|name| titled(name)));
        heads
    }
    /// Its rows as they are printed, a field for each head.
    pub fn lines(&self) -> Vec<Vec<String>> {
        let line = |row: &Row| {
            let mut line = named(self.kinds, row.node, row.under);
            let values = row.values.iter();
            line.extend(values.map(|value| value.unwrap_or_default().to_owned()));
            line
        };
        self.rows.iter().map(line).collect()
    }
}

/// A timeline: the nodes of some kinds on an axis of days, and the links of one kind between
/// them as arrows.
pub struct Timeline<'a> {
    pub kinds: &'a [&'a str],
    /// The attributes that hold a row's first and last day.
    pub start: &'a str,
    pub end: &'a str,
    /// The kind of link drawn as an arrow.
    pub link: &'a str,
    /// Every node of those kinds in reading order, on the axis or apart from it.
    pub rows: Vec<Dated<'a>>,
    /// The links it draws: both ends are on the axis.
    pub arrows: Vec<Arrow>,
    /// The links of a row that it cannot draw, because an end is not on the axis.
    pub loose: Vec<&'a Link>,
}
pub struct Dated<'a> {
    pub node: &'a Node,
    pub place: Place<'a>,
}
/// Where a row is.
#[derive(Clone, Debug, PartialEq)]
pub enum Place<'a> {
    /// From its first day through its last.
    Bar(i64, i64),
    /// On the one day it names, and the attribute that names it.
    Mark(i64, &'a str),
    /// Not on the axis, and why.
    Apart(String),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Arrow {
    /// The row that is waited for and the row that waits, as `rows` numbers them.
    pub from: usize,
    pub to: usize,
    /// The row that waits begins before the one it waits for is over.
    pub early: bool,
}
impl Place<'_> {
    /// Its first and last day on the axis.
    pub fn days(&self) -> Option<(i64, i64)> {
        match self {
            Self::Bar(first, last) => Some((*first, *last)),
            Self::Mark(day, _) => Some((*day, *day)),
            Self::Apart(_) => None,
        }
    }
}
/// Where a node's days put it.
fn place<'a>(node: &Node, start: &'a str, end: &'a str) -> Place<'a> {
    let read = |name: &str| {
        let value = node.attrs.get(name);
        value.map(|value| day::of(value).ok_or(value))
    };
    let unread =
        |name: &str, value: &str| Place::Apart(format!("{} “{value}” is not a day", words(name)));
    match (read(start), read(end)) {
        (Some(Err(value)), _) => unread(start, value),
        (_, Some(Err(value))) => unread(end, value),
        (Some(Ok(first)), Some(Ok(last))) if first > last => Place::Apart(format!(
            "{} {} is after {} {}",
            words(start),
            day::short(first, None),
            words(end),
            day::short(last, None)
        )),
        (Some(Ok(first)), Some(Ok(last))) => Place::Bar(first, last),
        (Some(Ok(day)), None) => Place::Mark(day, start),
        (None, Some(Ok(day))) => Place::Mark(day, end),
        (None, None) => Place::Apart("No dates".into()),
    }
}
/// A link of the kind drawn runs from the node that waits to the one it waits for, and its
/// arrow points the way time does: from what is waited for to what waits.
pub fn timeline<'a>(
    artifact: &'a Artifact,
    kinds: &'a [&'a str],
    start: &'a str,
    end: &'a str,
    link: &'a str,
) -> Timeline<'a> {
    let dated = |node: &'a Node| Dated {
        node,
        place: place(node, start, end),
    };
    let rows: Vec<Dated> = listed(artifact, kinds).into_iter().map(dated).collect();
    let at: BTreeMap<&str, usize> = rows
        .iter()
        .map(|row| row.node.id.as_str())
        .zip(0..)
        .collect();
    let (mut arrows, mut loose) = (vec![], vec![]);
    for link in artifact.links.iter().filter(|each| each.kind == link) {
        let row = |id: &String| at.get(id.as_str()).copied();
        let (waits, waited) = (row(&link.from), row(&link.to));
        // A link between two nodes that are no rows here is not this view's to show.
        if waits.is_none() && waited.is_none() {
            continue;
        }
        let days = |row: Option<usize>| row.and_then(|row| Some((row, rows[row].place.days()?)));
        match (days(waits), days(waited)) {
            (Some((to, (begins, _))), Some((from, (_, over)))) => arrows.push(Arrow {
                from,
                to,
                early: begins < over,
            }),
            _ => loose.push(link),
        }
    }
    Timeline {
        kinds,
        start,
        end,
        link,
        rows,
        arrows,
        loose,
    }
}
impl Timeline<'_> {
    /// The first and the last day anything is placed on.
    pub fn span(&self) -> Option<(i64, i64)> {
        let days = self.rows.iter().filter_map(|row| row.place.days());
        days.reduce(|(first, last), (from, to)| (first.min(from), last.max(to)))
    }
    /// What heads each column where the timeline is printed.
    pub fn heads(&self) -> Vec<String> {
        let mut heads = naming(self.kinds);
        heads.extend([self.start, self.end, self.link].map(titled));
        heads
    }
    /// Its rows as they are printed, placed or not: the days as they are written, and what
    /// each row is linked to.
    pub fn lines(&self, artifact: &Artifact) -> Vec<Vec<String>> {
        let line = |row: &Dated| {
            let node = row.node;
            let held = |name: &str| node.attrs.get(name).cloned().unwrap_or_default();
            let links = artifact.links.iter();
            let linked = links.filter(|link| link.kind == self.link && link.from == node.id);
            let linked: Vec<&str> = linked
                .map(|link| artifact.node(&link.to).map_or(&link.to, |to| &to.label))
                .map(String::as_str)
                .collect();
            let mut line = named(self.kinds, node, under(artifact, node));
            line.extend([held(self.start), held(self.end), linked.join("; ")]);
            line
        };
        self.rows.iter().map(line).collect()
    }
}

/// A line across the axis: the day it stands at the start of, and how it reads.
#[derive(Clone, Debug, PartialEq)]
pub struct Tick {
    pub day: i64,
    pub label: String,
}
/// The lines of an axis that runs from one day through another: days, weeks, months,
/// quarters or years, the finest of them that gives at most `most` lines. A week begins on
/// its Monday.
pub fn ticks(first: i64, last: i64, most: usize) -> Vec<Tick> {
    if last < first || most == 0 {
        return vec![];
    }
    let most = most as i64;
    let dated = |day: i64| Tick {
        day,
        label: day::short(day, Some(day::date(day).0)),
    };
    if last - first < most {
        return (first..=last).map(dated).collect();
    }
    // An axis shorter than a week may hold no Monday. It is named by its first day.
    let lone = || vec![dated(first)];
    let monday = first + (4 - first).rem_euclid(7);
    if (last - monday).div_euclid(7) < most {
        let weeks: Vec<Tick> = (monday..=last).step_by(7).map(dated).collect();
        return if weeks.is_empty() { lone() } else { weeks };
    }
    // Months are counted from the year 0, so every step stands on a January.
    let count = |day: i64| {
        let (year, month, _) = day::date(day);
        year * 12 + month - 1
    };
    let begins = |month: i64| day::first(month.div_euclid(12), month.rem_euclid(12) + 1);
    let (from, to) = (count(first), count(last));
    let from = from + i64::from(begins(from) < first);
    let years = [1, 2, 5, 10, 20, 50, 100, 200, 500, 1000, 2000, 5000, 10_000];
    let steps = [1, 3].into_iter().chain(years.map(|years| years * 12));
    for step in steps {
        let from = from + (-from).rem_euclid(step);
        if from > to {
            return lone();
        }
        if (to - from) / step >= most {
            continue;
        }
        let tick = |month: i64| {
            let (year, name) = (month.div_euclid(12), day::month(month.rem_euclid(12) + 1));
            let label = match step {
                12.. => format!("{year}"),
                // The year is said where the axis begins and where a year does.
                _ if month == from || month.rem_euclid(12) == 0 => format!("{name} {year}"),
                _ => name.to_owned(),
            };
            Tick {
                day: begins(month),
                label,
            }
        };
        return (from..=to).step_by(step as usize).map(tick).collect();
    }
    lone()
}

/// A graph: the nodes of some kinds as boxes in ranks, and the links of one kind between them
/// as arrows. An arrow runs down from a box to what follows it, and one that closes a loop
/// runs back up.
pub struct Graph<'a> {
    pub kinds: &'a [&'a str],
    /// The kind of link drawn as an arrow.
    pub link: &'a str,
    /// Every node of those kinds that an arrow touches, in reading order.
    pub boxes: Vec<Boxed<'a>>,
    /// The links it draws: both ends are boxes.
    pub arrows: Vec<Flow<'a>>,
    /// How many places each rank holds from the top down: its boxes, and the arrows that pass
    /// through it on their way further down.
    pub ranks: Vec<usize>,
    /// The nodes of those kinds that no such link joins to another.
    pub apart: Vec<&'a Node>,
    /// The links of a box that it cannot draw, because the other end is not one.
    pub loose: Vec<&'a Link>,
}
pub struct Boxed<'a> {
    pub node: &'a Node,
    /// The rank it stands in, and its place in that rank from the left.
    pub rank: usize,
    pub slot: usize,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Flow<'a> {
    /// The box it leaves and the box it leads to, as `boxes` numbers them.
    pub from: usize,
    pub to: usize,
    /// What the link says of itself: at a fork, the answer it is the way on for.
    pub label: &'a str,
    /// Its place in each rank it passes on the way down. One that runs back passes none.
    pub through: Vec<usize>,
    /// It leads back up, to a box the way down has already passed.
    pub back: bool,
}
/// A link of the kind drawn runs from a node to what follows it. A box stands one rank below
/// the lowest box that leads to it, so every arrow runs down, but for the one that closes a
/// loop. Within a rank, a box stands under what leads to it. Of those that tie for a place,
/// one at the end of an arrow back stands last, on the side that arrow runs round.
///
/// Where the link is [`PARENT`], it draws a tree: each box is led to by the nearest box above
/// the one it sits under, and the artifact needs no link at all.
pub fn graph<'a>(artifact: &'a Artifact, kinds: &'a [&'a str], link: &'a str) -> Graph<'a> {
    let nodes = listed(artifact, kinds);
    let at: BTreeMap<&str, usize> = nodes.iter().map(|node| node.id.as_str()).zip(0..).collect();
    let (mut edges, mut loose) = (vec![], vec![]);
    for (from, to, label, link) in leads(artifact, kinds, link) {
        let node = |id: &str| at.get(id).copied();
        match (node(from), node(to), link) {
            (Some(from), Some(to), _) => edges.push((from, to, label)),
            // A link between two nodes that are no boxes here is not this view's to show.
            (None, None, _) => {}
            (_, _, Some(link)) => loose.push(link),
            (_, _, None) => {}
        }
    }
    let count = nodes.len();
    let (mut out, mut led) = (vec![vec![]; count], vec![false; count]);
    for (edge, (from, to, _)) in edges.iter().enumerate() {
        out[*from].push(edge);
        led[*to] = true;
    }
    let joined = |at: &usize| led[*at] || !out[*at].is_empty();

    // The way down is walked from each box nothing leads to, then from whatever is left. A
    // link to a box the walk is still within closes a loop: that arrow runs back.
    let (mut seen, mut done) = (vec![false; count], vec![false; count]);
    let (mut back, mut walked) = (vec![false; edges.len()], vec![]);
    let begun = (0..count).filter(|at| !led[*at]);
    for start in begun.chain(0..count).filter(joined) {
        if std::mem::replace(&mut seen[start], true) {
            continue;
        }
        let mut walk = vec![(start, 0)];
        while let Some((at, next)) = walk.last_mut() {
            let at = *at;
            let Some(&edge) = out[at].get(*next) else {
                done[at] = true;
                walked.push(at);
                walk.pop();
                continue;
            };
            *next += 1;
            let to = edges[edge].1;
            match seen[to] {
                true => back[edge] = !done[to],
                false => {
                    seen[to] = true;
                    walk.push((to, 0));
                }
            }
        }
    }
    // Last walked, first placed: every box that leads down to another is placed before it.
    let mut rank = vec![0; count];
    for &at in walked.iter().rev() {
        for &edge in out[at].iter().filter(|edge| !back[**edge]) {
            let to = edges[edge].1;
            rank[to] = rank[to].max(rank[at] + 1);
        }
    }

    // Rank by rank, each box and each arrow passing through takes its place by the mean place
    // of what leads to it from the rank above, and keeps reading order where that is the same.
    // But a box at either end of an arrow back stands last of those it ties with, after any
    // arrow that passes: an arrow back runs round the far side, and from a box that stands
    // there it crosses no arrow of the others.
    let turning = |edge: usize| back[edge].then_some([edges[edge].0, edges[edge].1]);
    let turns: BTreeSet<usize> = (0..edges.len()).filter_map(turning).flatten().collect();
    let (mut slot, mut through) = (vec![0; count], vec![vec![]; edges.len()]);
    let mut ranks = vec![];
    let ranked = (0..count).filter(joined).map(|at| rank[at] + 1);
    for level in 0..ranked.max().unwrap_or(0) {
        // An arrow's place in the rank above: the box it leaves, or its own place there.
        let above = |edge: usize| match rank[edges[edge].0] + 1 == level {
            true => slot[edges[edge].0],
            false => through[edge][level - rank[edges[edge].0] - 2],
        };
        let down = || (0..edges.len()).filter(|edge| !back[*edge]);
        let boxes = (0..count).filter(|at| joined(at) && rank[*at] == level);
        let boxes = boxes.map(|at| {
            let into: Vec<usize> = down().filter(|edge| edges[*edge].1 == at).collect();
            let places: usize = into.iter().map(|edge| above(*edge)).sum();
            (places, into.len(), Some(at), 0, turns.contains(&at))
        });
        let passes = |edge: &usize| {
            let (from, to, _) = edges[*edge];
            rank[from] < level && level < rank[to]
        };
        let passing = down().filter(passes);
        let passing = passing.map(|edge| (above(edge), 1, None, edge, false));
        let mut places: Vec<_> = boxes.chain(passing).collect();
        places.sort_by(|a, b| (a.0 * b.1).cmp(&(b.0 * a.1)).then(a.4.cmp(&b.4)));
        for (place, (_, _, boxed, edge, _)) in places.iter().enumerate() {
            match boxed {
                Some(at) => slot[*at] = place,
                None => through[*edge].push(place),
            }
        }
        ranks.push(places.len());
    }

    let mut number = vec![0; count];
    let (mut boxes, mut apart) = (vec![], vec![]);
    for (at, node) in nodes.into_iter().enumerate() {
        if !joined(&at) {
            apart.push(node);
            continue;
        }
        number[at] = boxes.len();
        boxes.push(Boxed {
            node,
            rank: rank[at],
            slot: slot[at],
        });
    }
    let flows = edges.iter().zip(through).zip(back);
    let arrows = flows.map(|(((from, to, label), through), back)| Flow {
        from: number[*from],
        to: number[*to],
        label,
        through,
        back,
    });
    Graph {
        kinds,
        link,
        arrows: arrows.collect(),
        boxes,
        ranks,
        apart,
        loose,
    }
}
/// Where a graph's arrows may run: from a node, to a node, what it says of itself, and the link
/// it is, where it is one. A tree's run from the nearest node of its kinds above the one each
/// sits under, and are no links.
type Lead<'a> = (&'a str, &'a str, &'a str, Option<&'a Link>);
fn leads<'a>(artifact: &'a Artifact, kinds: &[&str], link: &str) -> Vec<Lead<'a>> {
    if link != PARENT {
        let links = artifact.links.iter().filter(|each| each.kind == link);
        let lead = |link: &'a Link| (&*link.from, &*link.to, &*link.label, Some(link));
        return links.map(lead).collect();
    }
    let boxed = |node: &&Node| kinds.contains(&node.kind.as_str());
    // However deep it sits, a node has no more nodes above it than the artifact holds.
    let above = |node: &'a Node| {
        let up = std::iter::successors(under(artifact, node), |at| under(artifact, at));
        up.take(artifact.nodes.len()).find(boxed)
    };
    let tree = listed(artifact, kinds).into_iter();
    let tree = tree.filter_map(|node| Some((&*above(node)?.id, &*node.id, "", None)));
    tree.collect()
}
impl Graph<'_> {
    /// What heads each column where the graph is printed. A tree's last says what each holds.
    pub fn heads(&self) -> Vec<String> {
        let mut heads = naming(self.kinds);
        match self.link {
            PARENT => heads.push("Holds".into()),
            link => heads.push(titled(link)),
        }
        heads
    }
    /// Every node of its kinds as it is printed, joined or not: what each leads to, and at a
    /// fork the answer that leads there.
    pub fn lines(&self, artifact: &Artifact) -> Vec<Vec<String>> {
        let all = leads(artifact, self.kinds, self.link);
        let line = |node: &Node| {
            let linked = all.iter().filter(|(from, ..)| *from == node.id);
            let leads = |(_, to, label, _): &Lead| {
                let to = artifact.node(to).map_or(*to, |to| &to.label);
                match label.is_empty() {
                    true => to.to_owned(),
                    false => format!("{to} ({label})"),
                }
            };
            let linked: Vec<String> = linked.map(leads).collect();
            let mut line = named(self.kinds, node, under(artifact, node));
            line.push(linked.join("; "));
            line
        };
        let nodes = listed(artifact, self.kinds);
        nodes.into_iter().map(line).collect()
    }
}

/// A board cut into rows and columns, so that it can be drawn as boxes in boxes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Tile {
    /// A cell, by its place in the definition's list.
    Cell(usize),
    /// Tiles side by side, each with its share of the width.
    Row(Vec<(u8, Tile)>),
    /// Tiles one above the other, each with its share of the height.
    Column(Vec<(u8, Tile)>),
}
/// How a grid of cells is cut: across into bands where a line crosses no cell, else down
/// into columns, and so on inside each piece. `None` where the cells overlap, leave a gap,
/// have no size or cannot be cut apart, as a pinwheel cannot.
pub fn tiles(cells: &[Cell]) -> Option<Tile> {
    let sized = cells.iter().all(|cell| cell.size.0 > 0 && cell.size.1 > 0);
    let far = |across: bool| cells.iter().map(|cell| span(cell, across).1).max();
    let all: Vec<usize> = (0..cells.len()).collect();
    match sized {
        true => cut(cells, &all, [(0, far(true)?), (0, far(false)?)]),
        false => None,
    }
}
/// Where a cell begins and ends, across or down.
fn span(cell: &Cell, across: bool) -> (u16, u16) {
    let (at, size) = match across {
        true => (cell.at.0, cell.size.0),
        false => (cell.at.1, cell.size.1),
    };
    (u16::from(at), u16::from(at) + u16::from(size))
}
/// The cells `within` a piece of the grid, cut. The piece is its span across, then down.
fn cut(cells: &[Cell], within: &[usize], piece: [(u16, u16); 2]) -> Option<Tile> {
    if let [only] = within {
        let fills = span(&cells[*only], true) == piece[0] && span(&cells[*only], false) == piece[1];
        return fills.then_some(Tile::Cell(*only));
    }
    for across in [false, true] {
        let (from, to) = piece[usize::from(!across)];
        let clear = |at: &u16| {
            let spans = within.iter().map(|&cell| span(&cells[cell], across));
            spans
                .into_iter()
                .all(|(first, last)| last <= *at || first >= *at)
        };
        let mut edges = vec![from];
        edges.extend((from + 1..to).filter(clear));
        edges.push(to);
        if edges.len() == 2 {
            continue;
        }
        let part = |edge: &[u16]| {
            let inside = |cell: &&usize| {
                let (first, last) = span(&cells[**cell], across);
                first >= edge[0] && last <= edge[1]
            };
            let inside: Vec<usize> = within.iter().filter(inside).copied().collect();
            let mut piece = piece;
            piece[usize::from(!across)] = (edge[0], edge[1]);
            let share = u8::try_from(edge[1] - edge[0]).ok()?;
            Some((share, cut(cells, &inside, piece)?))
        };
        let parts: Option<Vec<(u8, Tile)>> = edges.windows(2).map(part).collect();
        return parts.map(|parts| match across {
            true => Tile::Row(parts),
            false => Tile::Column(parts),
        });
    }
    None
}

/// A board: the nodes as cards in the cells of a grid.
#[derive(Clone, Debug, PartialEq)]
pub struct Board<'a> {
    /// The cells as the definition lists them, each with the nodes it holds in reading order.
    pub cells: Vec<(&'a Cell, Vec<&'a Node>)>,
    /// How the cells are cut into rows and columns.
    pub tile: Option<Tile>,
}
pub fn board<'a>(artifact: &'a Artifact, cells: &'a [Cell]) -> Board<'a> {
    let filled = |cell: &'a Cell| (cell, listed(artifact, cell.kinds));
    Board {
        cells: cells.iter().map(filled).collect(),
        tile: tiles(cells),
    }
}

/// The nearest node above `node` that `is` so, and how many are between them.
fn above<'a>(
    artifact: &'a Artifact,
    node: &Node,
    is: impl Fn(&Node) -> bool,
) -> Option<(usize, &'a Node)> {
    let mut at = under(artifact, node);
    // A tree is never deeper than it has nodes: a journal that says otherwise ends the climb.
    for between in 0..artifact.nodes.len() {
        let over = at?;
        if is(over) {
            return Some((between, over));
        }
        at = under(artifact, over);
    }
    None
}

/// Lanes: a lane for each node of some kinds, holding the cards under it.
#[derive(Clone, Debug, PartialEq)]
pub struct Lanes<'a> {
    /// What the lanes are of: every node that is neither a lane nor a card, in reading order.
    pub over: Vec<&'a Node>,
    pub lanes: Vec<Lane<'a>>,
    /// The cards under no lane.
    pub loose: Vec<&'a Node>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Lane<'a> {
    pub head: &'a Node,
    /// Its cards in reading order.
    pub cards: Vec<&'a Node>,
}
pub fn lanes<'a>(artifact: &'a Artifact, heads: &[&str], cards: &[&str]) -> Lanes<'a> {
    let head = |node: &Node| heads.contains(&node.kind.as_str());
    let cards = listed(artifact, cards);
    let lane = |card: &&Node| above(artifact, card, head).map(|(_, lane)| lane.id.as_str());
    let held = |id: &str| {
        let own = cards.iter().filter(|card| lane(card) == Some(id));
        own.copied().collect()
    };
    let lanes = listed(artifact, heads).into_iter().map(|head| Lane {
        head,
        cards: held(&head.id),
    });
    let apart = |node: &&Node| !head(node) && !cards.iter().any(|card| card.id == node.id);
    let over = artifact.outline().into_iter().map(|(_, node)| node);
    Lanes {
        over: over.filter(apart).collect(),
        lanes: lanes.collect(),
        loose: cards
            .iter()
            .filter(|card| lane(card).is_none())
            .copied()
            .collect(),
    }
}

/// A matrix: a line across for each row and a line down for each column, as its grid finds
/// them, and cards where a row and a column meet, with the links of one kind between the cards
/// as threads.
#[derive(Clone, Debug, PartialEq)]
pub struct Matrix<'a> {
    /// What it is bound to: how a card finds its row and its column, and the kinds of cards.
    pub grid: &'a Grid,
    pub columns: Vec<Head<'a>>,
    /// Where the grid names kinds to head runs of columns, and the columns are nodes: each
    /// run's head, the nearest node above its columns of those kinds, or none, and how many
    /// columns in a row it spans. Empty otherwise.
    pub groups: Vec<(Option<&'a Node>, usize)>,
    /// The cards in no row first, where there are any, then a band to a row.
    pub rows: Vec<Band<'a>>,
    /// The cards in no column, in reading order.
    pub loose: Vec<&'a Node>,
    /// The links it draws: both ends are in a column.
    pub threads: Vec<Thread<'a>>,
    /// The links of a card that it cannot draw, because an end is in no column.
    pub slack: Vec<&'a Link>,
}
/// What heads a line of a matrix: a node, or a word: the kind of a card, or a value one
/// attribute may hold.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Head<'a> {
    Node(&'a Node),
    Word(&'a str),
}
impl<'a> Head<'a> {
    /// The node it is, where it is one.
    pub fn node(self) -> Option<&'a Node> {
        match self {
            Self::Node(node) => Some(node),
            Self::Word(_) => None,
        }
    }
    /// What it is called: a node by its name, a word as a reader meets it.
    pub fn name(self) -> String {
        match self {
            Self::Node(node) => node.label.clone(),
            Self::Word(word) => titled(word),
        }
    }
    /// What tells it from the others of its side: a node's id, or the word.
    pub fn id(self) -> &'a str {
        match self {
            Self::Node(node) => &node.id,
            Self::Word(word) => word,
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Band<'a> {
    /// What the row is of. The row of the cards in no row has no head.
    pub head: Option<Head<'a>>,
    /// Its cards in each column, in reading order.
    pub cells: Vec<Vec<&'a Node>>,
}
impl Band<'_> {
    /// What the cards of one cell come to in an attribute that is a whole number, where any
    /// of them holds one.
    pub fn load(&self, at: usize, attr: &str) -> Option<u32> {
        let held = self.cells.get(at)?.iter();
        let mut held = held
            .filter_map(|card| count(card.attrs.get(attr)?))
            .peekable();
        held.peek()?;
        Some(held.sum())
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thread<'a> {
    /// The card that is waited for and the card that waits.
    pub from: &'a Node,
    pub to: &'a Node,
    /// The card that waits lies in a column before the one it waits for.
    pub early: bool,
}
/// The lines of one side of a matrix, in order: the nodes of some kinds in reading order, the
/// kinds of its cards as the grid names them, or the words an attribute of its cards may hold.
fn lines<'a>(
    expert: &Expert,
    artifact: &'a Artifact,
    axis: &'a Axis,
    grid: &'a Grid,
) -> Vec<Head<'a>> {
    match axis {
        Axis::Above(kinds) | Axis::Led { to: kinds, .. } => listed(artifact, kinds)
            .into_iter()
            .map(Head::Node)
            .collect(),
        Axis::Kind => grid.cards.iter().map(|kind| Head::Word(kind)).collect(),
        Axis::Holds { attr, down } => {
            // The cards' kinds hold it alike, as the definition's check makes sure.
            let held = grid
                .cards
                .iter()
                .filter_map(|card| expert.kind(card)?.attr(attr));
            let words = held
                .map(|attr| attr.reads.words())
                .next()
                .unwrap_or_default();
            let words = words.iter().map(|word| Head::Word(word));
            match down {
                true => words.rev().collect(),
                false => words.collect(),
            }
        }
    }
}
/// The line of a side that a card lies in, where it lies in one.
fn line(artifact: &Artifact, axis: &Axis, lines: &[Head], card: &Node) -> Option<usize> {
    let at = |id: &str| lines.iter().position(|line| line.id() == id);
    match axis {
        Axis::Above(kinds) => {
            let head = |node: &Node| kinds.contains(&node.kind.as_str());
            above(artifact, card, head).and_then(|(_, over)| at(&over.id))
        }
        Axis::Led { by, .. } => {
            let led = artifact.links.iter();
            let led = led.filter(|each| each.kind == *by && each.from == card.id);
            led.filter_map(|each| at(&each.to)).max()
        }
        Axis::Kind => at(&card.kind),
        Axis::Holds { attr, .. } => at(card.attrs.get(*attr)?),
    }
}
/// A card lies in the row and the column its grid finds for it: by the nearest node above it
/// of some kinds, by the last node of some kinds a link leads it to, by its kind, or by what
/// one of its attributes holds. A thread points the way the columns run, from what is waited
/// for to what waits.
pub fn matrix<'a>(expert: &Expert, artifact: &'a Artifact, grid: &'a Grid) -> Matrix<'a> {
    let columns = lines(expert, artifact, &grid.columns, grid);
    let rows = lines(expert, artifact, &grid.rows, grid);
    let cards = listed(artifact, grid.cards);
    let column = |card: &Node| line(artifact, &grid.columns, &columns, card);
    let row = |card: &Node| line(artifact, &grid.rows, &rows, card);
    let band = |head: Option<usize>| {
        let own = |card: &&&Node| row(card) == head;
        let cell = |at: usize| {
            let held = cards.iter().filter(own);
            held.filter(|card| column(card) == Some(at))
                .copied()
                .collect()
        };
        Band {
            head: head.map(|at| rows[at]),
            cells: (0..columns.len()).map(cell).collect(),
        }
    };
    let headless = band(None);
    let free = headless.cells.iter().any(|cell| !cell.is_empty());
    let headed = (0..rows.len()).map(|at| band(Some(at)));
    let (mut threads, mut slack) = (vec![], vec![]);
    let link = grid.arrows.unwrap_or_default();
    for each in artifact
        .links
        .iter()
        .filter(|each| grid.arrows.is_some() && each.kind == link)
    {
        let card = |id: &String| cards.iter().copied().find(|card| card.id == *id);
        let (waits, waited) = (card(&each.from), card(&each.to));
        // A link between two nodes that are no cards here is not this view's to show.
        let (Some(to), Some(from)) = (waits, waited) else {
            if waits.is_some() || waited.is_some() {
                slack.push(each);
            }
            continue;
        };
        match (column(to), column(from)) {
            (Some(lands), Some(ready)) => threads.push(Thread {
                from,
                to,
                early: lands < ready,
            }),
            _ => slack.push(each),
        }
    }
    // A run of columns in a row that sit under the same node of the kinds that head them.
    let mut groups: Vec<(Option<&Node>, usize)> = vec![];
    let kinds = grid.groups;
    for column in columns.iter().filter(|_| !kinds.is_empty()) {
        let Head::Node(node) = column else {
            groups.clear();
            break;
        };
        let head = |node: &Node| kinds.contains(&node.kind.as_str());
        let over = above(artifact, node, head).map(|(_, over)| over);
        match groups.last_mut() {
            Some((last, long)) if last.map(|last| &last.id) == over.map(|over| &over.id) => {
                *long += 1;
            }
            _ => groups.push((over, 1)),
        }
    }
    Matrix {
        grid,
        groups,
        rows: free.then_some(headless).into_iter().chain(headed).collect(),
        loose: cards
            .iter()
            .filter(|card| column(card).is_none())
            .copied()
            .collect(),
        columns,
        threads,
        slack,
    }
}
impl Matrix<'_> {
    /// What heads each column where the matrix is printed.
    pub fn heads(&self) -> Vec<String> {
        let one = |axis: &Axis, many: &str| match axis.names() {
            [only] => titled(only),
            _ => many.to_owned(),
        };
        let mut heads = match self.grid.cards {
            [only] => vec![titled(only)],
            _ => vec!["Kind".into(), "Item".into()],
        };
        heads.extend([
            one(&self.grid.rows, "Row"),
            one(&self.grid.columns, "Column"),
        ]);
        heads.extend(self.grid.arrows.map(titled));
        heads
    }
    /// Its cards as they are printed, a row at a time and placed or not: the row and the
    /// column each lies in, and what it is linked to.
    pub fn lines(&self, artifact: &Artifact) -> Vec<Vec<String>> {
        let line = |head: Option<Head>, column: Option<Head>, card: &Node| {
            let name = |head: Option<Head>| head.map_or(String::new(), Head::name);
            let mut line = match self.grid.cards {
                [_] => vec![card.label.clone()],
                _ => vec![titled(&card.kind), card.label.clone()],
            };
            line.extend([name(head), name(column)]);
            if let Some(arrows) = self.grid.arrows {
                let links = artifact.links.iter();
                let linked = links.filter(|link| link.kind == arrows && link.from == card.id);
                let linked: Vec<&str> = linked
                    .map(|link| artifact.node(&link.to).map_or(&link.to, |to| &to.label))
                    .map(String::as_str)
                    .collect();
                line.push(linked.join("; "));
            }
            line
        };
        let mut lines = vec![];
        for band in &self.rows {
            for (column, cell) in self.columns.iter().zip(&band.cells) {
                let placed = cell.iter().map(|card| line(band.head, Some(*column), card));
                lines.extend(placed);
            }
        }
        // A card in no column is printed with the row it lies in: every row has a band.
        let heads: Vec<Head> = self.rows.iter().filter_map(|band| band.head).collect();
        for card in &self.loose {
            let row = crate::output::line(artifact, &self.grid.rows, &heads, card);
            lines.push(line(row.map(|at| heads[at]), None, card));
        }
        lines
    }
}

/// A grid of links: a row for each node of some kinds, a column for each node of others, and
/// in a cell the letter of each kind of link that runs from the row's node to the column's, in
/// the order the binding names them.
pub struct Cross<'a> {
    /// The kinds its rows are of. With more than one, a row says which it is.
    pub kinds: &'a [&'a str],
    /// In reading order.
    pub rows: Vec<&'a Node>,
    /// In reading order.
    pub columns: Vec<&'a Node>,
    /// For each row, for each column, the letters of its marks.
    pub cells: Vec<Vec<Vec<&'a str>>>,
    /// The links of a marked kind that run from no row or to no column, so mark no cell.
    pub loose: Vec<&'a Link>,
}
pub fn cross<'a>(
    artifact: &'a Artifact,
    rows: &'a [&'a str],
    columns: &'a [&'a str],
    marks: &'a [(&'a str, &'a str)],
) -> Cross<'a> {
    let (across, down) = (listed(artifact, rows), listed(artifact, columns));
    let mut cells = vec![vec![vec![]; down.len()]; across.len()];
    let mut loose = vec![];
    let at = |nodes: &[&Node], id: &str| nodes.iter().position(|node| node.id == id);
    for (link, letter) in marks {
        for each in artifact.links.iter().filter(|each| each.kind == *link) {
            match (at(&across, &each.from), at(&down, &each.to)) {
                (Some(row), Some(column)) => cells[row][column].push(*letter),
                _ => loose.push(each),
            }
        }
    }
    Cross {
        kinds: rows,
        rows: across,
        columns: down,
        cells,
        loose,
    }
}
impl Cross<'_> {
    /// What heads each column where the grid is printed: what names a row, then each column's
    /// node by its name.
    pub fn heads(&self) -> Vec<String> {
        let mut heads = match self.kinds {
            [only] => vec![titled(only)],
            _ => vec!["Kind".into(), "Item".into()],
        };
        heads.extend(self.columns.iter().map(|column| column.label.clone()));
        heads
    }
    /// A line for each row: its name, then the letters in each cell, apart by a space.
    pub fn lines(&self) -> Vec<Vec<String>> {
        let line = |(node, cells): (&&Node, &Vec<Vec<&str>>)| {
            let mut line = match self.kinds {
                [_] => vec![node.label.clone()],
                _ => vec![titled(&node.kind), node.label.clone()],
            };
            line.extend(cells.iter().map(|letters| letters.join(" ")));
            line
        };
        self.rows.iter().zip(&self.cells).map(line).collect()
    }
}

/// A fishbone: the effect at the head, a bone for each family of causes, the causes along
/// their bone.
#[derive(Clone, Debug, PartialEq)]
pub struct Fishbone<'a> {
    /// The effect: the first node of the head's kind.
    pub head: Option<&'a Node>,
    pub bones: Vec<Bone<'a>>,
    /// The causes on no bone, each with how deep it sits under the first of them.
    pub loose: Vec<(usize, &'a Node)>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Bone<'a> {
    pub head: &'a Node,
    /// Its causes in reading order, each with how many causes it sits under: a cause behind
    /// a cause is one deeper.
    pub causes: Vec<(usize, &'a Node)>,
}
pub fn fishbone<'a>(artifact: &'a Artifact, head: &str, bones: &str, causes: &str) -> Fishbone<'a> {
    let bone = |node: &Node| node.kind == bones;
    let causes = listed(artifact, &[causes]);
    let on = |cause: &Node| above(artifact, cause, bone);
    let along = |id: &str| {
        let own = causes.iter().filter_map(|cause| {
            let (deep, over) = on(cause)?;
            (over.id == id).then_some((deep, *cause))
        });
        own.collect()
    };
    let bones = listed(artifact, &[bones]).into_iter().map(|head| Bone {
        head,
        causes: along(&head.id),
    });
    let deep = |cause: &Node| {
        let mut deep = 0;
        let mut at = under(artifact, cause);
        while let Some(over) = at.filter(|over| over.kind == cause.kind && deep < causes.len()) {
            deep += 1;
            at = under(artifact, over);
        }
        deep
    };
    let loose = causes.iter().filter(|cause| on(cause).is_none());
    Fishbone {
        head: listed(artifact, &[head]).into_iter().next(),
        bones: bones.collect(),
        loose: loose.map(|cause| (deep(cause), *cause)).collect(),
    }
}

/// Text as Markdown shows it unchanged: what it would read as markup is escaped.
fn plain(text: &str) -> String {
    let letters: Vec<char> = text.chars().collect();
    let mut plain = String::with_capacity(text.len() + 8);
    for (at, &letter) in letters.iter().enumerate() {
        let word = |at: Option<usize>| {
            let letter = at.and_then(|at| letters.get(at));
            letter.is_some_and(|letter| letter.is_alphanumeric())
        };
        let marks = match letter {
            '\\' | '`' | '*' | '[' | ']' | '<' | '~' => true,
            // Inside a word an underscore is only itself.
            '_' => !(word(at.checked_sub(1)) && word(Some(at + 1))),
            // "&amp;" would be read as the character it names.
            '&' => {
                let name = |letter: &&char| letter.is_ascii_alphanumeric() || **letter == '#';
                let rest = &letters[at + 1..];
                let named = rest.iter().take_while(name).count();
                named > 0 && rest.get(named) == Some(&';')
            }
            _ => false,
        };
        if marks {
            plain.push('\\');
        }
        plain.push(letter);
    }
    plain
}
/// The same where a line or a list item begins, where more is read as markup: a heading, a
/// list, a quote, a rule, a table.
fn opening(text: &str) -> String {
    let text = plain(text);
    let digits = text.bytes().take_while(u8::is_ascii_digit).count();
    if digits > 0 && matches!(text.as_bytes().get(digits), Some(b'.' | b')')) {
        return format!("{}\\{}", &text[..digits], &text[digits..]);
    }
    let ruled = text.chars().all(|c| matches!(c, '|' | '-' | ':' | ' '));
    match text.starts_with(['#', '>', '-', '+', '=']) || (ruled && !text.is_empty()) {
        true => format!("\\{text}"),
        false => text,
    }
}
/// A heading. One that ended in number signs would be shown without them.
fn headed(marks: &str, text: &str) -> String {
    let mut text = plain(text);
    if text.ends_with('#') {
        text.insert(text.len() - 1, '\\');
    }
    format!("{marks} {text}")
}
/// One node on a line: its kind, what it says, what it holds, what it is linked to and the
/// notes of the user's it follows.
fn entry(expert: &Expert, artifact: &Artifact, node: &Node, notes: Option<&Library>) -> String {
    let name = format!("**{}:** {}", titled(&node.kind), plain(&node.label));
    stated(expert, artifact, node, notes, Some(name))
}
/// The same where its place already says its kind: on a board, in a lane.
fn card(expert: &Expert, artifact: &Artifact, node: &Node, notes: Option<&Library>) -> String {
    stated(expert, artifact, node, notes, Some(opening(&node.label)))
}
/// What a node holds, what it is linked to and what it follows, after its `name` if it is
/// given one.
fn stated(
    expert: &Expert,
    artifact: &Artifact,
    node: &Node,
    notes: Option<&Library>,
    name: Option<String>,
) -> String {
    let kind = expert.kind(&node.kind);
    let mut facts: Vec<String> = name.into_iter().collect();
    let listed = kind.map_or(&[][..], |kind| kind.attrs);
    let held = listed
        .iter()
        .filter_map(|attr| node.attrs.get_key_value(attr.name));
    // A journal may hold what this method never named. It is printed as it is written.
    let unnamed = |(name, _): &(&String, &String)| !listed.iter().any(|attr| attr.name == *name);
    for (name, value) in held.chain(node.attrs.iter().filter(unnamed)) {
        facts.push(format!("{} {}", words(name), plain(value)));
    }
    for link in artifact.links.iter().filter(|link| link.from == node.id) {
        let to = artifact.node(&link.to).map_or(&link.to, |to| &to.label);
        let mut fact = format!("{} {}", words(&link.kind), plain(to));
        if !link.label.is_empty() {
            fact = format!("{fact} ({})", plain(&link.label));
        }
        facts.push(fact);
    }
    // A note is named as the user filed it, by its title; one they no longer keep is not named.
    let title = |id: &String| Some(format!("“{}”", plain(&notes?.get(id)?.title)));
    let named: Vec<String> = node.follows.iter().filter_map(title).collect();
    if !named.is_empty() {
        facts.push(format!("*follows {}*", named.join(", ")));
    } else if !node.follows.is_empty() {
        facts.push("*follows a note*".into());
    } else if node.cites.is_empty() && node.kept.is_empty() && kind.is_none_or(|kind| kind.cites) {
        // Nobody said it: the expert put it there, unless the user has since made it theirs.
        facts.push("*assumed*".into());
    }
    facts.join(" · ")
}
/// A blank line, unless one is there.
fn apart(lines: &mut Vec<String>) {
    if lines.last().is_some_and(|last| !last.is_empty()) {
        lines.push(String::new());
    }
}
/// A heading with a blank line on each side of it, and never two.
fn section(lines: &mut Vec<String>, marks: &str, text: &str) {
    apart(lines);
    lines.extend([headed(marks, text), String::new()]);
}
/// How every Markdown export opens: with the artifact's title.
fn opened(expert: &Expert, artifact: &Artifact) -> Vec<String> {
    let title = match artifact.title.is_empty() {
        true => expert.name,
        false => artifact.title.as_str(),
    };
    vec![headed("#", title)]
}
/// What is still asked, under a heading of its own, each with what it is about.
fn asks(artifact: &Artifact, lines: &mut Vec<String>) {
    if artifact.questions.is_empty() {
        return;
    }
    lines.extend([String::new(), headed("##", "Open questions"), String::new()]);
    for question in &artifact.questions {
        let about = question.about.iter().filter_map(|id| artifact.node(id));
        let about: Vec<String> = about.map(|node| plain(&node.label)).collect();
        lines.push(match about.is_empty() {
            true => format!("- {}", opening(&question.text)),
            false => format!("- {} ({})", opening(&question.text), about.join(" · ")),
        });
    }
}
/// A node's text as paragraphs of its own, a line to a line.
fn prose(lines: &mut Vec<String>, indent: &str, body: &str) {
    if body.trim().is_empty() {
        return;
    }
    apart(lines);
    for line in body.lines().map(str::trim) {
        match line.is_empty() {
            true => apart(lines),
            false => lines.push(format!("{indent}{}", opening(line))),
        }
    }
    apart(lines);
}
/// The lines as a file: no blank line ends it.
fn closed(mut lines: Vec<String>) -> String {
    while lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    lines.join("\n") + "\n"
}
/// The artifact as a Markdown document: its title, what is still asked, and the tree as a
/// nested list under the name `tree`. The words a node rests on are not printed: the file
/// carries what was made, not the conversation. A note it follows is named, from `notes`, the
/// user's knowledge base: that is where the work's shape came from.
pub fn markdown(
    expert: &Expert,
    artifact: &Artifact,
    tree: &str,
    notes: Option<&Library>,
) -> String {
    let mut lines = opened(expert, artifact);
    asks(artifact, &mut lines);
    if !artifact.nodes.is_empty() {
        lines.extend([String::new(), headed("##", tree), String::new()]);
    }
    for (depth, node) in artifact.outline() {
        let indent = "  ".repeat(depth);
        lines.push(format!(
            "{indent}- {}",
            entry(expert, artifact, node, notes)
        ));
        prose(&mut lines, &format!("{indent}  "), &node.body);
    }
    closed(lines)
}
/// A board as Markdown: a section to a cell, a list item to a card.
fn pinned(expert: &Expert, artifact: &Artifact, cells: &[Cell], notes: Option<&Library>) -> String {
    let mut lines = opened(expert, artifact);
    asks(artifact, &mut lines);
    for (cell, nodes) in board(artifact, cells).cells {
        section(&mut lines, "##", cell.title);
        if nodes.is_empty() {
            lines.push("*Nothing was said.*".into());
        }
        for node in nodes {
            // A cell of one kind has said the kind already.
            let line = match cell.kinds {
                [_] => card(expert, artifact, node, notes),
                _ => entry(expert, artifact, node, notes),
            };
            lines.push(format!("- {line}"));
            prose(&mut lines, "  ", &node.body);
        }
    }
    closed(lines)
}
/// Lanes as Markdown: a section to a lane, a list item to a card.
fn laned(
    expert: &Expert,
    artifact: &Artifact,
    kinds: (&[&str], &[&str]),
    notes: Option<&Library>,
) -> String {
    let mut lines = opened(expert, artifact);
    asks(artifact, &mut lines);
    let laid = lanes(artifact, kinds.0, kinds.1);
    let list = |lines: &mut Vec<String>, cards: &[&Node]| {
        for node in cards {
            lines.push(format!("- {}", entry(expert, artifact, node, notes)));
            prose(lines, "  ", &node.body);
        }
    };
    if !laid.over.is_empty() {
        lines.push(String::new());
        list(&mut lines, &laid.over);
    }
    for lane in &laid.lanes {
        section(&mut lines, "##", &lane.head.label);
        let facts = stated(expert, artifact, lane.head, notes, None);
        if !facts.is_empty() {
            lines.extend([facts, String::new()]);
        }
        prose(&mut lines, "", &lane.head.body);
        if lane.cards.is_empty() {
            lines.push("*Nothing was said.*".into());
        }
        list(&mut lines, &lane.cards);
    }
    if !laid.loose.is_empty() {
        section(&mut lines, "##", "Apart");
        list(&mut lines, &laid.loose);
    }
    closed(lines)
}
/// The tree as a document: a heading to a node, as deep as it sits, with its text under it;
/// what is still asked closes it.
fn document(expert: &Expert, artifact: &Artifact, notes: Option<&Library>) -> String {
    let mut lines = opened(expert, artifact);
    for (depth, node) in artifact.outline() {
        let marks = "#".repeat((depth + 2).min(6));
        section(&mut lines, &marks, &node.label);
        prose(&mut lines, "", &node.body);
        let facts = stated(expert, artifact, node, notes, None);
        if !facts.is_empty() {
            apart(&mut lines);
            lines.push(facts);
        }
    }
    asks(artifact, &mut lines);
    closed(lines)
}

/// Rows as comma-separated text, as RFC 4180 has it: a field that holds a comma, a quote or
/// a line break is quoted, a quote in it is doubled, and a line ends with a carriage return
/// and a line feed.
pub fn csv(heads: &[String], lines: &[Vec<String>]) -> String {
    let field = |text: &String| match text.contains([',', '"', '\n', '\r']) {
        true => format!("\"{}\"", text.replace('"', "\"\"")),
        false => text.clone(),
    };
    let line = |fields: &[String]| {
        let fields: Vec<String> = fields.iter().map(field).collect();
        fields.join(",") + "\r\n"
    };
    let lines = lines.iter().map(Vec::as_slice);
    std::iter::once(heads).chain(lines).map(line).collect()
}

/// What a view is saved as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Markdown,
    Csv,
}
impl Format {
    /// Markdown prints what reads as a page, CSV prints a table.
    pub fn of(family: &Family) -> Self {
        match family {
            Family::Outline
            | Family::Board { .. }
            | Family::Lanes { .. }
            | Family::Fishbone { .. }
            | Family::Document => Self::Markdown,
            Family::Table { .. }
            | Family::Timeline { .. }
            | Family::Graph { .. }
            | Family::Matrix(_)
            | Family::Cross { .. } => Self::Csv,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Markdown => "Markdown",
            Self::Csv => "CSV",
        }
    }
    pub fn extension(self) -> &'static str {
        match self {
            Self::Markdown => "md",
            Self::Csv => "csv",
        }
    }
}
/// One view of an artifact as the text it is saved as. `notes` is the user's knowledge base,
/// for naming a note the artifact follows.
pub fn print(expert: &Expert, artifact: &Artifact, view: &View, notes: Option<&Library>) -> String {
    match &view.family {
        // A fishbone is the tree drawn another way, and prints as the tree.
        Family::Outline | Family::Fishbone { .. } => markdown(expert, artifact, view.name, notes),
        Family::Board { cells } => pinned(expert, artifact, cells, notes),
        Family::Lanes { lanes, cards } => laned(expert, artifact, (lanes, cards), notes),
        Family::Document => document(expert, artifact, notes),
        Family::Table { rows, columns } => {
            let table = table(artifact, rows, columns);
            csv(&table.heads(), &table.lines())
        }
        Family::Timeline {
            rows,
            start,
            end,
            arrows,
        } => {
            let timeline = timeline(artifact, rows, start, end, arrows);
            csv(&timeline.heads(), &timeline.lines(artifact))
        }
        Family::Graph { boxes, arrows } => {
            let graph = graph(artifact, boxes, arrows);
            csv(&graph.heads(), &graph.lines(artifact))
        }
        Family::Matrix(grid) => {
            let matrix = matrix(expert, artifact, grid);
            csv(&matrix.heads(), &matrix.lines(artifact))
        }
        Family::Cross {
            rows,
            columns,
            marks,
        } => {
            let cross = cross(artifact, rows, columns, marks);
            csv(&cross.heads(), &cross.lines())
        }
    }
}
