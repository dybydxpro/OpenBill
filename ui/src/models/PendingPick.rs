use crate::models::Ctx;
use std::path::PathBuf;
use std::rc::Rc;

pub(crate) type PickAction = Box<dyn FnOnce(&Rc<Ctx>, PathBuf)>;

pub struct PendingPick {
    pub(crate) dir: PathBuf,
    pub(crate) places: Vec<(String, PathBuf)>,
    pub(crate) extensions: Vec<String>,
    pub(crate) entries: Vec<(PathBuf, bool)>,
    pub(crate) folder_mode: bool,
    pub(crate) action: PickAction,
}
