//! Rewriting a literal toward the convention. Whitespace and delimiters only:
//! the SQL's meaning is unchanged. A normal string with real escapes is
//! skipped and reported, since a raw string cannot hold them.

use std::sync::LazyLock;

use regex::Regex;

use crate::conditions;
use crate::lists::Lists;
use crate::quotes::Quote;
use crate::scan::{self, Lang, has_top_level_comma};

const PRIMARY_KEYWORDS: &[&str] = &[
    "INNER JOIN", "LEFT OUTER JOIN", "RIGHT OUTER JOIN", "FULL OUTER JOIN", "LEFT JOIN", "RIGHT JOIN",
    "FULL JOIN", "CROSS JOIN", "JOIN", "FROM", "WHERE", "GROUP BY", "ORDER BY", "HAVING", "LIMIT", "OFFSET",
    "RETURNING", "VALUES", "UNION ALL", "UNION", "ON CONFLICT", "SET", "SELECT", "FOR UPDATE",
    "FOR NO KEY UPDATE", "FOR SHARE", "FOR KEY SHARE",
];
/// Clauses whose items are rows or assignments: with a second one on the
/// keyword's line, the keyword goes alone and each item below it.
static LIST_KW_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(\s*)(VALUES|SET)\s+(.*)$").unwrap());
const INDENT_KEYWORDS: &[&str] = &["AND", "OR"];

static CONTINUATION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\\\n[ \t]*").unwrap());

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skip {
    pub line: usize,
    pub reason: &'static str,
}

fn delimiters(lang: Lang) -> (&'static str, &'static str) {
    match lang {
        Lang::Rust => ("r##\"\n", "\n\"##"),
        Lang::Ts => ("`\n", "\n`"),
    }
}

/// The file rewritten, and the literals left for a person.
pub fn fix_file(src: &str, lang: Lang) -> (String, Vec<Skip>) {
    let mut edits: Vec<(usize, usize, String)> = Vec::new();
    let mut skips = Vec::new();
    for lit in scan::literals(src, lang) {
        let line = scan::line_of(src, lit.start);
        if let Some(new) = normalize(&lit.opener, lit.content, lit.template, line, lang, &mut skips)
            && new != src[lit.start..lit.end.min(src.len())] {
                edits.push((lit.start, lit.end, new));
            }
    }
    edits.sort_by(|a, b| b.cmp(a));
    let mut out = src.to_string();
    for (start, end, new) in edits {
        let end = end.min(out.len());
        out.replace_range(start..end, &new);
    }
    (out, skips)
}

fn normalize(
    opener: &str,
    content: &str,
    template: bool,
    line: usize,
    lang: Lang,
    skips: &mut Vec<Skip>,
) -> Option<String> {
    if content.trim().is_empty() {
        return None;
    }
    // Work in \n and give the literal back its own line endings.
    if content.contains("\r\n") {
        let lf = content.replace("\r\n", "\n");
        return normalize(opener, &lf, template, line, lang, skips).map(|out| out.replace('\n', "\r\n"));
    }
    if lang == Lang::Ts && opener == "`" && content.contains("${") {
        let (masked, originals) = scan::mask_interpolations(content);
        return normalize(opener, &masked, false, line, lang, skips)
            .map(|out| scan::unmask_interpolations(out, &originals));
    }
    if template {
        let (masked, originals) = scan::mask_slots(content);
        return normalize(opener, &masked, false, line, lang, skips)
            .map(|out| scan::unmask_interpolations(out, &originals));
    }
    if lang == Lang::Ts && opener != "`" && content.contains('\\') {
        skips.push(Skip { line, reason: "quoted string with escape(s) — fix by hand" });
        return None;
    }
    let mut content = content.to_string();
    if opener == "\"" && lang == Lang::Rust && content.contains('\\') {
        if only_line_continuations(&content) {
            content = CONTINUATION.replace_all(&content, "").into_owned();
        } else {
            skips.push(Skip { line, reason: "normal string with escape(s) — fix by hand" });
            return None;
        }
    }
    // Re-indenting would change a quoted span that runs across lines, so
    // such a literal may change only its delimiters.
    let spans_lines = crate::quotes::spans_lines(&content);
    if !content.contains('\n') {
        content = break_single_line(&content);
    }

    // A pass can open a query in parens, whose lines the next pass lays
    // out; run until nothing changes, so a second fix finds nothing to do.
    let mut body = layout(&content);
    for _ in 0..8 {
        let next = layout(&body);
        if next == body {
            break;
        }
        body = next;
    }
    if spans_lines && content.strip_prefix('\n').and_then(|c| c.strip_suffix('\n')) != Some(body.as_str()) {
        skips.push(Skip { line, reason: "quoted text runs across lines — fix by hand" });
        return None;
    }
    let (open, close) = delimiters(lang);
    Some(format!("{open}{body}{close}"))
}

