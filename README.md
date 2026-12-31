# spotify-panel

A full Spotify player plugin for [Sunbird](https://github.com/sunbird-tools/sunbird) (Discord Phoenix) by **SPIDER** & **Security camera**.

## Features
- Search songs & albums directly inside the panel (top 5 songs & 5 albums, unified scrolling)
- Album art, transport controls (shuffle, prev, play/pause, next, repeat), mute & volume
- Anti-glitch seek & volume sliders
- Synced lyrics viewer
- Scrollable playlists with cover art, including private and collaborative ones
- Configurable **Display mode**: Floating panel / Dialog popup / Full page
- Mini player above the account bar

## Accounts
Playback and search use the Spotify account connected to Discord. Playlists and Liked Songs need a separate Spotify sign-in, because Discord's token does not give access to them. Sign in with the same account.

The refresh token is stored through Sunbird's `secrets` interface. If the system keyring is unavailable, the sign-in lasts only for the current session.

## Playlist setup

1. Open the [Spotify Developer Dashboard](https://developer.spotify.com/dashboard) and create an app. The app owner needs **Spotify Premium**.
2. Add this redirect URI exactly: `http://127.0.0.1:8888/callback`
3. Select **Web API** and save the app.
4. Copy the app's **Client ID**. The client secret is not needed.
5. In Discord, open the plugin settings and paste it into **Spotify Client ID**.
6. Open the panel, go to the **Playlists** tab and click **Connect Spotify**.
7. Allow access in the browser. The next page will fail to load, which is expected.
8. Copy the full address from the address bar, paste it into the panel and press **Finish sign-in**.

The address contains a one-time sign-in code, so don't share it.

## Requirements
- Sunbird `2026.12.27.1829` or newer, desktop only

## Install
Build the plugin, then open Discord through Sunbird, go to **Settings → Sunbird** and install `spotify-panel.wasm` from a file.

## Build
You need the [Sunbird repository](https://github.com/sunbird-tools/sunbird) and [Binaryen](https://github.com/WebAssembly/binaryen) (`wasm-opt` on `PATH`).

1. Clone Sunbird.
2. Place this directory under `plugins/spotify-panel/`.
3. Add `"spotify-panel",` to `members` in `plugins/Cargo.toml`.
4. From the Sunbird root, run:
   ```bash
   cargo build --release -p plugin-pack
   ./target/release/plugin-pack plugins/spotify-panel --out ./out
   ```

The Rust toolchain is selected by `plugins/rust-toolchain.toml`.

## Known limitations
- Very large playlists create thousands of UI elements and may freeze Discord.

## Credits
[youssefzedan1973-dot](https://github.com/youssefzedan1973-dot) - main plugin (panel, track search, playback)

[security-camera](https://github.com/security-camera) - playlists (Spotify connection, visualization)
