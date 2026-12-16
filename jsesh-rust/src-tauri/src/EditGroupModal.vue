<template>
  <div class="about-backdrop" @click.self="$emit('close')">
    <section
      class="preferences-dialog group-editor-modal"
      role="dialog"
      aria-modal="true"
      aria-labelledby="edit-group-modal-title"
      @keydown.esc.stop="$emit('close')"
    >
      <button class="about-close" :aria-label="t('menuChanges.close', 'Close')" @click="$emit('close')">×</button>
      <h2 id="edit-group-modal-title">{{ t('text.editGroup.text', 'Edit Group') }}</h2>
      <form class="preferences-content" @submit.prevent="submit">
        <div class="visual-group-layout">
          <div class="visual-canvas-col">
            <div class="visual-toolbar">
              <button type="button" class="tb" @click="addSignToVisualGroup">{{ t('chrome.groupEditor.add', '+ Add') }}</button>
              <button type="button" class="tb" :disabled="signs.length === 0" @click="selectPrevSign">{{ t('chrome.groupEditor.prev', 'Prev') }}</button>
              <button type="button" class="tb" :disabled="signs.length === 0" @click="selectNextSign">{{ t('chrome.groupEditor.next', 'Next') }}</button>
              <button type="button" class="tb" :disabled="!selectedVisualSign" @click="resetSelectedSign">{{ t('chrome.groupEditor.reset', 'Reset') }}</button>
              <button type="button" class="tb" @click="loadVisualGroupFromMdc(mdc)">{{ t('chrome.groupEditor.sync', 'Sync') }}</button>
            </div>
            <div class="visual-toolbar">
              <div class="visual-mode-group" role="group" :aria-label="t('chrome.groupEditor.toolGroupLabel', 'Group editor tool mode')">
                <button
                  type="button"
                  class="tb"
                  :class="{ primary: toolMode === 'move' }"
                  @click="toolMode = 'move'"
                >{{ t('chrome.groupEditor.move', 'Move') }}</button>
                <button
                  type="button"
                  class="tb"
                  :class="{ primary: toolMode === 'resize' }"
                  @click="toolMode = 'resize'"
                >{{ t('chrome.groupEditor.resize', 'Resize') }}</button>
                <button
                  type="button"
                  class="tb"
                  :class="{ primary: toolMode === 'rotate' }"
                  @click="toolMode = 'rotate'"
                >{{ t('chrome.groupEditor.rotate', 'Rotate') }}</button>
              </div>
              <span class="muted">{{ toolModeHint }}</span>
            </div>
            <svg
              ref="visualGroupSvgRef"
              class="visual-group-svg"
              viewBox="-120 -120 1240 1240"
              @pointerdown="onVisualCanvasPointerDown"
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
                  'mode-rotate': toolMode === 'rotate',
                }"
                @pointerdown.stop="startVisualSignDrag($event, idx)"
              >
                <g :transform="visualSignLayout(sign).transform">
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
                  :x="visualSignLayout(sign).x - 12"
                  :y="visualSignLayout(sign).y - 12"
                  :width="visualSignLayout(sign).w + 24"
                  :height="visualSignLayout(sign).h + 24"
                  class="visual-sign-hitbox"
                />
              </g>
              <g v-if="selectedSignBox && toolMode !== 'move'" class="visual-handles-layer">
                <rect
                  :x="selectedSignBox.x"
                  :y="selectedSignBox.y"
                  :width="selectedSignBox.w"
                  :height="selectedSignBox.h"
                  class="visual-selection-frame"
                />
                <template v-if="toolMode === 'resize'">
                  <rect
                    v-for="h in selectedSignHandles"
                    :key="h.id"
                    :x="h.x"
                    :y="h.y"
                    :width="h.size"
                    :height="h.size"
                    class="visual-handle"
                    :style="{ cursor: h.cursor }"
                    @pointerdown.stop="startVisualHandleDrag($event, h)"
                  />
                </template>
                <template v-else-if="toolMode === 'rotate'">
                  <circle
                    v-for="h in selectedSignHandles"
                    :key="h.id"
                    :cx="h.cx"
                    :cy="h.cy"
                    :r="h.size / 2"
                    class="visual-handle"
                    :style="{ cursor: h.cursor }"
                    @pointerdown.stop="startVisualHandleDrag($event, h)"
                  />
                </template>
              </g>
            </svg>
          </div>

          <div class="visual-inspector-col">
            <div v-if="selectedVisualSign" class="visual-inspector">
              <div class="pane-subtitle">{{ t('chrome.groupEditor.signProperties', 'Sign #{0} Properties', selectedIndex + 1) }}</div>
              <div class="preferences-grid">
                <label>{{ t('chrome.groupEditor.code', 'Code') }}
                  <input v-model="selectedVisualSign.code" type="text" @input="onVisualSignEdited(true)" />
                </label>
                <label>{{ t('chrome.groupEditor.scalePercent', 'Scale (%)') }}
                  <input v-model.number="selectedVisualSign.scale_percent" type="number" min="10" max="500" step="5" @input="onVisualSignEdited(false)" />
                </label>
                <label>X (0–1000)
                  <input v-model.number="selectedVisualSign.x" type="number" min="-500" max="1500" step="10" @input="onVisualSignEdited(false)" />
                </label>
                <label>Y (0–1000)
                  <input v-model.number="selectedVisualSign.y" type="number" min="-500" max="1500" step="10" @input="onVisualSignEdited(false)" />
                </label>
                <label>{{ t('sign.rotate.text', 'Angle') }} (°)
                  <input v-model.number="selectedVisualSign.angle" type="number" min="0" max="359" step="15" @input="onVisualSignEdited(false)" />
                </label>
                <label>{{ t('formatMenu.wordAndGrammar.text', 'Word Ending') }}
                  <select v-model="selectedVisualSign.ending_code" @change="onVisualSignEdited(false)">
                    <option value="NONE">{{ t('sign.setSignInsideWord.Name', 'None') }}</option>
                    <option value="WORD_END">{{ t('sign.setWordEnd.Name', 'Word End') }} (_)</option>
                    <option value="SENTENCE_END">{{ t('sign.setSentenceEnd.Name', 'Sentence End') }} (__)</option>
                  </select>
                </label>
              </div>
              <div class="visual-flags-row">
                <label class="preferences-check">
                  <input v-model="selectedVisualSign.reversed" type="checkbox" @change="onVisualSignEdited(false)" />
                  {{ t('sign.reverseSign.Name', 'Reversed') }}
                </label>
                <label class="preferences-check">
                  <input
                    type="checkbox"
                    :checked="hasSignModifier(selectedVisualSign, 'red')"
                    @change="toggleSelectedSignModifier('red', $event.target.checked)"
                  />
                  {{ t('chrome.groupEditor.redFlag', 'Red (\\red)') }}
                </label>
                <label class="preferences-check">
                  <input
                    type="checkbox"
                    :checked="hasSignModifier(selectedVisualSign, 'i')"
                    @change="toggleSelectedSignModifier('i', $event.target.checked)"
                  />
                  {{ t('chrome.groupEditor.grayFlag', 'Gray (\\i)') }}
                </label>
                <label class="preferences-check">
                  <input v-model="selectedVisualSign.is_grammar" type="checkbox" @change="onVisualSignEdited(false)" />
                  {{ t('sign.toggleGrammar.Name', 'Grammar') }} (=)
                </label>
              </div>
              <div class="visual-sign-actions">
                <button type="button" class="tb" :disabled="selectedIndex <= 0" @click="moveVisualSign(-1)">{{ t('chrome.groupEditor.sendBack', 'Send Back') }}</button>
                <button type="button" class="tb" :disabled="selectedIndex >= signs.length - 1" @click="moveVisualSign(1)">{{ t('chrome.groupEditor.bringForward', 'Bring Forward') }}</button>
                <button type="button" class="tb" @click="removeSelectedVisualSign">{{ t('JRemoveButtonCell.remove.label', 'Remove') }}</button>
              </div>
            </div>
            <div v-else class="preferences-note">
              {{ t('chrome.groupEditor.emptySelection', 'Click a sign on the canvas or add a sign to adjust coordinates.') }}
            </div>

            <label>{{ t('chrome.groupEditor.groupMdc', 'Group MdC') }}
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
              <span v-else class="preferences-note">{{ t('chrome.groupEditor.previewPending', 'Preview updates as you type…') }}</span>
            </div>
          </div>
        </div>

        <p v-if="errorMsg" class="preferences-error" role="alert">{{ errorMsg }}</p>
        <div class="preferences-actions">
          <button type="button" class="tb" @click="$emit('close')">{{ t('generic.cancel.text', 'Cancel') }}</button>
          <button type="submit" class="tb primary">{{ t('generic.apply.text', 'Apply') }}</button>
        </div>
      </form>
    </section>
  </div>
