<template>
  <div class="toolbar">
    <div class="tb-segmented" role="group" aria-label="Input Mode">
      <button
        type="button"
        class="tb tb-icon-btn"
        :class="{ active: (wysiwygState.inputMode || 'HIEROGLYPHS') === 'HIEROGLYPHS' }"
        @mousedown.prevent
        @click="$emit('set-input-mode', 'HIEROGLYPHS')"
        :title="`${t('edit.setModeHieroglyphs.Name', 'Hieroglyphic Text')} (Ctrl/Cmd+Shift+H)`"
      >
        <JSeshToolbarIcon name="hiero" />
      </button>
      <button
        type="button"
        class="tb tb-icon-btn"
        :class="{ active: wysiwygState.inputMode === 'LATIN' }"
        @mousedown.prevent
        @click="$emit('set-input-mode', 'LATIN')"
        :title="`${t('edit.setModeLatin.Name', 'Latin Text')} (Ctrl/Cmd+Shift+L)`"
      >
        <span class="tb-glyph-text">A</span>
      </button>
      <button
        type="button"
        class="tb tb-icon-btn"
        :class="{ active: wysiwygState.inputMode === 'ITALIC' }"
        @mousedown.prevent
        @click="$emit('set-input-mode', 'ITALIC')"
        :title="t('edit.setModeItalic.Name', 'Italic Text')"
      >
        <span class="tb-glyph-text tb-italic">I</span>
      </button>
      <button
        type="button"
        class="tb tb-icon-btn"
        :class="{ active: wysiwygState.inputMode === 'BOLD' }"
        @mousedown.prevent
        @click="$emit('set-input-mode', 'BOLD')"
        :title="t('edit.setModeBold.Name', 'Bold Text')"
      >
        <span class="tb-glyph-text tb-bold">B</span>
      </button>
      <button
        type="button"
        class="tb tb-icon-btn"
        :class="{ active: wysiwygState.inputMode === 'TRANSLITERATION' || wysiwygState.inputMode === 'UPPERCASE_TRANSLITERATION' }"
        @mousedown.prevent
        @click="$emit('set-input-mode', 'TRANSLITERATION')"
        :title="`${t('edit.setModeTranslit.Name', 'Transliteration')} (Ctrl/Cmd+Shift+T)`"
      >
        <span class="tb-glyph-text tb-translit">Tr</span>
      </button>
      <button
        type="button"
        class="tb tb-icon-btn"
        :class="{ active: wysiwygState.inputMode === 'LINE_NUMBER' }"
        @mousedown.prevent
        @click="$emit('line-number-click')"
        :title="t('edit.setModeLineNumber.Name', 'Line Numbers')"
      >
        <JSeshToolbarIcon name="linenumber" />
      </button>
    </div>

    <span class="tb-sep"></span>

    <div class="tb-group" role="group" :aria-label="t('groupMenu.text', 'Grouping')">
      <button
        type="button"
        class="tb tb-icon-btn"
        @mousedown.prevent
        @click="$emit('execute-command', 'group.horizontal')"
        :title="`${t('text.groupHorizontally.Name', 'Group Horizontally')} (Ctrl/Cmd+H)`"
      >
        <JSeshToolbarIcon name="grouph" />
      </button>
      <button
        type="button"
        class="tb tb-icon-btn"
        @mousedown.prevent
        @click="$emit('execute-command', 'group.vertical')"
        :title="`${t('text.groupVertically.Name', 'Group Vertically')} (Ctrl/Cmd+G)`"
      >
        <JSeshToolbarIcon name="groupv" />
      </button>
      <button
        type="button"
        class="tb tb-icon-btn"
        @mousedown.prevent
        @click="$emit('execute-command', 'group.ligature')"
        :title="`${t('text.groupAsInsertion.Name', 'Ligature')} (Ctrl/Cmd+L)`"
      >
        <JSeshToolbarIcon name="lig" />
      </button>
      <button
        type="button"
        class="tb tb-icon-btn"
        @mousedown.prevent
        @click="$emit('execute-command', 'group.explode')"
        :title="`${t('text.explodeGroup.Name', 'Explode Group')} (Ctrl/Cmd+Shift+E)`"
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
      :title="t('chrome.format.justify', 'Justify')"
      :aria-label="t('chrome.format.justify', 'Justify')"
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
      :title="t('arrowMode.mode.toolTipText', 'Switch logical arrow-key direction')"
    >{{ t('arrowMode.direction.label', 'Arrows:') }} {{ editorArrowDirection === 'LEFT_TO_RIGHT' ? 'LTR' : 'RTL' }}</button>

    <button
      v-if="arrowKeyPolicy === 'LOGICAL_SWITCHABLE'"
      type="button"
      class="tb tb-compact"
      @mousedown.prevent
      @click="$emit('toggle-arrow-orientation')"
      :title="t('arrowMode.mode.toolTipText', 'Switch logical arrow-key orientation')"
    >{{ editorArrowOrientation === 'HORIZONTAL' ? t('zone.orientation.HORIZONTAL', 'Lines') : t('zone.orientation.VERTICAL', 'Columns') }}</button>

    <div class="zoom-controls" role="group" :aria-label="t('combobox.zoom.text', 'Zoom')">
      <button type="button" class="tb tb-zoom-step" @mousedown.prevent @click="$emit('zoom-out')" :title="`${t('view.zoomOut.text', 'Zoom Out')} (Ctrl/Cmd+-)`">−</button>
      <button type="button" class="tb zoom-label" @mousedown.prevent @click="$emit('zoom-reset')" :title="`${t('view.actualSize.text', 'Actual Size')} (Ctrl/Cmd+0)`">{{ Math.round(zoom * 100) }}%</button>
      <button type="button" class="tb tb-zoom-step" @mousedown.prevent @click="$emit('zoom-in')" :title="`${t('view.zoomIn.text', 'Zoom In')} (Ctrl/Cmd+=)`">+</button>
    </div>

    <span class="tb-sep"></span>

    <button
      type="button"
      class="tb tb-compact"
      :class="{ active: showPalette }"
      @mousedown.prevent
      @click="$emit('execute-command', 'view.toggle_palette')"
      :title="`${t('windows.toggleGlyphPalette.text', 'Palette')} (Ctrl/Cmd+U)`"
    >{{ t('windows.toggleGlyphPalette.text', 'Palette') }}</button>
  </div>
