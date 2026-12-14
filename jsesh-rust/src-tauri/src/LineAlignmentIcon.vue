<template>
  <svg
    class="line-alignment-icon"
    viewBox="0 0 16 16"
    width="16"
    height="16"
    aria-hidden="true"
  >
    <rect
      v-for="(bar, idx) in bars"
      :key="idx"
      :x="bar.x"
      :y="bar.y"
      :width="bar.w"
      :height="bar.h"
      rx="0.4"
      fill="currentColor"
    />
  </svg>
</template>

<script setup>
import { computed } from 'vue'

const SIZE = 16
const WIDTH = SIZE - 2
const LENGTHS = [14, 9, 14, 7]

const props = defineProps({
  alignment: { type: String, default: null },
  rightToLeft: { type: Boolean, default: false },
  vertical: { type: Boolean, default: false },
})

// Exact geometry of Java's LineAlignmentIcon.paintIcon.
const bars = computed(() => {
  const align = props.alignment
  if (!align) return []
  return LENGTHS.map((baseLen, i) => {
    const length = align === 'JUSTIFY' ? WIDTH : baseLen
    let start = 0
    if (align === 'END') {
      start = WIDTH - length
    } else if (align === 'CENTER') {
      start = Math.trunc((WIDTH - length) / 2)
    }
    const across = 2 + 3 * i + Math.trunc(i / 2)
    if (props.vertical) {
      const x = props.rightToLeft ? SIZE - 2 - across : across
      return { x, y: 1 + start, w: 2, h: length }
    }
    const s = props.rightToLeft ? WIDTH - length - start : start
    return { x: 1 + s, y: across, w: length, h: 2 }
  })
})
</script>

<style scoped>
.line-alignment-icon {
  display: block;
  flex-shrink: 0;
}
</style>
