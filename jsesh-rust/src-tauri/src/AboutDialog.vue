<template>
  <div class="about-backdrop" @click.self="$emit('close')">
    <section
      class="about-dialog"
      role="dialog"
      aria-modal="true"
      aria-labelledby="about-title"
      @keydown.esc="$emit('close')"
    >
      <button class="about-close" :aria-label="t('generic.cancel.text', 'Close')" @click="$emit('close')">×</button>
      <div class="about-brand">JSesh</div>
      <h2 id="about-title">{{ t('chrome.help.about', 'About JSesh') }}</h2>
      <p class="about-version">{{ t('chrome.about.version', 'Version {0} · Rust + Tauri', appVersion) }}</p>
      <p>{{ t('chrome.about.description', 'A hieroglyphic text editor using the Manuel de Codage encoding.') }}</p>
      <p>{{ t('chrome.about.credits', 'JSesh was primarily developed by Serge Rosmorduc. Most JSesh hieroglyph fonts were drawn by Serge J.-P. Thomas.') }}</p>
      <p>{{ t('chrome.about.license', 'JSesh source code is distributed under the CeCILL-C license.') }}</p>
      <a href="https://jsesh.qenherkhopeshef.org/" target="_blank" rel="noreferrer">{{ t('chrome.about.website', 'JSesh website') }}</a>
      <button class="about-done" @click="$emit('close')">{{ t('menuChanges.close', 'Close') }}</button>
    </section>
  </div>
</template>

<script setup>
import { t } from './i18n.js'

defineProps({
  appVersion: { type: String, required: true },
})

defineEmits(['close'])
</script>
