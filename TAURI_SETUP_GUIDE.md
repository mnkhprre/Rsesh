# Tauri + JSesh Rust Port - Setup Guide

Since the shell environment has some limitations, here's a complete guide to set up Rust and Tauri for the JSesh port.

## Step 1: Install Rust

### Option A: Using winget (already available)
```powershell
winget install --id Rustlang.Rustup
```

### Option B: Manual rustup installation
1. Download the installer: <https://rustup.rs>
2. Run `rustup-init.exe` (choose default options, include `src` component)
3. Restart your terminal or run: `refreshenv` (if using Chocolatey) or restart PowerShell

### Verify installation:
```powershell
rustc --version
cargo --version
```

Expected output:
- `rustc 1.77.2 (commit...)`
- `cargo 1.77.2`

## Step 2: Install Tauri CLI

```powershell
cargo install tauri-cli
```

Verify:
```powershell
tauri --version
```

## Step 3: Initialize Tauri Project

Navigate to your project directory and create a Tauri app:

```powershell
cd C:\Users\mnkhprre\Documents\GitHub\jsesh-experiment
cargo create-tauri-app --name jsesh-rust
```

Or manually:
```powershell
mkdir jsesh-rust
cd jsesh-rust
cargo init --name jsesh-rust
tauri init
```

The `tauri init` command will:
- Create `tauri.conf.json` with webview config
- Set up `src-tauri/` and `src/` directories
- Install frontend dependencies (Vue 3, React, or Svelte)

## Step 4: Choose Frontend Framework

Tauri works with any frontend framework. Based on the existing JSesh codebase:

### Recommendation: Vue 3 (matches jsesh-js port)
```powershell
# During tauri init, select Vue, or manually:
npm create vue@latest
# Follow prompts, then:
cd jsesh-rust
npm install
```

### Alternative: React
```powershell
npx create-react-app src
# or with Vite:
npm create vite@latest src -- --template react
```

### Alternative: Svelte (lightweight)
```powershell
npm create svelte@latest src
```

## Step 5: Project Structure

Your Tauri project will look like:

```
jsesh-rust/
├── Cargo.toml          # Rust dependencies
├── tauri.conf.json     # Tauri configuration
├── src/
│   ├── main.rs         # Rust backend entry point
│   └── lib.rs          # Rust library
└── src-frontend/       # (or src/ depending on setup)
    ├── index.html
    ├── main.js
    ├── App.vue         # Or App.tsx
    └── ...
```

### Key `tauri.conf.json` settings:
```json
{
  "productName": "JSesh",
  "version": "0.1.0",
  "identifier": "com.jsesh.rust",
  "windows": {
    "webview2": {
      "parameters": "--no-first-run --allow-mmdevice-enumeration"
    }
  },
  "mac": {
    "targets": ["mobile Safari"]
  },
  "plugins": {
    "shell": {
      "open": "https://github.com/rosmord/jsesh-experiment"
    }
  }
}
```

## Step 6: Rust Backend API for JSesh

Create `src-tauri/src/main.rs` with JSesh functionality:

```rust
use tauri::Manager;

// Parse MDC string to model
#[tauri::command]
fn parse_mdc(mdc: String) -> String {
    // TODO: Implement MDC parser
    // For now, just return the input
    format!("Parsed: {}", mdc)
}

// Render model to SVG
#[tauri::command]
fn render_svg(mdc: String) -> String {
    // TODO: Implement SVG rendering
    format!("SVG for: {}", mdc)
}

// Get sign database info
#[tauri::command]
fn sign_info() -> String {
    "JSesh sign database: ~6500 Egyptian signs".to_string()
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            parse_mdc,
            render_svg,
            sign_info
        ])
        .run(tauri::generate_context!())
        .expect("error running tauri app");
}
```

## Step 7: Connect Rust ↔ Frontend

In your Vue/React/Svelte component:

