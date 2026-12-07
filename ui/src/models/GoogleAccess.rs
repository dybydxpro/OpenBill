pub type GoogleTokenDone = Box<dyn FnOnce(Result<String, String>) + Send>;

pub struct GoogleAccess {
    pub authorize: fn(interactive: bool, done: GoogleTokenDone),
    pub forget: fn(),
}
