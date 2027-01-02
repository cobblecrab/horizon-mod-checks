//! Made by tools/guideme/search/snowball.py from TurkishStemmer.java of Lucene 10.3.2. Never change it by hand.
use super::{Among, Program, Word, find_among_b};

#[derive(Default)]
pub struct Turkish {
word: Word,
b_continue_stemming_noun_suffixes: bool,
}

const A_0: &[Among<Turkish>] = &[
Among(units!("m"), -1, -1, None),
Among(units!("n"), -1, -1, None),
Among(units!("miz"), -1, -1, None),
Among(units!("niz"), -1, -1, None),
Among(units!("muz"), -1, -1, None),
Among(units!("nuz"), -1, -1, None),
Among(units!("müz"), -1, -1, None),
Among(units!("nüz"), -1, -1, None),
Among(units!("mız"), -1, -1, None),
Among(units!("nız"), -1, -1, None),
];
const A_1: &[Among<Turkish>] = &[
Among(units!("leri"), -1, -1, None),
Among(units!("ları"), -1, -1, None),
];
const A_2: &[Among<Turkish>] = &[
Among(units!("ni"), -1, -1, None),
Among(units!("nu"), -1, -1, None),
Among(units!("nü"), -1, -1, None),
Among(units!("nı"), -1, -1, None),
];
const A_3: &[Among<Turkish>] = &[
Among(units!("in"), -1, -1, None),
Among(units!("un"), -1, -1, None),
Among(units!("ün"), -1, -1, None),
Among(units!("ın"), -1, -1, None),
];
const A_4: &[Among<Turkish>] = &[
Among(units!("a"), -1, -1, None),
Among(units!("e"), -1, -1, None),
];
const A_5: &[Among<Turkish>] = &[
Among(units!("na"), -1, -1, None),
Among(units!("ne"), -1, -1, None),
];
const A_6: &[Among<Turkish>] = &[
Among(units!("da"), -1, -1, None),
Among(units!("ta"), -1, -1, None),
Among(units!("de"), -1, -1, None),
Among(units!("te"), -1, -1, None),
];
const A_7: &[Among<Turkish>] = &[
Among(units!("nda"), -1, -1, None),
Among(units!("nde"), -1, -1, None),
];
const A_8: &[Among<Turkish>] = &[
Among(units!("dan"), -1, -1, None),
Among(units!("tan"), -1, -1, None),
Among(units!("den"), -1, -1, None),
Among(units!("ten"), -1, -1, None),
];
const A_9: &[Among<Turkish>] = &[
Among(units!("ndan"), -1, -1, None),
Among(units!("nden"), -1, -1, None),
];
const A_10: &[Among<Turkish>] = &[
Among(units!("la"), -1, -1, None),
Among(units!("le"), -1, -1, None),
];
const A_11: &[Among<Turkish>] = &[
Among(units!("ca"), -1, -1, None),
Among(units!("ce"), -1, -1, None),
];
const A_12: &[Among<Turkish>] = &[
Among(units!("im"), -1, -1, None),
Among(units!("um"), -1, -1, None),
Among(units!("üm"), -1, -1, None),
Among(units!("ım"), -1, -1, None),
];
const A_13: &[Among<Turkish>] = &[
Among(units!("sin"), -1, -1, None),
Among(units!("sun"), -1, -1, None),
Among(units!("sün"), -1, -1, None),
Among(units!("sın"), -1, -1, None),
];
const A_14: &[Among<Turkish>] = &[
Among(units!("iz"), -1, -1, None),
Among(units!("uz"), -1, -1, None),
Among(units!("üz"), -1, -1, None),
Among(units!("ız"), -1, -1, None),
];
const A_15: &[Among<Turkish>] = &[
Among(units!("siniz"), -1, -1, None),
Among(units!("sunuz"), -1, -1, None),
Among(units!("sünüz"), -1, -1, None),
Among(units!("sınız"), -1, -1, None),
];
const A_16: &[Among<Turkish>] = &[
Among(units!("lar"), -1, -1, None),
Among(units!("ler"), -1, -1, None),
];
const A_17: &[Among<Turkish>] = &[
Among(units!("niz"), -1, -1, None),
Among(units!("nuz"), -1, -1, None),
Among(units!("nüz"), -1, -1, None),
Among(units!("nız"), -1, -1, None),
];
const A_18: &[Among<Turkish>] = &[
Among(units!("dir"), -1, -1, None),
Among(units!("tir"), -1, -1, None),
Among(units!("dur"), -1, -1, None),
Among(units!("tur"), -1, -1, None),
Among(units!("dür"), -1, -1, None),
Among(units!("tür"), -1, -1, None),
Among(units!("dır"), -1, -1, None),
Among(units!("tır"), -1, -1, None),
];
const A_19: &[Among<Turkish>] = &[
Among(units!("casına"), -1, -1, None),
Among(units!("cesine"), -1, -1, None),
];
const A_20: &[Among<Turkish>] = &[
Among(units!("di"), -1, -1, None),
Among(units!("ti"), -1, -1, None),
Among(units!("dik"), -1, -1, None),
Among(units!("tik"), -1, -1, None),
Among(units!("duk"), -1, -1, None),
Among(units!("tuk"), -1, -1, None),
Among(units!("dük"), -1, -1, None),
Among(units!("tük"), -1, -1, None),
Among(units!("dık"), -1, -1, None),
Among(units!("tık"), -1, -1, None),
Among(units!("dim"), -1, -1, None),
Among(units!("tim"), -1, -1, None),
Among(units!("dum"), -1, -1, None),
Among(units!("tum"), -1, -1, None),
Among(units!("düm"), -1, -1, None),
Among(units!("tüm"), -1, -1, None),
Among(units!("dım"), -1, -1, None),
Among(units!("tım"), -1, -1, None),
Among(units!("din"), -1, -1, None),
Among(units!("tin"), -1, -1, None),
Among(units!("dun"), -1, -1, None),
Among(units!("tun"), -1, -1, None),
Among(units!("dün"), -1, -1, None),
Among(units!("tün"), -1, -1, None),
Among(units!("dın"), -1, -1, None),
Among(units!("tın"), -1, -1, None),
Among(units!("du"), -1, -1, None),
Among(units!("tu"), -1, -1, None),
Among(units!("dü"), -1, -1, None),
Among(units!("tü"), -1, -1, None),
Among(units!("dı"), -1, -1, None),
Among(units!("tı"), -1, -1, None),
];
const A_21: &[Among<Turkish>] = &[
Among(units!("sa"), -1, -1, None),
Among(units!("se"), -1, -1, None),
Among(units!("sak"), -1, -1, None),
Among(units!("sek"), -1, -1, None),
Among(units!("sam"), -1, -1, None),
Among(units!("sem"), -1, -1, None),
Among(units!("san"), -1, -1, None),
Among(units!("sen"), -1, -1, None),
];
const A_22: &[Among<Turkish>] = &[
Among(units!("miş"), -1, -1, None),
Among(units!("muş"), -1, -1, None),
Among(units!("müş"), -1, -1, None),
Among(units!("mış"), -1, -1, None),
];
const A_23: &[Among<Turkish>] = &[
Among(units!("b"), -1, 1, None),
Among(units!("c"), -1, 2, None),
Among(units!("d"), -1, 3, None),
Among(units!("ğ"), -1, 4, None),
];

