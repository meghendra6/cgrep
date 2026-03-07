// SPDX-License-Identifier: MIT OR Apache-2.0

use assert_cmd::Command;
use predicates::prelude::*;
use serde_json::Value;
use std::collections::HashSet;
use std::fs;
use std::path::Path;
use tempfile::TempDir;

fn write_file(path: &std::path::Path, content: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create parent");
    }
    fs::write(path, content).expect("write file");
}

#[test]
fn search_help_advanced_prints_hidden_options() {
    let mut cmd = Command::new(assert_cmd::cargo::cargo_bin!("cgrep"));
    cmd.args(["search", "--help-advanced"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Advanced search options:"))
        .stdout(predicate::str::contains("-p, --path <path>"))
        .stdout(predicate::str::contains("--glob <pattern>"))
        .stdout(predicate::str::contains("--changed [rev]"))
        .stdout(predicate::str::contains("--type <lang>"))
        .stdout(predicate::str::contains("Mode vs profile:"))
        .stdout(predicate::str::contains("--max-total-chars"));
}

#[test]
fn deprecated_mode_alias_prints_warning() {
    let dir = TempDir::new().expect("tempdir");
    write_file(&dir.path().join("sample.txt"), "needle\n");

    let mut cmd = Command::new(assert_cmd::cargo::cargo_bin!("cgrep"));
    cmd.current_dir(dir.path())
        .args([
            "--format",
            "json",
            "search",
            "needle",
            "--keyword",
            "--no-index",
        ])
        .assert()
        .success()
        .stderr(predicate::str::contains("`--keyword` is deprecated"));
}

#[test]
fn search_query_with_positional_path_filters_scope() {
    let dir = TempDir::new().expect("tempdir");
    write_file(&dir.path().join("src/hit.txt"), "needle\n");
    write_file(&dir.path().join("other.txt"), "needle\n");

    let mut cmd = Command::new(assert_cmd::cargo::cargo_bin!("cgrep"));
    let assert = cmd
        .current_dir(dir.path())
        .args(["--format", "json", "search", "needle", "src", "--no-index"])
        .assert()
        .success();
    let stdout = String::from_utf8(assert.get_output().stdout.clone()).expect("utf8");
    let json: Value = serde_json::from_str(&stdout).expect("json");
    let results = json.as_array().expect("array");
    assert!(!results.is_empty());
    assert!(results.iter().any(|r| {
        r["path"]
            .as_str()
            .map(|p| p.contains("hit.txt"))
            .unwrap_or(false)
    }));
    assert!(
        results.iter().all(|r| {
            r["path"]
                .as_str()
                .map(|p| !p.contains("other.txt"))
                .unwrap_or(false)
        }),
        "search query + positional path should exclude out-of-scope files"
    );
}

#[test]
fn explicit_path_flag_takes_precedence_over_positional_path() {
    let dir = TempDir::new().expect("tempdir");
    write_file(&dir.path().join("a/a.txt"), "needle\n");
    write_file(&dir.path().join("b/b.txt"), "needle\n");

    let mut cmd = Command::new(assert_cmd::cargo::cargo_bin!("cgrep"));
    let assert = cmd
        .current_dir(dir.path())
        .args([
            "--format",
            "json",
            "search",
            "needle",
            "a",
            "--path",
            "b",
            "--no-index",
        ])
        .assert()
        .success();
    let stdout = String::from_utf8(assert.get_output().stdout.clone()).expect("utf8");
    let json: Value = serde_json::from_str(&stdout).expect("json");
    let results = json.as_array().expect("array");
    assert!(!results.is_empty());
    assert!(results.iter().any(|r| {
        r["path"]
            .as_str()
            .map(|p| p.contains("b.txt"))
            .unwrap_or(false)
    }));
    assert!(
        results.iter().all(|r| {
            r["path"]
                .as_str()
                .map(|p| !p.contains("a.txt"))
                .unwrap_or(false)
        }),
        "--path should win over positional path"
    );
}

#[test]
fn search_result_path_roundtrips_to_read_with_path_flag() {
    let dir = TempDir::new().expect("tempdir");
    write_file(&dir.path().join("src/lib.rs"), "needle token\n");

    let mut search_cmd = Command::new(assert_cmd::cargo::cargo_bin!("cgrep"));
    let search_assert = search_cmd
        .current_dir(dir.path())
        .args([
            "--format",
            "json2",
            "search",
            "needle",
            "-p",
            "src",
            "--no-index",
        ])
        .assert()
        .success();
    let search_stdout = String::from_utf8(search_assert.get_output().stdout.clone()).expect("utf8");
    let search_json: Value = serde_json::from_str(&search_stdout).expect("json");
    let path = search_json["results"]
        .as_array()
        .and_then(|arr| arr.first())
        .and_then(|v| v.get("path"))
        .and_then(Value::as_str)
        .expect("result path")
        .to_string();
    assert_eq!(path, "src/lib.rs");

    let mut read_cmd = Command::new(assert_cmd::cargo::cargo_bin!("cgrep"));
    read_cmd
        .current_dir(dir.path())
        .args(["--format", "json", "read", &path])
        .assert()
        .success()
        .stdout(predicate::str::contains("needle token"));
}

#[test]
fn search_file_scope_path_is_non_empty_and_workspace_relative() {
    let dir = TempDir::new().expect("tempdir");
    write_file(&dir.path().join("src/lib.rs"), "needle token\n");

    let mut cmd = Command::new(assert_cmd::cargo::cargo_bin!("cgrep"));
    let assert = cmd
        .current_dir(dir.path())
        .args([
            "--format",
            "json2",
            "search",
            "needle",
            "-p",
            "src/lib.rs",
            "--no-index",
        ])
        .assert()
        .success();
    let stdout = String::from_utf8(assert.get_output().stdout.clone()).expect("utf8");
    let json: Value = serde_json::from_str(&stdout).expect("json");
    let path = json["results"]
        .as_array()
        .and_then(|arr| arr.first())
        .and_then(|v| v.get("path"))
        .and_then(Value::as_str)
        .expect("result path");
    assert!(!path.is_empty());
    assert_eq!(path, "src/lib.rs");
}

#[test]
fn external_scope_results_use_absolute_paths_and_unique_ids() {
    let workspace = TempDir::new().expect("workspace");
    let external = TempDir::new().expect("external");
    write_file(
        &external.path().join("a/mod.rs"),
        "pub fn needle_token() {}\n",
    );
    write_file(
        &external.path().join("b/mod.rs"),
        "pub fn needle_token() {}\n",
    );

    let mut cmd = Command::new(assert_cmd::cargo::cargo_bin!("cgrep"));
    let assert = cmd
        .current_dir(workspace.path())
        .args([
            "--format",
            "json2",
            "search",
            "needle_token",
            "-p",
            external.path().to_str().expect("utf8 path"),
            "--no-index",
            "-m",
            "10",
        ])
        .assert()
        .success();
    let stdout = String::from_utf8(assert.get_output().stdout.clone()).expect("utf8");
    let json: Value = serde_json::from_str(&stdout).expect("json");
    let results = json["results"].as_array().expect("results array");
    assert!(results.len() >= 2);

    let mut paths = HashSet::new();
    let mut ids = HashSet::new();
    for result in results {
        let path = result["path"].as_str().expect("result path");
        assert!(
            Path::new(path).is_absolute(),
            "external scope path should be absolute: {path}"
        );
        paths.insert(path.to_string());

        let id = result["id"].as_str().expect("result id");
        ids.insert(id.to_string());
    }

    assert_eq!(paths.len(), 2, "both files should remain distinct");
    assert_eq!(ids.len(), 2, "result ids should stay unique");
    assert_eq!(json["meta"]["files_with_matches"].as_u64(), Some(2));
}

#[test]
fn no_index_does_not_print_using_parent_index_message() {
    let dir = TempDir::new().expect("tempdir");
    write_file(&dir.path().join("src/lib.rs"), "needle token\n");

    let mut index_cmd = Command::new(assert_cmd::cargo::cargo_bin!("cgrep"));
    index_cmd
        .current_dir(dir.path())
        .args(["index"])
        .assert()
        .success();

    let mut search_cmd = Command::new(assert_cmd::cargo::cargo_bin!("cgrep"));
    search_cmd
        .current_dir(dir.path().join("src"))
        .args(["--format", "json2", "search", "needle", "--no-index"])
        .assert()
        .success()
        .stderr(predicate::str::contains("Using index from:").not());
}

#[test]
fn no_ignore_allows_ignored_files_in_search_command() {
    let dir = TempDir::new().expect("tempdir");
    write_file(&dir.path().join(".ignore"), "ignored.txt\n");
    write_file(&dir.path().join("ignored.txt"), "needle\n");

    let mut default_cmd = Command::new(assert_cmd::cargo::cargo_bin!("cgrep"));
    let default_assert = default_cmd
        .current_dir(dir.path())
        .args(["--format", "json", "search", "needle", "--no-index"])
        .assert()
        .success();
    let default_stdout =
        String::from_utf8(default_assert.get_output().stdout.clone()).expect("utf8");
    let default_json: Value = serde_json::from_str(&default_stdout).expect("json");
    let default_results = default_json.as_array().expect("array");
    assert!(
        default_results.iter().all(|r| {
            r["path"]
                .as_str()
                .map(|p| !p.contains("ignored.txt"))
                .unwrap_or(true)
        }),
        "default scan should respect ignore files"
    );

    let mut no_ignore_cmd = Command::new(assert_cmd::cargo::cargo_bin!("cgrep"));
    let no_ignore_assert = no_ignore_cmd
        .current_dir(dir.path())
        .args([
            "--format",
            "json",
            "search",
            "--no-ignore",
            "needle",
            "--no-index",
        ])
        .assert()
        .success();
    let no_ignore_stdout =
        String::from_utf8(no_ignore_assert.get_output().stdout.clone()).expect("utf8");
    let no_ignore_json: Value = serde_json::from_str(&no_ignore_stdout).expect("json");
    let no_ignore_results = no_ignore_json.as_array().expect("array");
    assert!(no_ignore_results.iter().any(|r| {
        r["path"]
            .as_str()
            .map(|p| p.contains("ignored.txt"))
            .unwrap_or(false)
    }));
}

#[test]
fn no_ignore_forces_scan_even_when_index_exists() {
    let dir = TempDir::new().expect("tempdir");
    write_file(&dir.path().join(".ignore"), "ignored.txt\n");
    write_file(&dir.path().join("visible.txt"), "needle\n");
    write_file(&dir.path().join("ignored.txt"), "needle\n");

    let mut index_cmd = Command::new(assert_cmd::cargo::cargo_bin!("cgrep"));
    index_cmd
        .current_dir(dir.path())
        .args(["index"])
        .assert()
        .success();

    let mut indexed_cmd = Command::new(assert_cmd::cargo::cargo_bin!("cgrep"));
    let indexed_assert = indexed_cmd
        .current_dir(dir.path())
        .args(["--format", "json2", "search", "needle"])
        .assert()
        .success();
    let indexed_stdout =
        String::from_utf8(indexed_assert.get_output().stdout.clone()).expect("utf8");
    let indexed_json: Value = serde_json::from_str(&indexed_stdout).expect("json");
    assert_eq!(indexed_json["meta"]["index_mode"], "index");

    let mut no_ignore_cmd = Command::new(assert_cmd::cargo::cargo_bin!("cgrep"));
    let no_ignore_assert = no_ignore_cmd
        .current_dir(dir.path())
        .args(["--format", "json2", "search", "--no-ignore", "needle"])
        .assert()
        .success();
    let no_ignore_stdout =
        String::from_utf8(no_ignore_assert.get_output().stdout.clone()).expect("utf8");
    let no_ignore_json: Value = serde_json::from_str(&no_ignore_stdout).expect("json");
    assert_eq!(no_ignore_json["meta"]["index_mode"], "scan");
}

#[test]
fn no_recursive_limits_scope_and_recursive_short_flag_reenables_depth() {
    let dir = TempDir::new().expect("tempdir");
    write_file(&dir.path().join("src/top.txt"), "needle\n");
    write_file(&dir.path().join("src/nested/deep.txt"), "needle\n");

    let mut shallow_cmd = Command::new(assert_cmd::cargo::cargo_bin!("cgrep"));
    let shallow_assert = shallow_cmd
        .current_dir(dir.path())
        .args([
            "--format",
            "json",
            "search",
            "needle",
            "src",
            "--no-index",
            "--no-recursive",
        ])
        .assert()
        .success();
    let shallow_stdout =
        String::from_utf8(shallow_assert.get_output().stdout.clone()).expect("utf8");
    let shallow_json: Value = serde_json::from_str(&shallow_stdout).expect("json");
    let shallow_results = shallow_json.as_array().expect("array");
    assert!(shallow_results.iter().any(|r| {
        r["path"]
            .as_str()
            .map(|p| p.contains("top.txt"))
            .unwrap_or(false)
    }));
    assert!(
        shallow_results.iter().all(|r| {
            r["path"]
                .as_str()
                .map(|p| !p.contains("deep.txt"))
                .unwrap_or(true)
        }),
        "--no-recursive should skip nested paths"
    );

    let mut recursive_cmd = Command::new(assert_cmd::cargo::cargo_bin!("cgrep"));
    let recursive_assert = recursive_cmd
        .current_dir(dir.path())
        .args([
            "--format",
            "json",
            "search",
            "-r",
            "needle",
            "src",
            "--no-index",
        ])
        .assert()
        .success();
    let recursive_stdout =
        String::from_utf8(recursive_assert.get_output().stdout.clone()).expect("utf8");
    let recursive_json: Value = serde_json::from_str(&recursive_stdout).expect("json");
    let recursive_results = recursive_json.as_array().expect("array");
    assert!(recursive_results.iter().any(|r| {
        r["path"]
            .as_str()
            .map(|p| p.contains("deep.txt"))
            .unwrap_or(false)
    }));
}

#[test]
fn include_and_exclude_dir_aliases_work_in_search_command() {
    let dir = TempDir::new().expect("tempdir");
    write_file(&dir.path().join("src/keep/hit.rs"), "needle\n");
    write_file(&dir.path().join("src/skip/hit.rs"), "needle\n");
    write_file(&dir.path().join("src/keep/ignore.txt"), "needle\n");

    let mut cmd = Command::new(assert_cmd::cargo::cargo_bin!("cgrep"));
    let assert = cmd
        .current_dir(dir.path())
        .args([
            "--format",
            "json",
            "search",
            "--include",
            "**/*.rs",
            "needle",
            "src",
            "--no-index",
            "--exclude-dir",
            "skip/**",
        ])
        .assert()
        .success();
    let stdout = String::from_utf8(assert.get_output().stdout.clone()).expect("utf8");
    let json: Value = serde_json::from_str(&stdout).expect("json");
    let results = json.as_array().expect("array");
    assert!(results.iter().any(|r| {
        r["path"]
            .as_str()
            .map(|p| p.contains("keep/hit.rs"))
            .unwrap_or(false)
    }));
    assert!(
        results.iter().all(|r| {
            let path = r["path"].as_str().unwrap_or_default();
            !path.contains("skip/hit.rs") && !path.contains("ignore.txt")
        }),
        "--include/--exclude-dir aliases should filter paths like grep/rg users expect"
    );
}

#[test]
fn search_command_supports_literal_query_starting_with_dash() {
    let dir = TempDir::new().expect("tempdir");
    write_file(&dir.path().join("sample.txt"), "--needle marker\n");

    let mut cmd = Command::new(assert_cmd::cargo::cargo_bin!("cgrep"));
    let assert = cmd
        .current_dir(dir.path())
        .args(["--format", "json", "search", "--no-index", "--", "--needle"])
        .assert()
        .success();
    let stdout = String::from_utf8(assert.get_output().stdout.clone()).expect("utf8");
    let json: Value = serde_json::from_str(&stdout).expect("json");
    let results = json.as_array().expect("array");
    assert!(results.iter().any(|r| {
        r["path"]
            .as_str()
            .map(|p| p.contains("sample.txt"))
            .unwrap_or(false)
    }));
}

#[test]
fn indexed_search_falls_back_to_scan_for_dash_only_literal_query() {
    let dir = TempDir::new().expect("tempdir");
    write_file(&dir.path().join("sample.txt"), "flags: -n\n");
    write_file(&dir.path().join("noise.txt"), "n n n n n\n");

    let mut index_cmd = Command::new(assert_cmd::cargo::cargo_bin!("cgrep"));
    index_cmd
        .current_dir(dir.path())
        .args(["index", "--embeddings", "off"])
        .assert()
        .success();

    let mut cmd = Command::new(assert_cmd::cargo::cargo_bin!("cgrep"));
    let assert = cmd
        .current_dir(dir.path())
        .args([
            "--format",
            "json2",
            "--compact",
            "search",
            "-m",
            "10",
            "--",
            "-n",
        ])
        .assert()
        .success();
    let stdout = String::from_utf8(assert.get_output().stdout.clone()).expect("utf8");
    let json: Value = serde_json::from_str(&stdout).expect("json");
    assert_eq!(json["meta"]["index_mode"], "scan");
    let results = json["results"].as_array().expect("results");
    assert!(!results.is_empty());
    assert!(results.iter().any(|r| {
        r["path"]
            .as_str()
            .map(|p| p.contains("sample.txt"))
            .unwrap_or(false)
            && r["snippet"]
                .as_str()
                .map(|s| s.contains("-n"))
                .unwrap_or(false)
    }));
}

#[test]
fn indexed_search_treats_colon_query_as_literal() {
    let dir = TempDir::new().expect("tempdir");
    write_file(
        &dir.path().join("src/match.rs"),
        "const META: &str = \"schema_version:\";\n",
    );
    write_file(
        &dir.path().join("src/noise.rs"),
        "const META: &str = \"schema_version\";\n",
    );

    let mut index_cmd = Command::new(assert_cmd::cargo::cargo_bin!("cgrep"));
    index_cmd
        .current_dir(dir.path())
        .args(["index", "--embeddings", "off"])
        .assert()
        .success();

    let mut cmd = Command::new(assert_cmd::cargo::cargo_bin!("cgrep"));
    let assert = cmd
        .current_dir(dir.path())
        .args([
            "--format",
            "json2",
            "--compact",
            "search",
            "schema_version:",
            "-p",
            "src",
            "-m",
            "10",
        ])
        .assert()
        .success();
    let stdout = String::from_utf8(assert.get_output().stdout.clone()).expect("utf8");
    let json: Value = serde_json::from_str(&stdout).expect("json");
    assert_eq!(json["meta"]["index_mode"], "index");
    let results = json["results"].as_array().expect("results");
    assert!(!results.is_empty());
    assert!(results.iter().any(|r| {
        r["path"]
            .as_str()
            .map(|p| p.contains("src/match.rs"))
            .unwrap_or(false)
    }));
    assert!(results.iter().all(|r| {
        r["path"]
            .as_str()
            .map(|p| !p.contains("src/noise.rs"))
            .unwrap_or(true)
    }));
}

#[test]
fn root_help_mentions_search_first_usage() {
    let mut cmd = Command::new(assert_cmd::cargo::cargo_bin!("cgrep"));
    cmd.args(["--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("cgrep [OPTIONS] <COMMAND>"))
        .stdout(predicate::str::contains("CLI fast path:"))
        .stdout(predicate::str::contains("Agent / MCP fast path:"))
        .stdout(predicate::str::contains(
            "Optional preflight for broad tasks:",
        ))
        .stdout(predicate::str::contains(
            "cgrep s \"token refresh\" -p src/ --glob \"*.rs\"",
        ))
        .stdout(predicate::str::contains(
            "cgrep --format json2 --compact agent locate \"token validation\" -p src/",
        ))
        .stdout(predicate::str::contains("cgrep search -- --literal"))
        .stdout(predicate::str::contains(
            "If results are noisy, empty, slow, or capped",
        ))
        .stdout(predicate::str::contains("Mode vs profile:"))
        .stdout(predicate::str::contains("mode=auto|default"));
}

#[test]
fn search_help_clarifies_mode_profile_and_usage_mode_split() {
    let mut cmd = Command::new(assert_cmd::cargo::cargo_bin!("cgrep"));
    cmd.args(["search", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Mode vs profile:"))
        .stdout(predicate::str::contains("--mode chooses the search engine"))
        .stdout(predicate::str::contains(
            "--profile chooses retrieval defaults",
        ))
        .stdout(predicate::str::contains("mode=auto|default"));
}

#[test]
fn agent_help_positions_plan_as_optional_cli_only_stage_zero() {
    let mut cmd = Command::new(assert_cmd::cargo::cargo_bin!("cgrep"));
    cmd.args(["agent", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Recommended flow:"))
        .stdout(predicate::str::contains("Optional fallback / stage 0:"))
        .stdout(predicate::str::contains("CLI-only preflight"))
        .stdout(predicate::str::contains(
            "Fast recovery if locate/expand gets noisy or expensive:",
        ))
        .stdout(predicate::str::contains("rescope with -p -> --glob -> -u"))
        .stdout(predicate::str::contains("agent locate"))
        .stdout(predicate::str::contains("agent expand"));
}

#[test]
fn search_command_accepts_grep_ignore_case_flag() {
    let dir = TempDir::new().expect("tempdir");
    write_file(&dir.path().join("sample.txt"), "Needle marker\n");

    let mut cmd = Command::new(assert_cmd::cargo::cargo_bin!("cgrep"));
    let assert = cmd
        .current_dir(dir.path())
        .args(["--format", "json", "search", "-i", "needle", "--no-index"])
        .assert()
        .success();
    let stdout = String::from_utf8(assert.get_output().stdout.clone()).expect("utf8");
    let json: Value = serde_json::from_str(&stdout).expect("json");
    let results = json.as_array().expect("array");
    assert!(!results.is_empty());
}

#[test]
fn search_rejects_empty_and_whitespace_queries_in_all_modes() {
    let dir = TempDir::new().expect("tempdir");
    write_file(&dir.path().join("sample.txt"), "needle\n");

    let mut index_cmd = Command::new(assert_cmd::cargo::cargo_bin!("cgrep"));
    index_cmd
        .current_dir(dir.path())
        .args(["index", "--embeddings", "off"])
        .assert()
        .success();

    for query in ["", " "] {
        let mut indexed = Command::new(assert_cmd::cargo::cargo_bin!("cgrep"));
        indexed
            .current_dir(dir.path())
            .args(["search", query, "-m", "5"])
            .assert()
            .failure()
            .stderr(predicate::str::contains("Search query cannot be empty"));

        let mut indexed_regex = Command::new(assert_cmd::cargo::cargo_bin!("cgrep"));
        indexed_regex
            .current_dir(dir.path())
            .args(["search", "--regex", query, "-m", "5"])
            .assert()
            .failure()
            .stderr(predicate::str::contains("Search query cannot be empty"));

        let mut scanned = Command::new(assert_cmd::cargo::cargo_bin!("cgrep"));
        scanned
            .current_dir(dir.path())
            .args(["search", "--no-index", query, "-m", "5"])
            .assert()
            .failure()
            .stderr(predicate::str::contains("Search query cannot be empty"));

        let mut scanned_regex = Command::new(assert_cmd::cargo::cargo_bin!("cgrep"));
        scanned_regex
            .current_dir(dir.path())
            .args(["search", "--no-index", "--regex", query, "-m", "5"])
            .assert()
            .failure()
            .stderr(predicate::str::contains("Search query cannot be empty"));
    }
}

#[test]
fn scan_search_truncates_utf8_snippets_without_panic() {
    let dir = TempDir::new().expect("tempdir");
    let long_emoji = "😀".repeat(1200);
    write_file(
        &dir.path().join("emoji.rs"),
        &format!("line0\n// {long_emoji}\nline2\n"),
    );

    for context in ["0", "2"] {
        let mut cmd = Command::new(assert_cmd::cargo::cargo_bin!("cgrep"));
        let assert = cmd
            .current_dir(dir.path())
            .args([
                "--format",
                "json2",
                "--compact",
                "search",
                "--no-index",
                "-C",
                context,
                "-m",
                "1",
                "😀😀😀",
            ])
            .assert()
            .success();

        let stdout = String::from_utf8(assert.get_output().stdout.clone()).expect("utf8");
        let json: Value = serde_json::from_str(&stdout).expect("json");
        let results = json["results"].as_array().expect("results");
        assert!(!results.is_empty());

        let snippet = results[0]["snippet"].as_str().unwrap_or_default();
        assert!(snippet.contains("😀"));
        assert!(snippet.chars().count() <= 153);
    }
}

#[test]
fn case_sensitive_search_behaves_consistently_between_index_and_scan() {
    let dir = TempDir::new().expect("tempdir");
    write_file(&dir.path().join("sample.txt"), "Needle marker\n");

    let mut index_cmd = Command::new(assert_cmd::cargo::cargo_bin!("cgrep"));
    index_cmd
        .current_dir(dir.path())
        .args(["index", "--embeddings", "off"])
        .assert()
        .success();

    let mut idx_lower = Command::new(assert_cmd::cargo::cargo_bin!("cgrep"));
    let idx_lower_assert = idx_lower
        .current_dir(dir.path())
        .args([
            "--format",
            "json2",
            "--compact",
            "search",
            "--case-sensitive",
            "needle",
            "-m",
            "5",
        ])
        .assert()
        .success();
    let idx_lower_stdout =
        String::from_utf8(idx_lower_assert.get_output().stdout.clone()).expect("utf8");
    let idx_lower_json: Value = serde_json::from_str(&idx_lower_stdout).expect("json");
    assert_eq!(idx_lower_json["meta"]["index_mode"], "index");
    assert_eq!(idx_lower_json["meta"]["total_matches"], 0);

    let mut scan_lower = Command::new(assert_cmd::cargo::cargo_bin!("cgrep"));
    let scan_lower_assert = scan_lower
        .current_dir(dir.path())
        .args([
            "--format",
            "json2",
            "--compact",
            "search",
            "--no-index",
            "--case-sensitive",
            "needle",
            "-m",
            "5",
        ])
        .assert()
        .success();
    let scan_lower_stdout =
        String::from_utf8(scan_lower_assert.get_output().stdout.clone()).expect("utf8");
    let scan_lower_json: Value = serde_json::from_str(&scan_lower_stdout).expect("json");
    assert_eq!(scan_lower_json["meta"]["index_mode"], "scan");
    assert_eq!(scan_lower_json["meta"]["total_matches"], 0);

    let mut idx_exact = Command::new(assert_cmd::cargo::cargo_bin!("cgrep"));
    let idx_exact_assert = idx_exact
        .current_dir(dir.path())
        .args([
            "--format",
            "json2",
            "--compact",
            "search",
            "--case-sensitive",
            "Needle",
            "-m",
            "5",
        ])
        .assert()
        .success();
    let idx_exact_stdout =
        String::from_utf8(idx_exact_assert.get_output().stdout.clone()).expect("utf8");
    let idx_exact_json: Value = serde_json::from_str(&idx_exact_stdout).expect("json");
    assert!(
        idx_exact_json["meta"]["total_matches"]
            .as_u64()
            .unwrap_or(0)
            > 0
    );

    let mut scan_exact = Command::new(assert_cmd::cargo::cargo_bin!("cgrep"));
    let scan_exact_assert = scan_exact
        .current_dir(dir.path())
        .args([
            "--format",
            "json2",
            "--compact",
            "search",
            "--no-index",
            "--case-sensitive",
            "Needle",
            "-m",
            "5",
        ])
        .assert()
        .success();
    let scan_exact_stdout =
        String::from_utf8(scan_exact_assert.get_output().stdout.clone()).expect("utf8");
    let scan_exact_json: Value = serde_json::from_str(&scan_exact_stdout).expect("json");
    assert!(
        scan_exact_json["meta"]["total_matches"]
            .as_u64()
            .unwrap_or(0)
            > 0
    );
}

#[test]
fn symbols_help_includes_include_and_exclude_dir_aliases() {
    let mut cmd = Command::new(assert_cmd::cargo::cargo_bin!("cgrep"));
    cmd.args(["symbols", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("--include"))
        .stdout(predicate::str::contains("--exclude-dir"));
}

#[test]
fn search_help_includes_grep_transition_examples() {
    let mut cmd = Command::new(assert_cmd::cargo::cargo_bin!("cgrep"));
    cmd.args(["search", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "Optional path (grep-style positional form)",
        ))
        .stdout(predicate::str::contains("--include"))
        .stdout(predicate::str::contains("--exclude-dir"))
        .stdout(predicate::str::contains("--no-ignore"))
        .stdout(predicate::str::contains(
            "cgrep s \"token refresh\" -p src/",
        ));
}

#[test]
fn bare_query_without_search_command_is_rejected() {
    let mut cmd = Command::new(assert_cmd::cargo::cargo_bin!("cgrep"));
    cmd.args(["--format", "json", "needle"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("unrecognized subcommand"));
}

#[test]
fn agent_locate_and_expand_roundtrip() {
    let dir = TempDir::new().expect("tempdir");
    write_file(
        &dir.path().join("src/lib.rs"),
        "pub fn auth_flow() {}\npub fn call() { auth_flow(); }\n",
    );

    let mut locate_cmd = Command::new(assert_cmd::cargo::cargo_bin!("cgrep"));
    let locate_assert = locate_cmd
        .current_dir(dir.path())
        .args(["agent", "locate", "auth_flow"])
        .assert()
        .success();
    let locate_stdout = String::from_utf8(locate_assert.get_output().stdout.clone()).expect("utf8");
    let locate_json: Value = serde_json::from_str(&locate_stdout).expect("json2");
    let first_id = locate_json["results"]
        .as_array()
        .and_then(|arr| arr.first())
        .and_then(|v| v.get("id"))
        .and_then(Value::as_str)
        .expect("result id")
        .to_string();

    let mut expand_cmd = Command::new(assert_cmd::cargo::cargo_bin!("cgrep"));
    let expand_assert = expand_cmd
        .current_dir(dir.path())
        .args(["agent", "expand", "--id", &first_id, "-C", "1"])
        .assert()
        .success();
    let expand_stdout = String::from_utf8(expand_assert.get_output().stdout.clone()).expect("utf8");
    let expand_json: Value = serde_json::from_str(&expand_stdout).expect("expand json");

    assert_eq!(expand_json["meta"]["stage"], "expand");
    assert!(expand_json["meta"]["resolved_ids"].as_u64().unwrap_or(0) >= 1);
    assert!(
        expand_json["meta"]["hint_resolved_ids"]
            .as_u64()
            .unwrap_or(0)
            >= 1
    );
    assert_eq!(expand_json["results"][0]["id"], first_id);
}

#[test]
fn agent_locate_and_expand_roundtrip_with_scoped_path_from_parent_workspace() {
    let dir = TempDir::new().expect("tempdir");
    let scoped_root = dir.path().join("workspace_repo");
    write_file(
        &scoped_root.join("src/lib.rs"),
        "pub fn auth_flow() {}\npub fn call() { auth_flow(); }\n",
    );

    let mut locate_cmd = Command::new(assert_cmd::cargo::cargo_bin!("cgrep"));
    let locate_assert = locate_cmd
        .current_dir(dir.path())
        .args(["agent", "locate", "auth_flow", "--path", "workspace_repo"])
        .assert()
        .success();
    let locate_stdout = String::from_utf8(locate_assert.get_output().stdout.clone()).expect("utf8");
    let locate_json: Value = serde_json::from_str(&locate_stdout).expect("json2");
    let first_id = locate_json["results"]
        .as_array()
        .and_then(|arr| arr.first())
        .and_then(|v| v.get("id"))
        .and_then(Value::as_str)
        .expect("result id")
        .to_string();

    let mut expand_cmd = Command::new(assert_cmd::cargo::cargo_bin!("cgrep"));
    let expand_assert = expand_cmd
        .current_dir(dir.path())
        .args([
            "agent",
            "expand",
            "--id",
            &first_id,
            "--path",
            "workspace_repo",
            "-C",
            "1",
        ])
        .assert()
        .success();
    let expand_stdout = String::from_utf8(expand_assert.get_output().stdout.clone()).expect("utf8");
    let expand_json: Value = serde_json::from_str(&expand_stdout).expect("expand json");

    assert_eq!(expand_json["meta"]["stage"], "expand");
    assert!(expand_json["meta"]["resolved_ids"].as_u64().unwrap_or(0) >= 1);
    assert!(
        expand_json["meta"]["hint_resolved_ids"]
            .as_u64()
            .unwrap_or(0)
            >= 1
    );
    assert_eq!(expand_json["results"][0]["id"], first_id);
}

#[test]
fn agent_expand_falls_back_to_scan_when_hint_is_stale() {
    let dir = TempDir::new().expect("tempdir");
    write_file(
        &dir.path().join("src/lib.rs"),
        "pub fn auth_flow() {}\npub fn call() { auth_flow(); }\n",
    );

    let mut locate_cmd = Command::new(assert_cmd::cargo::cargo_bin!("cgrep"));
    let locate_assert = locate_cmd
        .current_dir(dir.path())
        .args(["agent", "locate", "auth_flow"])
        .assert()
        .success();
    let locate_stdout = String::from_utf8(locate_assert.get_output().stdout.clone()).expect("utf8");
    let locate_json: Value = serde_json::from_str(&locate_stdout).expect("json2");
    let first_id = locate_json["results"]
        .as_array()
        .and_then(|arr| arr.first())
        .and_then(|v| v.get("id"))
        .and_then(Value::as_str)
        .expect("result id")
        .to_string();

    let hint_path = dir
        .path()
        .join(".cgrep")
        .join("cache")
        .join("agent_expand_hints.json");
    let mut hint_json: Value =
        serde_json::from_str(&fs::read_to_string(&hint_path).expect("hint cache")).expect("hint");
    if let Some(entries) = hint_json.get_mut("entries").and_then(Value::as_array_mut) {
        for entry in entries {
            if entry.get("id").and_then(Value::as_str) == Some(first_id.as_str()) {
                entry["path"] = Value::String("src/missing.rs".to_string());
            }
        }
    }
    fs::write(
        &hint_path,
        serde_json::to_string_pretty(&hint_json).expect("encode hint"),
    )
    .expect("write hint");

    let mut expand_cmd = Command::new(assert_cmd::cargo::cargo_bin!("cgrep"));
    let expand_assert = expand_cmd
        .current_dir(dir.path())
        .args(["agent", "expand", "--id", &first_id, "-C", "1"])
        .assert()
        .success();
    let expand_stdout = String::from_utf8(expand_assert.get_output().stdout.clone()).expect("utf8");
    let expand_json: Value = serde_json::from_str(&expand_stdout).expect("expand json");

    assert_eq!(expand_json["meta"]["hint_resolved_ids"], 0);
    assert!(
        expand_json["meta"]["scan_resolved_ids"]
            .as_u64()
            .unwrap_or(0)
            >= 1
    );
    assert_eq!(expand_json["results"][0]["id"], first_id);
}

#[test]
fn search_json2_does_not_persist_agent_hints() {
    let dir = TempDir::new().expect("tempdir");
    write_file(&dir.path().join("sample.txt"), "needle\n");

    let mut search_cmd = Command::new(assert_cmd::cargo::cargo_bin!("cgrep"));
    search_cmd
        .current_dir(dir.path())
        .args(["--format", "json2", "search", "needle", "--no-index"])
        .assert()
        .success();

    let hint_path = dir
        .path()
        .join(".cgrep")
        .join("cache")
        .join("agent_expand_hints.json");
    assert!(!hint_path.exists());
}
