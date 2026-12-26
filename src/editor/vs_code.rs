use std::{fs, io::ErrorKind};

use anyhow::{Context, Result};

const CLOSE_FILE: &str = ".vscode/extensions/rustlings/close.txt";

pub fn close_tab(path: &str) -> Result<()> {
    match fs::write(CLOSE_FILE, path) {
        // The directory was initialized without the extension.
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        res => res.with_context(|| format!("Failed to write the file {CLOSE_FILE}")),
    }
}
