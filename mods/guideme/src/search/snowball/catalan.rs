//! Made by tools/guideme/search/snowball.py from CatalanStemmer.java of Lucene 10.3.2. Never change it by hand.
use super::{Among, Program, Word, find_among, find_among_b};

#[derive(Default)]
pub struct Catalan {
word: Word,
i_p2: i32,
i_p1: i32,
}

const A_0: &[Among<Catalan>] = &[
Among(units!(""), -1, 7, None),
Among(units!("·"), 0, 6, None),
Among(units!("à"), 0, 1, None),
Among(units!("á"), 0, 1, None),
Among(units!("è"), 0, 2, None),
Among(units!("é"), 0, 2, None),
Among(units!("ì"), 0, 3, None),
Among(units!("í"), 0, 3, None),
Among(units!("ï"), 0, 3, None),
Among(units!("ò"), 0, 4, None),
Among(units!("ó"), 0, 4, None),
Among(units!("ú"), 0, 5, None),
Among(units!("ü"), 0, 5, None),
];
const A_1: &[Among<Catalan>] = &[
Among(units!("la"), -1, 1, None),
Among(units!("-la"), 0, 1, None),
Among(units!("sela"), 0, 1, None),
Among(units!("le"), -1, 1, None),
Among(units!("me"), -1, 1, None),
Among(units!("-me"), 4, 1, None),
Among(units!("se"), -1, 1, None),
Among(units!("-te"), -1, 1, None),
Among(units!("hi"), -1, 1, None),
Among(units!("'hi"), 8, 1, None),
Among(units!("li"), -1, 1, None),
Among(units!("-li"), 10, 1, None),
Among(units!("'l"), -1, 1, None),
Among(units!("'m"), -1, 1, None),
Among(units!("-m"), -1, 1, None),
Among(units!("'n"), -1, 1, None),
Among(units!("-n"), -1, 1, None),
Among(units!("ho"), -1, 1, None),
Among(units!("'ho"), 17, 1, None),
Among(units!("lo"), -1, 1, None),
Among(units!("selo"), 19, 1, None),
Among(units!("'s"), -1, 1, None),
Among(units!("las"), -1, 1, None),
Among(units!("selas"), 22, 1, None),
Among(units!("les"), -1, 1, None),
Among(units!("-les"), 24, 1, None),
Among(units!("'ls"), -1, 1, None),
Among(units!("-ls"), -1, 1, None),
Among(units!("'ns"), -1, 1, None),
Among(units!("-ns"), -1, 1, None),
Among(units!("ens"), -1, 1, None),
Among(units!("los"), -1, 1, None),
Among(units!("selos"), 31, 1, None),
Among(units!("nos"), -1, 1, None),
Among(units!("-nos"), 33, 1, None),
Among(units!("vos"), -1, 1, None),
Among(units!("us"), -1, 1, None),
Among(units!("-us"), 36, 1, None),
Among(units!("'t"), -1, 1, None),
];
const A_2: &[Among<Catalan>] = &[
Among(units!("ica"), -1, 4, None),
Among(units!("lógica"), 0, 3, None),
Among(units!("enca"), -1, 1, None),
Among(units!("ada"), -1, 2, None),
Among(units!("ancia"), -1, 1, None),
Among(units!("encia"), -1, 1, None),
Among(units!("ència"), -1, 1, None),
Among(units!("ícia"), -1, 1, None),
Among(units!("logia"), -1, 3, None),
Among(units!("inia"), -1, 1, None),
Among(units!("íinia"), 9, 1, None),
Among(units!("eria"), -1, 1, None),
Among(units!("ària"), -1, 1, None),
Among(units!("atòria"), -1, 1, None),
Among(units!("alla"), -1, 1, None),
Among(units!("ella"), -1, 1, None),
Among(units!("ívola"), -1, 1, None),
Among(units!("ima"), -1, 1, None),
Among(units!("íssima"), 17, 1, None),
Among(units!("quíssima"), 18, 5, None),
Among(units!("ana"), -1, 1, None),
Among(units!("ina"), -1, 1, None),
Among(units!("era"), -1, 1, None),
Among(units!("sfera"), 22, 1, None),
Among(units!("ora"), -1, 1, None),
Among(units!("dora"), 24, 1, None),
Among(units!("adora"), 25, 1, None),
Among(units!("adura"), -1, 1, None),
Among(units!("esa"), -1, 1, None),
Among(units!("osa"), -1, 1, None),
Among(units!("assa"), -1, 1, None),
Among(units!("essa"), -1, 1, None),
Among(units!("issa"), -1, 1, None),
Among(units!("eta"), -1, 1, None),
Among(units!("ita"), -1, 1, None),
Among(units!("ota"), -1, 1, None),
Among(units!("ista"), -1, 1, None),
Among(units!("ialista"), 36, 1, None),
Among(units!("ionista"), 36, 1, None),
Among(units!("iva"), -1, 1, None),
Among(units!("ativa"), 39, 1, None),
Among(units!("nça"), -1, 1, None),
Among(units!("logía"), -1, 3, None),
Among(units!("ic"), -1, 4, None),
Among(units!("ístic"), 43, 1, None),
Among(units!("enc"), -1, 1, None),
Among(units!("esc"), -1, 1, None),
Among(units!("ud"), -1, 1, None),
Among(units!("atge"), -1, 1, None),
Among(units!("ble"), -1, 1, None),
Among(units!("able"), 49, 1, None),
Among(units!("ible"), 49, 1, None),
Among(units!("isme"), -1, 1, None),
Among(units!("ialisme"), 52, 1, None),
Among(units!("ionisme"), 52, 1, None),
Among(units!("ivisme"), 52, 1, None),
Among(units!("aire"), -1, 1, None),
Among(units!("icte"), -1, 1, None),
Among(units!("iste"), -1, 1, None),
Among(units!("ici"), -1, 1, None),
Among(units!("íci"), -1, 1, None),
Among(units!("logi"), -1, 3, None),
Among(units!("ari"), -1, 1, None),
Among(units!("tori"), -1, 1, None),
Among(units!("al"), -1, 1, None),
Among(units!("il"), -1, 1, None),
Among(units!("all"), -1, 1, None),
Among(units!("ell"), -1, 1, None),
Among(units!("ívol"), -1, 1, None),
Among(units!("isam"), -1, 1, None),
Among(units!("issem"), -1, 1, None),
Among(units!("ìssem"), -1, 1, None),
Among(units!("íssem"), -1, 1, None),
Among(units!("íssim"), -1, 1, None),
Among(units!("quíssim"), 73, 5, None),
Among(units!("amen"), -1, 1, None),
Among(units!("ìssin"), -1, 1, None),
Among(units!("ar"), -1, 1, None),
Among(units!("ificar"), 77, 1, None),
Among(units!("egar"), 77, 1, None),
Among(units!("ejar"), 77, 1, None),
Among(units!("itar"), 77, 1, None),
Among(units!("itzar"), 77, 1, None),
Among(units!("fer"), -1, 1, None),
Among(units!("or"), -1, 1, None),
Among(units!("dor"), 84, 1, None),
Among(units!("dur"), -1, 1, None),
Among(units!("doras"), -1, 1, None),
Among(units!("ics"), -1, 4, None),
Among(units!("lógics"), 88, 3, None),
Among(units!("uds"), -1, 1, None),
Among(units!("nces"), -1, 1, None),
Among(units!("ades"), -1, 2, None),
Among(units!("ancies"), -1, 1, None),
Among(units!("encies"), -1, 1, None),
Among(units!("ències"), -1, 1, None),
Among(units!("ícies"), -1, 1, None),
Among(units!("logies"), -1, 3, None),
Among(units!("inies"), -1, 1, None),
Among(units!("ínies"), -1, 1, None),
Among(units!("eries"), -1, 1, None),
Among(units!("àries"), -1, 1, None),
Among(units!("atòries"), -1, 1, None),
Among(units!("bles"), -1, 1, None),
Among(units!("ables"), 103, 1, None),
Among(units!("ibles"), 103, 1, None),
Among(units!("imes"), -1, 1, None),
Among(units!("íssimes"), 106, 1, None),
Among(units!("quíssimes"), 107, 5, None),
Among(units!("formes"), -1, 1, None),
Among(units!("ismes"), -1, 1, None),
Among(units!("ialismes"), 110, 1, None),
Among(units!("ines"), -1, 1, None),
Among(units!("eres"), -1, 1, None),
Among(units!("ores"), -1, 1, None),
Among(units!("dores"), 114, 1, None),
Among(units!("idores"), 115, 1, None),
Among(units!("dures"), -1, 1, None),
Among(units!("eses"), -1, 1, None),
Among(units!("oses"), -1, 1, None),
Among(units!("asses"), -1, 1, None),
Among(units!("ictes"), -1, 1, None),
Among(units!("ites"), -1, 1, None),
Among(units!("otes"), -1, 1, None),
Among(units!("istes"), -1, 1, None),
Among(units!("ialistes"), 124, 1, None),
Among(units!("ionistes"), 124, 1, None),
Among(units!("iques"), -1, 4, None),
Among(units!("lógiques"), 127, 3, None),
Among(units!("ives"), -1, 1, None),
Among(units!("atives"), 129, 1, None),
Among(units!("logíes"), -1, 3, None),
Among(units!("allengües"), -1, 1, None),
Among(units!("icis"), -1, 1, None),
Among(units!("ícis"), -1, 1, None),
Among(units!("logis"), -1, 3, None),
Among(units!("aris"), -1, 1, None),
Among(units!("toris"), -1, 1, None),
Among(units!("ls"), -1, 1, None),
Among(units!("als"), 138, 1, None),
Among(units!("ells"), 138, 1, None),
Among(units!("ims"), -1, 1, None),
Among(units!("íssims"), 141, 1, None),
Among(units!("quíssims"), 142, 5, None),
Among(units!("ions"), -1, 1, None),
Among(units!("cions"), 144, 1, None),
Among(units!("acions"), 145, 2, None),
Among(units!("esos"), -1, 1, None),
Among(units!("osos"), -1, 1, None),
Among(units!("assos"), -1, 1, None),
Among(units!("issos"), -1, 1, None),
Among(units!("ers"), -1, 1, None),
Among(units!("ors"), -1, 1, None),
Among(units!("dors"), 152, 1, None),
Among(units!("adors"), 153, 1, None),
Among(units!("idors"), 153, 1, None),
Among(units!("ats"), -1, 1, None),
Among(units!("itats"), 156, 1, None),
Among(units!("bilitats"), 157, 1, None),
Among(units!("ivitats"), 157, 1, None),
Among(units!("ativitats"), 159, 1, None),
Among(units!("ïtats"), 156, 1, None),
Among(units!("ets"), -1, 1, None),
Among(units!("ants"), -1, 1, None),
Among(units!("ents"), -1, 1, None),
Among(units!("ments"), 164, 1, None),
Among(units!("aments"), 165, 1, None),
Among(units!("ots"), -1, 1, None),
Among(units!("uts"), -1, 1, None),
Among(units!("ius"), -1, 1, None),
Among(units!("trius"), 169, 1, None),
Among(units!("atius"), 169, 1, None),
Among(units!("ès"), -1, 1, None),
Among(units!("és"), -1, 1, None),
Among(units!("ís"), -1, 1, None),
Among(units!("dís"), 174, 1, None),
Among(units!("ós"), -1, 1, None),
Among(units!("itat"), -1, 1, None),
Among(units!("bilitat"), 177, 1, None),
Among(units!("ivitat"), 177, 1, None),
Among(units!("ativitat"), 179, 1, None),
Among(units!("ïtat"), -1, 1, None),
Among(units!("et"), -1, 1, None),
Among(units!("ant"), -1, 1, None),
Among(units!("ent"), -1, 1, None),
Among(units!("ient"), 184, 1, None),
Among(units!("ment"), 184, 1, None),
Among(units!("ament"), 186, 1, None),
Among(units!("isament"), 187, 1, None),
Among(units!("ot"), -1, 1, None),
Among(units!("isseu"), -1, 1, None),
Among(units!("ìsseu"), -1, 1, None),
Among(units!("ísseu"), -1, 1, None),
Among(units!("triu"), -1, 1, None),
Among(units!("íssiu"), -1, 1, None),
Among(units!("atiu"), -1, 1, None),
Among(units!("ó"), -1, 1, None),
Among(units!("ió"), 196, 1, None),
Among(units!("ció"), 197, 1, None),
Among(units!("ació"), 198, 1, None),
];
const A_3: &[Among<Catalan>] = &[
Among(units!("aba"), -1, 1, None),
Among(units!("esca"), -1, 1, None),
Among(units!("isca"), -1, 1, None),
Among(units!("ïsca"), -1, 1, None),
Among(units!("ada"), -1, 1, None),
Among(units!("ida"), -1, 1, None),
Among(units!("uda"), -1, 1, None),
Among(units!("ïda"), -1, 1, None),
Among(units!("ia"), -1, 1, None),
Among(units!("aria"), 8, 1, None),
Among(units!("iria"), 8, 1, None),
Among(units!("ara"), -1, 1, None),
Among(units!("iera"), -1, 1, None),
Among(units!("ira"), -1, 1, None),
Among(units!("adora"), -1, 1, None),
Among(units!("ïra"), -1, 1, None),
Among(units!("ava"), -1, 1, None),
Among(units!("ixa"), -1, 1, None),
Among(units!("itza"), -1, 1, None),
Among(units!("ía"), -1, 1, None),
Among(units!("aría"), 19, 1, None),
Among(units!("ería"), 19, 1, None),
Among(units!("iría"), 19, 1, None),
Among(units!("ïa"), -1, 1, None),
Among(units!("isc"), -1, 1, None),
Among(units!("ïsc"), -1, 1, None),
Among(units!("ad"), -1, 1, None),
Among(units!("ed"), -1, 1, None),
Among(units!("id"), -1, 1, None),
Among(units!("ie"), -1, 1, None),
Among(units!("re"), -1, 1, None),
Among(units!("dre"), 30, 1, None),
Among(units!("ase"), -1, 1, None),
Among(units!("iese"), -1, 1, None),
Among(units!("aste"), -1, 1, None),
Among(units!("iste"), -1, 1, None),
Among(units!("ii"), -1, 1, None),
Among(units!("ini"), -1, 1, None),
Among(units!("esqui"), -1, 1, None),
Among(units!("eixi"), -1, 1, None),
Among(units!("itzi"), -1, 1, None),
Among(units!("am"), -1, 1, None),
Among(units!("em"), -1, 1, None),
Among(units!("arem"), 42, 1, None),
Among(units!("irem"), 42, 1, None),
Among(units!("àrem"), 42, 1, None),
Among(units!("írem"), 42, 1, None),
Among(units!("àssem"), 42, 1, None),
Among(units!("éssem"), 42, 1, None),
Among(units!("iguem"), 42, 1, None),
Among(units!("ïguem"), 42, 1, None),
Among(units!("avem"), 42, 1, None),
Among(units!("àvem"), 42, 1, None),
Among(units!("ávem"), 42, 1, None),
Among(units!("irìem"), 42, 1, None),
Among(units!("íem"), 42, 1, None),
Among(units!("aríem"), 55, 1, None),
Among(units!("iríem"), 55, 1, None),
Among(units!("assim"), -1, 1, None),
Among(units!("essim"), -1, 1, None),
Among(units!("issim"), -1, 1, None),
Among(units!("àssim"), -1, 1, None),
Among(units!("èssim"), -1, 1, None),
Among(units!("éssim"), -1, 1, None),
Among(units!("íssim"), -1, 1, None),
Among(units!("ïm"), -1, 1, None),
Among(units!("an"), -1, 1, None),
Among(units!("aban"), 66, 1, None),
Among(units!("arian"), 66, 1, None),
Among(units!("aran"), 66, 1, None),
Among(units!("ieran"), 66, 1, None),
Among(units!("iran"), 66, 1, None),
Among(units!("ían"), 66, 1, None),
Among(units!("arían"), 72, 1, None),
Among(units!("erían"), 72, 1, None),
Among(units!("irían"), 72, 1, None),
Among(units!("en"), -1, 1, None),
Among(units!("ien"), 76, 1, None),
Among(units!("arien"), 77, 1, None),
Among(units!("irien"), 77, 1, None),
Among(units!("aren"), 76, 1, None),
Among(units!("eren"), 76, 1, None),
Among(units!("iren"), 76, 1, None),
Among(units!("àren"), 76, 1, None),
Among(units!("ïren"), 76, 1, None),
Among(units!("asen"), 76, 1, None),
Among(units!("iesen"), 76, 1, None),
Among(units!("assen"), 76, 1, None),
Among(units!("essen"), 76, 1, None),
Among(units!("issen"), 76, 1, None),
Among(units!("éssen"), 76, 1, None),
Among(units!("ïssen"), 76, 1, None),
Among(units!("esquen"), 76, 1, None),
Among(units!("isquen"), 76, 1, None),
Among(units!("ïsquen"), 76, 1, None),
Among(units!("aven"), 76, 1, None),
Among(units!("ixen"), 76, 1, None),
Among(units!("eixen"), 96, 1, None),
Among(units!("ïxen"), 76, 1, None),
Among(units!("ïen"), 76, 1, None),
Among(units!("in"), -1, 1, None),
Among(units!("inin"), 100, 1, None),
Among(units!("sin"), 100, 1, None),
Among(units!("isin"), 102, 1, None),
Among(units!("assin"), 102, 1, None),
Among(units!("essin"), 102, 1, None),
Among(units!("issin"), 102, 1, None),
Among(units!("ïssin"), 102, 1, None),
Among(units!("esquin"), 100, 1, None),
Among(units!("eixin"), 100, 1, None),
Among(units!("aron"), -1, 1, None),
Among(units!("ieron"), -1, 1, None),
Among(units!("arán"), -1, 1, None),
Among(units!("erán"), -1, 1, None),
Among(units!("irán"), -1, 1, None),
Among(units!("iïn"), -1, 1, None),
Among(units!("ado"), -1, 1, None),
Among(units!("ido"), -1, 1, None),
Among(units!("ando"), -1, 2, None),
Among(units!("iendo"), -1, 1, None),
Among(units!("io"), -1, 1, None),
Among(units!("ixo"), -1, 1, None),
Among(units!("eixo"), 121, 1, None),
Among(units!("ïxo"), -1, 1, None),
Among(units!("itzo"), -1, 1, None),
Among(units!("ar"), -1, 1, None),
Among(units!("tzar"), 125, 1, None),
Among(units!("er"), -1, 1, None),
Among(units!("eixer"), 127, 1, None),
Among(units!("ir"), -1, 1, None),
Among(units!("ador"), -1, 1, None),
Among(units!("as"), -1, 1, None),
Among(units!("abas"), 131, 1, None),
Among(units!("adas"), 131, 1, None),
Among(units!("idas"), 131, 1, None),
Among(units!("aras"), 131, 1, None),
Among(units!("ieras"), 131, 1, None),
Among(units!("ías"), 131, 1, None),
Among(units!("arías"), 137, 1, None),
Among(units!("erías"), 137, 1, None),
Among(units!("irías"), 137, 1, None),
Among(units!("ids"), -1, 1, None),
Among(units!("es"), -1, 1, None),
Among(units!("ades"), 142, 1, None),
Among(units!("ides"), 142, 1, None),
Among(units!("udes"), 142, 1, None),
Among(units!("ïdes"), 142, 1, None),
Among(units!("atges"), 142, 1, None),
Among(units!("ies"), 142, 1, None),
Among(units!("aries"), 148, 1, None),
Among(units!("iries"), 148, 1, None),
Among(units!("ares"), 142, 1, None),
Among(units!("ires"), 142, 1, None),
Among(units!("adores"), 142, 1, None),
Among(units!("ïres"), 142, 1, None),
Among(units!("ases"), 142, 1, None),
Among(units!("ieses"), 142, 1, None),
Among(units!("asses"), 142, 1, None),
Among(units!("esses"), 142, 1, None),
Among(units!("isses"), 142, 1, None),
Among(units!("ïsses"), 142, 1, None),
Among(units!("ques"), 142, 1, None),
Among(units!("esques"), 161, 1, None),
Among(units!("ïsques"), 161, 1, None),
Among(units!("aves"), 142, 1, None),
Among(units!("ixes"), 142, 1, None),
Among(units!("eixes"), 165, 1, None),
Among(units!("ïxes"), 142, 1, None),
Among(units!("ïes"), 142, 1, None),
Among(units!("abais"), -1, 1, None),
Among(units!("arais"), -1, 1, None),
Among(units!("ierais"), -1, 1, None),
Among(units!("íais"), -1, 1, None),
Among(units!("aríais"), 172, 1, None),
Among(units!("eríais"), 172, 1, None),
Among(units!("iríais"), 172, 1, None),
Among(units!("aseis"), -1, 1, None),
Among(units!("ieseis"), -1, 1, None),
Among(units!("asteis"), -1, 1, None),
Among(units!("isteis"), -1, 1, None),
Among(units!("inis"), -1, 1, None),
Among(units!("sis"), -1, 1, None),
Among(units!("isis"), 181, 1, None),
Among(units!("assis"), 181, 1, None),
Among(units!("essis"), 181, 1, None),
Among(units!("issis"), 181, 1, None),
Among(units!("ïssis"), 181, 1, None),
Among(units!("esquis"), -1, 1, None),
Among(units!("eixis"), -1, 1, None),
Among(units!("itzis"), -1, 1, None),
Among(units!("áis"), -1, 1, None),
Among(units!("aréis"), -1, 1, None),
Among(units!("eréis"), -1, 1, None),
Among(units!("iréis"), -1, 1, None),
Among(units!("ams"), -1, 1, None),
Among(units!("ados"), -1, 1, None),
Among(units!("idos"), -1, 1, None),
Among(units!("amos"), -1, 1, None),
Among(units!("ábamos"), 197, 1, None),
Among(units!("áramos"), 197, 1, None),
Among(units!("iéramos"), 197, 1, None),
Among(units!("íamos"), 197, 1, None),
Among(units!("aríamos"), 201, 1, None),
Among(units!("eríamos"), 201, 1, None),
Among(units!("iríamos"), 201, 1, None),
Among(units!("aremos"), -1, 1, None),
Among(units!("eremos"), -1, 1, None),
Among(units!("iremos"), -1, 1, None),
Among(units!("ásemos"), -1, 1, None),
Among(units!("iésemos"), -1, 1, None),
Among(units!("imos"), -1, 1, None),
Among(units!("adors"), -1, 1, None),
Among(units!("ass"), -1, 1, None),
Among(units!("erass"), 212, 1, None),
Among(units!("ess"), -1, 1, None),
Among(units!("ats"), -1, 1, None),
Among(units!("its"), -1, 1, None),
Among(units!("ents"), -1, 1, None),
Among(units!("às"), -1, 1, None),
Among(units!("aràs"), 218, 1, None),
Among(units!("iràs"), 218, 1, None),
Among(units!("arás"), -1, 1, None),
Among(units!("erás"), -1, 1, None),
Among(units!("irás"), -1, 1, None),
Among(units!("és"), -1, 1, None),
Among(units!("arés"), 224, 1, None),
Among(units!("ís"), -1, 1, None),
Among(units!("iïs"), -1, 1, None),
Among(units!("at"), -1, 1, None),
Among(units!("it"), -1, 1, None),
Among(units!("ant"), -1, 1, None),
Among(units!("ent"), -1, 1, None),
Among(units!("int"), -1, 1, None),
Among(units!("ut"), -1, 1, None),
Among(units!("ït"), -1, 1, None),
Among(units!("au"), -1, 1, None),
Among(units!("erau"), 235, 1, None),
Among(units!("ieu"), -1, 1, None),
Among(units!("ineu"), -1, 1, None),
Among(units!("areu"), -1, 1, None),
Among(units!("ireu"), -1, 1, None),
Among(units!("àreu"), -1, 1, None),
Among(units!("íreu"), -1, 1, None),
Among(units!("asseu"), -1, 1, None),
Among(units!("esseu"), -1, 1, None),
Among(units!("eresseu"), 244, 1, None),
Among(units!("àsseu"), -1, 1, None),
Among(units!("ésseu"), -1, 1, None),
Among(units!("igueu"), -1, 1, None),
Among(units!("ïgueu"), -1, 1, None),
Among(units!("àveu"), -1, 1, None),
Among(units!("áveu"), -1, 1, None),
Among(units!("itzeu"), -1, 1, None),
Among(units!("ìeu"), -1, 1, None),
Among(units!("irìeu"), 253, 1, None),
Among(units!("íeu"), -1, 1, None),
Among(units!("aríeu"), 255, 1, None),
Among(units!("iríeu"), 255, 1, None),
Among(units!("assiu"), -1, 1, None),
Among(units!("issiu"), -1, 1, None),
Among(units!("àssiu"), -1, 1, None),
Among(units!("èssiu"), -1, 1, None),
Among(units!("éssiu"), -1, 1, None),
Among(units!("íssiu"), -1, 1, None),
Among(units!("ïu"), -1, 1, None),
Among(units!("ix"), -1, 1, None),
Among(units!("eix"), 265, 1, None),
Among(units!("ïx"), -1, 1, None),
Among(units!("itz"), -1, 1, None),
Among(units!("ià"), -1, 1, None),
Among(units!("arà"), -1, 1, None),
Among(units!("irà"), -1, 1, None),
Among(units!("itzà"), -1, 1, None),
Among(units!("ará"), -1, 1, None),
Among(units!("erá"), -1, 1, None),
Among(units!("irá"), -1, 1, None),
Among(units!("irè"), -1, 1, None),
Among(units!("aré"), -1, 1, None),
Among(units!("eré"), -1, 1, None),
Among(units!("iré"), -1, 1, None),
Among(units!("í"), -1, 1, None),
Among(units!("iï"), -1, 1, None),
Among(units!("ió"), -1, 1, None),
];
const A_4: &[Among<Catalan>] = &[
Among(units!("a"), -1, 1, None),
Among(units!("e"), -1, 1, None),
Among(units!("i"), -1, 1, None),
Among(units!("ïn"), -1, 1, None),
Among(units!("o"), -1, 1, None),
Among(units!("ir"), -1, 1, None),
Among(units!("s"), -1, 1, None),
Among(units!("is"), 6, 1, None),
Among(units!("os"), 6, 1, None),
Among(units!("ïs"), 6, 1, None),
Among(units!("it"), -1, 1, None),
Among(units!("eu"), -1, 1, None),
Among(units!("iu"), -1, 1, None),
Among(units!("iqu"), -1, 2, None),
Among(units!("itz"), -1, 1, None),
Among(units!("à"), -1, 1, None),
Among(units!("á"), -1, 1, None),
Among(units!("é"), -1, 1, None),
Among(units!("ì"), -1, 1, None),
Among(units!("í"), -1, 1, None),
Among(units!("ï"), -1, 1, None),
Among(units!("ó"), -1, 1, None),
];

