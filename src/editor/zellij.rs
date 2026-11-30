use std::process::Command;

use anyhow::{Context, Result};
use serde::Deserialize;

use crate::editor::run_cmd;

#[derive(Deserialize)]
struct Pane {
    id: u32,
}

pub fn parse_pane_id(b: &[u8]) -> Option<(String, u32)> {
    let id_bytes = b.strip_prefix(b"terminal_")?.strip_suffix(b"\n")?;
    let id_str = str::from_utf8(id_bytes).ok()?;
    if id_str.is_empty() {
        return None;
    }

    let id = id_bytes.iter().try_fold(0u32, |id, c| {
        let digit = c.checked_sub(b'0')?;
        if digit > 9 {
            return None;
        }
        id.checked_mul(10)?.checked_add(u32::from(digit))
    })?;

    Some((id_str.to_owned(), id))
}

pub fn pane_open(pane_id: u32) -> Result<bool> {
    let mut stdout = run_cmd(
        Command::new("zellij")
            .arg("action")
            .arg("list-panes")
            .arg("-j"),
    )?;

    // Remove newline
    stdout.pop();

    let panes = serde_json::de::from_slice::<Vec<Pane>>(&stdout)
        .context("Failed to parse the output of `zellij action list-panes -j`")?;

    Ok(panes.iter().any(|pane| pane.id == pane_id))
}

pub fn close_pane(pane_id: &str) -> Result<()> {
    run_cmd(
        Command::new("zellij")
            .arg("action")
            .arg("close-pane")
            .arg("-p")
            .arg(pane_id),
    )?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_pane_id_valid() {
        assert_eq!(parse_pane_id(b"terminal_0\n"), Some(("0".to_owned(), 0)));
        assert_eq!(parse_pane_id(b"terminal_42\n"), Some(("42".to_owned(), 42)));
    }

    #[test]
    fn parse_pane_id_rejects_unexpected_input() {
        assert_eq!(parse_pane_id(b"pane_42\n"), None);
        assert_eq!(parse_pane_id(b"terminal_1x\n"), None);
        assert_eq!(parse_pane_id(b"terminal_\n"), None);
        assert_eq!(parse_pane_id(b"terminal_\x00\n"), None);
        assert_eq!(parse_pane_id(b"terminal_99999999999999999999\n"), None);
    }
}
