//! Saved framing, AnkerWork capture, and application to the camera.

use std::fs;
use std::path::{Path, PathBuf};

use chrono::Local;
use serde::{Deserialize, Serialize};

use crate::camera::{Camera, CameraControl, CameraError};
use crate::ini::{parse_bool, parse_config_section, parse_int};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    pub mode: String,
    pub zoom: i32,
    pub pan: i32,
    pub tilt: i32,
    pub fov: i32,
    pub captured_at: String,
}

#[derive(Debug, Clone)]
pub struct Paths {
    pub config_dir: PathBuf,
    pub state_file: PathBuf,
    pub anker_state: PathBuf,
}

impl Paths {
    pub fn discover() -> Result<Self, CameraError> {
        let home = dirs::home_dir()
            .ok_or_else(|| CameraError::new("Could not determine the home directory"))?;
        let application_support = home.join("Library").join("Application Support");
        let config_dir = application_support.join("C200 Keeper");
        Ok(Self {
            state_file: config_dir.join("framing.json"),
            config_dir,
            anker_state: application_support
                .join("AnkerWork")
                .join("datainfo_A3369.ini"),
        })
    }
}

pub fn now_timestamp() -> String {
    Local::now().format("%Y-%m-%dT%H:%M:%S%z").to_string()
}

fn io_error(action: &str, path: &Path, error: std::io::Error) -> CameraError {
    CameraError::new(format!("{action} {}: {error}", path.display()))
}

pub fn load_state(paths: &Paths) -> Result<State, CameraError> {
    if !paths.state_file.exists() {
        return Err(CameraError::new(
            "No saved framing. Run capture after adjusting the camera in AnkerWork.",
        ));
    }
    let text = fs::read_to_string(&paths.state_file)
        .map_err(|error| io_error("Could not read", &paths.state_file, error))?;
    serde_json::from_str(&text).map_err(|error| {
        CameraError::new(format!(
            "Could not parse {}: {error}",
            paths.state_file.display()
        ))
    })
}

pub fn save_state(paths: &Paths, state: &State) -> Result<(), CameraError> {
    fs::create_dir_all(&paths.config_dir)
        .map_err(|error| io_error("Could not create", &paths.config_dir, error))?;
    let json = serde_json::to_string_pretty(state)
        .map_err(|error| CameraError::new(format!("Could not encode state: {error}")))?;
    let temporary = paths.state_file.with_extension("tmp");
    fs::write(&temporary, format!("{json}\n"))
        .map_err(|error| io_error("Could not write", &temporary, error))?;
    fs::rename(&temporary, &paths.state_file)
        .map_err(|error| io_error("Could not replace", &paths.state_file, error))
}

pub fn capture_anker_state(paths: &Paths) -> Result<State, CameraError> {
    if !paths.anker_state.exists() {
        return Err(CameraError::new(format!(
            "AnkerWork settings were not found at {}",
            paths.anker_state.display()
        )));
    }
    let contents = fs::read_to_string(&paths.anker_state)
        .map_err(|error| io_error("Could not read", &paths.anker_state, error))?;
    let values = parse_config_section(&contents)?;
    let frame_mode = match values.get("framemode") {
        Some(value) => parse_bool(value)?,
        None => false,
    };
    let state = State {
        mode: if frame_mode { "angle-frame" } else { "fov" }.to_string(),
        zoom: parse_int(&values, "zoom", 100)?,
        pan: parse_int(&values, "pan", 0)?,
        tilt: parse_int(&values, "tilt", 0)?,
        fov: parse_int(&values, "fovvalue", 95)?,
        captured_at: now_timestamp(),
    };
    save_state(paths, &state)?;
    Ok(state)
}

pub fn apply_state_to<C: CameraControl>(state: &State, camera: &mut C) -> Result<(), CameraError> {
    if state.mode == "angle-frame" {
        camera.set_pan_tilt(state.pan, state.tilt)?;
        camera.set_zoom(state.zoom)?;
    } else {
        camera.set_fov(state.fov)?;
    }
    Ok(())
}