</template>

<script setup>
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import {
  buildSignHandles,
  computeResizePositionAndScale,
  computeRotationAngle,
  computeSignLayout,
} from './group-editor-geometry.mjs'
import { t } from './i18n.js'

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
const toolMode = ref('move')

const editGroupInputRef = ref(null)
const visualGroupSvgRef = ref(null)
const visualGlyphShapes = ref({})
let visualDragState = null
let skipNextVisualParse = false
let previewTimer = null
let syncSeq = 0

const toolModeHint = computed(() => {
  if (toolMode.value === 'resize') return t('chrome.groupEditor.hintResize', 'Drag square handles to resize')
  if (toolMode.value === 'rotate') return t('chrome.groupEditor.hintRotate', 'Drag sign or circle handles to rotate')
  return t('chrome.groupEditor.hintMove', 'Drag signs on the 0–1000 grid')
})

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

const parseSvgScale = (svgEl) => {
  const useEl = svgEl.querySelector('use')
  let cur = useEl?.parentElement
  let sx = 1
  while (cur && cur !== svgEl) {
    const tf = cur.getAttribute('transform') || ''
    const m = tf.match(/scale\(\s*([+-]?\d*\.?\d+)/)
    if (m) {
      const parsed = Number(m[1])
      if (Number.isFinite(parsed) && parsed > 0) sx *= parsed
    }
    cur = cur.parentElement
  }
  return sx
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
    const svgScale = parseSvgScale(svgEl)
    const paths = Array.from(svgEl.querySelectorAll('path')).map(p => ({
      d: p.getAttribute('d') || '',
      fillRule: p.getAttribute('fill-rule') || 'nonzero',
    })).filter(p => p.d)
    visualGlyphShapes.value = {
      ...visualGlyphShapes.value,
      [clean]: { w, h, svgScale, paths },
    }
  } catch {}
}

