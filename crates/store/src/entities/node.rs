use rustnx::data::Entity;

/// Read model of `nodes` without the `geom` column.
#[derive(Debug, Clone, PartialEq, Entity)]
#[entity(table = "nodes")]
pub(crate) struct NodeRow {
    #[key]
    pub id: String,
    pub name: String,
    pub node_type: String,
    pub region_code: Option<String>,
}
