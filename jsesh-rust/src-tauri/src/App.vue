<template>
  <div
    class="app"
    :class="{ 'theme-dark': appPreferences.other.theme === 'DARK' }"
    @dragover.prevent="onDragOver"
    @drop.prevent="onDrop"
    @click="closeTransientPopups"
  >
    <input ref="glyFileInput" type="file" accept=".gly,.hie,.txt,.mdc" style="display:none" @change="onGlyFileSelected" />
    <input ref="importDocInput" type="file" accept=".pdf,.rtf" style="display:none" @change="onImportFileSelected" />

    <!-- Fallback 8-menu bar when running outside native Tauri window -->
    <FallbackMenuBar
      v-if="!inTauri"
      :in-tauri="inTauri"
      :recent-files="recentFiles"
      :doc-name="docName"
      :is-dirty="isDirty"
      :wysiwyg-state="wysiwygState"
      :justified="isJustified"
      :is-vertical="!!wysiwygEditor?.isVertical"
      :is-right-to-left="!!wysiwygEditor?.isRightToLeft"
      :copy-size="copySize"
      :show-toolbar="showToolbar"
      :show-palette="showPalette"
      :show-mdc-panels="showMdcPanels"
      :show-kerning-marks="showKerningMarks"
      :show-tabs="showTabs"
      :show-line-breaks="showLineBreaks"
      :show-zone-limits="showZoneLimits"
      :show-page-limits="showPageLimits"
      :show-wrap-to-window-width="showWrapToWindowWidth"
      :arrow-policy="appPreferences.other.arrowKeyPolicy"
      :arrow-direction="editorArrowDirection"
      :arrow-orientation="editorArrowOrientation"
      :selected-item-count="selectedItemCount"
      :last-export-format="lastExportFormatLabel"
      @execute-command="executeCommand"
      @open-recent="openRecentFile"
      @clear-recent="clearRecentFiles"
    />

    <!-- JSesh Document Toolbar -->
    <EditorToolbar
      v-if="showToolbar"
      ref="editorToolbarRef"
      :wysiwyg-state="wysiwygState"
      :justified="isJustified"
      :arrow-key-policy="appPreferences.other.arrowKeyPolicy"
      :editor-arrow-direction="editorArrowDirection"
      :editor-arrow-orientation="editorArrowOrientation"
      :zoom="zoom"
      :show-palette="showPalette"
      :is-dark="appPreferences.other.theme === 'DARK'"
      @set-input-mode="setEditorInputMode"
      @line-number-click="handleLineNumberToolbarClick"
      @set-line-alignment="setEditorLineAlignment"
      @toggle-justified="executeCommand('format.justify')"
      @execute-command="executeCommand"
      @toggle-arrow-direction="toggleEditorArrowDirection"
      @toggle-arrow-orientation="toggleEditorArrowOrientation"
      @zoom-out="zoomOut"
      @zoom-reset="zoomReset"
      @zoom-in="zoomIn"
    />

    <div v-if="showMenuReorgBanner" class="menu-reorg-banner" role="status">
      <span class="menu-reorg-text">{{ t('chrome.banner.menusReorganized', 'Menus have been reorganised — Help ▸ Where did my menu go?') }}</span>
      <div class="menu-reorg-actions">
        <button type="button" class="tb tb-compact" @click="openMenuGuideFromBanner">{{ t('help.menuChanges.text', 'Where Did My Menu Go?') }}</button>
        <button type="button" class="banner-close" :aria-label="t('menuChanges.close', 'Close')" @click="dismissMenuReorgBanner">×</button>
      </div>
    </div>

    <div class="workspace" :class="{ 'no-palette': !showPalette, 'no-model': !showMdcPanels }">
      <!-- Left: Sign palette -->
      <KeepAlive>
        <SignPalettePane
          v-if="showPalette"
          ref="signPalettePaneRef"
          :all-signs="allSigns"
          :all-sign-codes="allSignCodes"
          :families="families"
          :glyph-folder="appPreferences.fonts.glyphFolder"
          :in-tauri="inTauri"
          @close="showPalette = false"
          @insert-sign="insertPaletteSign"
        />
      </KeepAlive>

      <!-- Center: primary WYSIWYG editor + optional Rust/MdC panes -->
      <section class="editor-pane">
        <!-- Inline Find bar -->
        <div v-if="showFindBar" class="find-bar">
          <label>{{ t('jsesh.search.text.label', 'Find:') }}</label>
          <input
            ref="findBarInput"
            v-model="findQuery"
            type="text"
            :placeholder="t('chrome.find.placeholder', 'Search in document (e.g. Htp, A1*B1)')"
            @keydown.enter.prevent="findInDocument(false)"
            @keydown.esc.prevent="showFindBar = false"
          />
          <select
            v-model="findMode"
            :aria-label="t('chrome.find.modeLabel', 'Search mode')"
            :title="t('chrome.find.modeLabel', 'Search mode')"
          >
            <option value="auto">{{ t('chrome.find.modeAuto', 'Smart (Auto)') }}</option>
            <option value="quadrat">{{ t('jsesh.search.matchLayout.text', 'Exact Quadrat') }}</option>
            <option value="signs">{{ t('chrome.find.modeSigns', 'Sign Sequence') }}</option>
            <option value="wildcard-exact">{{ t('jsesh.search.variant_level.exact_search', 'Wildcard (Exact)') }}</option>
            <option value="wildcard-variants">{{ t('jsesh.search.variant_level.full_variants', 'Wildcard + Variants') }}</option>
            <option value="plain-text">{{ t('chrome.find.modePlainText', 'Plain Text') }}</option>
            <option value="raw-mdc">{{ t('chrome.find.modeRawMdc', 'Raw MdC') }}</option>
          </select>
          <button class="tb" @click="findInDocument(false)">{{ t('edit.findNext.text', 'Find Next') }}</button>
          <button class="tb" @click="executeCommand('edit.find_in_folder')">{{ t('edit.findInFolder.text', 'In Folder…') }}</button>
          <button class="tb" @click="showFindBar = false">{{ t('menuChanges.close', 'Close') }}</button>
        </div>

        <div class="wysiwyg-stage" @contextmenu.prevent="openContextMenu($event)">
          <JSeshEditor
            ref="wysiwygEditor"
            class="jsesh-editor-primary"
            :cadrat-height="Math.round((appPreferences.export.quadratHeightWysiwyg || 12) * 3 * zoom)"
            :show-kerning-marks="showKerningMarks"
            :show-tabs="showTabs"
            :show-line-breaks="showLineBreaks"
            :show-zone-limits="showZoneLimits"
            :show-page-limits="showPageLimits"
            :arrow-policy="appPreferences.other.arrowKeyPolicy"
            :arrow-direction="editorArrowDirection"
            :arrow-orientation="editorArrowOrientation"
            :glyph-folder="appPreferences.fonts.glyphFolder"
            :font-preferences="fontPreferencesPayload"
            @jsesh-change="onWysiwygChange"
            @justified-change="isJustified = $event"
            @wrap-to-window-width-change="showWrapToWindowWidth = $event"
          />
        </div>

        <div v-if="showMdcPanels" class="editor-split">
          <div class="editor-block">
            <div class="pane-subtitle">{{ t('chrome.panels.mdcTitle', 'MDC / Manuel de Codage') }}</div>
            <textarea v-model="mdcInput" class="mdc-textarea" rows="4" :placeholder="t('chrome.panels.mdcPlaceholder', 'A1-A2-G17')" @input="markDocumentDirty"></textarea>
            <div class="row">
              <button class="tb primary" @click="applyMdcInputToEditor">{{ t('chrome.panels.applyToEditor', 'Apply to Editor') }}</button>
              <button class="tb" @click="renderRustSVG" :disabled="isRendering">{{ isRendering ? t('chrome.panels.rendering', 'Rendering…') : t('chrome.panels.rustSvgPreview', 'Rust Native SVG Preview') }}</button>
              <button class="tb" @click="copyMDC">{{ t('chrome.panels.copyMdc', 'Copy MDC') }}</button>
            </div>
          </div>
          <div class="editor-block">
            <div class="pane-subtitle">{{ t('chrome.panels.rustSvgPreview', 'Rust Native SVG Preview') }}</div>
            <div class="editor-canvas">
              <div v-if="svgOutput" class="svg-preview" v-html="svgOutput"></div>
              <div v-else class="empty-editor">
                <p class="muted">{{ t('chrome.panels.previewHint', 'Click “Rust SVG Preview” to inspect native Rust SVG output.') }}</p>
              </div>
            </div>
          </div>
        </div>
      </section>

      <!-- Right: Rust model inspector (toggleable with MdC/Model) -->
      <aside v-if="showMdcPanels" class="model-pane">
        <div class="pane-title">{{ t('chrome.panels.rustModel', 'Rust Model / AST') }}</div>
        <div class="model-actions">
          <button class="tb" @click="parseMDC">{{ t('chrome.panels.parseModel', 'Parse Model') }}</button>
          <button class="tb" @click="exportJSON">{{ t('chrome.panels.exportJson', 'Export JSON') }}</button>
          <button class="tb" @click="copyJSON">{{ t('chrome.panels.copyJson', 'Copy JSON') }}</button>
        </div>
        <div class="pane-subtitle">{{ t('chrome.panels.result', 'Result') }}</div>
        <pre class="result-box">{{ parseResult }}</pre>
        <div class="pane-subtitle">{{ t('chrome.panels.modelJson', 'Model (JSON)') }}</div>
        <pre class="json-box">{{ jsonOutput }}</pre>
      </aside>
    </div>

    <!-- Context menu on WYSIWYG editor -->
    <EditorContextMenu
      :visible="contextMenu.visible"
      :x="contextMenu.x"
      :y="contextMenu.y"
      :has-sign-at-caret="wysiwygState.hasSignAtCaret"
      :in-zone="wysiwygState.inZone"
      :has-selection="selectedItemCount > 0"
      :can-copy="selectedItemCount > 0 || !!(wysiwygState.mdc || '').trim()"
      @run-command="runContextCommand"
      @run-rotation="runContextRotation"
    />

    <!-- About -->
    <AboutDialog
      v-if="showAbout"
      :app-version="appVersion"
      @close="showAbout = false"
      @open-url="openExternalUrl"
    />

    <!-- Preferences -->
    <PreferencesDialog
      v-if="showPreferences"
      :initial-preferences="appPreferences"
      :in-tauri="inTauri"
      @close="showPreferences = false"
      @save="savePreferences"
    />

    <!-- Glossary -->
    <GlossaryDialog
      v-if="showGlossaryEditor"
      :entries="glossaryEntries"
      :initial-mdc="glossaryInitialMdc"
      :initial-error="glossaryInitialError"
      @close="showGlossaryEditor = false"
      @update:entries="glossaryEntries = $event"
    />

    <!-- Phase 5 Dialogs -->
    <CommandFinderDialog
      v-if="showCommandFinder"
      @close="showCommandFinder = false"
      @execute="executeCommand"
    />

    <ExportDialog
      v-if="showExportDialog"
      :initial-options="exportPreferences"
      :has-selection="selectedItemCount > 0"
      :exporting="isExporting"
      :error-message="exportDialogError"
      @close="!isExporting && (showExportDialog = false)"
      @export="runMergedExport"
      @copy-unicode="copyUnicodeFromExport"
    />

    <DocumentSettingsDialog
      v-if="showDocumentSettings && docSettingsDraft"
      :preferences="docSettingsDraft"
      :default-preferences="defaultDocumentSettings"
      :error-message="docSettingsError"
      @close="showDocumentSettings = false"
      @apply="applyDocumentSettings"
      @save-as-default="saveDefaultDocumentSettings"
    />

    <DocumentResourcesDialog
      v-if="showDocumentResources"
      :embedded-signs="documentEmbeddedSigns"
      @close="showDocumentResources = false"
      @insert-sign="insertPaletteSign"
      @add-from-svg="addEmbeddedSignFromSvg"
      @update-sign="updateEmbeddedSign"
      @export-all="exportAllEmbeddedSigns"
      @remove-embedded-sign="removeEmbeddedSign"
      @number-sign-ids="numberSignIds"
      @strip-sign-ids="stripSignIds"
    />

    <ImportSignDialog
      v-if="showImportSignDialog"
      :initial-glyph-folder="appPreferences.fonts.glyphFolder"
      :document-mdc="fullDocumentMdc()"
      @close="showImportSignDialog = false"
      @saved-to-folder="onImportedSignSavedToFolder"
      @embedded-in-document="onImportedSignEmbedded"
    />

    <LibrarySearchDialog
      v-if="libraryDialogMode"
      :mode="libraryDialogMode"
      :templates="templateItems"
      :corpus-files="corpusItems"
      :initial-folder="currentDirectory"
      :search-hits="folderSearchHits"
      :searching="isSearchingFolder"
      @close="libraryDialogMode = ''"
      @select-template="openTemplate"
      @open-file="openPathFromLibrary"
      @browse-folder="browseSearchFolder"
      @search-folder="searchMdcInFolder"
    />

    <SignInfoEditor
      v-if="showSignInfoEditor"
      :sign-codes="allSignCodes"
      :signs="allSigns"
      @close="showSignInfoEditor = false"
    />

    <EditGroupModal
      v-if="editGroupModal.visible"
      :initial-mdc="editGroupModal.mdc"
      :embedded-header="embeddedHeaderOnly()"
      :in-tauri="inTauri"
      :submit-error="editGroupModal.error"
      :render-mdc-to-svg="renderMdcToSvg"
      @close="closeModal('editGroup')"
      @apply="submitEditGroupModal"
    />

    <InsertFormatModals
      :rotation-modal="rotationModal"
      :shading-modal="shadingModal"
      :zone-modal="zoneModal"
      :annotation-modal="annotationModal"
      :short-text-modal="shortTextModal"
      :philology-modal="philologyModal"
      :philology-marker-pairs="philologyMarkerPairs"
      :in-tauri="inTauri"
      :render-mdc-to-svg="renderMdcToSvg"
      @close="closeModal"
      @submit-rotation="submitRotationModal"
      @submit-shading="submitShadingModal"
      @submit-zone="submitZoneModal"
      @submit-annotation="submitAnnotationModal"
      @submit-short-text="submitShortTextModal"
      @insert-philology-marker="insertPhilologyMarker"
      @insert-philology-arrow="insertPhilologyArrow"
    />

    <!-- JSesh inline current-line MdC bar -->
    <div class="mdc-line-bar">
      <span class="mdc-line-label" :title="t('chrome.status.lineMdcTooltip', 'Current line Manuel de Codage (press Enter to apply)')">MdC</span>
      <input
        ref="lineMdcInputRef"
        v-model="lineMdcInput"
        type="text"
        class="mdc-line-input"
        spellcheck="false"
        :placeholder="t('chrome.status.lineMdcPlaceholder', 'Current line MdC (e.g. A1-A2:G17)')"
        @focus="lineMdcFocused = true"
        @blur="onLineMdcBlur"
        @keydown.enter.prevent="applyLineMdc"
        @keydown.esc.prevent="revertLineMdc"
      />
      <button
        v-if="lineMdcDirty"
        type="button"
        class="tb tb-apply-line"
        @mousedown.prevent
        @click="applyLineMdc"
        :title="t('chrome.status.lineMdcApplyTitle', 'Apply current line MdC (Enter)')"
      >{{ t('generic.apply.text', 'Apply') }}</button>
    </div>

    <!-- Status bar -->
    <div class="statusbar">
      <div class="status-left">
        <span class="status-badge">{{ inputModeLabel(wysiwygState.inputMode) }}</span>
        <code v-if="wysiwygState.code" class="status-chip status-code">{{ wysiwygState.code }}</code>
        <span v-if="wysiwygState.separator && wysiwygState.separator !== ' '" class="status-chip">{{ wysiwygState.separator }}</span>
        <span class="status-msg">{{ basicHieroHoverMessage || parseResult || t('chrome.status.ready', 'Ready') }}</span>
      </div>
      <div class="status-right">
        <span
          v-if="wysiwygState.originalCoordinates"
          class="status-tag"
          :title="t('chrome.status.coordinatesTitle', 'Original document coordinates (last line number before caret)')"
        >|{{ wysiwygState.originalCoordinates }}</span>
        <span v-if="wysiwygState.innerCursor" class="status-tag">{{ t('chrome.status.inner', 'Inner') }}</span>
        <span v-if="wysiwygState.inZone" class="status-tag">{{ t('chrome.status.zone', 'Zone') }}</span>
        <span v-if="wysiwygState.inCartouche" class="status-tag">{{ t('chrome.status.cartouche', 'Cartouche') }}</span>
        <span v-if="wysiwygState.selection > 0" class="status-tag">{{ t('chrome.status.selectedCount', '{0} selected', wysiwygState.selection) }}</span>
        <span v-if="wysiwygState.mdc || mdcInput" class="status-mdc">{{ wysiwygState.mdc || mdcInput }}</span>
        <BasicHieroglyphsMenu
          ref="basicHieroglyphsMenuRef"
          :in-tauri="inTauri"
          :is-dark="appPreferences.other.theme === 'DARK'"
          :glyph-folder="appPreferences.fonts.glyphFolder"
          :families="families"
          :all-signs="allSigns"
          @insert-sign="insertPaletteSign"
          @hover-sign="onBasicHieroHover"
        />
      </div>
    </div>
  </div>
