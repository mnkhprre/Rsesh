<template>
  <div
    v-if="visible"
    ref="popupRef"
    class="choice-grid-popup"
    role="dialog"
    :aria-label="kind === 'insertion' ? t('chrome.choice.insertionTitle', 'Insertion placement choices') : t('chrome.choice.possibilitiesTitle', 'Sign possibilities')"
    tabindex="-1"
    :style="popupStyle"
    @keydown="onKeyDown"
    @mousedown.stop
    @click.stop
    @focusout="onFocusOut"
  >
    <div class="choice-popup-body">
      <div ref="gridWrapRef" class="choice-grid-scroll" :style="scrollStyle">
        <div class="choice-grid" :style="gridStyle" role="listbox" :aria-activedescendant="`choice-opt-${selectedIndex}`">
          <button
            v-for="(item, idx) in items"
            :key="item.key"
            :id="`choice-opt-${idx}`"
            :ref="el => setItemRef(idx, el)"
            type="button"
            class="choice-cell"
            :class="{
              selected: idx === selectedIndex,
              'non-fitting': item.fits === false,
            }"
            role="option"
            :aria-selected="idx === selectedIndex"
            :title="item.label"
            @mousedown.prevent
            @click="onCellClick(idx)"
          >
            <div v-if="item.svg" class="choice-thumb" v-html="item.svg"></div>
            <div v-else class="choice-thumb choice-thumb-fallback">{{ item.label }}</div>
            <div class="choice-label">{{ item.label }}</div>
          </button>
        </div>
      </div>

      <div v-if="kind === 'insertion'" class="insertion-compass" :aria-label="t('chrome.choice.compassAndEnlarge', 'Insertion direction and enlargement')">
        <div class="compass-grid" role="group" :aria-label="t('chrome.choice.compassDir', 'Insertion direction')">
          <button
            v-for="cell in compassCells"
            :key="cell.dir"
            type="button"
            class="compass-btn"
            :class="{
              active: selectedDirection === cell.dir,
              'non-fitting': directionHasChoice(cell.dir) && !directionFits(cell.dir),
            }"
            :disabled="!directionHasChoice(cell.dir)"
            :title="cell.title"
            :aria-label="cell.title"
            @mousedown.prevent
            @click="$emit('select-direction', cell.dir)"
          >
            <span class="compass-symbol">{{ cell.symbol }}</span>
            <span class="compass-num">{{ cell.keyNum }}</span>
          </button>
        </div>

        <div class="compass-steppers">
          <div class="stepper-row" :title="t('chrome.choice.enlargeWidthTitle', 'Horizontal enlargement (Alt+Left / Alt+Right)')">
            <span class="stepper-axis">↔</span>
            <button
              type="button"
              class="stepper-btn"
              :disabled="!usesDw || dw <= 0"
              :aria-label="t('chrome.choice.decWidth', 'Decrease width enlargement')"
              @mousedown.prevent
              @click="$emit('change-enlargement', { deltaDw: -5, deltaDh: 0 })"
            >
              −
            </button>
            <span class="stepper-val">{{ dw }}%</span>
            <button
              type="button"
              class="stepper-btn"
              :disabled="!usesDw || dw >= 200"
              :aria-label="t('chrome.choice.incWidth', 'Increase width enlargement')"
              @mousedown.prevent
              @click="$emit('change-enlargement', { deltaDw: 5, deltaDh: 0 })"
            >
              +
            </button>
          </div>

          <div class="stepper-row" :title="t('chrome.choice.enlargeHeightTitle', 'Vertical enlargement (Alt+Down / Alt+Up)')">
            <span class="stepper-axis">↕</span>
            <button
              type="button"
              class="stepper-btn"
              :disabled="!usesDh || dh <= 0"
              :aria-label="t('chrome.choice.decHeight', 'Decrease height enlargement')"
              @mousedown.prevent
              @click="$emit('change-enlargement', { deltaDw: 0, deltaDh: -5 })"
            >
              −
            </button>
            <span class="stepper-val">{{ dh }}%</span>
            <button
              type="button"
              class="stepper-btn"
              :disabled="!usesDh || dh >= 200"
              :aria-label="t('chrome.choice.incHeight', 'Increase height enlargement')"
              @mousedown.prevent
              @click="$emit('change-enlargement', { deltaDw: 0, deltaDh: 5 })"
            >
              +
            </button>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup>
import { computed, nextTick, onBeforeUpdate, ref, watch } from 'vue'
import { t } from './i18n.js'

const MAX_COLUMNS = 6
const MAX_VISIBLE_ROWS = 8

