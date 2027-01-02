//! Made by tools/guideme/search/endings.py from PersianNormalizer.java and PersianStemmer.java of Lucene 10.3.2. Never change it by hand.

pub mod normalizer {
use super::super::*;
const YEH: u16 = 0x064A;
const FARSI_YEH: u16 = 0x06CC;
const YEH_BARREE: u16 = 0x06D2;
const KEHEH: u16 = 0x06A9;
const KAF: u16 = 0x0643;
const HAMZA_ABOVE: u16 = 0x0654;
const HEH_YEH: u16 = 0x06C0;
const HEH_GOAL: u16 = 0x06C1;
const HEH: u16 = 0x0647;
pub fn normalize(s: &mut Text, mut len: i32) -> i32 {
let mut i: i32 = 0;
while i < len {
match s[i] {
FARSI_YEH | YEH_BARREE => {
s[i] = YEH;
}
KEHEH => {
s[i] = KAF;
}
HEH_YEH | HEH_GOAL => {
s[i] = HEH;
}
HAMZA_ABOVE => {
len = delete(s, i, len);
i -= 1;
}
_ => {
}
}
i += 1;
}
return len;
}
}
pub mod stemmer {
use super::super::*;
const ALEF: u16 = 0x0627;
const HEH: u16 = 0x0647;
const TEH: u16 = 0x062A;
const REH: u16 = 0x0631;
const NOON: u16 = 0x0646;
const YEH: u16 = 0x064A;
const ZWNJ: u16 = 0x200C;
const SUFFIXES: &[&[u16]] = &[units!("ات"), units!("ان"), units!("ترين"), units!("تر"), units!("يي"), units!("ي"), units!("ها"), units!("‌")];
pub fn stem(s: &mut Text, mut len: i32) -> i32 {
len = stem_suffix(s, len);
return len;
}
fn stem_suffix(s: &mut Text, mut len: i32) -> i32 {
for &suffix in SUFFIXES {
if ends_with_check_length(s, len, suffix) {
len = delete_n(s, len - suffix.len() as i32, len, suffix.len() as i32);
}
}
return len;
}
}