const G_VOWEL: &[u8] = &[17, 65, 16, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 32, 8, 0, 0, 0, 0, 0, 0, 1];
const G_U: &[u8] = &[1, 16, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 8, 0, 0, 0, 0, 0, 0, 1];
const G_VOWEL1: &[u8] = &[1, 64, 16, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1];
const G_VOWEL2: &[u8] = &[17, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 130];
const G_VOWEL3: &[u8] = &[1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1];
const G_VOWEL4: &[u8] = &[17];
const G_VOWEL5: &[u8] = &[65];
const G_VOWEL6: &[u8] = &[65];

impl Turkish {
fn r_check_vowel_harmony(&mut self) -> bool {
let v_1 = self.word.limit - self.word.cursor;
'golab0: loop {
let v_2 = self.word.limit - self.word.cursor;
'lab1: {
if !self.word.in_grouping_b(G_VOWEL, 97, 305) {
break 'lab1;
}
self.word.cursor = self.word.limit - v_2;
break 'golab0;
}
self.word.cursor = self.word.limit - v_2;
if self.word.cursor <= self.word.limit_backward {
return false;
}
self.word.cursor -= 1;
}
'lab2: {
let v_3 = self.word.limit - self.word.cursor;
'lab3: {
if !self.word.eq_s_b(units!("a")) {
break 'lab3;
}
'golab4: loop {
let v_4 = self.word.limit - self.word.cursor;
'lab5: {
if !self.word.in_grouping_b(G_VOWEL1, 97, 305) {
break 'lab5;
}
self.word.cursor = self.word.limit - v_4;
break 'golab4;
}
self.word.cursor = self.word.limit - v_4;
if self.word.cursor <= self.word.limit_backward {
break 'lab3;
}
self.word.cursor -= 1;
}
break 'lab2;
}
self.word.cursor = self.word.limit - v_3;
'lab6: {
if !self.word.eq_s_b(units!("e")) {
break 'lab6;
}
'golab7: loop {
let v_5 = self.word.limit - self.word.cursor;
'lab8: {
if !self.word.in_grouping_b(G_VOWEL2, 101, 252) {
break 'lab8;
}
self.word.cursor = self.word.limit - v_5;
break 'golab7;
}
self.word.cursor = self.word.limit - v_5;
if self.word.cursor <= self.word.limit_backward {
break 'lab6;
}
self.word.cursor -= 1;
}
break 'lab2;
}
self.word.cursor = self.word.limit - v_3;
'lab9: {
if !self.word.eq_s_b(units!("ı")) {
break 'lab9;
}
'golab10: loop {
let v_6 = self.word.limit - self.word.cursor;
'lab11: {
if !self.word.in_grouping_b(G_VOWEL3, 97, 305) {
break 'lab11;
}
self.word.cursor = self.word.limit - v_6;
break 'golab10;
}
self.word.cursor = self.word.limit - v_6;
if self.word.cursor <= self.word.limit_backward {
break 'lab9;
}
self.word.cursor -= 1;
}
break 'lab2;
}
self.word.cursor = self.word.limit - v_3;
'lab12: {
if !self.word.eq_s_b(units!("i")) {
break 'lab12;
}
'golab13: loop {
let v_7 = self.word.limit - self.word.cursor;
'lab14: {
if !self.word.in_grouping_b(G_VOWEL4, 101, 105) {
break 'lab14;
}
self.word.cursor = self.word.limit - v_7;
break 'golab13;
}
self.word.cursor = self.word.limit - v_7;
if self.word.cursor <= self.word.limit_backward {
break 'lab12;
}
self.word.cursor -= 1;
}
break 'lab2;
}
self.word.cursor = self.word.limit - v_3;
'lab15: {
if !self.word.eq_s_b(units!("o")) {
break 'lab15;
}
'golab16: loop {
let v_8 = self.word.limit - self.word.cursor;
'lab17: {
if !self.word.in_grouping_b(G_VOWEL5, 111, 117) {
break 'lab17;
}
self.word.cursor = self.word.limit - v_8;
break 'golab16;
}
self.word.cursor = self.word.limit - v_8;
if self.word.cursor <= self.word.limit_backward {
break 'lab15;
}
self.word.cursor -= 1;
}
break 'lab2;
}
self.word.cursor = self.word.limit - v_3;
'lab18: {
if !self.word.eq_s_b(units!("ö")) {
break 'lab18;
}
'golab19: loop {
let v_9 = self.word.limit - self.word.cursor;
'lab20: {
if !self.word.in_grouping_b(G_VOWEL6, 246, 252) {
break 'lab20;
}
self.word.cursor = self.word.limit - v_9;
break 'golab19;
}
self.word.cursor = self.word.limit - v_9;
if self.word.cursor <= self.word.limit_backward {
break 'lab18;
}
self.word.cursor -= 1;
}
break 'lab2;
}
self.word.cursor = self.word.limit - v_3;
'lab21: {
if !self.word.eq_s_b(units!("u")) {
break 'lab21;
}
'golab22: loop {
let v_10 = self.word.limit - self.word.cursor;
'lab23: {
if !self.word.in_grouping_b(G_VOWEL5, 111, 117) {
break 'lab23;
}
self.word.cursor = self.word.limit - v_10;
break 'golab22;
}
self.word.cursor = self.word.limit - v_10;
if self.word.cursor <= self.word.limit_backward {
break 'lab21;
}
self.word.cursor -= 1;
}
break 'lab2;
}
self.word.cursor = self.word.limit - v_3;
if !self.word.eq_s_b(units!("ü")) {
return false;
}
'golab24: loop {
let v_11 = self.word.limit - self.word.cursor;
'lab25: {
if !self.word.in_grouping_b(G_VOWEL6, 246, 252) {
break 'lab25;
}
self.word.cursor = self.word.limit - v_11;
break 'golab24;
}
self.word.cursor = self.word.limit - v_11;
if self.word.cursor <= self.word.limit_backward {
return false;
}
self.word.cursor -= 1;
}
}
self.word.cursor = self.word.limit - v_1;
return true;
}

