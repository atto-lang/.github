# AttoLang branding audit (draft, explicit input scope)

AttoLang (formerly Oreslang / ores-lang) uses the `atto-lang` organization,
`atto` developer CLI, `attoc` compiler CLI where implemented and `.atto` source.

The standalone Rust tool `tools/atto-brand-audit.rs` inventories candidate
historical references in explicitly supplied UTF-8 files of a trusted local
checkout. It does not enumerate Git trees, classify ABI compatibility,
rewrite files, check remote links, or certify executables. Substring matching
is intentionally conservative and can produce false positives; the distinct
ORES Stack project is not itself a legacy AttoLang name.

```sh
rustc --edition=2021 -D warnings tools/atto-brand-audit.rs -o /tmp/atto-brand-audit
rustc --edition=2021 -D warnings --test tools/atto-brand-audit.rs -o /tmp/atto-brand-audit-tests
/tmp/atto-brand-audit-tests
/tmp/atto-brand-audit --inventory README.md
/tmp/atto-brand-audit --check reviewed.tsv README.md
```

Inventory records are TSV: relative file path, one-based logical line number,
and complete logical line. Review candidates individually. A historical label
alone is not approval. The reviewed TSV must contain exactly the candidate
records approved for the chosen input set; it must not be automatically
regenerated and accepted in CI. Moving, changing, adding or removing a
candidate requires review. Preserve historical source, ABI and pinned fixture
identifiers until a separately verified migration.

Exit 0 = inventory produced or exact reviewed set matches; exit 1 = new or
stale candidate records; exit 2 = invalid input or read failure. No assertion
is made about files omitted from the explicit input set. This is a text
review helper, not a security boundary or whole-repository certification.

## Formal gate

Let S be the finite set of candidate records from the explicit input files
and R the reviewed set. Acceptance is defined as
(S minus R is empty) AND (R minus S is empty).
By mutual inclusion, acceptance holds if and only if S = R.
Both missing reviews and stale reviews therefore prevent acceptance.
This proof applies to the abstract sets; scanner completeness and correct
record construction are distinct implementation obligations.

Independent bounded enumeration on 2026-12-04 covered 4,096 pairs of sets
over six abstract records, 16,384 assertions and four defective gates
detected (one-sided inclusion in either direction, accept-all, equal
cardinality only). The Rust scanner's six unit tests passed in [executed CI run 47378312398](https://github.com/gha-indie-worker/atto-ci/actions/runs/47378312398) (scanner blob `f6909f350ec55b4f14234da729b41aea0c9b1723`). The README gate fixture also passed six unit tests and six CLI integration checks in [run 47381531197](https://github.com/gha-indie-worker/atto-ci/actions/runs/47381531197). These are scoped public fixture receipts, not whole-tree or original-workflow execution.

## Enforcement boundary

The proposed reusable workflow is a review aid. A candidate branch can edit its own README, baseline, or workflow. Baseline changes require independent review; a trusted required status check must separately enforce the approved inputs and policy. Do not claim branch protection is installed or automatically regenerate exceptions. A passing README-only gate does not certify the rest of the repository.
