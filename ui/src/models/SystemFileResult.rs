#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SystemFileResult {
    Done(String),
    Cancelled,
    Error(String),
}
