# spotify-panel (fork)

Full Spotify player plugin for [Sunbird](https://github.com/sunbird-tools/sunbird) (Discord Phoenix). Originally by **SPIDER**.

This fork fixes playlist loading.

## Features
- Search songs & albums directly inside the panel (top 5 songs & 5 albums, unified scroll)
- Album art, transport controls (shuffle, prev, play/pause, next, repeat), mute & volume
- Anti-glitch seek & volume sliders
- Synced lyrics viewer
- Scrollable playlists with cover art, including private and collaborative ones
- Configurable **Display mode**: Floating panel / Dialog popup / Full page
- Mini player above the account bar

## What is different in this fork

| | Original source | This fork |
|---|---|---|
| Playlists and Liked Songs | Discord's Spotify token | Your own Spotify sign-in (PKCE) |
| Playlist errors | Silently ignored | Shown to the user |
| Number of playlists and tracks | Capped | Caps removed |
| Mini player | Only in the prebuilt `.wasm` | Re-implemented in source |

Playback and search still use the Spotify account connected to Discord, so sign in with the same account.

The refresh token is stored through Sunbird's `secrets` interface. If the system keyring is unavailable, the sign-in lasts only for the current session.

Also you can turn mini player off in the plugin settings.

## Playlist setup

1. Open the [Spotify Developer Dashboard](https://developer.spotify.com/dashboard) and create an app. The app owner needs **Spotify Premium**.
2. Add this redirect URI exactly: `http://127.0.0.1:8888/callback`
3. Select **Web API** and save the app.
4. Copy the app's **Client ID**. The client secret is not needed.
5. In Discord, open the plugin settings and paste it into **Spotify Client ID**.
6. Open the panel, go to the playlists tab and press **Connect Spotify**.
7. Allow access in the browser. The next page will fail to load, which is expected.
8. Copy the whole address from the address bar, paste it into the panel and press **Finish sign-in**.

The address contains a one-time sign-in code, so don't share it.

## Requirements
- Sunbird `2026.12.27.1829` or newer, on desktop

## Install
Download `spotify-panel.wasm`, then open Discord through Sunbird, go to **Settings → Sunbird** and install the plugin from a file.

## Build
You need the [Sunbird repository](https://github.com/sunbird-tools/sunbird) and [Binaryen](https://github.com/WebAssembly/binaryen) (`wasm-opt` on `PATH`).

1. Clone Sunbird.
2. Place this directory under `plugins/spotify-panel/`.
3. Add `"spotify-panel",` to `members` in `plugins/Cargo.toml`.
4. Make sure `Cargo.toml` of the plugin points to `lib.rs`:
   ```toml
   [lib]
   crate-type = [ "cdylib" ]
   path = "lib.rs"
   ```
5. From the Sunbird root, run:
   ```bash
   cargo build --release -p plugin-pack
   ./target/release/plugin-pack plugins/spotify-panel --out ./out
   ```


## Known issues
- Very large playlists create thousands of UI elements and may freeze Discord.
