//! Example: test_input
//!
//! Interactive application window running the dual-rate game loop and the input pipeline.
//! Captures keyboard, mouse, and IME events, displaying coordinates and states in real-time.
//! Supports `--headless-timeout <frames>` for automated tests.

use std::env;
use tracing::{info, Level};
use tracing_subscriber::FmtSubscriber;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::WindowId;

use jx2_app::config::AppConfig;
use jx2_app::game_loop::GameLoop;
use jx2_app::input::{InputPipeline, VirtualCanvas};
use jx2_app::keycodes::KeyCode;
use jx2_app::window::AppWindow;

struct InputTestApp {
    config: AppConfig,
    window: Option<AppWindow>,
    input: InputPipeline,
    game_loop: GameLoop,
    timeout_frames: Option<u64>,
}

impl ApplicationHandler for InputTestApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_none() {
            let win = AppWindow::create(event_loop, self.config.clone())
                .expect("Failed to create test window");
            let p_size = win.physical_size();
            self.input = InputPipeline::new(
                VirtualCanvas::new(800.0, 600.0),
                p_size.width,
                p_size.height,
            );
            win.request_redraw();
            self.window = Some(win);
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        if let Some(mapped) = self.input.handle_window_event(&event) {
            match &mapped {
                jx2_app::input::InputEvent::KeyDown { code, .. } => {
                    info!("Key Pressed: {:?}", code);
                    if *code == KeyCode::Escape {
                        info!("Escape pressed, exiting");
                        event_loop.exit();
                    }
                }
                jx2_app::input::InputEvent::MouseDown { button, logical } => {
                    info!(
                        "Mouse Pressed: {:?} at Logical ({:.1}, {:.1})",
                        button, logical.0, logical.1
                    );
                }
                jx2_app::input::InputEvent::MouseMove { physical, logical } => {
                    // Only log intermittently to avoid spam
                    let frame = self.game_loop.total_frames();
                    if frame.is_multiple_of(60) {
                        info!(
                            "Cursor: Physical ({:.0}, {:.0}) -> Virtual ({:.1}, {:.1})",
                            physical.0, physical.1, logical.0, logical.1
                        );
                    }
                }
                jx2_app::input::InputEvent::ImeCommit(text) => {
                    info!("IME Text Committed: '{}'", text);
                }
                _ => {}
            }
        }

        match event {
            WindowEvent::CloseRequested => {
                info!("Window closed, exiting");
                event_loop.exit();
            }
            WindowEvent::RedrawRequested => {
                let step = self.game_loop.update();

                for _ in 0..step.ticks {
                    // Consume any pending events in the input queue
                    for ev in self.input.drain_events() {
                        let _ = ev;
                    }
                }

                if let Some(max_frames) = self.timeout_frames {
                    if self.game_loop.total_frames() >= max_frames {
                        info!(
                            "Reached automated test limit ({} frames), exiting cleanly",
                            max_frames
                        );
                        event_loop.exit();
                        return;
                    }
                }

                if let Some(w) = &self.window {
                    w.request_redraw();
                }

                self.game_loop.end_frame();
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

    let mut config = AppConfig::default();
    config.title = "Võ Lâm Truyền Kỳ 2 - Input Pipeline Test".to_string();
    config.mode = jx2_app::config::WindowMode::Windowed;

    let event_loop = EventLoop::new()?;
    event_loop.set_control_flow(ControlFlow::Poll);

    let mut app = InputTestApp {
        config,
        window: None,
        input: InputPipeline::default(),
        game_loop: GameLoop::new(60),
        timeout_frames,
    };

    info!("Starting input test app...");
    event_loop.run_app(&mut app)?;

    info!("Input test finished cleanly");
    Ok(())
}
