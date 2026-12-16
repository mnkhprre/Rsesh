<template>
  <div class="about-backdrop" @click.self="$emit('close')">
    <section
      class="preferences-dialog"
      role="dialog"
      aria-modal="true"
      aria-labelledby="preferences-title"
      @keydown.esc="$emit('close')"
    >
      <button class="about-close" aria-label="Close preferences" @click="$emit('close')">×</button>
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
        <p class="preferences-note">Defaults used by File ▸ Export… (PDF, RTF, SVG, PNG, JPEG, Unicode).</p>
        <label>RTF picture grouping
          <select v-model="preferencesDraft.export.granularity">
            <option value="large-picture">One large picture</option>
            <option value="grouped-cadrats">Grouped quadrats</option>
            <option value="picture-per-cadrat">One picture per quadrat</option>
          </select>
        </label>
        <label>RTF graphic format
          <select v-model="preferencesDraft.export.graphicFormat" disabled>
            <option value="DEFAULT">Platform default</option>
            <option value="MACPICT">Mac PICT</option>
            <option value="WMF">WMF</option>
            <option value="EMF">EMF</option>
          </select>
        </label>
        <p class="preferences-note">RTF export currently embeds PNG images only.</p>
        <label class="preferences-check"><input v-model="preferencesDraft.export.respectTextLayout" type="checkbox" /> Respect text layout (small/large copy and file)</label>
        <p class="preferences-note">When enabled, right-to-left and vertical documents export as a single picture in RTF.</p>
        <div class="preferences-grid">
          <label>Small quadrat height (pt)<input v-model.number="preferencesDraft.export.quadratHeightSmall" type="number" min="1" step="1" /></label>
          <label>Large quadrat height (pt)<input v-model.number="preferencesDraft.export.quadratHeightLarge" type="number" min="1" step="1" /></label>
          <label>File export height (pt)<input v-model.number="preferencesDraft.export.quadratHeightFile" type="number" min="1" step="1" /></label>
          <label>WYSIWYG height (pt)<input v-model.number="preferencesDraft.export.quadratHeightWysiwyg" type="number" min="1" step="1" /></label>
        </div>
        <label>Quick PDF export folder
          <div class="preferences-path">
            <input v-model="preferencesDraft.export.quickPdfFolder" type="text" placeholder="Ask on first Quick PDF Export" />
            <button type="button" class="tb" @click="browseQuickPdfFolder">Browse...</button>
          </div>
        </label>
      </div>

      <div v-else-if="preferencesTab === 'clipboard'" class="preferences-content">
        <h3>Clipboard formats</h3>
        <p class="preferences-note">Choose default plain-text format for Copy and Export.</p>
        <label class="preferences-check"><input v-model="preferencesDraft.clipboard.rtf" type="checkbox" /> RTF</label>
        <label class="preferences-check"><input v-model="preferencesDraft.clipboard.pdf" type="checkbox" /> PDF</label>
        <label class="preferences-check"><input v-model="preferencesDraft.clipboard.emf" type="checkbox" disabled /> EMF <span class="preferences-note">(not supported yet)</span></label>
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
        <p class="preferences-note">Updates document language metadata; interface labels remain in English.</p>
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
        <label>Initial logical orientation
          <select v-model="preferencesDraft.other.arrowKeyOrientation">
            <option value="HORIZONTAL">Lines</option>
            <option value="VERTICAL">Columns</option>
          </select>
        </label>
      </div>

      <p v-if="preferencesError" class="preferences-error" role="alert">{{ preferencesError }}</p>
      <div class="preferences-actions">
        <button class="tb" @click="$emit('close')">Cancel</button>
        <button class="tb primary" @click="savePreferences">Save</button>
      </div>
    </section>
  </div>
</template>

<script setup>
import { ref } from 'vue'
import { uiScaleOptions } from './application-preferences.js'

const props = defineProps({
  initialPreferences: { type: Object, required: true },
  inTauri: { type: Boolean, default: false },
})

const emit = defineEmits(['close', 'save'])

const preferenceTabs = [
  { id: 'export', label: 'Export' },
  { id: 'clipboard', label: 'Clipboard' },
  { id: 'fonts', label: 'Fonts' },
  { id: 'other', label: 'Other' },
]

const preferencesDraft = ref(JSON.parse(JSON.stringify(props.initialPreferences)))
const preferencesTab = ref('export')
const preferencesError = ref('')

const browseGlyphFolder = async () => {
  if (!props.inTauri) {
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

const browseQuickPdfFolder = async () => {
  if (!props.inTauri) {
    preferencesError.value = 'Choose a Quick PDF folder from the desktop app.'
    return
  }
  try {
    const { open } = await import('@tauri-apps/plugin-dialog')
    const selected = await open({ directory: true, multiple: false })
    if (typeof selected === 'string') preferencesDraft.value.export.quickPdfFolder = selected
  } catch (error) {
    console.error('Unable to choose Quick PDF folder:', error)
    preferencesError.value = 'The Quick PDF folder could not be selected.'
  }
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
  preferencesError.value = ''
  emit('save', JSON.parse(JSON.stringify(preferencesDraft.value)))
}
</script>
