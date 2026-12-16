<template>
  <div class="about-backdrop" @click.self="$emit('close')">
    <section
      class="preferences-dialog group-editor-modal"
      role="dialog"
      aria-modal="true"
      aria-labelledby="edit-group-modal-title"
      @keydown.esc.stop="$emit('close')"
    >
      <button class="about-close" aria-label="Close Edit Group" @click="$emit('close')">×</button>
      <h2 id="edit-group-modal-title">Edit Group</h2>
      <form class="preferences-content" @submit.prevent="submit">
        <div class="visual-group-layout">
          <div class="visual-canvas-col">
            <div class="visual-toolbar">
              <button type="button" class="tb" @click="addSignToVisualGroup">+ Add Sign</button>
              <button type="button" class="tb" @click="loadVisualGroupFromMdc(mdc)">Sync from MdC</button>
              <span class="muted">Drag signs on the 0–1000 quadrat grid</span>
            </div>
            <svg
              ref="visualGroupSvgRef"
              class="visual-group-svg"
              viewBox="-120 -120 1240 1240"
              @pointermove="onVisualCanvasPointerMove"
              @pointerup="stopVisualSignDrag"
              @pointercancel="stopVisualSignDrag"
            >
              <rect x="0" y="0" width="1000" height="1000" class="visual-quadrat-bg" />
              <line x1="250" y1="0" x2="250" y2="1000" class="visual-grid-line" />
              <line x1="500" y1="0" x2="500" y2="1000" class="visual-grid-line" />
              <line x1="750" y1="0" x2="750" y2="1000" class="visual-grid-line" />
              <line x1="0" y1="250" x2="1000" y2="250" class="visual-grid-line" />
              <line x1="0" y1="500" x2="1000" y2="500" class="visual-grid-line" />
              <line x1="0" y1="750" x2="1000" y2="750" class="visual-grid-line" />
              <g
                v-for="(sign, idx) in signs"
                :key="idx"
                class="visual-sign-item"
                :class="{
                  selected: idx === selectedIndex,
                  'is-red': hasSignModifier(sign, 'red'),
                  'is-gray': hasSignModifier(sign, 'i'),
                }"
                @pointerdown.stop="startVisualSignDrag($event, idx)"
              >
                <g :transform="visualSignTransform(sign)">
                  <template v-if="visualGlyphShapes[sign.code]?.paths?.length">
                    <path
                      v-for="(p, pIdx) in visualGlyphShapes[sign.code].paths"
                      :key="pIdx"
                      :d="p.d"
                      :fill-rule="p.fillRule"
                      class="visual-sign-path"
                    />
                  </template>
                  <rect
                    v-else
                    x="0"
                    y="0"
                    width="10"
                    height="16"
                    fill="rgba(49, 106, 197, 0.18)"
                    stroke="#316ac5"
                    stroke-width="0.6"
                  />
                </g>
                <rect
                  :x="sign.x - 16"
                  :y="sign.y - 16"
                  :width="visualSignBoxSize(sign).w + 32"
                  :height="visualSignBoxSize(sign).h + 32"
                  class="visual-sign-hitbox"
                />
              </g>
            </svg>
          </div>

          <div class="visual-inspector-col">
            <div v-if="selectedVisualSign" class="visual-inspector">
              <div class="pane-subtitle">Sign #{{ selectedIndex + 1 }} Properties</div>
              <div class="preferences-grid">
                <label>Code
                  <input v-model="selectedVisualSign.code" type="text" @input="onVisualSignEdited(true)" />
                </label>
                <label>Scale (%)
                  <input v-model.number="selectedVisualSign.scale_percent" type="number" min="10" max="500" step="5" @input="onVisualSignEdited(false)" />
                </label>
                <label>X (0–1000)
                  <input v-model.number="selectedVisualSign.x" type="number" min="-500" max="1500" step="10" @input="onVisualSignEdited(false)" />
                </label>
                <label>Y (0–1000)
                  <input v-model.number="selectedVisualSign.y" type="number" min="-500" max="1500" step="10" @input="onVisualSignEdited(false)" />
                </label>
                <label>Angle (°)
                  <input v-model.number="selectedVisualSign.angle" type="number" min="0" max="359" step="15" @input="onVisualSignEdited(false)" />
                </label>
                <label class="preferences-check visual-rev-check">
                  <input v-model="selectedVisualSign.reversed" type="checkbox" @change="onVisualSignEdited(false)" />
                  Reversed
                </label>
              </div>
              <div class="visual-sign-actions">
                <button type="button" class="tb" :disabled="selectedIndex <= 0" @click="moveVisualSign(-1)">Send Back</button>
                <button type="button" class="tb" :disabled="selectedIndex >= signs.length - 1" @click="moveVisualSign(1)">Bring Forward</button>
                <button type="button" class="tb" @click="removeSelectedVisualSign">Remove</button>
              </div>
            </div>
            <div v-else class="preferences-note">
              Click a sign on the canvas or add a sign to adjust coordinates.
            </div>

            <label>Group MdC
              <textarea
                ref="editGroupInputRef"
                v-model="mdc"
                class="mdc-textarea modal-mdc-input"
                rows="3"
                @keydown.ctrl.enter.prevent="submit"
                @keydown.meta.enter.prevent="submit"
              ></textarea>
            </label>
            <div class="modal-preview-box">
              <div v-if="previewSvg" class="svg-preview" v-html="previewSvg"></div>
              <span v-else class="preferences-note">Preview updates as you type…</span>
            </div>
          </div>
        </div>

        <p v-if="errorMsg" class="preferences-error" role="alert">{{ errorMsg }}</p>
        <div class="preferences-actions">
          <button type="button" class="tb" @click="$emit('close')">Cancel</button>
          <button type="submit" class="tb primary">Apply</button>
        </div>
      </form>
    </section>
  </div>
