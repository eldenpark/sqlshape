//! One condition per line: in a WHERE, HAVING or join ON, each further AND
//! or OR starts a line, indented 4 under the clause.

use super::*;

pub const CONDITIONS: &str = "several conditions on one line; start each AND or OR on its own line";

#[test]
fn conditions_sharing_a_line_are_one_finding() {
    assert_eq!(check_sql("SELECT a\nFROM t\nWHERE x = 1 AND y = 2 OR z"), [(3, CONDITIONS)]);
    let want = "SELECT a\nFROM t\nWHERE x = 1\n    AND y = 2\n    OR z";
    assert_eq!(refix_sql("SELECT a\nFROM t\nWHERE x = 1 AND y = 2 OR z"), want);
}

#[test]
fn one_condition_per_line_passes() {
    assert_eq!(check_sql("SELECT a\nFROM t\nWHERE x = 1\n    AND y = 2\n    OR z"), []);
}

#[test]
fn a_join_and_a_having_hold_conditions_too() {
    let sql = "SELECT a\nFROM t\nJOIN u ON u.id = t.id AND u.live\nGROUP BY a\nHAVING count(*) > 1 AND max(b) < 2";
    assert_eq!(check_sql(sql), [(3, CONDITIONS), (5, CONDITIONS)]);
    let want = "SELECT a\nFROM t\nJOIN u ON u.id = t.id\n    AND u.live\nGROUP BY a\nHAVING count(*) > 1\n    AND max(b) < 2";
    assert_eq!(refix_sql(sql), want);
}

#[test]
fn conditions_in_parens_between_and_case_stay_together() {
    let sql = "SELECT a\nFROM t\nWHERE (x OR y)\n    AND n BETWEEN 1 AND 2\n    AND CASE WHEN a AND b THEN true END";
    assert_eq!(check_sql(sql), []);
}

#[test]
fn an_and_outside_a_condition_is_an_expression() {
    assert_eq!(check_sql("SELECT\n    a AND b AS both\nFROM t"), []);
    let sql = "INSERT INTO t (a)\nVALUES ($1)\nON CONFLICT (a) DO UPDATE\nSET a = t.a AND $1";
    assert_eq!(check_sql(sql), []);
}

#[test]
fn a_condition_continued_on_a_line_of_its_own_keeps_its_indent() {
    let want = "SELECT a\nFROM t\nWHERE\n    x = 1\n    AND y = 2";
    assert_eq!(refix_sql("SELECT a\nFROM t\nWHERE\n    x = 1 AND y = 2"), want);
}
