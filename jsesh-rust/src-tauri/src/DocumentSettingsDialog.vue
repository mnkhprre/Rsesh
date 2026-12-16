<template>
  <div class="about-backdrop" @click.self="$emit('close')">
    <section
      class="preferences-dialog doc-settings-dialog"
      role="dialog"
      aria-modal="true"
      aria-labelledby="doc-settings-title"
      @keydown.esc.stop="$emit('close')"
    >
      <button class="about-close" :aria-label="t('generic.cancel.text', 'Close')" @click="$emit('close')">×</button>
      <h2 id="doc-settings-title">{{ t('documentSettings.title', 'Document Settings') }}</h2>

      <div class="preferences-tabs" role="tablist">
        <button
          v-for="tab in tabs"
          :key="tab.id"
          role="tab"
          :aria-selected="activeTab === tab.id"
          :class="{ active: activeTab === tab.id }"
          @click="activeTab = tab.id"
        >{{ tab.label }}</button>
      </div>

      <div v-if="activeTab === 'layout'" class="preferences-content doc-settings-scroll">
        <div class="settings-grid">
          <label>{{ t('zone.orientation', 'Text Orientation') }}
            <select v-model="draft.settings.layout">
              <option value="Horizontal">{{ t('zone.orientation.HORIZONTAL', 'Lines') }}</option>
              <option value="Vertical">{{ t('zone.orientation.VERTICAL', 'Columns') }}</option>
            </select>
          </label>
          <label>{{ t('zone.direction', 'Text Direction') }}
            <select v-model="draft.settings.dir">
              <option value="LeftToRight">{{ t('zone.direction.LEFT_TO_RIGHT', 'Left to right') }}</option>
              <option value="RightToLeft">{{ t('zone.direction.RIGHT_TO_LEFT', 'Right to left') }}</option>
            </select>
          </label>
          <label>{{ t('drawingPrefs.documentUnit', 'Unit of the document (pt)') }}
            <input v-model.number="draft.unit" type="number" min="1" step="any" />
          </label>
          <label>{{ t('drawingPrefs.smallFontBodyLimit', 'Small Font Body (pt)') }}
            <input v-model.number="draft.small_body_scale_limit" type="number" min="0" step="any" />
          </label>
          <label>{{ t('layoutSetting.quadratheight', 'Quadrat height') }} (%)
            <input v-model.number="draft.settings.quadratheight" type="number" min="1" step="any" />
          </label>
          <label>{{ t('layoutSetting.quadratwidth', 'Quadrat width') }} (%)
            <input v-model.number="draft.settings.quadratwidth" type="number" min="1" step="any" />
          </label>
          <label>{{ t('layoutSetting.signheight', 'Height of a standard sign') }} (%)
            <input v-model.number="draft.settings.signheight" type="number" min="1" step="any" />
          </label>
          <label>{{ t('layoutSetting.smalltextsize', 'Size of small texts') }} (%)
            <input v-model.number="draft.settings.smalltextsize" type="number" min="1" step="any" />
          </label>
          <label>{{ t('layoutSetting.linegap', 'Space between lines') }} (%)
            <input v-model.number="draft.settings.linegap" type="number" min="0" step="any" />
          </label>
          <label>{{ t('layoutSetting.columngap', 'Space between columns') }} (%)
            <input v-model.number="draft.settings.columngap" type="number" min="0" step="any" />
          </label>
          <label>{{ t('layoutSetting.quadratgap', 'Space between quadrats') }} (%)
            <input v-model.number="draft.settings.quadratgap" type="number" min="0" step="any" />
          </label>
          <label>{{ t('layoutSetting.innerquadratgap', 'Space between signs of a quadrat') }} (%)
            <input v-model.number="draft.settings.innerquadratgap" type="number" min="0" step="any" />
          </label>
          <label>{{ t('layoutSetting.columnquadratgap', 'Space between quadrats of a column') }} (%)
            <input v-model.number="draft.settings.columnquadratgap" type="number" min="0" step="any" />
          </label>
          <label>{{ t('layoutSetting.cartouchelinewidth', 'Cartouche line width') }} (%)
            <input v-model.number="draft.settings.cartouchelinewidth" type="number" min="0" step="any" />
          </label>
          <label>{{ t('layoutSetting.textbaseline', 'Baseline of alphabetic text') }} (%)
            <input v-model.number="draft.settings.textbaseline" type="number" min="0" step="any" />
          </label>
          <label>{{ t('layoutSetting.underlinegap', 'Underline gap') }} (%)
            <input v-model.number="draft.settings.underlinegap" type="number" min="0" step="any" />
          </label>
        </div>

        <label class="preferences-check"><input v-model="draft.settings.centresmallsigns" type="checkbox" /> {{ t('layoutSetting.centresmallsigns', 'Centre small signs') }}</label>
        <label class="preferences-check"><input v-model="draft.settings.fitsigns" type="checkbox" /> {{ t('layoutSetting.fitsigns', 'Fit lone signs to full width') }}</label>
        <label class="preferences-check"><input v-model="draft.settings.honourmaxquadratwidth" type="checkbox" /> {{ t('layoutSetting.honourmaxquadratwidth', 'Honour maximum quadrat width') }}</label>
        <label class="preferences-check"><input v-model="draft.settings.uniformquadratscaling" type="checkbox" /> {{ t('layoutSetting.uniformquadratscaling', 'Uniform quadrat scaling') }}</label>
        <label class="preferences-check"><input v-model="draft.settings.retrograde" type="checkbox" /> {{ t('layoutSetting.retrograde', 'Retrograde layout') }}</label>
        <label class="preferences-check"><input v-model="draft.use_lines_for_shading" type="checkbox" /> {{ t('drawingPrefs.useLinesForShadingCheckBox', 'Use Lines for Shading') }}</label>
        <label class="preferences-check"><input v-model="draft.use_underline_for_red" type="checkbox" /> {{ t('drawingPrefs.underlineRedCheckBox', 'Use underline for red signs (monochrome)') }}</label>
      </div>

      <div v-else-if="activeTab === 'pages'" class="preferences-content doc-settings-scroll">
        <label class="preferences-check">
          <input :checked="pageEnabled" type="checkbox" @change="togglePageEnabled($event.target.checked)" />
          {{ t('pagePrefs.enable', 'Use a page: lines wrap at the page width, and the text is cut into pages') }}
        </label>

        <div class="settings-grid" :class="{ 'page-fields-disabled': !pageEnabled }">
          <label>{{ t('pagePrefs.standardSize', 'Standard size') }}
            <select :value="detectedPage.preset" :disabled="!pageEnabled" @change="onPresetChange($event.target.value)">
              <option v-for="(info, key) in STANDARD_PAGE_SIZES" :key="key" :value="key">{{ info.label }}</option>
              <option value="CUSTOM">{{ t('pagePrefs.customSize', 'Custom') }}</option>
            </select>
          </label>
          <label>{{ t('pagePrefs.orientation', 'Orientation') }}
            <select :value="detectedPage.orientation" :disabled="!pageEnabled" @change="onOrientationChange($event.target.value)">
              <option value="PORTRAIT">{{ t('pagePrefs.portrait', 'Portrait') }}</option>
              <option value="LANDSCAPE">{{ t('pagePrefs.landscape', 'Landscape') }}</option>
            </select>
          </label>
          <label>{{ t('pagePrefs.units', 'Units') }}
            <select v-model="pageUnit">
              <option v-for="unit in PAGE_UNITS" :key="unit" :value="unit">{{ unit }}</option>
            </select>
          </label>
          <div></div>
          <label>{{ t('pagePrefs.width', 'Page width') }} ({{ pageUnit }})
            <input
              :value="displayUnitValue(draft.page_width)"
              type="number"
              min="0"
              step="any"
              :disabled="!pageEnabled"
              @input="onUnitInput('page_width', $event.target.value)"
            />
          </label>
          <label>{{ t('pagePrefs.height', 'Page height') }} ({{ pageUnit }})
            <input
              :value="displayUnitValue(draft.page_height)"
              type="number"
              min="0"
              step="any"
              :disabled="!pageEnabled"
              @input="onUnitInput('page_height', $event.target.value)"
            />
          </label>
          <label>{{ t('pagePrefs.marginLeft', 'Left margin') }} ({{ pageUnit }})
            <input
              :value="displayUnitValue(draft.margin_left)"
              type="number"
              min="0"
              step="any"
              :disabled="!pageEnabled"
              @input="onUnitInput('margin_left', $event.target.value)"
            />
          </label>
          <label>{{ t('pagePrefs.marginRight', 'Right margin') }} ({{ pageUnit }})
            <input
              :value="displayUnitValue(draft.margin_right)"
              type="number"
              min="0"
              step="any"
              :disabled="!pageEnabled"
              @input="onUnitInput('margin_right', $event.target.value)"
            />
          </label>
          <label>{{ t('pagePrefs.marginTop', 'Top margin') }} ({{ pageUnit }})
            <input
              :value="displayUnitValue(draft.margin_top)"
              type="number"
              min="0"
              step="any"
              :disabled="!pageEnabled"
              @input="onUnitInput('margin_top', $event.target.value)"
            />
          </label>
          <label>{{ t('pagePrefs.marginBottom', 'Bottom margin') }} ({{ pageUnit }})
            <input
              :value="displayUnitValue(draft.margin_bottom)"
              type="number"
              min="0"
              step="any"
              :disabled="!pageEnabled"
              @input="onUnitInput('margin_bottom', $event.target.value)"
            />
          </label>
          <label>{{ t('pagePrefs.pageNumber', 'Page number') }}
            <select v-model="draft.page_number_position" :disabled="!pageEnabled">
              <option value="NONE">{{ t('pagePrefs.position.NONE', 'None') }}</option>
              <option value="TOP_LEFT">{{ t('pagePrefs.position.TOP_LEFT', 'Top left') }}</option>
              <option value="TOP_CENTER">{{ t('pagePrefs.position.TOP_CENTER', 'Top center') }}</option>
              <option value="TOP_RIGHT">{{ t('pagePrefs.position.TOP_RIGHT', 'Top right') }}</option>
              <option value="BOTTOM_LEFT">{{ t('pagePrefs.position.BOTTOM_LEFT', 'Bottom left') }}</option>
              <option value="BOTTOM_CENTER">{{ t('pagePrefs.position.BOTTOM_CENTER', 'Bottom center') }}</option>
              <option value="BOTTOM_RIGHT">{{ t('pagePrefs.position.BOTTOM_RIGHT', 'Bottom right') }}</option>
            </select>
          </label>
          <label>{{ t('pagePrefs.pageTitlePosition', 'Title position') }}
            <select v-model="draft.page_title_position" :disabled="!pageEnabled">
              <option value="NONE">{{ t('pagePrefs.position.NONE', 'None') }}</option>
              <option value="TOP_LEFT">{{ t('pagePrefs.position.TOP_LEFT', 'Top left') }}</option>
              <option value="TOP_CENTER">{{ t('pagePrefs.position.TOP_CENTER', 'Top center') }}</option>
              <option value="TOP_RIGHT">{{ t('pagePrefs.position.TOP_RIGHT', 'Top right') }}</option>
              <option value="BOTTOM_LEFT">{{ t('pagePrefs.position.BOTTOM_LEFT', 'Bottom left') }}</option>
              <option value="BOTTOM_CENTER">{{ t('pagePrefs.position.BOTTOM_CENTER', 'Bottom center') }}</option>
              <option value="BOTTOM_RIGHT">{{ t('pagePrefs.position.BOTTOM_RIGHT', 'Bottom right') }}</option>
            </select>
          </label>
        </div>
        <p class="preferences-note">{{ t('pagePrefs.heightHint', 'A height of 0 means that lines wrap, but the text is not cut into pages.') }}</p>
        <label>{{ t('pagePrefs.pageTitle', 'Title') }}
          <input v-model="draft.page_title" type="text" :disabled="!pageEnabled" placeholder="Optional running title" />
        </label>
        <label class="preferences-check"><input v-model="draft.page_texts_alternate" type="checkbox" :disabled="!pageEnabled" /> {{ t('pagePrefs.alternate', 'Exchange left and right on even pages') }}</label>
      </div>

      <div v-else class="preferences-content">
        <p class="preferences-note">
          {{ t('documentSettings.model.explanation', 'The model gives its settings to new documents.') }}
        </p>
        <div class="defaults-actions">
          <button type="button" class="tb" @click="$emit('save-as-default', cloneDraft())">{{ t('documentSettings.model.save', 'Use These Settings for New Documents') }}</button>
          <button type="button" class="tb" @click="resetToDefaults">{{ t('documentSettings.model.reset', 'Reset to the Model') }}</button>
        </div>
      </div>

      <p v-if="displayError" class="preferences-error" role="alert">{{ displayError }}</p>
      <div class="preferences-actions">
        <button class="tb" @click="$emit('close')">{{ t('generic.cancel.text', 'Cancel') }}</button>
        <button class="tb primary" @click="apply">{{ t('generic.apply.text', 'Apply') }}</button>
      </div>
    </section>
  </div>
