//! Posts the queued screenshots in order, when the network is there.

use std::path::Path;
use std::thread::sleep;
use std::time::Duration;

use crate::discord::{self, SendError};
use crate::network::{Network, State};
use crate::queue::Queue;
use crate::{post_screenshot, Config};

/// How long to trust NetworkManager's "offline" before trying anyway: its
/// check could fail while Discord is reachable.
const OFFLINE_LIMIT: Duration = Duration::from_secs(10 * 60);
const FIRST_RETRY: Duration = Duration::from_secs(5);
const LAST_RETRY: Duration = Duration::from_secs(5 * 60);

/// Deletes a posted screenshot and its thumbnail from this machine.
fn delete(path: &Path) {
    let thumbnail = path.parent().zip(path.file_name()).map(|(dir, name)| dir.join("thumbnails").join(name));
    for p in std::iter::once(path.to_path_buf()).chain(thumbnail) {
        match std::fs::remove_file(&p) {
            Ok(()) => println!("INFO deleted {}", p.display()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => println!("WARNING cannot delete {}: {e}", p.display()),
        }
    }
}

pub fn run(config: &Config, client: &discord::Client, queue: &Queue, network: &Network) {
    let mut retry = FIRST_RETRY;
    loop {
        let path = queue.front();
        if !path.is_file() {
            println!("WARNING {} is gone; not posted", path.display());
            queue.remove(&path);
            continue;
        }
        // Steam may update screenshots.vdf (used for non-Steam game names)
        // just after the image is written.
        sleep(Duration::from_secs(1));

        if network.state() == State::Offline {
            println!("INFO offline; {} screenshot(s) waiting for the network", queue.len());
            if !network.wait_online(OFFLINE_LIMIT) {
                println!("INFO still offline after {} minutes; trying anyway", OFFLINE_LIMIT.as_secs() / 60);
            }
        }

        match post_screenshot(config, client, &path) {
            Ok(()) => {
                println!("INFO posted {} ({})", path.display(), crate::message(config, &path));
                queue.remove(&path);
                retry = FIRST_RETRY;
                if config.delete_after_post {
                    delete(&path);
                }
            }
            Err(SendError::Permanent(e)) => {
                println!("ERROR could not post {}: {e}", path.display());
                queue.remove(&path);
            }
            Err(SendError::Transient(e)) => {
                // If the network is gone, the next round waits for it instead.
                if network.state() != State::Offline {
                    println!("WARNING could not post {} ({e}); retrying in {} s", path.display(), retry.as_secs());
                    sleep(retry);
                    retry = (retry * 2).min(LAST_RETRY);
                } else {
                    println!("WARNING could not post {} ({e})", path.display());
                }
            }
        }
    }
}
