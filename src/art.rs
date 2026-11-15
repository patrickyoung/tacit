//! What an older session's scenes hold of the hand-drawn motifs the map once showed. Nothing
//! draws them now; the types stay so that such a scene reads, and writes, as it always did.
use serde::{Deserialize, Serialize};

pub use crate::model::Motif;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Style {
    #[default]
    Ink,
    Off,
    // Keep historical values serializable for exact presentation replay.
    Pastel,
    Chalk,
    Marker,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Concept {
    pub key: String,
    pub motif: Motif,
    pub slot: usize,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Layer {
    pub concept: Concept,
    pub serial: u64,
    born: f64,
    retired: Option<f64>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Garden {
    pub layers: Vec<Layer>,
    desired: Vec<Concept>,
    pending: Option<(Vec<Concept>, f64)>,
    serial: u64,
    pub now: f64,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_styles_an_older_scene_holds_read_and_write_as_they_were() {
        assert_eq!(Style::default(), Style::Ink);
        for name in ["Ink", "Off", "Pastel", "Chalk", "Marker"] {
            let encoded = format!("\"{name}\"");
            let style: Style = serde_json::from_str(&encoded).unwrap();
            assert_eq!(serde_json::to_string(&style).unwrap(), encoded);
        }
    }
    #[test]
    fn the_motifs_an_older_scene_holds_read_and_write_as_they_were() {
        let empty = serde_json::to_string(&Garden::default()).unwrap();
        assert_eq!(
            empty,
            r#"{"layers":[],"desired":[],"pending":null,"serial":0,"now":0.0}"#
        );
        let garden: Garden = serde_json::from_str(&empty).unwrap();
        assert_eq!(garden, Garden::default());
    }
}
