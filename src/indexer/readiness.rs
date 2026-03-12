// SPDX-License-Identifier: MIT OR Apache-2.0

//! Shared retrieval readiness helpers for CLI, MCP, and status health surfaces.

use anyhow::Result;
use ignore::WalkBuilder;
use serde::Serialize;
use std::path::{Component, Path, PathBuf};
use std::time::SystemTime;

use crate::indexer::{reuse, scanner, status};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutoIndexScope {
    pub search_root: PathBuf,
    pub index_scope: PathBuf,
    pub has_existing_index: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RetrievalHealthState {
    Healthy,
    BootstrapRequired,
    PartialIndex,
    Interrupted,
    StaleDaemon,
    ReuseFallback,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RetrievalHealth {
    pub state: RetrievalHealthState,
    pub impact_summary: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub health_flags: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub next_actions: Vec<String>,
    pub freshness_source: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuntimeDaemonHealth {
    pub running: bool,
    pub stale: bool,
}


pub fn resolve_auto_index_scope(
    cwd: Option<&Path>,
    path: Option<&str>,
    collapse_file_paths: bool,
) -> Result<AutoIndexScope> {
    let base = match cwd {
        Some(path) => path.to_path_buf(),
        None => std::env::current_dir()?,
    };
    let requested = path.map(PathBuf::from).unwrap_or_else(|| base.clone());
    let raw_scope = if requested.is_absolute() {
        requested
    } else {
        base.join(requested)
    };

    let mut search_root = raw_scope.canonicalize().unwrap_or(raw_scope);
    if collapse_file_paths && search_root.is_file() {
        if let Some(parent) = search_root.parent() {
            search_root = parent.to_path_buf();
        }
    }

    let existing_index_root = cgrep::utils::find_index_root(&search_root);
    let index_scope = existing_index_root
        .as_ref()
        .map(|root| root.root.clone())
        .unwrap_or_else(|| search_root.clone());

    Ok(AutoIndexScope {
        search_root,
        index_scope,
        has_existing_index: existing_index_root.is_some(),
    })
}

pub fn scope_has_indexable_changes_since(search_scope: &Path, index_scope: &Path) -> Result<bool> {
    let metadata_path = index_scope
        .join(cgrep::utils::INDEX_DIR)
        .join("metadata.json");
    let index_modified = std::fs::metadata(&metadata_path)
        .and_then(|metadata| metadata.modified())
        .unwrap_or(SystemTime::UNIX_EPOCH);

    let mut builder = WalkBuilder::new(search_scope);
    builder
        .hidden(false)
        .ignore(true)
        .git_ignore(true)
        .git_exclude(true)
        .git_global(true);
    let walker = builder
        .filter_entry(|entry| {
            entry
                .file_name()
                .to_str()
                .map(|name| !matches!(name, ".cgrep" | ".git" | ".hg" | ".svn"))
                .unwrap_or(true)
        })
        .build();

    for entry in walker {
        let Ok(entry) = entry else { continue };
        let path = entry.path();
        if !path.is_file() || !should_track_auto_index_path(search_scope, path) {
            continue;
        }

        let modified = match entry.metadata() {
            Ok(metadata) => match metadata.modified() {
                Ok(modified) => modified,
                Err(_) => return Ok(true),
            },
            Err(_) => return Ok(true),
        };
        if modified > index_modified {
            return Ok(true);
        }
    }

    Ok(false)
}

pub fn nearest_background_build_phase(scope: &Path) -> Option<String> {
    let mut current = Some(scope);
    while let Some(dir) = current {
        let status_path = dir.join(cgrep::utils::INDEX_DIR).join("status.json");
        if status_path.is_file() {
            let raw = std::fs::read_to_string(status_path).ok()?;
            let status = serde_json::from_str::<status::BuildStatus>(&raw).ok()?;
            return Some(status.phase);
        }
        current = dir.parent();
    }
    None
}

pub fn should_track_indexable_path(scope_root: &Path, path: &Path) -> bool {
    should_track_auto_index_path(scope_root, path)
}

pub fn should_track_auto_index_path(scope_root: &Path, path: &Path) -> bool {
    let relative = path.strip_prefix(scope_root).unwrap_or(path);
    if relative.as_os_str().is_empty() {
        return false;
    }

    for component in relative.components() {
        if let Component::Normal(name) = component {
            let Some(name) = name.to_str() else { continue };
            if matches!(name, ".cgrep" | ".git" | ".hg" | ".svn") {
                return false;
            }
        }
    }

    let file_name = relative.file_name().and_then(|f| f.to_str()).unwrap_or("");
    if file_name.starts_with('.')
        || file_name.starts_with(".#")
        || file_name.ends_with('~')
        || file_name.ends_with(".tmp")
        || file_name.ends_with(".swp")
        || file_name.ends_with(".swo")
    {
        return false;
    }

    let Some(ext) = relative.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    scanner::is_indexable_extension(ext)
}

pub fn compute_retrieval_health(
    full_ready: bool,
    phase: &str,
    daemon: RuntimeDaemonHealth,
    reuse_state: Option<&reuse::ReuseRuntimeState>,
) -> RetrievalHealth {
    let mut health_flags = Vec::new();
    let mut next_actions = Vec::new();
    let freshness_source = if daemon.running {
        "daemon"
    } else if reuse_state.is_some_and(|reuse| reuse.active) {
        "reuse"
    } else if full_ready {
        "index"
    } else {
        "scan_fallback"
    };

    let (state, impact_summary) = if matches!(phase, "interrupted" | "failed") {
        health_flags.push("recovery_required".to_string());
        next_actions.push("Run `cgrep index` to rebuild a complete local index.".to_string());
        (
            RetrievalHealthState::Interrupted,
            "Recent indexing work was interrupted; retrieval may be stale or incomplete."
                .to_string(),
        )
    } else if daemon.stale {
        health_flags.push("daemon_stale".to_string());
        next_actions.push("Run `cgrep daemon stop` to clear the stale daemon state.".to_string());
        next_actions.push(
            "If you need continuous freshness, restart with `cgrep daemon start`.".to_string(),
        );
        (
            RetrievalHealthState::StaleDaemon,
            "The watch daemon is not running but left stale state; freshness may lag until the next refresh."
                .to_string(),
        )
    } else if !full_ready {
        health_flags.push("bootstrap_required".to_string());
        next_actions.push("Run `cgrep index` to build the initial index.".to_string());
        (
            RetrievalHealthState::BootstrapRequired,
            "A full index is not ready yet, so retrieval may fall back to slower or less complete behavior."
                .to_string(),
        )
    } else if reuse_state.is_some_and(|reuse| reuse.decision == "fallback") {
        health_flags.push("reuse_fallback".to_string());
        if let Some(reason) = reuse_state.and_then(|reuse| reuse.reason.as_ref()) {
            health_flags.push(format!("reuse_reason:{reason}"));
        }
        next_actions.push(
            "If results look stale, rerun `cgrep index --reuse off` for a clean refresh."
                .to_string(),
        );
        (
            RetrievalHealthState::ReuseFallback,
            "Index reuse fell back to a less trusted path; retrieval is available but provenance is weaker."
                .to_string(),
        )
    } else if phase == "starting" {
        health_flags.push("index_in_progress".to_string());
        (
            RetrievalHealthState::PartialIndex,
            "Index preparation is still starting; retrieval may briefly lag behind recent edits."
                .to_string(),
        )
    } else if matches!(phase, "indexing" | "embedding") {
        health_flags.push("index_in_progress".to_string());
        (
            RetrievalHealthState::PartialIndex,
            "Background indexing is in progress; retrieval is usable but may still be catching up."
                .to_string(),
        )
    } else {
        (
            RetrievalHealthState::Healthy,
            "Retrieval is ready and no immediate recovery action is required.".to_string(),
        )
    };

    next_actions.truncate(3);

    RetrievalHealth {
        state,
        impact_summary,
        health_flags,
        next_actions,
        freshness_source: freshness_source.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn track_path_rejects_hidden_and_temp_files() {
        let root = Path::new("/workspace");

        assert!(!should_track_auto_index_path(
            root,
            Path::new("/workspace/.git/config")
        ));
        assert!(!should_track_auto_index_path(
            root,
            Path::new("/workspace/src/.hidden.rs")
        ));
        assert!(!should_track_auto_index_path(
            root,
            Path::new("/workspace/src/lib.rs.swp")
        ));
        assert!(!should_track_auto_index_path(
            root,
            Path::new("/workspace/src/lib.tmp")
        ));
    }

    #[test]
    fn track_path_accepts_indexable_extension() {
        let root = Path::new("/workspace");
        assert!(should_track_auto_index_path(
            root,
            Path::new("/workspace/src/main.rs")
        ));
    }

    #[test]
    fn resolve_scope_uses_parent_for_files_when_requested() {
        let dir = tempdir().expect("tempdir");
        let src = dir.path().join("src");
        fs::create_dir_all(&src).expect("mkdir src");
        let file = src.join("lib.rs");
        fs::write(&file, "pub fn demo() {}\n").expect("write file");

        let scope = resolve_auto_index_scope(Some(dir.path()), Some("src/lib.rs"), true)
            .expect("resolve scope");
        assert_eq!(
            scope.search_root,
            src.canonicalize().expect("src canonical")
        );
        assert_eq!(scope.index_scope, scope.search_root);
        assert!(!scope.has_existing_index);
    }

    #[test]
    fn scope_detects_existing_index_root() {
        let dir = tempdir().expect("tempdir");
        let workspace = dir.path().join("workspace");
        let nested = workspace.join("src/nested");
        fs::create_dir_all(workspace.join(".cgrep")).expect("mkdir .cgrep");
        fs::write(workspace.join(".cgrep/meta.json"), "{}\n").expect("meta");
        fs::create_dir_all(&nested).expect("mkdir nested");
        fs::write(nested.join("lib.rs"), "pub fn demo() {}\n").expect("write file");

        let scope = resolve_auto_index_scope(Some(dir.path()), Some("workspace/src/nested"), false)
            .expect("resolve scope");
        assert_eq!(
            scope.search_root,
            nested.canonicalize().expect("nested canonical")
        );
        assert_eq!(
            scope.index_scope,
            workspace.canonicalize().expect("workspace canonical")
        );
        assert!(scope.has_existing_index);
    }

    #[test]
    fn interrupted_health_takes_priority() {
        let health = compute_retrieval_health(
            false,
            "interrupted",
            RuntimeDaemonHealth {
                running: false,
                stale: true,
            },
            None,
        );
        assert_eq!(health.state, RetrievalHealthState::Interrupted);
        assert!(health
            .next_actions
            .iter()
            .any(|action| action.contains("cgrep index")));
    }

    #[test]
    fn healthy_health_is_quiet() {
        let health = compute_retrieval_health(
            true,
            "idle",
            RuntimeDaemonHealth {
                running: false,
                stale: false,
            },
            None,
        );
        assert_eq!(health.state, RetrievalHealthState::Healthy);
        assert!(health.next_actions.is_empty());
    }
}
