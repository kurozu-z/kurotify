<p align="center">
  <img src="assets/kurotify_logo.png" alt="Логотип Kurotify" width="96" height="96">
</p>

<h1 align="center">Kurotify</h1>

<p align="center">
  <strong>Spotify — нативный и в стиле Liquid Glass.</strong><br>
  Независимый клиент Spotify на Rust для Windows, Linux, macOS и iOS.
</p>

<p align="center">
  <a href="#скачать"><strong>Скачать</strong></a> ·
  <a href="#скриншоты">Скриншоты</a> ·
  <a href="#kurotify-для-ios">iOS</a> ·
  <a href="#возможности">Возможности</a> ·
  <a href="#discord-rich-presence">Discord RPC</a> ·
  <a href="https://kurozu-z.github.io/kurotify/terms.html">Условия</a> ·
  <a href="https://kurozu-z.github.io/kurotify/privacy.html">Приватность</a> ·
  <a href="README.md">English</a>
</p>

<p align="center">
  <a href="https://github.com/kurozu-z/kurotify/releases/latest"><img src="https://img.shields.io/github/v/release/kurozu-z/kurotify?style=flat-square&color=8A63FF&label=release" alt="Последний релиз"></a>
  <a href="Cargo.toml"><img src="https://img.shields.io/badge/Built_with-Rust-8A63FF?style=flat-square&logo=rust&logoColor=white" alt="Написано на Rust"></a>
  <a href="#скачать"><img src="https://img.shields.io/badge/Windows_%C2%B7_Linux_%C2%B7_macOS_%C2%B7_iOS-24292f?style=flat-square" alt="Windows, Linux, macOS и iOS"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-8A63FF?style=flat-square" alt="Лицензия MIT"></a>
</p>

Kurotify — быстрый нативный клиент Spotify на Rust с собственным движком воспроизведения и аппаратно ускоренным интерфейсом Liquid Glass без оболочки Electron. Только дополнительная вкладка импорта в Windows использует WebView2 для сайта TuneMyMusic. Работает на аккаунтах **Spotify Free** и **Spotify Premium** — включая **Lossless FLAC (до 24-bit)**, **Spotify AI DJ**, **AutoMix**, **Spicy Lyrics** с переводом в реальном времени, **эквалайзер ±12 дБ с AutoGenre EQ**, **Dynamic Island Visualizer**, **анимированный Canvas** и официальный **Discord Rich Presence**.

> Kurotify — независимый проект **Kurozu (Kurozu Heavy)**, не связанный со Spotify AB или Discord Inc. Установка официального клиента Spotify не требуется.

<p align="center">
  <img src="docs/screenshots/home.png" alt="Главный экран Kurotify в стиле Liquid Glass" width="100%">
</p>

---

## Скриншоты

<table>
  <tr>
    <td width="50%">
      <img src="docs/screenshots/artist.png" alt="Страница исполнителя в Kurotify">
      <br>
      <sub><b>Исполнители и каталог</b> — популярные треки, дискография, значки верификации и быстрый предпросмотр поиска</sub>
    </td>
    <td width="50%">
      <img src="docs/screenshots/equalizer.png" alt="Эквалайзер и эффекты Kurotify">
      <br>
      <sub><b>Эквалайзер ±12 дБ и AutoGenre EQ</b> — 6/12 полос, анализатор спектра, лимитер и DSP-эффекты в реальном времени</sub>
    </td>
  </tr>
  <tr>
    <td colspan="2" align="center">
      <img src="docs/screenshots/details.png" alt="Canvas в панели «Детали» трека" width="100%">
      <br>
      <sub>Canvas в панели «Детали» трека</sub>
    </td>
  </tr>
  <tr>
    <td colspan="2" align="center">
      <img src="docs/screenshots/lyrics.png" alt="Spicy Lyrics — синхронный текст песни Saltwater в исполнении Iris Lane" width="100%">
      <br>
      <sub>Spicy Lyrics — синхронный текст песни Saltwater в исполнении Iris Lane</sub>
    </td>
  </tr>
  <tr>
    <td colspan="2" align="center">
      <img src="docs/screenshots/appearance.png" alt="Настройки Liquid Glass в Kurotify" width="100%">
      <br>
      <sub><b>Кастомизация Liquid Glass</b> — настройка стекла, скруглений, 12 иконок приложения, цветовые темы и Custom CSS</sub>
    </td>
  </tr>
