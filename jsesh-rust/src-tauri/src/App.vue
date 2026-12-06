<template>
  <div class="app" :class="{ 'theme-dark': appPreferences.other.theme === 'DARK' }" @dragover.prevent="onDragOver" @drop.prevent="onDrop">
    <input ref="glyFileInput" type="file" accept=".gly,.hie,.txt,.mdc" style="display:none" @change="onGlyFileSelected" />
    <!-- Menu bar (JSesh-like) -->
    <div class="menubar">
      <div class="menu-group">
        <span class="menu-title">JSesh</span>
        <div class="menu-dropdown">
          <button @click="openPreferences">Preferences...</button>
        </div>
      </div>
      <div class="menu-group">
        <span class="menu-item">File</span>
        <div class="menu-dropdown">
          <button @click="newDocument">New</button>
          <button @click="openGlyFile">Open .gly file...</button>
          <button @click="saveCurrentFile">Save</button>
          <button @click="saveGlyFile">Save As...</button>
          <div class="menu-submenu">
            <button :disabled="recentFiles.length === 0">Open Recent ▸</button>
            <div class="menu-submenu-items">
              <button v-if="recentFiles.length === 0" disabled>No recent files</button>
              <button v-for="path in recentFiles" :key="path" @click="openRecentFile(path)">{{ recentFileLabel(path) }}</button>
              <button @click="clearRecentFiles" :disabled="recentFiles.length === 0">Clear Recent Files</button>
            </div>
          </div>
          <button @click="exportSVG">Export SVG</button>
          <button @click="openBitmapExport">Export bitmap...</button>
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
          <button @click="prepareToAddGlossaryEntry" :disabled="selectedItemCount === 0">Add selection to glossary...</button>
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
      <div class="menu-group">
        <span class="menu-item">Tools</span>
        <div class="menu-dropdown">
          <button @click="openGlossaryEditor">Glossary...</button>
          <button @click="showSignInfoEditor = true">Sign information editor...</button>
        </div>
      </div>
      <div class="menu-group">
        <span class="menu-item">Help</span>
        <div class="menu-dropdown">
          <button @click="showAbout = true">About JSesh</button>
        </div>
      </div>
      <div class="menu-spacer"></div>
      <div class="menu-doc">Document: {{ docName }}{{ isDirty ? ' *' : '' }}</div>
    </div>

    <!-- Toolbar -->
    <div class="toolbar">
      <button class="tb" @click="newDocument" title="New">New</button>
      <button class="tb" @click="openGlyFile" title="Open .gly file">Open .gly</button>
      <button class="tb" @click="saveCurrentFile" title="Save .gly">Save .gly</button>
      <button class="tb" @click="exportSVG" title="Export SVG">Export SVG</button>
      <button class="tb" @click="openBitmapExport" title="Export bitmap">Export bitmap</button>
      <span class="tb-sep"></span>
      <button class="tb" @click="undo" :disabled="undoStack.length === 0" title="Undo">Undo</button>
      <button class="tb" @click="redo" :disabled="redoStack.length === 0" title="Redo">Redo</button>
      <span class="tb-sep"></span>
      <label class="tb-label">MDC</label>
      <input v-model="mdcInput" type="text" class="tb-mdc" placeholder="A1 A2 G17" @input="markDocumentDirty" @keydown.enter="parseMDC" />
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
            :title="signTooltip(s)"
            draggable="true"
            @click="selectSign(s.code)"
            @dragstart="startSignDrag($event, s.code)"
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
            <textarea v-model="mdcInput" class="mdc-textarea" rows="4" placeholder="A1 A2 G17" @input="markDocumentDirty"></textarea>
            <div class="row">
              <button class="tb primary" @click="parseMDC">Parse &amp; Render</button>
              <button class="tb" @click="renderJSeshSVG" :disabled="isRendering">{{ isRendering ? 'Rendering...' : 'Render only' }}</button>
              <button class="tb" @click="copyMDC">Copy MDC</button>
              <button class="tb" @click="renderSVG" title="Rust placeholder SVG (debug)">Placeholder SVG</button>
            </div>
          </div>
          <div class="editor-block">
            <div class="pane-subtitle">jsesh-js editor (WYSIWYG component)</div>
            <div v-if="appPreferences.other.arrowKeyPolicy !== 'VISUAL'" class="row arrow-policy-controls">
              <button
                v-if="appPreferences.other.arrowKeyPolicy === 'LOGICAL_SWITCHABLE'"
                class="tb"
                @click="toggleEditorArrowDirection"
              >Arrow direction: {{ editorArrowDirection === 'LEFT_TO_RIGHT' ? 'Left to right' : 'Right to left' }}</button>
              <span v-else class="muted">Logical arrow direction: {{ editorArrowDirection === 'LEFT_TO_RIGHT' ? 'Left to right' : 'Right to left' }}</span>
            </div>
            <jsesh-editor
              ref="wysiwygEditor"
              class="jsesh-editor-host"
              @jsesh-change="updateWysiwygSelection"
            ></jsesh-editor>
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

    <div v-if="showAbout" class="about-backdrop" @click.self="showAbout = false">
      <section
        class="about-dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="about-title"
        @keydown.esc="showAbout = false"
      >
        <button class="about-close" aria-label="Close About JSesh" @click="showAbout = false">×</button>
        <div class="about-brand">JSesh</div>
        <h2 id="about-title">About JSesh</h2>
        <p class="about-version">Version {{ appVersion }} · Rust + Tauri</p>
        <p>A hieroglyphic text editor using the Manuel de Codage encoding.</p>
        <p>JSesh was primarily developed by Serge Rosmorduc. Most JSesh hieroglyph fonts were drawn by Serge J.-P. Thomas.</p>
        <p>JSesh source code is distributed under the CeCILL-C license.</p>
        <a href="https://jsesh.qenherkhopeshef.org/" target="_blank" rel="noreferrer">JSesh website</a>
        <button class="about-done" @click="showAbout = false">Close</button>
      </section>
    </div>

    <div v-if="showPreferences" class="about-backdrop" @click.self="showPreferences = false">
      <section
        class="preferences-dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="preferences-title"
        @keydown.esc="showPreferences = false"
      >
        <button class="about-close" aria-label="Close preferences" @click="showPreferences = false">×</button>
        <h2 id="preferences-title">Application Preferences</h2>
        <div class="preferences-tabs" role="tablist" aria-label="Preference categories">
          <button
            v-for="tab in preferenceTabs"
            :key="tab.id"
            role="tab"
            :aria-selected="preferencesTab === tab.id"
            :class="{ active: preferencesTab === tab.id }"
            @click="preferencesTab = tab.id"
          >{{ tab.label }}</button>
        </div>

        <div v-if="preferencesTab === 'export'" class="preferences-content">
          <h3>Export</h3>
          <p class="preferences-note">These are the Java application’s RTF export defaults. RTF/PDF export is not yet available in this Rust port.</p>
          <label>RTF picture grouping
            <select v-model="preferencesDraft.export.granularity">
              <option value="large-picture">One large picture</option>
              <option value="grouped-cadrats">Grouped quadrats</option>
              <option value="picture-per-cadrat">One picture per quadrat</option>
            </select>
          </label>
          <label>RTF graphic format
            <select v-model="preferencesDraft.export.graphicFormat">
              <option value="DEFAULT">Platform default</option>
              <option value="MACPICT">Mac PICT</option>
              <option value="WMF">WMF</option>
              <option value="EMF">EMF</option>
            </select>
          </label>
          <label class="preferences-check"><input v-model="preferencesDraft.export.respectTextLayout" type="checkbox" /> Respect text layout</label>
          <div class="preferences-grid">
            <label>Small quadrat height (pt)<input v-model.number="preferencesDraft.export.quadratHeightSmall" type="number" min="1" step="1" /></label>
            <label>Large quadrat height (pt)<input v-model.number="preferencesDraft.export.quadratHeightLarge" type="number" min="1" step="1" /></label>
            <label>File export height (pt)<input v-model.number="preferencesDraft.export.quadratHeightFile" type="number" min="1" step="1" /></label>
            <label>WYSIWYG height (pt)<input v-model.number="preferencesDraft.export.quadratHeightWysiwyg" type="number" min="1" step="1" /></label>
          </div>
        </div>

        <div v-else-if="preferencesTab === 'clipboard'" class="preferences-content">
          <h3>Clipboard formats</h3>
          <p class="preferences-note">Format selection is saved. The current port’s Copy MdC command still copies MdC text only.</p>
          <label class="preferences-check"><input v-model="preferencesDraft.clipboard.rtf" type="checkbox" /> RTF</label>
          <label class="preferences-check"><input v-model="preferencesDraft.clipboard.pdf" type="checkbox" /> PDF</label>
          <label class="preferences-check"><input v-model="preferencesDraft.clipboard.emf" type="checkbox" /> EMF</label>
          <label class="preferences-check"><input v-model="preferencesDraft.clipboard.image" type="checkbox" /> Bitmap image</label>
          <label class="preferences-check"><input v-model="preferencesDraft.clipboard.text" type="checkbox" /> Plain text</label>
          <fieldset :disabled="!preferencesDraft.clipboard.text">
            <legend>Plain-text format</legend>
            <label class="preferences-check"><input v-model="preferencesDraft.clipboard.textFormat" type="radio" value="mdc" /> MdC</label>
            <label class="preferences-check"><input v-model="preferencesDraft.clipboard.textFormat" type="radio" value="unicode" /> Unicode</label>
            <label class="preferences-check"><input v-model="preferencesDraft.clipboard.textFormat" type="radio" value="unicode17" /> Unicode 17 format controls</label>
            <label class="preferences-check"><input v-model="preferencesDraft.clipboard.unicodeApproximations" type="checkbox" :disabled="preferencesDraft.clipboard.textFormat === 'mdc'" /> Approximate Unicode equivalents</label>
          </fieldset>
        </div>

        <div v-else-if="preferencesTab === 'fonts'" class="preferences-content">
          <h3>Fonts</h3>
          <p class="preferences-note">Font preferences are stored; live font replacement and external glyph-folder reload are not wired into the port yet.</p>
          <label>Hieroglyph font folder
            <div class="preferences-path">
              <input v-model="preferencesDraft.fonts.glyphFolder" type="text" placeholder="Use the bundled glyphs" />
              <button class="tb" @click="browseGlyphFolder">Browse...</button>
            </div>
          </label>
          <label>Alphabetic font<input v-model="preferencesDraft.fonts.baseFont" type="text" /></label>
          <label>Alphabetic font size (pt)<input v-model.number="preferencesDraft.fonts.baseFontSize" type="number" min="1" step="1" /></label>
          <label>Transliteration font<input v-model="preferencesDraft.fonts.transliterationFont" type="text" /></label>
          <label>Transliteration font size (pt)<input v-model.number="preferencesDraft.fonts.transliterationFontSize" type="number" min="1" step="1" /></label>
          <label class="preferences-check"><input v-model="preferencesDraft.fonts.useUnicode" type="checkbox" /> Use Unicode transliteration</label>
          <label class="preferences-check"><input v-model="preferencesDraft.fonts.useEmbeddedFont" type="checkbox" /> Use embedded JSesh MdC font</label>
          <label>Egyptological yod
            <select v-model="preferencesDraft.fonts.yodChoice">
              <option value="U0313">U+0313</option>
              <option value="U0486">U+0486</option>
              <option value="UA7BD">U+A7BD</option>
              <option value="PLAIN_J">Plain J</option>
            </select>
          </label>
        </div>

        <div v-else class="preferences-content">
          <h3>Other</h3>
          <label>Interface scale
            <select v-model.number="preferencesDraft.other.uiScale">
              <option :value="0">Automatic</option>
              <option v-for="scale in uiScaleOptions" :key="scale" :value="scale">{{ Math.round(scale * 100) }}%</option>
            </select>
          </label>
          <label>Theme
            <select v-model="preferencesDraft.other.theme">
              <option value="LIGHT">Light</option>
              <option value="DARK">Dark</option>
            </select>
          </label>
          <label>Interface language
            <select v-model="preferencesDraft.other.locale">
              <option value="">System default</option>
              <option value="en">English</option>
              <option value="fr">Français</option>
              <option value="it">Italiano</option>
              <option value="de">Deutsch</option>
              <option value="ar">العربية</option>
              <option value="es">Español</option>
              <option value="pt">Português</option>
              <option value="sv">Svenska</option>
            </select>
          </label>
          <label>Arrow-key policy
            <select v-model="preferencesDraft.other.arrowKeyPolicy">
              <option value="VISUAL">Visual direction</option>
              <option value="LOGICAL_FIXED">Logical direction (fixed)</option>
              <option value="LOGICAL_SWITCHABLE">Logical direction (switchable)</option>
            </select>
          </label>
          <label>Initial logical direction
            <select v-model="preferencesDraft.other.arrowKeyDirection">
              <option value="LEFT_TO_RIGHT">Left to right</option>
              <option value="RIGHT_TO_LEFT">Right to left</option>
            </select>
          </label>
          <p class="preferences-note">Theme, scale and arrow-key policy apply to the WYSIWYG editor after saving. Switchable logical arrows can be changed above the editor. The selected language sets document metadata; localized strings are not implemented yet.</p>
        </div>

        <p v-if="preferencesError" class="preferences-error" role="alert">{{ preferencesError }}</p>
        <div class="preferences-actions">
          <button class="tb" @click="showPreferences = false">Cancel</button>
          <button class="tb primary" @click="savePreferences">Save</button>
        </div>
      </section>
    </div>

    <div v-if="showBitmapExport" class="about-backdrop" @click.self="closeBitmapExport">
      <section
        class="preferences-dialog bitmap-export-dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="bitmap-export-title"
        @keydown.esc="closeBitmapExport"
      >
        <button class="about-close" aria-label="Close bitmap export" @click="closeBitmapExport">×</button>
        <h2 id="bitmap-export-title">Export bitmap</h2>
        <p v-if="bitmapExportSelectionOnly" class="preferences-note">The current WYSIWYG selection will be exported.</p>
        <p v-else class="preferences-note">The whole text will be exported as one image. Page-by-page bitmap export is not yet available.</p>
        <label>Image format
          <select v-model="bitmapExportDraft.format">
            <option value="png">PNG</option>
            <option value="jpg">JPEG</option>
          </select>
        </label>
        <label>Quadrat height (pixels)
          <input v-model.number="bitmapExportDraft.cadratHeight" type="number" min="1" step="1" />
        </label>
        <label class="preferences-check">
          <input v-model="bitmapExportDraft.transparent" type="checkbox" :disabled="bitmapExportDraft.format !== 'png'" />
          Transparent background (PNG only)
        </label>
        <p v-if="bitmapExportError" class="preferences-error" role="alert">{{ bitmapExportError }}</p>
        <div class="preferences-actions">
          <button class="tb" :disabled="isBitmapExporting" @click="closeBitmapExport">Cancel</button>
          <button class="tb primary" :disabled="isBitmapExporting" @click="exportBitmap">
            {{ isBitmapExporting ? 'Exporting...' : 'Export' }}
          </button>
        </div>
      </section>
    </div>

    <div v-if="showGlossaryEditor" class="about-backdrop" @click.self="showGlossaryEditor = false">
      <section
        class="preferences-dialog glossary-dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="glossary-title"
        @keydown.esc="showGlossaryEditor = false"
      >
        <button class="about-close" aria-label="Close glossary" @click="showGlossaryEditor = false">×</button>
        <h2 id="glossary-title">Glossary</h2>
        <form class="glossary-entry-form" @submit.prevent="addGlossaryEntry">
          <label>Key<input v-model="glossaryDraftKey" type="text" autocomplete="off" /></label>
          <label>MdC text<textarea v-model="glossaryDraftMdc" class="mdc-textarea" rows="3"></textarea></label>
          <button class="tb primary" type="submit">Add</button>
        </form>
        <p v-if="glossaryError" class="preferences-error" role="alert">{{ glossaryError }}</p>
        <div class="glossary-entry-list">
          <div v-for="(entry, index) in glossaryEntries" :key="`${entry.key}-${index}`" class="glossary-entry">
            <strong>{{ entry.key }}</strong>
            <code>{{ entry.mdc }}</code>
            <button class="tb" @click="removeGlossaryEntry(entry)">Remove</button>
          </div>
          <p v-if="glossaryEntries.length === 0" class="preferences-note">The glossary is empty.</p>
        </div>
        <div class="preferences-actions">
          <button class="tb" @click="showGlossaryEditor = false">Close</button>
        </div>
      </section>
    </div>

    <SignInfoEditor
      v-if="showSignInfoEditor"
      :sign-codes="allSignCodes"
      :signs="allSigns"
      @close="showSignInfoEditor = false"
    />

    <!-- Status bar -->
    <div class="statusbar">
      <span>{{ parseResult || 'Ready' }}</span>
      <span class="status-right">MDC: {{ mdcInput }}</span>
    </div>
  </div>
