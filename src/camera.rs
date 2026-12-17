//! Minimal libusb transport for the C200 controls used by AnkerWork.

use std::fmt;
use std::time::Duration;

use rusb::{DeviceHandle, GlobalContext};

pub const VID: u16 = 0x291A;
pub const PID: u16 = 0x3369;

const UVC_UNIT: u8 = 0x01;
const UVC_INTERFACE: u16 = 0;
const VENDOR_UNIT: u8 = 0x06;
const VENDOR_INTERFACE_OUT: u8 = 0x21;
const SET_CUR: u8 = 0x01;
const CONTROL_TIMEOUT: Duration = Duration::from_millis(1000);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CameraError(String);

impl CameraError {
    pub fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl fmt::Display for CameraError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for CameraError {}

pub trait CameraControl {
    fn set_fov(&mut self, degrees: i32) -> Result<(), CameraError>;
    fn set_zoom(&mut self, value: i32) -> Result<(), CameraError>;
    fn set_pan_tilt(&mut self, pan: i32, tilt: i32) -> Result<(), CameraError>;
}

pub struct Camera {
    handle: DeviceHandle<GlobalContext>,
}

impl Camera {
    pub fn open() -> Result<Self, CameraError> {
        rusb::open_device_with_vid_pid(VID, PID)
            .map(|handle| Self { handle })
            .ok_or_else(|| CameraError::new("Anker PowerConf C200 is not connected"))
    }

    fn set(&self, unit: u8, selector: u8, payload: &[u8]) -> Result<(), CameraError> {
        let value = (selector as u16) << 8;
        let index = ((unit as u16) << 8) | UVC_INTERFACE;
        let result = self
            .handle
            .write_control(
                VENDOR_INTERFACE_OUT,
                SET_CUR,
                value,
                index,
                payload,
                CONTROL_TIMEOUT,
            )
            .map_err(|error| {
                CameraError::new(format!("USB control {selector:#x} failed ({error})"))
            })?;
        if result != payload.len() {
            return Err(CameraError::new(format!(
                "USB control {selector:#x} failed ({result})"
            )));
        }
        Ok(())
    }
}

impl CameraControl for Camera {
    fn set_fov(&mut self, degrees: i32) -> Result<(), CameraError> {
        let payload = fov_payload(degrees)?;
        self.set(VENDOR_UNIT, 0x10, &payload)
    }

    fn set_zoom(&mut self, value: i32) -> Result<(), CameraError> {
        let payload = zoom_payload(value)?;
        // AnkerWork writes four bytes, although the UVC value itself is uint16.
        self.set(UVC_UNIT, 0x0B, &payload)
    }

    fn set_pan_tilt(&mut self, pan: i32, tilt: i32) -> Result<(), CameraError> {
        let payload = pan_tilt_payload(pan, tilt);
        self.set(UVC_UNIT, 0x0D, &payload)
    }
}

pub fn fov_payload(degrees: i32) -> Result<[u8; 60], CameraError> {
    if !matches!(degrees, 65 | 78 | 95) {
        return Err(CameraError::new("FoV must be 65, 78, or 95 degrees"));
    }
    let mut payload = [0u8; 60];
    payload[0..2].copy_from_slice(&0x0100u16.to_le_bytes());
    payload[2..4].copy_from_slice(&(degrees as u16).to_le_bytes());
    Ok(payload)
}

pub fn zoom_payload(value: i32) -> Result<[u8; 4], CameraError> {
    if !(100..=400).contains(&value) {
        return Err(CameraError::new(
            "Zoom must be between 100 (1x) and 400 (4x)",
        ));
    }
    Ok((value as u32).to_le_bytes())
}

pub fn pan_tilt_payload(pan: i32, tilt: i32) -> [u8; 8] {
    let mut payload = [0u8; 8];
    payload[0..4].copy_from_slice(&pan.to_le_bytes());
    payload[4..8].copy_from_slice(&tilt.to_le_bytes());
    payload
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fov_payload_matches_ankerwork_layout() {
        let payload = fov_payload(65).unwrap();
        assert_eq!(payload.len(), 60);
        assert_eq!(&payload[..4], &[0x00, 0x01, 0x41, 0x00]);
        assert!(payload[4..].iter().all(|byte| *byte == 0));

        let payload = fov_payload(95).unwrap();
        assert_eq!(&payload[..4], &[0x00, 0x01, 0x5f, 0x00]);
    }

    #[test]
    fn fov_rejects_other_values() {
        for degrees in [0, 64, 79, 96, -65] {
            assert!(fov_payload(degrees).is_err());
        }
    }

    #[test]
    fn zoom_payload_is_four_little_endian_bytes() {
        assert_eq!(zoom_payload(100).unwrap(), [0x64, 0x00, 0x00, 0x00]);
        assert_eq!(zoom_payload(175).unwrap(), [0xaf, 0x00, 0x00, 0x00]);
        assert_eq!(zoom_payload(400).unwrap(), [0x90, 0x01, 0x00, 0x00]);
    }

    #[test]
    fn zoom_rejects_out_of_range_values() {
        for value in [0, 99, 401, -100] {
            assert!(zoom_payload(value).is_err());
        }
    }

    #[test]
    fn pan_tilt_payload_is_two_little_endian_i32s() {
        assert_eq!(
            pan_tilt_payload(-3600, 7200),
            [0xf0, 0xf1, 0xff, 0xff, 0x20, 0x1c, 0x00, 0x00]
        );
        assert_eq!(pan_tilt_payload(0, 0), [0u8; 8]);
    }
}
