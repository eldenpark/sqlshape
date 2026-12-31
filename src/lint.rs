//! The convention's checks on one literal: the language's non-escaping
//! literal, delimiters on their own lines, one item per line, one condition
//! per line.

use crate::conditions;
use crate::lists::Lists;
use crate::quotes::Quote;
use crate::scan::{self, Lang, Literal, has_top_level_comma};

/// What a finding is about. Each name is printed with its finding and is
/// the heading of its section in docs/rules.md: keep them stable, since a
/// renamed rule breaks every link and script that names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rule {
    RawLiteral,
    OneLine,
    OpenerLine,
    CloserLine,
    OneItemPerLine,
    KeywordAlone,
    OneConditionPerLine,
}

impl Rule {
    #[cfg(test)]
    pub const ALL: [Rule; 7] = [
        Rule::RawLiteral,
        Rule::OneLine,
        Rule::OpenerLine,
        Rule::CloserLine,
        Rule::OneItemPerLine,
        Rule::KeywordAlone,
        Rule::OneConditionPerLine,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Rule::RawLiteral => "raw-literal",
            Rule::OneLine => "one-line",
            Rule::OpenerLine => "opener-line",
            Rule::CloserLine => "closer-line",
            Rule::OneItemPerLine => "one-item-per-line",
            Rule::KeywordAlone => "keyword-alone",
            Rule::OneConditionPerLine => "one-condition-per-line",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Finding {
    pub line: usize,
    pub rule: Rule,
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
        out.push(Finding { line, rule: Rule::RawLiteral, message: opener_advice(lang) });
    }
    if !content.contains('\n') {
        out.push(Finding {
            line,
            rule: Rule::OneLine,
            message: "single-line SQL; break it across lines (delimiters on their own lines)",
        });
    } else {
        let (open, close) = match lang {
            Lang::Rust => ("open r##\" on its own line; SQL starts on the next", "close \"## on its own line, flush-left"),
            Lang::Ts => ("open ` on its own line; SQL starts on the next", "close ` on its own line, flush-left"),
        };
        if !content.starts_with('\n') && !content.starts_with("\r\n") {
            out.push(Finding { line, rule: Rule::OpenerLine, message: open });
        }
        if !content.ends_with('\n') {
            out.push(Finding { line, rule: Rule::CloserLine, message: close });
        }
    }
    let masked;
    let sql = if lang == Lang::Ts {
        masked = scan::mask_interpolations(content).0;
        masked.as_str()
    } else if lit.template {
        masked = scan::mask_slots(content).0;
        masked.as_str()
    } else {
        content
    };
    check_one_per_line(sql, line, out);
    // A one-line statement is already reported whole.
    if sql.contains('\n') {
        check_conditions(sql, line, out);
    }
}

/// Conditions sharing a line: one finding per line.
fn check_conditions(sql: &str, base_line: usize, out: &mut Vec<Finding>) {
    let mut last = None;
    for b in conditions::breaks(sql) {
        if last != Some(b.line) {
            out.push(Finding {
                line: base_line + b.line,
                rule: Rule::OneConditionPerLine,
                message: "several conditions on one line; start each AND or OR on its own line",
            });
            last = Some(b.line);
        }
    }
}

/// Commas that put several items on one line where the convention wants one:
/// projection lists at the statement's level (the top, or a query in parens
/// written over several lines), and the lists in INSERT-column and VALUES
/// parens. Function-call / IN / ON CONFLICT parens, one-line subqueries and
/// ORDER BY / GROUP BY lines are exempt. At most one finding per line.
fn check_one_per_line(content: &str, base_line: usize, out: &mut Vec<Finding>) {
    let mut depth: i64 = 0;
    let mut quote = Quote::None;
    let mut lists = Lists::new(content);
    let all: Vec<&str> = content.split('\n').collect();
    for (offset, line) in all.iter().copied().enumerate() {
        let upper = line.trim_start().to_uppercase();
        let exempt = upper.starts_with("ORDER BY") || upper.starts_with("GROUP BY");
        let mut flagged = false;
        if all.get(offset + 1).is_some_and(|next| scan::distinct_on_split(line, next)) {
            out.push(Finding {
                line: base_line + offset,
                rule: Rule::KeywordAlone,
                message: "keep DISTINCT ON's key list on the SELECT DISTINCT line",
            });
            flagged = true;
        } else if let Some(k) = scan::list_keyword(line)
            && lists.at_statement_level()
            && !k.rest.is_empty()
            && has_top_level_comma(k.rest, 0, &quote)
        {
            out.push(Finding { line: base_line + offset, rule: Rule::KeywordAlone, message: keyword_message(&k.name) });
            flagged = true;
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
                    let at_top = lists.at_statement_level() && !exempt;
                    if !rest.is_empty() && !rest.starts_with("--") && (in_enforce || at_top) {
                        out.push(Finding {
                            line: base_line + offset,
                            rule: Rule::OneItemPerLine,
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
