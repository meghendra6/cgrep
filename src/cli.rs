// SPDX-License-Identifier: MIT OR Apache-2.0

//! CLI argument parsing using clap

use clap::{Parser, Subcommand};
use clap_complete::Shell;

/// cgrep - Local semantic code search tool
///
/// A high-performance search tool combining AST analysis with BM25 ranking.
/// Supports symbol search, dependency tracking, and full-text search.
#[derive(Parser, Debug)]
#[command(name = "cgrep")]
#[command(
    author,
    version,
    about,
    long_about = None,
    override_usage = "cgrep [OPTIONS] <COMMAND>",
    after_help = "CLI fast path:\n  cgrep s \"token refresh\" -p src/ --glob \"*.rs\"\n  cgrep read src/auth.rs\n  cgrep d handle_auth\n  cgrep r AuthService -M auto\n\nAgent / MCP fast path:\n  cgrep map -p src/ --depth 2\n  cgrep --format json2 --compact agent locate \"token validation\" -p src/\n  cgrep --format json2 --compact agent expand --id <ID> -C 8\n  cgrep read src/auth.rs\n\nAgent / MCP setup:\n  cgrep agent install codex\n  cgrep mcp install cursor\n\nOptional preflight for broad tasks:\n  cgrep --format json2 --compact agent plan \"trace auth flow\" -p src/\n  # CLI-only stage 0 before the fast path when locate/expand is still ambiguous\n\nLiteral query tips:\n  cgrep search -- --literal\n  cgrep s -- --help\n  cgrep s read\n\nScope narrowing / rescope:\n  -p src/              narrow to a subtree first\n  --glob \"*.rs\"       keep one file family\n  -u HEAD              changed files only\n  -t rust              file-type filter\n  If results are noisy, empty, slow, or capped: rescope first, then lower limit/context.\n  For agent/MCP payloads, prefer -P agent or -B tight.\n\nMode vs profile:\n  cgrep s \"auth flow\" -M keyword    # search engine\n  cgrep s \"auth flow\" -P agent      # retrieval preset\n  cgrep r UserService -M auto        # usage lookup mode\n  MCP cgrep_search accepts mode=auto|default to keep the default search behavior"
)]
pub struct Cli {
    /// Output format (text or json)
    #[arg(long, global = true)]
    pub format: Option<OutputFormat>,

    /// Compact JSON output (no pretty formatting)
    #[arg(long, global = true)]
    pub compact: bool,

    #[command(subcommand)]
    pub command: Commands,
}

/// Output format for results
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum OutputFormat {
    Text,
    Json,
    /// Structured JSON for AI agents (`meta` + `results`)
    Json2,
}

/// Search mode for queries
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, clap::ValueEnum)]
pub enum CliSearchMode {
    /// BM25 keyword search only
    #[default]
    Keyword,
    /// Experimental: embedding-based semantic search only
    Semantic,
    /// Experimental: combined BM25 + embedding search
    Hybrid,
}

/// Output budget preset for token-efficient responses
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum CliBudgetPreset {
    Tight,
    Balanced,
    Full,
    Off,
}

/// Usage lookup strategy for callers/references
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum UsageSearchMode {
    /// Prefer AST when language parser is available, otherwise regex fallback
    Auto,
    /// Regex-only text matching
    Regex,
    /// AST-only matching for supported languages
    Ast,
}

/// Agent provider for install/uninstall commands
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum AgentProvider {
    ClaudeCode,
    Codex,
    Copilot,
    Cursor,
    Opencode,
}

