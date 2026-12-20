use crate::models::Ctx;
use std::cell::RefCell;
use std::rc::Rc;

thread_local! {
    static CTX: RefCell<Option<Rc<Ctx>>> = const { RefCell::new(None) };
}

pub(crate) struct BackgroundTask;

impl BackgroundTask {
    pub(crate) fn attach(ctx: &Rc<Ctx>) {
        CTX.with(|c| *c.borrow_mut() = Some(ctx.clone()));
    }

    pub(crate) fn on_ui(f: impl FnOnce(&Rc<Ctx>) + Send + 'static) {
        let _ = crate::bridge::invoke_from_event_loop(move || {
            if let Some(ctx) = CTX.with(|c| c.borrow().clone()) {
                f(&ctx);
            }
        });
    }

    pub(crate) fn run<T: Send + 'static>(
        work: impl FnOnce() -> T + Send + 'static,
        done: impl FnOnce(&Rc<Ctx>, T) + Send + 'static,
    ) {
        std::thread::spawn(move || {
            let result = work();
            Self::on_ui(move |ctx| done(ctx, result));
        });
    }
}