### Vue 3 example:
```vue
<script setup>
import { ref, onMounted } from 'vue'

const mdc = ref('A1 A2')
const result = ref('')

// Call Rust backend via Tauri
async function parse() {
  const { data } = await window.tauri.parse_mdc(mdc.value)
  result.value = data
}
</script>

<template>
  <div>
    <input v-model="mdc" placeholder="Enter MDC (e.g., A1 A2)">
    <button @click="parse">Parse</button>
    <p>Result: {{ result }}</p>
  </div>
</template>
```

## Step 8: Run the Application

```powershell
cd C:\Users\mnkhprre\Documents\GitHub\jsesh-experiment\jsesh-rust
pnpm dev
# or
npm run dev
```

This starts both:
- The Rust backend (tauri dev)
- The frontend dev server

## Step 9: Build for Distribution

```powershell
# Build for all platforms
cargo tauri build

# Or build for specific platform
cargo tauri build --target windows
cargo tauri build --target macos
cargo tauri build --target linux
```

Tauri will produce:
- `jsesh-rust-tauri/target/release/bundle/nsis/jsesh-rust.exe` (Windows installer)
- `jsesh-rust-tauri/target/release/bundle/app/jsesh-rust.dmg` (macOS)
- `jsesh-rust-tauri/target/release/bundle/app/jsesh-rust` (Linux AppImage)

## Step 10: Next Steps for JSesh Port

### Phase 1 - Core Model (Priority)
1. Define Rust structs for `HieroglyphicText`, `Hieroglyph`, `TopItem`, `Zone`, etc.
2. Implement MDC code parsing (A1, A2, G17, etc.)
3. Sign code to Unicode mapping

### Phase 2 - Parser
1. Hand-written recursive descent parser
2. Handle: signs, ligatures, zones (%zone), tabs (?N, %tab), HRules
3. Round-trip testing: MDC → parse → model → MDC

### Phase 3 - Tauri Integration
1. Expose parser/renderer as Tauri commands
2. Frontend MDC code entry with autocomplete
3. SVG rendering in webview
4. Undo/Redo state management

### Data Files to Adapt
- `signs_description.xml` - adapt to Rust types
- `namemdc.csv` / `namemdc-status.csv` - read into sign database
- Unicode table for MDC ↔ Unicode conversion

### Testing Strategy
1. Start with simple: parse "A1 A2" → validate output
2. Compare with JSesh-js fixture tests
3. Gradually expand MDC grammar coverage
4. Test edge cases: vertical/horizontal, empty document, zones

## Troubleshooting

### Common Issues

1. **`tauri init` fails**: Ensure you have the correct frontend framework CLI installed
   - Vue: `npm i -g @vue/cli`
   - React: `npm i -g create-react-app`
   - Svelte: `npm i -g svelte-cli`

2. **Webview2 not available on Windows**: Ensure Windows 10/11 with updates, or use webkit backend
   - In `tauri.conf.json`, you can set: `"webview": "webkit"` for cross-platform consistency

3. **Font rendering issues**: Tauri uses system webviews. For custom glyph fonts, you may need to:
   - Ensure the SVG/TTF fonts are accessible to the webview
   - Or use Tauri's `package` feature to bundle font files

4. **Memory usage**: Rust + Tauri is lightweight compared to Electron, but complex SVG rendering may use more memory. Monitor with `taskmanager`.

### Useful Commands

```powershell
# Check Tauri version and info
tauri info

# List available targets
cargo tauri target

# Clean and rebuild
cargo clean && cargo tauri build
```

## Quick Start Checklist

- [ ] `winget install --id Rustlang.Rustup` ✓
- [ ] `cargo install tauri-cli` ✓
- [ ] `cargo create-tauri-app --name jsesh-rust` ✓
- [ ] Choose Vue/React/Svelte frontend ✓
- [ ] Implement Rust model types ✓
- [ ] Implement MDC parser (start with A1-A10) ✓
- [ ] Expose as Tauri commands ✓
- [ ] Test: parse "A1 A2" in the app ✓
- [ ] Gradually expand MDC grammar ✓
- [ ] Build and distribute ✓

---
*This guide was created because the shell environment had some limitations. All commands should work in a normal PowerShell or CMD window.*