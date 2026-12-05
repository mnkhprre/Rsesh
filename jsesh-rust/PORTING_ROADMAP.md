# JSesh Java → Rust Porting Roadmap

## Goal
Port JSesh (Java) functionality into the Rust/Tauri port (`jsesh-rust/`) while keeping behavior compatible with JSesh/MDC where practical.

This roadmap is for the **full Java codebase** scope. It is intentionally phased: porting all 710 Java files at once is not safe or realistic.

## Scope (Java source inventory)

### `jsesh` module (582 Java files)
| Package | Java files | Role |
|---|---:|---|
| `defaults` | 5 | User preferences/resources bootstrap |
| `document` | 27 | Document model/metadata/serialization support |
| `glossary` | 8 | Glossary data structures |
| `glyphs` | 59 | Glyph/sign shape loading, sources, database |
| `io` | 20 | Import/export/file formats |
| `mdcreader` | 3 | MDC-to-model bridge (AST → `jsesh.model`) |
| `model` | 107 | Core hieroglyphic text model (foundation) |
| `parser` | 59 | MDC lexer/parser/AST |
| `platform` | 2 | Platform abstractions |
| `render` | 94 | Layout, view, drawing, SVG/PDF/clipboard-oriented rendering |
| `sharedvocabulary` | 8 | Shared enums/constants |
| `signcodes` | 4 | Gardiner/Manuel de Codage code utilities |
| `ui` | 153 | Swing UI/editor components |
| `utils` | 31 | Utilities |

### `jseshAppli` module (128 Java files)
Swing desktop application (menus, actions, dialogs, startup, prefs UI). In Rust/Tauri this maps mostly to Vue UI + Tauri commands, not 1:1 code port.

### Other modules (separate decision)
`jseshGlyphs`, `jseshDoc`, `jseshLabels`, `jseshSearch`, `jseshDemos`, `jseshTests`, etc. Port only as needed by core/editor goals.

## Current status (already present)

### Rust (`jsesh-rust/src/lib.rs`)
- Basic model: `HieroglyphicText`, `TopItem` (hieroglyph/cadrat/cartouche/linebreak/zone), basic glyph structs.
- Basic MDC parser (`parse_mdc`) for simple cases.
- Basic sign database (`SignDatabase` trait + in-memory sample signs).
- Undo/redo (`ChangeObserver`, `DocumentState`, `DocumentOperations`).
- Basic convenience API (add/remove/list/get).

### Tauri (`jsesh-rust/src-tauri`)
- Commands: parse/create/add/remove/sign info/list/undo/redo/render placeholder SVG.
- Native file dialog open/save for `.gly` (plugin-based), with browser fallback.

### Vue/Tauri frontend (`jsesh-rust/src-tauri/src/App.vue`)
- JSesh-like layout (menu/toolbar/palette/editor area).
- Open `.gly` (file picker + drag/drop), render with `@jsesh/core` + `@jsesh/glyphs`.
- Save `.gly` / export SVG/JSON, zoom, shortcuts.
- Sign palette loaded from glyph index (real Gardiner codes).

### Important gap
- Rust model/parser covers only a small subset of JSesh.
- JS renderer is currently the reliable renderer for complex texts; Rust render is placeholder.

## Porting principles
- **Port by dependency order**: model/constants → parser/mdcreader → render → IO/UI.
- **Keep names close to Java** where helpful, but use idiomatic Rust (`enum`, `Result`, ownership).
- **No Java UI 1:1 port**: `jsesh.ui` / `jseshAppli` map to Tauri commands + Vue components.
- **Behavior tests first for core**: MDC parse/render fixtures from JSesh/`jseshJsExport` where possible.
- **Small vertical slices**: each slice should compile (`cargo check`) and have tests.

## Phases

### Phase 0 — Baseline & test harness (prerequisite)
**Outcome:** safe refactor/port workflow.
- [ ] Split `jsesh-rust/src/lib.rs` into modules (`model`, `parser`, `mdcreader`, `signcodes`, `render`, `io`, `undo`).
- [ ] Add Rust unit tests for existing parser/model/undo.
- [ ] Add fixture-based tests using real `.gly` samples (start with `jsesh-texts` examples).
- [ ] Define supported MDC subset and compatibility notes.

### Phase 1 — Core model parity (`jsesh.model` + `sharedvocabulary`)
**Outcome:** Rust model can represent most JSesh documents.
- [ ] Port core enums/constants: `TextOrientation`, `TextDirection`, symbol types, modifiers.
- [ ] Port `Hieroglyph` fully (modifiers, phonetic/grammar/other info, ligature/zone fields as needed).
- [ ] Port `Cadrat` / `HorizontalList` / groups / `InnerGroup` / `ComplexLigature`.
- [ ] Port `TopItem` variants: line breaks, page breaks, tabs (`AbsoluteTab`, `Tab`), `HRule`, `RunningAnnotation`, `Zone`, `Text`/alphabetic text, cartouche variants.
- [ ] Port zone/content structures (nested zones).
- [ ] Port metadata/document settings equivalents (`JSeshInfo`-relevant subset).
- [ ] Add serialization format (stable JSON schema for Tauri frontend).

