<template>
  <div class="app" @dragover.prevent="onDragOver" @drop.prevent="onDrop">
    <input ref="glyFileInput" type="file" accept=".gly,.hie,.txt,.mdc" style="display:none" @change="onGlyFileSelected" />
    <!-- Menu bar (JSesh-like) -->
    <div class="menubar">
      <div class="menu-title">JSesh</div>
      <div class="menu-group">
        <span class="menu-item">File</span>
        <div class="menu-dropdown">
          <button @click="newDocument">New</button>
          <button @click="openGlyFile">Open .gly file...</button>
          <button @click="saveGlyFile">Save as .gly</button>
          <button @click="exportSVG">Export SVG</button>
          <button @click="loadDocument">Open (local)</button>
          <button @click="saveDocument">Save (local)</button>
          <button @click="exportJSON">Export JSON</button>
        </div>
      </div>
      <div class="menu-group">
        <span class="menu-item">Edit</span>
        <div class="menu-dropdown">
          <button @click="undo" :disabled="undoStack.length === 0">Undo</button>
          <button @click="redo" :disabled="redoStack.length === 0">Redo</button>
          <button @click="clearDocument">Clear</button>
        </div>
      </div>
      <div class="menu-group">
        <span class="menu-item">Insert</span>
        <div class="menu-dropdown">
          <button @click="addHieroglyph">Insert sign</button>
          <button @click="removeHieroglyph">Remove last sign</button>
        </div>
      </div>
      <div class="menu-group">
        <span class="menu-item">View</span>
        <div class="menu-dropdown">
          <button @click="renderJSeshSVG">Render hieroglyphs</button>
          <button @click="renderSVG">Render placeholder (debug)</button>
        </div>
      </div>
      <div class="menu-spacer"></div>
      <div class="menu-doc">Document: {{ docName }}</div>
    </div>

    <!-- Toolbar -->
    <div class="toolbar">
      <button class="tb" @click="newDocument" title="New">New</button>
      <button class="tb" @click="openGlyFile" title="Open .gly file">Open .gly</button>
      <button class="tb" @click="saveGlyFile" title="Save as .gly">Save .gly</button>
      <button class="tb" @click="exportSVG" title="Export SVG">Export SVG</button>
      <span class="tb-sep"></span>
      <button class="tb" @click="undo" :disabled="undoStack.length === 0" title="Undo">Undo</button>
      <button class="tb" @click="redo" :disabled="redoStack.length === 0" title="Redo">Redo</button>
      <span class="tb-sep"></span>
      <label class="tb-label">MDC</label>
      <input v-model="mdcInput" type="text" class="tb-mdc" placeholder="A1 A2 G17" @keydown.enter="parseMDC" />
      <button class="tb primary" @click="parseMDC" title="Parse MDC">Parse</button>
      <button class="tb primary" @click="renderJSeshSVG" :disabled="isRendering" title="Render hieroglyphs">{{ isRendering ? 'Rendering...' : 'Render' }}</button>
      <span class="tb-sep"></span>
      <button class="tb" @click="clearDocument" title="Clear">Clear</button>
    </div>

    <div class="workspace">
      <!-- Left: Sign palette (like JSesh hieroglyph palette) -->
      <aside class="palette-pane">
        <div class="pane-title">Hieroglyphic Palette <span style="font-weight:normal;color:#666">({{ searchCount || searchResults.length }} signs)</span></div>
        <div class="palette-search">
          <input v-model="searchPattern" type="text" placeholder="Search sign (A1, ankh...)" @input="searchSigns" @keydown.enter="searchSigns" />
          <button class="tb" @click="searchSigns">Search</button>
        </div>
        <div class="family-bar">
          <button
            v-for="cat in families"
            :key="cat[0]"
            class="family-btn"
            :class="{ active: selectedFamily === cat[0] }"
            @click="selectCategory(cat[0])"
            :title="cat[1]"
          >{{ cat[0] }}</button>
        </div>
        <div class="sign-grid">
          <button
            v-for="s in searchResults"
            :key="s.code"
            class="sign-btn"
            :title="s.code + (s.unicode ? ' ' + s.unicode : '') + ((s.name_en || s.name_fr) ? ' - ' + (s.name_en || s.name_fr) : '')"
            @click="selectSign(s.code)"
          >
            <span class="sign-glyph">{{ s.unicode || s.code }}</span>
            <span class="sign-code">{{ s.code }}</span>
          </button>
        </div>
        <div class="palette-info">
          <div class="pane-subtitle">Sign info</div>
          <div class="sign-info-row">
            <input v-model="signCode" type="text" class="sign-code-input" placeholder="A1" @keydown.enter="getSignInfo" />
            <button class="tb" @click="getSignInfo">Info</button>
            <button class="tb primary" @click="addHieroglyph">Insert</button>
          </div>
          <pre class="sign-info">{{ signResult }}</pre>
        </div>
      </aside>

      <!-- Center: editor / render area -->
      <section class="editor-pane">
        <div class="pane-title pane-title-row">
          <span>Hieroglyphic Text</span>
          <span class="zoom-controls">
            <button class="tb" @click="zoomOut" title="Zoom out">-</button>
            <button class="tb zoom-label" @click="zoomReset" title="Reset zoom">{{ Math.round(zoom * 100) }}%</button>
            <button class="tb" @click="zoomIn" title="Zoom in">+</button>
          </span>
        </div>
        <div class="editor-canvas">
          <div v-if="svgOutput" class="svg-preview" :style="{ zoom: zoom }" v-html="svgOutput"></div>
          <div v-else class="empty-editor">
            <p>No rendered hieroglyphs yet.</p>
            <p class="muted">Type MdC (e.g. <code>A1-A2-G17</code>) and click Render, or press Enter.</p>
          </div>
        </div>

        <div class="editor-split">
          <div class="editor-block">
            <div class="pane-subtitle">MDC / Manuel de Codage</div>
            <textarea v-model="mdcInput" class="mdc-textarea" rows="4" placeholder="A1 A2 G17"></textarea>
            <div class="row">
              <button class="tb primary" @click="parseMDC">Parse &amp; Render</button>
              <button class="tb" @click="renderJSeshSVG" :disabled="isRendering">{{ isRendering ? 'Rendering...' : 'Render only' }}</button>
              <button class="tb" @click="copyMDC">Copy MDC</button>
              <button class="tb" @click="renderSVG" title="Rust placeholder SVG (debug)">Placeholder SVG</button>
            </div>
          </div>
          <div class="editor-block">
            <div class="pane-subtitle">jsesh-js editor (WYSIWYG component)</div>
            <jsesh-editor class="jsesh-editor-host"></jsesh-editor>
          </div>
        </div>
      </section>

      <!-- Right: document/model -->
      <aside class="model-pane">
        <div class="pane-title">Document</div>
        <div class="model-actions">
          <button class="tb" @click="parseMDC">Parse</button>
          <button class="tb" @click="exportJSON">Export JSON</button>
          <button class="tb" @click="copyJSON">Copy JSON</button>
        </div>
        <div class="pane-subtitle">Result</div>
        <pre class="result-box">{{ parseResult }}</pre>
        <div class="pane-subtitle">Model (JSON)</div>
        <pre class="json-box">{{ jsonOutput }}</pre>
      </aside>
    </div>

    <!-- Status bar -->
    <div class="statusbar">
      <span>{{ parseResult || 'Ready' }}</span>
      <span class="status-right">MDC: {{ mdcInput }}</span>
    </div>
  </div>
