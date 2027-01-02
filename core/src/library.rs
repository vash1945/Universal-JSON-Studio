//! Semua backup dari semua file. `root/<id>/` milik satu file sumber.

use crate::save::{backups, delete_backup, in_use};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stored {
    pub id: String,
    pub name: String,
    pub size: u64,
    pub time_ms: u64,
    pub locked: bool,
    /// Isi `meta.txt`: nama, lokasi, URI. Kosong bila tidak tercatat.
    pub source: [String; 3],
}

fn folder(root: &Path, id: &str) -> io::Result<PathBuf> {
    // Hanya nama folder buatan aplikasi; tidak ada jalur lain yang diterima.
    if id.len() != 16 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "folder backup tidak sah"));
    }
    Ok(root.join(id))
}

/// Semua backup, terbaru dulu.
pub fn all_backups(root: &Path) -> io::Result<Vec<Stored>> {
    let mut out = Vec::new();
    if !root.exists() {
        return Ok(out);
    }
    for entry in fs::read_dir(root)? {
        let id = entry?.file_name().to_string_lossy().into_owned();
        let Ok(dir) = folder(root, &id) else { continue };
        if !dir.is_dir() {
            continue;
        }
        let meta = fs::read_to_string(dir.join("meta.txt")).unwrap_or_default();
        let mut lines = meta.lines().map(str::to_string);
        let source = [0; 3].map(|_| lines.next().unwrap_or_default());
        let locked = in_use(&dir);
        for (name, size, time_ms) in backups(&dir)? {
            let locked = locked.as_deref() == Some(name.as_str());
            out.push(Stored { id: id.clone(), name, size, time_ms, locked, source: source.clone() });
        }
    }
    out.sort_by(|a, b| b.name.cmp(&a.name));
    Ok(out)
}

/// Hapus tepat satu backup di folder `id`.
pub fn delete_stored(root: &Path, id: &str, name: &str) -> io::Result<()> {
    delete_backup(&folder(root, id)?, name)
}
