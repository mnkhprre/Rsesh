import "./styles.css";

import { documentPreferencesFromMap, stripJSeshHeader } from "@jsesh/core";
import { configureJSesh } from "@jsesh/elements";
import "@jsesh/editor";
import "@jsesh/palette";
import type { JSeshEditorElement } from "@jsesh/editor";
import type { JSeshPaletteElement } from "@jsesh/palette";

import { ROADMAP_PHASES } from "./roadmap-data.js";
import {
  buildModelBridge,
  copyPngClipboardBridge,
  copySvgClipboardBridge,
  copyTextClipboardBridge,
  copyUnicodeClipboardBridge,
  downloadBinaryFile,
  downloadTextFile,
  exportPdfBridge,
  exportPngBridge,
  exportRtfBridge,
  formatMdcCanonicalBridge,
  getRuntimeInfo,
  glossaryAddBridge,
  glossaryListBridge,
  glossaryRemoveBridge,
  listCorpusTexts,
  listTemplates,
  loadPreferencesBridge,
  openNewWindowBridge,
  parseMdcBridge,
  readCorpusText,
  readTemplateText,
  recordRecentFileBridge,
  renderSvgBridge,
  savePreferencesBridge,
  searchCorpusBridge,
  setWindowTitleDirtyBridge,
  subscribeNativeMenu,
  type GlossaryEntry,
  type RecentFileEntry,
  type UserPreferences,
} from "./tauri-bridge.js";

// Point @jsesh/elements, @jsesh/editor, and @jsesh/palette to the glyph data folder.
configureJSesh({ glyphsUrl: "/glyph-data/" });

const INITIAL_MDC = "i-mn:n-Htp:t*p-!-<-ra-mn:n-xpr->-anx-DA-s-!-nTr-nfr-nb-tA:N17-zA&ra";

interface CommandEntry {
  id: string;
  label: string;
  menuPath: string;
  formerPath?: string;
  shortcut?: string;
  run: () => void;
}

const root = document.getElementById("app")!;

