<p align="center">
  <img src="assets/kurotify_logo.png" alt="Kurotify logo" width="96" height="96">
</p>

<h1 align="center">Kurotify</h1>

<p align="center">
  <strong>Spotify, native &amp; Liquid Glass.</strong><br>
  An independent Spotify client written in Rust for Windows, Linux, macOS, and iOS.
</p>

<p align="center">
  <a href="#download"><strong>Download</strong></a> ·
  <a href="#screenshots">Screenshots</a> ·
  <a href="#kurotify-for-ios">iOS</a> ·
  <a href="#features">Features</a> ·
  <a href="#discord-rich-presence">Discord RPC</a> ·
  <a href="https://kurozu-z.github.io/kurotify/terms.html">Terms</a> ·
  <a href="https://kurozu-z.github.io/kurotify/privacy.html">Privacy</a> ·
  <a href="README_RU.md">Русский</a>
</p>

<p align="center">
  <a href="https://github.com/kurozu-z/kurotify/releases/latest"><img src="https://img.shields.io/github/v/release/kurozu-z/kurotify?style=flat-square&color=8A63FF&label=release" alt="Latest release"></a>
  <a href="Cargo.toml"><img src="https://img.shields.io/badge/Built_with-Rust-8A63FF?style=flat-square&logo=rust&logoColor=white" alt="Built with Rust"></a>
  <a href="#download"><img src="https://img.shields.io/badge/Windows_%C2%B7_Linux_%C2%B7_macOS_%C2%B7_iOS-24292f?style=flat-square" alt="Windows, Linux, macOS, and iOS"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-8A63FF?style=flat-square" alt="MIT license"></a>
</p>

Kurotify is a fast, native Spotify client built in Rust with its own playback engine, hardware-accelerated Liquid Glass UI without an Electron shell. The optional Windows Import tab alone uses WebView2 to display TuneMyMusic. Works with both **Spotify Free** and **Spotify Premium** accounts — including **Lossless FLAC (up to 24-bit)**, **Spotify AI DJ**, **AutoMix**, **Spicy Lyrics** with real-time multi-provider translation, a **±12 dB AutoGenre Equalizer**, **Dynamic Island Visualizer**, **animated Canvas**, and official **Discord Rich Presence**.

> Kurotify is an independent project by **Kurozu (Kurozu Heavy)** and is not affiliated with Spotify AB or Discord Inc. No official Spotify desktop app is required.

<p align="center">
  <img src="docs/screenshots/home.png" alt="Kurotify Home screen with Liquid Glass UI, library, recommendations, and player bar" width="100%">
</p>

---

## Screenshots

<table>
  <tr>
    <td width="50%">
      <img src="docs/screenshots/artist.png" alt="Kurotify artist page">
      <br>
      <sub><b>Artist &amp; catalog pages</b> — top tracks, discography, verified badges, and instant search preview</sub>
    </td>
    <td width="50%">
      <img src="docs/screenshots/equalizer.png" alt="Kurotify equalizer and DSP effects">
      <br>
      <sub><b>±12 dB Equalizer &amp; AutoGenre EQ</b> — 6/12 bands, spectrum analyzer, limiter, and real-time DSP effects</sub>
    </td>
  </tr>
  <tr>
    <td colspan="2" align="center">
      <img src="docs/screenshots/details.png" alt="Canvas in the track details panel" width="100%">
      <br>
      <sub>Canvas in the track details panel</sub>
    </td>
  </tr>
  <tr>
    <td colspan="2" align="center">
      <img src="docs/screenshots/lyrics.png" alt="Spicy Lyrics — synced lyrics for Saltwater by Iris Lane" width="100%">
      <br>
      <sub>Spicy Lyrics — synced lyrics for Saltwater by Iris Lane</sub>
    </td>
  </tr>
  <tr>
    <td colspan="2" align="center">
      <img src="docs/screenshots/appearance.png" alt="Kurotify Liquid Glass appearance settings" width="100%">
      <br>
      <sub><b>Liquid Glass customization</b> — glass blur, corner radii, 12 liquid-glass app icons, custom CSS, and color themes</sub>
    </td>
  </tr>
</table>

<details>
<summary>Canvas and plugin settings</summary>

