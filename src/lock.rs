//! The workspace write lock (KTD15): one advisory file lock at `.sigil/cache/.write.lock` that every writer of
//! `.sigil/` takes first, so load, heal and write of one writer never interleave with another's. Readers
//! (`check`, `brief`, `map`, `fmt --check`) take no lock; they rely on the atomic writes in `store::write_atomic`.
use std::fs::{File, OpenOptions, TryLockError};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// How long the CLI waits for a busy lock before it gives up (exit code 2).
pub const DEFAULT_WAIT: Duration = Duration::from_secs(10);
/// How often a waiting writer retries `try_lock`.
pub const POLL: Duration = Duration::from_millis(50);

/// Workspace-relative path of the lock file, as quoted in the "workspace busy" error.
pub const LOCK_FILE: &str = ".sigil/cache/.write.lock";

/// Held until dropped: closing the file releases the advisory lock, also when the process is killed.
/// The lock file itself is never deleted.
#[derive(Debug)]
pub struct WriteLock {
    _file: File,
    path: PathBuf,
}

impl WriteLock {
    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// Take the workspace write lock, polling every `POLL` for up to `wait` (at least one attempt is always made).
/// Creates `.sigil/cache/` if absent and opens the lock file without truncating it. On timeout nothing has been
/// written by the caller, which the error says.
pub fn acquire(root: &Path, wait: Duration) -> Result<WriteLock, String> {
    let path = root.join(LOCK_FILE);
    std::fs::create_dir_all(path.parent().expect("lock file has a parent")).map_err(|e| format!("cannot create {}: {e}", path.parent().unwrap().display()))?;
    let file = OpenOptions::new().read(true).write(true).create(true).truncate(false).open(&path).map_err(|e| format!("cannot open {LOCK_FILE}: {e}"))?;
    let start = Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(WriteLock { _file: file, path }),
            Err(TryLockError::Error(e)) => return Err(format!("cannot lock {LOCK_FILE}: {e}")),
            Err(TryLockError::WouldBlock) => {
                let left = wait.saturating_sub(start.elapsed());
                if left.is_zero() {
                    return Err(format!(
                        "workspace busy: another sigil writer holds {LOCK_FILE} (waited {:.1}s); nothing was written, retry in a moment",
                        wait.as_secs_f64()
                    ));
                }
                std::thread::sleep(POLL.min(left));
            }
        }
    }
}
