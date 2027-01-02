# spotify-panel

A full Spotify player plugin for [Sunbird](https://github.com/sunbird-tools/sunbird) (Discord Phoenix) by **SPIDER** & **Security camera**.

## Features

**Player**
- Album art, track info and a live progress bar
- Play/pause, previous, next, shuffle, repeat, seek, volume and mute
- Synced lyrics from lrclib.net
- Search songs and albums inside the panel (top 5 of each)
- Mini player above the account bar after the panel is closed
- Display modes: floating panel, dialog popup or full page

**Library**
- Your playlists with cover art, including private and collaborative ones, and Liked Songs
- Like and unlike the current song
- Add the current song to a playlist
- Create, rename and delete your playlists, and remove songs from them

**Recommendations**
- Daily Mix and Release Radar, found automatically when Spotify allows it
- **+ Add by link** for a mix that was not found
- Play a mix, or open it to see its songs. If Spotify hides the full list, the panel shows the current and next songs while the mix plays

## Spotify Free and Premium

| Feature | Free | Premium |
|---|---|---|
| See the current song, album art and progress | ✅ | ✅ |
| Synced lyrics | ✅ | ✅ |
| Search songs and albums | ✅ | ✅ |
| Find mixes and add them by link | ✅ | ✅ |
| Start a song, album, playlist or mix from the panel | ❌ | ✅ |
| Play/pause, previous, next, seek, shuffle, repeat, volume, mute (also in the mini player) | ❌ | ✅ |
| Create your own Spotify app (Client ID) | ❌ | ✅ |
| Playlists, Liked Songs, likes and playlist editing | ⚠️ With someone else's app | ✅ |

**Using a Free account with someone else's app:** a Premium user can add you under **User Management** in their app (up to 5 users), and you enter their Client ID in the plugin settings. This setup has not been tested with this plugin. The app stops working if its owner's Premium ends.

Playback control also needs an active Spotify device, such as the desktop or mobile app.

## Accounts
Playback and search use the Spotify account connected to Discord. Playlists, Liked Songs, likes and playlist editing need a separate Spotify sign-in, because Discord's token does not give access to them. Sign in with the same account.

The refresh token is stored through Sunbird's `secrets` interface. If the system keyring is unavailable, the sign-in lasts only for the current session.

## Premium functions setup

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

### From the repository, with automatic updates
1. In Discord, open **Settings → Sunbird** and go to the plugin catalog.
2. Choose **Add Repository** and paste:
   ```
   https://raw.githubusercontent.com/security-camera/spotify-player/main/external.json
   ```
3. Install **spotify-panel** from that repository and turn it on.

### From a file
Download `spotify-panel.wasm`, then install it from a file under **Settings → Sunbird**.

If you update from 0.10.x, press **Disconnect Spotify** and connect again to grant editing access.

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

## Releasing a change
1. Raise the version in `Cargo.toml` and `lib.rs`.
2. Build, and copy `out/spotify-panel.wasm` to the repository root.
3. Run `python update-external.py`.
4. Commit the sources, `spotify-panel.wasm` and `external.json` together.

## Known limitations
- Spotify hides the contents of its own mixes from new apps, so a mix may be missing or show only the queue.
- Very large playlists create thousands of UI elements and may freeze Discord.

## Credits
- **SPIDER** ([youssefzedan1973-dot](https://github.com/youssefzedan1973-dot)): the original plugin (panel, track search, playback, lyrics). [Original repository](https://github.com/youssefzedan1973-dot/Spotify-player)
- **Security camera** ([security-camera](https://github.com/security-camera)): Spotify sign-in and playlists, likes and playlist editing, recommendations, instalation from repo
