// based on https://github.com/Xydez/javarandom-rs/blob/master/src/java_random.rs
// <3

const MULTIPLIER: i64 = 0x5DEECE66D;
const MASK: i64 = (1_i64 << 48) - 1;
const ADDEND: i64 = 0xb;

pub struct JavaRandom(i64);
impl JavaRandom {
    pub fn new(seed: i64) -> Self {
        Self((seed ^ MULTIPLIER) & MASK)
    }
    fn next_int(&mut self) -> i32 {
        self.0 = self.0.wrapping_mul(MULTIPLIER).wrapping_add(ADDEND) & MASK;
        (self.0 >> 16) as i32
    }
    pub fn next_bytes(&mut self, bytes: &mut [u8]) {
        let mut i = 0;
        while i < bytes.len() {
            let mut rnd = self.next_int();
            let n = (bytes.len() - i).min(4);
            for _ in 0..n {
                bytes[i] = rnd as u8;
                i += 1;
                rnd >>= 8;
            }
        }
    }
}

pub fn java_hash_array(arr: &[u8]) -> i32 {
    let mut out = 1_i32;
    for &i in arr {
        out = out.wrapping_mul(31).wrapping_add(i as i8 as i32);
    }
    out
}

#[cfg(test)]
mod tests {
    use crate::java::JavaRandom;

    #[test]
    fn test_java_random() {
        let mut rand = JavaRandom::new(1);
        let mut bytes = [0; 16];
        rand.next_bytes(&mut bytes);
        assert_eq!(
            bytes,
            [
                115, 213, 26, 187, 216, 156, 184, 25, 111, 14, 251, 104, 146, 249, 77, 104
            ]
        );
    }
}
