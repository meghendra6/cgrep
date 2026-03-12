// SPDX-License-Identifier: MIT OR Apache-2.0

use anyhow::Result;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::indexer::readiness;

const CLI_AUTO_INDEX_CHECK_COOLDOWN_MS: u64 = 2_000;

pub fn maybe_prepare_cli_auto_index(path: Option<&str>) {
    if std::env::var("CGREP_DISABLE_CLI_AUTO_INDEX")
        .ok()
        .as_deref()
        .is_some_and(|value| value == "1" || value.eq_ignore_ascii_case("true"))
    {
        return;
    }

    let Ok(scope) = readiness::resolve_auto_index_scope(None, path, true) else {
        return;
    };
    let search_scope = scope.search_root;
    let index_scope = scope.index_scope;

    if scope.has_existing_index && cli_auto_index_check_is_fresh(&index_scope) {
        return;
    }

    let should_index = if scope.has_existing_index {
        readiness::scope_has_indexable_changes_since(&search_scope, &index_scope).unwrap_or(true)
    } else {
        true
    };
    if scope.has_existing_index {
        let _ = touch_cli_auto_index_check(&index_scope);
    }
    if !should_index {
        return;
    }

    if run_cli_index_for_scope(&index_scope).is_ok() {
        let _ = touch_cli_auto_index_check(&index_scope);
    }
}

pub fn background_index_active_for_scope(path: Option<&str>) -> bool {
    let Ok(scope) = readiness::resolve_auto_index_scope(None, path, true) else {
        return false;
    };
    readiness::nearest_background_build_phase(&scope.search_root)
        .map(|phase| matches!(phase.as_str(), "starting" | "indexing" | "embedding"))
        .unwrap_or(false)
}

pub fn touch_cli_auto_index_check_for_scope(path: Option<&str>) {
    let Ok(scope) = readiness::resolve_auto_index_scope(None, path, true) else {
        return;
    };
    let _ = touch_cli_auto_index_check(&scope.index_scope);
}

fn run_cli_index_for_scope(scope: &Path) -> Result<()> {
    let exe = std::env::current_exe()?;
    let scope_arg = scope.display().to_string();
    let status = Command::new(exe)
        .args(["index", "-p", scope_arg.as_str(), "--embeddings", "off"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?;
    if status.success() {
        Ok(())
    } else {
        anyhow::bail!("auto-index command failed with status {}", status)
    }
}

fn cli_auto_index_check_is_fresh(index_scope: &Path) -> bool {
    let stamp_path = cli_auto_index_stamp_path(index_scope);
    let Ok(metadata) = std::fs::metadata(stamp_path) else {
        return false;
    };
    let Ok(modified) = metadata.modified() else {
        return false;
    };
    let Ok(elapsed) = modified.elapsed() else {
        return false;
    };
    elapsed.as_millis() < u128::from(CLI_AUTO_INDEX_CHECK_COOLDOWN_MS)
}

fn touch_cli_auto_index_check(index_scope: &Path) -> Result<()> {
    let stamp_path = cli_auto_index_stamp_path(index_scope);
    if let Some(parent) = stamp_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(stamp_path, b"1")?;
    Ok(())
}

fn cli_auto_index_stamp_path(index_scope: &Path) -> PathBuf {
    index_scope
        .join(cgrep::utils::INDEX_DIR)
        .join("auto_index_check.stamp")
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn track_path_rejects_hidden_and_temp_files() {
        let root = Path::new("/workspace");

        assert!(!readiness::should_track_indexable_path(
            root,
            Path::new("/workspace/.git/config")
        ));
        assert!(!readiness::should_track_indexable_path(
            root,
            Path::new("/workspace/src/.hidden.rs")
        ));
        assert!(!readiness::should_track_indexable_path(
            root,
            Path::new("/workspace/src/file.tmp")
        ));
        assert!(!readiness::should_track_indexable_path(
            root,
            Path::new("/workspace/src/file")
        ));
    }

    #[test]
    fn track_path_accepts_indexable_extension() {
        let root = Path::new("/workspace");
        assert!(readiness::should_track_indexable_path(
            root,
            Path::new("/workspace/src/lib.rs")
        ));
    }

    #[test]
    fn resolve_scope_uses_parent_for_files() {
        let tmp = tempdir().expect("tempdir");
        let dir = tmp.path().join("src");
        std::fs::create_dir_all(&dir).expect("mkdir");
        let file = dir.join("lib.rs");
        std::fs::write(&file, "fn main() {}\n").expect("write");

        let scope = readiness::resolve_auto_index_scope(Some(tmp.path()), Some("src/lib.rs"), true)
            .expect("resolve");
        assert_eq!(
            scope.search_root,
            dir.canonicalize().expect("dir canonical")
        );
    }
}
