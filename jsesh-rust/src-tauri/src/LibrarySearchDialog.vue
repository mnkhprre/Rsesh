<template>
  <div class="about-backdrop" @click.self="$emit('close')">
    <section
      class="preferences-dialog library-dialog"
      role="dialog"
      aria-modal="true"
      aria-labelledby="library-dialog-title"
      @keydown.esc.stop="$emit('close')"
    >
      <button class="about-close" :aria-label="t('menuChanges.close', 'Close')" @click="$emit('close')">×</button>
      <h2 id="library-dialog-title">{{ title }}</h2>

      <template v-if="mode === 'templates'">
        <p class="preferences-note">{{ t('file.newFromTemplate.toolTipText', 'Choose a document layout template to start a new document.') }}</p>
        <div class="library-list">
          <button
            v-for="tpl in templates"
            :key="tpl.id"
            type="button"
            class="library-item"
            @click="$emit('select-template', tpl)"
          >
            <strong>{{ tpl.name }}</strong>
            <small>{{ tpl.description }}</small>
          </button>
          <p v-if="templates.length === 0" class="preferences-note">No templates available.</p>
        </div>
      </template>

      <template v-else-if="mode === 'corpus'">
        <input
          v-model="filterQuery"
          type="text"
          class="finder-input"
          :placeholder="t('file.textLibrary.search', 'Search:')"
        />
        <div class="library-list">
          <button
            v-for="item in filteredCorpus"
            :key="item.full_path"
            type="button"
            class="library-item"
            @click="$emit('open-file', item.full_path, item.name)"
          >
            <strong>{{ item.name }}</strong>
            <small>{{ item.relative_path }}</small>
          </button>
          <p v-if="filteredCorpus.length === 0" class="preferences-note">No corpus files match the filter.</p>
        </div>
      </template>

      <template v-else-if="mode === 'folder-search'">
        <div class="folder-search-controls">
          <div class="preferences-path">
            <input v-model="folderPath" type="text" placeholder="Folder to search (.gly, .hie, .mdc, .txt)" />
            <button type="button" class="tb" @click="$emit('browse-folder')">{{ t('generic.browse.text', 'Browse') }}…</button>
          </div>
          <div class="preferences-path">
            <input
              v-model="mdcQuery"
              type="text"
              placeholder="MdC query (e.g. Htp:t*p, <-, A1)"
              @keydown.enter.prevent="$emit('search-folder', { folder: folderPath, query: mdcQuery, mode: searchMode })"
            />
            <select v-model="searchMode" class="search-mode-select" :aria-label="t('generic.search.text', 'Search')">
              <option value="auto">Smart (Auto)</option>
              <option value="quadrat">{{ t('jsesh.search.matchLayout.text', 'Exact Quadrat') }}</option>
              <option value="signs">Sign Sequence</option>
              <option value="wildcard-exact">{{ t('jsesh.search.variant_level.exact_search', 'Wildcard (Exact)') }}</option>
              <option value="wildcard-variants">{{ t('jsesh.search.variant_level.full_variants', 'Wildcard + Variants') }}</option>
              <option value="plain-text">{{ t('jsesh.search.tab.label.simple_text', 'Plain Text') }}</option>
              <option value="raw-mdc">Raw MdC</option>
            </select>
            <button
              type="button"
              class="tb primary"
              :disabled="searching"
              @click="$emit('search-folder', { folder: folderPath, query: mdcQuery, mode: searchMode })"
            >{{ searching ? 'Searching…' : t('generic.search.text', 'Search') }}</button>
          </div>
        </div>
        <div class="library-list">
          <button
            v-for="(hit, idx) in searchHits"
            :key="`${hit.path}-${hit.line_number}-${idx}`"
            type="button"
            class="library-item"
            @click="$emit('open-file', hit.path, hit.file_name)"
          >
            <strong>{{ hit.file_name }} (line {{ hit.line_number }})</strong>
            <code>{{ hit.snippet }}</code>
          </button>
          <p v-if="!searching && searchHits.length === 0" class="preferences-note">
            Enter an MdC pattern and click Search.
          </p>
        </div>
      </template>

      <template v-else-if="mode === 'menu-guide'">
        <p class="preferences-note">
          {{ t('menuChanges.intro', 'The menus of JSesh have been reorganised, so that they are shorter. All the commands are still there, and no keyboard shortcut has changed. This table lists the former menu entries, and where they are now.') }}
        </p>
        <p class="preferences-note">
          {{ t('menuChanges.findCommand', 'Edit ▸ Find Command… (Ctrl/Cmd+Shift+K) also knows the former menus.', 'Ctrl/Cmd+Shift+K') }}
        </p>
        <div class="library-list">
          <table class="guide-table">
            <thead>
              <tr><th>{{ t('menuChanges.before', 'Before') }}</th><th>{{ t('menuChanges.now', 'Now') }}</th></tr>
            </thead>
            <tbody>
              <tr v-for="[oldPath, newPath] in guideRows" :key="oldPath">
                <td>{{ oldPath }}</td>
                <td><strong>{{ newPath }}</strong></td>
              </tr>
            </tbody>
          </table>
        </div>
      </template>

      <div class="preferences-actions">
        <button class="tb" @click="$emit('close')">{{ t('menuChanges.close', 'Close') }}</button>
      </div>
    </section>
  </div>
