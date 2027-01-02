//! Made by tools/guideme/search/endings.py from FrenchLightStemmer.java of Lucene 10.3.2. Never change it by hand.

use super::*;
pub fn stem(s: &mut Text, mut len: i32) -> i32 {
if len > 5 && s[len - 1] == 0x0078 {
if s[len - 3] == 0x0061 && s[len - 2] == 0x0075 && s[len - 4] != 0x0065 {
s[len - 2] = 0x006C;
}
len -= 1;
}
if len > 3 && s[len - 1] == 0x0078 {
len -= 1;
}
if len > 3 && s[len - 1] == 0x0073 {
len -= 1;
}
if len > 9 && ends_with(s, len, units!("issement")) {
len -= 6;
s[len - 1] = 0x0072;
return norm(s, len);
}
if len > 8 && ends_with(s, len, units!("issant")) {
len -= 4;
s[len - 1] = 0x0072;
return norm(s, len);
}
if len > 6 && ends_with(s, len, units!("ement")) {
len -= 4;
if len > 3 && ends_with(s, len, units!("ive")) {
len -= 1;
s[len - 1] = 0x0066;
}
return norm(s, len);
}
if len > 11 && ends_with(s, len, units!("ficatrice")) {
len -= 5;
s[len - 2] = 0x0065;
s[len - 1] = 0x0072;
return norm(s, len);
}
if len > 10 && ends_with(s, len, units!("ficateur")) {
len -= 4;
s[len - 2] = 0x0065;
s[len - 1] = 0x0072;
return norm(s, len);
}
if len > 9 && ends_with(s, len, units!("catrice")) {
len -= 3;
s[len - 4] = 0x0071;
s[len - 3] = 0x0075;
s[len - 2] = 0x0065;
return norm(s, len);
}
if len > 8 && ends_with(s, len, units!("cateur")) {
len -= 2;
s[len - 4] = 0x0071;
s[len - 3] = 0x0075;
s[len - 2] = 0x0065;
s[len - 1] = 0x0072;
return norm(s, len);
}
if len > 8 && ends_with(s, len, units!("atrice")) {
len -= 4;
s[len - 2] = 0x0065;
s[len - 1] = 0x0072;
return norm(s, len);
}
if len > 7 && ends_with(s, len, units!("ateur")) {
len -= 3;
s[len - 2] = 0x0065;
s[len - 1] = 0x0072;
return norm(s, len);
}
if len > 6 && ends_with(s, len, units!("trice")) {
len -= 1;
s[len - 3] = 0x0065;
s[len - 2] = 0x0075;
s[len - 1] = 0x0072;
}
if len > 5 && ends_with(s, len, units!("ième")) {
return norm(s, len - 4);
}
if len > 7 && ends_with(s, len, units!("teuse")) {
len -= 2;
s[len - 1] = 0x0072;
return norm(s, len);
}
if len > 6 && ends_with(s, len, units!("teur")) {
len -= 1;
s[len - 1] = 0x0072;
return norm(s, len);
}
if len > 5 && ends_with(s, len, units!("euse")) {
return norm(s, len - 2);
}
if len > 8 && ends_with(s, len, units!("ère")) {
len -= 1;
s[len - 2] = 0x0065;
return norm(s, len);
}
if len > 7 && ends_with(s, len, units!("ive")) {
len -= 1;
s[len - 1] = 0x0066;
return norm(s, len);
}
if len > 4 && (ends_with(s, len, units!("folle")) || ends_with(s, len, units!("molle"))) {
len -= 2;
s[len - 1] = 0x0075;
return norm(s, len);
}
if len > 9 && ends_with(s, len, units!("nnelle")) {
return norm(s, len - 5);
}
if len > 9 && ends_with(s, len, units!("nnel")) {
return norm(s, len - 3);
}
if len > 4 && ends_with(s, len, units!("ète")) {
len -= 1;
s[len - 2] = 0x0065;
}
if len > 8 && ends_with(s, len, units!("ique")) {
len -= 4;
}
if len > 8 && ends_with(s, len, units!("esse")) {
return norm(s, len - 3);
}
if len > 7 && ends_with(s, len, units!("inage")) {
return norm(s, len - 3);
}
if len > 9 && ends_with(s, len, units!("isation")) {
len -= 7;
if len > 5 && ends_with(s, len, units!("ual")) {
s[len - 2] = 0x0065;
}
return norm(s, len);
}
if len > 9 && ends_with(s, len, units!("isateur")) {
return norm(s, len - 7);
}
if len > 8 && ends_with(s, len, units!("ation")) {
return norm(s, len - 5);
}
if len > 8 && ends_with(s, len, units!("ition")) {
return norm(s, len - 5);
}
return norm(s, len);
}
fn norm(s: &mut Text, mut len: i32) -> i32 {
if len > 4 {
let mut i: i32 = 0;
while i < len {
match s[i] {
0x00E0 | 0x00E1 | 0x00E2 => {
s[i] = 0x0061;
}
0x00F4 => {
s[i] = 0x006F;
}
0x00E8 | 0x00E9 | 0x00EA => {
s[i] = 0x0065;
}
0x00F9 | 0x00FB => {
s[i] = 0x0075;
}
0x00EE => {
s[i] = 0x0069;
}
0x00E7 => {
s[i] = 0x0063;
}
_ => {}
}
i += 1;
}
let mut ch: u16 = s[0];
let mut i: i32 = 1;
while i < len {
if s[i] == ch && letter(ch) {
len = delete(s, i, len);
i -= 1;
} else {
ch = s[i];
}
i += 1;
}
}
if len > 4 && ends_with(s, len, units!("ie")) {
len -= 2;
}
if len > 4 {
if s[len - 1] == 0x0072 {
len -= 1;
}
if s[len - 1] == 0x0065 {
len -= 1;
}
if s[len - 1] == 0x0065 {
len -= 1;
}
if s[len - 1] == s[len - 2] && letter(s[len - 1]) {
len -= 1;
}
}
return len;
}