</template>

<script setup>
import { ref, onMounted, onUnmounted } from 'vue'
import { invoke } from '@tauri-apps/api/core'

const mdcInput = ref('A1 A2 G17')
const signCode = ref('A1')
const parseResult = ref('')
const signResult = ref('')
const jsonOutput = ref('')
const svgOutput = ref('')
const isRendering = ref(false)
const zoom = ref(1.0)
const zoomIn = () => { zoom.value = Math.min(5, +(zoom.value + 0.1).toFixed(2)) }
const zoomOut = () => { zoom.value = Math.max(0.2, +(zoom.value - 0.1).toFixed(2)) }
const zoomReset = () => { zoom.value = 1.0 }

const handleKeydown = (e) => {
  const mod = e.ctrlKey || e.metaKey
  if (!mod) return
  const key = e.key.toLowerCase()
  const tag = (e.target?.tagName || '').toLowerCase()
  const inText = tag === 'input' || tag === 'textarea' || e.target?.isContentEditable
  if (key === 'o') { e.preventDefault(); openGlyFile() }
  else if (key === 's') { e.preventDefault(); saveGlyFile() }
  else if (key === 'z' && !e.shiftKey && !inText) { e.preventDefault(); undo() }
  else if (((key === 'y') || (key === 'z' && e.shiftKey)) && !inText) { e.preventDefault(); redo() }
  else if (key === '+' || key === '=') { e.preventDefault(); zoomIn() }
  else if (key === '-') { e.preventDefault(); zoomOut() }
  else if (key === '0') { e.preventDefault(); zoomReset() }
}

onMounted(() => {
  window.addEventListener('keydown', handleKeydown)
  loadSignPalette()
  // Auto-render the default MDC on startup
  renderJSeshSVG()
})

onUnmounted(() => {
  window.removeEventListener('keydown', handleKeydown)
})
const searchPattern = ref('')
const searchCount = ref(0)
const searchResults = ref([])
const docName = ref('untitled')
const currentDocument = ref(null)
const undoStack = ref([])
const redoStack = ref([])
const selectedFamily = ref('A')
const allSignCodes = ref([])
const allSigns = ref([])
const families = ref([
  ['A','Man and his occupations'],['B','Woman and her occupations'],['C','Anthropomorphic Deities'],
  ['D','Parts of the human body'],['E','Mammals'],['F','Parts of mammals'],['G','Birds'],['H','Parts of birds'],
  ['I','Amphibious animals, reptiles'],['K','Fishes and parts of fishes'],['L','Invertebrata'],['M','Trees and plants'],
  ['N','Sky'],['O','Buildings'],['P','Ships'],['Q','Domestic and funerary furniture'],['R','Temple furniture and sacred symbols'],
  ['S','Crowns, dresses, staves'],['T','Warfare, hunting'],['U','Agriculture'],['V','Rope, fibre, baskets'],['W','Vessels'],
  ['X','Loaves'],['Y','Writing'],['Z','Strokes'],
])

