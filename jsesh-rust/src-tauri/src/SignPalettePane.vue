<template>
  <aside class="palette-pane">
    <div class="pane-title pane-title-row">
      <span>{{ t('windows.toggleGlyphPalette.text', 'Hieroglyphic Palette') }} <span class="pane-count">({{ searchCount || searchResults.length }})</span></span>
      <button type="button" class="pane-close" @click="$emit('close')" :title="t('menuChanges.close', 'Hide Palette')" :aria-label="t('menuChanges.close', 'Hide Palette')">×</button>
    </div>
    <div class="palette-search">
      <input
        ref="paletteSearchInput"
        v-model="searchPattern"
        type="text"
        placeholder="Filter sign (A1, ankh…)"
        @input="searchSigns"
        @keydown.enter="searchSigns"
        @keydown.esc="searchPattern ? (searchPattern = '', searchSigns()) : null"
      />
    </div>
    <div class="family-bar">
      <button
        v-for="family in paletteFamilies"
        :key="family.value"
        type="button"
        class="family-btn"
        :class="{ active: selectedFamily === family.value }"
        @click="selectCategory(family.value)"
        :title="family.label"
      >{{ familyButtonLabel(family) }}</button>
    </div>
    <div v-if="paletteState" class="palette-filters">
      <select
        :value="paletteState.state.tag"
        aria-label="Filter by tag"
        @change="runPaletteAction('setTag', $event.target.value)"
      >
        <option v-for="tag in paletteState.state.tags" :key="tag" :value="tag">{{ tag }}</option>
      </select>
      <select
        v-if="paletteState.state.secondaryTags.length"
        :value="paletteState.state.secondaryTag"
        aria-label="Filter by secondary tag"
        @change="runPaletteAction('setSecondaryTag', $event.target.value)"
      >
        <option v-for="tag in paletteState.state.secondaryTags" :key="tag" :value="tag">{{ tag || 'All' }}</option>
      </select>
    </div>
    <div v-if="paletteState" class="palette-tools">
      <label>
        <input
          type="checkbox"
          :checked="paletteState.state.showAllVariants"
          @change="runPaletteAction('setShowAllVariants', null, { enabled: $event.target.checked })"
        />
        Include variants
      </label>
      <button type="button" :disabled="!paletteState.state.canGoBack" :title="t('palette.info.back.tooltip', 'Back')" @click="runPaletteAction('back')">Back</button>
      <button type="button" :disabled="!paletteState.state.selected" :title="t('palette.info.variantsButton.tooltip', 'Variants')" @click="runPaletteAction('showVariants')">{{ t('palette.info.variants', 'Variants') }}</button>
      <button type="button" :disabled="!paletteState.state.selected" :title="t('palette.info.containingButton.tooltip', 'Containing')" @click="runPaletteAction('showContaining')">Containing</button>
      <button
        v-if="paletteState.state.info"
        type="button"
        :title="t('palette.info.userPalette.tooltip', 'User palette')"
        @click="runPaletteAction('setInUserPalette', null, { enabled: !paletteState.state.info.inUserPalette })"
      >{{ paletteState.state.info.inUserPalette ? t('JRemoveButtonCell.remove.label', 'Remove from palette') : t('palette.info.userPalette', 'Add to palette') }}</button>
      <select
        v-if="paletteState.state.containingOptions.length"
        aria-label="Filter by contained sign"
        @change="runPaletteAction('filterContaining', $event.target.value)"
      >
        <option v-for="code in paletteState.state.containingOptions" :key="code" :value="code">
          {{ code || 'Filter by contained sign' }}
        </option>
      </select>
    </div>
    <div v-if="paletteError" class="palette-error" role="alert">{{ paletteError }}</div>
    <div class="sign-grid" @mouseleave="hoveredPaletteSign = null">
      <button
        v-for="s in searchResults"
        :key="s.code"
        type="button"
        class="sign-btn"
        :class="{ selected: paletteState?.state.selected === s.code }"
        :title="signTooltip(s)"
        draggable="true"
        @mouseenter="hoveredPaletteSign = s"
        @click="choosePaletteSign(s.code)"
        @dragstart="startSignDrag($event, s.code)"
      >
        <span v-if="paletteGlyphSvgs[s.code]" class="sign-glyph-svg" aria-hidden="true" v-html="paletteGlyphSvgs[s.code]"></span>
        <span v-else class="sign-glyph">{{ s.unicode || s.code }}</span>
        <span class="sign-code">{{ s.code }}</span>
      </button>
    </div>
    <div class="palette-caption" :title="hoveredPaletteSign ? signTooltip(hoveredPaletteSign) : ''">
      {{ hoveredPaletteSign ? signTooltip(hoveredPaletteSign) : 'Click or drag a sign to insert' }}
    </div>
  </aside>
