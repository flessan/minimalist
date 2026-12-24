
<div align="center">

<img style="width: 324px" src="https://raw.githubusercontent.com/flessan/minimalist/refs/heads/main/docs/images/logo.svg">

</div>

> [!NOTE]
> **Minimalist** adalah klien Todoist berbasis terminal untuk Linux. Dibangun dengan **Rust**, **Ratatui**, **Crossterm**, **Tokio**, dan **SQLite**. Tampilan dibuka dari cache, lalu diperbarui dari Todoist. Perubahan task membutuhkan koneksi, tidak ada antrean edit offline.

<img width="1918" height="1198" alt="gambar" src="https://github.com/user-attachments/assets/c114cde0-bbdf-471e-a70c-3c34c10cf765" />

---

## 📑 Daftar Isi

- [Main README.md](./README.md)
- [Instalasi Arch Linux dan turunannya](#-instalasi-arch-linux-dan-turunannya)
- [Autentikasi](#-autentikasi)
- [Pengaturan dan data](#-pengaturan-dan-data)
- [Pemakaian](#-pemakaian)
- [Autostart Hyprland (opsional)](#-autostart-hyprland-opsional)
- [Troubleshooting](#-troubleshooting)
- [Tautan](#-tautan)

---

## 📦 Instalasi Arch Linux dan turunannya

### Rekomendasi: repository binary resmi

Minimalist menyediakan repository `pacman` bertanda tangan. GitHub Actions membangun paket di runner Arch Linux dan menerbitkannya melalui GitHub Pages. Setelah repository ditambahkan sekali, instal dan perbarui seperti paket biasa:

```sh
yay -Syyu minimalist
```

> [!TIP]
> Lihat [panduan distribusi](docs/DISTRIBUTION.md) untuk impor kunci, konfigurasi `/etc/pacman.conf`, setup GitHub Pages, serta proses release. Tidak perlu memasang Rust/Cargo atau menjalankan `makepkg` di laptop untuk jalur ini.

### Alternatif: AUR binary

Workflow release juga menerbitkan recipe AUR `minimalist-bin`. Package ini mengambil binary yang sama dari GitHub Releases, memverifikasi SHA-256, dan **tidak** mengompilasi Rust di perangkat pengguna:

```sh
yay -S minimalist-bin
```

> [!NOTE]
> AUR memerlukan akhiran `-bin` untuk prebuilt deliverables saat source tersedia. AUR menyimpan *recipe*, bukan binary package.

### Pengembangan: kompilasi lokal

Untuk mengembangkan source, gunakan:

```sh
sudo pacman -Syu --needed base-devel git rust
git clone https://github.com/flessan/minimalist.git
cd minimalist
(cd packaging/arch && makepkg -Csi)
minimalist --version
```

> [!CAUTION]
> Jalankan `makepkg` sebagai pengguna biasa, **bukan** dengan `sudo`. Build lokal tidak diperlukan untuk pengguna repository binary.

<details>
<summary>🧰 <strong>Perbandingan tiga jalur instalasi</strong></summary>

| Jalur | Kompilasi? | Kapan dipilih |
|:---|:---:|:---|
| Repository binary resmi | ❌ | Pengguna umum, ingin update otomatis |
| AUR `minimalist-bin` | ❌ | Sudah pakai AUR, ingin paket prebuilt |
| Build lokal `makepkg` | ✅ | Kontributor / pengembang source |

</details>

---

## 🔐 Autentikasi

Pada peluncuran pertama, Minimalist membuka layar koneksi Todoist secara otomatis.

1. Tekan `O` untuk membuka [Todoist Developer Settings](https://app.todoist.com/app/settings/integrations/developer).
2. Di Todoist, salin API token milik akunmu.
3. Kembali ke terminal, tekan `P`, lalu paste token.
4. Tekan **Enter** untuk memverifikasi dan menyimpan token, atau **Shift+Enter** untuk memverifikasi dan memakainya hanya pada sesi ini. Jika terminal tidak membedakan Shift+Enter, gunakan **F2**.

> [!WARNING]
> Token **tidak ditampilkan** saat diketik atau dipaste.

Mode **Enter** menyimpan token di `$XDG_CONFIG_HOME/minimalist/token` (default `~/.config/minimalist/token`) dengan permission `0600`, direktori aplikasi memakai `0700`. Token aktif hanya dimuat ke memori dan tidak disimpan ke SQLite atau `preferences.json`.

Mode **Shift+Enter** adalah **session-only login**:

- Token diverifikasi dan digunakan hanya selama Minimalist berjalan.
- Backend sementara dilepas saat aplikasi keluar.
- Token **tidak** ditulis ke file atau SQLite.
- Cache task dan preferensi tetap ada.
- Token tersimpan yang sudah ada tidak diubah.
- Ini **bukan** `--purge` dan tidak mencabut token dari Todoist.

Peluncuran berikutnya langsung menggunakan token tersimpan. Untuk mengganti atau menghubungkan ulang akun, jalankan:

```sh
minimalist --connect
```

Di menu **Account** atau **Settings → Account**, pilih **Forget saved token** untuk menghapus file token lokal dan memutus koneksi sesi. Cache task tetap disimpan. Tindakan ini tidak mencabut token dari server Todoist, cabut token di pengaturan akun Todoist bila token juga perlu dinonaktifkan di sana.

> [!IMPORTANT]
> Environment variable `TODOIST_API_TOKEN` tetap didukung dan memiliki **prioritas di atas file token**. Hapus override dari sesi shell dengan `unset TODOIST_API_TOKEN` agar token tersimpan yang digunakan.

Untuk menghapus seluruh konfigurasi, preferensi, token, cache, dan data lokal Minimalist secara eksplisit:

```sh
minimalist --purge
```

Perintah meminta konfirmasi. Gunakan `minimalist --purge --yes` hanya saat memang ingin melewati prompt.

> [!NOTE]
> Menghapus paket dengan Pacman **tidak** otomatis menghapus data di direktori home, data pengguna sengaja dipertahankan agar uninstall atau upgrade tidak menghilangkan task cache dan preferensi tanpa persetujuan.

<details>
<summary>🔑 <strong>Ringkasan perilaku penyimpanan token</strong></summary>

| Mode | Ditulis ke disk? | Bertahan setelah keluar? | Lokasi |
|:---|:---:|:---:|:---|
| Enter | ✅ | ✅ | `~/.config/minimalist/token` (0600) |
| Shift+Enter / F2 | ❌ | ❌ | Hanya memori |
| `TODOIST_API_TOKEN` env | ❌ | - | Prioritas tertinggi |

</details>

---

## ⚙️ Pengaturan dan data

`minimalist --generate-config` membuat konfigurasi awal tanpa menimpa file yang sudah ada. Prioritas:

1. `./minimalist.toml`
2. `$XDG_CONFIG_HOME/minimalist/config.toml` (default `~/.config/minimalist/config.toml`)
3. Default bawaan

Contoh parsial:

```toml
[ui]
default_project = "today" # inbox, tomorrow, upcoming, atau nama project
sidebar_width = 26
mouse_enabled = true
layout = "auto"
show_preview = true
preview_width = 36
show_status_bar = true
show_footer = true
icon_mode = "unicode"

[sync]
auto_sync_interval_minutes = 5 # 0 mematikan timer, bukan sync awal

[display]
date_format = "%d/%m/%Y"
time_format = "%H:%M"
show_labels = true
show_project_colors = true
```

> [!TIP]
> Format mengikuti Chrono, misalnya `%I:%M %p` untuk jam 12. Warna project diterapkan pada ikon sidebar, bukan seluruh baris. Lihat [referensi konfigurasi](docs/CONFIGURATION.md).

Cache ada di `${XDG_DATA_HOME:-~/.local/share}/minimalist/minimalist.db` (mode `0600` di Unix).

**Migrasi dari `terminalist`:** Saat tujuan belum ada, `terminalist/config.toml` di root konfigurasi XDG disalin dan `terminalist/terminalist.db` di root data XDG disalin memakai snapshot SQLite.

> [!WARNING]
> Tutup aplikasi lama sebelum migrasi. File lama tetap ada dan mungkin mengandung token. Periksa hasil migrasi sebelum mengarsipkannya secara aman. File lokal `./terminalist.toml` dapat disalin manual menjadi `./minimalist.toml`.

---

## Pemakaian

### Menu akun

Klik inisial di kanan atas atau tekan `,`. Tekan `O` lalu `S` untuk Settings. Gunakan **Tab** untuk berpindah dari kategori ke kontrol. Pengaturan langsung disimpan di `preferences.json` tanpa menghapus TOML atau token.

| Pintasan | Aksi |
|:---|:---|
| `O I` | Buka integrasi |
| `O W` | Buka tim |
| `G A` | Buka laporan |
| `Ctrl+P` | Buka ekspor |

[Panduan akun, penyimpanan dan privasi](docs/ACCOUNT.md).

### Membuat task

`a` membuka formulir sesuai tampilan:

| Tampilan | Perilaku |
|:---|:---|
| **Today** | Mengisi tanggal hari ini |
| **Tomorrow** | Mengisi tanggal besok |
| Today & Tomorrow | Keduanya ke **Inbox** |
| **Upcoming** | Menampilkan pilihan tanggal mulai besok |
| **Project** | Mengisi project aktif |
| **Label** | Otomatis menambahkan label yang sedang dibuka |
| **Project & Label** | Awalnya tanpa tanggal |

Navigasi formulir:

- `PgUp` / `PgDn` atau klik baris tanggal untuk mengubah hari (hari ini sampai 89 hari ke depan).
- **Tab** mengganti project, `↓` mengaktifkan selector, `←/→` mengganti pilihan dan `↑` kembali ke teks.
- Klik selector untuk maju atau gunakan roda mouse.
- **Enter** atau klik **Save** menyimpan.
- Jika tidak ada project lain, selector menjelaskan bahwa hanya Inbox yang tersedia.

> [!NOTE]
> Setelah tersimpan, konfirmasi menampilkan tujuan dan task baru dipilih. Jika kamu mengubah tanggal atau project sehingga keluar dari filter asal, tampilan mengikuti tujuan baru - *kecuali* jika kamu sudah pindah tampilan saat request berlangsung.

> [!CAUTION]
> Jangan mengulang submit jika muncul pesan bahwa task tersimpan di server tetapi cache gagal diperbarui, gunakan **sync** dahulu.

### Workspace

`master-stack` menaruh navigasi di kiri, dengan daftar task di atas detail. Tekan `z` untuk berganti antara:

```text
master-stack → single → auto → columns → (kembali ke master-stack)
```

- `Tab` / `Shift+Tab` atau `←` / `→` memindahkan fokus.
- `Alt+H/J/K/L` atau `Alt+Arrow` memindahkan fokus mengikuti arah panel seperti *tiling window manager*.
- Di bawah **60 kolom** hanya panel aktif yang terlihat.
- Seret divider dengan mouse atau gunakan `+` / `-` untuk mengubah ukuran.
- `S` menyimpan layout ke `preferences.json` atau ke `workspace.toml` jika masih dalam mode TOML.

> [!NOTE]
> Tidak ada perubahan otomatis pada konfigurasi Hyprland.

### Tema lama

Jika sebelumnya memakai `--generate-config`:

- Tambahkan `theme_preset = "graphite"` di dalam bagian `[ui]` yang sudah ada.
- Tidak perlu menghapus `[theme]`.
- Ubah ke `"custom"` untuk memakai kembali warna sendiri.
- Ubah ke `"ansi"` untuk terminal terbatas.
- Gunakan `icon_mode = "plain"` jika simbol tidak terbaca.

### Daftar aktif

> [!IMPORTANT]
> Tanda centang sambil menyimpan **belum** berarti Todoist sudah menerima perubahan.

- Setelah berhasil, task hilang dari daftar aktif dan `u` bisa membuka kembali completion terakhir.
- **Delete** memerlukan konfirmasi dan **tidak punya Undo**.
- Jika muncul pesan bahwa Todoist berhasil tetapi cache gagal diperbarui, sinkronkan dengan `r` sebelum mencoba lagi.
- Task berulang mengikuti jadwal dari Todoist saat sinkronisasi berikutnya.

### Pintasan keyboard

| Tombol | Fungsi |
|:---|:---|
| `j/k`, ↓/↑ | Navigasi task / sidebar, atau scroll detail |
| `Home`, `End` | Lompat ke item pertama / terakhir di sidebar atau task list |
| `PageUp`, `PageDown` | Pindah satu halaman pada sidebar/task list atau detail |
| `Alt+H/J/K/L`, `Alt+Arrow` | Pindah focus antar-panel mengikuti arah panel |
| `Ctrl+U`, `Ctrl+D` | Navigasi task setengah halaman ke atas / bawah |
| `m`, `M`, `v` | `m` buka menu Account/aplikasi, `M` buka menu Actions, `v` buka/tutup detail |
| `J/K`, Shift+↓/↑ | Pilih tampilan, label, atau project |
| `H/L`, `b` | Lipat/buka cabang project, sembunyikan/tampilkan sidebar |
| `a` / `n` | Buat task pada konteks saat ini |
| `e`, `d` | Edit / hapus task (dengan konfirmasi untuk penghapusan) |
| `Space` / `x` / `c` / klik checkbox | Selesaikan task. `u` membatalkan completion terakhir dalam sesi ini. |
| `Enter` | Buka menu Actions pada panel aktif (padanan klik kanan keyboard). Di menu/dialog, pilih atau konfirmasi. |
| `Esc` | Buka/tutup detail task terpilih (padanan aksi klik utama). Di menu/dialog, kembali atau batal. |
| `Shift+F10` | Buka menu Actions, alternatif Enter dan `M`. |
| `z`, `i`, `b` | Ganti layout, tampilkan/sembunyikan inspector atau sidebar |
| `+`, `-`, `0`, `S` | Perbesar/perkecil split, reset, simpan workspace |
| `p`, `t`, `T`, `w`, `W` | Ubah prioritas, jatuh tempo hari ini, besok, Senin, Sabtu |
| `A`, `E`, `D` | Buat project, edit/hapus project atau label terpilih |
| `Tab` / `Shift+Tab` | Pindah panel, di dialog memilih project berikut/sebelumnya atau parent project |
| `Enter` / `Esc` di dialog | Simpan/konfirmasi atau tutup |
| `/`, `r`, `G L` | Cari di cache, sinkronkan, lihat log |
| `?` / `h`, `q`, `Ctrl+C` | Bantuan, keluar |

> [!TIP]
> Klik memilih baris, roda mouse mengubah pilihan di panel di bawah pointer. Pilihan project berputar kembali ke awal.

**Catatan tambahan:**

- Saat membuat task, gunakan **Inbox** untuk tanpa project khusus.
- Parent project baru dapat dipilih dari project root non-Inbox.
- Task yang punya label sendiri tetap bisa ditemukan meski parent tidak berlabel.
- Subtask muncul di bawah parent yang sesuai, atau sebagai baris sendiri jika parent di luar hasil atau di grup tanggal lain.

### Tanpa token atau koneksi

`minimalist --debug` membuka cache lokal saja.

- `R` memuat ulang cache.
- Sinkronisasi dan perubahan remote **diblokir**.
- Jika belum pernah sync, cache bisa kosong.
- Mode ini tetap dapat membuat/memigrasikan database lokal.

---

## Autostart Hyprland (opsional)

Salin **salah satu** contoh berikut ke konfigurasi aktif. Installer tidak mengubah konfigurasi Hyprland. Ganti `3` dengan workspace tujuan, hapus `silent` jika ingin berpindah ke sana. Contoh juga tersedia di `packaging/` dan `/usr/share/doc/minimalist/`.

**Hyprlang tradisional** (`hyprland.conf`):

```ini
exec-once = [workspace 3 silent] minimalist-launch
```

**Lua** (`hyprland.lua` pada versi dengan API `hl`):

```lua
hl.on("hyprland.start", function()
    hl.exec_cmd("minimalist-launch", { workspace = "3 silent" })
end)
```

Launcher memilih `MINIMALIST_TERMINAL`, lalu `TERMINAL`, lalu mencari **Foot**, **Alacritty**, **WezTerm**, **Kitty**, **Ghostty**, atau **xterm**.

> [!WARNING]
> Gunakan **nama executable saja**, tanpa flag. Contoh: ganti `minimalist-launch` pada baris perintah dengan `env MINIMALIST_TERMINAL=wezterm minimalist-launch`.

Emulator lain menggunakan `-e minimalist`, jika sintaks berbeda gunakan wrapper sendiri. Aturan workspace peluncuran bisa tidak berlaku untuk terminal yang memakai ulang proses lama, gunakan proses terminal baru atau aturan window khusus emulator tersebut.

> [!NOTE]
> Launcher memakai `flock` dan penanda di `$XDG_RUNTIME_DIR` per instance Hyprland, sehingga dua pemanggilan launcher tidak membuka dua jendela. Jangan sekaligus menjalankan perintah langsung atau unit autostart lain.

Untuk membuka lagi secara manual jalankan `minimalist` di terminal. Untuk menonaktifkan autostart, hapus baris `exec-once` atau blok `hl.on` di atas.

> [!IMPORTANT]
> Logout/login untuk menguji sesi baru, *reload* konfigurasi **bukan** startup.

---

## 🩺 Troubleshooting

<details>
<summary>🔍 <strong>Autostart tidak terlihat</strong></summary>

1. Uji `minimalist` di terminal.
2. Periksa `command -v minimalist minimalist-launch`.
3. Cek environment sesi dan workspace tujuan.
4. Coba `MINIMALIST_TERMINAL=foot minimalist-launch` sekali di sesi Hyprland baru.

</details>

<details>
<summary>🔑 <strong>Token ditolak</strong></summary>

- Periksa lokasi XDG dan `chmod 600 ~/.config/minimalist/token` untuk lokasi default.
- Environment yang sudah kedaluwarsa mengalahkan file.

</details>

<details>
<summary>🔄 <strong>Sync gagal</strong></summary>

- Cache terakhir dipertahankan jika fetch gagal, termasuk fetch section.
- Periksa koneksi dan `G L`, lalu `r`.

> [!CAUTION]
> Jangan bagikan log lama yang mungkin berisi data pribadi.

</details>

<details>
<summary>⌨️ <strong>Tab tidak bergerak</strong></summary>

1. Pastikan sudah ada project non-Inbox.
2. Jalankan `minimalist --debug`.
3. Buka `a`, tekan Tab, Shift+Tab, lalu Esc.
4. Jalankan `G L`.
5. Cari `input` dan `render selector:`.

Jika tidak ada `input`, periksa binding compositor, terminal, atau multiplexer. **Ctrl+I** umumnya mengirim byte yang sama dengan **Tab**, coba `↓` lalu `→` sebagai jalur independen. Gunakan `b` untuk memberi ruang task pada terminal sempit.

</details>

<details>
<summary>💥 <strong>Terminal tertinggal setelah penghentian paksa</strong></summary>

Jalankan `reset`. Cleanup normal dan panic unwinding tidak dapat menangani `SIGKILL`.

</details>

---

## ✅ Checklist cepat

- [x] Repository binary resmi ditambahkan (opsional)
- [x] Token Todoist disimpan dengan permission `0600`
- [x] Konfigurasi awal dibuat via `minimalist --generate-config`
- [ ] Autostart Hyprland diuji di sesi baru
- [ ] Layout workspace disimpan dengan `S`
- [ ] Cache terverifikasi lewat `G L` bila sync bermasalah

---

## 🔗 Tautan

- [Shortcut lengkap](docs/KEYBOARD_SHORTCUTS.md)
- [Arsitektur](docs/ARCHITECTURE.md)
- [Pengembangan](docs/DEVELOPMENT.md)
- [Lisensi MIT](LICENSE)

---

> [!TIP]
> **Kontribusi & issue:** silakan buka issue/PR di [repository GitHub](https://github.com/flessan/minimalist) dengan menyertakan versi (`minimalist --version`) dan langkah reproduksi.

[^note1]: Semua path XDG mengikuti spesifikasi [XDG Base Directory Specification](https://specifications.freedesktop.org/basedir-spec/basedir-spec-latest.html).
[^note2]: `flock` dan `$XDG_RUNTIME_DIR` memastikan hanya satu instance launcher aktif per sesi Hyprland.

<sub>Dokumen ini menggunakan [GitHub Alerts](https://docs.github.com/en/get-started/writing-on-github/getting-started-with-writing-and-formatting-on-github/basic-writing-and-formatting-syntax#alerts), [task lists](https://docs.github.com/en/get-started/writing-on-github/getting-started-with-writing-and-formatting-on-github/basic-writing-and-formatting-syntax#task-lists), dan [collapsible sections](https://docs.github.com/en/get-started/writing-on-github/working-with-advanced-formatting/organizing-information-with-collapsed-sections) agar mudah dipindai.</sub>
