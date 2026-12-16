<template>
  <div class="about-backdrop" @click.self="$emit('close')">
    <section
      class="preferences-dialog glossary-dialog"
      role="dialog"
      aria-modal="true"
      aria-labelledby="glossary-title"
      @keydown.esc="$emit('close')"
    >
      <button class="about-close" :aria-label="t('menuChanges.close', 'Close')" @click="$emit('close')">×</button>
      <h2 id="glossary-title">{{ t('windows.toggleGlossaryEditor.text', 'Glossary') }}</h2>
      <form class="glossary-entry-form" @submit.prevent="addGlossaryEntry">
        <label>{{ t('chrome.glossary.key', 'Key') }}<input v-model="glossaryDraftKey" type="text" autocomplete="off" /></label>
        <label>{{ t('chrome.glossary.mdc', 'MdC') }}<textarea v-model="glossaryDraftMdc" class="mdc-textarea" rows="3"></textarea></label>
        <button class="tb primary" type="submit">{{ t('JGlossaryEditor.add.label', 'Add') }}</button>
      </form>
      <p v-if="glossaryError" class="preferences-error" role="alert">{{ glossaryError }}</p>
      <div class="glossary-entry-list">
        <div v-for="(entry, index) in entries" :key="`${entry.key}-${index}`" class="glossary-entry">
          <strong>{{ entry.key }}</strong>
          <code>{{ entry.mdc }}</code>
          <button class="tb" @click="removeGlossaryEntry(entry)">{{ t('JRemoveButtonCell.remove.label', 'Remove') }}</button>
        </div>
        <p v-if="entries.length === 0" class="preferences-note">{{ t('chrome.glossary.empty', 'The glossary is empty.') }}</p>
      </div>
      <div class="preferences-actions">
        <button class="tb" @click="$emit('close')">{{ t('menuChanges.close', 'Close') }}</button>
      </div>
    </section>
  </div>
</template>

<script setup>
import { ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { t } from './i18n.js'

const props = defineProps({
  entries: { type: Array, default: () => [] },
  initialMdc: { type: String, default: '' },
  initialError: { type: String, default: '' },
})

const emit = defineEmits(['close', 'update:entries'])

const glossaryDraftKey = ref('')
const glossaryDraftMdc = ref(props.initialMdc || '')
const glossaryError = ref(props.initialError || '')

watch(
  () => props.initialError,
  (val) => {
    glossaryError.value = val || ''
  },
)

const addGlossaryEntry = async () => {
  const key = glossaryDraftKey.value.replace(/[^a-zA-Z0-9]/g, '')
  const mdc = glossaryDraftMdc.value
  if (!key || !mdc.trim()) {
    glossaryError.value = t('chrome.glossary.validationError', 'Enter a key containing letters or digits and an MdC text.')
    return
  }
  try {
    const updated = await invoke('add_glossary_entry', { key, mdc })
    emit('update:entries', updated)
    glossaryDraftKey.value = ''
    glossaryDraftMdc.value = ''
    glossaryError.value = ''
  } catch (error) {
    console.error('Unable to add glossary entry:', error)
    glossaryError.value = t('chrome.glossary.addError', 'The glossary entry could not be added: {0}', error.message || error)
  }
}

const removeGlossaryEntry = async (entry) => {
  try {
    const updated = await invoke('remove_glossary_entry', {
      key: entry.key,
      mdc: entry.mdc,
    })
    emit('update:entries', updated)
  } catch (error) {
    console.error('Unable to remove glossary entry:', error)
    glossaryError.value = t('chrome.glossary.removeError', 'The glossary entry could not be removed: {0}', error.message || error)
  }
}
</script>
