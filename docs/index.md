# cgrep Docs

Local-first code search for developers and AI coding agents.

Current release: **v1.5.2**

## Canonical Decision Tree

Choose the path that matches your task:

### Human CLI fast path

```bash
cgrep s "token validation" src/
cgrep read src/auth.rs
cgrep d handle_auth
cgrep r handle_auth
cgrep c handle_auth
```

### Agent / MCP fast path

```bash
cgrep map --depth 2
ID=$(cgrep agent locate "where token validation happens" --compact | jq -r '.results[0].id')
cgrep agent expand --id "$ID" -C 8 --compact
cgrep read src/auth.rs
cgrep d handle_auth
cgrep r handle_auth
```

### Optional stage 0

If the task is broad or ambiguous, start with:

```bash
cgrep --format json2 --compact agent plan "trace authentication middleware flow"
```

## Workflow Principles

These defaults are intentionally opinionated:

1. Keep the hot path small.
2. Narrow scope before widening it.
3. Prefer structured retrieval over brute-force reading.
4. Use `agent plan` only when the task is still ambiguous.
5. Rescope first when a request is noisy, slow, empty, or capped.

Rule of thumb:

- Human CLI: `search -> read -> definition/references/callers`
- Agent / MCP: `map -> locate -> expand -> read -> definition/references/callers`

## Start Here (2 Minutes)

```bash
# Install
curl -fsSL https://raw.githubusercontent.com/meghendra6/cgrep/main/scripts/install_release.sh | bash

# Human CLI quickstart
cgrep s "token validation" src/
cgrep read src/auth.rs
cgrep d handle_auth
```

## By Goal

| Goal | Open this page |
|---|---|
| Install quickly | [Installation](./installation.md) |
| Learn daily commands | [Usage](./usage.md) |
| Set up AI-agent retrieval | [Agent Workflow](./agent.md) |
| Connect MCP hosts | [MCP](./mcp.md) |
| Keep index warm while coding | [Indexing and Daemon](./indexing-watch.md) |
| Fix common issues | [Troubleshooting](./troubleshooting.md) |

## AI Agent Setup (Required vs Optional)

```bash
# One-time install (choose one)
cgrep agent install codex
cgrep agent install claude-code
cgrep agent install cursor
cgrep agent install copilot
cgrep agent install opencode
```

- Required: restart the agent session once.
- Not required for normal usage: manual `cgrep index` or `cgrep daemon start`.
- Optional CLI retrieval examples are in [agent.md](./agent.md).
- Canonical workflow details are mirrored in [usage.md](./usage.md), [agent.md](./agent.md), and [mcp.md](./mcp.md).

## Benchmark Snapshot (PyTorch, Codex, runs=2)

- Date: **February 22, 2026 (UTC)**
- Baseline billable tokens: **151,466**
- cgrep billable tokens: **69,874**
- Billable token reduction: **53.9%**

Reports:
- [Codex Agent Efficiency](./benchmarks/pytorch-codex-agent-efficiency.md)
- [Search Option Performance](./benchmarks/pytorch-search-options-performance.md)
- [Agent Token Efficiency](./benchmarks/pytorch-agent-token-efficiency.md)

## Language

- Korean hub: [ko/index.md](./ko/index.md)
- Repository README (EN/KO/中文): [README.md](https://github.com/meghendra6/cgrep/blob/main/README.md)