const G_V: &[u8] = &[17, 65, 16, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 128, 129, 81, 6, 10];

impl Catalan {
fn r_mark_regions(&mut self) -> bool {
self.i_p1 = self.word.limit;
self.i_p2 = self.word.limit;
let v_1 = self.word.cursor;
'lab0: {
'golab1: loop {
'lab2: {
if !self.word.in_grouping(G_V, 97, 252) {
break 'lab2;
}
break 'golab1;
}
if self.word.cursor >= self.word.limit {
break 'lab0;
}
self.word.cursor += 1;
}
'golab3: loop {
'lab4: {
if !self.word.out_grouping(G_V, 97, 252) {
break 'lab4;
}
break 'golab3;
}
if self.word.cursor >= self.word.limit {
break 'lab0;
}
self.word.cursor += 1;
}
self.i_p1 = self.word.cursor;
'golab5: loop {
'lab6: {
if !self.word.in_grouping(G_V, 97, 252) {
break 'lab6;
}
break 'golab5;
}
if self.word.cursor >= self.word.limit {
break 'lab0;
}
self.word.cursor += 1;
}
'golab7: loop {
'lab8: {
if !self.word.out_grouping(G_V, 97, 252) {
break 'lab8;
}
break 'golab7;
}
if self.word.cursor >= self.word.limit {
break 'lab0;
}
self.word.cursor += 1;
}
self.i_p2 = self.word.cursor;
}
self.word.cursor = v_1;
return true;
}

