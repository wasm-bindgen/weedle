# weedle

weedle is a WebIDL parser. The `ast_types!` macro in `src/macros.rs` declares
each AST node together with its parser, so the grammar lives in the type
definitions across `src/` (`interface.rs`, `dictionary.rs`, `types.rs` and so
on), and `weedle::parse` in `src/lib.rs` produces `Definitions`.

The parsers are this crate's own combinators, the macros of `src/macros.rs`.
They run over a `Cursor` (`src/error.rs`), which carries the furthest failure
met so far, so that a parse fails with the `Failure` of where the input stopped
being WebIDL and what was expected there. `weedle::parse` and `Parse::parse`
make of it an `Error`, which keeps the lines of the source it displays as a
code frame. nom is a private dependency that
only matches the characters of a token, inside `lex!`; no nom type is public.

## Build & Test

```sh
cargo build
cargo test
```

## Conventions

- Grammar changes should follow the WebIDL specification and be covered by
  `test!`/`test_variants!` unit tests in the module that defines the node.
- `tests/webidl.rs` parses real-world IDL in `tests/defs` and asserts
  definition counts; a grammar change that alters those counts needs
  explaining.
- An enum or a struct that reads as a rule of the grammar is named with
  `#[rule("a definition")]`, after its doc comment: where nothing of it is
  found, the error expects the rule and not the first token of its first
  alternative. `tests/error.rs` asserts the offset, the expectation and the
  code frame of the errors of broken input.
- weedle is a published library consumed by wasm-bindgen's WebIDL frontend,
  so changes to public AST types are semver-relevant and worth calling out.
