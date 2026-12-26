mod autostart;
mod deployment;
mod tray;
mod windows;

use serde::Serialize;
use tauri::{Manager, RunEvent, WindowEvent};

use crate::deployment::{parse_deployment_url, probe_deployment, save_url, SetupNotice};

#[derive(Serialize)]
struct SetupState {
    saved_url: Option<String>,
    notice: Option<String>,
}

#[tauri::command]
fn get_setup_state(app: tauri::AppHandle) -> SetupState {
    let notice = app
        .try_state::<SetupNotice>()
        .and_then(|state| state.0.lock().ok().and_then(|slot| slot.clone()));
    SetupState {
        saved_url: deployment::load_saved_url().map(|url| url.as_str().trim_end_matches('/').to_string()),
        notice,
    }
}

#[tauri::command]
async fn connect_deployment(app: tauri::AppHandle, url: String) -> Result<String, String> {
    let parsed = parse_deployment_url(&url)?;
    let probe_target = parsed.clone();
    tauri::async_runtime::spawn_blocking(move || probe_deployment(&probe_target))
        .await
        .map_err(|e| format!("health check failed: {e}"))??;
    save_url(&parsed)?;
    windows::set_setup_notice(&app, None);
    windows::navigate_main_window(&app, parsed.clone())?;
    Ok(parsed.as_str().trim_end_matches('/').to_string())
}

fn probe_saved_deployment(app: tauri::AppHandle) {
    let Some(url) = deployment::load_saved_url() else {
        return;
    };
    std::thread::spawn(move || match probe_deployment(&url) {
        Ok(()) => {}
        Err(err) => {
            log::warn!("saved Dotnote URL failed health check: {err}");
            windows::set_setup_notice(
                &app,
                Some(format!(
                    "Could not open {}. {err} Enter the URL again.",
                    url.as_str().trim_end_matches('/')
                )),
            );
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || {
                let _ = windows::navigate_setup(&handle);
            });
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_log::Builder::default().build())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            log::info!("second Dotnote instance requested; focusing existing window");
            windows::show_main_window(app);
        }))
        .manage(SetupNotice::default())
        .invoke_handler(tauri::generate_handler![get_setup_state, connect_deployment])
        .on_window_event(|window, event| {
            if window.label() != windows::MAIN_WINDOW_LABEL {
                return;
            }
            match event {
                WindowEvent::CloseRequested { api, .. } => {
                    api.prevent_close();
                    windows::save_main_window_geometry(window.app_handle());
                    let _ = window.hide();
                }
                WindowEvent::Resized(_) | WindowEvent::Moved(_) => {
                    windows::schedule_save_main_window_geometry(window.app_handle().clone());
                }
                _ => {}
            }
        })
        .setup(|app| {
            let tray = tray::install_tray(app)?;
            app.manage(tray);

            let handle = app.handle().clone();
            if let Err(err) = windows::open_startup_window(&handle) {
                log::error!("failed to open main window: {err}");
            }

            autostart::enable();
            probe_saved_deployment(handle);
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building Dotnote")
        .run(|app, event| match event {
            RunEvent::ExitRequested { .. } => {
                windows::save_main_window_geometry(app);
            }
            _ => {}
        });
}
