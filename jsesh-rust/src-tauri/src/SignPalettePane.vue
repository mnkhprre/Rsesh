<template>
  <aside class="palette-pane">
    <div class="pane-title pane-title-row">
      <span>Hieroglyphic Palette <span class="pane-count">({{ searchCount || searchResults.length }})</span></span>
      <button type="button" class="pane-close" @click="$emit('close')" title="Hide Palette" aria-label="Hide Palette">×</button>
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
        v-for="cat in families"
        :key="cat[0]"
        type="button"
        class="family-btn"
        :class="{ active: selectedFamily === cat[0] }"
        @click="selectCategory(cat[0])"
        :title="cat[1]"
      >{{ cat[0] }}</button>
    </div>
    <div class="sign-grid" @mouseleave="hoveredPaletteSign = null">
      <button
        v-for="s in searchResults"
        :key="s.code"
        type="button"
        class="sign-btn"
        :title="signTooltip(s)"
        draggable="true"
        @mousedown.prevent
        @mouseenter="hoveredPaletteSign = s"
        @click="$emit('insert-sign', s.code)"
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
import { onActivated, onMounted, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'

const props = defineProps({
  allSigns: { type: Array, default: () => [] },
  allSignCodes: { type: Array, default: () => [] },
  families: { type: Array, default: () => [] },
  glyphFolder: { type: String, default: '' },
  inTauri: { type: Boolean, default: false },
})

defineEmits(['close', 'insert-sign'])

const paletteSearchInput = ref(null)
const searchPattern = ref('')
const searchCount = ref(0)
const searchResults = ref([])
const paletteGlyphSvgs = ref({})
const selectedFamily = ref('A')
const hoveredPaletteSign = ref(null)

const normalizeSignEntry = (sign) => ({
  ...sign,
  code: typeof sign?.code === 'string' ? sign.code : (sign?.code?.code || ''),
})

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
  }
}

const selectCategory = (cat) => {
  selectedFamily.value = cat
  searchPattern.value = ''
  const list = signsForFamily(cat)
  searchResults.value = list.slice(0, 120)
  searchCount.value = list.length
  ensurePaletteGlyphSvgs(searchResults.value)
}

const startSignDrag = (event, code) => {
  if (!event.dataTransfer) return
  event.dataTransfer.setData('application/x-jsesh-sign-code', code)
  event.dataTransfer.setData('text/plain', code)
  event.dataTransfer.effectAllowed = 'copy'
}

const searchSigns = async () => {
  const rawPattern = (searchPattern.value || '').trim()
  const ptn = rawPattern.toLowerCase()
  if (!ptn) {
    selectCategory(selectedFamily.value)
    return
  }
  try {
    const r = await invoke('search_signs', { pattern: rawPattern })
    const results = JSON.parse(r).map(normalizeSignEntry)
    searchCount.value = results.length
    searchResults.value = results.slice(0, 120)
    ensurePaletteGlyphSvgs(searchResults.value)
    return
  } catch {}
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
