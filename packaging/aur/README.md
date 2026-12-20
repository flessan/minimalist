# AUR packaging

This directory contains the AUR recipe for
[flessan/minimalist](https://github.com/flessan/minimalist).

## Uploading the recipe

You do **not** need to run `makepkg` or compile the application to publish
this recipe. The repository already contains both required files:
`PKGBUILD` and `.SRCINFO`. GitHub Actions separately validates the recipe
and builds a test package on an Arch Linux runner.

After configuring your AUR SSH key, run these commands from your projects
directory:

```sh
git -c init.defaultBranch=master clone ssh://aur@aur.archlinux.org/minimalist.git minimalist-aur
cp minimalist/packaging/aur/PKGBUILD minimalist-aur/
cp minimalist/packaging/aur/.SRCINFO minimalist-aur/
cd minimalist-aur

git config user.name "YOUR_AUR_USERNAME"
git config user.email "YOUR_AUR_EMAIL"

git add PKGBUILD .SRCINFO
git commit -m "Initial upload"
git push -u origin master
```

The empty-repository warning during the initial clone is expected. The AUR
accepts the recipe files, not the generated `.pkg.tar.zst` package.

## Important: AUR installation behavior

AUR distributes build recipes, not prebuilt binary packages. With the current
source-based `PKGBUILD`, users installing with `yay -S minimalist` will
compile the Rust application on their own machine. GitHub Actions builds and
tests the recipe for validation, but that does not turn the AUR entry into a
binary repository.

The CI workflow also uploads a prebuilt test package artifact for convenient
manual installation. That artifact is separate from the AUR upload and is
retained for 14 days.

## Updating the package

When publishing a new upstream version, update `pkgver` and the pinned
`_commit` in `PKGBUILD`, regenerate `.SRCINFO` with
`makepkg --printsrcinfo > .SRCINFO`, then commit and push both files. This
metadata-generation command does not compile the application.