const loadSignPalette = async () => {
  // Prefer the Rust sign database IPC (`sign-info.json` ~6930 signs + families).
  try {
    const famJson = await invoke('list_sign_families')
    const fams = JSON.parse(famJson)
    if (Array.isArray(fams) && fams.length) families.value = fams
  } catch (e) { console.warn('list_sign_families failed:', e) }
  try {
    const json = await invoke('list_sign_info')
    const data = JSON.parse(json)
    const signs = Array.isArray(data) ? data : (data.signs || [])
    allSigns.value = signs
    allSignCodes.value = signs.map(s => s.code).sort((a, b) => a.localeCompare(b, undefined, { numeric: true, sensitivity: 'base' }))
    selectCategory(selectedFamily.value)
    return
  } catch (e) { console.warn('list_sign_info failed, falling back to glyph-index:', e) }
  // Fallback: glyph-index.json over HTTP.
  try {
    const base = new URL('glyphs-data/', window.location.origin + import.meta.env.BASE_URL).href
    const res = await fetch(base + 'glyph-index.json')
    if (!res.ok) throw new Error('glyph-index.json not found: ' + res.status)
    const data = await res.json()
    const codes = Object.keys(data.glyphs || {}).sort((a, b) => a.localeCompare(b, undefined, { numeric: true, sensitivity: 'base' }))
    allSignCodes.value = codes
    allSigns.value = codes.map(code => ({ code }))
    selectCategory(selectedFamily.value)
  } catch (e) {
    console.warn('Failed to load sign palette:', e)
    allSignCodes.value = ['A1','A2','D4','D21','F35','G17','N35','R8','X1','Z1']
    allSigns.value = allSignCodes.value.map(code => ({ code }))
    selectCategory('A')
  }
}

const signsForFamily = (family) => {
  const f = (family || '').toUpperCase()
  const source = allSigns.value.length ? allSigns.value : allSignCodes.value.map(code => ({ code }))
  return source
    .filter(s => (s.code || '').toUpperCase().startsWith(f))
}

const selectCategory = (cat) => {
  selectedFamily.value = cat
  searchPattern.value = ''
  const list = signsForFamily(cat)
  searchResults.value = list.slice(0, 120)
  searchCount.value = list.length
}

const selectSign = (code) => {
  signCode.value = code
  getSignInfo()
}

const searchSigns = async () => {
  const ptn = (searchPattern.value || '').trim().toLowerCase()
  if (!ptn) { selectCategory(selectedFamily.value); return }
  // Prefer Rust `search_signs` IPC; fall back to client-side filter.
  try {
    const r = await invoke('search_signs', { pattern: ptn })
    const results = JSON.parse(r)
    searchCount.value = results.length
    searchResults.value = results.slice(0, 120)
    return
  } catch (e) { console.warn('search_signs failed, client-side filter:', e) }
  const source = allSigns.value.length ? allSigns.value : allSignCodes.value.map(code => ({ code }))
  const filtered = source.filter(s =>
    (s.code || '').toLowerCase().includes(ptn) ||
    (s.name_en || '').toLowerCase().includes(ptn) ||
    (s.name_fr || '').toLowerCase().includes(ptn))
  searchCount.value = filtered.length
  searchResults.value = filtered.slice(0, 120)
}

const parseMDC = async () => {
  const source = mdcInput.value || ''
  try {
    // For large texts, skip Rust model parse (can be slow/limited) and just render.
    if (source.length > 4000) {
      parseResult.value = 'Large text: rendering directly (model parse skipped)'
      jsonOutput.value = '(Model parse skipped for large text; rendering uses JSesh renderer.)'
      await renderJSeshSVG()
      return
    }
    const r = await invoke('parse_mdc_command', { mdc: source })
    const doc = JSON.parse(r)
    pushUndoState()
    parseResult.value = 'Parsed successfully'
    jsonOutput.value = JSON.stringify(doc, null, 2)
    currentDocument.value = doc
    saveLocal('jsesh_current_doc', doc)
    // Auto-render real hieroglyphs after parse
    await renderJSeshSVG()
  } catch (e) { parseResult.value = 'Error: ' + (e.message || e); jsonOutput.value = ''; currentDocument.value = null; svgOutput.value = '' }
}

const getSignInfo = async () => {
  try {
    const r = await invoke('get_sign_info', { code: signCode.value })
    const info = JSON.parse(r)
    signResult.value = info.name_en + ' (' + info.category + ')'
    jsonOutput.value = JSON.stringify(info, null, 2)
  } catch (e) { signResult.value = 'Error: ' + (e.message || e); jsonOutput.value = '' }
}

