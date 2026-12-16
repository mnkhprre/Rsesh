<template>
  <div class="about-backdrop" @click.self="$emit('close')">
    <section
      class="preferences-dialog doc-settings-dialog"
      role="dialog"
      aria-modal="true"
      aria-labelledby="doc-settings-title"
      @keydown.esc.stop="$emit('close')"
    >
      <button class="about-close" aria-label="Close Document Settings" @click="$emit('close')">×</button>
      <h2 id="doc-settings-title">Document Settings…</h2>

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
          <label>Text Orientation
            <select v-model="draft.settings.layout">
              <option value="Horizontal">Horizontal (Lines)</option>
              <option value="Vertical">Vertical (Columns)</option>
            </select>
          </label>
          <label>Text Direction
            <select v-model="draft.settings.dir">
              <option value="LeftToRight">Left to Right</option>
              <option value="RightToLeft">Right to Left</option>
            </select>
          </label>
          <label>Quadrat height / Unit (pt)
            <input v-model.number="draft.unit" type="number" min="1" step="any" />
          </label>
          <label>Small body font limit (pt)
            <input v-model.number="draft.small_body_scale_limit" type="number" min="0" step="any" />
          </label>
          <label>Max quadrat height (%)
            <input v-model.number="draft.settings.quadratheight" type="number" min="1" step="any" />
          </label>
          <label>Max quadrat width (%)
            <input v-model.number="draft.settings.quadratwidth" type="number" min="1" step="any" />
          </label>
          <label>Standard sign height (%)
            <input v-model.number="draft.settings.signheight" type="number" min="1" step="any" />
          </label>
          <label>Small text size (%)
            <input v-model.number="draft.settings.smalltextsize" type="number" min="1" step="any" />
          </label>
          <label>Line gap (%)
            <input v-model.number="draft.settings.linegap" type="number" min="0" step="any" />
          </label>
          <label>Column gap (%)
            <input v-model.number="draft.settings.columngap" type="number" min="0" step="any" />
          </label>
          <label>Quadrat gap (%)
            <input v-model.number="draft.settings.quadratgap" type="number" min="0" step="any" />
          </label>
          <label>Inner quadrat gap (%)
            <input v-model.number="draft.settings.innerquadratgap" type="number" min="0" step="any" />
          </label>
          <label>Column quadrat gap (%)
            <input v-model.number="draft.settings.columnquadratgap" type="number" min="0" step="any" />
          </label>
          <label>Cartouche line width (%)
            <input v-model.number="draft.settings.cartouchelinewidth" type="number" min="0" step="any" />
          </label>
          <label>Text baseline (%)
            <input v-model.number="draft.settings.textbaseline" type="number" min="0" step="any" />
          </label>
          <label>Underline gap (%)
            <input v-model.number="draft.settings.underlinegap" type="number" min="0" step="any" />
          </label>
        </div>

        <label class="preferences-check"><input v-model="draft.settings.centresmallsigns" type="checkbox" /> Center small signs</label>
        <label class="preferences-check"><input v-model="draft.settings.fitsigns" type="checkbox" /> Fit lone signs to full height</label>
        <label class="preferences-check"><input v-model="draft.settings.honourmaxquadratwidth" type="checkbox" /> Honour maximum quadrat width</label>
        <label class="preferences-check"><input v-model="draft.settings.uniformquadratscaling" type="checkbox" /> Uniform quadrat scaling</label>
        <label class="preferences-check"><input v-model="draft.settings.retrograde" type="checkbox" /> Retrograde layout</label>
        <label class="preferences-check"><input v-model="draft.use_lines_for_shading" type="checkbox" /> Use hatched lines for shading</label>
        <label class="preferences-check"><input v-model="draft.use_underline_for_red" type="checkbox" /> Underline red signs (monochrome)</label>
      </div>

      <div v-else-if="activeTab === 'pages'" class="preferences-content doc-settings-scroll">
        <div class="settings-grid">
          <label>Page width (pt, 0 = auto)
            <input v-model.number="draft.page_width" type="number" min="0" step="any" />
          </label>
          <label>Page height (pt, 0 = auto)
            <input v-model.number="draft.page_height" type="number" min="0" step="any" />
          </label>
          <label>Left margin (pt)
            <input v-model.number="draft.margin_left" type="number" min="0" step="any" />
          </label>
          <label>Right margin (pt)
            <input v-model.number="draft.margin_right" type="number" min="0" step="any" />
          </label>
          <label>Top margin (pt)
            <input v-model.number="draft.margin_top" type="number" min="0" step="any" />
          </label>
          <label>Bottom margin (pt)
            <input v-model.number="draft.margin_bottom" type="number" min="0" step="any" />
          </label>
          <label>Page number position
            <select v-model="draft.page_number_position">
              <option value="NONE">None</option>
              <option value="TOP_LEFT">Top Left</option>
              <option value="TOP_CENTER">Top Center</option>
              <option value="TOP_RIGHT">Top Right</option>
              <option value="BOTTOM_LEFT">Bottom Left</option>
              <option value="BOTTOM_CENTER">Bottom Center</option>
              <option value="BOTTOM_RIGHT">Bottom Right</option>
            </select>
          </label>
          <label>Page title position
            <select v-model="draft.page_title_position">
              <option value="NONE">None</option>
              <option value="TOP_LEFT">Top Left</option>
              <option value="TOP_CENTER">Top Center</option>
              <option value="TOP_RIGHT">Top Right</option>
              <option value="BOTTOM_LEFT">Bottom Left</option>
              <option value="BOTTOM_CENTER">Bottom Center</option>
              <option value="BOTTOM_RIGHT">Bottom Right</option>
            </select>
          </label>
        </div>
        <label>Page title
          <input v-model="draft.page_title" type="text" placeholder="Optional running title" />
        </label>
        <label class="preferences-check"><input v-model="draft.page_texts_alternate" type="checkbox" /> Alternate odd/even page headers</label>
      </div>

      <div v-else class="preferences-content">
        <p class="preferences-note">
          Save these document layout settings as the default for new documents, or reset this document to the default settings.
        </p>
        <div class="defaults-actions">
          <button type="button" class="tb" @click="$emit('save-as-default', cloneDraft())">Use as Default for New Documents</button>
          <button type="button" class="tb" @click="resetToDefaults">Reset to Defaults</button>
        </div>
      </div>

      <p v-if="displayError" class="preferences-error" role="alert">{{ displayError }}</p>
      <div class="preferences-actions">
        <button class="tb" @click="$emit('close')">Cancel</button>
        <button class="tb primary" @click="apply">Apply</button>
      </div>
    </section>
  </div>
