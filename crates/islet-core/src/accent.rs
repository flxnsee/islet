//! The accent color: the theme's, Windows' or one of the user's own.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// An opaque color, written `#rrggbb`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

/// Error from reading a color or an [`Accent`].
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0:?} is not a color written #rrggbb")]
pub struct ColorError(String);

impl fmt::Display for Rgb {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }
}

impl FromStr for Rgb {
    type Err = ColorError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let wrong = || ColorError(text.to_owned());
        let digits = text
            .strip_prefix('#')
            // Checked first, since `from_str_radix` also takes a sign.
            .filter(|digits| digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_hexdigit()))
            .ok_or_else(wrong)?;
        let value = u32::from_str_radix(digits, 16).map_err(|_| wrong())?;
        let [_, r, g, b] = value.to_be_bytes();
        Ok(Self { r, g, b })
    }
}

impl TryFrom<String> for Rgb {
    type Error = ColorError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        text.parse()
    }
}

impl From<Rgb> for String {
    fn from(color: Rgb) -> Self {
        color.to_string()
    }
}

/// Where the accent color comes from: `"theme"`, `"windows"` or a color
/// such as `"#3f7fd6"` in the settings file.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub enum Accent {
    /// The one that comes with the theme, or the island's own.
    #[default]
    Theme,
    /// The accent color chosen in Windows' settings.
    Windows,
    /// This one, whatever the theme.
    Color(Rgb),
}

impl TryFrom<String> for Accent {
    type Error = ColorError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        match text.as_str() {
            "theme" => Ok(Self::Theme),
            "windows" => Ok(Self::Windows),
            color => color.parse().map(Self::Color),
        }
    }
}

impl From<Accent> for String {
    fn from(accent: Accent) -> Self {
        match accent {
            Accent::Theme => "theme".to_owned(),
            Accent::Windows => "windows".to_owned(),
            Accent::Color(color) => color.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_writes_colors() {
        let color: Rgb = "#3F7fd6".parse().expect("color");
        assert_eq!(
            color,
            Rgb {
                r: 0x3f,
                g: 0x7f,
                b: 0xd6
            }
        );
        assert_eq!(color.to_string(), "#3f7fd6");
        for wrong in [
            "",
            "3f7fd6",
            "#3f7",
            "#3f7fd6ff",
            "#+f7fd6",
            "#ggg000",
            "#é1234",
        ] {
            assert!(wrong.parse::<Rgb>().is_err(), "{wrong}");
        }
    }

    #[test]
    fn an_accent_is_one_word_or_a_color() {
        for (text, accent) in [
            (r#""theme""#, Accent::Theme),
            (r#""windows""#, Accent::Windows),
            (r##""#010203""##, Accent::Color(Rgb { r: 1, g: 2, b: 3 })),
        ] {
            assert_eq!(
                serde_json::from_str::<Accent>(text).expect("accent"),
                accent
            );
            assert_eq!(serde_json::to_string(&accent).expect("text"), text);
        }
        assert!(serde_json::from_str::<Accent>(r#""blue; } * {""#).is_err());
    }
}