### Phase 2 — MDC parser parity (`jsesh.parser` + `jsesh.mdcreader` + `signcodes`)
**Outcome:** Rust can parse real `.gly`/MDC used by JSesh.
- [ ] Port lexer tokens/symbols (or compatible hand-written lexer).
- [ ] Port AST nodes (or equivalent typed parse result).
- [ ] Port parser rules: groups, quadrats, cartouches, zones, modifiers, shadings, philology, text, tabs, line/page breaks.
- [ ] Port `mdcreader` AST→model builder.
- [ ] Port `signcodes` (Gardiner/ManuelDeCodage normalization/canonicalization).
- [ ] Handle JSesh header (`++JSesh_Info ...`) in Rust parser path.
- [ ] Tests: parse corpus from `jsesh-texts` and compare against expected structure/round-trip.

### Phase 3 — Model writer / round-trip (`jsesh.writer` equivalent)
**Outcome:** Rust can save `.gly`/MDC reliably.
- [ ] Implement MDC writer (model → MDC).
- [ ] Round-trip tests: parse → write → parse (semantic equivalence).
- [ ] Preserve/emit JSesh header metadata where supported.

### Phase 4 — Rendering/layout (`jsesh.render` subset)
**Outcome:** Rust can render common texts (not only placeholder SVG).
- [ ] Port style/settings (`JSeshStyle` subset).
- [ ] Port layout engine basics (quadrats, groups, ligatures, zones, cartouches).
- [ ] Port view model and SVG drawing.
- [ ] Integrate glyph shapes (`jsesh.glyphs` data / exported glyph-index+shapes).
- [ ] Compare output against JSesh/JS reference for selected fixtures.

### Phase 5 — Glyph/sign infrastructure (`jsesh.glyphs`, `jsesh.signcodes`)
**Outcome:** complete sign handling.
- [ ] Port sign database API and metadata loading.
- [ ] Port glyph provider abstractions and shape loading.
- [ ] Support user glyph directories / embedded signs (later).
- [ ] Full Gardiner/family/category search for palette.

### Phase 6 — Document/IO (`jsesh.document`, `jsesh.io`)
**Outcome:** real file workflows.
- [ ] `.gly` read/write with header/preferences.
- [ ] Import/export: SVG, PNG, PDF (prioritize SVG/PNG first), clipboard-friendly formats.
- [ ] Encoding handling (UTF-8, legacy MacRoman).
- [ ] Recent files, document metadata.

### Phase 7 — Editor behavior (UI parity, not Swing port)
**Outcome:** JSesh-like editing in Tauri/Vue.
- [ ] Caret/selection model.
- [ ] Insert/delete at caret, quadrat/group editing.
- [ ] Sign properties (size/orientation/modifiers/phonetic).
- [ ] Cartouche/zone/line break tools.
- [ ] Copy/paste (MDC + rich formats where possible).
- [ ] Full menus/toolbars/preferences mapped from JSesh actions.

### Phase 8 — Application parity (`jseshAppli` mapping)
**Outcome:** desktop app workflows.
- [ ] File new/open/save/save-as/recent.
- [ ] Preferences.
- [ ] Export dialogs/options.
- [ ] Help/about/i18n.
- [ ] Packaging (Windows/macOS/Linux), glyph resources bundling.

## Suggested execution order (practical)
1. **Phase 0 + Phase 1** (module split + model parity) — foundation.
2. **Phase 2** (parser parity) — unlock real `.gly` corpus.
3. **Phase 3** (writer) — save/round-trip.
4. **Phase 5 subset + Phase 4 subset** — Rust rendering for common cases.
5. **Phase 6/7/8** — product parity.

## Milestones
- **M1:** Rust parses and round-trips simple MDC (`A1-A2-G17`, cartouche, basic zone).
- **M2:** Rust parses representative corpus from `jsesh-texts` without crashing; unsupported constructs reported.
- **M3:** Rust renders common signs/quadrats to SVG comparable to JSesh.
- **M4:** Open/edit/save/export workflows usable in Tauri app.
- **M5:** Broad MdC feature parity for common Egyptological texts.

## Risks / constraints
- **Scope is very large** (710 Java files). Avoid 1:1 mechanical port of Swing/UI classes.
- **MDC has many edge cases**; parser/layout must be fixture-driven.
- **Rendering parity** is hard (ligatures, zones, kerning, line layout).
- **Legacy encoding/files** (`.gly` MacRoman, JSesh headers) need explicit handling.
- **Performance** on large texts (glyph loading, SVG size).

## Definition of done (per ported slice)
- Rust code compiles (`cargo check`/`cargo test`).
- Frontend builds (`npm run build` in `jsesh-rust`).
- Fixture or unit test covers the behavior.
- Unsupported constructs fail with clear errors (no silent corruption).
- UI changes manually smoke-tested (noted in PR/notes; no automated GUI claim).

## Next concrete step (recommended)
Start **Phase 0 + Phase 1**:
- split `jsesh-rust/src/lib.rs` into modules,
- port `jsesh.model` core types first (`TopItem`, `Hieroglyph`, `Cadrat`, `HorizontalListElement`, cartouche/zone/linebreak),
- add tests for parse + model JSON round-trip.
