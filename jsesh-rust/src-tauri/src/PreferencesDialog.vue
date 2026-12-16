<template>
  <div class="about-backdrop" @click.self="$emit('close')">
    <section
      class="preferences-dialog"
      role="dialog"
      aria-modal="true"
      aria-labelledby="preferences-title"
      @keydown.esc="$emit('close')"
    >
      <button class="about-close" :aria-label="t('generic.cancel.text', 'Close')" @click="$emit('close')">×</button>
      <h2 id="preferences-title">{{ t('appPreferencesDialog.text', 'Preferences') }}</h2>
      <div class="preferences-tabs" role="tablist" :aria-label="t('appPreferencesDialog.text', 'Preferences')">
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
        <h3>{{ t('applicationPreferences.exportPreferences.label', 'Export Preferences') }}</h3>
        <p class="preferences-note">{{ t('chrome.prefs.exportNote', 'Defaults used by File ▸ Export… (PDF, RTF, SVG, PNG, JPEG, Unicode).') }}</p>
        <label>{{ t('exportPrefs.exportMode', 'Quadrats grouping') }}
          <select v-model="preferencesDraft.export.granularity">
            <option value="large-picture">{{ t('chrome.export.rtfOneLarge', 'One large picture') }}</option>
            <option value="grouped-cadrats">{{ t('chrome.export.rtfGrouped', 'Grouped quadrats') }}</option>
            <option value="picture-per-cadrat">{{ t('chrome.export.rtfPerCadrat', 'One picture per quadrat') }}</option>
          </select>
        </label>
        <label>{{ t('exportPrefs.graphicFormat', 'Graphic Format') }}
          <select v-model="preferencesDraft.export.graphicFormat" disabled>
            <option value="DEFAULT">{{ t('chrome.prefs.graphicDefault', 'Platform default') }}</option>
            <option value="MACPICT">Mac PICT</option>
            <option value="WMF">WMF</option>
            <option value="EMF">EMF</option>
          </select>
        </label>
        <p class="preferences-note">{{ t('chrome.prefs.rtfPngOnlyNote', 'RTF export currently embeds PNG images only.') }}</p>
        <label class="preferences-check"><input v-model="preferencesDraft.export.respectTextLayout" type="checkbox" /> {{ t('exportPrefs.respectTextLayout', 'Respect text layout (small/large copy and file)') }}</label>
        <p class="preferences-note">{{ t('chrome.prefs.rtfLayoutNote', 'When enabled, right-to-left and vertical documents export as a single picture in RTF.') }}</p>
        <div class="preferences-grid">
          <label>{{ t('exportPrefs.quadratHeightSmall', 'Small quadrat height (pt)') }}<input v-model.number="preferencesDraft.export.quadratHeightSmall" type="number" min="1" step="1" /></label>
          <label>{{ t('exportPrefs.quadratHeightLarge', 'Large quadrat height (pt)') }}<input v-model.number="preferencesDraft.export.quadratHeightLarge" type="number" min="1" step="1" /></label>
          <label>{{ t('exportPrefs.quadratHeightFile', 'File export height (pt)') }}<input v-model.number="preferencesDraft.export.quadratHeightFile" type="number" min="1" step="1" /></label>
          <label>{{ t('exportPrefs.quadratHeightWysiwyg', 'WYSIWYG height (pt)') }}<input v-model.number="preferencesDraft.export.quadratHeightWysiwyg" type="number" min="1" step="1" /></label>
        </div>
        <label>{{ t('file.selectQuickPDFExportFolder.text', 'Quick PDF export folder') }}
          <div class="preferences-path">
            <input v-model="preferencesDraft.export.quickPdfFolder" type="text" :placeholder="t('chrome.prefs.quickPdfPlaceholder', 'Ask on first Quick PDF Export')" />
            <button type="button" class="tb" @click="browseQuickPdfFolder">{{ t('generic.browse.text', 'Browse') }}…</button>
          </div>
        </label>
      </div>

      <div v-else-if="preferencesTab === 'clipboard'" class="preferences-content">
        <h3>{{ t('applicationPreferences.clipboardFormat.label', 'Clipboard format') }}</h3>
        <p class="preferences-note">{{ t('chrome.prefs.clipboardNote', 'Choose default plain-text format for Copy and Export.') }}</p>
        <label class="preferences-check"><input v-model="preferencesDraft.clipboard.rtf" type="checkbox" /> {{ t('clipboardFormat.rtf.text', 'RTF') }}</label>
        <label class="preferences-check"><input v-model="preferencesDraft.clipboard.pdf" type="checkbox" /> {{ t('clipboardFormat.pdf.text', 'PDF') }}</label>
        <label class="preferences-check"><input v-model="preferencesDraft.clipboard.emf" type="checkbox" disabled /> EMF <span class="preferences-note">{{ t('chrome.prefs.notSupportedYet', '(not supported yet)') }}</span></label>
        <label class="preferences-check"><input v-model="preferencesDraft.clipboard.image" type="checkbox" /> {{ t('clipboardFormat.bitmap.text', 'Bitmap image') }}</label>
        <label class="preferences-check"><input v-model="preferencesDraft.clipboard.text" type="checkbox" /> {{ t('clipboardFormat.plaintext.label', 'Plain text') }}</label>
        <fieldset :disabled="!preferencesDraft.clipboard.text">
          <legend>{{ t('clipboardFormat.plaintext.label', 'Plain-text format') }}</legend>
          <label class="preferences-check"><input v-model="preferencesDraft.clipboard.textFormat" type="radio" value="mdc" /> {{ t('clipboardFormat.plaintext.text', 'MdC') }}</label>
          <label class="preferences-check"><input v-model="preferencesDraft.clipboard.textFormat" type="radio" value="unicode" /> {{ t('clipboardFormat.plaintext.unicode', 'Unicode') }}</label>
          <label class="preferences-check"><input v-model="preferencesDraft.clipboard.textFormat" type="radio" value="unicode17" /> {{ t('clipboardFormat.plaintext.unicode17', 'Unicode 17 format controls') }}</label>
          <label class="preferences-check"><input v-model="preferencesDraft.clipboard.unicodeApproximations" type="checkbox" :disabled="preferencesDraft.clipboard.textFormat === 'mdc'" /> {{ t('clipboardFormat.plaintext.unicodeApproximations', 'Approximate Unicode equivalents') }}</label>
        </fieldset>
      </div>

      <div v-else-if="preferencesTab === 'fonts'" class="preferences-content">
        <h3>{{ t('applicationPreferences.fontPreferences.label', 'Font Preferences') }}</h3>
        <label>{{ t('fontPreferences.hiero.label.text', 'Hieroglyph font folder') }}
          <div class="preferences-path">
            <input v-model="preferencesDraft.fonts.glyphFolder" type="text" :placeholder="t('chrome.prefs.glyphFolderPlaceholder', 'Use the bundled glyphs')" />
            <button class="tb" @click="browseGlyphFolder">{{ t('fontPreferences.browseHiero.text', 'Browse') }}…</button>
          </div>
        </label>
        <label>{{ t('fontPreferences.font.label.text', 'Alphabetic font') }}<input v-model="preferencesDraft.fonts.baseFont" type="text" /></label>
        <label>{{ t('chrome.prefs.baseFontSizePt', 'Alphabetic font size (pt)') }}<input v-model.number="preferencesDraft.fonts.baseFontSize" type="number" min="1" step="1" /></label>
        <label>{{ t('fontPreferences.transliterationFont.label.text', 'Transliteration font') }}<input v-model="preferencesDraft.fonts.transliterationFont" type="text" /></label>
        <label>{{ t('chrome.prefs.translitFontSizePt', 'Transliteration font size (pt)') }}<input v-model.number="preferencesDraft.fonts.transliterationFontSize" type="number" min="1" step="1" /></label>
        <label class="preferences-check"><input v-model="preferencesDraft.fonts.useUnicode" type="checkbox" /> {{ t('fontPreferences.useUnicodeRadioButton.text', 'Use Unicode transliteration') }}</label>
        <label class="preferences-check"><input v-model="preferencesDraft.fonts.useEmbeddedFont" type="checkbox" /> {{ t('fontPreferences.useDefaultJSeshFontCB.text', 'Use embedded JSesh MdC font') }}</label>
        <label>{{ t('chrome.prefs.yodLabel', 'Egyptological yod') }}
          <select v-model="preferencesDraft.fonts.yodChoice">
            <option value="U0313">{{ t('fontPreferences.yodUsesU0313.text', 'U+0313') }}</option>
            <option value="U0486">{{ t('fontPreferences.yodUsesU0486.text', 'U+0486') }}</option>
            <option value="UA7BD">{{ t('fontPreferences.yodUsesUA7BD.text', 'U+A7BD') }}</option>
            <option value="PLAIN_J">{{ t('fontPreferences.yodUsesJ.text', 'Plain J') }}</option>
          </select>
        </label>
      </div>

      <div v-else class="preferences-content">
        <h3>{{ t('applicationPreferences.others.label', 'Interface') }}</h3>
        <label>{{ t('otherPrefs.uiScale.label', 'Interface scale') }}
          <select v-model.number="preferencesDraft.other.uiScale">
            <option :value="0">{{ t('otherPrefs.uiScale.automatic', 'Automatic') }}</option>
            <option v-for="scale in uiScaleOptions" :key="scale" :value="scale">{{ Math.round(scale * 100) }}%</option>
          </select>
        </label>
        <label>{{ t('otherPrefs.theme.label', 'Theme') }}
          <select v-model="preferencesDraft.other.theme">
            <option value="LIGHT">{{ t('otherPrefs.theme.LIGHT', 'Light') }}</option>
            <option value="DARK">{{ t('otherPrefs.theme.DARK', 'Dark') }}</option>
          </select>
        </label>
        <label>{{ t('otherPrefs.locale.label', 'Interface language') }}
          <select v-model="preferencesDraft.other.locale">
            <option value="">{{ t('otherPrefs.locale.systemDefault', 'System default') }}</option>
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
        <p class="preferences-note">{{ t('chrome.prefs.localeNote', 'Applies immediately using bundled JSesh translations; German (de) and untranslated strings fall back to English.') }}</p>
        <label>{{ t('otherPrefs.arrowKeys.policy.label', 'Arrow-key policy') }}
          <select v-model="preferencesDraft.other.arrowKeyPolicy">
            <option value="VISUAL">{{ t('otherPrefs.arrowKeys.policy.VISUAL', 'Visual direction') }}</option>
            <option value="LOGICAL_FIXED">{{ t('otherPrefs.arrowKeys.policy.LOGICAL_FIXED', 'Logical direction (fixed)') }}</option>
            <option value="LOGICAL_SWITCHABLE">{{ t('otherPrefs.arrowKeys.policy.LOGICAL_SWITCHABLE', 'Logical direction (switchable)') }}</option>
          </select>
        </label>
        <label>{{ t('chrome.prefs.initialDirection', 'Initial logical direction') }}
          <select v-model="preferencesDraft.other.arrowKeyDirection">
            <option value="LEFT_TO_RIGHT">{{ t('zone.direction.LEFT_TO_RIGHT', 'Left to right') }}</option>
            <option value="RIGHT_TO_LEFT">{{ t('zone.direction.RIGHT_TO_LEFT', 'Right to left') }}</option>
          </select>
        </label>
        <label>{{ t('chrome.prefs.initialOrientation', 'Initial logical orientation') }}
          <select v-model="preferencesDraft.other.arrowKeyOrientation">
            <option value="HORIZONTAL">{{ t('zone.orientation.HORIZONTAL', 'Lines') }}</option>
            <option value="VERTICAL">{{ t('zone.orientation.VERTICAL', 'Columns') }}</option>
          </select>
        </label>
      </div>

      <p v-if="preferencesError" class="preferences-error" role="alert">{{ preferencesError }}</p>
      <div class="preferences-actions">
        <button class="tb" @click="$emit('close')">{{ t('generic.cancel.text', 'Cancel') }}</button>
        <button class="tb primary" @click="savePreferences">{{ t('generic.apply.text', 'Save') }}</button>
      </div>
    </section>
  </div>
