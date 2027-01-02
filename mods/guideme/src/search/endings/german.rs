//! Made by tools/guideme/search/endings.py from GermanLightStemmer.java of Lucene 10.3.2. Never change it by hand.

use super::*;
pub fn stem(s: &mut Text, mut len: i32) -> i32 {
let mut i: i32 = 0;
while i < len {
match s[i] {
0x00E4 | 0x00E0 | 0x00E1 | 0x00E2 => {
s[i] = 0x0061;
}
0x00F6 | 0x00F2 | 0x00F3 | 0x00F4 => {
s[i] = 0x006F;
}
0x00EF | 0x00EC | 0x00ED | 0x00EE => {
s[i] = 0x0069;
}
0x00FC | 0x00F9 | 0x00FA | 0x00FB => {
s[i] = 0x0075;
}
_ => {}
}
i += 1;
}
len = step1(s, len);
return step2(s, len);
}
fn st_ending(mut ch: u16) -> bool {
match ch {
0x0062 | 0x0064 | 0x0066 | 0x0067 | 0x0068 | 0x006B | 0x006C | 0x006D | 0x006E | 0x0074 => {
return true;
}
_ => {
return false;
}
}
}
fn step1(s: &mut Text, mut len: i32) -> i32 {
if len > 5 && s[len - 3] == 0x0065 && s[len - 2] == 0x0072 && s[len - 1] == 0x006E {
return len - 3;
}
if len > 4 && s[len - 2] == 0x0065 {
match s[len - 1] {
0x006D | 0x006E | 0x0072 | 0x0073 => {
return len - 2;
}
_ => {}
}
}
if len > 3 && s[len - 1] == 0x0065 {
return len - 1;
}
if len > 3 && s[len - 1] == 0x0073 && st_ending(s[len - 2]) {
return len - 1;
}
return len;
}
fn step2(s: &mut Text, mut len: i32) -> i32 {
if len > 5 && s[len - 3] == 0x0065 && s[len - 2] == 0x0073 && s[len - 1] == 0x0074 {
return len - 3;
}
if len > 4 && s[len - 2] == 0x0065 && (s[len - 1] == 0x0072 || s[len - 1] == 0x006E) {
return len - 2;
}
if len > 4 && s[len - 2] == 0x0073 && s[len - 1] == 0x0074 && st_ending(s[len - 3]) {
return len - 2;
}
return len;
}
