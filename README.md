# wraeclastXP

A lightweight Path of Exile 2 leveling overlay. It sits under the minimap, follows your
zones from PoE2's `Client.txt`, and gets out of the way when your inventory opens.

- **Default route:** [Domistae's PoE2 leveling guide](https://domistae.github.io/poe2-leveling/), class-agnostic.
- **Profiles:** build on that route with gem setups, gear/vendor/passive reminders, zone
  notes, and your own hidden, reworded or added steps.
- **Stack:** Tauri 2 (Rust + WebView2) and Svelte 5. About a 4 MB exe; no Electron, no AHK.

![wraeclastXP under the minimap in The Grelwood, showing the zone's route steps and two reminders](docs/screenshots/overlay-ingame.jpg)

## Screenshots

<p align="center">
  <img src="docs/screenshots/overlay-closeup.jpg" width="420" alt="Close-up of the overlay: zone header with area and character level, a profile note, the guide's visual cue, route steps with the current one highlighted, the next zone, and gear and vendor reminders">
</p>
<p align="center"><em>The overlay up close: your profile's note, the guide's steps for the zone, what's next, and reminders.</em></p>

| Route editor | Reminders |
|---|---|
| ![Profile editor, Route tab: Act I zones with their steps, plus buttons to add notes and steps](docs/screenshots/editor-route.png) | ![Profile editor, Reminders tab: gear, vendor and passive reminders triggered by level or zone](docs/screenshots/editor-reminders.png) |
| Build on Domistae's route: add notes and steps, or hide and reword any step. | Gear, vendor and passive reminders that pop up at a level or zone. |

## Download

Get the latest build from [Releases](https://github.com/matthewloverton/wraeclastXP/releases/latest)
(Windows 10/11, x64):

- `wraeclastXP_<version>_x64-setup.exe`: installer, with a Start menu entry and uninstaller.
- `wraeclastXP_<version>_x64_portable.exe`: a single exe, nothing to install.

`SHA256SUMS.txt` lists the checksums. The builds aren't code-signed, so Windows SmartScreen may
warn on first launch: choose *More info* → *Run anyway*.

PoE2 must run in **Windowed Fullscreen** (borderless). Exclusive fullscreen draws over every overlay.

## Build from source

Needs Node 24 and a stable Rust toolchain.

```sh
npm install
npm run tauri dev                    # development
npm run tauri build -- --no-bundle   # release exe: src-tauri/target/release/wraeclastxp.exe
npm run tauri build                  # NSIS installer
```

### Releasing

`.github/workflows/release.yml` builds both exes when a `v*` tag is pushed, and attaches them
to a **draft** release.

1. Set the same version in `package.json`, `src-tauri/Cargo.toml` and `src-tauri/tauri.conf.json`.
   The workflow fails if the tag and these three versions don't all match.
2. `git commit -am "Release v0.2.0" && git tag v0.2.0 && git push --follow-tags`
3. On the Releases page, check the draft, edit the notes, and publish it.

## Use it

Launching the exe a second time, or left-clicking the tray icon, opens the profile editor.
`wraeclastxp.exe --tab settings` opens a specific tab (`build`, `reminders`, `route`, `settings`).

## How it works

| Piece | Where |
|---|---|
| Zone and level-up tracking | `src-tauri/src/logwatch.rs`. PoE2 logs no "You have entered"; a zone change is a `Generating level N area "ID"` line followed by `[SCENE] Set Source [Name]`. |
| Inventory hide, hotkeys, focus | `src-tauri/src/input.rs`. A low-level keyboard hook watches keys without blocking them; a WinEvent hook tracks the foreground window. The overlay fades and goes click-through rather than hiding, because re-showing a window can steal focus from the game. |
| Route matching | `src/lib/route.ts` `matchSection`: moves forward to the zone you entered. A town only counts when the route says it's next, so a quick sell trip doesn't skip ahead. Revisiting an earlier zone moves back to it. |
| Guide import | `src/lib/importer/domistae.ts`, using standard DOM APIs only. It runs in Node (`npm run import-guide`) and inside the app (Settings → *Download the latest guide*). Pages are discovered from the guide's act tabs, so new acts are picked up once the site links them. |
| Area id → zone name map | `data/areas.json`, taken from a real `Client.txt`. |

### Default hotkeys

They only fire while PoE2 (or one of the app's windows) is in front, and never block the key.

| Action | Key |
|---|---|
| Next / previous zone | Alt+Right / Alt+Left |
| Tick current step (moves to the next zone once all are done) | Alt+Down |
| Untick last step | Alt+Up |
| Show / hide overlay | Alt+H |
| Click-through on / off | Alt+L |

### Inventory hiding

Inventory hiding follows the **I** key. Space and Escape close it, and keys typed in chat are
ignored. A zone change also counts as closing it. If you open the inventory by clicking (stash,
vendor), the overlay can't tell: press Space or Escape to bring it back.

## PoE2 1.0 (11 December 2026)

1.0 adds Acts V and VI and removes the Interludes. Once Domistae updates the guide, use
Settings → *Download the latest guide*, or run `npm run import-guide` and rebuild. Step ids
come from the guide's own `data-step` ids, which Domistae keeps stable, so saved ticks and
profile edits carry over. New 1.0 zones match by name. Add their area ids to
`data/areas.json` (from your own `Client.txt`) to improve the Interlude-style multi-zone
matching.

## Data

Settings, profiles and progress are stored in `%APPDATA%\com.wraeclastxp.app\`. To share a
profile, use *Export* in the editor (copies JSON) and *Import a profile* on the other machine.

## License

MIT. See `LICENSE`. Bundled third-party content keeps its own license (below).

## Credits

- Route content: Domistae's PoE2 guide, MIT License, Copyright (c) 2026 domistae.
  [github.com/domistae/poe2-leveling](https://github.com/domistae/poe2-leveling). See
  `data/guides/LICENSE-domistae.txt`. Not endorsed by the author.
- Fonts: Marcellus SC and Barlow Semi Condensed, SIL Open Font License (`src/assets/fonts/`).
- Not affiliated with Grinding Gear Games. The app reads `Client.txt` and watches keys; it never
  sends input to the game.
