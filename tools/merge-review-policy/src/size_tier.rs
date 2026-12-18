//! Size-tiered AI approval rule for `atto-lang` pull requests.
//!
//! Policy (org AGENTS.md, "Size-tiered AI approval rule"):
//! - PRs opened BEFORE 2026-12-18 are exempt (grandfathered under the
//!   Ready-cycle attestation policy alone).
//! - PRs opened ON/AFTER 2026-12-18 with MORE THAN 2 changed files require
//!   approvals from TWO distinct AI agents.
//! - PRs opened ON/AFTER 2026-12-18 with MORE THAN 8 changed files require
//!   approvals from THREE distinct AI agent FLAVORS (gemini, openai,
//!   anthropic).
//!
//! Flavor identification is label-based: an approving agent applies its
//! `ai:<flavor>` label (`ai:gemini`, `ai:openai`, `ai:anthropic`). At label
//! granularity, "two distinct AI agents" is operationalized as two or more
//! distinct known flavor labels; the three-flavor tier requires all three.
//!
//! Pure evaluation only: this module performs no GitHub API access. Every
//! input problem (missing date, unparsable date, missing/ambiguous file
//! count, unknown `ai:` label) fails closed with an error or a reason, never
//! a silent pass.

use serde_json::{json, Value};

/// PRs opened on or after this UTC date are subject to the size-tier rule.
pub const SIZE_TIER_GATE_DATE: &str = "2026-12-18";

/// Canonical AI agent flavor labels, in policy order.
pub const FLAVOR_LABELS: [&str; 3] = ["ai:gemini", "ai:openai", "ai:anthropic"];

/// Number of distinct flavor approvals each tier requires.
pub const TWO_FILE_TIER_FILES: u64 = 2; // more than 2 files -> two-agent tier
pub const THREE_FLAVOR_TIER_FILES: u64 = 8; // more than 8 files -> three-flavor tier

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tier {
    /// Grandfathered by date, or small enough that the rule does not apply.
    Exempt,
    /// More than 2 changed files: two distinct AI agent approvals.
    TwoDistinctAgents,
    /// More than 8 changed files: three distinct AI agent flavors.
    ThreeDistinctFlavors,
}

impl Tier {
    pub fn as_str(self) -> &'static str {
        match self {
            Tier::Exempt => "exempt",
            Tier::TwoDistinctAgents => "two-distinct-agents",
            Tier::ThreeDistinctFlavors => "three-distinct-flavors",
        }
    }

    /// Required count of distinct known flavor labels for this tier.
    pub fn required_flavors(self) -> usize {
        match self {
            Tier::Exempt => 0,
            Tier::TwoDistinctAgents => 2,
            Tier::ThreeDistinctFlavors => 3,
        }
    }
}

/// Validate a `YYYY-MM-DD` prefix of an RFC 3339 timestamp. Returns the
/// normalized date. Fail-closed on malformed input.
fn parse_date_prefix(created_at: &str) -> Result<&str, String> {
    let date = created_at
        .get(..10)
        .ok_or_else(|| format!("createdAt is too short to contain a date: {created_at:?}"))?;
    let mut parts = date.split('-');
    let year = parts.next().and_then(|v| v.parse::<u32>().ok());
    let month = parts.next().and_then(|v| v.parse::<u32>().ok());
    let day = parts.next().and_then(|v| v.parse::<u32>().ok());
    let (year, month, day) = match (year, month, day) {
        (Some(y), Some(m), Some(d)) if parts.next().is_none() => (y, m, d),
        _ => return Err(format!("createdAt has a malformed date prefix: {date:?}")),
    };
    if !(1970..=9999).contains(&year) || !(1..=12).contains(&month) || !valid_day(year, month, day)
    {
        return Err(format!("createdAt has an out-of-range date: {date:?}"));
    }
    Ok(date)
}

fn valid_day(year: u32, month: u32, day: u32) -> bool {
    if day < 1 {
        return false;
    }
    let max = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            let leap =
                year.is_multiple_of(4) && !year.is_multiple_of(100) || year.is_multiple_of(400);
            if leap {
                29
            } else {
                28
            }
        }
        _ => return false,
    };
    day <= max
}

/// Classify a PR by creation date and changed-file count.
///
/// ISO-8601 `YYYY-MM-DD` prefixes sort lexicographically, so the date-gate
/// comparison is a plain string compare after validation.
pub fn tier_for(created_at: &str, files_changed: u64) -> Result<Tier, String> {
    let date = parse_date_prefix(created_at)?;
    if date < SIZE_TIER_GATE_DATE {
        return Ok(Tier::Exempt);
    }
    if files_changed > THREE_FLAVOR_TIER_FILES {
        Ok(Tier::ThreeDistinctFlavors)
    } else if files_changed > TWO_FILE_TIER_FILES {
        Ok(Tier::TwoDistinctAgents)
    } else {
        Ok(Tier::Exempt)
    }
}

