<template>
  <div class="about-backdrop" @click.self="!busy && $emit('close')">
    <section
      class="preferences-dialog import-sign-dialog"
      role="dialog"
      aria-modal="true"
      aria-labelledby="import-sign-title"
      @keydown.esc.stop="!busy && $emit('close')"
    >
      <button class="about-close" :aria-label="t('menuChanges.close', 'Close')" @click="!busy && $emit('close')">×</button>
      <h2 id="import-sign-title">{{ t('file.importNewSign.text', 'Import Custom Sign…') }}</h2>

      <div class="preferences-content">
        <div class="import-source-row">
          <button type="button" class="tb primary" :disabled="busy" @click="chooseSourceFile">
            Choose Sign File (.svg, .tml, .bzr, .ttf)…
          </button>
          <span v-if="sourcePath" class="muted source-path" :title="sourcePath">{{ sourceFileName }}</span>
          <span v-else class="preferences-note">Select an SVG, TML, BZR, or TrueType font to inspect signs.</span>
        </div>

        <template v-if="candidates.length > 0">
          <div v-if="candidates.length > 6" class="candidate-filter-row">
            <input
              v-model="filterText"
              type="text"
              placeholder="Filter extracted signs by code…"
            />
            <span class="muted">{{ filteredCandidates.length }} / {{ candidates.length }} signs</span>
          </div>

          <div class="candidate-grid" role="listbox" aria-label="Extracted sign candidates">
            <button
              v-for="(cand, idx) in filteredCandidates"
              :key="`${cand.suggested_code}-${idx}`"
              type="button"
              class="candidate-card"
              :class="{ active: cand === selectedCandidate }"
              @click="selectCandidate(cand)"
            >
              <div class="candidate-preview" v-html="cand.svg"></div>
              <span class="candidate-code">{{ cand.suggested_code }}</span>
              <span class="candidate-dims">{{ Math.round(cand.width * 10) / 10 }}×{{ Math.round(cand.height * 10) / 10 }}</span>
            </button>
          </div>
        </template>

        <div v-if="selectedCandidate" class="import-target-panel">
          <div class="selected-preview-row">
            <div class="selected-preview-box" v-html="selectedCandidate.svg"></div>
            <div class="selected-meta">
              <div class="dest-toggle">
                <label class="preferences-check">
                  <input v-model="destination" type="radio" value="folder" />
                  Save to Custom Glyph Folder
                </label>
                <label class="preferences-check">
                  <input v-model="destination" type="radio" value="embedded" />
                  Embed in Current Document
                </label>
              </div>

              <template v-if="destination === 'folder'">
                <label>Gardiner / MdC Sign Code
                  <input v-model="signCode" type="text" placeholder="e.g. A1 or Z99" />
                </label>
                <label>Custom Glyph Folder
                  <div class="preferences-path">
                    <input v-model="targetFolder" type="text" placeholder="Choose user glyph directory…" />
                    <button type="button" class="tb" @click="browseTargetFolder">{{ t('generic.browse.text', 'Browse') }}…</button>
                  </div>
                </label>
              </template>

              <template v-else>
                <div class="preferences-grid">
                  <label>{{ t('embeddedSigns.variantOf.label', 'Variant of (Gardiner code, optional):') }}
                    <input v-model="variantOf" type="text" placeholder="e.g. A1" />
                  </label>
                  <label>{{ t('embeddedSigns.description.label', 'Description:') }}
                    <input v-model="description" type="text" placeholder="Custom sign description" />
                  </label>
                </div>
              </template>
            </div>
          </div>
        </div>
      </div>

      <p v-if="errorMessage" class="preferences-error" role="alert">{{ errorMessage }}</p>
      <div class="preferences-actions">
        <button type="button" class="tb" :disabled="busy" @click="$emit('close')">{{ t('generic.cancel.text', 'Cancel') }}</button>
        <button
          type="button"
          class="tb primary"
          :disabled="busy || !canImport"
          @click="submitImport"
        >{{ busy ? 'Importing…' : destination === 'folder' ? 'Save to Glyph Folder' : 'Embed in Document' }}</button>
      </div>
    </section>
  </div>
</template>

