//! The pieces an answer format is built from. Each is a fragment of JSON schema, written the
//! way strict structured output wants it; a part that asks a model puts its own format
//! together from them and keeps it beside its prompt.
use serde_json::{Value, json};

/// Strict structured output wants every object closed and every property required.
pub fn object(properties: Value) -> Value {
    let required: Vec<String> = properties
        .as_object()
        .map(|fields| fields.keys().cloned().collect())
        .unwrap_or_default();
    json!({"type":"object","additionalProperties":false,"required":required,"properties":properties})
}
/// A list of `items`.
pub fn list(items: Value) -> Value {
    json!({"type":"array","items":items})
}
/// A piece of text.
pub fn text() -> Value {
    json!({"type":"string"})
}
/// A piece of text, or null where there is nothing to say.
pub fn maybe() -> Value {
    json!({"type":["string","null"]})
}
/// A whole number.
pub fn int() -> Value {
    json!({"type":"integer"})
}
/// A yes or a no.
pub fn flag() -> Value {
    json!({"type":"boolean"})
}