root.innerHTML = `
  <header class="menubar" role="menubar" aria-label="Application menu">
    <div class="app-brand">
      <span class="app-brand-mark">𓏟</span>
      <span>JSesh</span>
    </div>
    <div class="menu-item" data-menu="file">
      <button class="menu-trigger" type="button">File</button>
      <div class="menu-dropdown">
        <button class="menu-action" data-cmd="file.new">New Document <span class="menu-shortcut">Ctrl+N</span></button>
        <button class="menu-action" data-cmd="file.newWindow">New Window <span class="menu-shortcut">Ctrl+Shift+N</span></button>
        <button class="menu-action" data-cmd="file.open">Open .gly File… <span class="menu-shortcut">Ctrl+O</span></button>
        <button class="menu-action" data-cmd="file.templates">New from Template…</button>
        <button class="menu-action" data-cmd="file.corpus">Browse Text Corpus…</button>
        <div id="recent-files-section" hidden>
          <div class="menu-sep"></div>
          <div class="menu-section-label">Open Recent</div>
          <div id="recent-files-list"></div>
        </div>
        <div class="menu-sep"></div>
        <button class="menu-action" data-cmd="file.saveGly">Save as .gly <span class="menu-shortcut">Ctrl+S</span></button>
        <div class="menu-sep"></div>
        <button class="menu-action" data-cmd="file.exportSvg">Export SVG…</button>
        <button class="menu-action" data-cmd="file.exportPdf">Export Vector PDF…</button>
        <button class="menu-action" data-cmd="file.exportPng">Export PNG…</button>
        <button class="menu-action" data-cmd="file.exportRtf">Export RTF…</button>
      </div>
    </div>
    <div class="menu-item" data-menu="edit">
      <button class="menu-trigger" type="button">Edit</button>
      <div class="menu-dropdown">
        <button class="menu-action" data-cmd="edit.undo">Undo <span class="menu-shortcut">Ctrl+Z</span></button>
        <button class="menu-action" data-cmd="edit.redo">Redo <span class="menu-shortcut">Ctrl+Shift+Z</span></button>
        <div class="menu-sep"></div>
        <button class="menu-action" data-cmd="edit.copyMdc">Copy as MdC</button>
        <button class="menu-action" data-cmd="edit.copyUnicode">Copy as Unicode 17 (UAX #57)</button>
        <button class="menu-action" data-cmd="edit.copySvg">Copy as SVG</button>
        <button class="menu-action" data-cmd="edit.copyPng">Copy as PNG Image</button>
        <div class="menu-sep"></div>
        <button class="menu-action" data-cmd="edit.findInCorpus">Find in Corpus… <span class="menu-shortcut">Ctrl+Shift+F</span></button>
        <button class="menu-action" data-cmd="edit.findCommand">Find Command… <span class="menu-shortcut">Ctrl+Shift+K</span></button>
      </div>
    </div>
    <div class="menu-item" data-menu="view">
      <button class="menu-trigger" type="button">View</button>
      <div class="menu-dropdown">
        <button class="menu-action" data-cmd="view.zoomIn">Zoom In <span class="menu-shortcut">Ctrl+=</span></button>
        <button class="menu-action" data-cmd="view.zoomOut">Zoom Out <span class="menu-shortcut">Ctrl+-</span></button>
        <button class="menu-action" data-cmd="view.zoomReset">Actual Size <span class="menu-shortcut">Ctrl+0</span></button>
        <div class="menu-sep"></div>
        <button class="menu-action" data-cmd="view.togglePalette">Toggle Sign Palette</button>
        <button class="menu-action" data-cmd="view.toggleWrap">Toggle Wrap Lines</button>
        <button class="menu-action" data-cmd="view.toggleMarks">Show Kerning &amp; Tab Marks</button>
      </div>
    </div>
    <div class="menu-item" data-menu="insert">
      <button class="menu-trigger" type="button">Insert</button>
      <div class="menu-dropdown">
        <button class="menu-action" data-cmd="insert.cartouche">Cartouche <span class="menu-shortcut">Ctrl+Shift+C</span></button>
        <button class="menu-action" data-cmd="insert.linebreak">New Line (!) <span class="menu-shortcut">Enter</span></button>
        <button class="menu-action" data-cmd="insert.tab">Dynamic Tab (%tab)</button>
        <div class="menu-sep"></div>
        <button class="menu-action" data-cmd="insert.space">Full Space (..)</button>
        <button class="menu-action" data-cmd="insert.halfSpace">Half Space (.)</button>
        <button class="menu-action" data-cmd="insert.shade">Full Shading (//)</button>
      </div>
    </div>
    <div class="menu-item" data-menu="format">
      <button class="menu-trigger" type="button">Format</button>
      <div class="menu-dropdown">
        <button class="menu-action" data-cmd="format.red">Toggle Red Ink ($r)</button>
        <button class="menu-action" data-cmd="format.canonical">Format Canonical MdC</button>
        <div class="menu-sep"></div>
        <button class="menu-action" data-cmd="format.ltr">Direction: Left to Right</button>
        <button class="menu-action" data-cmd="format.rtl">Direction: Right to Left</button>
        <button class="menu-action" data-cmd="format.horizontal">Orientation: Lines</button>
        <button class="menu-action" data-cmd="format.vertical">Orientation: Columns</button>
      </div>
    </div>
    <div class="menu-item" data-menu="group">
      <button class="menu-trigger" type="button">Group</button>
      <div class="menu-dropdown">
        <button class="menu-action" data-cmd="group.stack">Group Vertically (:)</button>
        <button class="menu-action" data-cmd="group.juxtapose">Group Horizontally (*)</button>
        <button class="menu-action" data-cmd="group.ligature">Ligature (&amp;)</button>
        <div class="menu-sep"></div>
        <button class="menu-action" data-cmd="group.addToGlossary">Add Selection to Glossary…</button>
      </div>
    </div>
    <div class="menu-item" data-menu="window">
      <button class="menu-trigger" type="button">Window</button>
      <div class="menu-dropdown">
        <button class="menu-action" data-cmd="window.tabMdc">Show MdC Editor</button>
        <button class="menu-action" data-cmd="window.tabAst">Show Rust/MdC AST Inspector</button>
        <button class="menu-action" data-cmd="window.tabCorpus">Show Corpus &amp; Templates</button>
        <button class="menu-action" data-cmd="window.tabSearch">Show Corpus Search</button>
        <button class="menu-action" data-cmd="window.tabGlossary">Show Glossary</button>
        <button class="menu-action" data-cmd="window.tabRoadmap">Show Rust + Tauri Roadmap</button>
      </div>
    </div>
    <div class="menu-item" data-menu="help">
      <button class="menu-trigger" type="button">Help</button>
      <div class="menu-dropdown">
        <button class="menu-action" data-cmd="window.tabRoadmap">Rust + Tauri Port Roadmap</button>
        <button class="menu-action" data-cmd="help.loadDemo">Load Royal Titulary Demo</button>
      </div>
    </div>

    <div class="menubar-right">
      <button id="open-cmd-palette" class="cmd-trigger" type="button" title="Find Command (Ctrl+Shift+K)">
        Find Command… <span>Ctrl+Shift+K</span>
      </button>
      <span id="runtime-badge" class="runtime-tag">detecting…</span>
    </div>
  </header>

  <section class="toolbar" aria-label="Document toolbar">
    <div class="tb-group">
      <button class="tb-btn" data-cmd="group.stack" title="Stack vertically (:)">Stack :</button>
      <button class="tb-btn" data-cmd="group.juxtapose" title="Place side by side (*)">Side *</button>
      <button class="tb-btn" data-cmd="group.ligature" title="Ligature (&amp;)">Lig &amp;</button>
      <button class="tb-btn" data-cmd="insert.cartouche" title="Wrap selection in cartouche">Cartouche</button>
      <button class="tb-btn red-btn" data-cmd="format.red" title="Paint in red ($r)">Red</button>
      <button class="tb-btn" data-cmd="insert.linebreak" title="New line (!)">New Line</button>
    </div>
    <div class="tb-group">
      <button class="tb-btn" data-cmd="edit.undo" id="btn-undo" title="Undo">Undo</button>
      <button class="tb-btn" data-cmd="edit.redo" id="btn-redo" title="Redo">Redo</button>
    </div>
    <div class="tb-group">
      <label class="tb-label">
        Direction
        <select id="select-direction" class="tb-select">
          <option value="ltr">LTR →</option>
          <option value="rtl">← RTL</option>
        </select>
      </label>
      <label class="tb-label">
        Layout
        <select id="select-orientation" class="tb-select">
          <option value="horizontal">Lines</option>
          <option value="vertical">Columns</option>
        </select>
      </label>
      <label class="tb-label">
        Zoom
        <input id="zoom-slider" type="range" min="24" max="88" value="48" style="width:84px" />
        <span id="zoom-val">48px</span>
      </label>
    </div>
    <span class="tb-spacer"></span>
    <div class="tb-group">
      <button class="tb-btn" data-cmd="format.canonical" title="Normalize to canonical JSESH1 MdC">Format MdC</button>
      <button class="tb-btn" data-cmd="file.saveGly">Save .gly</button>
      <button class="tb-btn" data-cmd="file.exportSvg">SVG</button>
      <button class="tb-btn" data-cmd="file.exportPdf">PDF</button>
      <button class="tb-btn" data-cmd="file.exportPng">PNG</button>
      <button class="tb-btn active" id="btn-toggle-palette" data-cmd="view.togglePalette">Palette</button>
    </div>
  </section>

  <main class="workspace">
    <div class="editor-column">
      <div class="doc-header">
        <div class="doc-title-wrap">
          <span id="dirty-dot" class="dirty-dot" title="Unsaved changes" hidden></span>
          <input id="doc-title" class="doc-title-input" value="Amenhotep &amp; Menkheperre.gly" aria-label="Document title" />
        </div>
        <div class="doc-status-inline">
          <span>Code: <code id="status-code">–</code></span>
          <span>Sep: <code id="status-sep">–</code></span>
          <span id="status-pos">0 / 0</span>
          <span id="status-error" class="error-text" role="alert"></span>
        </div>
      </div>

      <div class="canvas-wrap">
        <div class="canvas-sheet">
          <jsesh-editor id="editor" cadrat-height="48" wrap-lines></jsesh-editor>
        </div>
      </div>

      <section class="bottom-dock" aria-label="Inspector panels">
        <div class="dock-tabs" role="tablist">
          <button class="dock-tab active" data-tab="mdc" role="tab">Manuel de Codage</button>
          <button class="dock-tab" data-tab="ast" role="tab">Rust / MdC AST</button>
          <button class="dock-tab" data-tab="corpus" role="tab">Corpus &amp; Templates</button>
          <button class="dock-tab" data-tab="search" role="tab">Corpus Search</button>
          <button class="dock-tab" data-tab="glossary" role="tab">Glossary</button>
          <button class="dock-tab" data-tab="roadmap" role="tab">Rust + Tauri Roadmap</button>
        </div>
        <div class="dock-body">
          <div class="dock-panel active" data-panel="mdc">
            <textarea id="mdc-input" class="mdc-textarea" spellcheck="false" aria-label="Raw Manuel de Codage source"></textarea>
            <div class="mdc-help-row">
              <span>Type Gardiner codes (<code>A1</code>, <code>G17</code>, <code>F35</code>) or phonetics (<code>nfr</code>, <code>Htp</code>, <code>anx</code>) separated by <code>-</code> <code>:</code> <code>*</code> <code>&amp;</code></span>
              <span id="mdc-parse-status">Valid MdC</span>
            </div>
          </div>
          <div class="dock-panel" data-panel="ast">
            <div class="mdc-help-row">
              <span id="ast-engine-label">AST Engine: —</span>
              <span id="ast-canonical-preview" style="font-family:var(--font-mono);font-size:11px;color:var(--ink-muted);overflow:hidden;text-overflow:ellipsis;white-space:nowrap;max-width:50%"></span>
              <span id="ast-summary">0 top items</span>
            </div>
            <pre id="ast-output" class="ast-pre"></pre>
          </div>
          <div class="dock-panel" data-panel="corpus">
            <div class="corpus-controls">
              <input id="corpus-filter" class="corpus-search" type="search" placeholder="Filter JSesh corpus & templates…" />
              <select id="corpus-source" class="tb-select">
                <option value="templates">Templates (jsesh-templates)</option>
                <option value="corpus">Corpus (jsesh-texts)</option>
              </select>
              <span id="corpus-count" style="color:var(--ink-muted);font-size:12px"></span>
            </div>
            <div id="corpus-grid" class="corpus-grid"></div>
          </div>
          <div class="dock-panel" data-panel="search">
            <div class="search-controls">
              <input id="search-query" class="corpus-search" type="search" placeholder="MdC sign sequence (e.g. i-mn-n, nTr-nfr, G5-?-A1)…" />
              <label class="tb-label">
                <input id="search-variants" type="checkbox" />
                Match variants
              </label>
              <button id="btn-run-search" class="tb-btn active" type="button">Search Corpus</button>
              <span id="search-meta" style="color:var(--ink-muted);font-size:12px"></span>
            </div>
            <div id="search-results" class="search-results-list"></div>
          </div>
          <div class="dock-panel" data-panel="glossary">
            <div class="glossary-controls">
              <input id="glossary-filter" class="corpus-search" type="search" placeholder="Filter glossary key or MdC…" style="max-width:210px" />
              <input id="glossary-key-input" class="corpus-search" type="text" placeholder="Key (e.g. Htpdi)" style="max-width:130px" />
              <input id="glossary-mdc-input" class="corpus-search" type="text" placeholder="MdC snippet (e.g. R4:t*p-di)" style="max-width:220px" />
              <button id="btn-glossary-add" class="tb-btn active" type="button">Add Entry</button>
              <span id="glossary-count" style="color:var(--ink-muted);font-size:12px"></span>
            </div>
            <div id="glossary-list" class="glossary-list"></div>
          </div>
          <div class="dock-panel" data-panel="roadmap">
            <div id="roadmap-grid" class="roadmap-grid"></div>
          </div>
        </div>
      </section>
    </div>

    <aside id="palette-sidebar" class="palette-sidebar" aria-label="Hieroglyphic Sign Palette">
      <div class="sidebar-header">
        <h2>Sign Palette (Gardiner)</h2>
        <button class="tb-btn" data-cmd="view.togglePalette" type="button">Hide</button>
      </div>
      <div class="sidebar-content">
        <jsesh-palette id="palette"></jsesh-palette>
      </div>
    </aside>
  </main>

  <input id="file-open-input" type="file" accept=".gly,.txt" hidden />

  <footer class="status-bar">
    <span id="statusbar-left">JSesh Rust + Tauri Port — Faz 1–5 Tamamlandı (Parser · Model · Glyphs · Optical Layout · SVG/PDF/PNG/RTF/Unicode 17 · OS Menu · Clipboard · Corpus Search · Glossary)</span>
    <span>Orijinal JSesh İşaret Seti: 6.963 Hiyeroglif · 6.930 İşaret Tanımı · CharisSIL</span>
  </footer>

  <div id="cmd-modal-backdrop" class="modal-backdrop" hidden>
    <div class="cmd-modal" role="dialog" aria-label="Find Command">
      <input id="cmd-search" class="cmd-input" type="search" placeholder="Type a command name or legacy JSesh 7 menu path…" />
      <div id="cmd-list" class="cmd-list"></div>
    </div>
  </div>
`;

