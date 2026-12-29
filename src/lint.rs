//! The convention's checks on one literal: the language's non-escaping
//! literal, delimiters on their own lines, one item per line.

use crate::lists::Lists;
use crate::quotes::Quote;
use crate::scan::{self, KW_RE, Lang, Literal, has_top_level_comma};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Finding {
    pub line: usize,
    pub message: &'static str,
}

fn expected_opener(lang: Lang) -> &'static str {
    match lang {
        Lang::Rust => "r##\"",
        Lang::Ts => "`",
    }
}

fn opener_advice(lang: Lang) -> &'static str {
    match lang {
        Lang::Rust => "SQL literal should be an r##\"...\"## raw string",
        Lang::Ts => "SQL literal should be a `...` template literal",
    }
}

pub fn check_file(src: &str, lang: Lang) -> Vec<Finding> {
    let mut out = Vec::new();
    for lit in scan::literals(src, lang) {
        check_literal(&lit, src, lang, &mut out);
    }
    out
}

fn check_literal(lit: &Literal, src: &str, lang: Lang, out: &mut Vec<Finding>) {
    let line = scan::line_of(src, lit.start);
    let content = lit.content;
    if content.trim().is_empty() {
        return;
    }
    if lit.opener != expected_opener(lang) {
        out.push(Finding { line, message: opener_advice(lang) });
    }
    if !content.contains('\n') {
        out.push(Finding { line, message: "single-line SQL; break it across lines (delimiters on their own lines)" });
    } else {
        let (open, close) = match lang {
            Lang::Rust => ("open r##\" on its own line; SQL starts on the next", "close \"## on its own line, flush-left"),
            Lang::Ts => ("open ` on its own line; SQL starts on the next", "close ` on its own line, flush-left"),
        };
        if !content.starts_with('\n') && !content.starts_with("\r\n") {
            out.push(Finding { line, message: open });
        }
        if !content.ends_with('\n') {
            out.push(Finding { line, message: close });
        }
    }
    if lang == Lang::Ts {
        let (masked, _) = scan::mask_interpolations(content);
        check_one_per_line(&masked, line, out);
    } else {
        check_one_per_line(content, line, out);
    }
}

/// Commas that put several items on one line where the convention wants one:
/// top-level projection lists, and the lists in INSERT-column and VALUES
/// parens. Function-call / IN / ON CONFLICT parens and ORDER BY / GROUP BY
/// lines are exempt. At most one finding per line.
fn check_one_per_line(content: &str, base_line: usize, out: &mut Vec<Finding>) {
    let mut depth: i64 = 0;
    let mut quote = Quote::None;
    let mut lists = Lists::new(content);
    for (offset, line) in content.split('\n').enumerate() {
        let upper = line.trim_start().to_uppercase();
        let exempt = upper.starts_with("ORDER BY") || upper.starts_with("GROUP BY");
        let mut flagged = false;
        if let Some(k) = KW_RE.captures(line) {
            let rest = k.get(3).map_or("", |m| m.as_str());
            if !rest.is_empty() && has_top_level_comma(rest, depth, &quote) {
                out.push(Finding {
                    line: base_line + offset,
                    message: keyword_message(&k[2]),
                });
                flagged = true;
            }
        }
        let c: Vec<char> = line.chars().collect();
        let mut i = 0;
        while i < c.len() {
            let (n, quoted) = quote.step(&c, i);
            if quoted {
                i += n;
                continue;
            }
            let ch = c[i];
            if ch == '-' && c.get(i + 1) == Some(&'-') {
                break;
            }
            lists.feed(ch);
            match ch {
                '(' | '[' => depth += 1,
                ')' | ']' => depth -= 1,
                ',' if !flagged => {
                    let rest: String = c[i + 1..].iter().collect();
                    let rest = rest.trim_start();
                    let in_enforce = depth > 0 && lists.in_list();
                    let at_top = depth == 0 && !exempt;
                    if !rest.is_empty() && !rest.starts_with("--") && (in_enforce || at_top) {
                        out.push(Finding {
                            line: base_line + offset,
                            message: "multiple items on one line; use one column/value per line",
                        });
                        flagged = true;
                    }
                }
                _ => {}
            }
            i += 1;
        }
    }
}

/// "put the SELECT items on their own lines, indented under the keyword",
/// with the keyword as written (upper-cased, inner whitespace kept).
fn keyword_message(keyword: &str) -> &'static str {
    // The messages are few and fixed; leak once per distinct keyword spelling.
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static SEEN: OnceLock<Mutex<HashMap<String, &'static str>>> = OnceLock::new();
    let key = keyword.to_uppercase();
    let mut seen = SEEN.get_or_init(Default::default).lock().unwrap();
    seen.entry(key.clone()).or_insert_with(|| {
        Box::leak(format!("put the {key} items on their own lines, indented under the keyword").into_boxed_str())
    })
}
