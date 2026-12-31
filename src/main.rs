//! sqlshape: check and format SQL embedded in Rust and TypeScript literals.
//!
//!   sqlshape check [--baseline FILE] [--write-baseline] [--all] [PATH...]
//!   sqlshape fix   [--write | --stdout] [PATH...]
//!
//! `check` exits 1 when a file has more findings than its baseline allows
//! (every finding is new without a baseline); `--all` prints every finding and
//! ignores the baseline. `fix` prints a unified diff of what it would change,
//! writes with `--write`, or prints one file's result with `--stdout`. Paths
//! default to `.`; directories are walked honouring .gitignore, skipping
//! hidden entries, `target` and `node_modules`.

mod conditions;
mod fix;
mod lint;
mod lists;
mod quotes;
mod ratchet;
mod scan;
#[cfg(test)]
mod tests;

use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use scan::Lang;

const SKIP_DIRS: &[&str] = &["target", "node_modules", ".git"];
const BASELINE_HEADER: &str = "Embedded-SQL findings per file: a file may keep at most this many, and fails\n\
with more; a file not named here fails on its first. Rewrite with\n\
`sqlshape check --write-baseline` after fixing a file's literals, never to\n\
admit new findings.";

fn usage() -> ExitCode {
    eprintln!("usage: sqlshape check [--baseline FILE] [--write-baseline] [--all] [PATH...]");
    eprintln!("       sqlshape fix [--write | --stdout] [PATH...]");
    ExitCode::from(2)
}

/// The flags each command takes; any other is a mistake, not a default.
fn unknown_flag<'a>(command: &str, flags: &[&'a str]) -> Option<&'a str> {
    let known: &[&str] = match command {
        "check" => &["--write-baseline", "--all"],
        "fix" => &["--write", "--stdout"],
        _ => &[],
    };
    flags.iter().copied().find(|f| !known.contains(f))
}

fn help() -> ExitCode {
    println!("{}", include_str!("main.rs").lines().take(11).map(|l| l.trim_start_matches("//!").trim_start_matches(' ')).collect::<Vec<_>>().join("\n"));
    ExitCode::SUCCESS
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(command) = args.first() else { return usage() };
    if args[1..].iter().any(|a| a == "--help" || a == "-h") {
        return help();
    }
    let mut flags = Vec::new();
    let mut paths = Vec::new();
    let mut baseline: Option<PathBuf> = None;
    let mut it = args[1..].iter();
    while let Some(a) = it.next() {
        if a == "--baseline" {
            let Some(p) = it.next() else { return usage() };
            baseline = Some(PathBuf::from(p));
        } else if let Some(p) = a.strip_prefix("--baseline=") {
            baseline = Some(PathBuf::from(p));
        } else if a.starts_with("--") {
            flags.push(a.as_str());
        } else {
            paths.push(PathBuf::from(a));
        }
    }
    let partial = !paths.is_empty();
    if paths.is_empty() {
        paths.push(PathBuf::from("."));
    }
    if let Some(flag) = unknown_flag(command, &flags) {
        eprintln!("sqlshape: {command} does not take {flag}");
        return usage();
    }
    match command.as_str() {
        "check" => check(&paths, partial, baseline.as_deref(), &flags),
        "fix" => fixing(&paths, &flags),
        "--help" | "-h" | "help" => help(),
        "--version" | "-V" => {
            println!("sqlshape {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        _ => usage(),
    }
}

/// The source files under `roots`, sorted, each with its language.
fn files(roots: &[PathBuf]) -> Vec<(PathBuf, Lang)> {
    let mut out = Vec::new();
    for root in roots {
        if root.is_file() {
            if let Some(lang) = Lang::of(root) {
                out.push((root.clone(), lang));
            }
            continue;
        }
        let walk = ignore::WalkBuilder::new(root)
            .hidden(true)
            .require_git(false)
            .filter_entry(|e| !SKIP_DIRS.contains(&e.file_name().to_str().unwrap_or("")))
            .build();
        for entry in walk.flatten() {
            if entry.file_type().is_some_and(|t| t.is_file())
                && let Some(lang) = Lang::of(entry.path()) {
                    out.push((entry.into_path(), lang));
                }
        }
    }
    out.sort();
    out.dedup();
    out
}

/// `f` over every file, on every core; results in the files' order.
fn each<T: Send>(files: &[(PathBuf, Lang)], f: impl Fn(&Path, Lang, &str) -> T + Sync) -> Vec<(usize, T)> {
    let next = AtomicUsize::new(0);
    let results = Mutex::new(Vec::new());
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                let mut mine = Vec::new();
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some((path, lang)) = files.get(i) else { break };
                    match std::fs::read_to_string(path) {
                        Ok(src) => mine.push((i, f(path, *lang, &src))),
                        Err(e) => eprintln!("sqlshape: skipping {} ({e})", path.display()),
                    }
                }
                results.lock().unwrap().extend(mine);
            });
        }
    });
    let mut out = results.into_inner().unwrap();
    out.sort_by_key(|(i, _)| *i);
    out
}

fn shown(path: &Path) -> String {
    let text = path.to_string_lossy();
    text.strip_prefix("./").unwrap_or(&text).to_string()
}

fn paint(text: &str, code: &str, tty: bool) -> String {
    if tty { format!("\x1b[{code}m{text}\x1b[0m") } else { text.to_string() }
}

