//! What counts as SQL. Only a literal handed straight to a query function,
//! or a const that holds a statement, is judged; everything else in a file is
//! left alone.

use super::*;

#[test]
fn every_query_function_and_a_turbofish_are_found() {
    for call in [
        "query",
        "query_as",
        "query_scalar",
        "query_with",
        "query_as_with",
        "query_scalar_with",
        "query_as::<_, Row>",
        "query_scalar::< _, i64 >",
    ] {
        let src = format!("sqlx::query_placeholder; sqlx::{call}(\"SELECT 1 FROM t\")");
        assert_eq!(messages(&src, Lang::Rust), [RAW, ONE_LINE], "{call}");
    }
}

#[test]
fn a_query_method_on_any_client_is_found() {
    let src = "let rows = client.query(\"SELECT id FROM t WHERE x = $1\", &[&x]).await?;";
    assert_eq!(messages(src, Lang::Rust), [RAW, ONE_LINE]);
}

#[test]
fn a_longer_name_that_ends_or_starts_like_a_query_function_is_not_one() {
    let src = r#"
run_query("SELECT a, b FROM t");
sqlx::query_unchecked("SELECT a, b FROM t");
"#;
    assert_eq!(findings(src, Lang::Rust), []);
}

#[test]
fn query_file_takes_a_path_not_sql() {
    assert_eq!(findings(r#"sqlx::query_file!("queries/load.sql")"#, Lang::Rust), []);
    assert_eq!(findings(r#"sqlx::query_file("queries/load.sql")"#, Lang::Rust), []);
}

#[test]
fn a_variable_or_a_const_passed_to_a_query_is_not_judged_there() {
    let src = r#"
sqlx::query(&sql).fetch_all(pool).await?;
sqlx::query(SQL).fetch_all(pool).await?;
sqlx::query(&statement(source)).fetch_all(pool).await?;
"#;
    assert_eq!(findings(src, Lang::Rust), []);
}

/// The template itself is judged where it is written (see `templates`).
#[test]
fn a_format_template_is_judged_where_it_is_written() {
    let src = r#"sqlx::query(&format!("SELECT {cols}, id FROM t")).fetch_all(pool).await?;"#;
    assert_eq!(messages(src, Lang::Rust), [RAW, ONE_LINE, keyword_holds("SELECT")]);
}

#[test]
fn a_const_holding_a_statement_is_sql_and_one_holding_prose_is_not() {
    let src = r#"
const LOAD: &str = "SELECT id FROM t WHERE x = $1";
static TOUCH: &'static str = "UPDATE t SET seen = now() WHERE id = $1";
const HELP: &str = "Select an option to continue";
const COLUMNS: &str = "id, name, created_at";
const lower_case: &str = "SELECT id FROM t";
"#;
    assert_eq!(findings(src, Lang::Rust), [(2, RAW), (2, ONE_LINE), (3, RAW), (3, ONE_LINE)]);
}

#[test]
fn a_query_method_on_any_receiver_is_found_in_typescript() {
    for receiver in ["pool", "client", "tx", "this.db"] {
        let src = format!("await {receiver}.query(`SELECT id FROM t`)");
        assert_eq!(messages(&src, Lang::Ts), [ONE_LINE], "{receiver}");
    }
    assert_eq!(messages("await pool.query<Row>(`SELECT id FROM t`)", Lang::Ts), [ONE_LINE]);
}

#[test]
fn a_typescript_query_in_quotes_is_still_sql() {
    assert_eq!(messages("await pool.query('SELECT id FROM t WHERE x = $1')", Lang::Ts), [TEMPLATE, ONE_LINE]);
    assert_eq!(messages("await pool.query(\"SELECT id FROM t WHERE x = $1\")", Lang::Ts), [TEMPLATE, ONE_LINE]);
}

#[test]
fn a_typescript_query_method_given_something_other_than_sql_is_not_judged() {
    let src = "search.query('red shoes, size 9');\nindex.query(`hello, world`);\n";
    assert_eq!(findings(src, Lang::Ts), []);
}

#[test]
fn transaction_control_in_typescript_is_a_command_not_a_query() {
    let src = "await client.query('BEGIN');\nawait client.query(\"COMMIT\");\nawait client.query(`ROLLBACK`);\n";
    assert_eq!(findings(src, Lang::Ts), []);
}

#[test]
fn an_empty_literal_is_not_judged_or_touched() {
    assert_eq!(findings("sqlx::query(\"\")", Lang::Rust), []);
    assert_eq!(fixed("sqlx::query(\"\")", Lang::Rust), "sqlx::query(\"\")");
}

#[test]
fn sqlx_checked_macros_are_found() {
    for call in ["query!(", "query_scalar!(", "query_unchecked!(", "query_as!(Row, ", "query_as!(crate::db::Row, "] {
        let src = format!("sqlx::{call}\"SELECT id FROM t WHERE id = $1\", id)");
        assert_eq!(messages(&src, Lang::Rust), [RAW, ONE_LINE], "{call}");
    }
}

#[test]
fn a_checked_macro_is_fixed_in_place() {
    let src = "sqlx::query_as!(Row, \"SELECT id, name FROM t WHERE id = $1\", id)";
    let want = "sqlx::query_as!(Row, r##\"\nSELECT\n    id,\n    name\nFROM t\nWHERE id = $1\n\"##, id)";
    assert_eq!(fixed(src, Lang::Rust), want);
}
