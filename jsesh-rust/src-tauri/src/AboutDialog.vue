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
      <div class="about-header">
        <img class="about-icon" :src="appIcon" alt="" width="72" height="72" />
        <div>
          <h2 id="about-title" class="about-brand">Rsesh</h2>
          <p class="about-subtitle">{{ t('chrome.about.subtitle', 'Unofficial Rust port of JSesh') }}</p>
          <p class="about-version">{{ t('chrome.about.version', 'Version {0} · Rust + Tauri', appVersion) }}</p>
        </div>
      </div>
      <p>{{ t('chrome.about.description', 'A hieroglyphic text editor using the Manuel de Codage encoding.') }}</p>
      <p class="about-unofficial">{{ t('chrome.about.unofficial', 'Rsesh is not developed, endorsed or supported by the authors of JSesh. Please report its problems on its GitHub page, not to the JSesh project.') }}</p>
      <p>{{ t('chrome.about.credits', 'Rsesh is based on JSesh, primarily developed by Serge Rosmorduc. Most hieroglyph fonts were drawn by Serge J.-P. Thomas.') }}</p>
      <p>{{ t('chrome.about.license', 'JSesh source code is distributed under the CeCILL-C license.') }}</p>
      <div class="about-links">
        <a :href="repositoryUrl" @click.prevent="$emit('open-url', repositoryUrl)">{{ t('chrome.about.repository', 'Rsesh on GitHub') }}</a>
        <a :href="jseshUrl" @click.prevent="$emit('open-url', jseshUrl)">{{ t('chrome.about.website', 'JSesh website') }}</a>
      </div>
      <button class="about-done" @click="$emit('close')">{{ t('menuChanges.close', 'Close') }}</button>
    </section>
  </div>
</template>

<script setup>
import { t } from './i18n.js'
import appIcon from '../icons/128x128@2x.png'

const repositoryUrl = 'https://github.com/mnkhprre/Rsesh'
const jseshUrl = 'https://jsesh.qenherkhopeshef.org/'

defineProps({
  appVersion: { type: String, required: true },
})

defineEmits(['close', 'open-url'])
</script>
