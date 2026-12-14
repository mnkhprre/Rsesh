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
        ref="caretRef"
        class="caret"
        :style="{
          left: caretBox.x + 'px',
          top: caretBox.y + 'px',
          width: caretBox.width + 'px',
          height: caretBox.height + 'px',
        }"
      ></div>
    </div>
  </div>
</template>

<script setup>
import { nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'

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

const emit = defineEmits(['jsesh-change', 'justified-change'])

const isTauri = () => !!window.__TAURI_INTERNALS__

const surfaceRef = ref(null)
const canvasWrapRef = ref(null)
const caretRef = ref(null)

const svgHtml = ref('')
const caretBox = ref({ x: 6, y: 6, width: 2, height: props.cadratHeight || 45 })
const selectionBoxes = ref([])
const isRightToLeft = ref(false)
const isVertical = ref(false)
const isJustified = ref(false)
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

const applySnapshot = (snapshot, { silent = false } = {}) => {
  if (!snapshot) return
  state.value = { ...snapshot.state }
  isRightToLeft.value = !!snapshot.isRightToLeft
  isVertical.value = !!snapshot.isVertical
  const nextJustified = !!snapshot.justified
  const justifiedChanged = nextJustified !== isJustified.value
  isJustified.value = nextJustified
  if (typeof snapshot.svg === 'string') {
    svgHtml.value = snapshot.svg
  }
  if (snapshot.caretArea) {
    caretBox.value = snapshot.caretArea
  }
  selectionBoxes.value = Array.isArray(snapshot.selectionBoxes) ? snapshot.selectionBoxes : []
  if (!silent) {
    emit('jsesh-change', state.value)
  }
  if (!silent || justifiedChanged) {
    emit('justified-change', isJustified.value)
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
    })
    applySnapshot(snapshot, { silent: true })
    return snapshot
  })
}

const willSessionHandleKey = (e) => {
  if (e.ctrlKey || e.metaKey) {
    return ['z', 'y', 'a'].includes(e.key.toLowerCase())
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

const onKeyDown = (e) => {
  if (!isTauri()) return
  if (!willSessionHandleKey(e)) return
  e.preventDefault()
  if ((e.ctrlKey || e.metaKey) && ['z', 'y'].includes(e.key.toLowerCase())) {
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
  if (e.button !== 0) return
  e.preventDefault()
  surfaceRef.value?.focus()
  if (!isTauri()) return
  const box = canvasWrapRef.value?.getBoundingClientRect() || surfaceRef.value?.getBoundingClientRect()
  if (!box) return
  const x = e.clientX - box.left
  const y = e.clientY - box.top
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
const escape = () => runCommand('escape')
const setInputMode = (mode) => runCommand('setInputMode', mode)
const insertNextLineNumber = () => runCommand('insertNextLineNumber')
const setInnerCursor = (enabled) => runCommand('setInnerCursor', enabled ? 'true' : 'false')
const toggleInnerCursor = () => runCommand('toggleInnerCursor')
const setJustified = (enabled) => runCommand('setJustified', enabled ? 'true' : 'false')
const toggleJustified = () => runCommand('toggleJustified')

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

onMounted(() => {
  setOptions({
    arrowPolicy: props.arrowPolicy,
    arrowDirection: props.arrowDirection,
    arrowOrientation: props.arrowOrientation,
    glyphFolder: props.glyphFolder,
    fontPreferences: props.fontPreferences,
  })
  renderNow()
})

onUnmounted(() => {
  stopDragSelection()
})

defineExpose({
  state,
  isRightToLeft,
  isVertical,
  isJustified,
  focus,
  render: renderNow,
  setMdc,
  setOptions,
  insertSign,
  insertMdc,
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
  escape,
  setInputMode,
  insertNextLineNumber,
  setInnerCursor,
  toggleInnerCursor,
  setJustified,
  toggleJustified,
  mutate,
  getSelectedMdc,
  getTargetGroupMdc,
  getCurrentZone,
  findInDocument,
  resetFind,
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
