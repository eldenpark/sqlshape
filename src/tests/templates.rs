//! Rust `format!` templates: a template that reads as a statement, its
//! keywords in capitals, is SQL, and
//! each `{...}` slot is one item whatever the compiler fills it with. Fix never
//! changes a byte inside a slot, nor the arguments after the template.

use super::*;

const GOOD: &str = r###"
let sql = format!(
    r##"
SELECT
    id,
    {columns}
FROM {table}
WHERE team_id = $1
"##
);
"###;

#[test]
fn a_template_in_the_convention_passes_and_is_left_alone() {
    assert_eq!(findings(GOOD, Lang::Rust), []);
    assert_eq!(fixed(GOOD, Lang::Rust), GOOD);
}

#[test]
fn a_one_line_template_is_laid_out_with_its_slots_byte_for_byte() {
    let src = r#"format!("SELECT {a}, id FROM {table} WHERE x = $1 AND y = {y:?}")"#;
    let want = "format!(r##\"\nSELECT\n    {a},\n    id\nFROM {table}\nWHERE x = $1\n    AND y = {y:?}\n\"##)";
    assert_eq!(fixed(src, Lang::Rust), want);
}

#[test]
fn a_slot_is_one_item() {
    let src = "format!(r##\"\nSELECT\n    {columns}\nFROM {table}\n\"##)";
    assert_eq!(findings(src, Lang::Rust), []);
}

#[test]
fn two_slots_on_a_line_are_two_items() {
    let src = "format!(r##\"\nSELECT\n    {a}, {b}\nFROM t\n\"##)";
    assert_eq!(findings(src, Lang::Rust), [(3, ITEMS)]);
}

#[test]
fn positional_and_formatted_slots_are_slots() {
    let src = r#"format!("SELECT {}, {0}, {n:>4} FROM t")"#;
    let want = "format!(r##\"\nSELECT\n    {},\n    {0},\n    {n:>4}\nFROM t\n\"##)";
    assert_eq!(fixed(src, Lang::Rust), want);
}

#[test]
fn doubled_braces_are_text_not_slots() {
    let src = r#"format!("SELECT '{{}}'::jsonb AS empty, {col} FROM t")"#;
    let want = "format!(r##\"\nSELECT\n    '{{}}'::jsonb AS empty,\n    {col}\nFROM t\n\"##)";
    assert_eq!(fixed(src, Lang::Rust), want);
}

#[test]
fn a_slot_holding_whole_lines_keeps_its_own_line() {
    let src = "format!(r##\"\nSELECT u.id\nFROM {users} u\n{joins}\nWHERE u.team_id = $1\n{filter}\n\"##)";
    assert_eq!(findings(src, Lang::Rust), []);
    assert_eq!(fixed(src, Lang::Rust), src);
}

#[test]
fn a_slot_inside_a_quoted_string_survives() {
    let src = r#"format!("SELECT id FROM t WHERE kind = '{kind}' AND n = 1")"#;
    let want = "format!(r##\"\nSELECT id\nFROM t\nWHERE kind = '{kind}'\n    AND n = 1\n\"##)";
    assert_eq!(fixed(src, Lang::Rust), want);
}

#[test]
fn the_arguments_after_the_template_are_left_alone() {
    let src = "format!(\"SELECT a, b FROM {t}\", t = TABLE)";
    let want = "format!(r##\"\nSELECT\n    a,\n    b\nFROM {t}\n\"##, t = TABLE)";
    assert_eq!(fixed(src, Lang::Rust), want);
}

#[test]
fn a_template_that_is_not_a_statement_is_not_judged() {
    for src in [
        r#"format!("/*list[s{shard}]*/{}", sql)"#,
        r#"format!("Select {n} items from the list")"#,
        r#"format!("Select a unit FROM {list}")"#,
        r#"format!("UPDATE failed for {id}: {e}")"#,
        r#"format!("{prefix} AND x = 1, y = 2")"#,
        r#"format!("{cols}, id")"#,
    ] {
        assert_eq!(findings(src, Lang::Rust), [], "{src}");
    }
}
