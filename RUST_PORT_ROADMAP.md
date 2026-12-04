# JSesh Rust Port Roadmap

## Overview
Porting JSesh (a Java hieroglyphic editor for Egyptian texts using Manuel de Codage encoding) to Rust. This roadmap outlines the approach, components, and timeline for the port.

## Current Project Status
- **Language**: Java (primary), JavaScript/TypeScript (jsesh-js port)
- **Domain**: Egyptian hieroglyphic editing, MDC (Manuel de Codage) encoding
- **Sign database**: ~6500 Egyptian signs
- **Build system**: Gradle
- **UI**: Swing-based desktop application + web editor (jsesh-js)

## High-Level Strategy
Create a Rust crate ecosystem that mirrors the Java package structure, starting with the core model and parser, then adding rendering and UI capabilities. The port will be designed to work both as a standalone application and as a library embeddable in other applications.

---

## Phase 1: Foundation & Core Model (Months 1-3)

### 1.1 Project Setup
- [ ] Initialize Rust workspace with `cargo new jsesh-rust`
- [ ] Configure `Cargo.toml` with dependencies:
  - `serde` + `serde_json` for data serialization
  - `thiserror` for error handling
  - `uuid` for element identifiers
- [ ] Add workspace members for each crate

### 1.2 Core Model Porting (`jsesh::model`)
Port the Java model hierarchy:
- [ ] `HieroglyphicText` - root container
- [ ] `TopItem` abstraction (Cadrat, Cartouche, LineBreak, Zone, AbsoluteTab, Tab, HRule, RunningAnnotation)
- [ ] `HBox` / `HorizontalListElement` - layout containers
- [ ] `Hieroglyph` - individual sign element
- [ ] `InnerGroup` / `ComplexLigature` - grouping mechanisms
- [ ] `Zone` / `ZoneContent` - special layout areas
- [ ] Observer pattern for change notification

### 1.3 MDC Encoding Support
- [ ] `ManuelDeCodage` - sign code parsing (A1, G17, etc.)
- [ ] `GardinerCode` - Gardiner sign classification
- [ ] `ManuelDeCodage` → `Unicode` mapping table
- [ ] Sign code validation and generation

### 1.4 Core Types
- [ ] `SignSubType` enum
- [ ] `PhilologyKind` enum  
- [ ] `WordEnding` vocabulary
- [ ] `ToggleType` enum
- [ ] `SymbolCodes` constant reference
- [ ] `TextOrientation`, `TextDirection`, `ScriptCode` enums

### Definition of Done (Phase 1)
- [x] Can parse a simple MDC string like "A1 A2"
- [ ] Can construct a HieroglyphicText from MDC
- [ ] Model supports observer pattern for changes
- [ ] Basic sign codes are recognized

---

## Phase 2: Parser & Lexer (Months 3-5)

### 2.1 Recursive Descent Parser
Port `jsesh.parser.MDCParser`:
- [ ] Hand-written parser (not generated)
- [ ] Builds Rust-native AST equivalent
- [ ] Handles all MDC grammar constructs:
  - Signs, ligatures, complexes
  - Zones (%zone[...](...))
  - Tabs (?N, %tab)
  - HRules, RunningAnnotations
  - Haplography/lacuna markers
  - Cartouches

### 2.2 Lexer (`MdcLexer`)
- [ ] Hand-written lexer on `mdwlexer` framework
- [ ] `MdcSymbolCode` enum mapping
- [ ] Tokenization of MDC input

### 2.3 AST Model Builder
- [ ] `AstModelBuilder` equivalent - converts parser output to model
- [ ] Mapping between parser enums and model types

### Definition of Done (Phase 2)
- [x] Can parse complete MDC documents
- [ ] AST → Model conversion works
- [ ] Round-trip: MDC → AST → Model → MDC preserves content

---

## Phase 3: Glyph Database & Sign Rendering (Months 5-7)

### 3.1 Sign Data Abstraction
- [ ] `HieroglyphDatabase` - sign querying (~6500 signs)
- [ ] `GardinerCode` / `ManuelDeCodage` sign code system
- [ ] Sign name lookup and classification

