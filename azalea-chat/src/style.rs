#[cfg(all(feature = "azalea-buf", feature = "simdnbt"))]
use std::io::{self, Cursor, Write};
use std::{
    collections::HashMap,
    fmt::{self, Debug, Display},
    sync::LazyLock,
};

#[cfg(feature = "azalea-buf")]
use azalea_buf::AzBuf;
#[cfg(all(feature = "azalea-buf", feature = "simdnbt"))]
use azalea_buf::BufReadError;
use azalea_codec::Codec;
use azalea_core::color::ArgbColor;
#[cfg(all(feature = "azalea-buf", feature = "simdnbt"))]
use simdnbt::owned::NbtTag;

use crate::{click_event::ClickEvent, hover_event::HoverEvent};

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct TextColor {
    /// The RGB representation for the color as an unsigned integer.
    pub value: u32,
    pub name: Option<String>,
}
impl Codec for TextColor {
    fn codec_read<O: azalea_codec::Ops>(ops: &O) -> azalea_codec::error::ReadResult<Self> {
        TextColor::parse(&ops.get_string()?)
            .ok_or_else(|| azalea_codec::error::ReadError::custom("not a color"))
    }
    fn codec_write<O: azalea_codec::Ops>(&self) -> azalea_codec::error::WriteResult<O> {
        self.serialize().codec_write()
    }
}

impl TextColor {
    fn new(value: u32, name: Option<String>) -> Self {
        Self { value, name }
    }

    fn serialize(&self) -> String {
        if let Some(name) = &self.name {
            name.to_ascii_lowercase()
        } else {
            self.format_value()
        }
    }

    pub fn format_value(&self) -> String {
        format!("#{:06X}", self.value)
    }

    /// Parse a text component in the same way that Minecraft does.
    ///
    /// This supports named colors and hex codes.
    pub fn parse(value: &str) -> Option<TextColor> {
        if value.starts_with('#') {
            let n = value.chars().skip(1).collect::<String>();
            let n = u32::from_str_radix(&n, 16).ok()?;
            if n > 0xFFFFFF {
                return None;
            }
            return Some(TextColor::from_rgb(n));
        }
        let color_option = NAMED_COLORS.get(&value.to_ascii_lowercase());
        if let Some(color) = color_option {
            return Some(color.clone());
        }
        None
    }

    fn from_rgb(value: u32) -> TextColor {
        TextColor { value, name: None }
    }
}

impl Display for TextColor {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", self.serialize())
    }
}

static LEGACY_FORMAT_TO_COLOR: LazyLock<HashMap<&'static ChatFormatting, TextColor>> =
    LazyLock::new(|| {
        let mut legacy_format_to_color = HashMap::new();
        for formatter in &ChatFormatting::FORMATTERS {
            if formatter.is_format() || *formatter == ChatFormatting::Reset {
                continue;
            }
            legacy_format_to_color.insert(
                formatter,
                TextColor {
                    value: formatter.color().unwrap(),
                    name: Some(formatter.name().to_owned()),
                },
            );
        }
        legacy_format_to_color
    });
static NAMED_COLORS: LazyLock<HashMap<String, TextColor>> = LazyLock::new(|| {
    let mut named_colors = HashMap::new();
    for color in LEGACY_FORMAT_TO_COLOR.values() {
        named_colors.insert(color.name.clone().unwrap(), color.clone());
    }
    named_colors
});

pub struct Ansi;
impl Ansi {
    pub const BOLD: &'static str = "\u{1b}[1m";
    pub const ITALIC: &'static str = "\u{1b}[3m";
    pub const UNDERLINED: &'static str = "\u{1b}[4m";
    pub const STRIKETHROUGH: &'static str = "\u{1b}[9m";
    // "Conceal or hide"
    pub const OBFUSCATED: &'static str = "\u{1b}[8m";
    pub const RESET: &'static str = "\u{1b}[m";

