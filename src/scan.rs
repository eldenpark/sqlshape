//! Finding SQL literals in source: the call or `const` that holds one, and the
//! literal itself, for Rust (`sqlx::query*`, SQL-looking `const`/`static &str`)
//! and TypeScript (the first argument to any `.query(`).

use crate::quotes::{Quote, unquoted};
use std::sync::LazyLock;

use regex::Regex;

pub const QUERY_FNS: &[&str] =
    &["query", "query_as", "query_scalar", "query_with", "query_as_with", "query_scalar_with"];

/// A query call: the function name, an optional turbofish, the opening paren.
pub static CALL_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(r"\b(?:{})\s*(?:::\s*<[^>]*>\s*)?\(", QUERY_FNS.join("|"))).unwrap()
});
/// sqlx's checked macros. `query!` and its kin take the SQL first;
/// `query_as!` takes the row type first, then the SQL.
pub static MACRO_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"\b(?:query|query_scalar|query_unchecked|query_scalar_unchecked)!\s*\(|\b(?:query_as|query_as_unchecked)!\s*\(\s*[A-Za-z_][A-Za-z0-9_:]*\s*,",
    )
    .unwrap()
});
/// `format!(`: its first argument is a template, whose `{...}` slots the
/// compiler fills from the arguments after it.
pub static FORMAT_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bformat!\s*\(").unwrap());
/// A SQL const/static: `const NAME: &str =` / `static NAME: &'static str =`.
pub static CONST_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b(?:const|static)\s+[A-Z_][A-Z0-9_]*\s*:\s*&\s*(?:'static\s+)?str\s*=\s*").unwrap()
});
/// `pool.query(`, `client.query(`, `tx.query(` ...
pub static TS_CALL_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\.query\s*(?:<[^>]*>\s*)?\(").unwrap());
static FIRST_WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*([A-Za-z]+)").unwrap());
static SQL_STRUCT_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\b(?:FROM|INTO|SET|WHERE|VALUES|JOIN)\b").unwrap());
const SQL_START: &[&str] = &["SELECT", "INSERT", "UPDATE", "DELETE", "WITH"];

/// First word a statement keyword, and a structural keyword somewhere: keeps
/// prose ("Select one") and bare column-list fragments out.
pub fn looks_like_sql(content: &str) -> bool {
    match FIRST_WORD.captures(content) {
        Some(c) if SQL_START.contains(&c[1].to_ascii_uppercase().as_str()) => SQL_STRUCT_RE.is_match(content),
        _ => false,
    }
}

static SQL_STRUCT_UPPER_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b(?:FROM|INTO|SET|WHERE|VALUES|JOIN)\b").unwrap());

/// [`looks_like_sql`] with both keywords in capitals, for a `format!`
/// template: templates also build messages ("Select a unit from {list}"),
/// and fixing one of those would change text a person reads.
pub fn looks_like_sql_template(content: &str) -> bool {
    match FIRST_WORD.captures(content) {
        Some(c) if SQL_START.contains(&&c[1]) => SQL_STRUCT_UPPER_RE.is_match(content),
        _ => false,
    }
}

/// A string literal in the source: `start..end` spans it whole, `opener` is
/// how it opens (`r##"`, `"`, a backtick...), `content` is what is inside.
/// `template` marks a Rust `format!` template, whose `{...}` slots are not
/// SQL.
#[derive(Debug, Clone)]
pub struct Literal<'a> {
    pub start: usize,
    pub end: usize,
    pub opener: String,
    pub content: &'a str,
    pub template: bool,
}

fn skip_ws(src: &[u8], mut i: usize) -> usize {
    while i < src.len() && matches!(src[i], b' ' | b'\t' | b'\r' | b'\n') {
        i += 1;
    }
    i
}

/// From `pos` (just after a call's `(` or a const's `=`), the first argument
/// if it is a Rust string literal; None for anything else (dynamic SQL).
/// An unterminated normal string runs to the end of the file.
pub fn rust_literal(src: &str, pos: usize) -> Option<Literal<'_>> {
    let b = src.as_bytes();
    let n = b.len();
    let i = skip_ws(b, pos);
    if i >= n {
        return None;
    }
    if b[i] == b'r' {
        let mut j = i + 1;
        let mut hashes = 0;
        while j < n && b[j] == b'#' {
            hashes += 1;
            j += 1;
        }
        if j < n && b[j] == b'"' {
            let close = format!("\"{}", "#".repeat(hashes));
            let end = src[j + 1..].find(&close)? + j + 1;
            return Some(Literal {
                start: i,
                end: end + close.len(),
                opener: format!("r{}\"", "#".repeat(hashes)),
                content: &src[j + 1..end],
                template: false,
            });
        }
        return None;
    }
    if b[i] == b'"' {
        let mut j = i + 1;
        while j < n {
            if b[j] == b'\\' {
                j += 2;
                continue;
            }
            if b[j] == b'"' {
                break;
            }
            j += 1;
        }
        let j = j.min(n);
        return Some(Literal {
            start: i,
            end: (j + 1).min(n),
            opener: "\"".into(),
            content: &src[i + 1..j],
            template: false,
        });
    }
    None
}

