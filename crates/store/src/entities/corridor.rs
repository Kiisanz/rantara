use rustnx::data::Entity;

#[derive(Debug, Clone, PartialEq, Entity)]
#[entity(table = "corridors")]
pub(crate) struct CorridorRow {
    #[key]
    pub id: String,
    pub name: String,
    pub description: Option<String>,
}