const addSignToDocument = async (code) => {
  try {
    pushUndoState()
    const r = await invoke('add_hieroglyph_command', { code })
    currentDocument.value = JSON.parse(r)
    jsonOutput.value = JSON.stringify(currentDocument.value, null, 2)
    svgOutput.value = ''
    saveLocal('jsesh_current_doc', currentDocument.value)
    parseResult.value = 'Added ' + code
  } catch (e) { parseResult.value = 'Error adding sign: ' + (e.message || e) }
}

// Template entry point for the Insert menu ("Insert sign") / palette Insert button
const addHieroglyph = async (code = signCode.value) => { await addSignToDocument(code) }
const removeHieroglyph = async () => { await removeLastHieroglyph() }

const removeLastHieroglyph = async () => {
  if (!currentDocument.value?.top_items?.length) { parseResult.value = 'No items to remove'; return }
  try {
    pushUndoState()
    const items = currentDocument.value.top_items
    const last = [...items].reverse().find(i => i.Hieroglyph)
    if (last?.Hieroglyph) {
      const r = await invoke('remove_hieroglyph_command', { id: last.Hieroglyph.id })
      currentDocument.value = JSON.parse(r)
      jsonOutput.value = JSON.stringify(currentDocument.value, null, 2)
      svgOutput.value = ''
      saveLocal('jsesh_current_doc', currentDocument.value)
      parseResult.value = 'Removed last hieroglyph'
    }
  } catch (e) { parseResult.value = 'Error removing: ' + (e.message || e) }
}

const newDocument = async () => {
  pushUndoState()
  try {
    currentDocument.value = JSON.parse(await invoke('create_empty_document_command', {}))
    jsonOutput.value = JSON.stringify(currentDocument.value, null, 2)
    mdcInput.value = ''
    svgOutput.value = ''
    docName.value = 'untitled'
    parseResult.value = 'New document'
  } catch (e) { parseResult.value = 'Error: ' + (e.message || e) }
}

const exportJSON = () => {
  if (!currentDocument.value) { parseResult.value = 'No document to export'; return }
  const blob = new Blob([JSON.stringify(currentDocument.value, null, 2)], { type: 'application/json' })
  const a = document.createElement('a')
  a.href = URL.createObjectURL(blob)
  a.download = (docName.value || 'document') + '.json'
  a.click()
  URL.revokeObjectURL(a.href)
  parseResult.value = 'JSON exported'
}

const saveGlyFile = async () => {
  const text = mdcInput.value || ''
  if (!text.trim()) { parseResult.value = 'No MDC text to save'; return }
  // Prefer Tauri native dialog when available
  if (isTauri()) {
    try {
      const { save } = await import('@tauri-apps/plugin-dialog')
      const { writeTextFile } = await import('@tauri-apps/plugin-fs')
      const path = await save({
        defaultPath: (docName.value || 'document') + '.gly',
        filters: [{ name: 'JSesh / MDC', extensions: ['gly', 'hie', 'txt', 'mdc'] }]
      })
      if (!path) return
      await writeTextFile(path, text)
      docName.value = path.split(/[/\\\\]/).pop()?.replace(/\.[^.]+$/, '') || docName.value
      parseResult.value = 'Saved: ' + path
      return
    } catch (e) {
      console.warn('Tauri save failed, falling back to browser download:', e)
    }
  }
  const blob = new Blob([text], { type: 'text/plain;charset=utf-8' })
  const a = document.createElement('a')
  a.href = URL.createObjectURL(blob)
  a.download = (docName.value || 'document') + '.gly'
  a.click()
  URL.revokeObjectURL(a.href)
  parseResult.value = 'Saved: ' + (docName.value || 'document') + '.gly'
}

const exportSVG = () => {
  if (!svgOutput.value) { parseResult.value = 'No SVG to export (render first)'; return }
  const blob = new Blob([svgOutput.value], { type: 'image/svg+xml;charset=utf-8' })
  const a = document.createElement('a')
  a.href = URL.createObjectURL(blob)
  a.download = (docName.value || 'document') + '.svg'
  a.click()
  URL.revokeObjectURL(a.href)
  parseResult.value = 'SVG exported'
}

const copyJSON = async () => {
  if (!jsonOutput.value) { parseResult.value = 'No JSON to copy'; return }
  try { await navigator.clipboard.writeText(jsonOutput.value); parseResult.value = 'JSON copied' }
  catch (e) { parseResult.value = 'Copy failed: ' + (e.message || e) }
}

const copyMDC = async () => {
  const text = mdcInput.value || ''
  if (!text.trim()) { parseResult.value = 'No MDC to copy'; return }
  try { await navigator.clipboard.writeText(text); parseResult.value = 'MDC copied' }
  catch (e) { parseResult.value = 'Copy failed: ' + (e.message || e) }
}

const glyFileInput = ref(null)

const isTauri = () => !!window.__TAURI_INTERNALS__

