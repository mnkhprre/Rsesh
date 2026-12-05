<template>
  <div class="app-container">
    <header>
      <h1>JSesh Rust Port</h1>
      <p>Egyptian Hieroglyphic Editor - Tauri + Rust</p>
    </header>

    <main>
      <div class="sidebar">
        <div class="panel">
          <h3>MDC Parser</h3>
          <div class="input-group">
            <input v-model="mdcInput" type="text" placeholder="A1 A2 G17" @keydown.enter="parseMDC" class="mdc-input" />
            <button @click="parseMDC" class="btn-primary">Parse</button>
          </div>
          <div class="result-area"><p><strong>Result:</strong> {{ parseResult }}</p></div>
        </div>

        <div class="panel">
          <h3>Sign Information</h3>
          <div class="input-group">
            <input v-model="signCode" type="text" placeholder="A1" @keydown.enter="getSignInfo" class="sign-input" />
            <button @click="getSignInfo" class="btn-primary">Get Info</button>
          </div>
          <div class="result-area"><p><strong>Sign:</strong> {{ signResult }}</p></div>
        </div>

        <div class="panel">
          <h3>Sign Search</h3>
          <div class="input-group">
            <input v-model="searchPattern" type="text" placeholder="determinative" @keydown.enter="searchSigns" class="sign-input" />
            <button @click="searchSigns" class="btn-primary">Search</button>
          </div>
          <div class="result-area">
            <p><strong>Matches:</strong> {{ searchCount }} signs found</p>
            <div v-if="searchResults.length" class="search-results">
              <span v-for="(r, i) in searchResults" :key="i" class="result-tag">{{ r.code }} ({{ r.name_en }})</span>
            </div>
          </div>
        </div>

        <div class="panel">
          <h3>Sign Palette</h3>
          <div class="palette-grid">
            <button v-for="s in paletteSigns" :key="s.code" @click="addSignToDocument(s.code)" class="sign-palette-btn" :title="s.name_en + ' (' + s.code + ')'">
              <span class="sign-code">{{ s.code }}</span><span class="sign-name">{{ s.name_en }}</span>
            </button>
          </div>
        </div>

        <div class="panel">
          <h3>Document</h3>
          <input v-model="docName" type="text" placeholder="Document name" class="mdc-input" />
          <button @click="saveDocument" class="btn">💾 Save</button>
          <button @click="loadDocument" class="btn">📂 Load</button>
          <button @click="clearDocument" class="btn-small">Clear</button>
        </div>
      </div>

      <div class="main-content">
        <h2>JSesh Hieroglyphic Editor</h2>

        <!-- Step 6: jsesh-js Web Component integration -->
        <div class="jsesh-js-panel">
          <h3>jsesh-js Editor (TypeScript)</h3>
          <jsesh-editor style="width:100%; height:300px; border:1px solid #ddd; border-radius:8px; display:block;"></jsesh-editor>
        </div>

        <div class="toolbar">
          <button @click="undo" class="btn-small">↶ Undo</button>
          <button @click="redo" class="btn-small">↷ Redo</button>
          <button @click="removeLastHieroglyph" class="btn-small">⌫ Remove Last</button>
          <button @click="renderJSeshSVG" class="btn-small btn-render" :disabled="isRendering">{{ isRendering ? 'Rendering...' : 'Render Hieroglyphs' }}</button>
          <button @click="renderSVG" class="btn-small btn-secondary" title="Rust placeholder SVG (debug)">Placeholder SVG</button>
        </div>

        <div class="editor-area">
          <p>Enter MDC codes and render real Egyptian hieroglyphs.</p>
          <p class="hint">Try: <code>A1 A2 G17</code>, <code>G17 F35 D21</code></p>
        </div>

        <div v-if="svgOutput" class="svg-preview">
          <h3>SVG Rendering</h3>
          <div class="svg-container" v-html="svgOutput"></div>
        </div>

        <div class="output-area">
          <h3>Parsed Output (JSON)</h3>
          <pre v-if="jsonOutput" class="json-preview">{{ jsonOutput }}</pre>
          <p v-else class="hint">Enter MDC codes above to see the parsed result.</p>
        </div>

        <div v-if="currentDocument" class="document-info">
          <h3>Current Document</h3>
          <p>Top Items: {{ currentDocument.top_items?.length || 0 }}</p>
          <p>Metadata: {{ currentDocument.metadata?.title || 'No title' }}</p>
        </div>
      </div>
    </main>

    <footer><p>JSesh Rust Port • Tauri v2 • Rust • Vue.js</p></footer>
  </div>
