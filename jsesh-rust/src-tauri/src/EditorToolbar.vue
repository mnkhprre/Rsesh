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
import JSeshToolbarIcon from './JSeshToolbarIcon.vue'

defineProps({
  wysiwygState: { type: Object, required: true },
  arrowKeyPolicy: { type: String, default: 'VISUAL' },
  editorArrowDirection: { type: String, default: 'LEFT_TO_RIGHT' },
  editorArrowOrientation: { type: String, default: 'HORIZONTAL' },
  zoom: { type: Number, default: 1.0 },
  showPalette: { type: Boolean, default: false },
})

defineEmits([
  'set-input-mode',
  'line-number-click',
  'execute-command',
  'toggle-arrow-direction',
  'toggle-arrow-orientation',
  'zoom-out',
  'zoom-reset',
  'zoom-in',
])
</script>
