<template>
  <div class="toolbar">
    <div class="tb-segmented" role="group" aria-label="Input Mode">
      <button
        type="button"
        class="tb tb-icon-btn"
        :class="{ active: (wysiwygState.inputMode || 'HIEROGLYPHS') === 'HIEROGLYPHS' }"
        @mousedown.prevent
        @click="$emit('set-input-mode', 'HIEROGLYPHS')"
        title="Hieroglyphs mode (Ctrl/Cmd+Shift+H)"
      >
        <JSeshToolbarIcon name="hiero" />
      </button>
      <button
        type="button"
        class="tb tb-icon-btn"
        :class="{ active: wysiwygState.inputMode === 'LATIN' }"
        @mousedown.prevent
        @click="$emit('set-input-mode', 'LATIN')"
        title="Latin mode (Ctrl/Cmd+Shift+L)"
      >
        <span class="tb-glyph-text">A</span>
      </button>
      <button
        type="button"
        class="tb tb-icon-btn"
        :class="{ active: wysiwygState.inputMode === 'ITALIC' }"
        @mousedown.prevent
        @click="$emit('set-input-mode', 'ITALIC')"
        title="Italic Latin mode"
      >
        <span class="tb-glyph-text tb-italic">I</span>
      </button>
      <button
        type="button"
        class="tb tb-icon-btn"
        :class="{ active: wysiwygState.inputMode === 'BOLD' }"
        @mousedown.prevent
        @click="$emit('set-input-mode', 'BOLD')"
        title="Bold Latin mode"
      >
        <span class="tb-glyph-text tb-bold">B</span>
      </button>
      <button
        type="button"
        class="tb tb-icon-btn"
        :class="{ active: wysiwygState.inputMode === 'TRANSLITERATION' || wysiwygState.inputMode === 'UPPERCASE_TRANSLITERATION' }"
        @mousedown.prevent
        @click="$emit('set-input-mode', 'TRANSLITERATION')"
        title="Transliteration mode (Ctrl/Cmd+Shift+T)"
      >
        <span class="tb-glyph-text tb-translit">Tr</span>
      </button>
      <button
        type="button"
        class="tb tb-icon-btn"
        :class="{ active: wysiwygState.inputMode === 'LINE_NUMBER' }"
        @mousedown.prevent
        @click="$emit('line-number-click')"
        title="Line Number mode (click again to insert next line number)"
      >
        <JSeshToolbarIcon name="linenumber" />
      </button>
    </div>

    <span class="tb-sep"></span>

    <div class="tb-group" role="group" aria-label="Grouping">
      <button
        type="button"
        class="tb tb-icon-btn"
        @mousedown.prevent
        @click="$emit('execute-command', 'group.horizontal')"
        title="Group Horizontally (Ctrl/Cmd+H)"
      >
        <JSeshToolbarIcon name="grouph" />
      </button>
      <button
        type="button"
        class="tb tb-icon-btn"
        @mousedown.prevent
        @click="$emit('execute-command', 'group.vertical')"
        title="Group Vertically (Ctrl/Cmd+G)"
      >
        <JSeshToolbarIcon name="groupv" />
      </button>
      <button
        type="button"
        class="tb tb-icon-btn"
        @mousedown.prevent
        @click="$emit('execute-command', 'group.ligature')"
        title="Ligature (Ctrl/Cmd+L)"
      >
        <JSeshToolbarIcon name="lig" />
      </button>
      <button
        type="button"
        class="tb tb-icon-btn"
        @mousedown.prevent
        @click="$emit('execute-command', 'group.explode')"
        title="Explode Group (Ctrl/Cmd+Shift+E)"
      >
        <JSeshToolbarIcon name="ungroup" />
      </button>
    </div>

    <span class="tb-sep"></span>

    <div class="tb-align-control" @click.stop>
      <span class="tb-align-label">{{ alignmentLabel }}</span>
      <button
        ref="alignTriggerRef"
        type="button"
        class="tb tb-align-trigger"
        :class="{ active: alignMenuOpen }"
        :title="alignmentTooltip"
        aria-haspopup="listbox"
        :aria-expanded="alignMenuOpen"
        @mousedown.prevent
        @click="toggleAlignMenu"
      >
        <LineAlignmentIcon
          :alignment="currentAlignment"
          :right-to-left="effectiveRightToLeft"
          :vertical="effectiveVertical"
        />
        <span class="tb-align-value">{{ currentAlignmentLabel }}</span>
        <span class="tb-align-caret" aria-hidden="true">▾</span>
      </button>

      <Teleport to="body">
        <div
          v-if="alignMenuOpen"
          ref="alignMenuRef"
          class="align-dropdown"
          :class="{ 'theme-dark': isDark }"
          :style="alignMenuStyle"
          role="listbox"
          :aria-label="alignmentLabel"
          @click.stop
          @mousedown.prevent
        >
          <button
            v-for="opt in alignmentOptions"
            :key="opt.value"
            type="button"
            class="align-option"
            :class="{ active: currentAlignment === opt.value }"
            role="option"
            :aria-selected="currentAlignment === opt.value"
            @click="chooseAlignment(opt.value)"
          >
            <LineAlignmentIcon
              :alignment="opt.value"
              :right-to-left="effectiveRightToLeft"
              :vertical="effectiveVertical"
            />
            <span class="align-option-label">{{ opt.label }}</span>
            <span class="align-option-check" aria-hidden="true">{{ currentAlignment === opt.value ? '✓' : '' }}</span>
          </button>
        </div>
      </Teleport>
    </div>

    <button
      type="button"
      class="tb tb-icon-btn"
      :class="{ active: !!justified }"
      @mousedown.prevent
      @click="$emit('toggle-justified')"
      title="Justify text (view & export without modifying .gly)"
      aria-label="Justify"
      :aria-pressed="!!justified"
    >
      <LineAlignmentIcon
        alignment="JUSTIFY"
        :right-to-left="effectiveRightToLeft"
        :vertical="effectiveVertical"
      />
    </button>

    <div class="tb-spacer"></div>

    <button
      v-if="arrowKeyPolicy === 'LOGICAL_SWITCHABLE'"
      type="button"
      class="tb tb-compact"
      @mousedown.prevent
      @click="$emit('toggle-arrow-direction')"
      title="Switch logical arrow-key direction"
    >Arrows: {{ editorArrowDirection === 'LEFT_TO_RIGHT' ? 'LTR' : 'RTL' }}</button>

    <button
      v-if="arrowKeyPolicy === 'LOGICAL_SWITCHABLE'"
      type="button"
      class="tb tb-compact"
      @mousedown.prevent
      @click="$emit('toggle-arrow-orientation')"
      title="Switch logical arrow-key orientation"
    >{{ editorArrowOrientation === 'HORIZONTAL' ? 'Lines' : 'Columns' }}</button>

    <div class="zoom-controls" role="group" aria-label="Zoom">
      <button type="button" class="tb tb-zoom-step" @mousedown.prevent @click="$emit('zoom-out')" title="Zoom Out (Ctrl/Cmd+-)">−</button>
      <button type="button" class="tb zoom-label" @mousedown.prevent @click="$emit('zoom-reset')" title="Actual Size (Ctrl/Cmd+0)">{{ Math.round(zoom * 100) }}%</button>
      <button type="button" class="tb tb-zoom-step" @mousedown.prevent @click="$emit('zoom-in')" title="Zoom In (Ctrl/Cmd+=)">+</button>
    </div>

    <span class="tb-sep"></span>

    <button
      type="button"
      class="tb tb-compact"
      :class="{ active: showPalette }"
      @mousedown.prevent
      @click="$emit('execute-command', 'view.toggle_palette')"
      title="Hieroglyphic Palette (Ctrl/Cmd+U)"
    >Palette</button>
  </div>
