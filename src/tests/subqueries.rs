//! A query in parentheses written over several lines is laid out like a
//! statement: its projection one item per line, its keyword alone, its
//! conditions one per line. One kept on a single line stays one item.

use super::*;

#[test]
fn a_subquery_over_several_lines_lists_one_item_per_line() {
    let sql = "SELECT a\nFROM t\nWHERE x IN (\n    SELECT b, c\n    FROM u\n)";
    assert_eq!(check_sql(sql), [(4, keyword_holds("SELECT"))]);
    let want = "SELECT a\nFROM t\nWHERE x IN (\n    SELECT\n        b,\n        c\n    FROM u\n)";
    assert_eq!(refix_sql(sql), want);
}

#[test]
fn a_cte_body_is_laid_out_like_a_statement() {
    let sql = "WITH due AS (\n    SELECT key, max_in_flight AS was\n    FROM ops.limits\n    WHERE at <= now() AND to IS NOT NULL\n)\nSELECT key\nFROM due";
    let want = "WITH due AS (\n    SELECT\n        key,\n        max_in_flight AS was\n    FROM ops.limits\n    WHERE at <= now()\n        AND to IS NOT NULL\n)\nSELECT key\nFROM due";
    assert_eq!(refix_sql(sql), want);
}

#[test]
fn a_subquery_starting_on_its_parens_line_is_opened() {
    let sql = "SELECT a\nFROM t\nWHERE EXISTS (SELECT 1\n    FROM u\n    WHERE u.t = t.id)";
    let want = "SELECT a\nFROM t\nWHERE EXISTS (\n    SELECT 1\n    FROM u\n    WHERE u.t = t.id\n)";
    assert_eq!(refix_sql(sql), want);
}

#[test]
fn a_subquery_on_one_line_stays_one_item() {
    let sql = "SELECT\n    (SELECT max(a), min(a) FROM u) AS m\nFROM t\nWHERE EXISTS (SELECT 1 FROM v WHERE a AND b)";
    assert_eq!(check_sql(sql), []);
    assert_eq!(refix_sql(sql), sql);
}

#[test]
fn a_calls_arguments_over_several_lines_are_not_a_subquery() {
    let sql = "SELECT\n    coalesce(\n        a, b\n    ) AS c\nFROM t";
    assert_eq!(check_sql(sql), []);
}