</template>

<script setup>
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { getVersion } from '@tauri-apps/api/app'
import { listen } from '@tauri-apps/api/event'
import { getCurrentWindow } from '@tauri-apps/api/window'
import JSeshEditor from './JSeshEditor.vue'
import FallbackMenuBar from './FallbackMenuBar.vue'
import { installFontMetrics } from './font-metrics.js'
import EditorToolbar from './EditorToolbar.vue'
import BasicHieroglyphsMenu from './BasicHieroglyphsMenu.vue'
import SignPalettePane from './SignPalettePane.vue'
import EditorContextMenu from './EditorContextMenu.vue'
import AboutDialog from './AboutDialog.vue'
import PreferencesDialog from './PreferencesDialog.vue'
import GlossaryDialog from './GlossaryDialog.vue'
import EditGroupModal from './EditGroupModal.vue'
import InsertFormatModals from './InsertFormatModals.vue'
import SignInfoEditor from './SignInfoEditor.vue'
import CommandFinderDialog from './CommandFinderDialog.vue'
import ExportDialog from './ExportDialog.vue'
import DocumentSettingsDialog from './DocumentSettingsDialog.vue'
import DocumentResourcesDialog from './DocumentResourcesDialog.vue'
import ImportSignDialog from './ImportSignDialog.vue'
import LibrarySearchDialog from './LibrarySearchDialog.vue'
import {
  applyLiveUiPreferences,
  preferencesStorageKey,
} from './application-preferences.js'
import {
  applyUiLabelsPayload,
  resolvedLocale,
  syncLocaleWithBackend,
  t,
  tNoColon,
} from './i18n.js'
import {
  decodeTextFile,
  rasterizeSvg,
  splitJSeshHeaderFallback,
} from './text-file-utils.js'

const recentFilesStorageKey = 'jsesh_recent_files'
const workingDirectoryStorageKey = 'jsesh_working_directory'
const exportPreferencesStorageKey = 'jsesh_export_preferences'
const defaultDocSettingsStorageKey = 'jsesh_default_document_settings'
const menuBannerDismissedStorageKey = 'jsesh_menu_banner_dismissed'
const maxRecentFiles = 10

const isTauri = () => !!window.__TAURI_INTERNALS__
const inTauri = ref(isTauri())

const loadRecentFiles = () => {
  try {
    const stored = localStorage.getItem(recentFilesStorageKey)
    if (!stored) return []
    const parsed = JSON.parse(stored)
    if (!Array.isArray(parsed) || parsed.some(path => typeof path !== 'string')) return []
    return [...new Set(parsed.filter(path => path.trim()))].slice(0, maxRecentFiles)
  } catch {
    return []
  }
}

const loadWorkingDirectory = () => {
  try {
    return localStorage.getItem(workingDirectoryStorageKey) || ''
  } catch {
    return ''
  }
}

const loadExportPreferences = (appPrefs) => {
  const defaults = {
    format: 'pdf',
    title: '',
    author: '',
    keywords: '',
    pageSize: 'A4',
    showPageNumbers: true,
    encapsulated: false,
    cadratHeight: appPrefs?.export?.quadratHeightFile || 18,
    scale: 1.0,
    paginated: false,
    rtfMode: appPrefs?.export?.granularity === 'picture-per-cadrat'
      ? 'picture_per_cadrat'
      : appPrefs?.export?.granularity === 'grouped-cadrats'
        ? 'grouped_cadrats'
        : 'one_large_picture',
    rtfRespectTextLayout: appPrefs?.export?.respectTextLayout !== false,
    background: false,
    transparent: true,
    svgIncludeMdc: true,
    svgAnnotateCode: true,
    svgAnnotateSid: true,
    svgAnnotateEnding: false,
    svgAnnotateGrammar: false,
    svgAnnotateZone: true,
    svgAnnotateModifiers: '',
    unicodeControls: (appPrefs?.clipboard?.textFormat || 'unicode17') === 'unicode17',
    unicodeApproximations: !!appPrefs?.clipboard?.unicodeApproximations,
    unicodeRtl: false,
    selectionOnly: false,
  }
  try {
    const stored = localStorage.getItem(exportPreferencesStorageKey)
    if (!stored) return defaults
    const parsed = JSON.parse(stored)
    return parsed && typeof parsed === 'object' ? { ...defaults, ...parsed } : defaults
  } catch {
    return defaults
  }
}

const builtinDefaultDocumentSettings = () => ({
  unit: 18,
  small_body_scale_limit: 12,
  use_lines_for_shading: false,
  use_underline_for_red: false,
  page_width: 0,
  page_height: 0,
  margin_left: 0,
  margin_right: 0,
  margin_top: 0,
  margin_bottom: 0,
  page_number_position: 'NONE',
  page_title_position: 'NONE',
  page_texts_alternate: false,
  page_title: '',
  settings: {
    layout: 'Horizontal',
    dir: 'LeftToRight',
    quadratheight: 100,
    quadratwidth: +((22 / 18) * 100).toFixed(6),
    signheight: 100,
    linegap: +((6 / 18) * 100).toFixed(6),
    columngap: +((8 / 18) * 100).toFixed(6),
    quadratgap: +((2 / 18) * 100).toFixed(6),
    innerquadratgap: +((2 / 18) * 100).toFixed(6),
    columnquadratgap: +((2 / 18) * 100).toFixed(6),
    cartouchelinewidth: +((1 / 18) * 100).toFixed(6),
    textbaseline: +((4 / 18) * 100).toFixed(6),
    underlinegap: +((2 / 18) * 100).toFixed(6),
    smalltextsize: +((7.2 / 18) * 100).toFixed(6),
    fitsigns: true,
    honourmaxquadratwidth: true,
    uniformquadratscaling: false,
    centresmallsigns: false,
    retrograde: false,
  },
})

const loadDefaultDocumentSettings = () => {
  const defaults = builtinDefaultDocumentSettings()
  try {
    const stored = localStorage.getItem(defaultDocSettingsStorageKey)
    if (!stored) return defaults
    const parsed = JSON.parse(stored)
    if (!parsed || typeof parsed !== 'object') return defaults
    return {
      ...defaults,
      ...parsed,
      settings: { ...defaults.settings, ...(parsed.settings || {}) },
    }
  } catch {
    return defaults
  }
}

const props = defineProps({
  startupPreferences: { type: Object, required: true },
})

const appPreferences = ref(props.startupPreferences)
const fontPreferencesPayload = computed(() => {
  const fonts = appPreferences.value?.fonts || {}
  return {
    baseFont: fonts.baseFont || 'Serif',
    baseFontSize: Number(fonts.baseFontSize) || 12,
    transliterationFont: fonts.transliterationFont || 'Serif',
    transliterationFontSize: Number(fonts.transliterationFontSize) || 12,
    useUnicode: fonts.useUnicode !== false,
    useEmbeddedFont: fonts.useEmbeddedFont !== false,
    yodChoice: fonts.yodChoice || 'UA7BD',
  }
})
const appVersion = ref('0.1.0')

const showAbout = ref(false)
const showPreferences = ref(false)
const showGlossaryEditor = ref(false)
const showSignInfoEditor = ref(false)
const showCommandFinder = ref(false)
const showExportDialog = ref(false)
const showDocumentSettings = ref(false)
const showDocumentResources = ref(false)
const showImportSignDialog = ref(false)
const libraryDialogMode = ref('')
const showMenuReorgBanner = ref((() => {
  try {
    return localStorage.getItem(menuBannerDismissedStorageKey) !== '1'
  } catch {
    return true
  }
})())
const dismissMenuReorgBanner = () => {
  showMenuReorgBanner.value = false
  try { localStorage.setItem(menuBannerDismissedStorageKey, '1') } catch {}
}
const openMenuGuideFromBanner = () => {
  dismissMenuReorgBanner()
  executeCommand('help.menu_guide')
}

const showToolbar = ref(true)
const showPalette = ref(false)
const showMdcPanels = ref(false)
const showKerningMarks = ref(false)
const showTabs = ref(false)
const showLineBreaks = ref(false)
const showZoneLimits = ref(false)
const showPageLimits = ref(false)
const showWrapToWindowWidth = ref(false)

const copySizeStorageKey = 'jsesh_copy_size'
const loadCopySize = () => {
  try {
    const val = localStorage.getItem(copySizeStorageKey)
    return ['small', 'large', 'wysiwyg'].includes(val) ? val : 'wysiwyg'
  } catch {
    return 'wysiwyg'
  }
}
const copySize = ref(loadCopySize())
const setCopySize = (size) => {
  copySize.value = size
  try { localStorage.setItem(copySizeStorageKey, size) } catch {}
}

const rotationModal = ref({ visible: false, angle: 90 })
const shadingModal = ref({ visible: false, mode: 'quadrat' })
const editGroupModal = ref({
  visible: false,
  mdc: '',
  error: '',
})
const zoneModal = ref({
  visible: false,
  mode: 'insert',
  content: '',
  layout: 'lines',
  dir: 'lr',
  scale: 100,
  width: null,
  height: null,
  tabGap: null,
  separator: null,
  frame: false,
  fill: false,
})
const annotationModal = ref({ visible: false, kind: 'haplography', size: 100, fill: false })
const shortTextModal = ref({ visible: false, script: 'l', text: '' })
const philologyModal = ref({ visible: false })
const philologyMarkerPairs = computed(() => [
  { key: 'erased', label: t('text.addErasedSigns.ShortDescription', 'Erased Signs'), start: '[[', end: ']]' },
  { key: 'editor', label: t('text.addEditorAddition.ShortDescription', 'Editor Addition'), start: '[&', end: '&]' },
  { key: 'superfluous', label: t('text.addEditorSuperfluous.ShortDescription', 'Editor Superfluous'), start: '[{', end: '}]' },
  { key: 'readable', label: t('text.addPreviouslyReadable.ShortDescription', 'Previously Readable'), start: '["', end: '"]' },
  { key: 'scribe', label: t('text.addScribeAddition.ShortDescription', 'Scribe Addition'), start: "['", end: "']" },
  { key: 'minor', label: t('text.addMinorAddition.ShortDescription', 'Minor Addition'), start: '[(', end: ')]' },
  { key: 'dubious', label: t('text.addDubious.ShortDescription', 'Dubious'), start: '[?', end: '?]' },
])

const showFindBar = ref(false)
const findQuery = ref('')
const findMode = ref('auto')
const findBarInput = ref(null)
const lastFoundIndex = ref(-1)

const contextMenu = ref({ visible: false, x: 0, y: 0 })

const exportPreferences = ref(loadExportPreferences(props.startupPreferences))
const isExporting = ref(false)
const exportDialogError = ref('')
const lastExportState = ref(null)
const lastExportFormatLabel = computed(() => {
  const fmt = lastExportState.value?.opts?.format
  if (!fmt) return ''
  switch (fmt) {
    case 'pdf': return t('export.format.PDF.text', 'PDF')
    case 'rtf': return t('export.format.RTF.text', 'RTF')
    case 'svg': return t('export.format.SVG.text', 'SVG')
    case 'eps': return t('export.format.EPS.text', 'EPS')
    case 'emf': return t('export.format.EMF.text', 'EMF')
    case 'wmf': return t('export.format.WMF.text', 'WMF')
    case 'pct': return t('export.format.MACPICT.text', 'MacPict')
    case 'html': return t('export.format.HTML.text', 'HTML')
    case 'png': return 'PNG'
    case 'jpg': return 'JPEG'
    case 'unicode': return 'Unicode'
    default: return String(fmt).toUpperCase()
  }
})

const defaultDocumentSettings = ref(loadDefaultDocumentSettings())
const docSettingsDraft = ref(null)
const docSettingsError = ref('')
const documentEmbeddedSigns = ref({ max_id: 0, signs: [] })

const templateItems = ref([])
const corpusItems = ref([])
const folderSearchHits = ref([])
const isSearchingFolder = ref(false)

const glossaryEntries = ref([])
const glossaryInitialMdc = ref('')
const glossaryInitialError = ref('')

const editorToolbarRef = ref(null)
const basicHieroglyphsMenuRef = ref(null)
const basicHieroHoverMessage = ref('')

const wysiwygEditor = ref(null)
const isJustified = ref(false)
const wysiwygState = ref({
  mdc: 'A1 A2 G17',
  code: '',
  separator: ' ',
  inputMode: 'HIEROGLYPHS',
  caret: 0,
  length: 0,
  selection: 0,
  selectionStart: 0,
  selectionEnd: 0,
  error: undefined,
  canUndo: false,
  canRedo: false,
  caretPath: [0],
  innerCursor: false,
  inZone: false,
  inCartouche: false,
  hasSignAtCaret: false,
  lineMdc: '',
  lineAlignment: 'START',
  caretRightToLeft: false,
  caretVertical: false,
  signIdsNumbered: false,
  maxSignId: 0,
  philologyIsSign: true,
  originalCoordinates: '',
})
const selectedItemCount = ref(0)
const editorArrowDirection = ref('LEFT_TO_RIGHT')
const editorArrowOrientation = ref('HORIZONTAL')
const lineMdcInputRef = ref(null)
const lineMdcInput = ref('')
const lineMdcFocused = ref(false)
const lineMdcDirty = computed(() => lineMdcInput.value !== (wysiwygState.value.lineMdc ?? ''))

const recentFiles = ref(loadRecentFiles())
const currentDirectory = ref(loadWorkingDirectory())
const currentFilePath = ref('')
const docName = ref('untitled')
const isDirty = ref(false)

const documentHeader = ref('')
const mdcInput = ref('A1 A2 G17')
const currentDocument = ref(null)
const parseResult = ref('')
const jsonOutput = ref('')
const svgOutput = ref('')
const isRendering = ref(false)
const zoom = ref(1.0)
const glyFileInput = ref(null)
const importDocInput = ref(null)
const signPalettePaneRef = ref(null)

const allSignCodes = ref([])
const allSigns = ref([])
const families = ref([
  ['A', 'Man and his occupations'], ['B', 'Woman and her occupations'], ['C', 'Anthropomorphic Deities'],
  ['D', 'Parts of the human body'], ['E', 'Mammals'], ['F', 'Parts of mammals'], ['G', 'Birds'], ['H', 'Parts of birds'],
  ['I', 'Amphibious animals, reptiles'], ['K', 'Fishes and parts of fishes'], ['L', 'Invertebrata'], ['M', 'Trees and plants'],
  ['N', 'Sky'], ['O', 'Buildings'], ['P', 'Ships'], ['Q', 'Domestic and funerary furniture'], ['R', 'Temple furniture and sacred symbols'],
  ['S', 'Crowns, dresses, staves'], ['T', 'Warfare, hunting'], ['U', 'Agriculture'], ['V', 'Rope, fibre, baskets'], ['W', 'Vessels'],
  ['X', 'Loaves'], ['Y', 'Writing'], ['Z', 'Strokes'],
])

