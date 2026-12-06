<template>
  <div
    class="app"
    :class="{ 'theme-dark': appPreferences.other.theme === 'DARK' }"
    @dragover.prevent="onDragOver"
    @drop.prevent="onDrop"
    @click="closeTransientPopups"
  >
    <input ref="glyFileInput" type="file" accept=".gly,.hie,.txt,.mdc" style="display:none" @change="onGlyFileSelected" />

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
          <button @click="executeCommand('file.close')">Close</button>
          <button @click="executeCommand('file.save')">Save</button>
          <button @click="executeCommand('file.save_as')">Save As…</button>
          <button @click="executeCommand('file.export')">Export…</button>
          <button @click="executeCommand('file.export_again')">Export Again</button>
          <button @click="executeCommand('file.document_settings')">Document Settings…</button>
          <button @click="executeCommand('file.document_resources')">Document Resources…</button>
          <button @click="executeCommand('file.browse_corpus')">Text Library ▸ Browse Corpus…</button>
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
              <button @click="executeCommand('edit.copy_as.mdc')">MdC</button>
              <button @click="executeCommand('edit.copy_as.unicode')">Plain Unicode</button>
              <button @click="executeCommand('edit.copy_as.unicode17')">Unicode V17</button>
              <button @click="executeCommand('edit.copy_as.svg')">SVG</button>
              <button @click="executeCommand('edit.copy_as.png')">PNG Image</button>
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
          <button @click="executeCommand('view.toggle_wrap_lines')">{{ wrapLines ? '✓ ' : '' }}Wrap Lines</button>
        </div>
      </div>

      <div class="menu-group">
        <span class="menu-item">Insert</span>
        <div class="menu-dropdown">
          <button @click="executeCommand('insert.choose_sign')">Choose Sign from List…</button>
          <button @click="executeCommand('insert.space')">Space (..)</button>
          <button @click="executeCommand('insert.half_space')">Half Space (.)</button>
          <button @click="executeCommand('insert.line_break')">New Line (!)</button>
          <button @click="executeCommand('insert.page_break')">New Page (!!)</button>
          <button @click="executeCommand('insert.red_point')">Red Point (o)</button>
          <button @click="executeCommand('insert.black_point')">Black Point (O)</button>
          <button @click="executeCommand('insert.tab')">Tab (%tab)</button>
          <button @click="executeCommand('insert.cartouche.cartouche')">Cartouche</button>
          <button @click="executeCommand('insert.cartouche.serekh')">Serekh</button>
          <button @click="executeCommand('insert.cartouche.hwt')">Hwt</button>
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
          <button @click="executeCommand('format.paint_red')">Paint in Red</button>
          <button @click="executeCommand('format.paint_black')">Paint in Black</button>
          <button @click="executeCommand('format.shade')">Shade</button>
          <button @click="executeCommand('format.unshade')">Unshade</button>
          <button @click="executeCommand('format.shading')">Shading…</button>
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
          <button @click="executeCommand('group.ligature')">Ligature</button>
          <button @click="executeCommand('group.stack')">Stack</button>
          <button @click="executeCommand('group.explode')">Explode</button>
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
          <button @click="executeCommand('help.menu_guide')">Where Did My Menu Go?</button>
          <button @click="executeCommand('help.about')">About JSesh</button>
        </div>
      </div>

      <div class="menu-spacer"></div>
      <div class="menu-doc">{{ docName }}{{ isDirty ? ' *' : '' }}</div>
    </div>

    <!-- Compact Toolbar -->
    <div v-if="showToolbar" class="toolbar">
      <button class="tb" @click="executeCommand('file.new')" title="New (Ctrl/Cmd+N)">New</button>
      <button class="tb" @click="executeCommand('file.open')" title="Open… (Ctrl/Cmd+O)">Open</button>
      <div v-if="recentFiles.length > 0" class="tb-dropdown-wrap" @click.stop>
        <button class="tb" @click="showRecentMenu = !showRecentMenu" title="Open Recent">Recent ▾</button>
        <div v-if="showRecentMenu" class="tb-popover">
          <button
            v-for="path in recentFiles"
            :key="path"
            class="tb-popover-item"
            @click="showRecentMenu = false; openRecentFile(path)"
          >{{ recentFileLabel(path) }}</button>
          <button class="tb-popover-item muted" @click="showRecentMenu = false; clearRecentFiles()">Clear Recent</button>
        </div>
      </div>
      <button class="tb" @click="executeCommand('file.save')" title="Save (Ctrl/Cmd+S)">Save</button>
      <button class="tb" @click="executeCommand('file.export')" title="Export… (Ctrl/Cmd+Shift+B)">Export…</button>

      <span class="tb-sep"></span>
      <button class="tb" @click="executeCommand('edit.undo')" :disabled="!wysiwygState.canUndo" title="Undo (Ctrl/Cmd+Z)">Undo</button>
      <button class="tb" @click="executeCommand('edit.redo')" :disabled="!wysiwygState.canRedo" title="Redo (Ctrl/Cmd+Y)">Redo</button>

      <span class="tb-sep"></span>
      <button class="tb" @click="executeCommand('group.horizontal')" title="Group Horizontally (Ctrl/Cmd+H)">H (*)</button>
      <button class="tb" @click="executeCommand('group.vertical')" title="Group Vertically (Ctrl/Cmd+G)">V (:)</button>
      <button class="tb" @click="executeCommand('group.ligature')" title="Ligature (Ctrl/Cmd+L)">Lig (&amp;)</button>
      <button class="tb" @click="executeCommand('group.explode')" title="Explode (Ctrl/Cmd+Shift+E)">Explode</button>
      <button class="tb" @click="executeCommand('insert.cartouche.cartouche')" title="Cartouche (Ctrl/Cmd+Shift+C)">Cartouche</button>
      <button class="tb" @click="executeCommand('format.paint_red')" title="Paint Red (Ctrl/Cmd+R)">Red</button>

      <div class="tb-dropdown-wrap" @click.stop>
        <button class="tb" @click="toggleShadingPopup" title="Shading…">Shade ▾</button>
        <div v-if="showShadingPopup" class="tb-grid-popover">
          <button
            v-for="choice in shadingChoices"
            :key="choice.mask"
            class="grid-cell-btn"
            :title="choice.label"
            @click="applyShadingMask(choice.mask); showShadingPopup = false"
          >{{ choice.digits ? '#' + choice.digits : '∅' }}</button>
        </div>
      </div>

      <div class="tb-dropdown-wrap" @click.stop>
        <button class="tb" @click="toggleRotationPopup" title="Rotation…">Rotate ▾</button>
        <div v-if="showRotationPopup" class="tb-grid-popover">
          <button
            v-for="angle in rotationAngles"
            :key="angle"
            class="grid-cell-btn"
            @click="applyRotationAngle(angle); showRotationPopup = false"
          >{{ angle }}°</button>
        </div>
      </div>

      <span class="tb-sep"></span>
      <button
        v-if="appPreferences.other.arrowKeyPolicy === 'LOGICAL_SWITCHABLE'"
        class="tb"
        @click="toggleEditorArrowDirection"
        title="Switch logical arrow-key direction"
      >Arrows: {{ editorArrowDirection === 'LEFT_TO_RIGHT' ? 'LTR' : 'RTL' }}</button>

      <span class="zoom-controls">
        <button class="tb" @click="zoomOut" title="Zoom Out (Ctrl/Cmd+-)">-</button>
        <button class="tb zoom-label" @click="zoomReset" title="Actual Size (Ctrl/Cmd+0)">{{ Math.round(zoom * 100) }}%</button>
        <button class="tb" @click="zoomIn" title="Zoom In (Ctrl/Cmd+=)">+</button>
      </span>

      <span class="tb-sep"></span>
      <button class="tb" :class="{ primary: showPalette }" @click="executeCommand('view.toggle_palette')">Palette</button>
      <button class="tb" :class="{ primary: showMdcPanels }" @click="executeCommand('view.toggle_mdc_bar')">MdC/Model</button>
      <button class="tb" @click="executeCommand('edit.find_command')" title="Find Command… (Ctrl/Cmd+Shift+K)">Commands…</button>
    </div>

    <div class="workspace" :class="{ 'no-palette': !showPalette, 'no-model': !showMdcPanels }">
      <!-- Left: Sign palette -->
      <aside v-if="showPalette" class="palette-pane">
        <div class="pane-title">Hieroglyphic Palette <span style="font-weight:normal;color:#666">({{ searchCount || searchResults.length }} signs)</span></div>
        <div class="palette-search">
          <input ref="paletteSearchInput" v-model="searchPattern" type="text" placeholder="Search sign (A1, ankh...)" @input="searchSigns" @keydown.enter="searchSigns" />
          <button class="tb" @click="searchSigns">Search</button>
        </div>
        <div class="family-bar">
          <button
            v-for="cat in families"
            :key="cat[0]"
            class="family-btn"
            :class="{ active: selectedFamily === cat[0] }"
            @click="selectCategory(cat[0])"
            :title="cat[1]"
          >{{ cat[0] }}</button>
        </div>
        <div class="sign-grid">
          <button
            v-for="s in searchResults"
            :key="s.code"
            class="sign-btn"
            :title="signTooltip(s)"
            draggable="true"
            @click="insertPaletteSign(s.code)"
            @dragstart="startSignDrag($event, s.code)"
          >
            <span class="sign-glyph">{{ s.unicode || s.code }}</span>
            <span class="sign-code">{{ s.code }}</span>
          </button>
        </div>
        <div class="palette-info">
          <div class="pane-subtitle">Sign info</div>
          <div class="sign-info-row">
            <input v-model="signCode" type="text" class="sign-code-input" placeholder="A1" @keydown.enter="getSignInfo" />
            <button class="tb" @click="getSignInfo">Info</button>
            <button class="tb primary" @click="insertPaletteSign(signCode)">Insert</button>
          </div>
          <pre class="sign-info">{{ signResult }}</pre>
        </div>
      </aside>

      <!-- Center: primary WYSIWYG editor + optional Rust/MdC panes -->
      <section class="editor-pane">
        <div class="pane-title pane-title-row">
          <span>{{ docName }}{{ isDirty ? ' *' : '' }} — Hieroglyphic Editor</span>
          <span class="editor-meta">
            <span>Caret: {{ wysiwygState.caret }}/{{ wysiwygState.length }}</span>
            <span v-if="wysiwygState.selection > 0"> · Selected: {{ wysiwygState.selection }}</span>
            <span v-if="wysiwygState.code"> · Typing: <code>{{ wysiwygState.code }}</code></span>
          </span>
        </div>

        <!-- Inline Find bar -->
        <div v-if="showFindBar" class="find-bar">
          <label>Find MdC:</label>
          <input
            ref="findBarInput"
            v-model="findQuery"
            type="text"
            placeholder="Search in document (e.g. Htp, A1*B1)"
            @keydown.enter.prevent="findInDocument(false)"
            @keydown.esc.prevent="showFindBar = false"
          />
          <button class="tb" @click="findInDocument(false)">Find Next</button>
          <button class="tb" @click="executeCommand('edit.find_in_folder')">In Folder…</button>
          <button class="tb" @click="showFindBar = false">Close</button>
        </div>

        <div class="wysiwyg-stage" @contextmenu.prevent="openContextMenu($event)">
          <jsesh-editor
            ref="wysiwygEditor"
            class="jsesh-editor-primary"
            :cadrat-height="Math.round((appPreferences.export.quadratHeightWysiwyg || 12) * 3 * zoom)"
            :show-kerning-marks="showKerningMarks"
            :show-tabs="showTabs"
            :wrap-lines="wrapLines"
            @jsesh-change="onWysiwygChange"
          ></jsesh-editor>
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
      <button @click="runContextCommand('format.reverse_sign')">Reverse Sign</button>
      <button @click="runContextCommand('format.rotation')">Rotation…</button>
      <button @click="runContextCommand('format.shading')">Shading…</button>
      <button @click="runContextCommand('format.paint_red')">Paint in Red / Black</button>
      <button @click="runContextCommand('insert.choose_sign')">Choose Sign from List…</button>
      <hr />
      <button @click="runContextCommand('group.horizontal')">Group Horizontally</button>
      <button @click="runContextCommand('group.vertical')">Group Vertically</button>
      <button @click="runContextCommand('group.ligature')">Ligature</button>
      <button @click="runContextCommand('group.explode')">Explode</button>
      <hr />
      <button @click="runContextCommand('edit.cut')">Cut</button>
      <button @click="runContextCommand('edit.copy')">Copy</button>
      <button @click="runContextCommand('edit.copy_as.unicode17')">Copy as Unicode V17</button>
      <button @click="runContextCommand('edit.copy_as.svg')">Copy as SVG</button>
      <button @click="runContextCommand('edit.copy_as.png')">Copy as PNG</button>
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
            <select v-model="preferencesDraft.export.graphicFormat">
              <option value="DEFAULT">Platform default</option>
              <option value="MACPICT">Mac PICT</option>
              <option value="WMF">WMF</option>
              <option value="EMF">EMF</option>
            </select>
          </label>
          <label class="preferences-check"><input v-model="preferencesDraft.export.respectTextLayout" type="checkbox" /> Respect text layout</label>
          <div class="preferences-grid">
            <label>Small quadrat height (pt)<input v-model.number="preferencesDraft.export.quadratHeightSmall" type="number" min="1" step="1" /></label>
            <label>Large quadrat height (pt)<input v-model.number="preferencesDraft.export.quadratHeightLarge" type="number" min="1" step="1" /></label>
            <label>File export height (pt)<input v-model.number="preferencesDraft.export.quadratHeightFile" type="number" min="1" step="1" /></label>
            <label>WYSIWYG height (pt)<input v-model.number="preferencesDraft.export.quadratHeightWysiwyg" type="number" min="1" step="1" /></label>
          </div>
        </div>

        <div v-else-if="preferencesTab === 'clipboard'" class="preferences-content">
          <h3>Clipboard formats</h3>
          <p class="preferences-note">Choose default plain-text format for Copy and Export.</p>
          <label class="preferences-check"><input v-model="preferencesDraft.clipboard.rtf" type="checkbox" /> RTF</label>
          <label class="preferences-check"><input v-model="preferencesDraft.clipboard.pdf" type="checkbox" /> PDF</label>
          <label class="preferences-check"><input v-model="preferencesDraft.clipboard.emf" type="checkbox" /> EMF</label>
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
      @remove-embedded-sign="removeEmbeddedSign"
      @number-sign-ids="numberSignIds"
      @strip-sign-ids="stripSignIds"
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

    <!-- Status bar -->
    <div class="statusbar">
      <span>{{ parseResult || 'Ready' }}</span>
      <span class="status-right">MDC: {{ wysiwygState.mdc || mdcInput }}</span>
    </div>
  </div>