</template>

<script setup>
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'

const props = defineProps({
  initialMdc: { type: String, required: true },
  embeddedHeader: { type: String, default: '' },
  inTauri: { type: Boolean, default: false },
  submitError: { type: String, default: '' },
  renderMdcToSvg: { type: Function, required: true },
})

const emit = defineEmits(['close', 'apply'])

const mdc = ref(props.initialMdc)
const previewSvg = ref('')
const errorMsg = ref(props.submitError || '')
const signs = ref([])
const selectedIndex = ref(-1)

const editGroupInputRef = ref(null)
const visualGroupSvgRef = ref(null)
const visualGlyphShapes = ref({})
let visualDragState = null
let skipNextVisualParse = false
let previewTimer = null

const selectedVisualSign = computed(() => {
  const idx = selectedIndex.value
  const list = signs.value
  return idx >= 0 && idx < list.length ? list[idx] : null
})

watch(
  () => props.submitError,
  (val) => {
    if (val) errorMsg.value = val
  },
)

const refreshEditGroupPreview = async (mdcText) => {
  const clean = (mdcText || '').trim()
  if (!clean) {
    previewSvg.value = ''
    errorMsg.value = ''
    return
  }
  try {
    previewSvg.value = await props.renderMdcToSvg(props.embeddedHeader + clean, 36)
    errorMsg.value = ''
  } catch (error) {
    previewSvg.value = ''
    errorMsg.value = String(error?.message || error)
  }
}

const fetchVisualGlyphShape = async (code) => {
  const clean = (code || '').trim()
  if (!clean || !props.inTauri) return
  try {
    const svgText = await props.renderMdcToSvg(props.embeddedHeader + clean, 18)
    const doc = new DOMParser().parseFromString(svgText, 'image/svg+xml')
    const svgEl = doc.querySelector('svg')
    if (!svgEl) return
    const vb = (svgEl.getAttribute('viewBox') || '0 0 20 20').trim().split(/[\s,]+/).map(Number)
    const w = Math.max(1, (vb[2] || 20) - 2)
    const h = Math.max(1, (vb[3] || 20) - 2)
    const paths = Array.from(svgEl.querySelectorAll('path')).map(p => ({
      d: p.getAttribute('d') || '',
      fillRule: p.getAttribute('fill-rule') || 'nonzero',
    })).filter(p => p.d)
    visualGlyphShapes.value = {
      ...visualGlyphShapes.value,
      [clean]: { w, h, paths },
    }
  } catch {}
}

