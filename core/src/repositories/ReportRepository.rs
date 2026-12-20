use rusqlite::Connection;

use crate::libraries::Result;
use crate::models::OrderStatus;

pub(crate) struct ReportRepository<'a> {
    conn: &'a Connection,
}

impl<'a> ReportRepository<'a> {
    pub(crate) fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    pub(crate) fn totals_between(
        &self,
        from: &str,
        to: &str,
        statuses: &str,
    ) -> Result<(i64, i64)> {
        Ok(self.conn.query_row(
            &format!(
                "SELECT COALESCE(SUM(total_cents),0), COUNT(*) FROM orders
                 WHERE order_date >= ?1 AND order_date < ?2 AND status IN ({statuses})"
            ),
            [from, to],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?)
    }

    pub(crate) fn outstanding(&self) -> Result<(i64, i64)> {
        Ok(self.conn.query_row(
            "SELECT COALESCE(SUM(total_cents),0), COUNT(*) FROM orders WHERE status = 'confirmed'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?)
    }

    pub(crate) fn overdue(&self, today: &str) -> Result<(i64, i64)> {
        Ok(self.conn.query_row(
            "SELECT COALESCE(SUM(total_cents),0), COUNT(*) FROM orders
             WHERE status = 'confirmed' AND due_date < ?1",
            [today],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?)
    }

    pub(crate) fn status_count(&self, status: OrderStatus) -> Result<i64> {
        Ok(self.conn.query_row(
            "SELECT COUNT(*) FROM orders WHERE status = ?1",
            [status.as_str()],
            |r| r.get(0),
        )?)
    }
}
