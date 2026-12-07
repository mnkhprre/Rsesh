<template>
  <div class="about-backdrop" @click.self="$emit('close')">
    <section
      class="about-dialog"
      role="dialog"
      aria-modal="true"
      aria-labelledby="about-title"
      @keydown.esc="$emit('close')"
    >
      <button class="about-close" aria-label="Close About JSesh" @click="$emit('close')">×</button>
      <div class="about-brand">JSesh</div>
      <h2 id="about-title">About JSesh</h2>
      <p class="about-version">Version {{ appVersion }} · Rust + Tauri</p>
      <p>A hieroglyphic text editor using the Manuel de Codage encoding.</p>
      <p>JSesh was primarily developed by Serge Rosmorduc. Most JSesh hieroglyph fonts were drawn by Serge J.-P. Thomas.</p>
      <p>JSesh source code is distributed under the CeCILL-C license.</p>
      <a href="https://jsesh.qenherkhopeshef.org/" target="_blank" rel="noreferrer">JSesh website</a>
      <button class="about-done" @click="$emit('close')">Close</button>
    </section>
  </div>
</template>

<script setup>
defineProps({
  appVersion: { type: String, required: true },
})

defineEmits(['close'])
</script>
