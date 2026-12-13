#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use diskk::app::DiskkApp;
use diskk::{icons, scanner};
use gpui::*;
use std::borrow::Cow;

fn load_embedded_fonts(cx: &App) {
    let _ = cx.text_system().add_fonts(vec![
        Cow::Borrowed(include_bytes!("../assets/fonts/IBMPlexSans-Regular.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/IBMPlexSans-Medium.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/IBMPlexSans-SemiBold.ttf")),
    ]);
}

fn main() {
    Application::new()
        .with_assets(icons::DiskkAssets)
        .run(|cx: &mut App| {
            load_embedded_fonts(cx);
            let bounds = Bounds::centered(None, size(px(1240.0), px(820.0)), cx);
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: Some(TitlebarOptions {
                        title: Some(SharedString::from("Diskk")),
                        appears_transparent: true,
                        ..Default::default()
                    }),
                    window_min_size: Some(size(px(860.0), px(560.0))),
                    ..Default::default()
                },
                |_window, cx| cx.new(|cx| DiskkApp::new(cx)),
            )
            .expect("Failed to open Diskk window");
            cx.activate(true);
            scanner::trim_working_set();
        });
}