/// One pass over a literal's SQL: flush-left, each condition on its own
/// line, lists split and opened. The body, without its delimiters.
/// `SELECT DISTINCT` and an `ON (…)` put on the line below it, as one line
/// again: the key list belongs to the keyword, and the item split that follows
/// puts the items under it.
fn join_distinct_on(lines: Vec<String>) -> Vec<String> {
    let mut joined: Vec<String> = Vec::with_capacity(lines.len());
    let mut lines = lines.into_iter().peekable();
    while let Some(line) = lines.next() {
        match lines.peek() {
            Some(next) if scan::distinct_on_split(&line, next) => {
                let next = lines.next().unwrap_or_default();
                joined.push(format!("{} {}", line.trim_end(), next.trim_start()));
            }
            _ => joined.push(line),
        }
    }
    joined
}

fn layout(content: &str) -> String {
    let mut lines: Vec<String> = content.split('\n').map(str::to_string).collect();
    let indents: Vec<usize> =
        lines.iter().filter(|l| !l.trim().is_empty()).map(|l| l.len() - l.trim_start_matches(' ').len()).collect();
    if let Some(&m) = indents.iter().min() {
        lines = lines.into_iter().map(|l| if l.trim().is_empty() { String::new() } else { l[m..].to_string() }).collect();
    }
    let lines: Vec<String> =
        join_distinct_on(break_conditions(&lines.join("\n")).split('\n').map(str::to_string).collect());

    let mut state = State { lists: Lists::new(&lines.join("\n")), ..State::default() };
    let mut new_lines: Vec<String> = Vec::new();
    for ln in lines {
        let mut ln = ln;
        if let Some(k) = scan::list_keyword(&ln).filter(|_| state.lists.at_statement_level()) {
            if !k.rest.is_empty() && has_top_level_comma(k.rest, 0, &state.quote) {
                let (indent, keyword, rest) = (k.indent.to_string(), k.keyword.to_string(), k.rest.to_string());
                new_lines.push(format!("{indent}{keyword}"));
                ln = format!("{indent}    {rest}");
            }
        } else if let Some(k) = LIST_KW_RE.captures(&ln) {
            let rest: Vec<char> = k[3].chars().collect();
            if state.lists.at_statement_level() && !state.quote.is_open() && second_item_ahead(&rest, 0) {
                let (indent, keyword) = (k[1].to_string(), k[2].to_string());
                let rest: String = rest.into_iter().collect();
                new_lines.push(format!("{indent}{keyword}"));
                ln = format!("{indent}    {rest}");
            }
        }
        new_lines.extend(split_line(&ln, &mut state));
    }
    while new_lines.first().is_some_and(|l| l.trim().is_empty()) {
        new_lines.remove(0);
    }
    while new_lines.last().is_some_and(|l| l.trim().is_empty()) {
        new_lines.pop();
    }
    new_lines.join("\n")
}

/// Each condition's further AND/OR moved to a line of its own, indented
/// under the clause that opened the condition.
fn break_conditions(sql: &str) -> String {
    let mut c: Vec<char> = sql.chars().collect();
    for b in conditions::breaks(sql).into_iter().rev() {
        let mut start = b.at;
        while start > 0 && matches!(c[start - 1], ' ' | '\t') {
            start -= 1;
        }
        let gap: Vec<char> = std::iter::once('\n').chain(std::iter::repeat_n(' ', b.indent)).collect();
        c.splice(start..b.at, gap);
    }
    c.into_iter().collect()
}

/// Whether every backslash is a line continuation (`\` before a newline):
/// those can go, real escapes cannot.
fn only_line_continuations(content: &str) -> bool {
    let b = content.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\\' {
            if b.get(i + 1) == Some(&b'\n') {
                i += 2;
                continue;
            }
            return false;
        }
        i += 1;
    }
    true
}

/// Runs of whitespace to one space, except where quoted.
fn collapse_ws(sql: &str) -> String {
    let c: Vec<char> = sql.chars().collect();
    let (mut out, mut quote, mut prev_space, mut i) = (String::new(), Quote::None, false, 0);
    while i < c.len() {
        let (n, quoted) = quote.step(&c, i);
        if quoted {
            out.extend(&c[i..i + n]);
            prev_space = false;
        } else if matches!(c[i], ' ' | '\t' | '\r' | '\n') {
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }
        } else {
            out.push(c[i]);
            prev_space = false;
        }
        i += n;
    }
    out.trim().to_string()
}

