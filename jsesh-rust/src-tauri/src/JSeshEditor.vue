<template>
  <div
    ref="surfaceRef"
    class="surface"
    tabindex="0"
    role="textbox"
    aria-multiline="true"
    aria-label="Hieroglyphic text"
    @keydown="onKeyDown"
    @mousedown="onMouseDown"
    @scroll="onScroll"
    @dragover="onDragOver"
    @drop="onDrop"
  >
    <div ref="canvasWrapRef" class="canvas-wrap">
      <div class="svg-host" v-html="svgHtml"></div>
      <div
        v-for="(box, idx) in selectionBoxes"
        :key="idx"
        class="selection-box"
        :style="{
          left: box.x + 'px',
          top: box.y + 'px',
          width: box.width + 'px',
          height: box.height + 'px',
        }"
      ></div>
      <div
        v-for="(box, idx) in caretBoxes"
        :key="`caret-${idx}`"
        :ref="(el) => setCaretRef(el, idx)"
        class="caret"
        :style="{
          left: box.x + 'px',
          top: box.y + 'px',
          width: box.width + 'px',
          height: box.height + 'px',
        }"
      ></div>
    </div>
    <CaretShadingPopup
      :visible="shadingPopup.visible"
      :anchor-rect="shadingPopup.anchorRect"
      @select-mask="onShadingSelectMask"
      @shade-zone="onShadingShadeZone"
      @close="closeShadingPopup"
    />
    <ChoiceGridPopup
      :visible="choicePopup.visible"
      :kind="choicePopup.kind"
      :anchor-rect="choicePopup.anchorRect"
      :items="choicePopup.items"
      :all-choices="choicePopup.allChoices"
      :selected-index="choicePopup.selectedIndex"
      :selected-direction="choicePopup.selectedDirection"
      :dw="choicePopup.dw"
      :dh="choicePopup.dh"
      :uses-dw="choicePopup.usesDw"
      :uses-dh="choicePopup.usesDh"
      @preview-index="onChoicePreviewIndex"
      @commit="onChoiceCommit"
      @cancel="onChoiceCancel"
      @blur-close="onChoiceBlurClose"
      @select-direction="onSelectInsertionDirection"
      @change-enlargement="onChangeInsertionEnlargement"
    />
  </div>
</template>

