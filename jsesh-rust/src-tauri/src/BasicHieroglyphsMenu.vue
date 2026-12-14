<template>
  <div class="basic-hiero-anchor" @click.stop>
    <button
      ref="triggerRef"
      type="button"
      class="status-hiero-btn"
      :class="{ active: menuOpen }"
      @mousedown.prevent
      @click="toggle"
      title="Basic Hieroglyphs"
      aria-haspopup="menu"
      :aria-expanded="menuOpen"
    >Basic Hieroglyphs</button>

    <Teleport to="body">
      <div
        v-if="menuOpen"
        ref="popupRef"
        class="basic-hiero-popup"
        :class="{ 'theme-dark': isDark }"
        :style="popupStyle"
        role="menu"
        aria-label="Basic Hieroglyphs"
        @click.stop
        @mousedown.prevent
      >
        <div class="basic-hiero-grid">
          <button
            v-for="group in groups"
            :key="group.id"
            type="button"
            class="basic-hiero-family"
            :class="{ active: activeGroupId === group.id }"
            role="menuitem"
            aria-haspopup="menu"
            @mouseenter="openSubmenu(group, $event)"
            @click="openSubmenu(group, $event)"
          >
            <span class="basic-hiero-family-label">{{ group.label }}</span>
            <span class="basic-hiero-arrow" aria-hidden="true">▸</span>
          </button>
        </div>
      </div>

      <div
        v-if="menuOpen && activeGroup"
        ref="submenuRef"
        class="basic-hiero-submenu"
        :class="{ 'theme-dark': isDark }"
        :style="submenuStyle"
        role="menu"
        :aria-label="activeGroup.label"
        @click.stop
        @mousedown.prevent
      >
        <div class="basic-hiero-submenu-header">
          <span>{{ activeGroup.label }}</span>
          <span class="basic-hiero-submenu-count">{{ activeGroup.codes.length }}</span>
        </div>
        <div class="basic-hiero-signs">
          <button
            v-for="code in activeGroup.codes"
            :key="code"
            type="button"
            class="basic-hiero-sign-btn"
            :title="signTooltip(code)"
            @mouseenter="$emit('hover-sign', code)"
            @mouseleave="$emit('hover-sign', '')"
            @click="selectSign(code)"
          >
            <span v-if="glyphSvgs[code]" class="basic-hiero-sign-svg" v-html="glyphSvgs[code]"></span>
            <span v-else class="basic-hiero-sign-fallback">{{ code }}</span>
            <span class="basic-hiero-sign-code">{{ code }}</span>
          </button>
        </div>
      </div>
    </Teleport>
  </div>
</template>