</template>

<script setup>
import { ref, onMounted, onUnmounted, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { getVersion } from '@tauri-apps/api/app'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { LogicalArrowKeyPolicy, VisualArrowKeyPolicy } from '@jsesh/editor'
import { Hieroglyph, HieroglyphicText, toMdc } from '@jsesh/core'
import SignInfoEditor from './SignInfoEditor.vue'
import {
  applyLiveUiPreferences,
  defaultApplicationPreferences,
  preferencesStorageKey,
  uiScaleOptions,
} from './application-preferences.js'

const recentFilesStorageKey = 'jsesh_recent_files'
const workingDirectoryStorageKey = 'jsesh_working_directory'
const bitmapExportPreferencesStorageKey = 'jsesh_bitmap_export_preferences'
const maxRecentFiles = 10
const preferenceTabs = [
  { id: 'export', label: 'Export' },
  { id: 'clipboard', label: 'Clipboard' },
  { id: 'fonts', label: 'Fonts' },
  { id: 'other', label: 'Other' },
]

const loadRecentFiles = () => {
  try {
    const stored = localStorage.getItem(recentFilesStorageKey)
    if (!stored) return []
    const parsed = JSON.parse(stored)
    if (!Array.isArray(parsed) || parsed.some(path => typeof path !== 'string')) {
      throw new Error('Stored recent files must be an array of paths')
    }
    return [...new Set(parsed.filter(path => path.trim()))].slice(0, maxRecentFiles)
  } catch (error) {
    console.error('Unable to load recent files:', error)
    return []
  }
}

const loadWorkingDirectory = () => {
  try {
    return localStorage.getItem(workingDirectoryStorageKey) || ''
  } catch (error) {
    console.error('Unable to load working directory:', error)
    return ''
  }
}

const defaultBitmapExportPreferences = () => ({
  format: 'png',
  cadratHeight: 18,
  transparent: true,
  lastFileName: 'unnamed.png',
})

const loadBitmapExportPreferences = () => {
  const defaults = defaultBitmapExportPreferences()
  try {
    const stored = localStorage.getItem(bitmapExportPreferencesStorageKey)
    if (!stored) return defaults
    const parsed = JSON.parse(stored)
    if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) {
      throw new Error('Stored bitmap export preferences must be an object')
    }
    const preferences = { ...defaults, ...parsed }
    if (!['png', 'jpg'].includes(preferences.format)) {
      throw new Error('Stored bitmap format must be PNG or JPEG')
    }
    if (!Number.isInteger(preferences.cadratHeight) || preferences.cadratHeight <= 0) {
      throw new Error('Stored bitmap quadrat height must be a positive integer')
    }
    if (typeof preferences.transparent !== 'boolean' || typeof preferences.lastFileName !== 'string') {
      throw new Error('Stored bitmap export preferences have invalid values')
    }
    return preferences
  } catch (error) {
    console.error('Unable to load bitmap export preferences:', error)
    return defaults
  }
}

