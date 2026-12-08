# Contributing

Contributions are welcome. Before opening a pull request run `scripts/check.sh` (set `FULL=1` for the coverage gate); see [docs/testing.md](docs/testing.md).

- Include a regression test for every bug fix and update the Markdown examples when the public API changes.
- Follow the [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/). Public types implement `Debug`, every public item has a doc comment and fallible operations return `jumbo::Error` instead of panicking.
- No `unwrap`, `expect`, `panic!` or `#[allow]` in library code. Where a lint is wrong for one spot use `#[expect(lint, reason = "...")]`.
- Keep `Cargo.lock` committed so CI is reproducible.
- Keep the wire details exact, and stay anonymous and read-only. Do not add a login, a mutation, the mobile app API, introspection, or any way around a block or bot challenge. Do not add browser-like user agents or Jumbo's own client names.
- This crate is for personal, low-volume use. Do not add features aimed at bulk collection or commercial use.
- `golden/` is shared with the other language ports and must stay byte-identical. Change it only for an intended change and say so in the pull request.
- Never commit real personal data or credentials. Fixtures are public anonymous captures and must not be edited or re-recorded in a pull request.
- Error messages must never contain response bodies, headers, upstream error messages or stack traces.
- Do not add comments beyond doc comments, and no em-dashes in text.
