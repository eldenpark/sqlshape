//! An INSERT's column list and a VALUES row are lists: one item per line,
//! the list opening after its `(` and closing with `)` on a line of its own.
//! In a VALUES with several rows the row is the item instead, one row per
//! line, which keeps an inline table readable as a table.

use super::*;

// ── check ───────────────────────────────────────────────────────────────────

#[test]
fn columns_and_values_sharing_a_line_are_flagged() {
    assert_eq!(check_sql("INSERT INTO t (a, b)\nVALUES ($1, $2)"), [(1, ITEMS), (2, ITEMS)]);
}

#[test]
fn the_conventional_shape_passes() {
    assert_eq!(check_sql("INSERT INTO t (\n    a,\n    b\n)\nVALUES (\n    $1,\n    $2\n)"), []);
}

#[test]
fn a_list_already_one_item_per_line_passes_wherever_its_parens_sit() {
    assert_eq!(check_sql("INSERT INTO t (a,\n    b)\nVALUES ($1,\n    $2)"), []);
}

#[test]
fn a_single_column_and_value_may_stay_inline() {
    assert_eq!(check_sql("INSERT INTO t (a)\nVALUES ($1)"), []);
}

#[test]
fn the_table_may_be_qualified_quoted_or_aliased() {
    assert_eq!(check_sql("INSERT INTO app.accounts_2 (a, b)\nVALUES ($1)"), [(1, ITEMS)]);
    assert_eq!(check_sql("INSERT INTO \"Odd Table\" (a, b)\nVALUES ($1)"), [(1, ITEMS)]);
    assert_eq!(check_sql("INSERT INTO t AS x (a, b)\nVALUES ($1)"), [(1, ITEMS)]);
}

#[test]
fn several_rows_one_per_line_pass() {
    assert_eq!(check_sql("INSERT INTO t (\n    a,\n    b\n)\nVALUES\n    ($1, $2),\n    ($3, $4)"), []);
}

#[test]
fn several_rows_on_one_line_are_flagged() {
    assert_eq!(check_sql("INSERT INTO t (\n    a\n)\nVALUES ($1), ($2)"), [(4, ITEMS)]);
}

#[test]
fn an_inline_table_of_values_keeps_its_rows_whole() {
    let sql = "SELECT\n    k,\n    n\nFROM (VALUES ('a', 1), ('b', 2)) AS v (k, n)";
    assert_eq!(check_sql(sql), []);
}

#[test]
fn the_parens_of_an_insert_select_are_calls_not_lists() {
    let sql = "INSERT INTO t (\n    a,\n    b\n)\nSELECT\n    coalesce(x, 0),\n    greatest(y, z)\nFROM u";
    assert_eq!(check_sql(sql), []);
}

#[test]
fn a_conflict_target_after_the_values_is_not_a_list() {
    let sql = "INSERT INTO t (\n    a\n)\nVALUES (\n    $1\n)\nON CONFLICT (a, b) DO NOTHING";
    assert_eq!(check_sql(sql), []);
}

// ── fix ─────────────────────────────────────────────────────────────────────

#[test]
fn lists_open_after_their_paren_and_close_on_their_own_line() {
    let want = "\
INSERT INTO t (
    a,
    b
)
VALUES (
    $1,
    $2
)
ON CONFLICT (a) DO NOTHING";
    assert_eq!(fix_sql("INSERT INTO t (a, b) VALUES ($1, $2) ON CONFLICT (a) DO NOTHING"), want);
}

#[test]
fn an_indented_insert_keeps_its_indent_for_the_items_and_the_close() {
    let sql = "WITH moved AS (\n    INSERT INTO t (a, b)\n    VALUES ($1, $2)\n    RETURNING id\n)\nSELECT count(*)\nFROM moved";
    let want = "\
WITH moved AS (
    INSERT INTO t (
        a,
        b
    )
    VALUES (
        $1,
        $2
    )
    RETURNING id
)
SELECT count(*)
FROM moved";
    assert_eq!(refix_sql(sql), want);
}

