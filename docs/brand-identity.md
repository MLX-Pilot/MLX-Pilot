# Orbital Command visual identity

English · [Português (Brasil)](brand-identity.pt-BR.md)

The brand and plugin presentation follow the theme in `apps/desktop-ui/ui/styles.css`: a dark-blue background with cyan and violet accents, and a hexagon around the orbital core. The wordmark uses Outfit Bold, the interface uses Manrope, and data displays use JetBrains Mono.

| Use | Color |
| --- | --- |
| Deep background / base | `#06090f` / `#0a0e17` |
| Surface / raised surface | `#0f1520` / `#141c2b` |
| Primary / secondary text | `#e8edf5` / `#8899b0` |
| Cyan / violet | `#00d4ff` / `#7b61ff` |

## Brand assets

Vector assets are stored in [`apps/desktop-ui/ui/assets`](../apps/desktop-ui/ui/assets/).

- `mlxpilot-icon.svg` is the transparent mark for the favicon, splash screen, and compact spaces.
- `mlxpilot-mark.svg` is the same symbol under its original filename.
- `mlxpilot-wordmark.svg` combines the symbol and name for dark surfaces. Letters are outlined, so the asset works without an installed font.
- `mlxpilot-banner.svg` places the full mark over a dark panel. It works in both GitHub themes.
- `mlxpilot-mark.png` is the 1024 × 1024 native-icon source with a dark panel and transparent outer padding.
- `mlxpilot-wordmark.png` is the PNG version of the banner.

Preserve the mark's proportions and clear space. Distribution assets live in `apps/desktop-ui/src-tauri/icons/` and include PNG, ICNS, ICO, and Android and iOS variants. iOS icons use an opaque background. The Android adaptive foreground preserves its central safe area.

## Offline fonts and presentation

The three variable font families and their SIL Open Font License 1.1 files live in [`assets/fonts`](../apps/desktop-ui/ui/assets/fonts/). Load `assets/fonts/fonts.css` before the interface styles. The directory README records the sources and versions.

The [plugin presentation](apresentacao-plugins/index.html) bundles the brand assets, fonts, videos, and captions. Open its `index.html` directly to use it offline. The screenshots and recordings show the app and documents as captured.

## Regenerate the assets

Run from the repository root. Before changing the lettering or geometry, generate the SVGs from the bundled Outfit font.

```bash
python3 -m venv temp/brand-venv
temp/brand-venv/bin/python -m pip install 'fonttools[woff]==4.67.0'
temp/brand-venv/bin/python scripts/generate-brand-vectors.py
```

To rasterize the SVGs and update the icons, use Node.js 20.9 or later and macOS `iconutil`.

```bash
npm install --prefix temp/brand-tools sharp@0.35.5
NODE_PATH="$PWD/temp/brand-tools/node_modules" node scripts/generate-brand.cjs
```

The second command also synchronizes the presentation's four SVGs and PNG banner. Once the tools are installed, generation uses local files. It writes the preview to `temp/brand/brand-preview.html`. Temporary directories are excluded from Git.

After a change, check the mark at small sizes, the banner against light and dark backgrounds, the paths in `tauri.conf.json`, and the presentation on desktop and mobile. Verify the local assets and videos with the following commands.

```bash
node docs/apresentacao-plugins/verify.mjs
git diff --check
```
