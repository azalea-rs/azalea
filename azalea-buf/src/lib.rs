#![doc = include_str!("../README.md")]
#![feature(min_specialization)]
// this is necessary for thiserror backtraces

mod ctx;
mod definitions;
pub mod impls;
#[doc(hidden)]
pub mod internal;
mod serializable_uuid;

pub use azalea_buf_macros::*;
pub use ctx::{Ctx, ResolverTrait};
pub use definitions::*;
pub use impls::*;
pub use serializable_uuid::*;

// const DEFAULT_NBT_QUOTA: u32 = 2097152;
const MAX_STRING_LENGTH: u32 = 32767;
// const MAX_COMPONENT_STRING_LENGTH: u32 = 262144;

#[macro_export]
macro_rules! impl_azbuf_bitset {
    (
        $t:ident as $fixed_bitset:path,
        $(
            $field_name:ident = $field_idx:expr,
        )*
    ) => {
        impl AzBuf for $t {
            fn azalea_read(
                ctx: azalea_buf::Ctx,
                buf: &mut std::io::Cursor<&[u8]>,
            ) -> Result<Self, azalea_buf::BufReadError> {
                let bitset = <$fixed_bitset>::azalea_read(ctx, buf)?;
                Ok(Self {
                    $(
                        $field_name: bitset.index($field_idx),
                    )*
                })
            }

            fn azalea_write(
                &self,
                ctx: azalea_buf::Ctx,
                buf: &mut impl std::io::prelude::Write,
            ) -> std::io::Result<()> {
                let mut bitset = <$fixed_bitset>::new();
                $(
                    bitset.set_to($field_idx, self.$field_name);
                )*
                bitset.azalea_write(ctx, buf)
            }
        }
    };
}

#[cfg(test)]
mod tests {
    use std::{collections::HashMap, io::Cursor};

    use super::*;

    #[test]
    fn test_boxed_bytes() {
        let ctx = Default::default();

        let data: Box<[u8]> = (0..=255u8).cycle().take(3000).collect();
        let mut buf = Vec::new();
        data.azalea_write(ctx, &mut buf).unwrap();

        let ctx = Ctx::default();

        let mut cursor = Cursor::new(buf.as_slice());
        assert_eq!(Box::<[u8]>::azalea_read(ctx, &mut cursor).unwrap(), data);
        assert_eq!(cursor.position(), buf.len() as u64);

        let truncated = &buf[..buf.len() - 1];
        assert!(Box::<[u8]>::azalea_read(ctx, &mut Cursor::new(truncated)).is_err());
    }

    #[test]
    fn test_write_varint() {
        let ctx = Default::default();

        let mut buf = Vec::new();
        0.azalea_write_var(ctx, &mut buf).unwrap();
        assert_eq!(buf, vec![0]);

        let mut buf = Vec::new();
        1.azalea_write_var(ctx, &mut buf).unwrap();
        assert_eq!(buf, vec![1]);

        let mut buf = Vec::new();
        2.azalea_write_var(ctx, &mut buf).unwrap();
        assert_eq!(buf, vec![2]);

        let mut buf = Vec::new();
        127.azalea_write_var(ctx, &mut buf).unwrap();
        assert_eq!(buf, vec![127]);

        let mut buf = Vec::new();
        128.azalea_write_var(ctx, &mut buf).unwrap();
        assert_eq!(buf, vec![128, 1]);

        let mut buf = Vec::new();
        255.azalea_write_var(ctx, &mut buf).unwrap();
        assert_eq!(buf, vec![255, 1]);

        let mut buf = Vec::new();
        25565.azalea_write_var(ctx, &mut buf).unwrap();
        assert_eq!(buf, vec![221, 199, 1]);

        let mut buf = Vec::new();
        2097151.azalea_write_var(ctx, &mut buf).unwrap();
        assert_eq!(buf, vec![255, 255, 127]);

        let mut buf = Vec::new();
        2147483647.azalea_write_var(ctx, &mut buf).unwrap();
        assert_eq!(buf, vec![255, 255, 255, 255, 7]);

        let mut buf = Vec::new();
        (-1).azalea_write_var(ctx, &mut buf).unwrap();
        assert_eq!(buf, vec![255, 255, 255, 255, 15]);

        let mut buf = Vec::new();
        (-2147483648).azalea_write_var(ctx, &mut buf).unwrap();
        assert_eq!(buf, vec![128, 128, 128, 128, 8]);
    }

