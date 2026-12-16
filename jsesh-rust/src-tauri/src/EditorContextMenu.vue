<template>
  <div
    v-if="visible"
    class="context-menu"
    :style="{ left: x + 'px', top: y + 'px' }"
    @click.stop
  >
    <template v-if="hasSignAtCaret">
      <button @click="$emit('run-command', 'format.reverse_sign')">{{ t('sign.reverseSign.Name', 'Reverse Sign') }}</button>
      <div class="menu-submenu">
        <button>{{ t('sign.size.text', 'Size') }} ▸</button>
        <div class="menu-submenu-items">
          <button v-for="pct in [240, 200, 150, 120, 100, 80, 70, 50, 35, 25]" :key="pct" @click="$emit('run-command', `format.size.${pct}`)">{{ pct }}%</button>
        </div>
      </div>
      <div class="menu-submenu">
        <button>{{ t('sign.rotate.text', 'Rotation') }} ▸</button>
        <div class="menu-submenu-items">
          <button v-for="deg in [0, 45, 90, 135, 180, 225, 270, 315]" :key="deg" @click="$emit('run-rotation', deg)">{{ deg }}°</button>
          <hr />
          <button @click="$emit('run-command', 'format.rotation')">{{ t('sign.rotate.text', 'Other') }}…</button>
        </div>
      </div>
      <button @click="$emit('run-command', 'format.shading')">{{ t('text.shadingMenu.text', 'Shading…') }}</button>
      <button @click="$emit('run-command', 'format.sign_shading')">{{ t('sign.shadingMenu.text', 'Sign Shading…') }}</button>
      <button @click="$emit('run-command', 'format.paint_red')">{{ t('text.redZone.Name', 'Paint in Red') }}</button>
      <button @click="$emit('run-command', 'format.paint_black')">{{ t('text.blackZone.Name', 'Paint in Black') }}</button>
      <hr />
    </template>
    <button @click="$emit('run-command', 'insert.choose_sign')">{{ t('text.choosePossibility.Name', 'Choose Sign from List…') }}</button>
    <hr />
    <button @click="$emit('run-command', 'group.horizontal')">{{ t('text.groupHorizontally.Name', 'Group Horizontally') }}</button>
    <button @click="$emit('run-command', 'group.vertical')">{{ t('text.groupVertically.Name', 'Group Vertically') }}</button>
    <button @click="$emit('run-command', 'group.center_vertically')">{{ t('text.centerGroup.Name', 'Center Vertically') }}</button>
    <button @click="$emit('run-command', 'group.insert')">{{ t('insert.text', 'Insert') }}</button>
    <button @click="$emit('run-command', 'group.ligature')">{{ t('text.groupAsInsertion.Name', 'Ligature') }}</button>
    <button @click="$emit('run-command', 'group.explode')">{{ t('text.explodeGroup.Name', 'Explode') }}</button>
    <button @click="$emit('run-command', 'group.edit_group')">{{ t('text.editGroup.text', 'Edit Group…') }}</button>
    <template v-if="inZone">
      <hr />
      <button @click="$emit('run-command', 'group.edit_zone')">{{ t('text.editZone.text', 'Edit Zone…') }}</button>
      <button @click="$emit('run-command', 'group.unwrap_zone')">{{ t('text.unwrapZone.Name', 'Unwrap Zone') }}</button>
      <button @click="$emit('run-command', 'group.select_current_zone')">{{ t('text.selectCurrentZone.Name', 'Select Current Zone') }}</button>
      <button @click="$emit('run-command', 'group.move_to_parent_zone')">{{ t('text.moveToParentZone.Name', 'Move to Parent Zone') }}</button>
    </template>
    <hr />
    <button :disabled="!hasSelection" @click="$emit('run-command', 'edit.cut')">{{ t('edit.cut.Name', 'Cut') }}</button>
    <button :disabled="!canCopy" @click="$emit('run-command', 'edit.copy')">{{ t('edit.copy.Name', 'Copy') }}</button>
    <div class="menu-submenu">
      <button>{{ t('edit.copyAs.text', 'Copy as') }} ▸</button>
      <div class="menu-submenu-items">
        <button @click="$emit('run-command', 'edit.copy_as.pdf')">{{ t('edit.copyAsPDF.Name', 'PDF') }}</button>
        <button @click="$emit('run-command', 'edit.copy_as.rtf')">{{ t('edit.copyAsRTF.Name', 'RTF') }}</button>
        <button @click="$emit('run-command', 'edit.copy_as.svg')">SVG</button>
        <button @click="$emit('run-command', 'edit.copy_as.png')">{{ t('edit.copyAsBitmap.text', 'PNG Image') }}</button>
        <button @click="$emit('run-command', 'edit.copy_as.mdc')">{{ t('edit.copyAsMDC.Name', 'MdC') }}</button>
        <button @click="$emit('run-command', 'edit.copy_as.unicode')">{{ t('edit.copyAsUnicode.Name', 'Plain Unicode') }}</button>
        <button @click="$emit('run-command', 'edit.copy_as.unicode17')">{{ t('edit.copyAsUnicodeWithFormatControls.Name', 'Unicode V17') }}</button>
      </div>
    </div>
    <button @click="$emit('run-command', 'edit.paste')">{{ t('edit.paste.Name', 'Paste') }}</button>
  </div>
</template>

<script setup>
import { t } from './i18n.js'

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