#[derive(Subcommand, Debug)]
pub enum AgentCommands {
    /// Stage 1: locate candidate code regions with minimal payload
    #[command(
        visible_aliases = ["l", "loc"],
        after_help = "Examples:\n  cgrep --format json2 --compact agent locate \"token validation\" -p src/\n  cgrep agent locate \"retry budget\" -u\n\nNext step:\n  Expand the best result with: cgrep --format json2 --compact agent expand --id <ID> -C 8"
    )]
    Locate {
        /// Search query (natural language or keywords)
        query: String,

        /// Path to search in (defaults to current directory)
        #[arg(short, long)]
        path: Option<String>,

        /// Limit search to files changed since revision (default: HEAD)
        #[arg(short = 'u', long, num_args = 0..=1, default_missing_value = "HEAD")]
        changed: Option<String>,

        /// Maximum number of results to return
        #[arg(short = 'm', long = "limit")]
        limit: Option<usize>,

        /// Search mode: keyword, semantic, or hybrid (semantic/hybrid are experimental)
        #[arg(short = 'M', long, value_enum)]
        mode: Option<CliSearchMode>,

        /// Output budget preset (default: balanced)
        #[arg(short = 'B', long, value_enum)]
        budget: Option<CliBudgetPreset>,
    },

    /// Stage 2: expand selected locate result IDs into richer context
    #[command(
        visible_aliases = ["x", "ex"],
        after_help = "Examples:\n  cgrep --format json2 --compact agent expand --id abc123 -C 8\n  cgrep agent expand --id abc123 --id def456 -C 4\n\nTip:\n  Run `agent locate` first and expand only the IDs you want to inspect."
    )]
    Expand {
        /// Result ID from `agent locate` (repeatable)
        #[arg(long = "id", required = true)]
        ids: Vec<String>,

        /// Path to search in (defaults to current directory)
        #[arg(short, long)]
        path: Option<String>,

        /// Context lines to return around each ID match
        #[arg(short = 'C', long)]
        context: Option<usize>,
    },

    /// Stage 0: deterministic orchestration plan across map/locate/expand
    #[command(
        visible_aliases = ["p", "pl"],
        after_help = "Examples:\n  cgrep --format json2 --compact agent plan \"trace authentication middleware flow\"\n  cgrep agent plan \"review retry handling\" -p src/ -u\n\nUse plan as an optional CLI-only stage 0 before map -> locate -> expand when the task is broad, ambiguous, or multi-step.\nIf locate/expand is already clear, skip plan."
    )]
    Plan {
        /// Task or question to plan for
        query: String,

        /// Path to search in (defaults to current directory)
        #[arg(short, long)]
        path: Option<String>,

        /// Limit planning scope to files changed since revision (default: HEAD)
        #[arg(short = 'u', long, num_args = 0..=1, default_missing_value = "HEAD")]
        changed: Option<String>,

        /// Search mode to use for locate stage
        #[arg(short = 'M', long, value_enum)]
        mode: Option<CliSearchMode>,

        /// Output budget preset for locate stage (default: balanced)
        #[arg(short = 'B', long, value_enum)]
        budget: Option<CliBudgetPreset>,

        /// Planning profile label (default: agent)
        #[arg(short = 'P', long, default_value = "agent")]
        profile: String,

        /// Maximum number of emitted steps
        #[arg(long = "max-steps")]
        max_steps: Option<usize>,

        /// Maximum number of candidate regions in the final plan output
        #[arg(long = "max-candidates")]
        max_candidates: Option<usize>,
    },

    /// Install cgrep instructions for an AI agent provider
    #[command(
        visible_aliases = ["add"],
        after_help = "Examples:\n  cgrep agent install codex\n  cgrep agent install claude-code\n\nThis is the easiest path for supported agents because it installs cgrep usage instructions and MCP wiring where available."
    )]
    Install {
        #[arg(value_enum)]
        provider: AgentProvider,
    },

    /// Uninstall cgrep instructions for an AI agent provider
    #[command(
        visible_aliases = ["rm"],
        after_help = "Examples:\n  cgrep agent uninstall codex\n  cgrep agent uninstall cursor"
    )]
    Uninstall {
        #[arg(value_enum)]
        provider: AgentProvider,
    },
}

#[derive(Subcommand, Debug)]
pub enum DaemonCommands {
    /// Start background indexing daemon
    #[command(visible_aliases = ["up"])]
    Start {
        /// Path to monitor (defaults to current directory)
        #[arg(short, long)]
        path: Option<String>,

        /// Debounce interval in seconds (default: 15)
        #[arg(short = 'd', long, default_value = "15")]
        debounce: u64,

        /// Minimum time between reindex operations in seconds (default: 180)
        #[arg(short = 'i', long = "min-interval", default_value = "180")]
        min_interval: u64,

        /// Force reindex if events keep arriving for this many seconds (default: 180)
        #[arg(short = 'b', long = "max-batch-delay", default_value = "180")]
        max_batch_delay: u64,

        /// Disable adaptive backoff (adaptive is on by default)
        #[arg(long = "no-adaptive")]
        no_adaptive: bool,
    },

    /// Stop background indexing daemon
    #[command(visible_aliases = ["down"])]
    Stop {
        /// Path containing daemon state (defaults to current directory)
        #[arg(short, long)]
        path: Option<String>,
    },

