use std::path::Path;

use domain::CommodityCode;
use serde::Deserialize;

use crate::IngestError;

const DEFAULT_MAPPINGS: &str = include_str!("../mappings/default.json");

#[derive(Debug, Clone, Deserialize)]
pub struct CommodityMapping {
    pub code: CommodityCode,
    pub keywords: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NodeMapping {
    pub id: String,
    pub keywords: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct VariantMapping {
    pub id: String,
    pub keywords: Vec<String>,
}

/// Variant recorded when no variant keyword matches.
pub const DEFAULT_VARIANT: &str = "standard";

/// Raw-label to canonical-id dictionary for one family of sources.
#[derive(Debug, Clone, Deserialize)]
pub struct SourceMappings {
    #[serde(default)]
    pub description: Option<String>,
    pub commodities: Vec<CommodityMapping>,
    pub nodes: Vec<NodeMapping>,
    #[serde(default)]
    pub variants: Vec<VariantMapping>,
}

impl SourceMappings {
    /// The mappings shipped with this crate (`mappings/default.json`).
    pub fn embedded_default() -> Self {
        Self::from_json(DEFAULT_MAPPINGS).expect("embedded mappings/default.json is valid")
    }

    pub fn from_json(json: &str) -> Result<Self, IngestError> {
        serde_json::from_str(json)
            .map_err(|error| IngestError::new(format!("invalid source mappings: {error}")))
    }

    pub fn from_file(path: impl AsRef<Path>) -> Result<Self, IngestError> {
        let path = path.as_ref();
        let json = std::fs::read_to_string(path).map_err(|error| {
            IngestError::new(format!("cannot read {}: {error}", path.display()))
        })?;
        Self::from_json(&json)
    }

    /// Canonical commodity for a raw label; a label that already is a known code maps to itself.
    pub fn commodity(&self, raw: &str) -> Option<CommodityCode> {
        let normalized = normalize(raw);
        self.commodities
            .iter()
            .find(|entry| {
                entry.code.as_str() == normalized || contains_any(&normalized, &entry.keywords)
            })
            .map(|entry| entry.code.clone())
    }

    /// Canonical node id for a raw region or market label.
    pub fn node(&self, raw: &str) -> Option<String> {
        let normalized = normalize(raw);
        self.nodes
            .iter()
            .find(|entry| entry.id == normalized || contains_any(&normalized, &entry.keywords))
            .map(|entry| entry.id.clone())
    }
}

impl SourceMappings {
    /// Canonical variant for a raw label, e.g. `curly` for "Cabai Merah Keriting";
    /// [`DEFAULT_VARIANT`] when nothing matches.
    pub fn variant(&self, raw: &str) -> String {
        let normalized = normalize(raw);
        self.variants
            .iter()
            .find(|entry| contains_any(&normalized, &entry.keywords))
            .map_or_else(|| DEFAULT_VARIANT.to_string(), |entry| entry.id.clone())
    }
}

fn normalize(raw: &str) -> String {
    raw.trim().to_lowercase()
}

fn contains_any(haystack: &str, keywords: &[String]) -> bool {
    keywords
        .iter()
        .any(|keyword| haystack.contains(&keyword.to_lowercase()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn code(value: &str) -> Option<CommodityCode> {
        Some(CommodityCode::new(value).unwrap())
    }

    #[test]
    fn maps_source_commodity_labels() {
        let mappings = SourceMappings::embedded_default();
        assert_eq!(
            mappings.commodity("Cabai Merah Keriting"),
            code("red_chili")
        );
        assert_eq!(
            mappings.commodity("Cabai Rawit Merah"),
            code("birds_eye_chili")
        );
        assert_eq!(mappings.commodity("Bawang Merah"), code("shallot"));
        assert_eq!(mappings.commodity("Sawi"), code("leafy_greens"));
        assert_eq!(mappings.commodity("shallot"), code("shallot"));
        assert_eq!(mappings.commodity("Kentang"), None);
    }

    #[test]
    fn maps_source_variant_labels() {
        let mappings = SourceMappings::embedded_default();
        assert_eq!(mappings.variant("Cabai Merah Keriting "), "curly");
        assert_eq!(mappings.variant("Cabai Merah Besar"), "large");
        assert_eq!(mappings.variant("Cabai Rawit Merah"), "red");
        assert_eq!(mappings.variant("Cabai Rawit Hijau"), "green");
        assert_eq!(mappings.variant("Bawang Merah Ukuran Sedang"), "medium");
        assert_eq!(mappings.variant("Bawang Merah"), DEFAULT_VARIANT);
    }

    #[test]
    fn maps_source_node_labels() {
        let mappings = SourceMappings::embedded_default();
        assert_eq!(mappings.node("Kab. Garut").as_deref(), Some("garut"));
        assert_eq!(mappings.node("Kab. Cianjur").as_deref(), Some("cianjur"));
        assert_eq!(
            mappings.node("Pasar Induk Kramat Jati").as_deref(),
            Some("kramat_jati")
        );
        assert_eq!(
            mappings.node("Pasar Induk Caringin").as_deref(),
            Some("caringin")
        );
        assert_eq!(
            mappings.node("Pasar Induk Gedebage").as_deref(),
            Some("gedebage")
        );
    }

    #[test]
    fn retail_market_with_similar_name_is_not_the_wholesale_market() {
        let mappings = SourceMappings::embedded_default();
        assert_eq!(mappings.node("Pasar Kramat Jati"), None);
        assert_eq!(mappings.node("Kota Bandung"), None);
    }
}