</template>

<script setup>
import { nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { getVersion } from '@tauri-apps/api/app'
import { listen } from '@tauri-apps/api/event'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { LogicalArrowKeyPolicy, VisualArrowKeyPolicy } from '@jsesh/editor'
import {
  Cadrat,
  Cartouche,
  DEFAULT_DOCUMENT_PREFERENCES,
  HBox,
  Hieroglyph,
  HieroglyphicText,
  Ligature,
  Philology,
  Stack,
  SubCadrat,
  documentPreferencesFromMap,
  documentPreferencesToMap,
  embeddedSignsFromMap,
  parseMdc,
  stripJSeshHeader,
  toMdc,
  writeJSeshHeader,
} from '@jsesh/core'
import SignInfoEditor from './SignInfoEditor.vue'
import CommandFinderDialog from './CommandFinderDialog.vue'
import ExportDialog from './ExportDialog.vue'
import DocumentSettingsDialog from './DocumentSettingsDialog.vue'
import DocumentResourcesDialog from './DocumentResourcesDialog.vue'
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
const libraryDialogMode = ref('')

const showToolbar = ref(true)
const showPalette = ref(true)
const showMdcPanels = ref(false)
const showKerningMarks = ref(false)
const showTabs = ref(false)
const wrapLines = ref(true)

const showRecentMenu = ref(false)
const showShadingPopup = ref(false)
const showRotationPopup = ref(false)
const shadingChoices = SHADING_GRID_CHOICES
const rotationAngles = ROTATION_ANGLES

const showFindBar = ref(false)
const findQuery = ref('')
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
  caret: 0,
  length: 0,
  selection: 0,
  selectionStart: 0,
  selectionEnd: 0,
  error: undefined,
  canUndo: false,
  canRedo: false,
})
const selectedItemCount = ref(0)
const editorArrowDirection = ref('LEFT_TO_RIGHT')

const recentFiles = ref(loadRecentFiles())
const currentDirectory = ref(loadWorkingDirectory())
const currentFilePath = ref('')
const docName = ref('untitled')
const isDirty = ref(false)

const documentHeader = ref('')
const mdcInput = ref('A1 A2 G17')
const currentDocument = ref(null)
const signCode = ref('A1')
const parseResult = ref('')
const signResult = ref('')
const jsonOutput = ref('')
const svgOutput = ref('')
const isRendering = ref(false)
const zoom = ref(1.0)
const glyFileInput = ref(null)
const paletteSearchInput = ref(null)

const searchPattern = ref('')
const searchCount = ref(0)
const searchResults = ref([])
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
let unlistenWindowClose = null
let unlistenMenuCommand = null

const fullDocumentMdc = () => documentHeader.value + (wysiwygState.value.mdc || '')

const zoomIn = () => { zoom.value = Math.min(5, +(zoom.value + 0.1).toFixed(2)) }
const zoomOut = () => { zoom.value = Math.max(0.2, +(zoom.value - 0.1).toFixed(2)) }
const zoomReset = () => { zoom.value = 1.0 }

const closeTransientPopups = () => {
  showRecentMenu.value = false
  showShadingPopup.value = false
  showRotationPopup.value = false
  contextMenu.value.visible = false
}

const toggleShadingPopup = () => {
  const next = !showShadingPopup.value
  closeTransientPopups()
  showShadingPopup.value = next
}

const toggleRotationPopup = () => {
  const next = !showRotationPopup.value
  closeTransientPopups()
  showRotationPopup.value = next
}

