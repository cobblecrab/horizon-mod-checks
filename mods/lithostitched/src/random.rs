//! Java's random numbers, for what the original seeds itself. What the game seeds comes from the game.

use crate::java_order::string_hash;
use crate::land::Dice;

/// `LegacyRandomSource`, which is `java.util.Random` without its lock.
#[derive(Clone, Debug)]
pub struct Legacy(i64, Option<f64>);

const FACTOR: i64 = 0x5_DEEC_E66D;
const MASK: i64 = (1 << 48) - 1;

impl Legacy {
    pub fn new(seed: i64) -> Self {
        Self((seed ^ FACTOR) & MASK, None)
    }

    /// `WorldgenRandom.setLargeFeatureWithSalt`.
    pub fn at_grid(seed: i64, x: i32, z: i32, salt: i32) -> Self {
        Self::new(
            i64::from(x)
                .wrapping_mul(341_873_128_712)
                .wrapping_add(i64::from(z).wrapping_mul(132_897_987_541))
                .wrapping_add(seed)
                .wrapping_add(i64::from(salt)),
        )
    }

    fn next(&mut self, bits: u32) -> i32 {
        self.0 = self.0.wrapping_mul(FACTOR).wrapping_add(11) & MASK;
        (self.0 >> (48 - bits)) as i32
    }

    /// `nextInt(bound)`; a bound of 0 or less is an error in Java.
    pub fn below(&mut self, bound: i32) -> i32 {
        if bound <= 0 {
            return 0;
        }
        if bound & (bound - 1) == 0 {
            return ((i64::from(bound) * i64::from(self.next(31))) >> 31) as i32;
        }
        loop {
            let bits = self.next(31);
            let value = bits % bound;
            if bits.wrapping_sub(value).wrapping_add(bound - 1) >= 0 {
                return value;
            }
        }
    }

    /// `nextIntBetweenInclusive`.
    pub fn between(&mut self, from: i32, to: i32) -> i32 {
        self.below(to - from + 1) + from
    }

    pub fn float(&mut self) -> f32 {
        self.next(24) as f32 * (1.0 / 16_777_216.0)
    }

    pub fn double(&mut self) -> f64 {
        let high = i64::from(self.next(26)) << 27;
        (high + i64::from(self.next(27))) as f64 * 1.110_223_024_625_156_5e-16
    }

    pub fn long(&mut self) -> i64 {
        let high = i64::from(self.next(32)) << 32;
        high.wrapping_add(i64::from(self.next(32)))
    }

    pub fn int(&mut self) -> i32 {
        self.next(32)
    }

    pub fn boolean(&mut self) -> bool {
        self.next(1) != 0
    }

    fn kept(&mut self) -> &mut Option<f64> {
        &mut self.1
    }

    /// `create(seed).forkPositional().fromHashOf(name)`.
    pub fn named(seed: i64, name: &str) -> Self {
        Self::new(i64::from(string_hash(name)) ^ Self::new(seed).long())
    }

    /// `RandomSource.create(seed).forkPositional().at(place)`.
    pub fn at_place(seed: i64, place: [i32; 3]) -> Self {
        Self::new(Self::seed_of(place) ^ Self::new(seed).long())
    }

    /// `StructurePlaceSettings.getRandom`.
    pub fn for_place(place: [i32; 3]) -> Self {
        Self::new(Self::seed_of(place))
    }

    /// `Mth.getSeed`.
    fn seed_of([x, y, z]: [i32; 3]) -> i64 {
        let place = i64::from(x.wrapping_mul(3_129_871)) ^ i64::from(z).wrapping_mul(116_129_781) ^ i64::from(y);
        let place = place.wrapping_mul(place).wrapping_mul(42_317_861).wrapping_add(place.wrapping_mul(11));
        place >> 16
    }
}

/// `XoroshiroRandomSource`, which the game uses for everything that isn't seeded in the old way.
#[derive(Clone, Debug)]
pub struct Xoroshiro(u64, u64, Option<f64>);

fn mixed(mut value: u64) -> u64 {
    value = (value ^ value >> 30).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value = (value ^ value >> 27).wrapping_mul(0x94D0_49BB_1331_11EB);
    value ^ value >> 31
}

impl Xoroshiro {
    pub fn new(seed: i64) -> Self {
        let low = seed as u64 ^ 0x6A09_E667_F3BC_C909;
        Self::from_both(mixed(low), mixed(low.wrapping_add(0x9E37_79B9_7F4A_7C15)))
    }

    fn from_both(low: u64, high: u64) -> Self {
        if low | high == 0 { Self(0x9E37_79B9_7F4A_7C15, 0x6A09_E667_F3BC_C909, None) } else { Self(low, high, None) }
    }

    fn next(&mut self) -> u64 {
        let (low, mut high) = (self.0, self.1);
        let result = low.wrapping_add(high).rotate_left(17).wrapping_add(low);
        high ^= low;
        self.0 = low.rotate_left(49) ^ high ^ high << 21;
        self.1 = high.rotate_left(28);
        result
    }

    pub fn below(&mut self, bound: i32) -> i32 {
        if bound <= 0 {
            return 0;
        }
        let bound = bound as u32;
        loop {
            let product = u64::from(self.next() as u32) * u64::from(bound);
            if product as u32 >= bound || product as u32 >= bound.wrapping_neg() % bound {
                return (product >> 32) as i32;
            }
        }
    }

