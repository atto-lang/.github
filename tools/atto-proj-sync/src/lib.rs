//! Pure domain logic, repository-to-project mappings, and Kanban status classification
//! for `atto-proj-sync`.

use std::collections::{BTreeMap, HashSet};

/// Canonical GitHub Projects v2 Kanban status column names.
pub const STATUS_BACKLOG: &str = "Backlog";
pub const STATUS_READY: &str = "Ready";
pub const STATUS_IN_PROGRESS: &str = "In progress";
pub const STATUS_IN_REVIEW: &str = "In review";
pub const STATUS_DONE: &str = "Done";

/// Default state snapshot path produced by `collect-repos` and read by `dry-run` / `sync`.
pub const DEFAULT_STATE_FILE: &str = ".atto-proj-sync/repo_state.json";

/// Default verification report path produced by `verify`.
pub const DEFAULT_VERIFY_FILE: &str = ".atto-proj-sync/projects_verified.json";

/// Subcommands supported by the `atto-proj-sync` CLI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandAction {
    CollectRepos,
    SetupBoards,
    DryRun,
    Sync,
    Verify,
    Help,
}

/// Parsed CLI options.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliConfig {
    pub action: CommandAction,
    pub state_file: String,
    pub verify_file: String,
}

/// Parse CLI arguments and environment overrides into a [`CliConfig`].
pub fn parse_args(args: &[String], env_state_file: Option<&str>) -> Result<CliConfig, String> {
    let default_state = env_state_file
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(DEFAULT_STATE_FILE)
        .to_string();

    if args.len() <= 1 {
        return Err("missing subcommand".to_string());
    }

    let mut action: Option<CommandAction> = None;
    let mut state_file = default_state;
    let mut verify_file = DEFAULT_VERIFY_FILE.to_string();

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" | "help" => {
                return Ok(CliConfig {
                    action: CommandAction::Help,
                    state_file,
                    verify_file,
                });
            }
            "--state-file" => {
                i += 1;
                if i >= args.len() {
                    return Err("--state-file requires a path".to_string());
                }
                state_file = args[i].clone();
            }
            "--verify-out" => {
                i += 1;
                if i >= args.len() {
                    return Err("--verify-out requires a path".to_string());
                }
                verify_file = args[i].clone();
            }
            "collect-repos" => action = Some(CommandAction::CollectRepos),
            "setup-boards" => action = Some(CommandAction::SetupBoards),
            "dry-run" => action = Some(CommandAction::DryRun),
            "sync" => action = Some(CommandAction::Sync),
            "verify" => action = Some(CommandAction::Verify),
            other => return Err(format!("unknown argument: {other}")),
        }
        i += 1;
    }

    match action {
        Some(act) => Ok(CliConfig {
            action: act,
            state_file,
            verify_file,
        }),
        None => Err("missing subcommand".to_string()),
    }
}