    /// Print daemon status
    #[command(visible_aliases = ["st"])]
    Status {
        /// Path containing daemon state (defaults to current directory)
        #[arg(short, long)]
        path: Option<String>,
    },

    /// Internal: run file-change monitor loop for daemon workers
    #[command(name = "__watch-worker", hide = true)]
    WatchWorker {
        /// Path to monitor (defaults to current directory)
        #[arg(short, long)]
        path: Option<String>,

        /// Debounce interval in seconds (default: 15)
        #[arg(short = 'd', long, default_value = "15")]
        debounce: u64,

        /// Minimum time between reindex operations in seconds (default: 180)
        #[arg(short = 'i', long = "min-interval", default_value = "180")]
        min_interval: u64,

        /// Force reindex if events keep arriving for this many seconds (default: 180)
        #[arg(short = 'b', long = "max-batch-delay", default_value = "180")]
        max_batch_delay: u64,

        /// Disable adaptive backoff (adaptive is on by default)
        #[arg(long = "no-adaptive")]
        no_adaptive: bool,
    },
}

/// MCP host target for automatic config install
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum McpHost {
    ClaudeCode,
    Cursor,
    Windsurf,
    Vscode,
    ClaudeDesktop,
}

#[derive(Subcommand, Debug)]
pub enum McpCommands {
    /// Run cgrep as an MCP stdio server
    #[command(
        visible_aliases = ["run"],
        after_help = "Debug example:\n  printf '%s\\n' '{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{}}' | cgrep mcp serve"
    )]
    Serve,

    /// Install cgrep MCP server config for a host
    #[command(
        visible_aliases = ["add"],
        after_help = "Examples:\n  cgrep mcp install cursor\n  cgrep mcp install vscode\n\nTip:\n  For Codex / Claude Code / Cursor / Copilot / OpenCode, prefer `cgrep agent install <provider>` first when available."
    )]
    Install {
        #[arg(value_enum)]
        host: McpHost,
    },

    /// Remove cgrep MCP server config from a host
    #[command(
        visible_aliases = ["rm"],
        after_help = "Examples:\n  cgrep mcp uninstall cursor\n  cgrep mcp uninstall vscode"
    )]
    Uninstall {
        #[arg(value_enum)]
        host: McpHost,
    },
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Full-text search with BM25 ranking
    #[command(
        visible_aliases = ["s", "find", "q"],
        after_help = "Examples:\n  cgrep s \"token refresh\" -p src/\n  cgrep search -r --no-ignore \"auth flow\" src/\n  cgrep --format json2 --compact s \"retry budget\" -p src/ -C 2\n\nScope narrowing / rescope:\n  -p src/              narrow to a subtree first\n  --glob \"*.rs\"       keep one file family\n  -u HEAD              changed files only\n  -t rust              file-type filter\n  If CLI/MCP says timeout or output cap, rescope first, then lower limit/context or switch to --profile agent / --budget tight.\n\nMode vs profile:\n  --mode chooses the search engine: keyword|semantic|hybrid\n  --profile chooses retrieval defaults: human|agent|fast\n  MCP cgrep_search also accepts mode=auto|default to keep the default search behavior\n\nFollow-up flow:\n  cgrep read src/retry.rs\n  cgrep d handle_retry\n  cgrep r RetryBudget -M auto"
    )]
    Search {
        /// Search query (natural language or keywords)
        #[arg(required_unless_present = "help_advanced")]
        query: Option<String>,

        /// Optional path (grep-style positional form)
        #[arg(value_name = "PATH")]
        path_positional: Option<String>,

        /// Path to search in (defaults to current directory)
        #[arg(short, long, help_heading = "Core")]
        path: Option<String>,

        /// Search subdirectories recursively (grep -r, default)
        #[arg(short = 'r', long, help_heading = "Scope")]
        recursive: bool,

        /// Search only the top-level directory in the scope
        #[arg(long, conflicts_with = "recursive", help_heading = "Scope")]
        no_recursive: bool,

        /// Do not respect .gitignore/.ignore rules (forces scan mode)
        #[arg(long, help_heading = "Scope")]
        no_ignore: bool,

        /// Maximum number of results
        #[arg(
            short = 'm',
            long = "limit",
            visible_alias = "max-results",
            help_heading = "Core"
        )]
        limit: Option<usize>,

        /// Show N lines before and after each match (like grep -C)
        #[arg(short = 'C', long, help_heading = "Core")]
        context: Option<usize>,

        /// Filter by file type/language (e.g., rust, ts, python)
        #[arg(short = 't', long = "type", help_heading = "Core")]
        file_type: Option<String>,

        /// Filter files matching glob pattern (e.g., "*.rs", "src/**/*.ts")
        #[arg(short = 'g', long, visible_alias = "include", help_heading = "Core")]
        glob: Option<String>,

        /// Exclude files matching pattern
        #[arg(
            short = 'x',
            long,
            visible_alias = "exclude-dir",
            help_heading = "Core"
        )]
        exclude: Option<String>,

        /// Limit search to files changed since revision (default: HEAD)
        #[arg(
            short = 'u',
            long,
            num_args = 0..=1,
            default_missing_value = "HEAD",
            help_heading = "Core"
        )]
        changed: Option<String>,

        /// Output budget preset (tight, balanced, full, off)
        #[arg(short = 'B', long, value_enum, help_heading = "Core")]
        budget: Option<CliBudgetPreset>,

        /// Use a retrieval preset (human/user, agent/ai, fast/quick); does not change the search engine
        #[arg(short = 'P', long, help_heading = "Core")]
        profile: Option<String>,

        /// Suppress statistics output
        #[arg(short = 'q', long, help_heading = "Core")]
        quiet: bool,

        /// Treat query as a regular expression (scan mode)
        #[arg(long, help_heading = "Mode")]
        regex: bool,

        /// Grep compatibility flag (ignore case, default behavior)
        #[arg(
            short = 'i',
            long = "ignore-case",
            conflicts_with = "case_sensitive",
            help_heading = "Mode"
        )]
        ignore_case: bool,

        /// Case-sensitive search (scan mode)
        #[arg(long, conflicts_with = "ignore_case", help_heading = "Mode")]
        case_sensitive: bool,

        /// Search engine: keyword, semantic, or hybrid. Use `--profile` for retrieval presets.
        #[arg(short = 'M', long, value_enum, help_heading = "Mode")]
        mode: Option<CliSearchMode>,

        /// Emit deterministic score component breakdown for top matches
        #[arg(long, help_heading = "Mode")]
        explain: bool,

        /// Deprecated: use `--mode keyword`
        #[arg(
            long,
            hide = true,
            conflicts_with = "semantic",
            conflicts_with = "hybrid"
        )]
        keyword: bool,

        /// Deprecated: use `--mode semantic`
        #[arg(
            long,
            hide = true,
            conflicts_with = "keyword",
            conflicts_with = "hybrid"
        )]
        semantic: bool,

        /// Deprecated: use `--mode hybrid`
        #[arg(
            long,
            hide = true,
            conflicts_with = "keyword",
            conflicts_with = "semantic"
        )]
        hybrid: bool,

        /// Print advanced options for search and exit
        #[arg(long, help_heading = "Help")]
        help_advanced: bool,

        /// Context pack size for agent mode (merges overlapping context)
        #[arg(long, hide = true)]
        context_pack: Option<usize>,

        /// Enable agent session caching
        #[arg(long, hide = true)]
        agent_cache: bool,

        /// Cache TTL in milliseconds (default: 600000 = 10 minutes)
        #[arg(long, hide = true)]
        cache_ttl: Option<u64>,

        /// Maximum characters per snippet in output
        #[arg(long, hide = true)]
        max_chars_per_snippet: Option<usize>,

        /// Maximum total characters across returned results
        #[arg(long, hide = true)]
        max_total_chars: Option<usize>,

        /// Maximum context characters per result (before+after)
        #[arg(long, hide = true)]
        max_context_chars: Option<usize>,

        /// Remove duplicated context lines across results
        #[arg(long, hide = true)]
        dedupe_context: bool,

        /// Use short path aliases (p1, p2, ...) in json2 output with lookup table in meta
        #[arg(long, hide = true)]
        path_alias: bool,

        /// Suppress repeated boilerplate lines (imports/headers) in snippets and context
        #[arg(long, hide = true)]
        suppress_boilerplate: bool,

        /// Enable fuzzy matching (allows 1-2 character differences)
        #[arg(short = 'f', long, hide = true)]
        fuzzy: bool,

        /// Do not use the index; scan files directly
        #[arg(long, hide = true)]
        no_index: bool,

        /// Internal flag for metadata when MCP bootstrapped an index before search
        #[arg(long, hide = true)]
        bootstrap_index: bool,
    },

    /// Read a file with smart full/outline output
    #[command(
        visible_aliases = ["rd", "cat", "view"],
        after_help = "Examples:\n  cgrep read src/auth.rs\n  cgrep read src/query/search.rs --section 640-720\n  cgrep read README.md --section \"Agent-Friendly Output\"\n\nTypical flow:\n  Search first, then open the best hit with `cgrep read <path>`."
    )]
    Read {
        /// File path to read
        path: String,

        /// Read only a specific section (line range `start-end` or markdown heading)
        #[arg(short = 's', long)]
        section: Option<String>,

        /// Force full content output (disable smart outline mode)
        #[arg(long)]
        full: bool,
    },

    /// Print a structural codebase map
    #[command(
        visible_aliases = ["mp", "tree"],
        after_help = "Examples:\n  cgrep map --depth 2\n  cgrep map -p src/ --depth 3\n\nUse map first when you need a quick overview before search/read."
    )]
    Map {
        /// Root path to map (defaults to current directory)
        #[arg(short, long)]
        path: Option<String>,

        /// Maximum directory depth (default: 3)
        #[arg(short = 'd', long, default_value = "3")]
        depth: usize,
    },

    /// Agent-optimized workflow: locate/expand/install/uninstall
    #[command(
        visible_aliases = ["a"],
        after_help = "Recommended flow:\n  cgrep agent install codex\n  cgrep --format json2 --compact agent locate \"token validation\" -p src/\n  cgrep --format json2 --compact agent expand --id <ID> -C 8\n\nOptional fallback / stage 0:\n  cgrep --format json2 --compact agent plan \"trace auth flow\" -p src/\n\nFast recovery if locate/expand gets noisy or expensive:\n  rescope with -p -> --glob -> -u -> file type\n  lower limit/context before widening again\n  prefer --profile agent or --budget tight for smaller payloads\n\nUse `agent install` when you want cgrep wired into an AI coding agent.\nUse `locate`/`expand` as the default low-token loop.\nUse `agent plan` only as a CLI-only preflight when the task is broad, ambiguous, or locate/expand still needs orchestration."
    )]
    Agent {
        #[command(subcommand)]
        command: AgentCommands,
    },

    /// Manage background indexing daemon
    #[command(visible_aliases = ["bg"])]
    Daemon {
        #[command(subcommand)]
        command: DaemonCommands,
    },

    /// Print index readiness and background build status
    #[command(visible_aliases = ["st"])]
    Status {
        /// Path to inspect (defaults to current directory)
        #[arg(short, long)]
        path: Option<String>,
    },

    /// MCP server and host config integration
    #[command(
        after_help = "Examples:\n  cgrep mcp install cursor\n  cgrep mcp install vscode\n  cgrep mcp serve\n\nTip:\n  If you use Codex, Claude Code, Cursor, Copilot, or OpenCode, `cgrep agent install <provider>` is usually the best starting point."
    )]
    Mcp {
        #[command(subcommand)]
        command: McpCommands,
    },

    /// Search for symbols (functions, classes, etc.)
    #[command(visible_aliases = ["sym", "sy"])]
    Symbols {
        /// Symbol name to search for
        name: String,

        /// Filter by symbol type (function, class, variable, etc.)
        #[arg(short = 'T', long = "type")]
        symbol_type: Option<String>,

        /// Filter by language (typescript, python, rust, etc.)
        #[arg(short, long)]
        lang: Option<String>,

        /// Filter by file type/language (e.g., rust, ts, python)
        #[arg(short = 't', long = "file-type")]
        file_type: Option<String>,

        /// Filter files matching glob pattern (e.g., "*.rs", "src/**/*.ts")
        #[arg(short = 'g', long, visible_alias = "include")]
        glob: Option<String>,

        /// Exclude files matching pattern
        #[arg(short = 'x', long, visible_alias = "exclude-dir")]
        exclude: Option<String>,

        /// Limit symbol search to files changed since revision (default: HEAD)
        #[arg(short = 'u', long, num_args = 0..=1, default_missing_value = "HEAD")]
        changed: Option<String>,

        /// Suppress statistics output
        #[arg(short = 'q', long)]
        quiet: bool,
    },

    /// Find symbol definition location
    #[command(visible_aliases = ["def", "d"])]
    Definition {
        /// Symbol name to find definition for
        name: String,

        /// Path to search in (defaults to current directory)
        #[arg(short, long)]
        path: Option<String>,

        /// Maximum number of results
        #[arg(
            short = 'm',
            long = "limit",
            visible_alias = "max-results",
            default_value = "20"
        )]
        max_results: usize,
    },

    /// Find all callers of a function
    #[command(visible_aliases = ["calls", "c"])]
    Callers {
        /// Function name to find callers for
        function: String,

        /// Usage matching strategy (auto, regex, ast); separate from search `--mode`
        #[arg(short = 'M', long, value_enum, default_value = "auto")]
        mode: UsageSearchMode,
    },

    /// Find all references to a symbol
    #[command(visible_aliases = ["refs", "r"])]
    References {
        /// Symbol name to find references for
        name: String,

        /// Path to search in (defaults to current directory)
        #[arg(short, long)]
        path: Option<String>,

        /// Maximum number of results
        #[arg(
            short = 'm',
            long = "limit",
            visible_alias = "max-results",
            default_value = "50"
        )]
        max_results: usize,

        /// Limit references to files changed since revision (default: HEAD)
        #[arg(short = 'u', long, num_args = 0..=1, default_missing_value = "HEAD")]
        changed: Option<String>,

        /// Usage matching strategy (auto, regex, ast); separate from search `--mode`
        #[arg(short = 'M', long, value_enum, default_value = "auto")]
        mode: UsageSearchMode,
    },

    /// Find files that depend on a given file
    #[command(visible_aliases = ["deps", "dep"])]
    Dependents {
        /// File path to find dependents for
        file: String,
    },

    /// Build or rebuild the search index
    #[command(visible_aliases = ["ix", "i"])]
    Index {
        /// Path to index (defaults to current directory)
        #[arg(short, long)]
        path: Option<String>,

        /// Force full reindex
        #[arg(short, long)]
        force: bool,

        /// Embedding generation mode: auto, precompute, or off
        #[arg(short = 'E', long, default_value = "off")]
        embeddings: String,

        /// Force regeneration of all embeddings
        #[arg(short = 'F', long)]
        embeddings_force: bool,

        /// Use a high-memory index writer (1GiB budget)
        #[arg(short = 'H', long)]
        high_memory: bool,

        /// Include files ignored by .gitignore/.ignore (opt-out of default ignore-respecting index)
        #[arg(long)]
        include_ignored: bool,

        /// Build index asynchronously in background and return immediately
        #[arg(long)]
        background: bool,

        /// Internal: spawned background index worker
        #[arg(long, hide = true)]
        background_worker: bool,

        /// Reuse local compatible index artifacts: off, strict, or auto
        #[arg(long = "reuse", default_value = "off")]
        reuse: String,

        /// Disable manifest-based change detection and use legacy incremental behavior
        #[arg(long = "no-manifest")]
        no_manifest: bool,

        /// Update only the manifest and diff summary without reindexing docs
        #[arg(long = "manifest-only", conflicts_with = "no_manifest")]
        manifest_only: bool,

        /// Print deterministic added/modified/deleted diff after manifest scan
        #[arg(long = "print-diff", conflicts_with = "no_manifest")]
        print_diff: bool,

        /// Include a path even if it is ignored by .gitignore/.ignore (repeatable)
        #[arg(long = "include-path")]
        include_paths: Vec<String>,

        /// Paths/patterns to exclude (can be specified multiple times)
        #[arg(long = "exclude", short = 'e')]
        exclude_paths: Vec<String>,
    },

    /// Install cgrep for Claude Code
    #[command(name = "install-claude-code", hide = true)]
    InstallClaudeCode,

    /// Uninstall cgrep from Claude Code
    #[command(name = "uninstall-claude-code", hide = true)]
    UninstallClaudeCode,

    /// Install cgrep for Codex
    #[command(name = "install-codex", hide = true)]
    InstallCodex,

    /// Uninstall cgrep from Codex
    #[command(name = "uninstall-codex", hide = true)]
    UninstallCodex,

    /// Install cgrep for GitHub Copilot
    #[command(name = "install-copilot", hide = true)]
    InstallCopilot,

    /// Uninstall cgrep from GitHub Copilot
    #[command(name = "uninstall-copilot", hide = true)]
    UninstallCopilot,

    /// Install cgrep for OpenCode
    #[command(name = "install-opencode", hide = true)]
    InstallOpencode,

    /// Uninstall cgrep from OpenCode
    #[command(name = "uninstall-opencode", hide = true)]
    UninstallOpencode,

    /// Generate shell completions
    Completions {
        /// Shell to generate completions for
        #[arg(value_enum)]
        shell: Shell,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::{CommandFactory, Parser};

    #[test]
    fn search_alias_and_short_flags_parse() {
        let cli = Cli::try_parse_from([
            "cgrep",
            "s",
            "auth flow",
            "-M",
            "keyword",
            "-B",
            "tight",
            "-P",
            "agent",
            "-x",
            "target/**",
            "-u",
        ])
        .expect("parse search alias");

        match cli.command {
            Commands::Search {
                query,
                mode,
                budget,
                profile,
                exclude,
                changed,
                explain,
                ..
            } => {
                assert_eq!(query.as_deref(), Some("auth flow"));
                assert_eq!(mode, Some(CliSearchMode::Keyword));
                assert_eq!(budget, Some(CliBudgetPreset::Tight));
                assert_eq!(profile.as_deref(), Some("agent"));
                assert_eq!(exclude.as_deref(), Some("target/**"));
                assert_eq!(changed.as_deref(), Some("HEAD"));
                assert!(!explain);
            }
            other => panic!("expected search command, got {other:?}"),
        }
    }

    #[test]
    fn search_with_positional_path_parses() {
        let cli = Cli::try_parse_from(["cgrep", "search", "auth flow", "src"])
            .expect("parse search with positional path");

        match cli.command {
            Commands::Search {
                query,
                path_positional,
                ..
            } => {
                assert_eq!(query.as_deref(), Some("auth flow"));
                assert_eq!(path_positional.as_deref(), Some("src"));
            }
            other => panic!("expected search command, got {other:?}"),
        }
    }

    #[test]
    fn search_scope_flags_parse() {
        let cli = Cli::try_parse_from(["cgrep", "search", "-r", "--no-ignore", "needle", "src"])
            .expect("parse search scope flags");

        match cli.command {
            Commands::Search {
                query,
                path_positional,
                recursive,
                no_ignore,
                ..
            } => {
                assert_eq!(query.as_deref(), Some("needle"));
                assert_eq!(path_positional.as_deref(), Some("src"));
                assert!(recursive);
                assert!(no_ignore);
            }
            other => panic!("expected search command, got {other:?}"),
        }
    }

    #[test]
    fn search_explain_flag_parses() {
        let cli = Cli::try_parse_from(["cgrep", "search", "needle", "--explain"])
            .expect("parse search explain flag");

        match cli.command {
            Commands::Search { explain, .. } => {
                assert!(explain);
            }
            other => panic!("expected search command, got {other:?}"),
        }
    }

    #[test]
    fn definition_short_alias_parses() {
        let cli = Cli::try_parse_from(["cgrep", "d", "handle_auth", "-p", "src", "-m", "7"])
            .expect("parse definition");
        match cli.command {
            Commands::Definition {
                name,
                path,
                max_results,
            } => {
                assert_eq!(name, "handle_auth");
                assert_eq!(path.as_deref(), Some("src"));
                assert_eq!(max_results, 7);
            }
            other => panic!("expected definition command, got {other:?}"),
        }
    }

    #[test]
    fn agent_alias_and_short_flags_parse() {
        let cli = Cli::try_parse_from([
            "cgrep",
            "a",
            "l",
            "token validation",
            "-u",
            "-M",
            "keyword",
            "-B",
            "balanced",
        ])
        .expect("parse agent locate alias");

        match cli.command {
            Commands::Agent {
                command:
                    AgentCommands::Locate {
                        query,
                        changed,
                        mode,
                        budget,
                        ..
                    },
            } => {
                assert_eq!(query, "token validation");
                assert_eq!(changed.as_deref(), Some("HEAD"));
                assert_eq!(mode, Some(CliSearchMode::Keyword));
                assert_eq!(budget, Some(CliBudgetPreset::Balanced));
            }
            other => panic!("expected agent locate command, got {other:?}"),
        }
    }

    #[test]
    fn references_short_alias_and_mode_parse() {
        let cli = Cli::try_parse_from(["cgrep", "r", "UserService", "-M", "ast"])
            .expect("parse references alias");

        match cli.command {
            Commands::References { name, mode, .. } => {
                assert_eq!(name, "UserService");
                assert_eq!(mode, UsageSearchMode::Ast);
            }
            other => panic!("expected references command, got {other:?}"),
        }
    }

    #[test]
    fn index_manifest_flags_parse() {
        let cli = Cli::try_parse_from(["cgrep", "index", "--manifest-only", "--print-diff"])
            .expect("parse index manifest flags");

        match cli.command {
            Commands::Index {
                manifest_only,
                print_diff,
                no_manifest,
                ..
            } => {
                assert!(manifest_only);
                assert!(print_diff);
                assert!(!no_manifest);
            }
            other => panic!("expected index command, got {other:?}"),
        }
    }

    #[test]
    fn index_background_flag_parses() {
        let cli = Cli::try_parse_from(["cgrep", "index", "--background"])
            .expect("parse background index");

        match cli.command {
            Commands::Index {
                background,
                background_worker,
                reuse,
                ..
            } => {
                assert!(background);
                assert!(!background_worker);
                assert_eq!(reuse, "off");
            }
            other => panic!("expected index command, got {other:?}"),
        }
    }

    #[test]
    fn index_reuse_mode_parses() {
        let cli =
            Cli::try_parse_from(["cgrep", "index", "--reuse", "auto"]).expect("parse reuse mode");

        match cli.command {
            Commands::Index { reuse, .. } => {
                assert_eq!(reuse, "auto");
            }
            other => panic!("expected index command, got {other:?}"),
        }
    }

    #[test]
    fn status_alias_parses() {
        let cli = Cli::try_parse_from(["cgrep", "st", "-p", "src"]).expect("parse status alias");
        match cli.command {
            Commands::Status { path } => {
                assert_eq!(path.as_deref(), Some("src"));
            }
            other => panic!("expected status command, got {other:?}"),
        }
    }

    #[test]
    fn watch_command_is_not_available() {
        assert!(Cli::try_parse_from(["cgrep", "watch"]).is_err());
    }

    #[test]
    fn root_help_highlights_search_read_and_agent_install_flows() {
        let help = Cli::command().render_help().to_string();
        assert!(help.contains("CLI fast path:"));
        assert!(help.contains("Agent / MCP fast path:"));
        assert!(help.contains("Optional preflight for broad tasks:"));
        assert!(help.contains("cgrep read src/auth.rs"));
        assert!(help.contains("cgrep agent install codex"));
        assert!(help.contains("cgrep s -- --help"));
        assert!(help.contains("Mode vs profile:"));
        assert!(help.contains("mode=auto|default"));
    }

    #[test]
    fn read_help_includes_section_examples() {
        let mut command = Cli::command();
        let help = command
            .find_subcommand_mut("read")
            .expect("read subcommand")
            .render_help()
            .to_string();
        assert!(help.contains("cgrep read src/query/search.rs --section 640-720"));
        assert!(help.contains("Search first, then open the best hit"));
    }

    #[test]
    fn search_help_clarifies_mode_vs_profile_split() {
        let mut command = Cli::command();
        let help = command
            .find_subcommand_mut("search")
            .expect("search subcommand")
            .render_help()
            .to_string();
        assert!(help.contains("Mode vs profile:"));
        assert!(help.contains("--mode chooses the search engine"));
        assert!(help.contains("--profile chooses retrieval defaults"));
        assert!(help.contains("mode=auto|default"));
    }

    #[test]
    fn agent_help_includes_install_and_plan_flow() {
        let mut command = Cli::command();
        let help = command
            .find_subcommand_mut("agent")
            .expect("agent subcommand")
            .render_help()
            .to_string();
        assert!(help.contains("Recommended flow:"));
        assert!(help.contains("cgrep agent install codex"));
        assert!(help.contains("Optional fallback / stage 0:"));
        assert!(help.contains("CLI-only preflight"));
        assert!(help.contains("cgrep --format json2 --compact agent plan"));
    }

    #[test]
    fn mcp_help_points_users_to_agent_install_when_relevant() {
        let mut command = Cli::command();
        let help = command
            .find_subcommand_mut("mcp")
            .expect("mcp subcommand")
            .render_help()
            .to_string();
        assert!(help.contains("cgrep mcp install cursor"));
        assert!(help.contains("cgrep mcp serve"));
        assert!(help.contains("cgrep agent install <provider>"));
    }
}