const hasSignModifier = (sign, name) =>
  Array.isArray(sign?.modifiers) && sign.modifiers.some(m => m?.name === name && m?.value == null)

const toggleSelectedSignModifier = async (name, enabled) => {
  const sign = selectedVisualSign.value
  if (!sign) return
  const existing = Array.isArray(sign.modifiers) ? sign.modifiers : []
  const filtered = existing.filter(m => !(m?.name === name && m?.value == null))
  if (enabled) filtered.push({ name, value: null })
  sign.modifiers = filtered
  await syncMdcFromVisualSigns()
}

const ensureVisualGlyphShapes = async (list) => {
  const codes = [...new Set((list || []).map(s => (s.code || '').trim()).filter(Boolean))]
  await Promise.all(codes.filter(c => !visualGlyphShapes.value[c]).map(fetchVisualGlyphShape))
}

const visualSignLayout = (sign) => {
  const shape = visualGlyphShapes.value[(sign?.code || '').trim()]
  return computeSignLayout(sign, shape)
}

const selectedSignBox = computed(() => {
  const sign = selectedVisualSign.value
  return sign ? visualSignLayout(sign) : null
})

const selectedSignHandles = computed(() => {
  if (!selectedSignBox.value || toolMode.value === 'move') return []
  return buildSignHandles(selectedSignBox.value, 26, toolMode.value)
})

const loadVisualGroupFromMdc = async (mdcText, preserveSelection = false) => {
  const clean = (mdcText || '').trim()
  if (!clean || !props.inTauri) {
    signs.value = []
    selectedIndex.value = -1
    return
  }
  try {
    const parsed = await invoke('parse_group_for_visual_editor_command', { mdc: clean })
    const list = Array.isArray(parsed) ? parsed.map(s => ({ ...s })) : []
    const prevIdx = selectedIndex.value
    signs.value = list
    if (list.length === 0) {
      selectedIndex.value = -1
    } else if (preserveSelection && prevIdx >= 0 && prevIdx < list.length) {
      selectedIndex.value = prevIdx
    } else {
      selectedIndex.value = 0
    }
    await ensureVisualGlyphShapes(list)
  } catch (error) {
    if (!preserveSelection) {
      errorMsg.value = String(error?.message || error)
    }
  }
}