const props = defineProps({
  visible: { type: Boolean, default: false },
  kind: { type: String, default: 'possibilities' },
  anchorRect: {
    type: Object,
    default: () => ({ left: 0, top: 0, right: 0, bottom: 0 }),
  },
  items: { type: Array, default: () => [] },
  allChoices: { type: Array, default: () => [] },
  selectedIndex: { type: Number, default: 0 },
  selectedDirection: { type: String, default: '' },
  dw: { type: Number, default: 0 },
  dh: { type: Number, default: 0 },
  usesDw: { type: Boolean, default: false },
  usesDh: { type: Boolean, default: false },
})

const emit = defineEmits([
  'preview-index',
  'commit',
  'cancel',
  'blur-close',
  'select-direction',
  'change-enlargement',
])

const compassCells = computed(() => [
  { dir: 'ts', symbol: '↘', keyNum: '7', title: t('chrome.choice.dir.ts', 'Top-Start (7)') },
  { dir: 't', symbol: '↓', keyNum: '8', title: t('chrome.choice.dir.t', 'Top (8)') },
  { dir: 'te', symbol: '↙', keyNum: '9', title: t('chrome.choice.dir.te', 'Top-End (9)') },
  { dir: 's', symbol: '→', keyNum: '4', title: t('chrome.choice.dir.s', 'Start (4)') },
  { dir: 'c', symbol: '•', keyNum: '5', title: t('chrome.choice.dir.c', 'Center (5)') },
  { dir: 'e', symbol: '←', keyNum: '6', title: t('chrome.choice.dir.e', 'End (6)') },
  { dir: 'bs', symbol: '↗', keyNum: '1', title: t('chrome.choice.dir.bs', 'Bottom-Start (1)') },
  { dir: 'b', symbol: '↑', keyNum: '2', title: t('chrome.choice.dir.b', 'Bottom (2)') },
  { dir: 'be', symbol: '↖', keyNum: '3', title: t('chrome.choice.dir.be', 'Bottom-End (3)') },
])

const DIGIT_TO_DIR = {
  '1': 'bs',
  '2': 'b',
  '3': 'be',
  '4': 's',
  '5': 'c',
  '6': 'e',
  '7': 'ts',
  '8': 't',
  '9': 'te',
}

const popupRef = ref(null)
const gridWrapRef = ref(null)
const itemRefs = ref([])
const fixedCols = ref(1)
const pos = ref({ left: 8, top: 8 })

onBeforeUpdate(() => {
  itemRefs.value = []
})

const setItemRef = (idx, el) => {
  if (el) itemRefs.value[idx] = el
}

const computeEvenColumns = (count) => {
  const safeCount = Math.max(1, count)
  const maxCols = Math.min(MAX_COLUMNS, safeCount)
  const rows = Math.max(1, Math.ceil(safeCount / maxCols))
  return Math.max(1, Math.ceil(safeCount / rows))
}

const popupStyle = computed(() => ({
  left: `${pos.value.left}px`,
  top: `${pos.value.top}px`,
  maxWidth: `${Math.max(260, Math.floor((window.innerWidth || 1024) * 0.8))}px`,
  maxHeight: `${Math.max(180, Math.floor((window.innerHeight || 768) * 0.8))}px`,
}))

const scrollStyle = computed(() => {
  const maxViewportRowsPx = Math.floor((window.innerHeight || 768) * 0.72)
  return {
    maxHeight: `${Math.min(maxViewportRowsPx, MAX_VISIBLE_ROWS * 76)}px`,
  }
})

const gridStyle = computed(() => ({
  gridTemplateColumns: `repeat(${fixedCols.value}, minmax(66px, 84px))`,
}))

const updatePosition = () => {
  const rect = props.anchorRect || { left: 0, top: 0, right: 0, bottom: 0 }
  const margin = 8
  const el = popupRef.value
  const popupWidth = el?.offsetWidth || 320
  const popupHeight = el?.offsetHeight || 220
  const vw = window.innerWidth || 1024
  const vh = window.innerHeight || 768

  let left = Math.round(rect.left ?? margin)
  if (left + popupWidth > vw - margin) {
    left = Math.max(margin, vw - popupWidth - margin)
  }
  if (left < margin) left = margin

  let top = Math.round((rect.bottom ?? rect.top ?? margin) + 4)
  if (top + popupHeight > vh - margin) {
    const above = Math.round((rect.top ?? top) - popupHeight - 4)
    if (above >= margin) {
      top = above
    } else {
      top = Math.max(margin, vh - popupHeight - margin)
    }
  }
  if (top < margin) top = margin

  pos.value = { left, top }
}

const scrollSelectedIntoView = () => {
  const el = itemRefs.value[props.selectedIndex]
  if (el && typeof el.scrollIntoView === 'function') {
    el.scrollIntoView({ block: 'nearest', inline: 'nearest' })
  }
}