<img src="docs/screenshots/translator.png" alt="SLT · Google Translate" width="100%">
<img src="docs/screenshots/background.png" alt="Spicy Lyrics · Canvas" width="49%">
<img src="docs/screenshots/interface.png" alt="Spicy Lyrics · Cinema" width="49%">
<img src="docs/screenshots/plugins.png" alt="Kurotify Plugins" width="49%">
<img src="docs/screenshots/syncify.png" alt="Syncify" width="49%">

</details>

<details>
<summary><strong>Native themes — Aurora, Signal and TIDAL (0.2.7)</strong></summary>

<img src="assets/themes/aurora/1.jpg" alt="Aurora theme: procedural northern lights, panoramic featured record and themed track details" width="100%">
<img src="assets/themes/signal/1.jpg" alt="Signal theme: graphite and amber interface" width="49%">
<img src="assets/themes/tidal/1.jpg" alt="TIDAL theme: black interface, large covers and floating player" width="49%">

</details>

---

## Kurotify for iOS

Kurotify is also available on **iPhone (iOS 15.0+ — iPhone 6s through 16 Pro Max)** powered by the exact same Rust playback engine (`libkurotify_ios.a`) with a native SwiftUI Liquid Glass interface: Spotify Device Auth sign-in (no Client ID required), **Lossless FLAC**, two-way **Spotify Connect**, **Spicy Lyrics** with translation and romanization, **Queue & AutoMix**, and **BetterEqualizer + Audio Enhancer** (`±12 dB`, live spectrum, Auto-EQ, Bass Boost, and DSP effects).

<p align="center">
  <img src="docs/screenshots/ios-showcase.png" alt="Kurotify for iOS — Home, Now Playing, Synced Lyrics, and Queue & AutoMix" width="100%">
</p>

<details>
<summary><strong>Individual iOS screens</strong> · Home, Player, Lyrics, Queue &amp; Audio Enhancer</summary>

<table>
  <tr>
    <td width="20%" align="center"><img src="docs/screenshots/ios-home.png" alt="iOS Home"><br><sub><b>Home</b></sub></td>
    <td width="20%" align="center"><img src="docs/screenshots/ios-player.png" alt="iOS Player"><br><sub><b>Player</b></sub></td>
    <td width="20%" align="center"><img src="docs/screenshots/ios-lyrics.png" alt="iOS Lyrics"><br><sub><b>Lyrics</b></sub></td>
    <td width="20%" align="center"><img src="docs/screenshots/ios-queue.png" alt="iOS Queue"><br><sub><b>Queue</b></sub></td>
    <td width="20%" align="center"><img src="docs/screenshots/ios-equalizer.png" alt="iOS Audio &amp; EQ"><br><sub><b>Audio &amp; EQ</b></sub></td>
  </tr>
</table>

</details>

---

## Download

<!-- downloads:start -->
<p><img src="docs/downloads/release-wave.svg" width="24" height="24" align="absmiddle" alt=""> &nbsp;<a href="https://github.com/kurozu-z/kurotify/releases/tag/v0.2.7"><strong>Kurotify 0.2.7</strong></a> &nbsp;·&nbsp; <a href="https://github.com/kurozu-z/kurotify/releases/download/v0.2.7/SHA256SUMS.txt">SHA‑256 checksums</a></p>

<p><img src="docs/downloads/windows-mono.svg" width="20" height="20" align="absmiddle" alt=""> &nbsp;<strong>Windows</strong> · x64<br>
<!-- win-primary:start --><a href="https://github.com/kurozu-z/kurotify/releases/download/v0.2.7/Kurotify-0.2.7-windows-x86_64-Setup.exe"><strong>Installer EXE</strong></a><!-- win-primary:end --><!-- win-alt:start --> · <a href="https://github.com/kurozu-z/kurotify/releases/download/v0.2.7/Kurotify-0.2.7-windows-x86_64.exe">Portable EXE</a><!-- win-alt:end --> · <a href="#windows-installation">Install guide</a></p>

