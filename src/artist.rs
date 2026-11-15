//! What an older session's journal says of the picture that was once drawn of its map. Tacit
//! no longer draws one; these stay so that such a session opens and replays.
use serde::{Deserialize, Serialize};

/// The name the picture of the whole map was kept under.
pub const CENTRAL_KEY: &str = "map-synthesis";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VisualConnection {
    pub thought_ids: Vec<u64>,
    /// What a viewer can actually see that connects this action to these thoughts.
    pub depiction: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Direction {
    /// Defaults preserve archives created before explicit narrative grounding.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub story: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub connections: Vec<VisualConnection>,
    /// Full description of the intended current scene, carried to the next revision.
    pub scene: String,
    /// Recognizable setting, forms and spatial relationships to preserve.
    pub anchors: Vec<String>,
    /// A targeted transformation of the previous pixels, or the initial composition.
    pub change: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mural {
    /// Missing on historical artwork. Live sessions offer to refresh it; replay stays exact.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub render_policy: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub identity: String,
    /// What the pixels depict; cosmetic map changes need not replace them.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub content: String,
    pub direction: Direction,
    pub evidence: String,
    pub artist_model: String,
    pub image_model: String,
    pub parent: Option<String>,
}
