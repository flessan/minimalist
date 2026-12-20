# Distribution and release operations

Minimalist has two binary distribution paths. Both are built by GitHub Actions on an Arch Linux runner; users do not need Rust or Cargo to install them.

## 1. Preferred: signed Pacman repository

The release workflow builds the native `minimalist` Arch package, signs the package and repository database, publishes GitHub Release assets, and deploys the current package database to GitHub Pages.

After the first successful release, add the repository on an Arch-based system:

```sh
curl -fsSLo /tmp/minimalist.gpg https://flessan.github.io/minimalist/minimalist.gpg
sudo pacman-key --add /tmp/minimalist.gpg
sudo pacman-key --lsign-key PACMAN_SIGNING_KEY_FINGERPRINT
```

Replace `PACMAN_SIGNING_KEY_FINGERPRINT` with the fingerprint configured in the repository Actions variable. Then add this block to `/etc/pacman.conf`, preferably above the official repositories:

```ini
[minimalist]
SigLevel = Required
Server = https://flessan.github.io/minimalist/repo/$arch
```

Synchronize with a full system upgrade and install:

```sh
sudo pacman -Syu minimalist
```

Future updates arrive through the normal package upgrade command:

```sh
yay -Syu
```

The package name remains `minimalist`, so the requested `yay -S minimalist` command resolves to this repository once it is configured.

## 2. AUR fallback: minimalist-bin

The workflow also generates and pushes a binary AUR recipe named `minimalist-bin`. It downloads a versioned root-filesystem archive from the GitHub Release, verifies its SHA-256 checksum, and packages the already-compiled files. It does not compile Rust locally.

```sh
yay -S minimalist-bin
```

The `-bin` suffix is intentional: Arch's AUR submission guidelines require it for prebuilt deliverables when source is available. The AUR contains a PKGBUILD recipe, not the resulting binary package.

## Release process

1. Update `Cargo.toml` and `packaging/arch/PKGBUILD` to the same application version.
2. Commit and push the release-ready code to `main`; wait for the CI workflow to pass.
3. Create and push a matching version tag, for example `v0.6.2`.
4. The release workflow builds and tests the native package, smoke-tests the installed files, signs the package and repository database, creates/updates the GitHub Release, deploys GitHub Pages, and pushes the generated AUR `PKGBUILD` plus `.SRCINFO`.

The workflow only supports `x86_64` for the first production release. Do not advertise `aarch64` until a native ARM64 build and install test are added.

## One-time GitHub repository configuration

Open **Settings → Pages** and select **GitHub Actions** as the publishing source.

Open **Settings → Secrets and variables → Actions**.

### Required Actions secrets

- `PACMAN_SIGNING_PRIVATE_KEY`: armored private OpenPGP key dedicated to signing Minimalist packages and the repository database. Create a dedicated key with no passphrase; GitHub encrypts the Actions secret at rest. Never commit or disclose this private key.
- `AUR_SSH_PRIVATE_KEY`: a dedicated, passphrase-free Ed25519 private SSH key whose public key is registered in the AUR account. This key is only for the automated AUR upload.

### Required Actions variables

- `PACMAN_SIGNING_KEY_ID`: full fingerprint of the dedicated package-signing key.
- `AUR_COMMIT_NAME`: author name to use for commits pushed to AUR.
- `AUR_COMMIT_EMAIL`: email address to use for commits pushed to AUR.

The workflow pins the AUR Ed25519 host fingerprint published by Arch Linux and verifies it before connecting. No GitHub token secret is needed: the workflow uses the automatically provided `GITHUB_TOKEN` with job-scoped permissions.

## Create a dedicated package-signing key

Run this on your own machine. It does not compile the application:

```sh
gpg --batch --pinentry-mode loopback --passphrase '' \
  --quick-generate-key "Minimalist Package Signing <minimalist-packages@users.noreply.github.com>" ed25519 sign 2y
```

Find its full fingerprint:

```sh
gpg --with-colons --list-secret-keys "Minimalist Package Signing" \
  | awk -F: '$1 == "fpr" { print $10; exit }'
```

Put that full fingerprint in the `PACMAN_SIGNING_KEY_ID` Actions variable.

Copy the complete output of this command into the `PACMAN_SIGNING_PRIVATE_KEY` Actions secret:

```sh
gpg --armor --export-secret-keys "Minimalist Package Signing"
```

The matching public key is exported by the release workflow and published as `minimalist.gpg`. The private key must remain in GitHub Secrets and your private backup only.

## Create a dedicated AUR Actions key

Use a separate key for automation; do not reuse the personal key if it has a passphrase:

```sh
ssh-keygen -t ed25519 -C "github-actions-minimalist-aur" \
  -f ~/.ssh/minimalist-aur-actions -N ""
cat ~/.ssh/minimalist-aur-actions.pub
```

Add the complete public key to **AUR → My Account → SSH Public Keys**. Then copy the complete output of this command into the `AUR_SSH_PRIVATE_KEY` Actions secret:

```sh
cat ~/.ssh/minimalist-aur-actions
```

Never paste the private key in chat, issues, commits, or workflow logs. If the key is exposed, revoke it from AUR and replace the Actions secret.

## First-release checklist

- [ ] CI passes on the commit intended for release.
- [ ] GitHub Pages source is set to **GitHub Actions**.
- [ ] `PACMAN_SIGNING_PRIVATE_KEY` secret is present.
- [ ] `PACMAN_SIGNING_KEY_ID` variable contains the matching full fingerprint.
- [ ] `AUR_SSH_PRIVATE_KEY` secret is present and its public key is registered in AUR.
- [ ] `AUR_COMMIT_NAME` and `AUR_COMMIT_EMAIL` variables are present.
- [ ] The `minimalist-bin` package name is available in AUR.
- [ ] Tag matches both `Cargo.toml` and `packaging/arch/PKGBUILD`.

Once these are configured, push the matching tag. The workflow does the compilation and AUR publishing; no local `makepkg` build is required.
