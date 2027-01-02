//! Made by tools/guideme/search/endings.py from BulgarianStemmer.java of Lucene 10.3.2. Never change it by hand.

use super::*;
pub fn stem(s: &mut Text, mut len: i32) -> i32 {
if len < 4 {
return len;
}
if len > 5 && ends_with(s, len, units!("ища")) {
return len - 3;
}
len = remove_article(s, len);
len = remove_plural(s, len);
if len > 3 {
if ends_with(s, len, units!("я")) {
len -= 1;
}
if ends_with(s, len, units!("а")) || ends_with(s, len, units!("о")) || ends_with(s, len, units!("е")) {
len -= 1;
}
}
if len > 4 && ends_with(s, len, units!("ен")) {
s[len - 2] = 0x043D;
len -= 1;
}
if len > 5 && s[len - 2] == 0x044A {
s[len - 2] = s[len - 1];
len -= 1;
}
return len;
}
fn remove_article(s: &mut Text, mut len: i32) -> i32 {
if len > 6 && ends_with(s, len, units!("ият")) {
return len - 3;
}
if len > 5 {
if ends_with(s, len, units!("ът")) || ends_with(s, len, units!("то")) || ends_with(s, len, units!("те")) || ends_with(s, len, units!("та")) || ends_with(s, len, units!("ия")) {
return len - 2;
}
}
if len > 4 && ends_with(s, len, units!("ят")) {
return len - 2;
}
return len;
}
fn remove_plural(s: &mut Text, mut len: i32) -> i32 {
if len > 6 {
if ends_with(s, len, units!("овци")) {
return len - 3;
}
if ends_with(s, len, units!("ове")) {
return len - 3;
}
if ends_with(s, len, units!("еве")) {
s[len - 3] = 0x0439;
return len - 2;
}
}
if len > 5 {
if ends_with(s, len, units!("ища")) {
return len - 3;
}
if ends_with(s, len, units!("та")) {
return len - 2;
}
if ends_with(s, len, units!("ци")) {
s[len - 2] = 0x043A;
return len - 1;
}
if ends_with(s, len, units!("зи")) {
s[len - 2] = 0x0433;
return len - 1;
}
if s[len - 3] == 0x0435 && s[len - 1] == 0x0438 {
s[len - 3] = 0x044F;
return len - 1;
}
}
if len > 4 {
if ends_with(s, len, units!("си")) {
s[len - 2] = 0x0445;
return len - 1;
}
if ends_with(s, len, units!("и")) {
return len - 1;
}
}
return len;
}