const mdcInput = ref('A1 A2 G17')
const appVersion = ref('0.1.0')
const showAbout = ref(false)
const showPreferences = ref(false)
const showGlossaryEditor = ref(false)
const showSignInfoEditor = ref(false)
const preferencesTab = ref('export')
const preferencesError = ref('')
const props = defineProps({
  startupPreferences: { type: Object, required: true },
})
const appPreferences = ref(props.startupPreferences)
const preferencesDraft = ref(defaultApplicationPreferences())
const bitmapExportPreferences = ref(loadBitmapExportPreferences())
const bitmapExportDraft = ref({ ...bitmapExportPreferences.value })
const showBitmapExport = ref(false)
const bitmapExportError = ref('')
const bitmapExportSelectionOnly = ref(false)
const bitmapExportSelection = ref('')
const isBitmapExporting = ref(false)
const glossaryEntries = ref([])
const glossaryDraftKey = ref('')
const glossaryDraftMdc = ref('')
const glossaryError = ref('')
const selectedItemCount = ref(0)
const wysiwygEditor = ref(null)
const editorArrowDirection = ref('LEFT_TO_RIGHT')
const recentFiles = ref(loadRecentFiles())
const currentDirectory = ref(loadWorkingDirectory())
const currentFilePath = ref('')
const isDirty = ref(false)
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