<p><img src="docs/downloads/macos-mono.svg" width="20" height="20" align="absmiddle" alt=""> &nbsp;<strong>macOS 12+</strong> · Apple Silicon / Intel · v0.2.7<br>
<a href="https://github.com/kurozu-z/kurotify/releases/download/v0.2.7/Kurotify-0.2.7-macos-universal.dmg"><strong>Universal DMG</strong></a> · <a href="https://github.com/kurozu-z/kurotify/releases/download/v0.2.7/Kurotify-0.2.7-macos-universal.zip">Universal ZIP</a> · <a href="MACOS.md#running-on-a-mac">First launch</a></p>

<p><img src="docs/downloads/linux-mono.svg" width="20" height="20" align="absmiddle" alt=""> &nbsp;<strong>Linux</strong> · x86_64 / glibc 2.39+<br>
<a href="https://github.com/kurozu-z/kurotify/releases/download/v0.2.7/Kurotify-0.2.7-x86_64.AppImage"><strong>AppImage</strong></a> · <a href="LINUX.md">Install guide</a><br><a href="https://github.com/kurozu-z/kurotify/releases/download/v0.2.7/kurotify_0.2.7_amd64.deb">Debian / Ubuntu (.deb)</a> · <a href="https://github.com/kurozu-z/kurotify/releases/download/v0.2.7/kurotify-0.2.7-1.x86_64.rpm">Fedora (.rpm)</a> · <a href="https://github.com/kurozu-z/kurotify/releases/download/v0.2.7/kurotify-0.2.7-1-x86_64.pkg.tar.zst">Arch / Manjaro</a> · <a href="https://github.com/kurozu-z/kurotify/releases/download/v0.2.7/kurotify-0.2.7-linux-x86_64.tar.gz">tar.gz</a></p>

<p><img src="docs/downloads/ios-mono.svg" width="20" height="20" align="absmiddle" alt=""> &nbsp;<strong>iOS 15.0+</strong> · ARM64 · <a href="https://github.com/kurozu-z/kurotify/releases/tag/ios-v0.9.13">v0.9.13 (Mobile)</a><br>
<a href="https://github.com/kurozu-z/kurotify/releases/download/ios-v0.9.13/KurotifyMobile-0.9.13-ios-unsigned.ipa"><strong>Unsigned IPA</strong></a> · <a href="https://github.com/kurozu-z/kurotify/releases/download/ios-v0.9.13/SHA256SUMS-ios.txt">SHA-256</a> · <a href="#ios-installation">Sideload guide</a></p>

<details>
<summary><strong>Quick install commands</strong> · macOS Terminal, Linux distros &amp; Nix</summary>

**macOS (Terminal one-liner — no Gatekeeper prompt)**

```sh
curl -fsSL https://raw.githubusercontent.com/kurozu-z/kurotify/main/scripts/install-macos.sh | bash
```

**Ubuntu 24.04+ / Debian 13+**

```sh
curl -fLO https://github.com/kurozu-z/kurotify/releases/download/v0.2.7/kurotify_0.2.7_amd64.deb &&
sudo apt install ./kurotify_0.2.7_amd64.deb
```

**Fedora**

```sh
curl -fLO https://github.com/kurozu-z/kurotify/releases/download/v0.2.7/kurotify-0.2.7-1.x86_64.rpm &&
sudo dnf install ./kurotify-0.2.7-1.x86_64.rpm
```

**Arch Linux / Manjaro**

```sh
curl -fLO https://github.com/kurozu-z/kurotify/releases/download/v0.2.7/kurotify-0.2.7-1-x86_64.pkg.tar.zst &&
sudo pacman -U ./kurotify-0.2.7-1-x86_64.pkg.tar.zst
```

**AppImage (no root required)**

```sh
curl -fLo Kurotify.AppImage https://github.com/kurozu-z/kurotify/releases/download/v0.2.7/Kurotify-0.2.7-x86_64.AppImage &&
chmod +x Kurotify.AppImage &&
./Kurotify.AppImage
```

**NixOS / Nix Flakes**

```sh
nix run github:kurozu-z/kurotify
```

Flatpak (`.flatpak`) and Snap (`.snap`) bundles are also attached to releases. See [LINUX.md](LINUX.md) and [MACOS.md](MACOS.md) for platform notes.

</details>
<!-- downloads:end -->

---

## Features

