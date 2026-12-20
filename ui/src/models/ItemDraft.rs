#[derive(Default)]
pub struct ItemDraft {
    pub description: String,
    pub quantity: String,
    pub price: String,
    pub item_id: Option<i64>,
    pub batch_id: Option<i64>,
    pub batch_ids: Vec<i64>,
}
