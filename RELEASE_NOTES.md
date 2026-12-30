# Kurotify 0.2.2

First public multi-platform release of **Kurotify** by **Kurozu (Kurozu Heavy)** — a native Rust desktop Spotify client with a Liquid Glass interface for Windows, Linux, and macOS.

## What’s new

- **Liquid Glass & Kurotify Identity:** Minimalist dark frosted glass UI, procedural 3D wave logo, 12 selectable wave app icons, first-launch English/Russian onboarding, and official Discord Rich Presence.
- **Kurotify AutoMix & ±12 dB AutoGenre EQ:** Harmonic Camelot key matching, 5 adaptive transition styles, 6/12-band ±12 dB equalizer, and a 60 FPS Dynamic Island visualizer.
- **Spicy Lyrics, `[SLT]` Translator & Cross-Platform Canvas:** Fullscreen karaoke lyrics with multi-provider real-time translation and pure-Rust H.264 Canvas loops on Windows, Linux, and macOS.

## Highlights

- **Liquid Glass UI & Custom Identity:** Minimalist dark frosted glass interface, procedural 3D wave welcome logo, 12 selectable Liquid Glass wave app icons, first-launch language onboarding (**English** default + **Русский**), and scalable language dropdown in Settings.
- **Free & Premium + Lossless Audio:** Native Rust playback engine supporting Ogg Vorbis, **Lossless FLAC (up to 24-bit)**, local audio files, loudness normalization, and **Spotify AI DJ**.
- **Kurotify AutoMix Engine:** Harmonic Camelot key matching, 3-band waveform silence/outro phrase detection, 5 adaptive transition styles (`HarmonicBlend`, `BeatSync`, `KeySafeSync`, `EchoWash`, `ReverbDissolve`), plus live BPM and key transposition.
- **Spicy Lyrics & `[SLT]` Multi-Provider Translator:** Fullscreen syllable/line karaoke view with dynamic cover-art backgrounds, offline CJK romanization/furigana, and real-time translation (Google, DeepL, Gemini, OpenAI, OpenRouter, Groq, and custom endpoints) with local caching.
- **±12 dB Equalizer, AutoGenre EQ & Dynamic Island:** 6/12-band EQ (`±12 dB`), automatic per-genre EQ for Spotify and local files, DSP audio effects, and a 60 FPS beat-reactive Dynamic Island visualizer.
- **Full-Bleed Animated Canvas (Cross-Platform):** Pure-Rust H.264 decoding (`rust_h264`) bringing smooth Canvas video loops to Windows, Linux, and macOS.
- **Official Discord Rich Presence:** Integrated local IPC activity using the Kurotify Discord application (`1587763729053782019`) with album display and toggleable Kurotify / Spotify presence modes.
- **Native Windows Setup, Linux Packages & macOS Universal:** Per-user Liquid Glass Windows installer (`Setup.exe`) and portable `.exe`, universal Apple Silicon + Intel macOS `.dmg`/`.zip`, and Linux `.deb`, `.rpm`, Arch `.pkg.tar.zst`, `.AppImage`, `.tar.gz`, `.flatpak`, and `.snap`.

## Downloads

| Platform | Files |
| --- | --- |
| **Windows x64** | `Kurotify-0.2.2-windows-x86_64-Setup.exe` (Setup installer) · `Kurotify-0.2.2-windows-x86_64.exe` (Portable) |
| **macOS 12+ (Apple Silicon & Intel)** | `Kurotify-0.2.2-macos-universal.dmg` · `Kurotify-0.2.2-macos-universal.zip` |
| **Linux x86_64 (glibc 2.39+)** | `.deb`, `.rpm`, Arch `.pkg.tar.zst`, `.AppImage`, `.tar.gz`, `.flatpak`, `.snap`, standalone binary |
| **NixOS / Nix** | `nix run github:kurozu-z/kurotify` |

> macOS builds are ad-hoc signed. See [MACOS.md](https://github.com/kurozu-z/kurotify/blob/v0.2.2/MACOS.md#running-on-a-mac) for first-launch instructions or the one-line Terminal installer.

[Terms of Service](https://kurozu-z.github.io/kurotify/terms.html) · [Privacy Policy](https://kurozu-z.github.io/kurotify/privacy.html) · [License](https://github.com/kurozu-z/kurotify/blob/v0.2.2/LICENSE)
