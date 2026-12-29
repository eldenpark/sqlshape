//! Where SQL is quoted, so its commas, parens and keywords are not syntax:
//! `'strings'`, `E'escape\'d strings'`, `"identifiers"`, `$$dollar$$` or
//! `$tag$dollar$tag$` strings, and `/* block comments */`. A `--` comment
//! ends with its line, so the callers, which scan line by line, stop at it
//! themselves. Every scan in check and fix steps through text with this, and
//! a caller scanning line by line carries it from one line to the next.
//!
//! A doubled quote (`'it''s'`, `"a""b"`) needs no case of its own: it closes
//! and at once reopens.

#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub enum Quote {
    #[default]
    None,
    Single,
    /// `E'...'`, where a backslash escapes the next character.
    Escape,
    Double,
    Block,
    /// The whole tag, `$$` or `$name$`.
    Dollar(String),
}

impl Quote {
    pub fn is_open(&self) -> bool {
        *self != Quote::None
    }

    /// Step over the text at `c[i]`: how many characters belong together (a
    /// dollar tag is several), and whether they are quoted (inside a quote,
    /// or the quote marks themselves). When unquoted, the count is 1.
    pub fn step(&mut self, c: &[char], i: usize) -> (usize, bool) {
        match self {
            Quote::None => match c[i] {
                'E' | 'e' if c.get(i + 1) == Some(&'\'') && (i == 0 || !is_word(c[i - 1])) => {
                    *self = Quote::Escape;
                    (2, true)
                }
                '/' if c.get(i + 1) == Some(&'*') => {
                    *self = Quote::Block;
                    (2, true)
                }
                '\'' => {
                    *self = Quote::Single;
                    (1, true)
                }
                '"' => {
                    *self = Quote::Double;
                    (1, true)
                }
                '$' => match dollar_tag(c, i) {
                    Some(tag) => {
                        let n = tag.chars().count();
                        *self = Quote::Dollar(tag);
                        (n, true)
                    }
                    None => (1, false),
                },
                _ => (1, false),
            },
            Quote::Escape => match c[i] {
                '\\' => (2.min(c.len() - i), true),
                '\'' if c.get(i + 1) == Some(&'\'') => (2, true),
                '\'' => {
                    *self = Quote::None;
                    (1, true)
                }
                _ => (1, true),
            },
            Quote::Block => {
                if c[i] == '*' && c.get(i + 1) == Some(&'/') {
                    *self = Quote::None;
                    (2, true)
                } else {
                    (1, true)
                }
            }
            Quote::Single | Quote::Double => {
                let close = if *self == Quote::Single { '\'' } else { '"' };
                if c[i] == close {
                    *self = Quote::None;
                }
                (1, true)
            }
            Quote::Dollar(tag) => {
                let t: Vec<char> = tag.chars().collect();
                if c[i..].starts_with(&t) {
                    *self = Quote::None;
                    (t.len(), true)
                } else {
                    (1, true)
                }
            }
        }
    }
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// `$$` or `$name$` opening at `c[i]`. A `$` with a digit after it is a
/// parameter (`$1`), and the name cannot start with a digit either.
fn dollar_tag(c: &[char], i: usize) -> Option<String> {
    let mut j = i + 1;
    if c.get(j).is_some_and(|ch| ch.is_ascii_digit()) {
        return None;
    }
    while j < c.len() && (c[j].is_alphanumeric() || c[j] == '_') {
        j += 1;
    }
    (c.get(j) == Some(&'$')).then(|| c[i..=j].iter().collect())
}

/// The unquoted characters of `s`, each with its index, starting in `quote`
/// and leaving `quote` as the text ends. Comments are the caller's to stop at.
pub fn unquoted<'a>(c: &'a [char], quote: &'a mut Quote) -> impl Iterator<Item = usize> + 'a {
    let mut i = 0;
    std::iter::from_fn(move || {
        while i < c.len() {
            let at = i;
            let (n, quoted) = quote.step(c, i);
            i += n;
            if !quoted {
                return Some(at);
            }
        }
        None
    })
}

/// Whether a quoted span runs across a line break: fix's re-indenting would
/// change what it holds.
pub fn spans_lines(s: &str) -> bool {
    let c: Vec<char> = s.chars().collect();
    let (mut quote, mut i) = (Quote::None, 0);
    while i < c.len() {
        if !quote.is_open() && c[i] == '-' && c.get(i + 1) == Some(&'-') {
            while i < c.len() && c[i] != '\n' {
                i += 1;
            }
            continue;
        }
        let (n, quoted) = quote.step(&c, i);
        if quoted && quote.is_open() && c[i..i + n].contains(&'\n') {
            return true;
        }
        i += n;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bare(s: &str) -> String {
        let c: Vec<char> = s.chars().collect();
        let mut q = Quote::None;
        unquoted(&c, &mut q).map(|i| c[i]).collect()
    }

    #[test]
    fn only_unquoted_text_is_left() {
        assert_eq!(bare("a, 'b, c', d"), "a, , d");
        assert_eq!(bare("\"weird, name\", x"), ", x");
        assert_eq!(bare("$$a, b$$ AS s"), " AS s");
        assert_eq!(bare("$fn$ select 'x', $$y$$ $fn$, z"), ", z");
        assert_eq!(bare("'it''s', \"a\"\"b\""), ", ");
    }

    #[test]
    fn a_quote_across_a_line_break_is_found() {
        assert!(spans_lines("SELECT 'a\nb'"));
        assert!(spans_lines("SELECT $$a\nb$$"));
        assert!(!spans_lines("SELECT 'a'\nFROM \"t\"\n-- it's\n"));
    }

    #[test]
    fn block_comments_and_escape_strings_are_quoted() {
        assert_eq!(bare("a /* b, c */, d"), "a , d");
        assert_eq!(bare("E'it\\'s, ok', e'\\\\', x"), ", , x");
        assert_eq!(bare("type'x', name"), "type, name");
    }

    #[test]
    fn a_parameter_is_not_a_dollar_quote() {
        assert_eq!(bare("$1, $2::text[], $12"), "$1, $2::text[], $12");
    }

    #[test]
    fn a_quote_carries_across_lines() {
        let mut q = Quote::None;
        let first: Vec<char> = "SELECT $$a,".chars().collect();
        assert_eq!(unquoted(&first, &mut q).count(), 7);
        assert!(q.is_open());
        let second: Vec<char> = "b$$, c".chars().collect();
        let left: String = unquoted(&second, &mut q).map(|i| second[i]).collect();
        assert_eq!(left, ", c");
    }
}
