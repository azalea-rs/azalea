//! Contains a few ways to style numbers. At the time of writing, Minecraft only
//! uses this for rendering scoreboard objectives.

use azalea_buf::{AzBuf, assert_same_variants};
use azalea_chat::{FormattedText, style::Style};
use azalea_registry::builtin::NumberFormatKind;

#[derive(Clone, Debug, PartialEq, AzBuf)]
pub enum NumberFormat {
    Blank,
    Styled { style: Style },
    Fixed { value: FormattedText },
}

const _: () = assert_same_variants::<NumberFormat, NumberFormatKind>();
