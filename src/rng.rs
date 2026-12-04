/// Kleine deterministische generator (xorshift64).
#[derive(Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        // Mengen zodat opeenvolgende seeds verschillen en de toestand nooit nul is.
        let s = seed.wrapping_add(0x9E37_79B9_7F4A_7C15).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        Rng(s.max(1))
    }

    /// Getal in 0..n; 0 als n nul is.
    pub fn below(&mut self, n: u32) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        if n == 0 {
            0
        } else {
            ((self.0 >> 32) % n as u64) as u32
        }
    }

    /// Eén willekeurig element, of None uit een lege lijst.
    pub fn pick<T: Copy>(&mut self, from: &[T]) -> Option<T> {
        from.get(self.below(from.len() as u32) as usize).copied()
    }

    pub fn shuffle<T>(&mut self, list: &mut [T]) {
        for k in (1..list.len()).rev() {
            list.swap(k, self.below(k as u32 + 1) as usize);
        }
    }

    /// Eigenschap van 1 tot en met 10 waarbij middelmaat vaker voorkomt dan uitersten.
    pub fn stat(&mut self) -> i32 {
        1 + self.below(5) as i32 + self.below(6) as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rng_is_deterministisch() {
        let (mut a, mut b) = (Rng::new(7), Rng::new(7));
        for _ in 0..100 {
            let v = a.below(10);
            assert_eq!(v, b.below(10));
            assert!(v < 10);
        }
    }

    #[test]
    fn seed_nul_loopt_niet_vast() {
        let mut r = Rng::new(0);
        assert!((0..20).map(|_| r.below(1000)).any(|v| v != 0));
    }
}
