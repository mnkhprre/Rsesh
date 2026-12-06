<template>
  <div class="about-backdrop" @click.self="$emit('close')">
    <section
      class="preferences-dialog doc-resources-dialog"
      role="dialog"
      aria-modal="true"
      aria-labelledby="doc-resources-title"
      @keydown.esc.stop="$emit('close')"
    >
      <button class="about-close" aria-label="Close Document Resources" @click="$emit('close')">×</button>
      <h2 id="doc-resources-title">Document Resources…</h2>

      <div class="preferences-tabs" role="tablist">
        <button
          role="tab"
          :aria-selected="activeTab === 'signs'"
          :class="{ active: activeTab === 'signs' }"
          @click="activeTab = 'signs'"
        >Embedded Signs ({{ embeddedSigns.signs.length }})</button>
        <button
          role="tab"
          :aria-selected="activeTab === 'ids'"
          :class="{ active: activeTab === 'ids' }"
          @click="activeTab = 'ids'"
        >Sign IDs</button>
      </div>

      <div v-if="activeTab === 'signs'" class="preferences-content">
        <p class="preferences-note">
          Text-specific signs stored inside this document’s <code>++JSesh_embedded_sign_*</code> header (max ID: {{ embeddedSigns.max_id }}).
        </p>
        <div v-if="embeddedSigns.signs.length === 0" class="preferences-note">
          This document contains no embedded signs.
        </div>
        <div v-else class="embedded-sign-list">
          <div v-for="sign in embeddedSigns.signs" :key="sign.code" class="embedded-sign-row">
            <div>
              <strong>{{ sign.code }}</strong>
              <span v-if="sign.variant_of" class="muted"> (variant of {{ sign.variant_of }})</span>
              <div v-if="sign.description" class="muted">{{ sign.description }}</div>
            </div>
            <div class="row-actions">
              <button type="button" class="tb" @click="$emit('insert-sign', sign.code)">Insert</button>
              <button type="button" class="tb" @click="exportEmbeddedSvg(sign)">Export SVG</button>
              <button type="button" class="tb" @click="$emit('remove-embedded-sign', sign.code)">Remove</button>
            </div>
          </div>
        </div>
      </div>

      <div v-else class="preferences-content">
        <p class="preferences-note">
          Sign IDs (<code>\sidN</code>) uniquely identify hieroglyph occurrences in the document for external references.
        </p>
        <div class="defaults-actions">
          <button type="button" class="tb primary" @click="$emit('number-sign-ids')">Number Signs</button>
          <button type="button" class="tb" @click="$emit('strip-sign-ids')">Remove Sign IDs</button>
        </div>
      </div>

      <div class="preferences-actions">
        <button class="tb" @click="$emit('close')">Close</button>
      </div>
    </section>
  </div>
</template>

<script setup>
import { ref } from 'vue'

defineProps({
  embeddedSigns: {
    type: Object,
    default: () => ({ max_id: 0, signs: [] }),
  },
})

defineEmits(['close', 'insert-sign', 'remove-embedded-sign', 'number-sign-ids', 'strip-sign-ids'])

const activeTab = ref('signs')

const exportEmbeddedSvg = (sign) => {
  try {
    const svgText = atob(sign.svg || '')
    const blob = new Blob([svgText], { type: 'image/svg+xml;charset=utf-8' })
    const url = URL.createObjectURL(blob)
    const a = document.createElement('a')
    a.href = url
    a.download = `${sign.code}.svg`
    a.click()
    URL.revokeObjectURL(url)
  } catch (error) {
    console.error('Unable to decode embedded sign SVG:', error)
  }
}
</script>

<style scoped>
.doc-resources-dialog { width: min(560px, calc(100vw - 32px)); }
.embedded-sign-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
  max-height: 280px;
  overflow: auto;
  border: 1px solid #d4d0c8;
  padding: 8px;
  background: #fff;
}
.embedded-sign-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding-bottom: 6px;
  border-bottom: 1px solid #eee;
}
.embedded-sign-row:last-child { border-bottom: none; padding-bottom: 0; }
.row-actions, .defaults-actions { display: flex; gap: 6px; flex-wrap: wrap; }
.muted { color: #666; font-size: 11px; }
</style>
