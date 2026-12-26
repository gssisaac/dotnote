use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{
    AppHandle, LogicalPosition, LogicalSize, Manager, PhysicalPosition, Url, WebviewUrl,
    WebviewWindow, WebviewWindowBuilder,
};
use tauri_plugin_opener::OpenerExt;

use crate::deployment::{self, SetupNotice};

pub const MAIN_WINDOW_LABEL: &str = "main";

const DEFAULT_WIDTH: f64 = 1280.0;
const DEFAULT_HEIGHT: f64 = 840.0;
const MIN_WIDTH: f64 = 960.0;
const MIN_HEIGHT: f64 = 640.0;

static RESTORING: AtomicBool = AtomicBool::new(false);
static SAVE_GEN: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Serialize, Deserialize)]
struct WindowGeometry {
    width: f64,
    height: f64,
    x: f64,
    y: f64,
}

fn geometry_path() -> Result<std::path::PathBuf, String> {
    Ok(deployment::app_data_dir()?.join("window.json"))
}

fn load_window_geometry() -> Option<WindowGeometry> {
    let path = geometry_path().ok()?;
    let raw = std::fs::read_to_string(path).ok()?;
    let geo: WindowGeometry = serde_json::from_str(&raw).ok()?;
    if !geo.width.is_finite() || !geo.height.is_finite() || !geo.x.is_finite() || !geo.y.is_finite()
    {
        return None;
    }
    Some(WindowGeometry {
        width: geo.width.max(MIN_WIDTH),
        height: geo.height.max(MIN_HEIGHT),
        x: geo.x,
        y: geo.y,
    })
}

fn read_geometry(window: &WebviewWindow) -> Option<WindowGeometry> {
    let scale = window.scale_factor().ok()?;
    if scale <= 0.0 {
        return None;
    }
    let size = window.inner_size().ok()?;
    let logical: LogicalSize<f64> = size.to_logical(scale);
    if logical.width < MIN_WIDTH - 1.0 || logical.height < MIN_HEIGHT - 1.0 {
        return None;
    }
    let position = window.outer_position().ok()?;
    let logical_pos: LogicalPosition<f64> =
        PhysicalPosition::new(position.x, position.y).to_logical(scale);
    Some(WindowGeometry {
        width: logical.width,
        height: logical.height,
        x: logical_pos.x,
        y: logical_pos.y,
    })
}

fn write_geometry(geo: &WindowGeometry) -> Result<(), String> {
    let path = geometry_path()?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("create data dir: {e}"))?;
    }
    let json = serde_json::to_string_pretty(geo).map_err(|e| e.to_string())? + "\n";
    std::fs::write(path, json).map_err(|e| e.to_string())
}

pub fn save_main_window_geometry(app: &AppHandle) {
    SAVE_GEN.fetch_add(1, Ordering::SeqCst);
    if RESTORING.load(Ordering::SeqCst) {
        return;
    }
    let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) else {
        return;
    };
    let Some(geo) = read_geometry(&window) else {
        return;
    };
    if let Err(err) = write_geometry(&geo) {
        log::warn!("failed to save window geometry: {err}");
    }
}

pub fn schedule_save_main_window_geometry(app: AppHandle) {
    if RESTORING.load(Ordering::SeqCst) {
        return;
    }
    let generation = SAVE_GEN.fetch_add(1, Ordering::SeqCst) + 1;
    thread::spawn(move || {
        thread::sleep(Duration::from_millis(300));
        if SAVE_GEN.load(Ordering::SeqCst) != generation {
            return;
        }
        save_main_window_geometry(&app);
    });
}

fn clamp_position(window: &WebviewWindow, x: f64, y: f64, width: f64, height: f64) -> (f64, f64) {
    let Ok(monitors) = window.available_monitors() else {
        return (x, y);
    };
    if monitors.is_empty() {
        return (x, y);
    }

    let mut best: Option<(f64, f64, f64, f64, f64)> = None;
    for monitor in &monitors {
        let scale = monitor.scale_factor();
        if scale <= 0.0 {
            continue;
        }
        let area = monitor.work_area();
        let mx = area.position.x as f64 / scale;
        let my = area.position.y as f64 / scale;
        let mw = area.size.width as f64 / scale;
        let mh = area.size.height as f64 / scale;
        let overlap_w = (x + width).min(mx + mw) - x.max(mx);
        let overlap_h = (y + height).min(my + mh) - y.max(my);
        let overlap = overlap_w.max(0.0) * overlap_h.max(0.0);
        let replace = best
            .map(|(_, _, _, _, prev)| overlap > prev)
            .unwrap_or(true);
        if replace {
            best = Some((mx, my, mw, mh, overlap));
        }
    }

    let Some((mx, my, mw, mh, _)) = best else {
        return (x, y);
    };

    let mut nx = x;
    let mut ny = y;
    if nx + width > mx + mw {
        nx = mx + mw - width;
    }
    if ny + height > my + mh {
        ny = my + mh - height;
    }
    if nx < mx {
        nx = mx;
    }
    if ny < my {
        ny = my;
    }
    (nx, ny)
}