</template>

<script setup>
import { computed, nextTick, onUnmounted, ref } from 'vue'
import JSeshToolbarIcon from './JSeshToolbarIcon.vue'
import LineAlignmentIcon from './LineAlignmentIcon.vue'

const props = defineProps({
  wysiwygState: { type: Object, required: true },
  justified: { type: Boolean, default: false },
  arrowKeyPolicy: { type: String, default: 'VISUAL' },
  editorArrowDirection: { type: String, default: 'LEFT_TO_RIGHT' },
  editorArrowOrientation: { type: String, default: 'HORIZONTAL' },
  zoom: { type: Number, default: 1.0 },
  showPalette: { type: Boolean, default: false },
  isDark: { type: Boolean, default: false },
})

const emit = defineEmits([
  'set-input-mode',
  'line-number-click',
  'set-line-alignment',
  'toggle-justified',
  'execute-command',
  'toggle-arrow-direction',
  'toggle-arrow-orientation',
  'zoom-out',
  'zoom-reset',
  'zoom-in',
])

const alignmentOptions = [
  { value: 'START', label: 'Start' },
  { value: 'CENTER', label: 'Centred' },
  { value: 'END', label: 'End' },
]

const alignTriggerRef = ref(null)
const alignMenuRef = ref(null)
const alignMenuOpen = ref(false)
const alignMenuStyle = ref({})

const currentAlignment = computed(() => {
  const val = props.wysiwygState?.lineAlignment
  return val === undefined ? 'START' : val
})

const effectiveRightToLeft = computed(() => !!props.wysiwygState?.caretRightToLeft)
const effectiveVertical = computed(() => !!props.wysiwygState?.caretVertical)

const alignmentLabel = computed(() => (effectiveVertical.value ? 'Column:' : 'Line:'))
const alignmentTooltip = computed(() =>
  effectiveVertical.value
    ? 'Alignment of the current column, or of the selected columns'
    : 'Alignment of the current line, or of the selected lines',
)

const currentAlignmentLabel = computed(() => {
  if (!currentAlignment.value) return '—'
  if (currentAlignment.value === 'JUSTIFY') return 'Justified'
  const match = alignmentOptions.find((opt) => opt.value === currentAlignment.value)
  return match ? match.label : 'Start'
})

const positionAlignMenu = async () => {
  await nextTick()
  const rect = alignTriggerRef.value?.getBoundingClientRect()
  if (!rect) return
  const menuWidth = alignMenuRef.value?.getBoundingClientRect()?.width || 136
  const left = Math.max(8, Math.min(window.innerWidth - menuWidth - 8, rect.left))
  const top = Math.min(window.innerHeight - 150, rect.bottom + 4)
  alignMenuStyle.value = {
    left: `${Math.round(left)}px`,
    top: `${Math.round(top)}px`,
  }
}

const onWindowKeydown = (e) => {
  if (alignMenuOpen.value && e.key === 'Escape') {
    e.preventDefault()
    e.stopPropagation()
    closePopups()
  }
}

const closePopups = () => {
  if (!alignMenuOpen.value) return
  alignMenuOpen.value = false
  window.removeEventListener('keydown', onWindowKeydown, true)
}

const toggleAlignMenu = async () => {
  if (alignMenuOpen.value) {
    closePopups()
    return
  }
  alignMenuOpen.value = true
  window.addEventListener('keydown', onWindowKeydown, true)
  await positionAlignMenu()
}

const chooseAlignment = (value) => {
  closePopups()
  emit('set-line-alignment', value)
}

onUnmounted(() => {
  window.removeEventListener('keydown', onWindowKeydown, true)
})

defineExpose({ closePopups })
</script>
