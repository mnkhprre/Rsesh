export const preferencesStorageKey = 'jsesh_application_preferences'
export const uiScaleOptions = [1, 1.25, 1.5, 1.75, 2, 2.25, 2.5, 2.75, 3]

export const defaultApplicationPreferences = () => ({
  export: {
    granularity: 'grouped-cadrats',
    graphicFormat: 'DEFAULT',
    respectTextLayout: true,
    quadratHeightSmall: 12,
    quadratHeightLarge: 20,
    quadratHeightFile: 12,
    quadratHeightWysiwyg: 12,
    quickPdfFolder: '',
  },
  clipboard: {
    rtf: true,
    pdf: false,
    emf: false,
    image: false,
    text: true,
    textFormat: 'mdc',
    unicodeApproximations: false,
  },
  fonts: {
    glyphFolder: '',
    baseFont: 'Serif',
    baseFontSize: 12,
    transliterationFont: 'Serif',
    transliterationFontSize: 12,
    useUnicode: false,
    useEmbeddedFont: true,
    yodChoice: 'U0313',
  },
  other: {
    uiScale: 0,
    theme: 'LIGHT',
    locale: '',
    arrowKeyPolicy: 'LOGICAL_SWITCHABLE',
    arrowKeyDirection: 'LEFT_TO_RIGHT',
  },
})

const isRecord = value => value !== null && typeof value === 'object' && !Array.isArray(value)

export const loadApplicationPreferences = () => {
  const defaults = defaultApplicationPreferences()
  try {
    const stored = localStorage.getItem(preferencesStorageKey)
    if (!stored) return defaults
    const parsed = JSON.parse(stored)
    if (!isRecord(parsed)) throw new Error('Stored application preferences must be an object')
    const preferences = {
      export: { ...defaults.export, ...(isRecord(parsed.export) ? parsed.export : {}) },
      clipboard: { ...defaults.clipboard, ...(isRecord(parsed.clipboard) ? parsed.clipboard : {}) },
      fonts: { ...defaults.fonts, ...(isRecord(parsed.fonts) ? parsed.fonts : {}) },
      other: { ...defaults.other, ...(isRecord(parsed.other) ? parsed.other : {}) },
    }
    const positiveValues = [
      preferences.export.quadratHeightSmall,
      preferences.export.quadratHeightLarge,
      preferences.export.quadratHeightFile,
      preferences.export.quadratHeightWysiwyg,
      preferences.fonts.baseFontSize,
      preferences.fonts.transliterationFontSize,
    ]
    if (positiveValues.some(value => !Number.isFinite(value) || value <= 0)) {
      throw new Error('Stored font sizes and export heights must be positive numbers')
    }
    if (![0, ...uiScaleOptions].includes(preferences.other.uiScale)) {
      throw new Error('Stored interface scale is unsupported')
    }
    return preferences
  } catch (error) {
    console.error('Unable to load application preferences:', error)
    return defaults
  }
}

export const applyStartupPreferences = preferences => {
  const root = document.documentElement
  root.lang = preferences.other.locale || navigator.language || 'en'
  applyLiveUiPreferences(preferences)
}

export const applyLiveUiPreferences = preferences => {
  const root = document.documentElement
  root.classList.toggle('theme-dark', preferences.other.theme === 'DARK')
  root.style.zoom = String(preferences.other.uiScale || 1)
}
