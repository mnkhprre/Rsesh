<template>
  <div class="about-backdrop" @click.self="$emit('close')">
    <section
      class="preferences-dialog doc-resources-dialog"
      role="dialog"
      aria-modal="true"
      aria-labelledby="doc-resources-title"
      @keydown.esc.stop="$emit('close')"
    >
      <button class="about-close" :aria-label="t('embeddedSigns.button.close', 'Close')" @click="$emit('close')">×</button>
      <h2 id="doc-resources-title">{{ t('documentResources.title', 'Document Resources') }}</h2>

      <div class="preferences-tabs" role="tablist">
        <button
          role="tab"
          :aria-selected="activeTab === 'signs'"
          :class="{ active: activeTab === 'signs' }"
          @click="activeTab = 'signs'"
        >{{ t('documentResources.tab.signs', 'Text-Specific Signs') }} ({{ embeddedSigns.signs.length }})</button>
        <button
          role="tab"
          :aria-selected="activeTab === 'ids'"
          :class="{ active: activeTab === 'ids' }"
          @click="activeTab = 'ids'"
        >{{ t('documentResources.tab.signIds', 'Sign Ids') }}</button>
      </div>

      <div v-if="activeTab === 'signs'" class="preferences-content">
        <div class="resources-toolbar">
          <button type="button" class="tb primary" @click="toggleAddPanel">
            {{ showAddPanel ? t('generic.cancel.text', 'Hide Add Form') : t('embeddedSigns.button.add', 'Add from SVG…') }}
          </button>
          <button
            type="button"
            class="tb"
            :disabled="embeddedSigns.signs.length === 0"
            @click="$emit('export-all')"
          >{{ t('embeddedSigns.button.export', 'Export as SVG…') }}</button>
        </div>

        <div v-if="showAddPanel" class="add-sign-panel">
          <div class="preferences-grid">
            <label>{{ t('embeddedSigns.variantOf.label', 'Variant of (Gardiner code, optional):') }}
              <input v-model="addVariantOf" type="text" placeholder="e.g. A1" />
            </label>
            <label>{{ t('embeddedSigns.description.label', 'Description:') }}
              <input v-model="addDescription" type="text" placeholder="Sign description" />
            </label>
          </div>
          <div class="row-actions">
            <button type="button" class="tb primary" @click="triggerAddFromSvg">{{ t('embeddedSigns.chooseSvg.title', 'Choose SVG File & Add…') }}</button>
            <button type="button" class="tb" @click="showAddPanel = false">{{ t('generic.cancel.text', 'Cancel') }}</button>
          </div>
        </div>

        <p class="preferences-note">
          Text-specific signs stored inside this document’s <code>++JSesh_embedded_sign_*</code> header (max ID: {{ embeddedSigns.max_id }}).
        </p>
        <div v-if="embeddedSigns.signs.length === 0" class="preferences-note">
          {{ t('embeddedSigns.export.none', 'This document has no text-specific signs.') }}
        </div>
        <div v-else class="embedded-sign-list">
          <div v-for="sign in embeddedSigns.signs" :key="sign.code" class="embedded-sign-row">
            <div class="sign-preview-and-meta">
              <div class="embedded-thumb">
                <svg
                  v-if="decodedPreview(sign)"
                  :viewBox="decodedPreview(sign).viewBox"
                  aria-hidden="true"
                >
                  <path :d="decodedPreview(sign).d" fill="currentColor" />
                </svg>
                <span v-else class="muted">{{ sign.code }}</span>
              </div>
              <div class="sign-meta-col">
                <strong>{{ sign.code }}</strong>
                <span v-if="sign.variant_of" class="muted"> ({{ t('embeddedSigns.variantOf.short', 'variant of {0}', sign.variant_of) }})</span>
                <div v-if="sign.description" class="muted">{{ sign.description }}</div>
                <div v-if="editingCode === sign.code" class="edit-sign-inline">
                  <input v-model="editVariantOf" type="text" placeholder="Variant of (e.g. A1)" />
                  <input v-model="editDescription" type="text" placeholder="Description" />
                  <div class="row-actions">
                    <button type="button" class="tb primary" @click="saveEdit(sign.code)">{{ t('generic.apply.text', 'Save') }}</button>
                    <button type="button" class="tb" @click="editingCode = ''">{{ t('generic.cancel.text', 'Cancel') }}</button>
                  </div>
                </div>
              </div>
            </div>
            <div class="row-actions">
              <button type="button" class="tb" @click="$emit('insert-sign', sign.code)">{{ t('embeddedSigns.button.insert', 'Insert') }}</button>
              <button type="button" class="tb" @click="startEdit(sign)">{{ t('embeddedSigns.button.edit', 'Edit') }}</button>
              <button type="button" class="tb" @click="exportEmbeddedSvg(sign)">{{ t('embeddedSigns.button.export', 'Export SVG') }}</button>
              <button type="button" class="tb" @click="$emit('remove-embedded-sign', sign.code)">{{ t('embeddedSigns.button.remove', 'Remove') }}</button>
            </div>
          </div>
        </div>
      </div>

      <div v-else class="preferences-content">
        <p class="preferences-note">
          Sign IDs (<code>\sidN</code>) uniquely identify hieroglyph occurrences in the document for external references.
        </p>
        <div class="defaults-actions">
          <button type="button" class="tb primary" @click="$emit('number-sign-ids')">{{ t('text.numberSigns.text', 'Number Signs') }}</button>
          <button type="button" class="tb" @click="$emit('strip-sign-ids')">{{ t('text.removeSignIds.text', 'Remove Sign IDs') }}</button>
        </div>
      </div>

      <div class="preferences-actions">
        <button class="tb" @click="$emit('close')">{{ t('embeddedSigns.button.close', 'Close') }}</button>
      </div>
    </section>
  </div>
