<template>
  <div class="menubar">
    <div class="menu-group">
      <span class="menu-item">{{ t('chrome.menu.file', 'File') }}</span>
      <div class="menu-dropdown">
        <button @click="$emit('execute-command', 'file.new')">{{ t('chrome.file.new', 'New') }}</button>
        <button @click="$emit('execute-command', 'file.new_from_template')">{{ t('file.newFromTemplate.text', 'New from Template…') }}</button>
        <button @click="$emit('execute-command', 'file.open')">{{ t('chrome.file.open', 'Open…') }}</button>
        <div class="menu-submenu">
          <button :disabled="recentFiles.length === 0">{{ t('chrome.file.openRecent', 'Open Recent') }} ▸</button>
          <div class="menu-submenu-items">
            <button v-if="recentFiles.length === 0" disabled>{{ t('chrome.file.noRecentFiles', 'No Recent Files') }}</button>
            <button v-for="path in recentFiles" :key="path" @click="$emit('open-recent', path)">{{ recentFileLabel(path) }}</button>
            <button @click="$emit('clear-recent')" :disabled="recentFiles.length === 0">{{ t('chrome.file.clearRecentFiles', 'Clear Recent Files') }}</button>
          </div>
        </div>
        <button @click="$emit('execute-command', 'file.import_pdf_rtf')">{{ t('chrome.file.importPdfRtf', 'Import PDF / RTF…') }}</button>
        <button @click="$emit('execute-command', 'file.close')">{{ t('chrome.file.close', 'Close') }}</button>
        <button @click="$emit('execute-command', 'file.save')">{{ t('chrome.file.save', 'Save') }}</button>
        <button @click="$emit('execute-command', 'file.save_as')">{{ t('chrome.file.saveAs', 'Save As…') }}</button>
        <button @click="$emit('execute-command', 'file.export')">{{ t('file.exportDialog.text', 'Export…') }}</button>
        <button @click="$emit('execute-command', 'file.export_again')">{{ lastExportFormat ? t('file.exportAgain.format.text', 'Export Again as {0}', lastExportFormat) : t('file.exportAgain.text', 'Export Again') }}</button>
        <button @click="$emit('execute-command', 'file.quick_pdf_export')">{{ t('file.quickPDFExport.text', 'Quick PDF Export') }}</button>
        <button @click="$emit('execute-command', 'file.document_settings')">{{ t('file.documentSettings.text', 'Document Settings…') }}</button>
        <button @click="$emit('execute-command', 'file.document_resources')">{{ t('file.documentResources.text', 'Document Resources…') }}</button>
        <button @click="$emit('execute-command', 'file.import_custom_sign')">{{ t('file.importNewSign.text', 'Import Custom Sign…') }}</button>
        <div class="menu-submenu">
          <button>{{ t('file.textLibraryMenu.text', 'Text Library') }} ▸</button>
          <div class="menu-submenu-items">
            <button @click="$emit('execute-command', 'file.browse_corpus')">{{ t('file.textLibrary.text', 'Browse Corpus…') }}</button>
            <button @click="$emit('execute-command', 'file.export_text_library')">{{ t('file.exportTextLibrary.text', 'Export Text Library…') }}</button>
          </div>
        </div>
        <button v-if="inTauri" @click="$emit('execute-command', 'file.exit')">{{ t('chrome.file.exit', 'Exit') }}</button>
      </div>
    </div>

    <div class="menu-group">
      <span class="menu-item">{{ t('chrome.menu.edit', 'Edit') }}</span>
      <div class="menu-dropdown">
        <button @click="$emit('execute-command', 'edit.undo')" :disabled="!wysiwygState.canUndo">{{ t('edit.undo.Name', 'Undo') }}</button>
        <button @click="$emit('execute-command', 'edit.redo')" :disabled="!wysiwygState.canRedo">{{ t('edit.redo.Name', 'Redo') }}</button>
        <button @click="$emit('execute-command', 'edit.cut')" :disabled="selectedItemCount === 0">{{ t('edit.cut.Name', 'Cut') }}</button>
        <button @click="$emit('execute-command', 'edit.copy')" :disabled="selectedItemCount === 0 && !(wysiwygState.mdc || '').trim()">{{ t('edit.copy.Name', 'Copy') }}</button>
        <div class="menu-submenu">
          <button>{{ t('edit.copyAs.text', 'Copy as') }} ▸</button>
          <div class="menu-submenu-items">
            <button @click="$emit('execute-command', 'edit.copy_as.pdf')">{{ t('edit.copyAsPDF.Name', 'PDF') }}</button>
            <button @click="$emit('execute-command', 'edit.copy_as.rtf')">{{ t('edit.copyAsRTF.Name', 'RTF') }}</button>
            <button @click="$emit('execute-command', 'edit.copy_as.mdc')">{{ t('edit.copyAsMDC.Name', 'MdC') }}</button>
            <button @click="$emit('execute-command', 'edit.copy_as.unicode')">{{ t('edit.copyAsUnicode.Name', 'Plain Unicode') }}</button>
            <button @click="$emit('execute-command', 'edit.copy_as.unicode17')">{{ t('edit.copyAsUnicodeWithFormatControls.Name', 'Unicode V17') }}</button>
            <button @click="$emit('execute-command', 'edit.copy_as.svg')">SVG</button>
            <button @click="$emit('execute-command', 'edit.copy_as.png')">{{ t('edit.copyAsBitmap.text', 'PNG Image') }}</button>
            <button @click="$emit('execute-command', 'edit.copy_size.small')">{{ copySize === 'small' ? '✓ ' : '' }}{{ t('edit.selectConfiguration_SMALL.text', 'Size: Small') }}</button>
            <button @click="$emit('execute-command', 'edit.copy_size.large')">{{ copySize === 'large' ? '✓ ' : '' }}{{ t('edit.selectConfiguration_LARGE.text', 'Size: Large') }}</button>
            <button @click="$emit('execute-command', 'edit.copy_size.wysiwyg')">{{ copySize === 'wysiwyg' ? '✓ ' : '' }}{{ t('edit.selectConfiguration_WYSIWYG.text', 'Size: WYSIWYG') }}</button>
          </div>
        </div>
        <button @click="$emit('execute-command', 'edit.paste')">{{ t('chrome.edit.paste', 'Paste') }}</button>
        <button @click="$emit('execute-command', 'edit.paste_plain_text')">{{ t('chrome.edit.pastePlainText', 'Paste as Plain Text') }}</button>
        <button @click="$emit('execute-command', 'edit.delete')">{{ t('chrome.edit.delete', 'Delete') }}</button>
        <button @click="$emit('execute-command', 'edit.select_all')">{{ t('edit.selectAll.Name', 'Select All') }}</button>
        <button @click="$emit('execute-command', 'edit.select_current_line')">{{ t('chrome.edit.selectCurrentLine', 'Select Current Line') }}</button>
        <button @click="$emit('execute-command', 'edit.select_current_page')">{{ t('chrome.edit.selectCurrentPage', 'Select Current Page') }}</button>
        <button @click="$emit('execute-command', 'edit.deselect_all')">{{ t('chrome.edit.deselectAll', 'Deselect All') }}</button>
        <button @click="$emit('execute-command', 'edit.find')">{{ t('edit.find.text', 'Find…') }}</button>
        <button @click="$emit('execute-command', 'edit.find_next')">{{ t('edit.findNext.text', 'Find Next') }}</button>
        <button @click="$emit('execute-command', 'edit.find_in_folder')">{{ t('edit.findInFolder.text', 'Find in Folder…') }}</button>
        <button @click="$emit('execute-command', 'edit.find_command')">{{ t('edit.findCommand.text', 'Find Command…') }}</button>
        <button @click="$emit('execute-command', 'edit.preferences')">{{ t('file.applicationPreferences.text', 'Preferences…') }}</button>
      </div>
    </div>

    <div class="menu-group">
      <span class="menu-item">{{ t('chrome.menu.view', 'View') }}</span>
      <div class="menu-dropdown">
        <button @click="$emit('execute-command', 'view.zoom_in')">{{ t('view.zoomIn.text', 'Zoom In') }}</button>
        <button @click="$emit('execute-command', 'view.zoom_out')">{{ t('view.zoomOut.text', 'Zoom Out') }}</button>
        <button @click="$emit('execute-command', 'view.zoom_actual')">{{ t('view.actualSize.text', 'Actual Size') }}</button>
        <button @click="$emit('execute-command', 'view.toggle_toolbar')">{{ showToolbar ? '✓ ' : '' }}{{ t('view.toggleToolbar.text', 'Toolbar') }}</button>
        <button @click="$emit('execute-command', 'view.toggle_palette')">{{ showPalette ? '✓ ' : '' }}{{ t('windows.toggleGlyphPalette.text', 'Hieroglyphic Palette') }}</button>
        <button @click="$emit('execute-command', 'view.toggle_mdc_bar')">{{ showMdcPanels ? '✓ ' : '' }}{{ t('chrome.view.mdcPanels', 'MdC / Model Panels') }}</button>
        <button @click="$emit('execute-command', 'view.toggle_kerning_marks')">{{ showKerningMarks ? '✓ ' : '' }}{{ t('view.toggleKerningMarks.text', 'Kerning Marks') }}</button>
        <button @click="$emit('execute-command', 'view.toggle_tabs')">{{ showTabs ? '✓ ' : '' }}{{ t('view.toggleTabs.text', 'Tabs') }}</button>
        <button @click="$emit('execute-command', 'view.toggle_line_breaks')">{{ showLineBreaks ? '✓ ' : '' }}{{ t('view.toggleLineBreakMarks.text', 'Line Breaks') }}</button>
        <button @click="$emit('execute-command', 'view.toggle_zone_limits')">{{ showZoneLimits ? '✓ ' : '' }}{{ t('view.toggleZoneLimits.text', 'Zone Limits') }}</button>
        <button @click="$emit('execute-command', 'view.toggle_page_limits')">{{ showPageLimits ? '✓ ' : '' }}{{ t('view.togglePageLimits.text', 'Page Limits') }}</button>
        <button @click="$emit('execute-command', 'view.toggle_inner_cursor')">{{ wysiwygState.innerCursor ? '✓ ' : '' }}{{ t('edit.toggleInnerCursor.Name', 'Inner Cursor') }}</button>
        <button @click="$emit('execute-command', 'view.toggle_wrap_width')">{{ showWrapToWindowWidth ? '✓ ' : '' }}{{ t('chrome.view.wrapLines', 'Wrap to Window Width') }}</button>
        <div class="menu-submenu">
          <button>{{ tNoColon('arrowMode.direction.label', 'Keyboard Arrows') }} ▸</button>
          <div class="menu-submenu-items">
            <button
              @click="$emit('execute-command', 'view.arrows.horizontal_ltr')"
              :disabled="arrowPolicy !== 'LOGICAL_SWITCHABLE'"
            >{{ arrowPolicy === 'LOGICAL_SWITCHABLE' && arrowOrientation !== 'VERTICAL' && arrowDirection !== 'RIGHT_TO_LEFT' ? '✓ ' : '' }}{{ t('arrowMode.mode.horizontal.ltr', 'Lines, left to right') }}</button>
            <button
              @click="$emit('execute-command', 'view.arrows.horizontal_rtl')"
              :disabled="arrowPolicy !== 'LOGICAL_SWITCHABLE'"
            >{{ arrowPolicy === 'LOGICAL_SWITCHABLE' && arrowOrientation !== 'VERTICAL' && arrowDirection === 'RIGHT_TO_LEFT' ? '✓ ' : '' }}{{ t('arrowMode.mode.horizontal.rtl', 'Lines, right to left') }}</button>
            <button
              @click="$emit('execute-command', 'view.arrows.vertical_ltr')"
              :disabled="arrowPolicy !== 'LOGICAL_SWITCHABLE'"
            >{{ arrowPolicy === 'LOGICAL_SWITCHABLE' && arrowOrientation === 'VERTICAL' && arrowDirection !== 'RIGHT_TO_LEFT' ? '✓ ' : '' }}{{ t('arrowMode.mode.vertical.ltr', 'Columns, left to right') }}</button>
            <button
              @click="$emit('execute-command', 'view.arrows.vertical_rtl')"
              :disabled="arrowPolicy !== 'LOGICAL_SWITCHABLE'"
            >{{ arrowPolicy === 'LOGICAL_SWITCHABLE' && arrowOrientation === 'VERTICAL' && arrowDirection === 'RIGHT_TO_LEFT' ? '✓ ' : '' }}{{ t('arrowMode.mode.vertical.rtl', 'Columns, right to left') }}</button>
          </div>
        </div>
      </div>
    </div>

    <div class="menu-group">
      <span class="menu-item">{{ t('insert.text', 'Insert') }}</span>
      <div class="menu-dropdown">
        <button @click="$emit('execute-command', 'insert.choose_sign')">{{ t('text.choosePossibility.Name', 'Choose Sign from List…') }}</button>
        <button @click="$emit('execute-command', 'insert.choose_possibility')">{{ t('chrome.insert.choosePossibility', 'Choose Possibility…') }}</button>
        <div class="menu-submenu">
          <button>{{ t('edit.modeMenu.text', 'Input Mode') }} ▸</button>
          <div class="menu-submenu-items">
            <button @click="$emit('execute-command', 'insert.mode.hieroglyphs')">{{ (wysiwygState.inputMode || 'HIEROGLYPHS') === 'HIEROGLYPHS' ? '✓ ' : '' }}{{ t('edit.setModeHieroglyphs.Name', 'Hieroglyphs') }}</button>
            <button @click="$emit('execute-command', 'insert.mode.latin')">{{ wysiwygState.inputMode === 'LATIN' ? '✓ ' : '' }}{{ t('edit.setModeLatin.Name', 'Latin') }}</button>
            <button @click="$emit('execute-command', 'insert.mode.italic')">{{ wysiwygState.inputMode === 'ITALIC' ? '✓ ' : '' }}{{ t('edit.setModeItalic.Name', 'Italic') }}</button>
            <button @click="$emit('execute-command', 'insert.mode.bold')">{{ wysiwygState.inputMode === 'BOLD' ? '✓ ' : '' }}{{ t('edit.setModeBold.Name', 'Bold') }}</button>
            <button @click="$emit('execute-command', 'insert.mode.transliteration')">{{ wysiwygState.inputMode === 'TRANSLITERATION' ? '✓ ' : '' }}{{ t('edit.setModeTranslit.Name', 'Transliteration') }}</button>
            <button @click="$emit('execute-command', 'insert.mode.uppercase_transliteration')">{{ wysiwygState.inputMode === 'UPPERCASE_TRANSLITERATION' ? '✓ ' : '' }}{{ t('edit.setModeUppercaseTranslit.Name', 'Uppercase Transliteration') }}</button>
            <button @click="$emit('execute-command', 'insert.mode.line_number')">{{ wysiwygState.inputMode === 'LINE_NUMBER' ? '✓ ' : '' }}{{ t('edit.setModeLineNumber.Name', 'Line Number') }}</button>
          </div>
        </div>
        <button @click="$emit('execute-command', 'insert.space')">{{ t('text.insertSpace.Name', 'Space') }} (..)</button>
        <button @click="$emit('execute-command', 'insert.half_space')">{{ t('text.insertHalfSpace.Name', 'Half Space') }} (.)</button>
        <button @click="$emit('execute-command', 'insert.line_break')">{{ t('text.newLine.Name', 'New Line') }} (!)</button>
        <button @click="$emit('execute-command', 'insert.page_break')">{{ t('text.newPage.Name', 'New Page') }} (!!)</button>
        <button @click="$emit('execute-command', 'insert.next_line_number')">{{ t('edit.insertNextLineNumber.text', 'Next Line Number') }}</button>
        <button @click="$emit('execute-command', 'insert.red_point')">{{ t('text.insertRedPoint.Name', 'Red Point') }} (o)</button>
        <button @click="$emit('execute-command', 'insert.black_point')">{{ t('text.insertBlackPoint.Name', 'Black Point') }} (O)</button>
        <div class="menu-submenu">
          <button>{{ t('text.shadingSymbols.text', 'Shading Mark') }} ▸</button>
          <div class="menu-submenu-items">
            <button @click="$emit('execute-command', 'insert.shading.full')">{{ t('text.insertFullShading.text', 'Full') }} (//)</button>
            <button @click="$emit('execute-command', 'insert.shading.horizontal')">{{ t('text.insertHorizontalShading.text', 'Horizontal') }} (h/)</button>
            <button @click="$emit('execute-command', 'insert.shading.vertical')">{{ t('text.insertVerticalShading.text', 'Vertical') }} (v/)</button>
            <button @click="$emit('execute-command', 'insert.shading.quarter')">{{ t('text.insertQuarterShading.text', 'Quarter') }} (/)</button>
          </div>
        </div>
        <div class="menu-submenu">
          <button>{{ t('insert.kerningMenu.text', 'Kerning') }} ▸</button>
          <div class="menu-submenu-items">
            <button @click="$emit('execute-command', 'insert.kerning.horizontal')">{{ t('text.insertHorizontalKerning.text', 'Horizontal') }} (%hkern)</button>
            <button @click="$emit('execute-command', 'insert.kerning.vertical')">{{ t('text.insertVerticalKerning.text', 'Vertical') }} (%vkern)</button>
          </div>
        </div>
        <div class="menu-submenu">
          <button>{{ t('text.tabMenu.text', 'Tab') }} ▸</button>
          <div class="menu-submenu-items">
            <button @click="$emit('execute-command', 'insert.tab')">{{ t('text.insertTab.Name', 'Tab') }} (%tab)</button>
            <button @click="$emit('execute-command', 'insert.tab_next')">{{ t('text.tabToNextStop.Name', 'Move to Next Stop') }}</button>
            <button @click="$emit('execute-command', 'insert.tab_prev')">{{ t('text.tabToPreviousStop.Name', 'Move to Previous Stop') }}</button>
            <hr />
            <button @click="$emit('execute-command', 'insert.tab_align.start')">{{ t('text.tabAlignStart.Name', 'Align Start') }}</button>
            <button @click="$emit('execute-command', 'insert.tab_align.center')">{{ t('text.tabAlignCenter.Name', 'Align Center') }}</button>
            <button @click="$emit('execute-command', 'insert.tab_align.end')">{{ t('text.tabAlignEnd.Name', 'Align End') }}</button>
            <button @click="$emit('execute-command', 'insert.tab_align.justify')">{{ t('text.tabAlignJustify.Name', 'Justify') }}</button>
          </div>
        </div>
        <div class="menu-submenu">
          <button>{{ t('text.cartoucheMenu.text', 'Cartouche') }} ▸</button>
          <div class="menu-submenu-items">
            <button @click="$emit('execute-command', 'insert.cartouche.cartouche')">{{ t('text.cartoucheMenu.type.cartouche.text', 'Cartouche') }}</button>
            <div class="menu-submenu">
              <button>{{ t('text.cartoucheMenu.variants.cartouche.text', 'Cartouche Variants') }} ▸</button>
              <div class="menu-submenu-items">
                <button @click="$emit('execute-command', 'insert.cartouche.c:1:1')">{{ t('chrome.cartouche.startStart', 'Start / Start (<1-…-1>)') }}</button>
                <button @click="$emit('execute-command', 'insert.cartouche.c:2:1')">{{ t('chrome.cartouche.endStart', 'End / Start (<2-…-1>)') }}</button>
                <button @click="$emit('execute-command', 'insert.cartouche.c:0:1')">{{ t('chrome.cartouche.openStart', 'Open / Start (<0-…-1>)') }}</button>
                <button @click="$emit('execute-command', 'insert.cartouche.c:1:0')">{{ t('chrome.cartouche.startOpen', 'Start / Open (<1-…-0>)') }}</button>
                <button @click="$emit('execute-command', 'insert.cartouche.c:2:0')">{{ t('chrome.cartouche.endOpen', 'End / Open (<2-…-0>)') }}</button>
                <button @click="$emit('execute-command', 'insert.cartouche.c:0:2')">{{ t('chrome.cartouche.openEnd', 'Open / End (<0-…-2>)') }}</button>
              </div>
            </div>
            <button @click="$emit('execute-command', 'insert.cartouche.serekh')">{{ t('text.cartoucheMenu.type.serekh.text', 'Serekh') }}</button>
            <div class="menu-submenu">
              <button>{{ t('text.cartoucheMenu.variants.serekh.text', 'Serekh Variants') }} ▸</button>
              <div class="menu-submenu-items">
                <button @click="$emit('execute-command', 'insert.cartouche.s:2:1')">{{ t('chrome.cartouche.reversedSerekh', 'Reversed Serekh (<s2-…-s1>)') }}</button>
              </div>
            </div>
            <button @click="$emit('execute-command', 'insert.cartouche.hwt')">{{ t('text.cartoucheMenu.type.hwt.text', 'Hwt') }}</button>
            <div class="menu-submenu">
              <button>{{ t('text.cartoucheMenu.variants.hwt.text', 'Hwt Variants') }} ▸</button>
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
            <button @click="$emit('execute-command', 'insert.cartouche.castle')">{{ t('text.cartoucheMenu.type.enclosure.text', 'Enclosure (F)') }}</button>
            <button @click="$emit('execute-command', 'insert.cartouche.circular')">{{ t('text.cartoucheMenu.type.circularEnclosure.text', 'Circular Enclosure (G)') }}</button>
          </div>
        </div>
        <div class="menu-submenu">
          <button>{{ t('insert.philologicalMarkers.text', 'Philological Markers') }} ▸</button>
          <div class="menu-submenu-items">
            <div class="menu-submenu">
              <button>{{ t('text.addErasedSigns.ShortDescription', 'Erased Signs') }} ([[ / ]]) ▸</button>
              <div class="menu-submenu-items">
                <button @click="$emit('execute-command', 'insert.philology.erased.start')">{{ t('text.ecdoticMenu.start.text', 'Start') }} ([[)</button>
                <button @click="$emit('execute-command', 'insert.philology.erased.end')">{{ t('text.ecdoticMenu.end.text', 'End') }} (]])</button>
              </div>
            </div>
            <div class="menu-submenu">
              <button>{{ t('text.addEditorAddition.ShortDescription', 'Editor Addition') }} ([&amp; / &amp;]) ▸</button>
              <div class="menu-submenu-items">
                <button @click="$emit('execute-command', 'insert.philology.editor.start')">{{ t('text.ecdoticMenu.start.text', 'Start') }} ([&amp;)</button>
                <button @click="$emit('execute-command', 'insert.philology.editor.end')">{{ t('text.ecdoticMenu.end.text', 'End') }} (&amp;])</button>
              </div>
            </div>
            <div class="menu-submenu">
              <button>{{ t('text.addEditorSuperfluous.ShortDescription', 'Editor Superfluous') }} ([{ / }]) ▸</button>
              <div class="menu-submenu-items">
                <button @click="$emit('execute-command', 'insert.philology.superfluous.start')">{{ t('text.ecdoticMenu.start.text', 'Start') }} ([{)</button>
                <button @click="$emit('execute-command', 'insert.philology.superfluous.end')">{{ t('text.ecdoticMenu.end.text', 'End') }} (}])</button>
              </div>
            </div>
            <div class="menu-submenu">
              <button>{{ t('text.addPreviouslyReadable.ShortDescription', 'Previously Readable') }} ([" / "]) ▸</button>
              <div class="menu-submenu-items">
                <button @click="$emit('execute-command', 'insert.philology.readable.start')">{{ t('text.ecdoticMenu.start.text', 'Start') }} ([")</button>
                <button @click="$emit('execute-command', 'insert.philology.readable.end')">{{ t('text.ecdoticMenu.end.text', 'End') }} ("])</button>
              </div>
            </div>
            <div class="menu-submenu">
              <button>{{ t('text.addScribeAddition.ShortDescription', 'Scribe Addition') }} ([' / ']) ▸</button>
              <div class="menu-submenu-items">
                <button @click="$emit('execute-command', 'insert.philology.scribe.start')">{{ t('text.ecdoticMenu.start.text', 'Start') }} ([')</button>
                <button @click="$emit('execute-command', 'insert.philology.scribe.end')">{{ t('text.ecdoticMenu.end.text', 'End') }} ('])</button>
              </div>
            </div>
            <div class="menu-submenu">
              <button>{{ t('text.addMinorAddition.ShortDescription', 'Minor Addition') }} ([( / )]) ▸</button>
              <div class="menu-submenu-items">
                <button @click="$emit('execute-command', 'insert.philology.minor.start')">{{ t('text.ecdoticMenu.start.text', 'Start') }} ([( )</button>
                <button @click="$emit('execute-command', 'insert.philology.minor.end')">{{ t('text.ecdoticMenu.end.text', 'End') }} ()])</button>
              </div>
            </div>
            <div class="menu-submenu">
              <button>{{ t('text.addDubious.ShortDescription', 'Dubious') }} ([? / ?]) ▸</button>
              <div class="menu-submenu-items">
                <button @click="$emit('execute-command', 'insert.philology.dubious.start')">{{ t('text.ecdoticMenu.start.text', 'Start') }} ([?)</button>
                <button @click="$emit('execute-command', 'insert.philology.dubious.end')">{{ t('text.ecdoticMenu.end.text', 'End') }} (?])</button>
              </div>
            </div>
            <div class="menu-submenu">
              <button>{{ t('text.ecdoticMenu.arrows.text', 'Arrows') }} ▸</button>
              <div class="menu-submenu-items">
                <button @click="$emit('execute-command', 'insert.arrow.PF1')">{{ t('chrome.philology.arrowRight', 'Right Arrow (PF1)') }}</button>
                <button @click="$emit('execute-command', 'insert.arrow.PF2')">{{ t('chrome.philology.arrowLeft', 'Left Arrow (PF2)') }}</button>
                <button @click="$emit('execute-command', 'insert.arrow.PF3')">{{ t('chrome.philology.arrowUp', 'Up Arrow (PF3)') }}</button>
                <button @click="$emit('execute-command', 'insert.arrow.PF4')">{{ t('chrome.philology.arrowDown', 'Down Arrow (PF4)') }}</button>
                <button @click="$emit('execute-command', 'insert.arrow.PF5')">{{ t('chrome.philology.arrowBidirectional', 'Bidirectional Arrow (PF5)') }}</button>
              </div>
            </div>
          </div>
        </div>
        <button @click="$emit('execute-command', 'insert.zone')">{{ t('text.insertZoneWithOptions.text', 'Zone…') }}</button>
        <button @click="$emit('execute-command', 'insert.haplography')">{{ t('text.insertHaplography.text', 'Haplography…') }}</button>
        <button @click="$emit('execute-command', 'insert.lacuna')">{{ t('text.insertLacuna.text', 'Lacuna…') }}</button>
        <button @click="$emit('execute-command', 'insert.short_text')">{{ t('edit.insertShortText.text', 'Short Text…') }}</button>
      </div>
    </div>

    <div class="menu-group">
      <span class="menu-item">{{ t('formatMenu.text', 'Format') }}</span>
      <div class="menu-dropdown">
        <div class="menu-submenu">
          <button>{{ t('format.text', 'Document Format') }} ▸</button>
          <div class="menu-submenu-items">
            <button @click="$emit('execute-command', 'format.orientation.horizontal')">{{ !isVertical ? '✓ ' : '' }}{{ t('format.setOrientation_HORIZONTAL.text', 'Text in Lines') }}</button>
            <button @click="$emit('execute-command', 'format.orientation.vertical')">{{ isVertical ? '✓ ' : '' }}{{ t('format.setOrientation_VERTICAL.text', 'Text in Columns') }}</button>
            <hr />
            <button @click="$emit('execute-command', 'format.direction.ltr')">{{ !isRightToLeft ? '✓ ' : '' }}{{ t('format.setDirection_LEFT_TO_RIGHT.text', 'Left-to-Right Text') }}</button>
            <button @click="$emit('execute-command', 'format.direction.rtl')">{{ isRightToLeft ? '✓ ' : '' }}{{ t('format.setDirection_RIGHT_TO_LEFT.text', 'Right-to-Left Text') }}</button>
          </div>
        </div>
        <button @click="$emit('execute-command', 'format.reverse_sign')">{{ t('sign.reverseSign.Name', 'Reverse Sign') }}</button>
        <button @click="$emit('execute-command', 'format.justify')">{{ justified ? '✓ ' : '' }}{{ t('chrome.format.justify', 'Justify') }}</button>
        <div class="menu-submenu">
          <button>{{ tNoColon('lineAlignment.label', 'Line Alignment') }} ▸</button>
          <div class="menu-submenu-items">
            <button @click="$emit('execute-command', 'format.line_alignment.start')">{{ wysiwygState.lineAlignment === 'START' ? '✓ ' : '' }}{{ t('lineAlignment.start', 'Start') }}</button>
            <button @click="$emit('execute-command', 'format.line_alignment.center')">{{ wysiwygState.lineAlignment === 'CENTER' ? '✓ ' : '' }}{{ t('lineAlignment.center', 'Centred') }}</button>
            <button @click="$emit('execute-command', 'format.line_alignment.end')">{{ wysiwygState.lineAlignment === 'END' ? '✓ ' : '' }}{{ t('lineAlignment.end', 'End') }}</button>
            <button @click="$emit('execute-command', 'format.line_alignment.justify')">{{ wysiwygState.lineAlignment === 'JUSTIFY' ? '✓ ' : '' }}{{ t('lineAlignment.justify', 'Justified') }}</button>
          </div>
        </div>
        <div class="menu-submenu">
          <button>{{ t('sign.size.text', 'Size') }} ▸</button>
          <div class="menu-submenu-items">
            <button v-for="pct in [240, 200, 150, 120, 100, 80, 70, 50, 35, 25]" :key="pct" @click="$emit('execute-command', `format.size.${pct}`)">{{ pct }}%</button>
          </div>
        </div>
        <button @click="$emit('execute-command', 'format.rotation')">{{ t('sign.rotate.text', 'Rotation…') }}</button>
        <div class="menu-submenu">
          <button>{{ t('formatMenu.signFlags.text', 'Sign Flags') }} ▸</button>
          <div class="menu-submenu-items">
            <button @click="$emit('execute-command', 'format.flag.red')">{{ t('sign.toggleSignIsRed.Name', 'Red Sign') }} (\red)</button>
            <button @click="$emit('execute-command', 'format.flag.wide')">{{ t('sign.toggleSignIsWide.Name', 'Wide Sign') }} (\l)</button>
            <button @click="$emit('execute-command', 'format.flag.ignored')">{{ t('sign.toggleIgnoredSign.Name', 'Ignored Sign') }} (\i)</button>
          </div>
        </div>
        <button @click="$emit('execute-command', 'format.paint_red')">{{ t('text.redZone.Name', 'Paint in Red') }}</button>
        <button @click="$emit('execute-command', 'format.paint_black')">{{ t('text.blackZone.Name', 'Paint in Black') }}</button>
        <button @click="$emit('execute-command', 'format.shade')">{{ t('text.shadeZone.Name', 'Shade') }}</button>
        <button @click="$emit('execute-command', 'format.unshade')">{{ t('text.unshadeZone.Name', 'Unshade') }}</button>
        <button @click="$emit('execute-command', 'format.shading')">{{ t('text.shadingMenu.text', 'Shading…') }}</button>
        <button @click="$emit('execute-command', 'format.sign_shading')">{{ t('sign.shadingMenu.text', 'Sign Shading…') }}</button>
        <div class="menu-submenu">
          <button>{{ t('text.ecdoticMenu.text', 'Philology') }} ▸</button>
          <div class="menu-submenu-items">
            <button @click="$emit('execute-command', 'format.philology.erased')">{{ t('text.addErasedSigns.ShortDescription', 'Erased Signs') }} ([[…]])</button>
            <button @click="$emit('execute-command', 'format.philology.superfluous')">{{ t('text.addEditorSuperfluous.ShortDescription', 'Editor Superfluous') }} ([{…}])</button>
            <button @click="$emit('execute-command', 'format.philology.readable')">{{ t('text.addPreviouslyReadable.ShortDescription', 'Previously Readable') }} (["…"])</button>
            <button @click="$emit('execute-command', 'format.philology.scribe')">{{ t('text.addScribeAddition.ShortDescription', 'Scribe Addition') }} (['…'])</button>
            <button @click="$emit('execute-command', 'format.philology.editor')">{{ t('text.addEditorAddition.ShortDescription', 'Editor Addition') }} ([&amp;…&amp;])</button>
            <button @click="$emit('execute-command', 'format.philology.minor')">{{ t('text.addMinorAddition.ShortDescription', 'Minor Addition') }} ([(…)])</button>
            <button @click="$emit('execute-command', 'format.philology.dubious')">{{ t('text.addDubious.ShortDescription', 'Dubious') }} ([?…?])</button>
            <hr />
            <button @click="$emit('execute-command', 'format.philology.markers')">{{ t('menuHistory.philologyMarkers', 'Start/End Marker & Arrows…') }}</button>
          </div>
        </div>
        <div class="menu-submenu">
          <button>{{ t('formatMenu.wordAndGrammar.text', 'Word and Grammar') }} ▸</button>
          <div class="menu-submenu-items">
            <button @click="$emit('execute-command', 'format.word.inside')">{{ t('sign.setSignInsideWord.Name', 'Inside Word') }}</button>
            <button @click="$emit('execute-command', 'format.word.end')">{{ t('sign.setWordEnd.Name', 'Word End') }} (_)</button>
            <button @click="$emit('execute-command', 'format.word.sentence')">{{ t('sign.setSentenceEnd.Name', 'Sentence End') }} (__)</button>
            <button @click="$emit('execute-command', 'format.word.grammar')">{{ t('sign.toggleGrammar.Name', 'Toggle Grammar') }} (=)</button>
          </div>
        </div>
        <button
          @click="$emit('execute-command', 'format.fill_tab_cell')"
          :disabled="!wysiwygState.cartoucheFill || wysiwygState.cartoucheFill === 'NONE'"
        >
          {{ wysiwygState.cartoucheFill === 'ON' ? '✓ ' : (wysiwygState.cartoucheFill === 'MIXED' ? '◐ ' : '') }}{{ t('text.cartoucheFill.text', 'Fill the Tab Cell') }}
        </button>
      </div>
    </div>

    <div class="menu-group">
      <span class="menu-item">{{ t('groupMenu.text', 'Group') }}</span>
      <div class="menu-dropdown">
        <button @click="$emit('execute-command', 'group.horizontal')">{{ t('text.groupHorizontally.Name', 'Group Horizontally') }}</button>
        <button @click="$emit('execute-command', 'group.vertical')">{{ t('text.groupVertically.Name', 'Group Vertically') }}</button>
        <button @click="$emit('execute-command', 'group.center_vertically')">{{ t('text.centerGroup.Name', 'Center Vertically') }}</button>
        <button @click="$emit('execute-command', 'group.insert')">{{ t('insert.text', 'Insert') }}</button>
        <button @click="$emit('execute-command', 'group.ligature')">{{ t('text.groupAsInsertion.Name', 'Ligature') }}</button>
        <div class="menu-submenu">
          <button>{{ t('text.legacyLigaturesMenu.text', 'Legacy Ligatures') }} ▸</button>
          <div class="menu-submenu-items">
            <button @click="$emit('execute-command', 'group.ligature_elements')">{{ t('text.ligatureElements.Name', 'Ligature Elements') }} (&amp;)</button>
            <button @click="$emit('execute-command', 'group.legacy_before')">{{ t('text.ligatureGroupWithGlyph.Name', 'Group Before Sign') }} (^^^)</button>
            <button @click="$emit('execute-command', 'group.legacy_after')">{{ t('text.ligatureGlyphWithGroup.Name', 'Sign Before Group') }} (&amp;&amp;&amp;)</button>
          </div>
        </div>
        <button @click="$emit('execute-command', 'group.stack')">{{ t('text.groupAsStack.Name', 'Stack') }}</button>
        <button @click="$emit('execute-command', 'group.explode')">{{ t('text.explodeGroup.Name', 'Explode') }}</button>
        <div class="menu-submenu">
          <button>{{ t('text.zoneMenu.text', 'Zone') }} ▸</button>
          <div class="menu-submenu-items">
            <button @click="$emit('execute-command', 'group.edit_zone')" :disabled="!wysiwygState.inZone">{{ t('text.editZone.text', 'Edit Zone…') }}</button>
            <button @click="$emit('execute-command', 'group.unwrap_zone')" :disabled="!wysiwygState.inZone">{{ t('text.unwrapZone.Name', 'Unwrap Zone') }}</button>
            <button @click="$emit('execute-command', 'group.select_current_zone')" :disabled="!wysiwygState.inZone">{{ t('text.selectCurrentZone.Name', 'Select Current Zone') }}</button>
            <button @click="$emit('execute-command', 'group.move_to_parent_zone')" :disabled="!wysiwygState.inZone">{{ t('text.moveToParentZone.Name', 'Move to Parent Zone') }}</button>
          </div>
        </div>
        <button @click="$emit('execute-command', 'group.edit_group')">{{ t('text.editGroup.text', 'Edit Group…') }}</button>
        <button @click="$emit('execute-command', 'group.add_to_glossary')" :disabled="selectedItemCount === 0">{{ t('edit.addToGlossary.text', 'Add Selection to Glossary') }}</button>
      </div>
    </div>

    <div class="menu-group">
      <span class="menu-item">{{ t('chrome.menu.window', 'Window') }}</span>
      <div class="menu-dropdown">
        <button v-if="inTauri" @click="$emit('execute-command', 'window.new')">{{ t('chrome.window.new', 'New Window') }}</button>
        <button @click="$emit('execute-command', 'window.glossary')">{{ t('windows.toggleGlossaryEditor.text', 'Glossary…') }}</button>
        <button @click="$emit('execute-command', 'window.sign_info_editor')">{{ t('chrome.window.signInfoEditor', 'Sign Information Editor…') }}</button>
      </div>
    </div>

    <div class="menu-group">
      <span class="menu-item">{{ t('chrome.menu.help', 'Help') }}</span>
      <div class="menu-dropdown">
        <button @click="$emit('execute-command', 'help.documentation')">{{ t('help.documentation.text', 'JSesh Documentation') }}</button>
        <button @click="$emit('execute-command', 'help.tutorials')">{{ t('help.tutorials.text', 'Tutorials') }}</button>
        <button @click="$emit('execute-command', 'help.menu_guide')">{{ t('help.menuChanges.text', 'Where Did My Menu Go?') }}</button>
        <button @click="$emit('execute-command', 'help.about')">{{ t('chrome.help.about', 'About JSesh') }}</button>
      </div>
    </div>

    <div class="menu-spacer"></div>
    <div class="menu-doc">{{ docName }}{{ isDirty ? ' *' : '' }}</div>
  </div>
</template>

<script setup>
import { t, tNoColon } from './i18n.js'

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
  arrowOrientation: { type: String, default: 'HORIZONTAL' },
  selectedItemCount: { type: Number, default: 0 },
  lastExportFormat: { type: String, default: '' },
})

defineEmits(['execute-command', 'open-recent', 'clear-recent'])

const recentFileLabel = (path) => path.split(/[/\\]/).pop() || path
</script>