</template>

<script setup>
import { computed, reactive, ref } from 'vue'
import { t } from './i18n.js'
import {
  PAGE_UNITS,
  STANDARD_PAGE_SIZES,
  detectPagePreset,
  dimensionsForPreset,
  ptToUnit,
  unitToPt,
} from './page-presets.mjs'

const props = defineProps({
  preferences: { type: Object, required: true },
  defaultPreferences: { type: Object, required: true },
  errorMessage: { type: String, default: '' },
})

const emit = defineEmits(['close', 'apply', 'save-as-default'])

const tabs = computed(() => [
  { id: 'layout', label: t('documentSettings.tab.layout', 'Layout') },
  { id: 'pages', label: t('documentSettings.tab.pages', 'Pages') },
  { id: 'defaults', label: t('documentSettings.tab.model', 'Model') },
])

const activeTab = ref('layout')
const draft = reactive(JSON.parse(JSON.stringify(props.preferences)))
const pageUnit = ref('mm')
const lastNonZeroPage = ref({
  width: draft.page_width > 0 ? draft.page_width : STANDARD_PAGE_SIZES.A4.width,
  height: draft.page_width > 0 ? draft.page_height : STANDARD_PAGE_SIZES.A4.height,
})
const localError = ref('')
const displayError = computed(() => localError.value || props.errorMessage)
const pageEnabled = computed(() => Number(draft.page_width) > 0)
const detectedPage = computed(() => detectPagePreset(draft.page_width, draft.page_height))