watch(
  () => [props.visible, props.kind],
  async ([isVisible]) => {
    if (!isVisible) return
    fixedCols.value = computeEvenColumns(props.items.length)
    await nextTick()
    updatePosition()
    scrollSelectedIntoView()
    popupRef.value?.focus()
  },
)

watch(
  () => props.selectedIndex,
  async () => {
    if (!props.visible) return
    await nextTick()
    scrollSelectedIntoView()
  },
)

watch(
  () => [props.items.length, props.anchorRect],
  async () => {
    if (!props.visible) return
    await nextTick()
    updatePosition()
  },
  { deep: true },
)

const directionHasChoice = (dir) => props.allChoices.some((c) => c.direction === dir)
const directionFits = (dir) => props.allChoices.some((c) => c.direction === dir && c.fits)

const onCellClick = (idx) => {
  if (idx !== props.selectedIndex) {
    emit('preview-index', idx)
  }
  emit('commit')
}

const onFocusOut = (e) => {
  if (!props.visible) return
  if (e.relatedTarget && popupRef.value?.contains(e.relatedTarget)) return
  emit('blur-close')
}

const resolveDigitFromEvent = (e) => {
  if (e.key >= '1' && e.key <= '9') return e.key
  if (e.code && e.code.startsWith('Digit') && e.code.length === 6) {
    const d = e.code.slice(5)
    if (d >= '1' && d <= '9') return d
  }
  if (e.code && e.code.startsWith('Numpad') && e.code.length === 7) {
    const d = e.code.slice(6)
    if (d >= '1' && d <= '9') return d
  }
  return null
}

const onKeyDown = (e) => {
  if (!props.visible) return
  const count = props.items.length
  const cols = Math.max(1, fixedCols.value)

  if (props.kind === 'insertion' && e.altKey && !e.ctrlKey && !e.metaKey) {
    if (e.key === 'ArrowRight') {
      e.preventDefault()
      e.stopPropagation()
      if (props.usesDw && props.dw < 200) emit('change-enlargement', { deltaDw: 5, deltaDh: 0 })
      return
    }
    if (e.key === 'ArrowLeft') {
      e.preventDefault()
      e.stopPropagation()
      if (props.usesDw && props.dw > 0) emit('change-enlargement', { deltaDw: -5, deltaDh: 0 })
      return
    }
    if (e.key === 'ArrowUp') {
      e.preventDefault()
      e.stopPropagation()
      if (props.usesDh && props.dh < 200) emit('change-enlargement', { deltaDw: 0, deltaDh: 5 })
      return
    }
    if (e.key === 'ArrowDown') {
      e.preventDefault()
      e.stopPropagation()
      if (props.usesDh && props.dh > 0) emit('change-enlargement', { deltaDw: 0, deltaDh: -5 })
      return
    }
  }

  if (props.kind === 'insertion' && !e.ctrlKey && !e.metaKey && !e.altKey) {
    const digit = resolveDigitFromEvent(e)
    if (digit && DIGIT_TO_DIR[digit]) {
      e.preventDefault()
      e.stopPropagation()
      const dir = DIGIT_TO_DIR[digit]
      if (directionHasChoice(dir)) {
        emit('select-direction', dir)
      }
      return
    }
  }

  if (e.ctrlKey || e.metaKey || e.altKey) return

  let nextIdx = null
  switch (e.key) {
    case 'ArrowRight':
      if (count > 0) nextIdx = Math.min(count - 1, props.selectedIndex + 1)
      break
    case 'ArrowLeft':
      if (count > 0) nextIdx = Math.max(0, props.selectedIndex - 1)
      break
    case 'ArrowDown':
      if (count > 0) nextIdx = props.selectedIndex + cols < count ? props.selectedIndex + cols : props.selectedIndex
      break
    case 'ArrowUp':
      if (count > 0) nextIdx = props.selectedIndex - cols >= 0 ? props.selectedIndex - cols : props.selectedIndex
      break
    case 'Home':
      if (count > 0) nextIdx = 0
      break
    case 'End':
      if (count > 0) nextIdx = count - 1
      break
    case 'Enter':
    case ' ':
      e.preventDefault()
      e.stopPropagation()
      emit('commit')
      return
    case 'Escape':
      e.preventDefault()
      e.stopPropagation()
      emit('cancel')
      return
    default:
      return
  }

  e.preventDefault()
  e.stopPropagation()
  if (nextIdx !== null && nextIdx !== props.selectedIndex) {
    emit('preview-index', nextIdx)
  }
}
</script>

<style scoped>
.choice-grid-popup {
  position: fixed;
  z-index: 1400;
  line-height: 1.3;
  background: #ffffff;
  color: #1f2328;
  border: 1px solid #d0d5dd;
  border-radius: 7px;
  padding: 8px;
  box-shadow: 0 12px 32px rgba(15, 23, 42, 0.2);
  outline: none;
  user-select: none;
  overflow: hidden;
}