</template>

<script setup>
import { computed, ref } from 'vue'
import { uiScaleOptions } from './application-preferences.js'
import { t } from './i18n.js'

const props = defineProps({
  initialPreferences: { type: Object, required: true },
  inTauri: { type: Boolean, default: false },
})

const emit = defineEmits(['close', 'save'])

const preferenceTabs = computed(() => [
  { id: 'export', label: t('applicationPreferences.exportPreferences.label', 'Export Preferences') },
  { id: 'clipboard', label: t('applicationPreferences.clipboardFormat.label', 'Clipboard format') },
  { id: 'fonts', label: t('applicationPreferences.fontPreferences.label', 'Font Preferences') },
  { id: 'other', label: t('applicationPreferences.others.label', 'Interface') },
])

const preferencesDraft = ref(JSON.parse(JSON.stringify(props.initialPreferences)))
const preferencesTab = ref('export')
const preferencesError = ref('')

const browseGlyphFolder = async () => {
  if (!props.inTauri) {
    preferencesError.value = t('chrome.prefs.errGlyphFolderWeb', 'Choose a glyph folder from the desktop app.')
    return
  }
  try {
    const { open } = await import('@tauri-apps/plugin-dialog')
    const selected = await open({ directory: true, multiple: false })
    if (typeof selected === 'string') preferencesDraft.value.fonts.glyphFolder = selected
  } catch (error) {
    console.error('Unable to choose glyph folder:', error)
    preferencesError.value = t('chrome.prefs.errGlyphFolderPick', 'The glyph folder could not be selected.')
  }
}

const browseQuickPdfFolder = async () => {
  if (!props.inTauri) {
    preferencesError.value = t('chrome.prefs.errQuickPdfWeb', 'Choose a Quick PDF folder from the desktop app.')
    return
  }
  try {
    const { open } = await import('@tauri-apps/plugin-dialog')
    const selected = await open({ directory: true, multiple: false })
    if (typeof selected === 'string') preferencesDraft.value.export.quickPdfFolder = selected
  } catch (error) {
    console.error('Unable to choose Quick PDF folder:', error)
    preferencesError.value = t('chrome.prefs.errQuickPdfPick', 'The Quick PDF folder could not be selected.')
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
    preferencesError.value = t('chrome.prefs.errPositiveSizes', 'Font sizes and export heights must be positive numbers.')
    return
  }
  if (![0, ...uiScaleOptions].includes(preferencesDraft.value.other.uiScale)) {
    preferencesError.value = t('chrome.prefs.errUiScale', 'Choose a supported interface scale.')
    return
  }
  preferencesError.value = ''
  emit('save', JSON.parse(JSON.stringify(preferencesDraft.value)))
}
</script>
