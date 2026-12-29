//! Quoted text is never syntax: a comma in a string, a "quoted identifier" or
//! a $$dollar-quoted$$ body is not a list comma, and a keyword there is not a
//! clause. Check must not flag it and fix must not break it, since breaking
//! it would change the data or the name, not the layout.

use super::*;

#[test]
fn a_comma_in_a_string_is_not_an_item() {
    assert_eq!(check_sql("SELECT\n    'a, b' AS label\nFROM t"), []);
    assert_eq!(check_sql("SELECT\n    'it''s, fine' AS label\nFROM t"), []);
}

#[test]
fn a_comma_in_a_quoted_identifier_is_not_an_item() {
    assert_eq!(check_sql("SELECT\n    \"weird, name\"\nFROM t"), []);
    assert_eq!(refix_sql("SELECT\n    \"weird, name\"\nFROM t"), "SELECT\n    \"weird, name\"\nFROM t");
}

#[test]
fn a_comma_in_a_dollar_quoted_string_is_not_an_item() {
    assert_eq!(check_sql("SELECT\n    $$a, b$$ AS s\nFROM t"), []);
    assert_eq!(check_sql("SELECT\n    $tag$a, 'b', $$c$$$tag$ AS s\nFROM t"), []);
    assert_eq!(refix_sql("SELECT\n    $$a, b$$ AS s\nFROM t"), "SELECT\n    $$a, b$$ AS s\nFROM t");
}

#[test]
fn a_parameter_is_not_a_dollar_quote() {
    assert_eq!(check_sql("SELECT\n    $1, $2\nFROM t"), [(2, ITEMS)]);
}

#[test]
fn a_comma_in_a_comment_is_not_an_item() {
    assert_eq!(check_sql("SELECT\n    id -- one, two, three\nFROM t"), []);
}

#[test]
fn an_apostrophe_in_a_comment_does_not_open_a_string() {
    assert_eq!(check_sql("SELECT\n    a, -- it's the key\n    b, c\nFROM t"), [(3, ITEMS)]);
}

#[test]
fn quoted_text_on_a_one_liner_keeps_its_spaces_and_keywords() {
    let want = "SELECT\n    'from  where' AS s,\n    \"Select, This\"\nFROM t";
    assert_eq!(fix_raw_sql("SELECT 'from  where' AS s, \"Select, This\" FROM t"), want);
}

#[test]
fn a_keyword_in_a_dollar_quoted_string_is_not_a_clause() {
    assert_eq!(fix_raw_sql("SELECT $$ FROM x WHERE y $$ AS s FROM t"), "SELECT $$ FROM x WHERE y $$ AS s\nFROM t");
}

#[test]
fn a_keyword_in_a_trailing_comment_is_not_a_clause() {
    assert_eq!(fix_raw_sql("SELECT a FROM t -- where it came from"), "SELECT a\nFROM t -- where it came from");
}

#[test]
fn a_comma_in_a_block_comment_is_not_an_item() {
    assert_eq!(check_sql("SELECT\n    id /* one, two */\nFROM t"), []);
    assert_eq!(fix_raw_sql("SELECT id /* the key, mostly */ FROM t"), "SELECT id /* the key, mostly */\nFROM t");
}

#[test]
fn an_escaped_quote_in_an_escape_string_does_not_end_it() {
    assert_eq!(check_sql("SELECT\n    E'it\\'s, fine' AS s\nFROM t"), []);
    assert_eq!(check_sql("SELECT\n    type'x, y' AS s\nFROM t"), []);
}

#[test]
fn quoted_text_across_lines_is_left_when_fixing_would_reindent_it() {
    let src = "    sqlx::query(r##\"\n    SELECT 'two\n    lines' AS s\n    FROM t\n    \"##)";
    assert_eq!(skipped(src, Lang::Rust), ["quoted text runs across lines — fix by hand"]);
    assert_eq!(fixed(src, Lang::Rust), src);
}

#[test]
fn quoted_text_across_lines_does_not_stop_a_delimiter_only_fix() {
    let src = "sqlx::query(r#\"\nDO $body$\nBEGIN\n    PERFORM 1;\nEND\n$body$\n\"#)";
    assert_eq!(skipped(src, Lang::Rust), Vec::<&str>::new());
    assert_eq!(fixed(src, Lang::Rust), "sqlx::query(r##\"\nDO $body$\nBEGIN\n    PERFORM 1;\nEND\n$body$\n\"##)");
}
