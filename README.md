# Cozy Pomodoro

A lightweight, cozy Pomodoro timer for **Windows** (Tauri) and **iPhone / Android / Web** (installable offline PWA), with custom scene packs so you can use your own GIFs, illustrations, and colour palettes.

## Features

- **Focus, short break & long break cycles** with overtime waiting (nothing starts until you're ready)
- **Built-in original "Cozy Cat" pack** (6 lightweight animated SVG scenes with day & night lighting)
- **Custom Scene Packs** (*Settings → Look → Scene pack*):
  - Upload your own **GIF, WebP, PNG, JPG, or SVG** for Study, Short break, and Long break
  - **Automatic Day & Night colour palette** extracted from each image, with live colour pickers to tweak
  - **Import & Export `.cozytheme.json` packs** to share themes with friends
- **Journal & daily notes** with calendar view, streaks, and manual backup/restore
- **Windows desktop extras**: floating mini window, sticky note, system tray, global shortcuts
- **Mobile PWA**: works offline, keeps running while locked, optional Cloudflare Worker for locked-screen push notifications

## Development

```bash
npm install

# Web / Mobile PWA dev server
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