</template>

<script setup>
import { computed, onActivated, onMounted, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { t } from './i18n.js'

const props = defineProps({
  allSigns: { type: Array, default: () => [] },
  allSignCodes: { type: Array, default: () => [] },
  families: { type: Array, default: () => [] },
  glyphFolder: { type: String, default: '' },
  inTauri: { type: Boolean, default: false },
})

const emit = defineEmits(['close', 'insert-sign'])

const paletteSearchInput = ref(null)
const searchPattern = ref('')
const searchCount = ref(0)
const searchResults = ref([])
const paletteGlyphSvgs = ref({})
const selectedFamily = ref('A')
const hoveredPaletteSign = ref(null)
const paletteState = ref(null)
const familyOptions = ref([])
const paletteError = ref('')
const searchRequestId = ref(0)
let paletteQueue = Promise.resolve()

const paletteFamilies = computed(() => familyOptions.value.length
  ? familyOptions.value
  : props.families.map(([value, label]) => ({ value, label })))

const signsByCode = computed(() => new Map(
  props.allSigns.map(sign => {
    const normalized = normalizeSignEntry(sign)
    return [normalized.code, normalized]
  }),
))

const normalizeSignEntry = (sign) => ({
  ...sign,
  code: typeof sign?.code === 'string' ? sign.code : (sign?.code?.code || ''),
})

const familyButtonLabel = (family) => ({
  '*last': 'Recent',
  '*user': 'User',
  '*all': 'All',
  '*tallNarrow': 'Tall',
  '*lowBroad': 'Broad',
  '*lowNarrow': 'Narrow',
}[family.value] || family.value)

const signFamilyOf = (sign) => {
  if (sign?.family) return String(sign.family).toUpperCase()
  const match = String(sign?.code || '').match(/^(?:US[0-9]+)?(Aa|Ff|NL|NU|[A-Z])[0-9]/i)
  return match ? match[1].toUpperCase() : ''
}

const signTooltip = (sign) => {
  const parts = [sign.code]
  if (sign.unicode) parts.push(sign.unicode)
  const label = sign.name_en || sign.name_fr
  if (label && label !== sign.code) parts.push(`- ${label}`)
  if (Array.isArray(sign.values) && sign.values.length) parts.push(`[${sign.values.join(', ')}]`)
  return parts.join(' ')
}

const signsForFamily = (family) => {
  const f = (family || '').toUpperCase()
  const source = props.allSigns.length ? props.allSigns : props.allSignCodes.map(code => ({ code }))
  if (!f) return source
  return source.filter(s => signFamilyOf(s) === f)
}

const ensurePaletteGlyphSvgs = async (items) => {
  if (!props.inTauri || !Array.isArray(items) || items.length === 0) return
  const missing = []
  const seen = new Set()
  for (const item of items) {
    const code = (item?.code || '').trim()
    if (!code || seen.has(code)) continue
    if (Object.prototype.hasOwnProperty.call(paletteGlyphSvgs.value, code)) continue
    seen.add(code)
    missing.push(code)
  }
  if (missing.length === 0) return
  try {
    const rendered = await invoke('render_sign_glyphs_batch', {
      codes: missing,
      userDir: props.glyphFolder || null,
    })
    const updates = {}
    for (const code of missing) {
      updates[code] = rendered?.[code] || ''
    }
    paletteGlyphSvgs.value = { ...paletteGlyphSvgs.value, ...updates }
  } catch (error) {
    console.error('Unable to render palette glyph previews:', error)
    paletteError.value = `Unable to render palette glyph previews: ${error}`
  }
}

const updateDisplayedSigns = () => {
  const displayed = paletteState.value?.state.displayed || []
  searchCount.value = displayed.length
  const source = props.allSigns.length ? signsByCode.value : new Map(
    props.allSignCodes.map(code => [code, { code }]),
  )
  searchResults.value = displayed.slice(0, 120).map(code => source.get(code) || { code })
  ensurePaletteGlyphSvgs(searchResults.value)
}

const applyPaletteResponse = (response) => {
  const payload = typeof response === 'string' ? JSON.parse(response) : response
  if (!payload?.state || !Array.isArray(payload.familyOptions)) {
    throw new Error('Invalid palette response from Rust')
  }
  paletteState.value = payload
  familyOptions.value = payload.familyOptions
  if (payload.state.family) selectedFamily.value = payload.state.family
  updateDisplayedSigns()
  return payload
}

const runPaletteAction = async (action, value = null, options = {}) => {
  if (!props.inTauri) return null
  paletteError.value = ''
  const operation = paletteQueue.then(async () => {
    const response = await invoke('apply_palette_action', {
      action,
      value,
      enabled: options.enabled ?? null,
      offset: options.offset ?? null,
    })
    if (options.searchId !== undefined && options.searchId !== searchRequestId.value) return null
    return applyPaletteResponse(response)
  })
  paletteQueue = operation.then(() => undefined, () => undefined)
  try {
    return await operation
  } catch (error) {
    console.error(`Unable to ${action} in the sign palette:`, error)
    paletteError.value = `Unable to ${action} in the sign palette: ${error}`
    return null
  }
}

const selectCategory = (cat) => {
  selectedFamily.value = cat
  searchPattern.value = ''
  if (props.inTauri) {
    runPaletteAction('setFamily', cat)
    return
  }
  const list = signsForFamily(cat)
  searchResults.value = list.slice(0, 120)
  searchCount.value = list.length
  ensurePaletteGlyphSvgs(searchResults.value)
}

const choosePaletteSign = async (code) => {
  if (!props.inTauri) {
    emit('insert-sign', code)
    return
  }
  if (!await runPaletteAction('select', code)) return
  const response = await runPaletteAction('choose', code)
  if (response?.chosenCode) emit('insert-sign', response.chosenCode)
}

const startSignDrag = (event, code) => {
  if (!event.dataTransfer) return
  event.dataTransfer.setData('application/x-jsesh-sign-code', code)
  event.dataTransfer.setData('text/plain', code)
  event.dataTransfer.effectAllowed = 'copy'
}

const searchSigns = async () => {
  const rawPattern = (searchPattern.value || '').trim()
  const requestId = ++searchRequestId.value
  if (props.inTauri) {
    if (!rawPattern) {
      await runPaletteAction('setFamily', selectedFamily.value || 'A')
    } else {
      await runPaletteAction('search', rawPattern, { searchId: requestId })
    }
    return
  }
  const ptn = rawPattern.toLowerCase()
  if (!ptn) {
    selectCategory(selectedFamily.value)
    return
  }
  const source = props.allSigns.length ? props.allSigns : props.allSignCodes.map(code => ({ code }))
  const filtered = source.filter(s =>
    (s.code || '').toLowerCase().includes(ptn) ||
    (s.name_en || '').toLowerCase().includes(ptn) ||
    (s.name_fr || '').toLowerCase().includes(ptn) ||
    (Array.isArray(s.values) && s.values.some(v => v.toLowerCase().includes(ptn))) ||
    (Array.isArray(s.tags) && s.tags.some(t => t.toLowerCase().includes(ptn))) ||
    (s.description || '').toLowerCase().includes(ptn))
  searchCount.value = filtered.length
  searchResults.value = filtered.slice(0, 120)
  ensurePaletteGlyphSvgs(searchResults.value)
}

watch(
  () => props.glyphFolder,
  () => {
    paletteGlyphSvgs.value = {}
    if (searchResults.value.length) ensurePaletteGlyphSvgs(searchResults.value)
  },
)

watch(
  () => props.allSigns,
  () => {
    if (props.inTauri && paletteState.value) {
      updateDisplayedSigns()
      return
    }
    if (!searchPattern.value.trim()) {
      selectCategory(selectedFamily.value)
    } else {
      searchSigns()
    }
  },
)

onMounted(() => {
  selectCategory(selectedFamily.value)
})

onActivated(() => {
  if (searchResults.value.length) ensurePaletteGlyphSvgs(searchResults.value)
})

defineExpose({
  focusSearch: () => {
    paletteSearchInput.value?.focus()
    paletteSearchInput.value?.select?.()
  },
})
</script>
