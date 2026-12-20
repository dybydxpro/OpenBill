use super::support::TestApp;
use crate::bridge::DashboardState;

#[test]
fn an_empty_database_shows_the_getting_started_state() {
    let app = TestApp::signed_in();
    let s = app.ui().global::<DashboardState>().read().clone();
    assert!(s.empty);
    assert!(s.recent.is_empty());
    assert!(!s.kpis.is_empty());
}
