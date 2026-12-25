# Rolodex Brand Guide

Rolodex is contact management you own, self-hosted. Its kit builds on the Host39 org kit (`host39/.github`, `docs/brand/`): same Ink, Paper, Ember, Sage and Mist, same Outfit and Inter, plus two colours of its own, **Cobalt** and **Index Gold**.

## Logo

The mark is a contact card standing in front of a second card that leans back, the way cards sit in a rotary file. The two notches at the bottom of the front card are the ones that clip a card onto a Rolodex wheel; the person and two lines say "contact" at a glance. It sits on an off-white rounded square.

## What's Inside

- `logo/svg` and `logo/png`: the logo in every form. PNGs are 1024 px for square files and 4x for wide ones.
  - `rolodex-icon`: the app icon. Off-white tile, Cobalt card, Index Gold back card. For light and dark backgrounds.
  - `rolodex-wordmark-light` / `-dark`: "rolodex" in Outfit SemiBold, outlined. `-light` is for light backgrounds.
  - `rolodex-lockup-light` / `-dark`: icon plus wordmark, for headers, the README and store pages.
  - `rolodex-monochrome`: one colour on transparent, for print and stamps.
- `icons`: `icon-16` to `icon-1024` PNGs, `favicon.ico` (16, 32, 48), `favicon.svg` (simplified for small sizes), `apple-touch-icon-180.png` (full bleed, iOS rounds it), `android-chrome-192/512.png`, `maskable.svg` and `maskable-192/512.png` (mark inside the 80% safe zone), `monochrome.svg` and `monochrome-432.png` (Android themed icon).
- `social`: `github-avatar-500` and `banner-1280x640` (repo social preview, README header), SVG and PNG.
- `colors`: `tokens.css` (CSS `light-dark()` variables), `tokens.json`, `palette.svg` and `palette.png`.
- `scripts`: `build.py` (logo SVGs from one geometry) and `complete.py` (every PNG, the .ico, social images and `tokens.json`).

## Quick Use

Repo social preview: Settings, General, Social preview, upload `social/banner-1280x640.png`.

Web `<head>`:

```html
<link rel="icon" href="/favicon.ico" sizes="any">
<link rel="icon" href="/favicon.svg" type="image/svg+xml">
<link rel="apple-touch-icon" href="/apple-touch-icon-180.png">
<link rel="manifest" href="/manifest.webmanifest">
```

Web manifest icons:

```json
"icons": [
  { "src": "/android-chrome-192.png", "sizes": "192x192", "type": "image/png" },
  { "src": "/android-chrome-512.png", "sizes": "512x512", "type": "image/png" },
  { "src": "/maskable-512.png", "sizes": "512x512", "type": "image/png", "purpose": "maskable" },
  { "src": "/monochrome.svg", "sizes": "any", "type": "image/svg+xml", "purpose": "monochrome" }
]
```

### Rules

- Clear space around the icon is at least a quarter of its width.
- Smallest sizes: icon 16 px (use `icons/favicon.svg` below 32 px), lockup 120 px wide.
- The wordmark is lowercase ("rolodex"). In running text the name is "Rolodex". The org is always "Host39", capital H.
- Use the files as they are. Don't stretch, rotate, recolour, or add shadows or gradients. Keep the icon on its off-white tile, and never put it on a photo.
- Never use gold for text on light backgrounds.
- Cobalt and Index Gold are for Rolodex only. The Ember power dot belongs to the Host39 Badge and is not added to the Rolodex icon.
- "Rolodex" is a registered trademark of Newell Brands for rotary card files. Ask whoever handles naming before any store listing or public launch; the mark avoids copying their product's look.

## Colour

Tokens are in `colors/tokens.css` and `colors/tokens.json` (CSS `light-dark()` pairs). Use the tokens, not raw hex, in components.

