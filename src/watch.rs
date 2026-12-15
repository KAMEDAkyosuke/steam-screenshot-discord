//! Watching Steam's screenshot folders with inotify.

use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::Duration;

use inotify::{EventMask, Inotify, WatchDescriptor, WatchMask};

use crate::network::Network;
use crate::queue::Queue;
use crate::{discord, sender, Config};

struct Watcher<'a> {
    config: &'a Config,
    queue: &'a Queue,
    inotify: Inotify,
    dirs: HashMap<WatchDescriptor, PathBuf>,
    seen: HashSet<PathBuf>,
}

pub fn run(config: &Config, client: &discord::Client) -> Result<(), String> {
    let userdata = &config.steam.userdata;
    while !userdata.is_dir() {
        println!("INFO waiting for {}", userdata.display());
        sleep(Duration::from_secs(30));
    }
    let inotify = Inotify::init().map_err(|e| format!("inotify: {e}"))?;
    let queue = Queue::open();
    let network = Network::start();
    let mut w = Watcher { config, queue: &queue, inotify, dirs: HashMap::new(), seen: HashSet::new() };
    // Screenshots that are already there are not posted, except those left
    // in the queue by the last run.
    w.add(userdata, false);
    println!(
        "INFO version {} watching {} folders under {} ({} screenshots already there, {} waiting to be posted)",
        env!("CARGO_PKG_VERSION"),
        w.dirs.len(),
        userdata.display(),
        w.seen.len(),
        queue.len()
    );
    std::thread::scope(|s| {
        std::thread::Builder::new()
            .name("sender".into())
            .spawn_scoped(s, || sender::run(config, client, &queue, &network))
            .map_err(|e| format!("cannot start a thread: {e}"))?;
        w.run()
    })
}

impl Watcher<'_> {
    /// Watches `path` and the folders below it that lead to screenshots, and
    /// takes note of (or posts) the screenshots already in them.
    fn add(&mut self, path: &Path, post_existing: bool) {
        if !self.config.steam.is_watch_dir(path) {
            return;
        }
        let mask = WatchMask::CLOSE_WRITE | WatchMask::MOVED_TO | WatchMask::CREATE;
        match self.inotify.watches().add(path, mask) {
            Ok(wd) => {
                self.dirs.insert(wd, path.to_path_buf());
            }
            Err(e) => {
                println!("WARNING cannot watch {}: {e}", path.display());
                return;
            }
        }
        let Ok(entries) = std::fs::read_dir(path) else { return };
        for entry in entries.flatten() {
            let child = entry.path();
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                self.add(&child, post_existing);
            } else if self.config.steam.is_screenshot(&child) {
                self.found(child, post_existing);
            }
        }
    }

    fn found(&mut self, path: PathBuf, post: bool) {
        if self.seen.insert(path.clone()) && post {
            self.queue.push(path);
        }
    }

    fn run(&mut self) -> Result<(), String> {
        let mut buffer = [0u8; 64 * 1024];
        loop {
            let events: Vec<(WatchDescriptor, EventMask, Option<OsString>)> = self
                .inotify
                .read_events_blocking(&mut buffer)
                .map_err(|e| format!("inotify: {e}"))?
                .map(|e| (e.wd, e.mask, e.name.map(|n| n.to_os_string())))
                .collect();
            for (wd, mask, name) in events {
                if mask.contains(EventMask::Q_OVERFLOW) {
                    println!("WARNING missed events, looking through all folders again");
                    let userdata = self.config.steam.userdata.clone();
                    self.add(&userdata, true);
                    continue;
                }
                if mask.contains(EventMask::IGNORED) {
                    self.dirs.remove(&wd);
                    continue;
                }
                let (Some(base), Some(name)) = (self.dirs.get(&wd), name) else { continue };
                let path = base.join(name);
                if mask.contains(EventMask::ISDIR) {
                    if mask.intersects(EventMask::CREATE | EventMask::MOVED_TO) {
                        // e.g. the first screenshot of a game: its folder is
                        // new, and the image may already be in it
                        self.add(&path, true);
                    }
                } else if mask.intersects(EventMask::CLOSE_WRITE | EventMask::MOVED_TO)
                    && self.config.steam.is_screenshot(&path)
                {
                    self.found(path, true);
                }
            }
        }
    }
}