</template>

<script setup>
import { computed, reactive, ref } from 'vue'

const props = defineProps({
  preferences: { type: Object, required: true },
  defaultPreferences: { type: Object, required: true },
  errorMessage: { type: String, default: '' },
})

const emit = defineEmits(['close', 'apply', 'save-as-default'])

const tabs = [
  { id: 'layout', label: 'Layout' },
  { id: 'pages', label: 'Pages' },
  { id: 'defaults', label: 'Defaults' },
]

const activeTab = ref('layout')
const draft = reactive(JSON.parse(JSON.stringify(props.preferences)))
const localError = ref('')
const displayError = computed(() => localError.value || props.errorMessage)

const cloneDraft = () => JSON.parse(JSON.stringify(draft))

const resetToDefaults = () => {
  localError.value = ''
  Object.assign(draft, JSON.parse(JSON.stringify(props.defaultPreferences)))
}

const apply = () => {
  const positiveFields = [
    ['Quadrat height / Unit', draft.unit],
    ['Max quadrat height', draft.settings?.quadratheight],
    ['Max quadrat width', draft.settings?.quadratwidth],
    ['Standard sign height', draft.settings?.signheight],
    ['Small text size', draft.settings?.smalltextsize],
  ]
  for (const [label, val] of positiveFields) {
    if (!Number.isFinite(val) || val <= 0) {
      localError.value = `${label} must be a positive number.`
      return
    }
  }
  const nonNegativeFields = [
    ['Small body font limit', draft.small_body_scale_limit],
    ['Line gap', draft.settings?.linegap],
    ['Column gap', draft.settings?.columngap],
    ['Quadrat gap', draft.settings?.quadratgap],
    ['Inner quadrat gap', draft.settings?.innerquadratgap],
    ['Column quadrat gap', draft.settings?.columnquadratgap],
    ['Cartouche line width', draft.settings?.cartouchelinewidth],
    ['Text baseline', draft.settings?.textbaseline],
    ['Underline gap', draft.settings?.underlinegap],
    ['Page width', draft.page_width],
    ['Page height', draft.page_height],
    ['Left margin', draft.margin_left],
    ['Right margin', draft.margin_right],
    ['Top margin', draft.margin_top],
    ['Bottom margin', draft.margin_bottom],
  ]
  for (const [label, val] of nonNegativeFields) {
    if (!Number.isFinite(val) || val < 0) {
      localError.value = `${label} must be a non-negative number.`
      return
    }
  }
  if (draft.page_width > 0 && draft.margin_left + draft.margin_right >= draft.page_width) {
    localError.value = 'Left and right margins must be smaller than page width.'
    return
  }
  if (draft.page_height > 0 && draft.margin_top + draft.margin_bottom >= draft.page_height) {
    localError.value = 'Top and bottom margins must be smaller than page height.'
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
.defaults-actions { display: flex; gap: 8px; flex-wrap: wrap; margin-top: 8px; }
@media (max-width: 600px) {
  .settings-grid { grid-template-columns: 1fr; }
}
</style>
