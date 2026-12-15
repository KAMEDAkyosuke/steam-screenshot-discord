//! Screenshots waiting to be posted, kept in a file so that they are still
//! posted after a restart:
//!   ~/.local/state/steam-screenshot-discord/queue  (one path per line)

use std::collections::VecDeque;
use std::ffi::OsStr;
use std::fs;
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex};

pub struct Queue {
    file: Option<PathBuf>,
    items: Mutex<VecDeque<PathBuf>>,
    added: Condvar,
}

impl Queue {
    /// Opens the queue file, keeping the screenshots in it that still exist.
    pub fn open() -> Queue {
        let file = state_dir().map(|d| d.join("queue"));
        let items: VecDeque<PathBuf> = file
            .as_ref()
            .and_then(|f| fs::read(f).ok())
            .map(|data| {
                data.split(|&b| b == b'\n')
                    .filter(|l| !l.is_empty())
                    .map(|l| PathBuf::from(OsStr::from_bytes(l)))
                    .filter(|p| p.is_file())
                    .collect()
            })
            .unwrap_or_default();
        Queue { file, items: Mutex::new(items), added: Condvar::new() }
    }

    pub fn len(&self) -> usize {
        self.items.lock().unwrap().len()
    }

    pub fn push(&self, path: PathBuf) {
        let mut items = self.items.lock().unwrap();
        if !items.contains(&path) {
            items.push_back(path);
            self.save(&items);
            self.added.notify_all();
        }
    }

    /// The oldest screenshot, waiting for one if there is none.
    pub fn front(&self) -> PathBuf {
        let items = self.items.lock().unwrap();
        let items = self.added.wait_while(items, |i| i.is_empty()).unwrap();
        items[0].clone()
    }

    pub fn remove(&self, path: &Path) {
        let mut items = self.items.lock().unwrap();
        items.retain(|p| p != path);
        self.save(&items);
    }

    fn save(&self, items: &VecDeque<PathBuf>) {
        let Some(file) = &self.file else { return };
        let result = (|| {
            if let Some(dir) = file.parent() {
                fs::create_dir_all(dir)?;
            }
            let tmp = file.with_extension("tmp");
            let mut f = fs::File::create(&tmp)?;
            for p in items {
                f.write_all(p.as_os_str().as_bytes())?;
                f.write_all(b"\n")?;
            }
            f.sync_all()?;
            fs::rename(&tmp, file)
        })();
        if let Err(e) = result {
            println!("WARNING cannot save the queue to {}: {e}", file.display());
        }
    }
}

fn state_dir() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_STATE_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))?;
    Some(base.join("steam-screenshot-discord"))
}
