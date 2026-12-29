# `atto-proj-sync`

Rust CLI for configuring and synchronizing all `atto-lang` GitHub Projects v2 boards in Kanban view (`BOARD_LAYOUT`) from live repository state:

- **Main-branch commits & merged PRs** → `Done` (plus closing any open issues fixed by `main` commits or merged PRs)
- **Open non-draft PRs** → `In review` (plus referenced open issues)
- **Open draft PRs** → `In progress` (plus referenced open issues)
- **Prioritized open issues** (`P0` / `ready` / `priority: high` / `critical`) → `Ready`
- **Remaining open issues** → `Backlog`

## Usage

```bash
# 1. Collect issues, open PRs, recent merged PRs, and main commits across all mapped repos
cargo run --manifest-path tools/atto-proj-sync/Cargo.toml -- collect-repos

# 2. Configure BOARD_LAYOUT Kanban views, 5-column Status options, and repository links
GH_TOKEN=<project-pat> cargo run --manifest-path tools/atto-proj-sync/Cargo.toml -- setup-boards

# 3. Preview planned additions and status updates
GH_TOKEN=<project-pat> cargo run --manifest-path tools/atto-proj-sync/Cargo.toml -- dry-run

# 4. Apply item additions and status updates across all projects
GH_TOKEN=<project-pat> cargo run --manifest-path tools/atto-proj-sync/Cargo.toml -- sync

# 5. Verify BOARD_LAYOUT and zero closed/merged status mismatches
GH_TOKEN=<project-pat> cargo run --manifest-path tools/atto-proj-sync/Cargo.toml -- verify
```

## Options & Environment

- `--state-file <PATH>` / `ATTO_PROJ_STATE_FILE`: path for `collect-repos` output and `dry-run`/`sync` input (default: `.atto-proj-sync/repo_state.json`).
- `--verify-out <PATH>`: path for `verify` JSON report (default: `.atto-proj-sync/projects_verified.json`).
- `GH_TOKEN`: GitHub token with `project` and `repo` scopes for `setup-boards`, `dry-run`, `sync`, and `verify`.
- `ATTO_READ_TOKEN` (optional): separate read-only token used by `collect-repos` to preserve project-mutation rate-limit budget; falls back to default `gh` CLI authentication.
