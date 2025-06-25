use std::{
    cell::{Ref, RefCell, RefMut},
    path::PathBuf,
    rc::Rc,
    sync::mpsc,
};

use graphemy::SaveFile;

use crate::typeset_thread::TypesetTask;

/// A handle to a [SaveFile] which automatically keeps track of whether it has been modified
/// and updates the typesetter thread data when necessary
#[derive(Debug, Clone)]
pub struct FileHandle {
    filename: Rc<RefCell<Option<PathBuf>>>,
    file: Rc<RefCell<SaveFile>>,
    modified: Rc<RefCell<bool>>,
    typeset_thread: mpsc::SyncSender<TypesetTask>,
}

impl FileHandle {
    /// Creates a new handle
    pub fn new(
        file: SaveFile,
        name: Option<PathBuf>,
        typeset_thread: mpsc::SyncSender<TypesetTask>,
    ) -> Self {
        let _ = typeset_thread.send(TypesetTask::UpdateFile(file.clone()));
        Self {
            filename: Rc::new(RefCell::new(name)),
            file: Rc::new(RefCell::new(file)),
            modified: Rc::new(RefCell::new(false)),
            typeset_thread,
        }
    }

    /// Gets an immutable reference to the save data
    pub fn borrow(&self) -> Ref<SaveFile> {
        self.file.borrow()
    }

    pub fn file_name_mut(&self) -> RefMut<Option<PathBuf>> {
        self.filename.borrow_mut()
    }

    /// Modifies the save data and updates modified flags. Also sends the data to the typesetter thread
    pub fn modify(&self, action: impl FnOnce(&mut SaveFile)) {
        action(&mut self.file.borrow_mut());
        *self.modified.borrow_mut() = true;
        let _ = self
            .typeset_thread
            .send(TypesetTask::UpdateFile(self.file.borrow().clone()));
    }

    /// returns the modified state
    pub fn modified(&self) -> bool {
        *self.modified.borrow()
    }

    /// Clears the modified flag, for use when the file has been saved
    pub fn clear_modified(&self) {
        *self.modified.borrow_mut() = false;
    }
}