const editor = document.getElementById("editor") as JSeshEditorElement;
const palette = document.getElementById("palette") as JSeshPaletteElement;
const mdcInput = document.getElementById("mdc-input") as HTMLTextAreaElement;
const docTitle = document.getElementById("doc-title") as HTMLInputElement;
const dirtyDot = document.getElementById("dirty-dot")!;
const fileOpenInput = document.getElementById("file-open-input") as HTMLInputElement;
const recentFilesSection = document.getElementById("recent-files-section")!;
const recentFilesList = document.getElementById("recent-files-list")!;
const statusCode = document.getElementById("status-code")!;
const statusSep = document.getElementById("status-sep")!;
const statusPos = document.getElementById("status-pos")!;
const statusError = document.getElementById("status-error")!;
const mdcParseStatus = document.getElementById("mdc-parse-status")!;
const astOutput = document.getElementById("ast-output")!;
const astEngineLabel = document.getElementById("ast-engine-label")!;
const astCanonicalPreview = document.getElementById("ast-canonical-preview")!;
const astSummary = document.getElementById("ast-summary")!;
const selectDirection = document.getElementById("select-direction") as HTMLSelectElement;
const selectOrientation = document.getElementById("select-orientation") as HTMLSelectElement;
const zoomSlider = document.getElementById("zoom-slider") as HTMLInputElement;
const zoomVal = document.getElementById("zoom-val")!;
const paletteSidebar = document.getElementById("palette-sidebar")!;
const btnTogglePalette = document.getElementById("btn-toggle-palette")!;
const runtimeBadge = document.getElementById("runtime-badge")!;
const corpusFilter = document.getElementById("corpus-filter") as HTMLInputElement;
const corpusSource = document.getElementById("corpus-source") as HTMLSelectElement;
const corpusGrid = document.getElementById("corpus-grid")!;
const corpusCount = document.getElementById("corpus-count")!;
const searchQueryInput = document.getElementById("search-query") as HTMLInputElement;
const searchVariantsCheck = document.getElementById("search-variants") as HTMLInputElement;
const btnRunSearch = document.getElementById("btn-run-search") as HTMLButtonElement;
const searchMeta = document.getElementById("search-meta")!;
const searchResultsEl = document.getElementById("search-results")!;
const glossaryFilterInput = document.getElementById("glossary-filter") as HTMLInputElement;
const glossaryKeyInput = document.getElementById("glossary-key-input") as HTMLInputElement;
const glossaryMdcInput = document.getElementById("glossary-mdc-input") as HTMLInputElement;
const btnGlossaryAdd = document.getElementById("btn-glossary-add") as HTMLButtonElement;
const glossaryCountEl = document.getElementById("glossary-count")!;
const glossaryListEl = document.getElementById("glossary-list")!;
const roadmapGrid = document.getElementById("roadmap-grid")!;
const cmdBackdrop = document.getElementById("cmd-modal-backdrop")!;
const cmdSearch = document.getElementById("cmd-search") as HTMLInputElement;
const cmdList = document.getElementById("cmd-list")!;

let marksVisible = false;
let corpusFiles: string[] = [];
let templateFiles: string[] = [];
let syncingFromEditor = false;
let loadingDocument = false;
let isDirty = false;
let currentPrefs: UserPreferences = {
  cadratHeight: 48,
  direction: "ltr",
  orientation: "horizontal",
  wrapLines: true,
  showMarks: false,
  paletteVisible: true,
  shadingStyle: "GRAY_SHADING",
  recentFiles: [],
};

function setDirty(dirty: boolean): void {
  isDirty = dirty;
  dirtyDot.hidden = !dirty;
  void setWindowTitleDirtyBridge(docTitle.value.trim() || "Untitled.gly", dirty);
}

