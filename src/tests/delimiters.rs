//! The literal around the SQL: a raw string in Rust, a template literal in
//! TypeScript, with each delimiter on a line of its own so the SQL starts
//! flush-left and reads as it would in a .sql file.

use super::*;

const GOOD_RUST: &str = r####"
async fn load(pool: &PgPool, id: Uuid) -> Result<Row> {
    sqlx::query_as::<_, Row>(
        r##"
SELECT
    id,
    name,
    created_at
FROM users
WHERE id = $1
ORDER BY created_at, id
"##,
    )
    .bind(id)
    .fetch_one(pool)
    .await
}
"####;

#[test]
fn a_raw_string_with_delimiters_on_their_own_lines_passes_and_is_left_alone() {
    assert_eq!(findings(GOOD_RUST, Lang::Rust), []);
    assert_eq!(fixed(GOOD_RUST, Lang::Rust), GOOD_RUST);
}

#[test]
fn a_normal_string_should_be_a_raw_string() {
    let src = "sqlx::query(\"\nSELECT\n    id\nFROM t\n\")";
    assert_eq!(findings(src, Lang::Rust), [(1, RAW)]);
    assert_eq!(fixed(src, Lang::Rust), "sqlx::query(r##\"\nSELECT\n    id\nFROM t\n\"##)");
}

#[test]
fn any_number_of_hashes_but_two_is_rewritten_to_two() {
    for hashes in ["", "#", "###"] {
        let src = format!("sqlx::query(r{hashes}\"\nSELECT\n    id\nFROM t\n\"{hashes})");
        assert_eq!(messages(&src, Lang::Rust), [RAW], "r{hashes}\"");
        assert_eq!(fixed(&src, Lang::Rust), "sqlx::query(r##\"\nSELECT\n    id\nFROM t\n\"##)");
    }
}

#[test]
fn sql_on_the_delimiters_lines_is_reported_once_each() {
    let src = "sqlx::query(r##\"SELECT\n    id\nFROM t\"##)";
    assert_eq!(messages(src, Lang::Rust), [OPEN, CLOSE]);
    assert_eq!(fixed(src, Lang::Rust), "sqlx::query(r##\"\nSELECT\n    id\nFROM t\n\"##)");
}

#[test]
fn an_indented_closing_delimiter_is_moved_flush_left() {
    let src = "    sqlx::query(r##\"\nSELECT id\nFROM t\n    \"##)";
    assert_eq!(messages(src, Lang::Rust), [CLOSE]);
    assert_eq!(fixed(src, Lang::Rust), "    sqlx::query(r##\"\nSELECT id\nFROM t\n\"##)");
}

#[test]
fn the_delimiter_advice_names_the_languages_own_delimiter() {
    let src = "await pool.query(`SELECT\n    id\nFROM t`)";
    assert_eq!(messages(src, Lang::Ts), [OPEN_TS, CLOSE_TS]);
}

#[test]
fn a_finding_names_the_line_the_literal_opens_on() {
    let src = "fn a() {}\n\nfn b() {\n    sqlx::query(\"SELECT 1 FROM t\");\n}\n";
    assert_eq!(findings(src, Lang::Rust), [(4, RAW), (4, ONE_LINE)]);
}

#[test]
fn windows_line_endings_count_as_line_breaks() {
    let src = "sqlx::query(r##\"\r\nSELECT\r\n    id\r\nFROM t\r\n\"##)";
    assert_eq!(findings(src, Lang::Rust), []);
    assert_eq!(fixed(src, Lang::Rust), src);
}
