> **AI agent instructions (organization-wide):** Before working on code, issues, or pull requests, read and follow the [organization `AGENTS.md`](https://github.com/atto-lang/.github/blob/main/AGENTS.md), including its **merge-first stealth-development policy**. Honor any repository-local `AGENTS.md`, explicit holds, and GitHub-enforced rules.

# .github
Canonical atto-lang organization repository for the org profile, default community health files, and shared GitHub configuration.

See [the canonical Rust-only tooling policy](docs/RUST_ONLY_POLICY.md) for scope, migration requirements, and CI enforcement.

For zero-step GitHub Actions runner failures, see the [read-only Rust admission diagnostic and independent-administrator workflow](docs/GITHUB_ACTIONS_RUNNER_ADMISSION_DIAGNOSTICS.md). This tool does not grant private-source export authorization or fix billing. Refer to [organization sync](docs/org-sync.md) for the existing safe repository synchronization process.

## Canonical naming and documentation migration

Migration rollout: [50-organization Python-to-Rust PR inventory and CI status](docs/RUST_MIGRATION_ROLLOUT_2026-10-21.md).

[AttoLang](https://github.com/atto-lang) (formerly Oreslang / ores-lang) is the sole canonical project name. Use `atto` for the developer CLI ([atto-cli](https://github.com/atto-lang/atto-cli)), `attoc` for the compiler CLI (see the selected backend), and `.atto` for new source; legacy names are historical or explicit compatibility identifiers only; configure repository remotes as `https://github.com/atto-lang/.github.git` and refer to `.atto` in new examples. [atto-spec](https://github.com/atto-lang/atto-spec) owns normative grammar, ownership, lifetime, effects and actor contracts; [atto-platform-conformance](https://github.com/atto-lang/atto-platform-conformance) tracks executed verification. Distinguish design proposals from tested compiler support and do not advertise zero-step CI as guest conformance.

## Repository ownership and contribution routing

**Belongs in this repository:** Organization profile, repository-routing policy, shared community health defaults, CODEOWNERS/review standards, and security/CI evidence guidance.

**Belongs elsewhere:** Compiler source, application features, normative syntax, release binaries or tenant secrets; use the responsible code repository instead.

**Safety and verification boundary:** This repository is public: do not publish private repository inventories, credentials, internal incident details or unreleased source here.



Changes asserting compiler/runtime support must identify the exact source head, target, toolchain, executed positive and negative guest tests, and failure/unsupported status; an empty CI step list is **not executed**. Documentation records responsibility, **not** a claim of feature completion.

## CI/testing language

**Rust-first policy:** new test harnesses and CI support scripts must use Rust, not Python. Legacy Python tests and pilot compilers must be migrated with verified fixture and negative-test parity before removal. See [CONTRIBUTING.md](CONTRIBUTING.md) for required exact-source Actions evidence and private alternate-runner mirroring.

## Engineering handbook and onboarding

For new compiler, runtime and tooling engineers, start with [ONBOARDING.md](ONBOARDING.md) and the [engineering roadmap](ROADMAP.md). These documents are guidance for the AttoLang organization and compatibility work, **not** a declaration that any backend has completed the whole language.

| Guide | Focus |
| --- | --- |
| [ARCHITECTURE.md](ARCHITECTURE.md) | Compiler phases, actors, IR and backend boundaries |
| [BORROW_CHECKER.md](BORROW_CHECKER.md) | Ownership, implicit borrowing, take/share/shallow/deep copy, pointer safety, and comparisons with Go, Erlang, Rust, Java and C++ |
| [BUILDING.md](BUILDING.md) | Verified repository toolchain references and build examples |
| [TESTING.md](TESTING.md) | Host vs guest proof, conformance, AOT, CI and sanitizers |
| [CONTRIBUTING.md](CONTRIBUTING.md) | Rust-first tooling, PR process and independent reviews |
| [CODEOWNERS](CODEOWNERS) | Maintainers of **this** .github repository |
| [RFC_PROCESS.md](RFC_PROCESS.md) | Language-change decision and ratification process |
| [ROADMAP.md](ROADMAP.md) | P0–P3 priorities and milestone gates |
| [ONBOARDING.md](ONBOARDING.md) | First-month engineering checklist |
| [SECURITY.md](SECURITY.md) | Vulnerability reporting, trusted CI and source protection |

Per-backend CODEOWNERS, access control, issues, releases and branch protection must be installed and maintained **in each implementation repository**.

## AOT and zero-guest-GC architecture review

Contributor and agent reviews should use the [controlled-dynamism checklist](docs/AOT_ZERO_GC_DYNAMISM_POLICY.md) together with the [11-backend capability matrix](https://github.com/atto-lang/.github/blob/main/docs/compiler-feature-matrix.md). Neither document certifies whole-process zero GC, secure native multi-tenancy, or hard-real-time deadlines.

Migration rollout: [50-organization Python-to-Rust PR inventory and CI status](docs/RUST_MIGRATION_ROLLOUT_2026-10-21.md).

## AOT and zero-GC language design

**New compiler/runtime feature reviews must follow [the controlled-dynamism policy](docs/AOT_ZERO_GC_DYNAMISM_POLICY.md)** and [agent directives](AGENTS.md). Full *guest* AOT is not the same as an AOT host runtime; guest zero tracing-GC is not the same as whole-process zero-GC. Reject uncontrolled dynamic code generation in sealed AOT while preserving statically generated proxies, virtual dispatch and ownership-safe actors.

## Repository boundaries and AttoLang migration (2026-11-08)
This private `.github` repository governs the **legacy `ores-truffle-oreslang` organization**: Rust-only first-party tooling, review/security policy, CI evidence and repo-by-repo migration coordination. It is **not** an AttoLang compiler or an AttoCo hosting product. The public language is **AttoLang**; existing `oreslang-*` names, `.ores` compatibility and package/CLI identities must not be broken by documentation-only branding changes.

See [all 80 repository responsibilities and migration checklist](docs/repository-ownership-and-migration.md), [migration draft #25](https://github.com/ores-truffle-oreslang/.github/pull/25), and [coordination issue #26](https://github.com/ores-truffle-oreslang/.github/issues/26). **Current plan: 74 first-stage transfers to `atto-lang`, six temporary holds, zero direct transfers to `atto-co`; no transfer is authorized by these docs.** `atto-lang` owns language/compiler/tooling/ecosystem source; `atto-co` owns separately governed hosted commercial infrastructure. Existing similarly named `atto-*` repos are not presumed to be transferred Git identities.

Do not transfer/mirror private sources or change branch policies without named owner, independent security review, target access/protection equivalence and per-repo exact-SHA/tree receipts. Actions jobs with zero executed steps are `NOT_EXECUTED`, not evidence. Preserve GitHub Pages, PRs, releases, secrets, apps, package references and remote redirects explicitly at cutover.
