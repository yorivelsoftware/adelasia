# Adelasia changelog

## 1.0.2 (2026-12-31)

- Select **Entire tree** on macOS, Windows or Linux to display all people and family links, including disconnected branches and people without family links.
- Use **Fit tree** to see the full chart, then zoom in to read names and dates. The existing generation controls still allow a focused view.
- Verified full-tree loading with the synthetic Rinaldi GEDCOM containing 992 people across 16 generations.

## 1.0.1 (2026-12-30)

This patch improves AdelasiaWiki and language switching. Existing `.oftree` files use the same schema as 1.0.0.

### AdelasiaWiki and family books

- The reader and HTML export now skip redundant biography headings and common standalone birth and death sentences that match the introduction. Saved wikitext stays intact. Sentences with extra details or conflicting dates remain visible.
- Local drafts omit birth and death details already covered by the introduction. Inserting a local draft again skips identical lines.
- On macOS, the writing assistant includes the current editor text in the prompt, including unsaved edits. Review the prompt before sending it to Gemini or a custom provider. Review the proposed rewrite, choose **Replace text**, then **Save article** to commit it to the tree.
- The Mac editor filters duplicate lines and redundant biography headings from generated drafts. An empty rewrite cannot replace an existing article.

### Languages

- Generated introductions, dates, event labels and local drafts follow the interface language. The Mac app also localizes family narratives and assistant prompts. Names and user-written text stay in their original language.
- Fixed untranslated labels in the Mac family tree, place search, record editor, timeline, photo tools and statistics. Reports start in the interface language and can use a separate language.
- The Italian Wikipedia Bio export retains its Italian field names and month names.

### Platforms

- macOS 13 or later on Apple Silicon, with DDColor Tiny included.
- Windows 10 and 11 on x64, with Microsoft Edge WebView2.
- Linux x86-64, as a Debian package and an AppImage requiring GTK 3 and WebKitGTK 4.1.
