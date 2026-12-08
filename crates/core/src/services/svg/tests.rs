//! Unit tests of the pre-scan in `svg.rs` (RFC 045 S2). They need the crate-private function.
use super::*;

fn scan(s: &str) -> (u64, u64) {
    let r = scan_repetition(s.as_bytes());
    (r.longest_data_url, r.uses)
}

#[test]
fn it_finds_the_longest_url_and_counts_the_uses() {
    let svg = r##"<svg><image href="data:image/png;base64,AAAA"/><image href="data:text/plain,xy"/><use href="#i"/><use xlink:href="#i" x="1"></use><use
href="#i"/></svg>"##;
    assert_eq!(scan(svg), ("data:image/png;base64,AAAA".len() as u64, 3));
}

#[test]
fn both_quote_kinds_close_a_url_and_the_other_kind_does_not() {
    assert_eq!(
        scan(r#"<image href="data:a,b'c"/>"#),
        (10, 0),
        "a ' inside a \" URL"
    );
    assert_eq!(
        scan(r#"<image href='data:a,b"c'/>"#),
        (10, 0),
        "a \" inside a ' URL"
    );
    assert_eq!(scan(r#"<image href="data:a,bc"/>"#), (9, 0));
    assert_eq!(scan(r#"<image href='data:a,bc'/>"#), (9, 0));
}

#[test]
fn a_url_without_a_closing_quote_runs_to_the_end_of_the_file() {
    let svg = "<svg><image href=\"data:image/png;base64,AAAAAAAA";
    let from = svg.find("data:").expect("has a URL");
    assert_eq!(scan(svg), ((svg.len() - from) as u64, 0));
    // And without any quote before it: to the first quote of either kind, else the end.
    assert_eq!(scan("url(data:a,bb')"), (9, 0));
    assert_eq!(scan("url(data:a,bbcc"), (11, 0));
}

#[test]
fn only_use_elements_count() {
    assert_eq!(
        scan("<user/><use-x/><used/><us/><use"),
        (0, 0),
        "not use elements"
    );
    assert_eq!(scan("<use/><use ><use\t/><use\n/><use>"), (0, 5));
}

/// Decided: a comment and a CDATA section are skipped (nothing in them is an element or a
/// URL); a `<use` in an attribute value is counted (over-counting only refuses more, and a
/// well-formed attribute value cannot hold `<`).
#[test]
fn comments_and_cdata_are_skipped_and_an_attribute_value_is_not() {
    assert_eq!(scan("<!-- <use/><use/> data:aaaa --><use/>"), (0, 1));
    assert_eq!(scan("<![CDATA[ <use/> data:aaaa ]]><use/>"), (0, 1));
    assert_eq!(scan("<g title=\"<use/>\"><use/></g>"), (0, 2));
    // An unterminated comment hides the rest (such a file does not parse anyway).
    assert_eq!(scan("<use/><!-- <use/>"), (0, 1));
}

#[test]
fn the_product_is_over_the_limit_only_when_it_is_over() {
    let at = Repetition {
        longest_data_url: 300_000,
        uses: 5_000,
    };
    assert_eq!(300_000 * 5_000, MAX_REPEATED_URL_BYTES);
    assert!(!at.is_too_much(), "exactly the limit passes");
    assert!(
        Repetition { uses: 5_001, ..at }.is_too_much(),
        "one use more is over"
    );
    let huge = Repetition {
        longest_data_url: u64::MAX,
        uses: u64::MAX,
    };
    assert!(
        huge.is_too_much(),
        "the product saturates, it does not wrap"
    );
    assert!(
        !Repetition {
            longest_data_url: 8_000_000,
            uses: 0
        }
        .is_too_much()
    );
    assert!(
        !Repetition {
            longest_data_url: 0,
            uses: 400_000
        }
        .is_too_much()
    );
}

/// An honest SVG is far under the limit: a 500 KB embedded picture used 100 times is a
/// thirtieth of it.
#[test]
fn an_honest_logo_is_nowhere_near_the_limit() {
    let honest = Repetition {
        longest_data_url: 500_000,
        uses: 100,
    };
    assert!(honest.longest_data_url * honest.uses * 30 <= MAX_REPEATED_URL_BYTES);
    assert!(!honest.is_too_much());
}
