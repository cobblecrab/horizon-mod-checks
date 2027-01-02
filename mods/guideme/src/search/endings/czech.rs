//! Made by tools/guideme/search/endings.py from CzechStemmer.java of Lucene 10.3.2. Never change it by hand.

use super::*;
pub fn stem(s: &mut Text, mut len: i32) -> i32 {
len = remove_case(s, len);
len = remove_possessives(s, len);
if len > 0 {
len = normalize(s, len);
}
return len;
}
fn remove_case(s: &mut Text, mut len: i32) -> i32 {
if len > 7 && ends_with(s, len, units!("atech")) {
return len - 5;
}
if len > 6 && (ends_with(s, len, units!("ětem")) || ends_with(s, len, units!("etem")) || ends_with(s, len, units!("atům"))) {
return len - 4;
}
if len > 5 && (ends_with(s, len, units!("ech")) || ends_with(s, len, units!("ich")) || ends_with(s, len, units!("ích")) || ends_with(s, len, units!("ého")) || ends_with(s, len, units!("ěmi")) || ends_with(s, len, units!("emi")) || ends_with(s, len, units!("ému")) || ends_with(s, len, units!("ěte")) || ends_with(s, len, units!("ete")) || ends_with(s, len, units!("ěti")) || ends_with(s, len, units!("eti")) || ends_with(s, len, units!("ího")) || ends_with(s, len, units!("iho")) || ends_with(s, len, units!("ími")) || ends_with(s, len, units!("ímu")) || ends_with(s, len, units!("imu")) || ends_with(s, len, units!("ách")) || ends_with(s, len, units!("ata")) || ends_with(s, len, units!("aty")) || ends_with(s, len, units!("ých")) || ends_with(s, len, units!("ama")) || ends_with(s, len, units!("ami")) || ends_with(s, len, units!("ové")) || ends_with(s, len, units!("ovi")) || ends_with(s, len, units!("ými"))) {
return len - 3;
}
if len > 4 && (ends_with(s, len, units!("em")) || ends_with(s, len, units!("es")) || ends_with(s, len, units!("ém")) || ends_with(s, len, units!("ím")) || ends_with(s, len, units!("ům")) || ends_with(s, len, units!("at")) || ends_with(s, len, units!("ám")) || ends_with(s, len, units!("os")) || ends_with(s, len, units!("us")) || ends_with(s, len, units!("ým")) || ends_with(s, len, units!("mi")) || ends_with(s, len, units!("ou"))) {
return len - 2;
}
if len > 3 {
match s[len - 1] {
0x0061 | 0x0065 | 0x0069 | 0x006F | 0x0075 | 0x016F | 0x0079 | 0x00E1 | 0x00E9 | 0x00ED | 0x00FD | 0x011B => {
return len - 1;
}
_ => {}
}
}
return len;
}
fn remove_possessives(s: &mut Text, mut len: i32) -> i32 {
if len > 5 && (ends_with(s, len, units!("ov")) || ends_with(s, len, units!("in")) || ends_with(s, len, units!("ův"))) {
return len - 2;
}
return len;
}
pub fn normalize(s: &mut Text, mut len: i32) -> i32 {
if ends_with(s, len, units!("čt")) {
s[len - 2] = 0x0063;
s[len - 1] = 0x006B;
return len;
}
if ends_with(s, len, units!("št")) {
s[len - 2] = 0x0073;
s[len - 1] = 0x006B;
return len;
}
match s[len - 1] {
0x0063 | 0x010D => {
s[len - 1] = 0x006B;
return len;
}
0x007A | 0x017E => {
s[len - 1] = 0x0068;
return len;
}
_ => {}
}
if len > 1 && s[len - 2] == 0x0065 {
s[len - 2] = s[len - 1];
return len - 1;
}
if len > 2 && s[len - 2] == 0x016F {
s[len - 2] = 0x006F;
return len;
}
return len;
}