fn r_mark_suffix_with_optional_n_consonant(&mut self) -> bool {
'lab0: {
let v_1 = self.word.limit - self.word.cursor;
'lab1: {
if !self.word.eq_s_b(units!("n")) {
break 'lab1;
}
let v_2 = self.word.limit - self.word.cursor;
if !self.word.in_grouping_b(G_VOWEL, 97, 305) {
break 'lab1;
}
self.word.cursor = self.word.limit - v_2;
break 'lab0;
}
self.word.cursor = self.word.limit - v_1;
{
let v_3 = self.word.limit - self.word.cursor;
'lab2: {
let v_4 = self.word.limit - self.word.cursor;
if !self.word.eq_s_b(units!("n")) {
break 'lab2;
}
self.word.cursor = self.word.limit - v_4;
return false;
}
self.word.cursor = self.word.limit - v_3;
}
let v_5 = self.word.limit - self.word.cursor;
if self.word.cursor <= self.word.limit_backward {
return false;
}
self.word.cursor -= 1;
if !self.word.in_grouping_b(G_VOWEL, 97, 305) {
return false;
}
self.word.cursor = self.word.limit - v_5;
}
return true;
}

fn r_mark_suffix_with_optional_s_consonant(&mut self) -> bool {
'lab0: {
let v_1 = self.word.limit - self.word.cursor;
'lab1: {
if !self.word.eq_s_b(units!("s")) {
break 'lab1;
}
let v_2 = self.word.limit - self.word.cursor;
if !self.word.in_grouping_b(G_VOWEL, 97, 305) {
break 'lab1;
}
self.word.cursor = self.word.limit - v_2;
break 'lab0;
}
self.word.cursor = self.word.limit - v_1;
{
let v_3 = self.word.limit - self.word.cursor;
'lab2: {
let v_4 = self.word.limit - self.word.cursor;
if !self.word.eq_s_b(units!("s")) {
break 'lab2;
}
self.word.cursor = self.word.limit - v_4;
return false;
}
self.word.cursor = self.word.limit - v_3;
}
let v_5 = self.word.limit - self.word.cursor;
if self.word.cursor <= self.word.limit_backward {
return false;
}
self.word.cursor -= 1;
if !self.word.in_grouping_b(G_VOWEL, 97, 305) {
return false;
}
self.word.cursor = self.word.limit - v_5;
}
return true;
}

fn r_mark_suffix_with_optional_y_consonant(&mut self) -> bool {
'lab0: {
let v_1 = self.word.limit - self.word.cursor;
'lab1: {
if !self.word.eq_s_b(units!("y")) {
break 'lab1;
}
let v_2 = self.word.limit - self.word.cursor;
if !self.word.in_grouping_b(G_VOWEL, 97, 305) {
break 'lab1;
}
self.word.cursor = self.word.limit - v_2;
break 'lab0;
}
self.word.cursor = self.word.limit - v_1;
{
let v_3 = self.word.limit - self.word.cursor;
'lab2: {
let v_4 = self.word.limit - self.word.cursor;
if !self.word.eq_s_b(units!("y")) {
break 'lab2;
}
self.word.cursor = self.word.limit - v_4;
return false;
}
self.word.cursor = self.word.limit - v_3;
}
let v_5 = self.word.limit - self.word.cursor;
if self.word.cursor <= self.word.limit_backward {
return false;
}
self.word.cursor -= 1;
if !self.word.in_grouping_b(G_VOWEL, 97, 305) {
return false;
}
self.word.cursor = self.word.limit - v_5;
}
return true;
}

fn r_mark_suffix_with_optional_u_vowel(&mut self) -> bool {
'lab0: {
let v_1 = self.word.limit - self.word.cursor;
'lab1: {
if !self.word.in_grouping_b(G_U, 105, 305) {
break 'lab1;
}
let v_2 = self.word.limit - self.word.cursor;
if !self.word.out_grouping_b(G_VOWEL, 97, 305) {
break 'lab1;
}
self.word.cursor = self.word.limit - v_2;
break 'lab0;
}
self.word.cursor = self.word.limit - v_1;
{
let v_3 = self.word.limit - self.word.cursor;
'lab2: {
let v_4 = self.word.limit - self.word.cursor;
if !self.word.in_grouping_b(G_U, 105, 305) {
break 'lab2;
}
self.word.cursor = self.word.limit - v_4;
return false;
}
self.word.cursor = self.word.limit - v_3;
}
let v_5 = self.word.limit - self.word.cursor;
if self.word.cursor <= self.word.limit_backward {
return false;
}
self.word.cursor -= 1;
if !self.word.out_grouping_b(G_VOWEL, 97, 305) {
return false;
}
self.word.cursor = self.word.limit - v_5;
}
return true;
}

fn r_mark_possessives(&mut self) -> bool {
if find_among_b(self, A_0) == 0 {
return false;
}
if !self.r_mark_suffix_with_optional_u_vowel() {
return false;
}
return true;
}

fn r_mark_s_u(&mut self) -> bool {
if !self.r_check_vowel_harmony() {
return false;
}
if !self.word.in_grouping_b(G_U, 105, 305) {
return false;
}
if !self.r_mark_suffix_with_optional_s_consonant() {
return false;
}
return true;
}

fn r_mark_l_ar_i(&mut self) -> bool {
if find_among_b(self, A_1) == 0 {
return false;
}
return true;
}

fn r_mark_y_u(&mut self) -> bool {
if !self.r_check_vowel_harmony() {
return false;
}
if !self.word.in_grouping_b(G_U, 105, 305) {
return false;
}
if !self.r_mark_suffix_with_optional_y_consonant() {
return false;
}
return true;
}

fn r_mark_n_u(&mut self) -> bool {
if !self.r_check_vowel_harmony() {
return false;
}
if find_among_b(self, A_2) == 0 {
return false;
}
return true;
}

fn r_mark_n_un(&mut self) -> bool {
if !self.r_check_vowel_harmony() {
return false;
}
if find_among_b(self, A_3) == 0 {
return false;
}
if !self.r_mark_suffix_with_optional_n_consonant() {
return false;
}
return true;
}

