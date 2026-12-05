# JSesh → Rust + Tauri Port Roadmap

Bu yol haritası, JSesh'in mevcut mimari katmanlarına (`00_Documents/documentation/jsesh-package-dependencies.md`), revize edilmiş masaüstü arayüz tasarımına (`00_Documents/documentation/ui-design.md`) ve TypeScript referans portuna (`jsesh-js/documentation/maintainer-guide.md`) dayanarak Java/Swing tabanlı uygulamanın **Rust + Tauri 2** mimarisine aşamalı geçişini tanımlar.

## Mimari İlkeler

1. **Tek Doğruluk Kaynağı (Single Source of Truth):** Java referans çıktıları ve `jsesh-js` golden fixture testleri (AST, MdC writer, view tree) Rust portunun doğrulama spesifikasyonudur.
2. **Aşağı Yönlü Katmanlama (`jsesh-package-dependencies.md`):**
   - `signcodes` + `shared_vocabulary` (saf yaprak modüller)
   - `mdc::lexer` + `mdc::parser` + `mdc::ast` (`model`'e bağımlı değildir)
   - `model` + `mdcreader` + `writer` + `document` (`.gly` / `.gsh`)
   - `glyphs` (Gardiner şekil & işaret veritabanı)
   - `render` (layout motoru, `%insert`, kerning, SVG / PDF / PNG çıktı)
   - `tauri` komut katmanı (`src-tauri/src/commands.rs`) ↔ WebView arayüzü (`tauri-app/`)
3. **Kademeli Geçiş (Hybrid Bridge):** WebView tarafı halihazırda mevcut `@jsesh/core`, `@jsesh/editor`, `@jsesh/palette` ve `@jsesh/elements` paketlerini kullanır. Rust katmanı olgunlaştıkça her alt sistem (`tauri-bridge.ts` üzerinden) şeffaf şekilde native Rust komutlarına geçirilir.

---

## Faz 1 — Tauri 2 İskeleti, Hibrit IPC Köprüsü ve Masaüstü Arayüzü `[TAMAMLANDI]`

- [x] Kök npm workspace (`package.json`) ve AI Studio / Tauri uyumlu Vite 3000 geliştirme sunucusu
- [x] `src-tauri/` Tauri 2 proje yapısı (`Cargo.toml`, `tauri.conf.json`, `build.rs`, `capabilities/default.json`)
- [x] `.gly` ve `.gsh` dosya uzantısı ilişkilendirme tanımları (`tauri.conf.json`)
- [x] `tauri-bridge.ts`: Native Tauri `invoke` + tarayıcı önizleme fallback soyutlaması
- [x] `ui-design.md` tabanlı masaüstü kabuğu:
  - 8 ana menü (`File · Edit · View · Insert · Format · Group · Window · Help`)
  - `Find Command…` (`Ctrl/Cmd+Shift+K`) komut bulucu
  - Kompakt araç çubuğu (gruplama, kartuş, kırmızı, yön, dikey/yatay, yakınlaştırma)
  - Canlı `<jsesh-editor>` hiyeroglif editörü + çift yönlü ham MdC editörü
  - `<jsesh-palette>` işaret paleti yan paneli
  - `jsesh-texts/` korpus ve `jsesh-templates/` şablon tarayıcısı
  - MdC Token & AST inceleyici paneli

## Faz 2 — Rust MdC Lexer, Parser, Literal AST ve `.gly` Belge Codec'i `[TAMAMLANDI]`

- [x] `src-tauri/src/mdc/symbols.rs`: Tam `MdcSymbolCode` enum'u ve tüm token değer tipleri (`jsesh-js/packages/core/src/parser/symbols.ts` birebir portu)
- [x] `src-tauri/src/mdc/ast.rs`: `serde` ile Java/JS fixture şemasına uyumlu tam Literal AST düğümleri (`AstDocument`, `AstTopItemList`, `AstCadrat`, `AstCartouche`, `AstInsert`, `AstStack`, `AstKerning`, `AstZone`, vb.)
- [x] `src-tauri/src/mdc/lexer.rs`: Çift durumlu (`Initial` / `Properties`) tam MdC tarayıcı (`%zone`, `%quadrat`, `%insert`, `%stack`, `%hkern`/`%vkern`, `%tab`, `%haplography`, `%lacuna`, `^-..-^`, `?-..-?`, `{l...}`, `{{x,y,s}}`, eski/yeni kartuş, filoloji parantezleri, gölgeleme, kırmızı/siyah, alfabetik metin)
- [x] `src-tauri/src/mdc/parser.rs`: Tüm JSesh MdC gramerini kapsayan özyinelemeli iniş (recursive-descent) parser + birim testleri
- [x] `src-tauri/src/mdc/document.rs`: `.gly` başlık (`++JSesh_... +s`) okuyucu ve yazıcı
- [x] `src-tauri/src/commands.rs`: `lex_mdc`, `parse_mdc`, `read_gly_document`, `write_gly_document`, `list_corpus_texts`, `read_corpus_text`, `export_svg_file` Tauri komutları

## Faz 3 — Rust Document Model, MdC Writer ve İşaret Veritabanı (`jsesh-glyphs`) `[TAMAMLANDI]`

- [x] `src-tauri/src/model/mod.rs`: `HieroglyphicText`, `TopItem`, `TopItemState`, `Cadrat` (`without_useless_sub_cadrats`), `HBox`, `Hieroglyph`, `Cartouche`, `Insert`, `Stack`, `Kerning`, `ZoneParameters`, `LineAlignment`
- [x] `src-tauri/src/mdcreader/mod.rs`: `AstModelBuilder` (`parse_mdc_model`, `build_model`) — Literal AST → Document Model dönüşümü
- [x] `src-tauri/src/writer/mod.rs`: `MdCModelWriter` (`to_mdc`) — Model → kanonik JSESH1 MdC serileştirici + gidiş-dönüş (round-trip) testleri
- [x] `src-tauri/src/glyphs/mod.rs`: `GlyphIndexProvider` (`glyph-index.json`, `glyphs/*.json` tembel yükleme, `file_name_for_code`, ligature zones) ve `SignDatabase` (`sign-info.json`, Gardiner aileleri, varyantlar, klavye olasılıkları, arama)
- [x] `src-tauri/src/commands.rs`: `build_mdc_model`, `format_mdc_canonical`, `list_sign_families`, `search_signs`, `get_glyph_shape` Tauri IPC komutları
- [x] Orijinal tam JSesh işaret veri seti (`jseshJsExport` çıktısı): **6.963 orijinal hiyeroglif şekli** (`glyphs/*.json`), `glyph-index.json`, **6.930 işaret tanımı** (`sign-info.json`) ve `CharisSIL-R.woff` yazı tipi `jsesh-js/packages/glyphs/data/` içine aktarıldı

## Faz 4 — Rust Layout Motoru ve Vektör/PDF/RTF Çıktı (`jsesh-render`) `[TAMAMLANDI]`

- [x] `src-tauri/src/render/{view.rs, path.rs, style.rs, glyphs.rs}`: `MDCView`, `Rect`, exact Bezier `path_bounds`, `JSeshStyle`, `.gly` başlık uygulayıcı ve `HieroglyphDrawer`
- [x] `src-tauri/src/render/layout.rs`: `LineLayout`, `ColumnLayout`, `QuadratLayout`, `HBox`, `Cartouche`, `Ligature`, `ComplexLigature`, `AbsoluteGroup`, `Overwrite`, `Stack`, `Insert`, `Philology`, `Zone` (`f64` hassasiyetle)
- [x] `src-tauri/src/render/insert/{shape_mask.rs, view_outline_extractor.rs, insertion_fitter.rs, kerner.rs}` & `kerning_packer.rs`: 64×64 piksel hassasiyetli `ShapeMask`, optik `%insert` çözücü (`InsertionFitter`), 64 bantlı Öklid profilli `Kerner` ve `KerningPacker` (`%hkern` / `%vkern`)
- [x] `src-tauri/src/render/{svg.rs, cartouches.rs, symbols.rs, svg_writer.rs}`: Native Rust SVG üretici (`<defs>`/`<use>`, RTL aynalama, 5 kartuş/serekh/hwt/kale tipi, 14 filoloji ayracı, gri/çapraz tarama gölgeleme, `<jsesh:mdc>` metadata)
- [x] `src-tauri/src/export/{gardiner_unicode.rs, unicode.rs, pdf.rs, png.rs, rtf.rs}`: 1.071 resmi UCD Gardiner eşlemeli Unicode 17 (UAX #57), saf Rust Vektör PDF 1.4, 4×4 supersampled RGBA PNG ve RTF 1.5 (`\pict\pngblip` + UTF-16 vekil çiftli Unicode) dışa aktarım pipeline'ları
- [x] `src-tauri/src/commands.rs`, `tauri-bridge.ts` & `main.ts`: `layout_mdc`, `render_mdc_svg`, `export_unicode`, `export_pdf_*`, `export_png_*`, `export_rtf*` IPC komutları ve masaüstü File/Edit menü entegrasyonu

## Faz 5 — Tam Masaüstü Yetenekleri ve Yerel İşletim Sistemi Entegrasyonu `[TAMAMLANDI]`

- [x] `src-tauri/src/menu.rs`: Native OS menü çubuğu (`tauri::menu`, 8 menü `ui-design.md` uyumlu, `"jsesh-menu-command"` olay yayını) ve pencere bazlı dirty state senkronizasyonu
- [x] Çoklu belge pencereleri (`open_new_window`, `doc-*` capability), dosya değişiklik takibi (`set_window_title_dirty`, dirty indicator) ve son açılanlar (`Open Recent`)
- [x] `src-tauri/src/clipboard.rs`: `arboard` tabanlı yerel OS pano entegrasyonu (MdC, Unicode 17, SVG ve RGBA PNG görüntü panosu)
- [x] `src-tauri/src/search.rs` & `/api/search-corpus`: `jseshSearch` portu — Rayon ile paralel `.gly` korpus/klasör MdC arama, kanonik Gardiner eşleştirme, varyant genişletme ve `?` joker karakterleri
- [x] `src-tauri/src/glossary.rs` & `src-tauri/src/preferences.rs`: `jsesh.glossary` uyumlu UTF-8 `glossary.txt` sözlük yöneticisi ve JSON kullanıcı tercih kalıcılığı

## Faz 6 — Paketleme, İmzalamalar ve Dağıtım `[SIRADAKİ]`

- [ ] macOS (`.dmg` / `.app` Universal), Windows (`.msi` / NSIS), Linux (`.deb` / `.AppImage`) Tauri bundler yapılandırması
- [ ] Otomatik güncelleme (`tauri-plugin-updater`) ve GitHub Actions release akışı
- [ ] `CLAUDE.md` manuel UI test kontrol listesinin her platformda doğrulanması

---

## Yerel Makinede Rust + Tauri Çalıştırma

```bash
# 1. Bağımlılıkları kurun
npm install

# 2. (Opsiyonel) Tam ~6.500 JSesh işaret verisini Java'dan üretin
./gradlew :jseshJsExport:exportAll

# 3. Web önizleme (tarayıcı / AI Studio)
npm run dev

# 4. Native Tauri masaüstü uygulaması (Rust + Cargo kurulu makinede)
npm run tauri:dev

# 5. Rust birim testleri
cargo test --manifest-path src-tauri/Cargo.toml
```
