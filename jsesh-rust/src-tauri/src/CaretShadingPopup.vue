<template>
  <div
    v-if="visible"
    ref="popupRef"
    class="caret-shading-popup"
    role="dialog"
    :aria-label="t('text.shadingMenu.text', 'Shading options')"
    tabindex="-1"
    :style="popupStyle"
    @keydown="onKeyDown"
    @mousedown.stop
    @click.stop
    @focusout="onFocusOut"
  >
    <div class="caret-shading-grid" role="grid" aria-label="Quadrant shading">
      <button
        v-for="(choice, idx) in choices"
        :key="choice.mask"
        type="button"
        class="caret-shading-cell"
        :class="{ focused: idx === focusedIndex }"
        :title="choice.label"
        :aria-label="choice.label"
        @mousedown.prevent
        @mouseenter="focusedIndex = idx"
        @click="selectMask(choice.mask)"
      >
        <svg viewBox="0 0 24 24" class="caret-shading-svg" aria-hidden="true">
          <rect
            x="1.5"
            y="1.5"
            width="9.5"
            height="9.5"
            :fill="(choice.mask & 1) ? 'currentColor' : 'none'"
            stroke="currentColor"
            stroke-width="1.2"
          />
          <rect
            x="13"
            y="1.5"
            width="9.5"
            height="9.5"
            :fill="(choice.mask & 2) ? 'currentColor' : 'none'"
            stroke="currentColor"
            stroke-width="1.2"
          />
          <rect
            x="1.5"
            y="13"
            width="9.5"
            height="9.5"
            :fill="(choice.mask & 4) ? 'currentColor' : 'none'"
            stroke="currentColor"
            stroke-width="1.2"
          />
          <rect
            x="13"
            y="13"
            width="9.5"
            height="9.5"
            :fill="(choice.mask & 8) ? 'currentColor' : 'none'"
            stroke="currentColor"
            stroke-width="1.2"
          />
        </svg>
        <span class="caret-shading-digits">{{ choice.digits ? `#${choice.digits}` : 'Clear' }}</span>
      </button>
    </div>
    <div class="caret-shading-actions">
      <button
        type="button"
        class="caret-zone-btn"
        :title="t('text.shadeZone.Name', 'Shade selection or quadrant (#b…#e)')"
        @mousedown.prevent
        @click="shadeZone(true)"
      >
        {{ t('text.shadeZone.Name', 'Shade Zone') }}
      </button>
      <button
        type="button"
        class="caret-zone-btn"
        :title="t('text.unshadeZone.Name', 'Remove zone shading (#b…#e)')"
        @mousedown.prevent
        @click="shadeZone(false)"
      >
        {{ t('text.unshadeZone.Name', 'Unshade Zone') }}
      </button>
    </div>
  </div>
</template>

<script setup>
import { computed, nextTick, ref, watch } from 'vue'
import { SHADING_GRID_CHOICES } from './commands.js'
import { t } from './i18n.js'

const props = defineProps({
  visible: { type: Boolean, default: false },
  anchorRect: {
    type: Object,
    default: () => ({ left: 0, top: 0, right: 0, bottom: 0 }),
  },
})

const emit = defineEmits(['select-mask', 'shade-zone', 'close'])

const choices = SHADING_GRID_CHOICES
const popupRef = ref(null)
const focusedIndex = ref(0)
const pos = ref({ left: 8, top: 8 })

const popupStyle = computed(() => ({
  left: `${pos.value.left}px`,
  top: `${pos.value.top}px`,
}))