fn word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn keyword_at(upper: &[char], i: usize, keyword: &str) -> bool {
    let k: Vec<char> = keyword.chars().collect();
    if upper.len() < i + k.len() || upper[i..i + k.len()] != k[..] {
        return false;
    }
    let before = if i > 0 { upper[i - 1] } else { ' ' };
    let after = upper.get(i + k.len()).copied().unwrap_or(' ');
    !word(before) && !word(after)
}

/// A one-line query broken at top-level clause keywords; AND/OR indented.
fn break_single_line(sql: &str) -> String {
    let sql: Vec<char> = collapse_ws(sql).chars().collect();
    let upper: Vec<char> = sql.iter().map(|c| c.to_ascii_uppercase()).collect();
    let mut out: Vec<char> = Vec::new();
    let (mut i, n, mut depth, mut quote) = (0, sql.len(), 0i64, Quote::None);
    while i < n {
        let c = sql[i];
        let (len, quoted) = quote.step(&sql, i);
        if quoted {
            out.extend(&sql[i..i + len]);
            i += len;
            continue;
        }
        // A comment runs to the end; breaking it would make its words SQL.
        if c == '-' && sql.get(i + 1) == Some(&'-') {
            out.extend(&sql[i..]);
            break;
        }
        if c == '(' || c == '[' {
            depth += 1;
            out.push(c);
            i += 1;
            continue;
        }
        if c == ')' || c == ']' {
            depth -= 1;
            out.push(c);
            i += 1;
            continue;
        }
        if depth == 0 {
            let mut keyword = PRIMARY_KEYWORDS.iter().find(|k| keyword_at(&upper, i, k)).copied();
            let mut indented = false;
            if keyword.is_none() {
                keyword = INDENT_KEYWORDS.iter().find(|k| keyword_at(&upper, i, k)).copied();
                indented = keyword.is_some();
            }
            if let Some(k) = keyword {
                let done: String = out.iter().collect();
                let done = done.trim();
                let prev_word = done.split_whitespace().last().unwrap_or("").to_uppercase();
                if !done.is_empty() && !(k == "FROM" && prev_word == "DELETE") {
                    while out.last() == Some(&' ') {
                        out.pop();
                    }
                    out.extend(if indented { "\n    " } else { "\n" }.chars());
                    let len = k.chars().count();
                    out.extend(&sql[i..i + len]);
                    i += len;
                    continue;
                }
            }
        }
        out.push(c);
        i += 1;
    }
    out.into_iter().collect()
}

#[derive(Default)]
struct State {
    depth: i64,
    quote: Quote,
    lists: Lists,
    /// One entry per open paren: the indent of the line it opened on, when
    /// this pass broke the list open after it.
    opened: Vec<Option<String>>,
}