.choice-popup-body {
  display: flex;
  align-items: flex-start;
  gap: 10px;
}

.choice-grid-scroll {
  overflow-y: auto;
  overflow-x: hidden;
  padding-right: 2px;
}

.choice-grid {
  display: grid;
  gap: 5px;
}

.choice-cell {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: space-between;
  gap: 4px;
  min-height: 68px;
  padding: 5px 4px;
  border: 1px solid #d2d6dc;
  border-radius: 5px;
  background: #f9fafb;
  color: #1f2328;
  cursor: pointer;
}

.choice-cell:hover {
  border-color: #6b9ef2;
  background: #eef4ff;
}

.choice-cell.selected {
  background: #e7f0fe;
  border-color: #2563eb;
  box-shadow: 0 0 0 1px #2563eb;
}

.choice-cell.non-fitting {
  opacity: 0.44;
  border-style: dashed;
}

.choice-thumb {
  width: 100%;
  height: 44px;
  display: flex;
  align-items: center;
  justify-content: center;
  background: #ffffff;
  border-radius: 3px;
  padding: 2px;
  overflow: hidden;
}

.choice-thumb :deep(svg) {
  max-width: 100%;
  max-height: 40px;
  width: auto;
  height: auto;
  display: block;
}

.choice-thumb-fallback {
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-size: 11px;
  color: #4b5563;
}

.choice-label {
  max-width: 100%;
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-size: 10px;
  line-height: 1.15;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.insertion-compass {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding-left: 10px;
  border-left: 1px solid #e5e7eb;
  flex-shrink: 0;
}

.compass-grid {
  display: grid;
  grid-template-columns: repeat(3, 34px);
  gap: 4px;
}

.compass-btn {
  position: relative;
  width: 34px;
  height: 34px;
  display: flex;
  align-items: center;
  justify-content: center;
  border: 1px solid #d2d6dc;
  border-radius: 5px;
  background: #f7f8fa;
  color: #1f2328;
  cursor: pointer;
}

.compass-btn:hover:not(:disabled) {
  border-color: #6b9ef2;
  background: #eef4ff;
}

.compass-btn.active {
  background: #2563eb;
  border-color: #2563eb;
  color: #ffffff;
}

.compass-btn.non-fitting:not(.active) {
  opacity: 0.45;
  border-style: dashed;
}

.compass-btn:disabled {
  opacity: 0.25;
  cursor: default;
}

.compass-symbol {
  font-size: 15px;
  line-height: 1;
}

.compass-num {
  position: absolute;
  right: 2px;
  bottom: 1px;
  font-size: 8px;
  opacity: 0.65;
  line-height: 1;
}

.compass-steppers {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.stepper-row {
  display: flex;
  align-items: center;
  gap: 4px;
  font-size: 11px;
}

.stepper-axis {
  width: 14px;
  text-align: center;
  color: #4b5563;
}

.stepper-btn {
  width: 22px;
  height: 22px;
  border: 1px solid #d2d6dc;
  border-radius: 4px;
  background: #ffffff;
  color: #1f2328;
  cursor: pointer;
  line-height: 1;
}

.stepper-btn:hover:not(:disabled) {
  background: #eef2f7;
  border-color: #9aa0a6;
}

.stepper-btn:disabled {
  opacity: 0.38;
  cursor: default;
}

.stepper-val {
  min-width: 34px;
  text-align: center;
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-variant-numeric: tabular-nums;
  font-size: 11px;
}

:global(.theme-dark) .choice-grid-popup {
  background: #2b2d30;
  color: #dfe1e5;
  border-color: #43454a;
}

:global(.theme-dark) .choice-cell {
  background: #35373b;
  color: #dfe1e5;
  border-color: #4a4d52;
}

:global(.theme-dark) .choice-cell:hover {
  background: #323b4e;
  border-color: #4c82d6;
}

:global(.theme-dark) .choice-cell.selected {
  background: #274472;
  border-color: #4c82d6;
  box-shadow: 0 0 0 1px #4c82d6;
}

:global(.theme-dark) .insertion-compass {
  border-left-color: #393b40;
}

:global(.theme-dark) .compass-btn,
:global(.theme-dark) .stepper-btn {
  background: #35373b;
  color: #dfe1e5;
  border-color: #4a4d52;
}

:global(.theme-dark) .compass-btn:hover:not(:disabled),
:global(.theme-dark) .stepper-btn:hover:not(:disabled) {
  background: #43464b;
  border-color: #5c6066;
}

:global(.theme-dark) .compass-btn.active {
  background: #3574f0;
  border-color: #3574f0;
  color: #ffffff;
}

:global(.theme-dark) .stepper-axis {
  color: #9da0a8;
}
</style>