/// From `pos` (just after a `.query(`), the first argument if it is a
/// TypeScript string literal. Backticks track `${...}` nesting.
pub fn ts_literal(src: &str, pos: usize) -> Option<Literal<'_>> {
    let b = src.as_bytes();
    let n = b.len();
    let i = skip_ws(b, pos);
    if i >= n || !matches!(b[i], b'`' | b'"' | b'\'') {
        return None;
    }
    let quote = b[i];
    let mut j = i + 1;
    let mut depth = 0usize;
    while j < n {
        let c = b[j];
        if c == b'\\' {
            j += 2;
            continue;
        }
        if quote == b'`' {
            if c == b'$' && j + 1 < n && b[j + 1] == b'{' {
                depth += 1;
                j += 2;
                continue;
            }
            if c == b'}' && depth > 0 {
                depth -= 1;
                j += 1;
                continue;
            }
        }
        if c == quote && depth == 0 {
            return Some(Literal {
                start: i,
                end: j + 1,
                opener: (quote as char).to_string(),
                content: &src[i + 1..j],
                template: false,
            });
        }
        j += 1;
    }
    None
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Lang {
    Rust,
    Ts,
}

impl Lang {
    pub fn of(path: &std::path::Path) -> Option<Lang> {
        match path.extension()?.to_str()? {
            "rs" => Some(Lang::Rust),
            "ts" => Some(Lang::Ts),
            _ => None,
        }
    }
}

/// Every SQL literal in a file: Rust's query calls and macros, its SQL
/// consts, then its `format!` templates that look like SQL; TypeScript's
/// `.query(` calls that look like SQL.
pub fn literals(src: &str, lang: Lang) -> Vec<Literal<'_>> {
    let mut out = Vec::new();
    match lang {
        Lang::Ts => {
            for m in TS_CALL_RE.find_iter(src) {
                if let Some(lit) = ts_literal(src, m.end())
                    && looks_like_sql(lit.content) {
                        out.push(lit);
                    }
            }
        }
        Lang::Rust => {
            for m in CALL_RE.find_iter(src).chain(MACRO_RE.find_iter(src)) {
                if let Some(lit) = rust_literal(src, m.end()) {
                    out.push(lit);
                }
            }
            for m in CONST_RE.find_iter(src) {
                if let Some(lit) = rust_literal(src, m.end())
                    && looks_like_sql(lit.content) {
                        out.push(lit);
                    }
            }
            for m in FORMAT_RE.find_iter(src) {
                if let Some(lit) = rust_literal(src, m.end())
                    && looks_like_sql_template(lit.content) {
                        out.push(Literal { template: true, ..lit });
                    }
            }
        }
    }
    out
}

pub fn line_of(src: &str, idx: usize) -> usize {
    src.as_bytes()[..idx].iter().filter(|&&c| c == b'\n').count() + 1
}

// ── a TypeScript template's `${...}`, masked so only the SQL is judged ──────

pub fn placeholder(k: usize) -> String {
    format!("__sql_interp_{k}__")
}

/// From just after a `${`, the index just past its closing `}`, skipping
/// JavaScript strings, comments and nested templates.
fn end_of_interpolation(t: &[char], mut i: usize) -> usize {
    let n = t.len();
    let mut depth = 1;
    let starts = |i: usize, s: &str| s.chars().enumerate().all(|(k, c)| t.get(i + k) == Some(&c));
    while i < n {
        let c = t[i];
        if c == '\'' || c == '"' {
            i += 1;
            while i < n && t[i] != c {
                i += if t[i] == '\\' { 2 } else { 1 };
            }
        } else if c == '`' {
            i += 1;
            while i < n && t[i] != '`' {
                if t[i] == '\\' {
                    i += 2;
                } else if starts(i, "${") {
                    i = end_of_interpolation(t, i + 2);
                } else {
                    i += 1;
                }
            }
        } else if starts(i, "//") {
            while i < n && t[i] != '\n' {
                i += 1;
            }
            continue;
        } else if starts(i, "/*") {
            let mut k = i + 2;
            while k + 1 < n && !(t[k] == '*' && t[k + 1] == '/') {
                k += 1;
            }
            i = if k + 1 < n { k + 2 } else { n };
            continue;
        } else if c == '{' {
            depth += 1;
        } else if c == '}' {
            depth -= 1;
            if depth == 0 {
                return i + 1;
            }
        }
        i += 1;
    }
    n
}

/// Each top-level `${...}` replaced by a placeholder; the originals in order.
pub fn mask_interpolations(content: &str) -> (String, Vec<String>) {
    let t: Vec<char> = content.chars().collect();
    let (mut out, mut originals) = (String::new(), Vec::new());
    let mut i = 0;
    while i < t.len() {
        if t[i] == '$' && t.get(i + 1) == Some(&'{') {
            let j = end_of_interpolation(&t, i + 2);
            out.push_str(&placeholder(originals.len()));
            originals.push(t[i..j.min(t.len())].iter().collect());
            i = j;
        } else {
            out.push(t[i]);
            i += 1;
        }
    }
    (out, originals)
}