const hasSignModifier = (sign, name) =>
  Array.isArray(sign?.modifiers) && sign.modifiers.some(m => m?.name === name && m?.value == null)

const ensureVisualGlyphShapes = async (list) => {
  const codes = [...new Set((list || []).map(s => (s.code || '').trim()).filter(Boolean))]
  await Promise.all(codes.filter(c => !visualGlyphShapes.value[c]).map(fetchVisualGlyphShape))
}

const visualSignBoxSize = (sign) => {
  const shape = visualGlyphShapes.value[(sign?.code || '').trim()]
  const baseW = shape?.w || 12
  const baseH = shape?.h || 18
  const scale = ((Number(sign?.scale_percent) || 100) / 100) * (1000 / 18)
  return {
    w: Math.max(60, baseW * scale),
    h: Math.max(60, baseH * scale),
  }
}

const visualSignTransform = (sign) => {
  const clean = (sign?.code || '').trim()
  const shape = visualGlyphShapes.value[clean]
  const baseW = shape?.w || 12
  const baseH = shape?.h || 18
  const factor = ((Number(sign?.scale_percent) || 100) / 100) * (1000 / 18)
  const wCanvas = baseW * factor
  const hCanvas = baseH * factor
  const cx = wCanvas / 2
  const cy = hCanvas / 2
  const angle = (((Number(sign?.angle) || 0) % 360) + 360) % 360
  const ops = [`translate(${Number(sign?.x) || 0} ${Number(sign?.y) || 0})`]
  if (angle !== 0) ops.push(`rotate(${angle} ${cx} ${cy})`)
  if (sign?.reversed) ops.push(`translate(${wCanvas} 0) scale(-1 1)`)
  ops.push(`scale(${factor})`)
  return ops.join(' ')
}

const loadVisualGroupFromMdc = async (mdcText) => {
  const clean = (mdcText || '').trim()
  if (!clean || !props.inTauri) {
    signs.value = []
    selectedIndex.value = -1
    return
  }
  try {
    const parsed = await invoke('parse_group_for_visual_editor_command', { mdc: clean })
    const list = Array.isArray(parsed) ? parsed.map(s => ({ ...s })) : []
    signs.value = list
    selectedIndex.value = list.length > 0 ? 0 : -1
    await ensureVisualGlyphShapes(list)
  } catch (error) {
    errorMsg.value = String(error?.message || error)
  }
}

const syncMdcFromVisualSigns = async () => {
  if (!props.inTauri) return
  const cleaned = signs.value
    .filter(s => (s.code || '').trim())
    .map(s => ({
      code: s.code.trim(),
      x: Math.round(Number(s.x) || 0),
      y: Math.round(Number(s.y) || 0),
      scale_percent: Math.max(10, Math.min(500, Math.round(Number(s.scale_percent) || 100))),
      angle: (((Math.round(Number(s.angle) || 0)) % 360) + 360) % 360,
      reversed: !!s.reversed,
      is_grammar: !!s.is_grammar,
      ending_code: s.ending_code || 'NONE',
      modifiers: Array.isArray(s.modifiers) ? s.modifiers : [],
    }))
  if (cleaned.length === 0) return
  try {
    const serialized = await invoke('serialize_group_from_visual_editor_command', { signs: cleaned })
    skipNextVisualParse = true
    mdc.value = serialized
    refreshEditGroupPreview(serialized)
  } catch (error) {
    errorMsg.value = String(error?.message || error)
  }
}

