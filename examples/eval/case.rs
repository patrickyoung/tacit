//! An eval of an expert's own, as data: the talk, the day it is held on, a note where it has
//! one, and a table of what the artifact built from it is held to. Nothing here is a closure,
//! so a new eval is written by filling the table in.
//!
//! A node of the talk is told as the hand-written evals told it: by its kind and the thoughts
//! it cites, and by a word of its name only where one thought holds two things ([`Find`]).
//! Each [`Want`] says one thing the artifact is held to, and the wants that share a name make
//! one check, which is met when none of them finds anything at fault.
use super::{Check, Eval, agenda, attr, cites, clean, named, touches};
use tacit::artifact::{Artifact, Node};
use tacit::expert::{self, Expert};
use tacit::knowledge::{Library, Note};

/// One expert's eval: a talk and what is wanted of what is built from it.
pub struct Case {
    pub expert: &'static Expert,
    /// The day the talk is held on, counted from the first of 1970.
    pub today: i64,
    /// What was said, in the order it was said. Thought 1 is the first.
    pub talk: &'static [&'static str],
    /// The note a grounded run is shown, where the eval has one.
    pub note: Option<&'static Filed>,
    /// What the artifact is held to, in the order the checks are reported.
    pub wants: &'static [Want],
    /// The checks no want can say, written as code, where there are any. Each one is a want
    /// that is missing, and is reported as such.
    pub more: Option<fn(&Artifact, bool) -> Vec<Check>>,
}

/// A note the user might have filed before the talk.
pub struct Filed {
    /// What it is filed under, and what a node that follows it names.
    pub id: &'static str,
    pub title: &'static str,
    pub topic: &'static str,
    pub keywords: &'static [&'static str],
    /// The whole idea in one sentence.
    pub gist: &'static str,
    pub body: &'static str,
    /// The file it was filed from.
    pub source: &'static str,
}
impl Filed {
    /// The knowledge base of this one note.
    pub fn library(&self) -> Library {
        Library::of(vec![Note {
            id: self.id.into(),
            title: self.title.into(),
            topic: self.topic.into(),
            keywords: self.keywords.iter().map(|word| word.to_string()).collect(),
            gist: self.gist.into(),
            body: self.body.into(),
            source: self.source.into(),
            ..Note::default()
        }])
    }
}

/// How a node of the talk is found: `Find::of("the live map", "capability", &[7])`, and
/// `.named(…)` and the rest where that is not enough. What is left empty asks nothing. Where
/// several nodes fit, the first is the one.
#[derive(Clone, Copy)]
pub struct Find {
    /// What the eval calls it where it is missing: `the live map`.
    pub name: &'static str,
    /// Its kind: `capability`.
    pub kind: &'static str,
    /// Thoughts it rests on, one of them at least.
    pub cites: &'static [u64],
    /// It rests on those thoughts and on no other.
    pub alone: bool,
    /// Words its name holds, one of them at least, in small letters: for where one thought
    /// holds two things.
    pub named: &'static [&'static str],
    /// What it holds under these attributes.
    pub holding: &'static [(&'static str, Held)],
    /// It follows the case's note.
    pub follows: bool,
}
impl Find {
    /// Any node at all.
    pub const ANY: Find = Find {
        name: "",
        kind: "",
        cites: &[],
        alone: false,
        named: &[],
        holding: &[],
        follows: false,
    };

    /// A node of this kind that rests on one of these thoughts, called so where it is missing.
    /// An empty kind or no thoughts ask nothing.
    pub const fn of(name: &'static str, kind: &'static str, cites: &'static [u64]) -> Find {
        Find {
            name,
            kind,
            cites,
            ..Find::ANY
        }
    }
    /// One whose name holds one of these words, in small letters.
    pub const fn named(self, named: &'static [&'static str]) -> Find {
        Find { named, ..self }
    }
    /// One that rests on its thoughts and on no other.
    pub const fn alone(self) -> Find {
        Find {
            alone: true,
            ..self
        }
    }
    /// One that holds these.
    pub const fn holding(self, holding: &'static [(&'static str, Held)]) -> Find {
        Find { holding, ..self }
    }
    /// One that follows the case's note.
    pub const fn follows(self) -> Find {
        Find {
            follows: true,
            ..self
        }
    }

    /// Whether the node is one this finds; a node that follows a note follows `note`.
    fn fits(&self, node: &Node, note: &str) -> bool {
        let label = node.label.to_lowercase();
        (self.kind.is_empty() || node.kind == self.kind)
            && (self.cites.is_empty() || cites(node, self.cites))
            && (!self.alone || node.cites.iter().all(|cite| self.cites.contains(cite)))
            && (self.named.is_empty() || self.named.iter().any(|word| label.contains(word)))
            && self
                .holding
                .iter()
                .all(|(key, held)| held.by(attr(node, key)))
            && (!self.follows || node.follows.iter().any(|id| id == note))
    }
    /// What it is called where it is missing.
    fn called(&self) -> String {
        match (self.name, self.kind) {
            ("", "") => format!("a node on {:?}", self.cites),
            ("", kind) => format!("a {kind} on {:?}", self.cites),
            (name, _) => name.into(),
        }
    }
}