</table>

<details>
<summary>Canvas и настройки плагинов</summary>

<img src="docs/screenshots/translator.png" alt="SLT · Google Translate" width="100%">
<img src="docs/screenshots/background.png" alt="Spicy Lyrics · Canvas" width="49%">
<img src="docs/screenshots/interface.png" alt="Spicy Lyrics · Cinema" width="49%">
<img src="docs/screenshots/plugins.png" alt="Kurotify Plugins" width="49%">
<img src="docs/screenshots/syncify.png" alt="Syncify" width="49%">

</details>

<details>
<summary><strong>Новые нативные темы — Aurora, Signal и TIDAL (0.2.7)</strong></summary>

<img src="assets/themes/aurora/1.jpg" alt="Aurora: процедурное северное сияние, панорамный баннер и тематический фон деталей" width="100%">
<img src="assets/themes/signal/1.jpg" alt="Signal: графитовый интерфейс с янтарными акцентами" width="49%">
<img src="assets/themes/tidal/1.jpg" alt="TIDAL: чёрный интерфейс, крупные обложки и плавающий плеер" width="49%">

</details>

---

## Kurotify для iOS

Мобильная версия Kurotify для **iPhone (iOS 15.0+ — от iPhone 6s / SE до 16 Pro Max)** работает на том же нативном Rust-движке (`libkurotify_ios.a`) с интерфейсом Liquid Glass на SwiftUI: вход в Spotify через Device Auth (без Client ID), **Lossless FLAC**, двусторонний **Spotify Connect**, **Spicy Lyrics** с переводом и романизацией, **Очередь и AutoMix**, а также **BetterEqualizer + Audio Enhancer** (`±12 дБ`, живой спектр, Auto-EQ, Bass Boost и DSP-эффекты).

<p align="center">
  <img src="docs/screenshots/ios-showcase.png" alt="Kurotify для iOS — Главная, Плеер, Тексты и Очередь с AutoMix" width="100%">
</p>

<details>
<summary><strong>Все экраны iOS отдельно</strong> · Главная, Плеер, Тексты, Очередь и Audio Enhancer</summary>

<table>
  <tr>
    <td width="20%" align="center"><img src="docs/screenshots/ios-home.png" alt="iOS Главная"><br><sub><b>Главная</b></sub></td>
    <td width="20%" align="center"><img src="docs/screenshots/ios-player.png" alt="iOS Плеер"><br><sub><b>Плеер</b></sub></td>
    <td width="20%" align="center"><img src="docs/screenshots/ios-lyrics.png" alt="iOS Тексты"><br><sub><b>Тексты</b></sub></td>
    <td width="20%" align="center"><img src="docs/screenshots/ios-queue.png" alt="iOS Очередь"><br><sub><b>Очередь</b></sub></td>
    <td width="20%" align="center"><img src="docs/screenshots/ios-equalizer.png" alt="iOS Звук и EQ"><br><sub><b>Звук и EQ</b></sub></td>
  </tr>
</table>

</details>

---

## Скачать

<!-- downloads:start -->
<p><img src="docs/downloads/release-wave.svg" width="24" height="24" align="absmiddle" alt=""> &nbsp;<a href="https://github.com/kurozu-z/kurotify/releases/tag/v0.2.7"><strong>Kurotify 0.2.7</strong></a> &nbsp;·&nbsp; <a href="https://github.com/kurozu-z/kurotify/releases/download/v0.2.7/SHA256SUMS.txt">Контрольные суммы SHA‑256</a></p>

