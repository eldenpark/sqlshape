//! Known findings as a ratchet: each file's count in a baseline file, which a
//! check may not exceed, so a large backlog does not keep the check red.
//!
//! The file is `count path` per line, `#` comments. A path the baseline does
//! not name takes over a gone entry whose last two components agree (or all
//! of the shorter path's), longest agreement first: a moved file keeps its
//! count instead of reading as a new offender.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub type Counts = BTreeMap<String, usize>;

pub fn load(path: &Path) -> std::io::Result<Counts> {
    let mut out = Counts::new();
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(out),
        Err(e) => return Err(e),
    };
    for line in text.lines() {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.splitn(2, char::is_whitespace);
        let (Some(number), Some(name)) = (parts.next(), parts.next()) else { continue };
        if let Ok(n) = number.parse() {
            out.insert(name.trim().to_string(), n);
        }
    }
    Ok(out)
}

pub fn write(path: &Path, current: &Counts, header: &str) -> std::io::Result<()> {
    let mut lines: Vec<String> =
        header.trim().lines().map(|l| if l.is_empty() { "#".into() } else { format!("# {l}") }).collect();
    lines.extend(current.iter().map(|(name, n)| format!("{n} {name}")));
    std::fs::write(path, lines.join("\n") + "\n")
}

const MOVE_SUFFIX: usize = 2;

/// New path -> the baseline path it moved from.
pub fn moves(current: &Counts, baseline: &Counts) -> BTreeMap<String, String> {
    let gone: Vec<&String> = baseline.keys().filter(|n| !current.contains_key(*n)).collect();
    let mut taken: BTreeMap<String, String> = BTreeMap::new();
    for name in current.keys().filter(|n| !baseline.contains_key(*n)) {
        let parts: Vec<&str> = name.split('/').collect();
        let (mut best, mut best_len) = (None, 0);
        for old in &gone {
            if taken.values().any(|t| t == *old) {
                continue;
            }
            let old_parts: Vec<&str> = old.split('/').collect();
            let shorter = parts.len().min(old_parts.len());
            let mut same = 0;
            while same < shorter && parts[parts.len() - 1 - same] == old_parts[old_parts.len() - 1 - same] {
                same += 1;
            }
            if same >= MOVE_SUFFIX.min(shorter) && same > best_len {
                best = Some((*old).clone());
                best_len = same;
            }
        }
        if let Some(best) = best {
            taken.insert(name.clone(), best);
        }
    }
    taken
}

/// (new or grown, shrunk or gone), a sentence per path.
pub fn compare(current: &Counts, baseline: &Counts) -> (Vec<String>, Vec<String>) {
    let moved = moves(current, baseline);
    let moved_from: BTreeSet<&String> = moved.values().collect();
    let mut held: Counts = baseline.iter().filter(|(k, _)| !moved_from.contains(k)).map(|(k, v)| (k.clone(), *v)).collect();
    for (new, old) in &moved {
        held.insert(new.clone(), baseline[old]);
    }
    let mut worse = Vec::new();
    for (name, &n) in current {
        match held.get(name) {
            None => worse.push(format!("{name}: {n}, new (not in the baseline)")),
            Some(&known) if n > known => worse.push(format!("{name}: {n}, up from {known}")),
            _ => {}
        }
    }
    let mut better = Vec::new();
    for (name, &known) in &held {
        let n = current.get(name).copied().unwrap_or(0);
        if n < known {
            better.push(format!("{name}: {n}, down from {known}"));
        }
    }
    (worse, better)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counts(items: &[(&str, usize)]) -> Counts {
        items.iter().map(|(k, v)| (k.to_string(), *v)).collect()
    }

    #[test]
    fn a_new_file_a_grown_one_and_a_shrunk_one() {
        let (worse, better) = compare(&counts(&[("a.rs", 3), ("b.rs", 1), ("c.rs", 5)]),
                                      &counts(&[("a.rs", 2), ("c.rs", 6)]));
        assert_eq!(worse, ["a.rs: 3, up from 2", "b.rs: 1, new (not in the baseline)"]);
        assert_eq!(better, ["c.rs: 5, down from 6"]);
    }

    #[test]
    fn a_moved_file_keeps_its_count() {
        let (worse, better) = compare(&counts(&[("batch/worker/src/x.rs", 4)]),
                                      &counts(&[("backend/batch_worker/src/x.rs", 4)]));
        assert!(worse.is_empty() && better.is_empty(), "{worse:?} {better:?}");
    }
}