const openGlyFile = async () => {
  // Prefer Tauri native dialog when available
  if (isTauri()) {
    try {
      const { open } = await import('@tauri-apps/plugin-dialog')
      const { readTextFile } = await import('@tauri-apps/plugin-fs')
      const selected = await open({
        multiple: false,
        filters: [{ name: 'JSesh / MDC', extensions: ['gly', 'hie', 'txt', 'mdc'] }]
      })
      if (!selected) return
      const path = typeof selected === 'string' ? selected : selected.path
      const text = await readTextFile(path)
      const name = path.split(/[/\\\\]/).pop() || 'document'
      await openMdcText(text, name)
      return
    } catch (e) {
      console.warn('Tauri open failed, falling back to browser picker:', e)
    }
  }
  if (glyFileInput.value) glyFileInput.value.click()
}

function decodeMacRoman(bytes) {
  // Mac OS Roman upper half (0x80-0xFF)
  const hi = [
    0x00C4,0x00C5,0x00C7,0x00C9,0x00D1,0x00D6,0x00DC,0x00E1,0x00E0,0x00E2,0x00E4,0x00E3,0x00E5,0x00E7,0x00E9,0x00E8,
    0x00EA,0x00EB,0x00ED,0x00EC,0x00EE,0x00EF,0x00F1,0x00F3,0x00F2,0x00F4,0x00F6,0x00F5,0x00FA,0x00F9,0x00FB,0x00FC,
    0x2020,0x00B0,0x00A2,0x00A3,0x00A7,0x2022,0x00B6,0x00DF,0x00AE,0x00A9,0x2122,0x00B4,0x00A8,0x2260,0x00C6,0x00D8,
    0x221E,0x00B1,0x2264,0x2265,0x00A5,0x00B5,0x2202,0x2211,0x220F,0x03C0,0x222B,0x00AA,0x00BA,0x03A9,0x00E6,0x00F8,
    0x00BF,0x00A1,0x00AC,0x221A,0x0192,0x2248,0x2206,0x00AB,0x00BB,0x2026,0x00A0,0x00C0,0x00C3,0x00D5,0x0152,0x0153,
    0x2013,0x2014,0x201C,0x201D,0x2018,0x2019,0x00F7,0x25CA,0x00FF,0x0178,0x2044,0x20AC,0x2039,0x203A,0xFB01,0xFB02,
    0x2021,0x00B7,0x201A,0x201E,0x2030,0x00C2,0x00CA,0x00C1,0x00CB,0x00C8,0x00CD,0x00CE,0x00CF,0x00CC,0x00D3,0x00D4,
    0xF8FF,0x00D2,0x00DA,0x00DB,0x00D9,0x0131,0x02C6,0x02DC,0x00AF,0x02D8,0x02D9,0x02DA,0x00B8,0x02DD,0x02DB,0x02C7
  ]
  let out = ''
  for (let i = 0; i < bytes.length; i++) {
    const b = bytes[i]
    out += b < 0x80 ? String.fromCharCode(b) : String.fromCharCode(hi[b - 0x80])
  }
  return out
}

function decodeTextFile(buffer) {
  // Try UTF-8 first.
  try {
    const utf8 = new TextDecoder('utf-8', { fatal: true }).decode(buffer)
    return utf8
  } catch {}
  // Fallback: MacRoman (common for old JSesh .gly files), then Windows-1252.
  try {
    const bytes = new Uint8Array(buffer)
    // Heuristic: if it looks like MacRoman text with common high bytes, prefer MacRoman.
    return decodeMacRoman(bytes)
  } catch {}
  try {
    return new TextDecoder('windows-1252').decode(buffer)
  } catch {}
  return new TextDecoder('utf-8').decode(buffer)
}

function stripJSeshHeaderForRust(text) {
  // JSesh .gly files may start with ++JSesh_Info / ++JSesh_... header lines.
  const lines = text.split(/\r?\n/)
  let i = 0
  while (i < lines.length && lines[i].startsWith('++')) i++
  return i > 0 ? lines.slice(i).join('\n') : text
}

const openMdcText = async (text, name) => {
  mdcInput.value = text
  docName.value = (name || 'document').replace(/\.[^.]+$/, '')
  parseResult.value = 'Opened: ' + (name || 'document') + ' (' + text.length + ' chars)'
  // Render first (JSesh renderer handles JSesh headers / MDC)
  await renderJSeshSVG()
  parseResult.value = 'Opened: ' + (name || 'document') + ' (' + text.length + ' chars) - rendered'
  // Also try to parse into the Rust model for JSON/undo model state (best-effort, skip for large texts)
  const mdcForRust = stripJSeshHeaderForRust(text).trim() || text
  if (mdcForRust.length <= 4000) {
    try {
      const r = await invoke('parse_mdc_command', { mdc: mdcForRust })
      const doc = JSON.parse(r)
      pushUndoState()
      currentDocument.value = doc
      jsonOutput.value = JSON.stringify(doc, null, 2)
      saveLocal('jsesh_current_doc', doc)
    } catch (e) {
      console.warn('Rust parse after open failed (render still ok):', e)
      parseResult.value = 'Opened: ' + (name || 'document') + ' (rendered; model parse skipped)'
    }
  } else {
    jsonOutput.value = '(Model parse skipped for large text; rendering uses JSesh renderer.)'
    parseResult.value = 'Opened: ' + (name || 'document') + ' (' + text.length + ' chars) - rendered (large text: model parse skipped)'
  }
}