    pub fn float(&mut self) -> f32 {
        (self.next() >> 40) as f32 * 5.960_464_5e-8
    }

    pub fn double(&mut self) -> f64 {
        (self.next() >> 11) as f64 * 1.110_223_024_625_156_5e-16
    }

    pub fn long(&mut self) -> i64 {
        self.next() as i64
    }

    pub fn int(&mut self) -> i32 {
        self.next() as i32
    }

    pub fn boolean(&mut self) -> bool {
        self.next() & 1 != 0
    }

    fn kept(&mut self) -> &mut Option<f64> {
        &mut self.2
    }

    /// `create(seed).forkPositional().fromHashOf(name)`.
    pub fn named(seed: i64, name: &str) -> Self {
        let mut source = Self::new(seed);
        let (low, high) = (source.next(), source.next());
        let hash = md5(name.as_bytes());
        let half = |from: usize| u64::from_be_bytes(hash[from..from + 8].try_into().expect("eight bytes"));
        Self::from_both(half(0) ^ low, half(8) ^ high)
    }
}

macro_rules! dice {
    ($($kind:ty)+) => {$(
        impl Dice for $kind {
            fn below(&mut self, bound: i32) -> i32 {
                <$kind>::below(self, bound)
            }
            fn float(&mut self) -> f32 {
                <$kind>::float(self)
            }
            fn double(&mut self) -> f64 {
                <$kind>::double(self)
            }
            fn long(&mut self) -> i64 {
                <$kind>::long(self)
            }
            fn int(&mut self) -> i32 {
                <$kind>::int(self)
            }
            fn boolean(&mut self) -> bool {
                <$kind>::boolean(self)
            }
            fn gaussian(&mut self) -> f64 {
                if let Some(kept) = <$kind>::kept(self).take() {
                    return kept;
                }
                // `MarsagliaPolarGaussian`: two at a time, of which one is kept for later.
                loop {
                    let first = 2.0 * self.double() - 1.0;
                    let second = 2.0 * self.double() - 1.0;
                    let size = first * first + second * second;
                    if size < 1.0 && size != 0.0 {
                        let scale = (-2.0 * size.ln() / size).sqrt();
                        *<$kind>::kept(self) = Some(second * scale);
                        return first * scale;
                    }
                }
            }
        }
    )+};
}
dice!(Legacy Xoroshiro);

fn md5(text: &[u8]) -> [u8; 16] {
    const TURNS: [[u32; 4]; 4] = [[7, 12, 17, 22], [5, 9, 14, 20], [4, 11, 16, 23], [6, 10, 15, 21]];
    let mut message = text.to_vec();
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend((text.len() as u64 * 8).to_le_bytes());
    let mut state = [0x6745_2301_u32, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476];
    for block in message.as_chunks::<64>().0 {
        let word = |n: usize| u32::from_le_bytes(block[n * 4..n * 4 + 4].try_into().expect("four bytes"));
        let [mut a, mut b, mut c, mut d] = state;
        for n in 0..64_usize {
            let (mix, from) = match n / 16 {
                0 => (b & c | !b & d, n),
                1 => (d & b | !d & c, (5 * n + 1) % 16),
                2 => (b ^ c ^ d, (3 * n + 5) % 16),
                _ => (c ^ (b | !d), 7 * n % 16),
            };
            let constant = ((n as f64 + 1.0).sin().abs() * 4_294_967_296.0) as u32;
            let sum = a.wrapping_add(mix).wrapping_add(constant).wrapping_add(word(from));
            (a, d, c) = (d, c, b);
            b = b.wrapping_add(sum.rotate_left(TURNS[n / 16][n % 4]));
        }
        for (old, new) in state.iter_mut().zip([a, b, c, d]) {
            *old = old.wrapping_add(new);
        }
    }
    let mut result = [0; 16];
    for (part, value) in result.as_chunks_mut::<4>().0.iter_mut().zip(state) {
        part.copy_from_slice(&value.to_le_bytes());
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_java_util_random() {
        // new java.util.Random(42): nextInt(10), nextInt(10), nextInt(16), nextFloat().
        let mut random = Legacy::new(42);
        assert_eq!([random.below(10), random.below(10), random.below(16)], [0, 3, 10]);
        assert_eq!(random.float(), 0.047_939_3);
        // new java.util.Random(7): nextDouble(), nextLong().
        let mut random = Legacy::new(7);
        assert_eq!((random.double(), random.long()), (0.7306990420600421, -4627004027837150407));
    }

    #[test]
    fn the_newer_numbers_are_javas() {
        // From 26.4.1 itself: XoroshiroRandomSource(42).forkPositional().fromHashOf("minecraft:clay_bands").
        let mut random = Xoroshiro::named(42, "minecraft:clay_bands");
        assert_eq!((random.below(192), random.below(3)), (104, 1));
        assert_eq!((random.float(), random.double()), (0.567_368_1, 0.016_471_628_456_416_032));
        assert_eq!(random.long(), -7_662_871_902_352_889_644);
        assert_eq!((random.below(1 << 30), random.below(1_000_000_007)), (614_597_334, 438_197_143));
    }
}
