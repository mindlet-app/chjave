//! The time, as Git, OpenPGP and the usage file count it: seconds since
//! 1970.

use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn now() -> u64 {
    since_1970(SystemTime::now()).unwrap_or(0)
}

/// When `file` was last written.
pub(crate) fn written(file: &Path) -> Option<u64> {
    since_1970(fs::metadata(file).ok()?.modified().ok()?)
}

/// None before 1970: the clock of the machine is wrong.
fn since_1970(time: SystemTime) -> Option<u64> {
    let elapsed = time.duration_since(UNIX_EPOCH).ok()?;
    Some(elapsed.as_secs())
}
