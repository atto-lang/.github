# AGENTS.md — Readiness-Cycled Merge-First Review & Draft Recovery Policy

**Atto agent references** · [atto-root-prompt.md](https://gist.github.com/ORESoftware/5651b3aa82d77a4c41c7842771c267d0) · [atto-lang.md](https://gist.github.com/ORESoftware/cc7f76c0b74192c8101853693ad08cf5)


> **Scope:** All repositories in this GitHub organization, including existing and legacy repositories.
> **Mode:** Stealth development, merge-first integration with auditable checks.
> **Priority:** Finish and integrate existing, ready PRs rather than create redundant PRs. Do not weaken required tests, security controls, CODEOWNERS, or branch protection.

When GitHub Actions reports a job with no executed steps, follow the [zero-step CI recovery runbook](governance/ci-zero-step-recovery.md). Verify the cause and carrier capacity, and preserve the source repository’s required checks and private-source authorization requirements.

## Authoritative review clock: READY, not PR creation

The **current ready-for-review cycle starts at the most recent authoritative transition to Ready for review**. For a PR opened directly as ready, it starts at `pull_request.created_at`. A draft's time in draft **never accrues review age**.

If a ready PR is converted **back to draft**, its ready cycle ends immediately; no merger is permitted. On the next **draft → ready** transition, the 72-hour/240-hour clock **restarts at zero**, whether that happens after an hour or many days. The Ready-cycle clock and AI review freshness restart, but **one already-submitted qualifying human approval by either `the1mills` or `ORESoftware` remains valid for the PR** unless explicitly dismissed/revoked or superseded by a blocking review. A merge/rebase/update with `main` must not force another human approval. Commit pushes, rebases, labels, reviewer requests, and reopenings do not restart an active ready cycle.

Source the timeline from authenticated GitHub PR lifecycle events (`ready_for_review`, `converted_to_draft`, and initial draft state), not editable PR-body timestamps or labels. Reconcile GitHub's timeline and current draft flag; if event history, timestamp, or state is ambiguous or missing, **fail closed**, not `created_at`-fallback for formerly drafted PRs. Record UTC ready-cycle start and event IDs in the audit. **Do not toggle draft/ready just to reset age or avoid renewed review**: a draft conversion must represent actual incomplete work, documented blockers, or material rework.

| Time since start of **current ready cycle** | Required independent reviews | Action |
| --- | --- | --- |
| `0 ≤ ready_age < 72h` | **One** verified independent human approval from `the1mills` **OR** `ORESoftware`, plus OpenAI Codex/ChatGPT **and** Anthropic Claude/Opus current-cycle/current-head attestations | Merge when these three slots and common gates pass; never wait for day 3. |
| `72h ≤ ready_age < 240h` | **One** verified independent human approval from `the1mills` **OR** `ORESoftware` (earlier approval reusable); no extra AI slot required in this window | **Fast lane:** perform the competing/overlapping-PR integration audit described below; reconcile changes, then merge immediately once all gates pass. |
| `ready_age ≥ 240h` | **The same one persistent eligible human approval** plus fresh post-240h OpenAI **and** Anthropic attestations | Renew AI review on current SHA, **not human approval**, and merge once all common gates pass. |

At **exactly** 72 hours the fast lane opens. At **exactly** 240 hours it closes. Recalculate immediately before merging and at every relevant transition.

**Org-wide precedence:** The one-of-two-human rule and nonrenewal after main sync in this canonical section override any older four-party or current-SHA human-review wording copied into repository-local `AGENTS.md` boilerplate; they do not waive GitHub's independently enforced protections or material security checks. The local boilerplate must be reconciled in follow-up PRs. 

**Human approval is required once per PR, from EITHER `the1mills` OR `ORESoftware`, not both.** A valid submitted `APPROVED` human review survives ordinary sync merges and rebases from `main`, changes to the PR head SHA, the 72h and 240h boundaries, and a subsequent legitimate Draft→Ready cycle. Its GitHub account ID and independent/non-author status must be verified. Explicit dismissal, revocation, a newer blocking `CHANGES_REQUESTED` review or GitHub's own protection ruling can invalidate it; a stale/dismissed GitHub approval is not resurrected by policy text. **AI attestations**, where required by the table, must be current-head, current-cycle and (at ≥240h) post-boundary, independently provider-verified, and distinct. No author self-approval or fabricated AI evidence. If `the1mills` authors the PR, `ORESoftware` is the eligible human, and vice versa; do not silently substitute any other account.

## Draft lifecycle: recover, integrate, then make ready

A draft is a work queue, **not a way to bypass governance or wait out the clock**. An agent working the backlog must actively review draft PRs as well as ready PRs:

1. **Triage each draft:** inspect its head, changed files, open blockers, test evidence, related issues, and current compatibility with the base branch. Identify obsolete or abandoned work and its owner.
2. **Search for overlaps before more coding:** inspect other open PRs in the repo and related org repositories by changed paths, modules, exported APIs, issue/feature intent and dependency relationships. Compare implementations semantically, not merely by filename. Choose which implementation should remain canonical; incorporate missing behavior/tests into the chosen PR, update dependent/competing PRs, or mark a superseded PR for closure with a reason. Never discard unique improvements silently.
3. **Make the draft reviewable:** finish outstanding implementation, resolve conflicts, update docs/specs/tests, record runnable test results (or explicit missing test infrastructure), and write a concise overlap/disposition summary linked to competing PRs.
4. **Automatically promote at 72 hours in Draft:** if the draft has spent **at least 72 consecutive hours in its CURRENT draft cycle**, its required/material tests have genuinely **passed on the exact current head SHA**, labels are freshly verified and **neither `keep-as-draft` nor `not-ready` nor legacy `keep-draft`** is applied, and no hard safety or GitHub restriction prevents a ready transition, an authorized agent **MUST mark the PR Ready for review automatically**. Do not require a human review or wait for the new Ready cycle to age. Perform overlap/competing-PR triage in parallel and record candidates; **unresolved overlap or a base-branch merge conflict alone must NOT postpone the promised green, unlabelled Draft→Ready transition**. Reconcile those issues before merging (especially during the 72–240h Ready fast lane), updating the current or competing PR as needed. Explicit critical safety holds and GitHub permission failures still take precedence.
5. **Draft clock definition:** if a PR is opened as Draft, the first draft cycle begins at `pull_request.created_at`. If a Ready PR is legitimately converted back to Draft, the **new** draft cycle begins at that latest authenticated `converted_to_draft` event. Draft age is measured from this start, NOT original PR creation after re-drafting; a new push or test rerun does not restart it. At the first scheduled evaluation at/after **72h**, check passing exact-head tests and labels and promote. If tests fail, remain Draft, repair/test and retry promptly when green (including after 72h); if a hold label exists, remain Draft regardless of test results.
6. **If still blocked:** leave Draft, record exact missing tests/holds/overlap and a next owner/action; revisit every backlog run. Draft time **never** counts toward the Ready 3–10-day merge window. On successful promotion, start a **fresh 0h Ready review clock**; require the one qualifying PR-level human approval (which can be an existing approval) and **two current-cycle AI attestations** until Ready age reaches 72h.

### Label contract for draft automation

Canonical label names, descriptions, and intended behavior are recorded in [`governance/merge-first-labels.json`](governance/merge-first-labels.json). This file is a provisionable catalog, **not** evidence that labels have been created in every repository or that automation is deployed.

- **`keep-as-draft`** — **canonical persistent human hold and Draft-state invariant**. NEVER automatically convert a Draft to Ready while present, even after 72 hours and successful tests. If authenticated GitHub state says the PR was manually moved to Ready while this label remains, a trusted authorized controller must return it to Draft after rechecking the current label and head, recording the cause; until successful re-draft, the PR remains HOLD and cannot merge. Only an authorized owner/human removes the label.
- **`keep-draft`** — backwards-compatible alias with the identical persistent Draft-state invariant and re-draft behavior as `keep-as-draft`; do not automatically remove existing labels.
- **`not-ready`** — work/readiness blocker. **Never automatically convert a draft to ready** while present. Resolve the stated blocker and remove the label only by an authorized action.
- **All three labels (`keep-as-draft`, `not-ready`, and `keep-draft`) also prohibit automated merging**, even after a manual transition to Ready.
- `overlap-review-needed`, `needs-tests`, or `blocked` are useful optional triage labels, but are advisory unless configured by an enforcing workflow. Labels are case-normalized when checked; do not infer approval from the absence of labels.

Label names alone do **not** create enforcement in GitHub: the authorized automation must read current labels **again immediately before** `markPullRequestReadyForReview` and before merge, and fail closed if labels cannot be read. Do not auto-clear `keep-as-draft`, `keep-draft`, or `not-ready`. A manual Ready transition with `keep-as-draft` or `keep-draft` still present must trigger authorized re-draft after live verification, **not** merge eligibility. With `not-ready` alone, block auto-promotion and merging but do not claim it is a permanent Draft-state label. The controller must be protected by an issuer-bound required status check to close readiness/label races; a documentation-only advisory cannot mutate PR state or install that check.

## Size-tiered AI approval policy (PRs opened on/after 2026-12-18)

Independently of the review-clock table above, PR **size** drives how many distinct AI agents must approve, gated by the PR's creation date:

| PR opened on/after | Changed files | Required AI approvals |
| --- | --- | --- |
| 2026-12-18 | 0–2 | **Exempt** — no size-tier AI approval required |
| 2026-12-18 | 3–8 | **Two distinct** AI agents |
| 2026-12-18 | >8 | **Three distinct flavors** — one each of Gemini, OpenAI, Anthropic |

PRs opened **before** 2026-12-18 are exempt from this rule entirely (the review-clock table still governs them).

- **Flavor identification is label-based.** The approving agent applies its `ai:<flavor>` label — `ai:gemini`, `ai:openai`, or `ai:anthropic` — when it reviews and approves. Labels are matched case-insensitively; an unknown `ai:*` label fails the check closed with a reason. Catalog: [`governance/ai-flavor-labels.json`](governance/ai-flavor-labels.json).
- **Changed-file count** is the exact `git diff --name-only base...head` count, not a capped API page.
- **Enforcement** is the `size-tier-approval` required status check, implemented by the Rust gate in `tools/merge-review-policy` (`size_tier` module, `size-tier-gate` binary) and the reusable workflow `.github/workflows/reusable-size-tier-approval.yml`. Consuming repositories call the reusable workflow on `pull_request` events (`opened`, `synchronize`, `reopened`, `labeled`, `unlabeled`).
- This rule **adds to** the review-clock requirements; it does not replace the one-human-approval rule or the fast lane. A PR must satisfy both.
- AI approvals remain current-head attestations: a push that changes the diff supersedes the tier evidence, and the check recomputes on every `synchronize`.

### PR stacking (merge-order labels)

A PR may belong to one or more **stacks**, expressed as `stack:<name>` labels (multi-stack membership is allowed; e.g. a PR touching both compiler and docs carries `stack:compiler-aot` and `stack:docs-governance`). Stacks affect **merge order only** — they never change approval requirements. Stack labels let the merge-backlog agent sequence dependent PRs (foundational first) so blocked stacks do not stall unrelated repos. Catalog and ordering rules: [`governance/pr-stacks.json`](governance/pr-stacks.json) and [`docs/PR_STACKING_STRATEGY.md`](docs/PR_STACKING_STRATEGY.md).

## Mandatory competing/overlapping PR audit — before every merge

**Before authorizing any merge (especially in the 72h–240h fast lane)**, the reviewing+merging agent MUST:

1. Search **all currently open ready and draft PRs** that compete with or depend on the target, including other relevant repos, matching changed files, symbols, feature goals, linked issues, APIs, tests, and branch history.
2. Read the relevant diffs and determine whether they duplicate, conflict conceptually, introduce incompatible designs, or contain complementary functionality. A clean Git merge is **not** evidence of semantic independence.
3. **Update the current PR or the competing PR(s) before merging** where overlap exists. Prefer one canonical solution with all needed tests/specs. Rebase/retest impacted code and handle dependencies in the correct order. Record a concrete disposition for each candidate (`incorporated`, `updated`, `superseded`, or `independent with rationale`); leave **no unresolved competing PR**.
4. Re-run required CI on the resulting exact SHA and refresh any AI/current-head code-review attestations required by the active window; **do not require renewed `the1mills`/`ORESoftware` human approval merely because the PR rebased or merged changes from `main`**. Re-run overlap discovery if the head or relevant open-PR landscape changes.
5. Record scan time, current SHA, scope of repo/org searches, competing PR URLs and dispositions in the PR or authenticated policy-check evidence. If a relevant diff or overlap search is unavailable, block the **automated merge** pending inspection; never assert `no overlaps` without evidence.

Apply the same overlap integration habit **when recovering drafts and during initial/re-renewed reviews**; the pre-merge audit is mandatory in all Ready windows; the fast lane additionally uses it instead of AI attestation slots.

## Common merge gates — all windows

- PR is currently **ready**, not draft; current ready-cycle history verified; no `keep-as-draft`, `keep-draft`, `not-ready`, explicit hold or critical risk.
- GitHub confirms **no merge conflicts**, no outstanding blocking change requests, no critical credential exposure, known critical security flaw, or irreversible data loss.
- All applicable required CI/material tests actually **pass** on the current head/integration SHA. Failed, pending, skipped, cancelled, timed out, absent or unrun checks do **not** count as passing. If Actions minutes are exhausted, use an authorized **token-free Git-tree mirror** to an alternate CI org, with per-blob SHA verification; never leak source secrets.
- Comply with actual GitHub branch rules, CODEOWNERS, checks, and existing stronger protections. Do not unilaterally remove rules to facilitate a merge.
- Authenticate reviewer evidence, lifecycle events, overlap audit evidence and check provenance via an external trusted integration. Status checks and labels cannot be satisfied using attacker-controlled PR text or untrusted workflows.

## Merge-first operating cadence

1. Allocate about **80%** of PR-management effort to finishing existing PRs; prefer completing, merging, or properly consolidating existing work before opening more.
2. **Every pass:** assess drafts for promotion and ready PRs for immediate merge; search and reconcile duplicate work. Prefer foundational dependencies and unblock downstream PRs.
3. **Ready + 72h:** examine all fast-lane-eligible PRs and merge qualifying, green, conflict-free work **after overlap audit**.
4. **Ready + 7d:** escalate tests, semantic conflicts, competing PR decisions and missing review evidence.
5. **Ready + 9d:** prioritize executable integrations before the ten-day cutoff.
6. **Ready + 10d:** demand fresh post-boundary OpenAI and Anthropic attestations, **reuse the existing valid one-human approval**, and merge immediately once renewed gate passes.
7. **Draft backlog:** at/after **72h of the current Draft cycle**, automatically mark Ready when current-head material tests pass, authenticated labels have none of `keep-as-draft`, `not-ready` or legacy `keep-draft`, and no hard restrictions apply. If tests are not green, repair and rerun; promote promptly when green. Never confuse Draft age with Ready review age.
8. Before any action, refresh lifecycle, head SHA, draft status, labels, related PR landscape, reviews, checks, protections and mergeability. Use expected-head-SHA on merge. Never treat policy docs, stale checks or an isolated unit test as live enforcement.

## Deployment, reporting, and precedence

**GitHub review configuration target for every `atto-lang` repo:** exactly one required approving GitHub review; authorized human identity `the1mills` OR `ORESoftware` (the non-author account); do **not** auto-dismiss approvals just because a branch is synchronized with `main` (`dismiss_stale_reviews=false`), and do not demand a fresh last-push approval (`require_last_push_approval=false`). Preserve blocking `CHANGES_REQUESTED`, CODEOWNERS obligations, exact-head CI, hold labels and all material security gates. GitHub's native one-approval count alone does not verify these two usernames: deploy a trusted identity-bound check/compatible CODEOWNERS and audit effective rulesets in each repository. This `AGENTS.md` is the organization's canonical instruction for AI agents; it is **not itself an enforced GitHub rule**. Repository README pointers remain useful but are not a substitute for independently loading the policy. A trusted installed GitHub App/check, accurate Draft/Ready lifecycle timeline, indexed open PRs, authorized 72-hour draft-promotion service, and compatible rulesets are needed for automatic enforcement. The existing Rust evaluator at `gha-indie-worker/.github#52` is standalone unless separately deployed.

Report merged PR URLs/SHAs, readiness-cycle age, draft-to-ready promotions, holds, overlap candidates and dispositions, test evidence, and unresolved blockers. Prefer accurate partial progress over unverified assertions. Preserve repo-specific stronger safety and technical requirements.

<!-- incoming-oreslang-migration:begin -->
## Incoming migration from the legacy Oreslang organization

`atto-lang` is the primary organization for new language and implementation work. Before creating/merging a substantial PR, inspect relevant open and draft work in the corresponding legacy `ores-truffle-oreslang` repo, using the [legacy-to-AttoLang repository crosswalk](https://github.com/ores-truffle-oreslang/.github/blob/main/governance/atto-migration-map.json). This applies to readiness triage and especially to the mandatory competing/overlapping PR audit in the 72–240-hour fast lane. Consolidate independent fixes and tests into the canonical AttoLang PR rather than leaving parallel features to diverge. Similar names are not evidence of parity or completed migration; verify exact commits, contracts and executed tests. Continue to respect labels, current ready-cycle timestamps, and GitHub protections. Do not auto-close, force-update, or discard unique legacy work without verified disposition.
<!-- incoming-oreslang-migration:end -->

## Sealed AOT and zero-guest-GC review policy

Follow the [controlled-dynamism review checklist](docs/AOT_ZERO_GC_DYNAMISM_POLICY.md) together with the [compiler capability matrix](https://github.com/atto-lang/.github/blob/main/docs/compiler-feature-matrix.md). These are architectural targets, **not** a modification to the draft/ready review clock, independent approvals, private-source controls, required checks or merge-first governance above.

## AI authorship and model provenance

Follow the [canonical AttoLang policy](https://github.com/atto-lang/.github/blob/main/AGENTS.md#ai-authorship-and-model-provenance) on every AI-created or AI-assisted change.

- End each AI-assisted commit message with a blank line and these Git trailers, one per line. Replace placeholders with runtime-reported values. Use `unknown` for unavailable fields. Never infer a model from an account, tool, writing style or requested alias.

```text
AI-Participation: <assisted|generated>
AI-Assisted: true
AI-Provider: <provider>
AI-Model: <exact-model-id>
AI-Agent: <agent-or-harness>
AI-Role: <contribution>
AI-Attribution: self-reported
```

- Use `generated` for agent-authored changes and `assisted` for human-authored changes with material AI help. Human-only work may declare `none` without model fields. Missing evidence means unknown. Prefer trusted launcher or provider records to self-identification.
- In every PR you open or update, maintain an **AI provenance** section listing each contributor's provider, model, agent, role and evidence level. Distinguish who opened the PR from who wrote, tested, reviewed or integrated the change. Include a JSON object between `<!-- ai-provenance:start -->` and `<!-- ai-provenance:end -->` with `schema_version: 1`, `participation` and an `agents` array of provider, model, agent, role and attribution records. Include subagents. Identify your model in AI reviews separately.
- Apply the corresponding lowercase PR labels `ai:<participation>`, `ai-provider:<provider>`, `model:<model>`, `agent:<agent>`, `ai-role:<role>` and `provenance:self-reported`. Use `authorship:multi-model` for multiple contributing models. Never use review or approval labels for authorship. Preserve other contributors' labels and all governance holds. If labels are unavailable or unauthorized, record the missing labels in the PR and report the gap.
- Preserve attribution through amendments, rebases, cherry-picks, conflict resolution and squash merges. Retain each contributor's role and add your own. Never claim verified identity without independent evidence. Keep human Git identities intact and omit secrets, private prompts and sensitive identifiers. Attribution never substitutes for tests or approvals.

### Organization-wide attribution rules

This policy applies to all AttoLang repositories, including new repositories. Keep the local instructions aligned with this section. A missing declaration means unknown authorship. Do not assume a human wrote an unattributed commit or rewrite published history to backfill guesses.

Record the model that actually ran. When available and safe, include `AI-Model-Revision`, `AI-Agent-Version`, `AI-Interface`, `AI-Reasoning-Effort`, `AI-Runtime`, `AI-Quantization` and an opaque, non-sensitive `AI-Run-ID`. Separate the requested alias from the resolved model. If only the alias is known, put it in `AI-Requested-Model` and use `AI-Model: unknown`. For multiple contributors, repeat the complete trailer group per contributor in the same final block and retain their associations in the PR.

Use roles such as `architecture`, `implementation`, `documentation`, `testing`, `verification`, `review`, `conflict-resolution` and `integration`. Keep reviewers separate from authors. Refresh the PR summary and contributor labels when the head changes. Normalize label values to lowercase slugs, retaining dots and hyphens. Keep exact identifiers in trailers. Never manufacture a new label from confidential or untrusted free text.

Use `unknown` when identity evidence is absent, `self-reported` for agent declarations, `runtime-recorded` for trusted harness records and `attested` only for independently validated signed records bound to the repository and commit SHA. Labels and editable PR text alone cannot establish identity. Report missing evidence separately from CI results. These instructions do not install automation or change merge gates.

### Provenance validation and execution records

When available, include a SHA-256 digest of the approved non-secret instruction configuration (`AI-Config-SHA256`), base SHA, public tool versions and permitted initiator details in the execution record. For local inference, record the model artifact SHA-256, filename, quantization, server version and non-sensitive settings. Do not expose hidden instructions or hash credentials. A Git author or co-author trailer alone cannot identify a model.

A trusted checker should parse commit trailers, compare them to the structured PR record and any independent launcher evidence, and report omissions or discrepancies on each head. Keep the human-only exception. Separate label-writing permissions from code-writing permissions and derive labels from validated data. Never execute PR code with labeling privileges. A consistency check validates structure only. It cannot prove model identity. Start with advisory reporting and retain existing approval and CI requirements.