function persistCurrentPrefs(): void {
  currentPrefs = {
    ...currentPrefs,
    cadratHeight: editor.cadratHeight,
    direction: selectDirection.value === "rtl" ? "rtl" : "ltr",
    orientation: selectOrientation.value === "vertical" ? "vertical" : "horizontal",
    wrapLines: editor.wrapLines,
    showMarks: marksVisible,
    paletteVisible: !paletteSidebar.hidden,
  };
  void savePreferencesBridge(currentPrefs);
}

function renderRecentFilesMenu(recent: RecentFileEntry[]): void {
  currentPrefs.recentFiles = recent;
  if (recent.length === 0) {
    recentFilesSection.hidden = true;
    recentFilesList.replaceChildren();
    return;
  }
  recentFilesSection.hidden = false;
  recentFilesList.replaceChildren(
    ...recent.slice(0, 6).map((item) => {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "menu-action";
      btn.textContent = item.title.replace(/\.gly$/, "");
      btn.addEventListener("click", () => {
        closeAllMenus();
        void openDocumentFromSource(item.source, item.path);
      });
      return btn;
    }),
  );
}

function loadGlyIntoEditor(title: string, rawText: string): void {
  loadingDocument = true;
  try {
    const { properties, body } = stripJSeshHeader(rawText);
    const prefs = documentPreferencesFromMap(properties);
    const dir = prefs.settings.dir === "RIGHT_TO_LEFT" ? "rtl" : "ltr";
    const orient = prefs.settings.layout === "VERTICAL" ? "vertical" : "horizontal";
    docTitle.value = title;
    selectDirection.value = dir;
    selectOrientation.value = orient;
    editor.setAttribute("direction", dir);
    editor.setAttribute("orientation", orient);
    editor.jseshStyle = {
      painting: {
        shadingStyle: prefs.useLinesForShading ? "LINE_HATCHING" : "GRAY_SHADING",
        underlineRed: prefs.useUnderlineForRed,
      },
    };
    editor.mdc = body.trim();
    setDirty(false);
    syncEditorState();
  } finally {
    loadingDocument = false;
  }
}

const sessionOpenedFiles = new Map<string, string>();

async function openDocumentFromSource(source: "file" | "corpus" | "template", name: string): Promise<void> {
  try {
    let text: string;
    if (source === "template") {
      text = await readTemplateText(name);
    } else if (source === "corpus") {
      text = await readCorpusText(name);
    } else {
      const cached = sessionOpenedFiles.get(name);
      if (cached !== undefined) {
        text = cached;
      } else {
        fileOpenInput.click();
        return;
      }
    }
    loadGlyIntoEditor(name, text);
    const updated = await recordRecentFileBridge({
      path: name,
      title: name,
      source,
      openedAtMs: Date.now(),
    });
    renderRecentFilesMenu(updated);
    switchDockTab("mdc");
    editor.focus();
  } catch (err) {
    statusError.textContent = String(err);
  }
}

function switchDockTab(tabName: string): void {
  document.querySelectorAll<HTMLButtonElement>(".dock-tab").forEach((btn) => {
    btn.classList.toggle("active", btn.dataset.tab === tabName);
  });
  document.querySelectorAll<HTMLElement>(".dock-panel").forEach((panel) => {
    panel.classList.toggle("active", panel.dataset.panel === tabName);
  });
}

function setZoom(px: number, persist = true): void {
  const clamped = Math.max(24, Math.min(88, Math.round(px)));
  editor.cadratHeight = clamped;
  zoomSlider.value = String(clamped);
  zoomVal.textContent = `${clamped}px`;
  if (persist) persistCurrentPrefs();
}

async function refreshAst(mdc: string): Promise<void> {
  const [result, modelRes] = await Promise.all([parseMdcBridge(mdc), buildModelBridge(mdc)]);
  astEngineLabel.textContent = `Engine: ${result.engine === "rust-mdc" ? "Rust (src-tauri: mdc + model + writer)" : "@jsesh/core (TS fallback)"}`;
  if (result.ok) {
    mdcParseStatus.textContent = "Valid MdC";
    mdcParseStatus.classList.remove("error-text");
    mdcInput.classList.remove("invalid");
    const astObj = result.ast as { items?: unknown[]; topItems?: { items?: unknown[] } } | null;
    const items = astObj?.topItems?.items ?? astObj?.items;
    astSummary.textContent = `${Array.isArray(items) ? items.length : 0} top items`;
    astCanonicalPreview.textContent = modelRes.ok && modelRes.canonicalMdc ? `Canonical: ${modelRes.canonicalMdc}` : "";
    astOutput.textContent = JSON.stringify(result.ast, null, 2);
  } else {
    mdcParseStatus.textContent = result.error ?? "Parse error";
    mdcParseStatus.classList.add("error-text");
    astCanonicalPreview.textContent = "";
    astSummary.textContent = "Syntax error";
    astOutput.textContent = result.error ?? "";
  }
}

function syncEditorState(): void {
  const s = editor.state;
  statusCode.textContent = s.code || "–";
  statusSep.textContent = s.separator.trim() || "–";
  statusPos.textContent = `${s.caret} / ${s.length}`;
  if (document.activeElement !== mdcInput) {
    syncingFromEditor = true;
    mdcInput.value = s.mdc.trim();
    syncingFromEditor = false;
  }
  void refreshAst(s.mdc.trim());
}

function togglePalette(persist = true): void {
  const hidden = !paletteSidebar.hidden;
  paletteSidebar.hidden = hidden;
  btnTogglePalette.classList.toggle("active", !hidden);
  if (persist) persistCurrentPrefs();
}

function currentRenderOptions() {
  return {
    cadratHeight: editor.cadratHeight,
    direction: (selectDirection.value === "rtl" ? "rtl" : "ltr") as "ltr" | "rtl",
    orientation: (selectOrientation.value === "vertical" ? "vertical" : "horizontal") as "horizontal" | "vertical",
  };
}

function docBaseName(): string {
  return (docTitle.value.trim() || "jsesh-text").replace(/\.gly$/i, "");
}

async function exportSvg(): Promise<void> {
  const mdc = editor.mdc.trim();
  if (!mdc) return;
  const { svg } = await renderSvgBridge(mdc, currentRenderOptions());
  downloadTextFile(`${docBaseName()}.svg`, svg, "image/svg+xml;charset=utf-8");
}

async function exportPdf(): Promise<void> {
  const mdc = editor.mdc.trim();
  if (!mdc) return;
  const { bytes } = await exportPdfBridge(mdc, currentRenderOptions());
  downloadBinaryFile(`${docBaseName()}.pdf`, bytes, "application/pdf");
}

async function exportPng(): Promise<void> {
  const mdc = editor.mdc.trim();
  if (!mdc) return;
  const { bytes } = await exportPngBridge(mdc, currentRenderOptions());
  downloadBinaryFile(`${docBaseName()}.png`, bytes, "image/png");
}