const openContextMenu = (event) => {
  closeTransientPopups()
  const maxX = Math.max(8, window.innerWidth - 220)
  const maxY = Math.max(8, window.innerHeight - 360)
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

const onWysiwygChange = (event) => {
  const detail = event?.detail
  if (!detail) return
  const prevMdc = wysiwygState.value.mdc
  wysiwygState.value = { ...detail }
  selectedItemCount.value = detail.selection
  if (detail.mdc !== prevMdc) {
    mdcInput.value = documentHeader.value + detail.mdc
    if (!suppressNextDirty) isDirty.value = true
  }
  if (detail.error) {
    parseResult.value = detail.error
  }
}

const setEditorBodyMdc = (body, { undoable = false, dirty = false } = {}) => {
  const editor = wysiwygEditor.value
  suppressNextDirty = true
  try {
    if (editor?.session) {
      const ok = editor.session.setMdc(body, { undoable })
      if (!ok) {
        editor.session.setMdc('', { undoable })
        parseResult.value = 'Warning: some MdC constructs could not be opened in WYSIWYG mode'
      }
      wysiwygState.value = { ...editor.state }
      selectedItemCount.value = editor.state.selection
    }
    mdcInput.value = documentHeader.value + (editor?.state?.mdc ?? body)
    isDirty.value = dirty
  } finally {
    suppressNextDirty = false
  }
}

const applyHeaderOptionsToEditor = (rawHeaderOrDoc) => {
  const editor = wysiwygEditor.value
  if (!editor?.session) return
  try {
    const { properties } = stripJSeshHeader(rawHeaderOrDoc || '')
    const prefs = documentPreferencesFromMap(properties)
    editor.session.setOptions({
      textDirection: prefs.settings.textDirection,
      textOrientation: prefs.settings.textOrientation,
    })
  } catch {
    editor.session.setOptions({
      textDirection: 'LEFT_TO_RIGHT',
      textOrientation: 'HORIZONTAL',
    })
  }
}

const isCurrentDocRtl = () => wysiwygEditor.value?.session?.isRightToLeft ?? false

const markDocumentDirty = () => {
  isDirty.value = true
}

const confirmDiscardChanges = () => {
  return !isDirty.value || window.confirm('Discard unsaved changes to this document?')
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
    unlistenWindowClose = await getCurrentWindow().onCloseRequested(event => {
      if (!confirmDiscardChanges()) event.preventDefault()
    })
  } catch (error) {
    console.error('Unable to install unsaved-changes close guard:', error)
  }
}

// ============================================================
// Glossary
// ============================================================

const normalizeGlossaryKey = key => key.replaceAll('-', '').toLowerCase()

const configureGlossaryPossibilities = () => {
  const session = wysiwygEditor.value?.session
  if (!session) return
  session.possibilities = code => glossaryEntries.value
    .filter(entry => normalizeGlossaryKey(entry.key) === normalizeGlossaryKey(code))
    .map(entry => entry.mdc)
}

const loadGlossary = async () => {
  if (!isTauri()) return
  try {
    const entries = await invoke('get_glossary_entries')
    if (!Array.isArray(entries)) throw new Error('Glossary response must be an array')
    glossaryEntries.value = entries
    glossaryError.value = ''
    configureGlossaryPossibilities()
  } catch (error) {
    console.error('Unable to load glossary:', error)
    glossaryError.value = 'The glossary could not be loaded: ' + (error.message || error)
  }
}

const selectedMdc = () => {
  const editor = wysiwygEditor.value
  if (!editor || editor.state.selection === 0) return ''
  const { selectionStart, selectionEnd } = editor.state
  const items = editor.session.text.topItems
    .slice(selectionStart, selectionEnd)
    .map(item => item.deepCopy())
  const text = new HieroglyphicText(items)
  const strip = element => {
    if (element instanceof Hieroglyph) element.modifiers.unsetInteger('sid')
    for (const child of element.children) strip(child)
  }
  for (const item of text.topItems) strip(item)
  return toMdc(text)
}

const openGlossaryEditor = () => {
  glossaryDraftKey.value = ''
  glossaryDraftMdc.value = ''
  glossaryError.value = ''
  showGlossaryEditor.value = true
  loadGlossary()
}

