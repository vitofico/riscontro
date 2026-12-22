# Contributing to Riscontro

Open an [issue](https://github.com/vitofico/riscontro/issues) for bugs, source corrections and feature proposals. Discuss large changes first. Follow [SECURITY.md](SECURITY.md) for private reports. Please be respectful and specific when discussing coverage and disputed facts.

## Development

Use stable Rust, Node 24, npm, Chrome and PostgreSQL 17. Start the database and app as described in the [README](README.md). Run npm run dev --prefix web for hot reload while the Rust server runs. Keep both lockfiles committed.

Before submitting, run the checks in [operations](docs/operations.md). Keep Italian, Spanish and English labels together. Check keyboard navigation and mobile widths. Use invented reports in tests. For source proposals document free access, usage limits, language, reporting origin and removal policy in [the catalogue](docs/sources.md). Never commit live responses, credentials or reader data.

## Contributor agreement

Before merging an outside contribution the maintainer checks the [Contributor License Agreement](CLA.md). Sign by posting this exact plain-text comment on your pull request.

```
I have read the Riscontro Contributor License Agreement and I hereby sign the CLA
```

The public code is licensed under AGPL-3.0-only. The agreement also permits the maintainer to offer other licensing terms. Please read it before contributing.
