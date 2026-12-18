<template>
  <div class="about-backdrop" @click.self="!exporting && $emit('close')">
    <section
      class="preferences-dialog export-dialog"
      role="dialog"
      aria-modal="true"
      aria-labelledby="merged-export-title"
      @keydown.esc.stop="!exporting && $emit('close')"
    >
      <button class="about-close" :aria-label="t('generic.cancel.text', 'Close')" @click="!exporting && $emit('close')">×</button>
      <h2 id="merged-export-title">{{ t('export.chooser.title', 'Export') }}</h2>

      <div class="export-layout">
        <div class="export-formats" role="listbox" :aria-label="t('export.chooser.prompt', 'Choose the format:')">
          <button
            v-for="fmt in formats"
            :key="fmt.id"
            type="button"
            class="export-fmt-btn"
            :class="{ active: draft.format === fmt.id }"
            @click="draft.format = fmt.id; localError = ''"
          >
            <strong>{{ fmt.label }}</strong>
            <small>{{ fmt.ext }}</small>
          </button>
        </div>

        <div class="export-options">
          <label v-if="hasSelection" class="preferences-check">
            <input v-model="draft.selectionOnly" type="checkbox" />
            {{ t('chrome.export.selectionOnly', 'Export current WYSIWYG selection only') }}
          </label>

          <template v-if="draft.format === 'pdf'">
            <label>{{ t('chrome.export.title', 'Title') }}
              <input v-model="draft.title" type="text" />
            </label>
            <label>{{ t('chrome.export.author', 'Author') }}
              <input v-model="draft.author" type="text" />
            </label>
            <label>{{ t('chrome.export.keywords', 'Keywords') }}
              <input v-model="draft.keywords" type="text" />
            </label>
            <label>{{ t('chrome.export.pageFormat', 'Page format') }}
              <select v-model="draft.pageSize" :disabled="draft.encapsulated">
                <option value="A3">A3</option>
                <option value="A4">A4</option>
                <option value="A5">A5</option>
                <option value="LETTER">Letter</option>
                <option value="LEGAL">Legal</option>
              </select>
            </label>
            <label>{{ t('chrome.export.quadratHeightPt', 'Quadrat height (pt)') }}
              <input v-model.number="draft.cadratHeight" type="number" min="4" step="1" />
            </label>
            <label>{{ t('chrome.export.scale', 'Scale') }}
              <input v-model.number="draft.scale" type="number" min="0.25" max="10" step="0.25" />
            </label>
            <label class="preferences-check">
              <input v-model="draft.paginated" type="checkbox" :disabled="draft.encapsulated" />
              {{ t('chrome.export.paginatedPdf', 'Paginated PDF') }}
            </label>
            <label class="preferences-check">
              <input v-model="draft.showPageNumbers" type="checkbox" :disabled="draft.encapsulated" />
              {{ t('chrome.export.showPageNumbers', 'Show page numbers') }}
            </label>
            <label class="preferences-check">
              <input v-model="draft.encapsulated" type="checkbox" />
              {{ t('chrome.export.encapsulatedPdf', 'Encapsulated PDF (single page, content bounds)') }}
            </label>
            <small class="preferences-note">
              {{ t('chrome.export.paginatedNote', 'Paginated source documents use their own page dimensions.') }}
            </small>
          </template>

          <template v-else-if="draft.format === 'rtf'">
            <label>{{ t('chrome.export.quadratHeightPt', 'Quadrat height (pt)') }}
              <input v-model.number="draft.cadratHeight" type="number" min="4" step="1" />
            </label>
            <label>{{ t('chrome.export.rtfGrouping', 'RTF picture grouping') }}
              <select v-model="draft.rtfMode">
                <option value="one_large_picture">{{ t('chrome.export.rtfOneLarge', 'One large picture') }}</option>
                <option value="grouped_cadrats">{{ t('chrome.export.rtfGrouped', 'Grouped quadrats') }}</option>
                <option value="picture_per_cadrat">{{ t('chrome.export.rtfPerCadrat', 'One picture per quadrat') }}</option>
              </select>
            </label>
            <label class="preferences-check">
              <input v-model="draft.rtfRespectTextLayout" type="checkbox" />
              {{ t('chrome.export.rtfRespectLayout', 'Respect text layout (single picture for RTL / columns)') }}
            </label>
          </template>

          <template v-else-if="draft.format === 'svg' || draft.format === 'eps' || draft.format === 'html'">
            <label>{{ t('chrome.export.quadratHeightPt', 'Quadrat height (pt)') }}
              <input v-model.number="draft.cadratHeight" type="number" min="4" step="1" />
            </label>
            <label>{{ t('chrome.export.scale', 'Scale') }}
              <input v-model.number="draft.scale" type="number" min="0.25" max="10" step="0.25" />
            </label>
            <label class="preferences-check">
              <input v-model="draft.background" type="checkbox" />
              {{ t('chrome.export.whiteBackground', 'Include white background') }}
            </label>
            <template v-if="draft.format === 'svg'">
              <label class="preferences-check">
                <input v-model="draft.svgIncludeMdc" type="checkbox" />
                {{ t('SVGExporter.options.includeMdC', 'Include MdC in SVG metadata') }}
              </label>
              <fieldset class="svg-annotations-group">
                <legend>{{ t('SVGExporter.options.annotations', 'Sign annotations') }} (<code>data-jsesh-*</code>)</legend>
                <label class="preferences-check">
                  <input v-model="draft.svgAnnotateCode" type="checkbox" />
                  {{ t('SVGExporter.options.code', 'Sign code (data-jsesh-code)') }}
                </label>
                <label class="preferences-check">
                  <input v-model="draft.svgAnnotateSid" type="checkbox" />
                  {{ t('SVGExporter.options.sid', 'Sign id (data-jsesh-sid)') }}
                </label>
                <label class="preferences-check">
                  <input v-model="draft.svgAnnotateEnding" type="checkbox" />
                  {{ t('SVGExporter.options.ending', 'Word and sentence ends (data-jsesh-ending)') }}
                </label>
                <label class="preferences-check">
                  <input v-model="draft.svgAnnotateGrammar" type="checkbox" />
                  {{ t('SVGExporter.options.grammar', 'Grammatical signs (data-jsesh-grammar)') }}
                </label>
                <label class="preferences-check">
                  <input v-model="draft.svgAnnotateZone" type="checkbox" />
                  {{ t('SVGExporter.options.zone', 'Zones, as groups (data-jsesh-zone)') }}
                </label>
                <label>
                  {{ t('SVGExporter.options.modifiers', 'Exported modifiers') }}
                  <input
                    v-model="draft.svgAnnotateModifiers"
                    type="text"
                    placeholder="e.g. det, phon, ?=doubtful"
                    :title="t('SVGExporter.options.modifiers.toolTip', 'Comma-separated MdC sign modifiers to export as data-jsesh-* attributes')"
                    @input="localError = ''"
                  />
                </label>
              </fieldset>
            </template>
          </template>

          <template v-else-if="draft.format === 'emf' || draft.format === 'wmf' || draft.format === 'pct'">
            <label>{{ t('chrome.export.quadratHeightPt', 'Quadrat height (pt)') }}
              <input v-model.number="draft.cadratHeight" type="number" min="4" step="1" />
            </label>
            <label>{{ t('chrome.export.scale', 'Scale') }}
              <input v-model.number="draft.scale" type="number" min="0.25" max="10" step="0.25" />
            </label>
          </template>

          <template v-else-if="draft.format === 'png' || draft.format === 'jpg'">
            <label>{{ t('chrome.export.quadratHeightPx', 'Quadrat height (px)') }}
              <input v-model.number="draft.cadratHeight" type="number" min="4" step="1" />
            </label>
            <label>{{ t('chrome.export.scale', 'Scale') }}
              <input v-model.number="draft.scale" type="number" min="0.5" max="10" step="0.5" />
            </label>
            <label v-if="draft.format === 'png'" class="preferences-check">
              <input v-model="draft.transparent" type="checkbox" />
              {{ t('chrome.export.transparentBackground', 'Transparent background') }}
            </label>
          </template>

          <template v-else>
            <label class="preferences-check">
              <input v-model="draft.unicodeControls" type="checkbox" />
              {{ t('chrome.export.unicodeControls', 'Include Unicode 17 (UAX #57) format controls') }}
            </label>
            <label class="preferences-check">
              <input v-model="draft.unicodeApproximations" type="checkbox" />
              {{ t('chrome.export.unicodeApproximations', 'Approximate Unicode equivalents') }}
            </label>
            <label class="preferences-check">
              <input v-model="draft.unicodeRtl" type="checkbox" />
              {{ t('chrome.export.unicodeRtl', 'Right-to-left order') }}
            </label>
          </template>

          <p class="preferences-note">
            {{ t('chrome.export.nativeNote', 'Rust native exporter generates PDF, RTF, SVG, EPS, EMF, WMF, MacPict, PNG, HTML, and Unicode 17 directly.') }}
          </p>
        </div>
      </div>

      <p v-if="displayedError" class="preferences-error" role="alert">{{ displayedError }}</p>
      <div class="preferences-actions">
        <button class="tb" :disabled="exporting" @click="$emit('close')">{{ t('generic.cancel.text', 'Cancel') }}</button>
        <button
          v-if="draft.format === 'unicode'"
          class="tb"
          :disabled="exporting"
          @click="copyUnicode"
        >{{ t('chrome.export.copyUnicode', 'Copy Unicode') }}</button>
        <button class="tb primary" :disabled="exporting" @click="runExport">
          {{ exporting ? t('chrome.export.exporting', 'Exporting…') : t('file.exportDialog.text', 'Export…') }}
        </button>
      </div>
    </section>
  </div>