fn r_mark_y_a(&mut self) -> bool {
if !self.r_check_vowel_harmony() {
return false;
}
if find_among_b(self, A_4) == 0 {
return false;
}
if !self.r_mark_suffix_with_optional_y_consonant() {
return false;
}
return true;
}

fn r_mark_n_a(&mut self) -> bool {
if !self.r_check_vowel_harmony() {
return false;
}
if find_among_b(self, A_5) == 0 {
return false;
}
return true;
}

fn r_mark_da(&mut self) -> bool {
if !self.r_check_vowel_harmony() {
return false;
}
if find_among_b(self, A_6) == 0 {
return false;
}
return true;
}

fn r_mark_nd_a(&mut self) -> bool {
if !self.r_check_vowel_harmony() {
return false;
}
if find_among_b(self, A_7) == 0 {
return false;
}
return true;
}

fn r_mark_dan(&mut self) -> bool {
if !self.r_check_vowel_harmony() {
return false;
}
if find_among_b(self, A_8) == 0 {
return false;
}
return true;
}

fn r_mark_nd_an(&mut self) -> bool {
if !self.r_check_vowel_harmony() {
return false;
}
if find_among_b(self, A_9) == 0 {
return false;
}
return true;
}

fn r_mark_yl_a(&mut self) -> bool {
if !self.r_check_vowel_harmony() {
return false;
}
if find_among_b(self, A_10) == 0 {
return false;
}
if !self.r_mark_suffix_with_optional_y_consonant() {
return false;
}
return true;
}

fn r_mark_ki(&mut self) -> bool {
if !self.word.eq_s_b(units!("ki")) {
return false;
}
return true;
}

fn r_mark_nc_a(&mut self) -> bool {
if !self.r_check_vowel_harmony() {
return false;
}
if find_among_b(self, A_11) == 0 {
return false;
}
if !self.r_mark_suffix_with_optional_n_consonant() {
return false;
}
return true;
}

fn r_mark_y_um(&mut self) -> bool {
if !self.r_check_vowel_harmony() {
return false;
}
if find_among_b(self, A_12) == 0 {
return false;
}
if !self.r_mark_suffix_with_optional_y_consonant() {
return false;
}
return true;
}

fn r_mark_s_un(&mut self) -> bool {
if !self.r_check_vowel_harmony() {
return false;
}
if find_among_b(self, A_13) == 0 {
return false;
}
return true;
}

fn r_mark_y_uz(&mut self) -> bool {
if !self.r_check_vowel_harmony() {
return false;
}
if find_among_b(self, A_14) == 0 {
return false;
}
if !self.r_mark_suffix_with_optional_y_consonant() {
return false;
}
return true;
}

fn r_mark_s_un_uz(&mut self) -> bool {
if find_among_b(self, A_15) == 0 {
return false;
}
return true;
}

fn r_mark_l_ar(&mut self) -> bool {
if !self.r_check_vowel_harmony() {
return false;
}
if find_among_b(self, A_16) == 0 {
return false;
}
return true;
}

fn r_mark_n_uz(&mut self) -> bool {
if !self.r_check_vowel_harmony() {
return false;
}
if find_among_b(self, A_17) == 0 {
return false;
}
return true;
}

fn r_mark_dur(&mut self) -> bool {
if !self.r_check_vowel_harmony() {
return false;
}
if find_among_b(self, A_18) == 0 {
return false;
}
return true;
}

fn r_mark_c_as_in_a(&mut self) -> bool {
if find_among_b(self, A_19) == 0 {
return false;
}
return true;
}

fn r_mark_y_du(&mut self) -> bool {
if !self.r_check_vowel_harmony() {
return false;
}
if find_among_b(self, A_20) == 0 {
return false;
}
if !self.r_mark_suffix_with_optional_y_consonant() {
return false;
}
return true;
}

fn r_mark_ys_a(&mut self) -> bool {
if find_among_b(self, A_21) == 0 {
return false;
}
if !self.r_mark_suffix_with_optional_y_consonant() {
return false;
}
return true;
}

fn r_mark_ym_us_(&mut self) -> bool {
if !self.r_check_vowel_harmony() {
return false;
}
if find_among_b(self, A_22) == 0 {
return false;
}
if !self.r_mark_suffix_with_optional_y_consonant() {
return false;
}
return true;
}

fn r_mark_yken(&mut self) -> bool {
if !self.word.eq_s_b(units!("ken")) {
return false;
}
if !self.r_mark_suffix_with_optional_y_consonant() {
return false;
}
return true;
}

