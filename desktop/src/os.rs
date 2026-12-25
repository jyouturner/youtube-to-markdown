//! Words that differ between macOS and Windows.

const WIN: bool = cfg!(target_os = "windows");

/// The computer, as in "this Mac".
pub const COMPUTER: &str = if WIN { "PC" } else { "Mac" };
/// The system, as the one that couldn't do something.
pub const SYSTEM: &str = if WIN { "Windows" } else { "macOS" };
/// Where the small yt2md icon sits while the window is closed.
pub const TRAY: &str = if WIN { "notification area" } else { "menu bar" };
pub const SHOW_FOLDER: &str = if WIN { "Show in File Explorer" } else { "Show in Finder" };

/// The last part of a file's path.
pub fn file_name(path: &str) -> &str {
    path.rsplit(|c| c == '/' || (WIN && c == '\\')).next().unwrap_or(path)
}