async function exportRtf(): Promise<void> {
  const mdc = editor.mdc.trim();
  if (!mdc) return;
  const { rtf } = await exportRtfBridge(mdc, currentRenderOptions());
  downloadTextFile(`${docBaseName()}.rtf`, rtf, "application/rtf;charset=utf-8");
}

async function copyMdc(): Promise<void> {
  const mdc = editor.mdc.trim();
  if (!mdc) return;
  try {
    const engine = await copyTextClipboardBridge(mdc);
    mdcParseStatus.textContent = `Copied MdC (${engine})`;
    statusError.textContent = "";
  } catch (err) {
    statusError.textContent = err instanceof Error ? err.message : String(err);
  }
}

async function copyUnicode(): Promise<void> {
  const mdc = editor.mdc.trim();
  if (!mdc) return;
  try {
    const res = await copyUnicodeClipboardBridge(mdc);
    mdcParseStatus.textContent = `Copied Unicode 17 (${res.engine})`;
    statusError.textContent = "";
  } catch (err) {
    statusError.textContent = err instanceof Error ? err.message : String(err);
  }
}

async function copySvg(): Promise<void> {
  const mdc = editor.mdc.trim();
  if (!mdc) return;
  try {
    const engine = await copySvgClipboardBridge(mdc, currentRenderOptions());
    mdcParseStatus.textContent = `Copied SVG (${engine})`;
    statusError.textContent = "";
  } catch (err) {
    statusError.textContent = err instanceof Error ? err.message : String(err);
  }
}

async function copyPng(): Promise<void> {
  const mdc = editor.mdc.trim();
  if (!mdc) return;
  try {
    const engine = await copyPngClipboardBridge(mdc, currentRenderOptions());
    mdcParseStatus.textContent = `Copied PNG image (${engine})`;
    statusError.textContent = "";
  } catch (err) {
    statusError.textContent = err instanceof Error ? err.message : String(err);
  }
}

function saveGly(): void {
  const content = editor.document();
  downloadTextFile(`${docBaseName()}.gly`, content, "text/plain;charset=utf-8");
  setDirty(false);
}

async function runCorpusSearch(): Promise<void> {
  const query = searchQueryInput.value.trim();
  if (!query) {
    searchMeta.textContent = "Enter a Gardiner or phonetic sequence";
    searchResultsEl.replaceChildren();
    return;
  }
  searchMeta.textContent = "Searching…";
  try {
    const result = await searchCorpusBridge(query, searchVariantsCheck.checked, 100);
    searchMeta.textContent = `${result.totalHits} hits across ${result.filesScanned} files (${result.engine})`;
    if (result.hits.length === 0) {
      const empty = document.createElement("div");
      empty.style.color = "var(--ink-muted)";
      empty.style.fontSize = "12px";
      empty.textContent = `No matches for "${query}" (${result.canonicalQuery.join("-") || query}).`;
      searchResultsEl.replaceChildren(empty);
      return;
    }
    searchResultsEl.replaceChildren(
      ...result.hits.map((hit) => {
        const row = document.createElement("div");
        row.className = "search-hit-row";

        const main = document.createElement("div");
        main.className = "search-hit-main";

        const meta = document.createElement("div");
        meta.className = "search-hit-meta";
        const fileStrong = document.createElement("strong");
        fileStrong.textContent = hit.file.replace(/\.gly$/, "");
        const posSpan = document.createElement("span");
        posSpan.textContent = `Line ${hit.lineNumber} · #${hit.itemIndex}`;
        const mdcCode = document.createElement("code");
        mdcCode.textContent = hit.matchedMdc;
        meta.append(fileStrong, posSpan, mdcCode);

        const preview = document.createElement("div");
        preview.className = "search-hit-preview";
        const jseshText = document.createElement("jsesh-text");
        jseshText.setAttribute("cadrat-height", "26");
        jseshText.textContent = hit.contextMdc || hit.matchedMdc;
        preview.appendChild(jseshText);

        main.append(meta, preview);

        const openBtn = document.createElement("button");
        openBtn.type = "button";
        openBtn.className = "tb-btn";
        openBtn.textContent = "Open";
        openBtn.addEventListener("click", () => {
          void openDocumentFromSource("corpus", hit.file);
        });

        row.append(main, openBtn);
        return row;
      }),
    );
  } catch (err) {
    searchMeta.textContent = err instanceof Error ? err.message : String(err);
    searchResultsEl.replaceChildren();
  }
}

async function renderGlossary(): Promise<void> {
  try {
    const entries: GlossaryEntry[] = await glossaryListBridge(glossaryFilterInput.value);
    glossaryCountEl.textContent = `${entries.length} entries`;
    glossaryListEl.replaceChildren(
      ...entries.map((entry) => {
        const card = document.createElement("div");
        card.className = "glossary-card";

        const info = document.createElement("div");
        info.className = "glossary-card-info";

        const keyEl = document.createElement("span");
        keyEl.className = "glossary-key";
        keyEl.textContent = entry.key;

        const mdcEl = document.createElement("span");
        mdcEl.className = "glossary-mdc";
        mdcEl.title = entry.mdc;
        mdcEl.textContent = entry.mdc;

        const preview = document.createElement("jsesh-text");
        preview.setAttribute("cadrat-height", "24");
        preview.textContent = entry.mdc;

        info.append(keyEl, preview, mdcEl);

        const actions = document.createElement("div");
        actions.className = "glossary-actions";

        const insertBtn = document.createElement("button");
        insertBtn.type = "button";
        insertBtn.className = "tb-btn";
        insertBtn.textContent = "Insert";
        insertBtn.addEventListener("click", () => {
          editor.insertMdc(entry.mdc);
          editor.focus();
        });

        const delBtn = document.createElement("button");
        delBtn.type = "button";
        delBtn.className = "tb-btn";
        delBtn.title = "Remove glossary entry";
        delBtn.textContent = "×";
        delBtn.addEventListener("click", () => {
          void glossaryRemoveBridge(entry.key, entry.mdc).then(() => renderGlossary());
        });

        actions.append(insertBtn, delBtn);
        card.append(info, actions);
        return card;
      }),
    );
  } catch (err) {
    statusError.textContent = err instanceof Error ? err.message : String(err);
  }
}

async function addGlossaryEntry(): Promise<void> {
  const key = glossaryKeyInput.value.trim();
  const mdc = glossaryMdcInput.value.trim() || editor.mdc.trim();
  try {
    await glossaryAddBridge(key, mdc);
    glossaryKeyInput.value = "";
    glossaryMdcInput.value = "";
    statusError.textContent = "";
    await renderGlossary();
  } catch (err) {
    statusError.textContent = err instanceof Error ? err.message : String(err);
  }
}