<script setup>
import { computed, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { t } from './i18n.js'

const props = defineProps({
  initialGlyphFolder: { type: String, default: '' },
  documentMdc: { type: String, default: '' },
})

const emit = defineEmits(['close', 'saved-to-folder', 'embedded-in-document'])

const isTauri = () => !!window.__TAURI_INTERNALS__

const sourcePath = ref('')
const candidates = ref([])
const selectedCandidate = ref(null)
const filterText = ref('')
const destination = ref('folder')
const signCode = ref('')
const targetFolder = ref(props.initialGlyphFolder || '')
const variantOf = ref('')
const description = ref('')
const busy = ref(false)
const errorMessage = ref('')

const sourceFileName = computed(() => sourcePath.value.split(/[/\\]/).pop() || sourcePath.value)

const filteredCandidates = computed(() => {
  const q = filterText.value.trim().toLowerCase()
  if (!q) return candidates.value.slice(0, 120)
  return candidates.value.filter(c => (c.suggested_code || '').toLowerCase().includes(q)).slice(0, 120)
})

const canImport = computed(() => {
  if (!selectedCandidate.value) return false
  if (destination.value === 'folder') {
    return !!signCode.value.trim() && !!targetFolder.value.trim()
  }
  return true
})

const selectCandidate = (cand) => {
  selectedCandidate.value = cand
  signCode.value = cand.suggested_code || ''
  if (/^[A-Za-z]{1,2}[0-9]+[A-Za-z]*$/.test(cand.suggested_code || '')) {
    variantOf.value = cand.suggested_code
  }
}

const chooseSourceFile = async () => {
  errorMessage.value = ''
  if (!isTauri()) {
    errorMessage.value = 'Custom sign import requires the desktop app.'
    return
  }
  try {
    const { open } = await import('@tauri-apps/plugin-dialog')
    const selected = await open({
      multiple: false,
      filters: [{ name: 'Sign Files (SVG, TML, BZR, TTF)', extensions: ['svg', 'tml', 'bzr', 'ttf'] }],
    })
    if (!selected) return
    const path = typeof selected === 'string' ? selected : selected.path
    busy.value = true
    const list = await invoke('inspect_import_signs_command', { path })
    sourcePath.value = path
    candidates.value = Array.isArray(list) ? list : []
    if (candidates.value.length > 0) {
      selectCandidate(candidates.value[0])
    } else {
      selectedCandidate.value = null
      errorMessage.value = 'No signs were found in the selected file.'
    }
  } catch (error) {
    errorMessage.value = 'Unable to inspect sign file: ' + (error?.message || error)
  } finally {
    busy.value = false
  }
}

const browseTargetFolder = async () => {
  if (!isTauri()) return
  try {
    const { open } = await import('@tauri-apps/plugin-dialog')
    const selected = await open({ directory: true, multiple: false })
    if (typeof selected === 'string') {
      targetFolder.value = selected
    }
  } catch (error) {
    errorMessage.value = 'Unable to select glyph folder: ' + (error?.message || error)
  }
}

const submitImport = async () => {
  if (!selectedCandidate.value || !isTauri()) return
  errorMessage.value = ''
  busy.value = true
  try {
    if (destination.value === 'folder') {
      const folder = targetFolder.value.trim()
      const code = signCode.value.trim()
      const savedPath = await invoke('save_imported_sign_to_folder_command', {
        userDir: folder,
        code,
        svg: selectedCandidate.value.svg,
      })
      emit('saved-to-folder', { path: savedPath, code, folder })
    } else {
      const payload = await invoke('add_embedded_sign_svg_content_command', {
        mdc: props.documentMdc || '',
        svgContent: selectedCandidate.value.svg,
        variantOf: variantOf.value.trim() || null,
        description: description.value.trim(),
      })
      emit('embedded-in-document', payload)
    }
  } catch (error) {
    errorMessage.value = 'Import failed: ' + (error?.message || error)
  } finally {
    busy.value = false
  }
}
</script>

<style scoped>
.import-sign-dialog { width: min(680px, calc(100vw - 32px)); }
.import-source-row { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; }
.source-path { font-size: 12px; color: #555; }
.candidate-filter-row { display: flex; align-items: center; gap: 10px; }
.candidate-filter-row input { flex: 1; }
.candidate-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(84px, 1fr));
  gap: 6px;
  max-height: 210px;
  overflow: auto;
  padding: 8px;
  border: 1px solid #d4d0c8;
  background: #fff;
}
.candidate-card {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 3px;
  padding: 6px 4px;
  border: 1px solid #d4d0c8;
  background: #fafafa;
  cursor: pointer;
  color: #222;
}
.candidate-card.active { border-color: #316ac5; background: #e8f0fb; }
.candidate-preview { width: 34px; height: 34px; display: grid; place-items: center; }
.candidate-preview :deep(svg) { max-width: 100%; max-height: 100%; }
.candidate-code { font-size: 11px; font-weight: 600; }
.candidate-dims { font-size: 10px; color: #666; }
.import-target-panel { border: 1px solid #d4d0c8; padding: 10px; background: #fff; }
.selected-preview-row { display: grid; grid-template-columns: 90px 1fr; gap: 12px; align-items: start; }
.selected-preview-box {
  width: 90px;
  height: 90px;
  border: 1px solid #d4d0c8;
  background: #fafafa;
  display: grid;
  place-items: center;
  padding: 8px;
}
.selected-preview-box :deep(svg) { max-width: 100%; max-height: 100%; }
.selected-meta { display: flex; flex-direction: column; gap: 10px; }
.dest-toggle { display: flex; gap: 16px; flex-wrap: wrap; }
.muted { color: #666; font-size: 11px; }
:global(.theme-dark) .candidate-grid,
:global(.theme-dark) .import-target-panel { background: #202124; border-color: #555; }
:global(.theme-dark) .candidate-card,
:global(.theme-dark) .selected-preview-box { background: #292a2d; border-color: #555; color: #e8eaed; }
:global(.theme-dark) .candidate-card.active { background: #315b91; border-color: #7da2ce; }
:global(.theme-dark) .candidate-preview :deep(path),
:global(.theme-dark) .selected-preview-box :deep(path) { fill: #e8eaed; }
:global(.theme-dark) .muted,
:global(.theme-dark) .candidate-dims { color: #bdc1c6; }
</style>
