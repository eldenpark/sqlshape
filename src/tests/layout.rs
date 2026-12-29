//! What fix does to a literal's lines, and what it leaves alone: the body
//! comes back flush-left with its inner indent kept, line continuations go,
//! real escapes are left for a person, and the code around a literal never
//! changes.

use super::*;

#[test]
fn an_indented_body_comes_back_flush_left_keeping_its_inner_indent() {
    let src = "    let q = sqlx::query(\n        r##\"\n        SELECT\n            id\n        FROM t\n        \"##,\n    );";
    let want = "    let q = sqlx::query(\n        r##\"\nSELECT\n    id\nFROM t\n\"##,\n    );";
    assert_eq!(fixed(src, Lang::Rust), want);
}

#[test]
fn blank_lines_inside_are_kept_and_those_at_the_ends_dropped() {
    let src = "sqlx::query(r##\"\n\n\nSELECT id\n\nFROM t\n\n\"##)";
    assert_eq!(fixed(src, Lang::Rust), "sqlx::query(r##\"\nSELECT id\n\nFROM t\n\"##)");
}

#[test]
fn line_continuations_are_dropped_with_the_whitespace_after_them() {
    let src = "sqlx::query(\"SELECT id \\\n             FROM t \\\n             WHERE x = $1\")";
    assert_eq!(fixed(src, Lang::Rust), "sqlx::query(r##\"\nSELECT id\nFROM t\nWHERE x = $1\n\"##)");
}

#[test]
fn a_string_with_real_escapes_is_left_for_a_person() {
    let src = "sqlx::query(\"SELECT id FROM t WHERE note = 'line\\none'\")";
    assert_eq!(fixed(src, Lang::Rust), src);
    assert_eq!(skipped(src, Lang::Rust), ["normal string with escape(s) — fix by hand"]);
    let src = "sqlx::query(\"SELECT \\\"Odd\\\" FROM t\")";
    assert_eq!(skipped(src, Lang::Rust), ["normal string with escape(s) — fix by hand"]);
}

#[test]
fn tabs_are_left_as_written() {
    let src = "sqlx::query(r##\"\nSELECT\n\tid,\n\tname\nFROM t\n\"##)";
    assert_eq!(findings(src, Lang::Rust), []);
    assert_eq!(fixed(src, Lang::Rust), src);
}

#[test]
fn only_the_literal_changes_never_the_code_around_it() {
    let src = "let rows = sqlx::query(\"SELECT id FROM t\") // load, then sort\n    .fetch_all(&pool).await?;\n";
    let want = "let rows = sqlx::query(r##\"\nSELECT id\nFROM t\n\"##) // load, then sort\n    .fetch_all(&pool).await?;\n";
    assert_eq!(fixed(src, Lang::Rust), want);
}

#[test]
fn several_literals_in_one_file_are_each_rewritten() {
    let src = "sqlx::query(\"SELECT a FROM t\");\nlet n = 1;\nsqlx::query(\"SELECT b FROM u\");\n";
    let want = "sqlx::query(r##\"\nSELECT a\nFROM t\n\"##);\nlet n = 1;\nsqlx::query(r##\"\nSELECT b\nFROM u\n\"##);\n";
    assert_eq!(fixed(src, Lang::Rust), want);
}

#[test]
fn a_skipped_literal_does_not_stop_the_others() {
    let src = "sqlx::query(\"SELECT a FROM t WHERE s = 'x\\ty'\");\nsqlx::query(\"SELECT b FROM u\");\n";
    let want = "sqlx::query(\"SELECT a FROM t WHERE s = 'x\\ty'\");\nsqlx::query(r##\"\nSELECT b\nFROM u\n\"##);\n";
    assert_eq!(fixed(src, Lang::Rust), want);
    assert_eq!(skipped(src, Lang::Rust).len(), 1);
}

#[test]
fn a_const_is_rewritten_in_place() {
    let src = "const LOAD: &str = \"SELECT id, kind FROM t WHERE x = $1\";\n";
    let want = "const LOAD: &str = r##\"\nSELECT\n    id,\n    kind\nFROM t\nWHERE x = $1\n\"##;\n";
    assert_eq!(fixed(src, Lang::Rust), want);
}

#[test]
fn code_that_is_not_sql_is_never_touched() {
    let src = "let s = \"SELECT a, b FROM t\";\nprintln!(\"{}, {}\", a, b);\n";
    assert_eq!(fixed(src, Lang::Rust), src);
}