</template>

<script setup>
import { ref, onMounted } from 'vue'
import { invoke } from '@tauri-apps/api/core'

const mdcInput = ref('A1 A2 G17')
const signCode = ref('A1')
const parseResult = ref('')
const signResult = ref('')
const jsonOutput = ref('')
const svgOutput = ref('')
const isRendering = ref(false)

onMounted(() => {
  // Auto-render the default MDC on startup
  renderJSeshSVG()
})
const searchPattern = ref('')
const searchCount = ref(0)
const searchResults = ref([])
const docName = ref('untitled')
const currentDocument = ref(null)
const undoStack = ref([])
const redoStack = ref([])

const paletteSigns = ref([
  { code: 'A1', name_en: 'vulture' }, { code: 'A2', name_en: 'ibis' },
  { code: 'D4', name_en: 'eye' }, { code: 'D21', name_en: 'jar' },
  { code: 'F35', name_en: 'bee' }, { code: 'G17', name_en: 'window-bolt' },
  { code: 'N35', name_en: 'water' }, { code: 'R8', name_en: 'altar' },
  { code: 'X1', name_en: 'bread' }, { code: 'Z1', name_en: 'stroke' },
  { code: 'N5', name_en: 'sun' }, { code: 'N14', name_en: 'moon' },
  { code: 'M17', name_en: 'reed' }, { code: 'M23', name_en: 'sedge' },
])