let suppressNextDirty = false
let allowWindowClose = false
let unlistenWindowClose = null
let unlistenMenuCommand = null
let unlistenOpenRecent = null
let unlistenUiLocaleChanged = null

const fullDocumentMdc = () => documentHeader.value + (wysiwygState.value.mdc || '')

const zoomIn = () => { zoom.value = Math.min(5, +(zoom.value + 0.1).toFixed(2)) }
const zoomOut = () => { zoom.value = Math.max(0.2, +(zoom.value - 0.1).toFixed(2)) }
const zoomReset = () => { zoom.value = 1.0 }

const closeTransientPopups = () => {
  contextMenu.value.visible = false
  editorToolbarRef.value?.closePopups?.()
  basicHieroglyphsMenuRef.value?.close?.()
}

const setEditorLineAlignment = async (alignment) => {
  const editor = wysiwygEditor.value
  if (!editor) return
  await editor.setLineAlignment(alignment)
  editor.focus()
}

const onBasicHieroHover = (code) => {
  if (!code) {
    basicHieroHoverMessage.value = ''
    return
  }
  const info = allSigns.value.find((s) => s.code === code)
  if (!info) {
    basicHieroHoverMessage.value = code
    return
  }
  const parts = [code]
  if (info.values?.length) parts.push(info.values.slice(0, 4).join(', '))
  const label = (resolvedLocale.value === 'fr' ? info.name_fr : null) || info.name_en || info.name_fr
  if (label && label !== code) parts.push(label)
  basicHieroHoverMessage.value = parts.join(' — ')
}

const openContextMenu = async (event) => {
  closeTransientPopups()
  wysiwygEditor.value?.closePopups?.()
  await wysiwygEditor.value?.prepareContextMenu?.(event.clientX, event.clientY)
  const maxX = Math.max(8, window.innerWidth - 230)
  const maxY = Math.max(8, window.innerHeight - 440)
  contextMenu.value = {
    visible: true,
    x: Math.min(event.clientX, maxX),
    y: Math.min(event.clientY, maxY),
  }
}

const runContextCommand = async (id) => {
  contextMenu.value.visible = false
  await executeCommand(id)
}

const runContextRotation = async (deg) => {
  contextMenu.value.visible = false
  await applyRotationAngle(deg)
}

const splitJSeshHeader = async (rawText) => {
  const source = rawText || ''
  if (isTauri()) {
    return await invoke('strip_jsesh_header_command', { text: source })
  }
  return splitJSeshHeaderFallback(source)
}

const onWysiwygChange = (event) => {
  const detail = event?.detail ?? event
  if (!detail || typeof detail.mdc !== 'string') return
  const prevMdc = wysiwygState.value.mdc
  wysiwygState.value = { ...detail }
  if (wysiwygEditor.value && typeof wysiwygEditor.value.isJustified === 'boolean') {
    isJustified.value = wysiwygEditor.value.isJustified
  }
  if (wysiwygEditor.value && typeof wysiwygEditor.value.isWrapToWindowWidth === 'boolean') {
    showWrapToWindowWidth.value = wysiwygEditor.value.isWrapToWindowWidth
  }
  selectedItemCount.value = detail.selection
  if (!lineMdcFocused.value && typeof detail.lineMdc === 'string') {
    lineMdcInput.value = detail.lineMdc
  }
  if (detail.mdc !== prevMdc) {
    mdcInput.value = documentHeader.value + detail.mdc
    if (!suppressNextDirty) isDirty.value = true
  }
  if (detail.error) {
    parseResult.value = detail.error
  }
}

const setEditorBodyMdc = async (
  body,
  {
    undoable = false,
    dirty = false,
    header = null,
    clearHeader = false,
    dialect = null,
    philologyIsSign = null,
    recoverOnError = null,
  } = {},
) => {
  const editor = wysiwygEditor.value
  suppressNextDirty = true
  try {
    let res = null
    if (editor) {
      res = await editor.setMdc(body, {
        undoable,
        header,
        clearHeader,
        dialect,
        philologyIsSign,
        recoverOnError,
      })
      if (res && !res.parsedOk && !recoverOnError) {
        parseResult.value = res.parseErrors?.[0] || 'Invalid MdC syntax'
        return res
      }
      if (typeof res?.header === 'string') {
        documentHeader.value = res.header
      }
      if (res?.hadParseErrors) {
        const msg = res.parseErrors?.[0] || 'Syntax error(s) recovered'
        parseResult.value = `Warning: recovered from syntax error(s): ${msg}`
      }
      wysiwygState.value = { ...editor.state }
      isJustified.value = !!editor.isJustified
      showWrapToWindowWidth.value = !!editor.isWrapToWindowWidth
      selectedItemCount.value = editor.state.selection
    }
    if (!lineMdcFocused.value) {
      lineMdcInput.value = editor?.state?.lineMdc ?? ''
    }
    mdcInput.value = documentHeader.value + (editor?.state?.mdc ?? body)
    isDirty.value = dirty
    return res
  } finally {
    suppressNextDirty = false
  }
}

const onLineMdcBlur = () => {
  lineMdcFocused.value = false
}

const applyLineMdc = async () => {
  const editor = wysiwygEditor.value
  if (!editor) return
  const res = await editor.mutate('setCurrentLineMdc', lineMdcInput.value)
  if (res?.applied) {
    lineMdcInput.value = res.snapshot?.state?.lineMdc ?? (wysiwygState.value.lineMdc ?? '')
    lineMdcFocused.value = false
    if (res.message) parseResult.value = res.message
    editor.focus()
  } else {
    parseResult.value = res?.message || 'Invalid MdC'
    nextTick(() => lineMdcInputRef.value?.focus())
  }
}

const revertLineMdc = () => {
  lineMdcInput.value = wysiwygState.value.lineMdc ?? ''
  lineMdcFocused.value = false
  wysiwygEditor.value?.focus()
}

const applyHeaderOptionsToEditor = async (rawHeaderOrDoc) => {
  const editor = wysiwygEditor.value
  if (!editor) return
  const raw = rawHeaderOrDoc || ''
  await editor.setOptions({
    header: raw,
    clearHeader: !raw.trim(),
  })
}

const isCurrentDocRtl = () => !!wysiwygEditor.value?.isRightToLeft

const markDocumentDirty = () => {
  isDirty.value = true
}

const confirmDiscardChanges = async () => {
  if (!isDirty.value) return true
  if (isTauri()) {
    try {
      const { confirm } = await import('@tauri-apps/plugin-dialog')
      return await confirm('Discard unsaved changes to this document?', {
        title: 'Unsaved Changes',
        kind: 'warning',
      })
    } catch (error) {
      console.error('Native confirm dialog failed:', error)
    }
  }
  return window.confirm('Discard unsaved changes to this document?')
}

const updateNativeWindowTitle = () => {
  if (!isTauri()) return
  const marker = isDirty.value ? ' *' : ''
  getCurrentWindow().setTitle(`${docName.value}${marker} - Rsesh`).catch(error => {
    console.error('Unable to update window title:', error)
  })
}

watch([docName, isDirty], updateNativeWindowTitle)

const setupWindowCloseGuard = async () => {
  if (!isTauri()) return
  try {
    unlistenWindowClose = await getCurrentWindow().onCloseRequested(async (event) => {
      if (allowWindowClose || !isDirty.value) return
      event.preventDefault()
      if (await confirmDiscardChanges()) {
        allowWindowClose = true
        await getCurrentWindow().close()
      }
    })
  } catch (error) {
    console.error('Unable to install unsaved-changes close guard:', error)
  }
}

// ============================================================
// Glossary
// ============================================================

const loadGlossary = async () => {
  if (!isTauri()) return
  try {
    const entries = await invoke('get_glossary_entries')
    if (!Array.isArray(entries)) throw new Error('Glossary response must be an array')
    glossaryEntries.value = entries
    glossaryInitialError.value = ''
  } catch (error) {
    console.error('Unable to load glossary:', error)
    glossaryInitialError.value = 'The glossary could not be loaded: ' + (error.message || error)
  }
}

const selectedMdc = async () => {
  const editor = wysiwygEditor.value
  if (!editor || wysiwygState.value.selection === 0) return ''
  return await editor.getSelectedMdc()
}

const openGlossaryEditor = () => {
  glossaryInitialMdc.value = ''
  glossaryInitialError.value = ''
  showGlossaryEditor.value = true
  loadGlossary()
}

const prepareToAddGlossaryEntry = async () => {
  try {
    const mdc = await selectedMdc()
    if (!mdc) return
    glossaryInitialMdc.value = mdc
    glossaryInitialError.value = ''
    showGlossaryEditor.value = true
  } catch (error) {
    console.error('Unable to convert selected text to MdC:', error)
    glossaryInitialMdc.value = ''
    glossaryInitialError.value = 'The selected text could not be converted to MdC.'
    showGlossaryEditor.value = true
  }
}

// ============================================================
// Preferences & Arrows
// ============================================================

const openPreferences = () => {
  showPreferences.value = true
}

const savePreferences = (updated) => {
  try {
    const serialized = JSON.stringify(updated)
    localStorage.setItem(preferencesStorageKey, serialized)
    appPreferences.value = JSON.parse(serialized)
  } catch (error) {
    console.error('Unable to save application preferences:', error)
    parseResult.value = 'Preferences could not be saved in this app storage.'
    return
  }
  applyLiveUiPreferences(appPreferences.value)
  syncLocaleWithBackend(invoke, appPreferences.value.other.locale, isTauri())
    .then(() => {
      syncNativeUiMenus()
    })
    .catch(error => {
      console.error('Unable to synchronize UI locale:', error)
    })
  saveExportPreferencesLocal({
    ...exportPreferences.value,
    rtfMode: appPreferences.value.export.granularity === 'picture-per-cadrat'
      ? 'picture_per_cadrat'
      : appPreferences.value.export.granularity === 'grouped-cadrats'
        ? 'grouped_cadrats'
        : 'one_large_picture',
    rtfRespectTextLayout: appPreferences.value.export.respectTextLayout !== false,
  })
  showPreferences.value = false
  editorArrowDirection.value = appPreferences.value.other.arrowKeyDirection
  editorArrowOrientation.value = appPreferences.value.other.arrowKeyOrientation || 'HORIZONTAL'
  applyEditorArrowPolicy()
  parseResult.value = 'Application preferences saved'
  refreshFontMetrics().then(() => {
    wysiwygEditor.value?.render()
  })
}

const applyEditorArrowPolicy = async () => {
  const editor = wysiwygEditor.value
  if (!editor) return
  await editor.setOptions({
    arrowPolicy: appPreferences.value.other.arrowKeyPolicy,
    arrowDirection: editorArrowDirection.value,
    arrowOrientation: editorArrowOrientation.value,
  })
}

const persistArrowPreferences = () => {
  try {
    localStorage.setItem(preferencesStorageKey, JSON.stringify(appPreferences.value))
  } catch (error) {
    console.error('Unable to persist arrow preferences:', error)
  }
}

const toggleEditorArrowDirection = () => {
  if (appPreferences.value.other.arrowKeyPolicy !== 'LOGICAL_SWITCHABLE') return
  editorArrowDirection.value = editorArrowDirection.value === 'LEFT_TO_RIGHT' ? 'RIGHT_TO_LEFT' : 'LEFT_TO_RIGHT'
  appPreferences.value.other.arrowKeyDirection = editorArrowDirection.value
  persistArrowPreferences()
  applyEditorArrowPolicy()
}

const toggleEditorArrowOrientation = () => {
  if (appPreferences.value.other.arrowKeyPolicy !== 'LOGICAL_SWITCHABLE') return
  editorArrowOrientation.value = editorArrowOrientation.value === 'HORIZONTAL' ? 'VERTICAL' : 'HORIZONTAL'
  appPreferences.value.other.arrowKeyOrientation = editorArrowOrientation.value
  persistArrowPreferences()
  applyEditorArrowPolicy()
}

// ============================================================
// WYSIWYG Editing Helpers (Rust EditorSession Mutations via Tauri)
// ============================================================

const runEditorMutation = async (action, arg = null) => {
  const editor = wysiwygEditor.value
  if (!editor) return false
  const res = await editor.mutate(action, arg)
  if (typeof res?.header === 'string') {
    documentHeader.value = res.header
    mdcInput.value = documentHeader.value + (wysiwygState.value.mdc || '')
  }
  editor.focus()
  if (res?.message) parseResult.value = res.message
  return !!res?.applied
}

const insertPaletteSign = async (code) => {
  const clean = (code || '').trim()
  if (!clean) return
  const editor = wysiwygEditor.value
  if (editor) {
    await editor.insertSign(clean)
    editor.focus()
    parseResult.value = 'Inserted ' + clean
  }
}

const insertMdcIntoEditor = async (mdc, statusLabel) => {
  const editor = wysiwygEditor.value
  if (!editor) return
  await editor.insertMdc(mdc)
  editor.focus()
  if (statusLabel) parseResult.value = statusLabel
}

const applyShadingMask = (mask) => runEditorMutation('applyShadingMask', mask)
const applySignShadingMask = (mask) => runEditorMutation('applySignShadingMask', mask)

const applyRotationAngle = (angle) => {
  const normalized = ((Math.round(Number(angle)) % 360) + 360) % 360
  return runEditorMutation('applyRotationAngle', normalized)
}

const applyReverseSign = () => runEditorMutation('applyReverseSign')
const applySignSize = (percent) => runEditorMutation('applySignSize', Number(percent))
const paintSelectionColor = (red) => runEditorMutation('paintSelectionColor', !!red)
const setWordEnding = (ending) => runEditorMutation('setWordEnding', ending)
const toggleGrammar = () => runEditorMutation('toggleGrammar')
const toggleFillTabCell = () => runEditorMutation('toggleFillTabCell')
const wrapSelectionInCartouche = (typeCode) => runEditorMutation('wrapSelectionInCartouche', typeCode || '')
const wrapSelectionInPhilology = (kind) => runEditorMutation('wrapSelectionInPhilology', kind)
const explodeTargetGroup = () => runEditorMutation('explodeTargetGroup')
const stackTargetGroup = () => runEditorMutation('stackTargetGroup')

const inputModeLabel = (mode) => ({
  HIEROGLYPHS: t('edit.setModeHieroglyphs.Name', 'Hieroglyphs'),
  LATIN: t('edit.setModeLatin.Name', 'Latin'),
  ITALIC: t('edit.setModeItalic.Name', 'Italic'),
  BOLD: t('edit.setModeBold.Name', 'Bold'),
  TRANSLITERATION: t('edit.setModeTranslit.Name', 'Translit.'),
  UPPERCASE_TRANSLITERATION: t('edit.setModeUppercaseTranslit.Name', 'Upper Tr.'),
  LINE_NUMBER: t('edit.setModeLineNumber.Name', 'Line #'),
}[mode || 'HIEROGLYPHS'] || t('edit.setModeHieroglyphs.Name', 'Hieroglyphs'))

const setEditorInputMode = async (mode) => {
  const editor = wysiwygEditor.value
  if (!editor) return
  await editor.setInputMode(mode)
  editor.focus()
  parseResult.value = `Input mode: ${inputModeLabel(mode)}`
}

const handleLineNumberToolbarClick = async () => {
  if (wysiwygState.value.inputMode === 'LINE_NUMBER') {
    await executeCommand('insert.next_line_number')
  } else {
    await setEditorInputMode('LINE_NUMBER')
  }
}

const anyInlineModalOpen = () => (
  rotationModal.value.visible ||
  shadingModal.value.visible ||
  editGroupModal.value.visible ||
  zoneModal.value.visible ||
  annotationModal.value.visible ||
  shortTextModal.value.visible ||
  philologyModal.value.visible
)

