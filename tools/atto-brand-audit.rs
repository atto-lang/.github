//! Standalone, std-only candidate inventory for reviewed UTF-8 documentation.
use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::path::{Component, Path};
use std::process::ExitCode;

type Entry = (String, usize, String);
const TERMS: &[&str] = &[
    "oreslang", "ores-lang", "ores_lang", "oresc", "oresfmt", ".ores",
    "ores_native_", "@ores-route", "@ores-page",
];

fn candidate(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    TERMS.iter().any(|term| lower.contains(*term))
}

fn valid_path(path: &str) -> bool {
    !path.is_empty()
        && !path.chars().any(|c| matches!(c, '\t' | '\r' | '\n' | '\\'))
        && Path::new(path).components().all(|p| matches!(p, Component::Normal(_)))
        && path.split('/').all(|part| !part.is_empty() && part != "." && part != "..")
}

fn inventory(path: &str, text: &str) -> BTreeSet<Entry> {
    text.lines()
        .enumerate()
        .filter(|(_, line)| candidate(line))
        .map(|(i, line)| (path.to_owned(), i + 1, line.to_owned()))
        .collect()
}

fn parse_reviewed(text: &str) -> Result<BTreeSet<Entry>, String> {
    let mut entries = BTreeSet::new();
    for (i, record) in text.lines().enumerate() {
        if record.is_empty() { continue; }
        let mut fields = record.splitn(3, '\t');
        let path = fields.next().unwrap_or_default();
        let line = fields.next().and_then(|v| v.parse::<usize>().ok())
            .filter(|n| *n > 0).ok_or_else(|| format!("invalid line at record {}", i + 1))?;
        let body = fields.next().ok_or_else(|| format!("missing text at record {}", i + 1))?;
        if !valid_path(path) || !candidate(body) {
            return Err(format!("invalid reviewed entry at record {}", i + 1));
        }
        if !entries.insert((path.to_owned(), line, body.to_owned())) {
            return Err(format!("duplicate reviewed entry at record {}", i + 1));
        }
    }
    Ok(entries)
}

fn differences<'a>(seen: &'a BTreeSet<Entry>, reviewed: &'a BTreeSet<Entry>)
    -> (Vec<&'a Entry>, Vec<&'a Entry>) {
    (seen.difference(reviewed).collect(), reviewed.difference(seen).collect())
}

fn run(args: Vec<String>) -> Result<bool, String> {
    let (mode, rest) = args.split_first().ok_or("usage: --inventory FILE... or --check REVIEWED.tsv FILE...")?;
    let (reviewed, paths) = match mode.as_str() {
        "--inventory" => (None, rest),
        "--check" => {
            let (file, paths) = rest.split_first().ok_or("missing reviewed TSV")?;
            if !valid_path(file) { return Err("invalid reviewed TSV path".into()); }
            let text = fs::read_to_string(file).map_err(|e| format!("cannot read reviewed TSV: {e}"))?;
            (Some(parse_reviewed(&text)?), paths)
        }
        _ => return Err("unknown mode".into()),
    };
    if paths.is_empty() { return Err("no input files".into()); }
    let mut seen = BTreeSet::new();
    let mut unique = BTreeSet::new();
    for path in paths {
        if !valid_path(path) || !unique.insert(path) {
            return Err(format!("invalid or duplicate input path: {path}"));
        }
        let text = fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))?;
        seen.extend(inventory(path, &text));
    }
    if let Some(reviewed) = reviewed {
        let (new, stale) = differences(&seen, &reviewed);
        for (path, line, _) in &new { eprintln!("unreviewed: {path}:{line}"); }
        for (path, line, _) in &stale { eprintln!("stale exception: {path}:{line}"); }
        return Ok(new.is_empty() && stale.is_empty());
    }
    for (path, line, body) in seen { println!("{path}\t{line}\t{body}"); }
    Ok(true)
}

fn main() -> ExitCode {
    match run(env::args().skip(1).collect()) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(e) => { eprintln!("{e}"); ExitCode::from(2) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_names_and_distinct_project_are_not_candidates() {
        assert!(!candidate("AttoLang atto attoc file.atto ores-stack"));
    }

    #[test]
    fn case_and_compatibility_spellings_are_detected() {
        for word in ["OresLang", "ORES-LANG", "ORES_LANG", "oresc", "oresfmt",
                     "file.ores", "ores_native_span", "@ores-route", "@ores-page"] {
            assert!(candidate(word), "{word}");
        }
    }

    #[test]
    fn labels_do_not_automatically_exempt_candidates() {
        assert_eq!(inventory("README.md", "historical Oreslang").len(), 1);
    }

    #[test]
    fn exact_reviewed_entries_pass_and_text_changes_do_not() {
        let seen = inventory("README.md", "historical Oreslang");
        let reviewed = parse_reviewed("README.md\t1\thistorical Oreslang\n").unwrap();
        assert_eq!(differences(&seen, &reviewed), (vec![], vec![]));
        let changed = inventory("README.md", "current Oreslang");
        let (new, stale) = differences(&changed, &reviewed);
        assert_eq!((new.len(), stale.len()), (1, 1));
    }

    #[test]
    fn moved_and_removed_entries_fail() {
        let reviewed = parse_reviewed("README.md\t1\thistorical Oreslang").unwrap();
        let moved = inventory("README.md", "\nhistorical Oreslang");
        assert_eq!(differences(&moved, &reviewed).0.len(), 1);
        assert_eq!(differences(&BTreeSet::new(), &reviewed).1.len(), 1);
    }

    #[test]
    fn invalid_and_duplicate_reviews_fail() {
        for input in ["../README.md\t1\tOreslang", "README.md\t0\tOreslang",
                      "README.md\t1\tAttoLang", "README.md\t1",
                      "README.md\t1\tOreslang\nREADME.md\t1\tOreslang"] {
            assert!(parse_reviewed(input).is_err(), "{input}");
        }
    }
}
