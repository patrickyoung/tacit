//! Reading what a model wrote, the generous way: a refused answer costs another round trip.
//! Here is what every reader shares: finding the answer in the text, taking a null for an
//! empty value, tidying text and ids, and hearing a turn ask to open notes. What an answer
//! holds, and the names it may use for what it edits, is each reader's own
//! (`crate::agent::wire`, `crate::expert::wire`).
use serde::{Deserialize, Deserializer, de::DeserializeOwned};

/// The first object in an answer. A model sometimes fences it, introduces it, or says it twice.
pub fn first<T: DeserializeOwned>(raw: &str) -> Option<T> {
    let object = &raw[raw.find('{')?..];
    let mut values = serde_json::Deserializer::from_str(object).into_iter();
    values.next()?.ok()
}
/// Models write null where a list or a group is empty.
pub fn lenient<'de, D: Deserializer<'de>, T: Deserialize<'de> + Default>(
    d: D,
) -> Result<T, D::Error> {
    Ok(Option::<T>::deserialize(d)?.unwrap_or_default())
}
/// The notes and topics an answer asks to read before it says anything else.
pub fn open(raw: &str) -> Vec<String> {
    #[derive(Deserialize)]
    struct Wanted {
        #[serde(rename = "OPEN", default, deserialize_with = "lenient")]
        open: Vec<String>,
    }
    let wanted = first::<Wanted>(raw).map(|wanted| wanted.open);
    let named = |name: &String| !name.trim().is_empty();
    wanted
        .unwrap_or_default()
        .into_iter()
        .filter(named)
        .collect()
}

/// Text on one line, with single spaces.
pub fn clean(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
/// Text that says something, on one line: an empty one is none at all.
pub fn some(text: Option<String>) -> Option<String> {
    text.map(|text| clean(&text))
        .filter(|text| !text.is_empty())
}
/// What a model wrote, on one line and cut to `max` characters with no mark: it is kept, so
/// it must fit. For words that are shown and may run on, see [`shorten`].
pub fn clip(text: &str, max: usize) -> String {
    let cut: String = clean(text).chars().take(max).collect();
    cut.trim_end().to_owned()
}
/// One line of someone's words, however long they spoke: past `max` characters it ends in an
/// ellipsis. This is for what a brief shows a model; what a model wrote is cut by [`clip`].
pub fn shorten(text: &str, max: usize) -> String {
    let flat = clean(text);
    if flat.chars().count() <= max {
        return flat;
    }
    let mut cut: String = flat.chars().take(max).collect();
    cut.push('…');
    cut
}
/// A name as an id is written: lower case, with a hyphen for each run of anything else, at
/// most 60 characters. When nothing of it can be an id it is `spare`: the map agent's reader
/// passes "branch" and an expert's the kind of thing named ("node", "question"), or "" where
/// it only asks whether the name already is an id.
pub fn slug(text: &str, spare: &str) -> String {
    let mut out = String::new();
    for c in text.trim().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    out.truncate(60);
    let out = out.trim_end_matches('-');
    if out.is_empty() {
        spare.into()
    } else {
        out.into()
    }
}
/// The id inside `[team-trust] Team trust`, `[team-trust]` or `team-trust`.
pub fn bare(id: &str) -> String {
    let id = id.trim();
    let inner = id.strip_prefix('[').and_then(|rest| rest.split_once(']'));
    inner
        .map_or(id, |(inner, _)| inner)
        .trim_matches(['[', ']', '#', ' '])
        .to_owned()
}
