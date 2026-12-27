//! The background color: the theme's or one of the user's own, and how
//! much of what is behind the line shows through it.

use serde::{Deserialize, Serialize};

use crate::accent::{ColorError, Rgb};

/// The luminance at which black and white are equally readable on a color.
/// `background.ts` picks the text by the same number.
const MIDDLE: f64 = 0.179;

/// Where the background comes from: `"theme"` or a color such as
/// `"#20242c"` in the settings file.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub enum Background {
    /// The one that comes with the theme, or the island's own.
    #[default]
    Theme,
    /// This one, whatever the theme.
    Color(Rgb),
}

impl TryFrom<String> for Background {
    type Error = ColorError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        match text.as_str() {
            "theme" => Ok(Self::Theme),
            color => color.parse().map(Self::Color),
        }
    }
}

impl From<Background> for String {
    fn from(background: Background) -> Self {
        match background {
            Background::Theme => "theme".to_owned(),
            Background::Color(color) => color.to_string(),
        }
    }
}

/// How much of what is behind the line shows through it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SeeThrough {
    #[default]
    None,
    Some,
    More,
}

/// Whether white is easier to read on `color` than black.
#[must_use]
pub fn is_dark(color: Rgb) -> bool {
    let linear = |channel: u8| {
        let c = f64::from(channel) / 255.0;
        if c <= 0.040_45 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(color.r) + 0.7152 * linear(color.g) + 0.0722 * linear(color.b) < MIDDLE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_background_is_the_themes_or_a_color() {
        for (text, background) in [
            (r#""theme""#, Background::Theme),
            (
                r##""#010203""##,
                Background::Color(Rgb { r: 1, g: 2, b: 3 }),
            ),
        ] {
            assert_eq!(
                serde_json::from_str::<Background>(text).expect("background"),
                background
            );
            assert_eq!(serde_json::to_string(&background).expect("text"), text);
        }
        assert!(serde_json::from_str::<Background>(r#""windows""#).is_err());
    }

    /// The same colors as in `background.test.ts`, so both sides agree.
    #[test]
    fn tells_dark_colors_from_light_ones() {
        for (color, dark) in [
            ("#000000", true),
            ("#0000ff", true),
            ("#757575", true),
            ("#767676", false),
            ("#ff0000", false),
            ("#ffffff", false),
        ] {
            assert_eq!(is_dark(color.parse().expect("color")), dark, "{color}");
        }
    }
}
