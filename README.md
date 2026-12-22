# Rsesh — JSesh in Rust

[![Desktop release](https://github.com/mnkhprre/Rsesh/actions/workflows/macos-dmg.yml/badge.svg)](https://github.com/mnkhprre/Rsesh/actions/workflows/macos-dmg.yml)
[![Latest release](https://img.shields.io/github/v/release/mnkhprre/Rsesh?label=download)](https://github.com/mnkhprre/Rsesh/releases/latest)

Rsesh is an **unofficial** port of [JSesh](https://github.com/rosmord/jsesh), the Egyptian hieroglyphic editor, to Rust. The desktop application is built with [Tauri 2](https://tauri.app/) and Vue 3 and lives in [`jsesh-rust/`](jsesh-rust). The Java modules of JSesh remain in this repository as the reference implementation the port is tested against.

- About JSesh itself: [the JSesh web site](https://jsesh.qenherkhopeshef.org/) and [its documentation](https://jseshdoc.qenherkhopeshef.org/en).
- The original Java project: [rosmord/jsesh](https://github.com/rosmord/jsesh).

> **Unofficial port.** Rsesh is not developed, endorsed or supported by the authors of JSesh. Please report problems with Rsesh here, not to the JSesh project.

![The Rsesh editor, with the sign palette and the text of Tutankhamun's mask](docs/screenshots/editor.jpg)

## Download

From the [latest release](https://github.com/mnkhprre/Rsesh/releases/latest), download:

- **macOS:** `Rsesh_<version>_universal.dmg`, for Apple silicon and Intel Macs.
- **Windows:** `Rsesh_<version>_x64-setup.exe`, for 64-bit Windows 10 and 11.

On macOS, the application is not signed with an Apple Developer ID, so macOS refuses to open it the first time. Right-click Rsesh in the Applications folder and choose **Open**, or run:

~~~bash
xattr -dr com.apple.quarantine /Applications/Rsesh.app
~~~

The Windows installer is not signed either: if SmartScreen warns, choose **More info**, then **Run anyway**. It installs Rsesh for the current user, and Microsoft's WebView2 runtime if it is missing.

Each change to the application on `master` is built by GitHub Actions and published as a new release, numbered `0.1.<build number>`.

## Features

- Editing of hieroglyphic texts in Manuel de Codage (MdC), with the JSesh fonts, sign palette, glossary, search and sign-info editor.
- Horizontal and vertical text, left-to-right and right-to-left.
- Export to PDF, RTF, SVG, EPS, PNG, JPEG, HTML and Unicode text, and to **EMF, WMF and Mac PICT** for word processors: these three are written byte for byte as by the library JSesh 7.11 uses (jvectclipboard), for the same drawing.

![The Export dialog, with the EMF, WMF and MacPict formats](docs/screenshots/export.jpg)
- **File compatibility with JSesh 7.11:** `.gly` and `.hie` files are read as JSesh reads them, and saved byte for byte as JSesh 7.11 saves them — the header, and the Manuel de Codage of both untouched and edited documents. Embedded signs and numbered signs, which JSesh 7.11 does not know, are kept in extra header lines that it ignores.

## Building

### Desktop application

Requirements: [Rust](https://rustup.rs/), Node.js, and the [Tauri CLI](https://tauri.app/) (`cargo install tauri-cli`).

~~~bash
cd jsesh-rust
npm install
cd src-tauri
cargo tauri dev                    # run in development mode
cargo tauri build --bundles dmg    # build a macOS disk image
cargo tauri build --bundles nsis   # build a Windows installer (on Windows)
~~~

On Windows, Rust also needs the Visual Studio C++ build tools.

The disk image is written to `jsesh-rust/src-tauri/target/release/bundle/dmg/`, the installer to `jsesh-rust/src-tauri/target/release/bundle/nsis/`. They are not signed: on macOS, open the application the first time with right click → Open.

To build the universal disk image (Apple silicon and Intel) as the release workflow does:

~~~bash
rustup target add aarch64-apple-darwin x86_64-apple-darwin
cd jsesh-rust/src-tauri
cargo tauri build --target universal-apple-darwin --bundles dmg
~~~

It is written to `jsesh-rust/src-tauri/target/universal-apple-darwin/release/bundle/dmg/`. The workflow, which also builds the Windows installer, is [`.github/workflows/macos-dmg.yml`](.github/workflows/macos-dmg.yml).

### Tests

~~~bash
cd jsesh-rust && cargo test               # core library
cd jsesh-rust/src-tauri && cargo test     # application
./gradlew build                           # Java reference modules
cd jsesh-js && npm test                   # TypeScript port
~~~

### Java reference and test fixtures

The Rust and TypeScript ports are checked against data and fixtures exported from the Java code:

~~~bash
./gradlew :jseshJsExport:exportAll
~~~

## Repository content

* [`jsesh-rust`](jsesh-rust): the Rust core library (parser, model, layout, rendering, file formats) and the Tauri + Vue desktop application, with the `.gly` text corpus;
* [`jsesh-js`](jsesh-js): a TypeScript port of the parser, layout and drawing, with Web Components;
* [`jsesh`](jsesh): the reference Java core library;
* [`jseshGlyphs`](jseshGlyphs): the hieroglyphic font SVG sources;
* [`jseshLabels`](jseshLabels): the labels of menus, buttons, etc. (mirrored in `jsesh-rust/resources/jsesh/labels/`);
* [`jseshJsExport`](jseshJsExport): exports glyph data, sign metadata and test fixtures for the ports;
* [`mdwlexer`](mdwlexer): the generic lexical scanner framework used by `jsesh`;
* [`qenherkhopeshefUtils`](qenherkhopeshefUtils): sundry utilities used by `jsesh`.

### Documentation

The [00_Documents](00_Documents) folder contains :

[00_Documents/tracking](00_Documents/tracking)
: groups project-tracking material: ADRs, TODOs, and DONE items.

[00_Documents/tracking/ADR](00_Documents/tracking/ADR)
: Architecture Decision Records (ADRs) for the project. These are personal notes about design decisions made during development.

[00_Documents/changelog](00_Documents/changelog)
: trace of changes in the project.

[00_Documents/documentation](00_Documents/documentation)
: contains **developper documentation** 

[00_Documents/formats](00_Documents/formats)
: contains information about some file formats used by JSesh.

[00_Documents/IDE](00_Documents/IDE)
: contains information about how to use IDEs with JSesh.

[00_Documents/journal](00_Documents/journal)
: a daily log of development, started in 2018 (well, mostly in 2024 I think).

[00_Documents/notes](00_Documents/notes)
: stuff I wrote, but haven't classified yet.

[00_Documents/tracking/TODO](00_Documents/tracking/TODO)
: a structured list of things to do, with a priority system (easy, important, long term).

## Contributing

Bug reports and suggestions about the Rust port are welcome in this repository's issue tracker. Problems with JSesh itself belong to the [JSesh issue tracker](https://github.com/rosmord/jsesh/issues).

### Translation

To help with the translation of JSesh, you need to get the source code (you are at the right place). If you know how to use git, it's simpler. If not, you can download the [sources as a zip file](https://github.com/rosmord/jsesh/archive/refs/heads/master.zip).

The files you need to edit are placed in the folder `jseshLabels/src/main/resources/jsesh/resources` (mirrored for the desktop application in `jsesh-rust/resources/jsesh/labels/`). There is a file for each supported language. Each file name is of the form `labels_XX.properties`, where `XX` is the language code (for instance, `fr` for French, `en` for English, etc. The list of those **two letter** codes corresponds to the [Iso 639 Standard](https://en.wikipedia.org/wiki/List_of_ISO_639_language_codes)). The default language is English, and the corresponding file is `labels.properties` (without any language suffix).

If you want to add a new language, simply copy one of them (probably the english one), rename it, and edit it. **Only change the right side of entries**, and leave the lines with “AcceleratorKey” or “shortcut” alone.


Most lines are relatively easy to translate, such as

~~~properties
edit.insertNextLineNumber.text=Next Line Number
~~~

which gives in the French translation:

~~~properties
edit.insertNextLineNumber.text=numéro de ligne suivant
~~~

Other contain specific placeholders, such as `{0}` or `{1}`. They will be replaced by text or numbers by the software. Suppose they are a word in your sentence and place them logically.

For instance:

~~~properties
file.quickPDFExportFolder.ok=Selected {0} for PDF Output
~~~~

gives in the French translation:

~~~properties
file.quickPDFExportFolder.ok=Les exportations pdf seront dans le dossier {0}
~~~

Once you have translated the file, you can send it to Serge Rosmorduc by mail (or open a pull request on [rosmord/jsesh](https://github.com/rosmord/jsesh) if you know how to use git). Please consider that JSesh is not a founded project, that we do it in our free time, and try to avoid unnecessary work for us. So keep the order of the lines as is.

## Credits and licenses

Rsesh is derived from the source code of JSesh and uses its fonts: the credits and licenses below apply to it.

JSesh is a Java hieroglyphic editor mostly developed by Serge Rosmorduc (serge.rosmorduc@qenherkhopeshef.org)

JSesh developpers :

- Serge J.-P. Thomas : most of the fonts
- Serge Rosmorduc : almost all the code, a few glyphs in the fonts
- Wayne Collins (CVS, ant improvement)

Licenses for the various libraries used by JSesh can be found in `resources/licenses`.

- JSesh source code itself is licenced under the [CECILL-C](https://cecill.info/licences/Licence_CeCILL-C_V1-en.txt) license, which is roughly equivalent to the LGPL.
- some files are explicitly licenced under more permissive licenses (CC0 and CC-BY-SA). See the headers of those files for details.
- the file `jsesh/src/main/resources/jsesh/glyphs/resources/signs_description.xml` is licensed under [CC-BY](https://creativecommons.org/licenses/by/4.0/).
- the file `./jsesh/src/main/resources/jsesh/model/unicode/namemdc.csv` is licenced under the LGPL, and is kindly provided by Mark-Jan Nederhof (from [his HieroPy package](https://github.com/nederhof/hieropy)). The file `namemdc-status.csv`, next to it, is derived from his conversion tables (PDF).

- JSesh fonts drawn by Serge J.-P. Thomas are distributed with the following license:

  - it is allowed to distribute the fonts with JSesh;
  - it is allowed to use the fonts when JSesh is used as a library for other softwares;
  - it is allowed to use JSesh fonts for publications (paper, databases, web sites);
  - it is allowed to modify the signs and use them under the same terms.
  - M. Thomas doesn't want the font to be used for other hieroglyphic word processors. 
  - Please note that this can't be changed. I am aware that this might be a bit inconvenient for some projects.
