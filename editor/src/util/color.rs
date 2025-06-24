use std::str::FromStr;

use serde::{de::Visitor, Deserialize, Serialize};

/// A color definition without transparency.
///
/// Uses custom [serde] implementations to serialize as a hexadecimal string to make theme files more human-readable
#[derive(Debug, Clone, Copy)]
pub struct ColorSpec {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl ColorSpec {
    pub fn white() -> Self {
        Self {
            r: 255,
            g: 255,
            b: 255,
        }
    }

    pub fn black() -> Self {
        Self { r: 0, g: 0, b: 0 }
    }

    pub fn gray(value: u8) -> Self {
        Self {
            r: value,
            g: value,
            b: value,
        }
    }

    pub fn to_f32_array(&self) -> [f32; 3] {
        [
            self.r as f32 / 256.0,
            self.g as f32 / 256.0,
            self.b as f32 / 256.0,
        ]
    }
}

impl From<[f32; 3]> for ColorSpec {
    fn from(value: [f32; 3]) -> Self {
        Self {
            r: (value[0] * 256.0) as u8,
            g: (value[1] * 256.0) as u8,
            b: (value[2] * 256.0) as u8,
        }
    }
}

impl From<ColorSpec> for egui::Color32 {
    fn from(value: ColorSpec) -> Self {
        Self::from_rgb(value.r, value.g, value.b)
    }
}

impl ToString for ColorSpec {
    fn to_string(&self) -> String {
        format!("{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }
}

impl FromStr for ColorSpec {
    type Err = ();
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if s.len() == 6 && s.chars().all(|c| "01234567890abcdefABCDEF".contains(c)) {
            Ok(Self {
                r: u8::from_str_radix(&s[0..2], 16).unwrap(),
                g: u8::from_str_radix(&s[2..4], 16).unwrap(),
                b: u8::from_str_radix(&s[4..6], 16).unwrap(),
            })
        } else {
            Err(())
        }
    }
}

impl From<&ColorSpec> for egui::Color32 {
    fn from(value: &ColorSpec) -> Self {
        egui::Color32::from_rgb(value.r, value.g, value.b)
    }
}

impl Serialize for ColorSpec {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let formatted = format!("{:02x}{:02x}{:02x}", self.r, self.g, self.b);
        serializer.serialize_str(&formatted)
    }
}

struct ColorSpecVisitor;

impl<'de> Visitor<'de> for ColorSpecVisitor {
    type Value = ColorSpec;

    fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        formatter.write_str("a 6-digit hexadecimal value")
    }

    fn visit_str<E>(self, v: &str) -> Result<Self::Value, E>
    where
        E: serde::de::Error,
    {
        if v.len() != 6 {
            Err(serde::de::Error::invalid_length(v.len(), &self))
        } else if v.chars().any(|c| !"01234567890abcdefABCDEF".contains(c)) {
            Err(serde::de::Error::invalid_value(
                serde::de::Unexpected::Str(v),
                &self,
            ))
        } else {
            Ok(ColorSpec::from_str(v).unwrap())
        }
    }
}

impl<'de> Deserialize<'de> for ColorSpec {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        deserializer.deserialize_str(ColorSpecVisitor)
    }
}