</template>

<script setup>
import { computed, nextTick, onUnmounted, ref } from 'vue'
import JSeshToolbarIcon from './JSeshToolbarIcon.vue'
import LineAlignmentIcon from './LineAlignmentIcon.vue'
import { t } from './i18n.js'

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

const alignmentOptions = computed(() => [
  { value: 'START', label: t('lineAlignment.start', 'Start') },
  { value: 'CENTER', label: t('lineAlignment.center', 'Centred') },
  { value: 'END', label: t('lineAlignment.end', 'End') },
])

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

const alignmentLabel = computed(() => (effectiveVertical.value ? t('columnAlignment.label', 'Column:') : t('lineAlignment.label', 'Line:')))
const alignmentTooltip = computed(() =>
  effectiveVertical.value
    ? t('columnAlignment.toolTipText', 'Alignment of the current column, or of the selected columns')
    : t('lineAlignment.toolTipText', 'Alignment of the current line, or of the selected lines'),
)

const currentAlignmentLabel = computed(() => {
  if (!currentAlignment.value) return t('lineAlignment.mixed', '—')
  if (currentAlignment.value === 'JUSTIFY') return t('lineAlignment.justify', 'Justified')
  const match = alignmentOptions.value.find((opt) => opt.value === currentAlignment.value)
  return match ? match.label : t('lineAlignment.start', 'Start')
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
