//! Notification-area icon. Left-click opens the main window.

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, TrayIcon, TrayIconBuilder, TrayIconEvent};

use crate::windows;

const TRAY_ID: &str = "dotnote-tray";

fn tray_icon_image() -> tauri::image::Image<'static> {
    tauri::image::Image::from_bytes(include_bytes!("../icons/32x32.png")).expect("32x32.png")
}

pub fn install_tray(app: &mut tauri::App) -> tauri::Result<TrayIcon> {
    let open = MenuItem::with_id(app, "open", "Open Dotnote", true, None::<&str>)?;
    let change = MenuItem::with_id(app, "change", "Change Dotnote URL…", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &change, &quit])?;

    let tray = TrayIconBuilder::with_id(TRAY_ID)
        .icon(tray_icon_image())
        .tooltip("Dotnote")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "quit" => app.exit(0),
            "open" => windows::show_main_window(app),
            "change" => windows::show_setup(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            let open = matches!(
                event,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    ..
                } | TrayIconEvent::DoubleClick {
                    button: MouseButton::Left,
                    ..
                }
            );
            if open {
                windows::show_main_window(tray.app_handle());
            }
        })
        .build(app)?;

    Ok(tray)
}
