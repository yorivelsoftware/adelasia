<div align="center">
  <img src="src-tauri/icons/icon.png" width="100" alt="Adelasia crest">

# Adelasia

**Explore your family tree, write biographies and turn your research into a book.**

[Download 1.0.2](https://github.com/yorivelsoftware/adelasia/releases/tag/v1.0.2) · [Changelog](CHANGELOG.md) · [Getting started](#getting-started) · [Build from source](#build-from-source) · [Architecture](docs/ARCHITECTURE.md) · [Contributing](CONTRIBUTING.md)

</div>

Adelasia is an open-source genealogy application for macOS, Windows and Linux by **Yorivel Software**. Each tree lives in a local `.oftree` database. You can trace both sides of a family, link events to records and sources, and write an article about each person. No account is required.

![Interactive family tree showing the fictional Valdieri family on macOS](docs/screenshots/tree.png)

## Download

Choose a package from [Adelasia 1.0.2](https://github.com/yorivelsoftware/adelasia/releases/tag/v1.0.2).

| Platform                           | Package                                                                                                                                                                                                                  | Installation                                                                                    |
| ---------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ----------------------------------------------------------------------------------------------- |
| macOS 13 or later on Apple Silicon | [DMG](https://github.com/yorivelsoftware/adelasia/releases/download/v1.0.2/Adelasia-1.0.2-macOS-arm64.dmg) or [ZIP](https://github.com/yorivelsoftware/adelasia/releases/download/v1.0.2/Adelasia-1.0.2-macOS-arm64.zip) | Copy Adelasia to Applications.                                                                  |
| Windows 10 or 11, x64              | [Setup EXE](https://github.com/yorivelsoftware/adelasia/releases/download/v1.0.2/Adelasia-1.0.2-Windows-x64-Setup.exe)                                                                                                   | Run the installer. WebView2 is required.                                                        |
| Ubuntu 24.04 or compatible, amd64            | [DEB](https://github.com/yorivelsoftware/adelasia/releases/download/v1.0.2/adelasia_1.0.2_amd64.deb)                                                                                                                     | Run `sudo apt install ./adelasia_1.0.2_amd64.deb` in the download directory.                    |
| Linux, x86-64                      | [AppImage](https://github.com/yorivelsoftware/adelasia/releases/download/v1.0.2/Adelasia-1.0.2-x86_64.AppImage)                                                                                                          | Make the file executable. GTK 3, WebKitGTK 4.1, libsoup 3 and glibc 2.39 or later are required. |

The Mac build is signed locally and has not been notarized. The Windows and Linux packages are built on GitHub Actions runners. The Windows installer is unsigned. The packaged binaries were checked for integrity. Installation and launch on Windows and Linux have not been tested.

## Getting started

1. **Open a family tree.** Create an empty tree, open an existing `.oftree` file or save an editable copy of the fictional [Valdieri family](samples/).
2. **Bring in your research.** Choose **Import GEDCOM** on the start screen to convert a file into a new tree. Choose an unused destination name. Importing while a tree is open adds records to that tree.
3. **Explore a branch.** Drag the background, zoom in and select a portrait. Center the tree on another person to continue along their branch.
4. **Write a biography.** Open **AdelasiaWiki → Edit article**. The introduction uses recorded events, occupation and nationality. Write your own paragraphs below it. Use `== Education ==` for a heading or `[[Ada Valdieri|Ada]]` for an internal link. Ambiguous names remain plain text.
5. **Create a family book.** Choose a title, generate the book and browse its alphabetical index. **Export HTML** creates a self-contained copy with portraits, internal links and sources that you can read offline.

![AdelasiaWiki in the Tauri interface with a sample Italian biography](docs/screenshots/tauri-wiki.png)

## Platform features

| Feature             | macOS                                                                     | Windows and Linux                                                             |
| ------------------- | ------------------------------------------------------------------------- | ----------------------------------------------------------------------------- |
| Interface           | Native CPUI and AppKit                                                    | Tauri 2 and React                                                             |
| Interactive tree    | Zoom, pan, selection, collapsible branches, perspective views and an entire-tree view          | Zoom, pan, focused generations and an entire-tree view |
| AdelasiaWiki        | Visual editor, wikitext, local drafts, Gemini and custom LLMs             | Wikitext, formatting toolbar, preview and local drafts                        |
| Family book         | Searchable index, page navigation and HTML export                         | Same features                                                                 |
| GEDCOM              | Import and export 5.5.1 and 7.0, local GEDCOM X import                    | Import and export 5.5.1 and 7.0                                               |
| Maps                | MapKit and an offline globe                                               | OpenStreetMap birthplaces on request                                          |
| Interface languages | English, Italian, French, Polish, Russian, German, Spanish and Portuguese | English and Italian                                                           |

Generated introductions and local drafts follow the interface language. Saved text stays in its original language. The [macOS guide](docs/MACOS.md) covers the native charts, research tools, reports and photo lab.

[Library](docs/screenshots/library.png) · [Person profile](docs/screenshots/people.png) · [Wiki](docs/screenshots/wiki.png) · [Family book](docs/screenshots/book.png) · [Statistics](docs/screenshots/statistics.png) · [Globe](docs/screenshots/globe.png)

## Moving and backing up a tree

Close the tree before copying it. Keep the database and its media directory together, with their original names.

```text
Valdieri.oftree          People, relationships, events, Wiki articles and history
Valdieri.oftree.media/   Managed photos and documents, when present
Valdieri.oftree.backup/  Local backup snapshots
```

Open the copied database on the destination computer. Adelasia rebuilds the book from the current articles. To restore a backup, copy the database and media directory from the same snapshot to a new location. Keep a separate backup on another device.

### GEDCOM exchange

Import accepts UTF-8 and ANSEL files up to 256 MiB. Export writes UTF-8 and puts managed attachments in a neighboring `.ged.media/` directory. Keep that directory with the GEDCOM file. Imported external media references remain references. Review conversion warnings, especially for dates and calendars. The parser preserves unknown tags when the target format allows it.

The custom tags `_OFT_WIKI`, `_OFT_ACTIVITY` and `_OFT_NATIONALITY` preserve article text, occupation and nationality. Other programs may ignore these extensions. Use the original tree and media directory when moving between Adelasia installations.

**Privacy** — Books and GEDCOM exports can include living people, notes and sources. Review the contents before sharing. Local drafts work offline. Online maps and remote writing assistants send data to the selected provider when used.

## Build from source

Install Git, Node.js 24 with npm, stable Rust with Cargo and the [Tauri 2 prerequisites](https://v2.tauri.app/start/prerequisites/) for your platform.

| Platform | Development tools                                                                                          |
| -------- | ---------------------------------------------------------------------------------------------------------- |
| macOS    | Xcode Command Line Tools                                                                                   |
| Windows  | Visual Studio Build Tools with Desktop development with C++, Windows SDK, Rust MSVC toolchain and WebView2 |
| Linux    | C/C++ toolchain, pkg-config, WebKitGTK 4.1, GTK, librsvg and AppIndicator development packages             |

On Ubuntu 24.04, install the system packages with

```sh
sudo apt-get update
sudo apt-get install -y build-essential pkg-config libssl-dev libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev patchelf
```

Clone the repository and start a development build.

```sh
git clone https://github.com/yorivelsoftware/adelasia.git
cd adelasia
npm ci
npm run tauri dev
```

macOS uses CPUI by default. To try the Tauri interface on a Mac, run `npm run tauri dev -- -- -- --web` or start the compiled binary with `target/release/bundle/macos/Adelasia.app/Contents/MacOS/adelasia --web`. Local files are accessed through the Rust process.

### Packaging

Run the appropriate command on the target operating system.

| Platform | Command                                         | Output under `target/release/bundle/` |
| -------- | ----------------------------------------------- | ------------------------------------- |
| macOS    | `npm run tauri build -- --bundles app`          | `macos/Adelasia.app`                  |
| Windows  | `npm run tauri build -- --bundles nsis`         | `nsis/*.exe`                          |
| Linux    | `npm run tauri build -- --bundles deb,appimage` | `deb/*.deb` and `appimage/*.AppImage` |

The [GitHub Actions workflow](.github/workflows/ci.yml) builds on three runners and attaches packages to successful runs. You can also start it from **Actions → Build and test → Run workflow**.

## How it works

The main language is **Rust**. Both interfaces share the data model, SQLite transactions, biography generation, book export and GEDCOM engine. The `native-mac` Cargo feature enables CPUI and Apple frameworks on macOS. Tauri uses WebView2 on Windows and WebKitGTK on Linux.

| Path                                                                            | Responsibility                                                            |
| ------------------------------------------------------------------------------- | ------------------------------------------------------------------------- |
| [crates/genealogy-core](crates/genealogy-core)                                  | Genealogical types, dates, GEDCOM parsing and conversion                  |
| [store.rs](src-tauri/src/store.rs) and [migrations](src-tauri/migrations)       | SQLite via rusqlite, transactions, undo history, media and backups        |
| [family_graph.rs](src-tauri/src/family_graph.rs)                                | Loading relatives and families around a focal person                      |
| [index.rs](src-tauri/src/index.rs) and [articles.rs](src-tauri/src/articles.rs) | Relationship index, biographies, sources and HTML export                  |
| [native_app.rs](src-tauri/src/native_app.rs) and [macos](src-tauri/macos)       | Native CPUI interface and Objective-C integrations                        |
| [lib.rs](src-tauri/src/lib.rs) and [api.ts](src/api.ts)                         | Rust commands and the TypeScript client                                   |
| [src](src)                                                                      | React 19, TypeScript, Vite, Tailwind CSS, Canvas tree, editors and reader |

See [Architecture](docs/ARCHITECTURE.md) for the data model and [Contributing](CONTRIBUTING.md) for the test commands. To test Rust without CPUI on a Mac, run `cargo test --workspace --locked --no-default-features -- --test-threads=1`. For additional GEDCOM files, set `OFT_REFERENCE_GEDCOM` to a platform-separated list of local paths and run `cargo test -p genealogy-core roundtrips_external_reference_documents -- --ignored`.

## License

Adelasia is developed by **Yorivel Software** under the [GNU AGPL-3.0-only](LICENSE). See [third-party notices](licenses/) and the [Code of Conduct](CODE_OF_CONDUCT.md).
