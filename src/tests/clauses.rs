//! How fix breaks a one-line statement: each clause on a line of its own,
//! AND and OR indented under the condition they continue, and nothing inside
//! parens or quotes treated as a clause.

use super::*;

#[test]
fn a_query_is_broken_at_its_clauses() {
    let want = "SELECT\n    id,\n    name\nFROM t\nWHERE x = $1\n    AND y = $2\nORDER BY id";
    assert_eq!(fix_sql("SELECT id, name FROM t WHERE x = $1 AND y = $2 ORDER BY id"), want);
}

#[test]
fn a_single_item_stays_on_its_keywords_line() {
    assert_eq!(fix_sql("SELECT id FROM t WHERE id = $1"), "SELECT id\nFROM t\nWHERE id = $1");
}

#[test]
fn every_join_starts_its_own_line() {
    let sql = "SELECT a.id FROM a LEFT JOIN b ON b.a_id = a.id INNER JOIN c ON c.id = b.c_id CROSS JOIN d WHERE b.id IS NULL";
    let want = "SELECT a.id\nFROM a\nLEFT JOIN b ON b.a_id = a.id\nINNER JOIN c ON c.id = b.c_id\nCROSS JOIN d\nWHERE b.id IS NULL";
    assert_eq!(fix_sql(sql), want);
}

#[test]
fn grouping_having_limit_and_offset_each_start_a_line() {
    let sql = "SELECT kind, count(*) FROM t GROUP BY kind HAVING count(*) > 1 ORDER BY kind LIMIT 10 OFFSET $1";
    let want = "SELECT\n    kind,\n    count(*)\nFROM t\nGROUP BY kind\nHAVING count(*) > 1\nORDER BY kind\nLIMIT 10\nOFFSET $1";
    assert_eq!(fix_sql(sql), want);
}

#[test]
fn a_parenthesized_condition_stays_together() {
    let want = "SELECT id\nFROM t\nWHERE x = $1\n    OR (y = $2 AND z = $3)";
    assert_eq!(fix_sql("SELECT id FROM t WHERE x = $1 OR (y = $2 AND z = $3)"), want);
}

#[test]
fn delete_from_stays_together() {
    assert_eq!(fix_sql("DELETE FROM t WHERE id = $1"), "DELETE FROM t\nWHERE id = $1");
    let want = "DELETE FROM t USING u\nWHERE t.u_id = u.id\n    AND u.gone\nRETURNING t.id";
    assert_eq!(fix_sql("DELETE FROM t USING u WHERE t.u_id = u.id AND u.gone RETURNING t.id"), want);
}

#[test]
fn an_update_lists_its_assignments_and_returning_one_per_line() {
    let want = "UPDATE t\nSET\n    a = $1,\n    b = $2\nWHERE id = $3\nRETURNING\n    id,\n    a";
    assert_eq!(fix_sql("UPDATE t SET a = $1, b = $2 WHERE id = $3 RETURNING id, a"), want);
    assert_eq!(fix_sql("UPDATE t SET seen = now() WHERE id = $1"), "UPDATE t\nSET seen = now()\nWHERE id = $1");
}

#[test]
fn a_select_after_a_with_or_a_union_starts_its_own_line() {
    let want = "WITH recent AS (SELECT id FROM t WHERE at > $1)\nSELECT\n    id,\n    kind\nFROM recent\nJOIN u USING (id)";
    assert_eq!(fix_sql("WITH recent AS (SELECT id FROM t WHERE at > $1) SELECT id, kind FROM recent JOIN u USING (id)"), want);
    let want = "SELECT a\nFROM t\nUNION ALL\nSELECT a\nFROM u\nORDER BY a";
    assert_eq!(fix_sql("SELECT a FROM t UNION ALL SELECT a FROM u ORDER BY a"), want);
}

#[test]
fn a_locking_clause_starts_its_own_line() {
    assert_eq!(fix_sql("SELECT a FROM t FOR UPDATE SKIP LOCKED"), "SELECT a\nFROM t\nFOR UPDATE SKIP LOCKED");
    assert_eq!(fix_sql("SELECT a FROM t FOR NO KEY UPDATE"), "SELECT a\nFROM t\nFOR NO KEY UPDATE");
    assert_eq!(fix_sql("SELECT a FROM t FOR SHARE"), "SELECT a\nFROM t\nFOR SHARE");
}

#[test]
fn clause_words_inside_parens_are_not_clauses() {
    let want = "SELECT\n    (SELECT max(x) FROM u WHERE u.t = t.id) AS m,\n    n\nFROM t";
    assert_eq!(fix_sql("SELECT (SELECT max(x) FROM u WHERE u.t = t.id) AS m, n FROM t"), want);
    assert_eq!(fix_sql("SELECT EXISTS (SELECT 1 FROM t WHERE a = $1)"), "SELECT EXISTS (SELECT 1 FROM t WHERE a = $1)");
}

#[test]
fn clause_words_inside_other_words_are_not_clauses() {
    let want = "SELECT\n    fromage,\n    wherever,\n    selected\nFROM t";
    assert_eq!(fix_sql("SELECT fromage, wherever, selected FROM t"), want);
}

#[test]
fn keywords_keep_the_case_they_were_written_in() {
    let want = "select\n    id,\n    name\nfrom t\nwhere x = $1\n    and y = $2";
    assert_eq!(fix_sql("select id, name from t where x = $1 and y = $2"), want);
}

#[test]
fn runs_of_spaces_between_tokens_become_one() {
    assert_eq!(fix_sql("SELECT  id   FROM    t"), "SELECT id\nFROM t");
}

#[test]
fn casts_operators_and_parameters_pass_through() {
    let want = "SELECT\n    data->>'k' AS k,\n    '{a,b}'::text[] AS ys\nFROM t\nWHERE id = ANY($1::uuid[])";
    assert_eq!(fix_sql("SELECT data->>'k' AS k, '{a,b}'::text[] AS ys FROM t WHERE id = ANY($1::uuid[])"), want);
}

#[test]
fn a_case_expression_is_one_item() {
    let want = "SELECT\n    CASE WHEN a > 0 THEN 'pos' ELSE 'neg' END AS sign,\n    b\nFROM t";
    assert_eq!(fix_sql("SELECT CASE WHEN a > 0 THEN 'pos' ELSE 'neg' END AS sign, b FROM t"), want);
}
