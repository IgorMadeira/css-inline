use css_inline::CSSInliner;
use test_case::test_case;

#[test_case("<tr><th colspan=2 rowspan=2></th><td></td></tr>\
             <tr><td colspan=3></td></tr>", 5; "implicit body and combined spans")]
#[test_case("<tr><td></td><td rowspan=3></td></tr>\
             <tr><td colspan=2 rowspan=2></td></tr>\
             <tr><td></td></tr><tr><td colspan=4></td></tr>", 4; "overlapping spans expire")]
#[test_case("<tfoot><tr><td rowspan=0 colspan=4></td></tr></tfoot>\
             <thead><tr><th rowspan=5></th></tr></thead>\
             <tbody><tr><td rowspan=0></td></tr><tr></tr><tr><td colspan=4></td></tr></tbody>\
             <tbody><tr><td colspan=4></td></tr></tbody>", 5; "row spans stay inside each group")]
#[test_case("<tfoot><tr><td colspan=6></td></tr></tfoot><tbody></tbody>", 6; "leading footer")]
#[test_case("<caption>Columns</caption><colgroup span=2></colgroup>\
             <colgroup span=99><col span=3><col></colgroup><tr><td></td></tr>\
             <colgroup span=12></colgroup>", 6; "only leading column declarations contribute")]
#[test_case("<col span=2><tr><td colspan=3></td></tr>", 3; "row can exceed declared width")]
#[test_case("<tr><td></td><td rowspan=2 colspan=3></td></tr>\
             <tr><td></td><td></td></tr>", 5; "skip occupied columns after a gap")]
#[test_case("<tr><td colspan=0 rowspan=-1></td><td colspan=-2></td><td colspan=no></td>\
             <td colspan=' +2x'></td><td colspan=1000000000000000000000></td></tr>",
            1005; "normalize raw HTML span attributes")]
fn table_columns(contents: &str, expected: usize) {
    let html = format!("<table>{contents}</table>");
    let output = CSSInliner::options()
        .count_table_columns(true)
        .build()
        .inline_fragment(&html, "")
        .unwrap();
    assert!(
        output.starts_with(&format!(r#"<table bd-column-count="{expected}">"#)),
        "{output}"
    );
}

#[test]
fn nested_tables_in_document() {
    let output = CSSInliner::options()
        .count_table_columns(true)
        .build()
        .inline(r#"<style>table[bd-column-count="1"] { color: red }</style>
                   <table bd-column-count="old"><tr><td><table><col span=4></table></td></tr></table>"#)
        .unwrap();
    assert!(
        output.contains(r#"<table bd-column-count="1" style="color: red;"#),
        "{output}"
    );
    assert!(output.contains(r#"<td><table bd-column-count="4">"#));
    assert_eq!(output.matches("bd-column-count=").count(), 2);
}

#[test]
fn empty_tables_and_non_tables() {
    let html =
        r#"<table></table><table bd-column-count="old"></table><p bd-column-count="old"></p>"#;
    assert_eq!(
        CSSInliner::default().inline_fragment(html, "").unwrap(),
        html
    );
    assert_eq!(
        CSSInliner::options()
            .count_table_columns(true)
            .build()
            .inline_fragment(html, "")
            .unwrap(),
        r#"<table bd-column-count="0"></table><table bd-column-count="0"></table><p bd-column-count="old"></p>"#
    );
}