    pub fn rgb(value: u32) -> String {
        format!(
            "\u{1b}[38;2;{};{};{}m",
            (value >> 16) & 0xFF,
            (value >> 8) & 0xFF,
            value & 0xFF
        )
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
#[cfg_attr(feature = "azalea-buf", derive(AzBuf))]
pub enum ChatFormatting {
    Black,
    DarkBlue,
    DarkGreen,
    DarkAqua,
    DarkRed,
    DarkPurple,
    Gold,
    Gray,
    DarkGray,
    Blue,
    Green,
    Aqua,
    Red,
    LightPurple,
    Yellow,
    White,
    Obfuscated,
    Strikethrough,
    Bold,
    Underline,
    Italic,
    Reset,
}

impl ChatFormatting {
    pub const FORMATTERS: [Self; 22] = [
        Self::Black,
        Self::DarkBlue,
        Self::DarkGreen,
        Self::DarkAqua,
        Self::DarkRed,
        Self::DarkPurple,
        Self::Gold,
        Self::Gray,
        Self::DarkGray,
        Self::Blue,
        Self::Green,
        Self::Aqua,
        Self::Red,
        Self::LightPurple,
        Self::Yellow,
        Self::White,
        Self::Obfuscated,
        Self::Strikethrough,
        Self::Bold,
        Self::Underline,
        Self::Italic,
        Self::Reset,
    ];

    pub fn name(&self) -> &'static str {
        match self {
            Self::Black => "black",
            Self::DarkBlue => "dark_blue",
            Self::DarkGreen => "dark_green",
            Self::DarkAqua => "dark_aqua",
            Self::DarkRed => "dark_red",
            Self::DarkPurple => "dark_purple",
            Self::Gold => "gold",
            Self::Gray => "gray",
            Self::DarkGray => "dark_gray",
            Self::Blue => "blue",
            Self::Green => "green",
            Self::Aqua => "aqua",
            Self::Red => "red",
            Self::LightPurple => "light_purple",
            Self::Yellow => "yellow",
            Self::White => "white",
            Self::Obfuscated => "obfuscated",
            Self::Strikethrough => "strikethrough",
            Self::Bold => "bold",
            Self::Underline => "underline",
            Self::Italic => "italic",
            Self::Reset => "reset",
        }
    }

    pub fn from_name(name: &str) -> Option<&'static Self> {
        Self::FORMATTERS
            .iter()
            .find(|&formatter| formatter.name() == name)
    }

    pub fn code(&self) -> char {
        match self {
            Self::Black => '0',
            Self::DarkBlue => '1',
            Self::DarkGreen => '2',
            Self::DarkAqua => '3',
            Self::DarkRed => '4',
            Self::DarkPurple => '5',
            Self::Gold => '6',
            Self::Gray => '7',
            Self::DarkGray => '8',
            Self::Blue => '9',
            Self::Green => 'a',
            Self::Aqua => 'b',
            Self::Red => 'c',
            Self::LightPurple => 'd',
            Self::Yellow => 'e',
            Self::White => 'f',
            Self::Obfuscated => 'k',
            Self::Strikethrough => 'm',
            Self::Bold => 'l',
            Self::Underline => 'n',
            Self::Italic => 'o',
            Self::Reset => 'r',
        }
    }

    pub fn from_code(code: char) -> Option<Self> {
        Some(match code {
            '0' => Self::Black,
            '1' => Self::DarkBlue,
            '2' => Self::DarkGreen,
            '3' => Self::DarkAqua,
            '4' => Self::DarkRed,
            '5' => Self::DarkPurple,
            '6' => Self::Gold,
            '7' => Self::Gray,
            '8' => Self::DarkGray,
            '9' => Self::Blue,
            'a' => Self::Green,
            'b' => Self::Aqua,
            'c' => Self::Red,
            'd' => Self::LightPurple,
            'e' => Self::Yellow,
            'f' => Self::White,
            'k' => Self::Obfuscated,
            'm' => Self::Strikethrough,
            'l' => Self::Bold,
            'n' => Self::Underline,
            'o' => Self::Italic,
            'r' => Self::Reset,
            _ => return None,
        })
    }

    pub fn is_format(&self) -> bool {
        matches!(
            self,
            Self::Obfuscated
                | Self::Strikethrough
                | Self::Bold
                | Self::Underline
                | Self::Italic
                | Self::Reset
        )
    }

    pub fn color(&self) -> Option<u32> {
        Some(match self {
            Self::Black => 0,
            Self::DarkBlue => 170,
            Self::DarkGreen => 43520,
            Self::DarkAqua => 43690,
            Self::DarkRed => 11141120,
            Self::DarkPurple => 11141290,
            Self::Gold => 16755200,
            Self::Gray => 11184810,
            Self::DarkGray => 5592405,
            Self::Blue => 5592575,
            Self::Green => 5635925,
            Self::Aqua => 5636095,
            Self::Red => 16733525,
            Self::LightPurple => 16733695,
            Self::Yellow => 16777045,
            Self::White => 16777215,
            _ => return None,
        })
    }
}

// from ChatFormatting to TextColor
impl TryFrom<ChatFormatting> for TextColor {
    type Error = String;

    fn try_from(formatter: ChatFormatting) -> Result<Self, Self::Error> {
        if formatter.is_format() {
            return Err(format!("{} is not a color", formatter.name()));
        }
        let color = formatter.color().unwrap_or(0);
        Ok(Self::new(color, Some(formatter.name().to_owned())))
    }
}