#[test]
fn a_value_that_is_a_call_stays_whole() {
    let want = "INSERT INTO t (\n    a,\n    at\n)\nVALUES (\n    $1,\n    coalesce($2, now())\n)";
    assert_eq!(fix_sql("INSERT INTO t (a, at) VALUES ($1, coalesce($2, now()))"), want);
}

#[test]
fn a_single_column_and_value_stay_inline() {
    assert_eq!(fix_sql("INSERT INTO t (a) VALUES ($1)"), "INSERT INTO t (a)\nVALUES ($1)");
}

#[test]
fn several_rows_go_one_per_line_under_values() {
    let want = "INSERT INTO t (\n    a,\n    b\n)\nVALUES\n    ($1, $2),\n    ($3, $4)";
    assert_eq!(fix_sql("INSERT INTO t (a, b) VALUES ($1, $2), ($3, $4)"), want);
}

#[test]
fn rows_already_one_per_line_are_left_alone() {
    let sql = "INSERT INTO t (\n    a,\n    b\n)\nVALUES ($1, $2),\n    ($3, $4)";
    assert_eq!(refix_sql(sql), sql);
}

#[test]
fn an_insert_select_breaks_before_its_select() {
    let want = "INSERT INTO t (\n    a,\n    b\n)\nSELECT\n    coalesce(x, 0),\n    y\nFROM u";
    assert_eq!(fix_sql("INSERT INTO t (a, b) SELECT coalesce(x, 0), y FROM u"), want);
}

#[test]
fn an_upsert_lists_its_assignments_one_per_line() {
    let want = "\
INSERT INTO t (
    a,
    b
)
VALUES (
    $1,
    $2
)
ON CONFLICT (a) DO UPDATE
SET
    b = EXCLUDED.b,
    at = now()
RETURNING id";
    let sql = "INSERT INTO t (a, b) VALUES ($1, $2) ON CONFLICT (a) DO UPDATE SET b = EXCLUDED.b, at = now() RETURNING id";
    assert_eq!(fix_sql(sql), want);
}

#[test]
fn a_column_list_after_a_line_continuation_is_still_the_column_list() {
    let src = "sqlx::query(\"INSERT INTO t \\\n    (a, b) \\\n    VALUES ($1, $2)\")";
    assert_eq!(messages(src, Lang::Rust), [RAW, OPEN, CLOSE, ITEMS, ITEMS]);
    let want = "sqlx::query(r##\"\nINSERT INTO t (\n    a,\n    b\n)\nVALUES (\n    $1,\n    $2\n)\n\"##)";
    assert_eq!(fixed(src, Lang::Rust), want);
}

#[test]
fn an_items_continuation_line_comes_in_under_the_items() {
    let sql = "INSERT INTO t (a, b,\nc)\nVALUES ($1)";
    assert_eq!(refix_sql(sql), "INSERT INTO t (\n    a,\n    b,\n    c\n)\nVALUES ($1)");
}

#[test]
fn a_list_split_beside_its_paren_is_opened_under_it() {
    let sql = "INSERT INTO pcc.facilities (layr_facility_id,\nname)\nVALUES ($1,\n'a test')\nON CONFLICT (layr_facility_id) DO NOTHING";
    let want = "\
INSERT INTO pcc.facilities (
    layr_facility_id,
    name
)
VALUES (
    $1,
    'a test'
)
ON CONFLICT (layr_facility_id) DO NOTHING";
    assert_eq!(refix_sql(sql), want);
}

#[test]
fn a_comment_after_the_first_item_stays_with_it() {
    let sql = "INSERT INTO t (a, -- the key\nb)\nVALUES ($1)";
    assert_eq!(refix_sql(sql), "INSERT INTO t (\n    a, -- the key\n    b\n)\nVALUES ($1)");
}

#[test]
fn a_list_that_closes_on_its_line_is_not_opened() {
    let sql = "INSERT INTO t (a)\nVALUES ($1)";
    assert_eq!(refix_sql(sql), sql);
}

#[test]
fn a_row_of_one_call_over_two_lines_is_not_opened() {
    let sql = "INSERT INTO t (a)\nVALUES (coalesce($1,\n    $2))";
    assert_eq!(refix_sql(sql), sql);
}
