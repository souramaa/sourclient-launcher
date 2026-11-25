//! Is this launcher running from a source checkout (a dev build)? A checkout root holds `release.ps1` and
//! `launcher-rs/Cargo.toml`.

/// The checkout root: `release.ps1` beside `launcher-rs/Cargo.toml`, walking up at most 8 levels from `from`.
pub(crate) fn repo_root_from(from: &std::path::Path) -> Option<std::path::PathBuf> {
    let mut at = Some(if from.is_dir() { from.to_path_buf() } else { from.parent()?.to_path_buf() });
    for _ in 0..8 {
        let dir = at?;
        if dir.join("release.ps1").is_file() && dir.join("launcher-rs").join("Cargo.toml").is_file() {
            return Some(dir);
        }
        at = dir.parent().map(std::path::Path::to_path_buf);
    }
    None
}

pub(crate) fn is_dev_build() -> bool {
    std::env::current_exe().ok().and_then(|exe| repo_root_from(&exe)).is_some()
}