    #[test]
    fn test_read_varint() {
        // let buf = &mut &vec![0][..];
        // assert_eq!(i32::azalea_read_var(ctx, buf).unwrap(), 0);
        let buf = vec![0];
        let ctx = Ctx::default();
        assert_eq!(
            i32::azalea_read_var(ctx, &mut Cursor::new(&buf)).unwrap(),
            0
        );

        // let buf = &mut &vec![1][..];
        // assert_eq!(i32::azalea_read_var(ctx, buf).unwrap(), 1);
        let buf = vec![1];
        assert_eq!(
            i32::azalea_read_var(ctx, &mut Cursor::new(&buf)).unwrap(),
            1
        );

        // let buf = &mut &vec![2][..];
        // assert_eq!(i32::azalea_read_var(ctx, buf).unwrap(), 2);
        let buf = vec![2];
        assert_eq!(
            i32::azalea_read_var(ctx, &mut Cursor::new(&buf)).unwrap(),
            2
        );

        // let buf = &mut &vec![127][..];
        // assert_eq!(i32::azalea_read_var(ctx, buf).unwrap(), 127);
        let buf = vec![127];
        assert_eq!(
            i32::azalea_read_var(ctx, &mut Cursor::new(&buf)).unwrap(),
            127
        );

        // let buf = &mut &vec![128, 1][..];
        // assert_eq!(i32::azalea_read_var(ctx, buf).unwrap(), 128);
        let buf = vec![128, 1];
        assert_eq!(
            i32::azalea_read_var(ctx, &mut Cursor::new(&buf)).unwrap(),
            128
        );

        // let buf = &mut &vec![255, 1][..];
        // assert_eq!(i32::azalea_read_var(ctx, buf).unwrap(), 255);
        let buf = vec![255, 1];
        assert_eq!(
            i32::azalea_read_var(ctx, &mut Cursor::new(&buf)).unwrap(),
            255
        );

        // let buf = &mut &vec![221, 199, 1][..];
        // assert_eq!(i32::azalea_read_var(ctx, buf).unwrap(), 25565);
        let buf = vec![221, 199, 1];
        assert_eq!(
            i32::azalea_read_var(ctx, &mut Cursor::new(&buf)).unwrap(),
            25565
        );

        // let buf = &mut &vec![255, 255, 127][..];
        // assert_eq!(i32::azalea_read_var(ctx, buf).unwrap(), 2097151);
        let buf = vec![255, 255, 127];
        assert_eq!(
            i32::azalea_read_var(ctx, &mut Cursor::new(&buf)).unwrap(),
            2097151
        );

        // let buf = &mut &vec![255, 255, 255, 255, 7][..];
        // assert_eq!(i32::azalea_read_var(ctx, buf).unwrap(), 2147483647);
        let buf = vec![255, 255, 255, 255, 7];
        assert_eq!(
            i32::azalea_read_var(ctx, &mut Cursor::new(&buf)).unwrap(),
            2147483647
        );

        // let buf = &mut &vec![255, 255, 255, 255, 15][..];
        // assert_eq!(i32::azalea_read_var(ctx, buf).unwrap(), -1);
        let buf = vec![255, 255, 255, 255, 15];
        assert_eq!(
            i32::azalea_read_var(ctx, &mut Cursor::new(&buf)).unwrap(),
            -1
        );

        // let buf = &mut &vec![128, 128, 128, 128, 8][..];
        // assert_eq!(i32::azalea_read_var(ctx, buf).unwrap(), -2147483648);
        let buf = vec![128, 128, 128, 128, 8];
        assert_eq!(
            i32::azalea_read_var(ctx, &mut Cursor::new(&buf)).unwrap(),
            -2147483648
        );
    }

    #[test]
    fn test_read_varint_longer() {
        let buf = vec![138, 56, 0, 135, 56, 123];
        assert_eq!(
            i32::azalea_read_var(Default::default(), &mut Cursor::new(&buf)).unwrap(),
            7178
        );
    }

    #[test]
    fn test_write_varlong() {
        let ctx = Default::default();

        let mut buf = Vec::new();
        0u64.azalea_write_var(ctx, &mut buf).unwrap();
        assert_eq!(buf, vec![0]);

        let mut buf = Vec::new();
        1u64.azalea_write_var(ctx, &mut buf).unwrap();
        assert_eq!(buf, vec![1]);

        let mut buf = Vec::new();
        9223372036854775807u64
            .azalea_write_var(ctx, &mut buf)
            .unwrap();
        assert_eq!(buf, vec![255, 255, 255, 255, 255, 255, 255, 255, 127]);
    }

    #[test]
    fn test_list() {
        let ctx = Default::default();

        let original_vec = vec!["a".to_owned(), "bc".to_owned(), "def".to_owned()];

        let mut buf = Vec::new();
        original_vec.azalea_write(ctx, &mut buf).unwrap();

        dbg!(&buf);

        let result =
            Vec::<String>::azalea_read(Default::default(), &mut Cursor::new(&buf)).unwrap();
        assert_eq!(result, original_vec);
    }

    #[test]
    fn test_int_id_list() {
        let ctx = Default::default();

        let mut buf = Vec::new();
        vec![1, 2, 3].azalea_write_var(ctx, &mut buf).unwrap();

        let result =
            Vec::<i32>::azalea_read_var(Default::default(), &mut Cursor::new(&buf)).unwrap();
        assert_eq!(result, vec![1, 2, 3]);
    }

    #[test]
    fn test_map() {
        let ctx = Default::default();

        let original_map = HashMap::from([
            ("a".to_owned(), 1),
            ("bc".to_owned(), 23),
            ("def".to_owned(), 456),
        ]);
        let mut buf = Vec::new();
        original_map.azalea_write_var(ctx, &mut buf).unwrap();

        let result =
            HashMap::<String, i32>::azalea_read_var(Default::default(), &mut Cursor::new(&buf))
                .unwrap();

        assert_eq!(result, original_map);
    }

    #[test]
    fn test_long() {
        let ctx = Default::default();

        let mut buf: Vec<u8> = Vec::new();
        123456u64.azalea_write(ctx, &mut buf).unwrap();

        assert_eq!(
            u64::azalea_read(Default::default(), &mut Cursor::new(&buf)).unwrap(),
            123456
        );
    }
}
