use std::{env, fmt::Debug, sync::LazyLock};

// re-export because the AzBuf macro will sometimes use this
pub use tracing;

// this is mutable so it can be set in the stream codec test :>
pub static mut LOG_ALL_PACKET_FIELDS: LazyLock<bool> = LazyLock::new(|| {
    env::var("AZALEA_LOG_ALL_PACKET_FIELDS")
        .map(|s| s == "1" || s == "true")
        .unwrap_or(false)
});
pub fn log_all_packet_fields() -> bool {
    unsafe { *LOG_ALL_PACKET_FIELDS }
}

pub trait DebugUnknown {
    fn internal_fmt(&self) -> String;
}
impl<T> DebugUnknown for &T {
    fn internal_fmt(&self) -> String {
        "<unknown>".to_owned()
    }
}
pub trait DebugNormal {
    fn internal_fmt(&self) -> String;
}
impl<T: Debug> DebugNormal for T {
    fn internal_fmt(&self) -> String {
        format!("{self:?}")
    }
}
// autoref specialization <3
#[macro_export]
macro_rules! debug_format_any {
    ($e:expr) => {{
        #[allow(unused)]
        use $crate::internal::{DebugNormal, DebugUnknown};
        (&$e).internal_fmt()
    }};
}
pub use debug_format_any;

#[cfg(test)]
mod tests {
    #[test]
    fn test_debug_format_any() {
        struct Undebuggable;

        assert_eq!(debug_format_any!(1), "1");
        assert_eq!(debug_format_any!(Undebuggable), "<unknown>");
    }
}
