// SPDX-License-Identifier: GPL-3.0-only
//! Compiles the screens with the neoui kit (`@neoui`) and the parts Clock and Calendar share (`@dt-shared`, the
//! repo's `ui-shared/`).
//! The kit's translations (hy, ru) are bundled with the repo's own (`po/`, empty while the apps are English only).

fn main() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    neoui_kit::compile_po(
        "ui/app.slint",
        &[("dt-shared", root.join("ui-shared"))],
        &[root.join("po")],
    );
}