const normalizeGlossaryKey = key => key.replaceAll('-', '').toLowerCase()

const configureGlossaryPossibilities = () => {
  const session = wysiwygEditor.value?.session
  if (!session) return
  session.possibilities = code => glossaryEntries.value
    .filter(entry => normalizeGlossaryKey(entry.key) === normalizeGlossaryKey(code))
    .map(entry => entry.mdc)
}

const loadGlossary = async () => {
  if (!isTauri()) return
  try {
    const entries = await invoke('get_glossary_entries')
    if (!Array.isArray(entries)) throw new Error('Glossary response must be an array')
    glossaryEntries.value = entries
    glossaryError.value = ''
    configureGlossaryPossibilities()
  } catch (error) {
    console.error('Unable to load glossary:', error)
    glossaryError.value = 'The glossary could not be loaded: ' + (error.message || error)
  }
}

const updateWysiwygSelection = event => {
  selectedItemCount.value = event.detail.selection
}

const selectedMdc = () => {
  const editor = wysiwygEditor.value
  if (!editor || editor.state.selection === 0) return ''
  const { selectionStart, selectionEnd } = editor.state
  const items = editor.session.text.topItems
    .slice(selectionStart, selectionEnd)
    .map(item => item.deepCopy())
  const text = new HieroglyphicText(items)
  const stripSignIds = element => {
    if (element instanceof Hieroglyph) element.modifiers.unsetInteger('sid')
    for (const child of element.children) stripSignIds(child)
  }
  for (const item of text.topItems) stripSignIds(item)
  return toMdc(text)
}

const openGlossaryEditor = () => {
  glossaryDraftKey.value = ''
  glossaryDraftMdc.value = ''
  glossaryError.value = ''
  showGlossaryEditor.value = true
  loadGlossary()
}

const prepareToAddGlossaryEntry = () => {
  try {
    const mdc = selectedMdc()
    if (!mdc) return
    glossaryDraftKey.value = ''
    glossaryDraftMdc.value = mdc
    glossaryError.value = ''
    showGlossaryEditor.value = true
  } catch (error) {
    console.error('Unable to convert selected text to MdC:', error)
    glossaryError.value = 'The selected text could not be converted to MdC.'
    showGlossaryEditor.value = true
  }
}

const addGlossaryEntry = async () => {
  const key = glossaryDraftKey.value.replace(/[^a-zA-Z0-9]/g, '')
  const mdc = glossaryDraftMdc.value
  if (!key || !mdc.trim()) {
    glossaryError.value = 'Enter a key containing letters or digits and an MdC text.'
    return
  }
  try {
    glossaryEntries.value = await invoke('add_glossary_entry', { key, mdc })
    glossaryDraftKey.value = ''
    glossaryDraftMdc.value = ''
    glossaryError.value = ''
    configureGlossaryPossibilities()
  } catch (error) {
    console.error('Unable to add glossary entry:', error)
    glossaryError.value = 'The glossary entry could not be added: ' + (error.message || error)
  }
}

const removeGlossaryEntry = async entry => {
  try {
    glossaryEntries.value = await invoke('remove_glossary_entry', {
      key: entry.key,
      mdc: entry.mdc,
    })
    configureGlossaryPossibilities()
  } catch (error) {
    console.error('Unable to remove glossary entry:', error)
    glossaryError.value = 'The glossary entry could not be removed: ' + (error.message || error)
  }
}

const openPreferences = () => {
  preferencesDraft.value = JSON.parse(JSON.stringify(appPreferences.value))
  preferencesTab.value = 'export'
  preferencesError.value = ''
  showPreferences.value = true
}

const savePreferences = () => {
  const numericValues = [
    preferencesDraft.value.export.quadratHeightSmall,
    preferencesDraft.value.export.quadratHeightLarge,
    preferencesDraft.value.export.quadratHeightFile,
    preferencesDraft.value.export.quadratHeightWysiwyg,
    preferencesDraft.value.fonts.baseFontSize,
    preferencesDraft.value.fonts.transliterationFontSize,
  ]
  if (numericValues.some(value => !Number.isFinite(value) || value <= 0)) {
    preferencesError.value = 'Font sizes and export heights must be positive numbers.'
    return
  }
  if (![0, ...uiScaleOptions].includes(preferencesDraft.value.other.uiScale)) {
    preferencesError.value = 'Choose a supported interface scale.'
    return
  }
  try {
    const serialized = JSON.stringify(preferencesDraft.value)
    localStorage.setItem(preferencesStorageKey, serialized)
    appPreferences.value = JSON.parse(serialized)
  } catch (error) {
    console.error('Unable to save application preferences:', error)
    preferencesError.value = 'Preferences could not be saved in this app storage.'
    return
  }
  applyLiveUiPreferences(appPreferences.value)
  preferencesError.value = ''
  showPreferences.value = false
  editorArrowDirection.value = appPreferences.value.other.arrowKeyDirection
  applyEditorArrowPolicy()
  parseResult.value = 'Application preferences saved'
}

const applyEditorArrowPolicy = () => {
  const session = wysiwygEditor.value?.session
  if (!session) return
  const { arrowKeyPolicy } = appPreferences.value.other
  session.arrowPolicy = arrowKeyPolicy === 'VISUAL'
    ? new VisualArrowKeyPolicy()
    : new LogicalArrowKeyPolicy(editorArrowDirection.value === 'RIGHT_TO_LEFT' ? 'rtl' : 'ltr')
}

const toggleEditorArrowDirection = () => {
  if (appPreferences.value.other.arrowKeyPolicy !== 'LOGICAL_SWITCHABLE') return
  editorArrowDirection.value = editorArrowDirection.value === 'LEFT_TO_RIGHT' ? 'RIGHT_TO_LEFT' : 'LEFT_TO_RIGHT'
  applyEditorArrowPolicy()
}

const handleKeydown = (e) => {
  if (showSignInfoEditor.value) return
  if (showAbout.value || showPreferences.value || showGlossaryEditor.value || showBitmapExport.value) {
    if (e.key === 'Escape') {
      e.preventDefault()
      showAbout.value = false
      showPreferences.value = false
      showGlossaryEditor.value = false
      closeBitmapExport()
    }
    return
  }
  const mod = e.ctrlKey || e.metaKey
  if (!mod) return
  const key = e.key.toLowerCase()
  const tag = (e.target?.tagName || '').toLowerCase()
  const inText = tag === 'input' || tag === 'textarea' || e.target?.isContentEditable
  if (key === 'o') { e.preventDefault(); openGlyFile() }
  else if (key === 's') { e.preventDefault(); saveCurrentFile() }
  else if (key === 'z' && !e.shiftKey && !inText) { e.preventDefault(); undo() }
  else if (((key === 'y') || (key === 'z' && e.shiftKey)) && !inText) { e.preventDefault(); redo() }
  else if (key === '+' || key === '=') { e.preventDefault(); zoomIn() }
  else if (key === '-') { e.preventDefault(); zoomOut() }
  else if (key === '0') { e.preventDefault(); zoomReset() }
}

