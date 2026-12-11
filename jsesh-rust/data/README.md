# Vendored JSesh data

`glyphs-data/` is a snapshot of the data exported by the Java `jseshJsExport`
module. Vendoring it makes the Rust build and the desktop app independent of
the Java/Gradle build.

| Path | Produced by | Used by |
|---|---|---|
| `glyphs-data/sign-info.json` | `export-sign-info` (Rust port of the former `:jseshJsExport:exportSignInfo`) | `src/signs.rs` (`include_str!`) |
| `glyphs-data/glyph-index.json` | `export-glyph-data` (Rust port of the former `:jseshJsExport:exportGlyphData`) | `src/glyphs.rs`, `src/render/` |
| `glyphs-data/glyphs/*.json` | `export-glyph-data` | `FileGlyphProvider` (lazy) |
| `glyphs-data/fonts/CharisSIL-R.woff` | `export-glyph-data` | frontend/export |

To regenerate `sign-info.json` from the vendored data (no Java needed):

```bash
cd jsesh-rust
cargo run --release --bin export-sign-info -- data/glyphs-data
```

The binary reads `data/glyphs-data/glyph-index.json` by default, and
`tests/sign_info_export.rs` checks its output against the vendored file byte
for byte.

To refresh the glyph data (index, shapes and font) from the Java sources:

```bash
cd jsesh-rust
cargo run --release --bin export-glyph-data -- data/glyphs-data
cargo run --release --bin export-sign-info -- data/glyphs-data
```

`export-glyph-data` reads the same Java SVG and BZR sources as the former Java
exporter. The result is structurally identical (same keys, order, canonical map
and ligatures), but not guaranteed byte-for-byte: Java normalised the outlines
through AWT `Area`, which the Rust port does not reproduce exactly.

`jsesh-rust/public/glyphs-data` is a symlink to this directory, so the Vite
build copies the data into `dist/` for the frontend fallback loader.

`assets/jsesh-texts/` is the single source of truth for the `.gly` corpus
(the Java `jsesh-texts` module packages this folder). It used to live in
`jsesh-texts/src/main/assets/jsesh-texts`.
