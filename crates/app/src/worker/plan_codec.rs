//! `ExportPlan` and `ResizeAlgorithm` across the pipe (RFC 046, job S1).
//!
//! Field by field. The plan is rebuilt on `ExportPlan::default()` so that the retired `overrides`
//! (deprecated, no effect) is never named. A field added to the plan is **not** carried by itself:
//! `tests/plan.rs` lists the fields by name and fails until the codec carries the new one.

use logolig_core::{ExportPlan, ResizeAlgorithm, VtracerPreset, WebManifestSettings};

use super::wire::{Bad, MAX_SIZES, MAX_TEXT, Put, Take};

/// Every algorithm, in tag order.
pub const ALGORITHMS: [ResizeAlgorithm; 5] = [
    ResizeAlgorithm::Lanczos3,
    ResizeAlgorithm::MitchellNetravali,
    ResizeAlgorithm::CatmullRom,
    ResizeAlgorithm::Bilinear,
    ResizeAlgorithm::Nearest,
];

/// Every preset, in tag order.
pub const PRESETS: [VtracerPreset; 3] = [
    VtracerPreset::Sharp,
    VtracerPreset::Default,
    VtracerPreset::PhotoRich,
];

/// The tag of an algorithm. Exhaustive: a new variant does not compile until it is given one.
fn algorithm_tag(algorithm: ResizeAlgorithm) -> u8 {
    match algorithm {
        ResizeAlgorithm::Lanczos3 => 0,
        ResizeAlgorithm::MitchellNetravali => 1,
        ResizeAlgorithm::CatmullRom => 2,
        ResizeAlgorithm::Bilinear => 3,
        ResizeAlgorithm::Nearest => 4,
    }
}

fn preset_tag(preset: VtracerPreset) -> u8 {
    match preset {
        VtracerPreset::Sharp => 0,
        VtracerPreset::Default => 1,
        VtracerPreset::PhotoRich => 2,
    }
}

pub fn put_algorithm(out: &mut Put, algorithm: ResizeAlgorithm) {
    out.u8(algorithm_tag(algorithm));
}

pub fn take_algorithm(from: &mut Take) -> Result<ResizeAlgorithm, Bad> {
    ALGORITHMS
        .get(usize::from(from.u8()?))
        .copied()
        .ok_or(Bad::Tag)
}

fn put_sizes(out: &mut Put, sizes: &[u32]) -> Result<(), Bad> {
    if sizes.len() > MAX_SIZES {
        return Err(Bad::Count);
    }
    out.count(sizes.len())?;
    sizes.iter().for_each(|size| out.u32(*size));
    Ok(())
}

fn take_sizes(from: &mut Take) -> Result<Vec<u32>, Bad> {
    let n = from.count(MAX_SIZES)?;
    (0..n).map(|_| from.u32()).collect()
}

pub fn put_plan(out: &mut Put, plan: &ExportPlan) -> Result<(), Bad> {
    for flag in [
        plan.include_ico,
        plan.include_apple_touch,
        plan.include_html_snippet,
        plan.include_svg,
        plan.vectorize_on_raster,
        plan.monochrome,
        plan.keep_transparency,
        plan.include_microsoft_app_logos,
    ] {
        out.flag(flag);
    }
    put_algorithm(out, plan.algorithm);
    out.u8(preset_tag(plan.vtracer_preset));
    put_sizes(out, &plan.png_sizes)?;
    put_sizes(out, &plan.ico_sizes)?;
    out.flag(plan.web_manifest.is_some());
    if let Some(manifest) = &plan.web_manifest {
        for text in [
            &manifest.name,
            &manifest.short_name,
            &manifest.theme_color,
            &manifest.background_color,
        ] {
            out.text(text, MAX_TEXT)?;
        }
    }
    Ok(())
}

pub fn take_plan(from: &mut Take) -> Result<ExportPlan, Bad> {
    let mut flags = [false; 8];
    for flag in &mut flags {
        *flag = from.flag()?;
    }
    let algorithm = take_algorithm(from)?;
    let vtracer_preset = PRESETS
        .get(usize::from(from.u8()?))
        .copied()
        .ok_or(Bad::Tag)?;
    let png_sizes = take_sizes(from)?;
    let ico_sizes = take_sizes(from)?;
    let web_manifest = if from.flag()? {
        Some(WebManifestSettings {
            name: from.text(MAX_TEXT)?,
            short_name: from.text(MAX_TEXT)?,
            theme_color: from.text(MAX_TEXT)?,
            background_color: from.text(MAX_TEXT)?,
        })
    } else {
        None
    };
    let [
        include_ico,
        include_apple_touch,
        include_html_snippet,
        include_svg,
        vectorize_on_raster,
        monochrome,
        keep_transparency,
        include_microsoft_app_logos,
    ] = flags;
    Ok(ExportPlan {
        include_ico,
        include_apple_touch,
        include_html_snippet,
        include_svg,
        vectorize_on_raster,
        monochrome,
        keep_transparency,
        include_microsoft_app_logos,
        algorithm,
        vtracer_preset,
        png_sizes,
        ico_sizes,
        web_manifest,
        ..ExportPlan::default()
    })
}