</template>

<script setup>
import { computed, ref, watch } from 'vue'
import { getLocalizedMenuGuideRows } from './commands.js'
import { t, tNoColon } from './i18n.js'

const props = defineProps({
  mode: { type: String, required: true },
  templates: { type: Array, default: () => [] },
  corpusFiles: { type: Array, default: () => [] },
  initialFolder: { type: String, default: '' },
  searchHits: { type: Array, default: () => [] },
  searching: { type: Boolean, default: false },
})

defineEmits(['close', 'select-template', 'open-file', 'browse-folder', 'search-folder'])

const filterQuery = ref('')
const folderPath = ref(props.initialFolder)
const mdcQuery = ref('')
const searchMode = ref('auto')
const guideRows = computed(() => getLocalizedMenuGuideRows(t, tNoColon))

watch(() => props.initialFolder, (value) => {
  if (value) folderPath.value = value
})

const title = computed(() => {
  if (props.mode === 'templates') return t('file.newFromTemplate.title', 'New from Template')
  if (props.mode === 'corpus') return t('file.textLibrary.title', 'JSesh Text Library')
  if (props.mode === 'folder-search') return t('edit.findInFolder.text', 'Find in Folder…')
  return t('menuChanges.title', 'Where Did My Menu Go?')
})

const filteredCorpus = computed(() => {
  const q = filterQuery.value.trim().toLowerCase()
  if (!q) return props.corpusFiles
  return props.corpusFiles.filter(f =>
    f.name.toLowerCase().includes(q) || f.relative_path.toLowerCase().includes(q)
  )
})
</script>

<style scoped>
.library-dialog { width: min(640px, calc(100vw - 32px)); }
.finder-input {
  width: 100%;
  box-sizing: border-box;
  padding: 7px 10px;
  margin-bottom: 10px;
  border: 1px solid #7f9db9;
}
.folder-search-controls { display: flex; flex-direction: column; gap: 8px; margin-bottom: 10px; }
.search-mode-select {
  padding: 4px 6px;
  border: 1px solid #7f9db9;
  background: #fff;
  color: #222;
  font-size: 12px;
}
:global(.theme-dark) .search-mode-select {
  background: #202124;
  color: #e8eaed;
  border-color: #666;
}
.library-list {
  max-height: 360px;
  overflow: auto;
  border: 1px solid #d4d0c8;
  background: #fff;
}
.library-item {
  width: 100%;
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding: 8px 10px;
  border: none;
  border-bottom: 1px solid #eee;
  background: transparent;
  text-align: left;
  cursor: pointer;
  color: #222;
}
.library-item:hover { background: #e8f0fb; }
.library-item small { color: #666; font-size: 11px; }
.library-item code { font-size: 11px; color: #333; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.guide-table { width: 100%; border-collapse: collapse; font-size: 12px; }
.guide-table th, .guide-table td { padding: 6px 8px; border-bottom: 1px solid #eee; text-align: left; }
.guide-table th { background: #f3f3f3; position: sticky; top: 0; }
:global(.theme-dark) .finder-input {
  background: #202124;
  color: #e8eaed;
  border-color: #666;
}
:global(.theme-dark) .library-list {
  background: #202124;
  border-color: #555;
}
:global(.theme-dark) .library-item {
  color: #e8eaed;
  border-bottom-color: #3c4043;
}
:global(.theme-dark) .library-item:hover { background: #315b91; }
:global(.theme-dark) .library-item small,
:global(.theme-dark) .library-item code { color: #bdc1c6; }
:global(.theme-dark) .guide-table th,
:global(.theme-dark) .guide-table td { border-bottom-color: #3c4043; color: #e8eaed; }
:global(.theme-dark) .guide-table th { background: #292a2d; }
</style>