const onDragOver = () => {}

const onDrop = async (event) => {
  const file = event.dataTransfer?.files?.[0]
  if (!file) return
  try {
    const buffer = await file.arrayBuffer()
    const text = decodeTextFile(buffer)
    await openMdcText(text, file.name)
  } catch (e) {
    parseResult.value = 'Error opening dropped file: ' + (e.message || e)
    console.error('drop open error:', e)
  }
}

const onGlyFileSelected = async (event) => {
  const file = event.target.files && event.target.files[0]
  if (!file) return
  try {
    const buffer = await file.arrayBuffer()
    const text = decodeTextFile(buffer)
    await openMdcText(text, file.name)
  } catch (e) {
    parseResult.value = 'Error opening file: ' + (e.message || e)
    console.error('openGlyFile error:', e)
  } finally {
    event.target.value = ''
  }
}

const clearDocument = async () => {
  pushUndoState()
  try {
    currentDocument.value = JSON.parse(await invoke('create_empty_document_command', {}))
    jsonOutput.value = JSON.stringify(currentDocument.value, null, 2)
    svgOutput.value = ''
    localStorage.removeItem('jsesh_current_doc')
    parseResult.value = 'Document cleared'
    docName.value = 'untitled'
  } catch (e) { parseResult.value = 'Error clearing: ' + (e.message || e) }
}

// ============================================================
// SVG Rendering (Step 3: placeholder + Step 7: real hieroglyphs via jsesh-js)
// ============================================================

// Step 7: real hieroglyph rendering using @jsesh/core + @jsesh/glyphs
let jseshGlyphs = null
let renderToSvgFn = null

async function getJSeshRenderer() {
  if (!renderToSvgFn) {
    const core = await import('@jsesh/core')
    renderToSvgFn = core.renderToSvg
  }
  if (!jseshGlyphs) {
    const glyphs = await import('@jsesh/glyphs')
    // Prefer stable public path (works in dev + production build).
    // jsesh-rust/public/glyphs-data is a junction to jsesh-js/packages/glyphs/data.
    const candidates = [
      new URL('glyphs-data/', window.location.origin + import.meta.env.BASE_URL).href,
    ]
    // Fallback: resolve data dir relative to this source file (Vite serves via fs.allow)
    try {
      const indexUrl = new URL('../../../jsesh-js/packages/glyphs/data/glyph-index.json', import.meta.url).href
      candidates.push(indexUrl.replace(/glyph-index\.json$/, ''))
    } catch {}
    // Last resort: package default (may fail when Vite prebundles deps)
    candidates.push(undefined)

    let lastErr
    for (const base of candidates) {
      try {
        jseshGlyphs = await glyphs.loadGlyphProvider(base)
        console.log('Glyph provider loaded from', base ?? '(default)')
        lastErr = null
        break
      } catch (e) {
        lastErr = e
        console.warn('Glyph provider load failed for', base ?? '(default)', e)
      }
    }
    if (!jseshGlyphs) throw lastErr || new Error('Could not load glyph data')
  }
  return { renderToSvgFn, glyphs: jseshGlyphs }
}

const renderJSeshSVG = async () => {
  // Render real hieroglyphs from MdC text using jsesh-js @jsesh/core pipeline
  const source = (mdcInput.value || '').trim() || 'A1 A2 G17'
  isRendering.value = true
  parseResult.value = jseshGlyphs ? 'Rendering hieroglyphs...' : 'Loading glyph data & rendering...'
  try {
    const { renderToSvgFn, glyphs } = await getJSeshRenderer()
    const svg = await renderToSvgFn(source, { glyphs, cadratHeight: 60 })
    svgOutput.value = svg
    const label = source.length > 80 ? source.slice(0, 80) + '... (' + source.length + ' chars)' : source
    parseResult.value = 'Rendered: ' + label
    console.log('JSesh renderToSvg output:', (svg || '').slice(0, 200))
  } catch (e) {
    const msg = typeof e === 'string' ? e : (e?.message || e?.toString?.() || JSON.stringify(e) || 'Unknown error');
    parseResult.value = 'Render error: ' + msg;
    console.error('renderJSeshSVG error:', e, msg);
    // Fallback to placeholder SVG rendering only for small docs
    if (currentDocument.value && source.length < 2000) {
      try { await renderSVG() } catch {}
    }
  } finally {
    isRendering.value = false
  }
}

const renderSVG = async () => {
  if (!currentDocument.value) { parseResult.value = 'No document. Parse MDC first.'; return }
  try {
    const r = await invoke('render_to_svg', { modelJson: JSON.stringify(currentDocument.value) })
    svgOutput.value = r
    parseResult.value = 'SVG rendered!'
    console.log('SVG output:', r.slice(0, 200))
  } catch (e) {
    const msg = typeof e === 'string' ? e : (e?.message || e?.toString?.() || JSON.stringify(e) || 'Unknown error');
    parseResult.value = 'SVG error: ' + msg;
    svgOutput.value = '';
    console.error('renderSVG error:', e, msg);
  }
}

