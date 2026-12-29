//! Which parens hold a list the convention puts one item per line: an
//! INSERT's column list and a single VALUES row. Shared by check and fix, so
//! the two can never disagree about what a list is.
//!
//! - A column list is the `(` straight after `INSERT INTO <table>` (or
//!   `<table> AS <alias>`). Anything else between, such as the `SELECT` of
//!   `INSERT INTO t SELECT coalesce(a, b)`, makes the next paren an ordinary
//!   one: a call, a subquery, an `IN` list.
//! - A row is the `(` straight after `VALUES`. When several rows follow, the
//!   row is the item instead: one row per line, each row's values together,
//!   which keeps an inline table (`FROM (VALUES ('a', 1), ('b', 2))`) a table.
//!
//! - A query is a `(` whose first word is `SELECT` or `WITH` and whose `)`
//!   is on a later line. Inside it the statement's own rules apply again: a
//!   subquery written over several lines is laid out like a statement, and
//!   one kept on a single line stays one item.
//!
//! The statement is classified once, up front, because whether a row is a
//! list depends on what follows its `)`, and whether a paren is a query on
//! where its `)` is.

use crate::quotes::Quote;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Paren {
    Plain,
    Columns,
    Row,
    Query,
}

#[derive(Default)]
pub struct Lists {
    /// The kind of each `(` outside strings and comments, in order.
    kinds: Vec<Paren>,
    next: usize,
    stack: Vec<Paren>,
}

impl Lists {
    pub fn new(sql: &str) -> Self {
        Lists { kinds: classify(sql), ..Lists::default() }
    }

    /// Feed every character outside strings and comments, in order.
    pub fn feed(&mut self, ch: char) {
        match ch {
            '(' => {
                self.stack.push(self.kinds.get(self.next).copied().unwrap_or(Paren::Plain));
                self.next += 1;
            }
            '[' => self.stack.push(Paren::Plain),
            ')' | ']' => {
                self.stack.pop();
            }
            _ => {}
        }
    }

    /// The innermost open paren is a list.
    pub fn in_list(&self) -> bool {
        matches!(self.stack.last(), Some(Paren::Columns | Paren::Row))
    }

    /// The innermost open paren is a query, as `feed` just left it.
    pub fn in_query(&self) -> bool {
        self.stack.last() == Some(&Paren::Query)
    }

