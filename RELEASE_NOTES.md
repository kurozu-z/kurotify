# Kurotify 0.2.4

Make Kurotify look more like your own player, keep unavailable library entries visible, and open TuneMyMusic directly from the Import tab.

## What's new

- **Custom backgrounds and player artwork:** Choose a local picture or animated GIF for each theme's window background, a default player cover, or an individual track. Supports GIF, PNG, JPEG and WebP files up to 32 MB, with background dimming and a GIF animation toggle. Your selected artwork is stored locally.
- **Playlist transfer with TuneMyMusic:** On Windows, **Local files → Import** opens the official TuneMyMusic website in a separate temporary WebView2 session. Choose and authorize transfers yourself. For providers that require a standard browser, explicitly open the official site in a separate Edge InPrivate window; no embedded login session is transferred into that browser. Other platforms offer a link to the official website. TuneMyMusic's own limits and provider sign-in requirements still apply.
- **Library display and update controls:** Missing or unavailable tracks stay visible in their playlist or liked-track positions and are shown dimmed instead of disappearing. The dedicated Settings → Updates section shows the installed version, check status and background-download toggle; manual checks can join an already-running startup check and display feedback.

The Import tab does not automate sign-in, transfer accounts or bypass service limits. The initial TuneMyMusic page and private-session lifecycle were checked; successful authentication and transfer depend on the provider and the user's own authorization.

## Downloads

Install the package for your platform from the assets attached to the published release. Windows and Linux builds may be available before the macOS universal packages finish; use the most recent verified macOS pair until they are attached.

In-app updates verify the published `SHA256SUMS.txt` checksums. See [installation documentation](README.md#download), [Privacy Policy](https://kurozu-z.github.io/kurotify/privacy.html) and [Terms of Service](https://kurozu-z.github.io/kurotify/terms.html).