fn r_stem_nominal_verb_suffixes(&mut self) -> bool {
self.word.ket = self.word.cursor;
self.b_continue_stemming_noun_suffixes = true;
'lab0: {
let v_1 = self.word.limit - self.word.cursor;
'lab1: {
'lab2: {
let v_2 = self.word.limit - self.word.cursor;
'lab3: {
if !self.r_mark_ym_us_() {
break 'lab3;
}
break 'lab2;
}
self.word.cursor = self.word.limit - v_2;
'lab4: {
if !self.r_mark_y_du() {
break 'lab4;
}
break 'lab2;
}
self.word.cursor = self.word.limit - v_2;
'lab5: {
if !self.r_mark_ys_a() {
break 'lab5;
}
break 'lab2;
}
self.word.cursor = self.word.limit - v_2;
if !self.r_mark_yken() {
break 'lab1;
}
}
break 'lab0;
}
self.word.cursor = self.word.limit - v_1;
'lab6: {
if !self.r_mark_c_as_in_a() {
break 'lab6;
}
'lab7: {
let v_3 = self.word.limit - self.word.cursor;
'lab8: {
if !self.r_mark_s_un_uz() {
break 'lab8;
}
break 'lab7;
}
self.word.cursor = self.word.limit - v_3;
'lab9: {
if !self.r_mark_l_ar() {
break 'lab9;
}
break 'lab7;
}
self.word.cursor = self.word.limit - v_3;
'lab10: {
if !self.r_mark_y_um() {
break 'lab10;
}
break 'lab7;
}
self.word.cursor = self.word.limit - v_3;
'lab11: {
if !self.r_mark_s_un() {
break 'lab11;
}
break 'lab7;
}
self.word.cursor = self.word.limit - v_3;
'lab12: {
if !self.r_mark_y_uz() {
break 'lab12;
}
break 'lab7;
}
self.word.cursor = self.word.limit - v_3;
}
if !self.r_mark_ym_us_() {
break 'lab6;
}
break 'lab0;
}
self.word.cursor = self.word.limit - v_1;
'lab13: {
if !self.r_mark_l_ar() {
break 'lab13;
}
self.word.bra = self.word.cursor;
self.word.slice_from(&[]);
let v_4 = self.word.limit - self.word.cursor;
'lab14: {
self.word.ket = self.word.cursor;
'lab15: {
let v_5 = self.word.limit - self.word.cursor;
'lab16: {
if !self.r_mark_dur() {
break 'lab16;
}
break 'lab15;
}
self.word.cursor = self.word.limit - v_5;
'lab17: {
if !self.r_mark_y_du() {
break 'lab17;
}
break 'lab15;
}
self.word.cursor = self.word.limit - v_5;
'lab18: {
if !self.r_mark_ys_a() {
break 'lab18;
}
break 'lab15;
}
self.word.cursor = self.word.limit - v_5;
if !self.r_mark_ym_us_() {
self.word.cursor = self.word.limit - v_4;
break 'lab14;
}
}
}
self.b_continue_stemming_noun_suffixes = false;
break 'lab0;
}
self.word.cursor = self.word.limit - v_1;
'lab19: {
if !self.r_mark_n_uz() {
break 'lab19;
}
'lab20: {
let v_6 = self.word.limit - self.word.cursor;
'lab21: {
if !self.r_mark_y_du() {
break 'lab21;
}
break 'lab20;
}
self.word.cursor = self.word.limit - v_6;
if !self.r_mark_ys_a() {
break 'lab19;
}
}
break 'lab0;
}
self.word.cursor = self.word.limit - v_1;
'lab22: {
'lab23: {
let v_7 = self.word.limit - self.word.cursor;
'lab24: {
if !self.r_mark_s_un_uz() {
break 'lab24;
}
break 'lab23;
}
self.word.cursor = self.word.limit - v_7;
'lab25: {
if !self.r_mark_y_uz() {
break 'lab25;
}
break 'lab23;
}
self.word.cursor = self.word.limit - v_7;
'lab26: {
if !self.r_mark_s_un() {
break 'lab26;
}
break 'lab23;
}
self.word.cursor = self.word.limit - v_7;
if !self.r_mark_y_um() {
break 'lab22;
}
}
self.word.bra = self.word.cursor;
self.word.slice_from(&[]);
let v_8 = self.word.limit - self.word.cursor;
'lab27: {
self.word.ket = self.word.cursor;
if !self.r_mark_ym_us_() {
self.word.cursor = self.word.limit - v_8;
break 'lab27;
}
}
break 'lab0;
}
self.word.cursor = self.word.limit - v_1;
if !self.r_mark_dur() {
return false;
}
self.word.bra = self.word.cursor;
self.word.slice_from(&[]);
let v_9 = self.word.limit - self.word.cursor;
'lab28: {
self.word.ket = self.word.cursor;
'lab29: {
let v_10 = self.word.limit - self.word.cursor;
'lab30: {
if !self.r_mark_s_un_uz() {
break 'lab30;
}
break 'lab29;
}
self.word.cursor = self.word.limit - v_10;
'lab31: {
if !self.r_mark_l_ar() {
break 'lab31;
}
break 'lab29;
}
self.word.cursor = self.word.limit - v_10;
'lab32: {
if !self.r_mark_y_um() {
break 'lab32;
}
break 'lab29;
}
self.word.cursor = self.word.limit - v_10;
'lab33: {
if !self.r_mark_s_un() {
break 'lab33;
}
break 'lab29;
}
self.word.cursor = self.word.limit - v_10;
'lab34: {
if !self.r_mark_y_uz() {
break 'lab34;
}
break 'lab29;
}
self.word.cursor = self.word.limit - v_10;
}
if !self.r_mark_ym_us_() {
self.word.cursor = self.word.limit - v_9;
break 'lab28;
}
}
}
self.word.bra = self.word.cursor;
self.word.slice_from(&[]);
return true;
}

fn r_stem_suffix_chain_before_ki(&mut self) -> bool {
self.word.ket = self.word.cursor;
if !self.r_mark_ki() {
return false;
}
'lab0: {
let v_1 = self.word.limit - self.word.cursor;
'lab1: {
if !self.r_mark_da() {
break 'lab1;
}
self.word.bra = self.word.cursor;
self.word.slice_from(&[]);
let v_2 = self.word.limit - self.word.cursor;
'lab2: {
self.word.ket = self.word.cursor;
'lab3: {
let v_3 = self.word.limit - self.word.cursor;
'lab4: {
if !self.r_mark_l_ar() {
break 'lab4;
}
self.word.bra = self.word.cursor;
self.word.slice_from(&[]);
let v_4 = self.word.limit - self.word.cursor;
'lab5: {
if !self.r_stem_suffix_chain_before_ki() {
self.word.cursor = self.word.limit - v_4;
break 'lab5;
}
}
break 'lab3;
}
self.word.cursor = self.word.limit - v_3;
if !self.r_mark_possessives() {
self.word.cursor = self.word.limit - v_2;
break 'lab2;
}
self.word.bra = self.word.cursor;
self.word.slice_from(&[]);
let v_5 = self.word.limit - self.word.cursor;
'lab6: {
self.word.ket = self.word.cursor;
if !self.r_mark_l_ar() {
self.word.cursor = self.word.limit - v_5;
break 'lab6;
}
self.word.bra = self.word.cursor;
self.word.slice_from(&[]);
if !self.r_stem_suffix_chain_before_ki() {
self.word.cursor = self.word.limit - v_5;
break 'lab6;
}
}
}
}
break 'lab0;
}
self.word.cursor = self.word.limit - v_1;
'lab7: {
if !self.r_mark_n_un() {
break 'lab7;
}
self.word.bra = self.word.cursor;
self.word.slice_from(&[]);
let v_6 = self.word.limit - self.word.cursor;
'lab8: {
self.word.ket = self.word.cursor;
'lab9: {
let v_7 = self.word.limit - self.word.cursor;
'lab10: {
if !self.r_mark_l_ar_i() {
break 'lab10;
}
self.word.bra = self.word.cursor;
self.word.slice_from(&[]);
break 'lab9;
}
self.word.cursor = self.word.limit - v_7;
'lab11: {
self.word.ket = self.word.cursor;
'lab12: {
let v_8 = self.word.limit - self.word.cursor;
'lab13: {
if !self.r_mark_possessives() {
break 'lab13;
}
break 'lab12;
}
self.word.cursor = self.word.limit - v_8;
if !self.r_mark_s_u() {
break 'lab11;
}
}
self.word.bra = self.word.cursor;
self.word.slice_from(&[]);
let v_9 = self.word.limit - self.word.cursor;
'lab14: {
self.word.ket = self.word.cursor;
if !self.r_mark_l_ar() {
self.word.cursor = self.word.limit - v_9;
break 'lab14;
}
self.word.bra = self.word.cursor;
self.word.slice_from(&[]);
if !self.r_stem_suffix_chain_before_ki() {
self.word.cursor = self.word.limit - v_9;
break 'lab14;
}
}
break 'lab9;
}
self.word.cursor = self.word.limit - v_7;
if !self.r_stem_suffix_chain_before_ki() {
self.word.cursor = self.word.limit - v_6;
break 'lab8;
}
}
}
break 'lab0;
}
self.word.cursor = self.word.limit - v_1;
if !self.r_mark_nd_a() {
return false;
}
'lab15: {
let v_10 = self.word.limit - self.word.cursor;
'lab16: {
if !self.r_mark_l_ar_i() {
break 'lab16;
}
self.word.bra = self.word.cursor;
self.word.slice_from(&[]);
break 'lab15;
}
self.word.cursor = self.word.limit - v_10;
'lab17: {
if !self.r_mark_s_u() {
break 'lab17;
}
self.word.bra = self.word.cursor;
self.word.slice_from(&[]);
let v_11 = self.word.limit - self.word.cursor;
'lab18: {
self.word.ket = self.word.cursor;
if !self.r_mark_l_ar() {
self.word.cursor = self.word.limit - v_11;
break 'lab18;
}
self.word.bra = self.word.cursor;
self.word.slice_from(&[]);
if !self.r_stem_suffix_chain_before_ki() {
self.word.cursor = self.word.limit - v_11;
break 'lab18;
}
}
break 'lab15;
}
self.word.cursor = self.word.limit - v_10;
if !self.r_stem_suffix_chain_before_ki() {
return false;
}
}
}
return true;
}