const prepareToAddGlossaryEntry = () => {
  try {
    const mdc = selectedMdc()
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
    configureGlossaryPossibilities()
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
    configureGlossaryPossibilities()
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

const applyEditorArrowPolicy = () => {
  const session = wysiwygEditor.value?.session
  if (!session) return
  const { arrowKeyPolicy } = appPreferences.value.other
  session.arrowPolicy = arrowKeyPolicy === 'VISUAL'
    ? new VisualArrowKeyPolicy()
    : new LogicalArrowKeyPolicy(editorArrowDirection.value === 'RIGHT_TO_LEFT' ? 'rtl' : 'ltr')
}

const toggleEditorArrowDirection = () => {
  if (appPreferences.value.other.arrowKeyPolicy !== 'LOGICAL_SWITCHABLE') return
  editorArrowDirection.value = editorArrowDirection.value === 'LEFT_TO_RIGHT' ? 'RIGHT_TO_LEFT' : 'LEFT_TO_RIGHT'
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

// ============================================================
// WYSIWYG Editing Helpers (Single-Source Session Mutations)
// ============================================================

const getTargetSliceRange = () => {
  const editor = wysiwygEditor.value
  if (!editor?.session) return null
  const st = editor.state
  if (st.selection > 0) return [st.selectionStart, st.selectionEnd]
  if (st.caret > 0) return [st.caret - 1, st.caret]
  return null
}

const walkElements = (root, visitor) => {
  visitor(root)
  for (const child of root.children || []) walkElements(child, visitor)
}

const mutateTargetItems = (mutator, statusLabel) => {
  const editor = wysiwygEditor.value
  if (!editor?.session) return false
  const range = getTargetSliceRange()
  if (!range) {
    parseResult.value = 'Select a sign or place the cursor after one'
    return false
  }
  const [start, end] = range
  const items = editor.session.text.topItems.slice(start, end).map(item => item.deepCopy())
  const changed = mutator(items)
  if (changed === false) return false
  const updatedMdc = toMdc(new HieroglyphicText(items))
  const hadSelection = editor.state.selection > 0
  if (!hadSelection) {
    editor.session.moveCaret(start, false)
    editor.session.moveCaret(end, true)
  }
  editor.session.insertMdc(updatedMdc)
  editor.focus()
  if (statusLabel) parseResult.value = statusLabel
  return true
}

const insertPaletteSign = (code) => {
  const clean = (code || '').trim()
  if (!clean) return
  signCode.value = clean
  const editor = wysiwygEditor.value
  if (editor?.session) {
    editor.session.insertSign(clean)
    editor.focus()
    parseResult.value = 'Inserted ' + clean
  }
}

const insertMdcIntoEditor = (mdc, statusLabel) => {
  const editor = wysiwygEditor.value
  if (!editor?.session) return
  editor.session.insertMdc(mdc)
  editor.focus()
  if (statusLabel) parseResult.value = statusLabel
}

const applyShadingMask = (mask) => {
  mutateTargetItems((items) => {
    for (const item of items) {
      if (item instanceof Cadrat) {
        item.setShading(mask)
      } else {
        walkElements(item, (el) => {
          if (el instanceof Cadrat) el.setShading(mask)
        })
      }
      if (mask === 0) item.state.isShaded = false
    }
    return true
  }, mask === 0 ? 'Shading cleared' : `Applied shading #${mask}`)
}

const applyRotationAngle = (angle) => {
  const normalized = ((Math.round(Number(angle)) % 360) + 360) % 360
  mutateTargetItems((items) => {
    let any = false
    for (const item of items) {
      walkElements(item, (el) => {
        if (el instanceof Hieroglyph) {
          el.modifiers.setAngle(normalized)
          any = true
        }
      })
    }
    if (!any) parseResult.value = 'No hieroglyph in target range'
    return any
  }, `Rotated ${normalized}°`)
}

const applyReverseSign = () => {
  mutateTargetItems((items) => {
    const signs = []
    for (const item of items) {
      walkElements(item, (el) => {
        if (el instanceof Hieroglyph) signs.push(el)
      })
    }
    if (!signs.length) {
      parseResult.value = 'No hieroglyph in target range'
      return false
    }
    const targetReversed = !signs[0].isReversed
    for (const s of signs) s.modifiers.setReversed(targetReversed)
    return true
  }, 'Toggled sign orientation')
}

const applySignSize = (percent) => {
  mutateTargetItems((items) => {
    let any = false
    for (const item of items) {
      walkElements(item, (el) => {
        if (el instanceof Hieroglyph) {
          el.modifiers.setScale(percent)
          any = true
        }
      })
    }
    return any
  }, `Sign size ${percent}%`)
}

const paintSelectionColor = (red) => {
  mutateTargetItems((items) => {
    for (const item of items) item.state.isRed = red
    return true
  }, red ? 'Painted in red' : 'Painted in black')
}

const setWordEnding = (ending) => {
  mutateTargetItems((items) => {
    const signs = []
    for (const item of items) {
      walkElements(item, (el) => {
        if (el instanceof Hieroglyph) signs.push(el)
      })
    }
    if (!signs.length) return false
    const last = signs[signs.length - 1]
    last.setEndingCode(ending)
    return true
  }, `Word ending: ${ending}`)
}

const toggleGrammar = () => {
  mutateTargetItems((items) => {
    const signs = []
    for (const item of items) {
      walkElements(item, (el) => {
        if (el instanceof Hieroglyph) signs.push(el)
      })
    }
    if (!signs.length) return false
    const next = !signs[0].grammar
    for (const s of signs) s.setGrammar(next)
    return true
  }, 'Toggled grammar')
}

const toggleFillTabCell = () => {
  mutateTargetItems((items) => {
    let any = false
    for (const item of items) {
      if (item instanceof Cadrat) {
        const cart = item.loneCartouche()
        if (cart) {
          cart.fill = !cart.fill
          any = true
        }
      }
    }
    if (!any) parseResult.value = 'Place the cursor after or select a cartouche'
    return any
  }, 'Toggled cartouche cell fill')
}

const wrapSelectionInCartouche = (typeCode) => {
  const editor = wysiwygEditor.value
  if (!editor?.session) return
  const range = getTargetSliceRange()
  if (!range) {
    const open = typeCode ? `<${typeCode}-` : '<-'
    insertMdcIntoEditor(`${open}A1->`, 'Inserted cartouche')
    return
  }
  const [start, end] = range
  const items = editor.session.text.topItems.slice(start, end).map(item => item.deepCopy())
  const inner = toMdc(new HieroglyphicText(items)).replace(/-+$/, '').trim()
  const open = typeCode ? `<${typeCode}-` : '<-'
  if (editor.state.selection === 0) {
    editor.session.moveCaret(start, false)
    editor.session.moveCaret(end, true)
  }
  editor.session.insertMdc(`${open}${inner}->`)
  editor.focus()
  parseResult.value = 'Wrapped in enclosure'
}

const wrapSelectionInPhilology = (kind) => {
  const editor = wysiwygEditor.value
  if (!editor?.session) return
  const pairs = {
    erased: ['[[', ']]'],
    superfluous: ['[{', '}]'],
    readable: ['["', '"]'],
    scribe: ["['", "']"],
    editor: ['[&', '&]'],
    minor: ['[(', ')]'],
    dubious: ['[?', '?]'],
  }
  const pair = pairs[kind]
  if (!pair) return
  const range = getTargetSliceRange()
  if (!range) {
    insertMdcIntoEditor(`${pair[0]}-..-${pair[1]}`, `Inserted ${kind} markup`)
    return
  }
  const [start, end] = range
  const items = editor.session.text.topItems.slice(start, end).map(item => item.deepCopy())
  const inner = toMdc(new HieroglyphicText(items)).replace(/-+$/, '').trim() || '..'
  if (editor.state.selection === 0) {
    editor.session.moveCaret(start, false)
    editor.session.moveCaret(end, true)
  }
  editor.session.insertMdc(`${pair[0]}-${inner}-${pair[1]}`)
  editor.focus()
  parseResult.value = `Applied philology (${pair[0]}…${pair[1]})`
}

const explodeTargetGroup = () => {
  const editor = wysiwygEditor.value
  if (!editor?.session) return
  const range = getTargetSliceRange()
  if (!range) {
    parseResult.value = 'Select or place cursor after a group to explode'
    return
  }
  const [start, end] = range
  const outItems = []
  const pushElementAsCadrat = (el) => {
    const cadrat = new Cadrat([new HBox([el.deepCopy()])])
    outItems.push(cadrat)
  }
  for (const raw of editor.session.text.topItems.slice(start, end)) {
    const item = raw.deepCopy()
    if (!(item instanceof Cadrat)) {
      outItems.push(item)
      continue
    }
    const lone = item.loneCartouche()
    if (lone) {
      for (const inner of lone.basicItemList.children) outItems.push(inner.deepCopy())
      continue
    }
    const firstBox = item.numberOfHBoxes === 1 ? item.getHBox(0) : null
    const firstElem = firstBox && firstBox.numberOfChildren === 1 ? firstBox.getElementAt(0) : null
    if (firstElem instanceof Stack) {
      for (const b of firstElem.first.basicItemList.children) outItems.push(b.deepCopy())
      for (const b of firstElem.second.basicItemList.children) outItems.push(b.deepCopy())
      continue
    }
    if (firstElem instanceof SubCadrat || firstElem instanceof Philology) {
      for (const b of firstElem.basicItemList.children) outItems.push(b.deepCopy())
      continue
    }
    for (const box of item.hBoxes) {
      for (const el of box.elements) {
        if (el instanceof Ligature) {
          for (const h of el.hieroglyphs) pushElementAsCadrat(h)
        } else if (el instanceof SubCadrat || el instanceof Philology) {
          for (const b of el.basicItemList.children) outItems.push(b.deepCopy())
        } else {
          pushElementAsCadrat(el)
        }
      }
    }
  }
  if (outItems.length === 0) {
    parseResult.value = 'Nothing to explode in selection'
    return
  }
  const nextMdc = toMdc(new HieroglyphicText(outItems))
  if (editor.state.selection === 0) {
    editor.session.moveCaret(start, false)
    editor.session.moveCaret(end, true)
  }
  editor.session.insertMdc(nextMdc)
  editor.focus()
  parseResult.value = 'Exploded group'
}

const stackTargetGroup = () => {
  const editor = wysiwygEditor.value
  if (!editor?.session) return
  const st = editor.state
  const [start, end] = st.selection >= 2
    ? [st.selectionStart, st.selectionEnd]
    : st.caret >= 2
      ? [st.caret - 2, st.caret]
      : [0, 0]
  if (end - start < 2) {
    parseResult.value = 'Select or place cursor after two quadrats to stack'
    return
  }
  const items = editor.session.text.topItems.slice(start, end).map(i => i.deepCopy())
  const firstMdc = toMdc(new HieroglyphicText([items[0]])).replace(/-+$/, '').trim()
  const secondMdc = toMdc(new HieroglyphicText(items.slice(1))).replace(/-+$/, '').trim()
  if (st.selection === 0) {
    editor.session.moveCaret(start, false)
    editor.session.moveCaret(end, true)
  }
  editor.session.insertMdc(`%stack(${firstMdc},${secondMdc})`)
  editor.focus()
  parseResult.value = 'Stacked quadrats'
}

const editTargetGroupMdc = () => {
  const editor = wysiwygEditor.value
  if (!editor?.session) return
  const range = getTargetSliceRange()
  if (!range) {
    parseResult.value = 'Select a group or place cursor after one to edit'
    return
  }
  const [start, end] = range
  const items = editor.session.text.topItems.slice(start, end).map(i => i.deepCopy())
  const current = toMdc(new HieroglyphicText(items)).replace(/-+$/, '').trim()
  const edited = window.prompt('Edit MdC for group:', current)
  if (edited === null || !edited.trim()) return
  try {
    parseMdc(edited)
  } catch (error) {
    parseResult.value = 'Invalid MdC: ' + (error.message || error)
    return
  }
  if (editor.state.selection === 0) {
    editor.session.moveCaret(start, false)
    editor.session.moveCaret(end, true)
  }
  editor.session.insertMdc(edited)
  editor.focus()
  parseResult.value = 'Updated group MdC'
}

const numberSignIds = () => {
  const editor = wysiwygEditor.value
  if (!editor?.session) return
  const copy = editor.session.text.deepCopy()
  let nextId = 1
  walkElements(copy, (el) => {
    if (el instanceof Hieroglyph) el.modifiers.setInteger('sid', nextId++)
  })
  editor.session.setText(copy, { undoable: true })
  parseResult.value = `Numbered ${nextId - 1} signs`
}

const stripSignIds = () => {
  const editor = wysiwygEditor.value
  if (!editor?.session) return
  const copy = editor.session.text.deepCopy()
  let removed = 0
  walkElements(copy, (el) => {
    if (el instanceof Hieroglyph && el.modifiers.hasInteger('sid')) {
      el.modifiers.unsetInteger('sid')
      removed++
    }
  })
  editor.session.setText(copy, { undoable: true })
  parseResult.value = `Removed sign IDs from ${removed} signs`
}

// ============================================================
// Clipboard & Find
// ============================================================

const getCopySourceMdc = () => {
  if (selectedItemCount.value > 0) return selectedMdc()
  return wysiwygState.value.mdc || ''
}

const copyAsFormat = async (format) => {
  const source = getCopySourceMdc()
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
    if (format === 'svg') {
      const svg = isTauri()
        ? await invoke('render_mdc_to_svg', {
            mdc: source,
            cadratHeight: appPreferences.value.export.quadratHeightFile || 36,
          })
        : await renderMdcToSvg(source, 45)
      await navigator.clipboard.writeText(svg)
      parseResult.value = 'Copied SVG'
      return
    }
    if (format === 'png') {
      const svg = await renderMdcToSvg(source, (appPreferences.value.export.quadratHeightFile || 24) * 2)
      const blob = await rasterizeSvg(svg, 'png', true)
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

const pasteFromClipboard = async () => {
  try {
    const raw = await navigator.clipboard.readText()
    if (!raw || !raw.trim()) {
      parseResult.value = 'Clipboard is empty'
      return
    }
    const { body } = stripJSeshHeader(raw)
    insertMdcIntoEditor(body || raw, 'Pasted MdC')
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

const findInDocument = (continueFromLast = true) => {
  const needle = (findQuery.value || '').trim().toLowerCase()
  const editor = wysiwygEditor.value
  if (!needle || !editor?.session) return
  const items = editor.session.text.topItems
  if (items.length === 0) {
    parseResult.value = 'Document is empty'
    return
  }
  const itemMdcs = items.map(it => toMdc(new HieroglyphicText([it.deepCopy()])).toLowerCase())
  const startIdx = continueFromLast && lastFoundIndex.value >= 0
    ? (lastFoundIndex.value + 1) % items.length
    : 0
  for (let offset = 0; offset < items.length; offset++) {
    const idx = (startIdx + offset) % items.length
    // Try single item or up to 8-item span so multi-quadrat queries match.
    let combined = ''
    for (let span = 1; span <= Math.min(8, items.length - idx); span++) {
      combined += (span > 1 ? '-' : '') + itemMdcs[idx + span - 1].replace(/-+$/, '')
      if (combined.includes(needle)) {
        lastFoundIndex.value = idx
        editor.session.moveCaret(idx, false)
        editor.session.moveCaret(idx + span, true)
        editor.focus()
        parseResult.value = `Found "${findQuery.value}" at quadrat ${idx + 1}`
        return
      }
    }
  }
  lastFoundIndex.value = -1
  parseResult.value = `Not found: "${findQuery.value}"`
}

// ============================================================
// Undo / Redo (Single Source)
// ============================================================

const undo = () => {
  const editor = wysiwygEditor.value
  if (!editor?.session?.state?.canUndo) {
    parseResult.value = 'Nothing to undo'
    return
  }
  editor.undo()
  editor.focus()
  parseResult.value = 'Undone'
}

const redo = () => {
  const editor = wysiwygEditor.value
  if (!editor?.session?.state?.canRedo) {
    parseResult.value = 'Nothing to redo'
    return
  }
  editor.redo()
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
  if (!confirmDiscardChanges()) return false
  const { body } = stripJSeshHeader(rawText || '')
  const headerLen = (rawText || '').length - body.length
  documentHeader.value = headerLen > 0 ? (rawText || '').slice(0, headerLen) : ''
  docName.value = (name || 'document').replace(/\.[^.]+$/, '')
  currentFilePath.value = path
  lastFoundIndex.value = -1

  applyHeaderOptionsToEditor(documentHeader.value)
  setEditorBodyMdc(body, { undoable: false, dirty: false })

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

const onDragOver = () => {}

const onDrop = async (event) => {
  if (event.dataTransfer?.getData('application/x-jsesh-sign-code')) return
  const file = event.dataTransfer?.files?.[0]
  if (!file) return
  try {
    const buffer = await file.arrayBuffer()
    await openMdcText(decodeTextFile(buffer), file.name)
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

const newDocument = async () => {
  if (!confirmDiscardChanges()) return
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
  applyHeaderOptionsToEditor(documentHeader.value)
  setEditorBodyMdc('', { undoable: false, dirty: false })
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
    ? selectedMdc()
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
      if (opts.format === 'svg' && opts.background) {
        const svg = await invoke('render_mdc_to_svg', {
          mdc: source,
          scale: opts.scale,
          cadratHeight: opts.cadratHeight,
          background: true,
        })
        const { writeTextFile } = await import('@tauri-apps/plugin-fs')
        await writeTextFile(targetPath, svg)
      } else if (opts.format === 'png' && opts.transparent) {
        const b64 = await invoke('export_to_png_base64', {
          mdc: source,
          scale: opts.scale,
          cadratHeight: opts.cadratHeight,
          background: 'transparent',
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
        })
      }
    } else if (opts.format === 'svg') {
      const svg = await renderMdcToSvg(source, Math.round((opts.cadratHeight || 18) * (opts.scale || 1)))
      const a = document.createElement('a')
      a.href = URL.createObjectURL(new Blob([svg], { type: 'image/svg+xml;charset=utf-8' }))
      a.download = `${docName.value || 'document'}.svg`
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
      throw new Error('PDF and RTF export require the desktop app.')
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

const copyUnicodeFromExport = async (opts) => {
  const source = opts.selectionOnly && selectedItemCount.value > 0
    ? selectedMdc()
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
      const mapped = documentPreferencesToMap(DEFAULT_DOCUMENT_PREFERENCES)
      mapped.JSesh_layout = prefs.settings.layout === 'Vertical' ? 'columns' : 'lines'
      mapped.JSesh_dir = prefs.settings.dir === 'RightToLeft' ? 'rl' : 'lr'
      updatedFull = writeJSeshHeader(mapped) + (wysiwygState.value.mdc || '')
    }
    const { body } = stripJSeshHeader(updatedFull)
    documentHeader.value = updatedFull.slice(0, updatedFull.length - body.length)
    mdcInput.value = updatedFull
    isDirty.value = true
    wysiwygEditor.value?.session?.setOptions({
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
      const { properties } = stripJSeshHeader(fullDocumentMdc())
      documentEmbeddedSigns.value = embeddedSignsFromMap(properties)
    }
    showDocumentResources.value = true
  } catch (error) {
    parseResult.value = 'Unable to read document resources: ' + (error.message || error)
  }
}

const removeEmbeddedSign = async (code) => {
  try {
    const updatedFull = await invoke('remove_embedded_sign_command', {
      mdc: fullDocumentMdc(),
      code,
    })
    const { body } = stripJSeshHeader(updatedFull)
    documentHeader.value = updatedFull.slice(0, updatedFull.length - body.length)
    mdcInput.value = updatedFull
    isDirty.value = true
    documentEmbeddedSigns.value = await invoke('list_embedded_signs_command', { mdc: fullDocumentMdc() })
    parseResult.value = `Removed embedded sign ${code}`
  } catch (error) {
    parseResult.value = 'Unable to remove embedded sign: ' + (error.message || error)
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

const searchMdcInFolder = async ({ folder, query }) => {
  if (!isTauri()) return
  if (!folder?.trim() || !query?.trim()) return
  isSearchingFolder.value = true
  try {
    folderSearchHits.value = await invoke('search_mdc_in_folder_command', {
      folder: folder.trim(),
      query: query.trim(),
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

const applyMdcInputToEditor = () => {
  const raw = mdcInput.value || ''
  const { body } = stripJSeshHeader(raw)
  const headerLen = raw.length - body.length
  documentHeader.value = headerLen > 0 ? raw.slice(0, headerLen) : ''
  applyHeaderOptionsToEditor(documentHeader.value)
  setEditorBodyMdc(body, { undoable: true, dirty: true })
  parseResult.value = 'Applied MdC to editor'
}

const parseMDC = async () => {
  const source = stripJSeshHeader(mdcInput.value || fullDocumentMdc()).body.trim()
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

let jseshGlyphs = null
let renderToSvgFn = null

async function getJSeshRenderer() {
  if (!renderToSvgFn) {
    const core = await import('@jsesh/core')
    renderToSvgFn = core.renderToSvg
  }
  if (!jseshGlyphs) {
    const glyphs = await import('@jsesh/glyphs')
    const candidates = [
      new URL('glyphs-data/', window.location.origin + import.meta.env.BASE_URL).href,
    ]
    try {
      const indexUrl = new URL('../../../jsesh-js/packages/glyphs/data/glyph-index.json', import.meta.url).href
      candidates.push(indexUrl.replace(/glyph-index\.json$/, ''))
    } catch {}
    candidates.push(undefined)
    for (const base of candidates) {
      try {
        jseshGlyphs = await glyphs.loadGlyphProvider(base)
        break
      } catch {}
    }
    if (!jseshGlyphs) throw new Error('Could not load glyph data')
  }
  return { renderToSvgFn, glyphs: jseshGlyphs }
}

const renderMdcToSvg = async (source, cadratHeight) => {
  if (isTauri()) {
    try {
      return await invoke('render_mdc_to_svg', {
        mdc: source,
        cadratHeight: cadratHeight || 45,
      })
    } catch {}
  }
  const { renderToSvgFn, glyphs } = await getJSeshRenderer()
  return await renderToSvgFn(source, { glyphs, cadratHeight })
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

const selectCategory = (cat) => {
  selectedFamily.value = cat
  searchPattern.value = ''
  const list = signsForFamily(cat)
  searchResults.value = list.slice(0, 120)
  searchCount.value = list.length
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
}

const formatSignSummary = (info) => {
  const code = typeof info.code === 'string' ? info.code : (info.code?.code || signCode.value)
  const lines = [`${code}${info.family ? ` [${info.family}]` : ''}${info.always_displayed ? ' · basic' : ''}`]
  if (Array.isArray(info.values) && info.values.length) lines.push(`Values: ${info.values.join(', ')}`)
  if (Array.isArray(info.tags) && info.tags.length) lines.push(`Tags: ${info.tags.join(', ')}`)
  if (Array.isArray(info.variants) && info.variants.length) {
    lines.push(`Variants: ${info.variants.map(v => `${v.code} (${v.type})`).join(', ')}`)
  }
  if (Array.isArray(info.contains) && info.contains.length) lines.push(`Contains: ${info.contains.join(', ')}`)
  if (lines.length === 1) return `${info.name_en} (${info.category})`
  return lines.join('\n')
}

const getSignInfo = async () => {
  try {
    const r = await invoke('get_sign_info', { code: signCode.value })
    const info = normalizeSignEntry(JSON.parse(r))
    signResult.value = formatSignSummary(info)
    jsonOutput.value = JSON.stringify(info, null, 2)
  } catch (e) {
    signResult.value = 'Error: ' + (e.message || e)
  }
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
    case 'file.close': await newDocument(); break
    case 'file.save': await saveCurrentFile(); break
    case 'file.save_as': await saveGlyFile(); break
    case 'file.export': openExportDialog(); break
    case 'file.export_again': await exportAgain(); break
    case 'file.document_settings': await openDocumentSettings(); break
    case 'file.document_resources': await openDocumentResources(); break
    case 'file.browse_corpus': await openCorpusDialog(); break
    case 'file.exit':
      if (isTauri() && confirmDiscardChanges()) {
        await getCurrentWindow().close()
      }
      break

    // Edit
    case 'edit.undo': undo(); break
    case 'edit.redo': redo(); break
    case 'edit.cut':
      if (selectedItemCount.value > 0) {
        await copyAsFormat(appPreferences.value.clipboard.textFormat || 'mdc')
        editor?.session?.delete()
        parseResult.value = 'Cut selection'
      }
      break
    case 'edit.copy': await copyAsFormat(appPreferences.value.clipboard.textFormat || 'mdc'); break
    case 'edit.copy_as.mdc': await copyAsFormat('mdc'); break
    case 'edit.copy_as.unicode': await copyAsFormat('unicode'); break
    case 'edit.copy_as.unicode17': await copyAsFormat('unicode17'); break
    case 'edit.copy_as.svg': await copyAsFormat('svg'); break
    case 'edit.copy_as.png': await copyAsFormat('png'); break
    case 'edit.paste': await pasteFromClipboard(); break
    case 'edit.delete': editor?.session?.delete(); break
    case 'edit.select_all': editor?.session?.selectAll(); editor?.focus(); break
    case 'edit.deselect_all': editor?.session?.escape(); editor?.focus(); break
    case 'edit.find': openFindBar(); break
    case 'edit.find_next':
      if (!showFindBar.value || !findQuery.value.trim()) openFindBar()
      else findInDocument(true)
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
    case 'view.toggle_wrap_lines': wrapLines.value = !wrapLines.value; break
    case 'view.arrows_visual':
      appPreferences.value.other.arrowKeyPolicy = 'VISUAL'
      applyEditorArrowPolicy()
      parseResult.value = 'Arrows: Visual direction'
      break
    case 'view.arrows_ltr':
      appPreferences.value.other.arrowKeyPolicy = 'LOGICAL_SWITCHABLE'
      editorArrowDirection.value = 'LEFT_TO_RIGHT'
      applyEditorArrowPolicy()
      parseResult.value = 'Arrows: Logical Left-to-Right'
      break
    case 'view.arrows_rtl':
      appPreferences.value.other.arrowKeyPolicy = 'LOGICAL_SWITCHABLE'
      editorArrowDirection.value = 'RIGHT_TO_LEFT'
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
    case 'insert.space': insertMdcIntoEditor('..', 'Inserted space'); break
    case 'insert.half_space': insertMdcIntoEditor('.', 'Inserted half space'); break
    case 'insert.line_break': insertMdcIntoEditor('!', 'Inserted line break'); break
    case 'insert.page_break': insertMdcIntoEditor('!!', 'Inserted page break'); break
    case 'insert.red_point': insertMdcIntoEditor('o', 'Inserted red point'); break
    case 'insert.black_point': insertMdcIntoEditor('O', 'Inserted black point'); break
    case 'insert.shading.full': insertMdcIntoEditor('//', 'Inserted full shading'); break
    case 'insert.shading.horizontal': insertMdcIntoEditor('h/', 'Inserted horizontal shading'); break
    case 'insert.shading.vertical': insertMdcIntoEditor('v/', 'Inserted vertical shading'); break
    case 'insert.shading.quarter': insertMdcIntoEditor('/', 'Inserted quarter shading'); break
    case 'insert.kerning.horizontal': insertMdcIntoEditor('%hkern', 'Inserted horizontal kerning'); break
    case 'insert.kerning.vertical': insertMdcIntoEditor('%vkern', 'Inserted vertical kerning'); break
    case 'insert.tab': editor?.insertTab(); editor?.focus(); parseResult.value = 'Inserted tab'; break
    case 'insert.tab_next': editor?.moveTabToNextStop(); editor?.focus(); break
    case 'insert.tab_prev': editor?.moveTabToPreviousStop(); editor?.focus(); break
    case 'insert.tab_align.start': editor?.setTabAlignment('START'); editor?.focus(); break
    case 'insert.tab_align.center': editor?.setTabAlignment('CENTER'); editor?.focus(); break
    case 'insert.tab_align.end': editor?.setTabAlignment('END'); editor?.focus(); break
    case 'insert.tab_align.justify': editor?.setTabAlignment('JUSTIFY'); editor?.focus(); break
    case 'insert.cartouche.cartouche': editor?.cartouche(); editor?.focus(); parseResult.value = 'Inserted cartouche'; break
    case 'insert.cartouche.serekh': wrapSelectionInCartouche('S'); break
    case 'insert.cartouche.hwt': wrapSelectionInCartouche('H'); break
    case 'insert.cartouche.castle': wrapSelectionInCartouche('F'); break
    case 'insert.cartouche.circular': wrapSelectionInCartouche('G'); break
    case 'insert.zone': {
      const content = window.prompt('Zone MdC content:', selectedMdc() || 'A1')
      if (content !== null && content.trim()) insertMdcIntoEditor(`%zone(${content.trim()})`, 'Inserted zone')
      break
    }
    case 'insert.haplography': {
      const size = window.prompt('Haplography size (% of quadrat, or "fill"):', '100')
      if (size !== null && size.trim()) insertMdcIntoEditor(`%haplography[size=${size.trim()}]`, 'Inserted haplography')
      break
    }
    case 'insert.lacuna': {
      const size = window.prompt('Lacuna size (% of quadrat, or "fill"):', '100')
      if (size !== null && size.trim()) insertMdcIntoEditor(`%lacuna[size=${size.trim()}]`, 'Inserted lacuna')
      break
    }
    case 'insert.short_text': {
      const text = window.prompt('Short alphabetic text:', '')
      if (text !== null && text.length > 0) {
        const escaped = text.replaceAll('\\', '\\\\').replaceAll('+', '\\+')
        insertMdcIntoEditor(`+l${escaped}+s`, 'Inserted short text')
      }
      break
    }

    // Format
    case 'format.reverse_sign': applyReverseSign(); break
    case 'format.rotation': {
      const angle = window.prompt('Rotation angle in degrees (0–359):', '90')
      if (angle !== null && angle.trim() !== '' && Number.isFinite(Number(angle))) applyRotationAngle(Number(angle))
      break
    }
    case 'format.paint_red': paintSelectionColor(true); break
    case 'format.paint_black': paintSelectionColor(false); break
    case 'format.shade': applyShadingMask(15); break
    case 'format.unshade': applyShadingMask(0); break
    case 'format.shading': {
      const digits = window.prompt('Shading quarters (combination of 1, 2, 3, 4; empty to clear):', '1234')
      if (digits !== null) {
        let mask = 0
        if (digits.includes('1')) mask |= 1
        if (digits.includes('2')) mask |= 2
        if (digits.includes('3')) mask |= 4
        if (digits.includes('4')) mask |= 8
        applyShadingMask(mask)
      }
      break
    }
    case 'format.word.inside': setWordEnding('NONE'); break
    case 'format.word.end': setWordEnding('WORD_END'); break
    case 'format.word.sentence': setWordEnding('SENTENCE_END'); break
    case 'format.word.grammar': toggleGrammar(); break
    case 'format.fill_tab_cell': toggleFillTabCell(); break

    // Group
    case 'group.horizontal': editor?.group('*'); editor?.focus(); parseResult.value = 'Grouped horizontally'; break
    case 'group.vertical': editor?.group(':'); editor?.focus(); parseResult.value = 'Grouped vertically'; break
    case 'group.ligature': editor?.group('&'); editor?.focus(); parseResult.value = 'Created ligature'; break
    case 'group.stack': stackTargetGroup(); break
    case 'group.explode': explodeTargetGroup(); break
    case 'group.edit_group': editTargetGroupMdc(); break
    case 'group.add_to_glossary': prepareToAddGlossaryEntry(); break

    // Window & Help
    case 'window.new':
      if (isTauri()) await invoke('open_new_window')
      break
    case 'window.glossary': openGlossaryEditor(); break
    case 'window.sign_info_editor': showSignInfoEditor.value = true; break
    case 'help.menu_guide': libraryDialogMode.value = 'menu-guide'; break
    case 'help.about': showAbout.value = true; break

    default:
      if (id.startsWith('format.size.')) {
        const size = Number(id.slice('format.size.'.length))
        if (Number.isFinite(size) && size > 0) applySignSize(size)
      } else if (id.startsWith('format.philology.')) {
        wrapSelectionInPhilology(id.slice('format.philology.'.length))
      }
      break
  }
}

// ============================================================
// Keyboard Shortcuts & Lifecycle
// ============================================================

const handleKeydown = (e) => {
  if (showSignInfoEditor.value || showCommandFinder.value || showExportDialog.value || showDocumentSettings.value || showDocumentResources.value || libraryDialogMode.value) {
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

  if (key === 'z' && !e.shiftKey) { e.preventDefault(); undo() }
  else if (key === 'y' || (key === 'z' && e.shiftKey)) { e.preventDefault(); redo() }
  else if (key === 'u' && !e.shiftKey) { e.preventDefault(); executeCommand('insert.choose_sign') }
  else if (key === 'p' && e.shiftKey) { e.preventDefault(); executeCommand('insert.half_space') }
  else if (key === 'p' && !e.shiftKey) { e.preventDefault(); executeCommand('insert.space') }
  else if (key === 't' && e.altKey) { e.preventDefault(); executeCommand('insert.tab') }
  else if (key === 'c' && e.shiftKey) { e.preventDefault(); executeCommand('insert.cartouche.cartouche') }
  else if (key === 'r' && e.shiftKey) { e.preventDefault(); executeCommand('format.paint_black') }
  else if (key === 'r' && !e.shiftKey) { e.preventDefault(); executeCommand('format.paint_red') }
  else if (key === 'h' && !e.shiftKey) { e.preventDefault(); executeCommand('group.horizontal') }
  else if (key === 'g' && e.shiftKey) { e.preventDefault(); executeCommand('group.edit_group') }
  else if (key === 'g' && !e.shiftKey) { e.preventDefault(); executeCommand('group.vertical') }
  else if (key === 'l' && !e.shiftKey) { e.preventDefault(); executeCommand('group.ligature') }
  else if (key === 'e' && e.shiftKey) { e.preventDefault(); executeCommand('group.explode') }
}

onMounted(async () => {
  window.addEventListener('keydown', handleKeydown)
  setupWindowCloseGuard()
  updateNativeWindowTitle()

  editorArrowDirection.value = appPreferences.value.other.arrowKeyDirection
  applyEditorArrowPolicy()
  configureGlossaryPossibilities()
  loadGlossary()
  loadSignPalette()

  // Seed initial demo text cleanly without marking the blank session dirty.
  setEditorBodyMdc('A1 A2 G17', { undoable: false, dirty: false })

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
  }
})

onUnmounted(() => {
  window.removeEventListener('keydown', handleKeydown)
  if (unlistenWindowClose) unlistenWindowClose()
  if (unlistenMenuCommand) unlistenMenuCommand()
})
</script>

<style>
* { box-sizing: border-box; margin: 0; padding: 0; }
body { font-family: "Segoe UI", Tahoma, Arial, sans-serif; background: #d4d0c8; color: #222; font-size: 13px; }
.app { display: flex; flex-direction: column; height: 100vh; }

/* Menu bar (web fallback) */
.menubar { display: flex; align-items: center; gap: 2px; background: #ece9d8; border-bottom: 1px solid #aca899; padding: 2px 6px; min-height: 28px; }
.menu-group { position: relative; }
.menu-item { padding: 4px 8px; cursor: default; border: 1px solid transparent; border-radius: 2px; display: inline-block; }
.menu-group:hover .menu-item { background: #dbeafe; border-color: #7da2ce; }
.menu-dropdown { display: none; position: absolute; top: 100%; left: 0; background: #f5f5f5; border: 1px solid #aca899; min-width: 210px; z-index: 50; box-shadow: 2px 2px 4px rgba(0,0,0,0.2); }
.menu-group:hover .menu-dropdown { display: block; }
.menu-dropdown button { display: block; width: 100%; text-align: left; padding: 6px 12px; border: none; background: transparent; cursor: pointer; font-size: 13px; color: inherit; }
.menu-dropdown button:hover:not(:disabled) { background: #316ac5; color: #fff; }
.menu-dropdown button:disabled { color: #999; }
.menu-submenu { position: relative; }
.menu-submenu-items { display: none; position: absolute; top: 0; left: 100%; min-width: 210px; max-height: 60vh; overflow-y: auto; background: #f5f5f5; border: 1px solid #aca899; box-shadow: 2px 2px 4px rgba(0,0,0,0.2); }
.menu-submenu:hover .menu-submenu-items { display: block; }
.menu-spacer { flex: 1; }
.menu-doc { color: #555; font-size: 12px; padding-right: 6px; }

/* Toolbar */
.toolbar { display: flex; align-items: center; gap: 4px; padding: 4px 8px; background: #f0f0f0; border-bottom: 1px solid #aca899; flex-wrap: wrap; }
.tb { padding: 4px 9px; border: 1px solid #aca899; background: #f5f4f2; cursor: pointer; border-radius: 2px; font-size: 12px; color: #222; }
.tb:hover:not(:disabled) { background: #e5f1fb; border-color: #7da2ce; }
.tb:disabled { color: #999; cursor: default; }
.tb.primary { background: #e8f0fb; border-color: #7da2ce; }
.tb-sep { width: 1px; height: 20px; background: #aca899; margin: 0 2px; }
.tb-dropdown-wrap { position: relative; display: inline-flex; }
.tb-popover {
  position: absolute;
  top: 100%;
  left: 0;
  z-index: 60;
  min-width: 200px;
  max-height: 280px;
  overflow: auto;
  background: #f8f8f8;
  border: 1px solid #aca899;
  box-shadow: 2px 4px 8px rgba(0, 0, 0, 0.22);
}
.tb-popover-item {
  display: block;
  width: 100%;
  padding: 6px 10px;
  border: none;
  background: transparent;
  text-align: left;
  cursor: pointer;
  font-size: 12px;
  color: inherit;
}
.tb-popover-item:hover { background: #316ac5; color: #fff; }
.tb-popover-item.muted { color: #666; border-top: 1px solid #ddd; }
.tb-grid-popover {
  position: absolute;
  top: 100%;
  left: 0;
  z-index: 60;
  display: grid;
  grid-template-columns: repeat(4, minmax(46px, 1fr));
  gap: 3px;
  padding: 6px;
  background: #f8f8f8;
  border: 1px solid #aca899;
  box-shadow: 2px 4px 8px rgba(0, 0, 0, 0.22);
}
.grid-cell-btn {
  padding: 5px 4px;
  border: 1px solid #ccc;
  background: #fff;
  cursor: pointer;
  font-size: 11px;
  color: #222;
}
.grid-cell-btn:hover { background: #316ac5; color: #fff; border-color: #316ac5; }
.zoom-controls { display: inline-flex; align-items: center; gap: 3px; }
.zoom-label { min-width: 48px; text-align: center; }

/* Workspace */
.workspace { display: grid; grid-template-columns: 280px 1fr 310px; gap: 6px; padding: 6px; flex: 1; min-height: 0; }
.workspace.no-palette { grid-template-columns: 1fr 310px; }
.workspace.no-model { grid-template-columns: 280px 1fr; }
.workspace.no-palette.no-model { grid-template-columns: 1fr; }

.palette-pane, .editor-pane, .model-pane { background: #f5f5f5; border: 1px solid #aca899; display: flex; flex-direction: column; min-height: 0; }
.pane-title { background: linear-gradient(#ece9d8, #d8d4c8); padding: 5px 8px; font-weight: bold; border-bottom: 1px solid #aca899; font-size: 12px; color: #333; }
.pane-title-row { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
.editor-meta { font-weight: normal; font-size: 11px; color: #555; }
.pane-subtitle { padding: 6px 8px 4px; font-weight: bold; font-size: 11px; color: #555; border-top: 1px solid #ddd; background: #efefef; }

/* Palette */
.palette-search { display: flex; gap: 4px; padding: 6px; border-bottom: 1px solid #ddd; }
.palette-search input { flex: 1; padding: 4px 6px; border: 1px solid #7f9db9; font-size: 12px; }
.family-bar { display: flex; flex-wrap: wrap; gap: 2px; padding: 6px; border-bottom: 1px solid #ddd; background: #ece9d8; }
.family-btn { width: 22px; height: 22px; padding: 0; font-size: 10px; border: 1px solid #aca899; background: #f5f4f2; cursor: pointer; }
.family-btn:hover, .family-btn.active { background: #316ac5; color: #fff; border-color: #316ac5; }
.sign-grid { display: grid; grid-template-columns: repeat(5, 1fr); gap: 3px; padding: 6px; overflow: auto; flex: 1; min-height: 160px; align-content: start; background: #fff; border-bottom: 1px solid #ddd; }
.sign-btn { display: flex; flex-direction: column; align-items: center; justify-content: center; min-height: 44px; padding: 2px; border: 1px solid #d4d0c8; background: #fff; cursor: pointer; }
.sign-btn:hover { background: #fff8dc; border-color: #c9a227; }
.sign-glyph { font-size: 22px; line-height: 1.1; min-height: 24px; color: #222; }
.sign-code { font-size: 9px; color: #666; }
.palette-info { padding-bottom: 6px; }
.sign-info-row { display: flex; gap: 4px; padding: 6px 8px; align-items: center; }
.sign-code-input { width: 80px; padding: 4px 6px; border: 1px solid #7f9db9; font-family: Consolas, monospace; }
.sign-info { margin: 0 8px; padding: 6px; background: #fff; border: 1px solid #ddd; min-height: 60px; max-height: 120px; overflow: auto; font-size: 11px; white-space: pre-wrap; }

/* Primary WYSIWYG Editor & Optional MdC Split */
.editor-pane { min-width: 0; }
.find-bar {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 5px 8px;
  background: #ece9d8;
  border-bottom: 1px solid #aca899;
  font-size: 12px;
}
.find-bar input {
  flex: 1;
  min-width: 120px;
  padding: 4px 6px;
  border: 1px solid #7f9db9;
  font-family: Consolas, monospace;
  font-size: 12px;
}
.wysiwyg-stage {
  flex: 1;
  min-height: 220px;
  padding: 8px;
  display: flex;
  flex-direction: column;
  background: #fff;
  overflow: hidden;
}
.jsesh-editor-primary {
  display: block;
  width: 100%;
  flex: 1;
  min-height: 0;
  --jsesh-editor-min-height: 100%;
  --jsesh-editor-border: 1px solid #7f9db9;
  --jsesh-editor-background: #ffffff;
}
.jsesh-editor-primary::part(surface) {
  height: 100%;
  padding: 10px;
}
.editor-split { display: grid; grid-template-columns: 1fr 1fr; gap: 0; border-top: 1px solid #aca899; height: 220px; }
.editor-block { display: flex; flex-direction: column; min-width: 0; min-height: 0; border-right: 1px solid #ddd; }
.editor-block:last-child { border-right: none; }
.editor-canvas { flex: 1; min-height: 0; overflow: auto; background: #fff; padding: 10px; }
.svg-preview { display: inline-block; min-width: 100%; }
.svg-preview :deep(svg) { max-width: 100%; height: auto; display: block; }
.empty-editor { color: #666; padding: 20px 10px; text-align: center; }
.empty-editor .muted { color: #888; font-size: 12px; }
.mdc-textarea { flex: 1; min-height: 60px; margin: 8px; padding: 6px; border: 1px solid #7f9db9; font-family: Consolas, "Courier New", monospace; font-size: 12px; resize: vertical; }
.row { display: flex; gap: 6px; padding: 0 8px 8px; align-items: center; flex-wrap: wrap; }

/* Model pane */
.model-actions { display: flex; gap: 4px; padding: 6px 8px; border-bottom: 1px solid #ddd; flex-wrap: wrap; }
.result-box { margin: 0 8px; padding: 6px; background: #fff; border: 1px solid #ddd; min-height: 48px; max-height: 90px; overflow: auto; font-size: 11px; white-space: pre-wrap; }
.json-box { margin: 0 8px 8px; padding: 6px; background: #fff; border: 1px solid #ddd; flex: 1; min-height: 120px; overflow: auto; font-size: 10px; white-space: pre-wrap; }

/* Context Menu */
.context-menu {
  position: fixed;
  z-index: 120;
  min-width: 210px;
  padding: 4px 0;
  background: #f8f8f8;
  border: 1px solid #999;
  box-shadow: 2px 6px 16px rgba(0, 0, 0, 0.28);
}
.context-menu button {
  display: block;
  width: 100%;
  padding: 6px 14px;
  border: none;
  background: transparent;
  text-align: left;
  font-size: 12px;
  cursor: pointer;
  color: #222;
}
.context-menu button:hover { background: #316ac5; color: #fff; }
.context-menu hr { border: none; border-top: 1px solid #ddd; margin: 4px 0; }

/* Dialogs */
.about-backdrop { position: fixed; inset: 0; z-index: 100; display: grid; place-items: center; padding: 20px; background: rgba(25, 28, 34, 0.48); }
.about-dialog { position: relative; width: min(520px, 100%); padding: 30px 34px 26px; border: 1px solid #aaa; border-radius: 6px; background: #f8f7f2; box-shadow: 0 12px 38px rgba(0, 0, 0, 0.3); color: #222; }
.about-brand { margin-bottom: 12px; color: #5a3a1a; font-size: 28px; font-weight: 700; letter-spacing: 0.04em; }
.about-dialog h2 { margin-bottom: 5px; font-size: 20px; }
.about-dialog p { margin-top: 12px; line-height: 1.5; }
.about-dialog .about-version { margin-top: 0; color: #666; font-size: 12px; }
.about-dialog a { display: inline-block; margin-top: 14px; color: #24599b; }
.about-close { position: absolute; top: 8px; right: 10px; width: 30px; height: 30px; border: 0; background: transparent; color: #555; cursor: pointer; font-size: 22px; }
.about-done { display: block; min-width: 90px; margin: 24px 0 0 auto; padding: 6px 16px; border: 1px solid #7da2ce; border-radius: 3px; background: #e8f0fb; cursor: pointer; }
.about-done:hover, .about-close:hover { background: #e5f1fb; }

.preferences-dialog { position: relative; display: flex; flex-direction: column; width: min(760px, 100%); max-height: min(760px, 92vh); padding: 24px; border: 1px solid #aaa; border-radius: 6px; background: #f8f7f2; box-shadow: 0 12px 38px rgba(0, 0, 0, 0.3); color: #222; }
.preferences-dialog h2 { margin: 0 34px 16px 0; font-size: 20px; }
.glossary-entry-form { display: grid; grid-template-columns: minmax(120px, 1fr) minmax(220px, 3fr) auto; align-items: end; gap: 10px; }
.glossary-entry-form label { display: flex; flex-direction: column; gap: 5px; font-size: 12px; }
.glossary-entry-form input { min-height: 30px; padding: 5px 7px; border: 1px solid #aaa; border-radius: 2px; font: inherit; }
.glossary-entry-form textarea { min-height: 58px; resize: vertical; }
.glossary-entry-list { min-height: 60px; overflow: auto; border-top: 1px solid #ccc; }
.glossary-entry { display: grid; grid-template-columns: minmax(80px, 1fr) minmax(120px, 3fr) auto; align-items: center; gap: 10px; padding: 8px 4px; border-bottom: 1px solid #ddd; }
.glossary-entry code { overflow-wrap: anywhere; }
.preferences-tabs { display: flex; gap: 4px; padding-bottom: 8px; border-bottom: 1px solid #ccc; }
.preferences-tabs button { padding: 7px 12px; border: 1px solid transparent; border-radius: 3px 3px 0 0; background: transparent; color: inherit; cursor: pointer; }
.preferences-tabs button.active { border-color: #aaa; border-bottom-color: #f8f7f2; background: #f8f7f2; font-weight: 600; }
.preferences-content { display: flex; flex-direction: column; gap: 12px; min-height: 0; padding: 16px 4px; overflow: auto; }
.preferences-content h3 { font-size: 16px; }
.preferences-content label { display: flex; flex-direction: column; gap: 5px; font-size: 12px; }
.preferences-content input:not([type="checkbox"]):not([type="radio"]), .preferences-content select { width: 100%; min-height: 30px; padding: 5px 7px; border: 1px solid #aaa; border-radius: 2px; background: #fff; color: #222; font: inherit; }
.preferences-content .preferences-check { flex-direction: row; align-items: center; gap: 8px; }
.preferences-content fieldset { display: flex; flex-direction: column; gap: 8px; padding: 10px 12px; border: 1px solid #ccc; }
.preferences-content fieldset legend { padding: 0 5px; font-size: 12px; }
.preferences-grid { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 12px; }
.preferences-path { display: flex; gap: 6px; }
.preferences-path input { min-width: 0; flex: 1; }
.preferences-note { color: #666; font-size: 12px; line-height: 1.45; }
.preferences-error { padding: 7px 9px; border: 1px solid #c33; border-radius: 3px; background: #fff0f0; color: #a00; }
.preferences-actions { display: flex; justify-content: flex-end; gap: 8px; padding-top: 12px; border-top: 1px solid #ccc; }

/* Dark theme */
.theme-dark { background: #202124; color: #e8eaed; }
.theme-dark .menubar, .theme-dark .toolbar, .theme-dark .statusbar, .theme-dark .family-bar, .theme-dark .find-bar { background: #303134; color: #e8eaed; border-color: #555; }
.theme-dark .menu-doc, .theme-dark .editor-meta { color: #c4c7c5; }
.theme-dark .menu-dropdown, .theme-dark .menu-submenu-items, .theme-dark .tb, .theme-dark .family-btn, .theme-dark .tb-popover, .theme-dark .tb-grid-popover, .theme-dark .context-menu { background: #3c4043; border-color: #666; color: #e8eaed; }
.theme-dark .grid-cell-btn, .theme-dark .context-menu button, .theme-dark .tb-popover-item { background: #3c4043; color: #e8eaed; border-color: #555; }
.theme-dark .menu-dropdown button:hover:not(:disabled), .theme-dark .family-btn:hover, .theme-dark .family-btn.active, .theme-dark .grid-cell-btn:hover, .theme-dark .context-menu button:hover, .theme-dark .tb-popover-item:hover { background: #315b91; color: #fff; }
.theme-dark .palette-pane, .theme-dark .editor-pane, .theme-dark .model-pane { background: #292a2d; border-color: #555; }
.theme-dark .pane-title { background: linear-gradient(#3c4043, #303134); border-color: #555; color: #e8eaed; }
.theme-dark .pane-subtitle { background: #303134; border-color: #555; color: #c4c7c5; }
.theme-dark .sign-grid, .theme-dark .sign-btn, .theme-dark .editor-canvas, .theme-dark .wysiwyg-stage, .theme-dark .sign-info, .theme-dark .result-box, .theme-dark .json-box { background: #202124; color: #e8eaed; border-color: #555; }
.theme-dark .sign-glyph { color: #e8eaed; }
.theme-dark .sign-code, .theme-dark .empty-editor .muted { color: #c4c7c5; }
.theme-dark .mdc-textarea, .theme-dark .palette-search input, .theme-dark .sign-code-input, .theme-dark .find-bar input { background: #202124; color: #e8eaed; border-color: #666; }
.theme-dark .about-dialog, .theme-dark .preferences-dialog { background: #292a2d; color: #e8eaed; border-color: #555; }
.theme-dark .glossary-entry-list, .theme-dark .glossary-entry { border-color: #555; }
.theme-dark .glossary-entry-form input { background: #202124; color: #e8eaed; border-color: #666; }
.theme-dark .preferences-content input:not([type="checkbox"]):not([type="radio"]), .theme-dark .preferences-content select { background: #202124; color: #e8eaed; border-color: #666; }
.theme-dark .preferences-tabs { border-color: #555; }
.theme-dark .preferences-tabs button.active { background: #292a2d; border-color: #555; border-bottom-color: #292a2d; }
.theme-dark .preferences-content fieldset, .theme-dark .preferences-actions { border-color: #555; }
.theme-dark .preferences-note { color: #bdc1c6; }
.theme-dark .preferences-error { background: #3b2020; color: #ffb4ab; border-color: #a44; }

/* Status bar */
.statusbar { display: flex; justify-content: space-between; gap: 10px; padding: 3px 8px; background: #ece9d8; border-top: 1px solid #aca899; font-size: 11px; color: #444; }
.status-right { color: #666; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; max-width: 50%; }

@media (max-width: 1100px) {
  .workspace { grid-template-columns: 260px 1fr; }
  .workspace.no-palette { grid-template-columns: 1fr; }
  .model-pane { grid-column: 1 / -1; }
}
@media (max-width: 800px) {
  .workspace, .workspace.no-model { grid-template-columns: 1fr; }
  .editor-split { grid-template-columns: 1fr; }
  .glossary-entry-form, .glossary-entry { grid-template-columns: 1fr; }
}
</style>
