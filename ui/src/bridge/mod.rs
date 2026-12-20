#[path = "Globals.rs"]
mod globals;
#[path = "Rows.rs"]
mod rows;
#[path = "Store.rs"]
mod store;
#[path = "Timer.rs"]
mod timer;
#[path = "UiQueue.rs"]
mod ui_queue;

pub use globals::*;
pub use rows::*;
pub use store::{Global, Handle, MainWindow, Store};
pub use timer::{Timer, TimerMode};
pub use ui_queue::{UiQueue, invoke_from_event_loop};

pub type SharedString = String;

pub type ModelRc<T> = Vec<T>;

pub type Image = String;

pub type Color = String;

macro_rules! global {
    (
        $(#[$meta:meta])*
        pub struct $name:ident {
            $( $(#[$fmeta:meta])* $field:ident : $ty:ty = $default:expr ),* $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(Clone, Debug, PartialEq)]
        pub struct $name {
            $( $(#[$fmeta])* pub $field: $ty ),*
        }

        impl Default for $name {
            fn default() -> Self {
                Self { $( $field: $default ),* }
            }
        }

        impl $crate::bridge::Global for $name {
            fn cell(store: &$crate::bridge::Store) -> &std::cell::RefCell<Self> {
                paste::paste! { &store.[<$name:snake>] }
            }
        }

        paste::paste! {
            #[allow(dead_code)]
            impl $crate::bridge::Handle<$name> {
                $(
                    pub fn [<get_ $field>](&self) -> $ty {
                        self.read().$field.clone()
                    }
                    pub fn [<set_ $field>](&self, value: $ty) {
                        let changed = {
                            let mut s = self.write_quiet();
                            if s.$field != value {
                                s.$field = value;
                                true
                            } else {
                                false
                            }
                        };
                        if changed {
                            self.changed();
                        }
                    }
                )*
            }
        }
    };
}

macro_rules! callbacks {
    (
        pub struct $name:ident for $target:ident {
            $( fn $cb:ident ( $( $arg:ident : $aty:ty ),* ) $( -> $ret:ty )? ; )*
        }
    ) => {
        #[derive(Default)]
        pub struct $name {
            $( $cb: std::cell::RefCell<Option<std::rc::Rc<dyn Fn($($aty),*) $( -> $ret )?>>> ),*
        }

        paste::paste! {
            #[allow(dead_code)]
            impl $crate::bridge::Handle<$target> {
                $(
                    pub fn [<on_ $cb>](&self, f: impl Fn($($aty),*) $( -> $ret )? + 'static) {
                        *self.store().[<$name:snake>].$cb.borrow_mut() = Some(std::rc::Rc::new(f));
                    }
                    pub fn [<invoke_ $cb>](&self $(, $arg: $aty)*) $( -> $ret )? {
                        let f = self.store().[<$name:snake>].$cb.borrow().clone();
                        match f {
                            Some(f) => f($($arg),*),
                            None => Default::default(),
                        }
                    }
                )*
            }
        }
    };
}

pub(crate) use callbacks;
pub(crate) use global;