// ── a Rust template's `{...}` slots, masked the same way ────────────────────

/// Each `{...}` slot of a `format!` template replaced by a placeholder; the
/// originals in order. `{{` and `}}` are a literal brace each, not a slot,
/// and stay as they are.
pub fn mask_slots(content: &str) -> (String, Vec<String>) {
    let t: Vec<char> = content.chars().collect();
    let (mut out, mut originals) = (String::new(), Vec::new());
    let mut i = 0;
    while i < t.len() {
        let c = t[i];
        if (c == '{' || c == '}') && t.get(i + 1) == Some(&c) {
            out.push(c);
            out.push(c);
            i += 2;
            continue;
        }
        if c == '{'
            && let Some(len) = t[i + 1..].iter().position(|&ch| ch == '}' || ch == '{')
            && t[i + 1 + len] == '}'
        {
            out.push_str(&placeholder(originals.len()));
            originals.push(t[i..i + len + 2].iter().collect());
            i += len + 2;
            continue;
        }
        out.push(c);
        i += 1;
    }
    (out, originals)
}

/// Puts back what [`mask_interpolations`] or [`mask_slots`] took out.
pub fn unmask_interpolations(mut text: String, originals: &[String]) -> String {
    for k in (0..originals.len()).rev() {
        text = text.replace(&placeholder(k), &originals[k]);
    }
    text
}

/// Whether `s` holds a comma at paren depth 0, outside quoted text and
/// before any `--` comment, starting at `depth` and inside `quote`.
pub fn has_top_level_comma(s: &str, depth: i64, quote: &Quote) -> bool {
    let c: Vec<char> = s.chars().collect();
    let (mut d, mut q) = (depth, quote.clone());
    for i in unquoted(&c, &mut q) {
        match c[i] {
            '(' | '[' => d += 1,
            ')' | ']' => d -= 1,
            '-' if c.get(i + 1) == Some(&'-') => return false,
            ',' if d == 0 => return true,
            _ => {}
        }
    }
    false
}

/// A list keyword holding its first item: `SELECT a,`, `RETURNING a,`,
/// `SET a = 1,`.
static KW_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(\s*)(SELECT(?:\s+DISTINCT)?|RETURNING|SET)\b\s*(.*)$").unwrap());

/// A line that opens with a list keyword: its indent, the keyword as written,
/// what follows it, and the keyword's name for a message.
pub struct ListKeyword<'a> {
    pub indent: &'a str,
    pub keyword: &'a str,
    pub rest: &'a str,
    pub name: String,
}

/// The list keyword `line` opens with. `SELECT DISTINCT ON (…)` is one keyword
/// with its key list, whose parentheses may nest or quote: the items are what
/// follows the list's closing parenthesis.
pub fn list_keyword(line: &str) -> Option<ListKeyword<'_>> {
    let k = KW_RE.captures(line)?;
    let (indent, keyword) = (k.get(1)?, k.get(2)?);
    let mut rest = k.get(3).map_or("", |m| m.as_str());
    let mut name = keyword.as_str().split_whitespace().collect::<Vec<_>>().join(" ").to_uppercase();
    let mut end = keyword.end();
    if name == "SELECT DISTINCT"
        && let Some(on) = distinct_on(rest)
    {
        end = line.len() - rest.len() + on;
        rest = line[end..].trim_start();
        name.push_str(" ON");
    }
    Some(ListKeyword { indent: indent.as_str(), keyword: &line[indent.end()..end], rest, name })
}

/// A `SELECT DISTINCT` line whose `ON (…)` was put on the next line, as
/// though the key list were an item: `line` is the keyword alone and `next`
/// opens with the list.
pub fn distinct_on_split(line: &str, next: &str) -> bool {
    line.split_whitespace().map(str::to_uppercase).eq(["SELECT", "DISTINCT"]) && distinct_on(next.trim_start()).is_some()
}

/// The length of `ON (…)` at the start of `rest`, through the parenthesis
/// that closes its key list, or None when `rest` does not open with one.
fn distinct_on(rest: &str) -> Option<usize> {
    let after_on = rest.get(..2).filter(|on| on.eq_ignore_ascii_case("ON")).map(|_| &rest[2..])?;
    let open = after_on.len() - after_on.trim_start().len();
    if !after_on[open..].starts_with('(') {
        return None;
    }
    let (mut depth, mut quote) = (0usize, None::<char>);
    for (i, c) in after_on[open..].char_indices() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '\'' | '"') => quote = Some(c),
            (None, '(') => depth += 1,
            (None, ')') => {
                depth -= 1;
                if depth == 0 {
                    return Some(2 + open + i + 1);
                }
            }
            _ => {}
        }
    }
    None
}

