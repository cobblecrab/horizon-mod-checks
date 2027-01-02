//! Made by tools/guideme/search/endings.py from RomanianNormalizer.java of Lucene 10.3.2. Never change it by hand.

use super::*;
const CAPITAL_S_WITH_COMMA_BELOW: u16 = 0x0218;
const SMALL_S_WITH_COMMA_BELOW: u16 = 0x0219;
const CAPITAL_T_WITH_COMMA_BELOW: u16 = 0x021A;
const SMALL_T_WITH_COMMA_BELOW: u16 = 0x021B;
const CAPITAL_S_WITH_CEDILLA: u16 = 0x015E;
const SMALL_S_WITH_CEDILLA: u16 = 0x015F;
const CAPITAL_T_WITH_CEDILLA: u16 = 0x0162;
const SMALL_T_WITH_CEDILLA: u16 = 0x0163;
pub fn normalize(s: &mut Text, mut len: i32) -> i32 {
let mut i: i32 = 0;
while i < len {
match s[i] {
CAPITAL_S_WITH_CEDILLA => {
s[i] = CAPITAL_S_WITH_COMMA_BELOW;
}
SMALL_S_WITH_CEDILLA => {
s[i] = SMALL_S_WITH_COMMA_BELOW;
}
CAPITAL_T_WITH_CEDILLA => {
s[i] = CAPITAL_T_WITH_COMMA_BELOW;
}
SMALL_T_WITH_CEDILLA => {
s[i] = SMALL_T_WITH_COMMA_BELOW;
}
_ => {
}
}
i += 1;
}
return len;
}