</template>

<script setup>
import { ref } from 'vue'
import { t } from './i18n.js'

defineProps({
  embeddedSigns: {
    type: Object,
    default: () => ({ max_id: 0, signs: [] }),
  },
})

const emit = defineEmits([
  'close',
  'insert-sign',
  'add-from-svg',
  'update-sign',
  'export-all',
  'remove-embedded-sign',
  'number-sign-ids',
  'strip-sign-ids',
])

const activeTab = ref('signs')
const showAddPanel = ref(false)
const addVariantOf = ref('')
const addDescription = ref('')
const editingCode = ref('')
const editVariantOf = ref('')
const editDescription = ref('')

const toggleAddPanel = () => {
  showAddPanel.value = !showAddPanel.value
}

const triggerAddFromSvg = () => {
  emit('add-from-svg', {
    variantOf: addVariantOf.value.trim() || null,
    description: addDescription.value.trim(),
  })
  showAddPanel.value = false
  addVariantOf.value = ''
  addDescription.value = ''
}

const startEdit = (sign) => {
  editingCode.value = sign.code
  editVariantOf.value = sign.variant_of || ''
  editDescription.value = sign.description || ''
}

const saveEdit = (code) => {
  emit('update-sign', {
    code,
    variantOf: editVariantOf.value.trim() || null,
    description: editDescription.value.trim(),
  })
  editingCode.value = ''
}

const decodedPreview = (sign) => {
  try {
    if (!sign?.rendering) return null
    const parsed = JSON.parse(atob(sign.rendering))
    if (!parsed || typeof parsed.d !== 'string') return null
    const w = Number(parsed.w) > 0 ? Number(parsed.w) : 18
    const h = Number(parsed.h) > 0 ? Number(parsed.h) : 18
    return { viewBox: `0 0 ${w} ${h}`, d: parsed.d }
  } catch {
    return null
  }
}

const exportEmbeddedSvg = (sign) => {
  try {
    const svgText = atob(sign.svg || '')
    const blob = new Blob([svgText], { type: 'image/svg+xml;charset=utf-8' })
    const url = URL.createObjectURL(blob)
    const a = document.createElement('a')
    a.href = url
    a.download = `${sign.code}.svg`
    a.click()
    URL.revokeObjectURL(url)
  } catch (error) {
    console.error('Unable to decode embedded sign SVG:', error)
  }
}
</script>

<style scoped>
.doc-resources-dialog { width: min(620px, calc(100vw - 32px)); }
.resources-toolbar { display: flex; gap: 8px; flex-wrap: wrap; }
.add-sign-panel {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 10px;
  border: 1px solid #d4d0c8;
  background: #fff;
}
.embedded-sign-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
  max-height: 280px;
  overflow: auto;
  border: 1px solid #d4d0c8;
  padding: 8px;
  background: #fff;
}
.embedded-sign-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding-bottom: 6px;
  border-bottom: 1px solid #eee;
}
.embedded-sign-row:last-child { border-bottom: none; padding-bottom: 0; }
.sign-preview-and-meta { display: flex; align-items: center; gap: 10px; min-width: 0; flex: 1; }
.embedded-thumb {
  width: 34px;
  height: 34px;
  border: 1px solid #ddd;
  display: grid;
  place-items: center;
  flex-shrink: 0;
  padding: 3px;
}
.embedded-thumb svg { width: 100%; height: 100%; }
.sign-meta-col { min-width: 0; flex: 1; }
.edit-sign-inline { display: flex; flex-direction: column; gap: 6px; margin-top: 6px; }
.row-actions, .defaults-actions { display: flex; gap: 6px; flex-wrap: wrap; }
.muted { color: #666; font-size: 11px; }
:global(.theme-dark) .add-sign-panel,
:global(.theme-dark) .embedded-sign-list { background: #202124; border-color: #555; }
:global(.theme-dark) .embedded-sign-row { border-color: #444; }
:global(.theme-dark) .embedded-thumb { border-color: #555; }
:global(.theme-dark) .muted { color: #bdc1c6; }
</style>