fn r_stem_noun_suffixes(&mut self) -> bool {
'lab0: {
let v_1 = self.word.limit - self.word.cursor;
'lab1: {
self.word.ket = self.word.cursor;
if !self.r_mark_l_ar() {
break 'lab1;
}
self.word.bra = self.word.cursor;
self.word.slice_from(&[]);
let v_2 = self.word.limit - self.word.cursor;
'lab2: {
if !self.r_stem_suffix_chain_before_ki() {
self.word.cursor = self.word.limit - v_2;
break 'lab2;
}
}
break 'lab0;
}
self.word.cursor = self.word.limit - v_1;
'lab3: {
self.word.ket = self.word.cursor;
if !self.r_mark_nc_a() {
break 'lab3;
}
self.word.bra = self.word.cursor;
self.word.slice_from(&[]);
let v_3 = self.word.limit - self.word.cursor;
'lab4: {
'lab5: {
let v_4 = self.word.limit - self.word.cursor;
'lab6: {
self.word.ket = self.word.cursor;
if !self.r_mark_l_ar_i() {
break 'lab6;
}
self.word.bra = self.word.cursor;
self.word.slice_from(&[]);
break 'lab5;
}
self.word.cursor = self.word.limit - v_4;
'lab7: {
self.word.ket = self.word.cursor;
'lab8: {
let v_5 = self.word.limit - self.word.cursor;
'lab9: {
if !self.r_mark_possessives() {
break 'lab9;
}
break 'lab8;
}
self.word.cursor = self.word.limit - v_5;
if !self.r_mark_s_u() {
break 'lab7;
}
}
self.word.bra = self.word.cursor;
self.word.slice_from(&[]);
let v_6 = self.word.limit - self.word.cursor;
'lab10: {
self.word.ket = self.word.cursor;
if !self.r_mark_l_ar() {
self.word.cursor = self.word.limit - v_6;
break 'lab10;
}
self.word.bra = self.word.cursor;
self.word.slice_from(&[]);
if !self.r_stem_suffix_chain_before_ki() {
self.word.cursor = self.word.limit - v_6;
break 'lab10;
}
}
break 'lab5;
}
self.word.cursor = self.word.limit - v_4;
self.word.ket = self.word.cursor;
if !self.r_mark_l_ar() {
self.word.cursor = self.word.limit - v_3;
break 'lab4;
}
self.word.bra = self.word.cursor;
self.word.slice_from(&[]);
if !self.r_stem_suffix_chain_before_ki() {
self.word.cursor = self.word.limit - v_3;
break 'lab4;
}
}
}
break 'lab0;
}
self.word.cursor = self.word.limit - v_1;
'lab11: {
self.word.ket = self.word.cursor;
'lab12: {
let v_7 = self.word.limit - self.word.cursor;
'lab13: {
if !self.r_mark_nd_a() {
break 'lab13;
}
break 'lab12;
}
self.word.cursor = self.word.limit - v_7;
if !self.r_mark_n_a() {
break 'lab11;
}
}
'lab14: {
let v_8 = self.word.limit - self.word.cursor;
'lab15: {
if !self.r_mark_l_ar_i() {
break 'lab15;
}
self.word.bra = self.word.cursor;
self.word.slice_from(&[]);
break 'lab14;
}
self.word.cursor = self.word.limit - v_8;
'lab16: {
if !self.r_mark_s_u() {
break 'lab16;
}
self.word.bra = self.word.cursor;
self.word.slice_from(&[]);
let v_9 = self.word.limit - self.word.cursor;
'lab17: {
self.word.ket = self.word.cursor;
if !self.r_mark_l_ar() {
self.word.cursor = self.word.limit - v_9;
break 'lab17;
}
self.word.bra = self.word.cursor;
self.word.slice_from(&[]);
if !self.r_stem_suffix_chain_before_ki() {
self.word.cursor = self.word.limit - v_9;
break 'lab17;
}
}
break 'lab14;
}
self.word.cursor = self.word.limit - v_8;
if !self.r_stem_suffix_chain_before_ki() {
break 'lab11;
}
}
break 'lab0;
}
self.word.cursor = self.word.limit - v_1;
'lab18: {
self.word.ket = self.word.cursor;
'lab19: {
let v_10 = self.word.limit - self.word.cursor;
'lab20: {
if !self.r_mark_nd_an() {
break 'lab20;
}
break 'lab19;
}
self.word.cursor = self.word.limit - v_10;
if !self.r_mark_n_u() {
break 'lab18;
}
}
'lab21: {
let v_11 = self.word.limit - self.word.cursor;
'lab22: {
if !self.r_mark_s_u() {
break 'lab22;
}
self.word.bra = self.word.cursor;
self.word.slice_from(&[]);
let v_12 = self.word.limit - self.word.cursor;
'lab23: {
self.word.ket = self.word.cursor;
if !self.r_mark_l_ar() {
self.word.cursor = self.word.limit - v_12;
break 'lab23;
}
self.word.bra = self.word.cursor;
self.word.slice_from(&[]);
if !self.r_stem_suffix_chain_before_ki() {
self.word.cursor = self.word.limit - v_12;
break 'lab23;
}
}
break 'lab21;
}
self.word.cursor = self.word.limit - v_11;
if !self.r_mark_l_ar_i() {
break 'lab18;
}
}
break 'lab0;
}
self.word.cursor = self.word.limit - v_1;
'lab24: {
self.word.ket = self.word.cursor;
if !self.r_mark_dan() {
break 'lab24;
}
self.word.bra = self.word.cursor;
self.word.slice_from(&[]);
let v_13 = self.word.limit - self.word.cursor;
'lab25: {
self.word.ket = self.word.cursor;
'lab26: {
let v_14 = self.word.limit - self.word.cursor;
'lab27: {
if !self.r_mark_possessives() {
break 'lab27;
}
self.word.bra = self.word.cursor;
self.word.slice_from(&[]);
let v_15 = self.word.limit - self.word.cursor;
'lab28: {
self.word.ket = self.word.cursor;
if !self.r_mark_l_ar() {
self.word.cursor = self.word.limit - v_15;
break 'lab28;
}
self.word.bra = self.word.cursor;
self.word.slice_from(&[]);
if !self.r_stem_suffix_chain_before_ki() {
self.word.cursor = self.word.limit - v_15;
break 'lab28;
}
}
break 'lab26;
}
self.word.cursor = self.word.limit - v_14;
'lab29: {
if !self.r_mark_l_ar() {
break 'lab29;
}
self.word.bra = self.word.cursor;
self.word.slice_from(&[]);
let v_16 = self.word.limit - self.word.cursor;
'lab30: {
if !self.r_stem_suffix_chain_before_ki() {
self.word.cursor = self.word.limit - v_16;
break 'lab30;
}
}
break 'lab26;
}
self.word.cursor = self.word.limit - v_14;
if !self.r_stem_suffix_chain_before_ki() {
self.word.cursor = self.word.limit - v_13;
break 'lab25;
}
}
}
break 'lab0;
}
self.word.cursor = self.word.limit - v_1;
'lab31: {
self.word.ket = self.word.cursor;
'lab32: {
let v_17 = self.word.limit - self.word.cursor;
'lab33: {
if !self.r_mark_n_un() {
break 'lab33;
}
break 'lab32;
}
self.word.cursor = self.word.limit - v_17;
if !self.r_mark_yl_a() {
break 'lab31;
}
}
self.word.bra = self.word.cursor;
self.word.slice_from(&[]);
let v_18 = self.word.limit - self.word.cursor;
'lab34: {
'lab35: {
let v_19 = self.word.limit - self.word.cursor;
'lab36: {
self.word.ket = self.word.cursor;
if !self.r_mark_l_ar() {
break 'lab36;
}
self.word.bra = self.word.cursor;
self.word.slice_from(&[]);
if !self.r_stem_suffix_chain_before_ki() {
break 'lab36;
}
break 'lab35;
}
self.word.cursor = self.word.limit - v_19;
'lab37: {
self.word.ket = self.word.cursor;
'lab38: {
let v_20 = self.word.limit - self.word.cursor;
'lab39: {
if !self.r_mark_possessives() {
break 'lab39;
}
break 'lab38;
}
self.word.cursor = self.word.limit - v_20;
if !self.r_mark_s_u() {
break 'lab37;
}
}
self.word.bra = self.word.cursor;
self.word.slice_from(&[]);
let v_21 = self.word.limit - self.word.cursor;
'lab40: {
self.word.ket = self.word.cursor;
if !self.r_mark_l_ar() {
self.word.cursor = self.word.limit - v_21;
break 'lab40;
}
self.word.bra = self.word.cursor;
self.word.slice_from(&[]);
if !self.r_stem_suffix_chain_before_ki() {
self.word.cursor = self.word.limit - v_21;
break 'lab40;
}
}
break 'lab35;
}
self.word.cursor = self.word.limit - v_19;
if !self.r_stem_suffix_chain_before_ki() {
self.word.cursor = self.word.limit - v_18;
break 'lab34;
}
}
}
break 'lab0;
}
self.word.cursor = self.word.limit - v_1;
'lab41: {
self.word.ket = self.word.cursor;
if !self.r_mark_l_ar_i() {
break 'lab41;
}
self.word.bra = self.word.cursor;
self.word.slice_from(&[]);
break 'lab0;
}
self.word.cursor = self.word.limit - v_1;
'lab42: {
if !self.r_stem_suffix_chain_before_ki() {
break 'lab42;
}
break 'lab0;
}
self.word.cursor = self.word.limit - v_1;
'lab43: {
self.word.ket = self.word.cursor;
'lab44: {
let v_22 = self.word.limit - self.word.cursor;
'lab45: {
if !self.r_mark_da() {
break 'lab45;
}
break 'lab44;
}
self.word.cursor = self.word.limit - v_22;
'lab46: {
if !self.r_mark_y_u() {
break 'lab46;
}
break 'lab44;
}
self.word.cursor = self.word.limit - v_22;
if !self.r_mark_y_a() {
break 'lab43;
}
}
self.word.bra = self.word.cursor;
self.word.slice_from(&[]);
let v_23 = self.word.limit - self.word.cursor;
'lab47: {
self.word.ket = self.word.cursor;
'lab48: {
let v_24 = self.word.limit - self.word.cursor;
'lab49: {
if !self.r_mark_possessives() {
break 'lab49;
}
self.word.bra = self.word.cursor;
self.word.slice_from(&[]);
let v_25 = self.word.limit - self.word.cursor;
'lab50: {
self.word.ket = self.word.cursor;
if !self.r_mark_l_ar() {
self.word.cursor = self.word.limit - v_25;
break 'lab50;
}
}
break 'lab48;
}
self.word.cursor = self.word.limit - v_24;
if !self.r_mark_l_ar() {
self.word.cursor = self.word.limit - v_23;
break 'lab47;
}
}
self.word.bra = self.word.cursor;
self.word.slice_from(&[]);
self.word.ket = self.word.cursor;
if !self.r_stem_suffix_chain_before_ki() {
self.word.cursor = self.word.limit - v_23;
break 'lab47;
}
}
break 'lab0;
}
self.word.cursor = self.word.limit - v_1;
self.word.ket = self.word.cursor;
'lab51: {
let v_26 = self.word.limit - self.word.cursor;
'lab52: {
if !self.r_mark_possessives() {
break 'lab52;
}
break 'lab51;
}
self.word.cursor = self.word.limit - v_26;
if !self.r_mark_s_u() {
return false;
}
}
self.word.bra = self.word.cursor;
self.word.slice_from(&[]);
let v_27 = self.word.limit - self.word.cursor;
'lab53: {
self.word.ket = self.word.cursor;
if !self.r_mark_l_ar() {
self.word.cursor = self.word.limit - v_27;
break 'lab53;
}
self.word.bra = self.word.cursor;
self.word.slice_from(&[]);
if !self.r_stem_suffix_chain_before_ki() {
self.word.cursor = self.word.limit - v_27;
break 'lab53;
}
}
}
return true;
}

