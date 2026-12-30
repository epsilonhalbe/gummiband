# Coding standards

## Comments say what the signature cannot

Delete a doc or inline comment if the name and type already say it. Examples that add nothing:
`find_habit` "the habit with this id", `insert_x` "stores a new X", `save_x` "replaces the stored X",
`as_uuid` "the underlying UUID", `new(Uuid)` "wraps an id", an error variant read back as a
sentence, a constant's name as a sentence.

Keep a comment only if it states one of:

- an invariant or precondition the type does not enforce
- an ordering or completeness contract
- an atomicity or concurrency need
- a security property
- a side effect
- why something is done the non-obvious way
- what the caller should do next

Also:

- Do not copy glossary definitions into doc comments; name the term and let the reader look it up in `GLOSSARY.md`.
- Do not repeat a constant's value in prose; link the constant.
- When a comment explains a field, first try a better name or type.

## SQL with user input is tested for injection

Every SQL string that takes user input (habit titles, version texts, tracker names, imported JSON
values) has a test for SQL injection. The test passes a hostile value (e.g. `'; DROP TABLE <table>; --`)
against a real SQLCipher database (the contract suite in `core/src/test_support/` runs against it) and
asserts that it is treated as plain data: stored or matched literally, or rejected, with nothing else
changed.

Bound parameters do not exempt a query.

## SQL takes user input only as bound parameters

`format!` may splice constants into a query, never input.

## Import treats the file as hostile

The JSON import (#95) parses a file the user picked, which may be hand-edited or not ours at all.
Validate it in `gummiband-core` before anything is written, reject it whole rather than half-apply it,
and write inside one transaction. Nothing in it is trusted to be consistent (ids, versions per level,
tracker targets, dates).

## Errors do not expose internals to the user

Database, Keystore and import errors are shown as a message written for the user (a translated
`.ftl` text), never as a `Debug` dump, a SQL fragment, a file path or a stored value. Detail goes to
the log, and only through the rules below.

**Exception: a refused import file.** The lead-in is a translated `.ftl` text, but below it come the
problems found, one per line, in English: the JSON path, what was found and what was expected (for
example `habits[0].tracked[3].level: found "plus", expected ...`). The user reads these to fix the
file, or hands them to the assistant that wrote it. The values shown are only the user's own file
content from the failing field, never stored data, a SQL fragment or a file path, and at most 20
lines are shown. A storage failure during import is not covered: it follows the rule above.

## User-facing text is translated

Every string the user sees comes from `t!(lang, "key")` and has a key in every `.ftl` file in
`app/locales/`. No literals in components. `mise run check` fails on a missing key or variable.

## User text is never rendered as raw HTML

No `dangerous_inner_html` with user data (habit titles, whys, versions, imported text). Let Dioxus
escape it. Anything in hand-built markup (SVG charts, the export) escapes user text.

## Secrets and keys are never logged, exported or stored in the clear

This covers the database key, the Keystore-wrapped key material and the release signing secrets
(`KEYSTORE_PASSWORD`, `KEY_PASSWORD`, the keystore). The database key exists unwrapped only in memory.
Statement logging stays off so `PRAGMA key` never reaches a log (see `db::open`). Release secrets stay
encrypted with sops; gitleaks guards the hooks.

## Logged errors carry their input

An error written to the log includes the non-sensitive input that caused it (e.g. the field and the
value that failed to parse in an import), so it can be reproduced. The user's habit content (titles,
whys, versions, check-in values) and anything key-related are not logged; log a count, an id or the
position instead.

## Dependencies are GPL-3.0-or-later compatible

The project is `GPL-3.0-or-later`. A new dependency must be GPL-3-compatible (no GPL-2.0-only); the
cargo-deny gate checks it. A new bundled native library (like SQLCipher and OpenSSL) also ships its
license text in `app/licenses/` and shows under Overview > Licenses.

## `core` stays pure

`gummiband-core` has no IO, no clock and no Dioxus. The app passes today's date in, so the QA clock
offset (`today()` in `app/src/main.rs`) reaches everything. Domain rules live in `core` and are
host-tested; the app crate adapts them to sqlx and the UI.
