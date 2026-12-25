//! The tray or menu bar icon (PRD 2.0 §14, #770): it shows and hides the
//! window, quits the app, and draws the worst usage meter as a ring when the
//! UI sends one through `set_tray_gauge`.

use tauri::{
    image::Image,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager, Runtime,
};

use crate::tray_gauge;

const TRAY: &str = "main";

/// Puts the icon in the tray, with its menu.
pub fn build<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "Show Ingenious", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Ingenious", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &quit])?;
    let mut tray = TrayIconBuilder::with_id(TRAY)
        .tooltip("Ingenious")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "show" => show_window(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_window(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

/// Brings the window back and to the front.
pub fn show_window<R: Runtime>(app: &AppHandle<R>) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// The share of a meter used, as a whole percent from 0 to 100.
pub fn percent(ratio: f64) -> u8 {
    if ratio.is_nan() {
        return 0;
    }
    (ratio.clamp(0.0, 1.0) * 100.0).round() as u8
}

/// Draws the highest usage meter on the icon, or puts the app's own icon
/// back when `ratio` is empty; `tooltip` names what the ring shows.
#[tauri::command]
pub fn set_tray_gauge<R: Runtime>(
    app: AppHandle<R>,
    ratio: Option<f64>,
    tooltip: String,
) -> Result<(), String> {
    let Some(tray) = app.tray_by_id(TRAY) else {
        return Err("the tray icon is not available".into());
    };
    let icon = match ratio {
        Some(ratio) => Some(Image::new_owned(
            tray_gauge::pixels(percent(ratio)),
            tray_gauge::SIZE,
            tray_gauge::SIZE,
        )),
        None => app.default_window_icon().cloned(),
    };
    tray.set_icon(icon).map_err(|e| e.to_string())?;
    let tooltip = if tooltip.is_empty() {
        "Ingenious".to_string()
    } else {
        tooltip
    };
    tray.set_tooltip(Some(tooltip)).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::percent;

    #[test]
    fn the_ratio_becomes_a_whole_percent_within_bounds() {
        assert_eq!(percent(0.0), 0);
        assert_eq!(percent(0.426), 43);
        assert_eq!(percent(1.0), 100);
        assert_eq!(percent(3.0), 100);
        assert_eq!(percent(-1.0), 0);
        assert_eq!(percent(f64::NAN), 0);
    }
}
