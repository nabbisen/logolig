//! The hooks that keep an SVG from reading a file, probed on `usvg`'s own API (RFC 042, job F).
//!
//! `usvg` 0.51 moved the resolvers of `<image>` and fonts out of its options into a `Resolvers`
//! value that is given to `Tree::from_data` and that `usvg` rebuilds for a nested document. The
//! guards of RFC 015 and RFC 045 (`svg.rs`, `svg_embedded.rs`) test what a user sees; these three
//! test the hooks themselves, so that a later `usvg` that moves them again fails here first.
//!
//! * the file a reference names is a canary the test creates (magenta pixels): it is never read, by
//!   an absolute path, by a relative one or by a `file://` URL, and the control shows that the
//!   default resolvers of `usvg` would have drawn it;
//! * an `<image>` inside a nested SVG cannot reach a file either, even where the nested SVG is
//!   accepted (the resolvers `usvg` builds for it ignore every reference that is not a `data:` URL);
//! * a `data:` picture used through `<use>` is resolved once per use, which is what the budget of
//!   RFC 045 charges.
//!
//! Every file is made by the test in a unique temporary directory.

mod fixtures;

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use fixtures::{b64, fresh_tmp_dir, png_rgba, svg_with_image};
use logolig_core::services::{ingest, rasterize_svg, svg};

const MAGENTA: [u8; 4] = [255, 0, 255, 255];

/// A canary: a magenta picture in a directory of its own, removed when dropped.
struct Canary {
    dir: PathBuf,
    file: PathBuf,
}

impl Canary {
    fn new(label: &str) -> Self {
        let dir = fresh_tmp_dir(label);
        let file = dir.join("canary.png");
        std::fs::write(&file, png_rgba(16, 16, MAGENTA)).expect("the canary");
        Self { dir, file }
    }
}

impl Drop for Canary {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn magenta_in(image: &logolig_core::Rgba8) -> usize {
    image
        .pixels
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[3] > 200 && p[0] > 240 && p[1] < 16 && p[2] > 240)
        .count()
}

/// What the application draws for `svg_text`.
fn drawn(svg_text: &str) -> usize {
    let asset = ingest::ingest_bytes("probe.svg", svg_text.as_bytes().to_vec()).expect("ingests");
    magenta_in(&rasterize_svg::rasterize(&asset, 64).expect("renders"))
}

/// What `usvg` and `resvg` draw with the resolvers `usvg` ships (the control: a reference to a
/// file is read there).
fn drawn_by_default_resolvers(svg_text: &str) -> usize {
    let tree = usvg::Tree::from_data(
        svg_text.as_bytes(),
        &usvg::Options::default(),
        &usvg::Resolvers::default(),
    )
    .expect("parses");
    let mut pixmap = tiny_skia::Pixmap::new(64, 64).expect("a pixmap");
    resvg::render(&tree, tiny_skia::Transform::default(), &mut pixmap.as_mut());
    pixmap
        .pixels()
        .iter()
        .filter(|p| p.alpha() > 200 && p.red() > 240 && p.green() < 16 && p.blue() > 240)
        .count()
}

/// (a) A file named by an absolute path, by a path relative to the working directory and by a
/// `file://` URL is never read.
#[test]
fn a_reference_to_a_file_is_never_read() {
    let canary = Canary::new("hooks-a");
    let absolute = canary.file.to_string_lossy().into_owned();
    // The same file, relative to the working directory: as many `..` as the directory is deep.
    let cwd = std::env::current_dir().expect("cwd");
    let up = "../".repeat(cwd.components().count().saturating_sub(1));
    let relative = format!("{up}{}", absolute.trim_start_matches('/'));
    let url = format!("file://{absolute}");

    let control = drawn_by_default_resolvers(&svg_with_image(&absolute));
    assert!(
        control > 0,
        "the control: the default resolvers read the file (else this probe proves nothing)"
    );
    for (what, href) in [
        ("an absolute path", absolute),
        ("a relative path", relative),
        ("a file:// URL", url),
    ] {
        assert_eq!(drawn(&svg_with_image(&href)), 0, "{what} was read");
        assert_eq!(
            svg::analyze(svg_with_image(&href).as_bytes()).ignored_external_images,
            1,
            "{what} is counted as refused"
        );
    }
}