macro_rules! define_style_struct {
    ($($(#[$doc:meta])* $field:ident : $type:ty),* $(,)?) => {
        #[derive(Clone, Default, PartialEq, Codec)]
        #[non_exhaustive]
        pub struct Style {
            $(
                #[codec(optional)]
                $(#[$doc])*
                pub $field: Option<$type>,
            )*
        }

        impl Style {
            $(
                pub fn $field(mut self, value: impl Into<Option<$type>>) -> Self {
                    self.$field = value.into();
                    self
                }
            )*

            /// Apply another style to this one
            pub fn apply(&mut self, style: &Style) {
                $(
                    if let Some(value) = &style.$field {
                        self.$field = Some(value.clone());
                    }
                )*
            }
        }

        // don't include all the None values in there
        impl Debug for Style {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                let mut s = f.debug_struct("Style");
                let mut is_plain = true;
                $(
                    if let Some($field) = &self.$field {
                        is_plain = false;
                        s.field(stringify!($field), $field);
                    }
                )*
                if is_plain {
                    s = f.debug_struct("(plain)");
                }
                s.finish()
            }
        }
    };
}

define_style_struct! {
    color: TextColor,
    shadow_color: ArgbColor,
    bold: bool,
    italic: bool,
    underlined: bool,
    strikethrough: bool,
    obfuscated: bool,
    click_event: ClickEvent,
    hover_event: HoverEvent,
    insertion: String,
    /// Represented as an `Identifier`.
    font: String,
}

impl Style {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn empty() -> Self {
        Self::default()
    }

    /// Check if a style has no attributes set
    pub fn is_empty(&self) -> bool {
        self.color.is_none()
            && self.bold.is_none()
            && self.italic.is_none()
            && self.underlined.is_none()
            && self.strikethrough.is_none()
            && self.obfuscated.is_none()
    }

    /// find the necessary ansi code to get from this style to another
    pub fn compare_ansi(&self, after: &Style) -> String {
        let should_reset =
            // if any property used to be true and now it's not, reset
            (self.bold.unwrap_or_default() && !after.bold.unwrap_or_default()) ||
            (self.italic.unwrap_or_default() && !after.italic.unwrap_or_default()) ||
            (self.underlined.unwrap_or_default() && !after.underlined.unwrap_or_default()) ||
            (self.strikethrough.unwrap_or_default() && !after.strikethrough.unwrap_or_default()) ||
            (self.obfuscated.unwrap_or_default() && !after.obfuscated.unwrap_or_default());

        let mut ansi_codes = String::new();

        let empty_style = Style::empty();

        let before = if should_reset {
            ansi_codes.push_str(Ansi::RESET);
            &empty_style
        } else {
            self
        };

        // if any property was false/default and now it's true, add the right
        // ansi codes
        if !before.bold.unwrap_or_default() && after.bold.unwrap_or_default() {
            ansi_codes.push_str(Ansi::BOLD);
        }
        if !before.italic.unwrap_or_default() && after.italic.unwrap_or_default() {
            ansi_codes.push_str(Ansi::ITALIC);
        }
        if !before.underlined.unwrap_or_default() && after.underlined.unwrap_or_default() {
            ansi_codes.push_str(Ansi::UNDERLINED);
        }
        if !before.strikethrough.unwrap_or_default() && after.strikethrough.unwrap_or_default() {
            ansi_codes.push_str(Ansi::STRIKETHROUGH);
        }
        if !before.obfuscated.unwrap_or_default() && after.obfuscated.unwrap_or_default() {
            ansi_codes.push_str(Ansi::OBFUSCATED);
        }

        // if the new color is different and not none, set color
        let color_changed = {
            if before.color.is_none() && after.color.is_some() {
                true
            } else if let Some(before_color) = &before.color
                && let Some(after_color) = &after.color
            {
                before_color.value != after_color.value
            } else {
                false
            }
        };

        if color_changed {
            let after_color = after.color.as_ref().unwrap();
            ansi_codes.push_str(&Ansi::rgb(after_color.value));
        }

        ansi_codes
    }

    /// Returns a new style that is a merge of self and other.
    /// For any field that `other` does not specify (is None), self's value is
    /// used.
    pub fn merged_with(&self, other: &Style) -> Style {
        Style {
            color: other.color.clone().or(self.color.clone()),
            shadow_color: other.shadow_color.or(self.shadow_color),
            bold: other.bold.or(self.bold),
            italic: other.italic.or(self.italic),
            underlined: other.underlined.or(self.underlined),
            strikethrough: other.strikethrough.or(self.strikethrough),
            obfuscated: other.obfuscated.or(self.obfuscated),
            click_event: other.click_event.clone().or(self.click_event.clone()),
            hover_event: other.hover_event.clone().or(self.hover_event.clone()),
            insertion: other.insertion.clone().or(self.insertion.clone()),
            font: other.font.clone().or(self.font.clone()),
        }
    }

    /// Apply a [`ChatFormatting`] to this style.
    pub fn apply_formatting(&mut self, formatting: &ChatFormatting) {
        match *formatting {
            ChatFormatting::Bold => self.bold = Some(true),
            ChatFormatting::Italic => self.italic = Some(true),
            ChatFormatting::Underline => self.underlined = Some(true),
            ChatFormatting::Strikethrough => self.strikethrough = Some(true),
            ChatFormatting::Obfuscated => self.obfuscated = Some(true),
            ChatFormatting::Reset => {
                self.color = None;
                self.bold = None;
                self.italic = None;
                self.underlined = None;
                self.strikethrough = None;
                self.obfuscated = None;
            }
            formatter => {
                // if it's a color, set it
                if let Some(color) = formatter.color() {
                    self.color = Some(TextColor::from_rgb(color));
                }
            }
        }
    }

    pub fn get_html_style(&self) -> String {
        let mut style = String::new();
        if let Some(color) = &self.color {
            style.push_str(&format!("color:{};", color.format_value()));
        }
        if let Some(bold) = self.bold {
            style.push_str(&format!(
                "font-weight:{};",
                if bold { "bold" } else { "normal" }
            ));
        }
        if let Some(italic) = self.italic {
            style.push_str(&format!(
                "font-style:{};",
                if italic { "italic" } else { "normal" }
            ));
        }
        if let Some(underlined) = self.underlined {
            style.push_str(&format!(
                "text-decoration:{};",
                if underlined { "underline" } else { "none" }
            ));
        }
        if let Some(strikethrough) = self.strikethrough {
            style.push_str(&format!(
                "text-decoration:{};",
                if strikethrough {
                    "line-through"
                } else {
                    "none"
                }
            ));
        }
        if let Some(obfuscated) = self.obfuscated
            && obfuscated
        {
            style.push_str("filter:blur(2px);");
        }

        style
    }
}

#[cfg(all(feature = "azalea-buf", feature = "simdnbt"))]
impl AzBuf for Style {
    fn azalea_read(_ctx: azalea_buf::Ctx, buf: &mut Cursor<&[u8]>) -> Result<Self, BufReadError> {
        let Some(nbt) = simdnbt::borrow::read_optional_tag(buf)? else {
            return Ok(Self::default());
        };
        Self::codec_read(&nbt.as_tag().to_owned()).map_err(|e| BufReadError::custom(e.to_string()))
    }
    fn azalea_write(&self, ctx: azalea_buf::Ctx, buf: &mut impl Write) -> io::Result<()> {
        let nbt: NbtTag = self.codec_write().map_err(io::Error::other)?;
        nbt.azalea_write(ctx, buf)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_color_named_colors() {
        assert_eq!(TextColor::parse("red").unwrap().value, 16733525);
    }
    #[test]
    fn text_color_hex_colors() {
        assert_eq!(TextColor::parse("#a1b2c3").unwrap().value, 10597059);
    }

    #[test]
    fn ansi_difference_should_reset() {
        let style_a = Style {
            bold: Some(true),
            italic: Some(true),
            ..Style::default()
        };
        let style_b = Style {
            bold: Some(false),
            italic: Some(true),
            ..Style::default()
        };
        let ansi_difference = style_a.compare_ansi(&style_b);
        assert_eq!(
            ansi_difference,
            format!(
                "{reset}{italic}",
                reset = Ansi::RESET,
                italic = Ansi::ITALIC
            )
        )
    }
    #[test]
    fn ansi_difference_shouldnt_reset() {
        let style_a = Style {
            bold: Some(true),
            ..Style::default()
        };
        let style_b = Style {
            bold: Some(true),
            italic: Some(true),
            ..Style::default()
        };
        let ansi_difference = style_a.compare_ansi(&style_b);
        assert_eq!(ansi_difference, Ansi::ITALIC)
    }

    #[test]
    fn test_from_code() {
        assert_eq!(
            ChatFormatting::from_code('a').unwrap(),
            ChatFormatting::Green
        );
    }

    #[test]
    fn test_apply_formatting() {
        let mut style = Style::default();
        style.apply_formatting(&ChatFormatting::Bold);
        style.apply_formatting(&ChatFormatting::Red);
        assert_eq!(style.color, Some(TextColor::from_rgb(16733525)));
    }
}