| Token | Light | Dark | Use |
| --- | --- | --- | --- |
| `--color-accent` | `#3A5BB8` | `#9DB4EE` | Primary buttons, selection, links |
| `--color-accent-hover` | `#2F4B9A` | `#B7C8F4` | Hover and pressed |
| `--color-accent-text` | `#3A5BB8` | `#9DB4EE` | Accent words on the page background |
| `--color-on-accent` | `#FFFDF8` | `#1B2340` | Text and icons on an accent fill |
| `--rolodex-tile` | `#F6F3EC` | same | The logo's tile |
| `--rolodex-cobalt` | `#3A5BB8` | same | The logo's front card |
| `--rolodex-index-gold` | `#EBC05C` | same | The logo's back card and large artwork only |
| `--rolodex-line-gold` | `#F3D58C` | same | The lines on the card |
| `--rolodex-person` | `#FFFDF8` | same | The person on the card |
| `--color-canvas` | `#F7F5F0` | `#171E24` | Page background |
| `--color-surface` | `#FFFFFF` | `#23303A` | Cards, dialogs |
| `--color-line` | `#DCE3E8` | `#34424D` | Borders and dividers |
| `--color-fg` | `#23303A` | `#ECE9E2` | Body text |
| `--color-muted` | `#5B6670` | `#A3ABB3` | Secondary text |
| `--color-ok` | `#47735C` | `#8FC3A2` | Success (Host39 Sage, darkened for text) |
| `--color-danger` | `#A54E32` | `#F0907A` | Errors, delete (Host39 Ember, darkened for text) |

### Contrast (WCAG 2.x)

| Pair | Ratio |
| --- | --- |
| Accent text `#3A5BB8` on Paper / on white | 5.7:1 / 6.2:1 |
| `#FFFDF8` on accent fill `#3A5BB8` / on hover `#2F4B9A` | 6.1:1 / 7.9:1 |
| Dark accent `#9DB4EE` on `#171E24` / on Ink | 8.1:1 / 6.5:1 |
| `#1B2340` on dark accent fill `#9DB4EE` / on hover `#B7C8F4` | 7.4:1 / 9.2:1 |
| Cobalt / Index Gold `#EBC05C` on the off-white tile | 5.6:1 / 1.5:1: gold is for graphics only, never text |
| Body text Ink on Paper / `#ECE9E2` on `#171E24` | 12.4:1 / 13.9:1 |
| Muted `#5B6670` on Paper / `#A3ABB3` on `#171E24` | 5.4:1 / 7.2:1 |
| Ok `#47735C` / Danger `#A54E32` on Paper | 5.0:1 / 5.2:1 |

The org's own Ember Text `#B4573A` is 4.4:1 on Paper, just under 4.5:1 for small text; Rolodex uses `#A54E32` for small danger text.

## Typography

Same faces as Host39. Self-host them as `woff2` (SIL Open Font License); don't load from a font service in a self-hosted app.

| Role | Face | Size | Weight |
| --- | --- | --- | --- |
| Wordmark, page titles | Outfit | 28 px phone, 24 px desktop | 600 |
| Section heading | Outfit | 16 px | 600 |
| Contact name in a list | Inter | 15 to 16 px | 600 |
| Body, fields | Inter | 14 px desktop, 16 px phone | 400 |
| Small (labels, tags, dates) | Inter | 12 px | 500 |

Three weights: 400, 500/600, 700 at most. Use tabular figures (`font-variant-numeric: tabular-nums`) for phone numbers and dates.

## Icon Sizes

| Target | File |
| --- | --- |
| Browser favicon | `icons/favicon.ico`, `icons/favicon.svg` |
| Apple touch icon | `icons/apple-touch-icon-180.png` |
| PWA / Android Chrome | `icons/android-chrome-192.png`, `-512.png` |
| PWA maskable, Android adaptive | `icons/maskable-192.png`, `-512.png`; foreground inside the 66 dp safe zone on off-white |
| Android themed icon | `icons/monochrome.svg`, `monochrome-432.png` |
| Desktop and stores | `icons/icon-16.png` to `icon-1024.png` |
| GitHub org or app avatar | `social/github-avatar-500.png` |
| GitHub social preview | `social/banner-1280x640.png` |

Rebuild PNGs from the SVGs; never edit them by hand.

## Voice

Short, plain and friendly. "Contact saved. Undo." Sentence case, no exclamation marks. Your contacts are yours: say where data lives and never nudge people to share an address book.

## Rebuilding

From the repository root, `python3 docs/brand/scripts/build.py docs/brand Outfit.ttf` writes the logo SVGs, `favicon.svg` and `maskable.svg` from one geometry; `python3 docs/brand/scripts/complete.py docs/brand Outfit.ttf Inter.ttf` then renders every PNG, the .ico, the social images, `tokens.json` and the palette. `tokens.css` is kept by hand. Needs `fonttools`, `cairosvg` and `Pillow`, and the Outfit and Inter variable fonts from Google Fonts.

## Trademark

The Rolodex logo™ is a trademark of this project. The repository's license does not cover it or the image files in this folder, and nobody may use them for another project. See [TRADEMARKS.md](../../TRADEMARKS.md).