/// After a list's `(`: whether this line goes on to put a second item beside
/// the first, which is when the list is opened onto lines of its own.
fn second_item_ahead(c: &[char], start: usize) -> bool {
    let (mut depth, mut quote) = (0i64, Quote::None);
    let rest = &c[start..];
    for i in crate::quotes::unquoted(rest, &mut quote) {
        let (c, ch) = (rest, rest[i]);
        match ch {
            '-' if c.get(i + 1) == Some(&'-') => return false,
            '(' | '[' => depth += 1,
            ')' | ']' if depth == 0 => return false,
            ')' | ']' => depth -= 1,
            ',' if depth == 0 => {
                let rest: String = c[i + 1..].iter().collect();
                let rest = rest.trim_start();
                if !rest.is_empty() && !rest.starts_with("--") {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

/// After a list's `(`: whether its first item ends on this line, at a comma
/// of the list's own, with SQL before it. `(a,` then `b)` does; a call or a
/// string that only runs onto the next line, `(coalesce($1,` then `$2))`,
/// does not, nor does a list whose `)` comes first.
fn first_item_ends_ahead(c: &[char], start: usize) -> bool {
    let (mut depth, mut quote, mut sql) = (0i64, Quote::None, false);
    let rest = &c[start..];
    for i in crate::quotes::unquoted(rest, &mut quote) {
        match rest[i] {
            '-' if rest.get(i + 1) == Some(&'-') => return false,
            '(' | '[' => depth += 1,
            ')' | ']' if depth == 0 => return false,
            ')' | ']' => depth -= 1,
            ',' if depth == 0 => return sql,
            _ => {}
        }
        if !rest[i].is_whitespace() {
            sql = true;
        }
    }
    false
}

/// After a `(`: whether SQL follows on the same line (not just a comment).
fn content_ahead(c: &[char], start: usize) -> bool {
    let rest: String = c[start..].iter().collect();
    let rest = rest.trim_start();
    !rest.is_empty() && !rest.starts_with("--")
}

fn leading_spaces(s: &str) -> String {
    s.chars().take_while(|&c| c == ' ').collect()
}

/// A line split where the convention breaks it: at top-level projection
/// commas, and around an INSERT column list or VALUES row that holds more
/// than one item, which opens after its `(`, puts each item on its own line
/// four further in, and closes with `)` back at the opening line's indent.
/// `state` carries across lines.
fn split_line(line: &str, state: &mut State) -> Vec<String> {
    let mut line = line.to_string();
    // A line continuing a list this pass opened comes in under its items.
    if let Some(Some(base)) = state.opened.last() {
        let body = line.trim_start();
        let inner = format!("{base}    ");
        if !body.is_empty() && !body.starts_with(')') && leading_spaces(&line).len() < inner.len() {
            line = format!("{inner}{body}");
        }
    }
    let indent = leading_spaces(&line);
    // Items split off a line its clause keyword opens go under the keyword,
    // 4 in (`FROM a,` then `    b`); a line of items keeps its own indent.
    let upper: Vec<char> = line.to_uppercase().chars().collect();
    let opens_clause = PRIMARY_KEYWORDS.iter().any(|k| keyword_at(&upper, indent.len(), k));
    let continued = if opens_clause { format!("{indent}    ") } else { indent.clone() };
    let head: String = line.trim_start().to_uppercase().chars().take(8).collect();
    let exempt = head == "ORDER BY" || head == "GROUP BY";
    let c: Vec<char> = line.chars().collect();
    let (mut pieces, mut cur, mut i) = (Vec::new(), String::new(), 0);
    while i < c.len() {
        let (n, quoted) = state.quote.step(&c, i);
        if quoted {
            cur.extend(&c[i..i + n]);
            i += n;
            continue;
        }
        let ch = c[i];
        cur.push(ch);
        if ch == '-' && c.get(i + 1) == Some(&'-') {
            cur.extend(&c[i + 1..]);
            break;
        }
        state.lists.feed(ch);
        match ch {
            '(' | '[' => {
                state.depth += 1;
                let opens_query = state.lists.in_query() && content_ahead(&c, i + 1);
                // A list opens when a second item shares the `(` line, or when
                // its first item ends on it and the rest follow: `(a,` then
                // `b)` has its items one per line already, but not under the
                // `(`.
                let opens_list =
                    state.lists.in_list() && (second_item_ahead(&c, i + 1) || first_item_ends_ahead(&c, i + 1));
                if ch == '(' && (opens_query || opens_list) {
                    let base = leading_spaces(&cur);
                    pieces.push(std::mem::take(&mut cur));
                    cur = format!("{base}    ");
                    state.opened.push(Some(base));
                    i = skip_spaces(&c, i + 1);
                    continue;
                }
                state.opened.push(None);
            }
            ')' | ']' => {
                state.depth -= 1;
                if let Some(Some(base)) = state.opened.pop() {
                    cur.pop();
                    let item = cur.trim_end().to_string();
                    if !item.trim().is_empty() {
                        pieces.push(item);
                    }
                    cur = format!("{base})");
                }
            }
            ',' => {
                let in_list = state.depth > 0 && state.lists.in_list();
                let at_top = state.lists.at_statement_level() && !exempt;
                let rest: String = c[i + 1..].iter().collect();
                let rest = rest.trim_start_matches(' ');
                if (in_list || at_top) && !rest.is_empty() && !rest.starts_with("--") {
                    pieces.push(std::mem::take(&mut cur));
                    cur = match state.opened.last() {
                        Some(Some(base)) if in_list => format!("{base}    "),
                        _ => continued.clone(),
                    };
                    i = skip_spaces(&c, i + 1);
                    continue;
                }
            }
            _ => {}
        }
        i += 1;
    }
    pieces.push(cur);
    pieces
}

fn skip_spaces(c: &[char], mut j: usize) -> usize {
    while j < c.len() && c[j] == ' ' {
        j += 1;
    }
    j
}