| Area | Highlights |
| --- | --- |
| **Playback & Lossless** | Native Rust streaming engine for **Free & Premium** accounts, **Lossless FLAC (up to 24-bit)**, Ogg Vorbis, local files, loudness normalization (`Loud / Normal / Quiet`), and disk caching |
| **Kurotify AutoMix** | Custom DSP crossfade & transition engine with Camelot harmonic key matching, 3-band waveform silence/outro detection, 5 adaptive transition styles (`HarmonicBlend`, `BeatSync`, `KeySafeSync`, `EchoWash`, `ReverbDissolve`), tempo & pitch transposition |
| **Spotify AI DJ & Connect** | Built-in **Spotify DJ** panel (voice bypasses music EQ, skip/auto-skip speech) and two-way **Spotify Connect (beta)** device control |
| **Spicy Lyrics & `[SLT]` Translator** | Fullscreen syllable/line karaoke lyrics with animated cover-art backdrops, offline Japanese/Korean/Chinese romanization & furigana, and real-time translation via Google, DeepL, Gemini, OpenAI, OpenRouter, Groq, or custom endpoints with local caching |
| **±12 dB Equalizer & DSP** | 6/12-band Basic/Pro EQ (`±12 dB`), direct numeric dB input, **AutoGenre EQ** for Spotify & local files, auto preamp, limiter, real-time spectrum, and audio effects (`Underwater`, `Underwater Wave`, `Lo-Fi`, `Telephone`, `Echo`, `Chorus`, `Reverb`) |
| **Dynamic Island Visualizer** | 60 FPS beat-reactive spectrum capsule with rolling AGC and spring physics in both the top toolbar and floating mini-player |
| **Liquid Glass & Themes** | Minimalist frosted dark **Liquid Glass** default, plus Spotify, Apple Music, Mono, Signal, TIDAL and Aurora layouts, 12 liquid-glass wave app icons, color theme gallery, and Custom CSS |
| **New native layouts (0.2.7)** | Aurora with procedural green and red northern lights, a panoramic featured record and selectable themed or artwork-based details background; Signal with graphite and amber; TIDAL with large covers and a floating player. TIDAL's stream-quality badge shows the reported format and opens Streaming quality settings. |
| **Cinema Lyrics artwork (0.2.6)** | Clean 4:5 Canvas with top/bottom cropping; choose 1:1, 4:5 or 9:16 for your own theme and track covers in lyrics, with normal artwork restored on reset |
| **Local visual studio (0.2.4)** | Per-theme window background and default player artwork, individual track artwork overrides, local GIF/PNG/JPG/WebP files, background dimming and a GIF animation toggle |
| **Playlist transfer (0.2.4)** | **Local files → Import** opens the official TuneMyMusic site in a temporary WebView2 session on Windows; sign in and choose transfers yourself. If a provider needs a full browser, open a separate Edge InPrivate window. Other platforms offer an explicit link to the official site. TuneMyMusic's limits apply. |
| **Canvas & Built-in Tools** | Full-bleed animated **Canvas** loops on Windows, Linux, and macOS (pure-Rust H.264), **Release Date** display, **True Shuffle**, **Play Random**, **Find Duplicates**, and **Syncify** settings backup |
| **Desktop Native** | System media keys (SMTC / MPRIS2 / macOS Now Playing), global hotkeys, tray support, **English & Russian** (first-launch language picker), HTTP/SOCKS4/SOCKS5 proxy, and SHA-256 verified auto-updates |

---

## Windows Installation

Kurotify ships in two Windows builds — choose whichever fits your workflow:

<p align="center">
  <img src="docs/screenshots/setup.png" alt="Kurotify Setup — native Liquid Glass Windows installer" width="460">
</p>

- **`Kurotify-<version>-windows-x86_64-Setup.exe` (Recommended):** Opens the native Liquid Glass **Kurotify Setup** wizard (identical to **Settings → Install setup version**). Installs into `%LOCALAPPDATA%\Programs\Kurotify` (or any drive/folder you choose), creates Start menu & optional Desktop shortcuts, registers in Windows *Installed apps*, and supports clean one-click uninstall while keeping your settings and login.
- **`Kurotify-<version>-windows-x86_64.exe` (Portable):** Zero installation — run directly from any folder. You can always upgrade to the installed version later via **Settings → Install setup version**.

