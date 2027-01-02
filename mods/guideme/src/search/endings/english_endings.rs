//! Made by tools/guideme/search/endings.py from KStemmer.java of Lucene 10.3.2. Never change it by hand.

use super::english::English;
use super::*;
impl English {
pub fn is_vowel(&mut self, mut index: i32) -> bool {
return !self.is_cons(index);
}
pub fn is_cons(&mut self, mut index: i32) -> bool {
let ch: u16;
ch = self.word.char_at(index);
if (ch == 0x0061) || (ch == 0x0065) || (ch == 0x0069) || (ch == 0x006F) || (ch == 0x0075) {
return false;
}
if (ch != 0x0079) || (index == 0) {
return true;
} else {
return (!self.is_cons(index - 1));
}
}
pub fn plural(&mut self) {
if self.word.char_at(self.k) == 0x0073 {
if self.ends_in(units!("ies")) {
self.word.set_length(self.j + 3);
self.k -= 1;
if self.lookup() {
return ;
}
self.k += 1;
self.word.unsafe_write(0x0073);
self.set_suffix(units!("y"));
self.lookup();
} else {
if self.ends_in(units!("es")) {
self.word.set_length(self.j + 2);
self.k -= 1;
let mut try_e: bool = self.j > 0 && !((self.word.char_at(self.j) == 0x0073) && (self.word.char_at(self.j - 1) == 0x0073));
if try_e && self.lookup() {
return ;
}
self.word.set_length(self.j + 1);
self.k -= 1;
if self.lookup() {
return ;
}
self.word.unsafe_write(0x0065);
self.k += 1;
if !try_e {
self.lookup();
}
return ;
} else {
if self.word.length() > 3 && self.word.char_at(self.k - 1) != 0x0073 && !self.ends_in(units!("ous")) {
self.word.set_length(self.k);
self.k -= 1;
self.lookup();
}
}
}
}
}
pub fn past_tense(&mut self) {
if self.word.length() <= 4 {
return ;
}
if self.ends_in(units!("ied")) {
self.word.set_length(self.j + 3);
self.k -= 1;
if self.lookup() {
return ;
}
self.k += 1;
self.word.unsafe_write(0x0064);
self.set_suffix(units!("y"));
self.lookup();
return ;
}
if self.ends_in(units!("ed")) && self.vowel_in_stem() {
self.word.set_length(self.j + 2);
self.k = self.j + 1;
if self.known_well() {
return ;
}
self.word.set_length(self.j + 1);
self.k = self.j;
if self.lookup() {
return ;
}
if self.double_c(self.k) {
self.word.set_length(self.k);
self.k -= 1;
if self.lookup() {
return ;
}
self.word.unsafe_write(self.word.char_at(self.k));
self.k += 1;
self.lookup();
return ;
}
if (self.word.char_at(0) == 0x0075) && (self.word.char_at(1) == 0x006E) {
self.word.unsafe_write(0x0065);
self.word.unsafe_write(0x0064);
self.k = self.k + 2;
return ;
}
self.word.set_length(self.j + 1);
self.word.unsafe_write(0x0065);
self.k = self.j + 1;
return ;
}
}
pub fn double_c(&mut self, mut i: i32) -> bool {
if i < 1 {
return false;
}
if self.word.char_at(i) != self.word.char_at(i - 1) {
return false;
}
return (self.is_cons(i));
}
pub fn vowel_in_stem(&mut self) -> bool {
let mut i: i32 = 0;
while i < self.j + 1 {
if self.is_vowel(i) {
return true;
}
i += 1;
}
return false;
}
pub fn aspect(&mut self) {
if self.word.length() <= 5 {
return ;
}
if self.ends_in(units!("ing")) && self.vowel_in_stem() {
self.word.set_char_at(self.j + 1, 0x0065);
self.word.set_length(self.j + 2);
self.k = self.j + 1;
if self.known_well() {
return ;
}
self.word.set_length(self.k);
self.k -= 1;
if self.lookup() {
return ;
}
if self.double_c(self.k) {
self.k -= 1;
self.word.set_length(self.k + 1);
if self.lookup() {
return ;
}
self.word.unsafe_write(self.word.char_at(self.k));
self.k += 1;
self.lookup();
return ;
}
if (self.j > 0) && self.is_cons(self.j) && self.is_cons(self.j - 1) {
self.k = self.j;
self.word.set_length(self.k + 1);
return ;
}
self.word.set_length(self.j + 1);
self.word.unsafe_write(0x0065);
self.k = self.j + 1;
return ;
}
}
pub fn ity_endings(&mut self) {
let mut old_k: i32 = self.k;
if self.ends_in(units!("ity")) {
self.word.set_length(self.j + 1);
self.k = self.j;
if self.lookup() {
return ;
}
self.word.unsafe_write(0x0065);
self.k = self.j + 1;
if self.lookup() {
return ;
}
self.word.set_char_at(self.j + 1, 0x0069);
self.word.append(units!("ty"));
self.k = old_k;
if (self.j > 0) && (self.word.char_at(self.j - 1) == 0x0069) && (self.word.char_at(self.j) == 0x006C) {
self.word.set_length(self.j - 1);
self.word.append(units!("le"));
self.k = self.j;
self.lookup();
return ;
}
if (self.j > 0) && (self.word.char_at(self.j - 1) == 0x0069) && (self.word.char_at(self.j) == 0x0076) {
self.word.set_length(self.j + 1);
self.word.unsafe_write(0x0065);
self.k = self.j + 1;
self.lookup();
return ;
}
if (self.j > 0) && (self.word.char_at(self.j - 1) == 0x0061) && (self.word.char_at(self.j) == 0x006C) {
self.word.set_length(self.j + 1);
self.k = self.j;
self.lookup();
return ;
}
if self.lookup() {
return ;
}
self.word.set_length(self.j + 1);
self.k = self.j;
return ;
}
}
pub fn nce_endings(&mut self) {
let mut old_k: i32 = self.k;
let word_char: u16;
if self.ends_in(units!("nce")) {
word_char = self.word.char_at(self.j);
if !((word_char == 0x0065) || (word_char == 0x0061)) {
return ;
}
self.word.set_length(self.j);
self.word.unsafe_write(0x0065);
self.k = self.j;
if self.lookup() {
return ;
}
self.word.set_length(self.j);
self.k = self.j - 1;
if self.lookup() {
return ;
}
self.word.unsafe_write(word_char);
self.word.append(units!("nce"));
self.k = old_k;
}
}
pub fn ness_endings(&mut self) {
if self.ends_in(units!("ness")) {
self.word.set_length(self.j + 1);
self.k = self.j;
if self.word.char_at(self.j) == 0x0069 {
self.word.set_char_at(self.j, 0x0079);
}
self.lookup();
}
}
pub fn ism_endings(&mut self) {
if self.ends_in(units!("ism")) {
self.word.set_length(self.j + 1);
self.k = self.j;
self.lookup();
}
}
pub fn ment_endings(&mut self) {
let mut old_k: i32 = self.k;
if self.ends_in(units!("ment")) {
self.word.set_length(self.j + 1);
self.k = self.j;
if self.lookup() {
return ;
}
self.word.append(units!("ment"));
self.k = old_k;
}
}
pub fn ize_endings(&mut self) {
let mut old_k: i32 = self.k;
if self.ends_in(units!("ize")) {
self.word.set_length(self.j + 1);
self.k = self.j;
if self.lookup() {
return ;
}
self.word.unsafe_write(0x0069);
if self.double_c(self.j) {
self.word.set_length(self.j);
self.k = self.j - 1;
if self.lookup() {
return ;
}
self.word.unsafe_write(self.word.char_at(self.j - 1));
}
self.word.set_length(self.j + 1);
self.word.unsafe_write(0x0065);
self.k = self.j + 1;
if self.lookup() {
return ;
}
self.word.set_length(self.j + 1);
self.word.append(units!("ize"));
self.k = old_k;
}
}
pub fn ncy_endings(&mut self) {
if self.ends_in(units!("ncy")) {
if !((self.word.char_at(self.j) == 0x0065) || (self.word.char_at(self.j) == 0x0061)) {
return ;
}
self.word.set_char_at(self.j + 2, 0x0074);
self.word.set_length(self.j + 3);
self.k = self.j + 2;
if self.lookup() {
return ;
}
self.word.set_char_at(self.j + 2, 0x0063);
self.word.unsafe_write(0x0065);
self.k = self.j + 3;
self.lookup();
}
}
pub fn ble_endings(&mut self) {
let mut old_k: i32 = self.k;
let word_char: u16;
if self.ends_in(units!("ble")) {
if !((self.word.char_at(self.j) == 0x0061) || (self.word.char_at(self.j) == 0x0069)) {
return ;
}
word_char = self.word.char_at(self.j);
self.word.set_length(self.j);
self.k = self.j - 1;
if self.lookup() {
return ;
}
if self.double_c(self.k) {
self.word.set_length(self.k);
self.k -= 1;
if self.lookup() {
return ;
}
self.k += 1;
self.word.unsafe_write(self.word.char_at(self.k - 1));
}
self.word.set_length(self.j);
self.word.unsafe_write(0x0065);
self.k = self.j;
if self.lookup() {
return ;
}
self.word.set_length(self.j);
self.word.append(units!("ate"));
self.k = self.j + 2;
if self.lookup() {
return ;
}
self.word.set_length(self.j);
self.word.unsafe_write(word_char);
self.word.append(units!("ble"));
self.k = old_k;
}
}
pub fn ic_endings(&mut self) {
if self.ends_in(units!("ic")) {
self.word.set_length(self.j + 3);
self.word.append(units!("al"));
self.k = self.j + 4;
if self.lookup() {
return ;
}
self.word.set_char_at(self.j + 1, 0x0079);
self.word.set_length(self.j + 2);
self.k = self.j + 1;
if self.lookup() {
return ;
}
self.word.set_char_at(self.j + 1, 0x0065);
if self.lookup() {
return ;
}
self.word.set_length(self.j + 1);
self.k = self.j;
if self.lookup() {
return ;
}
self.word.append(units!("ic"));
self.k = self.j + 2;
}
}
pub fn ion_endings(&mut self) {
let mut old_k: i32 = self.k;
if !self.ends_in(units!("ion")) {
return ;
}
if self.ends_in(units!("ization")) {
self.word.set_length(self.j + 3);
self.word.unsafe_write(0x0065);
self.k = self.j + 3;
self.lookup();
return ;
}
if self.ends_in(units!("ition")) {
self.word.set_length(self.j + 1);
self.word.unsafe_write(0x0065);
self.k = self.j + 1;
if self.lookup() {
return ;
}
self.word.set_length(self.j + 1);
self.word.append(units!("ition"));
self.k = old_k;
} else {
if self.ends_in(units!("ation")) {
self.word.set_length(self.j + 3);
self.word.unsafe_write(0x0065);
self.k = self.j + 3;
if self.lookup() {
return ;
}
self.word.set_length(self.j + 1);
self.word.unsafe_write(0x0065);
self.k = self.j + 1;
if self.lookup() {
return ;
}
self.word.set_length(self.j + 1);
self.k = self.j;
if self.lookup() {
return ;
}
self.word.set_length(self.j + 1);
self.word.append(units!("ation"));
self.k = old_k;
}
}
if self.ends_in(units!("ication")) {
self.word.set_length(self.j + 1);
self.word.unsafe_write(0x0079);
self.k = self.j + 1;
if self.lookup() {
return ;
}
self.word.set_length(self.j + 1);
self.word.append(units!("ication"));
self.k = old_k;
}
self.j = self.k - 3;
self.word.set_length(self.j + 1);
self.word.unsafe_write(0x0065);
self.k = self.j + 1;
if self.lookup() {
return ;
}
self.word.set_length(self.j + 1);
self.k = self.j;
if self.lookup() {
return ;
}
self.word.set_length(self.j + 1);
self.word.append(units!("ion"));
self.k = old_k;
}
pub fn er_and_or_endings(&mut self) {
let mut old_k: i32 = self.k;
if self.word.char_at(self.k) != 0x0072 {
return ;
}
let word_char: u16;
if self.ends_in(units!("izer")) {
self.word.set_length(self.j + 4);
self.k = self.j + 3;
self.lookup();
return ;
}
if self.ends_in(units!("er")) || self.ends_in(units!("or")) {
word_char = self.word.char_at(self.j + 1);
if self.double_c(self.j) {
self.word.set_length(self.j);
self.k = self.j - 1;
if self.lookup() {
return ;
}
self.word.unsafe_write(self.word.char_at(self.j - 1));
}
if self.word.char_at(self.j) == 0x0069 {
self.word.set_char_at(self.j, 0x0079);
self.word.set_length(self.j + 1);
self.k = self.j;
if self.lookup() {
return ;
}
self.word.set_char_at(self.j, 0x0069);
self.word.unsafe_write(0x0065);
}
if self.word.char_at(self.j) == 0x0065 {
self.word.set_length(self.j);
self.k = self.j - 1;
if self.lookup() {
return ;
}
self.word.unsafe_write(0x0065);
}
self.word.set_length(self.j + 2);
self.k = self.j + 1;
if self.lookup() {
return ;
}
self.word.set_length(self.j + 1);
self.k = self.j;
if self.lookup() {
return ;
}
self.word.unsafe_write(0x0065);
self.k = self.j + 1;
if self.lookup() {
return ;
}
self.word.set_length(self.j + 1);
self.word.unsafe_write(word_char);
self.word.unsafe_write(0x0072);
self.k = old_k;
}
}
pub fn ly_endings(&mut self) {
let mut old_k: i32 = self.k;
if self.ends_in(units!("ly")) {
self.word.set_char_at(self.j + 2, 0x0065);
if self.lookup() {
return ;
}
self.word.set_char_at(self.j + 2, 0x0079);
self.word.set_length(self.j + 1);
self.k = self.j;
if self.lookup() {
return ;
}
if (self.j > 0) && (self.word.char_at(self.j - 1) == 0x0061) && (self.word.char_at(self.j) == 0x006C) {
return ;
}
self.word.append(units!("ly"));
self.k = old_k;
if (self.j > 0) && (self.word.char_at(self.j - 1) == 0x0061) && (self.word.char_at(self.j) == 0x0062) {
self.word.set_char_at(self.j + 2, 0x0065);
self.k = self.j + 2;
return ;
}
if self.word.char_at(self.j) == 0x0069 {
self.word.set_length(self.j);
self.word.unsafe_write(0x0079);
self.k = self.j;
if self.lookup() {
return ;
}
self.word.set_length(self.j);
self.word.append(units!("ily"));
self.k = old_k;
}
self.word.set_length(self.j + 1);
self.k = self.j;
}
}
pub fn al_endings(&mut self) {
let mut old_k: i32 = self.k;
if self.word.length() < 4 {
return ;
}
if self.ends_in(units!("al")) {
self.word.set_length(self.j + 1);
self.k = self.j;
if self.lookup() {
return ;
}
if self.double_c(self.j) {
self.word.set_length(self.j);
self.k = self.j - 1;
if self.lookup() {
return ;
}
self.word.unsafe_write(self.word.char_at(self.j - 1));
}
self.word.set_length(self.j + 1);
self.word.unsafe_write(0x0065);
self.k = self.j + 1;
if self.lookup() {
return ;
}
self.word.set_length(self.j + 1);
self.word.append(units!("um"));
self.k = self.j + 2;
if self.lookup() {
return ;
}
self.word.set_length(self.j + 1);
self.word.append(units!("al"));
self.k = old_k;
if (self.j > 0) && (self.word.char_at(self.j - 1) == 0x0069) && (self.word.char_at(self.j) == 0x0063) {
self.word.set_length(self.j - 1);
self.k = self.j - 2;
if self.lookup() {
return ;
}
self.word.set_length(self.j - 1);
self.word.unsafe_write(0x0079);
self.k = self.j - 1;
if self.lookup() {
return ;
}
self.word.set_length(self.j - 1);
self.word.append(units!("ic"));
self.k = self.j;
self.lookup();
return ;
}
if self.word.char_at(self.j) == 0x0069 {
self.word.set_length(self.j);
self.k = self.j - 1;
if self.lookup() {
return ;
}
self.word.append(units!("ial"));
self.k = old_k;
self.lookup();
}
}
}
pub fn ive_endings(&mut self) {
let mut old_k: i32 = self.k;
if self.ends_in(units!("ive")) {
self.word.set_length(self.j + 1);
self.k = self.j;
if self.lookup() {
return ;
}
self.word.unsafe_write(0x0065);
self.k = self.j + 1;
if self.lookup() {
return ;
}
self.word.set_length(self.j + 1);
self.word.append(units!("ive"));
if (self.j > 0) && (self.word.char_at(self.j - 1) == 0x0061) && (self.word.char_at(self.j) == 0x0074) {
self.word.set_char_at(self.j - 1, 0x0065);
self.word.set_length(self.j);
self.k = self.j - 1;
if self.lookup() {
return ;
}
self.word.set_length(self.j - 1);
if self.lookup() {
return ;
}
self.word.append(units!("ative"));
self.k = old_k;
}
self.word.set_char_at(self.j + 2, 0x006F);
self.word.set_char_at(self.j + 3, 0x006E);
if self.lookup() {
return ;
}
self.word.set_char_at(self.j + 2, 0x0076);
self.word.set_char_at(self.j + 3, 0x0065);
self.k = old_k;
}
}
}
