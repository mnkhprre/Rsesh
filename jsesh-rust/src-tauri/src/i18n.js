import { computed, reactive } from 'vue'

export const i18nState = reactive({
  requestedLocale: '',
  resolvedLocale: 'en',
  labels: {},
})

export const resolvedLocale = computed(() => i18nState.resolvedLocale || 'en')

export function formatMessage(pattern, args = []) {
  const unescaped = String(pattern ?? '').replace(/''/g, "'")
  if (!args || args.length === 0) return unescaped
  return unescaped.replace(/\{(\d+)\}/g, (match, indexStr) => {
    const idx = Number.parseInt(indexStr, 10)
    return idx >= 0 && idx < args.length && args[idx] !== undefined && args[idx] !== null
      ? String(args[idx])
      : match
  })
}

export function t(key, fallback = key, ...args) {
  const dict = i18nState.labels
  const raw = dict && Object.prototype.hasOwnProperty.call(dict, key) && dict[key] !== ''
    ? dict[key]
    : fallback
  return formatMessage(raw, args)
}

export function tNoColon(key, fallback = key, ...args) {
  return t(key, fallback, ...args).replace(/[:\s]+$/, '')
}

export function applyUiLabelsPayload(payload) {
  if (!payload || typeof payload !== 'object') return
  i18nState.requestedLocale = payload.requestedLocale || ''
  i18nState.resolvedLocale = payload.resolvedLocale || 'en'
  i18nState.labels = payload.labels && typeof payload.labels === 'object' ? payload.labels : {}
  if (typeof document !== 'undefined' && document.documentElement) {
    document.documentElement.lang = i18nState.resolvedLocale || 'en'
  }
}

export async function syncLocaleWithBackend(invoke, locale, inTauri) {
  const requested = typeof locale === 'string' ? locale.trim() : ''
  const systemLocale = typeof navigator !== 'undefined' ? (navigator.language || '') : ''
  if (!inTauri || typeof invoke !== 'function') {
    i18nState.requestedLocale = requested
    i18nState.resolvedLocale = 'en'
    i18nState.labels = {}
    if (typeof document !== 'undefined' && document.documentElement) {
      document.documentElement.lang = requested || systemLocale || 'en'
    }
    return null
  }
  const payload = await invoke('set_ui_locale_command', {
    locale: requested,
    systemLocale,
  })
  applyUiLabelsPayload(payload)
  return payload
}