/// Return the mapping from GitHub organization project number (`atto-lang`) to its tracked repositories.
pub fn project_repo_map() -> BTreeMap<i64, Vec<&'static str>> {
    let mut m = BTreeMap::new();
    m.insert(1, vec!["atto-lang/.github"]);
    m.insert(2, vec!["atto-lang/atto-source.wasm"]);
    m.insert(3, vec!["atto-lang/atto-source.rust"]);
    m.insert(4, vec!["atto-lang/atto-playground"]);
    m.insert(5, vec!["atto-lang/atto-source.forge"]);
    m.insert(6, vec!["atto-lang/atto-format.rs"]);
    m.insert(7, vec!["atto-lang/atto-static-analysis.rs"]);
    m.insert(9, vec!["atto-lang/atto-borrow-checker.rs"]);
    m.insert(10, vec!["atto-lang/atto-source.java"]);
    m.insert(
        11,
        vec![
            "atto-lang/atto-cli",
            "atto-lang/atto-cli-core.rs",
            "atto-lang/atto-run.rs",
            "atto-lang/atto-check.rs",
            "atto-lang/atto-gen.rs",
            "atto-lang/atto-help.rs",
            "atto-lang/atto-repl.rs",
            "atto-lang/atto-env.rs",
            "atto-lang/atto-venv.rs",
        ],
    );
    m.insert(12, vec!["atto-lang/atto-source.net"]);
    m.insert(13, vec!["atto-lang/atto-source.cranelift"]);
    m.insert(14, vec!["atto-lang/atto-borrow-checker.rs"]);
    m.insert(15, vec!["atto-lang/atto-source.js"]);
    m.insert(16, vec!["atto-lang/atto-source.llvm"]);
    m.insert(17, vec!["atto-lang/atto-source.hdl"]);
    m.insert(18, vec!["atto-lang/atto-source.wasmtime"]);
    m.insert(19, vec!["atto-lang/atto-source.realtime"]);
    m.insert(20, vec!["atto-lang/atto-source.atto"]);
    m.insert(21, vec!["atto-lang/atto-source.mini"]);
    m.insert(22, vec!["atto-lang/atto-source.rs"]);
    m.insert(
        23,
        vec!["atto-lang/atto-package.rs", "ORESoftware/zed-packages"],
    );
    m.insert(24, vec!["atto-lang/atto-index.rs"]);
    m.insert(25, vec!["atto-lang/atto-profiler.rs"]);
    m.insert(26, vec!["atto-lang/atto-debugger.rs"]);
    m.insert(27, vec!["atto-lang/atto-coverage.rs"]);
    m.insert(28, vec![]); // curated compiler parity matrix
    m.insert(
        29,
        vec![
            "atto-lang/atto-common-source",
            "atto-lang/atto-spec",
            "atto-lang/atto-language-specs.md",
            "atto-lang/attolang-language-spec.md",
            "atto-lang/atto-cli-spec.md",
            "atto-lang/atto-rx",
            "atto-lang/atto-rx-callbacks",
            "atto-lang/atto-arch",
        ],
    );
    m.insert(
        30,
        vec![
            "atto-lang/atto-formal-verification",
            "atto-lang/atto-memory-model",
            "atto-lang/atto-model-checker.rs",
            "atto-lang/atto-verifier.rs",
            "atto-lang/atto-formal-models",
            "atto-lang/atto-arch-verifier",
        ],
    );
    m.insert(
        31,
        vec![
            "atto-lang/atto-abi-checker.rs",
            "atto-lang/atto-bindgen.rs",
            "atto-lang/atto-build.rs",
            "atto-lang/atto-cache.rs",
            "atto-lang/atto-install.rs",
            "atto-lang/atto-toolchain.rs",
            "atto-lang/atto-build-analyzer.rs",
            "atto-lang/atto-binary-analyzer.rs",
            "atto-lang/atto-dependency-analyzer.rs",
            "atto-lang/atto-migrate.rs",
        ],
    );
    m.insert(
        32,
        vec![
            "atto-lang/atto-automated-jobs",
            "atto-lang/atto-bisect.rs",
            "atto-lang/atto-ci",
            "atto-lang/atto-integration.rs",
            "atto-lang/atto-review.rs",
            "atto-lang/atto-diff.rs",
            "atto-lang/atto-reducer.rs",
        ],
    );
    m.insert(
        33,
        vec![
            "atto-lang/atto-hot-loading-tests",
            "atto-lang/atto-linked-queue",
            "atto-lang/atto-runtime.realtime-java",
            "atto-lang/atto-rx-channels",
            "atto-lang/atto-rx-tasks",
            "atto-lang/atto-actors.rs",
            "atto-lang/atto-native-hotload.c",
        ],
    );
    m.insert(
        34,
        vec![
            "atto-lang/atto-deploy-providers",
            "atto-lang/atto-deploy-stack.rs",
            "atto-lang/atto-deploy.rs",
            "atto-lang/atto-fleet",
            "atto-lang/atto-gitops",
            "atto-lang/atto-proxy-workers",
            "atto-lang/atto-rpc",
            "atto-lang/atto-stack-cli",
        ],
    );
    m.insert(35, vec!["atto-lang/atto-protocol-registry"]);
    m.insert(
        36,
        vec![
            "atto-lang/atto-benchmarks",
            "atto-lang/atto-mutator.rs",
            "atto-lang/atto-replay.rs",
            "atto-lang/atto-restful-server-perf-benchmarks",
            "atto-lang/atto-simulator.rs",
            "atto-lang/atto-test.rs",
            "atto-lang/atto-testgen.rs",
            "atto-lang/atto-dst.rs",
            "atto-lang/async-testing",
        ],
    );
    m.insert(
        37,
        vec![
            "atto-lang/atto-lsp.rs",
            "atto-lang/atto-refactor.rs",
            "atto-lang/atto-sublime",
            "atto-lang/atto-tooling-mcp.rs",
            "atto-lang/atto-vscode",
            "atto-lang/atto-tooling-core.rs",
            "atto-lang/atto-tooling-protocol.rs",
            "atto-lang/atto-tooling-ui",
            "atto-lang/atto-dev.rs",
            "atto-lang/atto-local-ui-desktop-app.rs",
            "atto-lang/tree-sitter-atto",
            "atto-lang/html-js-css-syntax-highlighter",
            "atto-lang/gh-linguist-fork",
        ],
    );
    m.insert(
        38,
        vec![
            "atto-lang/atto-spin",
            "atto-lang/atto-browser",
            "atto-lang/atto-wasm",
            "atto-lang/atto-ssr",
            "atto-lang/atto-http-routing",
            "atto-lang/atto-demo",
            "atto-lang/atto-demos",
            "atto-lang/atto-demo-restful-server",
            "atto-lang/atto-api-server.atto",
            "atto-lang/atto-phoenix-server.atto",
            "atto-lang/atto-forward-proxy-demo.atto",
            "atto-lang/atto-reverse-proxy-demo.atto",
            "atto-lang/atto-websocket-server-demo.atto",
            "atto-lang/atto-n8n-make-zapier-app",
            "atto-lang/atto-step-function-demo",
            "atto-lang/atto-ai-agent-coordination-demo",
            "atto-lang/atto-fm-mac-agent.atto",
            "atto-lang/atto-logic.atto",
            "atto-lang/atto-proof-of-concepts",
        ],
    );
    m.insert(
        39,
        vec![
            "atto-lang/atto-design-patterns",
            "atto-lang/atto-docs.rs",
            "atto-lang/atto-lang.github.io",
            "atto-lang/atto-skills.md",
            "atto-lang/atto-docs",
            "atto-lang/atto-docgen.rs",
            "atto-lang/compiler-parity-website",
        ],
    );
    m.insert(
        40,
        vec![
            "atto-lang/atto-autograd",
            "atto-lang/atto-data-science",
            "atto-lang/atto-hpc-finance",
            "atto-lang/atto-ml",
            "atto-lang/atto-ml-conformance",
            "atto-lang/atto-orie-ieor",
            "atto-lang/atto-tensor",
            "atto-lang/atto-physics-demo.atto",
        ],
    );
    m.insert(
        41,
        vec![
            "atto-lang/atto-platform.asic",
            "atto-lang/atto-platform.desktop",
            "atto-lang/atto-platform.embedded",
            "atto-lang/atto-platform.fpga",
            "atto-lang/atto-platform.iot",
            "atto-lang/atto-platform.mobile",
        ],
    );
    m.insert(
        42,
        vec![
            "atto-lang/atto-doctor.rs",
            "atto-lang/atto-inspector.rs",
            "atto-lang/atto-otel",
            "atto-lang/atto-runtime-observability.rs",
            "atto-lang/atto-runtime-ui",
            "atto-lang/atto-tracer.rs",
            "atto-lang/atto-crash-analyzer.rs",
            "atto-lang/atto-complexity.rs",
            "atto-lang/atto-ir-explorer.rs",
            "atto-lang/atto-optimizer-inspector.rs",
        ],
    );
    m.insert(
        43,
        vec![
            "atto-lang/atto-contracts.rs",
            "atto-lang/atto-effect-analyzer.rs",
            "atto-lang/atto-protocol-verification",
            "atto-lang/atto-resource-analyzer.rs",
            "atto-lang/atto-sanitizer.rs",
        ],
    );
    m.insert(
        44,
        vec![
            "atto-lang/atto-db",
            "atto-lang/atto-postgres-orm.atto",
            "atto-lang/atto-redis-clone.atto",
            "atto-lang/atto-serialization-and-validation",
            "atto-lang/atto-stategraph.atto",
        ],
    );
    m.insert(
        45,
        vec![
            "atto-lang/atto-cli-conformance",
            "atto-lang/atto-compilers-parity-testing",
            "atto-lang/atto-target-profiles",
            "atto-lang/atto-tooling-conformance",
        ],
    );
    m
}

