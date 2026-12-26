use std::f64::consts::TAU;

/// Gear sizes in teeth, pen distance as a percentage of the rolling wheel's radius.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Curve {
    pub ring: u16,
    pub wheel: u16,
    pub pen: u16,
    pub outside: bool,
}

fn gcd(mut a: u16, mut b: u16) -> u16 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

impl Curve {
    pub fn clamped(self) -> Self {
        let ring = self.ring.clamp(12, 96);
        Self { ring, wheel: self.wheel.clamp(3, ring - 1), pen: self.pen.min(100), ..self }
    }

    /// First whole orbit that restores both gear phases. A centered pen traces
    /// a circle, so its path closes after one orbit regardless of wheel phase.
    pub fn turns(self) -> u16 {
        let g = self.clamped();
        if g.pen == 0 { 1 } else { g.wheel / gcd(g.ring, g.wheel) }
    }

    /// A closed polyline in screen coordinates. Allow for stroke width when
    /// choosing the radius. Draw consecutive pairs, or a prefix to animate.
    pub fn points(self, cx: f32, cy: f32, radius: f32) -> Vec<(f32, f32)> {
        if !radius.is_finite() || radius <= 0.0 {
            return vec![(cx, cy); 2];
        }
        let g = self.clamped();
        let direction = if g.outside { 1.0 } else { -1.0 };
        let orbit = f64::from(g.ring) + direction * f64::from(g.wheel);
        let pen = f64::from(g.wheel) * f64::from(g.pen) / 100.0;
        let scale = f64::from(radius) / (orbit + pen);

        // Integer frequencies over a single closed drawing. An even number
        // of steps per lobe lands on both radial extrema, including cusps.
        let turns = g.turns();
        let lobes = g.ring * turns / g.wheel;
        let m = f64::from(turns);
        let n = if g.pen == 0 { 0.0 } else { f64::from(lobes) + direction * m };
        let stride = if g.pen == 0 { 4 } else { 2 * usize::from(lobes) };

        // Chord error <= max |p''| * step² / 8. Target 0.2 px, with a cap
        // for unusually large exports. Cache both rotations outside the loop.
        let accel = scale * (orbit * m * m + pen * n * n);
        let target = (TAU * (accel / (8.0 * 0.2)).sqrt()).ceil() as usize;
        let steps = target.clamp(12, 24_000).div_ceil(stride) * stride;
        let step = TAU / steps as f64;
        let (sm, cm) = (step * m).sin_cos();
        let (sn, cn) = (step * n).sin_cos();
        let (mut x, mut y) = (orbit * scale, 0.0);
        let (mut u, mut v) = (pen * scale, 0.0);
        let mut points = Vec::with_capacity(steps + 1);
        for _ in 0..steps {
            // The pen counter-rotates inside the ring and co-rotates outside.
            points.push((cx + (x - direction * u) as f32, cy + (y - v) as f32));
            (x, y) = (x * cm - y * sm, y * cm + x * sm);
            (u, v) = (u * cn - v * sn, v * cn + u * sn);
        }
        points.push(points[0]);
        points
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CURVE: Curve = Curve { ring: 72, wheel: 33, pen: 83, outside: false };

    #[test]
    fn gears_stop_at_the_first_common_multiple() {
        assert_eq!(CURVE.turns(), 11);
        for ring in 12..=96 {
            for wheel in 3..ring {
                let turns = Curve { ring, wheel, ..CURVE }.turns();
                assert_eq!(turns * ring % wheel, 0);
                assert!((1..turns).all(|k| k * ring % wheel != 0));
            }
        }
    }

    #[test]
    fn inside_and_outside_have_the_expected_extrema() {
        let g = Curve { ring: 36, wheel: 12, pen: 100, outside: false };
        let p = g.points(0., 0., 100.);
        assert_eq!(p[0], (100., 0.));
        let (x, y) = p[(p.len() - 1) / 3];
        assert!((x + 50.).abs() < 0.001 && (y - 86.60254).abs() < 0.001);
        let q = Curve { outside: true, ..g }.points(0., 0., 100.);
        assert_eq!(q[0], (60., 0.));
        let (x, y) = q[(q.len() - 1) / 6];
        assert!((x - 50.).abs() < 0.001 && (y - 86.60254).abs() < 0.001);
    }

    #[test]
    fn one_closed_path_fits_the_canvas_even_at_dial_limits() {
        for outside in [false, true] {
            for (ring, wheel, pen) in [(72, 33, 83), (96, 95, 100), (0, 0, 0), (u16::MAX, 3, 200)] {
                let p = Curve { ring, wheel, pen, outside }.points(320., 320., 319.);
                assert_eq!(p.first(), p.last());
                assert!(!p[1..p.len() - 1].contains(&p[0]));
                assert!(p.len() < 16_384);
                for (x, y) in p {
                    assert!((1.0..=639.0).contains(&x) && (1.0..=639.0).contains(&y));
                    assert!((x - 320.).hypot(y - 320.) <= 319.001);
                }
            }
        }
    }

    #[test]
    fn circle_diameter_and_empty_view() {
        let circle = Curve { pen: 0, ..CURVE };
        assert_eq!(circle.turns(), 1);
        for (x, y) in circle.points(0., 0., 250.) {
            assert!((x.hypot(y) - 250.).abs() < 0.001);
        }
        let line = Curve { wheel: 36, pen: 100, ..CURVE }.points(0., 0., 250.);
        assert!(line.iter().all(|&(_, y)| y == 0.0));
        assert_eq!(line[line.len() / 2], (-250., 0.));
        assert_eq!(CURVE.points(3., 5., 0.), [(3., 5.); 2]);
    }
}
