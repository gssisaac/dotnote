fn main() {
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&["get_setup_state", "connect_deployment"]),
    ))
    .expect("failed to run tauri-build");
}
