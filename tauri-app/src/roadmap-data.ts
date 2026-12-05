export interface RoadmapTask {
  title: string;
  done: boolean;
}

export interface RoadmapPhase {
  id: string;
  phase: string;
  title: string;
  status: "done" | "in_progress" | "next" | "planned";
  summary: string;
  tasks: RoadmapTask[];
}

export const ROADMAP_PHASES: RoadmapPhase[] = [
  {
    id: "phase-1",
    phase: "Faz 1",
    title: "Tauri 2 İskeleti, Hibrit IPC & Masaüstü Kabuğu",
    status: "done",
    summary: "src-tauri/ crate, port 3000 Vite köprüsü, ui-design.md menü çubuğu ve canlı editör.",
    tasks: [
      { title: "Kök workspace & Tauri 2 yapılandırması (Cargo.toml, tauri.conf.json)", done: true },
      { title: ".gly / .gsh dosya ilişkilendirmeleri ve capabilities/default.json", done: true },
      { title: "tauri-bridge.ts (Native Rust invoke + tarayıcı fallback)", done: true },
      { title: "8 menülü masaüstü kabuğu, Find Command (Ctrl+Shift+K), Palette & Corpus", done: true },
    ],
  },
  {
    id: "phase-2",
    phase: "Faz 2",
    title: "Rust MdC Lexer, Parser, Literal AST & .gly Codec",
    status: "done",
    summary: "jsesh.parser katmanının tamamı çift durumlu lexer ve tam AST ile Rust'a taşındı.",
    tasks: [
      { title: "src-tauri/src/mdc/symbols.rs & ast.rs (serde nodeType uyumlu)", done: true },
      { title: "src-tauri/src/mdc/lexer.rs (Initial/Properties çift durumlu tarayıcı)", done: true },
      { title: "src-tauri/src/mdc/parser.rs (%zone, %insert, %stack, %hkern/%vkern, %tab, **)", done: true },
      { title: "src-tauri/src/mdc/document.rs (.gly ++JSesh_ header okuyucu/yazıcı)", done: true },
    ],
  },
  {
    id: "phase-3",
    phase: "Faz 3",
    title: "Rust Document Model, Writer & İşaret Veritabanı",
    status: "done",
    summary: "HieroglyphicText modeli, MdCModelWriter, GlyphIndexProvider ve SignDatabase tamamlandı.",
    tasks: [
      { title: "src-tauri/src/model/ & mdcreader/ (AstModelBuilder)", done: true },
      { title: "src-tauri/src/writer/ (kanonik JSESH1 MdC serileştirici + testler)", done: true },
      { title: "src-tauri/src/glyphs/ (GlyphIndexProvider & Gardiner SignDatabase)", done: true },
      { title: "Tauri IPC: build_mdc_model, format_mdc_canonical, search_signs, get_glyph_shape", done: true },
    ],
  },
  {
    id: "phase-4",
    phase: "Faz 4",
    title: "Rust Layout Motoru & SVG/PDF/PNG/RTF/Unicode 17",
    status: "done",
    summary: "Optik ShapeMask/KerningPacker yerleşim motoru ve saf Rust SVG, Vektör PDF 1.4, PNG, RTF & Unicode 17 dışa aktarımı tamamlandı.",
    tasks: [
      { title: "src-tauri/src/render/{view,path,style,glyphs,layout}.rs (Line/Column/Quadrat/Zone)", done: true },
      { title: "src-tauri/src/render/insert/ & kerning_packer.rs (ShapeMask, InsertionFitter, Kerner)", done: true },
      { title: "src-tauri/src/render/{svg,cartouches,symbols}.rs + render_mdc_svg IPC", done: true },
      { title: "src-tauri/src/export/{pdf,png,rtf,unicode}.rs (Vektör PDF 1.4, 4×4 PNG, RTF 1.5, UAX #57)", done: true },
    ],
  },
  {
    id: "phase-5",
    phase: "Faz 5",
    title: "Yerel OS Menüleri, Pano, Korpus Arama & Glossary",
    status: "done",
    summary: "Native tauri::menu, çoklu pencere, dirty state, arboard pano, Rayon paralel korpus arama ve glossary.txt tamamlandı.",
    tasks: [
      { title: "src-tauri/src/menu.rs & commands.rs (tauri::menu, open_new_window, dirty state)", done: true },
      { title: "src-tauri/src/clipboard.rs (arboard: MdC, Unicode 17, SVG, RGBA PNG)", done: true },
      { title: "src-tauri/src/search.rs (Rayon paralel jseshSearch + varyant/joker) & /api/search-corpus", done: true },
      { title: "src-tauri/src/glossary.rs & preferences.rs (glossary.txt + kullanıcı tercihleri + Open Recent)", done: true },
    ],
  },
  {
    id: "phase-6",
    phase: "Faz 6",
    title: "Paketleme & Platform Dağıtımı",
    status: "next",
    summary: "macOS .dmg, Windows .msi, Linux .deb/.AppImage ve otomatik güncelleme.",
    tasks: [
      { title: "Tauri bundler & imzalama pipeline'ı", done: false },
      { title: "tauri-plugin-updater & CLAUDE.md platform UI kontrol listesi", done: false },
    ],
  },
];
