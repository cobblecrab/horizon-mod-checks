//! Made by tools/guideme/search/endings.py from ItalianLightStemmer.java of Lucene 10.3.2. Never change it by hand.

use super::*;
pub fn stem(s: &mut Text, mut len: i32) -> i32 {
if len < 6 {
return len;
}
let mut i: i32 = 0;
while i < len {
match s[i] {
0x00E0 | 0x00E1 | 0x00E2 | 0x00E4 => {
s[i] = 0x0061;
}
0x00F2 | 0x00F3 | 0x00F4 | 0x00F6 => {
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
_ => {}
}
i += 1;
}
match s[len - 1] {
0x0065 => {
if s[len - 2] == 0x0069 || s[len - 2] == 0x0068 {
return len - 2;
} else {
return len - 1;
}
}
0x0069 => {
if s[len - 2] == 0x0068 || s[len - 2] == 0x0069 {
return len - 2;
} else {
return len - 1;
}
}
0x0061 => {
if s[len - 2] == 0x0069 {
return len - 2;
} else {
return len - 1;
}
}
0x006F => {
if s[len - 2] == 0x0069 {
return len - 2;
} else {
return len - 1;
}
}
_ => {}
}
return len;
}
