/// Where random bits come from, so that a test can hand out a collision.
pub trait Random: Send + Sync {
    fn bits(&self) -> u64;
}

/// The operating system's generator.
pub struct SystemRandom;

impl Random for SystemRandom {
    fn bits(&self) -> u64 {
        let mut bytes = [0_u8; 8];
        getrandom::getrandom(&mut bytes).expect("the operating system has random bits");
        u64::from_ne_bytes(bytes)
    }
}