<script setup>
import { nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import CaretShadingPopup from './CaretShadingPopup.vue'
import ChoiceGridPopup from './ChoiceGridPopup.vue'

const props = defineProps({
  cadratHeight: { type: Number, default: 45 },
  showKerningMarks: { type: Boolean, default: false },
  showTabs: { type: Boolean, default: false },
  showLineBreaks: { type: Boolean, default: false },
  showZoneLimits: { type: Boolean, default: false },
  showPageLimits: { type: Boolean, default: false },
  arrowPolicy: { type: String, default: 'LOGICAL_FIXED' },
  arrowDirection: { type: String, default: 'LEFT_TO_RIGHT' },
  arrowOrientation: { type: String, default: 'HORIZONTAL' },
  glyphFolder: { type: String, default: '' },
  fontPreferences: { type: Object, default: null },
})

const emit = defineEmits(['jsesh-change', 'justified-change', 'wrap-to-window-width-change'])

const isTauri = () => !!window.__TAURI_INTERNALS__

const surfaceRef = ref(null)
const canvasWrapRef = ref(null)
const caretRef = ref(null)

const svgHtml = ref('')
const caretBox = ref({ x: 6, y: 6, width: 2, height: props.cadratHeight || 45 })
const caretBoxes = ref([caretBox.value])
const setCaretRef = (el, idx) => {
  if (idx === caretBoxes.value.length - 1) {
    caretRef.value = el
  }
}
const selectionBoxes = ref([])
const isRightToLeft = ref(false)
const isVertical = ref(false)
const isJustified = ref(false)
const isWrapToWindowWidth = ref(false)
const shadingPopup = ref({
  visible: false,
  anchorRect: { left: 0, top: 0, right: 0, bottom: 0 },
})
const choicePopup = ref({
  visible: false,
  kind: 'possibilities',
  anchorRect: { left: 0, top: 0, right: 0, bottom: 0 },
  items: [],
  allChoices: [],
  selectedIndex: 0,
  originalIndex: 0,
  dw: 0,
  dh: 0,
  usesDw: false,
  usesDh: false,
  selectedDirection: '',
})
const state = ref({
  mdc: '',
  code: '',
  separator: ' ',
  inputMode: 'HIEROGLYPHS',
  caret: 0,
  length: 0,
  selection: 0,
  selectionStart: 0,
  selectionEnd: 0,
  error: undefined,
  canUndo: false,
  canRedo: false,
  caretPath: [0],
  innerCursor: false,
  inZone: false,
  inCartouche: false,
  cartoucheFill: 'NONE',
  hasSignAtCaret: false,
  lineMdc: '',
  lineAlignment: 'START',
  caretRightToLeft: false,
  caretVertical: false,
  signIdsNumbered: false,
  maxSignId: 0,
  philologyIsSign: true,
})

let queue = Promise.resolve()

const enqueue = (task) => {
  const next = queue.then(task, task)
  queue = next.catch(() => {})
  return next
}

const measureSurfaceInnerWidth = () => {
  const el = surfaceRef.value
  if (!el) return 0
  const cs = window.getComputedStyle(el)
  const padLeft = parseFloat(cs.paddingLeft) || 0
  const padRight = parseFloat(cs.paddingRight) || 0
  return Math.max(0, Math.floor(el.clientWidth - padLeft - padRight))
}

const applySnapshot = (snapshot, { silent = false } = {}) => {
  if (!snapshot) return
  state.value = { ...snapshot.state }
  isRightToLeft.value = !!snapshot.isRightToLeft
  isVertical.value = !!snapshot.isVertical
  const nextJustified = !!snapshot.justified
  const justifiedChanged = nextJustified !== isJustified.value
  isJustified.value = nextJustified
  const nextWrap = !!snapshot.wrapToWindowWidth
  const wrapChanged = nextWrap !== isWrapToWindowWidth.value
  isWrapToWindowWidth.value = nextWrap
  if (typeof snapshot.svg === 'string') {
    svgHtml.value = snapshot.svg
  }
  if (snapshot.caretArea) {
    caretBox.value = snapshot.caretArea
  }
  caretBoxes.value =
    Array.isArray(snapshot.caretBoxes) && snapshot.caretBoxes.length > 0
      ? snapshot.caretBoxes
      : [caretBox.value]
  selectionBoxes.value = Array.isArray(snapshot.selectionBoxes) ? snapshot.selectionBoxes : []
  if (!silent) {
    emit('jsesh-change', state.value)
  }
  if (!silent || justifiedChanged) {
    emit('justified-change', isJustified.value)
  }
  if (!silent || wrapChanged) {
    emit('wrap-to-window-width-change', isWrapToWindowWidth.value)
  }
  nextTick(() => {
    caretRef.value?.scrollIntoView?.({ block: 'nearest', inline: 'nearest' })
  })
}

const renderNow = () => {
  if (!isTauri()) return Promise.resolve(null)
  return enqueue(async () => {
    const snapshot = await invoke('editor_render', {
      cadratHeight: props.cadratHeight || 45,
      showKerningMarks: !!props.showKerningMarks,
      showTabs: !!props.showTabs,
      showLineBreaks: !!props.showLineBreaks,
      showZoneLimits: !!props.showZoneLimits,
      showPageLimits: !!props.showPageLimits,
      viewportWidth: measureSurfaceInnerWidth(),
    })
    applySnapshot(snapshot, { silent: true })
    return snapshot
  })
}

// The back end draws only the part of a large text around what the editor
// shows; it is told where the editor is scrolled to, and sends the drawing of
// another part when the user scrolls out of the one drawn.
const sendViewport = () => {
  const el = surfaceRef.value
  if (!isTauri() || !el) return Promise.resolve(null)
  const viewport = {
    x: el.scrollLeft,
    y: el.scrollTop,
    width: el.clientWidth,
    height: el.clientHeight,
  }
  return enqueue(async () => {
    const svg = await invoke('editor_set_viewport', viewport)
    if (typeof svg === 'string') {
      svgHtml.value = svg
    }
    return svg
  })
}

// A timer, not requestAnimationFrame: the web view does not run animation
// frames while its window is in the background.
let viewportTimer = 0
const onScroll = () => {
  if (viewportTimer) return
  viewportTimer = setTimeout(() => {
    viewportTimer = 0
    sendViewport()
  }, 30)
}

const isWordMoveArrow = (e) =>
  ((e.ctrlKey && !e.altKey) || (e.altKey && !e.ctrlKey)) &&
  !e.metaKey &&
  (e.key === 'ArrowLeft' || e.key === 'ArrowRight')

const willSessionHandleKey = (e) => {
  if (isWordMoveArrow(e)) {
    return true
  }
  if (e.ctrlKey || e.metaKey) {
    const lower = e.key.toLowerCase()
    if (lower === 'z') return !e.altKey
    if (lower === 'y' || lower === 'a') return !e.shiftKey && !e.altKey
    return false
  }
  if (
    [
      'ArrowRight',
      'ArrowLeft',
      'ArrowDown',
      'ArrowUp',
      'Home',
      'End',
      'Backspace',
      'Delete',
      'Escape',
      'Enter',
      ' ',
      '-',
      ':',
      '*',
      '&',
      '!',
    ].includes(e.key)
  ) {
    return true
  }
  return [...e.key].length === 1 && !e.altKey
}

const getCaretAnchorRect = () => {
  const rect = caretRef.value?.getBoundingClientRect?.()
  if (rect && (rect.width > 0 || rect.height > 0)) {
    return {
      left: rect.left,
      top: rect.top,
      right: rect.right,
      bottom: rect.bottom,
    }
  }
  const fallback = surfaceRef.value?.getBoundingClientRect?.()
  return {
    left: fallback?.left ?? 24,
    top: fallback?.top ?? 24,
    right: fallback?.left ?? 24,
    bottom: (fallback?.top ?? 24) + 24,
  }
}

const closePopups = () => {
  shadingPopup.value.visible = false
  choicePopup.value.visible = false
}

const openCaretShadingPopup = async () => {
  if (!isTauri()) return
  closePopups()
  await nextTick()
  shadingPopup.value = {
    visible: true,
    anchorRect: getCaretAnchorRect(),
  }
}

const closeShadingPopup = () => {
  shadingPopup.value.visible = false
  focus()
}

const onShadingSelectMask = async (mask) => {
  shadingPopup.value.visible = false
  await mutate('applyShadingMask', mask)
  focus()
}

const onShadingShadeZone = async (shaded) => {
  shadingPopup.value.visible = false
  await mutate('shadeZone', !!shaded)
  focus()
}

const buildInsertionItems = (choices) =>
  (Array.isArray(choices) ? choices : []).map((choice, idx) => ({
    key: `${choice.direction}-${choice.target}-${idx}`,
    label: `${choice.direction} ${choice.scalePercent}%`,
    svg: choice.svg || '',
    fits: !!choice.fits,
    choice,
  }))

const applyInsertionPopupResponse = async (res, { setOriginal = false } = {}) => {
  if (res?.snapshot) applySnapshot(res.snapshot)
  const choices = Array.isArray(res?.choices) ? res.choices : []
  const selectedIndex = Number.isInteger(res?.selectedIndex) ? res.selectedIndex : 0
  const selected = choices[selectedIndex] || null
  await nextTick()
  choicePopup.value = {
    visible: choices.length > 0,
    kind: 'insertion',
    anchorRect: getCaretAnchorRect(),
    items: buildInsertionItems(choices),
    allChoices: choices,
    selectedIndex,
    originalIndex: setOriginal ? selectedIndex : choicePopup.value.originalIndex,
    dw: Number.isFinite(res?.dw) ? res.dw : 0,
    dh: Number.isFinite(res?.dh) ? res.dh : 0,
    usesDw: !!selected?.usesDw,
    usesDh: !!selected?.usesDh,
    selectedDirection: selected?.direction || '',
  }
}

const preparePossibilities = () => {
  if (!isTauri()) return Promise.resolve({ ready: false })
  closePopups()
  return enqueue(async () => {
    const res = await invoke('editor_prepare_possibilities')
    if (res?.snapshot) applySnapshot(res.snapshot)
    if (!res?.ready || !Array.isArray(res.candidates) || res.candidates.length === 0) {
      return { ready: false }
    }
    const svgMap = await invoke('render_mdc_batch_to_svg', {
      mdcs: res.candidates,
      cadratHeight: props.cadratHeight || 45,
    })
    await nextTick()
    const idx = Number.isInteger(res.selectedIndex) ? res.selectedIndex : 0
    choicePopup.value = {
      visible: true,
      kind: 'possibilities',
      anchorRect: getCaretAnchorRect(),
      items: res.candidates.map((mdc) => ({
        key: mdc,
        label: mdc,
        svg: svgMap?.[mdc] || '',
        fits: true,
      })),
      allChoices: [],
      selectedIndex: idx,
      originalIndex: idx,
      dw: 0,
      dh: 0,
      usesDw: false,
      usesDh: false,
      selectedDirection: '',
    }
    return { ready: true, count: res.candidates.length }
  })
}

const groupAsInsertion = () => {
  if (!isTauri()) return Promise.resolve({ mode: 'noop', applied: false, message: '', snapshot: null })
  closePopups()
  return enqueue(async () => {
    const res = await invoke('editor_prepare_or_group_insertion')
    if (res?.mode === 'popup') {
      await applyInsertionPopupResponse(res, { setOriginal: true })
      return res
    }
    if (res?.snapshot) applySnapshot(res.snapshot)
    return res
  })
}

const onChoicePreviewIndex = (idx) => {
  if (!isTauri() || !choicePopup.value.visible) return
  const kind = choicePopup.value.kind
  choicePopup.value.selectedIndex = idx
  if (kind === 'insertion') {
    const selected = choicePopup.value.allChoices[idx]
    if (selected) {
      choicePopup.value.selectedDirection = selected.direction || ''
      choicePopup.value.usesDw = !!selected.usesDw
      choicePopup.value.usesDh = !!selected.usesDh
    }
  }
  enqueue(async () => {
    if (kind === 'possibilities') {
      const snap = await invoke('editor_select_possibility', { index: idx })
      if (snap) applySnapshot(snap)
    } else if (kind === 'insertion') {
      const res = await invoke('editor_select_insertion', { index: idx })
      if (res?.mode === 'popup') {
        await applyInsertionPopupResponse(res)
      } else if (res?.snapshot) {
        applySnapshot(res.snapshot)
      }
    }
  })
}

const onChoiceCommit = () => {
  choicePopup.value.visible = false
  focus()
}

const onChoiceCancel = () => {
  const kind = choicePopup.value.kind
  const orig = choicePopup.value.originalIndex
  choicePopup.value.visible = false
  if (isTauri()) {
    enqueue(async () => {
      if (kind === 'possibilities') {
        const snap = await invoke('editor_select_possibility', { index: orig })
        if (snap) applySnapshot(snap)
      } else if (kind === 'insertion') {
        const snap = await invoke('editor_cancel_insertion')
        if (snap) applySnapshot(snap)
      }
    })
  }
  focus()
}

const onChoiceBlurClose = () => {
  choicePopup.value.visible = false
}

const onSelectInsertionDirection = (direction) => {
  if (!isTauri() || !choicePopup.value.visible || choicePopup.value.kind !== 'insertion') return
  enqueue(async () => {
    const res = await invoke('editor_select_insertion_direction', { direction })
    if (res?.mode === 'popup') {
      await applyInsertionPopupResponse(res)
    }
  })
}

const onChangeInsertionEnlargement = ({ deltaDw = 0, deltaDh = 0 }) => {
  if (!isTauri() || !choicePopup.value.visible || choicePopup.value.kind !== 'insertion') return
  enqueue(async () => {
    const res = await invoke('editor_change_insertion_enlargement', { deltaDw, deltaDh })
    if (res?.mode === 'popup') {
      await applyInsertionPopupResponse(res)
    }
  })
}

const onKeyDown = (e) => {
  if (!isTauri()) return
  if (shadingPopup.value.visible || choicePopup.value.visible) return
  if (
    e.key === ' ' &&
    e.shiftKey &&
    !e.ctrlKey &&
    !e.metaKey &&
    !e.altKey &&
    state.value.inputMode === 'HIEROGLYPHS'
  ) {
    e.preventDefault()
    e.stopPropagation()
    preparePossibilities()
    return
  }
  if (
    e.key === '#' &&
    !e.ctrlKey &&
    !e.metaKey &&
    !e.altKey &&
    state.value.inputMode === 'HIEROGLYPHS'
  ) {
    e.preventDefault()
    e.stopPropagation()
    openCaretShadingPopup()
    return
  }
  if (!willSessionHandleKey(e)) return
  e.preventDefault()
  if (
    isWordMoveArrow(e) ||
    ((e.ctrlKey || e.metaKey) && ['z', 'y'].includes(e.key.toLowerCase()))
  ) {
    e.stopPropagation()
  }
  const keyInput = {
    key: e.key,
    ctrlKey: e.ctrlKey,
    metaKey: e.metaKey,
    shiftKey: e.shiftKey,
    altKey: e.altKey,
  }
  enqueue(async () => {
    const res = await invoke('editor_handle_key', { keyInput })
    if (res?.snapshot) {
      applySnapshot(res.snapshot)
    }
  })
}

let dragSession = null

const stopDragSelection = () => {
  if (!dragSession) return
  window.removeEventListener('mousemove', onWindowMouseMove)
  window.removeEventListener('mouseup', onWindowMouseUp)
  dragSession = null
}

const flushDragMove = () => {
  if (!dragSession || dragSession.inFlight) return
  const next = dragSession.pendingCoords
  if (!next) return
  dragSession.pendingCoords = null
  dragSession.inFlight = true
  enqueue(async () => {
    try {
      const snapshot = await invoke('editor_mouse_down', {
        x: next.x,
        y: next.y,
        extend: true,
      })
      applySnapshot(snapshot)
    } finally {
      if (dragSession) {
        dragSession.inFlight = false
        if (dragSession.pendingCoords) flushDragMove()
      }
    }
  })
}

const onWindowMouseMove = (e) => {
  if (!dragSession || !isTauri()) return
  if (!dragSession.dragged) {
    if (Math.hypot(e.clientX - dragSession.startX, e.clientY - dragSession.startY) < 3) return
    dragSession.dragged = true
  }
  const box = canvasWrapRef.value?.getBoundingClientRect() || surfaceRef.value?.getBoundingClientRect()
  if (!box) return
  dragSession.pendingCoords = {
    x: e.clientX - box.left,
    y: e.clientY - box.top,
  }
  flushDragMove()
}

const onWindowMouseUp = () => {
  stopDragSelection()
}

const onMouseDown = (e) => {
  closePopups()
  if (e.button !== 0) return
  e.preventDefault()
  surfaceRef.value?.focus()
  if (!isTauri()) return
  const box = canvasWrapRef.value?.getBoundingClientRect() || surfaceRef.value?.getBoundingClientRect()
  if (!box) return
  const x = e.clientX - box.left
  const y = e.clientY - box.top
  if (!e.shiftKey && e.detail === 3) {
    stopDragSelection()
    enqueue(async () => {
      await invoke('editor_mouse_down', { x, y, extend: false })
      const res = await invoke('editor_command', { command: 'selectCurrentLine' })
      if (res?.snapshot) {
        applySnapshot(res.snapshot)
      }
    })
    return
  }
  const extend = !!e.shiftKey
  enqueue(async () => {
    const snapshot = await invoke('editor_mouse_down', { x, y, extend })
    applySnapshot(snapshot)
  })
  stopDragSelection()
  dragSession = {
    startX: e.clientX,
    startY: e.clientY,
    dragged: false,
    inFlight: false,
    pendingCoords: null,
  }
  window.addEventListener('mousemove', onWindowMouseMove)
  window.addEventListener('mouseup', onWindowMouseUp)
}

const onDragOver = (e) => {
  if (e.dataTransfer?.types?.includes('application/x-jsesh-sign-code')) {
    e.preventDefault()
    if (e.dataTransfer) e.dataTransfer.dropEffect = 'copy'
  }
}

const onDrop = (e) => {
  const code = e.dataTransfer?.getData('application/x-jsesh-sign-code')
  if (!code) return
  e.preventDefault()
  e.stopPropagation()
  insertSign(code)
  focus()
}

const focus = () => {
  surfaceRef.value?.focus()
}

const prepareContextMenu = (clientX, clientY) => {
  closePopups()
  surfaceRef.value?.focus()
  if (!isTauri()) return Promise.resolve(null)
  const box = canvasWrapRef.value?.getBoundingClientRect() || surfaceRef.value?.getBoundingClientRect()
  if (!box) return Promise.resolve(null)
  const x = clientX - box.left
  const y = clientY - box.top
  return enqueue(async () => {
    const snapshot = await invoke('editor_context_menu', { x, y })
    applySnapshot(snapshot)
    return snapshot
  })
}

const setMdc = (
  mdc,
  {
    undoable = false,
    header = null,
    clearHeader = false,
    dialect = null,
    philologyIsSign = null,
    recoverOnError = null,
  } = {},
) => {
  if (!isTauri()) return Promise.resolve({ parsedOk: false, snapshot: null })
  return enqueue(async () => {
    const res = await invoke('editor_set_mdc', {
      mdc: mdc ?? '',
      undoable: !!undoable,
      header,
      clearHeader,
      dialect,
      philologyIsSign,
      recoverOnError,
    })
    applySnapshot(res?.snapshot, { silent: true })
    return res
  })
}

const setOptions = (options = {}) => {
  if (!isTauri()) return Promise.resolve(null)
  return enqueue(async () => {
    const snapshot = await invoke('editor_set_options', { options })
    applySnapshot(snapshot, { silent: true })
    return snapshot
  })
}

const runCommand = (command, arg = null) => {
  if (!isTauri()) return Promise.resolve({ changed: false, snapshot: null })
  return enqueue(async () => {
    const res = await invoke('editor_command', { command, arg })
    applySnapshot(res?.snapshot)
    return res
  })
}

const insertSign = (code) => runCommand('insertSign', code)
const insertMdc = (mdc) => runCommand('insertMdc', mdc)
const insertPlainText = (text) => runCommand('insertPlainText', text)
const group = (separator) => runCommand('group', separator)
const cartouche = () => runCommand('cartouche')
const toggleRed = () => runCommand('toggleRed')
const insertNewLine = () => runCommand('insertNewLine')
const insertPageBreak = () => runCommand('insertPageBreak')
const insertTab = () => runCommand('insertTab')
const moveTabToNextStop = () => runCommand('moveTabToNextStop').then(r => !!r?.changed)
const moveTabToPreviousStop = () => runCommand('moveTabToPreviousStop').then(r => !!r?.changed)
const setTabAlignment = (alignment) => runCommand('setTabAlignment', alignment).then(r => !!r?.changed)
const setLineAlignment = (alignment) => runCommand('setLineAlignment', alignment).then(r => !!r?.changed)
const undo = () => runCommand('undo').then(r => !!r?.changed)
const redo = () => runCommand('redo').then(r => !!r?.changed)
const deleteSelection = () => runCommand('delete').then(r => !!r?.changed)
const selectAll = () => runCommand('selectAll')
const selectCurrentLine = () => runCommand('selectCurrentLine')
const selectCurrentPage = () => runCommand('selectCurrentPage')
const selectCurrentTextPage = () => runCommand('selectCurrentTextPage')
const escape = () => runCommand('escape')
const setInputMode = (mode) => runCommand('setInputMode', mode)
const insertNextLineNumber = () => runCommand('insertNextLineNumber')
const setInnerCursor = (enabled) => runCommand('setInnerCursor', enabled ? 'true' : 'false')
const toggleInnerCursor = () => runCommand('toggleInnerCursor')
const setJustified = (enabled) => runCommand('setJustified', enabled ? 'true' : 'false')
const toggleJustified = () => runCommand('toggleJustified')
const setWrapToWindowWidth = (enabled) =>
  setOptions({
    wrapToWindowWidth: !!enabled,
    viewportWidth: measureSurfaceInnerWidth(),
  })
const toggleWrapToWindowWidth = () => setWrapToWindowWidth(!isWrapToWindowWidth.value)

const mutate = (action, arg = null) => {
  if (!isTauri()) return Promise.resolve({ applied: false, message: '', snapshot: null })
  return enqueue(async () => {
    const res = await invoke('editor_mutate', { action, arg })
    applySnapshot(res?.snapshot)
    return res
  })
}

const getSelectedMdc = () => {
  if (!isTauri()) return Promise.resolve('')
  return enqueue(() => invoke('editor_get_selected_mdc'))
}

const getTargetGroupMdc = () => {
  if (!isTauri()) return Promise.resolve(null)
  return enqueue(() => invoke('editor_get_target_group_mdc'))
}

const getCurrentZone = () => {
  if (!isTauri()) return Promise.resolve(null)
  return enqueue(() => invoke('editor_get_current_zone'))
}

const findInDocument = (query, continueFromLast = true, mode = 'auto') => {
  if (!isTauri()) return Promise.resolve({ found: false, itemIndex: null, span: 0, message: '', snapshot: null })
  return enqueue(async () => {
    const res = await invoke('editor_find_in_document', { query, continueFromLast, mode })
    if (res?.snapshot) applySnapshot(res.snapshot)
    return res
  })
}

const resetFind = () => {
  if (!isTauri()) return Promise.resolve()
  return enqueue(() => invoke('editor_reset_find'))
}

const copyToClipboard = (options = {}) => {
  if (!isTauri()) return Promise.resolve(null)
  closePopups()
  return enqueue(async () => {
    const res = await invoke('editor_copy_to_clipboard_command', {
      request: {
        format: options.format ?? null,
        cut: !!options.cut,
        cadratHeight: options.cadratHeight ?? null,
        userDir: options.userDir ?? (props.glyphFolder || null),
        fontPreferences: options.fontPreferences ?? (props.fontPreferences || null),
        justified: options.justified ?? isJustified.value,
        rtfMode: options.rtfMode ?? null,
        rtfRespectTextLayout: options.rtfRespectTextLayout ?? true,
        clipboardPrefs: options.clipboardPrefs ?? null,
      },
    })
    if (res?.snapshot) applySnapshot(res.snapshot)
    return res
  })
}

const pasteFromClipboard = (forcePlainText = false, fallbackText = null) => {
  if (!isTauri()) return Promise.resolve(null)
  closePopups()
  return enqueue(async () => {
    const res = await invoke('editor_paste_from_clipboard', {
      forcePlainText: !!forcePlainText,
      fallbackText: fallbackText || null,
    })
    if (res?.snapshot) applySnapshot(res.snapshot)
    return res
  })
}

watch(
  () => [
    props.cadratHeight,
    props.showKerningMarks,
    props.showTabs,
    props.showLineBreaks,
    props.showZoneLimits,
    props.showPageLimits,
  ],
  () => {
    renderNow()
  },
)

watch(
  () => [
    props.arrowPolicy,
    props.arrowDirection,
    props.arrowOrientation,
    props.glyphFolder,
    props.fontPreferences,
  ],
  ([arrowPolicy, arrowDirection, arrowOrientation, glyphFolder, fontPreferences]) => {
    setOptions({ arrowPolicy, arrowDirection, arrowOrientation, glyphFolder, fontPreferences })
  },
  { deep: true },
)

let resizeObserver = null
let lastObservedViewportWidth = 0

onMounted(() => {
  lastObservedViewportWidth = measureSurfaceInnerWidth()
  sendViewport()
  setOptions({
    arrowPolicy: props.arrowPolicy,
    arrowDirection: props.arrowDirection,
    arrowOrientation: props.arrowOrientation,
    glyphFolder: props.glyphFolder,
    fontPreferences: props.fontPreferences,
    viewportWidth: lastObservedViewportWidth,
  })
  renderNow()
  if (typeof ResizeObserver !== 'undefined' && surfaceRef.value) {
    resizeObserver = new ResizeObserver(() => {
      onScroll()
      const nextWidth = measureSurfaceInnerWidth()
      if (nextWidth > 0 && nextWidth !== lastObservedViewportWidth) {
        lastObservedViewportWidth = nextWidth
        if (isWrapToWindowWidth.value) {
          setOptions({ viewportWidth: nextWidth })
        }
      }
    })
    resizeObserver.observe(surfaceRef.value)
  }
})

onUnmounted(() => {
  stopDragSelection()
  if (viewportTimer) {
    clearTimeout(viewportTimer)
    viewportTimer = 0
  }
  if (resizeObserver) {
    resizeObserver.disconnect()
    resizeObserver = null
  }
})

defineExpose({
  state,
  isRightToLeft,
  isVertical,
  isJustified,
  isWrapToWindowWidth,
  focus,
  prepareContextMenu,
  render: renderNow,
  setMdc,
  setOptions,
  insertSign,
  insertMdc,
  insertPlainText,
  group,
  cartouche,
  toggleRed,
  insertNewLine,
  insertPageBreak,
  insertTab,
  moveTabToNextStop,
  moveTabToPreviousStop,
  setTabAlignment,
  setLineAlignment,
  undo,
  redo,
  deleteSelection,
  selectAll,
  selectCurrentLine,
  selectCurrentPage,
  selectCurrentTextPage,
  escape,
  setInputMode,
  insertNextLineNumber,
  setInnerCursor,
  toggleInnerCursor,
  setJustified,
  toggleJustified,
  setWrapToWindowWidth,
  toggleWrapToWindowWidth,
  mutate,
  preparePossibilities,
  groupAsInsertion,
  closePopups,
  getSelectedMdc,
  getTargetGroupMdc,
  getCurrentZone,
  findInDocument,
  resetFind,
  copyToClipboard,
  pasteFromClipboard,
})
</script>

<style scoped>
.surface {
  position: relative;
  box-sizing: border-box;
  min-height: var(--jsesh-editor-min-height, 6rem);
  height: 100%;
  overflow: auto;
  cursor: text;
  line-height: 0;
  border: var(--jsesh-editor-border, 1px solid #aaa);
  border-radius: 4px;
  background: var(--jsesh-editor-background, white);
}
.surface:focus {
  outline: 2px solid #4a7fd4;
  outline-offset: 1px;
}
.canvas-wrap {
  position: relative;
  display: inline-block;
}
.svg-host :deep(svg) {
  display: block;
}
.caret,
.selection-box {
  position: absolute;
  pointer-events: none;
}
.caret {
  background: var(--jsesh-caret-color, #c00);
}
.selection-box {
  background: var(--jsesh-selection-color, rgb(74 127 212 / 25%));
}
.surface:focus .caret {
  animation: jsesh-blink 1s step-end infinite;
}
.surface:not(:focus) .caret {
  background: var(--jsesh-inactive-caret-color, #999);
}
@keyframes jsesh-blink {
  50% {
    opacity: 0;
  }
}
</style>