const COMMANDS: CommandEntry[] = [
  {
    id: "file.new",
    label: "New Document",
    menuPath: "File ▸ New Document",
    shortcut: "Ctrl+N",
    run: () => {
      loadingDocument = true;
      try {
        docTitle.value = "Untitled.gly";
        editor.jseshStyle = undefined;
        selectDirection.value = "ltr";
        selectOrientation.value = "horizontal";
        editor.setAttribute("direction", "ltr");
        editor.setAttribute("orientation", "horizontal");
        editor.mdc = "";
        setDirty(false);
        syncEditorState();
      } finally {
        loadingDocument = false;
      }
      editor.focus();
    },
  },
  {
    id: "file.newWindow",
    label: "New Window",
    menuPath: "File ▸ New Window",
    shortcut: "Ctrl+Shift+N",
    run: () => {
      void openNewWindowBridge().then((opened) => {
        if (!opened) {
          mdcParseStatus.textContent = "Multi-window runs in Tauri desktop app";
        }
      });
    },
  },
  {
    id: "file.open",
    label: "Open .gly File…",
    menuPath: "File ▸ Open…",
    shortcut: "Ctrl+O",
    run: () => fileOpenInput.click(),
  },
  {
    id: "file.templates",
    label: "New from Template…",
    menuPath: "File ▸ New from Template…",
    run: () => {
      corpusSource.value = "templates";
      renderCorpusList();
      switchDockTab("corpus");
    },
  },
  {
    id: "file.corpus",
    label: "Browse Text Corpus…",
    menuPath: "File ▸ Text Library ▸ Browse…",
    run: () => {
      corpusSource.value = "corpus";
      renderCorpusList();
      switchDockTab("corpus");
    },
  },
  {
    id: "file.saveGly",
    label: "Save as .gly",
    menuPath: "File ▸ Save",
    shortcut: "Ctrl+S",
    run: saveGly,
  },
  {
    id: "file.exportSvg",
    label: "Export SVG…",
    menuPath: "File ▸ Export…",
    formerPath: "File ▸ Export as SVG",
    run: () => void exportSvg(),
  },
  {
    id: "file.exportPdf",
    label: "Export Vector PDF…",
    menuPath: "File ▸ Export…",
    formerPath: "File ▸ Export as PDF",
    run: () => void exportPdf(),
  },
  {
    id: "file.exportPng",
    label: "Export PNG…",
    menuPath: "File ▸ Export…",
    formerPath: "File ▸ Export as PNG",
    run: () => void exportPng(),
  },
  {
    id: "file.exportRtf",
    label: "Export RTF…",
    menuPath: "File ▸ Export…",
    formerPath: "File ▸ Export as RTF",
    run: () => void exportRtf(),
  },
  {
    id: "edit.undo",
    label: "Undo",
    menuPath: "Edit ▸ Undo",
    shortcut: "Ctrl+Z",
    run: () => {
      editor.undo();
      editor.focus();
    },
  },
  {
    id: "edit.redo",
    label: "Redo",
    menuPath: "Edit ▸ Redo",
    shortcut: "Ctrl+Shift+Z",
    run: () => {
      editor.redo();
      editor.focus();
    },
  },
  {
    id: "edit.copyMdc",
    label: "Copy as MdC",
    menuPath: "Edit ▸ Copy as ▸ MdC",
    run: () => void copyMdc(),
  },
  {
    id: "edit.copyUnicode",
    label: "Copy as Unicode 17 (UAX #57)",
    menuPath: "Edit ▸ Copy as ▸ Unicode",
    run: () => void copyUnicode(),
  },
  {
    id: "edit.copySvg",
    label: "Copy as SVG",
    menuPath: "Edit ▸ Copy as ▸ SVG",
    run: () => void copySvg(),
  },
  {
    id: "edit.copyPng",
    label: "Copy as PNG Image",
    menuPath: "Edit ▸ Copy as ▸ PNG Image",
    run: () => void copyPng(),
  },
  {
    id: "edit.findInCorpus",
    label: "Find in Corpus…",
    menuPath: "Edit ▸ Find in Corpus…",
    shortcut: "Ctrl+Shift+F",
    run: () => {
      switchDockTab("search");
      searchQueryInput.focus();
      searchQueryInput.select();
    },
  },
  {
    id: "edit.findCommand",
    label: "Find Command…",
    menuPath: "Edit ▸ Find Command…",
    shortcut: "Ctrl+Shift+K",
    run: openCommandPalette,
  },
  {
    id: "view.zoomIn",
    label: "Zoom In",
    menuPath: "View ▸ Zoom In",
    shortcut: "Ctrl+=",
    run: () => setZoom(editor.cadratHeight + 8),
  },
  {
    id: "view.zoomOut",
    label: "Zoom Out",
    menuPath: "View ▸ Zoom Out",
    shortcut: "Ctrl+-",
    run: () => setZoom(editor.cadratHeight - 8),
  },
  {
    id: "view.zoomReset",
    label: "Actual Size",
    menuPath: "View ▸ Actual Size",
    shortcut: "Ctrl+0",
    run: () => setZoom(48),
  },
  {
    id: "view.togglePalette",
    label: "Toggle Sign Palette",
    menuPath: "View ▸ Hieroglyphic Palette",
    run: () => togglePalette(),
  },
  {
    id: "view.toggleWrap",
    label: "Toggle Wrap Lines",
    menuPath: "View ▸ Wrap Lines",
    run: () => {
      editor.wrapLines = !editor.wrapLines;
      persistCurrentPrefs();
    },
  },
  {
    id: "view.toggleMarks",
    label: "Show Kerning & Tab Marks",
    menuPath: "View ▸ Show Marks",
    run: () => {
      marksVisible = !marksVisible;
      editor.showKerningMarks = marksVisible;
      editor.showTabs = marksVisible;
      persistCurrentPrefs();
    },
  },
  {
    id: "insert.cartouche",
    label: "Cartouche",
    menuPath: "Insert ▸ Cartouche",
    formerPath: "Text ▸ Cartouches",
    shortcut: "Ctrl+Shift+C",
    run: () => {
      editor.cartouche();
      editor.focus();
    },
  },
  {
    id: "insert.linebreak",
    label: "New Line (!)",
    menuPath: "Insert ▸ New Line",
    run: () => {
      editor.insertMdc("!");
      editor.focus();
    },
  },
  {
    id: "insert.tab",
    label: "Dynamic Tab (%tab)",
    menuPath: "Insert ▸ Tab",
    run: () => {
      editor.insertTab();
      editor.focus();
    },
  },
  {
    id: "insert.space",
    label: "Full Space (..)",
    menuPath: "Insert ▸ Space",
    run: () => {
      editor.insertSign("..");
      editor.focus();
    },
  },
  {
    id: "insert.halfSpace",
    label: "Half Space (.)",
    menuPath: "Insert ▸ Half Space",
    run: () => {
      editor.insertSign(".");
      editor.focus();
    },
  },
  {
    id: "insert.shade",
    label: "Full Shading (//)",
    menuPath: "Insert ▸ Shading Mark ▸ Full",
    run: () => {
      editor.insertSign("//");
      editor.focus();
    },
  },
  {
    id: "format.red",
    label: "Toggle Red Ink ($r)",
    menuPath: "Format ▸ Paint in Red",
    formerPath: "Text ▸ Paint in Red",
    run: () => {
      editor.toggleRed();
      editor.focus();
    },
  },
  {
    id: "format.canonical",
    label: "Format Canonical MdC",
    menuPath: "Format ▸ Format Canonical MdC",
    run: () => {
      void (async () => {
        try {
          const formatted = await formatMdcCanonicalBridge(editor.mdc);
          editor.mdc = formatted;
          syncEditorState();
          editor.focus();
        } catch (err) {
          statusError.textContent = err instanceof Error ? err.message : String(err);
        }
      })();
    },
  },
  {
    id: "format.ltr",
    label: "Direction: Left to Right",
    menuPath: "Format ▸ Direction ▸ LTR",
    run: () => {
      selectDirection.value = "ltr";
      editor.setAttribute("direction", "ltr");
    },
  },
  {
    id: "format.rtl",
    label: "Direction: Right to Left",
    menuPath: "Format ▸ Direction ▸ RTL",
    run: () => {
      selectDirection.value = "rtl";
      editor.setAttribute("direction", "rtl");
    },
  },
  {
    id: "format.horizontal",
    label: "Orientation: Lines",
    menuPath: "Format ▸ Orientation ▸ Horizontal",
    run: () => {
      selectOrientation.value = "horizontal";
      editor.setAttribute("orientation", "horizontal");
    },
  },
  {
    id: "format.vertical",
    label: "Orientation: Columns",
    menuPath: "Format ▸ Orientation ▸ Vertical",
    run: () => {
      selectOrientation.value = "vertical";
      editor.setAttribute("orientation", "vertical");
    },
  },
  {
    id: "group.stack",
    label: "Group Vertically (:)",
    menuPath: "Group ▸ Group Vertically",
    formerPath: "Text ▸ Group Vertically",
    run: () => {
      editor.group(":");
      editor.focus();
    },
  },
  {
    id: "group.juxtapose",
    label: "Group Horizontally (*)",
    menuPath: "Group ▸ Group Horizontally",
    formerPath: "Text ▸ Group Horizontally",
    run: () => {
      editor.group("*");
      editor.focus();
    },
  },
  {
    id: "group.ligature",
    label: "Ligature (&)",
    menuPath: "Group ▸ Ligature",
    formerPath: "Text ▸ Ligature",
    run: () => {
      editor.group("&");
      editor.focus();
    },
  },
  {
    id: "group.addToGlossary",
    label: "Add Selection to Glossary…",
    menuPath: "Group ▸ Add Selection to Glossary…",
    run: () => {
      glossaryMdcInput.value = editor.mdc.trim();
      switchDockTab("glossary");
      glossaryKeyInput.focus();
    },
  },
  {
    id: "window.tabMdc",
    label: "Show MdC Editor",
    menuPath: "Window ▸ MdC Editor",
    run: () => switchDockTab("mdc"),
  },
  {
    id: "window.tabAst",
    label: "Show Rust/MdC AST Inspector",
    menuPath: "Window ▸ AST Inspector",
    run: () => switchDockTab("ast"),
  },
  {
    id: "window.tabCorpus",
    label: "Show Corpus & Templates",
    menuPath: "Window ▸ Corpus & Templates",
    run: () => switchDockTab("corpus"),
  },
  {
    id: "window.tabSearch",
    label: "Show Corpus Search",
    menuPath: "Window ▸ Corpus Search",
    run: () => {
      switchDockTab("search");
      searchQueryInput.focus();
    },
  },
  {
    id: "window.tabGlossary",
    label: "Show Glossary",
    menuPath: "Window ▸ Glossary",
    run: () => {
      switchDockTab("glossary");
      glossaryFilterInput.focus();
    },
  },
  {
    id: "window.tabRoadmap",
    label: "Show Rust + Tauri Roadmap",
    menuPath: "Window ▸ Port Roadmap",
    run: () => switchDockTab("roadmap"),
  },
  {
    id: "help.loadDemo",
    label: "Load Royal Titulary Demo",
    menuPath: "Help ▸ Royal Titulary Demo",
    run: () => {
      loadingDocument = true;
      try {
        docTitle.value = "Amenhotep & Menkheperre.gly";
        editor.jseshStyle = undefined;
        selectDirection.value = "ltr";
        selectOrientation.value = "horizontal";
        editor.setAttribute("direction", "ltr");
        editor.setAttribute("orientation", "horizontal");
        editor.mdc = INITIAL_MDC;
        setDirty(false);
        syncEditorState();
      } finally {
        loadingDocument = false;
      }
      editor.focus();
    },
  },
];

