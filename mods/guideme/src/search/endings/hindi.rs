//! Made by tools/guideme/search/endings.py from HindiNormalizer.java and HindiStemmer.java of Lucene 10.3.2. Never change it by hand.

pub mod normalizer {
use super::super::*;
pub fn normalize(s: &mut Text, mut len: i32) -> i32 {
let mut i: i32 = 0;
while i < len {
match s[i] {
0x0928 => {
if i + 1 < len && s[i + 1] == 0x094D {
s[i] = 0x0902;
len = delete(s, i + 1, len);
}
}
0x0901 => {
s[i] = 0x0902;
}
0x093C => {
len = delete(s, i, len);
i -= 1;
}
0x0929 => {
s[i] = 0x0928;
}
0x0931 => {
s[i] = 0x0930;
}
0x0934 => {
s[i] = 0x0933;
}
0x0958 => {
s[i] = 0x0915;
}
0x0959 => {
s[i] = 0x0916;
}
0x095A => {
s[i] = 0x0917;
}
0x095B => {
s[i] = 0x091C;
}
0x095C => {
s[i] = 0x0921;
}
0x095D => {
s[i] = 0x0922;
}
0x095E => {
s[i] = 0x092B;
}
0x095F => {
s[i] = 0x092F;
}
0x200D | 0x200C => {
len = delete(s, i, len);
i -= 1;
}
0x094D => {
len = delete(s, i, len);
i -= 1;
}
0x0945 | 0x0946 => {
s[i] = 0x0947;
}
0x0949 | 0x094A => {
s[i] = 0x094B;
}
0x090D | 0x090E => {
s[i] = 0x090F;
}
0x0911 | 0x0912 => {
s[i] = 0x0913;
}
0x0972 => {
s[i] = 0x0905;
}
0x0906 => {
s[i] = 0x0905;
}
0x0908 => {
s[i] = 0x0907;
}
0x090A => {
s[i] = 0x0909;
}
0x0960 => {
s[i] = 0x090B;
}
0x0961 => {
s[i] = 0x090C;
}
0x0910 => {
s[i] = 0x090F;
}
0x0914 => {
s[i] = 0x0913;
}
0x0940 => {
s[i] = 0x093F;
}
0x0942 => {
s[i] = 0x0941;
}
0x0944 => {
s[i] = 0x0943;
}
0x0963 => {
s[i] = 0x0962;
}
0x0948 => {
s[i] = 0x0947;
}
0x094C => {
s[i] = 0x094B;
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
pub fn stem(buffer: &mut Text, mut len: i32) -> i32 {
if (len > 6) && (ends_with(buffer, len, units!("ाएंगी")) || ends_with(buffer, len, units!("ाएंगे")) || ends_with(buffer, len, units!("ाऊंगी")) || ends_with(buffer, len, units!("ाऊंगा")) || ends_with(buffer, len, units!("ाइयाँ")) || ends_with(buffer, len, units!("ाइयों")) || ends_with(buffer, len, units!("ाइयां"))) {
return len - 5;
}
if (len > 5) && (ends_with(buffer, len, units!("ाएगी")) || ends_with(buffer, len, units!("ाएगा")) || ends_with(buffer, len, units!("ाओगी")) || ends_with(buffer, len, units!("ाओगे")) || ends_with(buffer, len, units!("एंगी")) || ends_with(buffer, len, units!("ेंगी")) || ends_with(buffer, len, units!("एंगे")) || ends_with(buffer, len, units!("ेंगे")) || ends_with(buffer, len, units!("ूंगी")) || ends_with(buffer, len, units!("ूंगा")) || ends_with(buffer, len, units!("ातीं")) || ends_with(buffer, len, units!("नाओं")) || ends_with(buffer, len, units!("नाएं")) || ends_with(buffer, len, units!("ताओं")) || ends_with(buffer, len, units!("ताएं")) || ends_with(buffer, len, units!("ियाँ")) || ends_with(buffer, len, units!("ियों")) || ends_with(buffer, len, units!("ियां"))) {
return len - 4;
}
if (len > 4) && (ends_with(buffer, len, units!("ाकर")) || ends_with(buffer, len, units!("ाइए")) || ends_with(buffer, len, units!("ाईं")) || ends_with(buffer, len, units!("ाया")) || ends_with(buffer, len, units!("ेगी")) || ends_with(buffer, len, units!("ेगा")) || ends_with(buffer, len, units!("ोगी")) || ends_with(buffer, len, units!("ोगे")) || ends_with(buffer, len, units!("ाने")) || ends_with(buffer, len, units!("ाना")) || ends_with(buffer, len, units!("ाते")) || ends_with(buffer, len, units!("ाती")) || ends_with(buffer, len, units!("ाता")) || ends_with(buffer, len, units!("तीं")) || ends_with(buffer, len, units!("ाओं")) || ends_with(buffer, len, units!("ाएं")) || ends_with(buffer, len, units!("ुओं")) || ends_with(buffer, len, units!("ुएं")) || ends_with(buffer, len, units!("ुआं"))) {
return len - 3;
}
if (len > 3) && (ends_with(buffer, len, units!("कर")) || ends_with(buffer, len, units!("ाओ")) || ends_with(buffer, len, units!("िए")) || ends_with(buffer, len, units!("ाई")) || ends_with(buffer, len, units!("ाए")) || ends_with(buffer, len, units!("ने")) || ends_with(buffer, len, units!("नी")) || ends_with(buffer, len, units!("ना")) || ends_with(buffer, len, units!("ते")) || ends_with(buffer, len, units!("ीं")) || ends_with(buffer, len, units!("ती")) || ends_with(buffer, len, units!("ता")) || ends_with(buffer, len, units!("ाँ")) || ends_with(buffer, len, units!("ां")) || ends_with(buffer, len, units!("ों")) || ends_with(buffer, len, units!("ें"))) {
return len - 2;
}
if (len > 2) && (ends_with(buffer, len, units!("ो")) || ends_with(buffer, len, units!("े")) || ends_with(buffer, len, units!("ू")) || ends_with(buffer, len, units!("ु")) || ends_with(buffer, len, units!("ी")) || ends_with(buffer, len, units!("ि")) || ends_with(buffer, len, units!("ा"))) {
return len - 1;
}
return len;
}
}
