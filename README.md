# tlajtolkwawitl

A small, reusable lexer and parser toolkit for Rust, extracted from
[toycomp](https://github.com/romanbott/toycomp).

- `crates/tlajtol` — regex/DFA lexer and LALR(1) parser generator with static tables.
- `crates/tlajtol-json` — JSON parser built on the toolkit (planned).

The name combines `tlajtol` ("word, language") and `kwawitl` ("tree").

## Status

Early extraction. The toy language, type checker and code generator from
`toycomp` are not part of this repository.

The toolkit is std-only and has no external runtime dependencies.

## License

MIT