<p><img src="docs/downloads/windows-mono.svg" width="20" height="20" align="absmiddle" alt=""> &nbsp;<strong>Windows</strong> · x64<br>
<!-- win-primary:start --><a href="https://github.com/kurozu-z/kurotify/releases/download/v0.2.7/Kurotify-0.2.7-windows-x86_64-Setup.exe"><strong>Установщик EXE</strong></a><!-- win-primary:end --><!-- win-alt:start --> · <a href="https://github.com/kurozu-z/kurotify/releases/download/v0.2.7/Kurotify-0.2.7-windows-x86_64.exe">Портативный EXE</a><!-- win-alt:end --> · <a href="#установка-в-windows">Установка</a></p>

<p><img src="docs/downloads/macos-mono.svg" width="20" height="20" align="absmiddle" alt=""> &nbsp;<strong>macOS 12+</strong> · Apple Silicon / Intel · v0.2.7<br>
<a href="https://github.com/kurozu-z/kurotify/releases/download/v0.2.7/Kurotify-0.2.7-macos-universal.dmg"><strong>Universal DMG</strong></a> · <a href="https://github.com/kurozu-z/kurotify/releases/download/v0.2.7/Kurotify-0.2.7-macos-universal.zip">Universal ZIP</a> · <a href="MACOS.md#running-on-a-mac">Первый запуск</a></p>

<p><img src="docs/downloads/linux-mono.svg" width="20" height="20" align="absmiddle" alt=""> &nbsp;<strong>Linux</strong> · x86_64 / glibc 2.39+<br>
<a href="https://github.com/kurozu-z/kurotify/releases/download/v0.2.7/Kurotify-0.2.7-x86_64.AppImage"><strong>AppImage</strong></a> · <a href="LINUX.md">Установка</a><br><a href="https://github.com/kurozu-z/kurotify/releases/download/v0.2.7/kurotify_0.2.7_amd64.deb">Debian / Ubuntu (.deb)</a> · <a href="https://github.com/kurozu-z/kurotify/releases/download/v0.2.7/kurotify-0.2.7-1.x86_64.rpm">Fedora (.rpm)</a> · <a href="https://github.com/kurozu-z/kurotify/releases/download/v0.2.7/kurotify-0.2.7-1-x86_64.pkg.tar.zst">Arch / Manjaro</a> · <a href="https://github.com/kurozu-z/kurotify/releases/download/v0.2.7/kurotify-0.2.7-linux-x86_64.tar.gz">tar.gz</a></p>

<p><img src="docs/downloads/ios-mono.svg" width="20" height="20" align="absmiddle" alt=""> &nbsp;<strong>iOS 15.0+</strong> · ARM64 · <a href="https://github.com/kurozu-z/kurotify/releases/tag/ios-v0.9.13">v0.9.13 (Mobile)</a><br>
<a href="https://github.com/kurozu-z/kurotify/releases/download/ios-v0.9.13/KurotifyMobile-0.9.13-ios-unsigned.ipa"><strong>Unsigned IPA</strong></a> · <a href="https://github.com/kurozu-z/kurotify/releases/download/ios-v0.9.13/SHA256SUMS-ios.txt">SHA-256</a> · <a href="#установка-на-ios">Установка IPA</a></p>

<details>
<summary><strong>Команды быстрой установки</strong> · macOS Terminal, дистрибутивы Linux и Nix</summary>

**macOS (установка одной командой в Терминале)**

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

**AppImage (без прав root)**

```sh
curl -fLo Kurotify.AppImage https://github.com/kurozu-z/kurotify/releases/download/v0.2.7/Kurotify-0.2.7-x86_64.AppImage &&
chmod +x Kurotify.AppImage &&
./Kurotify.AppImage
```

**NixOS / Nix Flakes**

```sh
nix run github:kurozu-z/kurotify
```

