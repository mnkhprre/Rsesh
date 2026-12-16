<template>
  <div
    v-if="visible"
    class="context-menu"
    :style="{ left: x + 'px', top: y + 'px' }"
    @click.stop
  >
    <template v-if="hasSignAtCaret">
      <button @click="$emit('run-command', 'format.reverse_sign')">Reverse Sign</button>
      <div class="menu-submenu">
        <button>Size ▸</button>
        <div class="menu-submenu-items">
          <button v-for="pct in [240, 200, 150, 120, 100, 80, 70, 50, 35, 25]" :key="pct" @click="$emit('run-command', `format.size.${pct}`)">{{ pct }}%</button>
        </div>
      </div>
      <div class="menu-submenu">
        <button>Rotation ▸</button>
        <div class="menu-submenu-items">
          <button v-for="deg in [0, 45, 90, 135, 180, 225, 270, 315]" :key="deg" @click="$emit('run-rotation', deg)">{{ deg }}°</button>
          <hr />
          <button @click="$emit('run-command', 'format.rotation')">Other…</button>
        </div>
      </div>
      <button @click="$emit('run-command', 'format.shading')">Shading…</button>
      <button @click="$emit('run-command', 'format.sign_shading')">Sign Shading…</button>
      <button @click="$emit('run-command', 'format.paint_red')">Paint in Red</button>
      <button @click="$emit('run-command', 'format.paint_black')">Paint in Black</button>
      <hr />
    </template>
    <button @click="$emit('run-command', 'insert.choose_sign')">Choose Sign from List…</button>
    <hr />
    <button @click="$emit('run-command', 'group.horizontal')">Group Horizontally</button>
    <button @click="$emit('run-command', 'group.vertical')">Group Vertically</button>
    <button @click="$emit('run-command', 'group.center_vertically')">Center Vertically</button>
    <button @click="$emit('run-command', 'group.insert')">Insert</button>
    <button @click="$emit('run-command', 'group.ligature')">Ligature</button>
    <button @click="$emit('run-command', 'group.explode')">Explode</button>
    <button @click="$emit('run-command', 'group.edit_group')">Edit Group…</button>
    <template v-if="inZone">
      <hr />
      <button @click="$emit('run-command', 'group.edit_zone')">Edit Zone…</button>
      <button @click="$emit('run-command', 'group.unwrap_zone')">Unwrap Zone</button>
      <button @click="$emit('run-command', 'group.select_current_zone')">Select Current Zone</button>
      <button @click="$emit('run-command', 'group.move_to_parent_zone')">Move to Parent Zone</button>
    </template>
    <hr />
    <button :disabled="!hasSelection" @click="$emit('run-command', 'edit.cut')">Cut</button>
    <button :disabled="!canCopy" @click="$emit('run-command', 'edit.copy')">Copy</button>
    <div class="menu-submenu">
      <button>Copy as ▸</button>
      <div class="menu-submenu-items">
        <button @click="$emit('run-command', 'edit.copy_as.pdf')">PDF</button>
        <button @click="$emit('run-command', 'edit.copy_as.rtf')">RTF</button>
        <button @click="$emit('run-command', 'edit.copy_as.svg')">SVG</button>
        <button @click="$emit('run-command', 'edit.copy_as.png')">PNG Image</button>
        <button @click="$emit('run-command', 'edit.copy_as.mdc')">MdC</button>
        <button @click="$emit('run-command', 'edit.copy_as.unicode')">Plain Unicode</button>
        <button @click="$emit('run-command', 'edit.copy_as.unicode17')">Unicode V17</button>
      </div>
    </div>
    <button @click="$emit('run-command', 'edit.paste')">Paste</button>
  </div>
</template>

<script setup>
defineProps({
  visible: { type: Boolean, required: true },
  x: { type: Number, required: true },
  y: { type: Number, required: true },
  hasSignAtCaret: { type: Boolean, default: false },
  inZone: { type: Boolean, default: false },
  hasSelection: { type: Boolean, default: false },
  canCopy: { type: Boolean, default: false },
})

defineEmits(['run-command', 'run-rotation'])
</script>
