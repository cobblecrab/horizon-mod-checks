//! Which places of a 3D scene have a block, in the order the original goes over them: that of its library's table with
//! long numbers (fastutil's `LongOpenHashSet`). That order decides which of two marks at one place is on top, and which
//! blocks a `<RemoveBlocks>` skips, because it takes blocks out while it is going over them.

/// `BlockPos.asLong`.
pub fn pack([x, y, z]: [i32; 3]) -> i64 {
    (i64::from(x) & 0x3FF_FFFF) << 38 | (i64::from(z) & 0x3FF_FFFF) << 12 | i64::from(y) & 0xFFF
}

pub fn unpack(place: i64) -> [i32; 3] {
    [
        (place >> 38) as i32,
        (place << 52 >> 52) as i32,
        (place << 26 >> 38) as i32,
    ]
}

/// How many places the table has in the beginning. It never gets smaller than that.
const START: usize = 32;

#[derive(Clone, Debug)]
pub struct Filled {
    /// 0 is an empty place, so the place 0 itself is kept apart.
    keys: Vec<i64>,
    zero: bool,
    size: usize,
}

impl Default for Filled {
    fn default() -> Filled {
        Filled {
            keys: vec![0; START],
            zero: false,
            size: 0,
        }
    }
}

fn slot(key: i64, mask: usize) -> usize {
    let mut hash = (key as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    hash ^= hash >> 32;
    (hash ^ hash >> 16) as usize & mask
}

/// `HashCommon.maxFill`, with the three quarters it always has here.
fn most(places: usize) -> usize {
    (places * 3).div_ceil(4).min(places - 1)
}

impl Filled {
    pub fn is_empty(&self) -> bool {
        self.size == 0
    }

    pub fn len(&self) -> usize {
        self.size
    }

    pub fn add(&mut self, key: i64) {
        if key == 0 {
            if self.zero {
                return;
            }
            self.zero = true;
        } else {
            let mask = self.keys.len() - 1;
            let mut at = slot(key, mask);
            while self.keys[at] != 0 {
                if self.keys[at] == key {
                    return;
                }
                at = (at + 1) & mask;
            }
            self.keys[at] = key;
        }
        let was = self.size;
        self.size += 1;
        if was >= most(self.keys.len()) {
            self.rehash(((self.size + 1) * 4).div_ceil(3).next_power_of_two().max(2));
        }
    }

    pub fn remove(&mut self, key: i64) {
        if key == 0 {
            if !self.zero {
                return;
            }
            self.zero = false;
        } else {
            let mask = self.keys.len() - 1;
            let mut at = slot(key, mask);
            while self.keys[at] != key {
                if self.keys[at] == 0 {
                    return;
                }
                at = (at + 1) & mask;
            }
            self.close(at);
        }
        self.size -= 1;
        let places = self.keys.len();
        if places > START && self.size < most(places) / 4 {
            self.rehash(places / 2);
        }
    }

    /// `shiftKeys`: what stands behind a place that became empty moves up.
    fn close(&mut self, mut at: usize) {
        let mask = self.keys.len() - 1;
        loop {
            let last = at;
            at = (at + 1) & mask;
            let key = loop {
                let key = self.keys[at];
                if key == 0 {
                    self.keys[last] = 0;
                    return;
                }
                let home = slot(key, mask);
                if if last <= at {
                    last >= home || home > at
                } else {
                    last >= home && home > at
                } {
                    break key;
                }
                at = (at + 1) & mask;
            };
            self.keys[last] = key;
        }
    }

    fn rehash(&mut self, places: usize) {
        let mask = places - 1;
        let mut keys = vec![0; places];
        for &key in self.keys.iter().rev().filter(|key| **key != 0) {
            let mut at = slot(key, mask);
            while keys[at] != 0 {
                at = (at + 1) & mask;
            }
            keys[at] = key;
        }
        self.keys = keys;
    }

    pub fn iter(&self) -> impl Iterator<Item = i64> + '_ {
        self.zero
            .then_some(0)
            .into_iter()
            .chain(self.keys.iter().copied().filter(|key| *key != 0))
    }

    /// Starts going over them while they change, see [`Walk::next`].
    pub fn walk(&self) -> Walk {
        Walk {
            at: 0,
            end: self.keys.len(),
            zero: self.zero,
        }
    }
}

/// `SetSpliterator.tryAdvance`: it looks at the table as it is at that moment, but it goes on as far as the table was
/// long in the beginning.
#[derive(Debug)]
pub struct Walk {
    at: usize,
    end: usize,
    zero: bool,
}

/// What Java throws when the table became smaller in the meantime.
#[derive(Debug, PartialEq, Eq)]
pub struct OutOfTable {
    pub index: usize,
    pub length: usize,
}

impl Walk {
    pub fn next(&mut self, filled: &Filled) -> Result<Option<i64>, OutOfTable> {
        if self.zero {
            self.zero = false;
            return Ok(Some(0));
        }
        while self.at < self.end {
            // Java's table has one more place at its end, for the 0.
            let length = filled.keys.len() + 1;
            let key = match self.at.cmp(&(length - 1)) {
                std::cmp::Ordering::Less => filled.keys[self.at],
                std::cmp::Ordering::Equal => 0,
                std::cmp::Ordering::Greater => {
                    return Err(OutOfTable {
                        index: self.at,
                        length,
                    });
                }
            };
            self.at += 1;
            if key != 0 {
                return Ok(Some(key));
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each line: the places put in, the ones to take out, the order, what goes wrong while taking out, what is left.
    /// Made by `tools/guideme/Walk.java`.
    fn check(cases: &str) -> usize {
        let numbers = |text: &str| {
            text.split_whitespace()
                .map(|key| key.parse().unwrap())
                .collect::<Vec<i64>>()
        };
        for line in cases.lines() {
            let [put, take, order, fails, left] = line.split('|').collect::<Vec<_>>()[..] else {
                panic!("{line}")
            };
            let mut filled = Filled::default();
            numbers(put).into_iter().for_each(|key| filled.add(key));
            assert_eq!(filled.iter().collect::<Vec<_>>(), numbers(order), "{line}");
            let take = numbers(take);
            let mut walk = filled.walk();
            let failed = loop {
                match walk.next(&filled) {
                    Ok(Some(key)) if take.contains(&key) => filled.remove(key),
                    Ok(Some(_)) => {}
                    Ok(None) => break false,
                    Err(_) => break true,
                }
            };
            assert_eq!(failed, fails == "fails", "{line}");
            assert_eq!(filled.iter().collect::<Vec<_>>(), numbers(left), "{line}");
        }
        cases.lines().count()
    }

    #[test]
    fn places_go_in_the_order_of_java() {
        assert_eq!(check(include_str!("filled_java.txt")), 300);
    }

    /// More of them: `GUIDEME_PLACES` names the file.
    #[test]
    fn other_places_go_in_the_order_of_java() {
        if let Ok(file) = std::env::var("GUIDEME_PLACES") {
            println!("{} tables", check(&std::fs::read_to_string(file).unwrap()));
        }
    }

    #[test]
    fn places_can_be_packed() {
        for place in [
            [0, 0, 0],
            [1, 2, 3],
            [-1, -2, -3],
            [-33_554_432, -2048, 33_554_431],
        ] {
            assert_eq!(unpack(pack(place)), place);
        }
    }
}
