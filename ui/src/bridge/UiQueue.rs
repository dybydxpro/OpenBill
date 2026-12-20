use futures_channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use std::sync::OnceLock;

pub type UiJob = Box<dyn FnOnce() + Send>;

static SENDER: OnceLock<UnboundedSender<UiJob>> = OnceLock::new();

pub struct UiQueue;

impl UiQueue {
    pub fn receiver() -> Option<UnboundedReceiver<UiJob>> {
        let (tx, rx) = unbounded();
        SENDER.set(tx).ok().map(|()| rx)
    }
}

pub fn invoke_from_event_loop(f: impl FnOnce() + Send + 'static) -> Result<(), String> {
    match SENDER.get() {
        Some(tx) => tx
            .unbounded_send(Box::new(f))
            .map_err(|_| "the UI has closed".to_string()),
        None => Err("the UI isn't running".to_string()),
    }
}