onMounted(() => {
  window.addEventListener('keydown', handleKeydown)
  setupWindowCloseGuard()
  updateNativeWindowTitle()
  editorArrowDirection.value = appPreferences.value.other.arrowKeyDirection
  applyEditorArrowPolicy()
  selectedItemCount.value = wysiwygEditor.value?.state?.selection ?? 0
  configureGlossaryPossibilities()
  loadGlossary()
  if (isTauri()) {
    getVersion()
      .then(version => { appVersion.value = version })
      .catch(error => console.error('Unable to read application version:', error))
  }
  loadSignPalette()
  // Auto-render the default MDC on startup
  renderJSeshSVG()
})

onUnmounted(() => {
  window.removeEventListener('keydown', handleKeydown)
  if (unlistenWindowClose) unlistenWindowClose()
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

const normalizeSignEntry = (sign) => ({
  ...sign,
  code: typeof sign?.code === 'string' ? sign.code : (sign?.code?.code || ''),
})

const signFamilyOf = (sign) => {
  if (sign?.family) return String(sign.family).toUpperCase()
  const match = String(sign?.code || '').match(/^(?:US[0-9]+)?(Aa|Ff|NL|NU|[A-Z])[0-9]/i)
  return match ? match[1].toUpperCase() : ''
}

const signTooltip = (sign) => {
  const parts = [sign.code]
  if (sign.unicode) parts.push(sign.unicode)
  const label = sign.name_en || sign.name_fr
  if (label && label !== sign.code) parts.push(`- ${label}`)
  if (Array.isArray(sign.values) && sign.values.length) parts.push(`[${sign.values.join(', ')}]`)
  return parts.join(' ')
}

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
    const rawSigns = Array.isArray(data) ? data : (data.signs || [])
    const signs = rawSigns.map(normalizeSignEntry).filter(s => s.code)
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
  if (!f) return source
  return source.filter(s => signFamilyOf(s) === f)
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

const startSignDrag = (event, code) => {
  if (!event.dataTransfer) return
  event.dataTransfer.setData('application/x-jsesh-sign-code', code)
  event.dataTransfer.setData('text/plain', code)
  event.dataTransfer.effectAllowed = 'copy'
}

const searchSigns = async () => {
  const rawPattern = (searchPattern.value || '').trim()
  const ptn = rawPattern.toLowerCase()
  if (!ptn) { selectCategory(selectedFamily.value); return }
  // Prefer Rust `search_signs` IPC; fall back to client-side filter.
  try {
    const r = await invoke('search_signs', { pattern: rawPattern })
    const results = JSON.parse(r).map(normalizeSignEntry)
    searchCount.value = results.length
    searchResults.value = results.slice(0, 120)
    return
  } catch (e) { console.warn('search_signs failed, client-side filter:', e) }
  const source = allSigns.value.length ? allSigns.value : allSignCodes.value.map(code => ({ code }))
  const filtered = source.filter(s =>
    (s.code || '').toLowerCase().includes(ptn) ||
    (s.name_en || '').toLowerCase().includes(ptn) ||
    (s.name_fr || '').toLowerCase().includes(ptn) ||
    (Array.isArray(s.values) && s.values.some(v => v.toLowerCase().includes(ptn))) ||
    (Array.isArray(s.tags) && s.tags.some(t => t.toLowerCase().includes(ptn))) ||
    (s.description || '').toLowerCase().includes(ptn))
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

const formatSignSummary = (info) => {
  const code = typeof info.code === 'string' ? info.code : (info.code?.code || signCode.value)
  const lines = [`${code}${info.family ? ` [${info.family}]` : ''}${info.always_displayed ? ' · basic' : ''}`]
  if (Array.isArray(info.values) && info.values.length) lines.push(`Values: ${info.values.join(', ')}`)
  if (Array.isArray(info.tags) && info.tags.length) lines.push(`Tags: ${info.tags.join(', ')}`)
  if (Array.isArray(info.variants) && info.variants.length) {
    lines.push(`Variants: ${info.variants.map(v => `${v.code} (${v.type})`).join(', ')}`)
  }
  if (Array.isArray(info.contains) && info.contains.length) lines.push(`Contains: ${info.contains.join(', ')}`)
  if (lines.length === 1) return `${info.name_en} (${info.category})`
  return lines.join('\n')
}

const getSignInfo = async () => {
  try {
    const r = await invoke('get_sign_info', { code: signCode.value })
    const info = normalizeSignEntry(JSON.parse(r))
    signResult.value = formatSignSummary(info)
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

const markDocumentDirty = () => { isDirty.value = true }

const confirmDiscardChanges = () => {
  return !isDirty.value || window.confirm('Discard unsaved changes to this document?')
}

const recentFileLabel = (path) => path.split(/[/\\\\]/).pop() || path

const getWorkingDirectoryForDialog = async () => {
  const { documentDir } = await import('@tauri-apps/api/path')
  if (!currentDirectory.value) return await documentDir()

  try {
    const { stat } = await import('@tauri-apps/plugin-fs')
    if ((await stat(currentDirectory.value)).isDirectory) return currentDirectory.value
    console.warn('Saved working directory is no longer a directory; using Documents.')
  } catch (error) {
    console.warn('Saved working directory is unavailable; using Documents:', error)
  }

  currentDirectory.value = ''
  try {
    localStorage.removeItem(workingDirectoryStorageKey)
  } catch (error) {
    console.error('Unable to clear unavailable working directory:', error)
  }
  return await documentDir()
}

const rememberWorkingDirectory = async (filePath) => {
  try {
    const { dirname } = await import('@tauri-apps/api/path')
    const directory = await dirname(filePath)
    if (!directory) return true
    currentDirectory.value = directory
    localStorage.setItem(workingDirectoryStorageKey, directory)
    return true
  } catch (error) {
    console.error('Unable to save working directory:', error)
    return false
  }
}

const persistRecentFiles = () => {
  try {
    localStorage.setItem(recentFilesStorageKey, JSON.stringify(recentFiles.value))
    return true
  } catch (error) {
    console.error('Unable to save recent files:', error)
    parseResult.value = 'Recent files could not be saved.'
    return false
  }
}

const recordRecentFile = (path) => {
  if (!path) return true
  recentFiles.value = [path, ...recentFiles.value.filter(recent => recent !== path)].slice(0, maxRecentFiles)
  return persistRecentFiles()
}

const clearRecentFiles = () => {
  recentFiles.value = []
  try {
    localStorage.removeItem(recentFilesStorageKey)
    parseResult.value = 'Recent files cleared'
  } catch (error) {
    console.error('Unable to clear recent files:', error)
    parseResult.value = 'Recent files could not be cleared from storage.'
  }
}

const openRecentFile = async (path) => {
  if (!isTauri()) {
    parseResult.value = 'Recent files can only be opened in the desktop app.'
    return
  }
  try {
    const { readTextFile } = await import('@tauri-apps/plugin-fs')
    const text = await readTextFile(path)
    await openMdcText(text, recentFileLabel(path), path)
  } catch (error) {
    console.error('Unable to open recent file:', error)
    parseResult.value = 'Unable to open recent file: ' + (error.message || error)
  }
}

const newDocument = async () => {
  if (!confirmDiscardChanges()) return
  pushUndoState()
  try {
    currentDocument.value = JSON.parse(await invoke('create_empty_document_command', {}))
    jsonOutput.value = JSON.stringify(currentDocument.value, null, 2)
    mdcInput.value = ''
    svgOutput.value = ''
    docName.value = 'untitled'
    currentFilePath.value = ''
    isDirty.value = false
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
  if (isTauri()) {
    try {
      const { save } = await import('@tauri-apps/plugin-dialog')
      const { writeTextFile } = await import('@tauri-apps/plugin-fs')
      const { join } = await import('@tauri-apps/api/path')
      const directory = await getWorkingDirectoryForDialog()
      const defaultPath = currentFilePath.value || await join(directory, (docName.value || 'document') + '.gly')
      const path = await save({
        defaultPath,
        filters: [{ name: 'JSesh / MDC', extensions: ['gly', 'hie', 'txt', 'mdc'] }]
      })
      if (!path) return
      await writeTextFile(path, text)
      currentFilePath.value = path
      const workingDirectorySaved = await rememberWorkingDirectory(path)
      docName.value = recentFileLabel(path).replace(/\.[^.]+$/, '') || docName.value
      isDirty.value = false
      const recentSaved = recordRecentFile(path)
      const storageErrors = []
      if (!recentSaved) storageErrors.push('recent files')
      if (!workingDirectorySaved) storageErrors.push('working directory')
      parseResult.value = storageErrors.length
        ? 'Saved file, but ' + storageErrors.join(' and ') + ' could not be saved.'
        : 'Saved: ' + path
      return
    } catch (e) {
      console.error('Tauri save failed:', e)
      parseResult.value = 'Unable to save file: ' + (e.message || e)
      return
    }
  }
  const blob = new Blob([text], { type: 'text/plain;charset=utf-8' })
  const a = document.createElement('a')
  a.href = URL.createObjectURL(blob)
  a.download = (docName.value || 'document') + '.gly'
  a.click()
  URL.revokeObjectURL(a.href)
  isDirty.value = false
  parseResult.value = 'Saved: ' + (docName.value || 'document') + '.gly'
}

const saveCurrentFile = async () => {
  if (!currentFilePath.value || !isTauri()) {
    await saveGlyFile()
    return
  }
  try {
    const { writeTextFile } = await import('@tauri-apps/plugin-fs')
    await writeTextFile(currentFilePath.value, mdcInput.value || '')
    isDirty.value = false
    const recentSaved = recordRecentFile(currentFilePath.value)
    parseResult.value = recentSaved
      ? 'Saved: ' + currentFilePath.value
      : 'Saved file, but recent files could not be saved.'
  } catch (error) {
    console.error('Unable to save current file:', error)
    parseResult.value = 'Unable to save file: ' + (error.message || error)
  }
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

const bitmapFileNameForFormat = format => {
  const fileName = bitmapExportDraft.value.lastFileName || 'unnamed.png'
  const baseName = fileName.replace(/\.(?:png|jpe?g)$/i, '') || 'unnamed'
  return baseName + '.' + format
}

const normalizeBitmapOutputPath = (path, selectedFormat) => {
  const extension = path.match(/\.([^./\\]+)$/)
  const explicitFormat = extension && extension[1].toLowerCase()
  if (explicitFormat === 'png' || explicitFormat === 'jpg') {
    return { path, format: explicitFormat }
  }
  if (extension) {
    return {
      path: path.slice(0, -extension[0].length) + '.' + selectedFormat,
      format: selectedFormat,
    }
  }
  return { path: path + '.' + selectedFormat, format: selectedFormat }
}

const rasterizeSvg = (svg, format, transparent) => new Promise((resolve, reject) => {
  const svgUrl = URL.createObjectURL(new Blob([svg], { type: 'image/svg+xml;charset=utf-8' }))
  const image = new Image()
  let settled = false
  const finish = (error, blob) => {
    if (settled) return
    settled = true
    URL.revokeObjectURL(svgUrl)
    if (error) reject(error)
    else resolve(blob)
  }
  image.onerror = () => finish(new Error('The rendered SVG could not be loaded for bitmap export.'))
  image.onload = () => {
    try {
      const width = image.naturalWidth
      const height = image.naturalHeight
      if (!width || !height) throw new Error('The rendered SVG has no bitmap dimensions.')
      const canvas = document.createElement('canvas')
      canvas.width = width
      canvas.height = height
      const context = canvas.getContext('2d')
      if (!context) throw new Error('A 2D canvas context is unavailable.')
      if (format === 'jpg' || !transparent) {
        context.fillStyle = '#ffffff'
        context.fillRect(0, 0, width, height)
      }
      context.drawImage(image, 0, 0, width, height)
      canvas.toBlob(blob => {
        if (!blob) {
          finish(new Error('The browser could not encode the bitmap.'))
          return
        }
        finish(null, blob)
      }, format === 'jpg' ? 'image/jpeg' : 'image/png')
    } catch (error) {
      finish(error)
    }
  }
  image.src = svgUrl
})

const openBitmapExport = () => {
  bitmapExportSelectionOnly.value = selectedItemCount.value > 0
  bitmapExportSelection.value = bitmapExportSelectionOnly.value ? selectedMdc() : ''
  bitmapExportDraft.value = { ...bitmapExportPreferences.value }
  bitmapExportError.value = ''
  showBitmapExport.value = true
}

const closeBitmapExport = () => {
  if (!isBitmapExporting.value) showBitmapExport.value = false
}

const saveBitmapExportPreferences = preferences => {
  bitmapExportPreferences.value = { ...preferences }
  try {
    localStorage.setItem(bitmapExportPreferencesStorageKey, JSON.stringify(preferences))
    return true
  } catch (error) {
    console.error('Unable to save bitmap export preferences:', error)
    return false
  }
}

const exportBitmap = async () => {
  const { format, cadratHeight, transparent } = bitmapExportDraft.value
  if (!['png', 'jpg'].includes(format)) {
    bitmapExportError.value = 'Choose PNG or JPEG as the bitmap format.'
    return
  }
  if (!Number.isInteger(cadratHeight) || cadratHeight <= 0) {
    bitmapExportError.value = 'Quadrat height must be a positive whole number.'
    return
  }
  const source = bitmapExportSelectionOnly.value ? bitmapExportSelection.value : mdcInput.value
  if (!source.trim()) {
    bitmapExportError.value = bitmapExportSelectionOnly.value
      ? 'The current selection could not be converted to MdC.'
      : 'There is no MdC text to export.'
    return
  }

  bitmapExportError.value = ''
  isBitmapExporting.value = true
  try {
    let outputPath = ''
    let outputFormat = format
    if (isTauri()) {
      const { save } = await import('@tauri-apps/plugin-dialog')
      const { join } = await import('@tauri-apps/api/path')
      const directory = await getWorkingDirectoryForDialog()
      const selectedPath = await save({
        defaultPath: await join(directory, bitmapFileNameForFormat(format)),
        filters: [{ name: 'PNG or JPEG image', extensions: ['png', 'jpg'] }],
      })
      if (!selectedPath) return
      const normalized = normalizeBitmapOutputPath(selectedPath, format)
      outputPath = normalized.path
      outputFormat = normalized.format
    }

    const svg = await renderMdcToSvg(source, cadratHeight)
    const blob = await rasterizeSvg(svg, outputFormat, outputFormat === 'png' && transparent)
    let workingDirectorySaved = true
    let fileName = bitmapFileNameForFormat(outputFormat)
    if (isTauri()) {
      const { writeFile } = await import('@tauri-apps/plugin-fs')
      await writeFile(outputPath, new Uint8Array(await blob.arrayBuffer()))
      fileName = recentFileLabel(outputPath)
      workingDirectorySaved = await rememberWorkingDirectory(outputPath)
    } else {
      const downloadUrl = URL.createObjectURL(blob)
      const anchor = document.createElement('a')
      anchor.href = downloadUrl
      anchor.download = fileName
      anchor.click()
      URL.revokeObjectURL(downloadUrl)
    }

    const preferencesSaved = saveBitmapExportPreferences({
      format: outputFormat,
      cadratHeight,
      transparent,
      lastFileName: fileName,
    })
    showBitmapExport.value = false
    const storageErrors = []
    if (!workingDirectorySaved) storageErrors.push('working directory')
    if (!preferencesSaved) storageErrors.push('bitmap preferences')
    parseResult.value = storageErrors.length
      ? 'Bitmap exported, but ' + storageErrors.join(' and ') + ' could not be saved.'
      : outputFormat.toUpperCase() + ' exported: ' + fileName
  } catch (error) {
    console.error('Bitmap export failed:', error)
    bitmapExportError.value = 'Unable to export bitmap: ' + (error.message || error)
  } finally {
    isBitmapExporting.value = false
  }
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

let unlistenWindowClose = null

const updateNativeWindowTitle = () => {
  if (!isTauri()) return
  const marker = isDirty.value ? ' *' : ''
  getCurrentWindow().setTitle(`${docName.value}${marker} - JSesh`).catch(error => {
    console.error('Unable to update window title:', error)
  })
}

watch([docName, isDirty], updateNativeWindowTitle)

const setupWindowCloseGuard = async () => {
  if (!isTauri()) return
  try {
    unlistenWindowClose = await getCurrentWindow().onCloseRequested(event => {
      if (!confirmDiscardChanges()) event.preventDefault()
    })
  } catch (error) {
    console.error('Unable to install unsaved-changes close guard:', error)
  }
}

const browseGlyphFolder = async () => {
  if (!isTauri()) {
    preferencesError.value = 'Choose a glyph folder from the desktop app.'
    return
  }
  try {
    const { open } = await import('@tauri-apps/plugin-dialog')
    const selected = await open({ directory: true, multiple: false })
    if (typeof selected === 'string') preferencesDraft.value.fonts.glyphFolder = selected
  } catch (error) {
    console.error('Unable to choose glyph folder:', error)
    preferencesError.value = 'The glyph folder could not be selected.'
  }
}

const openGlyFile = async () => {
  if (isTauri()) {
    try {
      const { open } = await import('@tauri-apps/plugin-dialog')
      const { readTextFile } = await import('@tauri-apps/plugin-fs')
      const selected = await open({
        defaultPath: await getWorkingDirectoryForDialog(),
        multiple: false,
        filters: [{ name: 'JSesh / MDC', extensions: ['gly', 'hie', 'txt', 'mdc'] }]
      })
      if (!selected) return
      const path = typeof selected === 'string' ? selected : selected.path
      const text = await readTextFile(path)
      await openMdcText(text, recentFileLabel(path), path)
      return
    } catch (e) {
      console.error('Tauri open failed:', e)
      parseResult.value = 'Unable to open file: ' + (e.message || e)
      return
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

const openMdcText = async (text, name, path = '') => {
  if (!confirmDiscardChanges()) return false
  mdcInput.value = text
  docName.value = (name || 'document').replace(/\.[^.]+$/, '')
  currentFilePath.value = path
  currentDocument.value = null
  jsonOutput.value = ''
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
  isDirty.value = false
  const recentSaved = path ? recordRecentFile(path) : true
  const workingDirectorySaved = path && isTauri() ? await rememberWorkingDirectory(path) : true
  const storageErrors = []
  if (!recentSaved) storageErrors.push('recent files')
  if (!workingDirectorySaved) storageErrors.push('working directory')
  if (storageErrors.length) {
    parseResult.value = 'Opened file, but ' + storageErrors.join(' and ') + ' could not be saved.'
  }
  return true
}

const onDragOver = () => {}

const onDrop = async (event) => {
  if (event.dataTransfer?.getData('application/x-jsesh-sign-code')) return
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
  if (!confirmDiscardChanges()) return
  pushUndoState()
  try {
    currentDocument.value = JSON.parse(await invoke('create_empty_document_command', {}))
    jsonOutput.value = JSON.stringify(currentDocument.value, null, 2)
    svgOutput.value = ''
    localStorage.removeItem('jsesh_current_doc')
    parseResult.value = 'Document cleared'
    docName.value = 'untitled'
    currentFilePath.value = ''
    isDirty.value = false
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

const renderMdcToSvg = async (source, cadratHeight) => {
  const { renderToSvgFn, glyphs } = await getJSeshRenderer()
  return await renderToSvgFn(source, { glyphs, cadratHeight })
}

const renderJSeshSVG = async () => {
  // Render real hieroglyphs from MdC text using jsesh-js @jsesh/core pipeline
  const source = (mdcInput.value || '').trim() || 'A1 A2 G17'
  isRendering.value = true
  parseResult.value = jseshGlyphs ? 'Rendering hieroglyphs...' : 'Loading glyph data & rendering...'
  try {
    const svg = await renderMdcToSvg(source, 60)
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
.menu-submenu { position: relative; }
.menu-submenu-items { display: none; position: absolute; top: 0; left: 100%; min-width: 210px; max-height: 60vh; overflow-y: auto; background: #f5f5f5; border: 1px solid #aca899; box-shadow: 2px 2px 4px rgba(0,0,0,0.2); }
.menu-submenu:hover .menu-submenu-items { display: block; }
.menu-spacer { flex: 1; }
.menu-doc { color: #555; font-size: 12px; padding-right: 6px; }

/* About dialog */
.about-backdrop { position: fixed; inset: 0; z-index: 100; display: grid; place-items: center; padding: 20px; background: rgba(25, 28, 34, 0.48); }
.about-dialog { position: relative; width: min(520px, 100%); padding: 30px 34px 26px; border: 1px solid #aaa; border-radius: 6px; background: #f8f7f2; box-shadow: 0 12px 38px rgba(0, 0, 0, 0.3); color: #222; }
.about-brand { margin-bottom: 12px; color: #5a3a1a; font-size: 28px; font-weight: 700; letter-spacing: 0.04em; }
.about-dialog h2 { margin-bottom: 5px; font-size: 20px; }
.about-dialog p { margin-top: 12px; line-height: 1.5; }
.about-dialog .about-version { margin-top: 0; color: #666; font-size: 12px; }
.about-dialog a { display: inline-block; margin-top: 14px; color: #24599b; }
.about-close { position: absolute; top: 8px; right: 10px; width: 30px; height: 30px; border: 0; background: transparent; color: #555; cursor: pointer; font-size: 22px; }
.about-done { display: block; min-width: 90px; margin: 24px 0 0 auto; padding: 6px 16px; border: 1px solid #7da2ce; border-radius: 3px; background: #e8f0fb; cursor: pointer; }
.about-done:hover, .about-close:hover { background: #e5f1fb; }
.preferences-dialog { position: relative; display: flex; flex-direction: column; width: min(760px, 100%); max-height: min(760px, 92vh); padding: 24px; border: 1px solid #aaa; border-radius: 6px; background: #f8f7f2; box-shadow: 0 12px 38px rgba(0, 0, 0, 0.3); color: #222; }
.preferences-dialog h2 { margin: 0 34px 16px 0; font-size: 20px; }
.glossary-entry-form { display: grid; grid-template-columns: minmax(120px, 1fr) minmax(220px, 3fr) auto; align-items: end; gap: 10px; }
.glossary-entry-form label { display: flex; flex-direction: column; gap: 5px; font-size: 12px; }
.glossary-entry-form input { min-height: 30px; padding: 5px 7px; border: 1px solid #aaa; border-radius: 2px; font: inherit; }
.glossary-entry-form textarea { min-height: 58px; resize: vertical; }
.glossary-entry-list { min-height: 60px; overflow: auto; border-top: 1px solid #ccc; }
.glossary-entry { display: grid; grid-template-columns: minmax(80px, 1fr) minmax(120px, 3fr) auto; align-items: center; gap: 10px; padding: 8px 4px; border-bottom: 1px solid #ddd; }
.glossary-entry code { overflow-wrap: anywhere; }
.preferences-tabs { display: flex; gap: 4px; padding-bottom: 8px; border-bottom: 1px solid #ccc; }
.preferences-tabs button { padding: 7px 12px; border: 1px solid transparent; border-radius: 3px 3px 0 0; background: transparent; color: inherit; cursor: pointer; }
.preferences-tabs button.active { border-color: #aaa; border-bottom-color: #f8f7f2; background: #f8f7f2; font-weight: 600; }
.preferences-content { display: flex; flex-direction: column; gap: 12px; min-height: 0; padding: 16px 4px; overflow: auto; }
.preferences-content h3 { font-size: 16px; }
.preferences-content label { display: flex; flex-direction: column; gap: 5px; font-size: 12px; }
.preferences-content input:not([type="checkbox"]):not([type="radio"]), .preferences-content select { width: 100%; min-height: 30px; padding: 5px 7px; border: 1px solid #aaa; border-radius: 2px; background: #fff; color: #222; font: inherit; }
.preferences-content .preferences-check { flex-direction: row; align-items: center; gap: 8px; }
.preferences-content fieldset { display: flex; flex-direction: column; gap: 8px; padding: 10px 12px; border: 1px solid #ccc; }
.preferences-content fieldset legend { padding: 0 5px; font-size: 12px; }
.preferences-grid { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 12px; }
.preferences-path { display: flex; gap: 6px; }
.preferences-path input { min-width: 0; flex: 1; }
.preferences-note { color: #666; font-size: 12px; line-height: 1.45; }
.preferences-error { padding: 7px 9px; border: 1px solid #c33; border-radius: 3px; background: #fff0f0; color: #a00; }
.preferences-actions { display: flex; justify-content: flex-end; gap: 8px; padding-top: 12px; border-top: 1px solid #ccc; }
.theme-dark { background: #202124; color: #e8eaed; }
.theme-dark .menubar, .theme-dark .toolbar, .theme-dark .statusbar, .theme-dark .family-bar { background: #303134; color: #e8eaed; border-color: #555; }
.theme-dark .menu-title { color: #e7c99d; }
.theme-dark .menu-doc, .theme-dark .tb-label { color: #c4c7c5; }
.theme-dark .menu-dropdown, .theme-dark .tb, .theme-dark .family-btn { background: #3c4043; border-color: #666; color: #e8eaed; }
.theme-dark .menu-submenu-items { background: #3c4043; border-color: #666; }
.theme-dark .menu-dropdown button:hover:not(:disabled), .theme-dark .family-btn:hover, .theme-dark .family-btn.active { background: #315b91; color: #fff; }
.theme-dark .palette-pane, .theme-dark .editor-pane, .theme-dark .model-pane { background: #292a2d; border-color: #555; }
.theme-dark .pane-title { background: linear-gradient(#3c4043, #303134); border-color: #555; color: #e8eaed; }
.theme-dark .pane-subtitle { background: #303134; border-color: #555; color: #c4c7c5; }
.theme-dark .sign-grid, .theme-dark .sign-btn, .theme-dark .editor-canvas, .theme-dark .jsesh-editor-host, .theme-dark .sign-info, .theme-dark .result-box, .theme-dark .json-box { background: #202124; color: #e8eaed; border-color: #555; }
.theme-dark .sign-glyph { color: #e8eaed; }
.theme-dark .sign-code, .theme-dark .empty-editor, .theme-dark .empty-editor .muted { color: #c4c7c5; }
.theme-dark .mdc-textarea, .theme-dark .palette-search input, .theme-dark .sign-code-input { background: #202124; color: #e8eaed; border-color: #666; }
.theme-dark .about-dialog, .theme-dark .preferences-dialog { background: #292a2d; color: #e8eaed; border-color: #555; }
.theme-dark .glossary-entry-list, .theme-dark .glossary-entry { border-color: #555; }
.theme-dark .glossary-entry-form input { background: #202124; color: #e8eaed; border-color: #666; }
.theme-dark .preferences-content input:not([type="checkbox"]):not([type="radio"]), .theme-dark .preferences-content select { background: #202124; color: #e8eaed; border-color: #666; }
.theme-dark .preferences-tabs { border-color: #555; }
.theme-dark .preferences-tabs button.active { background: #292a2d; border-color: #555; border-bottom-color: #292a2d; }
.theme-dark .preferences-content fieldset, .theme-dark .preferences-actions { border-color: #555; }
.theme-dark .preferences-note { color: #bdc1c6; }
.theme-dark .preferences-error { background: #3b2020; color: #ffb4ab; border-color: #a44; }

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
  .glossary-entry-form, .glossary-entry { grid-template-columns: 1fr; }
}
</style>