Также к релизам прикладываются пакеты `.flatpak` и `.snap`. Подробности по платформам — в [LINUX.md](LINUX.md) и [MACOS.md](MACOS.md).

</details>
<!-- downloads:end -->

---

## Возможности

| Раздел | Что внутри |
| --- | --- |
| **Звук и Lossless** | Нативный движок на Rust для **Free и Premium**, **Lossless FLAC (до 24-bit)**, Ogg Vorbis, локальные файлы, нормализация громкости (`Громко / Нормально / Тихо`) и дисковый кэш |
| **Kurotify AutoMix** | Собственный DSP-движок сведения с подбором тональностей по колесу Камелота, анализом тишины и аутро-фраз, 5 стилями переходов (`HarmonicBlend`, `BeatSync`, `KeySafeSync`, `EchoWash`, `ReverbDissolve`), сменой BPM и тональности |
| **Spotify AI DJ и Connect** | Встроенная панель **Spotify DJ** (голос DJ идёт в обход музыкального EQ, пропуск/автопропуск вставок) и двусторонний **Spotify Connect (бета)** |
| **Spicy Lyrics и `[SLT]` Переводчик** | Полноэкранный караоке-текст с динамическим фоном от обложки, офлайн-романизацией/фуриганой (японский, корейский, китайский) и переводом через Google, DeepL, Gemini, OpenAI, OpenRouter, Groq и др. с локальным кэшем |
| **Эквалайзер ±12 дБ и DSP** | 6/12-полосный Basic/Pro эквалайзер (`±12 дБ`), точный ввод дБ, **AutoGenre EQ** для треков Spotify и локальных файлов, автопредусиление, лимитер, спектр и эффекты (`Underwater`, `Underwater Wave`, `Lo-Fi`, `Telephone`, `Echo`, `Chorus`, `Reverb`) |
| **Dynamic Island Visualizer** | Живая капсула-визуализатор 60 FPS с адаптивной громкостью (AGC) и пружинной физикой в верхней панели и мини-плеере |
| **Liquid Glass и темы** | Минималистичное тёмное матовое стекло **Liquid Glass**, образы Spotify, Apple Music, Mono, Signal, TIDAL и Aurora, 12 иконок приложения, галерея палитр и Custom CSS |
| **Новые нативные темы (0.2.7)** | Aurora с процедурным зелёно-красным сиянием, панорамным баннером и выбором фона деталей; графитовый Signal с янтарным акцентом и TIDAL с крупными обложками и плавающим плеером. Индикатор TIDAL показывает формат воспроизведения и открывает настройки качества звука. |
| **Обложки в Cinema Lyrics (0.2.6)** | Canvas 4:5 без растяжения и размытия; выбор 1:1, 4:5 или 9:16 для своих обложек темы и отдельных треков в тексте песни; сброс возвращает обычную обложку |
| **Свои фоны и обложки (0.2.4)** | Фон окна и обложка плеера для каждой темы, отдельная обложка конкретного трека, локальные GIF/PNG/JPG/WebP, затемнение фона и переключатель анимации GIF |
| **Перенос плейлистов (0.2.4)** | **Локальные файлы → Импорт** открывает официальный сайт TuneMyMusic во временной сессии WebView2 в Windows. Вход и перенос выбирает сам пользователь. Если провайдер требует полноценный браузер, можно открыть отдельный Edge InPrivate. На других системах доступна кнопка открытия официального сайта. Действуют лимиты TuneMyMusic. |
| **Canvas и встроенные инструменты** | Полноформатные анимированные обложки **Canvas** на Windows, Linux и macOS (чистый Rust H.264), дата релиза трека, **True Shuffle**, **Случайный трек**, **Поиск дублей** и бэкап настроек **Syncify** |
| **Интеграция с системой** | Медиаклавиши (SMTC / MPRIS2 / macOS Now Playing), глобальные горячие клавиши, трей, **Английский и Русский** (выбор при первом запуске), прокси HTTP/SOCKS4/SOCKS5 и автообновления с проверкой SHA-256 |

