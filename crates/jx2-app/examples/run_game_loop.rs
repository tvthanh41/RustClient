//! Example: run_game_loop
//!
//! Demonstrates the Dual-Rate Game Loop (18 TPS Fixed + 60 FPS Render) running
//! in real time with the frame pacer and statistics logging.
//! Supports `--headless-timeout <frames>` for automated testing.

use std::env;
use std::time::Instant;
use tracing::{info, Level};
use tracing_subscriber::FmtSubscriber;

use jx2_app::game_loop::GameLoop;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let subscriber = FmtSubscriber::builder()
        .with_max_level(Level::INFO)
        .finish();
    tracing::subscriber::set_global_default(subscriber)?;

    let args: Vec<String> = env::args().collect();
    let mut max_frames = 180; // Default ~3 seconds at 60 FPS
    for i in 0..args.len() {
        if args[i] == "--headless-timeout" && i + 1 < args.len() {
            max_frames = args[i + 1].parse::<u64>().unwrap_or(180);
        }
    }

    info!("Initializing Dual-Rate Game Loop (Target Render: 60 FPS, Target Logic: 18 TPS)...");
    let mut game_loop = GameLoop::new(60);

    let mut entity_x = 0.0f32;
    let mut entity_prev_x = 0.0f32;
    let speed_per_tick = 10.0f32; // Moves 10 units per 18 TPS tick

    let start_time = Instant::now();

    while game_loop.total_frames() < max_frames {
        let step = game_loop.update();

        // 1. Run fixed logic ticks (18 TPS)
        for _ in 0..step.ticks {
            entity_prev_x = entity_x;
            entity_x += speed_per_tick;
        }

        // 2. Render frame with sub-tick interpolation alpha in [0.0, 1.0)
        let interpolated_x = entity_prev_x + (entity_x - entity_prev_x) * step.alpha;
        let frame = game_loop.total_frames();
        if frame.is_multiple_of(30) {
            info!(
                "Frame {:04}: Ticks={:04}, Pos={:.2} (Alpha={:.2}), FPS={:.1}, TPS={:.1}",
                frame,
                game_loop.total_ticks(),
                interpolated_x,
                step.alpha,
                game_loop.current_fps(),
                game_loop.current_tps()
            );
        }

        // 3. Apply frame pacing
        game_loop.end_frame();
    }

    let elapsed = start_time.elapsed();
    info!(
        "Dual-Rate loop completed {} frames in {:.2}s. Total ticks: {}",
        game_loop.total_frames(),
        elapsed.as_secs_f64(),
        game_loop.total_ticks()
    );

    Ok(())
}