const closeModal = (name) => {
  if (name === 'rotation') rotationModal.value.visible = false
  else if (name === 'shading') shadingModal.value.visible = false
  else if (name === 'editGroup') editGroupModal.value.visible = false
  else if (name === 'zone') zoneModal.value.visible = false
  else if (name === 'annotation') annotationModal.value.visible = false
  else if (name === 'shortText') shortTextModal.value.visible = false
  else if (name === 'philology') philologyModal.value.visible = false
  nextTick(() => wysiwygEditor.value?.focus())
}

const closeAllInlineModals = () => {
  rotationModal.value.visible = false
  shadingModal.value.visible = false
  editGroupModal.value.visible = false
  zoneModal.value.visible = false
  annotationModal.value.visible = false
  shortTextModal.value.visible = false
  philologyModal.value.visible = false
  nextTick(() => wysiwygEditor.value?.focus())
}

const openRotationModal = () => {
  rotationModal.value = { visible: true, angle: 90 }
}

const submitRotationModal = async (angle) => {
  if (!Number.isFinite(Number(angle))) return
  await applyRotationAngle(Number(angle))
  closeModal('rotation')
}

const openShadingModal = (mode = 'quadrat') => {
  shadingModal.value = { visible: true, mode }
}

const submitShadingModal = async (mask) => {
  if (shadingModal.value.mode === 'sign') {
    await applySignShadingMask(mask)
  } else {
    await applyShadingMask(mask)
  }
  closeModal('shading')
}

const embeddedHeaderOnly = () => (documentHeader.value || '')
  .split('\n')
  .filter(l => l.startsWith('++JSesh_embedded_sign_') || l.startsWith('++JSesh_max_embedded_sign_id'))
  .map(l => `${l}\n`)
  .join('')

const editTargetGroupMdc = async () => {
  const editor = wysiwygEditor.value
  if (!editor) return
  const current = await editor.getTargetGroupMdc()
  if (current === null || current === undefined) {
    parseResult.value = 'Select a group or place cursor after one to edit'
    return
  }
  editGroupModal.value = {
    visible: true,
    mdc: current,
    error: '',
  }
}

const submitEditGroupModal = async (edited) => {
  editGroupModal.value.error = ''
  const applied = await runEditorMutation('editTargetGroupMdc', edited)
  if (!applied) {
    editGroupModal.value.error = parseResult.value || 'Unable to update group MdC.'
    return
  }
  closeModal('editGroup')
}

const openZoneModal = async () => {
  if (wysiwygState.value.inCartouche) {
    parseResult.value = 'Zones cannot be inserted inside a cartouche'
    return
  }
  const initial = (await selectedMdc()) || 'A1'
  zoneModal.value = {
    visible: true,
    mode: 'insert',
    content: initial,
    layout: 'lines',
    dir: isCurrentDocRtl() ? 'rl' : 'lr',
    scale: 100,
    width: null,
    height: null,
    tabGap: null,
    separator: null,
    frame: false,
    fill: false,
  }
}

const openEditZoneModal = async () => {
  const editor = wysiwygEditor.value
  if (!editor) return
  const current = await editor.getCurrentZone()
  if (!current) {
    parseResult.value = 'Place cursor inside a zone to edit'
    return
  }
  zoneModal.value = {
    visible: true,
    mode: 'edit',
    content: '',
    layout: current.layout || 'lines',
    dir: current.dir || 'lr',
    scale: Number.isFinite(Number(current.scale)) ? Number(current.scale) : 100,
    width: current.width ?? null,
    height: current.height ?? null,
    tabGap: current.tabGap ?? null,
    separator: current.separator ?? null,
    frame: !!current.frame,
    fill: !!current.fill,
  }
}

const submitZoneModal = async (data) => {
  if (data.mode === 'edit') {
    const scaleNum = Number(data.scale)
    const scale = Number.isFinite(scaleNum) && scaleNum > 0 ? Math.round(scaleNum) : 100
    const applied = await runEditorMutation('editCurrentZone', {
      layout: data.layout || 'lines',
      dir: data.dir || 'lr',
      scale,
      width: data.width,
      height: data.height,
      tabGap: data.tabGap,
      separator: data.separator,
      frame: !!data.frame,
      fill: !!data.fill,
    })
    if (applied) closeModal('zone')
    return
  }
  const content = (data.content || '').trim()
  if (!content) return
  const opts = [
    `layout=${data.layout || 'lines'}`,
    `dir=${data.dir || 'lr'}`,
  ]
  const scale = Number(data.scale)
  if (Number.isFinite(scale) && scale > 0 && scale !== 100) {
    opts.push(`scale=${Math.round(scale)}`)
  }
  if (data.frame) opts.push('frame')
  if (data.fill) opts.push('fill=yes')
  await insertMdcIntoEditor(`%zone[${opts.join(',')}](${content})`, 'Inserted zone')
  closeModal('zone')
}

const openAnnotationModal = (kind) => {
  annotationModal.value = { visible: true, kind, size: 100, fill: false }
}

const submitAnnotationModal = async (data) => {
  const sizeArg = data.fill
    ? 'fill'
    : String(Math.max(10, Math.round(Number(data.size) || 100)))
  const kind = data.kind === 'lacuna' ? 'lacuna' : 'haplography'
  await insertMdcIntoEditor(`%${kind}[size=${sizeArg}]`, `Inserted ${kind}`)
  closeModal('annotation')
}

const openShortTextModal = () => {
  shortTextModal.value = { visible: true, script: 'l', text: '' }
}

const submitShortTextModal = async (data) => {
  const text = data.text || ''
  if (!text.length) return
  const script = ['l', 'i', 'b', 't'].includes(data.script) ? data.script : 'l'
  const escaped = text.replaceAll('\\', '\\\\').replaceAll('+', '\\+')
  await insertMdcIntoEditor(`+${script}${escaped}+s`, 'Inserted short text')
  closeModal('shortText')
}

const openPhilologyModal = () => {
  philologyModal.value.visible = true
}

const insertPhilologyMarker = async (marker) => {
  await insertMdcIntoEditor(marker, `Inserted marker ${marker}`)
  closeModal('philology')
}

const insertPhilologyArrow = async (code) => {
  await insertPaletteSign(code)
  closeModal('philology')
}

const numberSignIds = () => runEditorMutation('numberSignIds')
const stripSignIds = () => runEditorMutation('stripSignIds')

// ============================================================
// Clipboard & Find
// ============================================================

const getCopySourceMdc = async () => {
  if (selectedItemCount.value > 0) return await selectedMdc()
  return wysiwygState.value.mdc || ''
}

const copyCadratHeight = () => {
  if (copySize.value === 'small') return appPreferences.value.export.quadratHeightSmall || 18
  if (copySize.value === 'large') return appPreferences.value.export.quadratHeightLarge || 45
  return Math.round((appPreferences.value.export.quadratHeightWysiwyg || 12) * 3 * zoom.value)
}

const defaultCopyFormat = () => {
  const cb = appPreferences.value.clipboard || {}
  if (!cb.text && cb.image) return 'png'
  return cb.textFormat || 'mdc'
}

const clipboardPrefsPayload = () => {
  const cb = appPreferences.value.clipboard || {}
  return {
    rtf: cb.rtf !== false,
    pdf: !!cb.pdf,
    image: !!cb.image,
    text: cb.text !== false,
    textFormat: cb.textFormat || 'mdc',
    unicodeApproximations: !!cb.unicodeApproximations,
  }
}

const copyAsFormatFallback = async (format) => {
  const source = await getCopySourceMdc()
  if (!source.trim()) {
    parseResult.value = 'Nothing to copy'
    return false
  }
  if (format === 'mdc' || format === 'unicode' || format === 'unicode17') {
    await navigator.clipboard.writeText(source)
    parseResult.value = 'Copied MdC'
    return true
  }
  const targetHeight = copyCadratHeight()
  if (format === 'svg') {
    const header = embeddedHeaderOnly()
    const svg = await renderMdcToSvg(header ? header + source : source, targetHeight)
    await navigator.clipboard.writeText(svg)
    parseResult.value = 'Copied SVG'
    return true
  }
  if (format === 'png') {
    const header = embeddedHeaderOnly()
    const svg = await renderMdcToSvg(header ? header + source : source, targetHeight * 2)
    const blob = await rasterizeSvg(svg, 'png', true)
    if (window.ClipboardItem && navigator.clipboard.write) {
      await navigator.clipboard.write([new window.ClipboardItem({ 'image/png': blob })])
      parseResult.value = 'Copied PNG image'
      return true
    }
    parseResult.value = 'PNG clipboard write is not supported in this webview; use Export…'
    return false
  }
  parseResult.value = `Copying ${format.toUpperCase()} requires the desktop app.`
  return false
}

const copyToClipboard = async ({ format = null, cut = false } = {}) => {
  const editor = wysiwygEditor.value
  try {
    if (isTauri() && editor) {
      const res = await editor.copyToClipboard({
        format,
        cut: !!cut,
        cadratHeight: copyCadratHeight(),
        userDir: appPreferences.value.fonts.glyphFolder || null,
        fontPreferences: fontPreferencesPayload.value,
        justified: isJustified.value,
        rtfMode: appPreferences.value.export.granularity,
        rtfRespectTextLayout: appPreferences.value.export.respectTextLayout !== false,
        clipboardPrefs: clipboardPrefsPayload(),
      })
      if (typeof res?.header === 'string') {
        documentHeader.value = res.header
        mdcInput.value = documentHeader.value + (wysiwygState.value.mdc || '')
      }
      if (res?.message) parseResult.value = res.message
      editor.focus()
      return
    }
    if (cut) {
      if (selectedItemCount.value > 0) {
        const ok = await copyAsFormatFallback(defaultCopyFormat())
        if (ok) {
          await editor?.deleteSelection()
          parseResult.value = 'Cut selection'
        }
      }
      editor?.focus()
      return
    }
    await copyAsFormatFallback(format || defaultCopyFormat())
    editor?.focus()
  } catch (error) {
    console.error('Copy failed:', error)
    parseResult.value = 'Copy failed: ' + (error?.message || error)
  }
}

const copyAsFormat = (format) => copyToClipboard({ format, cut: false })

const openExternalUrl = async (url) => {
  if (isTauri()) {
    try {
      await invoke('open_external_url_command', { url })
      return
    } catch (error) {
      parseResult.value = 'Unable to open link: ' + (error?.message || error)
      return
    }
  }
  window.open(url, '_blank', 'noopener')
}

const exportTextLibrary = async () => {
  if (!isTauri()) {
    parseResult.value = 'Exporting the text library requires the desktop app.'
    return
  }
  try {
    const { open } = await import('@tauri-apps/plugin-dialog')
    const selected = await open({
      defaultPath: await getWorkingDirectoryForDialog(),
      directory: true,
      multiple: false,
    })
    if (!selected) return
    const destDir = typeof selected === 'string' ? selected : selected.path
    if (!destDir) return
    const exportedPath = await invoke('export_text_library_command', { destDir })
    parseResult.value = `Exported text library to: ${exportedPath}`
  } catch (error) {
    parseResult.value = 'Export text library failed: ' + (error?.message || error)
  }
}

const pasteFromClipboard = async (forcePlainText = false) => {
  const editor = wysiwygEditor.value
  if (!editor) return
  try {
    if (isTauri()) {
      let fallbackText = null
      try {
        fallbackText = await navigator.clipboard.readText()
      } catch {}
      const res = await editor.pasteFromClipboard(!!forcePlainText, fallbackText)
      editor.focus()
      if (res) {
        if (typeof res.header === 'string') {
          documentHeader.value = res.header
        }
        if (res.embeddedSigns) {
          documentEmbeddedSigns.value = res.embeddedSigns
        }
        mdcInput.value = documentHeader.value + (wysiwygState.value.mdc || '')
        if (res.changed) isDirty.value = true
        if (res.message) parseResult.value = res.message
      }
      return
    }
    const raw = await navigator.clipboard.readText()
    const isTextMode = (wysiwygState.value.inputMode || 'HIEROGLYPHS') !== 'HIEROGLYPHS'
    if (!raw || (!forcePlainText && !isTextMode && !raw.trim())) {
      parseResult.value = 'Clipboard is empty'
      return
    }
    if (forcePlainText || isTextMode) {
      const res = await editor.insertPlainText(raw)
      editor.focus()
      if (res?.changed) {
        parseResult.value = 'Pasted plain text'
      }
      return
    }
    const { body } = await splitJSeshHeader(raw)
    await insertMdcIntoEditor(body || raw, 'Pasted MdC')
  } catch (error) {
    console.error('Paste failed:', error)
    parseResult.value = 'Paste failed: ' + (error?.message || error)
  }
}

const openFindBar = () => {
  showFindBar.value = true
  nextTick(() => {
    findBarInput.value?.focus()
    findBarInput.value?.select()
  })
}

const findInDocument = async (continueFromLast = true) => {
  const query = (findQuery.value || '').trim()
  const editor = wysiwygEditor.value
  if (!query || !editor) return
  const res = await editor.findInDocument(query, continueFromLast, findMode.value)
  lastFoundIndex.value = res?.itemIndex ?? -1
  if (res?.found) editor.focus()
  parseResult.value = res?.message || `Not found: "${findQuery.value}"`
}

// ============================================================
// Undo / Redo (Single Source)
// ============================================================

const undo = async () => {
  const editor = wysiwygEditor.value
  if (!editor || !wysiwygState.value.canUndo) {
    parseResult.value = 'Nothing to undo'
    return
  }
  await editor.undo()
  editor.focus()
  parseResult.value = 'Undone'
}

const redo = async () => {
  const editor = wysiwygEditor.value
  if (!editor || !wysiwygState.value.canRedo) {
    parseResult.value = 'Nothing to redo'
    return
  }
  await editor.redo()
  editor.focus()
  parseResult.value = 'Redone'
}

// ============================================================
// File Open, Save, Templates, Corpus & Folder Search
// ============================================================

const recentFileLabel = (path) => path.split(/[/\\]/).pop() || path

const getWorkingDirectoryForDialog = async () => {
  const { documentDir } = await import('@tauri-apps/api/path')
  if (!currentDirectory.value) return await documentDir()
  try {
    const { stat } = await import('@tauri-apps/plugin-fs')
    if ((await stat(currentDirectory.value)).isDirectory) return currentDirectory.value
  } catch {}
  currentDirectory.value = ''
  try { localStorage.removeItem(workingDirectoryStorageKey) } catch {}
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
  } catch {
    return false
  }
}