const displayUnitValue = (pt) => ptToUnit(Number(pt) || 0, pageUnit.value)

const onUnitInput = (field, raw) => {
  const num = Number(raw)
  if (!Number.isFinite(num) || num < 0) return
  draft[field] = unitToPt(num, pageUnit.value)
  if (draft.page_width > 0) {
    lastNonZeroPage.value = { width: draft.page_width, height: draft.page_height }
  }
}

const togglePageEnabled = (enabled) => {
  localError.value = ''
  if (enabled) {
    const saved = lastNonZeroPage.value
    draft.page_width = saved.width > 0 ? saved.width : STANDARD_PAGE_SIZES.A4.width
    draft.page_height = saved.height >= 0 ? saved.height : STANDARD_PAGE_SIZES.A4.height
  } else {
    if (draft.page_width > 0) {
      lastNonZeroPage.value = { width: draft.page_width, height: draft.page_height }
    }
    draft.page_width = 0
    draft.page_height = 0
  }
}

const onPresetChange = (preset) => {
  if (preset === 'CUSTOM') return
  const dims = dimensionsForPreset(preset, detectedPage.value.orientation)
  if (dims) {
    draft.page_width = dims.width
    draft.page_height = dims.height
    lastNonZeroPage.value = { ...dims }
  }
}

