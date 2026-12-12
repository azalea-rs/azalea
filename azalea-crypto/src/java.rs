// based on https://github.com/Xydez/javarandom-rs/blob/master/src/java_random.rs
// <3

const MAGIC: i64 = 0x5DEECE66D;

pub struct JavaRandom(i64);
impl JavaRandom {
    pub fn new(seed: i64) -> Self {
        Self((seed ^ MAGIC) & ((1i64 << 48) - 1))
    }
    fn next(&mut self, bits: i32) -> i32 {
        self.0 = (self.0 * MAGIC + 0xb) & ((1i64 << 48) - 1);
        (((self.0 as u64) >> (48 - bits)) as i64) as i32
    }
    pub fn next_bytes(&mut self, bytes: &mut [u8]) {
        let mut i = 0;
        while i < bytes.len() {
            let mut rnd = self.next(32) as u32;
            let n = (bytes.len() - i).min(4);
            for _ in 0..n {
                bytes[i] = rnd as u8;
                i += 1;
                rnd >>= 8;
            }
        }
    }
}

pub fn java_hash_array(arr: &[u8]) -> i64 {
    let mut out = 1;
    for &i in arr {
        out *= 31;
        out += i as i64;
    }
    out
}