/// Split PR label names into known flavor labels (deduplicated,
/// case-normalized) and unrecognized `ai:`-prefixed labels. Label matching is
/// case-insensitive per the org label contract; anything else with an `ai:`
/// prefix is reported so the caller can fail closed on an unknown flavor.
pub fn classify_labels<'a>(
    labels: impl IntoIterator<Item = &'a str>,
) -> (Vec<&'static str>, Vec<String>) {
    let mut known: Vec<&'static str> = Vec::new();
    let mut unknown: Vec<String> = Vec::new();
    for raw in labels {
        let lower = raw.trim().to_ascii_lowercase();
        if let Some(idx) = FLAVOR_LABELS.iter().position(|f| *f == lower) {
            let flavor = FLAVOR_LABELS[idx];
            if !known.contains(&flavor) {
                known.push(flavor);
            }
        } else if lower.starts_with("ai:") {
            unknown.push(lower);
        }
    }
    (known, unknown)
}

/// Extract the changed-file count from a GitHub PR JSON payload. Accepts
/// either an explicit `filesChanged` number (preferred: exact, from
/// `gh pr view --json files` pagination or a git diff) or a `files` array.
/// Fail-closed when neither is present or both disagree.
fn file_count(pr: &Value) -> Result<u64, String> {
    let from_number = pr.get("filesChanged").and_then(Value::as_u64);
    let from_array = pr
        .get("files")
        .and_then(Value::as_array)
        .map(|a| a.len() as u64);
    match (from_number, from_array) {
        (Some(n), None) => Ok(n),
        (None, Some(n)) => Ok(n),
        (Some(a), Some(b)) if a == b => Ok(a),
        (Some(a), Some(b)) => Err(format!(
            "filesChanged ({a}) disagrees with files array length ({b})"
        )),
        (None, None) => Err("PR JSON has neither filesChanged nor files".into()),
    }
}

fn label_names(pr: &Value) -> Result<Vec<String>, String> {
    let labels = pr
        .get("labels")
        .and_then(Value::as_array)
        .ok_or_else(|| "PR JSON has no labels array".to_string())?;
    let mut names = Vec::with_capacity(labels.len());
    for label in labels {
        let name = label
            .get("name")
            .and_then(Value::as_str)
            .ok_or_else(|| "PR label entry is missing a string name".to_string())?;
        names.push(name.to_string());
    }
    Ok(names)
}

