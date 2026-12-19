# AUR packaging

This directory contains the stable Arch User Repository packaging files for
[flessan/minimalist](https://github.com/flessan/minimalist).

The package is version `0.6.1` and pins its source to the squash-merged
commit in `PKGBUILD`. It builds from source with Rust, runs the Rust test
suite, and installs the application, Hyprland launcher, license, and docs.

## Build locally

On Arch Linux or CachyOS, install the standard build tools, then run
`makepkg` as a normal user (not with `sudo`):

```sh
sudo pacman -S --needed base-devel
makepkg -Csi
```

Regenerate package metadata after changing `PKGBUILD`:

```sh
makepkg --printsrcinfo > .SRCINFO
```

## First AUR upload

AUR write access requires an AUR account and an SSH public key added to that
account. Clone the empty package repository, then copy only `PKGBUILD` and
`.SRCINFO` into it:

```sh
git -c init.defaultBranch=master clone ssh://aur@aur.archlinux.org/minimalist.git
cp PKGBUILD .SRCINFO minimalist/
cd minimalist
makepkg --printsrcinfo > .SRCINFO
git add PKGBUILD .SRCINFO
git commit -m "Initial upload"
git push
```

For subsequent releases, update `pkgver` and `_commit` in `PKGBUILD`,
regenerate `.SRCINFO`, increment `pkgrel` only for packaging-only changes,
then commit and push to the AUR repository.