// ============================================================
// Undo/Redo
// ============================================================
const pushUndoState = () => {
  if (currentDocument.value) {
    undoStack.value.push(JSON.parse(JSON.stringify(currentDocument.value)))
    redoStack.value = []
    if (undoStack.value.length > 50) undoStack.value.shift()
  }
}

const undo = () => {
  if (!undoStack.value.length) { parseResult.value = 'Nothing to undo'; return }
  if (currentDocument.value) redoStack.value.push(JSON.parse(JSON.stringify(currentDocument.value)))
  currentDocument.value = undoStack.value.pop()
  jsonOutput.value = JSON.stringify(currentDocument.value, null, 2)
  svgOutput.value = ''
  saveLocal('jsesh_current_doc', currentDocument.value)
  parseResult.value = 'Undone'
}

const redo = () => {
  if (!redoStack.value.length) { parseResult.value = 'Nothing to redo'; return }
  if (currentDocument.value) undoStack.value.push(JSON.parse(JSON.stringify(currentDocument.value)))
  currentDocument.value = redoStack.value.pop()
  jsonOutput.value = JSON.stringify(currentDocument.value, null, 2)
  svgOutput.value = ''
  saveLocal('jsesh_current_doc', currentDocument.value)
  parseResult.value = 'Redone'
}

// ============================================================
// Document Management
// ============================================================
const saveDocument = () => {
  if (!currentDocument.value) { parseResult.value = 'No document to save'; return }
  docName.value = docName.value || 'untitled'
  saveLocal('jsesh_saved_docs_' + docName.value, currentDocument.value)
  saveLocal('jsesh_current_doc', currentDocument.value)
  parseResult.value = 'Document saved: ' + docName.value
}

const loadDocument = () => {
  const doc = loadLocal('jsesh_current_doc')
  if (doc) { pushUndoState(); currentDocument.value = doc; jsonOutput.value = JSON.stringify(doc, null, 2); svgOutput.value = ''; parseResult.value = 'Loaded'; docName.value = 'loaded' }
  else parseResult.value = 'No saved document found'
}

const saveLocal = (k, v) => { try { localStorage.setItem(k, JSON.stringify(v)) } catch {} }
const loadLocal = (k) => { try { const v = localStorage.getItem(k); return v ? JSON.parse(v) : null } catch { return null } }
</script>