const updatePosition = () => {
  const rect = props.anchorRect || { left: 0, top: 0, right: 0, bottom: 0 }
  const margin = 8
  const el = popupRef.value
  const popupWidth = el?.offsetWidth || 216
  const popupHeight = el?.offsetHeight || 260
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

watch(
  () => props.visible,
  async (isVisible) => {
    if (!isVisible) return
    focusedIndex.value = 0
    await nextTick()
    updatePosition()
    popupRef.value?.focus()
  },
)

watch(
  () => props.anchorRect,
  async () => {
    if (!props.visible) return
    await nextTick()
    updatePosition()
  },
  { deep: true },
)

const selectMask = (mask) => {
  emit('select-mask', mask)
}

const shadeZone = (shaded) => {
  emit('shade-zone', shaded)
}

const onFocusOut = (e) => {
  if (!props.visible) return
  if (e.relatedTarget && popupRef.value?.contains(e.relatedTarget)) return
  emit('close')
}

const onKeyDown = (e) => {
  if (!props.visible) return
  switch (e.key) {
    case 'ArrowRight':
      e.preventDefault()
      e.stopPropagation()
      focusedIndex.value = (focusedIndex.value + 1) % choices.length
      break
    case 'ArrowLeft':
      e.preventDefault()
      e.stopPropagation()
      focusedIndex.value = (focusedIndex.value + choices.length - 1) % choices.length
      break
    case 'ArrowDown':
      e.preventDefault()
      e.stopPropagation()
      focusedIndex.value = (focusedIndex.value + 4) % choices.length
      break
    case 'ArrowUp':
      e.preventDefault()
      e.stopPropagation()
      focusedIndex.value = (focusedIndex.value + choices.length - 4) % choices.length
      break
    case 'Home':
      e.preventDefault()
      e.stopPropagation()
      focusedIndex.value = 0
      break
    case 'End':
      e.preventDefault()
      e.stopPropagation()
      focusedIndex.value = choices.length - 1
      break
    case 'Enter':
    case ' ':
      e.preventDefault()
      e.stopPropagation()
      selectMask(choices[focusedIndex.value].mask)
      break
    case 'Escape':
      e.preventDefault()
      e.stopPropagation()
      emit('close')
      break
    default:
      break
  }
}
</script>

<style scoped>
.caret-shading-popup {
  position: fixed;
  z-index: 1400;
  line-height: 1.3;
  background: #ffffff;
  color: #1f2328;
  border: 1px solid #d0d5dd;
  border-radius: 7px;
  padding: 8px;
  box-shadow: 0 12px 30px rgba(15, 23, 42, 0.18);
  outline: none;
  user-select: none;
}

.caret-shading-grid {
  display: grid;
  grid-template-columns: repeat(4, 46px);
  gap: 4px;
}

.caret-shading-cell {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 2px;
  padding: 5px 2px;
  border: 1px solid #d2d6dc;
  border-radius: 5px;
  background: #ffffff;
  color: #1f2328;
  cursor: pointer;
  font-size: 10px;
}

.caret-shading-cell.focused,
.caret-shading-cell:hover {
  background: #2563eb;
  border-color: #2563eb;
  color: #ffffff;
}

.caret-shading-svg {
  width: 20px;
  height: 20px;
}

.caret-shading-digits {
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-size: 10px;
  line-height: 1.1;
}

.caret-shading-actions {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 4px;
  margin-top: 6px;
  padding-top: 6px;
  border-top: 1px solid #e5e7eb;
}

.caret-zone-btn {
  padding: 5px 6px;
  border: 1px solid #d2d6dc;
  border-radius: 5px;
  background: #f7f8fa;
  color: #1f2328;
  font-size: 11px;
  font-weight: 500;
  cursor: pointer;
}

.caret-zone-btn:hover {
  background: #2563eb;
  border-color: #2563eb;
  color: #ffffff;
}

:global(.theme-dark) .caret-shading-popup {
  background: #2b2d30;
  color: #dfe1e5;
  border-color: #43454a;
}

:global(.theme-dark) .caret-shading-cell,
:global(.theme-dark) .caret-zone-btn {
  background: #35373b;
  color: #dfe1e5;
  border-color: #4a4d52;
}

:global(.theme-dark) .caret-shading-cell.focused,
:global(.theme-dark) .caret-shading-cell:hover,
:global(.theme-dark) .caret-zone-btn:hover {
  background: #3574f0;
  border-color: #3574f0;
  color: #ffffff;
}

:global(.theme-dark) .caret-shading-actions {
  border-top-color: #393b40;
}
</style>