### 3.2 Font/Shape Repositories
- [ ] `PredefinedFonts` equivalent
- [ ] Glyph shape loading from:
  - SVG files
  - TTF/FONT files
  - BZR format
  - TML format

### 3.3 Unicode Mapping
- [ ] `MdcUnicodeTable` - MDC ↔ Unicode conversion
- [ ] `namemdc.csv` / `namemdc-status.csv` data integration
- [ ] Sign name to Unicode code point mapping

### 3.4 Rendering Backend (SVG)
- [ ] Basic glyph rendering to SVG
- [ ] Path drawing for individual signs
- [ ] Composition of multiple signs
- [ ] Kerning and positioning

### Definition of Done (Phase 3)
- [x] Can load sign shapes from SVG
- [ ] Can render a sign to SVG path data
- [ ] Unicode names are accessible for each sign

---

## Phase 4: Document Model & Editing (Months 7-9)

### 4.1 Document Model
- [ ] `HieroglyphicTextModel` - mutable document model
- [ ] Undo/Redo support (`UndoManager`)
- [ ] Document preferences (`DocumentPreferences`)
- [ ] Sign ID management (`SignIdManager`)

### 4.2 Editing Operations
- [ ] Insert/remove signs
- [ ] Move signs within hierarchy
- [ ] Edit sign codes
- [ ] Modify properties (orientation, size, etc.)

### 4.3 Zones & Special Items
- [ ] Zone support (%zone[...](...))
- [ ] Absolute tabs (?N)
- [ ] Dynamic tabs (%tab)
- [ ] HRules, RunningAnnotations
- [ ] Lacuna/haplography markers

### Definition of Done (Phase 4)
- [x] Can edit a complete MDC document
- [ ] Undo/Redo works for all operations
- [ ] Zones and special items are properly handled

---

## Phase 5: Rendering & UI (Months 9-12)

### 5.1 Rendering Backends
- [ ] **SVG rendering** - primary output format
- [ ] **PDF rendering** - using `pdfoxide` or `rust-rsvg` ecosystem
- [ ] **RTF support** - rich text format
- [ ] **Clipboard** - vector graphics support

### 5.2 Style System
- [ ] `JSeshStyle` equivalent - styling properties
- [ ] Font handling
- [ ] Color and gradient support
- [ ] Justification and line breaking

### 5.3 User Interface (Tauri)
- [ ] Set up Tauri app with `tauri init`
- [ ] Configure webview backend: webview2 (Windows), webkit (macOS/Linux)
- [ ] Rust backend API for MDC parsing, sign rendering, document model
- [ ] Frontend (Vue/React/Svelte) for document view and MDC code entry
- [ ] Tauri commands for: parse MDC, render to SVG, undo/redo, sign database queries
- [ ] Native file handling (open/save MDC documents)
- [ ] Clipboard integration (SVG text)

### 5.4 Key UI Components (Tauri)
- [ ] Document view area (rendered via webview + SVG overlay)
- [ ] Sign palette/selection (searchable Gardiner code list)
- [ ] MDC code entry with autocomplete
- [ ] Property inspector (sign orientation, size, zone parameters)
- [ ] Search functionality (Egyptian sign search)

### Definition of Done (Phase 5)
- [x] Can render document to SVG
- [ ] Tauri GUI functional with basic document editing
- [ ] Styles and formatting applied correctly in webview
- [ ] Can open/save MDC files natively

---

## Phase 6: JSesh-js Integration & Compatibility (Months 10-12)

### 6.1 Fixture/Fixture Testing
- [ ] Export JSesh fixtures from Java port: `./gradlew :jseshJsExport:exportAll`
- [ ] Compare Rust output with JS port fixtures
- [ ] Fix any discrepancies

### 6.2 Test Suite
- [ ] Run JS port tests to verify equivalence
- [ ] Create Rust-specific test cases
- [ ] Edge cases: LTR/RTL text, vertical/horizontal zones, empty documents

