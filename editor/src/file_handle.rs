use std::{
    cell::{Ref, RefCell, RefMut},
    rc::Rc,
    sync::mpsc,
};

use graphemy::SaveFile;

use crate::typeset_thread::TypesetTask;

#[derive(Debug, Clone)]
pub struct FileHandle {
    file: Rc<RefCell<SaveFile>>,
    modified: Rc<RefCell<bool>>,
    typeset_thread: mpsc::SyncSender<TypesetTask>,
}

impl FileHandle {
    pub fn new(file: SaveFile, typeset_thread: mpsc::SyncSender<TypesetTask>) -> Self {
        let _ = typeset_thread.send(TypesetTask::UpdateFile(file.clone()));
        Self {
            file: Rc::new(RefCell::new(file)),
            modified: Rc::new(RefCell::new(false)),
            typeset_thread,
        }
    }

    pub fn borrow(&self) -> Ref<SaveFile> {
        self.file.borrow()
    }

    pub fn modify(&self, action: impl FnOnce(&mut SaveFile)) {
        action(&mut self.file.borrow_mut());
        *self.modified.borrow_mut() = true;
        let _ = self
            .typeset_thread
            .send(TypesetTask::UpdateFile(self.file.borrow().clone()));
    }

    pub fn modified(&self) -> bool {
        *self.modified.borrow()
    }

    pub fn clear_modified(&self) {
        *self.modified.borrow_mut() = false;
    }
}
