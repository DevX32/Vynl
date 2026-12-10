# Vynl

A minimal music player built with Tauri, Svelte, and Rust.

[Website](https://devx32.github.io/Vynl/)

## Features

- Local audio playback with queue, seek, volume, and fullscreen player
- Floating mini player, sleep timer
- Library scanning with incremental cache updates
- Playlists: create, rename, delete, reorder tracks, custom covers, M3U import
- Listening stats with top artists/tracks and a yearly recap
- Catalogue browsing and downloads
- Lyrics: synced/word-level lyrics from multiple sources, embed/save lyrics
- Listen together sessions, Discord Rich Presence, system tray, auto-updater, launch at startup
- Themes, accent color, and i18n

## Platform Support

| Platform | Status |
| -------- | ------ |
| Windows  | Supported |
| Linux    | Supported |
| Android  | Supported |

### Linux notes

- Global media keys rely on X11 and are unavailable on Wayland sessions; MPRIS controls still work.
- Window transparency is disabled on Linux, so "Espresso Blur" uses solid backgrounds there.
- The in-app updater supports AppImage and `.deb` installs only. `.rpm` packages must be updated manually.

## Development

```bash
# Install dependencies
bun install

# Run the app
bun run tauri:dev
```

### Prerequisites

- [Rust](https://rustup.rs/)
- [Bun](https://bun.sh/)

## Scripts

| Command | Description |
| ------- | ----------- |
| `bun run dev` | Vite dev server (frontend only) |
| `bun run tauri:dev` | Full Tauri app with hot reload |
| `bun run build` | Build frontend to `web/dist/` |
| `bun run tauri:build` | Build/package for current platform |
| `bun run typecheck` | TypeScript + Svelte checks |

## Caution

How you use the app is entirely up to you. You are responsible for any content you download and any legal consequences that may follow. Vynl is provided "as is", without warranty of any kind.

Vynl is a player and library manager for audio you already have the right to listen to. It does not provide, host, or distribute music.

## License

GPL-3.0. See [LICENSE](LICENSE).