/// What an attribute holds. A value is read trimmed and in small letters.
#[derive(Clone, Copy)]
pub enum Held {
    /// Nothing: the attribute is missing or empty.
    Nothing,
    /// Anything at all.
    Something,
    /// A value that holds one of these words: `"4"` or `"four"` for "from four to two".
    Any(&'static [&'static str]),
    /// A value that is one of these, whole: `"committed"` and not `"uncommitted"`.
    Is(&'static [&'static str]),
}
impl Held {
    /// Whether the value is so held.
    fn by(&self, value: &str) -> bool {
        let value = value.trim().to_lowercase();
        match self {
            Held::Nothing => value.is_empty(),
            Held::Something => !value.is_empty(),
            Held::Any(words) => words.iter().any(|word| value.contains(word)),
            Held::Is(words) => words.iter().any(|word| value == *word),
        }
    }
}

/// How the end of a link is told: the nodes of one kind that links of one kind lead to, each
/// by the first of the names its name holds, or else by its place among the nodes of its kind.
pub struct Way {
    /// The kind of link: `planned_for`.
    pub link: &'static str,
    /// The kind of node it leads to: `horizon`.
    pub to: &'static str,
    /// What the nodes it leads to are called, in their order: `now`, `next`, `later`.
    pub names: &'static [&'static str],
}

/// One thing an artifact is held to. `says` names the check it is part of: the wants that
/// share a name make one check, met when none of them finds anything at fault.
pub enum Want {
    /// The node is there.
    Found {
        says: &'static str,
        node: &'static Find,
    },
    /// No node is such a one. A question that rests on a thought is [`Want::Unasked`]'s.
    Absent {
        says: &'static str,
        node: &'static Find,
    },
    /// There are just so many such nodes.
    Count {
        says: &'static str,
        node: &'static Find,
        is: usize,
    },
    /// The node holds these, where it is there. That it is there is [`Want::Found`]'s.
    Holds {
        says: &'static str,
        node: &'static Find,
        attrs: &'static [(&'static str, Held)],
    },
    /// The node sits straight under a node `above` finds, or at the top where it is none;
    /// where it is there.
    Under {
        says: &'static str,
        node: &'static Find,
        above: Option<&'static Find>,
    },
    /// The links of the way lead from the node to one of these, named as the way names them,
    /// or to none where one is `""`; where it is there.
    Ends {
        says: &'static str,
        node: &'static Find,
        way: &'static Way,
        any: &'static [&'static str],
    },
    /// Links of this kind lead from the one to the other, however far; both are there.
    Link {
        says: &'static str,
        kind: &'static str,
        from: &'static Find,
        to: &'static Find,
    },
    /// A trouble is on the agenda: the expert's own checks find one of these strains in one of
    /// the nodes, or a question is about one of them or touches one of the thoughts in `asked`.
    Finds {
        says: &'static str,
        strains: &'static [&'static str],
        nodes: &'static [&'static Find],
        asked: &'static [u64],
    },
    /// No question rests on these thoughts.
    Unasked {
        says: &'static str,
        cites: &'static [u64],
    },
    /// There are no more questions than this.
    Questions { says: &'static str, most: usize },
    /// Reported, and no failure of the run.
    Soft(&'static Want),
    /// Held only where the note was shown.
    Grounded(&'static Want),
    /// Held only where it was not.
    Plain(&'static Want),
}

/// What one artifact is read with while it is scored.
struct Read<'a> {
    case: &'a Case,
    artifact: &'a Artifact,
    agenda: super::Agenda<'a>,
}
impl Read<'_> {
    /// Every node the find fits.
    fn all(&self, find: &Find) -> impl Iterator<Item = &Node> {
        let note = self.case.note.map_or("", |note| note.id);
        let nodes = self.artifact.nodes.iter();
        nodes.filter(move |node| find.fits(node, note))
    }
    /// The node the find names: the first it fits.
    fn one(&self, find: &Find) -> Option<&Node> {
        self.all(find).next()
    }
    /// The node a link of the way ends at, by its name.
    fn end(&self, way: &Way, node: &Node) -> &'static str {
        let label = node.label.to_lowercase();
        let mut peers = self
            .artifact
            .nodes
            .iter()
            .filter(|peer| peer.kind == way.to);
        let place = peers.position(|peer| peer.id == node.id);
        let said = way.names.iter().position(|name| label.contains(name));
        said.or(place)
            .and_then(|at| way.names.get(at))
            .unwrap_or(&"?")
    }

    /// The check a want is part of, whether a run that misses it falls short, and what it
    /// finds at fault; `None` where it is not held, as the note was shown or not.
    fn wrong(&self, want: &Want, shown: bool) -> Option<(&'static str, bool, Vec<String>)> {
        let artifact = self.artifact;
        let wrong = match want {
            Want::Soft(want) => {
                return self
                    .wrong(want, shown)
                    .map(|(says, _, wrong)| (says, false, wrong));
            }
            Want::Grounded(want) => return self.wrong(want, shown).filter(|_| shown),
            Want::Plain(want) => return self.wrong(want, shown).filter(|_| !shown),
            Want::Found { says, node } => {
                let missing = self
                    .one(node)
                    .is_none()
                    .then(|| format!("{} is missing", node.called()));
                (*says, missing.into_iter().collect())
            }
            Want::Absent { says, node } => (*says, self.all(node).map(named).collect()),
            Want::Count { says, node, is } => {
                let count = self.all(node).count();
                let off = (count != *is).then(|| format!("{}: {count}, not {is}", node.called()));
                (*says, off.into_iter().collect())
            }
            Want::Holds { says, node, attrs } => {
                let found = self.one(node);
                let off = found.into_iter().flat_map(|node| {
                    let off = attrs.iter().filter(|(key, held)| !held.by(attr(node, key)));
                    off.map(|(key, _)| format!("{} · {key} {:?}", named(node), attr(node, key)))
                });
                (*says, off.collect())
            }
            Want::Under { says, node, above } => {
                let found = self.one(node);
                let off = found.and_then(|node| {
                    let over = node.parent.as_deref().and_then(|id| artifact.node(id));
                    let note = self.case.note.map_or("", |note| note.id);
                    let right = match above {
                        None => over.is_none(),
                        Some(above) => over.is_some_and(|over| above.fits(over, note)),
                    };
                    let under = over.map_or("nothing".into(), named);
                    (!right).then(|| format!("{} · under {under}", named(node)))
                });
                (*says, off.into_iter().collect())
            }
            Want::Ends {
                says,
                node,
                way,
                any,
            } => {
                let found = self.one(node);
                let off = found.and_then(|node| {
                    let links = artifact.links.iter();
                    let links = links.filter(|link| link.kind == way.link && link.from == node.id);
                    let ends = links.filter_map(|link| artifact.node(&link.to));
                    let ends: Vec<&str> = ends.map(|end| self.end(way, end)).collect();
                    let fits = |end: &&str| match ends.as_slice() {
                        [] => end.is_empty(),
                        [only] => only == end,
                        _ => false,
                    };
                    (!any.iter().any(fits)).then(|| format!("{} · in {ends:?}", named(node)))
                });
                (*says, off.into_iter().collect())
            }
            Want::Link {
                says,
                kind,
                from,
                to,
            } => {
                let ends = self.one(from).zip(self.one(to));
                let led =
                    ends.is_some_and(|(from, to)| expert::leads(artifact, kind, &from.id, &to.id));
                let off =
                    (!led).then(|| format!("{} does not lead to {}", from.called(), to.called()));
                (*says, off.into_iter().collect())
            }
            Want::Finds {
                says,
                strains,
                nodes,
                asked,
            } => {
                let found: Vec<Option<&Node>> = nodes.iter().map(|find| self.one(find)).collect();
                let mut questions = artifact.questions.iter();
                let held = self.agenda.holds(strains, &found)
                    || questions.any(|question| touches(artifact, question, asked));
                let off = (!held).then(|| format!("nothing on the agenda is {strains:?}"));
                (*says, off.into_iter().collect())
            }
            Want::Unasked { says, cites } => {
                let questions = artifact.questions.iter();
                let asked = questions
                    .filter(|question| question.cites.iter().any(|cite| cites.contains(cite)));
                (
                    *says,
                    asked
                        .map(|question| format!("? {}", question.text))
                        .collect(),
                )
            }
            Want::Questions { says, most } => {
                let count = artifact.questions.len();
                let off = (count > *most).then(|| format!("{count} questions"));
                (*says, off.into_iter().collect())
            }
        };
        Some((wrong.0, true, wrong.1))
    }
}