const clientPointToQuadratCoords = (event) => {
  const svg = visualGroupSvgRef.value
  if (!svg) return { x: 0, y: 0 }
  const ctm = svg.getScreenCTM?.()
  if (ctm) {
    const pt = svg.createSVGPoint()
    pt.x = event.clientX
    pt.y = event.clientY
    const local = pt.matrixTransform(ctm.inverse())
    return { x: local.x, y: local.y }
  }
  const rect = svg.getBoundingClientRect()
  const scale = rect.width > 0 ? 1240 / rect.width : 1
  return {
    x: (event.clientX - rect.left) * scale - 120,
    y: (event.clientY - rect.top) * scale - 120,
  }
}

const startVisualSignDrag = (event, idx) => {
  selectedIndex.value = idx
  const sign = signs.value[idx]
  if (!sign) return
  const pt = clientPointToQuadratCoords(event)
  visualDragState = {
    idx,
    startPtX: pt.x,
    startPtY: pt.y,
    origX: Number(sign.x) || 0,
    origY: Number(sign.y) || 0,
  }
  event.currentTarget?.setPointerCapture?.(event.pointerId)
}

const onVisualCanvasPointerMove = (event) => {
  if (!visualDragState) return
  const sign = signs.value[visualDragState.idx]
  if (!sign) return
  const pt = clientPointToQuadratCoords(event)
  sign.x = Math.round(visualDragState.origX + (pt.x - visualDragState.startPtX))
  sign.y = Math.round(visualDragState.origY + (pt.y - visualDragState.startPtY))
  syncMdcFromVisualSigns()
}

const stopVisualSignDrag = () => {
  if (!visualDragState) return
  visualDragState = null
  syncMdcFromVisualSigns()
}

const onVisualSignEdited = async (codeChanged) => {
  const sign = selectedVisualSign.value
  if (codeChanged && sign?.code?.trim()) {
    await fetchVisualGlyphShape(sign.code.trim())
  }
  await syncMdcFromVisualSigns()
}

const addSignToVisualGroup = async () => {
  const newSign = {
    code: 'A1',
    x: 350,
    y: 250,
    scale_percent: 100,
    angle: 0,
    reversed: false,
    is_grammar: false,
    ending_code: 'NONE',
    modifiers: [],
  }
  signs.value.push(newSign)
  selectedIndex.value = signs.value.length - 1
  await fetchVisualGlyphShape(newSign.code)
  await syncMdcFromVisualSigns()
}

const moveVisualSign = async (delta) => {
  const idx = selectedIndex.value
  const list = signs.value
  const target = idx + delta
  if (idx < 0 || target < 0 || target >= list.length) return
  const [item] = list.splice(idx, 1)
  list.splice(target, 0, item)
  selectedIndex.value = target
  await syncMdcFromVisualSigns()
}

const removeSelectedVisualSign = async () => {
  const idx = selectedIndex.value
  const list = signs.value
  if (idx < 0 || idx >= list.length) return
  list.splice(idx, 1)
  selectedIndex.value = list.length > 0 ? Math.min(idx, list.length - 1) : -1
  await syncMdcFromVisualSigns()
}

watch(mdc, (val) => {
  if (skipNextVisualParse) {
    skipNextVisualParse = false
    return
  }
  if (previewTimer) clearTimeout(previewTimer)
  previewTimer = setTimeout(() => {
    refreshEditGroupPreview(val)
  }, 150)
})

const submit = () => {
  const edited = (mdc.value || '').trim()
  if (!edited) {
    errorMsg.value = 'Enter MdC text for the group.'
    return
  }
  emit('apply', edited)
}

onMounted(() => {
  refreshEditGroupPreview(props.initialMdc)
  loadVisualGroupFromMdc(props.initialMdc)
  nextTick(() => {
    editGroupInputRef.value?.focus()
    editGroupInputRef.value?.select?.()
  })
})

onUnmounted(() => {
  if (previewTimer) {
    clearTimeout(previewTimer)
    previewTimer = null
  }
})
</script>
