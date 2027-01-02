//! Made by tools/guideme/search/endings.py from GreekStemmer.java of Lucene 10.3.2. Never change it by hand.

use super::*;
const EXC4: &[&[u16]] = &[units!("θ"), units!("δ"), units!("ελ"), units!("γαλ"), units!("ν"), units!("π"), units!("ιδ"), units!("παρ")];
const EXC6: &[&[u16]] = &[units!("αλ"), units!("αδ"), units!("ενδ"), units!("αμαν"), units!("αμμοχαλ"), units!("ηθ"), units!("ανηθ"), units!("αντιδ"), units!("φυσ"), units!("βρωμ"), units!("γερ"), units!("εξωδ"), units!("καλπ"), units!("καλλιν"), units!("καταδ"), units!("μουλ"), units!("μπαν"), units!("μπαγιατ"), units!("μπολ"), units!("μποσ"), units!("νιτ"), units!("ξικ"), units!("συνομηλ"), units!("πετσ"), units!("πιτσ"), units!("πικαντ"), units!("πλιατσ"), units!("ποστελν"), units!("πρωτοδ"), units!("σερτ"), units!("συναδ"), units!("τσαμ"), units!("υποδ"), units!("φιλον"), units!("φυλοδ"), units!("χασ")];
const EXC7: &[&[u16]] = &[units!("αναπ"), units!("αποθ"), units!("αποκ"), units!("αποστ"), units!("βουβ"), units!("ξεθ"), units!("ουλ"), units!("πεθ"), units!("πικρ"), units!("ποτ"), units!("σιχ"), units!("χ")];
const EXC8A: &[&[u16]] = &[units!("τρ"), units!("τσ")];
const EXC8B: &[&[u16]] = &[units!("βετερ"), units!("βουλκ"), units!("βραχμ"), units!("γ"), units!("δραδουμ"), units!("θ"), units!("καλπουζ"), units!("καστελ"), units!("κορμορ"), units!("λαοπλ"), units!("μωαμεθ"), units!("μ"), units!("μουσουλμ"), units!("ν"), units!("ουλ"), units!("π"), units!("πελεκ"), units!("πλ"), units!("πολισ"), units!("πορτολ"), units!("σαρακατσ"), units!("σουλτ"), units!("τσαρλατ"), units!("ορφ"), units!("τσιγγ"), units!("τσοπ"), units!("φωτοστεφ"), units!("χ"), units!("ψυχοπλ"), units!("αγ"), units!("ορφ"), units!("γαλ"), units!("γερ"), units!("δεκ"), units!("διπλ"), units!("αμερικαν"), units!("ουρ"), units!("πιθ"), units!("πουριτ"), units!("σ"), units!("ζωντ"), units!("ικ"), units!("καστ"), units!("κοπ"), units!("λιχ"), units!("λουθηρ"), units!("μαιντ"), units!("μελ"), units!("σιγ"), units!("σπ"), units!("στεγ"), units!("τραγ"), units!("τσαγ"), units!("φ"), units!("ερ"), units!("αδαπ"), units!("αθιγγ"), units!("αμηχ"), units!("ανικ"), units!("ανοργ"), units!("απηγ"), units!("απιθ"), units!("ατσιγγ"), units!("βασ"), units!("βασκ"), units!("βαθυγαλ"), units!("βιομηχ"), units!("βραχυκ"), units!("διατ"), units!("διαφ"), units!("ενοργ"), units!("θυσ"), units!("καπνοβιομηχ"), units!("καταγαλ"), units!("κλιβ"), units!("κοιλαρφ"), units!("λιβ"), units!("μεγλοβιομηχ"), units!("μικροβιομηχ"), units!("νταβ"), units!("ξηροκλιβ"), units!("ολιγοδαμ"), units!("ολογαλ"), units!("πενταρφ"), units!("περηφ"), units!("περιτρ"), units!("πλατ"), units!("πολυδαπ"), units!("πολυμηχ"), units!("στεφ"), units!("ταβ"), units!("τετ"), units!("υπερηφ"), units!("υποκοπ"), units!("χαμηλοδαπ"), units!("ψηλοταβ")];
const EXC9: &[&[u16]] = &[units!("αβαρ"), units!("βεν"), units!("εναρ"), units!("αβρ"), units!("αδ"), units!("αθ"), units!("αν"), units!("απλ"), units!("βαρον"), units!("ντρ"), units!("σκ"), units!("κοπ"), units!("μπορ"), units!("νιφ"), units!("παγ"), units!("παρακαλ"), units!("σερπ"), units!("σκελ"), units!("συρφ"), units!("τοκ"), units!("υ"), units!("δ"), units!("εμ"), units!("θαρρ"), units!("θ")];
const EXC12A: &[&[u16]] = &[units!("π"), units!("απ"), units!("συμπ"), units!("ασυμπ"), units!("ακαταπ"), units!("αμεταμφ")];
const EXC12B: &[&[u16]] = &[units!("αλ"), units!("αρ"), units!("εκτελ"), units!("ζ"), units!("μ"), units!("ξ"), units!("παρακαλ"), units!("αρ"), units!("προ"), units!("νισ")];
const EXC13: &[&[u16]] = &[units!("διαθ"), units!("θ"), units!("παρακαταθ"), units!("προσθ"), units!("συνθ")];
const EXC14: &[&[u16]] = &[units!("φαρμακ"), units!("χαδ"), units!("αγκ"), units!("αναρρ"), units!("βρομ"), units!("εκλιπ"), units!("λαμπιδ"), units!("λεχ"), units!("μ"), units!("πατ"), units!("ρ"), units!("λ"), units!("μεδ"), units!("μεσαζ"), units!("υποτειν"), units!("αμ"), units!("αιθ"), units!("ανηκ"), units!("δεσποζ"), units!("ενδιαφερ"), units!("δε"), units!("δευτερευ"), units!("καθαρευ"), units!("πλε"), units!("τσα")];
const EXC15A: &[&[u16]] = &[units!("αβαστ"), units!("πολυφ"), units!("αδηφ"), units!("παμφ"), units!("ρ"), units!("ασπ"), units!("αφ"), units!("αμαλ"), units!("αμαλλι"), units!("ανυστ"), units!("απερ"), units!("ασπαρ"), units!("αχαρ"), units!("δερβεν"), units!("δροσοπ"), units!("ξεφ"), units!("νεοπ"), units!("νομοτ"), units!("ολοπ"), units!("ομοτ"), units!("προστ"), units!("προσωποπ"), units!("συμπ"), units!("συντ"), units!("τ"), units!("υποτ"), units!("χαρ"), units!("αειπ"), units!("αιμοστ"), units!("ανυπ"), units!("αποτ"), units!("αρτιπ"), units!("διατ"), units!("εν"), units!("επιτ"), units!("κροκαλοπ"), units!("σιδηροπ"), units!("λ"), units!("ναυ"), units!("ουλαμ"), units!("ουρ"), units!("π"), units!("τρ"), units!("μ")];
const EXC15B: &[&[u16]] = &[units!("ψοφ"), units!("ναυλοχ")];
const EXC16: &[&[u16]] = &[units!("ν"), units!("χερσον"), units!("δωδεκαν"), units!("ερημον"), units!("μεγαλον"), units!("επταν")];
const EXC17: &[&[u16]] = &[units!("ασβ"), units!("σβ"), units!("αχρ"), units!("χρ"), units!("απλ"), units!("αειμν"), units!("δυσχρ"), units!("ευχρ"), units!("κοινοχρ"), units!("παλιμψ")];
const EXC18: &[&[u16]] = &[units!("ν"), units!("ρ"), units!("σπι"), units!("στραβομουτσ"), units!("κακομουτσ"), units!("εξων")];
const EXC19: &[&[u16]] = &[units!("παρασουσ"), units!("φ"), units!("χ"), units!("ωριοπλ"), units!("αζ"), units!("αλλοσουσ"), units!("ασουσ")];
pub fn stem(s: &mut Text, mut len: i32) -> i32 {
if len < 4 {
return len;
}
let mut orig_len: i32 = len;
len = rule0(s, len);
len = rule1(s, len);
len = rule2(s, len);
len = rule3(s, len);
len = rule4(s, len);
len = rule5(s, len);
len = rule6(s, len);
len = rule7(s, len);
len = rule8(s, len);
len = rule9(s, len);
len = rule10(s, len);
len = rule11(s, len);
len = rule12(s, len);
len = rule13(s, len);
len = rule14(s, len);
len = rule15(s, len);
len = rule16(s, len);
len = rule17(s, len);
len = rule18(s, len);
len = rule19(s, len);
len = rule20(s, len);
if len == orig_len {
len = rule21(s, len);
}
return rule22(s, len);
}
fn rule0(s: &mut Text, mut len: i32) -> i32 {
if len > 9 && (ends_with(s, len, units!("καθεστωτοσ")) || ends_with(s, len, units!("καθεστωτων"))) {
return len - 4;
}
if len > 8 && (ends_with(s, len, units!("γεγονοτοσ")) || ends_with(s, len, units!("γεγονοτων"))) {
return len - 4;
}
if len > 8 && ends_with(s, len, units!("καθεστωτα")) {
return len - 3;
}
if len > 7 && (ends_with(s, len, units!("τατογιου")) || ends_with(s, len, units!("τατογιων"))) {
return len - 4;
}
if len > 7 && ends_with(s, len, units!("γεγονοτα")) {
return len - 3;
}
if len > 7 && ends_with(s, len, units!("καθεστωσ")) {
return len - 2;
}
if len > 6 && (ends_with(s, len, units!("σκαγιου"))) || ends_with(s, len, units!("σκαγιων")) || ends_with(s, len, units!("ολογιου")) || ends_with(s, len, units!("ολογιων")) || ends_with(s, len, units!("κρεατοσ")) || ends_with(s, len, units!("κρεατων")) || ends_with(s, len, units!("περατοσ")) || ends_with(s, len, units!("περατων")) || ends_with(s, len, units!("τερατοσ")) || ends_with(s, len, units!("τερατων")) {
return len - 4;
}
if len > 6 && ends_with(s, len, units!("τατογια")) {
return len - 3;
}
if len > 6 && ends_with(s, len, units!("γεγονοσ")) {
return len - 2;
}
if len > 5 && (ends_with(s, len, units!("φαγιου")) || ends_with(s, len, units!("φαγιων")) || ends_with(s, len, units!("σογιου")) || ends_with(s, len, units!("σογιων"))) {
return len - 4;
}
if len > 5 && (ends_with(s, len, units!("σκαγια")) || ends_with(s, len, units!("ολογια")) || ends_with(s, len, units!("κρεατα")) || ends_with(s, len, units!("περατα")) || ends_with(s, len, units!("τερατα"))) {
return len - 3;
}
if len > 4 && (ends_with(s, len, units!("φαγια")) || ends_with(s, len, units!("σογια")) || ends_with(s, len, units!("φωτοσ")) || ends_with(s, len, units!("φωτων"))) {
return len - 3;
}
if len > 4 && (ends_with(s, len, units!("κρεασ")) || ends_with(s, len, units!("περασ")) || ends_with(s, len, units!("τερασ"))) {
return len - 2;
}
if len > 3 && ends_with(s, len, units!("φωτα")) {
return len - 2;
}
if len > 2 && ends_with(s, len, units!("φωσ")) {
return len - 1;
}
return len;
}
fn rule1(s: &mut Text, mut len: i32) -> i32 {
if len > 4 && (ends_with(s, len, units!("αδεσ")) || ends_with(s, len, units!("αδων"))) {
len -= 4;
if !(ends_with(s, len, units!("οκ")) || ends_with(s, len, units!("μαμ")) || ends_with(s, len, units!("μαν")) || ends_with(s, len, units!("μπαμπ")) || ends_with(s, len, units!("πατερ")) || ends_with(s, len, units!("γιαγι")) || ends_with(s, len, units!("νταντ")) || ends_with(s, len, units!("κυρ")) || ends_with(s, len, units!("θει")) || ends_with(s, len, units!("πεθερ"))) {
len += 2;
}
}
return len;
}
fn rule2(s: &mut Text, mut len: i32) -> i32 {
if len > 4 && (ends_with(s, len, units!("εδεσ")) || ends_with(s, len, units!("εδων"))) {
len -= 4;
if ends_with(s, len, units!("οπ")) || ends_with(s, len, units!("ιπ")) || ends_with(s, len, units!("εμπ")) || ends_with(s, len, units!("υπ")) || ends_with(s, len, units!("γηπ")) || ends_with(s, len, units!("δαπ")) || ends_with(s, len, units!("κρασπ")) || ends_with(s, len, units!("μιλ")) {
len += 2;
}
}
return len;
}
fn rule3(s: &mut Text, mut len: i32) -> i32 {
if len > 5 && (ends_with(s, len, units!("ουδεσ")) || ends_with(s, len, units!("ουδων"))) {
len -= 5;
if ends_with(s, len, units!("αρκ")) || ends_with(s, len, units!("καλιακ")) || ends_with(s, len, units!("πεταλ")) || ends_with(s, len, units!("λιχ")) || ends_with(s, len, units!("πλεξ")) || ends_with(s, len, units!("σκ")) || ends_with(s, len, units!("σ")) || ends_with(s, len, units!("φλ")) || ends_with(s, len, units!("φρ")) || ends_with(s, len, units!("βελ")) || ends_with(s, len, units!("λουλ")) || ends_with(s, len, units!("χν")) || ends_with(s, len, units!("σπ")) || ends_with(s, len, units!("τραγ")) || ends_with(s, len, units!("φε")) {
len += 3;
}
}
return len;
}
fn rule4(s: &mut Text, mut len: i32) -> i32 {
if len > 3 && (ends_with(s, len, units!("εωσ")) || ends_with(s, len, units!("εων"))) {
len -= 3;
if contains(EXC4, s, len) {
len += 1;
}
}
return len;
}
fn rule5(s: &mut Text, mut len: i32) -> i32 {
if len > 2 && ends_with(s, len, units!("ια")) {
len -= 2;
if ends_with_vowel(s, len) {
len += 1;
}
} else {
if len > 3 && (ends_with(s, len, units!("ιου")) || ends_with(s, len, units!("ιων"))) {
len -= 3;
if ends_with_vowel(s, len) {
len += 1;
}
}
}
return len;
}
fn rule6(s: &mut Text, mut len: i32) -> i32 {
let mut removed: bool = false;
if len > 3 && (ends_with(s, len, units!("ικα")) || ends_with(s, len, units!("ικο"))) {
len -= 3;
removed = true;
} else {
if len > 4 && (ends_with(s, len, units!("ικου")) || ends_with(s, len, units!("ικων"))) {
len -= 4;
removed = true;
}
}
if removed {
if ends_with_vowel(s, len) || contains(EXC6, s, len) {
len += 2;
}
}
return len;
}
fn rule7(s: &mut Text, mut len: i32) -> i32 {
if len == 5 && ends_with(s, len, units!("αγαμε")) {
return len - 1;
}
if len > 7 && ends_with(s, len, units!("ηθηκαμε")) {
len -= 7;
} else {
if len > 6 && ends_with(s, len, units!("ουσαμε")) {
len -= 6;
} else {
if len > 5 && (ends_with(s, len, units!("αγαμε")) || ends_with(s, len, units!("ησαμε")) || ends_with(s, len, units!("ηκαμε"))) {
len -= 5;
}
}
}
if len > 3 && ends_with(s, len, units!("αμε")) {
len -= 3;
if contains(EXC7, s, len) {
len += 2;
}
}
return len;
}
fn rule8(s: &mut Text, mut len: i32) -> i32 {
let mut removed: bool = false;
if len > 8 && ends_with(s, len, units!("ιουντανε")) {
len -= 8;
removed = true;
} else {
if len > 7 && ends_with(s, len, units!("ιοντανε")) || ends_with(s, len, units!("ουντανε")) || ends_with(s, len, units!("ηθηκανε")) {
len -= 7;
removed = true;
} else {
if len > 6 && ends_with(s, len, units!("ιοτανε")) || ends_with(s, len, units!("οντανε")) || ends_with(s, len, units!("ουσανε")) {
len -= 6;
removed = true;
} else {
if len > 5 && ends_with(s, len, units!("αγανε")) || ends_with(s, len, units!("ησανε")) || ends_with(s, len, units!("οτανε")) || ends_with(s, len, units!("ηκανε")) {
len -= 5;
removed = true;
}
}
}
}
if removed && contains(EXC8A, s, len) {
len += 4;
s[len - 4] = 0x03B1;
s[len - 3] = 0x03B3;
s[len - 2] = 0x03B1;
s[len - 1] = 0x03BD;
}
if len > 3 && ends_with(s, len, units!("ανε")) {
len -= 3;
if ends_with_vowel_no_y(s, len) || contains(EXC8B, s, len) {
len += 2;
}
}
return len;
}
fn rule9(s: &mut Text, mut len: i32) -> i32 {
if len > 5 && ends_with(s, len, units!("ησετε")) {
len -= 5;
}
if len > 3 && ends_with(s, len, units!("ετε")) {
len -= 3;
if contains(EXC9, s, len) || ends_with_vowel_no_y(s, len) || ends_with(s, len, units!("οδ")) || ends_with(s, len, units!("αιρ")) || ends_with(s, len, units!("φορ")) || ends_with(s, len, units!("ταθ")) || ends_with(s, len, units!("διαθ")) || ends_with(s, len, units!("σχ")) || ends_with(s, len, units!("ενδ")) || ends_with(s, len, units!("ευρ")) || ends_with(s, len, units!("τιθ")) || ends_with(s, len, units!("υπερθ")) || ends_with(s, len, units!("ραθ")) || ends_with(s, len, units!("ενθ")) || ends_with(s, len, units!("ροθ")) || ends_with(s, len, units!("σθ")) || ends_with(s, len, units!("πυρ")) || ends_with(s, len, units!("αιν")) || ends_with(s, len, units!("συνδ")) || ends_with(s, len, units!("συν")) || ends_with(s, len, units!("συνθ")) || ends_with(s, len, units!("χωρ")) || ends_with(s, len, units!("πον")) || ends_with(s, len, units!("βρ")) || ends_with(s, len, units!("καθ")) || ends_with(s, len, units!("ευθ")) || ends_with(s, len, units!("εκθ")) || ends_with(s, len, units!("νετ")) || ends_with(s, len, units!("ρον")) || ends_with(s, len, units!("αρκ")) || ends_with(s, len, units!("βαρ")) || ends_with(s, len, units!("βολ")) || ends_with(s, len, units!("ωφελ")) {
len += 2;
}
}
return len;
}
fn rule10(s: &mut Text, mut len: i32) -> i32 {
if len > 5 && (ends_with(s, len, units!("οντασ")) || ends_with(s, len, units!("ωντασ"))) {
len -= 5;
if len == 3 && ends_with(s, len, units!("αρχ")) {
len += 3;
s[len - 3] = 0x03BF;
}
if ends_with(s, len, units!("κρε")) {
len += 3;
s[len - 3] = 0x03C9;
}
}
return len;
}
fn rule11(s: &mut Text, mut len: i32) -> i32 {
if len > 6 && ends_with(s, len, units!("ομαστε")) {
len -= 6;
if len == 2 && ends_with(s, len, units!("ον")) {
len += 5;
}
} else {
if len > 7 && ends_with(s, len, units!("ιομαστε")) {
len -= 7;
if len == 2 && ends_with(s, len, units!("ον")) {
len += 5;
s[len - 5] = 0x03BF;
s[len - 4] = 0x03BC;
s[len - 3] = 0x03B1;
s[len - 2] = 0x03C3;
s[len - 1] = 0x03C4;
}
}
}
return len;
}
fn rule12(s: &mut Text, mut len: i32) -> i32 {
if len > 5 && ends_with(s, len, units!("ιεστε")) {
len -= 5;
if contains(EXC12A, s, len) {
len += 4;
}
}
if len > 4 && ends_with(s, len, units!("εστε")) {
len -= 4;
if contains(EXC12B, s, len) {
len += 3;
}
}
return len;
}
fn rule13(s: &mut Text, mut len: i32) -> i32 {
if len > 6 && ends_with(s, len, units!("ηθηκεσ")) {
len -= 6;
} else {
if len > 5 && (ends_with(s, len, units!("ηθηκα")) || ends_with(s, len, units!("ηθηκε"))) {
len -= 5;
}
}
let mut removed: bool = false;
if len > 4 && ends_with(s, len, units!("ηκεσ")) {
len -= 4;
removed = true;
} else {
if len > 3 && (ends_with(s, len, units!("ηκα")) || ends_with(s, len, units!("ηκε"))) {
len -= 3;
removed = true;
}
}
if removed && (contains(EXC13, s, len) || ends_with(s, len, units!("σκωλ")) || ends_with(s, len, units!("σκουλ")) || ends_with(s, len, units!("ναρθ")) || ends_with(s, len, units!("σφ")) || ends_with(s, len, units!("οθ")) || ends_with(s, len, units!("πιθ"))) {
len += 2;
}
return len;
}
fn rule14(s: &mut Text, mut len: i32) -> i32 {
let mut removed: bool = false;
if len > 5 && ends_with(s, len, units!("ουσεσ")) {
len -= 5;
removed = true;
} else {
if len > 4 && (ends_with(s, len, units!("ουσα")) || ends_with(s, len, units!("ουσε"))) {
len -= 4;
removed = true;
}
}
if removed && (contains(EXC14, s, len) || ends_with_vowel(s, len) || ends_with(s, len, units!("ποδαρ")) || ends_with(s, len, units!("βλεπ")) || ends_with(s, len, units!("πανταχ")) || ends_with(s, len, units!("φρυδ")) || ends_with(s, len, units!("μαντιλ")) || ends_with(s, len, units!("μαλλ")) || ends_with(s, len, units!("κυματ")) || ends_with(s, len, units!("λαχ")) || ends_with(s, len, units!("ληγ")) || ends_with(s, len, units!("φαγ")) || ends_with(s, len, units!("ομ")) || ends_with(s, len, units!("πρωτ"))) {
len += 3;
}
return len;
}
fn rule15(s: &mut Text, mut len: i32) -> i32 {
let mut removed: bool = false;
if len > 4 && ends_with(s, len, units!("αγεσ")) {
len -= 4;
removed = true;
} else {
if len > 3 && (ends_with(s, len, units!("αγα")) || ends_with(s, len, units!("αγε"))) {
len -= 3;
removed = true;
}
}
if removed {
let mut cond1: bool = contains(EXC15A, s, len) || ends_with(s, len, units!("οφ")) || ends_with(s, len, units!("πελ")) || ends_with(s, len, units!("χορτ")) || ends_with(s, len, units!("λλ")) || ends_with(s, len, units!("σφ")) || ends_with(s, len, units!("ρπ")) || ends_with(s, len, units!("φρ")) || ends_with(s, len, units!("πρ")) || ends_with(s, len, units!("λοχ")) || ends_with(s, len, units!("σμην"));
let mut cond2: bool = contains(EXC15B, s, len) || ends_with(s, len, units!("κολλ"));
if cond1 && !cond2 {
len += 2;
}
}
return len;
}
fn rule16(s: &mut Text, mut len: i32) -> i32 {
let mut removed: bool = false;
if len > 4 && ends_with(s, len, units!("ησου")) {
len -= 4;
removed = true;
} else {
if len > 3 && (ends_with(s, len, units!("ησε")) || ends_with(s, len, units!("ησα"))) {
len -= 3;
removed = true;
}
}
if removed && contains(EXC16, s, len) {
len += 2;
}
return len;
}
fn rule17(s: &mut Text, mut len: i32) -> i32 {
if len > 4 && ends_with(s, len, units!("ηστε")) {
len -= 4;
if contains(EXC17, s, len) {
len += 3;
}
}
return len;
}
fn rule18(s: &mut Text, mut len: i32) -> i32 {
let mut removed: bool = false;
if len > 6 && (ends_with(s, len, units!("ησουνε")) || ends_with(s, len, units!("ηθουνε"))) {
len -= 6;
removed = true;
} else {
if len > 4 && ends_with(s, len, units!("ουνε")) {
len -= 4;
removed = true;
}
}
if removed && contains(EXC18, s, len) {
len += 3;
s[len - 3] = 0x03BF;
s[len - 2] = 0x03C5;
s[len - 1] = 0x03BD;
}
return len;
}
fn rule19(s: &mut Text, mut len: i32) -> i32 {
let mut removed: bool = false;
if len > 6 && (ends_with(s, len, units!("ησουμε")) || ends_with(s, len, units!("ηθουμε"))) {
len -= 6;
removed = true;
} else {
if len > 4 && ends_with(s, len, units!("ουμε")) {
len -= 4;
removed = true;
}
}
if removed && contains(EXC19, s, len) {
len += 3;
s[len - 3] = 0x03BF;
s[len - 2] = 0x03C5;
s[len - 1] = 0x03BC;
}
return len;
}
fn rule20(s: &mut Text, mut len: i32) -> i32 {
if len > 5 && (ends_with(s, len, units!("ματων")) || ends_with(s, len, units!("ματοσ"))) {
len -= 3;
} else {
if len > 4 && ends_with(s, len, units!("ματα")) {
len -= 2;
}
}
return len;
}
fn rule21(s: &mut Text, mut len: i32) -> i32 {
if len > 9 && ends_with(s, len, units!("ιοντουσαν")) {
return len - 9;
}
if len > 8 && (ends_with(s, len, units!("ιομασταν")) || ends_with(s, len, units!("ιοσασταν")) || ends_with(s, len, units!("ιουμαστε")) || ends_with(s, len, units!("οντουσαν"))) {
return len - 8;
}
if len > 7 && (ends_with(s, len, units!("ιεμαστε")) || ends_with(s, len, units!("ιεσαστε")) || ends_with(s, len, units!("ιομουνα")) || ends_with(s, len, units!("ιοσαστε")) || ends_with(s, len, units!("ιοσουνα")) || ends_with(s, len, units!("ιουνται")) || ends_with(s, len, units!("ιουνταν")) || ends_with(s, len, units!("ηθηκατε")) || ends_with(s, len, units!("ομασταν")) || ends_with(s, len, units!("οσασταν")) || ends_with(s, len, units!("ουμαστε"))) {
return len - 7;
}
if len > 6 && (ends_with(s, len, units!("ιομουν")) || ends_with(s, len, units!("ιονταν")) || ends_with(s, len, units!("ιοσουν")) || ends_with(s, len, units!("ηθειτε")) || ends_with(s, len, units!("ηθηκαν")) || ends_with(s, len, units!("ομουνα")) || ends_with(s, len, units!("οσαστε")) || ends_with(s, len, units!("οσουνα")) || ends_with(s, len, units!("ουνται")) || ends_with(s, len, units!("ουνταν")) || ends_with(s, len, units!("ουσατε"))) {
return len - 6;
}
if len > 5 && (ends_with(s, len, units!("αγατε")) || ends_with(s, len, units!("ιεμαι")) || ends_with(s, len, units!("ιεται")) || ends_with(s, len, units!("ιεσαι")) || ends_with(s, len, units!("ιοταν")) || ends_with(s, len, units!("ιουμα")) || ends_with(s, len, units!("ηθεισ")) || ends_with(s, len, units!("ηθουν")) || ends_with(s, len, units!("ηκατε")) || ends_with(s, len, units!("ησατε")) || ends_with(s, len, units!("ησουν")) || ends_with(s, len, units!("ομουν")) || ends_with(s, len, units!("ονται")) || ends_with(s, len, units!("ονταν")) || ends_with(s, len, units!("οσουν")) || ends_with(s, len, units!("ουμαι")) || ends_with(s, len, units!("ουσαν"))) {
return len - 5;
}
if len > 4 && (ends_with(s, len, units!("αγαν")) || ends_with(s, len, units!("αμαι")) || ends_with(s, len, units!("ασαι")) || ends_with(s, len, units!("αται")) || ends_with(s, len, units!("ειτε")) || ends_with(s, len, units!("εσαι")) || ends_with(s, len, units!("εται")) || ends_with(s, len, units!("ηδεσ")) || ends_with(s, len, units!("ηδων")) || ends_with(s, len, units!("ηθει")) || ends_with(s, len, units!("ηκαν")) || ends_with(s, len, units!("ησαν")) || ends_with(s, len, units!("ησει")) || ends_with(s, len, units!("ησεσ")) || ends_with(s, len, units!("ομαι")) || ends_with(s, len, units!("οταν"))) {
return len - 4;
}
if len > 3 && (ends_with(s, len, units!("αει")) || ends_with(s, len, units!("εισ")) || ends_with(s, len, units!("ηθω")) || ends_with(s, len, units!("ησω")) || ends_with(s, len, units!("ουν")) || ends_with(s, len, units!("ουσ"))) {
return len - 3;
}
if len > 2 && (ends_with(s, len, units!("αν")) || ends_with(s, len, units!("ασ")) || ends_with(s, len, units!("αω")) || ends_with(s, len, units!("ει")) || ends_with(s, len, units!("εσ")) || ends_with(s, len, units!("ησ")) || ends_with(s, len, units!("οι")) || ends_with(s, len, units!("οσ")) || ends_with(s, len, units!("ου")) || ends_with(s, len, units!("υσ")) || ends_with(s, len, units!("ων"))) {
return len - 2;
}
if len > 1 && ends_with_vowel(s, len) {
return len - 1;
}
return len;
}
fn rule22(s: &mut Text, mut len: i32) -> i32 {
if ends_with(s, len, units!("εστερ")) || ends_with(s, len, units!("εστατ")) {
return len - 5;
}
if ends_with(s, len, units!("οτερ")) || ends_with(s, len, units!("οτατ")) || ends_with(s, len, units!("υτερ")) || ends_with(s, len, units!("υτατ")) || ends_with(s, len, units!("ωτερ")) || ends_with(s, len, units!("ωτατ")) {
return len - 4;
}
return len;
}
fn ends_with_vowel(s: &mut Text, mut len: i32) -> bool {
if len == 0 {
return false;
}
match s[len - 1] {
0x03B1 | 0x03B5 | 0x03B7 | 0x03B9 | 0x03BF | 0x03C5 | 0x03C9 => {
return true;
}
_ => {
return false;
}
}
}
fn ends_with_vowel_no_y(s: &mut Text, mut len: i32) -> bool {
if len == 0 {
return false;
}
match s[len - 1] {
0x03B1 | 0x03B5 | 0x03B7 | 0x03B9 | 0x03BF | 0x03C9 => {
return true;
}
_ => {
return false;
}
}
}