const syncMdcFromVisualSigns = async (refreshPreview = true) => {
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
  const seq = ++syncSeq
  try {
    const serialized = await invoke('serialize_group_from_visual_editor_command', { signs: cleaned })
    if (seq !== syncSeq) return
    if (mdc.value !== serialized) {
      skipNextVisualParse = true
      mdc.value = serialized
    }
    if (refreshPreview) refreshEditGroupPreview(serialized)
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

const onVisualCanvasPointerDown = (event) => {
  if (event.target === visualGroupSvgRef.value || event.target?.classList?.contains('visual-quadrat-bg')) {
    selectedIndex.value = -1
  }
}

const startVisualSignDrag = (event, idx) => {
  selectedIndex.value = idx
  const sign = signs.value[idx]
  if (!sign) return
  const pt = clientPointToQuadratCoords(event)
  if (toolMode.value === 'rotate') {
    const box = visualSignLayout(sign)
    visualDragState = {
      kind: 'rotate',
      idx,
      center: { x: box.x + box.w / 2, y: box.y + box.h / 2 },
      origPt: pt,
      origAngle: Number(sign.angle) || 0,
    }
  } else {
    visualDragState = {
      kind: 'move',
      idx,
      startPtX: pt.x,
      startPtY: pt.y,
      origX: Number(sign.x) || 0,
      origY: Number(sign.y) || 0,
    }
  }
  event.currentTarget?.setPointerCapture?.(event.pointerId)
}

const startVisualHandleDrag = (event, handle) => {
  const idx = selectedIndex.value
  const sign = signs.value[idx]
  const box = selectedSignBox.value
  if (!sign || !box) return
  const pt = clientPointToQuadratCoords(event)
  const center = { x: box.x + box.w / 2, y: box.y + box.h / 2 }
  if (toolMode.value === 'resize') {
    visualDragState = {
      kind: 'resize',
      idx,
      center,
      origHandlePt: { x: handle.cx, y: handle.cy },
      origX: Number(sign.x) || 0,
      origY: Number(sign.y) || 0,
      origScale: Number(sign.scale_percent) || 100,
    }
  } else if (toolMode.value === 'rotate') {
    visualDragState = {
      kind: 'rotate',
      idx,
      center,
      origPt: pt,
      origAngle: Number(sign.angle) || 0,
    }
  }
  event.currentTarget?.setPointerCapture?.(event.pointerId)
}

const onVisualCanvasPointerMove = (event) => {
  if (!visualDragState) return
  const sign = signs.value[visualDragState.idx]
  if (!sign) return
  const pt = clientPointToQuadratCoords(event)
  if (visualDragState.kind === 'move') {
    sign.x = Math.round(visualDragState.origX + (pt.x - visualDragState.startPtX))
    sign.y = Math.round(visualDragState.origY + (pt.y - visualDragState.startPtY))
  } else if (visualDragState.kind === 'resize') {
    const next = computeResizePositionAndScale({
      center: visualDragState.center,
      origHandlePt: visualDragState.origHandlePt,
      currentPt: pt,
      origX: visualDragState.origX,
      origY: visualDragState.origY,
      origScale: visualDragState.origScale,
    })
    if (!next) return
    sign.x = next.x
    sign.y = next.y
    sign.scale_percent = next.scale_percent
  } else if (visualDragState.kind === 'rotate') {
    const nextAngle = computeRotationAngle({
      center: visualDragState.center,
      origPt: visualDragState.origPt,
      currentPt: pt,
      origAngle: visualDragState.origAngle,
    })
    if (nextAngle == null) return
    sign.angle = nextAngle
  }
  syncMdcFromVisualSigns(false)
}

const stopVisualSignDrag = () => {
  if (!visualDragState) return
  visualDragState = null
  syncMdcFromVisualSigns(true)
}

const onVisualSignEdited = async (codeChanged) => {
  const sign = selectedVisualSign.value
  if (codeChanged && sign?.code?.trim()) {
    await fetchVisualGlyphShape(sign.code.trim())
  }
  await syncMdcFromVisualSigns(true)
}

const selectPrevSign = () => {
  const len = signs.value.length
  if (len === 0) return
  selectedIndex.value = selectedIndex.value <= 0 ? len - 1 : selectedIndex.value - 1
}

const selectNextSign = () => {
  const len = signs.value.length
  if (len === 0) return
  selectedIndex.value = selectedIndex.value < 0 ? 0 : (selectedIndex.value + 1) % len
}

const resetSelectedSign = async () => {
  const sign = selectedVisualSign.value
  if (!sign) return
  sign.x = 0
  sign.y = 0
  sign.scale_percent = 100
  sign.angle = 0
  sign.reversed = false
  await syncMdcFromVisualSigns(true)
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
  await syncMdcFromVisualSigns(true)
}

const moveVisualSign = async (delta) => {
  const idx = selectedIndex.value
  const list = signs.value
  const target = idx + delta
  if (idx < 0 || target < 0 || target >= list.length) return
  const [item] = list.splice(idx, 1)
  list.splice(target, 0, item)
  selectedIndex.value = target
  await syncMdcFromVisualSigns(true)
}

const removeSelectedVisualSign = async () => {
  const idx = selectedIndex.value
  const list = signs.value
  if (idx < 0 || idx >= list.length) return
  list.splice(idx, 1)
  selectedIndex.value = list.length > 0 ? Math.min(idx, list.length - 1) : -1
  await syncMdcFromVisualSigns(true)
}

watch(mdc, (val) => {
  if (skipNextVisualParse) {
    skipNextVisualParse = false
    return
  }
  if (previewTimer) clearTimeout(previewTimer)
  previewTimer = setTimeout(() => {
    refreshEditGroupPreview(val)
    loadVisualGroupFromMdc(val, true)
  }, 180)
})

const submit = () => {
  const edited = (mdc.value || '').trim()
  if (!edited) {
    errorMsg.value = t('chrome.groupEditor.errEmptyMdc', 'Enter MdC text for the group.')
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
