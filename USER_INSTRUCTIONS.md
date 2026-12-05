# JSesh Rust Port - User Instructions

## Getting Started

### Prerequisites
- Windows 10/11 operating system
- Approximately 2GB free disk space
- Internet connection for initial Rust setup

### Step 1: Install Rust Toolchain

#### Option A: Using wingett (recommended - already available)
```powershell
1. Open PowerShell
2. Run: winget install --id Rustlang.Rustup
3. Press Enter and follow the GUI prompts
4. Select: "Default profile" (press Enter)
5. Close the installer window
6. Run: refreshenv
7. Verify: rustc --version
   Should show: rustc x.x.x
8. Verify: cargo --version
   Should show: cargo x.x.x
```

#### Option B: Manual rustup Installation
```powershell
1. Open PowerShell
2. Download installer: iwr https://static.rust-lang.org/rustup/archive/latest/x86_64-pc-windows-msvc/rustup-init.exe -outfile ~/rustup-init.exe
3. Run: ~/rustup-init.exe
4. Select: "Default profile", press Enter, wait for install
5. Close window
6. Run: refreshenv
7. Verify as above
```

### Step 2: Verify the Project Setup

```powershell
1. Open PowerShell
2. Navigate to project: cd C:\Users\mnkhprre\Documents\GitHub\jsesh-experiment\jsesh-rust
3. Check compilation: cargo check 2>&1
4. Expected: No errors displayed (only possibly warnings)
5. If errors appear, they'll be shown in red text for fixing
```

### Step 3: Start the Tauri Application

```powershell
1. Navigate to Tauri project: cd C:\Users\mnkhprre\Documents\GitHub\jsesh-experiment\jsesh-rust\src-tauri
2. Start development mode: pnpm dev
   OR: npm run dev
   OR: yarn dev
3. The Tauri app window should open
4. The console will show Rust startup messages
```

### Step 4: Test Basic Functionality

Once the app is open, open the browser developer tools (F12) and try:

```javascript
// Test 1: Parse basic MDC signs
window.tauri.parse_mdc_command("A1").then(result => {
  console.log("Test 1 - Single sign A1:", result.substring(0, 100) + "...")
})

// Test 2: Parse multiple signs
window.tauri.parse_mdc_command("A1 A2 G17").then(result => {
  console.log("Test 2 - Three signs parsed, length:", result.length)
})

// Test 3: Create empty document
window.tauri.create_empty_document_command().then(result => {
  console.log("Test 3 - Empty document:", result.substring(0, 50) + "...")
})

// Test 4: Add sign to document
window.tauri.add_hieroglyph_command('{"top_items":[],"metadata":{}}', "G17").then(result => {
  console.log("Test 4 - Added G17 sign, result length:", result.length)
})
```

### Expected Output

**Test 1** should return a JSON string containing a HieroglyphicText model with one sign code A1.

**Test 2** should return a JSON string containing a HieroglyphicText model with three sign codes (A1, A2, G17).

**Test 3** should return a JSON string with empty `top_items` array and null metadata fields.

**Test 4** should return a JSON string with one Hieroglyph sign added to the document.

### Troubleshooting

#### Issue: "cargo command not found"
- Solution: Ensure `refreshenv` was run after rustup installation
- Or restart PowerShell completely
- Or run: `set PATH=%USERPROFILE%.cargo\bin;%PATH%`

#### Issue: "tauri command not found" in console
- Solution: Make sure the Tauri dev server is running (`pnpm dev`)
- Restart the Tauri app if needed
- Check that `tauri.conf.json` exists in `jsesh-rust/src-tauri/`

#### Issue: App opens but commands don't work
- Solution: Wait a few seconds after app startup for Rust backend to initialize
- Ensure developer tools are open (F12) before running commands
- Check the Console tab for any error messages

#### Issue: Empty or error results from parse commands
- Solution: Check the Console tab (F12) for error messages
- Verify the MDC string format (e.g., "A1 A2" not "A1,A2")
- Ensure spaces separate sign codes, not commas

### Project Structure Overview

```
jsesh-experiment/
├── RUST_PORT_ROADMAP.md          # 7-phase roadmap
├── TAURI_SETUP_GUIDE.md          # Detailed setup instructions
├── jsesh-rust/                   # Rust port workspace
│   ├── Cargo.toml                # Rust dependencies
│   ├── src/                      # Rust source code
│   │   ├── model.rs              # Core model types
│   │   ├── lib.rs                # Crate root + utilities
│   │   └── parser.rs             # MDC parser
│   └── src-tauri/                # Tauri application
│       └── src/main.rs           # Tauri backend API (12 commands)
├── PORT_PROGRESS_SUMMARY.md      # Progress tracking
├── COMMAND_CHEAT_SHEET.md        # Daily commands cheat sheet
├── NEXT_STEPS_GUIDE.md           # Getting started guide
└── JSHESH_RUST_PORT_STATUS.md    # Comprehensive status report
```

### Daily Development Workflow

```powershell
# Morning start - verify everything is working
cd C:\Users\mnkhprre\Documents\GitHub\jsesh-experiment\jsesh-rust
cargo check 2>&1   # Verify Rust code compiles

# Start development mode (run once per session)
cd jsesh-rust\src-tauri
pnpm dev           # Start Tauri app

# During development - test as you work
# From browser console:
window.tauri.parse_mdc_command("A1 A2")

# When done for the day
# No need to stop anything - Tauri auto-reloads on file changes
```

### Adding New Features

#### Adding a New Tauri Command
1. Define the Rust function with `#[tauri::command]` attribute
2. Add it to the `invoke_handler` in `main()`
3. Implement the function logic using `jsesh_rust` crate functions
4. Return `Result<String, String>` for consistent error handling
5. Test from browser console: `window.tauri.new_command_name("input")`

#### Adding MDC Grammar Support
1. Add new token type to `MdcToken` enum in `parser.rs`
2. Add parse handler in `MdcParser::parse_top_item()` match block
3. Implement parsing logic for the new construct
4. Update test cases in `lib.rs`
5. Test from Tauri console

#### Sign Database Integration
1. Load `signs_description.xml` data into Rust structs
2. Implement `SignDatabase` trait methods
3. Add Tauri command for sign lookup
4. Frontend: add sign palette/search component
5. Test with known sign codes (A1, G17, F35, etc.)

### Getting Help

#### Documentation Files
- `RUST_PORT_ROADMAP.md` - 7-phase project roadmap
- `TAURI_SETUP_GUIDE.md` - Tauri installation and dev guide
- `COMMAND_CHEAT_SHEET.md` - Daily commands reference
- `NEXT_STEPS_GUIDE.md` - Step-by-step getting started
- `JSHESH_RUST_PORT_STATUS.md` - Comprehensive status report
- `SUMMARY.md` - Project overview

#### Community & Support
- This is a personal project by Serge Rosmorduc
- Questions about the codebase can be directed to the project maintainer
- Issues and contributions welcome via the project repository

### License
JSesh source code is licensed under CECILL-C (similar to LGPL).
The Rust port code follows the same licensing terms.

### Version
Rust port version 0.1.0 (initial core implementation)

### Contact
For questions about the JSesh Rust port, refer to the documentation files or the project maintainer.

---
*These instructions assume the Rust toolchain is installed and the Tauri app can be started with `pnpm dev` in the `jsesh-rust/src-tauri` directory.*