    /// Outside every paren, or directly inside a query: where the
    /// statement's own rules apply.
    pub fn at_statement_level(&self) -> bool {
        matches!(self.stack.last(), None | Some(Paren::Query))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Expect {
    #[default]
    Nothing,
    /// Saw INSERT; INTO comes next.
    Into,
    /// Saw INTO or AS; a name comes next.
    Name,
    /// Inside the table's (possibly schema-qualified) name.
    InName,
    /// After the name: `(` opens the column list.
    Columns,
    /// After VALUES or a row's comma: `(` opens a row.
    Row,
    /// A row just closed: `,` means another row follows.
    AfterRow,
}

/// An open paren while classifying: which `kinds` entry it is (none for a
/// `[`), its first token, and whether a line ends inside it.
struct Open {
    kind: Option<usize>,
    first: Option<String>,
    newline: bool,
}

#[derive(Default)]
struct Classifier {
    kinds: Vec<Paren>,
    stack: Vec<Paren>,
    open: Vec<Open>,
    word: String,
    expect: Expect,
    /// The `kinds` indices of the current VALUES's rows.
    rows: Vec<usize>,
}

fn classify(sql: &str) -> Vec<Paren> {
    let mut c = Classifier::default();
    let chars: Vec<char> = sql.chars().collect();
    let (mut i, mut quote) = (0, Quote::None);
    while i < chars.len() {
        let opening = !quote.is_open();
        let (n, quoted) = quote.step(&chars, i);
        if quoted {
            // A quoted token stands in as one character: a name for a
            // "quoted identifier", a space for a comment, else a string.
            if opening {
                c.feed(match quote {
                    Quote::Double => '"',
                    Quote::Block => ' ',
                    _ => '\'',
                });
            }
            i += n;
            continue;
        }
        if chars[i] == '-' && chars.get(i + 1) == Some(&'-') {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        c.feed(chars[i]);
        i += 1;
    }
    c.feed('\n');
    c.end_rows();
    c.kinds
}

impl Classifier {
    fn feed(&mut self, ch: char) {
        let wordy = ch.is_alphanumeric() || ch == '_' || ch == '$';
        match self.expect {
            Expect::Name if wordy || ch == '"' => {
                self.expect = Expect::InName;
                return;
            }
            Expect::InName if wordy || ch == '.' || ch == '"' => return,
            Expect::InName => self.expect = Expect::Columns,
            _ => {}
        }
        if wordy {
            self.word.push(ch);
            return;
        }
        if !self.word.is_empty() {
            self.end_word();
        }
        if ch == '\n' {
            for o in &mut self.open {
                o.newline = true;
            }
        } else if !matches!(ch, ' ' | '\t' | '\r' | '\\')
            && let Some(o) = self.open.last_mut()
            && o.first.is_none()
        {
            o.first = Some(ch.to_string());
        }
        match ch {
            // A Rust line continuation is not SQL.
            ' ' | '\t' | '\r' | '\n' | '\\' => {}
            '(' => {
                let kind = match self.expect {
                    Expect::Columns => Paren::Columns,
                    Expect::Row => {
                        self.rows.push(self.kinds.len());
                        Paren::Row
                    }
                    _ => Paren::Plain,
                };
                self.open.push(Open { kind: Some(self.kinds.len()), first: None, newline: false });
                self.kinds.push(kind);
                self.stack.push(kind);
                // Inside a row, the group goes on; any other paren ends it.
                if kind == Paren::Row {
                    self.expect = Expect::Nothing;
                } else {
                    self.set(Expect::Nothing);
                }
            }
            '[' => {
                self.open.push(Open { kind: None, first: None, newline: false });
                self.stack.push(Paren::Plain);
                self.set(Expect::Nothing);
            }
            ')' | ']' => {
                if let Some(Open { kind: Some(k), first: Some(first), newline: true }) = self.open.pop()
                    && self.kinds[k] == Paren::Plain
                    && (first == "SELECT" || first == "WITH")
                {
                    self.kinds[k] = Paren::Query;
                }
                let closed = self.stack.pop();
                self.set(if closed == Some(Paren::Row) { Expect::AfterRow } else { Expect::Nothing });
            }
            ',' if self.expect == Expect::AfterRow => self.expect = Expect::Row,
            _ => self.set(Expect::Nothing),
        }
    }

    fn end_word(&mut self) {
        let word = std::mem::take(&mut self.word).to_ascii_uppercase();
        if let Some(o) = self.open.last_mut()
            && o.first.is_none()
        {
            o.first = Some(word.clone());
        }
        let next = match (word.as_str(), self.expect) {
            ("INSERT", _) => Expect::Into,
            ("INTO", Expect::Into) => Expect::Name,
            ("AS", Expect::Columns) => Expect::Name,
            ("VALUES", _) => {
                self.end_rows();
                Expect::Row
            }
            _ => Expect::Nothing,
        };
        self.set(next);
    }

    /// Leaving a VALUES's rows behind ends the group.
    fn set(&mut self, next: Expect) {
        if matches!(self.expect, Expect::AfterRow | Expect::Row) && !matches!(next, Expect::Row | Expect::AfterRow) {
            self.end_rows();
        }
        self.expect = next;
    }

    /// Several rows: each is an item on its own line, not a list.
    fn end_rows(&mut self) {
        let rows = std::mem::take(&mut self.rows);
        if rows.len() > 1 {
            for r in rows {
                self.kinds[r] = Paren::Plain;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Paren::*;
    use super::*;

    #[test]
    fn insert_columns_and_a_single_row() {
        assert_eq!(classify("INSERT INTO t (a, b) VALUES ($1, now())"), [Columns, Row, Plain]);
        assert_eq!(classify("insert into app.accounts_2 (a) values ($1)"), [Columns, Row]);
        assert_eq!(classify("INSERT INTO t AS x (a)\nVALUES\n    ($1)"), [Columns, Row]);
        assert_eq!(classify("INSERT INTO \"Odd\" (a) VALUES ($1)"), [Columns, Row]);
        assert_eq!(classify("INSERT INTO t \\\n (a) VALUES ($1)"), [Columns, Row]);
    }

    #[test]
    fn several_rows_are_items_not_lists() {
        assert_eq!(classify("INSERT INTO t (a, b) VALUES ($1, $2), ($3, $4)"), [Columns, Plain, Plain]);
        assert_eq!(classify("SELECT * FROM (VALUES ('a', 1),\n ('b', 2)) v (k, n)"), [Plain, Plain, Plain, Plain]);
        assert_eq!(classify("INSERT INTO t (a) VALUES ($1) ON CONFLICT (a) DO NOTHING"), [Columns, Row, Plain]);
    }

    #[test]
    fn a_paren_that_does_not_follow_at_once_is_plain() {
        assert_eq!(classify("INSERT INTO t SELECT coalesce(a, b) FROM u"), [Plain]);
        assert_eq!(classify("INSERT INTO t DEFAULT VALUES RETURNING (id)"), [Plain]);
        assert_eq!(classify("SELECT count(*) FROM t WHERE x IN (1, 2)"), [Plain, Plain]);
    }

    #[test]
    fn a_select_or_with_over_several_lines_is_a_query() {
        assert_eq!(classify("SELECT a FROM t WHERE x IN (\n    SELECT b FROM u\n)"), [Query]);
        assert_eq!(classify("WITH d AS (\nSELECT a\nFROM t)\nSELECT a FROM d"), [Query]);
        assert_eq!(classify("SELECT (\n    WITH x AS (SELECT 1) SELECT * FROM x\n)"), [Query, Plain]);
    }

    #[test]
    fn a_query_on_one_line_or_a_paren_of_anything_else_is_plain() {
        assert_eq!(classify("SELECT a FROM t WHERE EXISTS (SELECT 1 FROM u)"), [Plain]);
        assert_eq!(classify("SELECT coalesce(\n    a,\n    b\n) FROM t"), [Plain]);
        assert_eq!(classify("SELECT ((\nSELECT 1\n))"), [Plain, Query]);
    }

    #[test]
    fn parens_in_strings_and_comments_are_not_counted() {
        assert_eq!(classify("INSERT INTO t (a) -- (not this)\nVALUES ('(nor this)')"), [Columns, Row]);
    }
}
