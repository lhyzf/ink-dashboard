#![cfg_attr(
    all(windows, not(debug_assertions), not(feature = "snapshot")),
    windows_subsystem = "windows"
)]

mod balance;
mod cli;
mod config;
mod demo;
mod metrics;
mod sources;
mod ui;

use cli::Options;
use gpui::{
    App, Application, Bounds, QuitMode, TextRenderingMode, TitlebarOptions, WindowBounds,
    WindowOptions, prelude::*, px, size,
};

fn main() -> Result<(), String> {
    let options = Options::parse()?;
    let platform = gpui_platform::current_platform(false);
    let fonts = platform.text_system();
    Application::with_platform(platform)
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx: &mut App| {
            cx.set_text_rendering_mode(TextRenderingMode::Grayscale);
            let dimensions = size(px(options.size.0 as f32), px(options.size.1 as f32));
            let capturing = options.capturing();
            let display_id = if options.secondary && !capturing {
                let primary = cx.primary_display().map(|display| display.id());
                cx.displays()
                    .into_iter()
                    .find(|display| Some(display.id()) != primary)
                    .map(|display| display.id())
            } else {
                None
            };
            let bounds = Bounds::centered(display_id, dimensions, cx);
            #[cfg(feature = "snapshot")]
            let snapshot = options.snapshot.clone();
            #[cfg(feature = "snapshot")]
            let verify_ui = options.verify_ui.clone();
            let opening = cx.open_window(
                WindowOptions {
                    display_id,
                    // A dashboard on a second screen usually has no input focus.
                    // Preserve 60 Hz motion there, leaving power and thermal limits intact.
                    inactive_frame_interval: Some(std::time::Duration::from_secs_f64(1. / 60.)),
                    window_bounds: Some(if options.fullscreen {
                        WindowBounds::Fullscreen(bounds)
                    } else {
                        WindowBounds::Windowed(bounds)
                    }),
                    titlebar: Some(TitlebarOptions {
                        title: Some("Ink Dashboard".into()),
                        ..Default::default()
                    }),
                    window_min_size: Some(size(px(320.), px(240.))),
                    app_id: Some("com.inkdashboard.dashboard".into()),
                    show: !capturing,
                    focus: !capturing,
                    ..Default::default()
                },
                move |window, cx| cx.new(|cx| ui::Dashboard::new(&options, fonts, window, cx)),
            );
            cx.spawn(async move |cx| {
                let _handle = match opening.await {
                    Ok(handle) => handle,
                    Err(error) => {
                        eprintln!("无法打开 GPUI 窗口 {error}");
                        cx.update(|cx| cx.quit());
                        return;
                    }
                };
                #[cfg(feature = "snapshot")]
                if let Some(file) = snapshot {
                    let handle: gpui::AnyWindowHandle = _handle.into();
                    handle
                        .update(cx, |_, window, _| {
                            window.resize(dimensions / window.scale_factor())
                        })
                        .unwrap();
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(250))
                        .await;
                    if let Some(dir) = verify_ui {
                        ui::verify::run(_handle, cx, &dir).await;
                    } else {
                        handle
                            .update(cx, |_, window, cx| {
                                window.draw(cx).clear(cx);
                                let image = window.render_to_image().expect("read GPUI frame");
                                println!(
                                    "{}x{} at {}x",
                                    image.width(),
                                    image.height(),
                                    window.scale_factor()
                                );
                                image.save(file).expect("save snapshot");
                            })
                            .unwrap();
                    }
                    cx.update(|cx| cx.quit());
                }
            })
            .detach();
            if !capturing {
                cx.activate(true);
            }
        });
    Ok(())
}
