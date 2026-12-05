# Rust + Tauri Commands Cheat Sheet

## Getting Rust Working

### Install Rust (if not already)
```powershell
# Download installer
iwr https://static.rust-lang.org/rustup/archive/latest/x86_64-pc-windows-msvc/rustup-init.exe -outfile ~/rustup-init.exe

# Run installer (GUI will appear)
~/rustup-init.exe

# Select:
# - Default profile (recommended)
# - Press Enter
# - Close window

# Update environment
refreshenv

# Verify
rustc --version
cargo --version
```

### Install Tauri CLI
```powershell
cargo install tauri-cli
tauri --version
# Should show: tauri-cli x.x.x
```

## Project Setup

### Create New Tauri Project
```powershell
mkdir jsesh-rust
cd jsesh-rust
cargo init --name jsesh-rust
tauri init
# Follow prompts:
# - Framework: Vue 3 (matches jsesh-js port)
# - OK to edit package.json? Yes
# - Window title: JSesh
# - Identifier: com.jsesh.rust
```

### Alternative: Manual Tauri Init
```powershell
# If tauri init doesn't work, manually create tauri.conf.json
# and install frontend deps separately
```

### Project Structure Expected
```
jsesh-rust/
├── Cargo.toml          # Rust dependencies (already created)
├── tauri.conf.json     # Tauri config (created by tauri init)
├── src/
│   ├── main.rs         # Rust backend
│   └── lib.rs          # Rust library (already created)
└── src-frontend/       # Frontend (Vue/React/Svelte)
    ├── index.html
    ├── main.js
    └── App.vue         # Your UI component
```

## Daily Development Commands

### Run in Development Mode
```powershell
cd jsesh-rust
pnpm dev
# or
npm run dev
# or
yarn dev
```
- Starts both Rust backend and frontend dev server
- Hot-reload on changes

### Build for Production
```powershell
cargo tauri build
```
- Builds for all platforms (Windows, macOS, Linux)
- Output: `target/release/bundle/`

### Build for Specific Platform
```powershell
# Windows only
cargo tauri build --target windows

# macOS only  
cargo tauri build --target macos

# Linux only
cargo tauri build --target linux
```

### Tauri Information
```powershell
tauri info
# Shows: app version, targets, plugins, etc.
```

### List Available Targets
```powershell
cargo tauri target
# Shows: supported build targets
```

## Clean and Rebuild
```powershell
cargo clean
cargo tauri build
```

## Tauri Configuration (tauri.conf.json)

Key settings you may want to modify:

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
    },
    "fs": {
      "open": true,
      "save": true,
      "download": true
    }
  },
  "frontend": {
    "entry": "src-frontend/index.html",
    "devUrl": "http://localhost://1420",
    "framework": "vue"
  }
}
```

## Rust Backend API (src-tauri/src/main.rs)

```rust
use tauri::Manager;

#[tauri::command]
fn parse_mdc(mdc: String) -> Result<String, String> {
    use jsesh_rust::model::parse_mdc;
    match parse_mdc(&mdc) {
        Ok(text) => Ok(serde_json::to_string(&text).unwrap_or_default()),
        Err(e) => Err(e.to_string()),
    }
}

#[tauri::command]
fn render_svg(mdc: String) -> Result<String, String> {
    // TODO: Implement SVG rendering
    Ok(format!("SVG placeholder for: {}", mdc))
}

#[tauri::command]
fn sign_info() -> Result<String, String> {
    Ok("JSesh sign database: ~6500 Egyptian signs).to_string()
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

## Frontend Integration (Vue 3 example)

```vue
<script setup>
import { ref, onMounted } from 'vue'

const mdc = ref('A1 A2')
const result = ref('')

onMounted(async () => {
  // Wait for Tauri API to be ready
  await new Promise(resolve => setTimeout(resolve, 1000))
})

async function parseMdc() {
  try {
    const { data } = await window.electron?.tauri?.parse_mdc(mdc.value) || {}
    result.value = data || 'Error: Tauri command not available'
  } catch (e) {
    result.value = `Error: ${e.message}`
  }
}
</script>

<template>
  <div class="container">
    <h1>JSesh Rust Port</h1>
    
    <div class="input-group">
      <label for="mdc-input">MDC Code:</label>
      <input 
        id="mdc-input" 
        v-model="mdc" 
        placeholder="e.g., A1 A2 G17"
        @keypress.enter="parseMdc"
      />
      <button @click="parseMdc">Parse</button>
    </div>
    
    <div class="output-group">
      <label>Result:</label>
      <pre>{{ result }}</pre>
    </div>
  </div>
</template>

<style scoped>
.container { padding: 2rem; max-width: 600px; margin: 0 auto; }
.input-group { margin-bottom: 1.5rem; }
.input-group label { display: block; margin-bottom: 0.5rem; }
.input-group input { 
  width: 100%; 
  padding: 0.5rem; 
  font-family: monospace; 
  font-size: 1rem; 
}
.button { 
  margin-top: 0.5rem; 
  padding: 0.5rem 1rem; 
}
.output-group { margin-top: 1rem; }
.output-group pre { 
  background: #f5f5f5; 
  padding: 1rem; 
  border-radius: 4px; 
  white-space: pre-wrap; 
}
</style>
```

## TDD/Test Commands

### Run Tests
```powershell
cd jsesh-rust
cargo test
# Or with verbose output
cargo test -- --nocapture
```

### Test Specific Test
```powershell
cargo test test_create_empty_document
```

### Test with Output
```powershell
cargo test -- --show-output
```

## Debugging

### Check Rust Errors
```powershell
cargo check 2>&1
# Shows compilation errors without linking
```

### Show Build Output
```powershell
cargo build 2>&1 | tail -50
# Shows last 50 lines of build output
```

### Tauri Dev Tools
- Open with: `F12` or `Ctrl+Shift+I` in the Tauri window
- Access console, network, elements tabs
- Useful for debugging webview content

### Common Issues and Fixes

1. **`tauri init` fails**
   - Ensure frontend CLI is installed (Vue: `npm i -g @vue/cli`)
   - Or manually set up frontend

2. **Webview2 not available on Windows**
   - In `tauri.conf.json`: `"webview": "webkit"` for cross-platform
   - Or ensure Windows 10/11 with latest updates

3. **Font rendering issues**
   - Tauri uses system webviews
   - Bundle fonts with `tauri.conf.json` if needed

4. **Memory usage**
   - Rust + Tauri is lightweight
   - Complex SVG may use more memory - monitor with task manager

5. **Command not found in frontend**
   - Ensure `tauri.conf.json` has correct plugin config
   - Restart dev server after config changes

## Quick Start Checklist

- [ ] Rust installed (`rustc --version` works)
- [ ] Tauri CLI installed (`tauri --version` works)
- [ ] Project created (`tauri init` completed)
- [ ] Frontend framework selected (Vue/React/Svelte)
- [ ] Core model types implemented (✅ Done)
- [ ] Run `pnpm dev` - app should start
- [ ] Test: parse "A1" via Tauri command
- [ ] Gradually expand MDC parser
- [ ] Build: `cargo tauri build`
- [ ] Distribute to users

---
*This cheat sheet was created to help continue the JSesh Rust port after the core model types were implemented.*