fn r_post_process_last_consonants(&mut self) -> bool {
let mut among_var;
self.word.ket = self.word.cursor;
among_var = find_among_b(self, A_23);
if among_var == 0 {
return false;
}
self.word.bra = self.word.cursor;
match among_var {
1 => {
self.word.slice_from(units!("p"));
}
2 => {
self.word.slice_from(units!("ç"));
}
3 => {
self.word.slice_from(units!("t"));
}
4 => {
self.word.slice_from(units!("k"));
}
_ => {}
}
return true;
}

fn r_append_u_to_stems_ending_with_d_or_g(&mut self) -> bool {
self.word.ket = self.word.cursor;
self.word.bra = self.word.cursor;
'lab0: {
let v_1 = self.word.limit - self.word.cursor;
'lab1: {
if !self.word.eq_s_b(units!("d")) {
break 'lab1;
}
break 'lab0;
}
self.word.cursor = self.word.limit - v_1;
if !self.word.eq_s_b(units!("g")) {
return false;
}
}
'golab2: loop {
let v_2 = self.word.limit - self.word.cursor;
'lab3: {
if !self.word.in_grouping_b(G_VOWEL, 97, 305) {
break 'lab3;
}
self.word.cursor = self.word.limit - v_2;
break 'golab2;
}
self.word.cursor = self.word.limit - v_2;
if self.word.cursor <= self.word.limit_backward {
return false;
}
self.word.cursor -= 1;
}
'lab4: {
let v_3 = self.word.limit - self.word.cursor;
'lab5: {
'lab6: {
let v_4 = self.word.limit - self.word.cursor;
'lab7: {
if !self.word.eq_s_b(units!("a")) {
break 'lab7;
}
break 'lab6;
}
self.word.cursor = self.word.limit - v_4;
if !self.word.eq_s_b(units!("ı")) {
break 'lab5;
}
}
self.word.slice_from(units!("ı"));
break 'lab4;
}
self.word.cursor = self.word.limit - v_3;
'lab8: {
'lab9: {
let v_5 = self.word.limit - self.word.cursor;
'lab10: {
if !self.word.eq_s_b(units!("e")) {
break 'lab10;
}
break 'lab9;
}
self.word.cursor = self.word.limit - v_5;
if !self.word.eq_s_b(units!("i")) {
break 'lab8;
}
}
self.word.slice_from(units!("i"));
break 'lab4;
}
self.word.cursor = self.word.limit - v_3;
'lab11: {
'lab12: {
let v_6 = self.word.limit - self.word.cursor;
'lab13: {
if !self.word.eq_s_b(units!("o")) {
break 'lab13;
}
break 'lab12;
}
self.word.cursor = self.word.limit - v_6;
if !self.word.eq_s_b(units!("u")) {
break 'lab11;
}
}
self.word.slice_from(units!("u"));
break 'lab4;
}
self.word.cursor = self.word.limit - v_3;
'lab14: {
let v_7 = self.word.limit - self.word.cursor;
'lab15: {
if !self.word.eq_s_b(units!("ö")) {
break 'lab15;
}
break 'lab14;
}
self.word.cursor = self.word.limit - v_7;
if !self.word.eq_s_b(units!("ü")) {
return false;
}
}
self.word.slice_from(units!("ü"));
}
return true;
}