/// Extract `#<number>` references from arbitrary UTF-8 text without splitting multi-byte codepoints.
/// When `closing_only` is true, only references preceded within 24 bytes by `fix`, `close`, or `resolve` are returned.
pub fn extract_issue_refs(text: &str, closing_only: bool) -> Vec<i64> {
    let mut out = Vec::new();
    let lower = text.to_lowercase();
    let bytes = lower.as_bytes();
    let mut i = 0;
    let mut prev_end = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'#' {
            let start = i + 1;
            let mut end = start;
            while end < bytes.len() && bytes[end].is_ascii_digit() {
                end += 1;
            }
            if end > start {
                let digits = std::str::from_utf8(&bytes[start..end]).unwrap_or("");
                if let Ok(n) = digits.parse::<i64>() {
                    if !closing_only {
                        out.push(n);
                    } else {
                        let prefix_start = prev_end.max(i.saturating_sub(24));
                        let prefix = String::from_utf8_lossy(&bytes[prefix_start..i]);
                        if prefix.contains("fix")
                            || prefix.contains("close")
                            || prefix.contains("resolve")
                        {
                            out.push(n);
                        }
                    }
                    prev_end = end;
                }
            }
            i = end;
        } else {
            i += 1;
        }
    }
    out
}

/// Return true if a PR title follows draft/WIP naming conventions.
pub fn is_draft_title(title: &str) -> bool {
    let t = title.trim().to_lowercase();
    t.starts_with("draft:")
        || t.starts_with("draft(")
        || t.starts_with("wip:")
        || t.starts_with("[wip]")
        || t.starts_with("[draft]")
}