fn r_cleaning(&mut self) -> bool {
let mut among_var;
'again1: loop {
let v_1 = self.word.cursor;
'lab0: {
self.word.bra = self.word.cursor;
among_var = find_among(self, A_0);
self.word.ket = self.word.cursor;
match among_var {
1 => {
self.word.slice_from(units!("a"));
}
2 => {
self.word.slice_from(units!("e"));
}
3 => {
self.word.slice_from(units!("i"));
}
4 => {
self.word.slice_from(units!("o"));
}
5 => {
self.word.slice_from(units!("u"));
}
6 => {
self.word.slice_from(units!("."));
}
7 => {
if self.word.cursor >= self.word.limit {
break 'lab0;
}
self.word.cursor += 1;
}
_ => {}
}
continue 'again1;
}
self.word.cursor = v_1;
break;
}
return true;
}

fn r_r1(&mut self) -> bool {
return self.i_p1 <= self.word.cursor;
}

fn r_r2(&mut self) -> bool {
return self.i_p2 <= self.word.cursor;
}

fn r_attached_pronoun(&mut self) -> bool {
self.word.ket = self.word.cursor;
if find_among_b(self, A_1) == 0 {
return false;
}
self.word.bra = self.word.cursor;
if !self.r_r1() {
return false;
}
self.word.slice_from(&[]);
return true;
}

