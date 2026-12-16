<template>
  <div class="menubar">
    <div class="menu-group">
      <span class="menu-item">File</span>
      <div class="menu-dropdown">
        <button @click="$emit('execute-command', 'file.new')">New</button>
        <button @click="$emit('execute-command', 'file.new_from_template')">New from Template…</button>
        <button @click="$emit('execute-command', 'file.open')">Open…</button>
        <div class="menu-submenu">
          <button :disabled="recentFiles.length === 0">Open Recent ▸</button>
          <div class="menu-submenu-items">
            <button v-if="recentFiles.length === 0" disabled>No recent files</button>
            <button v-for="path in recentFiles" :key="path" @click="$emit('open-recent', path)">{{ recentFileLabel(path) }}</button>
            <button @click="$emit('clear-recent')" :disabled="recentFiles.length === 0">Clear Recent Files</button>
          </div>
        </div>
        <button @click="$emit('execute-command', 'file.import_pdf_rtf')">Import PDF / RTF…</button>
        <button @click="$emit('execute-command', 'file.close')">Close</button>
        <button @click="$emit('execute-command', 'file.save')">Save</button>
        <button @click="$emit('execute-command', 'file.save_as')">Save As…</button>
        <button @click="$emit('execute-command', 'file.export')">Export…</button>
        <button @click="$emit('execute-command', 'file.export_again')">Export Again</button>
        <button @click="$emit('execute-command', 'file.quick_pdf_export')">Quick PDF Export</button>
        <button @click="$emit('execute-command', 'file.document_settings')">Document Settings…</button>
        <button @click="$emit('execute-command', 'file.document_resources')">Document Resources…</button>
        <button @click="$emit('execute-command', 'file.import_custom_sign')">Import Custom Sign…</button>
        <div class="menu-submenu">
          <button>Text Library ▸</button>
          <div class="menu-submenu-items">
            <button @click="$emit('execute-command', 'file.browse_corpus')">Browse Corpus…</button>
            <button @click="$emit('execute-command', 'file.export_text_library')">Export Text Library…</button>
          </div>
        </div>
        <button v-if="inTauri" @click="$emit('execute-command', 'file.exit')">Exit</button>
      </div>
    </div>

    <div class="menu-group">
      <span class="menu-item">Edit</span>
      <div class="menu-dropdown">
        <button @click="$emit('execute-command', 'edit.undo')" :disabled="!wysiwygState.canUndo">Undo</button>
        <button @click="$emit('execute-command', 'edit.redo')" :disabled="!wysiwygState.canRedo">Redo</button>
        <button @click="$emit('execute-command', 'edit.cut')" :disabled="selectedItemCount === 0">Cut</button>
        <button @click="$emit('execute-command', 'edit.copy')" :disabled="selectedItemCount === 0 && !(wysiwygState.mdc || '').trim()">Copy</button>
        <div class="menu-submenu">
          <button>Copy as ▸</button>
          <div class="menu-submenu-items">
            <button @click="$emit('execute-command', 'edit.copy_as.pdf')">PDF</button>
            <button @click="$emit('execute-command', 'edit.copy_as.rtf')">RTF</button>
            <button @click="$emit('execute-command', 'edit.copy_as.mdc')">MdC</button>
            <button @click="$emit('execute-command', 'edit.copy_as.unicode')">Plain Unicode</button>
            <button @click="$emit('execute-command', 'edit.copy_as.unicode17')">Unicode V17</button>
            <button @click="$emit('execute-command', 'edit.copy_as.svg')">SVG</button>
            <button @click="$emit('execute-command', 'edit.copy_as.png')">PNG Image</button>
            <button @click="$emit('execute-command', 'edit.copy_size.small')">{{ copySize === 'small' ? '✓ ' : '' }}Size: Small</button>
            <button @click="$emit('execute-command', 'edit.copy_size.large')">{{ copySize === 'large' ? '✓ ' : '' }}Size: Large</button>
            <button @click="$emit('execute-command', 'edit.copy_size.wysiwyg')">{{ copySize === 'wysiwyg' ? '✓ ' : '' }}Size: WYSIWYG</button>
          </div>
        </div>
        <button @click="$emit('execute-command', 'edit.paste')">Paste</button>
        <button @click="$emit('execute-command', 'edit.paste_plain_text')">Paste as Plain Text</button>
        <button @click="$emit('execute-command', 'edit.delete')">Delete</button>
        <button @click="$emit('execute-command', 'edit.select_all')">Select All</button>
        <button @click="$emit('execute-command', 'edit.select_current_line')">Select Current Line</button>
        <button @click="$emit('execute-command', 'edit.select_current_page')">Select Current Page</button>
        <button @click="$emit('execute-command', 'edit.deselect_all')">Deselect All</button>
        <button @click="$emit('execute-command', 'edit.find')">Find…</button>
        <button @click="$emit('execute-command', 'edit.find_next')">Find Next</button>
        <button @click="$emit('execute-command', 'edit.find_in_folder')">Find in Folder…</button>
        <button @click="$emit('execute-command', 'edit.find_command')">Find Command… (Ctrl+Shift+K)</button>
        <button @click="$emit('execute-command', 'edit.preferences')">Preferences…</button>
      </div>
    </div>

    <div class="menu-group">
      <span class="menu-item">View</span>
      <div class="menu-dropdown">
        <button @click="$emit('execute-command', 'view.zoom_in')">Zoom In</button>
        <button @click="$emit('execute-command', 'view.zoom_out')">Zoom Out</button>
        <button @click="$emit('execute-command', 'view.zoom_actual')">Actual Size</button>
        <button @click="$emit('execute-command', 'view.toggle_toolbar')">{{ showToolbar ? '✓ ' : '' }}Toolbar</button>
        <button @click="$emit('execute-command', 'view.toggle_palette')">{{ showPalette ? '✓ ' : '' }}Hieroglyphic Palette</button>
        <button @click="$emit('execute-command', 'view.toggle_mdc_bar')">{{ showMdcPanels ? '✓ ' : '' }}MdC / Model Panels</button>
        <button @click="$emit('execute-command', 'view.toggle_kerning_marks')">{{ showKerningMarks ? '✓ ' : '' }}Kerning Marks</button>
        <button @click="$emit('execute-command', 'view.toggle_tabs')">{{ showTabs ? '✓ ' : '' }}Tabs</button>
        <button @click="$emit('execute-command', 'view.toggle_line_breaks')">{{ showLineBreaks ? '✓ ' : '' }}Line Breaks</button>
        <button @click="$emit('execute-command', 'view.toggle_zone_limits')">{{ showZoneLimits ? '✓ ' : '' }}Zone Limits</button>
        <button @click="$emit('execute-command', 'view.toggle_page_limits')">{{ showPageLimits ? '✓ ' : '' }}Page Limits</button>
        <button @click="$emit('execute-command', 'view.toggle_inner_cursor')">{{ wysiwygState.innerCursor ? '✓ ' : '' }}Inner Cursor</button>
        <button @click="$emit('execute-command', 'view.toggle_wrap_width')">{{ showWrapToWindowWidth ? '✓ ' : '' }}Wrap to Window Width</button>
        <div class="menu-submenu">
          <button>Keyboard Arrows ▸</button>
          <div class="menu-submenu-items">
            <button @click="$emit('execute-command', 'view.arrows_visual')">{{ arrowPolicy === 'VISUAL' ? '✓ ' : '' }}Visual Direction</button>
            <button @click="$emit('execute-command', 'view.arrows_ltr')">{{ arrowPolicy !== 'VISUAL' && arrowDirection !== 'RIGHT_TO_LEFT' ? '✓ ' : '' }}Logical Left-to-Right</button>
            <button @click="$emit('execute-command', 'view.arrows_rtl')">{{ arrowPolicy !== 'VISUAL' && arrowDirection === 'RIGHT_TO_LEFT' ? '✓ ' : '' }}Logical Right-to-Left</button>
          </div>
        </div>
      </div>
    </div>

    <div class="menu-group">
      <span class="menu-item">Insert</span>
      <div class="menu-dropdown">
        <button @click="$emit('execute-command', 'insert.choose_sign')">Choose Sign from List…</button>
        <button @click="$emit('execute-command', 'insert.choose_possibility')">Choose Possibility…</button>
        <div class="menu-submenu">
          <button>Input Mode ▸</button>
          <div class="menu-submenu-items">
            <button @click="$emit('execute-command', 'insert.mode.hieroglyphs')">{{ (wysiwygState.inputMode || 'HIEROGLYPHS') === 'HIEROGLYPHS' ? '✓ ' : '' }}Hieroglyphs</button>
            <button @click="$emit('execute-command', 'insert.mode.latin')">{{ wysiwygState.inputMode === 'LATIN' ? '✓ ' : '' }}Latin</button>
            <button @click="$emit('execute-command', 'insert.mode.italic')">{{ wysiwygState.inputMode === 'ITALIC' ? '✓ ' : '' }}Italic</button>
            <button @click="$emit('execute-command', 'insert.mode.bold')">{{ wysiwygState.inputMode === 'BOLD' ? '✓ ' : '' }}Bold</button>
            <button @click="$emit('execute-command', 'insert.mode.transliteration')">{{ wysiwygState.inputMode === 'TRANSLITERATION' ? '✓ ' : '' }}Transliteration</button>
            <button @click="$emit('execute-command', 'insert.mode.uppercase_transliteration')">{{ wysiwygState.inputMode === 'UPPERCASE_TRANSLITERATION' ? '✓ ' : '' }}Uppercase Transliteration</button>
            <button @click="$emit('execute-command', 'insert.mode.line_number')">{{ wysiwygState.inputMode === 'LINE_NUMBER' ? '✓ ' : '' }}Line Number</button>
          </div>
        </div>
        <button @click="$emit('execute-command', 'insert.space')">Space (..)</button>
        <button @click="$emit('execute-command', 'insert.half_space')">Half Space (.)</button>
        <button @click="$emit('execute-command', 'insert.line_break')">New Line (!)</button>
        <button @click="$emit('execute-command', 'insert.page_break')">New Page (!!)</button>
        <button @click="$emit('execute-command', 'insert.next_line_number')">Next Line Number</button>
        <button @click="$emit('execute-command', 'insert.red_point')">Red Point (o)</button>
        <button @click="$emit('execute-command', 'insert.black_point')">Black Point (O)</button>
        <div class="menu-submenu">
          <button>Shading Mark ▸</button>
          <div class="menu-submenu-items">
            <button @click="$emit('execute-command', 'insert.shading.full')">Full (//)</button>
            <button @click="$emit('execute-command', 'insert.shading.horizontal')">Horizontal (h/)</button>
            <button @click="$emit('execute-command', 'insert.shading.vertical')">Vertical (v/)</button>
            <button @click="$emit('execute-command', 'insert.shading.quarter')">Quarter (/)</button>
          </div>
        </div>
        <div class="menu-submenu">
          <button>Kerning ▸</button>
          <div class="menu-submenu-items">
            <button @click="$emit('execute-command', 'insert.kerning.horizontal')">Horizontal (%hkern)</button>
            <button @click="$emit('execute-command', 'insert.kerning.vertical')">Vertical (%vkern)</button>
          </div>
        </div>
        <div class="menu-submenu">
          <button>Tab ▸</button>
          <div class="menu-submenu-items">
            <button @click="$emit('execute-command', 'insert.tab')">Tab (%tab)</button>
            <button @click="$emit('execute-command', 'insert.tab_next')">Move to Next Stop</button>
            <button @click="$emit('execute-command', 'insert.tab_prev')">Move to Previous Stop</button>
            <hr />
            <button @click="$emit('execute-command', 'insert.tab_align.start')">Align Start</button>
            <button @click="$emit('execute-command', 'insert.tab_align.center')">Align Center</button>
            <button @click="$emit('execute-command', 'insert.tab_align.end')">Align End</button>
            <button @click="$emit('execute-command', 'insert.tab_align.justify')">Justify</button>
          </div>
        </div>
        <div class="menu-submenu">
          <button>Cartouche ▸</button>
          <div class="menu-submenu-items">
            <button @click="$emit('execute-command', 'insert.cartouche.cartouche')">Cartouche</button>
            <div class="menu-submenu">
              <button>Cartouche Variants ▸</button>
              <div class="menu-submenu-items">
                <button @click="$emit('execute-command', 'insert.cartouche.c:1:1')">Start / Start (&lt;1-…-1&gt;)</button>
                <button @click="$emit('execute-command', 'insert.cartouche.c:2:1')">End / Start (&lt;2-…-1&gt;)</button>
                <button @click="$emit('execute-command', 'insert.cartouche.c:0:1')">Open / Start (&lt;0-…-1&gt;)</button>
                <button @click="$emit('execute-command', 'insert.cartouche.c:1:0')">Start / Open (&lt;1-…-0&gt;)</button>
                <button @click="$emit('execute-command', 'insert.cartouche.c:2:0')">End / Open (&lt;2-…-0&gt;)</button>
                <button @click="$emit('execute-command', 'insert.cartouche.c:0:2')">Open / End (&lt;0-…-2&gt;)</button>
              </div>
            </div>
            <button @click="$emit('execute-command', 'insert.cartouche.serekh')">Serekh</button>
            <div class="menu-submenu">
              <button>Serekh Variants ▸</button>
              <div class="menu-submenu-items">
                <button @click="$emit('execute-command', 'insert.cartouche.s:2:1')">Reversed Serekh (&lt;s2-…-s1&gt;)</button>
              </div>
            </div>
            <button @click="$emit('execute-command', 'insert.cartouche.hwt')">Hwt</button>
            <div class="menu-submenu">
              <button>Hwt Variants ▸</button>
              <div class="menu-submenu-items">
                <button @click="$emit('execute-command', 'insert.cartouche.h:1:2')">Hwt (h1–h2)</button>
                <button @click="$emit('execute-command', 'insert.cartouche.h:1:3')">Hwt (h1–h3)</button>
                <button @click="$emit('execute-command', 'insert.cartouche.h:1:1')">Hwt (h1–h1)</button>
                <button @click="$emit('execute-command', 'insert.cartouche.h:1:0')">Hwt (h1–h0)</button>
                <button @click="$emit('execute-command', 'insert.cartouche.h:2:1')">Hwt (h2–h1)</button>
                <button @click="$emit('execute-command', 'insert.cartouche.h:2:0')">Hwt (h2–h0)</button>
                <button @click="$emit('execute-command', 'insert.cartouche.h:3:1')">Hwt (h3–h1)</button>
                <button @click="$emit('execute-command', 'insert.cartouche.h:3:0')">Hwt (h3–h0)</button>
                <button @click="$emit('execute-command', 'insert.cartouche.h:0:2')">Hwt (h0–h2)</button>
                <button @click="$emit('execute-command', 'insert.cartouche.h:0:3')">Hwt (h0–h3)</button>
                <button @click="$emit('execute-command', 'insert.cartouche.h:0:1')">Hwt (h0–h1)</button>
                <button @click="$emit('execute-command', 'insert.cartouche.h:0:0')">Hwt (h0–h0)</button>
              </div>
            </div>
            <button @click="$emit('execute-command', 'insert.cartouche.castle')">Enclosure (F)</button>
            <button @click="$emit('execute-command', 'insert.cartouche.circular')">Circular Enclosure (G)</button>
          </div>
        </div>
        <div class="menu-submenu">
          <button>Philological Markers ▸</button>
          <div class="menu-submenu-items">
            <div class="menu-submenu">
              <button>Erased Signs ([[ / ]]) ▸</button>
              <div class="menu-submenu-items">
                <button @click="$emit('execute-command', 'insert.philology.erased.start')">Start ([[)</button>
                <button @click="$emit('execute-command', 'insert.philology.erased.end')">End (]])</button>
              </div>
            </div>
            <div class="menu-submenu">
              <button>Editor Addition ([&amp; / &amp;]) ▸</button>
              <div class="menu-submenu-items">
                <button @click="$emit('execute-command', 'insert.philology.editor.start')">Start ([&amp;)</button>
                <button @click="$emit('execute-command', 'insert.philology.editor.end')">End (&amp;])</button>
              </div>
            </div>
            <div class="menu-submenu">
              <button>Editor Superfluous ([{ / }]) ▸</button>
              <div class="menu-submenu-items">
                <button @click="$emit('execute-command', 'insert.philology.superfluous.start')">Start ([{)</button>
                <button @click="$emit('execute-command', 'insert.philology.superfluous.end')">End (}])</button>
              </div>
            </div>
            <div class="menu-submenu">
              <button>Previously Readable ([" / "]) ▸</button>
              <div class="menu-submenu-items">
                <button @click="$emit('execute-command', 'insert.philology.readable.start')">Start ([")</button>
                <button @click="$emit('execute-command', 'insert.philology.readable.end')">End ("])</button>
              </div>
            </div>
            <div class="menu-submenu">
              <button>Scribe Addition ([' / ']) ▸</button>
              <div class="menu-submenu-items">
                <button @click="$emit('execute-command', 'insert.philology.scribe.start')">Start ([')</button>
                <button @click="$emit('execute-command', 'insert.philology.scribe.end')">End ('])</button>
              </div>
            </div>
            <div class="menu-submenu">
              <button>Minor Addition ([( / )]) ▸</button>
              <div class="menu-submenu-items">
                <button @click="$emit('execute-command', 'insert.philology.minor.start')">Start ([( )</button>
                <button @click="$emit('execute-command', 'insert.philology.minor.end')">End ()])</button>
              </div>
            </div>
            <div class="menu-submenu">
              <button>Dubious ([? / ?]) ▸</button>
              <div class="menu-submenu-items">
                <button @click="$emit('execute-command', 'insert.philology.dubious.start')">Start ([?)</button>
                <button @click="$emit('execute-command', 'insert.philology.dubious.end')">End (?])</button>
              </div>
            </div>
            <div class="menu-submenu">
              <button>Arrows ▸</button>
              <div class="menu-submenu-items">
                <button @click="$emit('execute-command', 'insert.arrow.PF1')">Right Arrow (PF1)</button>
                <button @click="$emit('execute-command', 'insert.arrow.PF2')">Left Arrow (PF2)</button>
                <button @click="$emit('execute-command', 'insert.arrow.PF3')">Up Arrow (PF3)</button>
                <button @click="$emit('execute-command', 'insert.arrow.PF4')">Down Arrow (PF4)</button>
                <button @click="$emit('execute-command', 'insert.arrow.PF5')">Bidirectional Arrow (PF5)</button>
              </div>
            </div>
          </div>
        </div>
        <button @click="$emit('execute-command', 'insert.zone')">Zone…</button>
        <button @click="$emit('execute-command', 'insert.haplography')">Haplography…</button>
        <button @click="$emit('execute-command', 'insert.lacuna')">Lacuna…</button>
        <button @click="$emit('execute-command', 'insert.short_text')">Short Text…</button>
      </div>
    </div>

    <div class="menu-group">
      <span class="menu-item">Format</span>
      <div class="menu-dropdown">
        <div class="menu-submenu">
          <button>Document Format ▸</button>
          <div class="menu-submenu-items">
            <button @click="$emit('execute-command', 'format.orientation.horizontal')">{{ !isVertical ? '✓ ' : '' }}Text in Lines</button>
            <button @click="$emit('execute-command', 'format.orientation.vertical')">{{ isVertical ? '✓ ' : '' }}Text in Columns</button>
            <hr />
            <button @click="$emit('execute-command', 'format.direction.ltr')">{{ !isRightToLeft ? '✓ ' : '' }}Left-to-Right Text</button>
            <button @click="$emit('execute-command', 'format.direction.rtl')">{{ isRightToLeft ? '✓ ' : '' }}Right-to-Left Text</button>
          </div>
        </div>
        <button @click="$emit('execute-command', 'format.reverse_sign')">Reverse Sign</button>
        <button @click="$emit('execute-command', 'format.justify')">{{ justified ? '✓ ' : '' }}Justify</button>
        <div class="menu-submenu">
          <button>Line Alignment ▸</button>
          <div class="menu-submenu-items">
            <button @click="$emit('execute-command', 'format.line_alignment.start')">{{ wysiwygState.lineAlignment === 'START' ? '✓ ' : '' }}Start</button>
            <button @click="$emit('execute-command', 'format.line_alignment.center')">{{ wysiwygState.lineAlignment === 'CENTER' ? '✓ ' : '' }}Centred</button>
            <button @click="$emit('execute-command', 'format.line_alignment.end')">{{ wysiwygState.lineAlignment === 'END' ? '✓ ' : '' }}End</button>
            <button @click="$emit('execute-command', 'format.line_alignment.justify')">{{ wysiwygState.lineAlignment === 'JUSTIFY' ? '✓ ' : '' }}Justified</button>
          </div>
        </div>
        <div class="menu-submenu">
          <button>Size ▸</button>
          <div class="menu-submenu-items">
            <button v-for="pct in [240, 200, 150, 120, 100, 80, 70, 50, 35, 25]" :key="pct" @click="$emit('execute-command', `format.size.${pct}`)">{{ pct }}%</button>
          </div>
        </div>
        <button @click="$emit('execute-command', 'format.rotation')">Rotation…</button>
        <div class="menu-submenu">
          <button>Sign Flags ▸</button>
          <div class="menu-submenu-items">
            <button @click="$emit('execute-command', 'format.flag.red')">Red Sign (\red)</button>
            <button @click="$emit('execute-command', 'format.flag.wide')">Wide Sign (\l)</button>
            <button @click="$emit('execute-command', 'format.flag.ignored')">Ignored Sign (\i)</button>
          </div>
        </div>
        <button @click="$emit('execute-command', 'format.paint_red')">Paint in Red</button>
        <button @click="$emit('execute-command', 'format.paint_black')">Paint in Black</button>
        <button @click="$emit('execute-command', 'format.shade')">Shade</button>
        <button @click="$emit('execute-command', 'format.unshade')">Unshade</button>
        <button @click="$emit('execute-command', 'format.shading')">Shading…</button>
        <button @click="$emit('execute-command', 'format.sign_shading')">Sign Shading…</button>
        <div class="menu-submenu">
          <button>Philology ▸</button>
          <div class="menu-submenu-items">
            <button @click="$emit('execute-command', 'format.philology.erased')">Erased Signs ([[…]])</button>
            <button @click="$emit('execute-command', 'format.philology.superfluous')">Editor Superfluous ([{…}])</button>
            <button @click="$emit('execute-command', 'format.philology.readable')">Previously Readable (["…"])</button>
            <button @click="$emit('execute-command', 'format.philology.scribe')">Scribe Addition (['…'])</button>
            <button @click="$emit('execute-command', 'format.philology.editor')">Editor Addition ([&amp;…&amp;])</button>
            <button @click="$emit('execute-command', 'format.philology.minor')">Minor Addition ([(…)])</button>
            <button @click="$emit('execute-command', 'format.philology.dubious')">Dubious ([?…?])</button>
            <hr />
            <button @click="$emit('execute-command', 'format.philology.markers')">Start/End Marker &amp; Arrows…</button>
          </div>
        </div>
        <div class="menu-submenu">
          <button>Word and Grammar ▸</button>
          <div class="menu-submenu-items">
            <button @click="$emit('execute-command', 'format.word.inside')">Inside Word</button>
            <button @click="$emit('execute-command', 'format.word.end')">Word End (_)</button>
            <button @click="$emit('execute-command', 'format.word.sentence')">Sentence End (__)</button>
            <button @click="$emit('execute-command', 'format.word.grammar')">Toggle Grammar (=)</button>
          </div>
        </div>
        <button
          @click="$emit('execute-command', 'format.fill_tab_cell')"
          :disabled="!wysiwygState.cartoucheFill || wysiwygState.cartoucheFill === 'NONE'"
        >
          {{ wysiwygState.cartoucheFill === 'ON' ? '✓ ' : (wysiwygState.cartoucheFill === 'MIXED' ? '◐ ' : '') }}Fill the Tab Cell
        </button>
      </div>
    </div>

    <div class="menu-group">
      <span class="menu-item">Group</span>
      <div class="menu-dropdown">
        <button @click="$emit('execute-command', 'group.horizontal')">Group Horizontally</button>
        <button @click="$emit('execute-command', 'group.vertical')">Group Vertically</button>
        <button @click="$emit('execute-command', 'group.center_vertically')">Center Vertically</button>
        <button @click="$emit('execute-command', 'group.insert')">Insert</button>
        <button @click="$emit('execute-command', 'group.ligature')">Ligature</button>
        <div class="menu-submenu">
          <button>Legacy Ligatures ▸</button>
          <div class="menu-submenu-items">
            <button @click="$emit('execute-command', 'group.ligature_elements')">Ligature Elements (&amp;)</button>
            <button @click="$emit('execute-command', 'group.legacy_before')">Group Before Sign (^^^)</button>
            <button @click="$emit('execute-command', 'group.legacy_after')">Sign Before Group (&amp;&amp;&amp;)</button>
          </div>
        </div>
        <button @click="$emit('execute-command', 'group.stack')">Stack</button>
        <button @click="$emit('execute-command', 'group.explode')">Explode</button>
        <div class="menu-submenu">
          <button>Zone ▸</button>
          <div class="menu-submenu-items">
            <button @click="$emit('execute-command', 'group.edit_zone')" :disabled="!wysiwygState.inZone">Edit Zone…</button>
            <button @click="$emit('execute-command', 'group.unwrap_zone')" :disabled="!wysiwygState.inZone">Unwrap Zone</button>
            <button @click="$emit('execute-command', 'group.select_current_zone')" :disabled="!wysiwygState.inZone">Select Current Zone</button>
            <button @click="$emit('execute-command', 'group.move_to_parent_zone')" :disabled="!wysiwygState.inZone">Move to Parent Zone</button>
          </div>
        </div>
        <button @click="$emit('execute-command', 'group.edit_group')">Edit Group…</button>
        <button @click="$emit('execute-command', 'group.add_to_glossary')" :disabled="selectedItemCount === 0">Add Selection to Glossary</button>
      </div>
    </div>

    <div class="menu-group">
      <span class="menu-item">Window</span>
      <div class="menu-dropdown">
        <button v-if="inTauri" @click="$emit('execute-command', 'window.new')">New Window</button>
        <button @click="$emit('execute-command', 'window.glossary')">Glossary…</button>
        <button @click="$emit('execute-command', 'window.sign_info_editor')">Sign Information Editor…</button>
      </div>
    </div>

    <div class="menu-group">
      <span class="menu-item">Help</span>
      <div class="menu-dropdown">
        <button @click="$emit('execute-command', 'help.documentation')">JSesh Documentation</button>
        <button @click="$emit('execute-command', 'help.tutorials')">Tutorials</button>
        <button @click="$emit('execute-command', 'help.menu_guide')">Where Did My Menu Go?</button>
        <button @click="$emit('execute-command', 'help.about')">About JSesh</button>
      </div>
    </div>

    <div class="menu-spacer"></div>
    <div class="menu-doc">{{ docName }}{{ isDirty ? ' *' : '' }}</div>
  </div>
</template>

<script setup>
defineProps({
  inTauri: { type: Boolean, default: false },
  recentFiles: { type: Array, default: () => [] },
  docName: { type: String, default: 'untitled' },
  isDirty: { type: Boolean, default: false },
  wysiwygState: { type: Object, required: true },
  justified: { type: Boolean, default: false },
  isVertical: { type: Boolean, default: false },
  isRightToLeft: { type: Boolean, default: false },
  copySize: { type: String, default: 'wysiwyg' },
  showToolbar: { type: Boolean, default: true },
  showPalette: { type: Boolean, default: false },
  showMdcPanels: { type: Boolean, default: false },
  showKerningMarks: { type: Boolean, default: false },
  showTabs: { type: Boolean, default: false },
  showLineBreaks: { type: Boolean, default: false },
  showZoneLimits: { type: Boolean, default: false },
  showPageLimits: { type: Boolean, default: false },
  showWrapToWindowWidth: { type: Boolean, default: false },
  arrowPolicy: { type: String, default: 'LOGICAL_SWITCHABLE' },
  arrowDirection: { type: String, default: 'LEFT_TO_RIGHT' },
  selectedItemCount: { type: Number, default: 0 },
})

defineEmits(['execute-command', 'open-recent', 'clear-recent'])

const recentFileLabel = (path) => path.split(/[/\\]/).pop() || path
</script>
