# PR stacking strategy

Stacks group PRs by dependency so the merge backlog can land foundational work first and
unblock everything downstream. Stack membership is expressed with labels and is
**orthogonal** to approvals: a stack never changes how many AI agents must approve a PR
(see the size-tier policy in the org `AGENTS.md`), and a stack never gates merge in
GitHub itself — it sequences merges in the backlog agent.

## Why stacking speeds up merges

The org runs a merge-first cadence: ~80% of effort goes to finishing existing PRs.
Without ordering, agents waste cycles on dependents whose prerequisites are still open,
and blocked stacks stall unrelated repos. With stacks:

1. **Dependency order is explicit.** Each stack names the canonical merge order
   (`governance/pr-stacks.json` → `canonical_order_hint`). The backlog agent merges
   members in that order and treats a dependent as not-yet-merge-eligible until its
   prerequisites land.
2. **Multi-stack membership is first-class.** A PR may carry several `stack:<name>`
   labels. It must satisfy the ordering of *every* stack it belongs to. This is common:
   a PR that changes compiler code and its docs belongs to both `stack:compiler-aot`
   and `stack:docs-governance`.
3. **Blocked stacks are quarantined, not global.** When a stack's foundation is blocked,
   the agent moves that stack aside with its owner and next action and keeps merging
   other stacks and unstacked PRs.
4. **Unstacked PRs are never penalized.** A PR with no `stack:` label is independently
   mergeable as soon as its ordinary gates pass.

## Label contract

- Label form: `stack:<name>` (lowercase, hyphenated names). Catalog of current stacks:
  [`governance/pr-stacks.json`](../governance/pr-stacks.json).
- Add a stack label when a PR is opened (or discovered to belong to a stack); remove it
  when the PR merges or is superseded.
- Stacks are ordering hints only. Do not encode approval tiers, holds, or review state
  in stack labels — those remain the review clock, `keep-as-draft`/`not-ready`, and the
  size-tier `ai:*` labels.

## Interaction with the size-tier AI approval policy

The two systems compose independently:

| Concern | Mechanism |
| --- | --- |
| How many AI approvals a PR needs | PR size + `ai:<flavor>` labels (`size-tier-approval` check) |
| When a PR may merge relative to other PRs | `stack:<name>` labels (backlog ordering) |

A large (>8 files) stacked PR needs all three `ai:*` flavors **and** its stack
prerequisites merged before the backlog agent lands it. Neither condition substitutes
for the other.

## Creating a new stack

1. Add an entry to `governance/pr-stacks.json` (name, description, optional
   `canonical_order_hint`).
2. Provision `stack:<name>` in the repositories that use it (`gh label create`).
3. Point members at the stack label. No workflow changes are required; the
   `atto-merge-backlog` skill reads stack labels during triage.