const parseMDC = async () => {
  try {
    const r = await invoke('parse_mdc_command', { mdc: mdcInput.value })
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

const searchSigns = async () => {
  const p = searchPattern.value.toLowerCase()
  const all = [
    { code: 'A1', name_en: 'vulture', category: 'Determinative' }, { code: 'A2', name_en: 'ibis', category: 'Determinative' },
    { code: 'A3', name_en: 'man', category: 'Determinative' }, { code: 'D4', name_en: 'eye', category: 'Determinative' },
    { code: 'D21', name_en: 'jar', category: 'Number' }, { code: 'F35', name_en: 'bee', category: 'Phonetic' },
    { code: 'G17', name_en: 'window-bolt', category: 'Phonetic' }, { code: 'N35', name_en: 'water ripple', category: 'Determinative' },
    { code: 'R8', name_en: 'altar', category: 'Determinative' }, { code: 'X1', name_en: 'bread', category: 'Determinative' },
    { code: 'Z1', name_en: 'stroke', category: 'Determinative' },
  ]
  const filtered = all.filter(s => s.code.toLowerCase().includes(p) || s.name_en.toLowerCase().includes(p) || s.category.toLowerCase().includes(p))
  searchCount.value = filtered.length
  searchResults.value = filtered.slice(0, 10)
}

const addSignToDocument = async (code) => {
  try {
    if (!currentDocument.value) { currentDocument.value = JSON.parse(await invoke('create_empty_document_command', {})) }
    pushUndoState()
    const r = await invoke('add_hieroglyph_command', { modelJson: JSON.stringify(currentDocument.value), code })
    currentDocument.value = JSON.parse(r)
    jsonOutput.value = JSON.stringify(currentDocument.value, null, 2)
    svgOutput.value = ''
    saveLocal('jsesh_current_doc', currentDocument.value)
    parseResult.value = 'Added ' + code
  } catch (e) { parseResult.value = 'Error adding sign: ' + (e.message || e) }
}

const removeLastHieroglyph = async () => {
  if (!currentDocument.value?.top_items?.length) { parseResult.value = 'No items to remove'; return }
  try {
    pushUndoState()
    const items = currentDocument.value.top_items
    const last = [...items].reverse().find(i => i.Hieroglyph)
    if (last?.Hieroglyph) {
      const r = await invoke('remove_hieroglyph_command', { modelJson: JSON.stringify(currentDocument.value), id: last.Hieroglyph.id })
      currentDocument.value = JSON.parse(r)
      jsonOutput.value = JSON.stringify(currentDocument.value, null, 2)
      svgOutput.value = ''
      saveLocal('jsesh_current_doc', currentDocument.value)
      parseResult.value = 'Removed last hieroglyph'
    }
  } catch (e) { parseResult.value = 'Error removing: ' + (e.message || e) }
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
    parseResult.value = 'Rendered: ' + source
    console.log('JSesh renderToSvg output:', svg.slice(0, 200))
  } catch (e) {
    const msg = typeof e === 'string' ? e : (e?.message || e?.toString?.() || JSON.stringify(e) || 'Unknown error');
    parseResult.value = 'Render error: ' + msg;
    console.error('renderJSeshSVG error:', e, msg);
    // Fallback to placeholder SVG rendering
    if (currentDocument.value) {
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

<style scoped>
.app-container { min-height:100vh; font-family:system-ui,-apple-system,sans-serif; background:#f0f2f5; color:#333; }
header { background:#2c3e50; color:white; padding:1rem 2rem; text-align:center; }
header h1 { margin:0; font-size:1.5rem; }
header p { margin:.5rem 0 0; opacity:.8; }
main { display:flex; max-width:1200px; margin:0 auto; padding:2rem; }
.sidebar { width:300px; flex-shrink:0; margin-right:2rem; }
.panel { background:white; border-radius:8px; padding:1.5rem; margin-bottom:1.5rem; box-shadow:0 2px 4px rgba(0,0,0,.05); }
.panel h3 { margin-top:0; margin-bottom:1rem; padding-bottom:.5rem; border-bottom:1px solid #eee; color:#2c3e50; }
.input-group { margin-bottom:1rem; }
.mdc-input,.sign-input { width:100%; padding:.5rem; border:1px solid #ddd; border-radius:4px; font-size:1rem; margin-bottom:.5rem; box-sizing:border-box; }
.btn-primary { background:#3498db; color:white; border:none; padding:.5rem 1rem; border-radius:4px; font-size:1rem; cursor:pointer; width:100%; }
.btn-primary:hover { background:#2980b9; }
.btn { background:#27ae60; color:white; border:none; padding:.5rem 1rem; border-radius:4px; font-size:1rem; cursor:pointer; width:100%; margin-bottom:.5rem; }
.btn:hover { background:#219156; }
.btn-small { background:#95a5a6; color:white; border:none; padding:.3rem .6rem; border-radius:4px; font-size:.85rem; cursor:pointer; margin:.25rem; }
.btn-small:hover { background:#7f8c8d; }
.btn-render { background:#e67e22; }
.btn-render:hover { background:#d35400; }
.result-area { margin-top:1rem; padding-top:1rem; border-top:1px solid #eee; font-family:monospace; font-size:.9rem; }
.main-content { flex:1; }
.toolbar { display:flex; gap:.5rem; margin-bottom:1rem; flex-wrap:wrap; }
.editor-area { background:#f8f9fa; padding:1.5rem; border-radius:8px; margin-bottom:1.5rem; text-align:center; }
.hint { color:#666; font-style:italic; }
.output-area { background:white; border:1px solid #ddd; border-radius:8px; padding:1.5rem; }
.json-preview { background:#f8f9fa; padding:1rem; border-radius:4px; overflow-x:auto; font-family:monospace; font-size:.85rem; line-height:1.4; white-space:pre-wrap; max-height:400px; border:1px solid #e0e0e0; }
.document-info { background:#e8f6ff; border:1px solid #b3e5fc; border-radius:8px; padding:1rem; margin:1rem 0; }
.document-info p { margin:.25rem 0; font-size:.9rem; }
.search-results { margin-top:.5rem; display:flex; flex-wrap:wrap; gap:.25rem; }
.result-tag { background:#e3f2fd; padding:.25rem .5rem; border-radius:4px; font-size:.8rem; font-family:monospace; }
.palette-grid { display:grid; grid-template-columns:repeat(3,1fr); gap:.5rem; }
.sign-palette-btn { background:#f8f9fa; border:1px solid #ddd; border-radius:4px; padding:.5rem; cursor:pointer; text-align:center; font-size:.75rem; transition:all .2s; }
.sign-palette-btn:hover { background:#e3f2fd; border-color:#3498db; transform:scale(1.05); }
.sign-code { display:block; font-weight:bold; font-family:monospace; }
.sign-name { display:block; color:#666; font-size:.7rem; }
.svg-preview { margin:1rem 0; padding:1.5rem; background:white; border:2px solid #e67e22; border-radius:8px; }
.svg-container { display:flex; justify-content:center; align-items:center; min-height:100px; }
.footer { text-align:center; padding:1rem 2rem; color:#666; font-size:.85rem; margin-top:2rem; border-top:1px solid #eee; }
</style>