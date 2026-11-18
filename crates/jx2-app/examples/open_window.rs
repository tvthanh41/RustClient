//! Example: open_window
//!
//! Loads `config.ini` (or uses defaults) and creates a native window using `winit`.
//! If `--headless-timeout <frames>` is passed, exits after rendering that many frames
//! to enable automated headless/CI testing.

use std::env;
use std::path::Path;
use tracing::{info, Level};
use tracing_subscriber::FmtSubscriber;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::WindowId;

use jx2_app::config::AppConfig;
use jx2_app::window::AppWindow;

struct SimpleWindowApp {
    config: AppConfig,
    window: Option<AppWindow>,
    timeout_frames: Option<u64>,
    frames: u64,
}

impl ApplicationHandler for SimpleWindowApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_none() {
            info!("Creating application window...");
            let window = AppWindow::create(event_loop, self.config.clone())
                .expect("Failed to create window");
            window.request_redraw();
            self.window = Some(window);
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::CloseRequested => {
                info!("Close requested, exiting application");
                event_loop.exit();
            }
            WindowEvent::RedrawRequested => {
                self.frames += 1;
                if let Some(max_frames) = self.timeout_frames {
                    if self.frames >= max_frames {
                        info!(
                            "Reached automated frame limit ({}), exiting cleanly",
                            max_frames
                        );
                        event_loop.exit();
                        return;
                    }
                }

                // Request continuous rendering
                if let Some(w) = &self.window {
                    w.request_redraw();
                }
            }
            _ => {}
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let subscriber = FmtSubscriber::builder()
        .with_max_level(Level::INFO)
        .finish();
    tracing::subscriber::set_global_default(subscriber)?;

    let args: Vec<String> = env::args().collect();
    let mut timeout_frames = None;
    for i in 0..args.len() {
        if args[i] == "--headless-timeout" && i + 1 < args.len() {
            timeout_frames = args[i + 1].parse::<u64>().ok();
        }
    }

    // Try loading config from original client folder or local folder
    let config_path = Path::new(r"D:\Games\Volam\Client-2021-Offline-Original\config.ini");
    let mut config = if config_path.exists() {
        info!("Loading configuration from {:?}", config_path);
        AppConfig::from_file_or_default(config_path)
    } else {
        AppConfig::default()
    };

    // For test example, force windowed mode so it doesn't take over whole screen during test
    config.mode = jx2_app::config::WindowMode::Windowed;
    config.title = "Võ Lâm Truyền Kỳ 2 - Rust Client (Window Test)".to_string();

    let event_loop = EventLoop::new()?;
    event_loop.set_control_flow(ControlFlow::Poll);

    let mut app = SimpleWindowApp {
        config,
        window: None,
        timeout_frames,
        frames: 0,
    };

    info!("Starting event loop...");
    event_loop.run_app(&mut app)?;

    info!("Window test completed successfully");
    Ok(())
}