const commandMap = new Map(COMMANDS.map((c) => [c.id, c]));

function executeCommand(id: string): void {
  closeAllMenus();
  commandMap.get(id)?.run();
}

// ---- Menu Bar interaction
function closeAllMenus(): void {
  document.querySelectorAll(".menu-item.open").forEach((el) => el.classList.remove("open"));
}

document.querySelectorAll<HTMLElement>(".menu-item").forEach((item) => {
  const trigger = item.querySelector<HTMLButtonElement>(".menu-trigger")!;
  trigger.addEventListener("click", (e) => {
    e.stopPropagation();
    const wasOpen = item.classList.contains("open");
    closeAllMenus();
    if (!wasOpen) item.classList.add("open");
  });
});

document.addEventListener("click", () => closeAllMenus());

document.querySelectorAll<HTMLElement>("[data-cmd]").forEach((el) => {
  el.addEventListener("click", () => {
    const id = el.dataset.cmd;
    if (id) executeCommand(id);
  });
});

// ---- Dock tabs
document.querySelectorAll<HTMLButtonElement>(".dock-tab").forEach((tab) => {
  tab.addEventListener("click", () => {
    if (tab.dataset.tab) switchDockTab(tab.dataset.tab);
  });
});

// ---- Find Command Palette (Ctrl/Cmd+Shift+K)
function openCommandPalette(): void {
  cmdBackdrop.hidden = false;
  cmdSearch.value = "";
  renderCommandList("");
  cmdSearch.focus();
}

function closeCommandPalette(): void {
  cmdBackdrop.hidden = true;
}

function renderCommandList(query: string): void {
  const words = query.trim().toLowerCase().split(/\s+/).filter(Boolean);
  const filtered = COMMANDS.filter((cmd) => {
    const haystack = `${cmd.label} ${cmd.menuPath} ${cmd.formerPath ?? ""}`.toLowerCase();
    return words.every((w) => haystack.includes(w));
  });
  cmdList.replaceChildren(
    ...filtered.map((cmd, idx) => {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = idx === 0 ? "cmd-row selected" : "cmd-row";
      btn.innerHTML = `
        <span>
          <strong>${cmd.label}</strong>
          <span class="cmd-path"> · ${cmd.menuPath}${cmd.formerPath ? ` (formerly ${cmd.formerPath})` : ""}</span>
        </span>
        <span class="menu-shortcut">${cmd.shortcut ?? ""}</span>
      `;
      btn.addEventListener("click", () => {
        closeCommandPalette();
        cmd.run();
      });
      return btn;
    }),
  );
}

document.getElementById("open-cmd-palette")!.addEventListener("click", openCommandPalette);
cmdBackdrop.addEventListener("click", (e) => {
  if (e.target === cmdBackdrop) closeCommandPalette();
});
cmdSearch.addEventListener("input", () => renderCommandList(cmdSearch.value));
cmdSearch.addEventListener("keydown", (e) => {
  if (e.key === "Escape") {
    closeCommandPalette();
  } else if (e.key === "Enter") {
    const first = cmdList.querySelector<HTMLButtonElement>(".cmd-row");
    first?.click();
  }
});

