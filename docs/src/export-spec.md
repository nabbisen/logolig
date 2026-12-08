# Export Specification

Defines the artifacts Logolig generates and the HTML snippet it
writes with them. The application generates everything **in memory** and
saves bytes only when the user picks a target (one file, or the ZIP bundle
below); the same artifact set can also be written to a directory through the
library's disk export (see "Failure modes").

## Default artifact set

The default `ExportPlan` produces seven artifacts (v1.2.0). The set is
chosen to be **minimal but practically sufficient** for a modern web
project:

| File | Purpose |
| --- | --- |
| `favicon.svg` | Vector format. Modern browsers prefer it on high-DPI displays. SVG sources are written verbatim (non-destructive); PNG/WebP/JPEG sources are vectorized via [vtracer](https://github.com/visioncortex/vtracer) using its defaults. |
| `favicon.ico` | Backwards compatibility (Windows / older browsers). Contains 16, 32, and 48 px frames so each size is rasterized **independently** rather than scaled from a single source — this preserves quality at small sizes (§6.2). |
| `apple-touch-icon.png` | 180×180 PNG; iOS / iPadOS home-screen icon. |
| `favicon-32.png` | High-DPI browser tab. |
| `favicon-192.png` | PWA / Android home-screen install. |
| `favicon-512.png` | Large favicon / optional manifest icon reference. |
| `<head>` HTML snippet | Pasteable markup; see below. |

A user can extend `png_sizes` from the Customize page. The default set is
intentionally short. Two toggles
in v1.2.0 control the SVG output:

- `include_svg` (default: `true`) — write `favicon.svg` at all
- `vectorize_on_raster` (default: `true`) — when the source is PNG/WebP/JPEG,
  attempt vectorization. Turn this off for photos or noisy images where
  tracing produces poor results

When the input is already SVG, `vectorize_on_raster` is irrelevant: the
source bytes are copied to `favicon.svg` unchanged.

**Size of the traced image.** For tracing, a raster whose longest side is longer
than 512 px is scaled down first (aspect ratio kept, with the resize algorithm of
the output plan), because the tracer's time and the size of its output grow
faster than the pixel count. The SVG is resolution independent, so a flat logo
loses nothing visible; a raster of 512 px or less is traced as it is. This only
affects `favicon.svg`: every PNG and ICO output is rendered from the full source
and does not depend on it. For a photograph, `favicon.svg` is an approximation
and can be large (about 3 MB for a noisy image at 512 px). Turn off "SVG output"
in Customize if you do not need it.


## Optional Microsoft app logos (v1.26.0)

When `ExportPlan::include_microsoft_app_logos` is enabled, Logolig adds a
small Microsoft app logo set to the result bundle:

| File | Dimensions | Purpose |
| --- | ---: | --- |
| `StoreLogo.png` | 50×50 | Store/logo identity asset |
| `Square44x44Logo.png` | 44×44 | Small app identity asset |
| `Square150x150Logo.png` | 150×150 | Square tile logo |
| `Wide310x150Logo.png` | 310×150 | Wide tile logo |

This setting is off by default and appears under Advanced settings. The
feature intentionally avoids the full Windows scale-qualified asset matrix:
v1.26.0 only implements the four practical filenames requested for the
current product flow. The renderer uses contain-fit placement on a
transparent canvas so a source logo is not cropped or stretched, including
the wide 310×150 output. The existing "Keep transparency" setting still
applies; when disabled, these PNGs are flattened to white like other raster
outputs.

## Optional web manifest (`manifest.webmanifest`)

Off by default. In Customize → Advanced settings, **Save the app details (manifest.webmanifest)** makes
Logolig write a [W3C Web App Manifest](https://www.w3.org/TR/appmanifest/) next to the icons, and adds one
line to the HTML snippet so that the page links it:

```html
<link rel="manifest" href="/manifest.webmanifest">
```

(The path prefix follows the snippet's base path, see "HTML snippet". Serving the file with the media type
`application/manifest+json` is up to your web server; Logolig writes only the file and the link.)

| Manifest member | Value |
| --- | --- |
| `name`, `short_name` | what you typed (**App name**, **Short name**); a name must not be empty; a short name of about 12 characters or fewer fits small spaces |
| `theme_color`, `background_color` | what you typed, written as `#RRGGBB` in upper case (the short form `#RGB` is accepted: `#1ab` is written `#11AABB`) |
| `icons` | one entry for **each PNG size you ticked** (`favicon-32.png`, ...), with `sizes` `NxN`, `type` `image/png` and `purpose` `any`, so the list always matches the files that are written |
| `start_url`, `display` | fixed: `"/"` and `"standalone"`. There is no setting for them: a favicon user rarely needs another value |

How a value is typed and checked (the error line under a field, Enter, a bad value in a hand-edited settings
file) is specified in the functional specification, Customize page. The export itself refuses an empty name or
a colour that is not `#RRGGBB`.

## Optional monochrome set (`mono/`)

Off by default. In Customize → Advanced settings, **Also save grayscale copies (in the mono folder)** adds a
grayscale version of every PNG size you ticked and of the ICO (if the ICO is on) in a `mono/` subdirectory,
with the same file names:

```
your-output-dir/
├── favicon.svg
├── favicon.ico
├── apple-touch-icon.png
├── favicon-32.png
├── favicon-192.png
├── favicon-512.png
├── favicon-snippet.html
└── mono/
    ├── favicon.ico
    ├── favicon-32.png
    ├── favicon-192.png
    └── favicon-512.png
```

- The conversion uses the [BT.709 luma formula](https://en.wikipedia.org/wiki/Rec._709),
  `Y = 0.2126 R + 0.7152 G + 0.0722 B`. Alpha is kept per pixel: transparent areas stay transparent.
- **Not in the set:** the SVG (there is no monochrome SVG), `apple-touch-icon.png`, the HTML snippet and the
  manifest. The snippet never links the `mono/` files: how to use them is too project-specific to template.
- Use it for one-colour printing and for icons that follow the visitor's light or dark mode (below).
  `mono/favicon.ico` is there for completeness; a legacy `/favicon.ico` at a site root cannot easily be swapped
  by theme.

### Using the monochrome set in your `<head>` (optional)

One common pattern swaps the icon in dark mode with `prefers-color-scheme`. Paste these lines after the ones
Logolig wrote (the first six are the default snippet; the lines marked `+` are the addition):

```diff
 <link rel="icon" type="image/svg+xml" href="/favicon.svg">
 <link rel="icon" href="/favicon.ico" sizes="any">
 <link rel="icon" type="image/png" sizes="32x32" href="/favicon-32.png">
 <link rel="icon" type="image/png" sizes="192x192" href="/favicon-192.png">
 <link rel="icon" type="image/png" sizes="512x512" href="/favicon-512.png">
 <link rel="apple-touch-icon" sizes="180x180" href="/apple-touch-icon.png">
+
+<!-- Dark-mode icon overrides (monochrome set) -->
+<link rel="icon" type="image/png" sizes="32x32"
+      href="/mono/favicon-32.png" media="(prefers-color-scheme: dark)">
+<link rel="icon" type="image/png" sizes="192x192"
+      href="/mono/favicon-192.png" media="(prefers-color-scheme: dark)">
+<link rel="icon" type="image/png" sizes="512x512"
+      href="/mono/favicon-512.png" media="(prefers-color-scheme: dark)">
```

Another: use a mono PNG as a CSS mask, so that the icon takes the colour of the text around it:

```css
.app-icon {
  background: currentColor;
  mask-image: url("/mono/favicon-192.png");
  mask-size: cover;
}
```

## Quality strategy

Each output PNG is rendered:

- For SVG sources — by rasterizing the SVG **at the target size**
  via `resvg`. We never scale a single rendered bitmap up or down.
- For PNG sources — by decoding the source once and resizing to each
  target with `fast_image_resize`. The default algorithm is
  `Lanczos3` (`ResizeAlgorithm::Lanczos3`); other choices are
  available from Customize → Advanced settings.

**Non-square sources.** Square outputs (favicon PNGs, ICO frames,
`apple-touch-icon.png`, the `mono/` variants and the preview rasters) never
stretch or crop a logo. For **every** source kind the logo is scaled to fit
inside the square and centred on a transparent canvas: SVG sources are
letterboxed when they are rendered, and PNG/WebP/JPEG sources are fitted with
the same rule, so a 2:1 logo becomes a full-width strip with empty space above
and below. A source that is already square takes the plain resize path, so its
output is unchanged. With "Keep transparency" turned off, the padding is
flattened to white together with the rest of the image (flattening happens after
padding). Logolig shows one short notice per loaded image when the sides differ
by more than 2 %.

For the ICO container, **each frame is generated from the source at
that exact size**. ICO frames are not scaled from a "master"
bitmap — this is what produces the jaggy 16×16 favicons on most
online generators. We avoid that mode entirely.

## SVG sources

An SVG is self-contained as far as Logolig is concerned:

- **Embedded images are used; files are not read.** An `<image>` whose `href` is a `data:` URL is
  drawn. A reference to anything else (an absolute path, a path relative to the working
  directory, a nested SVG file) is **ignored**: Logolig never reads a file named inside an SVG,
  neither when the SVG is loaded nor when it is rendered. This protects against an SVG from a
  third party pulling a private local file into the icons you publish. Embed the images in the
  SVG to include them.
- **Embedded pictures are bounded** (RFC 045). A PNG, JPEG or WebP data URL is drawn if its header
  declares at most 16 384 px on a side and 50 megapixels, the limits of a file you open, and the
  pictures of one SVG share 50 megapixels in all: every use of a picture counts (`<use>` makes
  the same picture again), and a use counts for at least 64 x 64 pixels and for its size in bytes.
  An SVG inside an SVG (compressed or not) and a GIF are not drawn. What is not drawn is told
  once, in the toast "Some parts of your SVG are not shown". A picture that cannot be read at
  all (damaged) is not drawn and not announced.
- **A large picture used very often is refused when the file is opened** (RFC 045 S2). Reading
  a data URL costs time in proportion to its length for every use of it, so a file in which
  (the length of its longest `data:` URL) x (the number of its `<use` elements) is over 1.5 x 10^9
  is refused with the error "... uses one large embedded picture too many times". An honest
  file is far under: a 500 KB picture used 100 times is a thirtieth of the limit.
- **Text is not drawn yet.** No fonts are loaded, so `<text>` renders as nothing. Convert text to
  outlines (paths) in your design tool before loading the SVG; the result is then the same on
  every computer.
- **`favicon.svg` is the source SVG, unchanged** (the source is never modified). It therefore keeps any file references and any `<text>` as written: a browser draws that text with its own fonts and cannot load a file path from your computer. Embedding the images and converting text to outlines makes `favicon.svg` self-contained as well.
- When an SVG has ignored image references and/or text, Logolig says so once, in one toast, when
  the file is loaded.

## Source non-destructiveness

`SourceAsset::raw` (an `Arc<[u8]>`) is the canonical source. Every
output reads from it; nothing writes back to it. The user's input
file is never modified.

## HTML snippet

Generated for `<head>`. Constraints (§7.2):

- Semantic; uses appropriate `rel` values
- Modern; reflects current best practice — does **not** include
  obsolete `<meta name="msapplication-..." />` tags by default
- Brief; only what is necessary for the artifacts produced
- A11y-respecting; uses no broken or deprecated attributes

The actual default output (matching the `tests/html_snippet.rs`
expectations) — note that **SVG is listed first** so modern browsers
that support it select it before falling back to ICO/PNG:

```html
<link rel="icon" type="image/svg+xml" href="/favicon.svg">
<link rel="icon" href="/favicon.ico" sizes="any">
<link rel="icon" type="image/png" sizes="32x32" href="/favicon-32.png">
<link rel="icon" type="image/png" sizes="192x192" href="/favicon-192.png">
<link rel="icon" type="image/png" sizes="512x512" href="/favicon-512.png">
<link rel="apple-touch-icon" sizes="180x180" href="/apple-touch-icon.png">
```

If `vectorize_on_raster=false` for a raster source, or if `include_svg`
is off, the `<link rel="icon" type="image/svg+xml">` line is omitted —
the HTML snippet always reflects what was actually written.

The path prefix is configurable per call to
`html_snippet::render(plan, base)` — for example pass
`"/static/icons/"`. Trailing slashes are normalized.

## Avoided bloat

The following are **not** emitted by default:

- Multiple `apple-touch-icon-*x*.png` variants. Modern iOS scales the
  single 180×180 well; the `-precomposed` variant is unnecessary on
  any iOS we target.
- `browserconfig.xml` and Microsoft tile color metadata. They were Edge
  Legacy / IE11 only. v1.26.0 can optionally generate four Microsoft app
  logo PNGs, but it still does not emit legacy metadata by default.
- A `manifest.webmanifest` file by default. It is available as an
  advanced opt-in because manifests are project-shaped and users often
  already have one.

## ZIP bundle ("Download all")

The ZIP bundle contains the same relative layout as the library's disk export, including
the `mono/` subdirectory when monochrome output is enabled (for example
`favicon-32.png` **and** `mono/favicon-32.png`). Artifact paths are unique,
compared case-insensitively, because extracting an archive onto a
case-insensitive file system (Windows, macOS) would otherwise silently
overwrite entries; the exporter fails with an error instead of producing a
colliding set.

The archive is built in memory and written to the chosen path in one step, so a
failed download never leaves a partial file behind. The single-file download
dialog still proposes the base name (`favicon-32.png`), also for files under
`mono/`.

## Failure modes

Output failures surface as `AppError::Export(_)` from `logolig` and become
persistent error toasts in the UI (§ui-a11y "Errors as toasts").

**In the application (the primary path).** Generation happens in memory
(`services::exporter::run_in_memory`): either every requested artifact is
produced or the conversion fails and nothing is offered for saving. Saving is
all-or-nothing as well: the ZIP is built in memory and written in one step, and
a single file is written from its bytes, so a failed save never leaves a partial
file (see "ZIP bundle").

**In the library (the disk export).** `services::exporter::run` writes the same
artifacts into a directory and is **transactional at the file level**: either
every requested artifact is written, or none is. It uses a hidden staging
directory (`.logolig-<pid>-<nanos>.tmp`) inside the chosen output directory,
writes every artifact there, and finalizes by atomic rename. A `StagingGuard`
(RAII) deletes the staging on any failure path, including panics. The
application does not call it; the library's integration tests do.
