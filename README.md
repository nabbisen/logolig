# Logolig

<p align="center"><img src="/docs/assets/logolig-logo.png" alt="Logolig logo" width="128" height="128"></p>

[![License](https://img.shields.io/github/license/nabbisen/logolig)](/LICENSE)
[![CI](https://github.com/nabbisen/logolig/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/nabbisen/logolig/actions/workflows/ci.yml)
[![crates.io](https://img.shields.io/crates/v/logolig-app)](https://crates.io/crates/logolig-app)
[![Documentation](https://docs.rs/logolig-app/badge.svg?version=latest)](https://docs.rs/logolig-app)

**Make a favicon set from one picture, on your own computer.** Give Logolig a PNG, SVG, WebP or JPEG; it
writes the files a website needs (an ICO, PNGs in the sizes you choose, an SVG, the Apple touch icon and the
lines to paste into your page's `<head>`). Nothing is uploaded anywhere.

![The Result screen after converting a logo: a grid of generated assets (favicon.svg, favicon.ico, three PNG sizes, the Apple touch icon and the HTML snippet), each with a Save button; a Back button at the top left, the side navigation with Home selected, and a Download all (ZIP) button at the bottom.](/docs/assets/screenshot-01.png)

## Why

Many online favicon generators upload your picture to a server, scale one bitmap down to every size, write
files you never asked for and ask many questions first. Logolig is a desktop program that works the other
way:

- **Local.** It uses no network; your picture stays on your computer.
- **Sharp at every size.** Each size is made from your source on its own: an SVG is drawn at the target size,
  a picture is resized with Lanczos3 by default. Nothing is scaled from a previous output.
- **Short.** Seven files by default, the `<head>` lines for them among them. Choose a picture and the set is
  ready.
- **For everyone.** Everything works from the keyboard, in English or Japanese, in a light or a dark theme.
  Screen readers are not supported yet.

## Install

**Flathub (Linux)**

```sh
flatpak install flathub io.github.nabbisen.Logolig
flatpak run io.github.nabbisen.Logolig
```

The application's page: <https://flathub.org/apps/io.github.nabbisen.Logolig>.

**crates.io** (needs Rust 1.90 or newer)

```sh
cargo install logolig-app
logolig
```

**From source** (needs Rust 1.90 or newer)

```sh
git clone https://github.com/nabbisen/logolig
cd logolig
cargo install --path crates/app
```

Windows and macOS: the program builds from source, but **no person has run it there yet**. Windows is built
and tested by a CI workflow that runs on each release tag and can be started by hand; macOS is not built or
tested.

## Use

1. Start Logolig and choose a PNG, SVG, WebP or JPEG: click the card, press Ctrl+O, or drop the file onto
   the window (where your system delivers file drops).
2. It converts at once and shows every file it made.
3. Optionally look at the **Preview**, or open **Customize** to change sizes and other settings.
4. **Save** one file, or **Download all (ZIP)**.

More in the [user guide](/docs/src/user-guide.md).

## What you get

| File | What it is |
| --- | --- |
| `favicon.svg` | The vector icon (an SVG source is copied as it is; a picture is traced) |
| `favicon.ico` | The classic icon, with 16, 32 and 48 px frames drawn separately |
| `favicon-32.png`, `favicon-192.png`, `favicon-512.png` | PNGs for tabs, home screens and installs (the sizes are yours to change) |
| `apple-touch-icon.png` | 180 × 180, for iPhone and iPad home screens |
| `favicon-snippet.html` | The `<link>` lines to paste into your `<head>` |

Optional: a web manifest (`manifest.webmanifest`), grayscale copies in `mono/`, and four Microsoft app logos.
What each file contains: [export specification](/docs/src/export-spec.md).

## What it never does

It does not upload your picture and it uses no network. The files it makes are written only where you choose
to save them ([functional specification](/docs/src/functional-spec.md#15-offline-operation)).

## Read more

- [User guide](/docs/src/user-guide.md): how to use each screen
- [Export specification](/docs/src/export-spec.md): the files, the HTML snippet, the manifest, the grayscale set
- [Functional specification](/docs/src/functional-spec.md): what the program does, screen by screen
- [UI and accessibility](/docs/src/ui-a11y.md): keyboard, colour, contrast and size commitments
- [Architecture](/docs/src/architecture.md) and the [development guide](/docs/src/development.md)
- [Release notes](/docs/release-notes/) and the [roadmap](/ROADMAP.md)

## Contributing

Build, test and change Logolig: the [development guide](/docs/src/development.md). Design decisions are
recorded as RFCs under [`rfcs/`](/rfcs/).

## License

Licensed under the Apache License, Version 2.0. See [`LICENSE`](/LICENSE).

Copyright 2026 nabbisen
