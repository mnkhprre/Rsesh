# JSesh Rust Port - Next Steps Guide

## Getting the Rust Toolchain Working

### Step 1: Install Rust (if not already)

```powershell
# Download and run the installer
iwr https://static.rust-lang.org/rustup/archive/latest/x86_64-pc-windows-msvc/rustup-init.exe -outfile ~/rustup-init.exe

# Run the installer (GUI appears)
~/rustup-init.exe

# Select:
# - Default profile (press Enter)
# - OK to default settings
# - Close window when done

# Update PATH (close and reopen PowerShell, OR):
refreshenv

# Verify installation
rustc --version
# Should show: rustc x.x.x

cargo --version
# Should show: cargo x.x.x
```

### Step 2: Verify the Project Compiles

```powershell
# Navigate to the project
cd C:\Users\mnkhprre\Documents\GitHub\jsesh-experiment\jsesh-rust

# Check if the Rust code compiles
cargo check 2>&1

# Expected: no errors (only warnings if any)
# If errors appear, fix them based on the output
```

### Step 3: Start the Tauri Application

```powershell
# Navigate to the Tauri project
cd C:\Users\mnkhprre\Documents\GitHub\jsesh-experiment\jsesh-rust\src-tauri

# Start development mode (starts both Rust backend + frontend)
pnpm dev
# or
npm run dev
# or
yarn dev

# The app should open in a window
# Try the following in the browser console:
window.tauri.parse_mdc_command("A1 A2")
# Expected: JSON string with hieroglyphic text model
```

### Step 4: Test the Core Functionality

```powershell
# Test 1: Parse basic MDC signs
window.tauri.parse_mdc_command("A1")
# Expected: JSON with one Hieroglyph sign code A1

# Test 2: Parse multiple signs
window.tauri.parse_mdc_command("A1 A2 G17")
# Expected: JSON with three Hieroglyph signs

# Test 3: Create empty document
window.tauri.create_empty_document_command()
# Expected: JSON with empty HieroglyphicText

# Test 4: Add a sign to document
window.tauri.add_hieroglyph_command('{"top_items":[],"metadata":{}}', "G17")
# Expected: JSON with one sign added
```

## Implementation Phases

### Phase 1: ✅ Complete (Done)
- Core model types (HieroglyphicText, TopItem, Hieroglyph, etc.)
- Model traits (Observer, Element, Visitor)
- Error handling (ModelError, ModelResult)
- UUID-based IDs for all elements
- SignDatabase trait abstraction

### Phase 2: ✅ Complete (Done)
- Hand-written MDC recursive descent parser
- Tokenizer (MdcLexer equivalent)
- Support for: signs, ligatures, zones, tabs, HRules, annotations
- Round-trip: MDC → parse → model structure

### Phase 3: Sign Database Integration
- Load `signs_description.xml` data
- Integrate `namemdc.csv` / `namemdc-status.csv`
- Implement sign name ↔ Unicode mapping
- `SignDatabase` trait concrete implementation
- Search and classification features

### Phase 4: SVG Rendering
- Actual glyph rendering (not just placeholders)
- Use Rust SVG crates (rsvg, raqote, or freetype2)
- Render individual signs and composed documents
- Export to SVG from the Tauri app

### Phase 5: Tauri Frontend Integration
- Vue 3 component (matches jsesh-js port)
- MDC code entry with autocomplete
- Sign palette/search panel
- Property inspector (orientation, size, zone params)
- Undo/Redo history management
- Document view area with SVG rendering

### Phase 6: Feature Parity
- Full MDC grammar support (all constructs from JSesh 7.x)
- Export formats: PDF, RTF, SVG
- Copy/clipboard (SVG format)
- Native file open/save dialogs
- Platform-specific installers

## Tauri Frontend Integration (Vue 3)

### Adding the Tauri API

In your Vue component, add:

```vue
<script setup>
import { ref, onMounted, watch } from 'vue'

// MDC code input
const mdc = ref('A1 A2')
const parseResult = ref('')
const loading = ref(false)

// Call Rust backend when MDC changes (with debounce)
watch(mdc, async (newValue) => {
  if (newValue.trim() === '') {
    parseResult.value = ''
    return
  }
  loading.value = true
  try {
    const { data } = await window.tauri.parse_mdc_command(newValue.trim())
    parseResult.value = data || 'No result'
  } catch (e) {
    parseResult.value = `Error: ${e.message}`
  } finally {
    loading.value = false
  }
}, { throttle: 300 }) // Debounce for performance
</script>

<template>
  <div class="jsesh-app">
    <header>
      <h1>JSesh Rust Port</h1>
      <p>Egyptian hieroglyphic editor</p>
    </header>
    
    <main>
      <div class="mdc-input-section">
        <label for="mdc-input">MDC Code:</label>
        <input 
          id="mdc-input" 
          v-model="mdc" 
          placeholder="e.g., A1 A2 G17 or %zone[test](A1)"
          @focus="loading = false" 
          @blur="loading = true"
        />
        <button @click="parseMdC" :disabled="loading">Parse</button>
      </div>
      
      <div class="result-section" v-if="mdc.trim()">
        <h2>Result</h2>
        <pre class="result-output">{{ parseResult }}</pre>
      </div>
      
      <div class="loading-section" v-if="loading">
        <p>Parsing...</p>
      </div>
    </main>
  </div>
</template>

<style scoped>
.jsesh-app {
  max-width: 800px;
  margin: 0 auto;
  padding: 2rem;
  font-family: system-ui, sans-serif;
}

header {
  text-align: center;
  margin-bottom: 2rem;
  padding-bottom: 1rem;
  border-bottom: 1px solid #e2e8f0;
}

.mdc-input-section {
  margin-bottom: 2rem;
}

.mdc-input-section label {
  display: block;
  margin-bottom: 0.5rem;
  font-weight: 500;
}

.mdc-input-section input {
  width: 100%;
  padding: 0.75rem;
  font-family: monospace;
  font-size: 1rem;
  border: 1px solid #d1d5db;
  border-radius: 4px;
  box-sizing: border-box;
}

.mdc-input-section input:focus {
  outline: none;
  border-color: #3b82f6;
  box-shadow: 0 0 0 2px rgba(59, 130, 246, 0.1);
}

.mdc-input-section button {
  margin-top: 0.5rem;
  padding: 0.75rem 1.5rem;
  background-color: #3b82f6;
  color: white;
  border: none;
  border-radius: 4px;
  font-size: 1rem;
  cursor: pointer;
  transition: background-color 0.2s;
}

.mdc-input-section button:hover {
  background-color: #2563eb;
}

.mdc-input-section button:disabled {
  background-color: #9ca3af;
  cursor: not-allowed;
}

.result-section {
  background-color: #f8f9fa;
  border: 1px solid #e2e8f0;
  border-radius: 6px;
  padding: 1.5rem;
  margin-top: 2rem;
}

.result-section h2 {
  margin-top: 0;
  margin-bottom: 1rem;
  color: #1e293b;
}

.result-output {
  background-color: #f1f5f9;
  padding: 1rem;
  border-radius: 4px;
  overflow-x: auto;
  font-family: monospace;
  font-size: 0.875rem;
  color: #334155;
  white-space: pre-wrap;
}

.loading-section {
  text-align: center;
  padding: 2rem;
  color: #64748b;
}
</style>