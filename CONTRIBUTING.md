# Contributing to Adelasia

Create a branch for your change. In your pull request, explain the use case, the behavior you expect and how you tested the change. Include the operating system and interface you used.

## Protect family data

Use the [sample trees](samples/) or a fictional family to reproduce issues. Keep personal information out of reports, screenshots and test fixtures. Check logs for local paths before posting them.

## Development guidelines

- Keep genealogical types, date handling and GEDCOM parsing in the Rust core.
- Add database changes as numbered migrations. Include a test that opens a tree created with the previous schema.
- Update the translations for the interface you change. Check keyboard navigation, visible focus, light and dark themes, and high contrast where supported.
- For a format change, test a save, reopen and GEDCOM round trip with the same sample.

## Checks

Run these commands from the repository root. See the [build instructions](README.md#build-from-source) for prerequisites.

```sh
npm ci
npm test
npm run lint
npm run build
npx playwright install chromium
npm run test:e2e
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked -- --test-threads=1
```

Contributions are distributed under the [GNU AGPL-3.0-only](LICENSE). Please follow the [Code of Conduct](CODE_OF_CONDUCT.md).
