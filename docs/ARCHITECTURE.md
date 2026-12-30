# Adelasia architecture

Adelasia stores family trees on the user's computer. The native macOS interface uses CPUI and AppKit. On Windows and Linux, React calls Rust commands through Tauri 2. Both interfaces share the SQLite store and the genealogy core.

## Data model

```mermaid
erDiagram
    PERSON ||--o{ NAME : uses
    PERSON ||--o{ FAMILY_MEMBER : joins
    FAMILY ||--o{ FAMILY_MEMBER : includes
    PERSON |o--o{ EVENT : has
    FAMILY |o--o{ EVENT : has
    PLACE |o--o{ PLACE : contains
    PLACE |o--o{ EVENT : hosts
    REPOSITORY |o--o{ SOURCE : holds
    SOURCE ||--o{ CITATION : supports
    PERSON |o--o{ CITATION : has
    EVENT |o--o{ CITATION : has
    FAMILY |o--o{ CITATION : has
    PERSON |o--o{ MEDIA : has
    FAMILY |o--o{ MEDIA : has
    PERSON |o--o{ NOTE : has
    FAMILY |o--o{ NOTE : has
    PERSON |o--o{ TASK : has
```

People, families and places have stable IDs. Family membership records distinguish partners from children and record the relationship type. A person can have multiple names and a living status flag.

Dates retain the original GEDCOM string. When the core recognizes the date, range, qualifier and calendar, it also derives a sort key. The GEDCOM parser keeps the hierarchy, values and links of the original document. Import creates searchable records. Export combines current records with unmapped nodes from the original document where the target format permits.

## Storage and portability

Adelasia 1.0.1 uses SQLite schema version 1. The schema version evolves independently of the application version. Migrations are incremental. Each tree has its own persistent undo history and adjacent backup directory. Managed media paths are relative to the tree. Copy the closed database and its media directory together.

The store indexes lists and links. On macOS, adding a relative saves the person, events and family link as one transaction and one history entry. Linking an existing person checks that the family is still valid and the new link would not create an ancestry cycle. The editor keeps births and deaths as separate GEDCOM events and preserves other event details.

## Interfaces

- **macOS** uses CPUI to draw the tree, connections, portraits and SF Symbols. The layout assigns generations, pairs partners and arranges branches below their families of origin. AppKit hosts MapKit, and an offline index can supply coordinates. The globe uses an orthographic projection and [Natural Earth data](../licenses/GEOGRAPHY.md).
- **Windows and Linux** use a React interface with Canvas for tree connections. Online maps use OpenStreetMap on request. The Tauri command `workspace` dispatches operations to Rust. A mutex serializes access to the open tree. Blocking operations run outside the UI thread.
- **Shared code** lives in [genealogy-core](../crates/genealogy-core) and [src-tauri/src](../src-tauri/src). The native and Tauri interfaces use the same Rust methods to read and write genealogical records.

## Wiki and books

The reader caches the family index while browsing articles. Mutations, imports, switching trees and undo or redo invalidate the cache. [articles.rs](../src-tauri/src/articles.rs) generates the Italian lead, Bio markup, local drafts and HTML books for both interfaces. A name becomes a link only when it matches one person. HTML export escapes user text and generates internal page links.

## Native analysis tools

Reports, charts, kinship paths and statistics use the same records. The database stores saved searches and groups. Chart exports use the edited geometry. Core Text lays out PDF reports. The photo lab can run a local Core ML model while retaining the original image.

## Tests

The [CI workflow](../.github/workflows/ci.yml) builds on macOS, Windows and Linux. Rust integration tests in [lib.rs](../src-tauri/src/lib.rs) exercise conversion, name collisions, reopening, history, HTML export and both GEDCOM versions with temporary files. Each runner can open synthetic archives produced by the other systems to check portraits, family links and Wiki content. Playwright exercises the React interface with simulated Tauri IPC.
