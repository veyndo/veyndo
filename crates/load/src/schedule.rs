//! Open-model arrival plans: when each arrival is due, independent of how fast the server answers.
use crate::config::{Arrivals, Stream};

/// Small seeded generator (xorshift64*): reproducible runs without a random-number dependency.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// Uniform in [0, 1).
    pub fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    pub fn below(&mut self, n: u64) -> u64 {
        if n == 0 { 0 } else { self.next_u64() % n }
    }
}

/// The arrival rate of one stream over time, already multiplied by the run's scale.
#[derive(Clone, Debug)]
pub struct Plan {
    pub start: f64,
    pub end: f64,
    pub from: f64,
    pub to: f64,
    pub ramp: f64,
    pub total: Option<u64>,
    pub arrivals: Arrivals,
}

impl Plan {
    pub fn new(stream: &Stream, scale: f64, duration: f64) -> Self {
        Plan {
            start: stream.start_seconds as f64,
            end: duration,
            from: stream.ramp_from.unwrap_or(stream.rate) * scale,
            to: stream.rate * scale,
            ramp: stream.ramp_seconds as f64,
            total: stream.total,
            arrivals: stream.arrivals,
        }
    }

    /// Arrivals per second at `t` seconds after the run started (the derivative of `cumulative`).
    #[cfg(test)]
    pub fn rate_at(&self, t: f64) -> f64 {
        if t < self.start || t >= self.end {
            return 0.0;
        }
        let into = t - self.start;
        if self.ramp > 0.0 && into < self.ramp {
            self.from + (self.to - self.from) * into / self.ramp
        } else {
            self.to
        }
    }

    /// Expected arrivals between the plan start and `t` (the integral of the rate).
    pub fn cumulative(&self, t: f64) -> f64 {
        let into = (t.min(self.end) - self.start).max(0.0);
        let ramp = self.ramp.min(into);
        let ramped = if ramp > 0.0 {
            let reached = self.from + (self.to - self.from) * ramp / self.ramp;
            (self.from + reached) / 2.0 * ramp
        } else {
            0.0
        };
        ramped + self.to * (into - ramp)
    }

    /// Time at which `cumulative` reaches `target` (bisection; the integral is monotone).
    fn time_of(&self, target: f64) -> Option<f64> {
        if target >= self.cumulative(self.end) {
            return None;
        }
        let (mut low, mut high) = (self.start, self.end);
        for _ in 0..64 {
            let mid = (low + high) / 2.0;
            if self.cumulative(mid) < target {
                low = mid;
            } else {
                high = mid;
            }
        }
        Some(high)
    }

    /// The next arrival, given the previous arrival's position on the cumulative scale.
    /// Uniform arrivals sit at k + ½; Poisson arrivals add exponential gaps (time rescaling).
    /// Returns the arrival time and its new position, or `None` once the plan is over.
    pub fn next(&self, position: f64, issued: u64, rng: &mut Rng) -> Option<(f64, f64)> {
        if self.total.is_some_and(|total| issued >= total) {
            return None;
        }
        let target = match self.arrivals {
            Arrivals::Uniform => issued as f64 + 0.5,
            Arrivals::Poisson => position - (1.0 - rng.unit()).ln(),
        };
        self.time_of(target).map(|t| (t, target))
    }

    /// Expected number of arrivals (the offered load).
    pub fn expected(&self) -> f64 {
        let expected = self.cumulative(self.end);
        self.total.map_or(expected, |t| expected.min(t as f64))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stream(rate: f64, ramp_from: Option<f64>, ramp: u64, arrivals: Arrivals) -> Stream {
        Stream {
            scenario: "s".into(),
            rate,
            ramp_from,
            ramp_seconds: ramp,
            start_seconds: 0,
            total: None,
            arrivals,
        }
    }

    fn count(plan: &Plan) -> u64 {
        let mut rng = Rng::new(7);
        let (mut position, mut n) = (0.0, 0);
        while let Some((_, next)) = plan.next(position, n, &mut rng) {
            position = next;
            n += 1;
        }
        n
    }

    #[test]
    fn uniform_arrivals_match_the_rate() {
        let plan = Plan::new(&stream(50.0, None, 0, Arrivals::Uniform), 1.0, 10.0);
        assert_eq!(count(&plan), 500);
        assert!((plan.expected() - 500.0).abs() < 1e-6);
    }

    #[test]
    fn poisson_arrivals_average_the_rate() {
        let plan = Plan::new(&stream(200.0, None, 0, Arrivals::Poisson), 1.0, 30.0);
        let n = count(&plan) as f64;
        assert!((n - 6000.0).abs() < 300.0, "{n}");
    }

    #[test]
    fn a_ramp_offers_its_integral_and_scale_applies() {
        let plan = Plan::new(&stream(100.0, Some(0.0), 10, Arrivals::Uniform), 2.0, 20.0);
        assert_eq!(plan.rate_at(5.0), 100.0);
        assert_eq!(plan.rate_at(15.0), 200.0);
        let expected = 0.5 * 200.0 * 10.0 + 200.0 * 10.0;
        assert!((plan.expected() - expected).abs() < 1.0);
        assert!((count(&plan) as f64 - expected).abs() < 5.0);
    }

    #[test]
    fn total_caps_arrivals() {
        let mut s = stream(1000.0, None, 0, Arrivals::Uniform);
        s.total = Some(500);
        let plan = Plan::new(&s, 1.0, 60.0);
        assert_eq!(count(&plan), 500);
        assert_eq!(plan.expected(), 500.0);
    }
}