fn apply_saved_geometry(window: &WebviewWindow) {
    let Some(geo) = load_window_geometry() else {
        return;
    };
    RESTORING.store(true, Ordering::SeqCst);
    let _ = window.set_size(LogicalSize::new(geo.width, geo.height));
    let (x, y) = clamp_position(window, geo.x, geo.y, geo.width, geo.height);
    let _ = window.set_position(LogicalPosition::new(x, y));
    RESTORING.store(false, Ordering::SeqCst);
}

pub fn show_main_window(app: &AppHandle) {
    let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) else {
        if let Err(err) = open_startup_window(app) {
            log::error!("failed to open main window: {err}");
        }
        return;
    };

    let visible = window.is_visible().unwrap_or(false);
    let minimized = window.is_minimized().unwrap_or(false);
    if (!visible || minimized) && read_geometry(&window).is_none() {
        apply_saved_geometry(&window);
    }
    let _ = window.unminimize();
    let _ = window.show();
    #[cfg(windows)]
    {
        let _ = window.set_always_on_top(true);
        let _ = window.set_always_on_top(false);
    }
    let _ = window.set_focus();
}

pub fn show_setup(app: &AppHandle) {
    show_main_window(app);
    if let Err(err) = navigate_setup(app) {
        log::error!("failed to open setup: {err}");
    }
}

pub fn navigate_setup(app: &AppHandle) -> Result<(), String> {
    let window = app
        .get_webview_window(MAIN_WINDOW_LABEL)
        .ok_or("main window is not open")?;
    window
        .navigate(
            "http://tauri.localhost/index.html"
                .parse()
                .map_err(|e| format!("setup url: {e}"))?,
        )
        .map_err(|e| format!("navigate setup: {e}"))
}

pub fn navigate_main_window(app: &AppHandle, url: Url) -> Result<(), String> {
    let window = app
        .get_webview_window(MAIN_WINDOW_LABEL)
        .ok_or("main window is not open")?;
    window
        .navigate(url)
        .map_err(|e| format!("navigate main window: {e}"))
}

fn startup_url() -> WebviewUrl {
    match deployment::load_saved_url() {
        Some(url) => WebviewUrl::External(url),
        None => WebviewUrl::App("index.html".into()),
    }
}

pub fn open_startup_window(app: &AppHandle) -> Result<(), String> {
    open_main_window(app, startup_url())
}

fn allow_navigation(app: &AppHandle, url: &Url) -> bool {
    if url.scheme() == "about" {
        return true;
    }
    if deployment::is_local_app_url(url) {
        return true;
    }
    if let Some(saved) = deployment::load_saved_url() {
        if deployment::is_same_deployment(url, &saved) {
            return true;
        }
    }
    if deployment::is_external_http(url) {
        let _ = app.opener().open_url(url.as_str(), None::<&str>);
    }
    false
}

pub fn open_main_window(app: &AppHandle, webview_url: WebviewUrl) -> Result<(), String> {
    if app.get_webview_window(MAIN_WINDOW_LABEL).is_some() {
        return Ok(());
    }

    let geo = load_window_geometry();
    let width = geo.as_ref().map(|g| g.width).unwrap_or(DEFAULT_WIDTH);
    let height = geo.as_ref().map(|g| g.height).unwrap_or(DEFAULT_HEIGHT);

    let nav_handle = app.clone();
    let new_window_handle = app.clone();

    let mut builder = WebviewWindowBuilder::new(app, MAIN_WINDOW_LABEL, webview_url)
        .title("Dotnote")
        .inner_size(width, height)
        .min_inner_size(MIN_WIDTH, MIN_HEIGHT)
        .resizable(true)
        .decorations(true)
        .accept_first_mouse(true)
        .disable_drag_drop_handler()
        .on_navigation(move |url| allow_navigation(&nav_handle, url))
        .on_new_window(move |url, _features| {
            if deployment::is_external_http(&url) {
                let _ = new_window_handle
                    .opener()
                    .open_url(url.as_str(), None::<&str>);
            }
            tauri::webview::NewWindowResponse::Deny
        });

    if let Some(geo) = geo.as_ref() {
        builder = builder.position(geo.x, geo.y);
    } else {
        builder = builder.center();
    }

    let window = builder
        .build()
        .map_err(|e| format!("create main window: {e}"))?;

    if geo.is_some() {
        apply_saved_geometry(&window);
    }

    let _ = window.show();
    let _ = window.set_focus();
    Ok(())
}

pub fn set_setup_notice(app: &AppHandle, message: Option<String>) {
    if let Some(state) = app.try_state::<SetupNotice>() {
        if let Ok(mut slot) = state.0.lock() {
            *slot = message;
        }
    }
}