<script setup>
import { computed, nextTick, onUnmounted, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'

const props = defineProps({
  inTauri: { type: Boolean, default: false },
  isDark: { type: Boolean, default: false },
  glyphFolder: { type: String, default: '' },
  families: { type: Array, default: () => [] },
  allSigns: { type: Array, default: () => [] },
})

const emit = defineEmits(['insert-sign', 'hover-sign'])

const triggerRef = ref(null)
const popupRef = ref(null)
const submenuRef = ref(null)

const menuOpen = ref(false)
const groups = ref([])
const groupsLoaded = ref(false)
const activeGroupId = ref('')
const popupStyle = ref({})
const submenuStyle = ref({})
const glyphSvgs = ref({})
const renderedGroups = new Set()

const signLookup = computed(() => {
  const map = new Map()
  for (const s of props.allSigns || []) {
    if (s?.code) map.set(s.code, s)
  }
  return map
})

const activeGroup = computed(() =>
  groups.value.find((g) => g.id === activeGroupId.value) || null,
)

const signTooltip = (code) => {
  const info = signLookup.value.get(code)
  if (!info) return code
  const parts = [code]
  if (info.values?.length) parts.push(info.values.slice(0, 4).join(', '))
  if (info.name_en && info.name_en !== code) parts.push(info.name_en)
  return parts.join(' — ')
}

const loadGroups = async () => {
  if (groupsLoaded.value) return
  if (props.inTauri) {
    try {
      const list = await invoke('list_basic_hieroglyph_groups')
      if (Array.isArray(list) && list.length > 0) {
        groups.value = list
        groupsLoaded.value = true
        return
      }
    } catch (error) {
      console.error('Failed to load basic hieroglyph groups:', error)
    }
  }
  // Browser fallback when running outside Tauri.
  groups.value = (props.families || []).map(([code, desc]) => ({
    id: code,
    label: `${code}. ${desc}`,
    codes: (props.allSigns || [])
      .filter((s) => s.family === code && s.always_displayed)
      .map((s) => s.code),
  }))
  groupsLoaded.value = groups.value.length > 0
}

const ensureGroupGlyphs = async (group) => {
  if (!props.inTauri || !group || renderedGroups.has(group.id)) return
  const missing = group.codes.filter((code) => !glyphSvgs.value[code])
  if (missing.length === 0) {
    renderedGroups.add(group.id)
    return
  }
  try {
    const rendered = await invoke('render_sign_glyphs_batch', {
      codes: missing,
      userDir: props.glyphFolder || null,
    })
    if (rendered && typeof rendered === 'object') {
      glyphSvgs.value = { ...glyphSvgs.value, ...rendered }
    }
    renderedGroups.add(group.id)
  } catch (error) {
    console.error('Failed to render basic hieroglyph icons:', error)
  }
}

const positionPopup = async () => {
  await nextTick()
  const triggerRect = triggerRef.value?.getBoundingClientRect()
  const popupRect = popupRef.value?.getBoundingClientRect()
  if (!triggerRect) return
  const margin = 8
  const pw = popupRect?.width || 720
  const ph = popupRect?.height || 260
  const left = Math.max(
    margin,
    Math.min(window.innerWidth - pw - margin, triggerRect.right - pw),
  )
  const top = Math.max(margin, triggerRect.top - ph - 4)
  popupStyle.value = {
    left: `${Math.round(left)}px`,
    top: `${Math.round(top)}px`,
  }
}

const positionSubmenu = async (anchorEl) => {
  await nextTick()
  const popupRect = popupRef.value?.getBoundingClientRect()
  const subRect = submenuRef.value?.getBoundingClientRect()
  const itemRect = anchorEl?.getBoundingClientRect()
  if (!popupRect) return
  const margin = 8
  const sw = subRect?.width || 356
  const sh = subRect?.height || 280
  const vw = window.innerWidth
  const vh = window.innerHeight

  // Prefer opening directly above the 3-column popup aligned with the hovered item,
  // or to the left if there is generous horizontal room and little vertical room above.
  const spaceAbove = popupRect.top - margin - 6
  const spaceLeft = popupRect.left - margin - 6
  const spaceRight = vw - popupRect.right - margin - 6

  let left
  let top
  let maxHeight

  if (spaceAbove >= Math.min(sh, 180)) {
    const targetX = itemRect ? itemRect.left : popupRect.left
    left = Math.max(margin, Math.min(vw - sw - margin, targetX))
    maxHeight = Math.max(160, Math.min(vh - 2 * margin, spaceAbove))
    const actualH = Math.min(sh, maxHeight)
    top = Math.max(margin, popupRect.top - actualH - 6)
  } else if (spaceLeft >= sw) {
    left = popupRect.left - sw - 6
    maxHeight = vh - 2 * margin
    top = Math.max(margin, Math.min(vh - Math.min(sh, maxHeight) - margin, itemRect?.top ?? popupRect.top))
  } else if (spaceRight >= sw) {
    left = popupRect.right + 6
    maxHeight = vh - 2 * margin
    top = Math.max(margin, Math.min(vh - Math.min(sh, maxHeight) - margin, itemRect?.top ?? popupRect.top))
  } else {
    left = Math.max(margin, Math.min(vw - sw - margin, (vw - sw) / 2))
    maxHeight = Math.max(160, vh - 2 * margin)
    top = margin
  }

  submenuStyle.value = {
    left: `${Math.round(left)}px`,
    top: `${Math.round(top)}px`,
    maxHeight: `${Math.round(maxHeight)}px`,
  }
}

const openSubmenu = async (group, event) => {
  if (!group) return
  const anchor = event?.currentTarget
  const changed = activeGroupId.value !== group.id
  activeGroupId.value = group.id
  if (changed) {
    emit('hover-sign', '')
  }
  ensureGroupGlyphs(group)
  await positionSubmenu(anchor)
}

const selectSign = (code) => {
  emit('hover-sign', '')
  close()
  emit('insert-sign', code)
}

const onWindowKeydown = (e) => {
  if (!menuOpen.value) return
  if (e.key === 'Escape') {
    e.preventDefault()
    e.stopPropagation()
    if (activeGroupId.value) {
      activeGroupId.value = ''
      emit('hover-sign', '')
    } else {
      close()
    }
  }
}

const onWindowResize = () => {
  if (menuOpen.value) {
    positionPopup()
  }
}

const open = async () => {
  await loadGroups()
  menuOpen.value = true
  activeGroupId.value = ''
  window.addEventListener('keydown', onWindowKeydown, true)
  window.addEventListener('resize', onWindowResize)
  await positionPopup()
}

const close = () => {
  if (!menuOpen.value) return
  menuOpen.value = false
  activeGroupId.value = ''
  emit('hover-sign', '')
  window.removeEventListener('keydown', onWindowKeydown, true)
  window.removeEventListener('resize', onWindowResize)
}

const toggle = () => {
  if (menuOpen.value) close()
  else open()
}

watch(
  () => props.glyphFolder,
  () => {
    glyphSvgs.value = {}
    renderedGroups.clear()
  },
)

onUnmounted(() => {
  window.removeEventListener('keydown', onWindowKeydown, true)
  window.removeEventListener('resize', onWindowResize)
})

defineExpose({ open, close, toggle })
</script>
