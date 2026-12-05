# JSesh Rust Port - QUICK START

## 1. Install Rust (ONE-TIME)
```powershell
# Open PowerShell
winget install --id Rustlang.Rustup
# Or: download rustup-init.exe from rustup.rs
refreshenv
rustc --version   # Should show version
cargo --version   # Should show version
```

## 2. Verify Project
```powershell
cd C:\Users\mnkhprre\Documents\GitHub\jsesh-experiment\jsesh-rust
cargo check 2>&1
# Expected: No errors
```

## 3. Start Tauri App
```powershell
cd jsesh-rust\src-tauri
pnpm dev
# Or: npm run dev
# App window opens
```

## 4. Test From Console (F12)
```javascript
// Parse signs
window.tauri.parse_mdc_command("A1 A2 G17")

// Empty document
window.tauri.create_empty_document_command()

// Add sign
window.tauri.add_hieroglyph_command('{"top_items":[],"metadata":{}}', "F35")
```

## 5. Key Files
- `jsesh-rust/src/model.rs` - Core model types
- `jsesh-rust/src/parser.rs` - MDC parser
- `jsesh-rust/src-tauri/src/main.rs` - Tauri commands
- `TAURI_SETUP_GUIDE.md` - Full setup instructions

## 5. Next Steps
- Expand MDC grammar (ligatures, zones, etc.)
- Integrate sign database (signs_description.xml, namemdc.csv)
- Implement SVG rendering
- Build full GUI
- Cross-platform build