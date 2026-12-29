//! TypeScript: a template literal holds the SQL, and an interpolation is one
//! item whatever it holds. Fix never changes a byte inside `${...}`.

use super::*;

const GOOD_TS: &str = r#"
const rows = await client.query(`
SELECT
    id,
    name
FROM members
WHERE group_id = $1
`, [groupId]);
"#;

#[test]
fn a_template_literal_in_the_convention_passes_and_is_left_alone() {
    assert_eq!(findings(GOOD_TS, Lang::Ts), []);
    assert_eq!(fixed(GOOD_TS, Lang::Ts), GOOD_TS);
}

#[test]
fn a_quoted_query_becomes_a_template_literal() {
    let src = "await pool.query('SELECT id, name FROM t WHERE x = $1')";
    assert_eq!(fixed(src, Lang::Ts), "await pool.query(`\nSELECT\n    id,\n    name\nFROM t\nWHERE x = $1\n`)");
}

#[test]
fn an_interpolation_is_one_item_whatever_it_holds() {
    let src = "await client.query(`\nSELECT\n    ${columns.join(', ')}\nFROM ${table}\nWHERE id = ANY(${ids})\n`);";
    assert_eq!(findings(src, Lang::Ts), []);
}

#[test]
fn two_interpolations_on_a_line_are_two_items() {
    let src = "await client.query(`\nSELECT\n    ${a}, ${b}\nFROM t\n`);";
    assert_eq!(findings(src, Lang::Ts), [(3, ITEMS)]);
}

#[test]
fn an_interpolation_survives_byte_for_byte() {
    let src = "await client.query(`SELECT ${cols.join(', ')}, id FROM ${t} WHERE id = ${ids[0]}`);";
    let want = "await client.query(`\nSELECT\n    ${cols.join(', ')},\n    id\nFROM ${t}\nWHERE id = ${ids[0]}\n`);";
    assert_eq!(fixed(src, Lang::Ts), want);
}

#[test]
fn an_interpolation_holding_quotes_and_keywords_is_opaque() {
    let src = "await db.query(`SELECT id FROM t WHERE ${on ? \"a = 'x, y' AND b\" : 'TRUE'}`);";
    let want = "await db.query(`\nSELECT id\nFROM t\nWHERE ${on ? \"a = 'x, y' AND b\" : 'TRUE'}\n`);";
    assert_eq!(fixed(src, Lang::Ts), want);
}

#[test]
fn a_quoted_typescript_string_with_escapes_is_left_for_a_person() {
    let src = "await client.query('SELECT id FROM t WHERE s = \\'x\\'')";
    assert_eq!(fixed(src, Lang::Ts), src);
    assert_eq!(skipped(src, Lang::Ts), ["quoted string with escape(s) — fix by hand"]);
}

#[test]
fn a_typed_query_call_is_fixed_like_any_other() {
    let src = "const r = await this.db.query<Row>(`SELECT id, name FROM t`);";
    assert_eq!(fixed(src, Lang::Ts), "const r = await this.db.query<Row>(`\nSELECT\n    id,\n    name\nFROM t\n`);");
}
