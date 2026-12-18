# JSesh → Rust + Tauri Port Roadmap

Bu yol haritası, repodaki gerçek kod tabanı taramasına dayanarak JSesh'in **Rust + Tauri 2 + Vue 3** (`jsesh-rust/`) port sürecini tek kaynak olarak tanımlar.

## Mimari İlkeler

1. **Birincil Referans (`jsesh-js/packages/core`):** Java referans çıktılarıyla doğrulanan `jsesh-js/packages/core` (~12.1k satır TypeScript) ve `00_Documents/documentation/jsesh-package-dependencies.md` katman kuralları Rust çekirdeği için doğrudan referanstır.
2. **Aşağı Yönlü Katmanlama:**
   - `parser` (`symbols`, `lexer`, `ast`, `parser`) — `model`'e bağımlı değildir
   - `model` + `mdcreader` + `writer` + `io` (`.gly` başlık, MacRoman/UTF-8, gömülü işaretler)
   - `glyphs` + `signs` (`glyph-index.json`, `glyphs/*.json`, `sign-info.json`)
   - `render` (`MDCView`, layout, `%insert`/`%hkern`/`%vkern`, SVG) + `export` (PNG, PDF, RTF, Unicode 17)
   - `src-tauri` IPC komutları ↔ Vue 3 masaüstü arayüzü (`00_Documents/documentation/ui-design.md`)
3. **Hibrit Geçiş:** Arayüz başlangıçta `@jsesh/core`, `@jsesh/editor` ve `@jsesh/palette` paketleriyle tam çalışır tutulur; her Rust fazı doğrulandıkça ilgili alt sistem kademeli olarak native Rust komutlarına geçirilir.

---

## Faz 0 — Stabilizasyon, Veri Altyapısı ve Temizlik `[TAMAMLANDI]`

- [x] Kök dizindeki çelişkili/tekrarlı dokümanların, kullanılmayan `src-tauri/vite.config.js` ve `src-tauri/index.html` kopyalarının ve `buildSrc/.kotlin` önbelleğinin temizlenmesi
- [x] `jsesh-rust/Cargo.toml` ve `jsesh-rust/src-tauri/Cargo.toml` sürüm/edition hizalaması
- [x] `jsesh-js/packages/glyphs/data/` (`glyph-index.json`, `glyphs/*.json`, `sign-info.json`, `CharisSIL-R.woff`) verilerinin temini ve `jsesh-rust/public/glyphs-data` bağlantısı
- [x] `jsesh-rust/src-tauri/src/App.vue` kırık handler'larının (`addHieroglyph` / `removeHieroglyph`), `configureJSesh` / `<jsesh-editor>` ve glyph provider altyapısının düzeltilmesi
- [x] `jsesh-rust/src-tauri/src/main.rs` içindeki `DocumentState`/Undo state kopukluğunun giderilmesi

## Faz 1 — MdC Lexer, Recursive-Descent Parser ve Literal AST `[TAMAMLANDI]`

- [x] `jsesh-rust/src/parser/` alt modülleri (`symbols.rs`, `lexer.rs`, `ast.rs`, `parser.rs`) — `model` bağımlılığı olmadan
- [x] Çift durumlu (`Initial` / `Properties`) tam MdC tarayıcı (`%zone`, `%quadrat`, `%insert`, `%stack`, `%hkern`/`%vkern`, `%tab`, `%haplography`, `%lacuna`, `<-...->`, `[[...]]`, `{l...}`, `{{x,y,s}}`, `$r`/`$b`, `#...`, `+l...+s`, `**`, `..`, `!`)
- [x] Konum bilgili `MdcSyntaxError` ve `serde` uyumlu Literal AST düğümleri
- [x] `jsesh-texts/` içindeki 197 `.gly` belgesinin tamamında parse testi + `jsesh-js` parser fixture doğrulaması

## Faz 2 — Belge Modeli Paritesi, `mdcreader`, Kanonik Writer ve `.gly` Codec'i `[TAMAMLANDI]`

