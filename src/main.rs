mod camera;
mod ini;
mod state;

use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use chrono::Local;
use clap::{Parser, Subcommand};

use camera::{Camera, CameraControl, CameraError};
use state::{
    apply_state, capture_anker_state, load_state, now_timestamp, save_state, Paths,
};

#[derive(Parser)]
#[command(
    name = "c200-keeper",
    version,
    about = "Keep Anker PowerConf C200 framing from resetting"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Save the current framing from AnkerWork
    Capture,
    /// Restore saved framing now
    Apply,
    /// Show saved framing
    Status,
    /// Save and immediately apply a zoom value
    SetZoom {
        /// 100 (1x) through 400 (4x)
        #[arg(allow_negative_numbers = true)]
        value: i32,
    },
    /// Run the background keeper
    Run {
        #[arg(long, default_value_t = 2.0)]
        interval: f64,
    },
    /// Set field of view directly
    Fov {
        /// 65, 78, or 95 degrees
        #[arg(allow_negative_numbers = true)]
        degrees: i32,
    },
    /// Set zoom directly
    Zoom {
        /// 100 (1x) through 400 (4x)
        #[arg(allow_negative_numbers = true)]
        value: i32,
    },
    /// Set pan and tilt directly
    Pantilt {
        #[arg(allow_negative_numbers = true)]
        pan: i32,
        #[arg(allow_negative_numbers = true)]
        tilt: i32,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match execute(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("c200-keeper: {error}");
            ExitCode::FAILURE
        }
    }
}

fn execute(cli: Cli) -> Result<(), CameraError> {
    match cli.command {
        Command::Capture => {
            let paths = Paths::discover()?;
            let state = capture_anker_state(&paths)?;
            apply_state(&state)?;
            println!(
                "Saved {} framing: zoom={}, pan={}, tilt={}, fov={}°",
                state.mode, state.zoom, state.pan, state.tilt, state.fov
            );
        }
        Command::Apply => {
            let paths = Paths::discover()?;
            apply_state(&load_state(&paths)?)?;
            println!("Saved framing restored");
        }
        Command::Status => {
            let paths = Paths::discover()?;
            let state = load_state(&paths)?;
            let json = serde_json::to_string_pretty(&state)
                .map_err(|error| CameraError::new(format!("Could not encode state: {error}")))?;
            println!("{json}");
        }
        Command::SetZoom { value } => {
            if !(100..=400).contains(&value) {
                return Err(CameraError::new("Zoom must be between 100 and 400"));
            }
            let paths = Paths::discover()?;
            let mut state = if paths.state_file.exists() {
                load_state(&paths)?
            } else {
                capture_anker_state(&paths)?
            };
            state.mode = "angle-frame".to_string();
            state.zoom = value;
            state.captured_at = now_timestamp();
            save_state(&paths, &state)?;
            apply_state(&state)?;
            println!(
                "Saved and applied zoom {value} ({}x)",
                zoom_multiplier(value)
            );
        }
        Command::Run { interval } => {
            let paths = Paths::discover()?;
            run_daemon(interval, &paths)?;
        }
        Command::Fov { degrees } => {
            let mut camera = Camera::open()?;
            camera.set_fov(degrees)?;
            println!("fov -> {degrees}");
        }
        Command::Zoom { value } => {
            let mut camera = Camera::open()?;
            camera.set_zoom(value)?;
            println!("zoom -> {value}");
        }
        Command::Pantilt { pan, tilt } => {
            let mut camera = Camera::open()?;
            camera.set_pan_tilt(pan, tilt)?;
            println!("pan/tilt -> {pan}, {tilt}");
        }
    }
    Ok(())
}

fn zoom_multiplier(value: i32) -> String {
    let formatted = format!("{:.2}", value as f64 / 100.0);
    formatted
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_string()
}

fn run_daemon(interval: f64, paths: &Paths) -> Result<(), CameraError> {
    let period = Duration::try_from_secs_f64(interval)
        .map_err(|_| CameraError::new("Interval must be a positive number of seconds"))?;
    if period.is_zero() {
        return Err(CameraError::new(
            "Interval must be a positive number of seconds",
        ));
    }
    if Instant::now().checked_add(period).is_none() {
        return Err(CameraError::new("Interval is too large"));
    }

    let stopped = Arc::new(AtomicBool::new(false));
    signal_hook::flag::register(signal_hook::consts::SIGTERM, Arc::clone(&stopped))
        .map_err(|error| CameraError::new(format!("Could not install SIGTERM handler: {error}")))?;
    signal_hook::flag::register(signal_hook::consts::SIGINT, Arc::clone(&stopped))
        .map_err(|error| CameraError::new(format!("Could not install SIGINT handler: {error}")))?;

    while !stopped.load(Ordering::Relaxed) {
        if let Err(error) = load_state(paths).and_then(|state| apply_state(&state)) {
            eprintln!("{} {error}", Local::now().format("%Y-%m-%d %H:%M:%S"));
        }

        let end = Instant::now()
            .checked_add(period)
            .ok_or_else(|| CameraError::new("Interval is too large"))?;
        while !stopped.load(Ordering::Relaxed) {
            let now = Instant::now();
            if now >= end {
                break;
            }
            thread::sleep((end - now).min(Duration::from_millis(250)));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn negative_numbers_are_accepted_for_camera_arguments() {
        let cli = Cli::try_parse_from(["c200-keeper", "pantilt", "-3600", "7200"]).unwrap();
        match cli.command {
            Command::Pantilt { pan, tilt } => {
                assert_eq!((pan, tilt), (-3600, 7200));
            }
            _ => panic!("expected pantilt command"),
        }

        let cli = Cli::try_parse_from(["c200-keeper", "set-zoom", "-1"]).unwrap();
        match cli.command {
            Command::SetZoom { value } => assert_eq!(value, -1),
            _ => panic!("expected set-zoom command"),
        }

        let cli = Cli::try_parse_from(["c200-keeper", "fov", "-65"]).unwrap();
        match cli.command {
            Command::Fov { degrees } => assert_eq!(degrees, -65),
            _ => panic!("expected fov command"),
        }
    }

    #[test]
    fn zoom_multiplier_matches_python_g_format() {
        assert_eq!(zoom_multiplier(100), "1");
        assert_eq!(zoom_multiplier(150), "1.5");
        assert_eq!(zoom_multiplier(175), "1.75");
        assert_eq!(zoom_multiplier(400), "4");
    }

    #[test]
    fn daemon_rejects_non_positive_or_invalid_intervals() {
        let directory = tempfile::tempdir().unwrap();
        let paths = Paths {
            config_dir: directory.path().join("C200 Keeper"),
            state_file: directory.path().join("C200 Keeper/framing.json"),
            anker_state: directory.path().join("anker.ini"),
        };
        for interval in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert!(run_daemon(interval, &paths).is_err());
        }
    }
}