impl Case {
    /// What an artifact built from the talk is held to: a check for each name the wants share,
    /// in the order the names first come, then what `more` adds. A check is soft where every
    /// want of it is.
    pub fn score(&self, artifact: &Artifact, shown: bool) -> Vec<Check> {
        let read = Read {
            case: self,
            artifact,
            agenda: agenda(self.expert, artifact, self.talk),
        };
        let mut held: Vec<(&'static str, bool, Vec<String>)> = vec![];
        for (says, must, wrong) in self.wants.iter().filter_map(|want| read.wrong(want, shown)) {
            match held.iter_mut().find(|check| check.0 == says) {
                Some(check) => {
                    check.1 |= must;
                    check.2.extend(wrong);
                }
                None => held.push((says, must, wrong)),
            }
        }
        let checks = held.into_iter().map(|(says, must, wrong)| match must {
            true => clean(says, wrong),
            false => clean(says, wrong).soft(),
        });
        let mut checks: Vec<Check> = checks.collect();
        checks.extend(
            self.more
                .map(|more| more(artifact, shown))
                .unwrap_or_default(),
        );
        checks
    }

    /// Runs the case as its arguments ask, and fails when a run fell short.
    pub fn run(&self) -> Result<(), String> {
        let score = |artifact: &Artifact, shown: bool| self.score(artifact, shown);
        super::run(&Eval {
            expert: self.expert,
            talk: self.talk,
            today: self.today,
            notes: self.note.map(Filed::library),
            score: &score,
        })
    }
}