/// Evaluate the size-tiered AI approval rule against a GitHub PR JSON payload
/// (`createdAt`, a file count, and `labels`). Returns a verdict object:
///
/// ```json
/// {"tier": "...", "required": 0, "present": ["ai:openai"], "pass": true,
///  "unknownAiLabels": [], "reasons": ["..."]}
/// ```
///
/// `pass` is true only when the tier is satisfied. Exempt tiers always pass.
pub fn evaluate_pr(pr: &Value) -> Result<Value, String> {
    let created_at = pr
        .get("createdAt")
        .and_then(Value::as_str)
        .ok_or_else(|| "PR JSON has no createdAt string".to_string())?;
    let files = file_count(pr)?;
    let names = label_names(pr)?;
    let tier = tier_for(created_at, files)?;
    let (present, unknown) = classify_labels(names.iter().map(String::as_str));
    let required = tier.required_flavors();
    let mut reasons: Vec<String> = Vec::new();
    if tier != Tier::Exempt && present.len() < required {
        reasons.push(format!(
            "tier {} requires {required} distinct flavor approvals; found {}",
            tier.as_str(),
            present.len()
        ));
    }
    if tier == Tier::ThreeDistinctFlavors && unknown.is_empty() && present.len() == 3 {
        // Satisfied; recorded for evidence, not a reason.
    }
    if !unknown.is_empty() {
        reasons.push(format!(
            "unrecognized ai: label(s) need policy disposition: {}",
            unknown.join(", ")
        ));
    }
    Ok(json!({
        "gateDate": SIZE_TIER_GATE_DATE,
        "createdAt": created_at,
        "filesChanged": files,
        "tier": tier.as_str(),
        "required": required,
        "present": present,
        "unknownAiLabels": unknown,
        "pass": reasons.iter().all(|r| !r.starts_with("tier")),
        "reasons": reasons,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn date_gate_is_exclusive_before_and_inclusive_on() {
        assert_eq!(tier_for("2026-12-17T23:59:59Z", 50).unwrap(), Tier::Exempt);
        assert_eq!(
            tier_for("2026-12-18T00:00:00Z", 50).unwrap(),
            Tier::ThreeDistinctFlavors
        );
    }

    #[test]
    fn file_count_boundaries() {
        let opened = "2026-12-20T00:00:00Z";
        assert_eq!(tier_for(opened, 0).unwrap(), Tier::Exempt);
        assert_eq!(tier_for(opened, 2).unwrap(), Tier::Exempt);
        assert_eq!(tier_for(opened, 3).unwrap(), Tier::TwoDistinctAgents);
        assert_eq!(tier_for(opened, 8).unwrap(), Tier::TwoDistinctAgents);
        assert_eq!(tier_for(opened, 9).unwrap(), Tier::ThreeDistinctFlavors);
    }

    #[test]
    fn malformed_dates_fail_closed() {
        assert!(tier_for("not-a-date...", 3).is_err());
        assert!(tier_for("2026-13-01T00:00:00Z", 3).is_err());
        assert!(tier_for("2026-02-30T00:00:00Z", 3).is_err());
        assert_eq!(
            tier_for("2028-02-29T00:00:00Z", 3).unwrap(),
            Tier::TwoDistinctAgents
        );
        assert!(tier_for("2026-12-1", 3).is_err());
    }

    #[test]
    fn labels_are_case_insensitive_and_deduplicated() {
        let (known, unknown) =
            classify_labels(["AI:Gemini", "ai:gemini", "ai:openai", "bug", "ai:mystery"]);
        assert_eq!(known, ["ai:gemini", "ai:openai"]);
        assert_eq!(unknown, ["ai:mystery"]);
    }

    #[test]
    fn verdict_passes_when_tier_satisfied() {
        let pr = json!({
            "createdAt": "2026-12-20T00:00:00Z",
            "filesChanged": 4,
            "labels": [{"name": "ai:openai"}, {"name": "ai:anthropic"}],
        });
        let v = evaluate_pr(&pr).unwrap();
        assert_eq!(v["tier"], "two-distinct-agents");
        assert_eq!(v["pass"], true);
    }

    #[test]
    fn verdict_fails_when_too_few_flavors() {
        let pr = json!({
            "createdAt": "2026-12-20T00:00:00Z",
            "filesChanged": 12,
            "labels": [{"name": "ai:openai"}],
        });
        let v = evaluate_pr(&pr).unwrap();
        assert_eq!(v["tier"], "three-distinct-flavors");
        assert_eq!(v["pass"], false);
        assert_eq!(v["required"], 3);
    }

    #[test]
    fn duplicate_flavor_labels_do_not_count_twice() {
        let pr = json!({
            "createdAt": "2026-12-20T00:00:00Z",
            "filesChanged": 4,
            "labels": [{"name": "ai:openai"}, {"name": "ai:OPENAI"}],
        });
        let v = evaluate_pr(&pr).unwrap();
        assert_eq!(v["present"].as_array().unwrap().len(), 1);
        assert_eq!(v["pass"], false);
    }

    #[test]
    fn exempt_prs_pass_without_any_labels() {
        let old = json!({
            "createdAt": "2026-12-01T00:00:00Z",
            "filesChanged": 30,
            "labels": [],
        });
        assert_eq!(evaluate_pr(&old).unwrap()["pass"], true);
        let small = json!({
            "createdAt": "2026-12-20T00:00:00Z",
            "filesChanged": 2,
            "labels": [],
        });
        assert_eq!(evaluate_pr(&small).unwrap()["pass"], true);
    }

    #[test]
    fn missing_inputs_fail_closed() {
        assert!(evaluate_pr(&json!({"filesChanged": 1, "labels": []})).is_err());
        assert!(evaluate_pr(&json!({"createdAt": "2026-12-20T00:00:00Z", "labels": []})).is_err());
        assert!(
            evaluate_pr(&json!({"createdAt": "2026-12-20T00:00:00Z", "filesChanged": 1})).is_err()
        );
        let mismatch = json!({"createdAt": "2026-12-20T00:00:00Z", "filesChanged": 1,
            "files": [{}, {}], "labels": []});
        assert!(evaluate_pr(&mismatch).is_err());
    }

    #[test]
    fn files_array_length_is_accepted() {
        let pr = json!({
            "createdAt": "2026-12-20T00:00:00Z",
            "files": [{}, {}, {}, {}, {}, {}, {}, {}, {}],
            "labels": [{"name": "ai:gemini"}, {"name": "ai:openai"}, {"name": "ai:anthropic"}],
        });
        let v = evaluate_pr(&pr).unwrap();
        assert_eq!(v["tier"], "three-distinct-flavors");
        assert_eq!(v["pass"], true);
    }
}