</template>

<script setup>
import { computed, reactive, ref } from 'vue'
import { t } from './i18n.js'

const props = defineProps({
  initialOptions: { type: Object, required: true },
  hasSelection: { type: Boolean, default: false },
  exporting: { type: Boolean, default: false },
  errorMessage: { type: String, default: '' },
})

const emit = defineEmits(['close', 'export', 'copy-unicode'])

const formats = computed(() => [
  { id: 'pdf', label: t('export.format.PDF.text', 'PDF'), ext: '.pdf' },
  { id: 'rtf', label: t('export.format.RTF.text', 'RTF'), ext: '.rtf' },
  { id: 'svg', label: t('export.format.SVG.text', 'SVG'), ext: '.svg' },
  { id: 'eps', label: t('export.format.EPS.text', 'EPS'), ext: '.eps' },
  { id: 'emf', label: t('export.format.EMF.text', 'EMF'), ext: '.emf' },
  { id: 'wmf', label: t('export.format.WMF.text', 'WMF'), ext: '.wmf' },
  { id: 'pct', label: t('export.format.MACPICT.text', 'MacPict'), ext: '.pct' },
  { id: 'html', label: t('export.format.HTML.text', 'HTML'), ext: '.html' },
  { id: 'png', label: t('chrome.export.pngImage', 'PNG Image'), ext: '.png' },
  { id: 'jpg', label: t('chrome.export.jpegImage', 'JPEG Image'), ext: '.jpg' },
  { id: 'unicode', label: t('chrome.export.unicodeText', 'Unicode Text'), ext: '.txt' },
])

