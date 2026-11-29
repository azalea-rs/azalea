# `azalea-chat`

A fully-featured library for handling Minecraft chat.

See [`FormattedText`].

# Examples

```rust
//! Convert chat JSON into colored ANSI text, with correct formatting for
//! terminal emulators.

use azalea_chat::FormattedText;
use serde_json::Value;
use serde::Deserialize;

let j: Value = serde_json::from_str(
    r#"{"text": "hello", "color": "red", "bold": true}"#
)
.unwrap();
let text = FormattedText::deserialize(&j).unwrap();
assert_eq!(
    text.to_ansi(),
    "\u{1b}[1m\u{1b}[38;2;255;85;85mhello\u{1b}[m"
);
```
