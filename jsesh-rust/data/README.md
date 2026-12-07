# Vendored JSesh data

`glyphs-data/` is a snapshot of the data exported by the Java `jseshJsExport`
module. Vendoring it makes the Rust build and the desktop app independent of
the Java/Gradle build.

| Path | Produced by (Java) | Used by |
|---|---|---|
| `glyphs-data/sign-info.json` | `:jseshJsExport:exportSignInfo` | `src/signs.rs` (`include_str!`) |
| `glyphs-data/glyph-index.json` | `:jseshJsExport:exportGlyphData` | `src/glyphs.rs`, `src/render/` |
| `glyphs-data/glyphs/*.json` | `:jseshJsExport:exportGlyphData` | `FileGlyphProvider` (lazy) |
| `glyphs-data/fonts/CharisSIL-R.woff` | `:jseshJsExport:exportGlyphData` | frontend/export |

To refresh the snapshot from the Java sources:

```bash
./gradlew :jseshJsExport:exportGlyphData :jseshJsExport:exportSignInfo
rm -rf jsesh-rust/data/glyphs-data
cp -R jsesh-js/packages/glyphs/data jsesh-rust/data/glyphs-data
```

`jsesh-rust/public/glyphs-data` is a symlink to this directory, so the Vite
build copies the data into `dist/` for the frontend fallback loader.

`assets/jsesh-texts/` is a snapshot of
`jsesh-texts/src/main/assets/jsesh-texts` (the `.gly` corpus used by the
library browser and the tests).