const draft = reactive({
  format: props.initialOptions.format || 'pdf',
  title: props.initialOptions.title || '',
  author: props.initialOptions.author || '',
  keywords: props.initialOptions.keywords || '',
  pageSize: props.initialOptions.pageSize || 'A4',
  showPageNumbers: props.initialOptions.showPageNumbers ?? true,
  encapsulated: !!props.initialOptions.encapsulated,
  cadratHeight: props.initialOptions.cadratHeight || 18,
  scale: props.initialOptions.scale || 1.0,
  paginated: !!props.initialOptions.paginated,
  rtfMode: props.initialOptions.rtfMode || 'one_large_picture',
  rtfRespectTextLayout: props.initialOptions.rtfRespectTextLayout ?? true,
  background: props.initialOptions.background ?? false,
  transparent: props.initialOptions.transparent ?? true,
  svgIncludeMdc: props.initialOptions.svgIncludeMdc ?? true,
  svgAnnotateCode: props.initialOptions.svgAnnotateCode ?? true,
  svgAnnotateSid: props.initialOptions.svgAnnotateSid ?? true,
  svgAnnotateEnding: !!props.initialOptions.svgAnnotateEnding,
  svgAnnotateGrammar: !!props.initialOptions.svgAnnotateGrammar,
  svgAnnotateZone: props.initialOptions.svgAnnotateZone ?? true,
  svgAnnotateModifiers: props.initialOptions.svgAnnotateModifiers || '',
  unicodeControls: props.initialOptions.unicodeControls ?? true,
  unicodeApproximations: !!props.initialOptions.unicodeApproximations,
  unicodeRtl: !!props.initialOptions.unicodeRtl,
  selectionOnly: props.hasSelection && !!props.initialOptions.selectionOnly,
})