fn r_is_reserved_word(&mut self) -> bool {
if !self.word.eq_s_b(units!("ad")) {
return false;
}
let v_1 = self.word.limit - self.word.cursor;
'lab0: {
if !self.word.eq_s_b(units!("soy")) {
self.word.cursor = self.word.limit - v_1;
break 'lab0;
}
}
if self.word.cursor > self.word.limit_backward {
return false;
}
return true;
}

fn r_more_than_one_syllable_word(&mut self) -> bool {
let v_1 = self.word.cursor;
for _ in 0..2 {
'golab0: loop {
'lab1: {
if !self.word.in_grouping(G_VOWEL, 97, 305) {
break 'lab1;
}
break 'golab0;
}
if self.word.cursor >= self.word.limit {
return false;
}
self.word.cursor += 1;
}
}
self.word.cursor = v_1;
return true;
}

fn r_postlude(&mut self) -> bool {
self.word.limit_backward = self.word.cursor;
self.word.cursor = self.word.limit;
{
let v_1 = self.word.limit - self.word.cursor;
'lab0: {
if !self.r_is_reserved_word() {
break 'lab0;
}
return false;
}
self.word.cursor = self.word.limit - v_1;
}
let v_2 = self.word.limit - self.word.cursor;
self.r_append_u_to_stems_ending_with_d_or_g();
self.word.cursor = self.word.limit - v_2;
let v_3 = self.word.limit - self.word.cursor;
self.r_post_process_last_consonants();
self.word.cursor = self.word.limit - v_3;
self.word.cursor = self.word.limit_backward;
return true;
}

}

impl Program for Turkish {
fn word(&mut self) -> &mut Word {
&mut self.word
}

fn run(&mut self) -> bool {
if !self.r_more_than_one_syllable_word() {
return false;
}
self.word.limit_backward = self.word.cursor;
self.word.cursor = self.word.limit;
let v_1 = self.word.limit - self.word.cursor;
self.r_stem_nominal_verb_suffixes();
self.word.cursor = self.word.limit - v_1;
if !self.b_continue_stemming_noun_suffixes {
return false;
}
let v_2 = self.word.limit - self.word.cursor;
self.r_stem_noun_suffixes();
self.word.cursor = self.word.limit - v_2;
self.word.cursor = self.word.limit_backward;
if !self.r_postlude() {
return false;
}
return true;
}
}