const persistRecentFiles = () => {
  try {
    localStorage.setItem(recentFilesStorageKey, JSON.stringify(recentFiles.value))
    return true
  } catch {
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
  try { localStorage.removeItem(recentFilesStorageKey) } catch {}
  parseResult.value = 'Recent files cleared'
}

const openGlyPayload = async (payload, name, path = '') => {
  if (!payload || typeof payload !== 'object') return false
  if (!(await confirmDiscardChanges())) return false
  const header = payload.header || ''
  const body = payload.body ?? ''
  documentHeader.value = header
  docName.value = (name || 'document').replace(/\.[^.]+$/, '')
  currentFilePath.value = path
  lastFoundIndex.value = -1

  const res = await setEditorBodyMdc(body, {
    undoable: false,
    dirty: false,
    header,
    clearHeader: !header.trim(),
    dialect: payload.dialect ?? null,
    philologyIsSign: typeof payload.philology_is_sign === 'boolean' ? payload.philology_is_sign : null,
    recoverOnError: true,
  })

  if (path) {
    recordRecentFile(path)
    if (isTauri()) await rememberWorkingDirectory(path)
  }
  const errors = payload.parse_errors?.length ? payload.parse_errors : (res?.parseErrors || [])
  if (payload.had_parse_errors || res?.hadParseErrors) {
    parseResult.value = `Opened with syntax error recovery (${errors.length}): ${errors[0] || 'Check document'}`
  } else {
    parseResult.value = `Opened: ${name || 'document'} (${body.length} chars)`
  }
  return true
}

const openMdcText = async (rawText, name, path = '') => {
  if (!(await confirmDiscardChanges())) return false
  const { header, body } = await splitJSeshHeader(rawText || '')
  documentHeader.value = header
  docName.value = (name || 'document').replace(/\.[^.]+$/, '')
  currentFilePath.value = path
  lastFoundIndex.value = -1

  const isHie = typeof name === 'string' && name.toLowerCase().endsWith('.hie')
  await setEditorBodyMdc(body, {
    undoable: false,
    dirty: false,
    header: documentHeader.value,
    clearHeader: !documentHeader.value.trim(),
    dialect: isHie ? 'TKSESH' : null,
    philologyIsSign: isHie ? false : null,
    recoverOnError: true,
  })

  if (path) {
    recordRecentFile(path)
    if (isTauri()) await rememberWorkingDirectory(path)
  }
  parseResult.value = `Opened: ${name || 'document'} (${body.length} chars)`
  return true
}

const openRecentFile = async (path) => {
  if (!isTauri()) {
    parseResult.value = 'Recent files can only be opened in the desktop app.'
    return
  }
  try {
    const payload = await invoke('read_gly_file_content', { path })
    await openGlyPayload(payload, recentFileLabel(path), path)
  } catch (error) {
    console.error('Unable to open recent file:', error)
    parseResult.value = 'Unable to open recent file: ' + (error.message || error)
  }
}

const openGlyFile = async () => {
  if (isTauri()) {
    try {
      const { open } = await import('@tauri-apps/plugin-dialog')
      const selected = await open({
        defaultPath: await getWorkingDirectoryForDialog(),
        multiple: false,
        filters: [{ name: 'JSesh / MDC', extensions: ['gly', 'hie', 'txt', 'mdc'] }],
      })
      if (!selected) return
      const path = typeof selected === 'string' ? selected : selected.path
      const payload = await invoke('read_gly_file_content', { path })
      await openGlyPayload(payload, recentFileLabel(path), path)
      return
    } catch (e) {
      console.error('Tauri open failed:', e)
      parseResult.value = 'Unable to open file: ' + (e.message || e)
      return
    }
  }
  if (glyFileInput.value) glyFileInput.value.click()
}

const importPdfRtfFile = async () => {
  if (isTauri()) {
    try {
      const { open } = await import('@tauri-apps/plugin-dialog')
      const selected = await open({
        defaultPath: await getWorkingDirectoryForDialog(),
        multiple: false,
        filters: [{ name: 'PDF / RTF with JSesh MdC', extensions: ['pdf', 'rtf'] }],
      })
      if (!selected) return
      const path = typeof selected === 'string' ? selected : selected.path
      const payload = await invoke('import_document_file_command', { path })
      const opened = await openMdcText(payload.raw_text, recentFileLabel(path), '')
      if (opened) {
        await rememberWorkingDirectory(path)
        parseResult.value = `Imported ${payload.format.toUpperCase()}: ${recentFileLabel(path)}`
      }
      return
    } catch (e) {
      console.error('Tauri import failed:', e)
      parseResult.value = 'Unable to import PDF/RTF: ' + (e.message || e)
      return
    }
  }
  if (importDocInput.value) importDocInput.value.click()
}

const importBrowserFile = async (file) => {
  if (!isTauri()) {
    parseResult.value = 'PDF / RTF import requires the Tauri desktop app.'
    return
  }
  const extMatch = (file.name || '').match(/\.([^.]+)$/)
  const extension = extMatch ? extMatch[1].toLowerCase() : null
  const bytes = Array.from(new Uint8Array(await file.arrayBuffer()))
  const payload = await invoke('import_document_bytes_command', { bytes, extension })
  const opened = await openMdcText(payload.raw_text, file.name, '')
  if (opened) {
    parseResult.value = `Imported ${payload.format.toUpperCase()}: ${file.name}`
  }
}

const onDragOver = () => {}

const onDrop = async (event) => {
  if (event.dataTransfer?.getData('application/x-jsesh-sign-code')) return
  const file = event.dataTransfer?.files?.[0]
  if (!file) return
  try {
    if (/\.(pdf|rtf)$/i.test(file.name || '')) {
      await importBrowserFile(file)
    } else if (isTauri()) {
      const bytes = Array.from(new Uint8Array(await file.arrayBuffer()))
      const payload = await invoke('open_gly_bytes_command', {
        bytes,
        fileName: file.name || null,
      })
      await openGlyPayload(payload, file.name, '')
    } else {
      const buffer = await file.arrayBuffer()
      await openMdcText(decodeTextFile(buffer, file.name), file.name)
    }
  } catch (e) {
    parseResult.value = 'Error opening dropped file: ' + (e.message || e)
  }
}

const onGlyFileSelected = async (event) => {
  const file = event.target.files && event.target.files[0]
  if (!file) return
  try {
    const buffer = await file.arrayBuffer()
    if (isTauri()) {
      const bytes = Array.from(new Uint8Array(buffer))
      const payload = await invoke('open_gly_bytes_command', {
        bytes,
        fileName: file.name || null,
      })
      await openGlyPayload(payload, file.name, '')
    } else {
      await openMdcText(decodeTextFile(buffer, file.name), file.name)
    }
  } catch (e) {
    parseResult.value = 'Error opening file: ' + (e.message || e)
  } finally {
    event.target.value = ''
  }
}

const onImportFileSelected = async (event) => {
  const file = event.target.files && event.target.files[0]
  if (!file) return
  try {
    await importBrowserFile(file)
  } catch (e) {
    parseResult.value = 'Unable to import PDF/RTF: ' + (e.message || e)
  } finally {
    event.target.value = ''
  }
}

const newDocument = async () => {
  if (!(await confirmDiscardChanges())) return
  let initialDoc = ''
  if (isTauri()) {
    try {
      initialDoc = await invoke('apply_document_settings_command', {
        mdc: '',
        preferencesJson: JSON.stringify(defaultDocumentSettings.value),
      })
    } catch {}
  }
  documentHeader.value = initialDoc
  docName.value = 'untitled'
  currentFilePath.value = ''
  svgOutput.value = ''
  jsonOutput.value = ''
  currentDocument.value = null
  lastFoundIndex.value = -1
  await setEditorBodyMdc('', {
    undoable: false,
    dirty: false,
    header: documentHeader.value,
    clearHeader: !documentHeader.value.trim(),
    dialect: documentHeader.value.trim() ? 'JSESH1' : 'JSESH',
    philologyIsSign: true,
  })
  parseResult.value = 'New document'
}

const applySavedGlyResult = async (saved, { updateWorkingDir = false } = {}) => {
  currentFilePath.value = saved.path
  if (updateWorkingDir) {
    await rememberWorkingDirectory(saved.path)
  }
  docName.value = saved.file_name.replace(/\.[^.]+$/, '') || docName.value
  documentHeader.value = saved.header
  mdcInput.value = saved.raw_text
  isDirty.value = false
  recordRecentFile(saved.path)
  await wysiwygEditor.value?.render()
  if (wysiwygEditor.value?.state) {
    wysiwygState.value = { ...wysiwygEditor.value.state }
  }
  parseResult.value = 'Saved: ' + saved.path
}

const saveGlyFile = async () => {
  if (isTauri()) {
    try {
      const { save } = await import('@tauri-apps/plugin-dialog')
      const { join } = await import('@tauri-apps/api/path')
      const preview = await invoke('prepare_gly_save_command', {
        headerOverride: documentHeader.value,
      })
      const targetExt = preview.extension || 'gly'
      const directory = await getWorkingDirectoryForDialog()
      const basePath = currentFilePath.value
        ? currentFilePath.value.replace(/\.[^./\\]+$/, '') + '.' + targetExt
        : await join(directory, (docName.value || 'document') + '.' + targetExt)
      const extensions = targetExt === 'hie' ? ['hie', 'gly', 'txt', 'mdc'] : ['gly', 'hie', 'txt', 'mdc']
      const path = await save({
        defaultPath: basePath,
        filters: [{ name: 'JSesh / MDC', extensions }],
      })
      if (!path) return
      const saved = await invoke('save_gly_file_command', {
        path,
        headerOverride: documentHeader.value,
      })
      await applySavedGlyResult(saved, { updateWorkingDir: true })
      return
    } catch (e) {
      parseResult.value = 'Unable to save file: ' + (e.message || e)
      return
    }
  }
  const text = fullDocumentMdc()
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
  if (!isDirty.value) {
    parseResult.value = 'No changes to save'
    return
  }
  try {
    const saved = await invoke('save_gly_file_command', {
      path: currentFilePath.value,
      headerOverride: documentHeader.value,
    })
    await applySavedGlyResult(saved)
  } catch (error) {
    parseResult.value = 'Unable to save file: ' + (error.message || error)
  }
}

// ============================================================
// Export, Document Settings, Resources, Corpus & Templates
// ============================================================

const openExportDialog = () => {
  exportDialogError.value = ''
  showExportDialog.value = true
}

const saveExportPreferencesLocal = (opts) => {
  exportPreferences.value = { ...opts }
  try { localStorage.setItem(exportPreferencesStorageKey, JSON.stringify(opts)) } catch {}
}

const executeMergedExport = async (opts, explicitPath = '') => {
  const source = opts.selectionOnly && selectedItemCount.value > 0
    ? await selectedMdc()
    : fullDocumentMdc()
  if (!source.trim()) {
    exportDialogError.value = 'There is no MdC text to export.'
    return
  }

  exportDialogError.value = ''
  isExporting.value = true
  try {
    const ext = opts.format === 'unicode' ? 'txt' : opts.format
    let targetPath = explicitPath
    if (isTauri() && !targetPath) {
      const { save } = await import('@tauri-apps/plugin-dialog')
      const { join } = await import('@tauri-apps/api/path')
      const dir = await getWorkingDirectoryForDialog()
      targetPath = await save({
        defaultPath: await join(dir, `${docName.value || 'document'}.${ext}`),
        filters: [{ name: `${opts.format.toUpperCase()} export`, extensions: [ext] }],
      })
      if (!targetPath) return
    }

    if (opts.format === 'unicode') {
      const text = isTauri()
        ? await invoke('export_to_unicode', {
            mdc: source,
            includeFormatControls: !!opts.unicodeControls,
            includeApproximations: !!opts.unicodeApproximations,
            rtl: !!opts.unicodeRtl,
          })
        : source
      if (isTauri()) {
        const { writeTextFile } = await import('@tauri-apps/plugin-fs')
        await writeTextFile(targetPath, text)
      } else {
        const blob = new Blob([text], { type: 'text/plain;charset=utf-8' })
        const a = document.createElement('a')
        a.href = URL.createObjectURL(blob)
        a.download = `${docName.value || 'document'}.txt`
        a.click()
        URL.revokeObjectURL(a.href)
      }
    } else if (opts.format === 'jpg') {
      const svg = await renderMdcToSvg(source, Math.round((opts.cadratHeight || 18) * (opts.scale || 1)))
      const blob = await rasterizeSvg(svg, 'jpg', false)
      if (isTauri()) {
        const { writeFile } = await import('@tauri-apps/plugin-fs')
        await writeFile(targetPath, new Uint8Array(await blob.arrayBuffer()))
      } else {
        const a = document.createElement('a')
        a.href = URL.createObjectURL(blob)
        a.download = `${docName.value || 'document'}.jpg`
        a.click()
        URL.revokeObjectURL(a.href)
      }
    } else if (isTauri()) {
      const userDir = appPreferences.value.fonts.glyphFolder || null
      const fontPreferences = fontPreferencesPayload.value
      const svgIncludeMdc = opts.format === 'svg' ? opts.svgIncludeMdc !== false : null
      const svgAnnotations = opts.format === 'svg'
        ? {
            code: opts.svgAnnotateCode !== false,
            sid: opts.svgAnnotateSid !== false,
            ending: !!opts.svgAnnotateEnding,
            grammar: !!opts.svgAnnotateGrammar,
            zone: opts.svgAnnotateZone !== false,
            exported_modifiers: (opts.svgAnnotateModifiers || '').trim(),
          }
        : null
      await invoke('export_document_file', {
        mdc: source,
        path: targetPath,
        format: opts.format,
        scale: opts.scale,
        cadratHeight: opts.cadratHeight,
        paginated: !!opts.paginated,
        rtfMode: opts.rtfMode,
        rtfRespectTextLayout: opts.rtfRespectTextLayout !== false,
        background: !!opts.background,
        transparent: !!opts.transparent,
        userDir,
        fontPreferences,
        title: opts.title || docName.value || '',
        author: opts.author || null,
        keywords: opts.keywords || null,
        pageSize: opts.pageSize || 'A4',
        showPageNumbers: !!opts.showPageNumbers,
        encapsulated: !!opts.encapsulated,
        justified: isJustified.value,
        svgIncludeMdc,
        svgAnnotations,
      })
    } else if (opts.format === 'svg') {
      const svg = await renderMdcToSvg(source, Math.round((opts.cadratHeight || 18) * (opts.scale || 1)))
      const a = document.createElement('a')
      a.href = URL.createObjectURL(new Blob([svg], { type: 'image/svg+xml;charset=utf-8' }))
      a.download = `${docName.value || 'document'}.svg`
      a.click()
      URL.revokeObjectURL(a.href)
    } else if (opts.format === 'html') {
      const svg = await renderMdcToSvg(source, Math.round((opts.cadratHeight || 18) * (opts.scale || 1)))
      const html = `<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><title>${docName.value || 'Rsesh'}</title></head><body>${svg}</body></html>`
      const a = document.createElement('a')
      a.href = URL.createObjectURL(new Blob([html], { type: 'text/html;charset=utf-8' }))
      a.download = `${docName.value || 'document'}.html`
      a.click()
      URL.revokeObjectURL(a.href)
    } else if (opts.format === 'png') {
      const svg = await renderMdcToSvg(source, Math.round((opts.cadratHeight || 18) * (opts.scale || 1)))
      const blob = await rasterizeSvg(svg, 'png', !!opts.transparent)
      const a = document.createElement('a')
      a.href = URL.createObjectURL(blob)
      a.download = `${docName.value || 'document'}.png`
      a.click()
      URL.revokeObjectURL(a.href)
    } else {
      throw new Error('PDF, EPS, EMF, WMF, MacPict and RTF export require the desktop app.')
    }

    if (isTauri() && targetPath) await rememberWorkingDirectory(targetPath)
    saveExportPreferencesLocal(opts)
    lastExportState.value = { opts: { ...opts }, path: targetPath }
    showExportDialog.value = false
    parseResult.value = `Exported ${opts.format.toUpperCase()}${targetPath ? ': ' + recentFileLabel(targetPath) : ''}`
  } catch (error) {
    console.error('Export failed:', error)
    exportDialogError.value = 'Export failed: ' + (error.message || error)
  } finally {
    isExporting.value = false
  }
}

const runMergedExport = (opts) => executeMergedExport(opts, '')

const exportAgain = async () => {
  if (!lastExportState.value) {
    openExportDialog()
    return
  }
  await executeMergedExport(lastExportState.value.opts, lastExportState.value.path)
}

const runQuickPdfExport = async () => {
  if (!isTauri()) {
    parseResult.value = 'Quick PDF Export requires the desktop app.'
    return
  }
  try {
    let folder = (appPreferences.value.export.quickPdfFolder || '').trim()
    if (!folder) {
      const { open } = await import('@tauri-apps/plugin-dialog')
      const selected = await open({
        directory: true,
        multiple: false,
        title: 'Choose Quick PDF Export Folder',
      })
      if (typeof selected !== 'string' || !selected.trim()) return
      folder = selected.trim()
      appPreferences.value.export.quickPdfFolder = folder
      try {
        localStorage.setItem(preferencesStorageKey, JSON.stringify(appPreferences.value))
      } catch {}
    }
    const selection = selectedItemCount.value > 0 ? await selectedMdc() : null
    const savedPath = await invoke('quick_pdf_export_command', {
      folder,
      mdc: fullDocumentMdc(),
      selectionMdc: selection && selection.trim() ? selection : null,
      cadratHeight: appPreferences.value.export.quadratHeightFile || 18,
      userDir: appPreferences.value.fonts.glyphFolder || null,
      fontPreferences: fontPreferencesPayload.value,
      justified: isJustified.value,
    })
    parseResult.value = `Quick PDF exported: ${recentFileLabel(savedPath)}`
  } catch (error) {
    parseResult.value = 'Quick PDF export failed: ' + (error?.message || error)
  }
}

const openImportSignDialog = () => {
  showImportSignDialog.value = true
}

const onImportedSignSavedToFolder = async ({ path, code, folder }) => {
  if (folder && folder !== appPreferences.value.fonts.glyphFolder) {
    appPreferences.value.fonts.glyphFolder = folder
    try {
      localStorage.setItem(preferencesStorageKey, JSON.stringify(appPreferences.value))
    } catch {}
  }
  if (wysiwygEditor.value) {
    await wysiwygEditor.value.setOptions({ glyphFolder: folder || '' })
    await wysiwygEditor.value.render()
  }
  showImportSignDialog.value = false
  parseResult.value = `Imported custom glyph ${code}: ${recentFileLabel(path)}`
}

const applyUpdatedDocumentHeader = async (updatedFull) => {
  const { header } = await splitJSeshHeader(updatedFull)
  documentHeader.value = header
  mdcInput.value = updatedFull
  isDirty.value = true
  await wysiwygEditor.value?.setOptions({ header, clearHeader: !header.trim() })
  await wysiwygEditor.value?.render()
  if (isTauri()) {
    documentEmbeddedSigns.value = await invoke('list_embedded_signs_command', { mdc: fullDocumentMdc() })
  }
}

const onImportedSignEmbedded = async (payload) => {
  try {
    if (payload?.raw_text) {
      await applyUpdatedDocumentHeader(payload.raw_text)
    }
    showImportSignDialog.value = false
    parseResult.value = `Embedded custom sign ${payload?.sign?.code || ''}`
  } catch (error) {
    parseResult.value = 'Unable to embed imported sign: ' + (error?.message || error)
  }
}

const copyUnicodeFromExport = async (opts) => {
  const source = opts.selectionOnly && selectedItemCount.value > 0
    ? await selectedMdc()
    : fullDocumentMdc()
  if (!source.trim()) {
    exportDialogError.value = 'There is no MdC text to copy.'
    return
  }
  try {
    const text = isTauri()
      ? await invoke('export_to_unicode', {
          mdc: source,
          includeFormatControls: !!opts.unicodeControls,
          includeApproximations: !!opts.unicodeApproximations,
          rtl: !!opts.unicodeRtl,
        })
      : source
    await navigator.clipboard.writeText(text)
    parseResult.value = opts.unicodeControls ? 'Copied Unicode V17' : 'Copied Plain Unicode'
  } catch (error) {
    exportDialogError.value = 'Copy Unicode failed: ' + (error.message || error)
  }
}

const openDocumentSettings = async () => {
  docSettingsError.value = ''
  try {
    if (isTauri()) {
      docSettingsDraft.value = await invoke('parse_document_settings_command', { mdc: fullDocumentMdc() })
    } else {
      docSettingsDraft.value = JSON.parse(JSON.stringify(defaultDocumentSettings.value))
    }
    showDocumentSettings.value = true
  } catch (error) {
    parseResult.value = 'Unable to read document settings: ' + (error.message || error)
  }
}

const applyDocumentSettings = async (prefs) => {
  docSettingsError.value = ''
  if (docSettingsDraft.value && JSON.stringify(prefs) === JSON.stringify(docSettingsDraft.value)) {
    showDocumentSettings.value = false
    parseResult.value = 'No document settings changed'
    return
  }
  try {
    let updatedFull
    if (isTauri()) {
      updatedFull = await invoke('apply_document_settings_command', {
        mdc: fullDocumentMdc(),
        preferencesJson: JSON.stringify(prefs),
      })
    } else {
      const dirLine = prefs.settings.dir === 'RightToLeft' ? 'rl' : 'lr'
      const layoutLine = prefs.settings.layout === 'Vertical' ? 'columns' : 'lines'
      updatedFull = `++JSesh_Info 2.0 +s\n++JSesh_layout ${layoutLine} +s\n++JSesh_dir ${dirLine} +s\n` + (wysiwygState.value.mdc || '')
    }
    const { header } = await splitJSeshHeader(updatedFull)
    documentHeader.value = header
    mdcInput.value = updatedFull
    isDirty.value = true
    await wysiwygEditor.value?.setOptions({
      header,
      textDirection: prefs.settings.dir === 'RightToLeft' ? 'RIGHT_TO_LEFT' : 'LEFT_TO_RIGHT',
      textOrientation: prefs.settings.layout === 'Vertical' ? 'VERTICAL' : 'HORIZONTAL',
    })
    showDocumentSettings.value = false
    parseResult.value = 'Document settings updated'
  } catch (error) {
    docSettingsError.value = 'Unable to apply settings: ' + (error.message || error)
  }
}

const saveDefaultDocumentSettings = (prefs) => {
  defaultDocumentSettings.value = JSON.parse(JSON.stringify(prefs))
  try {
    localStorage.setItem(defaultDocSettingsStorageKey, JSON.stringify(prefs))
    parseResult.value = 'Saved default settings for new documents'
  } catch (error) {
    docSettingsError.value = 'Could not save defaults: ' + (error.message || error)
  }
}

const setDocumentFormatQuick = async ({ layout, dir }, statusLabel) => {
  try {
    let prefs
    if (isTauri()) {
      prefs = await invoke('parse_document_settings_command', { mdc: fullDocumentMdc() })
    } else {
      prefs = JSON.parse(JSON.stringify(defaultDocumentSettings.value))
      prefs.settings.layout = wysiwygEditor.value?.isVertical ? 'Vertical' : 'Horizontal'
      prefs.settings.dir = wysiwygEditor.value?.isRightToLeft ? 'RightToLeft' : 'LeftToRight'
    }
    if (layout) prefs.settings.layout = layout
    if (dir) prefs.settings.dir = dir

    let updatedFull
    if (isTauri()) {
      updatedFull = await invoke('apply_document_settings_command', {
        mdc: fullDocumentMdc(),
        preferencesJson: JSON.stringify(prefs),
      })
    } else {
      const dirLine = prefs.settings.dir === 'RightToLeft' ? 'rl' : 'lr'
      const layoutLine = prefs.settings.layout === 'Vertical' ? 'columns' : 'lines'
      const keptLines = (documentHeader.value || '')
        .split('\n')
        .filter(l => l && !l.startsWith('++JSesh_Info') && !l.startsWith('++JSesh_layout') && !l.startsWith('++JSesh_dir'))
      const headerLines = [
        '++JSesh_Info 2.0 +s',
        `++JSesh_layout ${layoutLine} +s`,
        `++JSesh_dir ${dirLine} +s`,
        ...keptLines,
      ]
      updatedFull = headerLines.join('\n') + '\n' + (wysiwygState.value.mdc || '')
    }
    const { header } = await splitJSeshHeader(updatedFull)
    documentHeader.value = header
    mdcInput.value = updatedFull
    isDirty.value = true
    await wysiwygEditor.value?.setOptions({
      header,
      textDirection: prefs.settings.dir === 'RightToLeft' ? 'RIGHT_TO_LEFT' : 'LEFT_TO_RIGHT',
      textOrientation: prefs.settings.layout === 'Vertical' ? 'VERTICAL' : 'HORIZONTAL',
    })
    wysiwygEditor.value?.focus()
    parseResult.value = statusLabel
  } catch (error) {
    parseResult.value = 'Unable to update document format: ' + (error?.message || error)
  }
}

const openDocumentResources = async () => {
  try {
    if (isTauri()) {
      documentEmbeddedSigns.value = await invoke('list_embedded_signs_command', { mdc: fullDocumentMdc() })
    } else {
      documentEmbeddedSigns.value = { max_id: 0, signs: [] }
    }
    showDocumentResources.value = true
  } catch (error) {
    parseResult.value = 'Unable to read document resources: ' + (error.message || error)
  }
}

const addEmbeddedSignFromSvg = async ({ variantOf, description }) => {
  if (!isTauri()) {
    parseResult.value = 'Adding embedded signs from SVG requires the desktop app.'
    return
  }
  try {
    const { open } = await import('@tauri-apps/plugin-dialog')
    const selected = await open({
      multiple: false,
      filters: [{ name: 'SVG Sign', extensions: ['svg'] }],
    })
    if (!selected) return
    const svgPath = typeof selected === 'string' ? selected : selected.path
    const payload = await invoke('add_embedded_sign_from_svg_command', {
      mdc: fullDocumentMdc(),
      svgPath,
      variantOf: variantOf || null,
      description: description || '',
    })
    await applyUpdatedDocumentHeader(payload.raw_text)
    parseResult.value = `Added embedded sign ${payload.sign.code}`
  } catch (error) {
    parseResult.value = 'Unable to add embedded sign: ' + (error?.message || error)
  }
}

const updateEmbeddedSign = async ({ code, variantOf, description }) => {
  if (!isTauri()) return
  try {
    const updatedFull = await invoke('update_embedded_sign_command', {
      mdc: fullDocumentMdc(),
      code,
      variantOf: variantOf || null,
      description: description || '',
    })
    await applyUpdatedDocumentHeader(updatedFull)
    parseResult.value = `Updated embedded sign ${code}`
  } catch (error) {
    parseResult.value = 'Unable to update embedded sign: ' + (error?.message || error)
  }
}

const exportAllEmbeddedSigns = async () => {
  if (!isTauri()) return
  try {
    const { open } = await import('@tauri-apps/plugin-dialog')
    const folder = await open({ directory: true, multiple: false, title: 'Export All Embedded Signs' })
    if (typeof folder !== 'string' || !folder.trim()) return
    const count = await invoke('export_all_embedded_signs_command', {
      mdc: fullDocumentMdc(),
      folder,
    })
    parseResult.value = `Exported ${count} embedded sign(s) to ${recentFileLabel(folder)}`
  } catch (error) {
    parseResult.value = 'Unable to export embedded signs: ' + (error?.message || error)
  }
}

const removeEmbeddedSign = async (code) => {
  try {
    if (isTauri()) {
      const uses = await invoke('count_embedded_sign_uses_command', {
        mdc: fullDocumentMdc(),
        code,
      })
      if (uses > 0) {
        const { confirm } = await import('@tauri-apps/plugin-dialog')
        const ok = await confirm(
          `Embedded sign "${code}" is used ${uses} time(s) in this document. Remove it anyway?`,
          { title: 'Remove Embedded Sign', kind: 'warning' },
        )
        if (!ok) return
      }
    }
    const updatedFull = await invoke('remove_embedded_sign_command', {
      mdc: fullDocumentMdc(),
      code,
    })
    await applyUpdatedDocumentHeader(updatedFull)
    parseResult.value = `Removed embedded sign ${code}`
  } catch (error) {
    parseResult.value = 'Unable to remove embedded sign: ' + (error?.message || error)
  }
}

const openTemplatesDialog = async () => {
  try {
    if (isTauri()) {
      templateItems.value = await invoke('list_templates_command')
    } else {
      templateItems.value = [
        { id: 'ltr', name: 'Horizontal Left-to-Right', description: 'Lines, left to right.', document: '++JSesh_Info 2.0 +s\n++JSesh_layout lines +s\n++JSesh_dir lr +s\n' },
        { id: 'rtl', name: 'Horizontal Right-to-Left', description: 'Lines, right to left.', document: '++JSesh_Info 2.0 +s\n++JSesh_layout lines +s\n++JSesh_dir rl +s\n' },
        { id: 'col-rtl', name: 'Columns Right-to-Left', description: 'Vertical columns, right to left.', document: '++JSesh_Info 2.0 +s\n++JSesh_layout columns +s\n++JSesh_dir rl +s\n' },
      ]
    }
    libraryDialogMode.value = 'templates'
  } catch (error) {
    parseResult.value = 'Unable to load templates: ' + (error.message || error)
  }
}

const openCorpusDialog = async () => {
  try {
    if (isTauri()) {
      corpusItems.value = await invoke('list_corpus_files_command')
    } else {
      corpusItems.value = []
    }
    libraryDialogMode.value = 'corpus'
  } catch (error) {
    parseResult.value = 'Unable to load corpus: ' + (error.message || error)
  }
}

const openFolderSearchDialog = () => {
  folderSearchHits.value = []
  libraryDialogMode.value = 'folder-search'
}

const openTemplate = async (tpl) => {
  const opened = await openMdcText(tpl.document, tpl.name, '')
  if (opened) libraryDialogMode.value = ''
}

const openPathFromLibrary = async (path, name) => {
  if (!isTauri()) return
  try {
    const payload = await invoke('read_gly_file_content', { path })
    const isCorpus = libraryDialogMode.value === 'corpus'
    const opened = await openGlyPayload(payload, name || recentFileLabel(path), isCorpus ? '' : path)
    if (opened) libraryDialogMode.value = ''
  } catch (error) {
    parseResult.value = 'Unable to open file: ' + (error.message || error)
  }
}

const browseSearchFolder = async () => {
  if (!isTauri()) return
  try {
    const { open } = await import('@tauri-apps/plugin-dialog')
    const selected = await open({ directory: true, multiple: false })
    if (typeof selected === 'string') currentDirectory.value = selected
  } catch (error) {
    parseResult.value = 'Unable to browse folder: ' + (error.message || error)
  }
}

const searchMdcInFolder = async ({ folder, query, mode }) => {
  if (!isTauri()) return
  if (!folder?.trim() || !query?.trim()) return
  isSearchingFolder.value = true
  try {
    folderSearchHits.value = await invoke('search_mdc_in_folder_command', {
      folder: folder.trim(),
      query: query.trim(),
      mode: mode || 'auto',
      maxResults: 200,
    })
    parseResult.value = `Found ${folderSearchHits.value.length} matches`
  } catch (error) {
    parseResult.value = 'Folder search error: ' + (error.message || error)
  } finally {
    isSearchingFolder.value = false
  }
}

// ============================================================
// MdC / Rust Model Split Panels & SVG Preview
// ============================================================

const applyMdcInputToEditor = async () => {
  const raw = mdcInput.value || ''
  const { header, body } = await splitJSeshHeader(raw)
  const bodyChanged = body !== (wysiwygState.value.mdc ?? '')
  const headerChanged = header !== (documentHeader.value || '')
  if (!bodyChanged && !headerChanged) {
    parseResult.value = 'No MdC changes to apply'
    return
  }
  const keepHie = !header.trim() && (
    wysiwygState.value.philologyIsSign === false
    || currentFilePath.value.toLowerCase().endsWith('.hie')
  )
  const res = await setEditorBodyMdc(body, {
    undoable: true,
    dirty: true,
    header,
    clearHeader: !header.trim(),
    dialect: keepHie ? 'TKSESH' : null,
    philologyIsSign: keepHie ? false : null,
    recoverOnError: false,
  })
  if (res && !res.parsedOk) {
    return
  }
  parseResult.value = 'Applied MdC to editor'
}

const parseMDC = async () => {
  const { body } = await splitJSeshHeader(mdcInput.value || fullDocumentMdc())
  const source = body.trim()
  try {
    if (source.length > 4000) {
      parseResult.value = 'Large text: Rust model parse skipped'
      jsonOutput.value = '(Model parse skipped for large text)'
      return
    }
    const r = await invoke('parse_mdc_command', { mdc: source })
    const doc = JSON.parse(r)
    currentDocument.value = doc
    jsonOutput.value = JSON.stringify(doc, null, 2)
    parseResult.value = 'Parsed Rust model'
  } catch (e) {
    parseResult.value = 'Parse error: ' + (e.message || e)
  }
}

const renderMdcToSvg = async (source, cadratHeight) => {
  return await invoke('render_mdc_to_svg', {
    mdc: source,
    cadratHeight: cadratHeight || 45,
    userDir: appPreferences.value.fonts.glyphFolder || null,
    fontPreferences: fontPreferencesPayload.value,
    justified: isJustified.value,
  })
}

const renderRustSVG = async () => {
  const source = (mdcInput.value || fullDocumentMdc()).trim() || 'A1 A2 G17'
  isRendering.value = true
  try {
    svgOutput.value = await renderMdcToSvg(source, 48)
    parseResult.value = 'Rendered Rust SVG'
  } catch (e) {
    parseResult.value = 'SVG error: ' + (e.message || e)
  } finally {
    isRendering.value = false
  }
}

const copyMDC = async () => {
  const text = mdcInput.value || fullDocumentMdc()
  try {
    await navigator.clipboard.writeText(text)
    parseResult.value = 'MdC copied'
  } catch (e) {
    parseResult.value = 'Copy failed: ' + (e.message || e)
  }
}

const exportJSON = () => {
  if (!currentDocument.value) { parseResult.value = 'Parse model first'; return }
  const blob = new Blob([JSON.stringify(currentDocument.value, null, 2)], { type: 'application/json' })
  const a = document.createElement('a')
  a.href = URL.createObjectURL(blob)
  a.download = (docName.value || 'document') + '.json'
  a.click()
  URL.revokeObjectURL(a.href)
  parseResult.value = 'JSON exported'
}

const copyJSON = async () => {
  if (!jsonOutput.value) { parseResult.value = 'No JSON to copy'; return }
  try {
    await navigator.clipboard.writeText(jsonOutput.value)
    parseResult.value = 'JSON copied'
  } catch (e) {
    parseResult.value = 'Copy failed: ' + (e.message || e)
  }
}

// ============================================================
// Sign Palette Catalog
// ============================================================

const normalizeSignEntry = (sign) => ({
  ...sign,
  code: typeof sign?.code === 'string' ? sign.code : (sign?.code?.code || ''),
})

const loadSignPalette = async () => {
  try {
    const famJson = await invoke('list_sign_families')
    const fams = JSON.parse(famJson)
    if (Array.isArray(fams) && fams.length) families.value = fams
  } catch {}
  try {
    const json = await invoke('list_sign_info')
    const data = JSON.parse(json)
    const rawSigns = Array.isArray(data) ? data : (data.signs || [])
    const signs = rawSigns.map(normalizeSignEntry).filter(s => s.code)
    allSigns.value = signs
    allSignCodes.value = signs.map(s => s.code).sort((a, b) => a.localeCompare(b, undefined, { numeric: true, sensitivity: 'base' }))
    return
  } catch {}
  try {
    const base = new URL('glyphs-data/', window.location.origin + import.meta.env.BASE_URL).href
    const res = await fetch(base + 'glyph-index.json')
    if (!res.ok) throw new Error('glyph-index.json not found')
    const data = await res.json()
    const codes = Object.keys(data.glyphs || {}).sort((a, b) => a.localeCompare(b, undefined, { numeric: true, sensitivity: 'base' }))
    allSignCodes.value = codes
    allSigns.value = codes.map(code => ({ code }))
  } catch {
    allSignCodes.value = ['A1', 'A2', 'D4', 'D21', 'F35', 'G17', 'N35', 'R8', 'X1', 'Z1']
    allSigns.value = allSignCodes.value.map(code => ({ code }))
  }
}

// ============================================================
// Central Command Dispatcher (8 Menus, Context Menu, Toolbar, Command Finder)
// ============================================================

const executeCommand = async (id) => {
  const editor = wysiwygEditor.value
  switch (id) {
    // File
    case 'file.new': await newDocument(); break
    case 'file.new_from_template': await openTemplatesDialog(); break
    case 'file.open': await openGlyFile(); break
    case 'file.import_pdf_rtf': await importPdfRtfFile(); break
    case 'file.close':
      if (isTauri() && getCurrentWindow().label !== 'main') {
        await getCurrentWindow().close()
      } else {
        await newDocument()
      }
      break
    case 'file.clear_recent': clearRecentFiles(); break
    case 'file.save': await saveCurrentFile(); break
    case 'file.save_as': await saveGlyFile(); break
    case 'file.export': openExportDialog(); break
    case 'file.export_again': await exportAgain(); break
    case 'file.quick_pdf_export': await runQuickPdfExport(); break
    case 'file.document_settings': await openDocumentSettings(); break
    case 'file.document_resources': await openDocumentResources(); break
    case 'file.import_custom_sign': openImportSignDialog(); break
    case 'file.browse_corpus': await openCorpusDialog(); break
    case 'file.export_text_library': await exportTextLibrary(); break
    case 'file.exit':
      if (isTauri() && (await confirmDiscardChanges())) {
        allowWindowClose = true
        await invoke('exit_application_command')
      }
      break

    // Edit
    case 'edit.undo': await undo(); break
    case 'edit.redo': await redo(); break
    case 'edit.cut': await copyToClipboard({ format: null, cut: true }); break
    case 'edit.copy': await copyToClipboard({ format: null, cut: false }); break
    case 'edit.copy_as.pdf': await copyAsFormat('pdf'); break
    case 'edit.copy_as.rtf': await copyAsFormat('rtf'); break
    case 'edit.copy_as.mdc': await copyAsFormat('mdc'); break
    case 'edit.copy_as.unicode': await copyAsFormat('unicode'); break
    case 'edit.copy_as.unicode17': await copyAsFormat('unicode17'); break
    case 'edit.copy_as.svg': await copyAsFormat('svg'); break
    case 'edit.copy_as.png': await copyAsFormat('png'); break
    case 'edit.copy_size.small': setCopySize('small'); parseResult.value = 'Copy size: Small'; break
    case 'edit.copy_size.large': setCopySize('large'); parseResult.value = 'Copy size: Large'; break
    case 'edit.copy_size.wysiwyg': setCopySize('wysiwyg'); parseResult.value = 'Copy size: WYSIWYG'; break
    case 'edit.paste': await pasteFromClipboard(false); break
    case 'edit.paste_plain_text': await pasteFromClipboard(true); break
    case 'edit.delete': await editor?.deleteSelection(); break
    case 'edit.select_all': await editor?.selectAll(); editor?.focus(); break
    case 'edit.select_current_line': await editor?.selectCurrentLine(); editor?.focus(); break
    case 'edit.select_current_page': await editor?.selectCurrentPage(); editor?.focus(); break
    case 'edit.deselect_all': await editor?.escape(); editor?.focus(); break
    case 'edit.find': openFindBar(); break
    case 'edit.find_next':
      if (!showFindBar.value || !findQuery.value.trim()) openFindBar()
      else await findInDocument(true)
      break
    case 'edit.find_in_folder': openFolderSearchDialog(); break
    case 'edit.find_command': showCommandFinder.value = true; break
    case 'edit.preferences': openPreferences(); break

    // View
    case 'view.zoom_in': zoomIn(); break
    case 'view.zoom_out': zoomOut(); break
    case 'view.zoom_actual': zoomReset(); break
    case 'view.toggle_toolbar': showToolbar.value = !showToolbar.value; break
    case 'view.toggle_palette': showPalette.value = !showPalette.value; break
    case 'view.toggle_mdc_bar': showMdcPanels.value = !showMdcPanels.value; break
    case 'view.toggle_kerning_marks': showKerningMarks.value = !showKerningMarks.value; break
    case 'view.toggle_tabs': showTabs.value = !showTabs.value; break
    case 'view.toggle_line_breaks': showLineBreaks.value = !showLineBreaks.value; break
    case 'view.toggle_zone_limits': showZoneLimits.value = !showZoneLimits.value; break
    case 'view.toggle_page_limits': showPageLimits.value = !showPageLimits.value; break
    case 'view.toggle_wrap_width':
      await editor?.toggleWrapToWindowWidth()
      editor?.focus()
      if (editor && typeof editor.isWrapToWindowWidth === 'boolean') {
        showWrapToWindowWidth.value = editor.isWrapToWindowWidth
      }
      parseResult.value = showWrapToWindowWidth.value
        ? 'Wrap to window width enabled'
        : 'Wrap to window width disabled'
      break
    case 'view.toggle_inner_cursor':
      await editor?.toggleInnerCursor()
      editor?.focus()
      parseResult.value = wysiwygState.value.innerCursor ? 'Inner cursor enabled' : 'Inner cursor disabled'
      break
    case 'view.arrows.horizontal_ltr':
      appPreferences.value.other.arrowKeyPolicy = 'LOGICAL_SWITCHABLE'
      appPreferences.value.other.arrowKeyOrientation = 'HORIZONTAL'
      appPreferences.value.other.arrowKeyDirection = 'LEFT_TO_RIGHT'
      editorArrowOrientation.value = 'HORIZONTAL'
      editorArrowDirection.value = 'LEFT_TO_RIGHT'
      persistArrowPreferences()
      applyEditorArrowPolicy()
      parseResult.value = `${tNoColon('arrowMode.direction.label', 'Keyboard Arrows')}: ${t('arrowMode.mode.horizontal.ltr', 'Lines, left to right')}`
      break
    case 'view.arrows.horizontal_rtl':
      appPreferences.value.other.arrowKeyPolicy = 'LOGICAL_SWITCHABLE'
      appPreferences.value.other.arrowKeyOrientation = 'HORIZONTAL'
      appPreferences.value.other.arrowKeyDirection = 'RIGHT_TO_LEFT'
      editorArrowOrientation.value = 'HORIZONTAL'
      editorArrowDirection.value = 'RIGHT_TO_LEFT'
      persistArrowPreferences()
      applyEditorArrowPolicy()
      parseResult.value = `${tNoColon('arrowMode.direction.label', 'Keyboard Arrows')}: ${t('arrowMode.mode.horizontal.rtl', 'Lines, right to left')}`
      break
    case 'view.arrows.vertical_ltr':
      appPreferences.value.other.arrowKeyPolicy = 'LOGICAL_SWITCHABLE'
      appPreferences.value.other.arrowKeyOrientation = 'VERTICAL'
      appPreferences.value.other.arrowKeyDirection = 'LEFT_TO_RIGHT'
      editorArrowOrientation.value = 'VERTICAL'
      editorArrowDirection.value = 'LEFT_TO_RIGHT'
      persistArrowPreferences()
      applyEditorArrowPolicy()
      parseResult.value = `${tNoColon('arrowMode.direction.label', 'Keyboard Arrows')}: ${t('arrowMode.mode.vertical.ltr', 'Columns, left to right')}`
      break
    case 'view.arrows.vertical_rtl':
      appPreferences.value.other.arrowKeyPolicy = 'LOGICAL_SWITCHABLE'
      appPreferences.value.other.arrowKeyOrientation = 'VERTICAL'
      appPreferences.value.other.arrowKeyDirection = 'RIGHT_TO_LEFT'
      editorArrowOrientation.value = 'VERTICAL'
      editorArrowDirection.value = 'RIGHT_TO_LEFT'
      persistArrowPreferences()
      applyEditorArrowPolicy()
      parseResult.value = `${tNoColon('arrowMode.direction.label', 'Keyboard Arrows')}: ${t('arrowMode.mode.vertical.rtl', 'Columns, right to left')}`
      break

    // Insert
    case 'insert.choose_sign':
      showPalette.value = true
      nextTick(() => {
        signPalettePaneRef.value?.focusSearch()
      })
      break
    case 'insert.choose_possibility': {
      const res = await editor?.preparePossibilities()
      if (!res?.ready) {
        parseResult.value = 'No possibilities at caret'
        editor?.focus()
      }
      break
    }
    case 'insert.basic_hieroglyphs':
      basicHieroglyphsMenuRef.value?.toggle?.()
      break
    case 'insert.mode.hieroglyphs': await setEditorInputMode('HIEROGLYPHS'); break
    case 'insert.mode.latin': await setEditorInputMode('LATIN'); break
    case 'insert.mode.italic': await setEditorInputMode('ITALIC'); break
    case 'insert.mode.bold': await setEditorInputMode('BOLD'); break
    case 'insert.mode.transliteration': await setEditorInputMode('TRANSLITERATION'); break
    case 'insert.mode.uppercase_transliteration': await setEditorInputMode('UPPERCASE_TRANSLITERATION'); break
    case 'insert.mode.line_number': await setEditorInputMode('LINE_NUMBER'); break
    case 'insert.space': insertMdcIntoEditor('..', 'Inserted space'); break
    case 'insert.half_space': insertMdcIntoEditor('.', 'Inserted half space'); break
    case 'insert.line_break': await editor?.insertNewLine(); editor?.focus(); parseResult.value = 'Inserted line break'; break
    case 'insert.page_break': await editor?.insertPageBreak(); editor?.focus(); parseResult.value = 'Inserted page break'; break
    case 'insert.next_line_number':
      await editor?.insertNextLineNumber()
      editor?.focus()
      parseResult.value = 'Inserted next line number'
      break
    case 'insert.red_point': insertMdcIntoEditor('o', 'Inserted red point'); break
    case 'insert.black_point': insertMdcIntoEditor('O', 'Inserted black point'); break
    case 'insert.shading.full': insertMdcIntoEditor('//', 'Inserted full shading'); break
    case 'insert.shading.horizontal': insertMdcIntoEditor('h/', 'Inserted horizontal shading'); break
    case 'insert.shading.vertical': insertMdcIntoEditor('v/', 'Inserted vertical shading'); break
    case 'insert.shading.quarter': insertMdcIntoEditor('/', 'Inserted quarter shading'); break
    case 'insert.kerning.horizontal': insertMdcIntoEditor('%hkern', 'Inserted horizontal kerning'); break
    case 'insert.kerning.vertical': insertMdcIntoEditor('%vkern', 'Inserted vertical kerning'); break
    case 'insert.tab': await editor?.insertTab(); editor?.focus(); parseResult.value = 'Inserted tab'; break
    case 'insert.tab_next': await editor?.moveTabToNextStop(); editor?.focus(); break
    case 'insert.tab_prev': await editor?.moveTabToPreviousStop(); editor?.focus(); break
    case 'insert.tab_align.start': await editor?.setTabAlignment('START'); editor?.focus(); break
    case 'insert.tab_align.center': await editor?.setTabAlignment('CENTER'); editor?.focus(); break
    case 'insert.tab_align.end': await editor?.setTabAlignment('END'); editor?.focus(); break
    case 'insert.tab_align.justify': await editor?.setTabAlignment('JUSTIFY'); editor?.focus(); break
    case 'format.line_alignment.start': await editor?.setLineAlignment('START'); editor?.focus(); break
    case 'format.line_alignment.center': await editor?.setLineAlignment('CENTER'); editor?.focus(); break
    case 'format.line_alignment.end': await editor?.setLineAlignment('END'); editor?.focus(); break
    case 'format.line_alignment.justify': await editor?.setLineAlignment('JUSTIFY'); editor?.focus(); break
    case 'insert.cartouche.cartouche': await editor?.cartouche(); editor?.focus(); parseResult.value = 'Inserted cartouche'; break
    case 'insert.cartouche.serekh': await wrapSelectionInCartouche('S'); break
    case 'insert.cartouche.hwt': await wrapSelectionInCartouche('H'); break
    case 'insert.cartouche.castle': await wrapSelectionInCartouche('F'); break
    case 'insert.cartouche.circular': await wrapSelectionInCartouche('G'); break
    case 'insert.zone': await openZoneModal(); break
    case 'insert.haplography': openAnnotationModal('haplography'); break
    case 'insert.lacuna': openAnnotationModal('lacuna'); break
    case 'insert.short_text': openShortTextModal(); break

    // Format
    case 'format.orientation.horizontal': await setDocumentFormatQuick({ layout: 'Horizontal' }, 'Orientation: Text in Lines'); break
    case 'format.orientation.vertical': await setDocumentFormatQuick({ layout: 'Vertical' }, 'Orientation: Text in Columns'); break
    case 'format.direction.ltr': await setDocumentFormatQuick({ dir: 'LeftToRight' }, 'Direction: Left-to-Right'); break
    case 'format.direction.rtl': await setDocumentFormatQuick({ dir: 'RightToLeft' }, 'Direction: Right-to-Left'); break
    case 'format.reverse_sign': applyReverseSign(); break
    case 'format.justify':
      await editor?.toggleJustified()
      editor?.focus()
      if (editor && typeof editor.isJustified === 'boolean') {
        isJustified.value = editor.isJustified
      }
      parseResult.value = isJustified.value ? 'Justify enabled (view & export)' : 'Justify disabled'
      break
    case 'format.rotation': openRotationModal(); break
    case 'format.flag.red': await runEditorMutation('toggleSignFlag', 'red'); break
    case 'format.flag.wide': await runEditorMutation('toggleSignFlag', 'l'); break
    case 'format.flag.ignored': await runEditorMutation('toggleSignFlag', 'i'); break
    case 'format.paint_red': paintSelectionColor(true); break
    case 'format.paint_black': paintSelectionColor(false); break
    case 'format.shade': applyShadingMask(15); break
    case 'format.unshade': applyShadingMask(0); break
    case 'format.shading': openShadingModal('quadrat'); break
    case 'format.sign_shading': openShadingModal('sign'); break
    case 'format.philology.markers': await openPhilologyModal(); break
    case 'format.word.inside': setWordEnding('NONE'); break
    case 'format.word.end': setWordEnding('WORD_END'); break
    case 'format.word.sentence': setWordEnding('SENTENCE_END'); break
    case 'format.word.grammar': toggleGrammar(); break
    case 'format.fill_tab_cell': toggleFillTabCell(); break

    // Group
    case 'group.horizontal': await editor?.group('*'); editor?.focus(); parseResult.value = 'Grouped horizontally'; break
    case 'group.vertical': await editor?.group(':'); editor?.focus(); parseResult.value = 'Grouped vertically'; break
    case 'group.center_vertically': await runEditorMutation('centerTargetGroup'); break
    case 'group.insert': {
      const res = await editor?.groupAsInsertion()
      if (typeof res?.header === 'string') {
        documentHeader.value = res.header
        mdcInput.value = documentHeader.value + (wysiwygState.value.mdc || '')
      }
      if (res?.message) parseResult.value = res.message
      if (res?.mode !== 'popup') editor?.focus()
      break
    }
    case 'group.ligature': await editor?.group('&'); editor?.focus(); parseResult.value = 'Created ligature'; break
    case 'group.ligature_elements': await runEditorMutation('ligatureElements'); break
    case 'group.legacy_before': await runEditorMutation('legacyLigature', true); break
    case 'group.legacy_after': await runEditorMutation('legacyLigature', false); break
    case 'group.stack': await stackTargetGroup(); break
    case 'group.explode': await explodeTargetGroup(); break
    case 'group.edit_zone': await openEditZoneModal(); break
    case 'group.unwrap_zone': await runEditorMutation('unwrapZone'); break
    case 'group.select_current_zone': await runEditorMutation('selectCurrentZone'); break
    case 'group.move_to_parent_zone': await runEditorMutation('moveToParentZone'); break
    case 'group.edit_group': await editTargetGroupMdc(); break
    case 'group.add_to_glossary': await prepareToAddGlossaryEntry(); break

    // Window & Help
    case 'window.new':
      if (isTauri()) await invoke('open_new_window')
      break
    case 'window.glossary': openGlossaryEditor(); break
    case 'window.sign_info_editor': showSignInfoEditor.value = true; break
    case 'help.documentation': await openExternalUrl('http://jseshdoc.qenherkhopeshef.org/'); break
    case 'help.tutorials': await openExternalUrl('https://jseshdoc.qenherkhopeshef.org/tutorials'); break
    case 'help.menu_guide': libraryDialogMode.value = 'menu-guide'; break
    case 'help.about': showAbout.value = true; break

    default:
      if (id.startsWith('format.size.')) {
        const size = Number(id.slice('format.size.'.length))
        if (Number.isFinite(size) && size > 0) applySignSize(size)
      } else if (id.startsWith('format.philology.')) {
        wrapSelectionInPhilology(id.slice('format.philology.'.length))
      } else if (id.startsWith('insert.cartouche.')) {
        await wrapSelectionInCartouche(id.slice('insert.cartouche.'.length))
      } else if (id.startsWith('insert.philology.')) {
        const parts = id.slice('insert.philology.'.length).split('.')
        const pair = philologyMarkerPairs.value.find(p => p.key === parts[0])
        if (pair && (parts[1] === 'start' || parts[1] === 'end')) {
          const token = parts[1] === 'start' ? pair.start : pair.end
          await insertMdcIntoEditor(token, `Inserted marker ${token}`)
        }
      } else if (id.startsWith('insert.arrow.')) {
        const code = id.slice('insert.arrow.'.length)
        if (code) await insertPaletteSign(code)
      }
      break
  }
  if (id.startsWith('view.') || id.startsWith('edit.copy_size.')) {
    syncNativeUiMenus()
  }
}

// ============================================================
// Keyboard Shortcuts & Lifecycle
// ============================================================

const handleKeydown = (e) => {
  if (showSignInfoEditor.value || showCommandFinder.value || showExportDialog.value || showDocumentSettings.value || showDocumentResources.value || showImportSignDialog.value || libraryDialogMode.value) {
    return
  }
  if (anyInlineModalOpen()) {
    if (e.key === 'Escape') {
      e.preventDefault()
      closeAllInlineModals()
    }
    return
  }
  if (showAbout.value || showPreferences.value || showGlossaryEditor.value) {
    if (e.key === 'Escape') {
      e.preventDefault()
      showAbout.value = false
      showPreferences.value = false
      showGlossaryEditor.value = false
    }
    return
  }
  if (e.key === 'Escape' && contextMenu.value.visible) {
    contextMenu.value.visible = false
    return
  }

  const mod = e.ctrlKey || e.metaKey
  if (!mod) return

  const key = e.key.toLowerCase()
  const tag = (e.target?.tagName || '').toLowerCase()
  const inText = tag === 'input' || tag === 'textarea' || e.target?.isContentEditable

  if (key === 'k' && e.shiftKey) { e.preventDefault(); executeCommand('edit.find_command'); return }
  if (key === 'n' && !e.shiftKey) { e.preventDefault(); executeCommand('file.new'); return }
  if (key === 'o' && !e.shiftKey) { e.preventDefault(); executeCommand('file.open'); return }
  if (key === 'w' && !e.shiftKey) { e.preventDefault(); executeCommand('file.close'); return }
  if (key === 's' && e.shiftKey) { e.preventDefault(); executeCommand('file.save_as'); return }
  if (key === 's' && !e.shiftKey) { e.preventDefault(); executeCommand('file.save'); return }
  if (key === 'b' && e.shiftKey) { e.preventDefault(); executeCommand('file.export'); return }
  if (e.key === 'F1' && e.shiftKey) { e.preventDefault(); executeCommand('file.quick_pdf_export'); return }
  if (key === 'f' && e.shiftKey) { e.preventDefault(); executeCommand('edit.find_next'); return }
  if (key === 'f' && !e.shiftKey) { e.preventDefault(); executeCommand('edit.find'); return }
  if (key === '+' || key === '=') { e.preventDefault(); executeCommand('view.zoom_in'); return }
  if (key === '-') { e.preventDefault(); executeCommand('view.zoom_out'); return }
  if (key === '0') { e.preventDefault(); executeCommand('view.zoom_actual'); return }

  if (inText) return

  const hasDomSelection = () => {
    const sel = window.getSelection?.()
    return !!sel && !sel.isCollapsed && String(sel).length > 0
  }

  if (key === 'z' && !e.shiftKey) { if (!e.defaultPrevented) { e.preventDefault(); undo() } }
  else if (key === 'y' || (key === 'z' && e.shiftKey)) { if (!e.defaultPrevented) { e.preventDefault(); redo() } }
  else if (key === 'x' && !e.shiftKey && !e.altKey) { if (!hasDomSelection()) { e.preventDefault(); executeCommand('edit.cut') } }
  else if (key === 'c' && !e.shiftKey && !e.altKey) { if (!hasDomSelection()) { e.preventDefault(); executeCommand('edit.copy') } }
  else if (key === 'v' && e.shiftKey && !e.altKey) { e.preventDefault(); executeCommand('edit.paste_plain_text') }
  else if (key === 'v' && !e.shiftKey && !e.altKey) { e.preventDefault(); executeCommand('edit.paste') }
  else if (key === 'a' && e.shiftKey && !e.altKey) { e.preventDefault(); executeCommand('view.toggle_inner_cursor') }
  else if (key === 'u' && !e.shiftKey) { e.preventDefault(); executeCommand('insert.choose_sign') }
  else if (key === 'p' && e.shiftKey) { e.preventDefault(); executeCommand('insert.half_space') }
  else if (key === 'p' && !e.shiftKey) { e.preventDefault(); executeCommand('insert.space') }
  else if (key === 't' && e.altKey) { e.preventDefault(); executeCommand('insert.tab') }
  else if (key === 't' && e.shiftKey) { e.preventDefault(); executeCommand('insert.mode.uppercase_transliteration') }
  else if (key === 't' && !e.shiftKey && !e.altKey) { e.preventDefault(); executeCommand('insert.mode.transliteration') }
  else if (key === 'i' && !e.shiftKey && !e.altKey) { e.preventDefault(); executeCommand('insert.mode.italic') }
  else if (key === 'b' && !e.shiftKey && !e.altKey) { e.preventDefault(); executeCommand('insert.mode.bold') }
  else if (key === 'j' && !e.shiftKey && !e.altKey) { e.preventDefault(); executeCommand('insert.mode.line_number') }
  else if (key === 'c' && e.altKey) { e.preventDefault(); executeCommand('group.center_vertically') }
  else if (key === 'c' && e.shiftKey) { e.preventDefault(); executeCommand('insert.cartouche.cartouche') }
  else if (key === 'r' && e.shiftKey) { e.preventDefault(); executeCommand('format.paint_black') }
  else if (key === 'r' && !e.shiftKey) { e.preventDefault(); executeCommand('format.paint_red') }
  else if (key === 'h' && e.shiftKey) { e.preventDefault(); executeCommand('insert.mode.hieroglyphs') }
  else if (key === 'h' && !e.shiftKey) { e.preventDefault(); executeCommand('group.horizontal') }
  else if (key === 'g' && e.shiftKey) { e.preventDefault(); executeCommand('group.edit_group') }
  else if (key === 'g' && !e.shiftKey) { e.preventDefault(); executeCommand('group.vertical') }
  else if (key === 'l' && e.altKey) { e.preventDefault(); executeCommand('insert.next_line_number') }
  else if (key === 'l' && e.shiftKey) { e.preventDefault(); executeCommand('insert.mode.latin') }
  else if (key === 'l' && !e.shiftKey && !e.altKey) { e.preventDefault(); executeCommand('group.ligature') }
  else if (key === 'e' && e.shiftKey) { e.preventDefault(); executeCommand('group.explode') }
}

const syncNativeUiMenus = () => {
  if (!isTauri()) return
  invoke('sync_ui_menus_command', {
    payload: {
      showToolbar: showToolbar.value,
      showPalette: showPalette.value,
      showMdcPanels: showMdcPanels.value,
      showKerningMarks: showKerningMarks.value,
      showTabs: showTabs.value,
      showLineBreaks: showLineBreaks.value,
      showZoneLimits: showZoneLimits.value,
      showPageLimits: showPageLimits.value,
      copySize: copySize.value,
      arrowPolicy: appPreferences.value.other.arrowKeyPolicy,
      arrowDirection: editorArrowDirection.value,
      arrowOrientation: editorArrowOrientation.value,
      lastExportFormat: lastExportFormatLabel.value || null,
    },
  }).catch(() => {})
}

if (isTauri()) {
  watch(
    recentFiles,
    (list) => {
      invoke('sync_recent_files_command', { paths: list }).catch(() => {})
    },
    { immediate: true },
  )
  watch(
    [
      showToolbar,
      showPalette,
      showMdcPanels,
      showKerningMarks,
      showTabs,
      showLineBreaks,
      showZoneLimits,
      showPageLimits,
      copySize,
      () => appPreferences.value.other.arrowKeyPolicy,
      editorArrowDirection,
      editorArrowOrientation,
      lastExportFormatLabel,
    ],
    syncNativeUiMenus,
    { immediate: true },
  )
}

// Alphabetic text is measured by the webview, so layout and drawing agree.
// Must run before the first render with text, and again when the font family,
// style or embedding changes (a size change needs nothing: advances scale).
const refreshFontMetrics = async () => {
  if (!isTauri()) return 0
  try {
    if (document.fonts?.ready) await document.fonts.ready
  } catch (error) {
    console.warn('Unable to wait for the fonts:', error)
  }
  try {
    return await installFontMetrics(invoke, fontPreferencesPayload.value)
  } catch (error) {
    console.error('Unable to measure fonts, layout uses approximate widths:', error)
    return 0
  }
}

onMounted(async () => {
  window.addEventListener('keydown', handleKeydown)
  setupWindowCloseGuard()
  updateNativeWindowTitle()

  editorArrowDirection.value = appPreferences.value.other.arrowKeyDirection
  editorArrowOrientation.value = appPreferences.value.other.arrowKeyOrientation || 'HORIZONTAL'
  applyEditorArrowPolicy()
  syncLocaleWithBackend(invoke, appPreferences.value.other.locale, isTauri())
    .then(() => {
      syncNativeUiMenus()
    })
    .catch(error => {
      console.error('Unable to initialize UI locale:', error)
    })
  loadGlossary()
  loadSignPalette()
  await refreshFontMetrics()

  let openedStartupFile = false
  if (isTauri()) {
    try {
      if (!localStorage.getItem(defaultDocSettingsStorageKey)) {
        const rustDefaults = await invoke('default_document_settings_command')
        if (rustDefaults && typeof rustDefaults === 'object') {
          defaultDocumentSettings.value = rustDefaults
        }
      }
    } catch {}
    try {
      const startupPath = await invoke('get_startup_file_command')
      if (typeof startupPath === 'string' && startupPath.trim()) {
        const payload = await invoke('read_gly_file_content', { path: startupPath })
        await openGlyPayload(payload, recentFileLabel(startupPath), startupPath)
        openedStartupFile = true
      }
    } catch (error) {
      console.error('Unable to open startup file:', error)
      parseResult.value = 'Unable to open startup file: ' + (error.message || error)
    }
  }
  if (!openedStartupFile) {
    // Seed initial demo text cleanly without marking the blank session dirty.
    await setEditorBodyMdc('A1 A2 G17', { undoable: false, dirty: false })
  }

  if (isTauri()) {
    getVersion()
      .then(version => { appVersion.value = version })
      .catch(error => console.error('Unable to read application version:', error))
    try {
      unlistenMenuCommand = await listen('menu-command', (event) => {
        if (typeof event.payload === 'string') executeCommand(event.payload)
      })
    } catch (error) {
      console.error('Unable to subscribe to menu-command:', error)
    }
    try {
      unlistenOpenRecent = await listen('open-recent-file', async (event) => {
        if (typeof event.payload === 'string') await openRecentFile(event.payload)
      })
    } catch (error) {
      console.error('Unable to subscribe to open-recent-file:', error)
    }
    try {
      unlistenUiLocaleChanged = await listen('ui-locale-changed', (event) => {
        applyUiLabelsPayload(event.payload)
      })
    } catch (error) {
      console.error('Unable to subscribe to ui-locale-changed:', error)
    }
  }
})

onUnmounted(() => {
  window.removeEventListener('keydown', handleKeydown)
  if (editGroupPreviewTimer) {
    clearTimeout(editGroupPreviewTimer)
    editGroupPreviewTimer = null
  }
  if (unlistenWindowClose) unlistenWindowClose()
  if (unlistenMenuCommand) unlistenMenuCommand()
  if (unlistenOpenRecent) unlistenOpenRecent()
  if (unlistenUiLocaleChanged) unlistenUiLocaleChanged()
})
</script>