fn check(roots: &[PathBuf], partial: bool, baseline: Option<&Path>, flags: &[&str]) -> ExitCode {
    let all = flags.contains(&"--all");
    let write_baseline = flags.contains(&"--write-baseline");
    let files = files(roots);
    let found = each(&files, |_, lang, src| lint::check_file(src, lang));
    let mut counts = ratchet::Counts::new();
    for (i, findings) in &found {
        if !findings.is_empty() {
            counts.insert(shown(&files[*i].0), findings.len());
        }
    }
    let stdout_tty = std::io::stdout().is_terminal();
    let mut out = std::io::stdout().lock();
    if all {
        for (i, findings) in &found {
            for f in findings {
                let _ = writeln!(out, "{}:{}: [{}] {}", shown(&files[*i].0), f.line, f.rule.name(), f.message);
            }
        }
        let total: usize = counts.values().sum();
        eprintln!("sqlshape: {total} finding(s) in {} file(s), {} file(s) read", counts.len(), files.len());
        return if total == 0 { ExitCode::SUCCESS } else { ExitCode::FAILURE };
    }
    if write_baseline {
        let Some(path) = baseline else {
            eprintln!("sqlshape: --write-baseline needs --baseline FILE");
            return ExitCode::from(2);
        };
        if let Err(e) = ratchet::write(path, &counts, BASELINE_HEADER) {
            eprintln!("sqlshape: cannot write {}: {e}", path.display());
            return ExitCode::from(2);
        }
        println!("wrote {}: {} finding(s) in {} file(s)", path.display(), counts.values().sum::<usize>(), counts.len());
        return ExitCode::SUCCESS;
    }
    let known = match baseline.map(ratchet::load).transpose() {
        Ok(known) => known.unwrap_or_default(),
        Err(e) => {
            eprintln!("sqlshape: cannot read the baseline: {e}");
            return ExitCode::from(2);
        }
    };
    let (worse, mut better) = ratchet::compare(&counts, &known);
    if partial {
        better.clear(); // a partial scan cannot tell a fixed file from an unread one
    }
    let worse_paths: std::collections::BTreeSet<&str> =
        worse.iter().map(|l| l.split_once(':').map_or(l.as_str(), |(p, _)| p)).collect();
    for (i, findings) in &found {
        let path = shown(&files[*i].0);
        if worse_paths.contains(path.as_str()) {
            for f in findings {
                let _ = writeln!(out, "{}: {path}:{}: [{}] {}", paint("FAIL", "31", stdout_tty), f.line, f.rule.name(), f.message);
            }
        }
    }
    for line in &worse {
        eprintln!("sqlshape: {line} finding(s)");
    }
    for line in &better {
        eprintln!("sqlshape: fewer findings than its baseline: {line} (run with --write-baseline to record it)");
    }
    let held: usize = counts.iter().filter(|(p, _)| !worse_paths.contains(p.as_str())).map(|(_, n)| n).sum();
    let tty = std::io::stderr().is_terminal();
    if worse_paths.is_empty() {
        eprintln!("{}", paint(&format!("sqlshape: no new findings ({held} known, held at their baseline)"), "32", tty));
        ExitCode::SUCCESS
    } else {
        eprintln!("sqlshape: new findings in {} file(s); {held} known ones held at their baseline", worse_paths.len());
        ExitCode::FAILURE
    }
}

fn fixing(roots: &[PathBuf], flags: &[&str]) -> ExitCode {
    let write = flags.contains(&"--write");
    let to_stdout = flags.contains(&"--stdout");
    let files = files(roots);
    if to_stdout && files.len() != 1 {
        eprintln!("sqlshape: --stdout takes exactly one file");
        return ExitCode::from(2);
    }
    let fixed = each(&files, |_, lang, src| {
        let (new, skips) = fix::fix_file(src, lang);
        let changed = new != src;
        (changed.then(|| (src.to_string(), new)), skips)
    });
    if to_stdout {
        let src = std::fs::read_to_string(&files[0].0).unwrap_or_default();
        let (new, _) = fix::fix_file(&src, files[0].1);
        print!("{new}");
        return ExitCode::SUCCESS;
    }
    let mut changed = 0;
    let mut skipped = Vec::new();
    let mut out = std::io::stdout().lock();
    for (i, (change, skips)) in fixed {
        let path = shown(&files[i].0);
        skipped.extend(skips.into_iter().map(|s| format!("  {path}:{}: {}", s.line, s.reason)));
        let Some((old, new)) = change else { continue };
        changed += 1;
        if write {
            if let Err(e) = std::fs::write(&files[i].0, &new) {
                eprintln!("sqlshape: cannot write {path}: {e}");
                return ExitCode::from(2);
            }
            eprintln!("sqlshape: rewrote {path}");
        } else {
            let diff = similar::TextDiff::from_lines(&old, &new);
            let _ = write!(out, "{}", diff.unified_diff().header(&path, &path));
        }
    }
    eprintln!("\nsqlshape: {} {changed} file(s)", if write { "rewrote" } else { "would change" });
    if !write && changed > 0 {
        eprintln!("sqlshape: re-run with --write to write, then `sqlshape check`");
    }
    if !skipped.is_empty() {
        eprintln!("sqlshape: SKIPPED {} literal(s) (manual):", skipped.len());
        for line in skipped {
            eprintln!("{line}");
        }
    }
    ExitCode::SUCCESS
}