pub fn apply_state(state: &State) -> Result<(), CameraError> {
    let mut camera = Camera::open()?;
    apply_state_to(state, &mut camera)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    struct FakeCamera {
        calls: Rc<RefCell<Vec<(&'static str, i32, i32)>>>,
    }

    impl FakeCamera {
        fn new() -> (Self, Rc<RefCell<Vec<(&'static str, i32, i32)>>>) {
            let calls = Rc::new(RefCell::new(Vec::new()));
            (Self { calls: Rc::clone(&calls) }, calls)
        }
    }

    impl CameraControl for FakeCamera {
        fn set_fov(&mut self, degrees: i32) -> Result<(), CameraError> {
            self.calls.borrow_mut().push(("fov", degrees, 0));
            Ok(())
        }

        fn set_zoom(&mut self, value: i32) -> Result<(), CameraError> {
            self.calls.borrow_mut().push(("zoom", value, 0));
            Ok(())
        }

        fn set_pan_tilt(&mut self, pan: i32, tilt: i32) -> Result<(), CameraError> {
            self.calls.borrow_mut().push(("pan_tilt", pan, tilt));
            Ok(())
        }
    }

    fn temp_paths(contents: &str) -> (tempfile::TempDir, Paths) {
        let directory = tempfile::tempdir().unwrap();
        let config_dir = directory.path().join("C200 Keeper");
        let anker_state = directory.path().join("anker.ini");
        fs::write(&anker_state, contents).unwrap();
        let paths = Paths {
            state_file: config_dir.join("framing.json"),
            config_dir,
            anker_state,
        };
        (directory, paths)
    }

    #[test]
    fn capture_angle_frame() {
        let (_directory, paths) = temp_paths(
            "[config]\nframeMode=1\nzoom=175\npan=-3600\ntilt=7200\nfovValue=78\n",
        );
        let state = capture_anker_state(&paths).unwrap();
        assert_eq!(state.mode, "angle-frame");
        assert_eq!(state.zoom, 175);
        assert_eq!(state.pan, -3600);
        assert_eq!(state.tilt, 7200);
        assert_eq!(state.fov, 78);
        assert!(!state.captured_at.is_empty());
        assert_eq!(load_state(&paths).unwrap(), state);
    }

    #[test]
    fn capture_fov_uses_ankerwork_defaults_for_missing_keys() {
        let (_directory, paths) = temp_paths("[config]\nframeMode=false\n");
        let state = capture_anker_state(&paths).unwrap();
        assert_eq!(state.mode, "fov");
        assert_eq!(state.zoom, 100);
        assert_eq!(state.pan, 0);
        assert_eq!(state.tilt, 0);
        assert_eq!(state.fov, 95);
    }

    #[test]
    fn capture_records_fov_preset() {
        let (_directory, paths) = temp_paths("[config]\nframeMode=no\nfovValue=65\n");
        let state = capture_anker_state(&paths).unwrap();
        assert_eq!(state.mode, "fov");
        assert_eq!(state.fov, 65);
    }

    #[test]
    fn capture_requires_ankerwork_file() {
        let directory = tempfile::tempdir().unwrap();
        let config_dir = directory.path().join("C200 Keeper");
        let paths = Paths {
            state_file: config_dir.join("framing.json"),
            config_dir,
            anker_state: directory.path().join("missing.ini"),
        };
        let error = capture_anker_state(&paths).unwrap_err();
        assert!(error.to_string().contains("AnkerWork settings were not found"));
    }

    #[test]
    fn apply_uses_pan_tilt_then_zoom() {
        let (mut camera, calls) = FakeCamera::new();
        let state = State {
            mode: "angle-frame".to_string(),
            zoom: 200,
            pan: 1,
            tilt: 2,
            fov: 78,
            captured_at: String::new(),
        };
        apply_state_to(&state, &mut camera).unwrap();
        assert_eq!(*calls.borrow(), vec![("pan_tilt", 1, 2), ("zoom", 200, 0)]);
    }

    #[test]
    fn apply_fov_mode_only_sets_fov() {
        let (mut camera, calls) = FakeCamera::new();
        let state = State {
            mode: "fov".to_string(),
            zoom: 200,
            pan: 1,
            tilt: 2,
            fov: 95,
            captured_at: String::new(),
        };
        apply_state_to(&state, &mut camera).unwrap();
        assert_eq!(*calls.borrow(), vec![("fov", 95, 0)]);
    }

    #[test]
    fn saved_json_uses_the_original_schema() {
        let (directory, paths) = temp_paths("[config]\nframeMode=1\nzoom=150\npan=10\ntilt=-10\nfovValue=65\n");
        let state = capture_anker_state(&paths).unwrap();
        let saved = fs::read_to_string(&paths.state_file).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&saved).unwrap();
        assert_eq!(parsed["mode"], state.mode);
        assert_eq!(parsed["zoom"], state.zoom);
        assert_eq!(parsed["pan"], state.pan);
        assert_eq!(parsed["tilt"], state.tilt);
        assert_eq!(parsed["fov"], state.fov);
        assert_eq!(parsed["captured_at"], state.captured_at);
        assert!(saved.ends_with('\n'));
        assert!(!paths.state_file.with_extension("tmp").exists());
        drop(directory);
    }

    #[test]
    fn loads_state_written_by_the_python_version() {
        let (directory, paths) = temp_paths("[config]\n");
        fs::create_dir_all(&paths.config_dir).unwrap();
        fs::write(
            &paths.state_file,
            "{\n  \"mode\": \"angle-frame\",\n  \"zoom\": 175,\n  \"pan\": -3600,\n  \"tilt\": 7200,\n  \"fov\": 78,\n  \"captured_at\": \"2026-01-02T03:04:05-0500\"\n}\n",
        )
        .unwrap();
        let state = load_state(&paths).unwrap();
        assert_eq!(state.mode, "angle-frame");
        assert_eq!(state.zoom, 175);
        assert_eq!(state.captured_at, "2026-01-02T03:04:05-0500");
        drop(directory);
    }

    #[test]
    fn load_without_saved_state_has_actionable_error() {
        let directory = tempfile::tempdir().unwrap();
        let config_dir = directory.path().join("C200 Keeper");
        let paths = Paths {
            state_file: config_dir.join("framing.json"),
            config_dir,
            anker_state: directory.path().join("anker.ini"),
        };
        let error = load_state(&paths).unwrap_err();
        assert_eq!(
            error.to_string(),
            "No saved framing. Run capture after adjusting the camera in AnkerWork."
        );
    }
}
