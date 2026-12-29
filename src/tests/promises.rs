//! The three promises fix makes about any input: a second fix changes
//! nothing, check finds nothing in what fix wrote, and only whitespace and
//! delimiters change. `fixed` asserts all three on every input in every file;
//! these tests check that the assertions themselves can fail, and run them
//! over statements shaped like real ones.

use super::*;

#[test]
fn the_fingerprint_ignores_layout() {
    assert_eq!(fingerprint("SELECT a,\n    b\nFROM t"), fingerprint("SELECT a, b FROM t"));
    assert_eq!(fingerprint("SELECT a \\\n FROM t"), fingerprint("SELECT a FROM t"));
}

#[test]
fn the_fingerprint_sees_any_change_to_quoted_text_or_comments() {
    assert_ne!(fingerprint("SELECT 'a  b'"), fingerprint("SELECT 'a b'"));
    assert_ne!(fingerprint("SELECT \"a, b\""), fingerprint("SELECT \"a,\n    b\""));
    assert_ne!(fingerprint("SELECT $$a, b$$"), fingerprint("SELECT $$a,\nb$$"));
    assert_ne!(fingerprint("SELECT a -- where from\n"), fingerprint("SELECT a --\nwhere from\n"));
}

#[test]
fn the_fingerprint_sees_any_change_to_tokens() {
    assert_ne!(fingerprint("count(DISTINCT (a, b))"), fingerprint("count(DISTINCT a, b)"));
    assert_ne!(fingerprint("t AS codes (code text)"), fingerprint("t"));
}

/// Statements shaped like ones in real code, in the shapes people write
/// them before a formatter: one long line, a half-broken body, an indented
/// block. Each goes through `fixed`, which holds the promises.
const REALISTIC: &[(&str, Lang)] = &[
    (
        "sqlx::query_as::<_, Row>(\"SELECT p.id, p.name, s.started_at, coalesce(s.ended_at, now()) AS until \
         FROM app.users p JOIN app.sessions s ON s.user_id = p.id \
         WHERE p.team_id = $1 AND s.started_at < $2 AND (s.ended_at IS NULL OR s.ended_at > $3) \
         ORDER BY s.started_at DESC, p.id LIMIT $4\")",
        Lang::Rust,
    ),
    (
        "        sqlx::query(\n            r#\"\n            WITH due AS (\n                SELECT id, kind FROM tasks WHERE run_at <= now() FOR UPDATE SKIP LOCKED LIMIT 50\n            )\n            UPDATE tasks t SET state = 'running', claimed_at = now() FROM due WHERE t.id = due.id RETURNING t.id, t.kind\n            \"#,\n        )",
        Lang::Rust,
    ),
    (
        "const UPSERT: &str = \"INSERT INTO app.settings AS s (key, value, updated_by) VALUES ($1, $2, $3) \
         ON CONFLICT (key) DO UPDATE SET value = EXCLUDED.value, updated_by = EXCLUDED.updated_by, \
         updated_at = now() WHERE s.value IS DISTINCT FROM EXCLUDED.value RETURNING s.key, (xmax = 0) AS inserted\";",
        Lang::Rust,
    ),
    (
        "sqlx::query(r##\"\nINSERT INTO audit.events (kind, payload) SELECT 'moved', jsonb_build_object('from', $1::text, 'to', $2::text) \
         FROM generate_series(1, $3) AS g (n)\n\"##)",
        Lang::Rust,
    ),
    (
        "sqlx::query(r##\"\nSELECT k, n FROM (VALUES ('a, b', 1), ('c', 2)) AS v (k, n) WHERE \"Odd, Col\" = $$x, y$$\n\"##)",
        Lang::Rust,
    ),
    (
        "const { rows } = await client.query<Row>(`select r.id, r.name, ${extra.join(', ')} from members r \
         left join rooms m on m.id = r.room_id where r.group_id = $1 and r.status = any($2::text[]) order by r.name`, [id, statuses]);",
        Lang::Ts,
    ),
    (
        "await tx.query(\"INSERT INTO t (a, b, c) VALUES ($1, $2, $3), ($4, $5, $6) ON CONFLICT DO NOTHING\");",
        Lang::Ts,
    ),
];

#[test]
fn realistic_statements_keep_the_promises() {
    for (src, lang) in REALISTIC {
        let out = fixed(src, *lang);
        assert_ne!(&out, src, "fix left a realistic statement as it was:\n{src}");
    }
}