fn r_standard_suffix(&mut self) -> bool {
let mut among_var;
self.word.ket = self.word.cursor;
among_var = find_among_b(self, A_2);
if among_var == 0 {
return false;
}
self.word.bra = self.word.cursor;
match among_var {
1 => {
if !self.r_r1() {
return false;
}
self.word.slice_from(&[]);
}
2 => {
if !self.r_r2() {
return false;
}
self.word.slice_from(&[]);
}
3 => {
if !self.r_r2() {
return false;
}
self.word.slice_from(units!("log"));
}
4 => {
if !self.r_r2() {
return false;
}
self.word.slice_from(units!("ic"));
}
5 => {
if !self.r_r1() {
return false;
}
self.word.slice_from(units!("c"));
}
_ => {}
}
return true;
}

fn r_verb_suffix(&mut self) -> bool {
let mut among_var;
self.word.ket = self.word.cursor;
among_var = find_among_b(self, A_3);
if among_var == 0 {
return false;
}
self.word.bra = self.word.cursor;
match among_var {
1 => {
if !self.r_r1() {
return false;
}
self.word.slice_from(&[]);
}
2 => {
if !self.r_r2() {
return false;
}
self.word.slice_from(&[]);
}
_ => {}
}
return true;
}

fn r_residual_suffix(&mut self) -> bool {
let mut among_var;
self.word.ket = self.word.cursor;
among_var = find_among_b(self, A_4);
if among_var == 0 {
return false;
}
self.word.bra = self.word.cursor;
match among_var {
1 => {
if !self.r_r1() {
return false;
}
self.word.slice_from(&[]);
}
2 => {
if !self.r_r1() {
return false;
}
self.word.slice_from(units!("ic"));
}
_ => {}
}
return true;
}

}

impl Program for Catalan {
fn word(&mut self) -> &mut Word {
&mut self.word
}

fn run(&mut self) -> bool {
self.r_mark_regions();
self.word.limit_backward = self.word.cursor;
self.word.cursor = self.word.limit;
let v_2 = self.word.limit - self.word.cursor;
self.r_attached_pronoun();
self.word.cursor = self.word.limit - v_2;
let v_3 = self.word.limit - self.word.cursor;
'lab0: {
'lab1: {
let v_4 = self.word.limit - self.word.cursor;
'lab2: {
if !self.r_standard_suffix() {
break 'lab2;
}
break 'lab1;
}
self.word.cursor = self.word.limit - v_4;
if !self.r_verb_suffix() {
break 'lab0;
}
}
}
self.word.cursor = self.word.limit - v_3;
let v_5 = self.word.limit - self.word.cursor;
self.r_residual_suffix();
self.word.cursor = self.word.limit - v_5;
self.word.cursor = self.word.limit_backward;
let v_6 = self.word.cursor;
self.r_cleaning();
self.word.cursor = v_6;
return true;
}
}
