// SPDX-License-Identifier: GPL-3.0-only
//! The repo's po/ (Clock's and Calendar's own translations) fits the @tr strings of both apps and their shared parts.

#[test]
fn po_matches_the_tr_strings() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    neoui_kit::po::check(
        &root.join("po"),
        &[
            &root.join("crates/clock-ui/ui"),
            &root.join("crates/calendar-ui/ui"),
            &root.join("ui-shared"),
        ],
    );
}
