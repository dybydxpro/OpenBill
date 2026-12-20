use app_core::models::OrderStatus;

pub(crate) struct StatusIndex;

impl StatusIndex {
    pub(crate) fn of(s: OrderStatus) -> i32 {
        OrderStatus::ALL.iter().position(|x| *x == s).unwrap_or(0) as i32
    }

    pub(crate) fn status(i: i32) -> OrderStatus {
        OrderStatus::ALL
            .get(i.max(0) as usize)
            .copied()
            .unwrap_or(OrderStatus::Draft)
    }
}
