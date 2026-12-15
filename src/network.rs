//! Whether the machine can reach the internet, as NetworkManager sees it.
//!
//! NetworkManager checks the connection now and then, and tells over D-Bus
//! when the result changes, so a screenshot taken offline is sent as soon as
//! the connection is back, without trying again and again in the meantime.
//! Without NetworkManager the state stays unknown and screenshots are sent
//! right away.

use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    Online,
    Offline,
    Unknown,
}

#[derive(Clone)]
pub struct Network {
    shared: Arc<(Mutex<State>, Condvar)>,
}

// NMConnectivityState
const NM_CONNECTIVITY_UNKNOWN: u32 = 0;
const NM_CONNECTIVITY_FULL: u32 = 4;

fn from_connectivity(c: u32) -> State {
    match c {
        NM_CONNECTIVITY_FULL => State::Online,
        // connectivity checking is turned off: NetworkManager cannot tell
        NM_CONNECTIVITY_UNKNOWN => State::Unknown,
        _ => State::Offline, // none, portal, limited
    }
}

impl Network {
    /// Starts following NetworkManager in a thread of its own.
    pub fn start() -> Network {
        let network = Network { shared: Arc::new((Mutex::new(State::Unknown), Condvar::new())) };
        let n = network.clone();
        thread::Builder::new()
            .name("network".into())
            .spawn(move || n.follow())
            .expect("cannot start a thread");
        network
    }

    pub fn state(&self) -> State {
        *self.shared.0.lock().unwrap()
    }

    /// Waits until the machine is not known to be offline, for at most
    /// `limit`. Returns false if it was still offline then.
    pub fn wait_online(&self, limit: Duration) -> bool {
        let (lock, changed) = &*self.shared;
        let guard = lock.lock().unwrap();
        let (guard, _) = changed.wait_timeout_while(guard, limit, |s| *s == State::Offline).unwrap();
        *guard != State::Offline
    }

    fn set(&self, state: State) {
        let (lock, changed) = &*self.shared;
        let mut guard = lock.lock().unwrap();
        if *guard != state {
            let what = match state {
                State::Online => "online",
                State::Offline => "offline",
                State::Unknown => "unknown",
            };
            println!("INFO network: {what}");
            *guard = state;
            changed.notify_all();
        }
    }

    fn follow(&self) {
        let mut said = false;
        loop {
            if let Err(e) = self.follow_network_manager() {
                if !said {
                    println!("INFO cannot follow NetworkManager ({e}); screenshots are sent without checking the network");
                    said = true;
                }
            }
            // NetworkManager went away or is not there: send without waiting.
            self.set(State::Unknown);
            thread::sleep(Duration::from_secs(60));
        }
    }

    fn follow_network_manager(&self) -> zbus::Result<()> {
        let conn = zbus::blocking::Connection::system()?;
        let proxy = zbus::blocking::Proxy::new(
            &conn,
            "org.freedesktop.NetworkManager",
            "/org/freedesktop/NetworkManager",
            "org.freedesktop.NetworkManager",
        )?;
        // Listen before reading, so that no change is missed in between.
        let changes = proxy.receive_property_changed::<u32>("Connectivity");
        self.set(from_connectivity(proxy.get_property::<u32>("Connectivity")?));
        for change in changes {
            if let Ok(c) = change.get() {
                self.set(from_connectivity(c));
            }
        }
        Ok(())
    }
}
