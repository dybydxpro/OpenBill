use crate::models::ItemDraft;

#[derive(Default)]
pub struct OrderDraft {
    pub id: Option<i64>,
    pub items: Vec<ItemDraft>,
    pub symbol: String,
}
