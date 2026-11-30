//! Deterministic randomness: every generated row derives its own stream from (seed, kind, index), so any worker can rebuild any row without shared state.

/// SplitMix64: small, fast, stable across Rust and dependency versions.
pub struct Rng(u64);

impl Rng {
    /// A stream for one entity: the same seed, kind and index always give the same values.
    pub fn of(seed: u64, kind: u64, index: u64) -> Self {
        let mut r = Rng(seed ^ kind.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ index.rotate_left(29));
        r.next();
        r.next();
        r
    }
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    /// Uniform in `0..n` (n > 0).
    pub fn below(&mut self, n: u64) -> u64 {
        ((self.next() as u128 * n as u128) >> 64) as u64
    }
    /// Uniform in `[0, 1)`.
    pub fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    pub fn chance(&mut self, p: f64) -> bool {
        self.unit() < p
    }
    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len() as u64) as usize]
    }
    /// Index by cumulative weights.
    pub fn weighted(&mut self, weights: &[u32]) -> usize {
        let total: u64 = weights.iter().map(|w| *w as u64).sum();
        let mut x = self.below(total);
        for (i, w) in weights.iter().enumerate() {
            if x < *w as u64 {
                return i;
            }
            x -= *w as u64;
        }
        weights.len() - 1
    }
    /// A Zipf-like rank in `0..n`: rank r has weight about 1/(r+1)^s (s close to 1), sampled by inverse power law.
    pub fn zipf(&mut self, n: u64, s: f64) -> u64 {
        // Continuous approximation of the bounded power law; cheap and monotone.
        let u = self.unit();
        let one = 1.0 - s;
        let x = if one.abs() < 1e-9 {
            ((n as f64 + 1.0).ln() * u).exp()
        } else {
            (((n as f64 + 1.0).powf(one) - 1.0) * u + 1.0).powf(1.0 / one)
        };
        ((x - 1.0).floor() as u64).min(n - 1)
    }
    /// Log-normal draw with the given median and spread.
    pub fn lognormal(&mut self, median: f64, sigma: f64) -> f64 {
        let (u1, u2) = (self.unit().max(1e-12), self.unit());
        let z = (-2.0 * u1.ln()).sqrt() * (std::f64::consts::TAU * u2).cos();
        median * (sigma * z).exp()
    }
}

/// A fixed bijection on `0..n` so popularity ranks map to scattered entity indexes.
pub fn scatter(rank: u64, n: u64, seed: u64) -> u64 {
    if n <= 1 {
        return 0;
    }
    // A multiplier coprime with n keeps the map one-to-one.
    let mut a = (seed | 1) % n.max(1);
    while a == 0 || gcd(a, n) != 1 {
        a = (a + 1) % n;
    }
    (rank.wrapping_mul(a) + seed % n) % n
}

fn gcd(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

/// A stable 128-bit hex identifier for (seed, kind, index), formatted like the runtime's UUID hex ids.
pub fn hex_id(seed: u64, kind: u64, index: u64) -> String {
    let mut r = Rng::of(seed, kind ^ 0xA5A5, index);
    format!("{:016x}{:016x}", r.next(), r.next())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn streams_are_deterministic_and_distinct() {
        assert_eq!(Rng::of(1, 2, 3).next(), Rng::of(1, 2, 3).next());
        assert_ne!(Rng::of(1, 2, 3).next(), Rng::of(1, 2, 4).next());
        assert_eq!(hex_id(7, 1, 9).len(), 32);
    }
    #[test]
    fn scatter_is_a_bijection() {
        for n in [1u64, 2, 7, 100, 1000] {
            let mut seen = vec![false; n as usize];
            for r in 0..n {
                let i = scatter(r, n, 20261130) as usize;
                assert!(!seen[i]);
                seen[i] = true;
            }
        }
    }
    #[test]
    fn zipf_prefers_low_ranks() {
        let mut r = Rng::of(1, 1, 1);
        let hits = (0..10_000).filter(|_| r.zipf(1000, 1.05) < 10).count();
        assert!(hits > 2_000, "{hits}");
    }
}
