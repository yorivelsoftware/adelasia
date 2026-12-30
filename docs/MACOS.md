# Adelasia for macOS

[Back to the project](../README.md)

## Library and files

**My family trees** lists recent projects. Choose **New tree** or open an existing file. **Open sample** displays the fictional Valdieri family. Choose **Save sample** to edit a copy.

Choose English, Italian, French, Polish, Russian, German, Spanish or Portuguese in the language menu. Adelasia stores the language and up to 20 recent paths in `~/Library/Application Support/Adelasia/library.json`. Removing an item from the list leaves the files on disk. Some technical messages remain in Italian or English. Report headings have a separate language setting.

**Import GEDCOM** on the start screen creates a new `.oftree` file. Choose an unused destination name to preserve existing trees. **GEDCOM files → Import GEDCOM** in an open tree adds records to the current database. **Export GEDCOM** supports versions 5.5.1 and 7.0. You can paste the full path of a tree or GEDCOM file into the open-by-path dialog. Conversion in the same folder adds a number if the destination already exists. The new-folder export option keeps each GEDCOM export and its attachments together.

## Interactive tree

Select a portrait or a couple's link to open the inspector. Double-click a person to explore that branch. Drag the background or use the arrow keys to pan. Use the zoom buttons or pinch on a trackpad. **Fit** brings all visible nodes into view.

The portrait menu lets you collapse or expand a person's ancestors and descendants. Expanding all branches restores the view without changing relationships. Partners share a connection point for their children. Dashed lines mark adoptive, step and foster relationships. Choose a front, raised or oblique view at the bottom of the window.

The all-branches view loads up to 256 people and 220 families connected to the focal person. Center another branch to continue beyond that limit. You can also limit the view to three, six or eight levels.

### Add a relative

Right-click a portrait to edit a person or add a parent, aunt, uncle or child. Create a person or search for an existing record. For an aunt or uncle, choose the parent's side of the family. Undo restores the previous person, events, newly created places and family relationship as a single operation.

Enter a full date such as `08/02/1888` in day/month/year order, a year or a GEDCOM date. For a birthplace or place of death, type `Milano` and choose the matching city. Suggestions include places from the tree, Italian municipalities and cities worldwide. The local index works offline. Selecting a result associates its location with the map. You can also enter a historical place as free text.

Use the portrait menu or inspector to copy a profile photo into the tree. When no photo is available, the app uses SF Symbols in blue, pink or gray according to the person's recorded sex.

## AdelasiaWiki

Choose **Open Wiki** from the portrait menu. An article includes the portrait, vital details, relatives, events and sources. The documents section collects citations, sources, notes and attachments linked to the person or their events. Select a reference to open its record.

Choose **Edit article** to enter an occupation, nationality and biography. The introductory sentence updates independently of your paragraphs. Use headings such as `== Education ==` and links such as `[[Ada Valdieri]]` or `[[Ada Valdieri|Ada]]`. Names with multiple matches remain plain text. **Export Bio** writes the main fields of the [Italian Bio template](https://it.wikipedia.org/wiki/Template:Bio) and your text to a file. The article stays in the tree. GEDCOM stores the extra fields in `_OFT_WIKI`, `_OFT_ACTIVITY` and `_OFT_NATIONALITY`.

The visual editor opens an AppKit sheet. Select text to apply bold, italics, a heading, a paragraph or a link. Apply the changes to the draft, then choose **Save article**. You can also edit wikitext directly.

### Writing assistant

The assistant uses the interface language. The reader hides redundant biography headings and exact matches for common birth and death sentences already covered by the introduction. Saved wikitext remains available for editing. The local option builds a draft from recorded events using rules and works offline. Google Gemini accepts an API key and a model name. A custom LLM can use a Chat Completions endpoint such as `http://127.0.0.1:11434/v1/chat/completions` if you run a compatible server on your Mac. Enter the full URL, model and any required key. Remote servers require HTTPS.

**Send prompt** submits the prompt, selected model and service credentials to the chosen provider. The initial prompt includes the current article text, including unsaved edits, along with biographical details, events and source references. Remove sensitive information before sending. Keys remain in memory for the tree session. Review dates, claims and links in the proposed draft. For an existing article, choose **Replace text** to apply a model rewrite to the editor. **Save article** commits the edit to the tree. Choose **Cancel** to discard it. Local drafts append new lines only.

### Family book

Choose a title and select **Generate book**. Browse articles by surname and given name with the arrows or searchable index. HTML export creates a self-contained copy with portraits, internal links and sources. Check entries for living people and private notes before sharing.

## Research and visualization

- **Duplicates** suggests matching names while ignoring accents, punctuation and case. You can compare two records manually and switch the primary record. Merging preserves events from both people. Check conflicting dates and people with the same name. Merges can be undone.
- **Maps** uses MapKit for pins, density and satellite views. Filter events by period and compare counts or average ages. The place editor supports historical names, alternate languages, categories and administrative hierarchies. Apple Maps searches send the query to Apple. See [geographic data](../licenses/GEOGRAPHY.md).
- **Globe** displays places on an offline Earth. Drag to rotate and use the wheel, trackpad or buttons to zoom up to 128×. Double-click to center a location and double the zoom. **Full globe** resets the scale. The migration view orders recorded births, residences, departures, arrivals and deaths by date. Arcs connect documented locations and may differ from actual travel routes.
- **Charts** includes ancestors, descendants, hourglass, double ancestry, fan, kinship and genogram views. **Edit chart** lets you move, rename or hide nodes and change colors and type size. Export SVG or PDF and print across multiple sheets.
- **Timeline and statistics** filter dated events by type and period. Group births and deaths by sex and periods of 1, 5, 10, 25 or 50 years. Empty periods are omitted. Hover for counts and export SVG charts or CSV tables. Additional views cover names, average ages, marriages and research progress.
- **Reports** export HTML, CSV and PDF. Choose the title, color, heading language and optional crest, portrait or chart. Record content retains its original language.
- **Filters and groups** combine rules for people, families, places, sources and tasks. Separate alternatives with `|` and use ranges such as `1880..1900` for birth years. Save filters and groups in an open tree.
- **Photo lab** saves a local PNG copy. Adjust contrast, improve document readability and reduce noise or fine scratches. Compatible Core ML models can use image input and output. DDColor Tiny uses `image` and `ab_channels`. To include [DDColor Tiny](https://huggingface.co/mlboydaisuke/DDColor-Tiny-CoreML) in a build, copy the package to `Adelasia.app/Contents/Resources/Models/DDColor_Tiny.mlpackage` with its Apache 2.0 license and notice before signing.
- **FamilySearch GEDCOM X import** reads people, main relationships and facts from a local JSON file. Live access requires approval through the [FamilySearch developer program](https://developers.familysearch.org/main/docs/getting-started).

[Library](screenshots/library.png) · [Book](screenshots/book.png) · [Tree](screenshots/tree.png) · [Wiki](screenshots/wiki.png) · [Statistics](screenshots/statistics.png) · [Globe](screenshots/globe.png)
