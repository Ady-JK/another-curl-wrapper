//! Critically damped motion, sampled at the display's frame times.
#[derive(Debug, Clone, Copy)]
pub struct DrawerSpring {
    pub from: f32,
    pub target: f32,
    pub velocity: f32,
}
#[derive(Debug, Clone, Copy)]
pub struct SpringSample {
    pub position: f32,
    pub velocity: f32,
    pub settled: bool,
}
impl DrawerSpring {
    pub fn sample(self, seconds: f32) -> SpringSample {
        let t = if seconds.is_finite() {
            seconds.max(0.)
        } else {
            0.
        };
        let omega = 52.;
        let displacement = self.from - self.target;
        let c = self.velocity + omega * displacement;
        let decay = (-omega * t).exp();
        let position = self.target + (displacement + c * t) * decay;
        let velocity = (self.velocity - omega * c * t) * decay;
        let settled = (position - self.target).abs() < 0.2 && velocity.abs() < 12.;
        SpringSample {
            position: if settled { self.target } else { position },
            velocity: if settled { 0. } else { velocity },
            settled,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn drawer_settles_monotonically_without_a_terminal_jump() {
        for (from, target) in [(264., 44.), (44., 520.)] {
            let spring = DrawerSpring {
                from,
                target,
                velocity: 0.,
            };
            let mut previous = from;
            for frame in 0..60 {
                let sample = spring.sample(frame as f32 / 120.);
                assert!((from.min(target)..=from.max(target)).contains(&sample.position));
                assert!((sample.position - target).abs() <= (previous - target).abs());
                previous = sample.position;
            }
            assert!(spring.sample(0.22).settled);
        }
    }
    #[test]
    fn reversal_keeps_position_and_velocity_instead_of_restarting_easing() {
        let original = DrawerSpring {
            from: 264.,
            target: 44.,
            velocity: 0.,
        }
        .sample(0.045);
        let reverse = DrawerSpring {
            from: original.position,
            target: 264.,
            velocity: original.velocity,
        };
        assert_eq!(reverse.sample(0.).position, original.position);
        assert!((reverse.sample(0.).velocity - original.velocity).abs() < 0.01);
        assert_eq!(reverse.sample(1.).position, 264.);
        assert_eq!(reverse.sample(f32::NAN).position, original.position);
    }
}
