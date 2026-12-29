//! Where a condition's `AND` or `OR` should start a line: in a `WHERE`,
//! `HAVING` or join `ON`, a top-level `AND`/`OR` that shares a line with the
//! condition before it. Shared by check and fix, so the two agree.
//!
//! Left where they are:
//!
//! - an `AND`/`OR` inside parentheses: `(a OR b)` is one condition;
//! - the `AND` of a `BETWEEN`;
//! - anything inside `CASE ... END`;
//! - an `AND`/`OR` outside a condition, as in `SELECT a AND b AS both`.
//!
//! The line it starts is indented 4 under the clause that opened the
//! condition, at whatever depth that clause is.

use crate::lists::Lists;
use crate::quotes::Quote;

/// An `AND`/`OR` that should start a line: its char offset in the SQL, the
/// 0-based line it is on, and the indent its line should have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Break {
    pub at: usize,
    pub line: usize,
    pub indent: usize,
}

/// One statement level: the top, or a query in parens.
#[derive(Default)]
struct Level {
    /// The indent of a condition's continuation lines, while in one.
    condition: Option<usize>,
    between: bool,
    case: usize,
}

/// Clause words that end a condition (or start a clause that is not one).
const ENDS_CONDITION: &[&str] = &[
    "SELECT", "FROM", "JOIN", "INNER", "LEFT", "RIGHT", "FULL", "CROSS", "GROUP", "ORDER", "LIMIT", "OFFSET",
    "RETURNING", "VALUES", "UNION", "EXCEPT", "INTERSECT", "SET", "FOR", "WINDOW", "USING", "INSERT", "UPDATE",
    "DELETE", "WITH", "DO",
];

fn word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

pub fn breaks(sql: &str) -> Vec<Break> {
    let c: Vec<char> = sql.chars().collect();
    let mut lists = Lists::new(sql);
    let mut levels = vec![Level::default()];
    // One entry per open paren or bracket: whether it opened a level.
    let mut parens: Vec<bool> = Vec::new();
    let mut quote = Quote::None;
    let (mut line, mut line_start, mut out) = (0usize, 0usize, Vec::new());
    let mut i = 0;
    while i < c.len() {
        let (n, quoted) = quote.step(&c, i);
        if quoted {
            for &ch in &c[i..i + n] {
                if ch == '\n' {
                    line += 1;
                }
            }
            if c[i..i + n].contains(&'\n') {
                line_start = i + n - c[i..i + n].iter().rev().position(|&ch| ch == '\n').unwrap_or(0);
            }
            i += n;
            continue;
        }
        let ch = c[i];
        if ch == '-' && c.get(i + 1) == Some(&'-') {
            while i < c.len() && c[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if ch == '\n' {
            line += 1;
            line_start = i + 1;
            i += 1;
            continue;
        }
        if matches!(ch, '(' | '[' | ')' | ']') {
            lists.feed(ch);
            match ch {
                '(' | '[' => {
                    let query = lists.in_query();
                    parens.push(query);
                    if query {
                        levels.push(Level::default());
                    }
                }
                _ => {
                    if parens.pop() == Some(true) && levels.len() > 1 {
                        levels.pop();
                    }
                }
            }
            i += 1;
            continue;
        }
        let starts_word = word_char(ch) && (i == 0 || !word_char(c[i - 1]));
        if !starts_word || !lists.at_statement_level() {
            i += 1;
            continue;
        }
        let end = (i..c.len()).find(|&j| !word_char(c[j])).unwrap_or(c.len());
        let word: String = c[i..end].iter().collect::<String>().to_ascii_uppercase();
        let indent = c[line_start..].iter().take_while(|&&ch| ch == ' ').count();
        let first_on_line = c[line_start..i].iter().all(|&ch| ch == ' ' || ch == '\t');
        let level = levels.last_mut().expect("the top level is never popped");
        match word.as_str() {
            "WHERE" | "HAVING" => level.condition = Some(indent + 4),
            "ON" => {
                let next: String = c[end..].iter().skip_while(|ch| ch.is_whitespace()).take(8).collect();
                let conflict = next.to_ascii_uppercase().starts_with("CONFLICT")
                    && !next.chars().nth(8).is_some_and(word_char);
                level.condition = if conflict { None } else { Some(indent + 4) };
            }
            "CASE" => level.case += 1,
            "END" if level.case > 0 => level.case -= 1,
            "BETWEEN" if level.case == 0 => level.between = true,
            "AND" | "OR" if level.case == 0 => {
                if word == "AND" && level.between {
                    level.between = false;
                } else if let Some(indent) = level.condition
                    && !first_on_line
                {
                    out.push(Break { at: i, line, indent });
                }
            }
            w if level.case == 0 && ENDS_CONDITION.contains(&w) => {
                level.condition = None;
                level.between = false;
            }
            _ => {}
        }
        i = end;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(sql: &str) -> Vec<(usize, usize)> {
        breaks(sql).into_iter().map(|b| (b.line, b.indent)).collect()
    }

    #[test]
    fn each_further_condition_breaks_under_its_clause() {
        assert_eq!(lines("SELECT a\nFROM t\nWHERE x = 1 AND y = 2 OR z"), [(2, 4), (2, 4)]);
        assert_eq!(lines("SELECT a\nFROM t\nWHERE x = 1\n    AND y = 2"), []);
        assert_eq!(lines("SELECT a\nFROM t\nJOIN u ON u.id = t.id AND u.on"), [(2, 4)]);
        assert_eq!(lines("SELECT a\nFROM t\nWHERE\n    x = 1 AND y = 2"), [(3, 4)]);
    }

    #[test]
    fn a_condition_in_a_query_in_parens_breaks_under_its_own_clause() {
        let sql = "SELECT a\nFROM t\nWHERE EXISTS (\n    SELECT 1\n    FROM u\n    WHERE u.t = t.id AND u.on\n)";
        assert_eq!(lines(sql), [(5, 8)]);
    }

    #[test]
    fn parens_between_case_and_non_conditions_are_left() {
        assert_eq!(lines("SELECT a\nFROM t\nWHERE (x OR y)\n    AND z"), []);
        assert_eq!(lines("SELECT a\nFROM t\nWHERE x BETWEEN 1 AND 2"), []);
        assert_eq!(lines("SELECT a\nFROM t\nWHERE x BETWEEN 1 AND 2 AND y"), [(2, 4)]);
        assert_eq!(lines("SELECT a\nFROM t\nWHERE CASE WHEN a AND b THEN 1 END = 1"), []);
        assert_eq!(lines("SELECT\n    a AND b AS both\nFROM t"), []);
        assert_eq!(lines("INSERT INTO t (a)\nVALUES ($1)\nON CONFLICT (a) DO UPDATE\nSET a = x AND y"), []);
    }

    #[test]
    fn words_in_strings_and_comments_are_not_conditions() {
        assert_eq!(lines("SELECT a\nFROM t\nWHERE s = 'a AND b' -- x AND y\n    AND t"), []);
    }
}
