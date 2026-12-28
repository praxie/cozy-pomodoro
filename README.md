<div align="center">
  <img src="assets/icon.svg" alt="Cozy Pomodoro" width="96" />
  <h1>Cozy Pomodoro</h1>
  <p>A lightweight, cozy study timer for <strong>Windows</strong> and <strong>iPhone / Android / Web</strong>, with customizable scene packs so you can use your own GIFs, illustrations, and colour palettes.</p>

  <p>
    <a href="https://github.com/praxie/cozy-pomodoro/releases/latest/download/CozyPomodoroSetup.exe"><strong>⬇ Download for Windows</strong></a>
    &nbsp;·&nbsp;
    <a href="https://praxie.github.io/cozy-pomodoro/"><strong>📱 Open Web / Mobile App</strong></a>
    &nbsp;·&nbsp;
    <a href="https://github.com/praxie/cozy-pomodoro/releases">Releases</a>
  </p>

  <img src="docs/preview.gif" alt="Cozy Pomodoro preview" width="280" />
</div>

---

## Screenshots

<p align="center">
  <img src="docs/preview-day.png" alt="Day mode — Sunny desk" width="185" />
  <img src="docs/preview-rain.png" alt="Day mode — Rainy study" width="185" />
  <img src="docs/preview-night.png" alt="Night mode" width="185" />
  <img src="docs/preview-themes.png" alt="Custom scene packs" width="185" />
</p>

---

## Download & Install

### Windows (Desktop App)
1. Download [**CozyPomodoroSetup.exe**](https://github.com/praxie/cozy-pomodoro/releases/latest/download/CozyPomodoroSetup.exe) from the [latest release](https://github.com/praxie/cozy-pomodoro/releases/latest).
2. Run the installer (no administrator permissions needed).
   - If Windows shows *"Windows protected your PC"*, click **More info** → **Run anyway** (normal for small indie apps without a paid signing certificate).

### iPhone & Android (Offline PWA)
Open [**https://praxie.github.io/cozy-pomodoro/**](https://praxie.github.io/cozy-pomodoro/):
- **iPhone (Safari):** tap **Share** → **Add to Home Screen** → **Add**, then open it from the new icon.
- **Android (Chrome):** tap **`⋮`** → **Install app** (or **Add to Home screen**).

Works completely offline once opened once.

---

## Custom Scene Packs

Make the timer yours in **Settings → Look → Scene pack**:

- **Built-in original packs:** **Cozy Cat** (6 animated study/rest scenes) and **Brisa** (a traveling little witch with her grimoire, herbarium, flower meadow, and campfire — 6 animated scenes), both with automatic Day & Night lighting.
- **Add your own GIFs & images:** create a new pack and upload any **GIF, WebP, PNG, JPG, or SVG** for *Study*, *Short break*, and *Long break*.
- **Automatic colour matching:** Day and Night palettes are extracted automatically from each image, and you can fine-tune every colour live.
- **Shareable packs:** export your theme as a `.cozytheme.json` file and import packs from friends on both Windows and mobile.

---

## Features

- **Study, short break & long break cycles** with gentle overtime waiting (nothing starts until you're ready)
- **Day & Night mode** (automatic at 7 PM / 7 AM, or manual) + **Calm pictures** mode
- **Journal & daily notes** with calendar view, streaks, and manual backup/restore
- **Windows desktop extras:** floating mini window, sticky note, system tray, and global shortcuts
- **Private by design:** all notes, history, and custom themes stay locally on your device

---

## Development

```bash
npm install

# Web / Mobile PWA dev server (tip: add ?seconds=10,5,8 to test phases fast)
npm run dev:web

# Run unit tests
npm run test:web

# Build web app (dist-web/)
npm run build:web

# Windows desktop app (requires Rust & Tauri prerequisites)
npm run tauri dev
```

## License

MIT
