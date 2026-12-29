//! What sqlshape should do and does not yet. Each is an ignored test with
//! the wanted behaviour, so `cargo test -- --ignored` shows the distance
//! and a fix turns it into an ordinary test.

use super::*;

/// fix breaks only a one-line statement at its clauses; a statement already
/// on several lines keeps its lines, and check does not ask otherwise.
#[test]
#[ignore = "wanted: two clauses sharing a line are split in a multi-line statement too"]
fn clauses_sharing_a_line_are_split_in_a_multi_line_statement() {
    assert_eq!(check_sql("SELECT id FROM t\nWHERE a = 1 AND b = 2"), [(1, ONE_LINE), (2, ONE_LINE)]);
    assert_eq!(refix_sql("SELECT id FROM t\nWHERE a = 1 AND b = 2"), "SELECT id\nFROM t\nWHERE a = 1\n    AND b = 2");
}

/// Tagged templates (`sql\`...\``, as in postgres.js and slonik) are how much
/// TypeScript writes SQL, and are not found yet: only `.query(` is.
#[test]
#[ignore = "wanted: a sql`...` tagged template is SQL"]
fn a_sql_tagged_template_is_found() {
    assert_eq!(messages("const rows = await sql`SELECT id, name FROM t`;", Lang::Ts), [ONE_LINE, keyword_holds("SELECT")]);
}