/// Return true if an open issue has priority/readiness markers (`P0`, `ready`, `priority: high`, `critical`).
pub fn is_ready_issue(title: &str, labels: &[String]) -> bool {
    let t = title.trim().to_lowercase();
    if t.starts_with("p0") || t.contains(" p0:") || t.contains("p0 ") {
        return true;
    }
    for label in labels {
        let ll = label.to_lowercase();
        if ll == "p0" || ll == "ready" || ll.contains("priority: high") || ll.contains("critical") {
            return true;
        }
    }
    false
}

/// Classify a pull request into a Kanban column based on its state, draft status, and `main` commit landing.
pub fn classify_pr_status(
    state: &str,
    merged: bool,
    is_draft: bool,
    title: &str,
    pr_number: i64,
    main_merged_pr_nums: &HashSet<i64>,
) -> &'static str {
    if merged || state != "OPEN" || main_merged_pr_nums.contains(&pr_number) {
        STATUS_DONE
    } else if is_draft || is_draft_title(title) {
        STATUS_IN_PROGRESS
    } else {
        STATUS_IN_REVIEW
    }
}

/// Classify an issue into a Kanban column from its state, `main` landings, open PR links, and priority markers.
pub fn classify_issue_status(
    state: &str,
    issue_number: i64,
    title: &str,
    labels: &[String],
    main_fixed_issues: &HashSet<i64>,
    open_review_issues: &HashSet<i64>,
    open_progress_issues: &HashSet<i64>,
) -> &'static str {
    if state == "CLOSED" || main_fixed_issues.contains(&issue_number) {
        STATUS_DONE
    } else if open_review_issues.contains(&issue_number) {
        STATUS_IN_REVIEW
    } else if open_progress_issues.contains(&issue_number) {
        STATUS_IN_PROGRESS
    } else if is_ready_issue(title, labels) {
        STATUS_READY
    } else {
        STATUS_BACKLOG
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_refs_handles_multibyte_utf8_near_hash() {
        let text = "Resolve regression… Fixes #123 and closes #456; see #789";
        assert_eq!(extract_issue_refs(text, false), vec![123, 456, 789]);
        assert_eq!(extract_issue_refs(text, true), vec![123, 456]);
    }

    #[test]
    fn draft_title_detection() {
        assert!(is_draft_title("Draft: add runtime lease"));
        assert!(is_draft_title("draft(cli): preview adapter"));
        assert!(is_draft_title("[WIP] experiment"));
        assert!(!is_draft_title("feat(cli): add offline check"));
    }

    #[test]
    fn classify_pr_columns() {
        let mut landed = HashSet::new();
        landed.insert(99);
        assert_eq!(
            classify_pr_status("OPEN", false, true, "feat: x", 10, &landed),
            STATUS_IN_PROGRESS
        );
        assert_eq!(
            classify_pr_status("OPEN", false, false, "draft: x", 11, &landed),
            STATUS_IN_PROGRESS
        );
        assert_eq!(
            classify_pr_status("OPEN", false, false, "feat: ready", 12, &landed),
            STATUS_IN_REVIEW
        );
        assert_eq!(
            classify_pr_status("OPEN", false, false, "feat: landed", 99, &landed),
            STATUS_DONE
        );
        assert_eq!(
            classify_pr_status("MERGED", true, false, "feat: m", 13, &landed),
            STATUS_DONE
        );
    }

    #[test]
    fn classify_issue_columns() {
        let fixed: HashSet<i64> = [1].into_iter().collect();
        let in_rev: HashSet<i64> = [2].into_iter().collect();
        let in_prog: HashSet<i64> = [3].into_iter().collect();
        let no_labels: Vec<String> = vec![];
        let high_labels = vec!["priority: high".to_string()];

        assert_eq!(
            classify_issue_status("OPEN", 1, "anything", &no_labels, &fixed, &in_rev, &in_prog),
            STATUS_DONE
        );
        assert_eq!(
            classify_issue_status("OPEN", 2, "anything", &no_labels, &fixed, &in_rev, &in_prog),
            STATUS_IN_REVIEW
        );
        assert_eq!(
            classify_issue_status("OPEN", 3, "anything", &no_labels, &fixed, &in_rev, &in_prog),
            STATUS_IN_PROGRESS
        );
        assert_eq!(
            classify_issue_status(
                "OPEN",
                4,
                "P0: critical boot path",
                &no_labels,
                &fixed,
                &in_rev,
                &in_prog
            ),
            STATUS_READY
        );
        assert_eq!(
            classify_issue_status(
                "OPEN",
                5,
                "normal issue",
                &high_labels,
                &fixed,
                &in_rev,
                &in_prog
            ),
            STATUS_READY
        );
        assert_eq!(
            classify_issue_status(
                "OPEN",
                6,
                "normal issue",
                &no_labels,
                &fixed,
                &in_rev,
                &in_prog
            ),
            STATUS_BACKLOG
        );
    }

    #[test]
    fn repo_map_covers_44_projects_within_github_link_limit() {
        let map = project_repo_map();
        assert_eq!(map.len(), 44);
        for (proj_num, repos) in &map {
            assert!(
                repos.len() <= 20,
                "project #{proj_num} exceeds 20 linked repo cap: {}",
                repos.len()
            );
        }
        assert_eq!(map.get(&3), Some(&vec!["atto-lang/atto-source.rust"]));
        assert_eq!(map.get(&22), Some(&vec!["atto-lang/atto-source.rs"]));
    }

    #[test]
    fn cli_arg_parsing() {
        let args = vec![
            "atto-proj-sync".to_string(),
            "sync".to_string(),
            "--state-file".to_string(),
            "/tmp/state.json".to_string(),
        ];
        let cfg = parse_args(&args, None).unwrap();
        assert_eq!(cfg.action, CommandAction::Sync);
        assert_eq!(cfg.state_file, "/tmp/state.json");
    }
}