const localError = ref('')
const displayedError = computed(() => localError.value || props.errorMessage)

const reservedSvgAnnotations = new Set(['code', 'sid', 'ending', 'grammar', 'zone'])

const validateModifierList = (rawList) => {
  const seenModifiers = new Set()
  const usedAttributes = new Map()
  for (const part of String(rawList || '').split(',')) {
    const entry = part.trim()
    if (!entry) continue
    const eq = entry.indexOf('=')
    const modifier = eq >= 0 ? entry.slice(0, eq).trim() : entry
    const attribute = eq >= 0 ? entry.slice(eq + 1).trim() : entry.toLowerCase()
    if (!modifier) return t('chrome.export.errMissingModifier', 'missing modifier name in "{0}"', entry)
    if (!/^[a-z][a-z0-9-]*$/.test(attribute)) {
      return t('chrome.export.errInvalidAttr', 'invalid attribute name "{0}" (lower-case letters, digits and \'-\' only; use name=attribute)', attribute)
    }
    if (reservedSvgAnnotations.has(attribute)) {
      return t('chrome.export.errReservedAttr', 'reserved attribute name "{0}"', attribute)
    }
    if (seenModifiers.has(modifier)) {
      return t('chrome.export.errDuplicateModifier', 'modifier "{0}" listed twice', modifier)
    }
    if (usedAttributes.has(attribute)) {
      return t('chrome.export.errAttrCollision', 'modifiers "{0}" and "{1}" both give attribute "{2}"', usedAttributes.get(attribute), modifier, attribute)
    }
    seenModifiers.add(modifier)
    usedAttributes.set(attribute, modifier)
  }
  return ''
}

const runExport = () => {
  localError.value = ''
  if (draft.format === 'svg') {
    const modError = validateModifierList(draft.svgAnnotateModifiers)
    if (modError) {
      localError.value = t('chrome.export.errModifierList', 'Invalid SVG modifier list: {0}', modError)
      return
    }
  }
  emit('export', {
    ...draft,
    svgAnnotateModifiers: (draft.svgAnnotateModifiers || '').trim(),
  })
}
const copyUnicode = () => emit('copy-unicode', { ...draft })
</script>

<style scoped>
.export-dialog { width: min(560px, calc(100vw - 32px)); }
.export-layout { display: grid; grid-template-columns: 180px 1fr; gap: 14px; margin: 10px 0; }
.export-formats {
  display: flex;
  flex-direction: column;
  gap: 4px;
  border-right: 1px solid #d4d0c8;
  padding-right: 10px;
}
.export-fmt-btn {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 7px 9px;
  border: 1px solid #d4d0c8;
  background: #fff;
  cursor: pointer;
  text-align: left;
  font-size: 12px;
}
.export-fmt-btn.active { background: #316ac5; color: #fff; border-color: #316ac5; }
.export-options { display: flex; flex-direction: column; gap: 10px; }
.export-options label { display: flex; flex-direction: column; gap: 4px; font-size: 12px; }
.export-options label.preferences-check { flex-direction: row; align-items: center; gap: 8px; }
.svg-annotations-group {
  display: flex;
  flex-direction: column;
  gap: 6px;
  margin: 0;
  padding: 8px 10px;
  border: 1px solid #d4d0c8;
  border-radius: 4px;
}
.svg-annotations-group legend { font-size: 12px; font-weight: 600; padding: 0 4px; }
@media (max-width: 600px) {
  .export-layout { grid-template-columns: 1fr; }
  .export-formats { border-right: none; border-bottom: 1px solid #d4d0c8; padding-right: 0; padding-bottom: 8px; }
}
</style>
