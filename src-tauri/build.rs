#[cfg(not(feature = "desktop"))]
fn main() {}

#[cfg(feature = "desktop")]
fn main() {
    let manifest = tauri_build::AppManifest::new().commands(&[
        "storage_status",
        "manager_run",
        "manager_cancel",
        "editor_catalog",
        "editor_open",
        "editor_create",
        "editor_save",
    ]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))
        .expect("Tauri build configuration is invalid");
}
