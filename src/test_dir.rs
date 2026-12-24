//! Temporary folders for the tests.

use std::cell::RefCell;
use std::path::PathBuf;

/// The folders of one test. The test runner gives each test its own thread.
struct Folders(Vec<PathBuf>);

impl Drop for Folders {
    fn drop(&mut self) {
        for dir in &self.0 {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

thread_local! {
    static FOLDERS: RefCell<Folders> = const { RefCell::new(Folders(Vec::new())) };
}

/// A path for one test. No folder is there yet.
/// The folder is removed when the thread of the test ends, also after a failed test.
pub fn path(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("vinyl-slicer-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    FOLDERS.with_borrow_mut(|f| f.0.push(dir.clone()));
    dir
}

/// A new empty folder for one test. See [`path`].
pub fn folder(name: &str) -> PathBuf {
    let dir = path(name);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_failed_test_leaves_no_folder() {
    let (send, receive) = std::sync::mpsc::channel();
    let failed = std::thread::spawn(move || {
        let dir = folder("failed-test");
        std::fs::write(dir.join("side.wav"), "x").unwrap();
        send.send((dir.clone(), dir.is_dir())).unwrap();
        // Unwinds like a failed test, but prints no message.
        std::panic::resume_unwind(Box::new("failed"));
    })
    .join();
    assert!(failed.is_err());
    let (dir, was_there) = receive.recv().unwrap();
    assert!(was_there);
    assert!(!dir.exists());
}
