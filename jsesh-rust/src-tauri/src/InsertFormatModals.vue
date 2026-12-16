<template>
  <!-- 1. Rotation Modal -->
  <div v-if="rotationModal.visible" class="about-backdrop" @click.self="$emit('close', 'rotation')">
    <section class="preferences-dialog compact-modal" role="dialog" aria-modal="true" aria-labelledby="rotation-modal-title" @keydown.esc.stop="$emit('close', 'rotation')">
      <button class="about-close" aria-label="Close Rotation" @click="$emit('close', 'rotation')">×</button>
      <h2 id="rotation-modal-title">Sign Rotation</h2>
      <div class="modal-grid-4">
        <button
          v-for="angle in rotationAngles"
          :key="angle"
          type="button"
          class="grid-cell-btn"
          :class="{ active: Number(localRotation) === angle }"
          @click="$emit('submit-rotation', angle)"
        >{{ angle }}°</button>
      </div>
      <form class="preferences-content" @submit.prevent="$emit('submit-rotation', localRotation)">
        <label>Custom angle (0–359°)
          <input ref="rotationInputRef" v-model.number="localRotation" type="number" min="0" max="359" step="1" />
        </label>
        <div class="preferences-actions">
          <button type="button" class="tb" @click="$emit('close', 'rotation')">Cancel</button>
          <button type="submit" class="tb primary">Apply</button>
        </div>
      </form>
    </section>
  </div>

  <!-- 2. Shading Modal -->
  <div v-if="shadingModal.visible" class="about-backdrop" @click.self="$emit('close', 'shading')">
    <section class="preferences-dialog compact-modal" role="dialog" aria-modal="true" aria-labelledby="shading-modal-title" @keydown.esc.stop="$emit('close', 'shading')">
      <button class="about-close" aria-label="Close Shading" @click="$emit('close', 'shading')">×</button>
      <h2 id="shading-modal-title">{{ shadingModal.mode === 'sign' ? 'Sign Shading' : 'Quadrat Shading' }}</h2>
      <div class="modal-grid-4">
        <button
          v-for="choice in shadingChoices"
          :key="choice.mask"
          type="button"
          class="shading-cell-btn"
          :title="choice.label"
          @click="$emit('submit-shading', choice.mask)"
        >
          <svg viewBox="0 0 24 24" class="shading-mini-svg" aria-hidden="true">
            <rect x="1" y="1" width="10" height="10" :fill="(choice.mask & 1) ? 'currentColor' : 'none'" stroke="currentColor" stroke-width="1" />
            <rect x="13" y="1" width="10" height="10" :fill="(choice.mask & 2) ? 'currentColor' : 'none'" stroke="currentColor" stroke-width="1" />
            <rect x="1" y="13" width="10" height="10" :fill="(choice.mask & 4) ? 'currentColor' : 'none'" stroke="currentColor" stroke-width="1" />
            <rect x="13" y="13" width="10" height="10" :fill="(choice.mask & 8) ? 'currentColor' : 'none'" stroke="currentColor" stroke-width="1" />
          </svg>
          <span>{{ choice.digits ? (shadingModal.mode === 'sign' ? '\\shading' + choice.digits : '#' + choice.digits) : 'Clear' }}</span>
        </button>
      </div>
      <div class="preferences-actions">
        <button type="button" class="tb" @click="$emit('close', 'shading')">Cancel</button>
      </div>
    </section>
  </div>

  <!-- 3. Insert / Edit Zone Modal -->
  <div v-if="zoneModal.visible" class="about-backdrop" @click.self="$emit('close', 'zone')">
    <section class="preferences-dialog compact-modal-wide" role="dialog" aria-modal="true" aria-labelledby="zone-modal-title" @keydown.esc.stop="$emit('close', 'zone')">
      <button class="about-close" :aria-label="localZone.mode === 'edit' ? 'Close Edit Zone' : 'Close Insert Zone'" @click="$emit('close', 'zone')">×</button>
      <h2 id="zone-modal-title">{{ localZone.mode === 'edit' ? 'Edit Zone' : 'Insert Zone' }}</h2>
      <form class="preferences-content" @submit.prevent="$emit('submit-zone', { ...localZone })">
        <label v-if="localZone.mode !== 'edit'">Zone MdC content
          <textarea ref="zoneInputRef" v-model="localZone.content" class="mdc-textarea modal-mdc-input" rows="3"></textarea>
        </label>
        <div class="preferences-grid">
          <label>Layout
            <select v-model="localZone.layout">
              <option value="lines">Horizontal (lines)</option>
              <option value="columns">Vertical (columns)</option>
            </select>
          </label>
          <label>Direction
            <select v-model="localZone.dir">
              <option value="lr">Left to Right (lr)</option>
              <option value="rl">Right to Left (rl)</option>
            </select>
          </label>
        </div>
        <label>Scale (%)
          <input v-model.number="localZone.scale" type="number" min="10" max="500" step="5" />
        </label>
        <div class="preferences-grid">
          <label class="preferences-check"><input v-model="localZone.frame" type="checkbox" /> Draw frame</label>
          <label class="preferences-check"><input v-model="localZone.fill" type="checkbox" /> Fill tab cell</label>
        </div>
        <div class="preferences-actions">
          <button type="button" class="tb" @click="$emit('close', 'zone')">Cancel</button>
          <button type="submit" class="tb primary">{{ localZone.mode === 'edit' ? 'Apply' : 'Insert Zone' }}</button>
        </div>
      </form>
    </section>
  </div>

  <!-- 4. Insert Haplography / Lacuna Modal -->
  <div v-if="annotationModal.visible" class="about-backdrop" @click.self="$emit('close', 'annotation')">
    <section class="preferences-dialog compact-modal" role="dialog" aria-modal="true" aria-labelledby="annotation-modal-title" @keydown.esc.stop="$emit('close', 'annotation')">
      <button class="about-close" aria-label="Close Annotation" @click="$emit('close', 'annotation')">×</button>
      <h2 id="annotation-modal-title">{{ localAnnotation.kind === 'lacuna' ? 'Insert Lacuna' : 'Insert Haplography' }}</h2>
      <form class="preferences-content" @submit.prevent="$emit('submit-annotation', { ...localAnnotation })">
        <label class="preferences-check">
          <input v-model="localAnnotation.fill" type="checkbox" />
          Fill available space (<code>size=fill</code>)
        </label>
        <label>Size (% of quadrat)
          <input ref="annotationInputRef" v-model.number="localAnnotation.size" type="number" min="10" max="1000" step="10" :disabled="localAnnotation.fill" />
        </label>
        <div class="preferences-actions">
          <button type="button" class="tb" @click="$emit('close', 'annotation')">Cancel</button>
          <button type="submit" class="tb primary">Insert</button>
        </div>
      </form>
    </section>
  </div>

  <!-- 5. Insert Short Text Modal -->
  <div v-if="shortTextModal.visible" class="about-backdrop" @click.self="$emit('close', 'shortText')">
    <section class="preferences-dialog compact-modal" role="dialog" aria-modal="true" aria-labelledby="short-text-modal-title" @keydown.esc.stop="$emit('close', 'shortText')">
      <button class="about-close" aria-label="Close Short Text" @click="$emit('close', 'shortText')">×</button>
      <h2 id="short-text-modal-title">Insert Short Alphabetic Text</h2>
      <form class="preferences-content" @submit.prevent="$emit('submit-short-text', { ...localShortText })">
        <label>Script style
          <select v-model="localShortText.script">
            <option value="l">Latin (+l)</option>
            <option value="i">Italic (+i)</option>
            <option value="b">Bold (+b)</option>
            <option value="t">Transliteration (+t)</option>
          </select>
        </label>
        <label>Text
          <input ref="shortTextInputRef" v-model="localShortText.text" type="text" placeholder="Enter short text..." />
        </label>
        <div class="preferences-actions">
          <button type="button" class="tb" @click="$emit('close', 'shortText')">Cancel</button>
          <button type="submit" class="tb primary" :disabled="!localShortText.text">Insert</button>
        </div>
      </form>
    </section>
  </div>

  <!-- 6. Philology Start/End Markers & Arrows Modal -->
  <div v-if="philologyModal.visible" class="about-backdrop" @click.self="$emit('close', 'philology')">
    <section class="preferences-dialog compact-modal-wide" role="dialog" aria-modal="true" aria-labelledby="philology-modal-title" @keydown.esc.stop="$emit('close', 'philology')">
      <button class="about-close" aria-label="Close Philology Markers" @click="$emit('close', 'philology')">×</button>
      <h2 id="philology-modal-title">Philological Markers &amp; Arrows</h2>
      <div class="preferences-content">
        <h3>Start / End Markers</h3>
        <div class="philology-pairs-list">
          <div v-for="pair in philologyMarkerPairs" :key="pair.label" class="philology-pair-row">
            <span>{{ pair.label }}</span>
            <div class="philology-pair-btns">
              <button type="button" class="tb" @click="$emit('insert-philology-marker', pair.start)">{{ pair.start }}</button>
              <button type="button" class="tb" @click="$emit('insert-philology-marker', pair.end)">{{ pair.end }}</button>
            </div>
          </div>
        </div>
        <h3>Arrows (PF1–PF5)</h3>
        <div class="philology-arrows-row">
          <button
            v-for="arrow in arrows"
            :key="arrow.code"
            type="button"
            class="sign-btn arrow-btn"
            @click="$emit('insert-philology-arrow', arrow.code)"
          >
            <span v-if="arrow.svg" class="arrow-svg" v-html="arrow.svg"></span>
            <span v-else class="sign-glyph">{{ arrow.code }}</span>
            <span class="sign-code">{{ arrow.code }}</span>
          </button>
        </div>
      </div>
      <div class="preferences-actions">
        <button type="button" class="tb" @click="$emit('close', 'philology')">Close</button>
      </div>
    </section>
  </div>
