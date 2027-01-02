//! Made by tools/guideme/search/endings.py from ArabicNormalizer.java and ArabicStemmer.java of Lucene 10.3.2. Never change it by hand.

pub mod normalizer {
use super::super::*;
const ALEF: u16 = 0x0627;
const ALEF_MADDA: u16 = 0x0622;
const ALEF_HAMZA_ABOVE: u16 = 0x0623;
const ALEF_HAMZA_BELOW: u16 = 0x0625;
const YEH: u16 = 0x064A;
const DOTLESS_YEH: u16 = 0x0649;
const TEH_MARBUTA: u16 = 0x0629;
const HEH: u16 = 0x0647;
const TATWEEL: u16 = 0x0640;
const FATHATAN: u16 = 0x064B;
const DAMMATAN: u16 = 0x064C;
const KASRATAN: u16 = 0x064D;
const FATHA: u16 = 0x064E;
const DAMMA: u16 = 0x064F;
const KASRA: u16 = 0x0650;
const SHADDA: u16 = 0x0651;
const SUKUN: u16 = 0x0652;
pub fn normalize(s: &mut Text, mut len: i32) -> i32 {
let mut i: i32 = 0;
while i < len {
match s[i] {
ALEF_MADDA | ALEF_HAMZA_ABOVE | ALEF_HAMZA_BELOW => {
s[i] = ALEF;
}
DOTLESS_YEH => {
s[i] = YEH;
}
TEH_MARBUTA => {
s[i] = HEH;
}
TATWEEL | KASRATAN | DAMMATAN | FATHATAN | FATHA | DAMMA | KASRA | SHADDA | SUKUN => {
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
const BEH: u16 = 0x0628;
const TEH_MARBUTA: u16 = 0x0629;
const TEH: u16 = 0x062A;
const FEH: u16 = 0x0641;
const KAF: u16 = 0x0643;
const LAM: u16 = 0x0644;
const NOON: u16 = 0x0646;
const HEH: u16 = 0x0647;
const WAW: u16 = 0x0648;
const YEH: u16 = 0x064A;
const PREFIXES: &[&[u16]] = &[units!("ال"), units!("وال"), units!("بال"), units!("كال"), units!("فال"), units!("لل"), units!("و")];
const SUFFIXES: &[&[u16]] = &[units!("ها"), units!("ان"), units!("ات"), units!("ون"), units!("ين"), units!("يه"), units!("ية"), units!("ه"), units!("ة"), units!("ي")];
pub fn stem(s: &mut Text, mut len: i32) -> i32 {
len = stem_prefix(s, len);
len = stem_suffix(s, len);
return len;
}
fn stem_prefix(s: &mut Text, mut len: i32) -> i32 {
let mut i: i32 = 0;
while i < PREFIXES.len() as i32 {
if starts_with_check_length(s, len, PREFIXES[i as usize]) {
return delete_n(s, 0, len, PREFIXES[i as usize].len() as i32);
}
i += 1;
}
return len;
}
fn stem_suffix(s: &mut Text, mut len: i32) -> i32 {
let mut i: i32 = 0;
while i < SUFFIXES.len() as i32 {
if ends_with_check_length(s, len, SUFFIXES[i as usize]) {
len = delete_n(s, len - SUFFIXES[i as usize].len() as i32, len, SUFFIXES[i as usize].len() as i32);
}
i += 1;
}
return len;
}
}
