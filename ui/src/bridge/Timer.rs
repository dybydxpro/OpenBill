use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use super::ui_queue::invoke_from_event_loop;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimerMode {
    SingleShot,
    Repeated,
}

thread_local! {

    static CALLBACKS: RefCell<HashMap<u64, Rc<dyn Fn()>>> = RefCell::default();
    static NEXT_ID: std::cell::Cell<u64> = const { std::cell::Cell::new(1) };

    static PENDING: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
}

#[derive(Default)]
pub struct Timer {
    running: RefCell<Option<(u64, Arc<AtomicBool>)>>,
}

impl Timer {
    pub fn start(&self, mode: TimerMode, interval: Duration, callback: impl Fn() + 'static) {
        self.stop();
        let id = NEXT_ID.with(|n| n.replace(n.get() + 1));
        let stopped = Arc::new(AtomicBool::new(false));
        *self.running.borrow_mut() = Some((id, stopped.clone()));
        CALLBACKS.with(|c| c.borrow_mut().insert(id, Rc::new(callback)));
        std::thread::spawn(move || {
            loop {
                std::thread::sleep(interval);
                if stopped.load(Ordering::SeqCst) {
                    break;
                }
                let fire = move || {
                    let f = CALLBACKS.with(|c| {
                        let mut map = c.borrow_mut();
                        match mode {
                            TimerMode::SingleShot => map.remove(&id),
                            TimerMode::Repeated => map.get(&id).cloned(),
                        }
                    });
                    if let Some(f) = f {
                        f();
                    }
                };
                if invoke_from_event_loop(fire).is_err() || mode == TimerMode::SingleShot {
                    break;
                }
            }
        });
    }

    pub fn stop(&self) {
        if let Some((id, stopped)) = self.running.borrow_mut().take() {
            stopped.store(true, Ordering::SeqCst);

            let _ = CALLBACKS.try_with(|c| c.borrow_mut().remove(&id));
        }
    }

    pub fn single_shot(delay: Duration, callback: impl FnOnce() + 'static) {
        let id = NEXT_ID.with(|n| n.replace(n.get() + 1));
        let once = RefCell::new(Some(callback));
        CALLBACKS.with(|c| {
            c.borrow_mut().insert(
                id,
                Rc::new(move || {
                    if let Some(f) = once.borrow_mut().take() {
                        f();
                    }
                }),
            )
        });
        PENDING.with(|p| p.borrow_mut().push(id));
        std::thread::spawn(move || {
            std::thread::sleep(delay);
            let _ = invoke_from_event_loop(move || {
                PENDING.with(|p| p.borrow_mut().retain(|x| *x != id));
                if let Some(f) = CALLBACKS.with(|c| c.borrow_mut().remove(&id)) {
                    f();
                }
            });
        });
    }

    #[cfg(test)]
    pub fn run_single_shots() {
        while let Some(id) = PENDING.with(|p| {
            let mut p = p.borrow_mut();
            (!p.is_empty()).then(|| p.remove(0))
        }) {
            if let Some(f) = CALLBACKS.with(|c| c.borrow_mut().remove(&id)) {
                f();
            }
        }
    }
}

impl Drop for Timer {
    fn drop(&mut self) {
        self.stop();
    }
}
