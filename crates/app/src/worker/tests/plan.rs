//! The plan across the pipe: every field comes back, and a field that is added must be carried.

use logolig_core::{ExportPlan, ResizeAlgorithm, VtracerPreset, WebManifestSettings};

use crate::worker::plan_codec::{
    ALGORITHMS, PRESETS, put_algorithm, put_plan, take_algorithm, take_plan,
};
use crate::worker::wire::{Bad, MAX_SIZES, Put, Take};

use super::support::full_plan;

/// The names of the fields a `{:#?}` print shows at this indent.
fn fields_at(debug: &str, indent: usize) -> Vec<String> {
    let pad = " ".repeat(indent);
    debug
        .lines()
        .filter_map(|line| line.strip_prefix(&pad))
        .filter(|rest| !rest.starts_with(' '))
        .filter_map(|rest| rest.split_once(": "))
        .map(|(name, _)| name.to_string())
        .collect()
}

fn through(plan: &ExportPlan) -> Result<ExportPlan, Bad> {
    let mut put = Put::default();
    put_plan(&mut put, plan)?;
    let mut take = Take::new(&put.0);
    let back = take_plan(&mut take)?;
    take.done()?;
    Ok(back)
}

#[test]
fn a_plan_with_every_field_changed_comes_back_equal() {
    let plan = full_plan();
    let back = through(&plan).expect("fits");
    assert_eq!(format!("{back:#?}"), format!("{plan:#?}"));
    // And the plan really differs from the default in every field the codec carries.
    let (default, shown) = (
        format!("{:#?}", ExportPlan::default()),
        format!("{plan:#?}"),
    );
    for name in carried_fields() {
        assert_ne!(
            block_of(&shown, name),
            block_of(&default, name),
            "the sample plan leaves `{name}` at its default"
        );
    }
}

/// The lines of one field in a `{:#?}` print: from its name to the next field.
fn block_of(debug: &str, name: &str) -> Vec<String> {
    let start = format!("    {name}: ");
    debug
        .lines()
        .skip_while(|line| !line.starts_with(&start))
        .enumerate()
        .take_while(|(i, line)| {
            *i == 0
                || line.starts_with("     ")
                || line.starts_with("    ]")
                || line.starts_with("    )")
        })
        .map(|(_, line)| line.to_string())
        .collect()
}

/// The fields of `ExportPlan` that cross, by name. `overrides` is the retired field: no effect, not
/// carried. **When a field is added to `ExportPlan` this list is out of date and the next test
/// fails: carry the field in `plan_codec.rs`, give `full_plan` a non-default value for it, and
/// add its name here.**
fn carried_fields() -> Vec<&'static str> {
    vec![
        "include_ico",
        "include_apple_touch",
        "png_sizes",
        "include_html_snippet",
        "algorithm",
        "ico_sizes",
        "include_svg",
        "vectorize_on_raster",
        "vtracer_preset",
        "web_manifest",
        "monochrome",
        "keep_transparency",
        "include_microsoft_app_logos",
    ]
}

#[test]
fn every_field_of_the_plan_is_carried_or_named_as_retired() {
    let shown = format!("{:#?}", ExportPlan::default());
    let mut found = fields_at(&shown, 4);
    let mut expected: Vec<String> = carried_fields().iter().map(|s| (*s).to_string()).collect();
    expected.push("overrides".to_string());
    found.sort();
    expected.sort();
    assert_eq!(
        found, expected,
        "`ExportPlan` has changed: carry the new field in the worker's codec (see `carried_fields`)"
    );
}

#[test]
fn every_field_of_the_manifest_settings_is_carried() {
    let plan = ExportPlan {
        web_manifest: Some(WebManifestSettings::default()),
        ..ExportPlan::default()
    };
    let shown = format!("{plan:#?}");
    let mut found = fields_at(&shown, 12);
    found.sort();
    assert_eq!(
        found,
        ["background_color", "name", "short_name", "theme_color"],
        "`WebManifestSettings` has changed: carry the new field in `put_plan` and `take_plan`"
    );
}

#[test]
fn every_algorithm_and_every_preset_comes_back() {
    for algorithm in ALGORITHMS {
        let mut put = Put::default();
        put_algorithm(&mut put, algorithm);
        assert_eq!(take_algorithm(&mut Take::new(&put.0)), Ok(algorithm));
    }
    // The tables hold every variant once: the plan keeps each preset through the codec.
    for preset in PRESETS {
        let plan = ExportPlan {
            vtracer_preset: preset,
            ..ExportPlan::default()
        };
        assert_eq!(through(&plan).expect("fits").vtracer_preset, preset);
    }
    assert_eq!(
        [ALGORITHMS.len(), PRESETS.len()],
        [5, 3],
        "a variant was added: the tables and the tags must follow"
    );
    // A tag that names nothing.
    assert_eq!(take_algorithm(&mut Take::new(&[5])), Err(Bad::Tag));
    let _ = (ResizeAlgorithm::default(), VtracerPreset::default());
}

#[test]
fn a_plan_without_a_manifest_comes_back_without_one() {
    let plan = ExportPlan::default();
    assert!(through(&plan).expect("fits").web_manifest.is_none());
}

#[test]
fn a_list_of_sizes_over_its_maximum_is_refused_both_ways() {
    let too_many = ExportPlan {
        png_sizes: vec![32; MAX_SIZES + 1],
        ..ExportPlan::default()
    };
    assert_eq!(through(&too_many).err(), Some(Bad::Count));
    let at_the_limit = ExportPlan {
        png_sizes: vec![32; MAX_SIZES],
        ..ExportPlan::default()
    };
    assert_eq!(
        through(&at_the_limit).expect("fits").png_sizes.len(),
        MAX_SIZES
    );

    // The reader refuses a count that lies, before it reads that many.
    let mut put = Put::default();
    put_plan(&mut put, &ExportPlan::default()).expect("fits");
    // 8 flags, algorithm, preset, then the count of png sizes.
    put.0[10..14].copy_from_slice(&u32::MAX.to_le_bytes());
    assert_eq!(take_plan(&mut Take::new(&put.0)).err(), Some(Bad::Count));
}

#[test]
fn a_manifest_text_over_its_maximum_is_refused() {
    let plan = ExportPlan {
        web_manifest: Some(WebManifestSettings {
            name: "n".repeat(4097),
            ..WebManifestSettings::default()
        }),
        ..ExportPlan::default()
    };
    assert_eq!(through(&plan).err(), Some(Bad::TooLong));
}

#[test]
fn a_truncated_plan_is_refused_at_every_cut() {
    let mut put = Put::default();
    put_plan(&mut put, &full_plan()).expect("fits");
    for cut in 0..put.0.len() {
        assert!(
            take_plan(&mut Take::new(&put.0[..cut])).is_err(),
            "cut at {cut}"
        );
    }
}