window.addEventListener("keydown", (e) => {
  const mod = e.metaKey || e.ctrlKey;
  const key = e.key.toLowerCase();
  if (mod && e.shiftKey && key === "k") {
    e.preventDefault();
    openCommandPalette();
  } else if (mod && e.shiftKey && key === "f") {
    e.preventDefault();
    executeCommand("edit.findInCorpus");
  } else if (mod && e.shiftKey && key === "n") {
    e.preventDefault();
    executeCommand("file.newWindow");
  } else if (mod && key === "o") {
    e.preventDefault();
    executeCommand("file.open");
  } else if (mod && key === "n") {
    e.preventDefault();
    executeCommand("file.new");
  } else if (mod && key === "s") {
    e.preventDefault();
    saveGly();
  }
});

// ---- Editor & Palette wiring
editor.addEventListener("jsesh-change", () => {
  statusError.textContent = "";
  if (!loadingDocument) setDirty(true);
  syncEditorState();
});

editor.addEventListener("jsesh-error", (e) => {
  const err = (e as CustomEvent).detail;
  statusError.textContent = err instanceof Error ? err.message : String(err);
});

docTitle.addEventListener("input", () => {
  void setWindowTitleDirtyBridge(docTitle.value.trim() || "Untitled.gly", isDirty);
});

fileOpenInput.addEventListener("change", () => {
  const file = fileOpenInput.files?.[0];
  fileOpenInput.value = "";
  if (!file) return;
  void file.text().then(async (content) => {
    sessionOpenedFiles.set(file.name, content);
    loadGlyIntoEditor(file.name, content);
    const updated = await recordRecentFileBridge({
      path: file.name,
      title: file.name,
      source: "file",
      openedAtMs: Date.now(),
    });
    renderRecentFilesMenu(updated);
    editor.focus();
  });
});

palette.addEventListener("sign-chosen", (e) => {
  const code = (e as CustomEvent<string>).detail;
  editor.insertSign(code);
  editor.focus();
});

mdcInput.addEventListener("input", () => {
  if (syncingFromEditor) return;
  try {
    editor.mdc = mdcInput.value;
    mdcInput.classList.remove("invalid");
    statusError.textContent = "";
    if (!loadingDocument) setDirty(true);
    void refreshAst(mdcInput.value);
  } catch (err) {
    mdcInput.classList.add("invalid");
    mdcParseStatus.textContent = err instanceof Error ? err.message : String(err);
    mdcParseStatus.classList.add("error-text");
  }
});

selectDirection.addEventListener("change", () => {
  editor.setAttribute("direction", selectDirection.value);
  persistCurrentPrefs();
});
selectOrientation.addEventListener("change", () => {
  editor.setAttribute("orientation", selectOrientation.value);
  persistCurrentPrefs();
});
zoomSlider.addEventListener("input", () => setZoom(Number(zoomSlider.value)));

// ---- Corpus Search & Glossary listeners
btnRunSearch.addEventListener("click", () => void runCorpusSearch());
searchQueryInput.addEventListener("keydown", (e) => {
  if (e.key === "Enter") {
    e.preventDefault();
    void runCorpusSearch();
  }
});
glossaryFilterInput.addEventListener("input", () => void renderGlossary());
btnGlossaryAdd.addEventListener("click", () => void addGlossaryEntry());
glossaryKeyInput.addEventListener("keydown", (e) => {
  if (e.key === "Enter") {
    e.preventDefault();
    void addGlossaryEntry();
  }
});
glossaryMdcInput.addEventListener("keydown", (e) => {
  if (e.key === "Enter") {
    e.preventDefault();
    void addGlossaryEntry();
  }
});

// ---- Corpus & Templates browser
function renderCorpusList(): void {
  const isTemplates = corpusSource.value === "templates";
  const sourceList = isTemplates ? templateFiles : corpusFiles;
  const query = corpusFilter.value.trim().toLowerCase();
  const filtered = sourceList.filter((name) => name.toLowerCase().includes(query));
  corpusCount.textContent = `${filtered.length} files`;
  corpusGrid.replaceChildren(
    ...filtered.slice(0, 120).map((file) => {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "corpus-item";
      btn.title = file;
      btn.textContent = file.replace(/\.gly$/, "");
      btn.addEventListener("click", () => {
        void openDocumentFromSource(isTemplates ? "template" : "corpus", file);
      });
      return btn;
    }),
  );
}

corpusFilter.addEventListener("input", renderCorpusList);
corpusSource.addEventListener("change", renderCorpusList);

// ---- Roadmap renderer
function renderRoadmap(): void {
  const statusLabels: Record<string, string> = {
    done: "TAMAMLANDI",
    in_progress: "DEVAM EDİYOR",
    next: "SIRADAKİ",
    planned: "PLANLANDI",
  };
  roadmapGrid.replaceChildren(
    ...ROADMAP_PHASES.map((phase) => {
      const card = document.createElement("article");
      card.className = "roadmap-card";
      card.innerHTML = `
        <div class="roadmap-card-head">
          <span class="roadmap-phase-title">${phase.phase}: ${phase.title}</span>
          <span class="roadmap-status ${phase.status}">${statusLabels[phase.status] ?? phase.status}</span>
        </div>
        <p class="roadmap-summary">${phase.summary}</p>
        <ul class="roadmap-tasks">
          ${phase.tasks.map((t) => `<li class="${t.done ? "done" : ""}">${t.done ? "✓" : "○"} ${t.title}</li>`).join("")}
        </ul>
      `;
      return card;
    }),
  );
}

// ---- Bootstrap
async function init(): Promise<void> {
  renderRoadmap();
  subscribeNativeMenu(executeCommand);

  const prefs = await loadPreferencesBridge();
  currentPrefs = prefs;
  setZoom(prefs.cadratHeight, false);
  editor.wrapLines = prefs.wrapLines;
  marksVisible = prefs.showMarks;
  editor.showKerningMarks = marksVisible;
  editor.showTabs = marksVisible;
  if (!prefs.paletteVisible && !paletteSidebar.hidden) {
    togglePalette(false);
  }
  renderRecentFilesMenu(prefs.recentFiles);

  loadingDocument = true;
  try {
    editor.mdc = INITIAL_MDC;
    setDirty(false);
    syncEditorState();
  } finally {
    loadingDocument = false;
  }

  const runtime = await getRuntimeInfo();
  runtimeBadge.textContent =
    runtime.backend === "tauri-rust"
      ? `Tauri Native · ${runtime.os}/${runtime.arch}`
      : `Web Preview · ${runtime.mdcEngine}`;
  runtimeBadge.classList.toggle("native", runtime.backend === "tauri-rust");

  const [templates, corpus] = await Promise.all([
    listTemplates().catch(() => []),
    listCorpusTexts().catch(() => []),
    renderGlossary(),
  ]);
  templateFiles = templates;
  corpusFiles = corpus;
  renderCorpusList();
}

void init();
