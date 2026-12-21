# Contributing

## Development host

Primary development in this project has been on Linux. Windows 10/11 x64 is the product target. Prefer changes that keep Linux unit tests green and that do not invent Windows results when Windows APIs are unavailable.

## Checks before a pull request

```bash
npm install
npm run typecheck
npm run lint
npm run test
npm run build
cargo test --workspace
```

On Windows CI, `.github/workflows/windows.yml` runs the npm checks and `cargo test`. Release packaging uses `.github/workflows/windows-release.yml`.

## Rules of thumb

- Do not add fake threat detections, fake “clean machine” claims, or invented store/donation links.
- Do not delete failing tests to make CI green.
- Prefer confirmation gates before any delete or original-file removal.
- Keep commit messages free of Cursor / Co-authored-by attribution unless a human author intentionally adds their own trailer.
