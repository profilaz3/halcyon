# Halcyon's cosmic-text 0.19.0 patch

This is the published `cosmic-text` 0.19.0 source. The root manifest selects it
through `[patch.crates-io]`.

- Upstream: <https://github.com/pop-os/cosmic-text>, revision
  `c24886c2471e5606587c46090cd25dbbf209186b`.
- Published crate SHA-256: `be17b688510d934ce13f48a2beba700e11583e281e0fda99c22bb256a14eda73`.
- Licenses: MIT OR Apache-2.0, both files kept.
- Copied: `src/`, `README.md` and `Cargo.toml` without its test, example and
  benchmark targets.

The one source change is in `src/font/system.rs`. To pick a font for a text
style, `FontMatchKey::new` opened the file of every installed font whose weight
differs, to see which weights it can take, and did so again for the next style.
`FontSystem` now keeps the answer for each font. See
[ADR 0064](../../docs/adr/0064-settings-opens-sooner.md). Drop this copy once a
release of cosmic-text does the same.