- [x] `model`: `HieroglyphicText`, `TopItem` + `TopItemState`, `Cadrat`, `HBox`, `Hieroglyph` (tüm modifier/bayrak/gramer alanları), `SubCadrat`, `Ligature`, `ComplexLigature`, `AbsoluteGroup`, `Overwrite`, `Insert`, `Stack`, `Kerning`, `Cartouche` (5 tip + varyantlar + `fill`), `Philology`, `Zone` + `LayoutSettings`, `RunningAnnotation`, `Tab`/`AbsoluteTab`, `HRule`, `LineBreak`/`PageBreak` (aralık/hizalama)
- [x] `mdcreader`: `AstModelBuilder` (AST → Model dönüşümü, gereksiz alt kadrat sadeleştirmesi, `Toggle` state takibi, eski işaret kodu normalizasyonu)
- [x] `writer`: JSESH1 uyumlu `MdCModelWriter` (`to_mdc`, non-crossing `$r`/`$b`/`#b`/`#e` toggle sırası, satır/sayfa sonu, `Superscript`/`Cartouche[fill]`/`HRule`); 197 `.gly` belgesinde yapısal read/write/read kararlılık testi yeşil
- [x] `io`: `++JSesh_... +s` başlık okuyucu/yazıcı, `DocumentPreferences`, UTF-8 + MacRoman/Windows-1252 kod çözme ve gömülü işaret (`embedded-signs`) desteği

## Faz 3 — Gerçek İşaret Veritabanı ve Glyph Sağlayıcı `[TAMAMLANDI]`

- [x] `jsesh-rust/src/signs.rs` içindeki hatalı sabit örnek verinin kaldırılması
- [x] `sign-info.json` tabanlı `SignDatabase` (~6.900 Gardiner işareti, aileler, etiketler, fonetik değerler, varyantlar, açıklamalar)
- [x] `FileGlyphProvider` genişletmesi: `glyph-index.json`, tembel `glyphs/*.json` yükleme + önbellek, gömülü belge işaretleri ve kullanıcı font dizini
- [x] Palet ve işaret arama IPC komutlarının (`search_signs`, `list_sign_families`, `get_sign_info`, `get_glyph_shape`) Rust veritabanına bağlanması

## Faz 4 — Native Rust Layout Motoru, SVG Çizimi ve Dışa Aktarım `[TAMAMLANDI]`

- [x] `f64` hassasiyetli `MDCView`, `Rect`, kesin Bezier `path_bounds`, `JSeshStyle` ve `.gly` başlık uygulayıcı
- [x] Layout motoru (`LineLayout`, `ColumnLayout`, `QuadratLayout`, `HBox`, `Cartouche`, `Ligature`, `ComplexLigature`, `AbsoluteGroup`, `Overwrite`, `Stack`, `Philology`, `Zone`, soft line wrap, `TabLine`)
- [x] Optik yerleşim (`ShapeMask`, `ViewOutlineExtractor`, `InsertionFitter`, `Kerner`, `KerningPacker`)
- [x] Gerçek `<path>` glifleriyle native Rust SVG üreticisi (RTL aynalama, 5 kartuş tipi, filoloji ayraçları, tarama gölgeleme, `RunningAnnotation`)
- [x] Dışa aktarım pipeline'ı: SVG, PNG, PDF, RTF ve Unicode 17 (UAX #57); `jsesh-js` layout fixture testleriyle `1e-3` tolerans doğrulaması

## Faz 5 — Masaüstü Arayüz ve Editör Paritesi (`ui-design.md` Uyumlu) `[TAMAMLANDI]`

- [x] 8 menü yapısı (`File · Edit · View · Insert · Format · Group · Window · Help`), native OS menü çubuğu (`tauri::menu`, dinamik `Open Recent`), sağ tık bağlam menüsü ve `Find Command…` (`Ctrl/Cmd+Shift+K`)
- [x] Kompakt araç çubuğu ve birleştirilmiş diyaloglar (`Export…`, `Document Settings…`, `Document Resources…` + Rotation/Shading/Zone/Edit Group/Haplography-Lacuna/Short Text/Philology Markers Vue modalları)
- [x] Tam WYSIWYG editör akışı (tıklama+sürükleme seçim, 7 giriş modu, `Show Marks`, işaret bayrakları, dikey ortalama, eski ligatürler), tek kaynaklı Undo/Redo, çoklu pencere, asenkron dirty-state kapatma koruması, CLI başlangıç dosyası, son açılanlar, korpus (`jsesh-texts`) ve şablon (`jsesh-templates`) tarayıcısı
- [x] Yerel pano (MdC, Unicode, Unicode 17, SVG, PNG ve kopyalama boyutları), HTML dışa aktarımı, özel glyph klasörü yönlendirmesi, klasör içi MdC arama ve tercih kalıcılığı
- [x] `glossary.txt`: seçili WYSIWYG MdC metnini glossary'ye ekleme, silme ve yazarken öneri olarak kullanma

