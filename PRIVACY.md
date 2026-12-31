# Privacy Policy

**Effective Date:** December 31, 2026
**Application:** Kurotify (Desktop Application & Discord Rich Presence App ID `1587763729053782019`)  
**Developer:** Kurozu (Kurozu Heavy)  
**Website:** [https://kurozu-z.github.io/kurotify/privacy.html](https://kurozu-z.github.io/kurotify/privacy.html)  
**Repository:** [https://github.com/kurozu-z/kurotify](https://github.com/kurozu-z/kurotify)

---

## 1. Our Privacy Commitment (Zero Telemetry)

**Kurotify is built to be local-first and private by design.**

- **Kurozu (Kurozu Heavy) does not collect, store, process, sell, or share any personal data.**
- Kurotify contains **no analytics, no telemetry, no crash trackers, and no advertising SDKs**.
- We do **not** operate any backend servers that receive your Spotify credentials, listening history, Discord profile, or personal files.

## 2. Data Stored Locally on Your Device

All application state stays strictly on your own computer in your user data directory:

- **Windows:** `%LOCALAPPDATA%\kurotify`
- **Linux:** `~/.local/share/kurotify` (or `$XDG_DATA_HOME/kurotify`)
- **macOS:** `~/Library/Application Support/kurotify`

This local folder stores:

- **Authentication credentials (`session.json`):** Encrypted at rest using **Windows DPAPI** on Windows, the **macOS login Keychain** on macOS, or user-only (`0600`) file permissions on Linux.
- **Preferences & optional API keys:** UI settings, equalizer presets, proxy settings (passwords encrypted identically to sessions), and any optional translation/lyrics API keys you choose to enter.
- **Local caches:** Audio cache, cover art cache, and lyrics/translation cache (`slt-cache`) to minimize redundant network requests.
- **Custom theme artwork (`theme-media`):** Copies of the background and player cover images you select are stored locally, together with theme settings and track-artwork associations. Kurotify does not upload these files.
- **Diagnostic log (`connect.log`):** A small local rotating log (capped at 64 KiB) recording connection events and HTTP status codes for troubleshooting. It intentionally excludes authentication tokens, device IDs, and track details and is never uploaded automatically.

## 3. Discord Rich Presence (`1587763729053782019`)

When you enable **Settings → Discord Rich Presence → Share listening activity**:

- Kurotify communicates **solely via local IPC** (Named Pipes on Windows; Unix domain sockets on Linux/macOS) with the Discord desktop application running on the same machine.
- Kurotify **does not** request Discord OAuth access, **does not** read your Discord user ID, username, messages, servers, or friends list, and **does not** send any data to servers owned by Kurozu Heavy.
- Only basic playback metadata of the active track (track name, artist, album, public cover art URL, and playback timestamps) is sent locally to your Discord desktop app. Local files are not linked externally.
- Activity is cleared immediately when playback pauses, stops, or Kurotify closes.
- Visibility of your status is controlled entirely by your Discord **Activity Privacy** settings, and the feature can be turned off at any time in Kurotify's settings.

## 4. Direct Connections to Third-Party Services

Because Kurotify connects directly from your device (without passing through any Kurozu Heavy server), your IP address and relevant request payloads are sent directly to the third-party services needed for the features you use:

| Service | Purpose | When Contacted |
| --- | --- | --- |
| **Spotify AB** | OAuth device-flow login, catalog browsing, audio streaming, optional Spotify Connect & playback history | Whenever you sign in and use Spotify features |
| **LRCLIB / Spicy Lyrics** | Fetching synchronized song lyrics | When lyrics are opened or synced |
| **Translation Providers** (Google, DeepL, Gemini, OpenAI, OpenRouter, Groq, etc.) | Translating song lyrics (`[SLT]`) | Only when you explicitly enable lyrics translation and choose a provider |
| **GitHub (Microsoft)** | Checking `api.github.com/repos/kurozu-z/kurotify/releases/latest` for app updates and downloading releases/themes | On update check or when opening the Themes gallery |
| **TuneMyMusic and music-account providers** | User-directed playlist and library transfer on the official TuneMyMusic website | When you open the Import tab on Windows or choose to visit the site in an external browser |

Each third-party service processes requests under its own privacy policy. Kurotify's native network requests can use the HTTP, SOCKS4, or SOCKS5 proxy configured in **Settings → Proxy**. Embedded websites and external browsers use their own networking and proxy settings.

### TuneMyMusic import sessions

On Windows, **Local files → Import** opens the official TuneMyMusic website in an isolated WebView2 InPrivate session. You choose the source, destination, sign-in details and transfer on that site. Temporary cookies and website storage may be used during sign-in. Kurotify does not read or collect your sign-in credentials, copy its own Spotify session to TuneMyMusic, or automate transfers. Leaving the import tab or closing the session discards the embedded browser session; Kurotify does not reuse the temporary profile.

If a provider requires a standard browser, opening TuneMyMusic in a separate Edge InPrivate profile is an explicit user choice. That private browser is separate from Kurotify and your ordinary Edge profile; complete the transfer there and close all of its private windows to end that browser session. On other platforms the optional external link opens the official site in your browser, which follows its own cookie settings. Ending a local browser session does not revoke permissions granted to TuneMyMusic or providers, erase provider-side data, or change service limits. Their own terms and privacy policies apply.

## 5. Data Sharing & Sale

Because Kurozu (Kurozu Heavy) collects no user data, **we never sell, rent, trade, or disclose personal data to third parties.**

## 6. Children's Privacy

Kurotify is not directed to children under the age of 13 (or the minimum digital consent age in your jurisdiction), and we do not knowingly collect any personal information from anyone.

## 7. Your Rights & Deleting Your Data

You have complete control over all data stored by Kurotify at any time:

- **Sign out:** Use **Sign out** inside Kurotify to immediately revoke and erase your stored local session.
- **Clear caches:** Use **Settings → Storage → Clear cache** to remove cached audio and media.
- **Complete deletion:** Delete your local Kurotify data folder (`%LOCALAPPDATA%\kurotify`, `~/.local/share/kurotify`, or `~/Library/Application Support/kurotify`) and uninstall the application. Because no cloud copy exists on our servers, deleting the local folder permanently removes 100% of your data.

## 8. Changes to This Privacy Policy

We may update this Privacy Policy to reflect changes in Kurotify's features or legal requirements. Updates will be posted in the repository (`PRIVACY.md`) and on our website with a revised Effective Date.

## 9. Contact

For privacy questions or requests, please reach out to:

- **Developer:** Kurozu (Kurozu Heavy)
- **GitHub Issues:** [https://github.com/kurozu-z/kurotify/issues](https://github.com/kurozu-z/kurotify/issues)
- **Discord:** `kirito.off`
