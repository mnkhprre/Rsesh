<template>
  <div class="about-backdrop" @click.self="$emit('close')">
    <section
      class="preferences-dialog command-finder-dialog"
      role="dialog"
      aria-modal="true"
      aria-labelledby="cmd-finder-title"
      @keydown.esc.stop="$emit('close')"
    >
      <button class="about-close" :aria-label="t('menuChanges.close', 'Close')" @click="$emit('close')">×</button>
      <h2 id="cmd-finder-title">{{ t('findCommand.title', 'Find Command') }}</h2>
      <input
        ref="queryInput"
        v-model="query"
        type="text"
        class="finder-input"
        :placeholder="t('findCommand.prompt', 'Type a few words of the command, of its menu, or of its former menu:')"
        @keydown.down.prevent="moveSelection(1)"
        @keydown.up.prevent="moveSelection(-1)"
        @keydown.enter.prevent="runSelected"
      />
      <div class="finder-list" role="listbox">
        <button
          v-for="(cmd, idx) in filtered"
          :key="cmd.id"
          type="button"
          class="finder-item"
          :class="{ active: idx === selectedIndex }"
          @mouseenter="selectedIndex = idx"
          @click="runCommand(cmd.id)"
        >
          <span class="finder-main">
            <strong>{{ cmd.label }}</strong>
            <small class="finder-path">
              {{ cmd.menuPath }}
              <span v-if="cmd.matchedOldPath" class="finder-formerly"> · {{ t('findCommand.formerly', 'formerly: {0}', cmd.matchedOldPath) }}</span>
            </small>
          </span>
          <kbd v-if="cmd.shortcut" class="finder-shortcut">{{ cmd.shortcut }}</kbd>
        </button>
        <p v-if="filtered.length === 0" class="preferences-note">{{ t('findCommand.nothing', 'No command found.') }}</p>
      </div>
    </section>
  </div>
</template>

<script setup>
import { computed, nextTick, onMounted, ref, watch } from 'vue'
import { filterCommands } from './commands.js'
import { t, tNoColon } from './i18n.js'

const emit = defineEmits(['close', 'execute'])

const query = ref('')
const selectedIndex = ref(0)
const queryInput = ref(null)

const filtered = computed(() => filterCommands(query.value, t, tNoColon).slice(0, 60))

watch(filtered, () => {
  selectedIndex.value = 0
})

const moveSelection = (delta) => {
  const len = filtered.value.length
  if (len === 0) return
  selectedIndex.value = (selectedIndex.value + delta + len) % len
}

const runCommand = (id) => {
  emit('execute', id)
  emit('close')
}

const runSelected = () => {
  const cmd = filtered.value[selectedIndex.value]
  if (cmd) runCommand(cmd.id)
}

onMounted(() => {
  nextTick(() => queryInput.value?.focus())
})
</script>

<style scoped>
.command-finder-dialog { width: min(600px, calc(100vw - 32px)); }
.finder-input {
  width: 100%;
  box-sizing: border-box;
  padding: 8px 10px;
  margin-bottom: 10px;
  border: 1px solid #7f9db9;
  font-size: 13px;
}
.finder-list {
  max-height: 360px;
  overflow: auto;
  border: 1px solid #d4d0c8;
  background: #fff;
}
.finder-item {
  width: 100%;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 7px 10px;
  border: none;
  border-bottom: 1px solid #eee;
  background: transparent;
  text-align: left;
  cursor: pointer;
  color: #222;
}
.finder-item.active,
.finder-item:hover { background: #e8f0fb; }
.finder-main { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
.finder-path { color: #666; font-size: 11px; }
.finder-shortcut {
  padding: 2px 6px;
  border: 1px solid #ccc;
  border-radius: 3px;
  background: #f5f5f5;
  font-size: 11px;
  white-space: nowrap;
}
.finder-formerly { font-style: italic; }
:global(.theme-dark) .finder-input {
  background: #202124;
  color: #e8eaed;
  border-color: #666;
}
:global(.theme-dark) .finder-list {
  background: #202124;
  border-color: #555;
}
:global(.theme-dark) .finder-item {
  color: #e8eaed;
  border-bottom-color: #3c4043;
}
:global(.theme-dark) .finder-item.active,
:global(.theme-dark) .finder-item:hover { background: #315b91; }
:global(.theme-dark) .finder-path { color: #bdc1c6; }
:global(.theme-dark) .finder-shortcut {
  background: #292a2d;
  border-color: #555;
  color: #e8eaed;
}
</style>