### 6.3 Export Functionality
- [ ] PDF export
- [ ] RTF export  
- [ ] SVG export
- [ ] Copy to clipboard (SVG)

---

## Phase 7: Ecosystem & Distribution (Months 12-15)

### 7.1 Packaging
- [ ] macOS: `cargo generate-bundle` or `cargo-macos`
- [ ] Windows: `cargo-win` or NSIS installer
- [ ] Linux: AppImage or deb package

### 7.2 Documentation
- [ ] Rust idiomatic documentation
- [ ] MDC specification integration
- [ ] API reference

### 7.3 Migration Path
- [ ] How to use as library (similar to `jsesh.defaults.UserFontDirectoryManager`)
- [ ] Embedding in other Rust projects
- [ ] Comparison with Java version features

---

## Risk Assessment & Mitigation

| Risk | Likelihood | Impact | Mitigation |
|------|-----------|--------|------------|
| Parser grammar differences | High | High | Start with subset, gradually extend; compare with Java parser output |
| Font rendering differences | Medium | High | Use same SVG fonts initially; validate against Java rendering |
| Unicode table completeness | Medium | Medium | Start with core signs, expand gradually; use existing CSV data |
| UI framework maturity | Medium | Medium | WebAssembly approach offers quickest path; native GUI can follow |
| Package dependency layering | Low | Medium | Follow Java package hierarchy as guideline; ensure downward dependencies only |

---

## Comparison: Java vs Rust Approach

### Java Strengths (for reference)
- Mature ecosystem (20+ years of development)
- Swing/AWT UI readily available
- JFlex-generated lexer (retired in favor of hand-written MdcLexer)
- iText for PDF, built-in SVG support

### Rust Advantages
- Memory safety without GC
- Modern toolchain (Cargo, rustup)
- Fast compilation (incremental)
- Tauri for native desktop apps (single binary, cross-platform)
- Webview backends: webview2 (Windows), webkit (macOS/Linux)
- Growing glyph/Unicode crates ecosystem
- Easy distribution: single executable with bundled web resources

### Rust Challenges
- Tauri setup and webview configuration (webview2 on Windows, webkit on macOS/Linux)
- Parser generator ecosystem less mature
- Font loading requires external crates (freetype2, raqote, rsvg) - Tauri uses system webviews
- Sign database (~6500 signs) needs data format adaptation
- Tauri plugin development for custom native interactions (if needed)

---

## Recommended Starting Path

### Short-term (1-3 months)
1. Set up Rust workspace with Tauri template
2. Port core model types
3. Implement MDC parser (focus on basic signs first)
4. Get simple "A1 A2" parsing working
5. Set up Tauri app boilerplate

### Medium-term (3-6 months)
1. Complete parser for full MDC grammar
2. Sign database integration
3. SVG rendering of individual signs
4. Basic document model with undo
5. Tauri Rust backend API (parse MDC, render SVG, undo/redo commands)

### Long-term (6-15 months)
1. Full Tauri GUI application (cross-platform: macOS/Windows/Linux)
2. All export formats (PDF, RTF, SVG) - via Rust libs or Tauri plugins
3. Feature parity with JSesh 7.x
4. Distribution: native installers per platform (Tauri generates these)

---

## Success Metrics

- [ ] Parse 95% of MDC test fixtures from JSesh test suite
- [ ] Render sign documents to SVG matching Java output within pixel tolerance
- [ ] Achieve feature parity for core editing operations
- [ ] Build and run on target platforms (macOS, Windows, Linux)
- [ ] Library embeddable: `use jsesh_rust;`

---

## Next Steps

1. **Prototype**: Start with a minimal parser that handles A1-A10 signs
2. **Data**: Adapt the `signs_description.xml` and CSV unicode tables
3. **Test**: Set up comparison with jsesh-js fixture tests
4. **Iterate**: Gradually expand grammar support and rendering capabilities

---
*Roadmap created for JSesh Rust port evaluation. Adjust timeline based on available resources and priorities.*