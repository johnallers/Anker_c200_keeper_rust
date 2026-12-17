//! Parser for the small `[config]` section in AnkerWork's settings file.

use std::collections::HashMap;

use crate::camera::CameraError;

/// Reads the `[config]` section into lowercase keys with trimmed values.
///
/// Option names are matched case-insensitively like Python's configparser;
/// the section name itself stays case-sensitive.
pub fn parse_config_section(contents: &str) -> Result<HashMap<String, String>, CameraError> {
    let mut values = HashMap::new();
    let mut in_config = false;
    let mut found_config = false;

    for (line_number, raw) in contents.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            let section = &line[1..line.len() - 1];
            in_config = section == "config";
            found_config |= in_config;
            continue;
        }
        if !in_config {
            continue;
        }
        let Some(separator) = line.find(['=', ':']) else {
            return Err(CameraError::new(format!(
                "Invalid AnkerWork settings line {}: {line}",
                line_number + 1
            )));
        };
        let key = line[..separator].trim().to_ascii_lowercase();
        if key.is_empty() {
            return Err(CameraError::new(format!(
                "Invalid AnkerWork settings line {}: {line}",
                line_number + 1
            )));
        }
        let value = line[separator + 1..].trim().to_string();
        values.insert(key, value);
    }

    if !found_config {
        return Err(CameraError::new(
            "AnkerWork settings are missing the [config] section",
        ));
    }
    Ok(values)
}

/// Matches Python configparser's accepted boolean literals.
pub fn parse_bool(value: &str) -> Result<bool, CameraError> {
    match value.trim().to_ascii_lowercase().as_str() {
        "1" | "yes" | "true" | "on" => Ok(true),
        "0" | "no" | "false" | "off" => Ok(false),
        other => Err(CameraError::new(format!(
            "Not a boolean value in AnkerWork settings: {other}"
        ))),
    }
}

pub fn parse_int(
    values: &HashMap<String, String>,
    key: &str,
    fallback: i32,
) -> Result<i32, CameraError> {
    match values.get(key) {
        None => Ok(fallback),
        Some(value) => value.trim().parse::<i32>().map_err(|_| {
            CameraError::new(format!(
                "Invalid integer for {key} in AnkerWork settings: {value}"
            ))
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_keys_case_insensitively_and_ignores_other_sections() {
        let contents = "# comment\n[other]\nzoom=999\n[config]\nframeMode=1\nZoom = 175\npan: -3600\ntilt=7200\nfovValue=78\n";
        let values = parse_config_section(contents).unwrap();
        assert_eq!(values.get("zoom").map(String::as_str), Some("175"));
        assert_eq!(values.get("pan").map(String::as_str), Some("-3600"));
        assert_eq!(values.get("framemode").map(String::as_str), Some("1"));
        assert_eq!(values.get("fovvalue").map(String::as_str), Some("78"));
    }

    #[test]
    fn accepts_configparser_boolean_literals() {
        for value in ["1", "yes", "true", "on", "TRUE", " Yes "] {
            assert!(parse_bool(value).unwrap());
        }
        for value in ["0", "no", "false", "off", "FALSE"] {
            assert!(!parse_bool(value).unwrap());
        }
        assert!(parse_bool("maybe").is_err());
    }

    #[test]
    fn integer_fallback_only_applies_to_missing_keys() {
        let values = HashMap::from([("zoom".to_string(), "200".to_string())]);
        assert_eq!(parse_int(&values, "zoom", 100).unwrap(), 200);
        assert_eq!(parse_int(&values, "fovvalue", 95).unwrap(), 95);

        let invalid = HashMap::from([("zoom".to_string(), "broad".to_string())]);
        assert!(parse_int(&invalid, "zoom", 100).is_err());
    }

    #[test]
    fn missing_config_section_is_an_error() {
        assert!(parse_config_section("[config_extra]\nzoom=100\n").is_err());
    }

    #[test]
    fn malformed_line_inside_config_is_an_error() {
        assert!(parse_config_section("[config]\nzoom\n").is_err());
    }
}