<style>
* { box-sizing: border-box; margin: 0; padding: 0; }
body { font-family: "Segoe UI", Tahoma, Arial, sans-serif; background: #d4d0c8; color: #222; font-size: 13px; }
.app { display: flex; flex-direction: column; height: 100vh; }

/* Menu bar */
.menubar { display: flex; align-items: center; gap: 2px; background: #ece9d8; border-bottom: 1px solid #aca899; padding: 2px 6px; min-height: 28px; }
.menu-title { font-weight: bold; color: #5a3a1a; margin-right: 10px; padding: 2px 6px; }
.menu-group { position: relative; }
.menu-item { padding: 4px 8px; cursor: default; border: 1px solid transparent; border-radius: 2px; display: inline-block; }
.menu-group:hover .menu-item { background: #dbeafe; border-color: #7da2ce; }
.menu-dropdown { display: none; position: absolute; top: 100%; left: 0; background: #f5f5f5; border: 1px solid #aca899; min-width: 170px; z-index: 50; box-shadow: 2px 2px 4px rgba(0,0,0,0.2); }
.menu-group:hover .menu-dropdown { display: block; }
.menu-dropdown button { display: block; width: 100%; text-align: left; padding: 6px 12px; border: none; background: transparent; cursor: pointer; font-size: 13px; }
.menu-dropdown button:hover:not(:disabled) { background: #316ac5; color: #fff; }
.menu-dropdown button:disabled { color: #999; }
.menu-spacer { flex: 1; }
.menu-doc { color: #555; font-size: 12px; padding-right: 6px; }

/* Toolbar */
.toolbar { display: flex; align-items: center; gap: 6px; padding: 4px 8px; background: #f0f0f0; border-bottom: 1px solid #aca899; flex-wrap: wrap; }
.tb { padding: 4px 10px; border: 1px solid #aca899; background: #f5f4f2; cursor: pointer; border-radius: 2px; font-size: 12px; color: #222; }
.tb:hover:not(:disabled) { background: #e5f1fb; border-color: #7da2ce; }
.tb:disabled { color: #999; cursor: default; }
.tb.primary { background: #e8f0fb; border-color: #7da2ce; }
.tb-sep { width: 1px; height: 22px; background: #aca899; margin: 0 2px; }
.tb-label { font-size: 12px; color: #444; }
.tb-mdc { flex: 1; min-width: 180px; max-width: 420px; padding: 4px 6px; border: 1px solid #7f9db9; font-size: 13px; font-family: Consolas, "Courier New", monospace; }

/* Workspace */
.workspace { display: grid; grid-template-columns: 280px 1fr 320px; gap: 6px; padding: 6px; flex: 1; min-height: 0; }
.palette-pane, .editor-pane, .model-pane { background: #f5f5f5; border: 1px solid #aca899; display: flex; flex-direction: column; min-height: 0; }
.pane-title { background: linear-gradient(#ece9d8, #d8d4c8); padding: 5px 8px; font-weight: bold; border-bottom: 1px solid #aca899; font-size: 12px; color: #333; }
.pane-title-row { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
.zoom-controls { display: inline-flex; align-items: center; gap: 4px; }
.zoom-label { min-width: 52px; text-align: center; }
.pane-subtitle { padding: 6px 8px 4px; font-weight: bold; font-size: 11px; color: #555; border-top: 1px solid #ddd; background: #efefef; }

/* Palette */
.palette-search { display: flex; gap: 4px; padding: 6px; border-bottom: 1px solid #ddd; }
.palette-search input { flex: 1; padding: 4px 6px; border: 1px solid #7f9db9; font-size: 12px; }
.family-bar { display: flex; flex-wrap: wrap; gap: 2px; padding: 6px; border-bottom: 1px solid #ddd; background: #ece9d8; }
.family-btn { width: 22px; height: 22px; padding: 0; font-size: 10px; border: 1px solid #aca899; background: #f5f4f2; cursor: pointer; }
.family-btn:hover, .family-btn.active { background: #316ac5; color: #fff; border-color: #316ac5; }
.sign-grid { display: grid; grid-template-columns: repeat(5, 1fr); gap: 3px; padding: 6px; overflow: auto; min-height: 180px; max-height: 320px; align-content: start; background: #fff; border-bottom: 1px solid #ddd; }
.sign-btn { display: flex; flex-direction: column; align-items: center; justify-content: center; min-height: 44px; padding: 2px; border: 1px solid #d4d0c8; background: #fff; cursor: pointer; }
.sign-btn:hover { background: #fff8dc; border-color: #c9a227; }
.sign-glyph { font-size: 22px; line-height: 1.1; min-height: 24px; color: #222; }
.sign-code { font-size: 9px; color: #666; }
.palette-info { padding-bottom: 6px; }
.sign-info-row { display: flex; gap: 4px; padding: 6px 8px; align-items: center; }
.sign-code-input { width: 80px; padding: 4px 6px; border: 1px solid #7f9db9; font-family: Consolas, monospace; }
.sign-info { margin: 0 8px; padding: 6px; background: #fff; border: 1px solid #ddd; min-height: 72px; max-height: 140px; overflow: auto; font-size: 11px; white-space: pre-wrap; }

/* Editor */
.editor-pane { min-width: 0; }
.editor-canvas { flex: 1; min-height: 260px; overflow: auto; background: #fff; border-bottom: 1px solid #aca899; padding: 16px; }
.svg-preview { display: inline-block; min-width: 100%; }
.svg-preview :deep(svg) { max-width: 100%; height: auto; display: block; }
.empty-editor { color: #666; padding: 30px 10px; text-align: center; }
.empty-editor .muted { color: #888; margin-top: 6px; font-size: 12px; }
.empty-editor code { background: #f0f0f0; padding: 1px 4px; border: 1px solid #ddd; }
.editor-split { display: grid; grid-template-columns: 1fr 1fr; gap: 0; border-top: 1px solid #aca899; min-height: 220px; }
.editor-block { display: flex; flex-direction: column; min-width: 0; border-right: 1px solid #ddd; }
.editor-block:last-child { border-right: none; }
.mdc-textarea { flex: 1; min-height: 90px; margin: 8px; padding: 8px; border: 1px solid #7f9db9; font-family: Consolas, "Courier New", monospace; font-size: 13px; resize: vertical; }
.row { display: flex; gap: 6px; padding: 0 8px 8px; align-items: center; flex-wrap: wrap; }
.jsesh-editor-host { display: block; width: calc(100% - 16px); height: 180px; margin: 8px; border: 1px solid #7f9db9; background: #fff; }

/* Model pane */
.model-actions { display: flex; gap: 4px; padding: 6px 8px; border-bottom: 1px solid #ddd; flex-wrap: wrap; }
.result-box { margin: 0 8px; padding: 6px; background: #fff; border: 1px solid #ddd; min-height: 48px; max-height: 90px; overflow: auto; font-size: 11px; white-space: pre-wrap; }
.json-box { margin: 0 8px 8px; padding: 6px; background: #fff; border: 1px solid #ddd; flex: 1; min-height: 120px; overflow: auto; font-size: 10px; white-space: pre-wrap; }

/* Status bar */
.statusbar { display: flex; justify-content: space-between; gap: 10px; padding: 3px 8px; background: #ece9d8; border-top: 1px solid #aca899; font-size: 11px; color: #444; }
.status-right { color: #666; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; max-width: 50%; }

@media (max-width: 1100px) {
  .workspace { grid-template-columns: 260px 1fr; }
  .model-pane { grid-column: 1 / -1; }
}
@media (max-width: 800px) {
  .workspace { grid-template-columns: 1fr; }
  .editor-split { grid-template-columns: 1fr; }
}
</style>
