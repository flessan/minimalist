# AUR binary package

The release workflow publishes `minimalist-bin` automatically after creating a GitHub Release.

The AUR recipe is generated from `PKGBUILD.template` using the exact release version, package release number, and SHA-256 checksum of the versioned root-filesystem archive. It generates `.SRCINFO` with `makepkg --printsrcinfo` on the Arch Linux runner, then pushes both files to:

`ssh://aur@aur.archlinux.org/minimalist-bin.git`

Users install this fallback package with:

```sh
yay -S minimalist-bin
```

It installs the prebuilt files from GitHub Releases and does not run the Rust compiler. The preferred installation path keeps the exact package name `minimalist` through the signed Pacman repository hosted on GitHub Pages.

See [Distribution and release operations](../../docs/DISTRIBUTION.md) for the one-time GitHub Actions secrets, variables, signing-key setup, AUR SSH-key setup, and first-release checklist.

AUR packages are build recipes, not binary repositories. The `-bin` suffix follows the Arch AUR submission guidelines for prebuilt deliverables when source is available.