/// The `data:` URL of an SVG document.
fn svg_data_url(inner: &str) -> String {
    format!("data:image/svg+xml;base64,{}", b64(inner.as_bytes()))
}

/// (b) An `<image>` inside a nested SVG reaches no file: refused with the nested SVG by the
/// application's resolver, and also where the nested SVG is accepted, because `usvg` hands the
/// nested document resolvers whose string resolver resolves nothing.
#[test]
fn an_image_in_a_nested_svg_reaches_no_file() {
    let canary = Canary::new("hooks-b");
    let inner = svg_with_image(&canary.file.to_string_lossy());
    let outer = svg_with_image(&svg_data_url(&inner));

    // What the application does: the nested SVG is refused (and counted), nothing is drawn.
    assert_eq!(drawn(&outer), 0);
    assert_eq!(svg::analyze(outer.as_bytes()).refused_pictures, 1);

    // The control of the control: with the default data resolver the nested SVG *is* parsed, and the
    // string resolver given to the document (here one that would read the canary and says so)
    // is not the nested document's: it is never asked about the nested `<image>`.
    let asked = Arc::new(Mutex::new(Vec::<String>::new()));
    let record = Arc::clone(&asked);
    let resolvers = usvg::Resolvers {
        image_href: usvg::ImageHrefResolver {
            resolve_data: usvg::ImageHrefResolver::default_data_resolver(),
            resolve_string: Box::new(move |href, _, _| {
                record.lock().expect("lock").push(href.to_owned());
                None
            }),
        },
        ..usvg::Resolvers::default()
    };
    let tree = usvg::Tree::from_data(outer.as_bytes(), &usvg::Options::default(), &resolvers)
        .expect("parses");
    assert!(
        asked.lock().expect("lock").is_empty(),
        "the nested document asked the string resolver of the outer one: {:?}",
        asked.lock().expect("lock")
    );
    // And nothing of the canary is in the tree: the nested SVG is there, the picture in it is not.
    let mut pixmap = tiny_skia::Pixmap::new(64, 64).expect("a pixmap");
    resvg::render(&tree, tiny_skia::Transform::default(), &mut pixmap.as_mut());
    let magenta = pixmap
        .pixels()
        .iter()
        .filter(|p| p.alpha() > 200 && p.red() > 240 && p.green() < 16 && p.blue() > 240)
        .count();
    assert_eq!(magenta, 0, "the nested SVG drew a file");
}

/// (c) A `data:` picture used through `<use>` is resolved once per use, so the budget of RFC 045
/// charges every use.
#[test]
fn a_picture_used_through_use_is_resolved_once_per_use() {
    let png = format!("data:image/png;base64,{}", b64(&png_rgba(16, 16, MAGENTA)));
    let uses = 7;
    let svg_text = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="64" height="64" viewBox="0 0 64 64"><defs><image id="i" width="64" height="64" xlink:href="{png}"/></defs>{}</svg>"#,
        r##"<use xlink:href="#i"/>"##.repeat(uses)
    );
    let calls = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&calls);
    let default = usvg::ImageHrefResolver::default_data_resolver();
    let resolvers = usvg::Resolvers {
        image_href: usvg::ImageHrefResolver {
            resolve_data: Box::new(move |mime, data, opts, resolvers| {
                counted.fetch_add(1, Ordering::SeqCst);
                default(mime, data, opts, resolvers)
            }),
            resolve_string: Box::new(|_, _, _| None),
        },
        ..usvg::Resolvers::default()
    };
    usvg::Tree::from_data(svg_text.as_bytes(), &usvg::Options::default(), &resolvers)
        .expect("parses");
    assert_eq!(calls.load(Ordering::SeqCst), uses, "one call per use");
    // The application's budget sees the same: the 7 uses are each charged (64 x 64 at least), and a
    // document of more than the budget's worth of uses is refused from the use that goes over.
    assert_eq!(svg::analyze(svg_text.as_bytes()).refused_pictures, 0);
}
