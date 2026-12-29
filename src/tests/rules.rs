//! Each finding names its rule, and docs/rules.md documents every rule under
//! its name: a rule added, renamed or removed fails here until the doc says
//! the same.

use super::*;
use crate::lint::Rule;

fn rules(sql_literal: &str, lang: Lang) -> Vec<&'static str> {
    lint::check_file(sql_literal, lang).into_iter().map(|f| f.rule.name()).collect()
}

#[test]
fn each_finding_names_its_rule() {
    let cases = [
        ("sqlx::query(\"\nSELECT id\nFROM t\n\")", "raw-literal"),
        ("sqlx::query(r##\"SELECT id FROM t WHERE id = $1\"##)", "one-line"),
        ("sqlx::query(r##\"SELECT id\nFROM t\n\"##)", "opener-line"),
        ("sqlx::query(r##\"\nSELECT id\nFROM t\"##)", "closer-line"),
        ("sqlx::query(r##\"\nUPDATE t\nSET\n    a = $1, b = $2\nWHERE id = $3\n\"##)", "one-item-per-line"),
        ("sqlx::query(r##\"\nSELECT id, email\nFROM t\n\"##)", "keyword-alone"),
        ("sqlx::query(r##\"\nSELECT id\nFROM t\nWHERE a AND b\n\"##)", "one-condition-per-line"),
    ];
    for (src, rule) in cases {
        assert_eq!(rules(src, Lang::Rust), [rule], "{src}");
    }
    assert_eq!(rules("await client.query('SELECT id FROM t');", Lang::Ts), ["raw-literal", "one-line"]);
}

#[test]
fn every_rule_has_a_section_in_the_docs_and_every_section_a_rule() {
    let doc = include_str!("../../docs/rules.md");
    let sections: Vec<&str> = doc.lines().filter_map(|l| l.strip_prefix("## ")).collect();
    let names: Vec<&str> = Rule::ALL.iter().map(|r| r.name()).collect();
    assert_eq!(sections, names, "docs/rules.md's sections, in order, against the rules");
    for name in names {
        assert!(doc.contains(&format!("| [{name}](#{name}) |")), "{name} is missing from the table");
    }
}