In-app updates verify `SHA256SUMS.txt` automatically and update `Kurotify.exe` in place.

---

## iOS Installation

Kurotify for iOS is distributed as an **unsigned ARM64 `.ipa`** (`iOS 15.0+`, supporting iPhone 6s / SE 1st gen through iPhone 16 Pro Max):

1. Download **`KurotifyMobile-0.9.13-ios-unsigned.ipa`** from the [`ios-v0.9.13`](https://github.com/kurozu-z/kurotify/releases/tag/ios-v0.9.13) release.
2. Sign and install it with **AltStore**, **SideStore**, **Sideloadly**, **Feather**, **ESign**, or **TrollStore** (no signing needed on TrollStore).
3. Launch Kurotify and sign in directly to your Spotify account via the built-in Device Authorization flow — no Client ID or API keys required.

---

## Discord Rich Presence

Enable **Settings → Discord Rich Presence → Share listening activity** while the Discord desktop app is running. Kurotify connects over local desktop IPC using its official Discord application (**Kurotify**, App ID `1587763729053782019`) — no bot token, no Discord login, and no background launcher required.

- Displays current track title, artist, album, cover art, and live playback progress.
- **Show in Discord as:** switch between **Kurotify** (rich local RPC activity with private Connect session) and **Spotify** (standard Spotify activity via Discord Connections).
- Clears automatically on pause or exit and respects Discord's Activity Privacy settings.

---

## Building from Source

Requires Rust (edition 2021, 1.90+) and platform audio/graphics libraries:

- **Windows:** MSVC toolchain & Windows SDK. Run `.\scripts\package-windows.ps1` to produce both Portable and Setup executables in `dist\windows\`.
- **Linux:** `build-essential pkg-config libasound2-dev libssl-dev libxkbcommon-dev libwayland-dev libx11-dev libvulkan-dev libzstd-dev zlib1g-dev`. See [LINUX.md](LINUX.md) or run `.\scripts\build-linux-docker.ps1` on Windows with Docker Desktop.
- **macOS:** Xcode Command Line Tools (`macos-15` universal builds via `.github/workflows/release.yml`). See [MACOS.md](MACOS.md).

```sh
cargo build --locked --release --workspace
cargo test --locked --workspace
```

---

## Legal, Privacy & Verification

Kurotify collects **zero telemetry** and stores its own session credentials, caches, preferences and selected theme images locally on your device (credentials are protected by Windows DPAPI, macOS Keychain, or user-only Unix file permissions). The optional TuneMyMusic page is an independent third-party website: you control sign-in and transfer choices, transient WebView2 session data is discarded on close, and the service's own policies apply.

| Document | Web Page (GitHub Pages) | Repository Markdown |
| --- | --- | --- |
| **Terms of Service** | [kurozu-z.github.io/kurotify/terms.html](https://kurozu-z.github.io/kurotify/terms.html) | [TERMS.md](TERMS.md) |
| **Privacy Policy** | [kurozu-z.github.io/kurotify/privacy.html](https://kurozu-z.github.io/kurotify/privacy.html) | [PRIVACY.md](PRIVACY.md) |
| **Code Signing Policy** | — | [CODE_SIGNING.md](CODE_SIGNING.md) |

---

## License & Acknowledgements

- Developed & maintained by **Kurozu** (**Kurozu Heavy**).
- Licensed under the [MIT License](LICENSE).
- Embedded clean-room PlayPlay resources derived from [SpotiRip-Lossless](https://github.com/mcbabel/SpotiRip-Lossless) under CC BY-NC-SA 4.0 (see `crates/kurotify-core/src/playplay/data/NOTICE.md`).
- Offline lyrics readings use IPADIC (NAIST) and Unihan (Unicode, Inc.); see `crates/kurotify-core/src/readings/data/NOTICE.md`.
- Spotify is a trademark of Spotify AB. Discord is a trademark of Discord Inc. Kurotify is an independent open-source project not affiliated with either company.

## Star History

<a href="https://www.star-history.com/?repos=kurozu-z%2Fkurotify&type=date">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=kurozu-z/kurotify&type=date&theme=dark">
    <img alt="Kurotify GitHub stars over time" src="https://api.star-history.com/chart?repos=kurozu-z/kurotify&type=date">
  </picture>
</a>