const onOrientationChange = (orientation) => {
  const currentPreset = detectedPage.value.preset
  if (currentPreset !== 'CUSTOM') {
    const dims = dimensionsForPreset(currentPreset, orientation)
    if (dims) {
      draft.page_width = dims.width
      draft.page_height = dims.height
      lastNonZeroPage.value = { ...dims }
      return
    }
  }
  if (draft.page_width > 0 && draft.page_height > 0) {
    const isCurrentlyLandscape = draft.page_width > draft.page_height
    if ((orientation === 'LANDSCAPE') !== isCurrentlyLandscape) {
      const w = draft.page_width
      draft.page_width = draft.page_height
      draft.page_height = w
      lastNonZeroPage.value = { width: draft.page_width, height: draft.page_height }
    }
  }
}

const cloneDraft = () => JSON.parse(JSON.stringify(draft))

const resetToDefaults = () => {
  localError.value = ''
  Object.assign(draft, JSON.parse(JSON.stringify(props.defaultPreferences)))
  if (draft.page_width > 0) {
    lastNonZeroPage.value = { width: draft.page_width, height: draft.page_height }
  }
}

const apply = () => {
  const positiveFields = [
    [t('drawingPrefs.documentUnit', 'Quadrat height / Unit'), draft.unit],
    [t('layoutSetting.quadratheight', 'Max quadrat height'), draft.settings?.quadratheight],
    [t('layoutSetting.quadratwidth', 'Max quadrat width'), draft.settings?.quadratwidth],
    [t('layoutSetting.signheight', 'Standard sign height'), draft.settings?.signheight],
    [t('layoutSetting.smalltextsize', 'Small text size'), draft.settings?.smalltextsize],
  ]
  for (const [label, val] of positiveFields) {
    if (!Number.isFinite(val) || val <= 0) {
      localError.value = `${label} must be a positive number.`
      return
    }
  }
  const nonNegativeFields = [
    [t('drawingPrefs.smallFontBodyLimit', 'Small body font limit'), draft.small_body_scale_limit],
    [t('layoutSetting.linegap', 'Line gap'), draft.settings?.linegap],
    [t('layoutSetting.columngap', 'Column gap'), draft.settings?.columngap],
    [t('layoutSetting.quadratgap', 'Quadrat gap'), draft.settings?.quadratgap],
    [t('layoutSetting.innerquadratgap', 'Inner quadrat gap'), draft.settings?.innerquadratgap],
    [t('layoutSetting.columnquadratgap', 'Column quadrat gap'), draft.settings?.columnquadratgap],
    [t('layoutSetting.cartouchelinewidth', 'Cartouche line width'), draft.settings?.cartouchelinewidth],
    [t('layoutSetting.textbaseline', 'Text baseline'), draft.settings?.textbaseline],
    [t('layoutSetting.underlinegap', 'Underline gap'), draft.settings?.underlinegap],
    [t('pagePrefs.width', 'Page width'), draft.page_width],
    [t('pagePrefs.height', 'Page height'), draft.page_height],
    [t('pagePrefs.marginLeft', 'Left margin'), draft.margin_left],
    [t('pagePrefs.marginRight', 'Right margin'), draft.margin_right],
    [t('pagePrefs.marginTop', 'Top margin'), draft.margin_top],
    [t('pagePrefs.marginBottom', 'Bottom margin'), draft.margin_bottom],
  ]
  for (const [label, val] of nonNegativeFields) {
    if (!Number.isFinite(val) || val < 0) {
      localError.value = t('pagePrefs.error.negative', `${label} must be a non-negative number.`)
      return
    }
  }
  if (draft.page_width > 0 && draft.margin_left + draft.margin_right >= draft.page_width) {
    localError.value = t('pagePrefs.error.margins', 'Left and right margins must be smaller than page width.')
    return
  }
  if (draft.page_height > 0 && draft.margin_top + draft.margin_bottom >= draft.page_height) {
    localError.value = t('pagePrefs.error.margins', 'Top and bottom margins must be smaller than page height.')
    return
  }
  localError.value = ''
  emit('apply', cloneDraft())
}
</script>

<style scoped>
.doc-settings-dialog { width: min(620px, calc(100vw - 32px)); }
.doc-settings-scroll { max-height: min(62vh, 520px); overflow-y: auto; padding-right: 4px; }
.settings-grid { display: grid; grid-template-columns: 1fr 1fr; gap: 10px; }
.page-fields-disabled { opacity: 0.65; }
.defaults-actions { display: flex; gap: 8px; flex-wrap: wrap; margin-top: 8px; }
@media (max-width: 600px) {
  .settings-grid { grid-template-columns: 1fr; }
}
</style>
