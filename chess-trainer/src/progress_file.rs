//! Keeps the player's progress in a small text file without ever losing it
//! silently: a new version replaces the old one only when completely written, and
//! a file that cannot be understood is moved aside and reported, not overwritten.

use std::fs::{self, File};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

const HOUR: u64 = 3600;

/// When something reviewed at `now` comes back. A few hours short of whole days,
/// so that practising at about the same time every day finds the reviews ready.
pub fn due_after(wait_days: u32, now: u64) -> u64 {
    now.saturating_add((u64::from(wait_days) * 24).saturating_sub(6) * HOUR)
}

/// Progress that can be written as text and read back.
pub trait Progress: Default {
    /// What the progress is about, for messages, e.g. `"puzzle"`.
    const WHAT: &str;

    /// The whole content of the file.
    fn to_text(&self) -> String;

    /// Reads [`Progress::to_text`]'s format; on a mistake, its line number.
    /// Must notice a file that was cut off.
    fn parse(text: &str) -> Result<Self, usize>;
}

/// Progress together with the file it is kept in.
#[derive(Debug)]
pub struct ProgressFile<T> {
    /// The results; call [`ProgressFile::save`] after changing them.
    pub log: T,
    path: PathBuf,
    /// False if the existing file could be neither read nor moved aside:
    /// saving would destroy it.
    may_write: bool,
}

impl<T: Progress> ProgressFile<T> {
    /// Opens `path`, starting afresh if there is no such file. The second value
    /// is a warning for the player if the file was unusable.
    pub fn open(path: PathBuf, now: u64) -> (ProgressFile<T>, Option<String>) {
        let fresh = |path, may_write| ProgressFile {
            log: T::default(),
            path,
            may_write,
        };
        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return (fresh(path, true), None),
            Err(e) => {
                let warning = format!(
                    "Cannot read {}: {e}. Results will not be saved until you restart.",
                    path.display()
                );
                return (fresh(path, false), Some(warning));
            }
        };
        let parsed = std::str::from_utf8(&bytes)
            .map_err(|_| 1)
            .and_then(T::parse);
        let line = match parsed {
            Ok(log) => {
                let file = ProgressFile {
                    log,
                    path,
                    may_write: true,
                };
                return (file, None);
            }
            Err(line) => line,
        };
        let damaged = format!("{} is damaged (line {line}).", path.display());
        match move_aside(&path, now) {
            Ok(kept) => {
                let warning = format!(
                    "{damaged} It was kept as {}, and your {} progress starts again.",
                    kept.display(),
                    T::WHAT
                );
                (fresh(path, true), Some(warning))
            }
            Err(e) => {
                let warning = format!(
                    "{damaged} It could not be moved aside ({e}), so new results will not be saved."
                );
                (fresh(path, false), Some(warning))
            }
        }
    }

    /// Writes the results. A crash half-way leaves the previous file intact,
    /// because the new one only replaces it when complete.
    pub fn save(&self) -> io::Result<()> {
        if !self.may_write {
            return Err(io::Error::other("the existing file is unreadable"));
        }
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)?;
        }
        let temporary = self.path.with_extension("tmp");
        let mut file = File::create(&temporary)?;
        file.write_all(self.log.to_text().as_bytes())?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temporary, &self.path)
    }
}

/// Renames a damaged file to a name that is not taken yet.
fn move_aside(path: &Path, now: u64) -> io::Result<PathBuf> {
    let kept = (0..100)
        .map(|n| path.with_extension(format!("damaged-{}.txt", now + n)))
        .find(|p| !p.exists())
        .ok_or_else(|| io::Error::other("too many damaged files"))?;
    fs::rename(path, &kept)?;
    Ok(kept)
}
