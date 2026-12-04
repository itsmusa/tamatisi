pub mod fsutil;
pub mod history;
pub mod settings;
pub mod tasks;

use std::sync::mpsc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// How long Quit waits for a writer to finish its last write. A stuck writer
/// is left behind so the process can still exit.
pub(crate) const FLUSH_TIMEOUT: Duration = Duration::from_secs(2);

/// Waits up to `timeout` for `handle` to finish. A thread that is still stuck
/// at the deadline is left detached: the process is exiting, and Quit must not
/// hang on a slow or wedged filesystem.
pub(crate) fn join_with_timeout(handle: JoinHandle<()>, timeout: Duration) -> bool {
    let (done_tx, done_rx) = mpsc::channel();
    let parked = thread::Builder::new()
        .name("writer-flush".into())
        .spawn(move || {
            let _ = handle.join();
            let _ = done_tx.send(());
        });
    match parked {
        Ok(parked) => {
            let finished = done_rx.recv_timeout(timeout).is_ok();
            if finished {
                let _ = parked.join();
            }
            finished
        }
        Err(err) => {
            eprintln!("cannot wait for the writer: {err}");
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn a_stuck_writer_does_not_hold_the_wait_past_the_timeout() {
        let (release_tx, release_rx) = mpsc::channel::<()>();
        let handle = thread::spawn(move || {
            let _ = release_rx.recv();
        });

        let started = Instant::now();
        assert!(!join_with_timeout(handle, Duration::from_millis(100)));
        let elapsed = started.elapsed();
        assert!(elapsed >= Duration::from_millis(100));
        assert!(elapsed < FLUSH_TIMEOUT);

        // Let the parked writer finish so the waiter thread can end too.
        drop(release_tx);
    }
}
