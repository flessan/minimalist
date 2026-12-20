# Minimalist Pacman repository

This directory is deployed to GitHub Pages by `.github/workflows/release.yml`.

The published repository URL is:

`https://flessan.github.io/minimalist/repo/$arch`

The workflow publishes the current x86_64 `minimalist` package, detached package signature, signed repository database, and public package-signing key. Users must import and locally sign the public key before configuring pacman with `SigLevel = Required`.

See [Distribution and release operations](../../docs/DISTRIBUTION.md) for client setup and release maintenance.
