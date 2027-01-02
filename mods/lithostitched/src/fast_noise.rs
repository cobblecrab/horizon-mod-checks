//! The noises of `fast_noise_config` files: the parts of FastNoiseLite (MIT, copyright 2023 Jordan Peck and contributors)
//! that the original uses, number for number.
// Written as the original has them.
#![allow(clippy::excessive_precision)]

use serde_json::Value;

use crate::fast_noise_tables::{CELLS, GRADIENTS};
use crate::json::{Read, field, float, float_or, int, int_or, ours, text};

const PRIMES: [i32; 3] = [501_125_321, 1_136_930_381, 1_720_413_743];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Distance {
    Euclidean,
    EuclideanSquared,
    Manhattan,
    Hybrid,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Return {
    CellValue,
    Distance,
    Distance2,
    Add,
    Sub,
    Mul,
    Div,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Fractal {
    None,
    Fbm,
    Ridged,
    PingPong,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Perlin,
    Simplex,
    Cellular { distance: Distance, returns: Return, jitter: f32 },
}

#[derive(Clone, Debug, PartialEq)]
pub struct FastNoise {
    kind: Kind,
    frequency: f32,
    salt: i32,
    fractal: Fractal,
    octaves: i32,
    lacunarity: f32,
    gain: f32,
}

impl FastNoise {
    pub fn read(value: &Value) -> Read<Self> {
        let name = text(value, "type")?;
        let frequency = float(field(value, "frequency")?)? as f32;
        let salt = int_or(value, "salt", 0)?;
        let mut noise = Self {
            kind: Kind::Perlin,
            frequency,
            salt,
            fractal: Fractal::None,
            octaves: 3,
            lacunarity: 2.0,
            gain: 0.5,
        };
        match ours(name) {
            Some("perlin") => {}
            Some("simplex") => {
                noise.kind = Kind::Simplex;
                noise.fractal = match value.get("fractal_type").map(|_| text(value, "fractal_type")).transpose()? {
                    // The two warps are allowed, but do nothing to a noise.
                    None | Some("none" | "domain_warp_progressive" | "domain_warp_independent") => Fractal::None,
                    Some("fbm") => Fractal::Fbm,
                    Some("ridged") => Fractal::Ridged,
                    Some("ping_pong") => Fractal::PingPong,
                    Some(other) => return Err(format!("Unknown fractal type {other}")),
                };
                noise.octaves = value.get("octaves").map_or(Ok(3), int)?;
                if noise.octaves < 0 {
                    return Err("octaves: must be non-negative".into());
                }
                noise.lacunarity = float_or(value, "lacunarity", 2.0)? as f32;
                noise.gain = float_or(value, "gain", 0.5)? as f32;
            }
            Some("cellular") => {
                let jitter = float(field(value, "jitter")?)? as f32;
                if !(-1.0..=1.0).contains(&jitter) {
                    return Err(format!("jitter: {jitter} outside of range [-1:1]"));
                }
                noise.kind = Kind::Cellular {
                    distance: match text(value, "distance_function")? {
                        "euclidean" => Distance::Euclidean,
                        "euclidean_squared" => Distance::EuclideanSquared,
                        "manhattan" => Distance::Manhattan,
                        "hybrid" => Distance::Hybrid,
                        other => return Err(format!("Unknown distance function {other}")),
                    },
                    returns: match text(value, "return_type")? {
                        "cell_value" => Return::CellValue,
                        "distance" => Return::Distance,
                        "distance_2" => Return::Distance2,
                        "distance_2_add" => Return::Add,
                        "distance_2_sub" => Return::Sub,
                        "distance_2_mul" => Return::Mul,
                        "distance_2_div" => Return::Div,
                        other => return Err(format!("Unknown return type {other}")),
                    },
                    jitter,
                };
            }
            _ => return Err(format!("Unknown fast noise config {name}")),
        }
        Ok(noise)
    }

    /// What every value lies between.
    pub fn bound(&self) -> f32 {
        match self.kind {
            Kind::Cellular { returns: Return::CellValue, .. } | Kind::Perlin => 2.0,
            Kind::Cellular { .. } => 1000.0,
            Kind::Simplex => 1e6,
        }
    }

    pub fn sample(&self, world_seed: i64, x: f64, y: f64, z: f64) -> f64 {
        let seed = (world_seed as i32).wrapping_add(self.salt);
        let frequency = f64::from(self.frequency);
        let (mut x, mut y, mut z) = (x * frequency, y * frequency, z * frequency);
        if self.kind == Kind::Simplex {
            let turned = (x + y + z) * (2.0 / 3.0);
            (x, y, z) = (turned - x, turned - y, turned - z);
        }
        f64::from(match self.fractal {
            Fractal::None => self.one(seed, x, y, z),
            _ => self.many(seed, x, y, z),
        })
    }

    fn many(&self, mut seed: i32, mut x: f64, mut y: f64, mut z: f64) -> f32 {
        let gain = self.gain.abs();
        let (mut amp, mut whole) = (gain, 1.0f32);
        for _ in 1..self.octaves {
            whole += amp;
            amp *= gain;
        }
        let mut amp = 1.0 / whole;
        let mut sum = 0.0f32;
        for _ in 0..self.octaves {
            let noise = self.one(seed, x, y, z);
            seed = seed.wrapping_add(1);
            sum += match self.fractal {
                Fractal::Ridged => (noise.abs() * -2.0 + 1.0) * amp,
                Fractal::PingPong => (ping_pong((noise + 1.0) * 2.0) - 0.5) * 2.0 * amp,
                _ => noise * amp,
            };
            let lacunarity = f64::from(self.lacunarity);
            x *= lacunarity;
            y *= lacunarity;
            z *= lacunarity;
            amp *= self.gain;
        }
        sum
    }

    fn one(&self, seed: i32, x: f64, y: f64, z: f64) -> f32 {
        match self.kind {
            Kind::Perlin => perlin(seed, x, y, z),
            Kind::Simplex => simplex(seed, x, y, z),
            Kind::Cellular { distance, returns, jitter } => cellular(seed, x, y, z, distance, returns, jitter),
        }
    }
}

fn ping_pong(mut t: f32) -> f32 {
    t -= ((t * 0.5) as i32).wrapping_mul(2) as f32;
    if t < 1.0 { t } else { 2.0 - t }
}

fn floor(f: f64) -> i32 {
    if f >= 0.0 { f as i32 } else { (f as i32).wrapping_sub(1) }
}

fn round(f: f64) -> i32 {
    if f >= 0.0 { (f + 0.5) as i32 } else { (f - 0.5) as i32 }
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + t * (b - a)
}

fn quintic(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

fn hash(seed: i32, x: i32, y: i32, z: i32) -> i32 {
    (seed ^ x ^ y ^ z).wrapping_mul(0x27d4_eb2d)
}

fn gradient(seed: i32, x: i32, y: i32, z: i32, xd: f32, yd: f32, zd: f32) -> f32 {
    let mut hash = hash(seed, x, y, z);
    hash ^= hash >> 15;
    let at = (hash & (63 << 2)) as usize;
    xd * GRADIENTS[at] + yd * GRADIENTS[at | 1] + zd * GRADIENTS[at | 2]
}

fn perlin(seed: i32, x: f64, y: f64, z: f64) -> f32 {
    let (x0, y0, z0) = (floor(x), floor(y), floor(z));
    let (xd0, yd0, zd0) = ((x - f64::from(x0)) as f32, (y - f64::from(y0)) as f32, (z - f64::from(z0)) as f32);
    let (xd1, yd1, zd1) = (xd0 - 1.0, yd0 - 1.0, zd0 - 1.0);
    let (xs, ys, zs) = (quintic(xd0), quintic(yd0), quintic(zd0));
    let [x0, y0, z0] = primed(x0, y0, z0);
    let (x1, y1, z1) = (x0.wrapping_add(PRIMES[0]), y0.wrapping_add(PRIMES[1]), z0.wrapping_add(PRIMES[2]));
    let row = |y: i32, z: i32, yd: f32, zd: f32| {
        lerp(gradient(seed, x0, y, z, xd0, yd, zd), gradient(seed, x1, y, z, xd1, yd, zd), xs)
    };
    let near = lerp(row(y0, z0, yd0, zd0), row(y1, z0, yd1, zd0), ys);
    let far = lerp(row(y0, z1, yd0, zd1), row(y1, z1, yd1, zd1), ys);
    lerp(near, far, zs) * 0.964_921_414_852_142_3
}

fn primed(x: i32, y: i32, z: i32) -> [i32; 3] {
    [x.wrapping_mul(PRIMES[0]), y.wrapping_mul(PRIMES[1]), z.wrapping_mul(PRIMES[2])]
}

/// OpenSimplex2S: two lattices, and of each the corners near enough to count.
fn simplex(seed: i32, x: f64, y: f64, z: f64) -> f32 {
    let (i, j, k) = (floor(x), floor(y), floor(z));
    let (xi, yi, zi) = ((x - f64::from(i)) as f32, (y - f64::from(j)) as f32, (z - f64::from(k)) as f32);
    let [i, j, k] = primed(i, j, k);
    let seed2 = seed.wrapping_add(1_293_373);
    let (xm, ym, zm) = ((-0.5 - xi) as i32, (-0.5 - yi) as i32, (-0.5 - zi) as i32);
    let (xs, ys, zs) = ((xm | 1) as f32, (ym | 1) as f32, (zm | 1) as f32);
    let (x0, y0, z0) = (xi + xm as f32, yi + ym as f32, zi + zm as f32);
    let (x1, y1, z1) = (xi - 0.5, yi - 0.5, zi - 0.5);
    let pull = |x: f32, y: f32, z: f32| 0.75 - x * x - y * y - z * z;
    let fourth = |a: f32| (a * a) * (a * a);
    // Two lattices. Along each axis a corner is on this side or on the other one.
    let side = |base: i32, mask: i32, prime: i32| [base.wrapping_add(mask & prime), base.wrapping_add(!mask & prime)];
    let (fi, fj, fk) = (side(i, xm, PRIMES[0]), side(j, ym, PRIMES[1]), side(k, zm, PRIMES[2]));
    let (fx, fy, fz) = ([x0, x0 - xs], [y0, y0 - ys], [z0, z0 - zs]);
    let first = |a: usize, b: usize, c: usize| gradient(seed, fi[a], fj[b], fk[c], fx[a], fy[b], fz[c]);
    let side = |base: i32, mask: i32, prime: i32| [base.wrapping_add(prime), base.wrapping_add(mask & prime.wrapping_mul(2))];
    let (si, sj, sk) = (side(i, xm, PRIMES[0]), side(j, ym, PRIMES[1]), side(k, zm, PRIMES[2]));
    let (sx, sy, sz) = ([x1, xs + x1], [y1, ys + y1], [z1, zs + z1]);
    let second = |a: usize, b: usize, c: usize| gradient(seed2, si[a], sj[b], sk[c], sx[a], sy[b], sz[c]);

    let a0 = pull(x0, y0, z0);
    let a1 = pull(x1, y1, z1);
    let mut value = fourth(a0) * first(0, 0, 0);
    value += fourth(a1) * second(0, 0, 0);
    let flip0 = |mask: i32, half: f32| ((mask | 1) << 1) as f32 * half;
    let flip1 = |mask: i32, half: f32| (-2 - (mask << 2)) as f32 * half - 1.0;
    let (xf0, yf0, zf0) = (flip0(xm, x1), flip0(ym, y1), flip0(zm, z1));
    let (xf1, yf1, zf1) = (flip1(xm, x1), flip1(ym, y1), flip1(zm, z1));
    let mut skip = [false; 3];
    // The other two axes come in the order in which the original adds them up.
    macro_rules! axis {
        ($axis:literal, $own0:ident, $own1:ident, $p:ident, $q:ident, $one:expr, $others:expr) => {
            let a = $own0 + a0;
            if a > 0.0 {
                value += fourth(a) * first($one[0], $one[1], $one[2]);
            } else {
                let a = $p + $q + a0;
                if a > 0.0 {
                    value += fourth(a) * first($others[0], $others[1], $others[2]);
                }
                let a = $own1 + a1;
                if a > 0.0 {
                    value += fourth(a) * second($one[0], $one[1], $one[2]);
                    skip[$axis] = true;
                }
            }
        };
    }
    axis!(0, xf0, xf1, yf0, zf0, [1, 0, 0], [0, 1, 1]);
    axis!(1, yf0, yf1, xf0, zf0, [0, 1, 0], [1, 0, 1]);
    axis!(2, zf0, zf1, xf0, yf0, [0, 0, 1], [1, 1, 0]);
    if !skip[0] && yf1 + zf1 + a1 > 0.0 {
        value += fourth(yf1 + zf1 + a1) * second(0, 1, 1);
    }
    if !skip[1] && xf1 + zf1 + a1 > 0.0 {
        value += fourth(xf1 + zf1 + a1) * second(1, 0, 1);
    }
    if !skip[2] && xf1 + yf1 + a1 > 0.0 {
        value += fourth(xf1 + yf1 + a1) * second(1, 1, 0);
    }
    value * 9.046_026_385_208_288
}

fn cellular(seed: i32, x: f64, y: f64, z: f64, distance: Distance, returns: Return, jitter: f32) -> f32 {
    let at = [round(x), round(y), round(z)].map(|middle| middle.wrapping_sub(1));
    let start = primed(at[0], at[1], at[2]);
    let jitter = 0.396_143_53 * jitter;
    let (mut distance0, mut distance1, mut closest) = (f32::MAX, f32::MAX, 0);
    let mut primed_x = start[0];
    for xi in 0..3 {
        let dx = (f64::from(at[0].wrapping_add(xi)) - x) as f32;
        let mut primed_y = start[1];
        for yi in 0..3 {
            let dy = (f64::from(at[1].wrapping_add(yi)) - y) as f32;
            let mut primed_z = start[2];
            for zi in 0..3 {
                let dz = (f64::from(at[2].wrapping_add(zi)) - z) as f32;
                let hash = hash(seed, primed_x, primed_y, primed_z);
                let cell = (hash & (255 << 2)) as usize;
                let x = dx + CELLS[cell] * jitter;
                let y = dy + CELLS[cell | 1] * jitter;
                let z = dz + CELLS[cell | 2] * jitter;
                let new = match distance {
                    Distance::Euclidean | Distance::EuclideanSquared => x * x + y * y + z * z,
                    Distance::Manhattan => x.abs() + y.abs() + z.abs(),
                    Distance::Hybrid => (x.abs() + y.abs() + z.abs()) + (x * x + y * y + z * z),
                };
                let lower = if distance1 < new { distance1 } else { new };
                distance1 = if lower > distance0 { lower } else { distance0 };
                if new < distance0 {
                    distance0 = new;
                    closest = hash;
                }
                primed_z = primed_z.wrapping_add(PRIMES[2]);
            }
            primed_y = primed_y.wrapping_add(PRIMES[1]);
        }
        primed_x = primed_x.wrapping_add(PRIMES[0]);
    }
    if distance == Distance::Euclidean && returns != Return::CellValue {
        distance0 = distance0.sqrt();
        distance1 = distance1.sqrt();
    }
    match returns {
        Return::CellValue => closest as f32 * (1.0 / 2_147_483_648.0),
        Return::Distance => distance0 - 1.0,
        Return::Distance2 => distance1 - 1.0,
        Return::Add => (distance1 + distance0) * 0.5 - 1.0,
        Return::Sub => distance1 - distance0 - 1.0,
        Return::Mul => distance1 * distance0 * 0.5 - 1.0,
        Return::Div => distance0 / distance1 - 1.0,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const PLACES: [[f64; 3]; 6] = [
        [0.0, 0.0, 0.0],
        [1234.5, -63.0, -987.25],
        [-40000.7, 70.0, 30111.1],
        [7.0, 200.5, -3.0],
        [29999999.0, 319.0, -29999999.0],
        [512.01, 12.0, 511.99],
    ];
    /// What the original's own class says there: perlin, the six fractals, and each distance with each answer.
    const JAVA: [[f32; 6]; 35] = [
        [0.0, 0.31049198, -0.3873139, -0.19292144, 0.112773985, 0.19388373],
        [0.0, -0.08602325, -0.21138568, 0.21044748, -0.44729504, -0.3343851],
        [0.0, -0.011527091, 0.023596417, -0.008362323, -0.3774149, -0.19452418],
        [1.0, 0.74069417, 0.296918, 0.44100857, 0.10184374, 0.422116],
        [-1.0, -0.4813882, 0.051254496, 0.0694918, 0.6348073, 0.15576796],
        [0.0, -0.08602325, -0.21138568, 0.21044748, -0.44729504, -0.3343851],
        [0.0, -0.08602325, -0.21138568, 0.21044748, -0.44729504, -0.3343851],
        [0.99293596, 0.045460604, 0.5029657, -0.3706706, -0.6928673, -0.93326956],
        [-0.6830852, -0.4636215, -0.5496726, -0.3748371, -0.5385581, -0.28454697],
        [-0.22147089, -0.27380055, -0.52671003, -0.25632727, -0.20734257, -0.21396482],
        [-0.45227802, -0.368711, -0.5381913, -0.31558216, -0.37295032, -0.2492559],
        [-0.53838575, -0.81017905, -0.97703743, -0.8814902, -0.66878444, -0.92941785],
        [-0.87663627, -0.8052411, -0.89343226, -0.7675417, -0.81711733, -0.7188144],
        [-0.5929313, -0.26138955, -0.04851687, -0.15935749, -0.4178546, -0.08979517],
        [0.99293596, 0.045460604, 0.5029657, -0.3706706, -0.6928673, -0.93326956],
        [-0.899565, -0.71229815, -0.7972052, -0.60917133, -0.7870714, -0.488127],
        [-0.39389247, -0.47263438, -0.77599657, -0.44695085, -0.37169415, -0.38214868],
        [-0.64672875, -0.59246624, -0.7866009, -0.5280611, -0.5793828, -0.43513787],
        [-0.4943275, -0.7603363, -0.97879136, -0.8377795, -0.58462274, -0.8940217],
        [-0.96956277, -0.92413795, -0.97728664, -0.8919263, -0.93310785, -0.8418693],
        [-0.83429503, -0.4544546, -0.09467989, -0.29332018, -0.66110677, -0.1715272],
        [0.99293596, 0.606304, 0.5029657, -0.3706706, -0.6928673, 0.24429315],
        [-0.46839106, -0.09714383, -0.28899944, -0.038979292, -0.45292854, 0.036387205],
        [0.020535588, -0.083465695, -0.2694484, 0.02934146, 0.017892003, 0.1970594],
        [-0.22392774, -0.09030473, -0.27922392, -0.0048189163, -0.21751827, 0.1167233],
        [-0.51107335, -0.98632187, -0.98044896, -0.93167925, -0.52917945, -0.8393278],
        [-0.7287371, -0.58625066, -0.74028873, -0.50539076, -0.72157013, -0.37969148],
        [-0.4790883, -0.014923751, -0.026762009, -0.06637329, -0.46254468, -0.13422239],
        [0.99293596, 0.045460604, 0.5029657, -0.3706706, -0.6928673, 0.24429315],
        [-0.36795604, 0.20423615, -0.08620465, 0.35184932, -0.23999995, 0.65423846],
        [0.6266432, 0.4302218, -0.045444965, 0.58239055, 0.7172301, 0.7089324],
        [0.12934351, 0.31722903, -0.06582481, 0.46711993, 0.23861504, 0.68158543],
        [-0.005400777, -0.77401435, -0.9592403, -0.7694588, -0.04276997, -0.94530606],
        [-0.485945, -0.13883758, -0.563866, 0.06957674, -0.34745252, 0.4134909],
        [-0.6114428, -0.15800744, -0.04270017, -0.14569175, -0.5574268, -0.032004714],
    ];

    fn check(value: Value, expected: [f32; 6]) {
        let noise = FastNoise::read(&value).unwrap();
        for (at, expected) in PLACES.iter().zip(expected) {
            let ours = noise.sample(-7_664_981_234_567_890_123, at[0], at[1], at[2]);
            assert_eq!(ours, f64::from(expected), "{value} at {at:?}");
            assert!(ours.abs() <= f64::from(noise.bound()));
        }
    }

    #[test]
    fn every_kind_gives_javas_numbers() {
        let mut java = JAVA.into_iter();
        check(json!({"type": "lithostitched:perlin", "frequency": 0.013, "salt": 25}), java.next().unwrap());
        for fractal in ["none", "fbm", "ridged", "ping_pong", "domain_warp_progressive", "domain_warp_independent"] {
            check(json!({"type": "lithostitched:simplex", "frequency": 0.013, "salt": 25, "fractal_type": fractal, "octaves": 4, "gain": 0.6, "lacunarity": 2.1}), java.next().unwrap());
        }
        for distance in ["euclidean", "euclidean_squared", "manhattan", "hybrid"] {
            for answer in ["cell_value", "distance", "distance_2", "distance_2_add", "distance_2_sub", "distance_2_mul", "distance_2_div"] {
                check(json!({"type": "lithostitched:cellular", "frequency": 0.013, "salt": 25, "distance_function": distance, "return_type": answer, "jitter": 0.8}), java.next().unwrap());
            }
        }
        assert!(java.next().is_none());
    }

    #[test]
    fn wrong_files_are_refused() {
        assert!(FastNoise::read(&json!({"type": "lithostitched:perlin"})).is_err());
        assert!(FastNoise::read(&json!({"type": "lithostitched:simplex", "frequency": 1, "octaves": -1})).is_err());
        assert!(FastNoise::read(&json!({"type": "lithostitched:cellular", "frequency": 1, "distance_function": "euclidean", "return_type": "distance", "jitter": 1.5})).is_err());
    }
}
