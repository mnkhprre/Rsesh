<template>
  <div
    class="app"
    :class="{ 'theme-dark': appPreferences.other.theme === 'DARK' }"
    @dragover.prevent="onDragOver"
    @drop.prevent="onDrop"
    @click="closeTransientPopups"
  >
    <input ref="glyFileInput" type="file" accept=".gly,.hie,.txt,.mdc" style="display:none" @change="onGlyFileSelected" />
    <input ref="importDocInput" type="file" accept=".pdf,.rtf" style="display:none" @change="onImportFileSelected" />

    <!-- Fallback 8-menu bar when running outside native Tauri window -->
    <div v-if="!inTauri" class="menubar">
      <div class="menu-group">
        <span class="menu-item">File</span>
        <div class="menu-dropdown">
          <button @click="executeCommand('file.new')">New</button>
          <button @click="executeCommand('file.new_from_template')">New from Template…</button>
          <button @click="executeCommand('file.open')">Open…</button>
          <div class="menu-submenu">
            <button :disabled="recentFiles.length === 0">Open Recent ▸</button>
            <div class="menu-submenu-items">
              <button v-if="recentFiles.length === 0" disabled>No recent files</button>
              <button v-for="path in recentFiles" :key="path" @click="openRecentFile(path)">{{ recentFileLabel(path) }}</button>
              <button @click="clearRecentFiles" :disabled="recentFiles.length === 0">Clear Recent Files</button>
            </div>
          </div>
          <button @click="executeCommand('file.import_pdf_rtf')">Import PDF / RTF…</button>
          <button @click="executeCommand('file.close')">Close</button>
          <button @click="executeCommand('file.save')">Save</button>
          <button @click="executeCommand('file.save_as')">Save As…</button>
          <button @click="executeCommand('file.export')">Export…</button>
          <button @click="executeCommand('file.export_again')">Export Again</button>
          <button @click="executeCommand('file.quick_pdf_export')">Quick PDF Export</button>
          <button @click="executeCommand('file.document_settings')">Document Settings…</button>
          <button @click="executeCommand('file.document_resources')">Document Resources…</button>
          <button @click="executeCommand('file.import_custom_sign')">Import Custom Sign…</button>
          <div class="menu-submenu">
            <button>Text Library ▸</button>
            <div class="menu-submenu-items">
              <button @click="executeCommand('file.browse_corpus')">Browse Corpus…</button>
              <button @click="executeCommand('file.export_text_library')">Export Text Library…</button>
            </div>
          </div>
          <button v-if="inTauri" @click="executeCommand('file.exit')">Exit</button>
        </div>
      </div>

      <div class="menu-group">
        <span class="menu-item">Edit</span>
        <div class="menu-dropdown">
          <button @click="executeCommand('edit.undo')" :disabled="!wysiwygState.canUndo">Undo</button>
          <button @click="executeCommand('edit.redo')" :disabled="!wysiwygState.canRedo">Redo</button>
          <button @click="executeCommand('edit.cut')">Cut</button>
          <button @click="executeCommand('edit.copy')">Copy</button>
          <div class="menu-submenu">
            <button>Copy as ▸</button>
            <div class="menu-submenu-items">
              <button @click="executeCommand('edit.copy_as.pdf')">PDF</button>
              <button @click="executeCommand('edit.copy_as.rtf')">RTF</button>
              <button @click="executeCommand('edit.copy_as.mdc')">MdC</button>
              <button @click="executeCommand('edit.copy_as.unicode')">Plain Unicode</button>
              <button @click="executeCommand('edit.copy_as.unicode17')">Unicode V17</button>
              <button @click="executeCommand('edit.copy_as.svg')">SVG</button>
              <button @click="executeCommand('edit.copy_as.png')">PNG Image</button>
              <button @click="executeCommand('edit.copy_size.small')">{{ copySize === 'small' ? '✓ ' : '' }}Size: Small</button>
              <button @click="executeCommand('edit.copy_size.large')">{{ copySize === 'large' ? '✓ ' : '' }}Size: Large</button>
              <button @click="executeCommand('edit.copy_size.wysiwyg')">{{ copySize === 'wysiwyg' ? '✓ ' : '' }}Size: WYSIWYG</button>
            </div>
          </div>
          <button @click="executeCommand('edit.paste')">Paste</button>
          <button @click="executeCommand('edit.delete')">Delete</button>
          <button @click="executeCommand('edit.select_all')">Select All</button>
          <button @click="executeCommand('edit.deselect_all')">Deselect All</button>
          <button @click="executeCommand('edit.find')">Find…</button>
          <button @click="executeCommand('edit.find_next')">Find Next</button>
          <button @click="executeCommand('edit.find_in_folder')">Find in Folder…</button>
          <button @click="executeCommand('edit.find_command')">Find Command… (Ctrl+Shift+K)</button>
          <button @click="executeCommand('edit.preferences')">Preferences…</button>
        </div>
      </div>

      <div class="menu-group">
        <span class="menu-item">View</span>
        <div class="menu-dropdown">
          <button @click="executeCommand('view.zoom_in')">Zoom In</button>
          <button @click="executeCommand('view.zoom_out')">Zoom Out</button>
          <button @click="executeCommand('view.zoom_actual')">Actual Size</button>
          <button @click="executeCommand('view.toggle_toolbar')">{{ showToolbar ? '✓ ' : '' }}Toolbar</button>
          <button @click="executeCommand('view.toggle_palette')">{{ showPalette ? '✓ ' : '' }}Hieroglyphic Palette</button>
          <button @click="executeCommand('view.toggle_mdc_bar')">{{ showMdcPanels ? '✓ ' : '' }}MdC / Model Panels</button>
          <button @click="executeCommand('view.toggle_kerning_marks')">{{ showKerningMarks ? '✓ ' : '' }}Kerning Marks</button>
          <button @click="executeCommand('view.toggle_tabs')">{{ showTabs ? '✓ ' : '' }}Tabs</button>
          <button @click="executeCommand('view.toggle_line_breaks')">{{ showLineBreaks ? '✓ ' : '' }}Line Breaks</button>
          <button @click="executeCommand('view.toggle_zone_limits')">{{ showZoneLimits ? '✓ ' : '' }}Zone Limits</button>
          <button @click="executeCommand('view.toggle_page_limits')">{{ showPageLimits ? '✓ ' : '' }}Page Limits</button>
          <button @click="executeCommand('view.toggle_wrap_lines')">{{ wrapLines ? '✓ ' : '' }}Wrap Lines</button>
          <button @click="executeCommand('view.toggle_inner_cursor')">{{ wysiwygState.innerCursor ? '✓ ' : '' }}Inner Cursor</button>
        </div>
      </div>

      <div class="menu-group">
        <span class="menu-item">Insert</span>
        <div class="menu-dropdown">
          <button @click="executeCommand('insert.choose_sign')">Choose Sign from List…</button>
          <div class="menu-submenu">
            <button>Input Mode ▸</button>
            <div class="menu-submenu-items">
              <button @click="executeCommand('insert.mode.hieroglyphs')">{{ (wysiwygState.inputMode || 'HIEROGLYPHS') === 'HIEROGLYPHS' ? '✓ ' : '' }}Hieroglyphs</button>
              <button @click="executeCommand('insert.mode.latin')">{{ wysiwygState.inputMode === 'LATIN' ? '✓ ' : '' }}Latin</button>
              <button @click="executeCommand('insert.mode.italic')">{{ wysiwygState.inputMode === 'ITALIC' ? '✓ ' : '' }}Italic</button>
              <button @click="executeCommand('insert.mode.bold')">{{ wysiwygState.inputMode === 'BOLD' ? '✓ ' : '' }}Bold</button>
              <button @click="executeCommand('insert.mode.transliteration')">{{ wysiwygState.inputMode === 'TRANSLITERATION' ? '✓ ' : '' }}Transliteration</button>
              <button @click="executeCommand('insert.mode.uppercase_transliteration')">{{ wysiwygState.inputMode === 'UPPERCASE_TRANSLITERATION' ? '✓ ' : '' }}Uppercase Transliteration</button>
              <button @click="executeCommand('insert.mode.line_number')">{{ wysiwygState.inputMode === 'LINE_NUMBER' ? '✓ ' : '' }}Line Number</button>
            </div>
          </div>
          <button @click="executeCommand('insert.space')">Space (..)</button>
          <button @click="executeCommand('insert.half_space')">Half Space (.)</button>
          <button @click="executeCommand('insert.line_break')">New Line (!)</button>
          <button @click="executeCommand('insert.page_break')">New Page (!!)</button>
          <button @click="executeCommand('insert.next_line_number')">Next Line Number</button>
          <button @click="executeCommand('insert.red_point')">Red Point (o)</button>
          <button @click="executeCommand('insert.black_point')">Black Point (O)</button>
          <button @click="executeCommand('insert.tab')">Tab (%tab)</button>
          <div class="menu-submenu">
            <button>Cartouche ▸</button>
            <div class="menu-submenu-items">
              <button @click="executeCommand('insert.cartouche.cartouche')">Cartouche</button>
              <div class="menu-submenu">
                <button>Cartouche Variants ▸</button>
                <div class="menu-submenu-items">
                  <button @click="executeCommand('insert.cartouche.c:1:1')">Start / Start (&lt;1-…-1&gt;)</button>
                  <button @click="executeCommand('insert.cartouche.c:2:1')">End / Start (&lt;2-…-1&gt;)</button>
                  <button @click="executeCommand('insert.cartouche.c:0:1')">Open / Start (&lt;0-…-1&gt;)</button>
                  <button @click="executeCommand('insert.cartouche.c:1:0')">Start / Open (&lt;1-…-0&gt;)</button>
                  <button @click="executeCommand('insert.cartouche.c:2:0')">End / Open (&lt;2-…-0&gt;)</button>
                  <button @click="executeCommand('insert.cartouche.c:0:2')">Open / End (&lt;0-…-2&gt;)</button>
                </div>
              </div>
              <button @click="executeCommand('insert.cartouche.serekh')">Serekh</button>
              <div class="menu-submenu">
                <button>Serekh Variants ▸</button>
                <div class="menu-submenu-items">
                  <button @click="executeCommand('insert.cartouche.s:2:1')">Reversed Serekh (&lt;s2-…-s1&gt;)</button>
                </div>
              </div>
              <button @click="executeCommand('insert.cartouche.hwt')">Hwt</button>
              <div class="menu-submenu">
                <button>Hwt Variants ▸</button>
                <div class="menu-submenu-items">
                  <button @click="executeCommand('insert.cartouche.h:1:2')">Hwt (h1–h2)</button>
                  <button @click="executeCommand('insert.cartouche.h:1:3')">Hwt (h1–h3)</button>
                  <button @click="executeCommand('insert.cartouche.h:1:1')">Hwt (h1–h1)</button>
                  <button @click="executeCommand('insert.cartouche.h:1:0')">Hwt (h1–h0)</button>
                  <button @click="executeCommand('insert.cartouche.h:2:1')">Hwt (h2–h1)</button>
                  <button @click="executeCommand('insert.cartouche.h:2:0')">Hwt (h2–h0)</button>
                  <button @click="executeCommand('insert.cartouche.h:3:1')">Hwt (h3–h1)</button>
                  <button @click="executeCommand('insert.cartouche.h:3:0')">Hwt (h3–h0)</button>
                  <button @click="executeCommand('insert.cartouche.h:0:2')">Hwt (h0–h2)</button>
                  <button @click="executeCommand('insert.cartouche.h:0:3')">Hwt (h0–h3)</button>
                  <button @click="executeCommand('insert.cartouche.h:0:1')">Hwt (h0–h1)</button>
                  <button @click="executeCommand('insert.cartouche.h:0:0')">Hwt (h0–h0)</button>
                </div>
              </div>
              <button @click="executeCommand('insert.cartouche.castle')">Enclosure (F)</button>
              <button @click="executeCommand('insert.cartouche.circular')">Circular Enclosure (G)</button>
            </div>
          </div>
          <div class="menu-submenu">
            <button>Philological Markers ▸</button>
            <div class="menu-submenu-items">
              <div class="menu-submenu">
                <button>Erased Signs ([[ / ]]) ▸</button>
                <div class="menu-submenu-items">
                  <button @click="executeCommand('insert.philology.erased.start')">Start ([[)</button>
                  <button @click="executeCommand('insert.philology.erased.end')">End (]])</button>
                </div>
              </div>
              <div class="menu-submenu">
                <button>Editor Addition ([&amp; / &amp;]) ▸</button>
                <div class="menu-submenu-items">
                  <button @click="executeCommand('insert.philology.editor.start')">Start ([&amp;)</button>
                  <button @click="executeCommand('insert.philology.editor.end')">End (&amp;])</button>
                </div>
              </div>
              <div class="menu-submenu">
                <button>Editor Superfluous ([{ / }]) ▸</button>
                <div class="menu-submenu-items">
                  <button @click="executeCommand('insert.philology.superfluous.start')">Start ([{)</button>
                  <button @click="executeCommand('insert.philology.superfluous.end')">End (}])</button>
                </div>
              </div>
              <div class="menu-submenu">
                <button>Previously Readable ([" / "]) ▸</button>
                <div class="menu-submenu-items">
                  <button @click="executeCommand('insert.philology.readable.start')">Start ([")</button>
                  <button @click="executeCommand('insert.philology.readable.end')">End ("])</button>
                </div>
              </div>
              <div class="menu-submenu">
                <button>Scribe Addition ([' / ']) ▸</button>
                <div class="menu-submenu-items">
                  <button @click="executeCommand('insert.philology.scribe.start')">Start ([')</button>
                  <button @click="executeCommand('insert.philology.scribe.end')">End ('])</button>
                </div>
              </div>
              <div class="menu-submenu">
                <button>Minor Addition ([( / )]) ▸</button>
                <div class="menu-submenu-items">
                  <button @click="executeCommand('insert.philology.minor.start')">Start ([( )</button>
                  <button @click="executeCommand('insert.philology.minor.end')">End ()])</button>
                </div>
              </div>
              <div class="menu-submenu">
                <button>Dubious ([? / ?]) ▸</button>
                <div class="menu-submenu-items">
                  <button @click="executeCommand('insert.philology.dubious.start')">Start ([?)</button>
                  <button @click="executeCommand('insert.philology.dubious.end')">End (?])</button>
                </div>
              </div>
              <div class="menu-submenu">
                <button>Arrows ▸</button>
                <div class="menu-submenu-items">
                  <button @click="executeCommand('insert.arrow.PF1')">Right Arrow (PF1)</button>
                  <button @click="executeCommand('insert.arrow.PF2')">Left Arrow (PF2)</button>
                  <button @click="executeCommand('insert.arrow.PF3')">Up Arrow (PF3)</button>
                  <button @click="executeCommand('insert.arrow.PF4')">Down Arrow (PF4)</button>
                  <button @click="executeCommand('insert.arrow.PF5')">Bidirectional Arrow (PF5)</button>
                </div>
              </div>
            </div>
          </div>
          <button @click="executeCommand('insert.zone')">Zone…</button>
          <button @click="executeCommand('insert.haplography')">Haplography…</button>
          <button @click="executeCommand('insert.lacuna')">Lacuna…</button>
          <button @click="executeCommand('insert.short_text')">Short Text…</button>
        </div>
      </div>

      <div class="menu-group">
        <span class="menu-item">Format</span>
        <div class="menu-dropdown">
          <button @click="executeCommand('format.reverse_sign')">Reverse Sign</button>
          <button @click="executeCommand('format.rotation')">Rotation…</button>
          <div class="menu-submenu">
            <button>Sign Flags ▸</button>
            <div class="menu-submenu-items">
              <button @click="executeCommand('format.flag.red')">Red Sign (\red)</button>
              <button @click="executeCommand('format.flag.wide')">Wide Sign (\l)</button>
              <button @click="executeCommand('format.flag.ignored')">Ignored Sign (\i)</button>
            </div>
          </div>
          <button @click="executeCommand('format.paint_red')">Paint in Red</button>
          <button @click="executeCommand('format.paint_black')">Paint in Black</button>
          <button @click="executeCommand('format.shade')">Shade</button>
          <button @click="executeCommand('format.unshade')">Unshade</button>
          <button @click="executeCommand('format.shading')">Shading…</button>
          <button @click="executeCommand('format.philology.markers')">Philology Markers &amp; Arrows…</button>
          <button @click="executeCommand('format.word.end')">Word End (_)</button>
          <button @click="executeCommand('format.word.sentence')">Sentence End (__)</button>
          <button @click="executeCommand('format.word.grammar')">Toggle Grammar (=)</button>
        </div>
      </div>

      <div class="menu-group">
        <span class="menu-item">Group</span>
        <div class="menu-dropdown">
          <button @click="executeCommand('group.horizontal')">Group Horizontally</button>
          <button @click="executeCommand('group.vertical')">Group Vertically</button>
          <button @click="executeCommand('group.center_vertically')">Center Vertically</button>
          <button @click="executeCommand('group.insert')">Insert</button>
          <button @click="executeCommand('group.ligature')">Ligature</button>
          <div class="menu-submenu">
            <button>Legacy Ligatures ▸</button>
            <div class="menu-submenu-items">
              <button @click="executeCommand('group.ligature_elements')">Ligature Elements (&amp;)</button>
              <button @click="executeCommand('group.legacy_before')">Group Before Sign (^^^)</button>
              <button @click="executeCommand('group.legacy_after')">Sign Before Group (&amp;&amp;&amp;)</button>
            </div>
          </div>
          <button @click="executeCommand('group.stack')">Stack</button>
          <button @click="executeCommand('group.explode')">Explode</button>
          <div class="menu-submenu">
            <button>Zone ▸</button>
            <div class="menu-submenu-items">
              <button @click="executeCommand('group.edit_zone')" :disabled="!wysiwygState.inZone">Edit Zone…</button>
              <button @click="executeCommand('group.unwrap_zone')" :disabled="!wysiwygState.inZone">Unwrap Zone</button>
              <button @click="executeCommand('group.select_current_zone')" :disabled="!wysiwygState.inZone">Select Current Zone</button>
              <button @click="executeCommand('group.move_to_parent_zone')" :disabled="!wysiwygState.inZone">Move to Parent Zone</button>
            </div>
          </div>
          <button @click="executeCommand('group.edit_group')">Edit Group…</button>
          <button @click="executeCommand('group.add_to_glossary')" :disabled="selectedItemCount === 0">Add Selection to Glossary</button>
        </div>
      </div>

      <div class="menu-group">
        <span class="menu-item">Window</span>
        <div class="menu-dropdown">
          <button @click="executeCommand('window.glossary')">Glossary…</button>
          <button @click="executeCommand('window.sign_info_editor')">Sign Information Editor…</button>
        </div>
      </div>

      <div class="menu-group">
        <span class="menu-item">Help</span>
        <div class="menu-dropdown">
          <button @click="executeCommand('help.documentation')">JSesh Documentation</button>
          <button @click="executeCommand('help.tutorials')">Tutorials</button>
          <button @click="executeCommand('help.menu_guide')">Where Did My Menu Go?</button>
          <button @click="executeCommand('help.about')">About JSesh</button>
        </div>
      </div>

      <div class="menu-spacer"></div>
      <div class="menu-doc">{{ docName }}{{ isDirty ? ' *' : '' }}</div>
    </div>

    <!-- JSesh Document Toolbar -->
    <div v-if="showToolbar" class="toolbar">
      <div class="tb-segmented" role="group" aria-label="Input Mode">
        <button
          type="button"
          class="tb tb-icon-btn"
          :class="{ active: (wysiwygState.inputMode || 'HIEROGLYPHS') === 'HIEROGLYPHS' }"
          @mousedown.prevent
          @click="setEditorInputMode('HIEROGLYPHS')"
          title="Hieroglyphs mode (Ctrl/Cmd+Shift+H)"
        >
          <JSeshToolbarIcon name="hiero" />
        </button>
        <button
          type="button"
          class="tb tb-icon-btn"
          :class="{ active: wysiwygState.inputMode === 'LATIN' }"
          @mousedown.prevent
          @click="setEditorInputMode('LATIN')"
          title="Latin mode (Ctrl/Cmd+Shift+L)"
        >
          <span class="tb-glyph-text">A</span>
        </button>
        <button
          type="button"
          class="tb tb-icon-btn"
          :class="{ active: wysiwygState.inputMode === 'ITALIC' }"
          @mousedown.prevent
          @click="setEditorInputMode('ITALIC')"
          title="Italic Latin mode"
        >
          <span class="tb-glyph-text tb-italic">I</span>
        </button>
        <button
          type="button"
          class="tb tb-icon-btn"
          :class="{ active: wysiwygState.inputMode === 'BOLD' }"
          @mousedown.prevent
          @click="setEditorInputMode('BOLD')"
          title="Bold Latin mode"
        >
          <span class="tb-glyph-text tb-bold">B</span>
        </button>
        <button
          type="button"
          class="tb tb-icon-btn"
          :class="{ active: wysiwygState.inputMode === 'TRANSLITERATION' || wysiwygState.inputMode === 'UPPERCASE_TRANSLITERATION' }"
          @mousedown.prevent
          @click="setEditorInputMode('TRANSLITERATION')"
          title="Transliteration mode (Ctrl/Cmd+Shift+T)"
        >
          <span class="tb-glyph-text tb-translit">Tr</span>
        </button>
        <button
          type="button"
          class="tb tb-icon-btn"
          :class="{ active: wysiwygState.inputMode === 'LINE_NUMBER' }"
          @mousedown.prevent
          @click="handleLineNumberToolbarClick"
          title="Line Number mode (click again to insert next line number)"
        >
          <JSeshToolbarIcon name="linenumber" />
        </button>
      </div>

      <span class="tb-sep"></span>

      <div class="tb-group" role="group" aria-label="Grouping">
        <button
          type="button"
          class="tb tb-icon-btn"
          @mousedown.prevent
          @click="executeCommand('group.horizontal')"
          title="Group Horizontally (Ctrl/Cmd+H)"
        >
          <JSeshToolbarIcon name="grouph" />
        </button>
        <button
          type="button"
          class="tb tb-icon-btn"
          @mousedown.prevent
          @click="executeCommand('group.vertical')"
          title="Group Vertically (Ctrl/Cmd+G)"
        >
          <JSeshToolbarIcon name="groupv" />
        </button>
        <button
          type="button"
          class="tb tb-icon-btn"
          @mousedown.prevent
          @click="executeCommand('group.ligature')"
          title="Ligature (Ctrl/Cmd+L)"
        >
          <JSeshToolbarIcon name="lig" />
        </button>
        <button
          type="button"
          class="tb tb-icon-btn"
          @mousedown.prevent
          @click="executeCommand('group.explode')"
          title="Explode Group (Ctrl/Cmd+Shift+E)"
        >
          <JSeshToolbarIcon name="ungroup" />
        </button>
      </div>

      <div class="tb-spacer"></div>

      <button
        v-if="appPreferences.other.arrowKeyPolicy === 'LOGICAL_SWITCHABLE'"
        type="button"
        class="tb tb-compact"
        @mousedown.prevent
        @click="toggleEditorArrowDirection"
        title="Switch logical arrow-key direction"
      >Arrows: {{ editorArrowDirection === 'LEFT_TO_RIGHT' ? 'LTR' : 'RTL' }}</button>

      <div class="zoom-controls" role="group" aria-label="Zoom">
        <button type="button" class="tb tb-zoom-step" @mousedown.prevent @click="zoomOut" title="Zoom Out (Ctrl/Cmd+-)">−</button>
        <button type="button" class="tb zoom-label" @mousedown.prevent @click="zoomReset" title="Actual Size (Ctrl/Cmd+0)">{{ Math.round(zoom * 100) }}%</button>
        <button type="button" class="tb tb-zoom-step" @mousedown.prevent @click="zoomIn" title="Zoom In (Ctrl/Cmd+=)">+</button>
      </div>

      <span class="tb-sep"></span>

      <button
        type="button"
        class="tb tb-compact"
        :class="{ active: showPalette }"
        @mousedown.prevent
        @click="executeCommand('view.toggle_palette')"
        title="Hieroglyphic Palette (Ctrl/Cmd+U)"
      >Palette</button>
    </div>

    <div class="workspace" :class="{ 'no-palette': !showPalette, 'no-model': !showMdcPanels }">
      <!-- Left: Sign palette -->
      <aside v-if="showPalette" class="palette-pane">
        <div class="pane-title pane-title-row">
          <span>Hieroglyphic Palette <span class="pane-count">({{ searchCount || searchResults.length }})</span></span>
          <button type="button" class="pane-close" @click="showPalette = false" title="Hide Palette" aria-label="Hide Palette">×</button>
        </div>
        <div class="palette-search">
          <input
            ref="paletteSearchInput"
            v-model="searchPattern"
            type="text"
            placeholder="Filter sign (A1, ankh…)"
            @input="searchSigns"
            @keydown.enter="searchSigns"
            @keydown.esc="searchPattern ? (searchPattern = '', searchSigns()) : null"
          />
        </div>
        <div class="family-bar">
          <button
            v-for="cat in families"
            :key="cat[0]"
            type="button"
            class="family-btn"
            :class="{ active: selectedFamily === cat[0] }"
            @click="selectCategory(cat[0])"
            :title="cat[1]"
          >{{ cat[0] }}</button>
        </div>
        <div class="sign-grid" @mouseleave="hoveredPaletteSign = null">
          <button
            v-for="s in searchResults"
            :key="s.code"
            type="button"
            class="sign-btn"
            :title="signTooltip(s)"
            draggable="true"
            @mousedown.prevent
            @mouseenter="hoveredPaletteSign = s"
            @click="insertPaletteSign(s.code)"
            @dragstart="startSignDrag($event, s.code)"
          >
            <span v-if="paletteGlyphSvgs[s.code]" class="sign-glyph-svg" aria-hidden="true" v-html="paletteGlyphSvgs[s.code]"></span>
            <span v-else class="sign-glyph">{{ s.unicode || s.code }}</span>
            <span class="sign-code">{{ s.code }}</span>
          </button>
        </div>
        <div class="palette-caption" :title="hoveredPaletteSign ? signTooltip(hoveredPaletteSign) : ''">
          {{ hoveredPaletteSign ? signTooltip(hoveredPaletteSign) : 'Click or drag a sign to insert' }}
        </div>
      </aside>

      <!-- Center: primary WYSIWYG editor + optional Rust/MdC panes -->
      <section class="editor-pane">
        <!-- Inline Find bar -->
        <div v-if="showFindBar" class="find-bar">
          <label>Find:</label>
          <input
            ref="findBarInput"
            v-model="findQuery"
            type="text"
            placeholder="Search in document (e.g. Htp, A1*B1)"
            @keydown.enter.prevent="findInDocument(false)"
            @keydown.esc.prevent="showFindBar = false"
          />
          <select v-model="findMode" aria-label="Search mode" title="Search mode">
            <option value="auto">Smart (Auto)</option>
            <option value="quadrat">Exact Quadrat</option>
            <option value="signs">Sign Sequence</option>
            <option value="wildcard-exact">Wildcard (Exact)</option>
            <option value="wildcard-variants">Wildcard + Variants</option>
            <option value="plain-text">Plain Text</option>
            <option value="raw-mdc">Raw MdC</option>
          </select>
          <button class="tb" @click="findInDocument(false)">Find Next</button>
          <button class="tb" @click="executeCommand('edit.find_in_folder')">In Folder…</button>
          <button class="tb" @click="showFindBar = false">Close</button>
        </div>

        <div class="wysiwyg-stage" @contextmenu.prevent="openContextMenu($event)">
          <JSeshEditor
            ref="wysiwygEditor"
            class="jsesh-editor-primary"
            :cadrat-height="Math.round((appPreferences.export.quadratHeightWysiwyg || 12) * 3 * zoom)"
            :show-kerning-marks="showKerningMarks"
            :show-tabs="showTabs"
            :show-line-breaks="showLineBreaks"
            :show-zone-limits="showZoneLimits"
            :show-page-limits="showPageLimits"
            :wrap-lines="wrapLines"
            :arrow-policy="appPreferences.other.arrowKeyPolicy"
            :arrow-direction="editorArrowDirection"
            :glyph-folder="appPreferences.fonts.glyphFolder"
            :font-preferences="fontPreferencesPayload"
            @jsesh-change="onWysiwygChange"
          />
        </div>

        <div v-if="showMdcPanels" class="editor-split">
          <div class="editor-block">
            <div class="pane-subtitle">MDC / Manuel de Codage</div>
            <textarea v-model="mdcInput" class="mdc-textarea" rows="4" placeholder="A1-A2-G17" @input="markDocumentDirty"></textarea>
            <div class="row">
              <button class="tb primary" @click="applyMdcInputToEditor">Apply to Editor</button>
              <button class="tb" @click="renderRustSVG" :disabled="isRendering">{{ isRendering ? 'Rendering…' : 'Rust SVG Preview' }}</button>
              <button class="tb" @click="copyMDC">Copy MDC</button>
            </div>
          </div>
          <div class="editor-block">
            <div class="pane-subtitle">Rust Native SVG Preview</div>
            <div class="editor-canvas">
              <div v-if="svgOutput" class="svg-preview" v-html="svgOutput"></div>
              <div v-else class="empty-editor">
                <p class="muted">Click “Rust SVG Preview” to inspect native Rust SVG output.</p>
              </div>
            </div>
          </div>
        </div>
      </section>

      <!-- Right: Rust model inspector (toggleable with MdC/Model) -->
      <aside v-if="showMdcPanels" class="model-pane">
        <div class="pane-title">Rust Model / AST</div>
        <div class="model-actions">
          <button class="tb" @click="parseMDC">Parse Model</button>
          <button class="tb" @click="exportJSON">Export JSON</button>
          <button class="tb" @click="copyJSON">Copy JSON</button>
        </div>
        <div class="pane-subtitle">Result</div>
        <pre class="result-box">{{ parseResult }}</pre>
        <div class="pane-subtitle">Model (JSON)</div>
        <pre class="json-box">{{ jsonOutput }}</pre>
      </aside>
    </div>

    <!-- Context menu on WYSIWYG editor -->
    <div
      v-if="contextMenu.visible"
      class="context-menu"
      :style="{ left: contextMenu.x + 'px', top: contextMenu.y + 'px' }"
      @click.stop
    >
      <template v-if="wysiwygState.hasSignAtCaret">
        <button @click="runContextCommand('format.reverse_sign')">Reverse Sign</button>
        <div class="menu-submenu">
          <button>Size ▸</button>
          <div class="menu-submenu-items">
            <button v-for="pct in [240, 200, 150, 120, 100, 80, 70, 50, 35, 25]" :key="pct" @click="runContextCommand(`format.size.${pct}`)">{{ pct }}%</button>
          </div>
        </div>
        <div class="menu-submenu">
          <button>Rotation ▸</button>
          <div class="menu-submenu-items">
            <button v-for="deg in [0, 45, 90, 135, 180, 225, 270, 315]" :key="deg" @click="runContextRotation(deg)">{{ deg }}°</button>
            <hr />
            <button @click="runContextCommand('format.rotation')">Other…</button>
          </div>
        </div>
        <button @click="runContextCommand('format.shading')">Shading…</button>
        <button @click="runContextCommand('format.paint_red')">Paint in Red</button>
        <button @click="runContextCommand('format.paint_black')">Paint in Black</button>
        <hr />
      </template>
      <button @click="runContextCommand('insert.choose_sign')">Choose Sign from List…</button>
      <hr />
      <button @click="runContextCommand('group.horizontal')">Group Horizontally</button>
      <button @click="runContextCommand('group.vertical')">Group Vertically</button>
      <button @click="runContextCommand('group.center_vertically')">Center Vertically</button>
      <button @click="runContextCommand('group.insert')">Insert</button>
      <button @click="runContextCommand('group.ligature')">Ligature</button>
      <button @click="runContextCommand('group.explode')">Explode</button>
      <button @click="runContextCommand('group.edit_group')">Edit Group…</button>
      <template v-if="wysiwygState.inZone">
        <hr />
        <button @click="runContextCommand('group.edit_zone')">Edit Zone…</button>
        <button @click="runContextCommand('group.unwrap_zone')">Unwrap Zone</button>
        <button @click="runContextCommand('group.select_current_zone')">Select Current Zone</button>
        <button @click="runContextCommand('group.move_to_parent_zone')">Move to Parent Zone</button>
      </template>
      <hr />
      <button @click="runContextCommand('edit.cut')">Cut</button>
      <button @click="runContextCommand('edit.copy')">Copy</button>
      <div class="menu-submenu">
        <button>Copy as ▸</button>
        <div class="menu-submenu-items">
          <button @click="runContextCommand('edit.copy_as.pdf')">PDF</button>
          <button @click="runContextCommand('edit.copy_as.rtf')">RTF</button>
          <button @click="runContextCommand('edit.copy_as.svg')">SVG</button>
          <button @click="runContextCommand('edit.copy_as.png')">PNG Image</button>
          <button @click="runContextCommand('edit.copy_as.mdc')">MdC</button>
          <button @click="runContextCommand('edit.copy_as.unicode')">Plain Unicode</button>
          <button @click="runContextCommand('edit.copy_as.unicode17')">Unicode V17</button>
        </div>
      </div>
      <button @click="runContextCommand('edit.paste')">Paste</button>
    </div>

    <!-- About -->
    <div v-if="showAbout" class="about-backdrop" @click.self="showAbout = false">
      <section
        class="about-dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="about-title"
        @keydown.esc="showAbout = false"
      >
        <button class="about-close" aria-label="Close About JSesh" @click="showAbout = false">×</button>
        <div class="about-brand">JSesh</div>
        <h2 id="about-title">About JSesh</h2>
        <p class="about-version">Version {{ appVersion }} · Rust + Tauri</p>
        <p>A hieroglyphic text editor using the Manuel de Codage encoding.</p>
        <p>JSesh was primarily developed by Serge Rosmorduc. Most JSesh hieroglyph fonts were drawn by Serge J.-P. Thomas.</p>
        <p>JSesh source code is distributed under the CeCILL-C license.</p>
        <a href="https://jsesh.qenherkhopeshef.org/" target="_blank" rel="noreferrer">JSesh website</a>
        <button class="about-done" @click="showAbout = false">Close</button>
      </section>
    </div>

    <!-- Preferences -->
    <div v-if="showPreferences" class="about-backdrop" @click.self="showPreferences = false">
      <section
        class="preferences-dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="preferences-title"
        @keydown.esc="showPreferences = false"
      >
        <button class="about-close" aria-label="Close preferences" @click="showPreferences = false">×</button>
        <h2 id="preferences-title">Application Preferences</h2>
        <div class="preferences-tabs" role="tablist" aria-label="Preference categories">
          <button
            v-for="tab in preferenceTabs"
            :key="tab.id"
            role="tab"
            :aria-selected="preferencesTab === tab.id"
            :class="{ active: preferencesTab === tab.id }"
            @click="preferencesTab = tab.id"
          >{{ tab.label }}</button>
        </div>

        <div v-if="preferencesTab === 'export'" class="preferences-content">
          <h3>Export</h3>
          <p class="preferences-note">Defaults used by File ▸ Export… (PDF, RTF, SVG, PNG, JPEG, Unicode).</p>
          <label>RTF picture grouping
            <select v-model="preferencesDraft.export.granularity">
              <option value="large-picture">One large picture</option>
              <option value="grouped-cadrats">Grouped quadrats</option>
              <option value="picture-per-cadrat">One picture per quadrat</option>
            </select>
          </label>
          <label>RTF graphic format
            <select v-model="preferencesDraft.export.graphicFormat" disabled>
              <option value="DEFAULT">Platform default</option>
              <option value="MACPICT">Mac PICT</option>
              <option value="WMF">WMF</option>
              <option value="EMF">EMF</option>
            </select>
          </label>
          <p class="preferences-note">RTF export currently embeds PNG images only.</p>
          <label class="preferences-check"><input v-model="preferencesDraft.export.respectTextLayout" type="checkbox" disabled /> Respect text layout</label>
          <p class="preferences-note">Document layout header settings are always applied on export.</p>
          <div class="preferences-grid">
            <label>Small quadrat height (pt)<input v-model.number="preferencesDraft.export.quadratHeightSmall" type="number" min="1" step="1" /></label>
            <label>Large quadrat height (pt)<input v-model.number="preferencesDraft.export.quadratHeightLarge" type="number" min="1" step="1" /></label>
            <label>File export height (pt)<input v-model.number="preferencesDraft.export.quadratHeightFile" type="number" min="1" step="1" /></label>
            <label>WYSIWYG height (pt)<input v-model.number="preferencesDraft.export.quadratHeightWysiwyg" type="number" min="1" step="1" /></label>
          </div>
          <label>Quick PDF export folder
            <div class="preferences-path">
              <input v-model="preferencesDraft.export.quickPdfFolder" type="text" placeholder="Ask on first Quick PDF Export" />
              <button type="button" class="tb" @click="browseQuickPdfFolder">Browse...</button>
            </div>
          </label>
        </div>

        <div v-else-if="preferencesTab === 'clipboard'" class="preferences-content">
          <h3>Clipboard formats</h3>
          <p class="preferences-note">Choose default plain-text format for Copy and Export.</p>
          <label class="preferences-check"><input v-model="preferencesDraft.clipboard.rtf" type="checkbox" /> RTF</label>
          <label class="preferences-check"><input v-model="preferencesDraft.clipboard.pdf" type="checkbox" /> PDF</label>
          <label class="preferences-check"><input v-model="preferencesDraft.clipboard.emf" type="checkbox" disabled /> EMF <span class="preferences-note">(not supported yet)</span></label>
          <label class="preferences-check"><input v-model="preferencesDraft.clipboard.image" type="checkbox" /> Bitmap image</label>
          <label class="preferences-check"><input v-model="preferencesDraft.clipboard.text" type="checkbox" /> Plain text</label>
          <fieldset :disabled="!preferencesDraft.clipboard.text">
            <legend>Plain-text format</legend>
            <label class="preferences-check"><input v-model="preferencesDraft.clipboard.textFormat" type="radio" value="mdc" /> MdC</label>
            <label class="preferences-check"><input v-model="preferencesDraft.clipboard.textFormat" type="radio" value="unicode" /> Unicode</label>
            <label class="preferences-check"><input v-model="preferencesDraft.clipboard.textFormat" type="radio" value="unicode17" /> Unicode 17 format controls</label>
            <label class="preferences-check"><input v-model="preferencesDraft.clipboard.unicodeApproximations" type="checkbox" :disabled="preferencesDraft.clipboard.textFormat === 'mdc'" /> Approximate Unicode equivalents</label>
          </fieldset>
        </div>

        <div v-else-if="preferencesTab === 'fonts'" class="preferences-content">
          <h3>Fonts</h3>
          <label>Hieroglyph font folder
            <div class="preferences-path">
              <input v-model="preferencesDraft.fonts.glyphFolder" type="text" placeholder="Use the bundled glyphs" />
              <button class="tb" @click="browseGlyphFolder">Browse...</button>
            </div>
          </label>
          <label>Alphabetic font<input v-model="preferencesDraft.fonts.baseFont" type="text" /></label>
          <label>Alphabetic font size (pt)<input v-model.number="preferencesDraft.fonts.baseFontSize" type="number" min="1" step="1" /></label>
          <label>Transliteration font<input v-model="preferencesDraft.fonts.transliterationFont" type="text" /></label>
          <label>Transliteration font size (pt)<input v-model.number="preferencesDraft.fonts.transliterationFontSize" type="number" min="1" step="1" /></label>
          <label class="preferences-check"><input v-model="preferencesDraft.fonts.useUnicode" type="checkbox" /> Use Unicode transliteration</label>
          <label class="preferences-check"><input v-model="preferencesDraft.fonts.useEmbeddedFont" type="checkbox" /> Use embedded JSesh MdC font</label>
          <label>Egyptological yod
            <select v-model="preferencesDraft.fonts.yodChoice">
              <option value="U0313">U+0313</option>
              <option value="U0486">U+0486</option>
              <option value="UA7BD">U+A7BD</option>
              <option value="PLAIN_J">Plain J</option>
            </select>
          </label>
        </div>

        <div v-else class="preferences-content">
          <h3>Other</h3>
          <label>Interface scale
            <select v-model.number="preferencesDraft.other.uiScale">
              <option :value="0">Automatic</option>
              <option v-for="scale in uiScaleOptions" :key="scale" :value="scale">{{ Math.round(scale * 100) }}%</option>
            </select>
          </label>
          <label>Theme
            <select v-model="preferencesDraft.other.theme">
              <option value="LIGHT">Light</option>
              <option value="DARK">Dark</option>
            </select>
          </label>
          <label>Interface language
            <select v-model="preferencesDraft.other.locale">
              <option value="">System default</option>
              <option value="en">English</option>
              <option value="fr">Français</option>
              <option value="it">Italiano</option>
              <option value="de">Deutsch</option>
              <option value="ar">العربية</option>
              <option value="es">Español</option>
              <option value="pt">Português</option>
              <option value="sv">Svenska</option>
            </select>
          </label>
          <p class="preferences-note">Updates document language metadata; interface labels remain in English.</p>
          <label>Arrow-key policy
            <select v-model="preferencesDraft.other.arrowKeyPolicy">
              <option value="VISUAL">Visual direction</option>
              <option value="LOGICAL_FIXED">Logical direction (fixed)</option>
              <option value="LOGICAL_SWITCHABLE">Logical direction (switchable)</option>
            </select>
          </label>
          <label>Initial logical direction
            <select v-model="preferencesDraft.other.arrowKeyDirection">
              <option value="LEFT_TO_RIGHT">Left to right</option>
              <option value="RIGHT_TO_LEFT">Right to left</option>
            </select>
          </label>
        </div>

        <p v-if="preferencesError" class="preferences-error" role="alert">{{ preferencesError }}</p>
        <div class="preferences-actions">
          <button class="tb" @click="showPreferences = false">Cancel</button>
          <button class="tb primary" @click="savePreferences">Save</button>
        </div>
      </section>
    </div>

    <!-- Glossary -->
    <div v-if="showGlossaryEditor" class="about-backdrop" @click.self="showGlossaryEditor = false">
      <section
        class="preferences-dialog glossary-dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="glossary-title"
        @keydown.esc="showGlossaryEditor = false"
      >
        <button class="about-close" aria-label="Close glossary" @click="showGlossaryEditor = false">×</button>
        <h2 id="glossary-title">Glossary</h2>
        <form class="glossary-entry-form" @submit.prevent="addGlossaryEntry">
          <label>Key<input v-model="glossaryDraftKey" type="text" autocomplete="off" /></label>
          <label>MdC text<textarea v-model="glossaryDraftMdc" class="mdc-textarea" rows="3"></textarea></label>
          <button class="tb primary" type="submit">Add</button>
        </form>
        <p v-if="glossaryError" class="preferences-error" role="alert">{{ glossaryError }}</p>
        <div class="glossary-entry-list">
          <div v-for="(entry, index) in glossaryEntries" :key="`${entry.key}-${index}`" class="glossary-entry">
            <strong>{{ entry.key }}</strong>
            <code>{{ entry.mdc }}</code>
            <button class="tb" @click="removeGlossaryEntry(entry)">Remove</button>
          </div>
          <p v-if="glossaryEntries.length === 0" class="preferences-note">The glossary is empty.</p>
        </div>
        <div class="preferences-actions">
          <button class="tb" @click="showGlossaryEditor = false">Close</button>
        </div>
      </section>
    </div>

    <!-- Phase 5 Dialogs -->
    <CommandFinderDialog
      v-if="showCommandFinder"
      @close="showCommandFinder = false"
      @execute="executeCommand"
    />

    <ExportDialog
      v-if="showExportDialog"
      :initial-options="exportPreferences"
      :has-selection="selectedItemCount > 0"
      :exporting="isExporting"
      :error-message="exportDialogError"
      @close="!isExporting && (showExportDialog = false)"
      @export="runMergedExport"
      @copy-unicode="copyUnicodeFromExport"
    />

    <DocumentSettingsDialog
      v-if="showDocumentSettings && docSettingsDraft"
      :preferences="docSettingsDraft"
      :default-preferences="defaultDocumentSettings"
      :error-message="docSettingsError"
      @close="showDocumentSettings = false"
      @apply="applyDocumentSettings"
      @save-as-default="saveDefaultDocumentSettings"
    />

    <DocumentResourcesDialog
      v-if="showDocumentResources"
      :embedded-signs="documentEmbeddedSigns"
      @close="showDocumentResources = false"
      @insert-sign="insertPaletteSign"
      @add-from-svg="addEmbeddedSignFromSvg"
      @update-sign="updateEmbeddedSign"
      @export-all="exportAllEmbeddedSigns"
      @remove-embedded-sign="removeEmbeddedSign"
      @number-sign-ids="numberSignIds"
      @strip-sign-ids="stripSignIds"
    />

    <ImportSignDialog
      v-if="showImportSignDialog"
      :initial-glyph-folder="appPreferences.fonts.glyphFolder"
      :document-mdc="fullDocumentMdc()"
      @close="showImportSignDialog = false"
      @saved-to-folder="onImportedSignSavedToFolder"
      @embedded-in-document="onImportedSignEmbedded"
    />

    <LibrarySearchDialog
      v-if="libraryDialogMode"
      :mode="libraryDialogMode"
      :templates="templateItems"
      :corpus-files="corpusItems"
      :initial-folder="currentDirectory"
      :search-hits="folderSearchHits"
      :searching="isSearchingFolder"
      @close="libraryDialogMode = ''"
      @select-template="openTemplate"
      @open-file="openPathFromLibrary"
      @browse-folder="browseSearchFolder"
      @search-folder="searchMdcInFolder"
    />

    <SignInfoEditor
      v-if="showSignInfoEditor"
      :sign-codes="allSignCodes"
      :signs="allSigns"
      @close="showSignInfoEditor = false"
    />

    <!-- 1. Rotation Modal -->
    <div v-if="rotationModal.visible" class="about-backdrop" @click.self="closeModal('rotation')">
      <section class="preferences-dialog compact-modal" role="dialog" aria-modal="true" aria-labelledby="rotation-modal-title" @keydown.esc.stop="closeModal('rotation')">
        <button class="about-close" aria-label="Close Rotation" @click="closeModal('rotation')">×</button>
        <h2 id="rotation-modal-title">Sign Rotation</h2>
        <div class="modal-grid-4">
          <button
            v-for="angle in rotationAngles"
            :key="angle"
            type="button"
            class="grid-cell-btn"
            :class="{ active: Number(rotationModal.angle) === angle }"
            @click="submitRotationModal(angle)"
          >{{ angle }}°</button>
        </div>
        <form class="preferences-content" @submit.prevent="submitRotationModal(rotationModal.angle)">
          <label>Custom angle (0–359°)
            <input ref="rotationInputRef" v-model.number="rotationModal.angle" type="number" min="0" max="359" step="1" />
          </label>
          <div class="preferences-actions">
            <button type="button" class="tb" @click="closeModal('rotation')">Cancel</button>
            <button type="submit" class="tb primary">Apply</button>
          </div>
        </form>
      </section>
    </div>

    <!-- 2. Shading Modal -->
    <div v-if="shadingModal.visible" class="about-backdrop" @click.self="closeModal('shading')">
      <section class="preferences-dialog compact-modal" role="dialog" aria-modal="true" aria-labelledby="shading-modal-title" @keydown.esc.stop="closeModal('shading')">
        <button class="about-close" aria-label="Close Shading" @click="closeModal('shading')">×</button>
        <h2 id="shading-modal-title">Sign Shading</h2>
        <div class="modal-grid-4">
          <button
            v-for="choice in shadingChoices"
            :key="choice.mask"
            type="button"
            class="shading-cell-btn"
            :title="choice.label"
            @click="submitShadingModal(choice.mask)"
          >
            <svg viewBox="0 0 24 24" class="shading-mini-svg" aria-hidden="true">
              <rect x="1" y="1" width="10" height="10" :fill="(choice.mask & 1) ? 'currentColor' : 'none'" stroke="currentColor" stroke-width="1" />
              <rect x="13" y="1" width="10" height="10" :fill="(choice.mask & 2) ? 'currentColor' : 'none'" stroke="currentColor" stroke-width="1" />
              <rect x="1" y="13" width="10" height="10" :fill="(choice.mask & 4) ? 'currentColor' : 'none'" stroke="currentColor" stroke-width="1" />
              <rect x="13" y="13" width="10" height="10" :fill="(choice.mask & 8) ? 'currentColor' : 'none'" stroke="currentColor" stroke-width="1" />
            </svg>
            <span>{{ choice.digits ? '#' + choice.digits : 'Clear' }}</span>
          </button>
        </div>
        <div class="preferences-actions">
          <button type="button" class="tb" @click="closeModal('shading')">Cancel</button>
        </div>
      </section>
    </div>

    <!-- 3. Edit Group Visual & MdC Modal -->
    <div v-if="editGroupModal.visible" class="about-backdrop" @click.self="closeModal('editGroup')">
      <section class="preferences-dialog group-editor-modal" role="dialog" aria-modal="true" aria-labelledby="edit-group-modal-title" @keydown.esc.stop="closeModal('editGroup')">
        <button class="about-close" aria-label="Close Edit Group" @click="closeModal('editGroup')">×</button>
        <h2 id="edit-group-modal-title">Edit Group</h2>
        <form class="preferences-content" @submit.prevent="submitEditGroupModal">
          <div class="visual-group-layout">
            <div class="visual-canvas-col">
              <div class="visual-toolbar">
                <button type="button" class="tb" @click="addSignToVisualGroup">+ Add Sign</button>
                <button type="button" class="tb" @click="loadVisualGroupFromMdc(editGroupModal.mdc)">Sync from MdC</button>
                <span class="muted">Drag signs on the 0–1000 quadrat grid</span>
              </div>
              <svg
                ref="visualGroupSvgRef"
                class="visual-group-svg"
                viewBox="-120 -120 1240 1240"
                @pointermove="onVisualCanvasPointerMove"
                @pointerup="stopVisualSignDrag"
                @pointercancel="stopVisualSignDrag"
              >
                <rect x="0" y="0" width="1000" height="1000" class="visual-quadrat-bg" />
                <line x1="250" y1="0" x2="250" y2="1000" class="visual-grid-line" />
                <line x1="500" y1="0" x2="500" y2="1000" class="visual-grid-line" />
                <line x1="750" y1="0" x2="750" y2="1000" class="visual-grid-line" />
                <line x1="0" y1="250" x2="1000" y2="250" class="visual-grid-line" />
                <line x1="0" y1="500" x2="1000" y2="500" class="visual-grid-line" />
                <line x1="0" y1="750" x2="1000" y2="750" class="visual-grid-line" />
                <g
                  v-for="(sign, idx) in editGroupModal.signs"
                  :key="idx"
                  class="visual-sign-item"
                  :class="{ selected: idx === editGroupModal.selectedIndex }"
                  @pointerdown.stop="startVisualSignDrag($event, idx)"
                >
                  <g :transform="visualSignTransform(sign)">
                    <template v-if="visualGlyphShapes[sign.code]?.paths?.length">
                      <path
                        v-for="(p, pIdx) in visualGlyphShapes[sign.code].paths"
                        :key="pIdx"
                        :d="p.d"
                        :fill-rule="p.fillRule"
                        class="visual-sign-path"
                      />
                    </template>
                    <rect
                      v-else
                      x="0"
                      y="0"
                      width="10"
                      height="16"
                      fill="rgba(49, 106, 197, 0.18)"
                      stroke="#316ac5"
                      stroke-width="0.6"
                    />
                  </g>
                  <rect
                    :x="sign.x - 16"
                    :y="sign.y - 16"
                    :width="visualSignBoxSize(sign).w + 32"
                    :height="visualSignBoxSize(sign).h + 32"
                    class="visual-sign-hitbox"
                  />
                </g>
              </svg>
            </div>

            <div class="visual-inspector-col">
              <div v-if="selectedVisualSign" class="visual-inspector">
                <div class="pane-subtitle">Sign #{{ editGroupModal.selectedIndex + 1 }} Properties</div>
                <div class="preferences-grid">
                  <label>Code
                    <input v-model="selectedVisualSign.code" type="text" @input="onVisualSignEdited(true)" />
                  </label>
                  <label>Scale (%)
                    <input v-model.number="selectedVisualSign.scale_percent" type="number" min="10" max="500" step="5" @input="onVisualSignEdited(false)" />
                  </label>
                  <label>X (0–1000)
                    <input v-model.number="selectedVisualSign.x" type="number" min="-500" max="1500" step="10" @input="onVisualSignEdited(false)" />
                  </label>
                  <label>Y (0–1000)
                    <input v-model.number="selectedVisualSign.y" type="number" min="-500" max="1500" step="10" @input="onVisualSignEdited(false)" />
                  </label>
                  <label>Angle (°)
                    <input v-model.number="selectedVisualSign.angle" type="number" min="0" max="359" step="15" @input="onVisualSignEdited(false)" />
                  </label>
                  <label class="preferences-check visual-rev-check">
                    <input v-model="selectedVisualSign.reversed" type="checkbox" @change="onVisualSignEdited(false)" />
                    Reversed
                  </label>
                </div>
                <div class="visual-sign-actions">
                  <button type="button" class="tb" :disabled="editGroupModal.selectedIndex <= 0" @click="moveVisualSign(-1)">Send Back</button>
                  <button type="button" class="tb" :disabled="editGroupModal.selectedIndex >= editGroupModal.signs.length - 1" @click="moveVisualSign(1)">Bring Forward</button>
                  <button type="button" class="tb" @click="removeSelectedVisualSign">Remove</button>
                </div>
              </div>
              <div v-else class="preferences-note">
                Click a sign on the canvas or add a sign to adjust coordinates.
              </div>

              <label>Group MdC
                <textarea
                  ref="editGroupInputRef"
                  v-model="editGroupModal.mdc"
                  class="mdc-textarea modal-mdc-input"
                  rows="3"
                  @keydown.ctrl.enter.prevent="submitEditGroupModal"
                  @keydown.meta.enter.prevent="submitEditGroupModal"
                ></textarea>
              </label>
              <div class="modal-preview-box">
                <div v-if="editGroupModal.previewSvg" class="svg-preview" v-html="editGroupModal.previewSvg"></div>
                <span v-else class="preferences-note">Preview updates as you type…</span>
              </div>
            </div>
          </div>

          <p v-if="editGroupModal.error" class="preferences-error" role="alert">{{ editGroupModal.error }}</p>
          <div class="preferences-actions">
            <button type="button" class="tb" @click="closeModal('editGroup')">Cancel</button>
            <button type="submit" class="tb primary">Apply</button>
          </div>
        </form>
      </section>
    </div>

    <!-- 4. Insert / Edit Zone Modal -->
    <div v-if="zoneModal.visible" class="about-backdrop" @click.self="closeModal('zone')">
      <section class="preferences-dialog compact-modal-wide" role="dialog" aria-modal="true" aria-labelledby="zone-modal-title" @keydown.esc.stop="closeModal('zone')">
        <button class="about-close" :aria-label="zoneModal.mode === 'edit' ? 'Close Edit Zone' : 'Close Insert Zone'" @click="closeModal('zone')">×</button>
        <h2 id="zone-modal-title">{{ zoneModal.mode === 'edit' ? 'Edit Zone' : 'Insert Zone' }}</h2>
        <form class="preferences-content" @submit.prevent="submitZoneModal">
          <label v-if="zoneModal.mode !== 'edit'">Zone MdC content
            <textarea ref="zoneInputRef" v-model="zoneModal.content" class="mdc-textarea modal-mdc-input" rows="3"></textarea>
          </label>
          <div class="preferences-grid">
            <label>Layout
              <select v-model="zoneModal.layout">
                <option value="lines">Horizontal (lines)</option>
                <option value="columns">Vertical (columns)</option>
              </select>
            </label>
            <label>Direction
              <select v-model="zoneModal.dir">
                <option value="lr">Left to Right (lr)</option>
                <option value="rl">Right to Left (rl)</option>
              </select>
            </label>
          </div>
          <label>Scale (%)
            <input v-model.number="zoneModal.scale" type="number" min="10" max="500" step="5" />
          </label>
          <div class="preferences-grid">
            <label class="preferences-check"><input v-model="zoneModal.frame" type="checkbox" /> Draw frame</label>
            <label class="preferences-check"><input v-model="zoneModal.fill" type="checkbox" /> Fill tab cell</label>
          </div>
          <div class="preferences-actions">
            <button type="button" class="tb" @click="closeModal('zone')">Cancel</button>
            <button type="submit" class="tb primary">{{ zoneModal.mode === 'edit' ? 'Apply' : 'Insert Zone' }}</button>
          </div>
        </form>
      </section>
    </div>

    <!-- 5. Insert Haplography / Lacuna Modal -->
    <div v-if="annotationModal.visible" class="about-backdrop" @click.self="closeModal('annotation')">
      <section class="preferences-dialog compact-modal" role="dialog" aria-modal="true" aria-labelledby="annotation-modal-title" @keydown.esc.stop="closeModal('annotation')">
        <button class="about-close" aria-label="Close Annotation" @click="closeModal('annotation')">×</button>
        <h2 id="annotation-modal-title">{{ annotationModal.kind === 'lacuna' ? 'Insert Lacuna' : 'Insert Haplography' }}</h2>
        <form class="preferences-content" @submit.prevent="submitAnnotationModal">
          <label class="preferences-check">
            <input v-model="annotationModal.fill" type="checkbox" />
            Fill available space (<code>size=fill</code>)
          </label>
          <label>Size (% of quadrat)
            <input ref="annotationInputRef" v-model.number="annotationModal.size" type="number" min="10" max="1000" step="10" :disabled="annotationModal.fill" />
          </label>
          <div class="preferences-actions">
            <button type="button" class="tb" @click="closeModal('annotation')">Cancel</button>
            <button type="submit" class="tb primary">Insert</button>
          </div>
        </form>
      </section>
    </div>

    <!-- 6. Insert Short Text Modal -->
    <div v-if="shortTextModal.visible" class="about-backdrop" @click.self="closeModal('shortText')">
      <section class="preferences-dialog compact-modal" role="dialog" aria-modal="true" aria-labelledby="short-text-modal-title" @keydown.esc.stop="closeModal('shortText')">
        <button class="about-close" aria-label="Close Short Text" @click="closeModal('shortText')">×</button>
        <h2 id="short-text-modal-title">Insert Short Alphabetic Text</h2>
        <form class="preferences-content" @submit.prevent="submitShortTextModal">
          <label>Script style
            <select v-model="shortTextModal.script">
              <option value="l">Latin (+l)</option>
              <option value="i">Italic (+i)</option>
              <option value="b">Bold (+b)</option>
              <option value="t">Transliteration (+t)</option>
            </select>
          </label>
          <label>Text
            <input ref="shortTextInputRef" v-model="shortTextModal.text" type="text" placeholder="Enter short text..." />
          </label>
          <div class="preferences-actions">
            <button type="button" class="tb" @click="closeModal('shortText')">Cancel</button>
            <button type="submit" class="tb primary" :disabled="!shortTextModal.text">Insert</button>
          </div>
        </form>
      </section>
    </div>

    <!-- 7. Philology Start/End Markers & Arrows Modal -->
    <div v-if="philologyModal.visible" class="about-backdrop" @click.self="closeModal('philology')">
      <section class="preferences-dialog compact-modal-wide" role="dialog" aria-modal="true" aria-labelledby="philology-modal-title" @keydown.esc.stop="closeModal('philology')">
        <button class="about-close" aria-label="Close Philology Markers" @click="closeModal('philology')">×</button>
        <h2 id="philology-modal-title">Philological Markers &amp; Arrows</h2>
        <div class="preferences-content">
          <h3>Start / End Markers</h3>
          <div class="philology-pairs-list">
            <div v-for="pair in philologyMarkerPairs" :key="pair.label" class="philology-pair-row">
              <span>{{ pair.label }}</span>
              <div class="philology-pair-btns">
                <button type="button" class="tb" @click="insertPhilologyMarker(pair.start)">{{ pair.start }}</button>
                <button type="button" class="tb" @click="insertPhilologyMarker(pair.end)">{{ pair.end }}</button>
              </div>
            </div>
          </div>
          <h3>Arrows (PF1–PF5)</h3>
          <div class="philology-arrows-row">
            <button
              v-for="arrow in philologyModal.arrows"
              :key="arrow.code"
              type="button"
              class="sign-btn arrow-btn"
              @click="insertPhilologyArrow(arrow.code)"
            >
              <span v-if="arrow.svg" class="arrow-svg" v-html="arrow.svg"></span>
              <span v-else class="sign-glyph">{{ arrow.code }}</span>
              <span class="sign-code">{{ arrow.code }}</span>
            </button>
          </div>
        </div>
        <div class="preferences-actions">
          <button type="button" class="tb" @click="closeModal('philology')">Close</button>
        </div>
      </section>
    </div>

    <!-- JSesh inline current-line MdC bar -->
    <div class="mdc-line-bar">
      <span class="mdc-line-label" title="Current line Manuel de Codage (press Enter to apply)">MdC</span>
      <input
        ref="lineMdcInputRef"
        v-model="lineMdcInput"
        type="text"
        class="mdc-line-input"
        spellcheck="false"
        placeholder="Current line MdC (e.g. A1-A2:G17)"
        @focus="lineMdcFocused = true"
        @blur="onLineMdcBlur"
        @keydown.enter.prevent="applyLineMdc"
        @keydown.esc.prevent="revertLineMdc"
      />
      <button
        v-if="lineMdcDirty"
        type="button"
        class="tb tb-apply-line"
        @mousedown.prevent
        @click="applyLineMdc"
        title="Apply current line MdC (Enter)"
      >Apply</button>
    </div>

    <!-- Status bar -->
    <div class="statusbar">
      <div class="status-left">
        <span class="status-badge">{{ inputModeLabel(wysiwygState.inputMode) }}</span>
        <code v-if="wysiwygState.code" class="status-chip status-code">{{ wysiwygState.code }}</code>
        <span v-if="wysiwygState.separator && wysiwygState.separator !== ' '" class="status-chip">{{ wysiwygState.separator }}</span>
        <span class="status-msg">{{ parseResult || 'Ready' }}</span>
      </div>
      <div class="status-right">
        <span v-if="wysiwygState.innerCursor" class="status-tag">Inner</span>
        <span v-if="wysiwygState.inZone" class="status-tag">Zone</span>
        <span v-if="wysiwygState.inCartouche" class="status-tag">Cartouche</span>
        <span v-if="wysiwygState.selection > 0" class="status-tag">{{ wysiwygState.selection }} selected</span>
        <span v-if="wysiwygState.mdc || mdcInput" class="status-mdc">{{ wysiwygState.mdc || mdcInput }}</span>
      </div>
    </div>
  </div>
</template>

<script setup>
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { getVersion } from '@tauri-apps/api/app'
import { listen } from '@tauri-apps/api/event'
import { getCurrentWindow } from '@tauri-apps/api/window'
import JSeshEditor from './JSeshEditor.vue'
import JSeshToolbarIcon from './JSeshToolbarIcon.vue'
import SignInfoEditor from './SignInfoEditor.vue'
import CommandFinderDialog from './CommandFinderDialog.vue'
import ExportDialog from './ExportDialog.vue'
import DocumentSettingsDialog from './DocumentSettingsDialog.vue'
import DocumentResourcesDialog from './DocumentResourcesDialog.vue'
import ImportSignDialog from './ImportSignDialog.vue'
import LibrarySearchDialog from './LibrarySearchDialog.vue'
import { ROTATION_ANGLES, SHADING_GRID_CHOICES } from './commands.js'
import {
  applyLiveUiPreferences,
  defaultApplicationPreferences,
  preferencesStorageKey,
  uiScaleOptions,
} from './application-preferences.js'

const recentFilesStorageKey = 'jsesh_recent_files'
const workingDirectoryStorageKey = 'jsesh_working_directory'
const exportPreferencesStorageKey = 'jsesh_export_preferences'
const defaultDocSettingsStorageKey = 'jsesh_default_document_settings'
const maxRecentFiles = 10

const preferenceTabs = [
  { id: 'export', label: 'Export' },
  { id: 'clipboard', label: 'Clipboard' },
  { id: 'fonts', label: 'Fonts' },
  { id: 'other', label: 'Other' },
]

const isTauri = () => !!window.__TAURI_INTERNALS__
const inTauri = ref(isTauri())

const loadRecentFiles = () => {
  try {
    const stored = localStorage.getItem(recentFilesStorageKey)
    if (!stored) return []
    const parsed = JSON.parse(stored)
    if (!Array.isArray(parsed) || parsed.some(path => typeof path !== 'string')) return []
    return [...new Set(parsed.filter(path => path.trim()))].slice(0, maxRecentFiles)
  } catch {
    return []
  }
}

const loadWorkingDirectory = () => {
  try {
    return localStorage.getItem(workingDirectoryStorageKey) || ''
  } catch {
    return ''
  }
}

const loadExportPreferences = (appPrefs) => {
  const defaults = {
    format: 'pdf',
    cadratHeight: appPrefs?.export?.quadratHeightFile || 18,
    scale: 1.0,
    paginated: false,
    rtfMode: appPrefs?.export?.granularity === 'picture-per-cadrat'
      ? 'picture_per_cadrat'
      : appPrefs?.export?.granularity === 'grouped-cadrats'
        ? 'grouped_cadrats'
        : 'one_large_picture',
    background: false,
    transparent: true,
    unicodeControls: (appPrefs?.clipboard?.textFormat || 'unicode17') === 'unicode17',
    unicodeApproximations: !!appPrefs?.clipboard?.unicodeApproximations,
    unicodeRtl: false,
    selectionOnly: false,
  }
  try {
    const stored = localStorage.getItem(exportPreferencesStorageKey)
    if (!stored) return defaults
    const parsed = JSON.parse(stored)
    return parsed && typeof parsed === 'object' ? { ...defaults, ...parsed } : defaults
  } catch {
    return defaults
  }
}

const builtinDefaultDocumentSettings = () => ({
  unit: 18,
  use_lines_for_shading: false,
  use_underline_for_red: false,
  page_width: 0,
  page_height: 0,
  margin_left: 10,
  margin_right: 10,
  margin_top: 10,
  margin_bottom: 10,
  page_number_position: 'NONE',
  page_title_position: 'NONE',
  page_title: '',
  page_texts_alternate: false,
  settings: {
    layout: 'Horizontal',
    dir: 'LeftToRight',
    signheight: 100,
    linegap: 40,
    columngap: 40,
    quadratgap: 15,
    innerquadratgap: 8,
    centresmallsigns: true,
    fitsigns: false,
    honourmaxquadratwidth: true,
  },
})

const loadDefaultDocumentSettings = () => {
  const defaults = builtinDefaultDocumentSettings()
  try {
    const stored = localStorage.getItem(defaultDocSettingsStorageKey)
    if (!stored) return defaults
    const parsed = JSON.parse(stored)
    if (!parsed || typeof parsed !== 'object') return defaults
    return {
      ...defaults,
      ...parsed,
      settings: { ...defaults.settings, ...(parsed.settings || {}) },
    }
  } catch {
    return defaults
  }
}

const props = defineProps({
  startupPreferences: { type: Object, required: true },
})

const appPreferences = ref(props.startupPreferences)
const fontPreferencesPayload = computed(() => {
  const fonts = appPreferences.value?.fonts || {}
  return {
    baseFont: fonts.baseFont || 'Serif',
    baseFontSize: Number(fonts.baseFontSize) || 12,
    transliterationFont: fonts.transliterationFont || 'Serif',
    transliterationFontSize: Number(fonts.transliterationFontSize) || 12,
    useUnicode: fonts.useUnicode !== false,
    useEmbeddedFont: fonts.useEmbeddedFont !== false,
    yodChoice: fonts.yodChoice || 'UA7BD',
  }
})
const preferencesDraft = ref(defaultApplicationPreferences())
const appVersion = ref('0.1.0')

const showAbout = ref(false)
const showPreferences = ref(false)
const showGlossaryEditor = ref(false)
const showSignInfoEditor = ref(false)
const showCommandFinder = ref(false)
const showExportDialog = ref(false)
const showDocumentSettings = ref(false)
const showDocumentResources = ref(false)
const showImportSignDialog = ref(false)
const libraryDialogMode = ref('')

const showToolbar = ref(true)
const showPalette = ref(false)
const showMdcPanels = ref(false)
const showKerningMarks = ref(false)
const showTabs = ref(false)
const showLineBreaks = ref(false)
const showZoneLimits = ref(false)
const showPageLimits = ref(false)
const wrapLines = ref(true)

const copySizeStorageKey = 'jsesh_copy_size'
const loadCopySize = () => {
  try {
    const val = localStorage.getItem(copySizeStorageKey)
    return ['small', 'large', 'wysiwyg'].includes(val) ? val : 'wysiwyg'
  } catch {
    return 'wysiwyg'
  }
}
const copySize = ref(loadCopySize())
const setCopySize = (size) => {
  copySize.value = size
  try { localStorage.setItem(copySizeStorageKey, size) } catch {}
}

const hoveredPaletteSign = ref(null)
const shadingChoices = SHADING_GRID_CHOICES
const rotationAngles = ROTATION_ANGLES

const rotationModal = ref({ visible: false, angle: 90 })
const shadingModal = ref({ visible: false })
const editGroupModal = ref({
  visible: false,
  mdc: '',
  previewSvg: '',
  error: '',
  signs: [],
  selectedIndex: -1,
})
const visualGroupSvgRef = ref(null)
const visualGlyphShapes = ref({})
let visualDragState = null
let skipNextVisualParse = false
const selectedVisualSign = computed(() => {
  const idx = editGroupModal.value.selectedIndex
  const list = editGroupModal.value.signs
  return idx >= 0 && idx < list.length ? list[idx] : null
})
const zoneModal = ref({
  visible: false,
  mode: 'insert',
  content: '',
  layout: 'lines',
  dir: 'lr',
  scale: 100,
  width: null,
  height: null,
  tabGap: null,
  separator: null,
  frame: false,
  fill: false,
})
const annotationModal = ref({ visible: false, kind: 'haplography', size: 100, fill: false })
const shortTextModal = ref({ visible: false, script: 'l', text: '' })
const philologyModal = ref({
  visible: false,
  arrows: ['PF1', 'PF2', 'PF3', 'PF4', 'PF5'].map(code => ({ code, svg: '' })),
})
const philologyMarkerPairs = [
  { key: 'erased', label: 'Erased Signs', start: '[[', end: ']]' },
  { key: 'editor', label: 'Editor Addition', start: '[&', end: '&]' },
  { key: 'superfluous', label: 'Editor Superfluous', start: '[{', end: '}]' },
  { key: 'readable', label: 'Previously Readable', start: '["', end: '"]' },
  { key: 'scribe', label: 'Scribe Addition', start: "['", end: "']" },
  { key: 'minor', label: 'Minor Addition', start: '[(', end: ')]' },
  { key: 'dubious', label: 'Dubious', start: '[?', end: '?]' },
]

const rotationInputRef = ref(null)
const editGroupInputRef = ref(null)
const zoneInputRef = ref(null)
const annotationInputRef = ref(null)
const shortTextInputRef = ref(null)

const showFindBar = ref(false)
const findQuery = ref('')
const findMode = ref('auto')
const findBarInput = ref(null)
const lastFoundIndex = ref(-1)

const contextMenu = ref({ visible: false, x: 0, y: 0 })

const preferencesTab = ref('export')
const preferencesError = ref('')

const exportPreferences = ref(loadExportPreferences(props.startupPreferences))
const isExporting = ref(false)
const exportDialogError = ref('')
const lastExportState = ref(null)

const defaultDocumentSettings = ref(loadDefaultDocumentSettings())
const docSettingsDraft = ref(null)
const docSettingsError = ref('')
const documentEmbeddedSigns = ref({ max_id: 0, signs: [] })

const templateItems = ref([])
const corpusItems = ref([])
const folderSearchHits = ref([])
const isSearchingFolder = ref(false)

const glossaryEntries = ref([])
const glossaryDraftKey = ref('')
const glossaryDraftMdc = ref('')
const glossaryError = ref('')

const wysiwygEditor = ref(null)
const wysiwygState = ref({
  mdc: 'A1 A2 G17',
  code: '',
  separator: ' ',
  inputMode: 'HIEROGLYPHS',
  caret: 0,
  length: 0,
  selection: 0,
  selectionStart: 0,
  selectionEnd: 0,
  error: undefined,
  canUndo: false,
  canRedo: false,
  caretPath: [0],
  innerCursor: false,
  inZone: false,
  inCartouche: false,
  hasSignAtCaret: false,
  lineMdc: '',
})
const selectedItemCount = ref(0)
const editorArrowDirection = ref('LEFT_TO_RIGHT')
const lineMdcInputRef = ref(null)
const lineMdcInput = ref('')
const lineMdcFocused = ref(false)
const lineMdcDirty = computed(() => lineMdcInput.value !== (wysiwygState.value.lineMdc ?? ''))

const recentFiles = ref(loadRecentFiles())
const currentDirectory = ref(loadWorkingDirectory())
const currentFilePath = ref('')
const docName = ref('untitled')
const isDirty = ref(false)

const documentHeader = ref('')
const mdcInput = ref('A1 A2 G17')
const currentDocument = ref(null)
const parseResult = ref('')
const jsonOutput = ref('')
const svgOutput = ref('')
const isRendering = ref(false)
const zoom = ref(1.0)
const glyFileInput = ref(null)
const importDocInput = ref(null)
const paletteSearchInput = ref(null)

const searchPattern = ref('')
const searchCount = ref(0)
const searchResults = ref([])
const paletteGlyphSvgs = ref({})
const selectedFamily = ref('A')
const allSignCodes = ref([])
const allSigns = ref([])
const families = ref([
  ['A', 'Man and his occupations'], ['B', 'Woman and her occupations'], ['C', 'Anthropomorphic Deities'],
  ['D', 'Parts of the human body'], ['E', 'Mammals'], ['F', 'Parts of mammals'], ['G', 'Birds'], ['H', 'Parts of birds'],
  ['I', 'Amphibious animals, reptiles'], ['K', 'Fishes and parts of fishes'], ['L', 'Invertebrata'], ['M', 'Trees and plants'],
  ['N', 'Sky'], ['O', 'Buildings'], ['P', 'Ships'], ['Q', 'Domestic and funerary furniture'], ['R', 'Temple furniture and sacred symbols'],
  ['S', 'Crowns, dresses, staves'], ['T', 'Warfare, hunting'], ['U', 'Agriculture'], ['V', 'Rope, fibre, baskets'], ['W', 'Vessels'],
  ['X', 'Loaves'], ['Y', 'Writing'], ['Z', 'Strokes'],
])

let suppressNextDirty = false
let allowWindowClose = false
let editGroupPreviewTimer = null
let unlistenWindowClose = null
let unlistenMenuCommand = null
let unlistenOpenRecent = null

const fullDocumentMdc = () => documentHeader.value + (wysiwygState.value.mdc || '')

const zoomIn = () => { zoom.value = Math.min(5, +(zoom.value + 0.1).toFixed(2)) }
const zoomOut = () => { zoom.value = Math.max(0.2, +(zoom.value - 0.1).toFixed(2)) }
const zoomReset = () => { zoom.value = 1.0 }

const closeTransientPopups = () => {
  contextMenu.value.visible = false
}

const openContextMenu = (event) => {
  closeTransientPopups()
  const maxX = Math.max(8, window.innerWidth - 230)
  const maxY = Math.max(8, window.innerHeight - 440)
  contextMenu.value = {
    visible: true,
    x: Math.min(event.clientX, maxX),
    y: Math.min(event.clientY, maxY),
  }
}

const runContextCommand = async (id) => {
  contextMenu.value.visible = false
  await executeCommand(id)
}

const runContextRotation = async (deg) => {
  contextMenu.value.visible = false
  await applyRotationAngle(deg)
}

const splitJSeshHeader = async (rawText) => {
  const source = rawText || ''
  if (isTauri()) {
    return await invoke('strip_jsesh_header_command', { text: source })
  }
  const normalized = source.startsWith('\uFEFF') ? source.slice(1) : source
  let idx = 0
  while (idx < normalized.length) {
    const nl = normalized.indexOf('\n', idx)
    const lineEnd = nl === -1 ? normalized.length : nl + 1
    const line = normalized.slice(idx, lineEnd)
    if (!line.startsWith('++')) break
    idx = lineEnd
  }
  return {
    header: normalized.slice(0, idx),
    body: normalized.slice(idx),
    properties: [],
  }
}

const onWysiwygChange = (event) => {
  const detail = event?.detail ?? event
  if (!detail || typeof detail.mdc !== 'string') return
  const prevMdc = wysiwygState.value.mdc
  wysiwygState.value = { ...detail }
  selectedItemCount.value = detail.selection
  if (!lineMdcFocused.value && typeof detail.lineMdc === 'string') {
    lineMdcInput.value = detail.lineMdc
  }
  if (detail.mdc !== prevMdc) {
    mdcInput.value = documentHeader.value + detail.mdc
    if (!suppressNextDirty) isDirty.value = true
  }
  if (detail.error) {
    parseResult.value = detail.error
  }
}

const setEditorBodyMdc = async (body, { undoable = false, dirty = false, header = null, clearHeader = false } = {}) => {
  const editor = wysiwygEditor.value
  suppressNextDirty = true
  try {
    if (editor) {
      const res = await editor.setMdc(body, { undoable, header, clearHeader })
      if (res && !res.parsedOk) {
        parseResult.value = 'Warning: some MdC constructs could not be opened in WYSIWYG mode'
      }
      wysiwygState.value = { ...editor.state }
      selectedItemCount.value = editor.state.selection
    }
    if (!lineMdcFocused.value) {
      lineMdcInput.value = editor?.state?.lineMdc ?? ''
    }
    mdcInput.value = documentHeader.value + (editor?.state?.mdc ?? body)
    isDirty.value = dirty
  } finally {
    suppressNextDirty = false
  }
}

const onLineMdcBlur = () => {
  lineMdcFocused.value = false
}

const applyLineMdc = async () => {
  const editor = wysiwygEditor.value
  if (!editor) return
  const res = await editor.mutate('setCurrentLineMdc', lineMdcInput.value)
  if (res?.applied) {
    lineMdcInput.value = res.snapshot?.state?.lineMdc ?? (wysiwygState.value.lineMdc ?? '')
    lineMdcFocused.value = false
    if (res.message) parseResult.value = res.message
    editor.focus()
  } else {
    parseResult.value = res?.message || 'Invalid MdC'
    nextTick(() => lineMdcInputRef.value?.focus())
  }
}

const revertLineMdc = () => {
  lineMdcInput.value = wysiwygState.value.lineMdc ?? ''
  lineMdcFocused.value = false
  wysiwygEditor.value?.focus()
}

const applyHeaderOptionsToEditor = async (rawHeaderOrDoc) => {
  const editor = wysiwygEditor.value
  if (!editor) return
  const raw = rawHeaderOrDoc || ''
  await editor.setOptions({
    header: raw,
    clearHeader: !raw.trim(),
  })
}

const isCurrentDocRtl = () => !!wysiwygEditor.value?.isRightToLeft

const markDocumentDirty = () => {
  isDirty.value = true
}

const confirmDiscardChanges = async () => {
  if (!isDirty.value) return true
  if (isTauri()) {
    try {
      const { confirm } = await import('@tauri-apps/plugin-dialog')
      return await confirm('Discard unsaved changes to this document?', {
        title: 'Unsaved Changes',
        kind: 'warning',
      })
    } catch (error) {
      console.error('Native confirm dialog failed:', error)
    }
  }
  return window.confirm('Discard unsaved changes to this document?')
}

const updateNativeWindowTitle = () => {
  if (!isTauri()) return
  const marker = isDirty.value ? ' *' : ''
  getCurrentWindow().setTitle(`${docName.value}${marker} - JSesh`).catch(error => {
    console.error('Unable to update window title:', error)
  })
}

watch([docName, isDirty], updateNativeWindowTitle)

const setupWindowCloseGuard = async () => {
  if (!isTauri()) return
  try {
    unlistenWindowClose = await getCurrentWindow().onCloseRequested(async (event) => {
      if (allowWindowClose || !isDirty.value) return
      event.preventDefault()
      if (await confirmDiscardChanges()) {
        allowWindowClose = true
        await getCurrentWindow().close()
      }
    })
  } catch (error) {
    console.error('Unable to install unsaved-changes close guard:', error)
  }
}

// ============================================================
// Glossary
// ============================================================

const loadGlossary = async () => {
  if (!isTauri()) return
  try {
    const entries = await invoke('get_glossary_entries')
    if (!Array.isArray(entries)) throw new Error('Glossary response must be an array')
    glossaryEntries.value = entries
    glossaryError.value = ''
  } catch (error) {
    console.error('Unable to load glossary:', error)
    glossaryError.value = 'The glossary could not be loaded: ' + (error.message || error)
  }
}

const selectedMdc = async () => {
  const editor = wysiwygEditor.value
  if (!editor || wysiwygState.value.selection === 0) return ''
  return await editor.getSelectedMdc()
}

const openGlossaryEditor = () => {
  glossaryDraftKey.value = ''
  glossaryDraftMdc.value = ''
  glossaryError.value = ''
  showGlossaryEditor.value = true
  loadGlossary()
}

const prepareToAddGlossaryEntry = async () => {
  try {
    const mdc = await selectedMdc()
    if (!mdc) return
    glossaryDraftKey.value = ''
    glossaryDraftMdc.value = mdc
    glossaryError.value = ''
    showGlossaryEditor.value = true
  } catch (error) {
    console.error('Unable to convert selected text to MdC:', error)
    glossaryError.value = 'The selected text could not be converted to MdC.'
    showGlossaryEditor.value = true
  }
}

const addGlossaryEntry = async () => {
  const key = glossaryDraftKey.value.replace(/[^a-zA-Z0-9]/g, '')
  const mdc = glossaryDraftMdc.value
  if (!key || !mdc.trim()) {
    glossaryError.value = 'Enter a key containing letters or digits and an MdC text.'
    return
  }
  try {
    glossaryEntries.value = await invoke('add_glossary_entry', { key, mdc })
    glossaryDraftKey.value = ''
    glossaryDraftMdc.value = ''
    glossaryError.value = ''
  } catch (error) {
    console.error('Unable to add glossary entry:', error)
    glossaryError.value = 'The glossary entry could not be added: ' + (error.message || error)
  }
}

const removeGlossaryEntry = async entry => {
  try {
    glossaryEntries.value = await invoke('remove_glossary_entry', {
      key: entry.key,
      mdc: entry.mdc,
    })
  } catch (error) {
    console.error('Unable to remove glossary entry:', error)
    glossaryError.value = 'The glossary entry could not be removed: ' + (error.message || error)
  }
}

// ============================================================
// Preferences & Arrows
// ============================================================

const openPreferences = () => {
  preferencesDraft.value = JSON.parse(JSON.stringify(appPreferences.value))
  preferencesTab.value = 'export'
  preferencesError.value = ''
  showPreferences.value = true
}

const savePreferences = () => {
  const numericValues = [
    preferencesDraft.value.export.quadratHeightSmall,
    preferencesDraft.value.export.quadratHeightLarge,
    preferencesDraft.value.export.quadratHeightFile,
    preferencesDraft.value.export.quadratHeightWysiwyg,
    preferencesDraft.value.fonts.baseFontSize,
    preferencesDraft.value.fonts.transliterationFontSize,
  ]
  if (numericValues.some(value => !Number.isFinite(value) || value <= 0)) {
    preferencesError.value = 'Font sizes and export heights must be positive numbers.'
    return
  }
  if (![0, ...uiScaleOptions].includes(preferencesDraft.value.other.uiScale)) {
    preferencesError.value = 'Choose a supported interface scale.'
    return
  }
  try {
    const serialized = JSON.stringify(preferencesDraft.value)
    localStorage.setItem(preferencesStorageKey, serialized)
    appPreferences.value = JSON.parse(serialized)
  } catch (error) {
    console.error('Unable to save application preferences:', error)
    preferencesError.value = 'Preferences could not be saved in this app storage.'
    return
  }
  applyLiveUiPreferences(appPreferences.value)
  preferencesError.value = ''
  showPreferences.value = false
  editorArrowDirection.value = appPreferences.value.other.arrowKeyDirection
  applyEditorArrowPolicy()
  parseResult.value = 'Application preferences saved'
}

const applyEditorArrowPolicy = async () => {
  const editor = wysiwygEditor.value
  if (!editor) return
  await editor.setOptions({
    arrowPolicy: appPreferences.value.other.arrowKeyPolicy,
    arrowDirection: editorArrowDirection.value,
  })
}

const persistArrowPreferences = () => {
  try {
    localStorage.setItem(preferencesStorageKey, JSON.stringify(appPreferences.value))
  } catch (error) {
    console.error('Unable to persist arrow preferences:', error)
  }
}

const toggleEditorArrowDirection = () => {
  if (appPreferences.value.other.arrowKeyPolicy !== 'LOGICAL_SWITCHABLE') return
  editorArrowDirection.value = editorArrowDirection.value === 'LEFT_TO_RIGHT' ? 'RIGHT_TO_LEFT' : 'LEFT_TO_RIGHT'
  appPreferences.value.other.arrowKeyDirection = editorArrowDirection.value
  persistArrowPreferences()
  applyEditorArrowPolicy()
}

const browseGlyphFolder = async () => {
  if (!isTauri()) {
    preferencesError.value = 'Choose a glyph folder from the desktop app.'
    return
  }
  try {
    const { open } = await import('@tauri-apps/plugin-dialog')
    const selected = await open({ directory: true, multiple: false })
    if (typeof selected === 'string') preferencesDraft.value.fonts.glyphFolder = selected
  } catch (error) {
    console.error('Unable to choose glyph folder:', error)
    preferencesError.value = 'The glyph folder could not be selected.'
  }
}

const browseQuickPdfFolder = async () => {
  if (!isTauri()) {
    preferencesError.value = 'Choose a Quick PDF folder from the desktop app.'
    return
  }
  try {
    const { open } = await import('@tauri-apps/plugin-dialog')
    const selected = await open({ directory: true, multiple: false })
    if (typeof selected === 'string') preferencesDraft.value.export.quickPdfFolder = selected
  } catch (error) {
    console.error('Unable to choose Quick PDF folder:', error)
    preferencesError.value = 'The Quick PDF folder could not be selected.'
  }
}

// ============================================================
// WYSIWYG Editing Helpers (Rust EditorSession Mutations via Tauri)
// ============================================================

const runEditorMutation = async (action, arg = null) => {
  const editor = wysiwygEditor.value
  if (!editor) return false
  const res = await editor.mutate(action, arg)
  editor.focus()
  if (res?.message) parseResult.value = res.message
  return !!res?.applied
}

const insertPaletteSign = async (code) => {
  const clean = (code || '').trim()
  if (!clean) return
  const editor = wysiwygEditor.value
  if (editor) {
    await editor.insertSign(clean)
    editor.focus()
    parseResult.value = 'Inserted ' + clean
  }
}

const insertMdcIntoEditor = async (mdc, statusLabel) => {
  const editor = wysiwygEditor.value
  if (!editor) return
  await editor.insertMdc(mdc)
  editor.focus()
  if (statusLabel) parseResult.value = statusLabel
}

const applyShadingMask = (mask) => runEditorMutation('applyShadingMask', mask)

const applyRotationAngle = (angle) => {
  const normalized = ((Math.round(Number(angle)) % 360) + 360) % 360
  return runEditorMutation('applyRotationAngle', normalized)
}

const applyReverseSign = () => runEditorMutation('applyReverseSign')
const applySignSize = (percent) => runEditorMutation('applySignSize', Number(percent))
const paintSelectionColor = (red) => runEditorMutation('paintSelectionColor', !!red)
const setWordEnding = (ending) => runEditorMutation('setWordEnding', ending)
const toggleGrammar = () => runEditorMutation('toggleGrammar')
const toggleFillTabCell = () => runEditorMutation('toggleFillTabCell')
const wrapSelectionInCartouche = (typeCode) => runEditorMutation('wrapSelectionInCartouche', typeCode || '')
const wrapSelectionInPhilology = (kind) => runEditorMutation('wrapSelectionInPhilology', kind)
const explodeTargetGroup = () => runEditorMutation('explodeTargetGroup')
const stackTargetGroup = () => runEditorMutation('stackTargetGroup')

const inputModeLabel = (mode) => ({
  HIEROGLYPHS: 'Hieroglyphs',
  LATIN: 'Latin',
  ITALIC: 'Italic',
  BOLD: 'Bold',
  TRANSLITERATION: 'Translit.',
  UPPERCASE_TRANSLITERATION: 'Upper Tr.',
  LINE_NUMBER: 'Line #',
}[mode || 'HIEROGLYPHS'] || 'Hieroglyphs')

const setEditorInputMode = async (mode) => {
  const editor = wysiwygEditor.value
  if (!editor) return
  await editor.setInputMode(mode)
  editor.focus()
  parseResult.value = `Input mode: ${inputModeLabel(mode)}`
}

const handleLineNumberToolbarClick = async () => {
  if (wysiwygState.value.inputMode === 'LINE_NUMBER') {
    await executeCommand('insert.next_line_number')
  } else {
    await setEditorInputMode('LINE_NUMBER')
  }
}

const anyInlineModalOpen = () => (
  rotationModal.value.visible ||
  shadingModal.value.visible ||
  editGroupModal.value.visible ||
  zoneModal.value.visible ||
  annotationModal.value.visible ||
  shortTextModal.value.visible ||
  philologyModal.value.visible
)

const closeModal = (name) => {
  if (name === 'rotation') rotationModal.value.visible = false
  else if (name === 'shading') shadingModal.value.visible = false
  else if (name === 'editGroup') {
    editGroupModal.value.visible = false
    if (editGroupPreviewTimer) {
      clearTimeout(editGroupPreviewTimer)
      editGroupPreviewTimer = null
    }
  } else if (name === 'zone') zoneModal.value.visible = false
  else if (name === 'annotation') annotationModal.value.visible = false
  else if (name === 'shortText') shortTextModal.value.visible = false
  else if (name === 'philology') philologyModal.value.visible = false
  nextTick(() => wysiwygEditor.value?.focus())
}

const closeAllInlineModals = () => {
  rotationModal.value.visible = false
  shadingModal.value.visible = false
  editGroupModal.value.visible = false
  zoneModal.value.visible = false
  annotationModal.value.visible = false
  shortTextModal.value.visible = false
  philologyModal.value.visible = false
  if (editGroupPreviewTimer) {
    clearTimeout(editGroupPreviewTimer)
    editGroupPreviewTimer = null
  }
  nextTick(() => wysiwygEditor.value?.focus())
}

const openRotationModal = () => {
  rotationModal.value = { visible: true, angle: 90 }
  nextTick(() => {
    rotationInputRef.value?.focus()
    rotationInputRef.value?.select?.()
  })
}

const submitRotationModal = async (angle) => {
  if (!Number.isFinite(Number(angle))) return
  await applyRotationAngle(Number(angle))
  closeModal('rotation')
}

const openShadingModal = () => {
  shadingModal.value = { visible: true }
}

const submitShadingModal = async (mask) => {
  await applyShadingMask(mask)
  closeModal('shading')
}

const embeddedHeaderOnly = () => (documentHeader.value || '')
  .split('\n')
  .filter(l => l.startsWith('++JSesh_embedded_sign_') || l.startsWith('++JSesh_max_embedded_sign_id'))
  .map(l => `${l}\n`)
  .join('')

const refreshEditGroupPreview = async (mdcText) => {
  const clean = (mdcText || '').trim()
  if (!clean) {
    editGroupModal.value.previewSvg = ''
    editGroupModal.value.error = ''
    return
  }
  try {
    editGroupModal.value.previewSvg = await renderMdcToSvg(embeddedHeaderOnly() + clean, 36)
    editGroupModal.value.error = ''
  } catch (error) {
    editGroupModal.value.previewSvg = ''
    editGroupModal.value.error = String(error?.message || error)
  }
}

const fetchVisualGlyphShape = async (code) => {
  const clean = (code || '').trim()
  if (!clean || !isTauri()) return
  try {
    const svgText = await renderMdcToSvg(embeddedHeaderOnly() + clean, 18)
    const doc = new DOMParser().parseFromString(svgText, 'image/svg+xml')
    const svgEl = doc.querySelector('svg')
    if (!svgEl) return
    const vb = (svgEl.getAttribute('viewBox') || '0 0 20 20').trim().split(/[\s,]+/).map(Number)
    const w = Math.max(1, (vb[2] || 20) - 2)
    const h = Math.max(1, (vb[3] || 20) - 2)
    const paths = Array.from(svgEl.querySelectorAll('path')).map(p => ({
      d: p.getAttribute('d') || '',
      fillRule: p.getAttribute('fill-rule') || 'nonzero',
    })).filter(p => p.d)
    visualGlyphShapes.value = {
      ...visualGlyphShapes.value,
      [clean]: { w, h, paths },
    }
  } catch {}
}

const ensureVisualGlyphShapes = async (signs) => {
  const codes = [...new Set((signs || []).map(s => (s.code || '').trim()).filter(Boolean))]
  await Promise.all(codes.filter(c => !visualGlyphShapes.value[c]).map(fetchVisualGlyphShape))
}

const visualSignBoxSize = (sign) => {
  const shape = visualGlyphShapes.value[(sign?.code || '').trim()]
  const baseW = shape?.w || 12
  const baseH = shape?.h || 18
  const scale = ((Number(sign?.scale_percent) || 100) / 100) * (1000 / 18)
  return {
    w: Math.max(60, baseW * scale),
    h: Math.max(60, baseH * scale),
  }
}

const visualSignTransform = (sign) => {
  const clean = (sign?.code || '').trim()
  const shape = visualGlyphShapes.value[clean]
  const baseW = shape?.w || 12
  const baseH = shape?.h || 18
  const factor = ((Number(sign?.scale_percent) || 100) / 100) * (1000 / 18)
  const wCanvas = baseW * factor
  const hCanvas = baseH * factor
  const cx = wCanvas / 2
  const cy = hCanvas / 2
  const angle = (((Number(sign?.angle) || 0) % 360) + 360) % 360
  const ops = [`translate(${Number(sign?.x) || 0} ${Number(sign?.y) || 0})`]
  if (angle !== 0) ops.push(`rotate(${angle} ${cx} ${cy})`)
  if (sign?.reversed) ops.push(`translate(${wCanvas} 0) scale(-1 1)`)
  ops.push(`scale(${factor})`)
  return ops.join(' ')
}

const loadVisualGroupFromMdc = async (mdcText) => {
  const clean = (mdcText || '').trim()
  if (!clean || !isTauri()) {
    editGroupModal.value.signs = []
    editGroupModal.value.selectedIndex = -1
    return
  }
  try {
    const parsed = await invoke('parse_group_for_visual_editor_command', { mdc: clean })
    const signs = Array.isArray(parsed) ? parsed.map(s => ({ ...s })) : []
    editGroupModal.value.signs = signs
    editGroupModal.value.selectedIndex = signs.length > 0 ? 0 : -1
    await ensureVisualGlyphShapes(signs)
  } catch (error) {
    editGroupModal.value.error = String(error?.message || error)
  }
}

const syncMdcFromVisualSigns = async () => {
  if (!isTauri()) return
  const signs = editGroupModal.value.signs
    .filter(s => (s.code || '').trim())
    .map(s => ({
      code: s.code.trim(),
      x: Math.round(Number(s.x) || 0),
      y: Math.round(Number(s.y) || 0),
      scale_percent: Math.max(10, Math.min(500, Math.round(Number(s.scale_percent) || 100))),
      angle: (((Math.round(Number(s.angle) || 0)) % 360) + 360) % 360,
      reversed: !!s.reversed,
    }))
  if (signs.length === 0) return
  try {
    const serialized = await invoke('serialize_group_from_visual_editor_command', { signs })
    skipNextVisualParse = true
    editGroupModal.value.mdc = serialized
    refreshEditGroupPreview(serialized)
  } catch (error) {
    editGroupModal.value.error = String(error?.message || error)
  }
}

const clientPointToQuadratCoords = (event) => {
  const svg = visualGroupSvgRef.value
  if (!svg) return { x: 0, y: 0 }
  const ctm = svg.getScreenCTM?.()
  if (ctm) {
    const pt = svg.createSVGPoint()
    pt.x = event.clientX
    pt.y = event.clientY
    const local = pt.matrixTransform(ctm.inverse())
    return { x: local.x, y: local.y }
  }
  const rect = svg.getBoundingClientRect()
  const scale = rect.width > 0 ? 1240 / rect.width : 1
  return {
    x: (event.clientX - rect.left) * scale - 120,
    y: (event.clientY - rect.top) * scale - 120,
  }
}

const startVisualSignDrag = (event, idx) => {
  editGroupModal.value.selectedIndex = idx
  const sign = editGroupModal.value.signs[idx]
  if (!sign) return
  const pt = clientPointToQuadratCoords(event)
  visualDragState = {
    idx,
    startPtX: pt.x,
    startPtY: pt.y,
    origX: Number(sign.x) || 0,
    origY: Number(sign.y) || 0,
  }
  event.currentTarget?.setPointerCapture?.(event.pointerId)
}

const onVisualCanvasPointerMove = (event) => {
  if (!visualDragState) return
  const sign = editGroupModal.value.signs[visualDragState.idx]
  if (!sign) return
  const pt = clientPointToQuadratCoords(event)
  sign.x = Math.round(visualDragState.origX + (pt.x - visualDragState.startPtX))
  sign.y = Math.round(visualDragState.origY + (pt.y - visualDragState.startPtY))
  syncMdcFromVisualSigns()
}

const stopVisualSignDrag = () => {
  if (!visualDragState) return
  visualDragState = null
  syncMdcFromVisualSigns()
}

const onVisualSignEdited = async (codeChanged) => {
  const sign = selectedVisualSign.value
  if (codeChanged && sign?.code?.trim()) {
    await fetchVisualGlyphShape(sign.code.trim())
  }
  await syncMdcFromVisualSigns()
}

const addSignToVisualGroup = async () => {
  const newSign = {
    code: 'A1',
    x: 350,
    y: 250,
    scale_percent: 100,
    angle: 0,
    reversed: false,
  }
  editGroupModal.value.signs.push(newSign)
  editGroupModal.value.selectedIndex = editGroupModal.value.signs.length - 1
  await fetchVisualGlyphShape(newSign.code)
  await syncMdcFromVisualSigns()
}

const moveVisualSign = async (delta) => {
  const idx = editGroupModal.value.selectedIndex
  const list = editGroupModal.value.signs
  const target = idx + delta
  if (idx < 0 || target < 0 || target >= list.length) return
  const [item] = list.splice(idx, 1)
  list.splice(target, 0, item)
  editGroupModal.value.selectedIndex = target
  await syncMdcFromVisualSigns()
}

const removeSelectedVisualSign = async () => {
  const idx = editGroupModal.value.selectedIndex
  const list = editGroupModal.value.signs
  if (idx < 0 || idx >= list.length) return
  list.splice(idx, 1)
  editGroupModal.value.selectedIndex = list.length > 0 ? Math.min(idx, list.length - 1) : -1
  await syncMdcFromVisualSigns()
}

watch(
  () => editGroupModal.value.mdc,
  (val) => {
    if (!editGroupModal.value.visible) return
    if (skipNextVisualParse) {
      skipNextVisualParse = false
      return
    }
    if (editGroupPreviewTimer) clearTimeout(editGroupPreviewTimer)
    editGroupPreviewTimer = setTimeout(() => {
      refreshEditGroupPreview(val)
    }, 150)
  },
)

const editTargetGroupMdc = async () => {
  const editor = wysiwygEditor.value
  if (!editor) return
  const current = await editor.getTargetGroupMdc()
  if (current === null || current === undefined) {
    parseResult.value = 'Select a group or place cursor after one to edit'
    return
  }
  editGroupModal.value = {
    visible: true,
    mdc: current,
    previewSvg: '',
    error: '',
    signs: [],
    selectedIndex: -1,
  }
  refreshEditGroupPreview(current)
  loadVisualGroupFromMdc(current)
  nextTick(() => {
    editGroupInputRef.value?.focus()
    editGroupInputRef.value?.select?.()
  })
}

const submitEditGroupModal = async () => {
  const edited = (editGroupModal.value.mdc || '').trim()
  if (!edited) {
    editGroupModal.value.error = 'Enter MdC text for the group.'
    return
  }
  const applied = await runEditorMutation('editTargetGroupMdc', edited)
  if (!applied) {
    editGroupModal.value.error = parseResult.value || 'Unable to update group MdC.'
    return
  }
  closeModal('editGroup')
}

const openZoneModal = async () => {
  if (wysiwygState.value.inCartouche) {
    parseResult.value = 'Zones cannot be inserted inside a cartouche'
    return
  }
  const initial = (await selectedMdc()) || 'A1'
  zoneModal.value = {
    visible: true,
    mode: 'insert',
    content: initial,
    layout: 'lines',
    dir: isCurrentDocRtl() ? 'rl' : 'lr',
    scale: 100,
    width: null,
    height: null,
    tabGap: null,
    separator: null,
    frame: false,
    fill: false,
  }
  nextTick(() => {
    zoneInputRef.value?.focus()
    zoneInputRef.value?.select?.()
  })
}

const openEditZoneModal = async () => {
  const editor = wysiwygEditor.value
  if (!editor) return
  const current = await editor.getCurrentZone()
  if (!current) {
    parseResult.value = 'Place cursor inside a zone to edit'
    return
  }
  zoneModal.value = {
    visible: true,
    mode: 'edit',
    content: '',
    layout: current.layout || 'lines',
    dir: current.dir || 'lr',
    scale: Number.isFinite(Number(current.scale)) ? Number(current.scale) : 100,
    width: current.width ?? null,
    height: current.height ?? null,
    tabGap: current.tabGap ?? null,
    separator: current.separator ?? null,
    frame: !!current.frame,
    fill: !!current.fill,
  }
}

const submitZoneModal = async () => {
  if (zoneModal.value.mode === 'edit') {
    const scaleNum = Number(zoneModal.value.scale)
    const scale = Number.isFinite(scaleNum) && scaleNum > 0 ? Math.round(scaleNum) : 100
    const applied = await runEditorMutation('editCurrentZone', {
      layout: zoneModal.value.layout || 'lines',
      dir: zoneModal.value.dir || 'lr',
      scale,
      width: zoneModal.value.width,
      height: zoneModal.value.height,
      tabGap: zoneModal.value.tabGap,
      separator: zoneModal.value.separator,
      frame: !!zoneModal.value.frame,
      fill: !!zoneModal.value.fill,
    })
    if (applied) closeModal('zone')
    return
  }
  const content = (zoneModal.value.content || '').trim()
  if (!content) return
  const opts = [
    `layout=${zoneModal.value.layout || 'lines'}`,
    `dir=${zoneModal.value.dir || 'lr'}`,
  ]
  const scale = Number(zoneModal.value.scale)
  if (Number.isFinite(scale) && scale > 0 && scale !== 100) {
    opts.push(`scale=${Math.round(scale)}`)
  }
  if (zoneModal.value.frame) opts.push('frame')
  if (zoneModal.value.fill) opts.push('fill=yes')
  await insertMdcIntoEditor(`%zone[${opts.join(',')}](${content})`, 'Inserted zone')
  closeModal('zone')
}

const openAnnotationModal = (kind) => {
  annotationModal.value = { visible: true, kind, size: 100, fill: false }
  nextTick(() => {
    annotationInputRef.value?.focus()
    annotationInputRef.value?.select?.()
  })
}

const submitAnnotationModal = async () => {
  const sizeArg = annotationModal.value.fill
    ? 'fill'
    : String(Math.max(10, Math.round(Number(annotationModal.value.size) || 100)))
  const kind = annotationModal.value.kind === 'lacuna' ? 'lacuna' : 'haplography'
  await insertMdcIntoEditor(`%${kind}[size=${sizeArg}]`, `Inserted ${kind}`)
  closeModal('annotation')
}

const openShortTextModal = () => {
  shortTextModal.value = { visible: true, script: 'l', text: '' }
  nextTick(() => shortTextInputRef.value?.focus())
}

const submitShortTextModal = async () => {
  const text = shortTextModal.value.text || ''
  if (!text.length) return
  const script = ['l', 'i', 'b', 't'].includes(shortTextModal.value.script) ? shortTextModal.value.script : 'l'
  const escaped = text.replaceAll('\\', '\\\\').replaceAll('+', '\\+')
  await insertMdcIntoEditor(`+${script}${escaped}+s`, 'Inserted short text')
  closeModal('shortText')
}

const openPhilologyModal = async () => {
  philologyModal.value.visible = true
  if (!isTauri()) return
  for (const arrow of philologyModal.value.arrows) {
    if (arrow.svg) continue
    try {
      arrow.svg = await renderMdcToSvg(arrow.code, 28)
    } catch {}
  }
}

const insertPhilologyMarker = async (marker) => {
  await insertMdcIntoEditor(marker, `Inserted marker ${marker}`)
  closeModal('philology')
}

const insertPhilologyArrow = async (code) => {
  await insertPaletteSign(code)
  closeModal('philology')
}

const numberSignIds = () => runEditorMutation('numberSignIds')
const stripSignIds = () => runEditorMutation('stripSignIds')

// ============================================================
// Clipboard & Find
// ============================================================

const getCopySourceMdc = async () => {
  if (selectedItemCount.value > 0) return await selectedMdc()
  return wysiwygState.value.mdc || ''
}

const copyCadratHeight = () => {
  if (copySize.value === 'small') return appPreferences.value.export.quadratHeightSmall || 18
  if (copySize.value === 'large') return appPreferences.value.export.quadratHeightLarge || 45
  return Math.round((appPreferences.value.export.quadratHeightWysiwyg || 12) * 3 * zoom.value)
}

const defaultCopyFormat = () => {
  const cb = appPreferences.value.clipboard || {}
  if (!cb.text && cb.image) return 'png'
  return cb.textFormat || 'mdc'
}

const copyAsFormat = async (format) => {
  const source = await getCopySourceMdc()
  if (!source.trim()) {
    parseResult.value = 'Nothing to copy'
    return
  }
  try {
    if (format === 'mdc') {
      await navigator.clipboard.writeText(source)
      parseResult.value = 'Copied MdC'
      return
    }
    if (format === 'unicode' || format === 'unicode17') {
      const includeControls = format === 'unicode17'
      const text = isTauri()
        ? await invoke('export_to_unicode', {
            mdc: source,
            includeFormatControls: includeControls,
            includeApproximations: !!appPreferences.value.clipboard.unicodeApproximations,
            rtl: isCurrentDocRtl(),
          })
        : source
      await navigator.clipboard.writeText(text)
      parseResult.value = includeControls ? 'Copied Unicode V17' : 'Copied Plain Unicode'
      return
    }
    const targetHeight = copyCadratHeight()
    if (format === 'svg') {
      const svg = await renderMdcToSvg(source, targetHeight)
      await navigator.clipboard.writeText(svg)
      parseResult.value = 'Copied SVG'
      return
    }
    if (format === 'pdf' || format === 'rtf') {
      if (!isTauri()) {
        parseResult.value = `Copying ${format.toUpperCase()} requires the desktop app.`
        return
      }
      await invoke('copy_formatted_to_clipboard_command', {
        format,
        mdc: fullDocumentMdc(),
        selectionMdc: selectedItemCount.value > 0 ? source : null,
        cadratHeight: targetHeight,
        userDir: appPreferences.value.fonts.glyphFolder || null,
        fontPreferences: fontPreferencesPayload.value,
      })
      parseResult.value = `Copied ${format.toUpperCase()} to clipboard`
      return
    }
    if (format === 'png') {
      let blob
      if (isTauri()) {
        const b64 = await invoke('export_to_png_base64', {
          mdc: source,
          scale: 2.0,
          cadratHeight: targetHeight,
          background: 'transparent',
          userDir: appPreferences.value.fonts.glyphFolder || null,
          fontPreferences: fontPreferencesPayload.value,
        })
        const raw = atob(b64)
        const bytes = new Uint8Array(raw.length)
        for (let i = 0; i < raw.length; i++) bytes[i] = raw.charCodeAt(i)
        blob = new Blob([bytes], { type: 'image/png' })
      } else {
        const svg = await renderMdcToSvg(source, targetHeight * 2)
        blob = await rasterizeSvg(svg, 'png', true)
      }
      if (window.ClipboardItem && navigator.clipboard.write) {
        await navigator.clipboard.write([new window.ClipboardItem({ 'image/png': blob })])
        parseResult.value = 'Copied PNG image'
      } else {
        parseResult.value = 'PNG clipboard write is not supported in this webview; use Export…'
      }
    }
  } catch (error) {
    console.error('Copy failed:', error)
    parseResult.value = 'Copy failed: ' + (error.message || error)
  }
}

const openExternalUrl = async (url) => {
  if (isTauri()) {
    try {
      await invoke('open_external_url_command', { url })
      return
    } catch (error) {
      parseResult.value = 'Unable to open link: ' + (error?.message || error)
      return
    }
  }
  window.open(url, '_blank', 'noopener')
}

const exportTextLibrary = async () => {
  if (!isTauri()) {
    parseResult.value = 'Exporting the text library requires the desktop app.'
    return
  }
  try {
    const { open } = await import('@tauri-apps/plugin-dialog')
    const selected = await open({
      defaultPath: await getWorkingDirectoryForDialog(),
      directory: true,
      multiple: false,
    })
    if (!selected) return
    const destDir = typeof selected === 'string' ? selected : selected.path
    if (!destDir) return
    const exportedPath = await invoke('export_text_library_command', { destDir })
    parseResult.value = `Exported text library to: ${exportedPath}`
  } catch (error) {
    parseResult.value = 'Export text library failed: ' + (error?.message || error)
  }
}

const pasteFromClipboard = async () => {
  try {
    const raw = await navigator.clipboard.readText()
    if (!raw || !raw.trim()) {
      parseResult.value = 'Clipboard is empty'
      return
    }
    const { body } = await splitJSeshHeader(raw)
    await insertMdcIntoEditor(body || raw, 'Pasted MdC')
  } catch (error) {
    console.error('Paste failed:', error)
    parseResult.value = 'Paste failed: ' + (error.message || error)
  }
}

const openFindBar = () => {
  showFindBar.value = true
  nextTick(() => {
    findBarInput.value?.focus()
    findBarInput.value?.select()
  })
}

const findInDocument = async (continueFromLast = true) => {
  const query = (findQuery.value || '').trim()
  const editor = wysiwygEditor.value
  if (!query || !editor) return
  const res = await editor.findInDocument(query, continueFromLast, findMode.value)
  lastFoundIndex.value = res?.itemIndex ?? -1
  if (res?.found) editor.focus()
  parseResult.value = res?.message || `Not found: "${findQuery.value}"`
}

// ============================================================
// Undo / Redo (Single Source)
// ============================================================

const undo = async () => {
  const editor = wysiwygEditor.value
  if (!editor || !wysiwygState.value.canUndo) {
    parseResult.value = 'Nothing to undo'
    return
  }
  await editor.undo()
  editor.focus()
  parseResult.value = 'Undone'
}

const redo = async () => {
  const editor = wysiwygEditor.value
  if (!editor || !wysiwygState.value.canRedo) {
    parseResult.value = 'Nothing to redo'
    return
  }
  await editor.redo()
  editor.focus()
  parseResult.value = 'Redone'
}

// ============================================================
// File Open, Save, Templates, Corpus & Folder Search
// ============================================================

const recentFileLabel = (path) => path.split(/[/\\]/).pop() || path

const getWorkingDirectoryForDialog = async () => {
  const { documentDir } = await import('@tauri-apps/api/path')
  if (!currentDirectory.value) return await documentDir()
  try {
    const { stat } = await import('@tauri-apps/plugin-fs')
    if ((await stat(currentDirectory.value)).isDirectory) return currentDirectory.value
  } catch {}
  currentDirectory.value = ''
  try { localStorage.removeItem(workingDirectoryStorageKey) } catch {}
  return await documentDir()
}

const rememberWorkingDirectory = async (filePath) => {
  try {
    const { dirname } = await import('@tauri-apps/api/path')
    const directory = await dirname(filePath)
    if (!directory) return true
    currentDirectory.value = directory
    localStorage.setItem(workingDirectoryStorageKey, directory)
    return true
  } catch {
    return false
  }
}

const persistRecentFiles = () => {
  try {
    localStorage.setItem(recentFilesStorageKey, JSON.stringify(recentFiles.value))
    return true
  } catch {
    return false
  }
}

const recordRecentFile = (path) => {
  if (!path) return true
  recentFiles.value = [path, ...recentFiles.value.filter(recent => recent !== path)].slice(0, maxRecentFiles)
  return persistRecentFiles()
}

const clearRecentFiles = () => {
  recentFiles.value = []
  try { localStorage.removeItem(recentFilesStorageKey) } catch {}
  parseResult.value = 'Recent files cleared'
}

const openMdcText = async (rawText, name, path = '') => {
  if (!(await confirmDiscardChanges())) return false
  const { header, body } = await splitJSeshHeader(rawText || '')
  documentHeader.value = header
  docName.value = (name || 'document').replace(/\.[^.]+$/, '')
  currentFilePath.value = path
  lastFoundIndex.value = -1

  await setEditorBodyMdc(body, {
    undoable: false,
    dirty: false,
    header: documentHeader.value,
    clearHeader: !documentHeader.value.trim(),
  })

  if (path) {
    recordRecentFile(path)
    if (isTauri()) await rememberWorkingDirectory(path)
  }
  parseResult.value = `Opened: ${name || 'document'} (${body.length} chars)`
  return true
}

const openRecentFile = async (path) => {
  if (!isTauri()) {
    parseResult.value = 'Recent files can only be opened in the desktop app.'
    return
  }
  try {
    const payload = await invoke('read_gly_file_content', { path })
    await openMdcText(payload.raw_text, recentFileLabel(path), path)
  } catch (error) {
    console.error('Unable to open recent file:', error)
    parseResult.value = 'Unable to open recent file: ' + (error.message || error)
  }
}

const openGlyFile = async () => {
  if (isTauri()) {
    try {
      const { open } = await import('@tauri-apps/plugin-dialog')
      const selected = await open({
        defaultPath: await getWorkingDirectoryForDialog(),
        multiple: false,
        filters: [{ name: 'JSesh / MDC', extensions: ['gly', 'hie', 'txt', 'mdc'] }],
      })
      if (!selected) return
      const path = typeof selected === 'string' ? selected : selected.path
      const payload = await invoke('read_gly_file_content', { path })
      await openMdcText(payload.raw_text, recentFileLabel(path), path)
      return
    } catch (e) {
      console.error('Tauri open failed:', e)
      parseResult.value = 'Unable to open file: ' + (e.message || e)
      return
    }
  }
  if (glyFileInput.value) glyFileInput.value.click()
}

function decodeMacRoman(bytes) {
  const hi = [
    0x00C4,0x00C5,0x00C7,0x00C9,0x00D1,0x00D6,0x00DC,0x00E1,0x00E0,0x00E2,0x00E4,0x00E3,0x00E5,0x00E7,0x00E9,0x00E8,
    0x00EA,0x00EB,0x00ED,0x00EC,0x00EE,0x00EF,0x00F1,0x00F3,0x00F2,0x00F4,0x00F6,0x00F5,0x00FA,0x00F9,0x00FB,0x00FC,
    0x2020,0x00B0,0x00A2,0x00A3,0x00A7,0x2022,0x00B6,0x00DF,0x00AE,0x00A9,0x2122,0x00B4,0x00A8,0x2260,0x00C6,0x00D8,
    0x221E,0x00B1,0x2264,0x2265,0x00A5,0x00B5,0x2202,0x2211,0x220F,0x03C0,0x222B,0x00AA,0x00BA,0x03A9,0x00E6,0x00F8,
    0x00BF,0x00A1,0x00AC,0x221A,0x0192,0x2248,0x2206,0x00AB,0x00BB,0x2026,0x00A0,0x00C0,0x00C3,0x00D5,0x0152,0x0153,
    0x2013,0x2014,0x201C,0x201D,0x2018,0x2019,0x00F7,0x25CA,0x00FF,0x0178,0x2044,0x20AC,0x2039,0x203A,0xFB01,0xFB02,
    0x2021,0x00B7,0x201A,0x201E,0x2030,0x00C2,0x00CA,0x00C1,0x00CB,0x00C8,0x00CD,0x00CE,0x00CF,0x00CC,0x00D3,0x00D4,
    0xF8FF,0x00D2,0x00DA,0x00DB,0x00D9,0x0131,0x02C6,0x02DC,0x00AF,0x02D8,0x02D9,0x02DA,0x00B8,0x02DD,0x02DB,0x02C7,
  ]
  let out = ''
  for (let i = 0; i < bytes.length; i++) {
    const b = bytes[i]
    out += b < 0x80 ? String.fromCharCode(b) : String.fromCharCode(hi[b - 0x80])
  }
  return out
}

function decodeTextFile(buffer) {
  try {
    return new TextDecoder('utf-8', { fatal: true }).decode(buffer)
  } catch {}
  try {
    return decodeMacRoman(new Uint8Array(buffer))
  } catch {}
  return new TextDecoder('utf-8').decode(buffer)
}

const importPdfRtfFile = async () => {
  if (isTauri()) {
    try {
      const { open } = await import('@tauri-apps/plugin-dialog')
      const selected = await open({
        defaultPath: await getWorkingDirectoryForDialog(),
        multiple: false,
        filters: [{ name: 'PDF / RTF with JSesh MdC', extensions: ['pdf', 'rtf'] }],
      })
      if (!selected) return
      const path = typeof selected === 'string' ? selected : selected.path
      const payload = await invoke('import_document_file_command', { path })
      const opened = await openMdcText(payload.raw_text, recentFileLabel(path), '')
      if (opened) {
        await rememberWorkingDirectory(path)
        parseResult.value = `Imported ${payload.format.toUpperCase()}: ${recentFileLabel(path)}`
      }
      return
    } catch (e) {
      console.error('Tauri import failed:', e)
      parseResult.value = 'Unable to import PDF/RTF: ' + (e.message || e)
      return
    }
  }
  if (importDocInput.value) importDocInput.value.click()
}

const importBrowserFile = async (file) => {
  if (!isTauri()) {
    parseResult.value = 'PDF / RTF import requires the Tauri desktop app.'
    return
  }
  const extMatch = (file.name || '').match(/\.([^.]+)$/)
  const extension = extMatch ? extMatch[1].toLowerCase() : null
  const bytes = Array.from(new Uint8Array(await file.arrayBuffer()))
  const payload = await invoke('import_document_bytes_command', { bytes, extension })
  const opened = await openMdcText(payload.raw_text, file.name, '')
  if (opened) {
    parseResult.value = `Imported ${payload.format.toUpperCase()}: ${file.name}`
  }
}

const onDragOver = () => {}

const onDrop = async (event) => {
  if (event.dataTransfer?.getData('application/x-jsesh-sign-code')) return
  const file = event.dataTransfer?.files?.[0]
  if (!file) return
  try {
    if (/\.(pdf|rtf)$/i.test(file.name || '')) {
      await importBrowserFile(file)
    } else {
      const buffer = await file.arrayBuffer()
      await openMdcText(decodeTextFile(buffer), file.name)
    }
  } catch (e) {
    parseResult.value = 'Error opening dropped file: ' + (e.message || e)
  }
}

const onGlyFileSelected = async (event) => {
  const file = event.target.files && event.target.files[0]
  if (!file) return
  try {
    const buffer = await file.arrayBuffer()
    await openMdcText(decodeTextFile(buffer), file.name)
  } catch (e) {
    parseResult.value = 'Error opening file: ' + (e.message || e)
  } finally {
    event.target.value = ''
  }
}

const onImportFileSelected = async (event) => {
  const file = event.target.files && event.target.files[0]
  if (!file) return
  try {
    await importBrowserFile(file)
  } catch (e) {
    parseResult.value = 'Unable to import PDF/RTF: ' + (e.message || e)
  } finally {
    event.target.value = ''
  }
}

const newDocument = async () => {
  if (!(await confirmDiscardChanges())) return
  let initialDoc = ''
  if (isTauri()) {
    try {
      initialDoc = await invoke('apply_document_settings_command', {
        mdc: '',
        preferencesJson: JSON.stringify(defaultDocumentSettings.value),
      })
    } catch {}
  }
  documentHeader.value = initialDoc
  docName.value = 'untitled'
  currentFilePath.value = ''
  svgOutput.value = ''
  jsonOutput.value = ''
  currentDocument.value = null
  lastFoundIndex.value = -1
  await setEditorBodyMdc('', {
    undoable: false,
    dirty: false,
    header: documentHeader.value,
    clearHeader: !documentHeader.value.trim(),
  })
  parseResult.value = 'New document'
}

const saveGlyFile = async () => {
  const text = fullDocumentMdc()
  if (isTauri()) {
    try {
      const { save } = await import('@tauri-apps/plugin-dialog')
      const { writeTextFile } = await import('@tauri-apps/plugin-fs')
      const { join } = await import('@tauri-apps/api/path')
      const directory = await getWorkingDirectoryForDialog()
      const defaultPath = currentFilePath.value || await join(directory, (docName.value || 'document') + '.gly')
      const path = await save({
        defaultPath,
        filters: [{ name: 'JSesh / MDC', extensions: ['gly', 'hie', 'txt', 'mdc'] }],
      })
      if (!path) return
      await writeTextFile(path, text)
      currentFilePath.value = path
      await rememberWorkingDirectory(path)
      docName.value = recentFileLabel(path).replace(/\.[^.]+$/, '') || docName.value
      isDirty.value = false
      recordRecentFile(path)
      parseResult.value = 'Saved: ' + path
      return
    } catch (e) {
      parseResult.value = 'Unable to save file: ' + (e.message || e)
      return
    }
  }
  const blob = new Blob([text], { type: 'text/plain;charset=utf-8' })
  const a = document.createElement('a')
  a.href = URL.createObjectURL(blob)
  a.download = (docName.value || 'document') + '.gly'
  a.click()
  URL.revokeObjectURL(a.href)
  isDirty.value = false
  parseResult.value = 'Saved: ' + (docName.value || 'document') + '.gly'
}

const saveCurrentFile = async () => {
  if (!currentFilePath.value || !isTauri()) {
    await saveGlyFile()
    return
  }
  try {
    const { writeTextFile } = await import('@tauri-apps/plugin-fs')
    await writeTextFile(currentFilePath.value, fullDocumentMdc())
    isDirty.value = false
    recordRecentFile(currentFilePath.value)
    parseResult.value = 'Saved: ' + currentFilePath.value
  } catch (error) {
    parseResult.value = 'Unable to save file: ' + (error.message || error)
  }
}

// ============================================================
// Export, Document Settings, Resources, Corpus & Templates
// ============================================================

const openExportDialog = () => {
  exportDialogError.value = ''
  showExportDialog.value = true
}

const rasterizeSvg = (svg, format, transparent) => new Promise((resolve, reject) => {
  const svgUrl = URL.createObjectURL(new Blob([svg], { type: 'image/svg+xml;charset=utf-8' }))
  const image = new Image()
  let settled = false
  const finish = (error, blob) => {
    if (settled) return
    settled = true
    URL.revokeObjectURL(svgUrl)
    if (error) reject(error)
    else resolve(blob)
  }
  image.onerror = () => finish(new Error('The rendered SVG could not be loaded for bitmap export.'))
  image.onload = () => {
    try {
      const width = image.naturalWidth
      const height = image.naturalHeight
      if (!width || !height) throw new Error('The rendered SVG has no bitmap dimensions.')
      const canvas = document.createElement('canvas')
      canvas.width = width
      canvas.height = height
      const context = canvas.getContext('2d')
      if (!context) throw new Error('A 2D canvas context is unavailable.')
      if (format === 'jpg' || !transparent) {
        context.fillStyle = '#ffffff'
        context.fillRect(0, 0, width, height)
      }
      context.drawImage(image, 0, 0, width, height)
      canvas.toBlob(blob => {
        if (!blob) finish(new Error('The browser could not encode the bitmap.'))
        else finish(null, blob)
      }, format === 'jpg' ? 'image/jpeg' : 'image/png')
    } catch (error) {
      finish(error)
    }
  }
  image.src = svgUrl
})

const saveExportPreferencesLocal = (opts) => {
  exportPreferences.value = { ...opts }
  try { localStorage.setItem(exportPreferencesStorageKey, JSON.stringify(opts)) } catch {}
}

const executeMergedExport = async (opts, explicitPath = '') => {
  const source = opts.selectionOnly && selectedItemCount.value > 0
    ? await selectedMdc()
    : fullDocumentMdc()
  if (!source.trim()) {
    exportDialogError.value = 'There is no MdC text to export.'
    return
  }

  exportDialogError.value = ''
  isExporting.value = true
  try {
    const ext = opts.format === 'unicode' ? 'txt' : opts.format
    let targetPath = explicitPath
    if (isTauri() && !targetPath) {
      const { save } = await import('@tauri-apps/plugin-dialog')
      const { join } = await import('@tauri-apps/api/path')
      const dir = await getWorkingDirectoryForDialog()
      targetPath = await save({
        defaultPath: await join(dir, `${docName.value || 'document'}.${ext}`),
        filters: [{ name: `${opts.format.toUpperCase()} export`, extensions: [ext] }],
      })
      if (!targetPath) return
    }

    if (opts.format === 'unicode') {
      const text = isTauri()
        ? await invoke('export_to_unicode', {
            mdc: source,
            includeFormatControls: !!opts.unicodeControls,
            includeApproximations: !!opts.unicodeApproximations,
            rtl: !!opts.unicodeRtl,
          })
        : source
      if (isTauri()) {
        const { writeTextFile } = await import('@tauri-apps/plugin-fs')
        await writeTextFile(targetPath, text)
      } else {
        const blob = new Blob([text], { type: 'text/plain;charset=utf-8' })
        const a = document.createElement('a')
        a.href = URL.createObjectURL(blob)
        a.download = `${docName.value || 'document'}.txt`
        a.click()
        URL.revokeObjectURL(a.href)
      }
    } else if (opts.format === 'jpg') {
      const svg = await renderMdcToSvg(source, Math.round((opts.cadratHeight || 18) * (opts.scale || 1)))
      const blob = await rasterizeSvg(svg, 'jpg', false)
      if (isTauri()) {
        const { writeFile } = await import('@tauri-apps/plugin-fs')
        await writeFile(targetPath, new Uint8Array(await blob.arrayBuffer()))
      } else {
        const a = document.createElement('a')
        a.href = URL.createObjectURL(blob)
        a.download = `${docName.value || 'document'}.jpg`
        a.click()
        URL.revokeObjectURL(a.href)
      }
    } else if (isTauri()) {
      const userDir = appPreferences.value.fonts.glyphFolder || null
      const fontPreferences = fontPreferencesPayload.value
      if (opts.format === 'svg' && opts.background) {
        const svg = await invoke('render_mdc_to_svg', {
          mdc: source,
          scale: opts.scale,
          cadratHeight: opts.cadratHeight,
          background: true,
          userDir,
          fontPreferences,
        })
        const { writeTextFile } = await import('@tauri-apps/plugin-fs')
        await writeTextFile(targetPath, svg)
      } else if (opts.format === 'png' && opts.transparent) {
        const b64 = await invoke('export_to_png_base64', {
          mdc: source,
          scale: opts.scale,
          cadratHeight: opts.cadratHeight,
          background: 'transparent',
          userDir,
          fontPreferences,
        })
        const raw = atob(b64)
        const bytes = new Uint8Array(raw.length)
        for (let i = 0; i < raw.length; i++) bytes[i] = raw.charCodeAt(i)
        const { writeFile } = await import('@tauri-apps/plugin-fs')
        await writeFile(targetPath, bytes)
      } else {
        await invoke('export_document_file', {
          mdc: source,
          path: targetPath,
          format: opts.format,
          scale: opts.scale,
          cadratHeight: opts.cadratHeight,
          paginated: !!opts.paginated,
          rtfMode: opts.rtfMode,
          background: !!opts.background,
          transparent: !!opts.transparent,
          userDir,
          fontPreferences,
        })
      }
    } else if (opts.format === 'svg') {
      const svg = await renderMdcToSvg(source, Math.round((opts.cadratHeight || 18) * (opts.scale || 1)))
      const a = document.createElement('a')
      a.href = URL.createObjectURL(new Blob([svg], { type: 'image/svg+xml;charset=utf-8' }))
      a.download = `${docName.value || 'document'}.svg`
      a.click()
      URL.revokeObjectURL(a.href)
    } else if (opts.format === 'html') {
      const svg = await renderMdcToSvg(source, Math.round((opts.cadratHeight || 18) * (opts.scale || 1)))
      const html = `<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><title>${docName.value || 'JSesh'}</title></head><body>${svg}</body></html>`
      const a = document.createElement('a')
      a.href = URL.createObjectURL(new Blob([html], { type: 'text/html;charset=utf-8' }))
      a.download = `${docName.value || 'document'}.html`
      a.click()
      URL.revokeObjectURL(a.href)
    } else if (opts.format === 'png') {
      const svg = await renderMdcToSvg(source, Math.round((opts.cadratHeight || 18) * (opts.scale || 1)))
      const blob = await rasterizeSvg(svg, 'png', !!opts.transparent)
      const a = document.createElement('a')
      a.href = URL.createObjectURL(blob)
      a.download = `${docName.value || 'document'}.png`
      a.click()
      URL.revokeObjectURL(a.href)
    } else {
      throw new Error('PDF, EPS, and RTF export require the desktop app.')
    }

    if (isTauri() && targetPath) await rememberWorkingDirectory(targetPath)
    saveExportPreferencesLocal(opts)
    lastExportState.value = { opts: { ...opts }, path: targetPath }
    showExportDialog.value = false
    parseResult.value = `Exported ${opts.format.toUpperCase()}${targetPath ? ': ' + recentFileLabel(targetPath) : ''}`
  } catch (error) {
    console.error('Export failed:', error)
    exportDialogError.value = 'Export failed: ' + (error.message || error)
  } finally {
    isExporting.value = false
  }
}

const runMergedExport = (opts) => executeMergedExport(opts, '')

const exportAgain = async () => {
  if (!lastExportState.value) {
    openExportDialog()
    return
  }
  await executeMergedExport(lastExportState.value.opts, lastExportState.value.path)
}

const runQuickPdfExport = async () => {
  if (!isTauri()) {
    parseResult.value = 'Quick PDF Export requires the desktop app.'
    return
  }
  try {
    let folder = (appPreferences.value.export.quickPdfFolder || '').trim()
    if (!folder) {
      const { open } = await import('@tauri-apps/plugin-dialog')
      const selected = await open({
        directory: true,
        multiple: false,
        title: 'Choose Quick PDF Export Folder',
      })
      if (typeof selected !== 'string' || !selected.trim()) return
      folder = selected.trim()
      appPreferences.value.export.quickPdfFolder = folder
      try {
        localStorage.setItem(preferencesStorageKey, JSON.stringify(appPreferences.value))
      } catch {}
    }
    const selection = selectedItemCount.value > 0 ? await selectedMdc() : null
    const savedPath = await invoke('quick_pdf_export_command', {
      folder,
      mdc: fullDocumentMdc(),
      selectionMdc: selection && selection.trim() ? selection : null,
      cadratHeight: appPreferences.value.export.quadratHeightFile || 18,
      userDir: appPreferences.value.fonts.glyphFolder || null,
      fontPreferences: fontPreferencesPayload.value,
    })
    parseResult.value = `Quick PDF exported: ${recentFileLabel(savedPath)}`
  } catch (error) {
    parseResult.value = 'Quick PDF export failed: ' + (error?.message || error)
  }
}

const openImportSignDialog = () => {
  showImportSignDialog.value = true
}

const onImportedSignSavedToFolder = async ({ path, code, folder }) => {
  if (folder && folder !== appPreferences.value.fonts.glyphFolder) {
    appPreferences.value.fonts.glyphFolder = folder
    try {
      localStorage.setItem(preferencesStorageKey, JSON.stringify(appPreferences.value))
    } catch {}
  }
  if (wysiwygEditor.value) {
    await wysiwygEditor.value.setOptions({ glyphFolder: folder || '' })
    await wysiwygEditor.value.render()
  }
  showImportSignDialog.value = false
  parseResult.value = `Imported custom glyph ${code}: ${recentFileLabel(path)}`
}

const applyUpdatedDocumentHeader = async (updatedFull) => {
  const { header } = await splitJSeshHeader(updatedFull)
  documentHeader.value = header
  mdcInput.value = updatedFull
  isDirty.value = true
  await wysiwygEditor.value?.setOptions({ header, clearHeader: !header.trim() })
  await wysiwygEditor.value?.render()
  if (isTauri()) {
    documentEmbeddedSigns.value = await invoke('list_embedded_signs_command', { mdc: fullDocumentMdc() })
  }
}

const onImportedSignEmbedded = async (payload) => {
  try {
    if (payload?.raw_text) {
      await applyUpdatedDocumentHeader(payload.raw_text)
    }
    showImportSignDialog.value = false
    parseResult.value = `Embedded custom sign ${payload?.sign?.code || ''}`
  } catch (error) {
    parseResult.value = 'Unable to embed imported sign: ' + (error?.message || error)
  }
}

const copyUnicodeFromExport = async (opts) => {
  const source = opts.selectionOnly && selectedItemCount.value > 0
    ? await selectedMdc()
    : fullDocumentMdc()
  if (!source.trim()) {
    exportDialogError.value = 'There is no MdC text to copy.'
    return
  }
  try {
    const text = isTauri()
      ? await invoke('export_to_unicode', {
          mdc: source,
          includeFormatControls: !!opts.unicodeControls,
          includeApproximations: !!opts.unicodeApproximations,
          rtl: !!opts.unicodeRtl,
        })
      : source
    await navigator.clipboard.writeText(text)
    parseResult.value = opts.unicodeControls ? 'Copied Unicode V17' : 'Copied Plain Unicode'
  } catch (error) {
    exportDialogError.value = 'Copy Unicode failed: ' + (error.message || error)
  }
}

const openDocumentSettings = async () => {
  docSettingsError.value = ''
  try {
    if (isTauri()) {
      docSettingsDraft.value = await invoke('parse_document_settings_command', { mdc: fullDocumentMdc() })
    } else {
      docSettingsDraft.value = JSON.parse(JSON.stringify(defaultDocumentSettings.value))
    }
    showDocumentSettings.value = true
  } catch (error) {
    parseResult.value = 'Unable to read document settings: ' + (error.message || error)
  }
}

const applyDocumentSettings = async (prefs) => {
  docSettingsError.value = ''
  try {
    let updatedFull
    if (isTauri()) {
      updatedFull = await invoke('apply_document_settings_command', {
        mdc: fullDocumentMdc(),
        preferencesJson: JSON.stringify(prefs),
      })
    } else {
      const dirLine = prefs.settings.dir === 'RightToLeft' ? 'rl' : 'lr'
      const layoutLine = prefs.settings.layout === 'Vertical' ? 'columns' : 'lines'
      updatedFull = `++JSesh_Info 2.0 +s\n++JSesh_layout ${layoutLine} +s\n++JSesh_dir ${dirLine} +s\n` + (wysiwygState.value.mdc || '')
    }
    const { header } = await splitJSeshHeader(updatedFull)
    documentHeader.value = header
    mdcInput.value = updatedFull
    isDirty.value = true
    await wysiwygEditor.value?.setOptions({
      header,
      textDirection: prefs.settings.dir === 'RightToLeft' ? 'RIGHT_TO_LEFT' : 'LEFT_TO_RIGHT',
      textOrientation: prefs.settings.layout === 'Vertical' ? 'VERTICAL' : 'HORIZONTAL',
    })
    showDocumentSettings.value = false
    parseResult.value = 'Document settings updated'
  } catch (error) {
    docSettingsError.value = 'Unable to apply settings: ' + (error.message || error)
  }
}

const saveDefaultDocumentSettings = (prefs) => {
  defaultDocumentSettings.value = JSON.parse(JSON.stringify(prefs))
  try {
    localStorage.setItem(defaultDocSettingsStorageKey, JSON.stringify(prefs))
    parseResult.value = 'Saved default settings for new documents'
  } catch (error) {
    docSettingsError.value = 'Could not save defaults: ' + (error.message || error)
  }
}

const openDocumentResources = async () => {
  try {
    if (isTauri()) {
      documentEmbeddedSigns.value = await invoke('list_embedded_signs_command', { mdc: fullDocumentMdc() })
    } else {
      documentEmbeddedSigns.value = { max_id: 0, signs: [] }
    }
    showDocumentResources.value = true
  } catch (error) {
    parseResult.value = 'Unable to read document resources: ' + (error.message || error)
  }
}

const addEmbeddedSignFromSvg = async ({ variantOf, description }) => {
  if (!isTauri()) {
    parseResult.value = 'Adding embedded signs from SVG requires the desktop app.'
    return
  }
  try {
    const { open } = await import('@tauri-apps/plugin-dialog')
    const selected = await open({
      multiple: false,
      filters: [{ name: 'SVG Sign', extensions: ['svg'] }],
    })
    if (!selected) return
    const svgPath = typeof selected === 'string' ? selected : selected.path
    const payload = await invoke('add_embedded_sign_from_svg_command', {
      mdc: fullDocumentMdc(),
      svgPath,
      variantOf: variantOf || null,
      description: description || '',
    })
    await applyUpdatedDocumentHeader(payload.raw_text)
    parseResult.value = `Added embedded sign ${payload.sign.code}`
  } catch (error) {
    parseResult.value = 'Unable to add embedded sign: ' + (error?.message || error)
  }
}

const updateEmbeddedSign = async ({ code, variantOf, description }) => {
  if (!isTauri()) return
  try {
    const updatedFull = await invoke('update_embedded_sign_command', {
      mdc: fullDocumentMdc(),
      code,
      variantOf: variantOf || null,
      description: description || '',
    })
    await applyUpdatedDocumentHeader(updatedFull)
    parseResult.value = `Updated embedded sign ${code}`
  } catch (error) {
    parseResult.value = 'Unable to update embedded sign: ' + (error?.message || error)
  }
}

const exportAllEmbeddedSigns = async () => {
  if (!isTauri()) return
  try {
    const { open } = await import('@tauri-apps/plugin-dialog')
    const folder = await open({ directory: true, multiple: false, title: 'Export All Embedded Signs' })
    if (typeof folder !== 'string' || !folder.trim()) return
    const count = await invoke('export_all_embedded_signs_command', {
      mdc: fullDocumentMdc(),
      folder,
    })
    parseResult.value = `Exported ${count} embedded sign(s) to ${recentFileLabel(folder)}`
  } catch (error) {
    parseResult.value = 'Unable to export embedded signs: ' + (error?.message || error)
  }
}

const removeEmbeddedSign = async (code) => {
  try {
    if (isTauri()) {
      const uses = await invoke('count_embedded_sign_uses_command', {
        mdc: fullDocumentMdc(),
        code,
      })
      if (uses > 0) {
        const { confirm } = await import('@tauri-apps/plugin-dialog')
        const ok = await confirm(
          `Embedded sign "${code}" is used ${uses} time(s) in this document. Remove it anyway?`,
          { title: 'Remove Embedded Sign', kind: 'warning' },
        )
        if (!ok) return
      }
    }
    const updatedFull = await invoke('remove_embedded_sign_command', {
      mdc: fullDocumentMdc(),
      code,
    })
    await applyUpdatedDocumentHeader(updatedFull)
    parseResult.value = `Removed embedded sign ${code}`
  } catch (error) {
    parseResult.value = 'Unable to remove embedded sign: ' + (error?.message || error)
  }
}

const openTemplatesDialog = async () => {
  try {
    if (isTauri()) {
      templateItems.value = await invoke('list_templates_command')
    } else {
      templateItems.value = [
        { id: 'ltr', name: 'Horizontal Left-to-Right', description: 'Lines, left to right.', document: '++JSesh_Info 2.0 +s\n++JSesh_layout lines +s\n++JSesh_dir lr +s\n' },
        { id: 'rtl', name: 'Horizontal Right-to-Left', description: 'Lines, right to left.', document: '++JSesh_Info 2.0 +s\n++JSesh_layout lines +s\n++JSesh_dir rl +s\n' },
        { id: 'col-rtl', name: 'Columns Right-to-Left', description: 'Vertical columns, right to left.', document: '++JSesh_Info 2.0 +s\n++JSesh_layout columns +s\n++JSesh_dir rl +s\n' },
      ]
    }
    libraryDialogMode.value = 'templates'
  } catch (error) {
    parseResult.value = 'Unable to load templates: ' + (error.message || error)
  }
}

const openCorpusDialog = async () => {
  try {
    if (isTauri()) {
      corpusItems.value = await invoke('list_corpus_files_command')
    } else {
      corpusItems.value = []
    }
    libraryDialogMode.value = 'corpus'
  } catch (error) {
    parseResult.value = 'Unable to load corpus: ' + (error.message || error)
  }
}

const openFolderSearchDialog = () => {
  folderSearchHits.value = []
  libraryDialogMode.value = 'folder-search'
}

const openTemplate = async (tpl) => {
  const opened = await openMdcText(tpl.document, tpl.name, '')
  if (opened) libraryDialogMode.value = ''
}

const openPathFromLibrary = async (path, name) => {
  if (!isTauri()) return
  try {
    const payload = await invoke('read_gly_file_content', { path })
    const opened = await openMdcText(payload.raw_text, name || recentFileLabel(path), path)
    if (opened) libraryDialogMode.value = ''
  } catch (error) {
    parseResult.value = 'Unable to open file: ' + (error.message || error)
  }
}

const browseSearchFolder = async () => {
  if (!isTauri()) return
  try {
    const { open } = await import('@tauri-apps/plugin-dialog')
    const selected = await open({ directory: true, multiple: false })
    if (typeof selected === 'string') currentDirectory.value = selected
  } catch (error) {
    parseResult.value = 'Unable to browse folder: ' + (error.message || error)
  }
}

const searchMdcInFolder = async ({ folder, query, mode }) => {
  if (!isTauri()) return
  if (!folder?.trim() || !query?.trim()) return
  isSearchingFolder.value = true
  try {
    folderSearchHits.value = await invoke('search_mdc_in_folder_command', {
      folder: folder.trim(),
      query: query.trim(),
      mode: mode || 'auto',
      maxResults: 200,
    })
    parseResult.value = `Found ${folderSearchHits.value.length} matches`
  } catch (error) {
    parseResult.value = 'Folder search error: ' + (error.message || error)
  } finally {
    isSearchingFolder.value = false
  }
}

// ============================================================
// MdC / Rust Model Split Panels & SVG Preview
// ============================================================

const applyMdcInputToEditor = async () => {
  const raw = mdcInput.value || ''
  const { header, body } = await splitJSeshHeader(raw)
  documentHeader.value = header
  await setEditorBodyMdc(body, {
    undoable: true,
    dirty: true,
    header,
    clearHeader: !header.trim(),
  })
  parseResult.value = 'Applied MdC to editor'
}

const parseMDC = async () => {
  const { body } = await splitJSeshHeader(mdcInput.value || fullDocumentMdc())
  const source = body.trim()
  try {
    if (source.length > 4000) {
      parseResult.value = 'Large text: Rust model parse skipped'
      jsonOutput.value = '(Model parse skipped for large text)'
      return
    }
    const r = await invoke('parse_mdc_command', { mdc: source })
    const doc = JSON.parse(r)
    currentDocument.value = doc
    jsonOutput.value = JSON.stringify(doc, null, 2)
    parseResult.value = 'Parsed Rust model'
  } catch (e) {
    parseResult.value = 'Parse error: ' + (e.message || e)
  }
}

const renderMdcToSvg = async (source, cadratHeight) => {
  return await invoke('render_mdc_to_svg', {
    mdc: source,
    cadratHeight: cadratHeight || 45,
    userDir: appPreferences.value.fonts.glyphFolder || null,
    fontPreferences: fontPreferencesPayload.value,
  })
}

const renderRustSVG = async () => {
  const source = (mdcInput.value || fullDocumentMdc()).trim() || 'A1 A2 G17'
  isRendering.value = true
  try {
    svgOutput.value = await renderMdcToSvg(source, 48)
    parseResult.value = 'Rendered Rust SVG'
  } catch (e) {
    parseResult.value = 'SVG error: ' + (e.message || e)
  } finally {
    isRendering.value = false
  }
}

const copyMDC = async () => {
  const text = mdcInput.value || fullDocumentMdc()
  try {
    await navigator.clipboard.writeText(text)
    parseResult.value = 'MdC copied'
  } catch (e) {
    parseResult.value = 'Copy failed: ' + (e.message || e)
  }
}

const exportJSON = () => {
  if (!currentDocument.value) { parseResult.value = 'Parse model first'; return }
  const blob = new Blob([JSON.stringify(currentDocument.value, null, 2)], { type: 'application/json' })
  const a = document.createElement('a')
  a.href = URL.createObjectURL(blob)
  a.download = (docName.value || 'document') + '.json'
  a.click()
  URL.revokeObjectURL(a.href)
  parseResult.value = 'JSON exported'
}

const copyJSON = async () => {
  if (!jsonOutput.value) { parseResult.value = 'No JSON to copy'; return }
  try {
    await navigator.clipboard.writeText(jsonOutput.value)
    parseResult.value = 'JSON copied'
  } catch (e) {
    parseResult.value = 'Copy failed: ' + (e.message || e)
  }
}

// ============================================================
// Sign Palette
// ============================================================

const normalizeSignEntry = (sign) => ({
  ...sign,
  code: typeof sign?.code === 'string' ? sign.code : (sign?.code?.code || ''),
})

const signFamilyOf = (sign) => {
  if (sign?.family) return String(sign.family).toUpperCase()
  const match = String(sign?.code || '').match(/^(?:US[0-9]+)?(Aa|Ff|NL|NU|[A-Z])[0-9]/i)
  return match ? match[1].toUpperCase() : ''
}

const signTooltip = (sign) => {
  const parts = [sign.code]
  if (sign.unicode) parts.push(sign.unicode)
  const label = sign.name_en || sign.name_fr
  if (label && label !== sign.code) parts.push(`- ${label}`)
  if (Array.isArray(sign.values) && sign.values.length) parts.push(`[${sign.values.join(', ')}]`)
  return parts.join(' ')
}

const loadSignPalette = async () => {
  try {
    const famJson = await invoke('list_sign_families')
    const fams = JSON.parse(famJson)
    if (Array.isArray(fams) && fams.length) families.value = fams
  } catch {}
  try {
    const json = await invoke('list_sign_info')
    const data = JSON.parse(json)
    const rawSigns = Array.isArray(data) ? data : (data.signs || [])
    const signs = rawSigns.map(normalizeSignEntry).filter(s => s.code)
    allSigns.value = signs
    allSignCodes.value = signs.map(s => s.code).sort((a, b) => a.localeCompare(b, undefined, { numeric: true, sensitivity: 'base' }))
    selectCategory(selectedFamily.value)
    return
  } catch {}
  try {
    const base = new URL('glyphs-data/', window.location.origin + import.meta.env.BASE_URL).href
    const res = await fetch(base + 'glyph-index.json')
    if (!res.ok) throw new Error('glyph-index.json not found')
    const data = await res.json()
    const codes = Object.keys(data.glyphs || {}).sort((a, b) => a.localeCompare(b, undefined, { numeric: true, sensitivity: 'base' }))
    allSignCodes.value = codes
    allSigns.value = codes.map(code => ({ code }))
    selectCategory(selectedFamily.value)
  } catch {
    allSignCodes.value = ['A1', 'A2', 'D4', 'D21', 'F35', 'G17', 'N35', 'R8', 'X1', 'Z1']
    allSigns.value = allSignCodes.value.map(code => ({ code }))
    selectCategory('A')
  }
}

const signsForFamily = (family) => {
  const f = (family || '').toUpperCase()
  const source = allSigns.value.length ? allSigns.value : allSignCodes.value.map(code => ({ code }))
  if (!f) return source
  return source.filter(s => signFamilyOf(s) === f)
}

const ensurePaletteGlyphSvgs = async (items) => {
  if (!isTauri() || !Array.isArray(items) || items.length === 0) return
  const missing = []
  const seen = new Set()
  for (const item of items) {
    const code = (item?.code || '').trim()
    if (!code || seen.has(code)) continue
    if (Object.prototype.hasOwnProperty.call(paletteGlyphSvgs.value, code)) continue
    seen.add(code)
    missing.push(code)
  }
  if (missing.length === 0) return
  try {
    const rendered = await invoke('render_sign_glyphs_batch', {
      codes: missing,
      userDir: appPreferences.value.fonts.glyphFolder || null,
    })
    const updates = {}
    for (const code of missing) {
      updates[code] = rendered?.[code] || ''
    }
    paletteGlyphSvgs.value = { ...paletteGlyphSvgs.value, ...updates }
  } catch (error) {
    console.error('Unable to render palette glyph previews:', error)
  }
}

watch(showPalette, (open) => {
  if (open) ensurePaletteGlyphSvgs(searchResults.value)
})

watch(
  () => appPreferences.value.fonts.glyphFolder,
  () => {
    paletteGlyphSvgs.value = {}
    if (searchResults.value.length) ensurePaletteGlyphSvgs(searchResults.value)
  },
)

const selectCategory = (cat) => {
  selectedFamily.value = cat
  searchPattern.value = ''
  const list = signsForFamily(cat)
  searchResults.value = list.slice(0, 120)
  searchCount.value = list.length
  ensurePaletteGlyphSvgs(searchResults.value)
}

const startSignDrag = (event, code) => {
  if (!event.dataTransfer) return
  event.dataTransfer.setData('application/x-jsesh-sign-code', code)
  event.dataTransfer.setData('text/plain', code)
  event.dataTransfer.effectAllowed = 'copy'
}

const searchSigns = async () => {
  const rawPattern = (searchPattern.value || '').trim()
  const ptn = rawPattern.toLowerCase()
  if (!ptn) { selectCategory(selectedFamily.value); return }
  try {
    const r = await invoke('search_signs', { pattern: rawPattern })
    const results = JSON.parse(r).map(normalizeSignEntry)
    searchCount.value = results.length
    searchResults.value = results.slice(0, 120)
    ensurePaletteGlyphSvgs(searchResults.value)
    return
  } catch {}
  const source = allSigns.value.length ? allSigns.value : allSignCodes.value.map(code => ({ code }))
  const filtered = source.filter(s =>
    (s.code || '').toLowerCase().includes(ptn) ||
    (s.name_en || '').toLowerCase().includes(ptn) ||
    (s.name_fr || '').toLowerCase().includes(ptn) ||
    (Array.isArray(s.values) && s.values.some(v => v.toLowerCase().includes(ptn))) ||
    (Array.isArray(s.tags) && s.tags.some(t => t.toLowerCase().includes(ptn))) ||
    (s.description || '').toLowerCase().includes(ptn))
  searchCount.value = filtered.length
  searchResults.value = filtered.slice(0, 120)
  ensurePaletteGlyphSvgs(searchResults.value)
}

// ============================================================
// Central Command Dispatcher (8 Menus, Context Menu, Toolbar, Command Finder)
// ============================================================

const executeCommand = async (id) => {
  const editor = wysiwygEditor.value
  switch (id) {
    // File
    case 'file.new': await newDocument(); break
    case 'file.new_from_template': await openTemplatesDialog(); break
    case 'file.open': await openGlyFile(); break
    case 'file.import_pdf_rtf': await importPdfRtfFile(); break
    case 'file.close':
      if (isTauri() && getCurrentWindow().label !== 'main') {
        await getCurrentWindow().close()
      } else {
        await newDocument()
      }
      break
    case 'file.clear_recent': clearRecentFiles(); break
    case 'file.save': await saveCurrentFile(); break
    case 'file.save_as': await saveGlyFile(); break
    case 'file.export': openExportDialog(); break
    case 'file.export_again': await exportAgain(); break
    case 'file.quick_pdf_export': await runQuickPdfExport(); break
    case 'file.document_settings': await openDocumentSettings(); break
    case 'file.document_resources': await openDocumentResources(); break
    case 'file.import_custom_sign': openImportSignDialog(); break
    case 'file.browse_corpus': await openCorpusDialog(); break
    case 'file.export_text_library': await exportTextLibrary(); break
    case 'file.exit':
      if (isTauri() && (await confirmDiscardChanges())) {
        allowWindowClose = true
        await invoke('exit_application_command')
      }
      break

    // Edit
    case 'edit.undo': await undo(); break
    case 'edit.redo': await redo(); break
    case 'edit.cut':
      if (selectedItemCount.value > 0) {
        await copyAsFormat(defaultCopyFormat())
        await editor?.deleteSelection()
        parseResult.value = 'Cut selection'
      }
      break
    case 'edit.copy': await copyAsFormat(defaultCopyFormat()); break
    case 'edit.copy_as.pdf': await copyAsFormat('pdf'); break
    case 'edit.copy_as.rtf': await copyAsFormat('rtf'); break
    case 'edit.copy_as.mdc': await copyAsFormat('mdc'); break
    case 'edit.copy_as.unicode': await copyAsFormat('unicode'); break
    case 'edit.copy_as.unicode17': await copyAsFormat('unicode17'); break
    case 'edit.copy_as.svg': await copyAsFormat('svg'); break
    case 'edit.copy_as.png': await copyAsFormat('png'); break
    case 'edit.copy_size.small': setCopySize('small'); parseResult.value = 'Copy size: Small'; break
    case 'edit.copy_size.large': setCopySize('large'); parseResult.value = 'Copy size: Large'; break
    case 'edit.copy_size.wysiwyg': setCopySize('wysiwyg'); parseResult.value = 'Copy size: WYSIWYG'; break
    case 'edit.paste': await pasteFromClipboard(); break
    case 'edit.delete': await editor?.deleteSelection(); break
    case 'edit.select_all': await editor?.selectAll(); editor?.focus(); break
    case 'edit.deselect_all': await editor?.escape(); editor?.focus(); break
    case 'edit.find': openFindBar(); break
    case 'edit.find_next':
      if (!showFindBar.value || !findQuery.value.trim()) openFindBar()
      else await findInDocument(true)
      break
    case 'edit.find_in_folder': openFolderSearchDialog(); break
    case 'edit.find_command': showCommandFinder.value = true; break
    case 'edit.preferences': openPreferences(); break

    // View
    case 'view.zoom_in': zoomIn(); break
    case 'view.zoom_out': zoomOut(); break
    case 'view.zoom_actual': zoomReset(); break
    case 'view.toggle_toolbar': showToolbar.value = !showToolbar.value; break
    case 'view.toggle_palette': showPalette.value = !showPalette.value; break
    case 'view.toggle_mdc_bar': showMdcPanels.value = !showMdcPanels.value; break
    case 'view.toggle_kerning_marks': showKerningMarks.value = !showKerningMarks.value; break
    case 'view.toggle_tabs': showTabs.value = !showTabs.value; break
    case 'view.toggle_line_breaks': showLineBreaks.value = !showLineBreaks.value; break
    case 'view.toggle_zone_limits': showZoneLimits.value = !showZoneLimits.value; break
    case 'view.toggle_page_limits': showPageLimits.value = !showPageLimits.value; break
    case 'view.toggle_wrap_lines': wrapLines.value = !wrapLines.value; break
    case 'view.toggle_inner_cursor':
      await editor?.toggleInnerCursor()
      editor?.focus()
      parseResult.value = wysiwygState.value.innerCursor ? 'Inner cursor enabled' : 'Inner cursor disabled'
      break
    case 'view.arrows_visual':
      appPreferences.value.other.arrowKeyPolicy = 'VISUAL'
      persistArrowPreferences()
      applyEditorArrowPolicy()
      parseResult.value = 'Arrows: Visual direction'
      break
    case 'view.arrows_ltr':
      appPreferences.value.other.arrowKeyPolicy = 'LOGICAL_SWITCHABLE'
      appPreferences.value.other.arrowKeyDirection = 'LEFT_TO_RIGHT'
      editorArrowDirection.value = 'LEFT_TO_RIGHT'
      persistArrowPreferences()
      applyEditorArrowPolicy()
      parseResult.value = 'Arrows: Logical Left-to-Right'
      break
    case 'view.arrows_rtl':
      appPreferences.value.other.arrowKeyPolicy = 'LOGICAL_SWITCHABLE'
      appPreferences.value.other.arrowKeyDirection = 'RIGHT_TO_LEFT'
      editorArrowDirection.value = 'RIGHT_TO_LEFT'
      persistArrowPreferences()
      applyEditorArrowPolicy()
      parseResult.value = 'Arrows: Logical Right-to-Left'
      break

    // Insert
    case 'insert.choose_sign':
      showPalette.value = true
      nextTick(() => {
        paletteSearchInput.value?.focus()
        paletteSearchInput.value?.select()
      })
      break
    case 'insert.mode.hieroglyphs': await setEditorInputMode('HIEROGLYPHS'); break
    case 'insert.mode.latin': await setEditorInputMode('LATIN'); break
    case 'insert.mode.italic': await setEditorInputMode('ITALIC'); break
    case 'insert.mode.bold': await setEditorInputMode('BOLD'); break
    case 'insert.mode.transliteration': await setEditorInputMode('TRANSLITERATION'); break
    case 'insert.mode.uppercase_transliteration': await setEditorInputMode('UPPERCASE_TRANSLITERATION'); break
    case 'insert.mode.line_number': await setEditorInputMode('LINE_NUMBER'); break
    case 'insert.space': insertMdcIntoEditor('..', 'Inserted space'); break
    case 'insert.half_space': insertMdcIntoEditor('.', 'Inserted half space'); break
    case 'insert.line_break': insertMdcIntoEditor('!', 'Inserted line break'); break
    case 'insert.page_break': insertMdcIntoEditor('!!', 'Inserted page break'); break
    case 'insert.next_line_number':
      await editor?.insertNextLineNumber()
      editor?.focus()
      parseResult.value = 'Inserted next line number'
      break
    case 'insert.red_point': insertMdcIntoEditor('o', 'Inserted red point'); break
    case 'insert.black_point': insertMdcIntoEditor('O', 'Inserted black point'); break
    case 'insert.shading.full': insertMdcIntoEditor('//', 'Inserted full shading'); break
    case 'insert.shading.horizontal': insertMdcIntoEditor('h/', 'Inserted horizontal shading'); break
    case 'insert.shading.vertical': insertMdcIntoEditor('v/', 'Inserted vertical shading'); break
    case 'insert.shading.quarter': insertMdcIntoEditor('/', 'Inserted quarter shading'); break
    case 'insert.kerning.horizontal': insertMdcIntoEditor('%hkern', 'Inserted horizontal kerning'); break
    case 'insert.kerning.vertical': insertMdcIntoEditor('%vkern', 'Inserted vertical kerning'); break
    case 'insert.tab': await editor?.insertTab(); editor?.focus(); parseResult.value = 'Inserted tab'; break
    case 'insert.tab_next': await editor?.moveTabToNextStop(); editor?.focus(); break
    case 'insert.tab_prev': await editor?.moveTabToPreviousStop(); editor?.focus(); break
    case 'insert.tab_align.start': await editor?.setTabAlignment('START'); editor?.focus(); break
    case 'insert.tab_align.center': await editor?.setTabAlignment('CENTER'); editor?.focus(); break
    case 'insert.tab_align.end': await editor?.setTabAlignment('END'); editor?.focus(); break
    case 'insert.tab_align.justify': await editor?.setTabAlignment('JUSTIFY'); editor?.focus(); break
    case 'insert.cartouche.cartouche': await editor?.cartouche(); editor?.focus(); parseResult.value = 'Inserted cartouche'; break
    case 'insert.cartouche.serekh': await wrapSelectionInCartouche('S'); break
    case 'insert.cartouche.hwt': await wrapSelectionInCartouche('H'); break
    case 'insert.cartouche.castle': await wrapSelectionInCartouche('F'); break
    case 'insert.cartouche.circular': await wrapSelectionInCartouche('G'); break
    case 'insert.zone': await openZoneModal(); break
    case 'insert.haplography': openAnnotationModal('haplography'); break
    case 'insert.lacuna': openAnnotationModal('lacuna'); break
    case 'insert.short_text': openShortTextModal(); break

    // Format
    case 'format.reverse_sign': applyReverseSign(); break
    case 'format.rotation': openRotationModal(); break
    case 'format.flag.red': await runEditorMutation('toggleSignFlag', 'red'); break
    case 'format.flag.wide': await runEditorMutation('toggleSignFlag', 'l'); break
    case 'format.flag.ignored': await runEditorMutation('toggleSignFlag', 'i'); break
    case 'format.paint_red': paintSelectionColor(true); break
    case 'format.paint_black': paintSelectionColor(false); break
    case 'format.shade': applyShadingMask(15); break
    case 'format.unshade': applyShadingMask(0); break
    case 'format.shading': openShadingModal(); break
    case 'format.philology.markers': await openPhilologyModal(); break
    case 'format.word.inside': setWordEnding('NONE'); break
    case 'format.word.end': setWordEnding('WORD_END'); break
    case 'format.word.sentence': setWordEnding('SENTENCE_END'); break
    case 'format.word.grammar': toggleGrammar(); break
    case 'format.fill_tab_cell': toggleFillTabCell(); break

    // Group
    case 'group.horizontal': await editor?.group('*'); editor?.focus(); parseResult.value = 'Grouped horizontally'; break
    case 'group.vertical': await editor?.group(':'); editor?.focus(); parseResult.value = 'Grouped vertically'; break
    case 'group.center_vertically': await runEditorMutation('centerTargetGroup'); break
    case 'group.insert': await runEditorMutation('groupAsInsertion'); break
    case 'group.ligature': await editor?.group('&'); editor?.focus(); parseResult.value = 'Created ligature'; break
    case 'group.ligature_elements': await runEditorMutation('ligatureElements'); break
    case 'group.legacy_before': await runEditorMutation('legacyLigature', true); break
    case 'group.legacy_after': await runEditorMutation('legacyLigature', false); break
    case 'group.stack': await stackTargetGroup(); break
    case 'group.explode': await explodeTargetGroup(); break
    case 'group.edit_zone': await openEditZoneModal(); break
    case 'group.unwrap_zone': await runEditorMutation('unwrapZone'); break
    case 'group.select_current_zone': await runEditorMutation('selectCurrentZone'); break
    case 'group.move_to_parent_zone': await runEditorMutation('moveToParentZone'); break
    case 'group.edit_group': await editTargetGroupMdc(); break
    case 'group.add_to_glossary': await prepareToAddGlossaryEntry(); break

    // Window & Help
    case 'window.new':
      if (isTauri()) await invoke('open_new_window')
      break
    case 'window.glossary': openGlossaryEditor(); break
    case 'window.sign_info_editor': showSignInfoEditor.value = true; break
    case 'help.documentation': await openExternalUrl('http://jseshdoc.qenherkhopeshef.org/'); break
    case 'help.tutorials': await openExternalUrl('https://jseshdoc.qenherkhopeshef.org/tutorials'); break
    case 'help.menu_guide': libraryDialogMode.value = 'menu-guide'; break
    case 'help.about': showAbout.value = true; break

    default:
      if (id.startsWith('format.size.')) {
        const size = Number(id.slice('format.size.'.length))
        if (Number.isFinite(size) && size > 0) applySignSize(size)
      } else if (id.startsWith('format.philology.')) {
        wrapSelectionInPhilology(id.slice('format.philology.'.length))
      } else if (id.startsWith('insert.cartouche.')) {
        await wrapSelectionInCartouche(id.slice('insert.cartouche.'.length))
      } else if (id.startsWith('insert.philology.')) {
        const parts = id.slice('insert.philology.'.length).split('.')
        const pair = philologyMarkerPairs.find(p => p.key === parts[0])
        if (pair && (parts[1] === 'start' || parts[1] === 'end')) {
          const token = parts[1] === 'start' ? pair.start : pair.end
          await insertMdcIntoEditor(token, `Inserted marker ${token}`)
        }
      } else if (id.startsWith('insert.arrow.')) {
        const code = id.slice('insert.arrow.'.length)
        if (code) await insertPaletteSign(code)
      }
      break
  }
}

// ============================================================
// Keyboard Shortcuts & Lifecycle
// ============================================================

const handleKeydown = (e) => {
  if (showSignInfoEditor.value || showCommandFinder.value || showExportDialog.value || showDocumentSettings.value || showDocumentResources.value || showImportSignDialog.value || libraryDialogMode.value) {
    return
  }
  if (anyInlineModalOpen()) {
    if (e.key === 'Escape') {
      e.preventDefault()
      closeAllInlineModals()
    }
    return
  }
  if (showAbout.value || showPreferences.value || showGlossaryEditor.value) {
    if (e.key === 'Escape') {
      e.preventDefault()
      showAbout.value = false
      showPreferences.value = false
      showGlossaryEditor.value = false
    }
    return
  }
  if (e.key === 'Escape' && contextMenu.value.visible) {
    contextMenu.value.visible = false
    return
  }

  const mod = e.ctrlKey || e.metaKey
  if (!mod) return

  const key = e.key.toLowerCase()
  const tag = (e.target?.tagName || '').toLowerCase()
  const inText = tag === 'input' || tag === 'textarea' || e.target?.isContentEditable

  if (key === 'k' && e.shiftKey) { e.preventDefault(); executeCommand('edit.find_command'); return }
  if (key === 'n' && !e.shiftKey) { e.preventDefault(); executeCommand('file.new'); return }
  if (key === 'o' && !e.shiftKey) { e.preventDefault(); executeCommand('file.open'); return }
  if (key === 'w' && !e.shiftKey) { e.preventDefault(); executeCommand('file.close'); return }
  if (key === 's' && e.shiftKey) { e.preventDefault(); executeCommand('file.save_as'); return }
  if (key === 's' && !e.shiftKey) { e.preventDefault(); executeCommand('file.save'); return }
  if (key === 'b' && e.shiftKey) { e.preventDefault(); executeCommand('file.export'); return }
  if (e.key === 'F1' && e.shiftKey) { e.preventDefault(); executeCommand('file.export_again'); return }
  if (key === 'f' && e.shiftKey) { e.preventDefault(); executeCommand('edit.find_next'); return }
  if (key === 'f' && !e.shiftKey) { e.preventDefault(); executeCommand('edit.find'); return }
  if (key === '+' || key === '=') { e.preventDefault(); executeCommand('view.zoom_in'); return }
  if (key === '-') { e.preventDefault(); executeCommand('view.zoom_out'); return }
  if (key === '0') { e.preventDefault(); executeCommand('view.zoom_actual'); return }

  if (inText) return

  if (key === 'z' && !e.shiftKey) { if (!e.defaultPrevented) { e.preventDefault(); undo() } }
  else if (key === 'y' || (key === 'z' && e.shiftKey)) { if (!e.defaultPrevented) { e.preventDefault(); redo() } }
  else if (key === 'u' && !e.shiftKey) { e.preventDefault(); executeCommand('insert.choose_sign') }
  else if (key === 'p' && e.shiftKey) { e.preventDefault(); executeCommand('insert.half_space') }
  else if (key === 'p' && !e.shiftKey) { e.preventDefault(); executeCommand('insert.space') }
  else if (key === 't' && e.altKey) { e.preventDefault(); executeCommand('insert.tab') }
  else if (key === 't' && e.shiftKey) { e.preventDefault(); executeCommand('insert.mode.uppercase_transliteration') }
  else if (key === 't' && !e.shiftKey && !e.altKey) { e.preventDefault(); executeCommand('insert.mode.transliteration') }
  else if (key === 'i' && !e.shiftKey && !e.altKey) { e.preventDefault(); executeCommand('insert.mode.italic') }
  else if (key === 'b' && !e.shiftKey && !e.altKey) { e.preventDefault(); executeCommand('insert.mode.bold') }
  else if (key === 'j' && !e.shiftKey && !e.altKey) { e.preventDefault(); executeCommand('insert.mode.line_number') }
  else if (key === 'c' && e.altKey) { e.preventDefault(); executeCommand('group.center_vertically') }
  else if (key === 'c' && e.shiftKey) { e.preventDefault(); executeCommand('insert.cartouche.cartouche') }
  else if (key === 'r' && e.shiftKey) { e.preventDefault(); executeCommand('format.paint_black') }
  else if (key === 'r' && !e.shiftKey) { e.preventDefault(); executeCommand('format.paint_red') }
  else if (key === 'h' && e.shiftKey) { e.preventDefault(); executeCommand('insert.mode.hieroglyphs') }
  else if (key === 'h' && !e.shiftKey) { e.preventDefault(); executeCommand('group.horizontal') }
  else if (key === 'g' && e.shiftKey) { e.preventDefault(); executeCommand('group.edit_group') }
  else if (key === 'g' && !e.shiftKey) { e.preventDefault(); executeCommand('group.vertical') }
  else if (key === 'l' && e.altKey) { e.preventDefault(); executeCommand('insert.next_line_number') }
  else if (key === 'l' && e.shiftKey) { e.preventDefault(); executeCommand('insert.mode.latin') }
  else if (key === 'l' && !e.shiftKey && !e.altKey) { e.preventDefault(); executeCommand('group.ligature') }
  else if (key === 'e' && e.shiftKey) { e.preventDefault(); executeCommand('group.explode') }
}

if (isTauri()) {
  watch(
    recentFiles,
    (list) => {
      invoke('sync_recent_files_command', { paths: list }).catch(() => {})
    },
    { immediate: true },
  )
}

onMounted(async () => {
  window.addEventListener('keydown', handleKeydown)
  setupWindowCloseGuard()
  updateNativeWindowTitle()

  editorArrowDirection.value = appPreferences.value.other.arrowKeyDirection
  applyEditorArrowPolicy()
  loadGlossary()
  loadSignPalette()

  let openedStartupFile = false
  if (isTauri()) {
    try {
      const startupPath = await invoke('get_startup_file_command')
      if (typeof startupPath === 'string' && startupPath.trim()) {
        const payload = await invoke('read_gly_file_content', { path: startupPath })
        await openMdcText(payload.raw_text, recentFileLabel(startupPath), startupPath)
        openedStartupFile = true
      }
    } catch (error) {
      console.error('Unable to open startup file:', error)
      parseResult.value = 'Unable to open startup file: ' + (error.message || error)
    }
  }
  if (!openedStartupFile) {
    // Seed initial demo text cleanly without marking the blank session dirty.
    await setEditorBodyMdc('A1 A2 G17', { undoable: false, dirty: false })
  }

  if (isTauri()) {
    getVersion()
      .then(version => { appVersion.value = version })
      .catch(error => console.error('Unable to read application version:', error))
    try {
      unlistenMenuCommand = await listen('menu-command', (event) => {
        if (typeof event.payload === 'string') executeCommand(event.payload)
      })
    } catch (error) {
      console.error('Unable to subscribe to menu-command:', error)
    }
    try {
      unlistenOpenRecent = await listen('open-recent-file', async (event) => {
        if (typeof event.payload === 'string') await openRecentFile(event.payload)
      })
    } catch (error) {
      console.error('Unable to subscribe to open-recent-file:', error)
    }
  }
})

onUnmounted(() => {
  window.removeEventListener('keydown', handleKeydown)
  if (editGroupPreviewTimer) {
    clearTimeout(editGroupPreviewTimer)
    editGroupPreviewTimer = null
  }
  if (unlistenWindowClose) unlistenWindowClose()
  if (unlistenMenuCommand) unlistenMenuCommand()
  if (unlistenOpenRecent) unlistenOpenRecent()
})
</script>

<style>
* { box-sizing: border-box; margin: 0; padding: 0; }
body {
  font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, "Helvetica Neue", Arial, sans-serif;
  background: #f4f5f7;
  color: #1f2328;
  font-size: 13px;
  -webkit-font-smoothing: antialiased;
}
.app { display: flex; flex-direction: column; height: 100vh; }

/* Menu bar (web fallback) */
.menubar {
  display: flex;
  align-items: center;
  gap: 2px;
  background: #f7f8fa;
  border-bottom: 1px solid #dfe2e6;
  padding: 2px 8px;
  min-height: 28px;
}
.menu-group { position: relative; }
.menu-item {
  padding: 4px 8px;
  cursor: default;
  border: 1px solid transparent;
  border-radius: 4px;
  display: inline-block;
  font-size: 12px;
}
.menu-group:hover .menu-item { background: #e8edf5; }
.menu-dropdown {
  display: none;
  position: absolute;
  top: 100%;
  left: 0;
  background: #ffffff;
  border: 1px solid #d0d5dd;
  border-radius: 6px;
  padding: 4px;
  min-width: 215px;
  z-index: 50;
  box-shadow: 0 8px 24px rgba(15, 23, 42, 0.12);
}
.menu-group:hover > .menu-dropdown { display: block; }
.menu-dropdown button {
  display: block;
  width: 100%;
  text-align: left;
  padding: 5px 10px;
  border: none;
  border-radius: 4px;
  background: transparent;
  cursor: pointer;
  font-size: 12px;
  color: inherit;
}
.menu-dropdown button:hover:not(:disabled) { background: #2563eb; color: #ffffff; }
.menu-dropdown button:disabled { color: #9aa0a6; }
.menu-submenu { position: relative; }
.menu-submenu-items {
  display: none;
  position: absolute;
  top: -4px;
  left: 100%;
  min-width: 210px;
  overflow: visible;
  background: #ffffff;
  border: 1px solid #d0d5dd;
  border-radius: 6px;
  padding: 4px;
  box-shadow: 0 8px 24px rgba(15, 23, 42, 0.12);
  z-index: 60;
}
.menu-submenu:hover > .menu-submenu-items { display: block; }
.menu-spacer { flex: 1; }
.menu-doc { color: #5f6672; font-size: 12px; padding-right: 4px; }

/* JSesh FlatLaf-style Toolbar */
.toolbar {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 5px 10px;
  background: #f7f8fa;
  border-bottom: 1px solid #dfe2e6;
  min-height: 38px;
  overflow-x: auto;
}
.tb {
  padding: 4px 10px;
  min-height: 27px;
  border: 1px solid #d2d6dc;
  background: #ffffff;
  cursor: pointer;
  border-radius: 5px;
  font-size: 12px;
  color: #24292f;
  line-height: 1.2;
  transition: background-color 0.12s ease, border-color 0.12s ease, color 0.12s ease;
}
.tb:hover:not(:disabled) { background: #eef2f7; border-color: #b8c0cc; }
.tb:disabled { color: #9aa0a6; cursor: default; opacity: 0.7; }
.tb.primary,
.tb.active {
  background: #e7f0fe;
  border-color: #6b9ef2;
  color: #164ea8;
}
.tb-compact { padding: 4px 9px; font-weight: 500; }
.tb-sep { width: 1px; height: 18px; background: #dadde2; margin: 0 2px; flex-shrink: 0; }
.tb-spacer { flex: 1; min-width: 8px; }

.tb-segmented,
.tb-group {
  display: inline-flex;
  align-items: center;
  flex-shrink: 0;
}
.tb-segmented .tb,
.tb-group .tb {
  border-radius: 0;
  margin-left: -1px;
  position: relative;
}
.tb-segmented .tb:first-child,
.tb-group .tb:first-child {
  margin-left: 0;
  border-radius: 5px 0 0 5px;
}
.tb-segmented .tb:last-child,
.tb-group .tb:last-child {
  border-radius: 0 5px 5px 0;
}
.tb-segmented .tb:hover,
.tb-segmented .tb.active,
.tb-group .tb:hover {
  z-index: 1;
}
.tb-icon-btn {
  width: 31px;
  height: 27px;
  padding: 0;
  display: inline-flex;
  align-items: center;
  justify-content: center;
}
.tb-glyph-text {
  font-family: Georgia, "Times New Roman", serif;
  font-size: 14px;
  line-height: 1;
  font-weight: 500;
}
.tb-italic { font-style: italic; }
.tb-bold { font-weight: 700; }
.tb-translit { font-size: 13px; letter-spacing: -0.02em; }

.zoom-controls {
  display: inline-flex;
  align-items: center;
  flex-shrink: 0;
}
.zoom-controls .tb {
  border-radius: 0;
  margin-left: -1px;
  position: relative;
}
.zoom-controls .tb:first-child { margin-left: 0; border-radius: 5px 0 0 5px; }
.zoom-controls .tb:last-child { border-radius: 0 5px 5px 0; }
.zoom-controls .tb:hover { z-index: 1; }
.tb-zoom-step { width: 25px; padding: 4px 0; text-align: center; }
.zoom-label { min-width: 48px; padding: 4px 6px; text-align: center; font-variant-numeric: tabular-nums; }

/* Workspace */
.workspace {
  display: grid;
  grid-template-columns: 270px 1fr 310px;
  gap: 0;
  padding: 0;
  flex: 1;
  min-height: 0;
  background: #ffffff;
}
.workspace.no-palette { grid-template-columns: 1fr 310px; }
.workspace.no-model { grid-template-columns: 270px 1fr; }
.workspace.no-palette.no-model { grid-template-columns: 1fr; }

.palette-pane,
.editor-pane,
.model-pane {
  background: #f7f8fa;
  display: flex;
  flex-direction: column;
  min-height: 0;
}
.palette-pane { border-right: 1px solid #dfe2e6; }
.model-pane { border-left: 1px solid #dfe2e6; }
.editor-pane { background: #ffffff; min-width: 0; }

.pane-title {
  background: #f7f8fa;
  padding: 6px 10px;
  font-weight: 600;
  border-bottom: 1px solid #dfe2e6;
  font-size: 12px;
  color: #343a40;
}
.pane-title-row { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
.pane-count { font-weight: 400; color: #6c737f; }
.pane-close {
  width: 22px;
  height: 22px;
  border: 1px solid transparent;
  border-radius: 4px;
  background: transparent;
  color: #5f6672;
  cursor: pointer;
  font-size: 15px;
  line-height: 1;
  display: inline-flex;
  align-items: center;
  justify-content: center;
}
.pane-close:hover { background: #e8ecf2; color: #1f2328; }
.pane-subtitle {
  padding: 6px 10px 4px;
  font-weight: 600;
  font-size: 11px;
  color: #5f6672;
  border-top: 1px solid #e5e7eb;
  background: #f4f5f7;
}

/* Palette */
.palette-search { display: flex; gap: 6px; padding: 7px 8px; border-bottom: 1px solid #e5e7eb; background: #f7f8fa; }
.palette-search input {
  flex: 1;
  padding: 5px 8px;
  border: 1px solid #d0d5dd;
  border-radius: 5px;
  background: #ffffff;
  color: #1f2328;
  font-size: 12px;
}
.palette-search input:focus { outline: 2px solid #93c5fd; border-color: #60a5fa; }
.family-bar {
  display: flex;
  flex-wrap: wrap;
  gap: 3px;
  padding: 6px 8px;
  border-bottom: 1px solid #e5e7eb;
  background: #f7f8fa;
}
.family-btn {
  min-width: 22px;
  height: 22px;
  padding: 0 4px;
  font-size: 10px;
  font-weight: 500;
  border: 1px solid #d2d6dc;
  border-radius: 4px;
  background: #ffffff;
  color: #374151;
  cursor: pointer;
}
.family-btn:hover { background: #eef2f7; border-color: #b8c0cc; }
.family-btn.active { background: #2563eb; color: #ffffff; border-color: #2563eb; }
.sign-grid {
  display: grid;
  grid-template-columns: repeat(5, 1fr);
  gap: 4px;
  padding: 8px;
  overflow: auto;
  flex: 1;
  min-height: 160px;
  align-content: start;
  background: #ffffff;
}
.sign-btn {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  min-height: 44px;
  padding: 3px 2px;
  border: 1px solid #e5e7eb;
  border-radius: 4px;
  background: #ffffff;
  cursor: pointer;
}
.sign-btn:hover { background: #f0f6ff; border-color: #93c5fd; }
.sign-glyph { font-size: 21px; line-height: 1.1; min-height: 23px; color: #111827; }
.sign-glyph-svg {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 100%;
  height: 25px;
  color: #111827;
}
.sign-glyph-svg svg {
  width: 34px;
  height: 23px;
  max-width: 90%;
  max-height: 23px;
  display: block;
}
.sign-code { font-size: 9px; color: #6b7280; }
.palette-caption {
  padding: 5px 8px;
  border-top: 1px solid #dfe2e6;
  background: #f7f8fa;
  font-size: 11px;
  color: #5f6672;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  min-height: 26px;
}

/* Primary WYSIWYG Editor & Optional MdC Split */
.find-bar {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 6px 10px;
  background: #f7f8fa;
  border-bottom: 1px solid #dfe2e6;
  font-size: 12px;
}
.find-bar input {
  flex: 1;
  min-width: 120px;
  padding: 4px 8px;
  border: 1px solid #d0d5dd;
  border-radius: 5px;
  background: #ffffff;
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-size: 12px;
}
.find-bar select {
  padding: 4px 8px;
  border: 1px solid #d0d5dd;
  border-radius: 5px;
  background: #ffffff;
  color: #1f2328;
  font-size: 12px;
}
.wysiwyg-stage {
  flex: 1;
  min-height: 220px;
  padding: 0;
  display: flex;
  flex-direction: column;
  background: #ffffff;
  overflow: hidden;
}
.jsesh-editor-primary {
  display: block;
  width: 100%;
  flex: 1;
  min-height: 0;
  --jsesh-editor-min-height: 100%;
  --jsesh-editor-border: none;
  --jsesh-editor-background: #ffffff;
}
.wysiwyg-stage .jsesh-editor-primary .surface {
  height: 100%;
  padding: 16px 20px;
  border-radius: 0;
}
.wysiwyg-stage .jsesh-editor-primary .surface:focus {
  outline: none;
}
.editor-split { display: grid; grid-template-columns: 1fr 1fr; gap: 0; border-top: 1px solid #dfe2e6; height: 220px; background: #f7f8fa; }
.editor-block { display: flex; flex-direction: column; min-width: 0; min-height: 0; border-right: 1px solid #dfe2e6; }
.editor-block:last-child { border-right: none; }
.editor-canvas { flex: 1; min-height: 0; overflow: auto; background: #ffffff; padding: 10px; }
.svg-preview { display: inline-block; min-width: 100%; }
.svg-preview :deep(svg) { max-width: 100%; height: auto; display: block; }
.empty-editor { color: #6b7280; padding: 20px 10px; text-align: center; }
.empty-editor .muted { color: #8b929d; font-size: 12px; }
.mdc-textarea {
  flex: 1;
  min-height: 60px;
  margin: 8px;
  padding: 6px 8px;
  border: 1px solid #d0d5dd;
  border-radius: 5px;
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-size: 12px;
  resize: vertical;
}
.row { display: flex; gap: 6px; padding: 0 8px 8px; align-items: center; flex-wrap: wrap; }

/* Model pane */
.model-actions { display: flex; gap: 4px; padding: 7px 8px; border-bottom: 1px solid #e5e7eb; flex-wrap: wrap; }
.result-box {
  margin: 0 8px;
  padding: 6px 8px;
  background: #ffffff;
  border: 1px solid #e5e7eb;
  border-radius: 4px;
  min-height: 48px;
  max-height: 90px;
  overflow: auto;
  font-size: 11px;
  white-space: pre-wrap;
}
.json-box {
  margin: 0 8px 8px;
  padding: 6px 8px;
  background: #ffffff;
  border: 1px solid #e5e7eb;
  border-radius: 4px;
  flex: 1;
  min-height: 120px;
  overflow: auto;
  font-size: 10px;
  white-space: pre-wrap;
}

/* Context Menu */
.context-menu {
  position: fixed;
  z-index: 120;
  min-width: 210px;
  padding: 4px;
  background: #ffffff;
  border: 1px solid #d0d5dd;
  border-radius: 6px;
  box-shadow: 0 8px 24px rgba(15, 23, 42, 0.16);
}
.context-menu button {
  display: block;
  width: 100%;
  padding: 5px 10px;
  border: none;
  border-radius: 4px;
  background: transparent;
  text-align: left;
  font-size: 12px;
  cursor: pointer;
  color: #1f2328;
}
.context-menu button:hover:not(:disabled) { background: #2563eb; color: #ffffff; }
.context-menu button:disabled { color: #9aa0a6; cursor: default; }
.context-menu .menu-submenu-items {
  min-width: 170px;
  background: #ffffff;
  border: 1px solid #d0d5dd;
  border-radius: 6px;
  padding: 4px;
  box-shadow: 0 8px 24px rgba(15, 23, 42, 0.16);
}
.context-menu hr { border: none; border-top: 1px solid #e5e7eb; margin: 4px 2px; }

/* Dialogs */
.about-backdrop { position: fixed; inset: 0; z-index: 100; display: grid; place-items: center; padding: 20px; background: rgba(15, 23, 42, 0.42); }
.about-dialog { position: relative; width: min(520px, 100%); padding: 28px 32px 24px; border: 1px solid #d0d5dd; border-radius: 8px; background: #ffffff; box-shadow: 0 16px 40px rgba(15, 23, 42, 0.22); color: #1f2328; }
.about-brand { margin-bottom: 10px; color: #5a3a1a; font-size: 28px; font-weight: 700; letter-spacing: 0.04em; }
.about-dialog h2 { margin-bottom: 5px; font-size: 19px; }
.about-dialog p { margin-top: 10px; line-height: 1.5; }
.about-dialog .about-version { margin-top: 0; color: #5f6672; font-size: 12px; }
.about-dialog a { display: inline-block; margin-top: 12px; color: #2563eb; }
.about-close { position: absolute; top: 8px; right: 10px; width: 30px; height: 30px; border: 0; border-radius: 4px; background: transparent; color: #5f6672; cursor: pointer; font-size: 20px; }
.about-done { display: block; min-width: 90px; margin: 22px 0 0 auto; padding: 6px 16px; border: 1px solid #6b9ef2; border-radius: 5px; background: #e7f0fe; color: #164ea8; cursor: pointer; }
.about-done:hover, .about-close:hover { background: #eef2f7; }

.preferences-dialog { position: relative; display: flex; flex-direction: column; width: min(760px, 100%); max-height: min(760px, 92vh); padding: 22px 24px; border: 1px solid #d0d5dd; border-radius: 8px; background: #ffffff; box-shadow: 0 16px 40px rgba(15, 23, 42, 0.22); color: #1f2328; }
.preferences-dialog h2 { margin: 0 34px 14px 0; font-size: 18px; }
.glossary-entry-form { display: grid; grid-template-columns: minmax(120px, 1fr) minmax(220px, 3fr) auto; align-items: end; gap: 10px; }
.glossary-entry-form label { display: flex; flex-direction: column; gap: 5px; font-size: 12px; }
.glossary-entry-form input { min-height: 30px; padding: 5px 8px; border: 1px solid #d0d5dd; border-radius: 5px; font: inherit; }
.glossary-entry-form textarea { min-height: 58px; resize: vertical; }
.glossary-entry-list { min-height: 60px; overflow: auto; border-top: 1px solid #e5e7eb; }
.glossary-entry { display: grid; grid-template-columns: minmax(80px, 1fr) minmax(120px, 3fr) auto; align-items: center; gap: 10px; padding: 8px 4px; border-bottom: 1px solid #e5e7eb; }
.glossary-entry code { overflow-wrap: anywhere; }
.preferences-tabs { display: flex; gap: 4px; padding-bottom: 8px; border-bottom: 1px solid #e5e7eb; }
.preferences-tabs button { padding: 6px 12px; border: 1px solid transparent; border-radius: 5px; background: transparent; color: inherit; cursor: pointer; font-size: 12px; }
.preferences-tabs button.active { border-color: #6b9ef2; background: #e7f0fe; color: #164ea8; font-weight: 600; }
.preferences-content { display: flex; flex-direction: column; gap: 12px; min-height: 0; padding: 14px 2px; overflow: auto; }
.preferences-content h3 { font-size: 15px; }
.preferences-content label { display: flex; flex-direction: column; gap: 5px; font-size: 12px; }
.preferences-content input:not([type="checkbox"]):not([type="radio"]), .preferences-content select { width: 100%; min-height: 30px; padding: 5px 8px; border: 1px solid #d0d5dd; border-radius: 5px; background: #ffffff; color: #1f2328; font: inherit; }
.preferences-content .preferences-check { flex-direction: row; align-items: center; gap: 8px; }
.preferences-content fieldset { display: flex; flex-direction: column; gap: 8px; padding: 10px 12px; border: 1px solid #e5e7eb; border-radius: 6px; }
.preferences-content fieldset legend { padding: 0 5px; font-size: 12px; }
.preferences-grid { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 12px; }
.preferences-path { display: flex; gap: 6px; }
.preferences-path input { min-width: 0; flex: 1; }
.preferences-note { color: #5f6672; font-size: 12px; line-height: 1.45; }
.preferences-error { padding: 7px 9px; border: 1px solid #f0b4b4; border-radius: 5px; background: #fef2f2; color: #b91c1c; }
.preferences-actions { display: flex; justify-content: flex-end; gap: 8px; padding-top: 12px; border-top: 1px solid #e5e7eb; }

.compact-modal { width: min(420px, 100%); }
.compact-modal-wide { width: min(560px, 100%); }
.group-editor-modal { width: min(760px, calc(100vw - 32px)); }
.visual-group-layout { display: grid; grid-template-columns: 300px 1fr; gap: 14px; align-items: start; }
.visual-canvas-col, .visual-inspector-col { display: flex; flex-direction: column; gap: 10px; min-width: 0; }
.visual-toolbar { display: flex; gap: 6px; align-items: center; flex-wrap: wrap; }
.visual-toolbar .muted { font-size: 11px; color: #5f6672; }
.visual-group-svg {
  width: 100%;
  aspect-ratio: 1 / 1;
  border: 1px solid #d0d5dd;
  border-radius: 5px;
  background: #fafafa;
  touch-action: none;
  user-select: none;
}
.visual-quadrat-bg { fill: #fff; stroke: #888; stroke-width: 6; }
.visual-grid-line { stroke: #e0e0e0; stroke-width: 4; stroke-dasharray: 16 14; }
.visual-sign-item { cursor: grab; }
.visual-sign-item:active { cursor: grabbing; }
.visual-sign-path { fill: #111; }
.visual-sign-item.selected .visual-sign-path { fill: #1d4ed8; }
.visual-sign-hitbox { fill: transparent; stroke: transparent; stroke-width: 8; }
.visual-sign-item.selected .visual-sign-hitbox { stroke: #2563eb; stroke-dasharray: 18 12; }
.visual-inspector { padding: 8px; border: 1px solid #e5e7eb; border-radius: 5px; background: #f9fafb; display: flex; flex-direction: column; gap: 8px; }
.visual-rev-check { align-self: end; min-height: 30px; }
.visual-sign-actions { display: flex; gap: 6px; flex-wrap: wrap; }
.modal-grid-4 { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 6px; margin-bottom: 10px; }
.grid-cell-btn {
  padding: 6px 4px;
  border: 1px solid #d2d6dc;
  border-radius: 5px;
  background: #ffffff;
  cursor: pointer;
  font-size: 11px;
  color: #1f2328;
}
.grid-cell-btn:hover { background: #eef2f7; border-color: #b8c0cc; }
.grid-cell-btn.active { background: #2563eb; color: #ffffff; border-color: #2563eb; }
.shading-cell-btn {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 4px;
  padding: 6px 4px;
  border: 1px solid #d2d6dc;
  border-radius: 5px;
  background: #ffffff;
  cursor: pointer;
  font-size: 11px;
  color: #1f2328;
}
.shading-cell-btn:hover { background: #2563eb; color: #ffffff; border-color: #2563eb; }
.shading-mini-svg { width: 22px; height: 22px; }
.modal-mdc-input { margin: 0; width: 100%; min-height: 68px; }
.modal-preview-box {
  min-height: 58px;
  max-height: 160px;
  overflow: auto;
  padding: 8px;
  border: 1px solid #e5e7eb;
  border-radius: 5px;
  background: #ffffff;
  display: flex;
  align-items: center;
  justify-content: center;
}
.philology-pairs-list { display: flex; flex-direction: column; gap: 6px; }
.philology-pair-row { display: flex; justify-content: space-between; align-items: center; gap: 10px; padding: 4px 0; border-bottom: 1px solid #e5e7eb; font-size: 12px; }
.philology-pair-btns { display: flex; gap: 6px; }
.philology-arrows-row { display: grid; grid-template-columns: repeat(5, minmax(0, 1fr)); gap: 6px; }
.arrow-btn { min-height: 52px; padding: 6px; }
.arrow-svg svg { max-height: 28px; width: auto; display: block; }

/* JSesh inline current-line MdC bar */
.mdc-line-bar {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 3px 10px;
  background: #f7f8fa;
  border-top: 1px solid #dfe2e6;
}
.mdc-line-label {
  font-size: 11px;
  font-weight: 600;
  color: #5f6672;
  user-select: none;
  white-space: nowrap;
}
.mdc-line-input {
  flex: 1;
  min-width: 0;
  height: 24px;
  padding: 2px 8px;
  border: 1px solid #d2d6dc;
  border-radius: 4px;
  background: #ffffff;
  color: #1f2328;
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-size: 12px;
}
.mdc-line-input:focus {
  outline: none;
  border-color: #6b9ef2;
  box-shadow: 0 0 0 2px rgba(107, 158, 242, 0.25);
}
.tb-apply-line {
  min-height: 24px;
  padding: 2px 8px;
  font-size: 11px;
}

/* JSesh-style Status Bar */
.statusbar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 3px 10px;
  min-height: 25px;
  background: #f7f8fa;
  border-top: 1px solid #dfe2e6;
  font-size: 11px;
  color: #4b5563;
}
.status-left {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
  flex: 1;
}
.status-badge {
  padding: 1px 6px;
  border: 1px solid #d2d6dc;
  border-radius: 4px;
  background: #ffffff;
  color: #374151;
  font-weight: 500;
  white-space: nowrap;
}
.status-chip {
  padding: 1px 5px;
  border-radius: 4px;
  background: #e9edf3;
  color: #1f2328;
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-size: 11px;
  white-space: nowrap;
}
.status-msg {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.status-right {
  display: flex;
  align-items: center;
  gap: 8px;
  color: #6b7280;
  max-width: 45%;
  min-width: 0;
}
.status-tag {
  color: #4b5563;
  white-space: nowrap;
}
.status-mdc {
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

/* Dark theme (FlatLaf Darcula-inspired) */
.theme-dark { background: #1e1f22; color: #dfe1e5; }
.theme-dark .menubar,
.theme-dark .toolbar,
.theme-dark .mdc-line-bar,
.theme-dark .statusbar,
.theme-dark .family-bar,
.theme-dark .find-bar,
.theme-dark .palette-search,
.theme-dark .palette-caption,
.theme-dark .editor-split {
  background: #2b2d30;
  color: #dfe1e5;
  border-color: #393b40;
}
.theme-dark .menu-doc,
.theme-dark .pane-count,
.theme-dark .mdc-line-label,
.theme-dark .status-right,
.theme-dark .status-tag { color: #9da0a8; }
.theme-dark .menu-dropdown,
.theme-dark .menu-submenu-items,
.theme-dark .context-menu {
  background: #2b2d30;
  border-color: #43454a;
  color: #dfe1e5;
}
.theme-dark .tb,
.theme-dark .family-btn,
.theme-dark .grid-cell-btn,
.theme-dark .shading-cell-btn,
.theme-dark .status-badge {
  background: #35373b;
  border-color: #4a4d52;
  color: #dfe1e5;
}
.theme-dark .tb:hover:not(:disabled),
.theme-dark .family-btn:hover,
.theme-dark .grid-cell-btn:hover,
.theme-dark .pane-close:hover {
  background: #43464b;
  border-color: #5c6066;
}
.theme-dark .tb.primary,
.theme-dark .tb.active {
  background: #274472;
  border-color: #4c82d6;
  color: #e8f1ff;
}
.theme-dark .tb-sep { background: #43454a; }
.theme-dark .menu-dropdown button:hover:not(:disabled),
.theme-dark .family-btn.active,
.theme-dark .grid-cell-btn.active,
.theme-dark .shading-cell-btn:hover,
.theme-dark .context-menu button:hover:not(:disabled) {
  background: #3574f0;
  color: #ffffff;
  border-color: #3574f0;
}
.theme-dark .palette-pane,
.theme-dark .model-pane {
  background: #2b2d30;
  border-color: #393b40;
}
.theme-dark .editor-pane,
.theme-dark .workspace {
  background: #1e1f22;
}
.theme-dark .pane-title {
  background: #2b2d30;
  border-color: #393b40;
  color: #dfe1e5;
}
.theme-dark .pane-subtitle {
  background: #26282b;
  border-color: #393b40;
  color: #9da0a8;
}
.theme-dark .pane-close { color: #9da0a8; }
.theme-dark .sign-grid,
.theme-dark .editor-canvas,
.theme-dark .result-box,
.theme-dark .json-box,
.theme-dark .modal-preview-box {
  background: #1e1f22;
  color: #dfe1e5;
  border-color: #393b40;
}
.theme-dark .sign-btn {
  background: #2b2d30;
  border-color: #3c3f44;
}
.theme-dark .sign-btn:hover { background: #323b4e; border-color: #4c82d6; }
.theme-dark .sign-glyph,
.theme-dark .sign-glyph-svg { color: #dfe1e5; }
.theme-dark .sign-code,
.theme-dark .empty-editor .muted { color: #9da0a8; }
.theme-dark .status-chip { background: #393b40; color: #dfe1e5; }
.theme-dark .philology-pair-row,
.theme-dark .editor-block,
.theme-dark .model-actions { border-color: #393b40; }
.theme-dark .context-menu button { color: #dfe1e5; }
.theme-dark .context-menu hr { border-color: #393b40; }
.theme-dark .mdc-textarea,
.theme-dark .mdc-line-input,
.theme-dark .palette-search input,
.theme-dark .find-bar input,
.theme-dark .find-bar select {
  background: #1e1f22;
  color: #dfe1e5;
  border-color: #4a4d52;
}
.theme-dark .mdc-line-input:focus {
  border-color: #4c82d6;
  box-shadow: 0 0 0 2px rgba(76, 130, 214, 0.28);
}
.theme-dark .about-dialog,
.theme-dark .preferences-dialog {
  background: #2b2d30;
  color: #dfe1e5;
  border-color: #43454a;
}
.theme-dark .about-done { background: #274472; border-color: #4c82d6; color: #e8f1ff; }
.theme-dark .about-close { color: #9da0a8; }
.theme-dark .about-close:hover { background: #393b40; color: #dfe1e5; }
.theme-dark .glossary-entry-list,
.theme-dark .glossary-entry { border-color: #393b40; }
.theme-dark .glossary-entry-form input,
.theme-dark .preferences-content input:not([type="checkbox"]):not([type="radio"]),
.theme-dark .preferences-content select,
.theme-dark .preferences-content textarea {
  background: #1e1f22;
  color: #dfe1e5;
  border-color: #4a4d52;
}
.theme-dark .preferences-tabs { border-color: #393b40; }
.theme-dark .preferences-tabs button.active {
  background: #274472;
  border-color: #4c82d6;
  color: #e8f1ff;
}
.theme-dark .preferences-content fieldset,
.theme-dark .preferences-actions { border-color: #393b40; }
.theme-dark .preferences-note { color: #9da0a8; }
.theme-dark .preferences-error { background: #3b2020; color: #ffb4ab; border-color: #a44; }
.theme-dark .visual-group-svg { background: #1a1b1e; border-color: #43454a; }
.theme-dark .visual-quadrat-bg { fill: #202124; stroke: #666; }
.theme-dark .visual-grid-line { stroke: #3a3d42; }
.theme-dark .visual-sign-path { fill: #e8eaed; }
.theme-dark .visual-sign-item.selected .visual-sign-path { fill: #8ab4f8; }
.theme-dark .visual-inspector { background: #1e1f22; border-color: #43454a; }
.theme-dark .visual-toolbar .muted { color: #9da0a8; }

@media (max-width: 1100px) {
  .workspace { grid-template-columns: 250px 1fr; }
  .workspace.no-palette { grid-template-columns: 1fr; }
  .model-pane { grid-column: 1 / -1; border-left: none; border-top: 1px solid #dfe2e6; }
}
@media (max-width: 800px) {
  .workspace, .workspace.no-model { grid-template-columns: 1fr; }
  .palette-pane { border-right: none; border-bottom: 1px solid #dfe2e6; }
  .editor-split { grid-template-columns: 1fr; }
  .glossary-entry-form, .glossary-entry { grid-template-columns: 1fr; }
  .visual-group-layout { grid-template-columns: 1fr; }
}
</style>