</template>

<script setup>
import { nextTick, ref, watch } from 'vue'
import { ROTATION_ANGLES, SHADING_GRID_CHOICES } from './commands.js'

const props = defineProps({
  rotationModal: { type: Object, required: true },
  shadingModal: { type: Object, required: true },
  zoneModal: { type: Object, required: true },
  annotationModal: { type: Object, required: true },
  shortTextModal: { type: Object, required: true },
  philologyModal: { type: Object, required: true },
  philologyMarkerPairs: { type: Array, required: true },
  inTauri: { type: Boolean, default: false },
  renderMdcToSvg: { type: Function, required: true },
})

defineEmits([
  'close',
  'submit-rotation',
  'submit-shading',
  'submit-zone',
  'submit-annotation',
  'submit-short-text',
  'insert-philology-marker',
  'insert-philology-arrow',
])

const rotationAngles = ROTATION_ANGLES
const shadingChoices = SHADING_GRID_CHOICES

const rotationInputRef = ref(null)
const zoneInputRef = ref(null)
const annotationInputRef = ref(null)
const shortTextInputRef = ref(null)

const localRotation = ref(90)
const localZone = ref({ ...props.zoneModal })
const localAnnotation = ref({ ...props.annotationModal })
const localShortText = ref({ ...props.shortTextModal })
const arrows = ref(['PF1', 'PF2', 'PF3', 'PF4', 'PF5'].map(code => ({ code, svg: '' })))