---

## Установка в Windows

Для Windows доступны обе сборки:

<p align="center">
  <img src="docs/screenshots/setup.png" alt="Установщик Kurotify Setup в стиле Liquid Glass" width="460">
</p>

- **`Kurotify-<версия>-windows-x86_64-Setup.exe` (Рекомендуется):** Запускает нативный установщик **Kurotify Setup** в стиле Liquid Glass (такой же, как кнопка **«Установить версию Setup»** в настройках). Ставит клиент в `%LOCALAPPDATA%\Programs\Kurotify` (или любую выбранную папку/диск), создаёт ярлыки в меню «Пуск» и на рабочем столе, регистрирует приложение в Windows и позволяет чисто удалить его без потери настроек.
- **`Kurotify-<версия>-windows-x86_64.exe` (Портативный):** Работает сразу без установки из любой папки. При желании всегда можно установить через **Настройки → Установить версию Setup**.

---

## Установка на iOS

Мобильный Kurotify распространяется как **неподписанный ARM64 `.ipa`** (**iOS 15.0+**, поддерживаются iPhone 6s / SE 1-го пок. и новее вплоть до iPhone 16 Pro Max):

1. Скачайте **`KurotifyMobile-0.9.13-ios-unsigned.ipa`** из релиза [`ios-v0.9.13`](https://github.com/kurozu-z/kurotify/releases/tag/ios-v0.9.13).
2. Подпишите и установите файл через **AltStore**, **SideStore**, **Sideloadly**, **Feather**, **ESign** или **TrollStore** (на TrollStore подпись не нужна).
3. Откройте Kurotify и войдите в свой аккаунт Spotify через встроенную авторизацию — без Client ID и настройки API-ключей.

---

## Discord Rich Presence

Включите **Настройки → Discord Rich Presence → Показывать активность** при запущенном десктопном Discord. Kurotify подключается напрямую по локальному IPC через официальное приложение Discord (**Kurotify**, ID `1587763729053782019`) — без токенов бота, входа в Discord и сторонних утилит.

- Отображает трек, исполнителя, альбом, обложку и живой прогресс.
- **Показывать в Discord как:** можно выбрать **Kurotify** или стандартную активность **Spotify**.
- Мгновенно скрывается при паузе или закрытии клиента.

---

## Правовая информация и приватность

Kurotify **не собирает телеметрию**. Собственные данные входа, кэш, настройки и выбранные изображения тем хранятся локально (данные входа защищены Windows DPAPI, macOS Keychain или правами доступа Unix). TuneMyMusic — независимый сторонний сайт: входом и переносом управляете вы сами, временная сессия WebView2 закрывается без сохранения входа в Kurotify, действуют правила самого сервиса.

| Документ | Веб-страница (GitHub Pages) | Markdown в репозитории |
| --- | --- | --- |
| **Условия использования (Terms of Service)** | [kurozu-z.github.io/kurotify/terms.html](https://kurozu-z.github.io/kurotify/terms.html) | [TERMS.md](TERMS.md) |
| **Политика конфиденциальности (Privacy Policy)** | [kurozu-z.github.io/kurotify/privacy.html](https://kurozu-z.github.io/kurotify/privacy.html) | [PRIVACY.md](PRIVACY.md) |
| **Политика подписи кода** | — | [CODE_SIGNING.md](CODE_SIGNING.md) |

---

## Лицензия

- Разработчик: **Kurozu** (**Kurozu Heavy**).
- Код проекта распространяется по лицензии [MIT](LICENSE).
- Clean-room ресурсы PlayPlay — [SpotiRip-Lossless](https://github.com/mcbabel/SpotiRip-Lossless) (CC BY-NC-SA 4.0, см. `crates/kurotify-core/src/playplay/data/NOTICE.md`).
- Spotify — товарный знак Spotify AB. Discord — товарный знак Discord Inc. Kurotify — независимый проект, не связанный с этими компаниями.
