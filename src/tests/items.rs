//! One item per line: a projection, a RETURNING list, a SET list. A few
//! places may list on one line because a list there is read as one thing:
//! a call's arguments, an IN list, a conflict target, ORDER BY and GROUP BY.

use super::*;

#[test]
fn one_item_per_line_passes() {
    assert_eq!(check_sql("SELECT\n    id,\n    name\nFROM t\nWHERE id = $1"), []);
}

#[test]
fn items_sharing_a_line_are_one_finding_on_that_line() {
    assert_eq!(check_sql("SELECT\n    id, name, created_at\nFROM t"), [(2, ITEMS)]);
    assert_eq!(check_sql("SELECT\n    id,\n    name, kind,\n    at\nFROM t"), [(3, ITEMS)]);
}

#[test]
fn the_keyword_should_not_hold_the_first_of_several_items() {
    assert_eq!(check_sql("SELECT id,\n       name\nFROM t"), [(1, keyword_holds("SELECT"))]);
    assert_eq!(check_sql("SELECT DISTINCT id, name\nFROM t"), [(1, keyword_holds("SELECT DISTINCT"))]);
    assert_eq!(check_sql("DELETE FROM t\nRETURNING id, name"), [(2, keyword_holds("RETURNING"))]);
}

#[test]
fn a_single_item_may_stay_on_the_keywords_line() {
    assert_eq!(check_sql("SELECT count(*)\nFROM t"), []);
    assert_eq!(check_sql("UPDATE t\nSET seen = now()\nWHERE id = $1\nRETURNING id"), []);
}

#[test]
fn several_assignments_on_one_line_are_several_items() {
    assert_eq!(check_sql("UPDATE t\nSET\n    a = $1, b = $2\nWHERE id = $3"), [(3, ITEMS)]);
}

#[test]
fn set_should_not_hold_the_first_of_several_assignments() {
    assert_eq!(check_sql("UPDATE t\nSET a = $1, b = $2\nWHERE id = $3"), [(2, keyword_holds("SET"))]);
    assert_eq!(check_sql("UPDATE t\nSET a = $1,\n    b = $2\nWHERE id = $3"), [(2, keyword_holds("SET"))]);
    assert_eq!(refix_sql("UPDATE t\nSET a = $1,\n    b = $2\nWHERE id = $3"), "UPDATE t\nSET\n    a = $1,\n    b = $2\nWHERE id = $3");
}

#[test]
fn a_calls_arguments_an_in_list_and_a_conflict_target_may_share_a_line() {
    let sql = "SELECT\n    coalesce(a, b, 0) AS total\nFROM t\nWHERE kind IN ('x', 'y')\nON CONFLICT (a, b) DO NOTHING";
    assert_eq!(check_sql(sql), []);
}

#[test]
fn a_window_and_an_array_may_share_a_line() {
    let sql = "SELECT\n    row_number() OVER (PARTITION BY kind, day ORDER BY at) AS n,\n    ARRAY[1, 2] AS xs\nFROM t";
    assert_eq!(check_sql(sql), []);
}

#[test]
fn a_subquery_in_parens_is_not_judged_from_outside() {
    let sql = "SELECT\n    (SELECT max(a), min(a) FROM u) AS m\nFROM t\nWHERE EXISTS (SELECT 1, 2 FROM v)";
    assert_eq!(check_sql(sql), []);
}

#[test]
fn order_by_and_group_by_may_list_on_one_line() {
    assert_eq!(check_sql("SELECT\n    kind\nFROM t\nGROUP BY kind, day\nORDER BY kind, day DESC"), []);
    assert_eq!(check_sql("SELECT\n    kind\nFROM t\ngroup by kind, day\norder by kind"), []);
}

#[test]
fn a_trailing_comma_is_not_a_second_item() {
    assert_eq!(check_sql("SELECT\n    id,\n    name\nFROM t"), []);
}

#[test]
fn a_comment_after_the_comma_is_still_one_item() {
    assert_eq!(check_sql("SELECT\n    id, -- the key, and more\n    name\nFROM t"), []);
}

#[test]
fn keywords_are_found_in_any_case() {
    assert_eq!(check_sql("select id, name\nfrom t"), [(1, keyword_holds("SELECT"))]);
}

#[test]
fn items_split_off_a_clause_go_under_its_keyword() {
    let want = "SELECT v.id\nFROM app.users u,\n    app.teams t\nWHERE u.team_id = t.id";
    assert_eq!(refix_sql("SELECT v.id\nFROM app.users u, app.teams t\nWHERE u.team_id = t.id"), want);
    let want = "DELETE FROM app.sessions s\nUSING app.users u\nWHERE s.user_id = u.id";
    assert_eq!(refix_sql(want), want);
}

#[test]
fn items_split_off_a_line_of_items_keep_its_indent() {
    let want = "SELECT\n    id,\n    name,\n    kind\nFROM t";
    assert_eq!(refix_sql("SELECT\n    id,\n    name, kind\nFROM t"), want);
}