watch(
  () => props.rotationModal.visible,
  (visible) => {
    if (!visible) return
    localRotation.value = props.rotationModal.angle ?? 90
    nextTick(() => {
      rotationInputRef.value?.focus()
      rotationInputRef.value?.select?.()
    })
  },
)

watch(
  () => props.zoneModal.visible,
  (visible) => {
    if (!visible) return
    localZone.value = { ...props.zoneModal }
    nextTick(() => {
      zoneInputRef.value?.focus()
      zoneInputRef.value?.select?.()
    })
  },
)

watch(
  () => props.annotationModal.visible,
  (visible) => {
    if (!visible) return
    localAnnotation.value = { ...props.annotationModal }
    nextTick(() => {
      annotationInputRef.value?.focus()
      annotationInputRef.value?.select?.()
    })
  },
)

watch(
  () => props.shortTextModal.visible,
  (visible) => {
    if (!visible) return
    localShortText.value = { ...props.shortTextModal }
    nextTick(() => {
      shortTextInputRef.value?.focus()
    })
  },
)

watch(
  () => props.philologyModal.visible,
  async (visible) => {
    if (!visible || !props.inTauri) return
    for (const arrow of arrows.value) {
      if (arrow.svg) continue
      try {
        arrow.svg = await props.renderMdcToSvg(arrow.code, 28)
      } catch {}
    }
  },
)
</script>
