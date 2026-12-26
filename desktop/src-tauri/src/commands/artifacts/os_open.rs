use std::path::Path;
use std::process::Command;

#[cfg(windows)]
pub(crate) fn spawn_os_open(path: &Path, reveal: bool) -> Result<(), String> {
    let mut command = if reveal {
        let mut explorer = Command::new("explorer");
        explorer.arg(format!("/select,{}", path.display()));
        explorer
    } else {
        let mut explorer = Command::new("explorer");
        explorer.arg(path);
        explorer
    };
    command.spawn().map(drop).map_err(|error| error.to_string())
}

#[cfg(target_os = "macos")]
pub(crate) fn spawn_os_open(path: &Path, reveal: bool) -> Result<(), String> {
    let mut command = Command::new("open");
    if reveal {
        command.arg("-R");
    }
    command
        .arg(path)
        .spawn()
        .map(drop)
        .map_err(|error| error.to_string())
}

#[cfg(all(unix, not(target_os = "macos")))]
pub(crate) fn spawn_os_open(path: &Path, reveal: bool) -> Result<(), String> {
    let target = if reveal {
        path.parent().unwrap_or(path)
    } else {
        path
    };
    Command::new("xdg-open")
        .arg(target)
        .spawn()
        .map(drop)
        .map_err(|error| error.to_string())
}