## Faz 6 — Çapraz Platform Paketleme, CI ve Dağıtım

- [ ] Windows (`.msi`/NSIS), macOS (`.dmg`/Universal `.app`), Linux (`.deb`/`.AppImage`) Tauri 2 paketleme ve `.gly`/`.hie` dosya ilişkilendirmesi
- [ ] GitHub Actions CI (`cargo test`, frontend build, 197 korpus regresyon testi)
- [ ] `CLAUDE.md` manuel UI test kontrol listesinin tüm platformlarda doğrulanması


## Güncel durum (Rust port, `jsesh-rust`)

- Faz 0 `[TAMAMLANDI]`.
- Faz 1 `[TAMAMLANDI]`: tam çift durumlu MdC tarayıcı, konumlu `MdcSyntaxError`, serde Literal AST, 195/197 `.gly`, `jsesh-js` parser-fixture normalize parity, `AstModelBuilder`.
- Faz 2 `[TAMAMLANDI]`: tam non-flatten model (`Cadrat`/`HBox`, `TopItem` genelinde `TopItemState`, `HRule`, `LineBreak`/`PageBreak` aralık+hizalama, `Cartouche` `fill`, `SubCadrat`/`Ligature`/`Overwrite`/`Insert`/`Stack`/`Kerning`/`Philology`...) ve `JSESH1` uyumlu `MdCModelWriter` (`$r`/`$b`/`#b`/`#e` toggle sırası, `Cadrat::without_useless_sub_cadrats`, `Superscript` kaçışları). `read_gly` desteklenen yapıyı ve başlık özelliklerini koruyor; `.gly` corpus'unun tamamı (197 belge) için yapısal read/write/read kararlılık testi yeşil (byte-exact round-trip değildir). `to_mdc_document` JSesh header + MdC body biçimini kullanıyor. `AstModelBuilder::build` quadrat satırlarını, iç içe quadratları ve desteklenen grupları koruyor; `ComplexLigature` `before / central sign / after` yapısıyla modelleniyor; `parse_mdc` flattened giriş noktası olmaya devam ediyor (`build_flat`).
- Faz 3 `[TAMAMLANDI]`: tam `SignInfo` alanları (`family`, `always_displayed`, `values`, `tags`, `variants: Vec<SignVariant>`, `contains`, `description`), `SignDatabase` tam sorgu/sıralama/şekil-listesi desteği (`sign-info.json`, ~6.930 işaret, `load_sample_data` kaldırıldı, `values` + `always_displayed` öncelikli `search_signs`), `FileGlyphProvider` paritesi (`glyph-index.json`, tembel `glyphs/*.json` yükleme + önbellek, `H`/`V` kanonik kod normalizasyonu, ligatürler + ligatür bölgeleri, `evenOdd`, gömülü işaretler ve kullanıcı font dizini), önbellekli Tauri IPC state (`SignDatabaseState`, `GlyphProviderState`, `SignInfoPayload`, `list_signs_for_family`) ve düzeltilmiş `App.vue`/`SignInfoEditor.vue` palet/bilgi entegrasyonu. `signInfoAppli` tag event sözleşmesi ve editable metadata modelinin çekirdeği (`XMLInfoProperty`, `EditableSignInfo`, tag kategorileri/etiketleri, dirty-state, Gardiner sıralaması, model kaynaklı event kimliği ve listener trait'i) Rust'ta. Tauri sign-info editörü XML içe/dışa aktarma, etiket yönetimi ve büyüyebilir tablo/liste ekleme-silme akışlarının yanında expert/user modu, tam sign metadata kopyala-yapıştırı, aranabilir palette'den sign/part/variant sürükle-bırakı ve SVG glyph önizlemesini içeriyor. Editör state'i localStorage'da saklanıyor ve tam snapshot `sync_sign_info_editor_model` IPC'si ile Rust `SignInfoModel`'ine aktarılıyor; `get_sign_info_editor_model` backend snapshot'ını dışarı açıyor.
- Faz 4 `[TAMAMLANDI]`: `f64` hassasiyetli `MDCView`/`Rect`, kesin Bezier `path_bounds` (ve `h`/`v` desteği), `JSeshStyle` ve `.gly` `apply_document_preferences`; tam native layout motoru (`LineLayout`, `ColumnLayout`, `QuadratLayout`, `HBox`, `Cartouche`, `Ligature`, `ComplexLigature`, `AbsoluteGroup`, `Overwrite`, `Stack`, `Philology`, `Zone`, soft line wrap, `TabLine`) ve `layout-cases.json` + 195 korpus `.gly` fixture'larında `1e-3` toleranslı %100 parite; optik yerleşim (`ShapeMask`, `ViewOutlineExtractor`, `fit_insertion`, `Kerner`, `KerningPacker`); `<defs>`/`<use>`, RTL aynalama, 5 kartuş tipi, 14 filoloji sembolü, tarama/gri gölgeleme, `RunningAnnotation`, `HRule`, `Superscript`, `Zone` çerçeve/ayırıcıları ve `data-jsesh-*` işaret öznitelikleriyle native SVG üreticisi; harici crate eklemeden saf Rust SVG / RGBA PNG (4x4 AA rasterizer + uncompressed DEFLATE) / PDF 1.4 (tek ve çok sayfalı) / RTF (`OneLargePicture`, `GroupedCadrats`, `PicturePerCadrat`) / Unicode 17 (UAX #57) / EMF, WMF ve Mac PICT (jvectclipboard'un `EMFGraphics2D`, `WMFGraphics2D`, `MacPictGraphics2D` sınıflarının portu; aynı çizim çağrılarından bayt bayt aynı dosya) dışa aktarım pipeline'ı ve Tauri IPC entegrasyonu (`render_to_svg`, `render_mdc_to_svg`, `export_to_unicode`, `export_to_png_base64`, `export_document_file`).
- JHotDraw `Bezier` fitting portu `jsesh-rust/src/bezier.rs` içinde: point/path node tipleri, köşe bölme, gürültü azaltma, yakın nokta temizliği ve toleranslı cubic curve fitting. Kullanılmayan Java `Bezier.java` kaynağı kaldırıldı. JHotDraw `BezierPath`'ın fitting için gereken düğüm/`move_to`/`line_to`/`curve_to` alt kümesi Rust'a uyarlandı; AWT `Shape` ve GUI bağımlı çizim/selection metotları kapsam dışı.
- JHotDraw `JavaNumberFormatter`'ın sayısal davranışı Rust'ta `jsesh-rust/src/java_number_formatter.rs` içinde: Java sayı türleri, çarpan/birim, aralık doğrulama, null politikası, sabit/bilimsel gösterim ve Java sayı sözdizimi. İç kullanım bulunmayan Java `JavaNumberFormatter.java` kaynağı kaldırıldı; Swing `AbstractFormatterFactory` katmanı taşınmadı.
- `jsesh.sharedvocabulary` enum'ları `jsesh-rust/src/shared_vocabulary.rs` içinde AST ve model tarafından ortak kullanılıyor; MdC kodlama/çözme yardımcıları dahil. Swing/AWT bağımlılığı yok.
- Faz 5 `[TAMAMLANDI]` (kod/birim testleri tamam; canlı UI çalıştırılmadı): 8 menü + dinamik native `Open Recent` (`tauri::menu`), `COMMAND_CATALOG` (`Ctrl/Cmd+Shift+K`), kompakt araç çubuğu (giriş modu seçici, `Line #`, `Center V`), birleştirilmiş `Export…` (PDF/RTF/SVG/HTML/PNG/JPEG/Unicode 17), `Document Settings…`, `Document Resources…`, korpus/şablon/klasör içi MdC arama diyalogları ve 7 dahili Vue modalı (`Rotation`, `Shading`, `Edit Group MdC`, `Zone`, `Haplography/Lacuna`, `Short Text`, `Philology Markers & Arrows`); `JSeshEditor` üzerinde tıklayıp sürükleme seçimi, 7 `InputMode` + `Next Line #`, `Show Line Breaks / Zone Limits / Page Limits`, `\red`/`\l`/`\i` işaret bayrakları, dikey ortalama (`.:...:.`), eski ligatürler (`^^^`/`&&&`); asenkron `plugin-dialog` `confirm()` pencere kapatma koruması, CLI başlangıç dosyası açma, kopyalama boyutları/tercihleri, ok yönü kalıcılığı ve özel `glyphFolder` (`user_dir`) yönlendirmesi bağlandı. **UI çalıştırılmadı**.
- Testler yeşil: `cargo test` (`jsesh-rust` ve `src-tauri`), `npm run build`. Git: harness otomatik commit; kullanıcı commit/push yapmaz.
