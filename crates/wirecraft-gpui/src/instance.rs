//! One WireCraft at a time: a second launch asks the first to show its window, then quits.

use std::fs::{File, TryLockError};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::time::{Duration, Instant};

use futures::channel::mpsc;

const SHOW: &[u8] = b"wirecraft:show";

pub struct Instance {
    /// Held for as long as the program runs; the system releases it even after a crash.
    _lock: Option<File>,
    /// Gets a message whenever someone launches WireCraft again.
    pub shown: mpsc::UnboundedReceiver<()>,
}

/// `None` when another instance is running and was told to show itself.
pub fn acquire(wait: bool) -> Option<Instance> {
    acquire_in(&wirecraft_core::paths::data_dir(), if wait { Duration::from_secs(10) } else { Duration::ZERO })
}

fn acquire_in(dir: &Path, wait: Duration) -> Option<Instance> {
    let (tx, shown) = mpsc::unbounded();
    let port_file = dir.join("instance.port");
    let _ = std::fs::create_dir_all(dir);
    let Ok(lock) = File::options().create(true).truncate(false).write(true).open(dir.join("instance.lock")) else {
        return Some(Instance { _lock: None, shown });
    };
    let started = Instant::now();
    loop {
        match lock.try_lock() {
            Ok(()) => break,
            Err(TryLockError::WouldBlock) if started.elapsed() < wait => std::thread::sleep(Duration::from_millis(100)),
            Err(TryLockError::WouldBlock) => {
                let port = std::fs::read_to_string(&port_file).ok().and_then(|p| p.trim().parse::<u16>().ok());
                if let Some(mut s) = port.and_then(|p| TcpStream::connect(("127.0.0.1", p)).ok()) {
                    let _ = s.write_all(SHOW);
                }
                return None;
            }
            // locks don't work on this file system: better two windows than none
            Err(TryLockError::Error(_)) => return Some(Instance { _lock: None, shown }),
        }
    }
    if let Ok(l) = TcpListener::bind(("127.0.0.1", 0)) {
        if let Ok(a) = l.local_addr() {
            let _ = std::fs::write(&port_file, a.port().to_string());
        }
        std::thread::spawn(move || {
            for mut s in l.incoming().flatten() {
                let _ = s.set_read_timeout(Some(Duration::from_secs(1)));
                let mut b = [0; SHOW.len()];
                if s.read_exact(&mut b).is_ok() && b == SHOW && tx.unbounded_send(()).is_err() {
                    return;
                }
            }
        });
    }
    Some(Instance { _lock: Some(lock), shown })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_launch_wakes_the_first() {
        let dir = std::env::temp_dir().join(format!("wirecraft-instance-test-{}", std::process::id()));
        let mut first = acquire_in(&dir, Duration::ZERO).unwrap();
        assert!(acquire_in(&dir, Duration::ZERO).is_none());
        let woken = futures::executor::block_on(async { futures::StreamExt::next(&mut first.shown).await });
        assert!(woken.is_some());
        drop(first);
        // the one an update starts waits for the lock instead
        assert!(acquire_in(&dir, Duration::from_secs(2)).is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
