//! Shortcuts dropped from the desktop live here, so the desktop copy can go
//! away without breaking the pin. Nothing in this module overwrites a file.
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

pub fn same(a: &Path, b: &Path) -> bool {
    a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
}

pub fn stored(path: &Path, store: &Path) -> bool {
    path.parent()
        .and_then(Path::parent)
        .is_some_and(|p| same(p, store))
}

fn absent(path: &Path) -> bool {
    matches!(fs::symlink_metadata(path), Err(e) if e.kind() == io::ErrorKind::NotFound)
}

/// Copy without replacing anything, and confirm the bytes landed.
fn copy_new(from: &Path, to: &Path) -> io::Result<()> {
    let data = fs::read(from)?;
    let mut file = fs::OpenOptions::new().write(true).create_new(true).open(to)?;
    let done = file.write_all(&data).and_then(|_| file.sync_all());
    drop(file);
    if done.is_err() || fs::read(to)? != data {
        let _ = fs::remove_file(to);
        return Err(io::Error::other("shortcut copy failed"));
    }
    Ok(())
}

fn move_new(from: &Path, to: &Path) -> io::Result<()> {
    if !absent(to) {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    if fs::rename(from, to).is_ok() {
        return Ok(());
    }
    // Redirected desktops (OneDrive, another drive) cannot be renamed across.
    copy_new(from, to)?;
    fs::remove_file(from).inspect_err(|_| {
        let _ = fs::remove_file(to);
    })
}

fn slot(source: &Path, store: &Path) -> io::Result<PathBuf> {
    let name = source.file_name().ok_or(io::ErrorKind::InvalidInput)?;
    fs::create_dir_all(store)?;
    let mut id = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    loop {
        let dir = store.join(id.to_string());
        match fs::create_dir(&dir) {
            Ok(()) => return Ok(dir.join(name)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => id += 1,
            Err(e) => return Err(e),
        }
    }
}

/// Move (or, for `keep`, copy) a shortcut into its own folder in the store.
pub fn adopt(source: &Path, store: &Path, keep: bool) -> io::Result<PathBuf> {
    let to = slot(source, store)?;
    let done = if keep {
        copy_new(source, &to)
    } else {
        move_new(source, &to)
    };
    if done.is_err() {
        discard(&to);
    }
    done.map(|_| to)
}

/// Remove a store copy whose original is still in place.
pub fn discard(path: &Path) {
    let _ = fs::remove_file(path);
    if let Some(dir) = path.parent() {
        let _ = fs::remove_dir(dir);
    }
}

fn free_name(dir: &Path, path: &Path) -> Option<PathBuf> {
    let name = path.file_name()?;
    let stem = path.file_stem()?.to_string_lossy();
    let ext = path.extension()?.to_string_lossy();
    std::iter::once(dir.join(name))
        .chain((2..1000).map(|n| dir.join(format!("{stem} ({n}).{ext}"))))
        .find(|p| absent(p))
}

/// Return every stored shortcut no fence uses to the desktop.
pub fn release(store: &Path, desktop: &Path, used: &[PathBuf]) -> Vec<(PathBuf, PathBuf)> {
    let mut moved = vec![];
    for dir in fs::read_dir(store).into_iter().flatten().flatten() {
        for file in fs::read_dir(dir.path()).into_iter().flatten().flatten() {
            let from = file.path();
            if used.iter().any(|p| same(p, &from)) {
                continue;
            }
            if let Some(to) = free_name(desktop, &from) {
                if move_new(&from, &to).is_ok() {
                    moved.push((from, to));
                }
            }
        }
        let _ = fs::remove_dir(dir.path());
    }
    moved
}

/// Undo of a removal: fetch the returned shortcut back from the desktop.
pub fn reclaim(path: &Path, store: &Path, desktop: &Path) -> bool {
    if !stored(path, store) || !absent(path) {
        return true;
    }
    let (Some(name), Some(dir)) = (path.file_name(), path.parent()) else {
        return false;
    };
    fs::create_dir_all(dir)
        .and_then(|_| move_new(&desktop.join(name), path))
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn dirs(tag: &str) -> (PathBuf, PathBuf) {
        let root = std::env::temp_dir().join(format!("rf-stash-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("Desktop")).unwrap();
        (root.join("Desktop"), root.join("Shortcuts"))
    }
    #[test]
    fn leaves_desktop_and_returns() {
        let (desk, store) = dirs("move");
        let link = desk.join("Game.lnk");
        fs::write(&link, b"one").unwrap();
        let kept = adopt(&link, &store, false).unwrap();
        assert!(!link.exists() && stored(&kept, &store));
        assert_eq!(kept.file_name(), link.file_name());
        assert!(release(&store, &desk, std::slice::from_ref(&kept)).is_empty());
        assert_eq!(release(&store, &desk, &[]), [(kept.clone(), link.clone())]);
        assert!(reclaim(&kept, &store, &desk));
        assert!(kept.exists() && !link.exists());
    }
    #[test]
    fn never_overwrites() {
        let (desk, store) = dirs("clash");
        let link = desk.join("Game.lnk");
        fs::write(&link, b"old").unwrap();
        let kept = adopt(&link, &store, false).unwrap();
        fs::write(&link, b"new").unwrap();
        let moved = release(&store, &desk, &[]);
        assert_eq!(moved, [(kept, desk.join("Game (2).lnk"))]);
        assert_eq!(fs::read(&link).unwrap(), b"new");
        assert_eq!(fs::read(&moved[0].1).unwrap(), b"old");
    }
    #[test]
    fn copy_keeps_original() {
        let (desk, store) = dirs("copy");
        let link = desk.join("App.url");
        fs::write(&link, b"x").unwrap();
        let kept = adopt(&link, &store, true).unwrap();
        assert!(link.exists() && kept.exists());
        discard(&kept);
        assert!(link.exists() && !kept.exists());
    }
}
