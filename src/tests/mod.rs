//! What sqlshape should do, one subject per file. Each test states one rule
//! with the smallest example that shows it, so the files read as the
//! specification:
//!
//! - `detection`: what counts as SQL, in Rust and TypeScript.
//! - `delimiters`: the literal around the SQL and where its quotes sit.
//! - `items`: one item per line, as check judges it.
//! - `inserts`: an INSERT's column list and VALUES rows, checked and fixed.
//! - `clauses`: how fix breaks a one-line statement at its clauses.
//! - `conditions`: one condition per line in WHERE, HAVING and join ON.
//! - `subqueries`: a query in parens over several lines, laid out like a
//!   statement.
//! - `quoting`: strings, quoted identifiers, dollar quotes and comments,
//!   whose commas and keywords are never syntax.
//! - `layout`: indentation, continuations, escapes, and what fix leaves alone.
//! - `typescript`: template literals and interpolations.
//! - `templates`: Rust `format!` templates and their slots.
//! - `rules`: each finding's rule name, and docs/rules.md agreeing with them.
//! - `promises`: the three promises fix makes, and realistic statements.
//! - `gaps`: what it should do and does not yet, as ignored tests.
//!
//! Every helper that runs fix also asserts its three promises on that input:
//! a second fix changes nothing, check finds nothing in what fix wrote, and
//! fix changed only whitespace and delimiters. Any case added anywhere is a
//! case for those promises too.

mod cli;
mod clauses;
mod conditions;
mod delimiters;
mod detection;
mod gaps;
mod inserts;
mod items;
mod layout;
mod promises;
mod quoting;
mod rules;
mod subqueries;
mod templates;
mod typescript;

use crate::quotes::Quote;
use crate::scan::{self, Lang};
use crate::{fix, lint};

pub const RAW: &str = "SQL literal should be an r##\"...\"## raw string";
pub const TEMPLATE: &str = "SQL literal should be a `...` template literal";
pub const ONE_LINE: &str = "single-line SQL; break it across lines (delimiters on their own lines)";
pub const OPEN: &str = "open r##\" on its own line; SQL starts on the next";
pub const CLOSE: &str = "close \"## on its own line, flush-left";
pub const OPEN_TS: &str = "open ` on its own line; SQL starts on the next";
pub const CLOSE_TS: &str = "close ` on its own line, flush-left";
pub const ITEMS: &str = "multiple items on one line; use one column/value per line";

pub fn keyword_holds(keyword: &str) -> &'static str {
    format!("put the {keyword} items on their own lines, indented under the keyword").leak()
}

/// What check says of a file: (line, message).
pub fn findings(src: &str, lang: Lang) -> Vec<(usize, &'static str)> {
    lint::check_file(src, lang).into_iter().map(|f| (f.line, f.message)).collect()
}

pub fn messages(src: &str, lang: Lang) -> Vec<&'static str> {
    findings(src, lang).into_iter().map(|(_, m)| m).collect()
}

/// SQL in a conventional Rust literal: what check says of it, by line of the
/// SQL (1 is its first line).
pub fn check_sql(sql: &str) -> Vec<(usize, &'static str)> {
    findings(&format!("sqlx::query(r##\"\n{sql}\n\"##)"), Lang::Rust).into_iter().map(|(l, m)| (l - 1, m)).collect()
}

/// A file fixed, with fix's promises asserted on it.
pub fn fixed(src: &str, lang: Lang) -> String {
    let (once, skips) = fix::fix_file(src, lang);
    assert_eq!(fix::fix_file(&once, lang).0, once, "a second fix changed it; first fix of:\n{src}\nwrote:\n{once}");
    if skips.is_empty() {
        assert_eq!(findings(&once, lang), [], "check still flags what fix wrote:\n{once}");
    }
    let (before, after) = (scan::literals(src, lang), scan::literals(&once, lang));
    assert_eq!(before.len(), after.len(), "fix changed what counts as SQL:\n{once}");
    for (b, a) in before.iter().zip(&after) {
        assert_eq!(
            fingerprint(b.content),
            fingerprint(a.content),
            "fix changed more than layout:\n{}\nto:\n{}",
            b.content,
            a.content
        );
    }
    once
}

pub fn skipped(src: &str, lang: Lang) -> Vec<&'static str> {
    fix::fix_file(src, lang).1.into_iter().map(|s| s.reason).collect()
}

/// One-line SQL in a plain Rust string, fixed: the SQL fix writes, without
/// its delimiters.
pub fn fix_sql(sql: &str) -> String {
    unwrap_raw(&fixed(&format!("sqlx::query(\"{sql}\")"), Lang::Rust))
}

/// One-line SQL in a one-line raw Rust literal, for SQL with quotes or
/// backslashes a plain string would have to escape: the SQL fix writes.
pub fn fix_raw_sql(sql: &str) -> String {
    unwrap_raw(&fixed(&format!("sqlx::query(r##\"{sql}\"##)"), Lang::Rust))
}

/// SQL in a raw Rust literal (any layout), fixed: the SQL fix writes.
pub fn refix_sql(sql: &str) -> String {
    unwrap_raw(&fixed(&format!("sqlx::query(r##\"\n{sql}\n\"##)"), Lang::Rust))
}

fn unwrap_raw(out: &str) -> String {
    out.strip_prefix("sqlx::query(r##\"\n")
        .and_then(|s| s.strip_suffix("\n\"##)"))
        .unwrap_or_else(|| panic!("not written as a conventional raw string:\n{out}"))
        .to_string()
}

/// The SQL with its layout taken out: quoted text and comments verbatim, as
/// tokens, everything else without whitespace. Two literals with the same
/// fingerprint differ only in layout. A line continuation is layout.
pub fn fingerprint(sql: &str) -> String {
    let sql = sql.replace("\\\n", " ");
    let c: Vec<char> = sql.chars().collect();
    let (mut out, mut quote, mut i) = (String::new(), Quote::None, 0);
    while i < c.len() {
        if !quote.is_open() && c[i] == '-' && c.get(i + 1) == Some(&'-') {
            let end = c[i..].iter().position(|&ch| ch == '\n').map_or(c.len(), |p| i + p);
            out.push('\u{1}');
            out.push_str(c[i..end].iter().collect::<String>().trim_end());
            out.push('\u{1}');
            i = end;
            continue;
        }
        let (n, quoted) = quote.step(&c, i);
        if quoted {
            out.extend(&c[i..i + n]);
        } else if !c[i].is_whitespace() {
            out.push(c[i]);
        }
        i += n;
    }
    out
}
