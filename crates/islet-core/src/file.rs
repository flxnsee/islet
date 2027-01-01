//! Small helpers for the JSON files Islet keeps in its config folder.

use std::fs;
use std::io;
use std::path::Path;

/// Reads `path` as text, or `None` if there is no such file.
pub(crate) fn read_optional(path: &Path) -> io::Result<Option<String>> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(err),
    }
}

/// Whether reading failed because the file is not UTF-8 text. What it holds
/// is of no use then, while after any other error, such as another program
/// holding the file, it may be fine the next time.
pub(crate) fn is_not_text(err: &io::Error) -> bool {
    err.kind() == io::ErrorKind::InvalidData
}

/// Writes `text` to `path`, creating its folder, and replaces the file in
/// one step so a crash never leaves half a file.
pub(crate) fn write_atomic(path: &Path, text: &str) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut temp = path.as_os_str().to_owned();
    temp.push(".tmp");
    fs::write(&temp, text)?;
    fs::rename(&temp, path)
}

/// Removes `path`. A file that is already gone is fine.
pub(crate) fn remove(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(err) if err.kind() != io::ErrorKind::NotFound => Err(err),
        _ => Ok(()),
    }
}

/// `text` without the byte order mark that editors on Windows often put
/// at the start of UTF-8 files, which JSON parsers reject.
pub(crate) fn strip_bom(text: &str) -> &str {
    text.strip_prefix('\u{feff}').unwrap_or(text)
}
