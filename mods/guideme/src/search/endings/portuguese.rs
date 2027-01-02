//! Made by tools/guideme/search/endings.py from PortugueseLightStemmer.java of Lucene 10.3.2. Never change it by hand.

use super::*;
pub fn stem(s: &mut Text, mut len: i32) -> i32 {
if len < 4 {
return len;
}
len = remove_suffix(s, len);
if len > 3 && s[len - 1] == 0x0061 {
len = norm_feminine(s, len);
}
if len > 4 {
match s[len - 1] {
0x0065 | 0x0061 | 0x006F => {
len -= 1;
}
_ => {}
}
}
let mut i: i32 = 0;
while i < len {
match s[i] {
0x00E0 | 0x00E1 | 0x00E2 | 0x00E4 | 0x00E3 => {
s[i] = 0x0061;
}
0x00F2 | 0x00F3 | 0x00F4 | 0x00F6 | 0x00F5 => {
s[i] = 0x006F;
}
0x00E8 | 0x00E9 | 0x00EA | 0x00EB => {
s[i] = 0x0065;
}
0x00F9 | 0x00FA | 0x00FB | 0x00FC => {
s[i] = 0x0075;
}
0x00EC | 0x00ED | 0x00EE | 0x00EF => {
s[i] = 0x0069;
}
0x00E7 => {
s[i] = 0x0063;
}
_ => {}
}
i += 1;
}
return len;
}
fn remove_suffix(s: &mut Text, mut len: i32) -> i32 {
if len > 4 && ends_with(s, len, units!("es")) {
match s[len - 3] {
0x0072 | 0x0073 | 0x006C | 0x007A => {
return len - 2;
}
_ => {}
}
}
if len > 3 && ends_with(s, len, units!("ns")) {
s[len - 2] = 0x006D;
return len - 1;
}
if len > 4 && (ends_with(s, len, units!("eis")) || ends_with(s, len, units!("éis"))) {
s[len - 3] = 0x0065;
s[len - 2] = 0x006C;
return len - 1;
}
if len > 4 && ends_with(s, len, units!("ais")) {
s[len - 2] = 0x006C;
return len - 1;
}
if len > 4 && ends_with(s, len, units!("óis")) {
s[len - 3] = 0x006F;
s[len - 2] = 0x006C;
return len - 1;
}
if len > 4 && ends_with(s, len, units!("is")) {
s[len - 1] = 0x006C;
return len;
}
if len > 3 && (ends_with(s, len, units!("ões")) || ends_with(s, len, units!("ães"))) {
len -= 1;
s[len - 2] = 0x00E3;
s[len - 1] = 0x006F;
return len;
}
if len > 6 && ends_with(s, len, units!("mente")) {
return len - 5;
}
if len > 3 && s[len - 1] == 0x0073 {
return len - 1;
}
return len;
}
fn norm_feminine(s: &mut Text, mut len: i32) -> i32 {
if len > 7 && (ends_with(s, len, units!("inha")) || ends_with(s, len, units!("iaca")) || ends_with(s, len, units!("eira"))) {
s[len - 1] = 0x006F;
return len;
}
if len > 6 {
if ends_with(s, len, units!("osa")) || ends_with(s, len, units!("ica")) || ends_with(s, len, units!("ida")) || ends_with(s, len, units!("ada")) || ends_with(s, len, units!("iva")) || ends_with(s, len, units!("ama")) {
s[len - 1] = 0x006F;
return len;
}
if ends_with(s, len, units!("ona")) {
s[len - 3] = 0x00E3;
s[len - 2] = 0x006F;
return len - 1;
}
if ends_with(s, len, units!("ora")) {
return len - 1;
}
if ends_with(s, len, units!("esa")) {
s[len - 3] = 0x00EA;
return len - 1;
}
if ends_with(s, len, units!("na")) {
s[len - 1] = 0x006F;
return len;
}
}
return len;
}
