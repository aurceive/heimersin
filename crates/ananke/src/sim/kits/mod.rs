//! Наборы умений персонажей. Факты (кадры, множители, правила) — из gcsim; код свой.

pub mod albedo;
pub mod alyosha;
pub mod anastasya;
pub mod arlecchino;
pub mod ayaka;
pub mod baizhu;
pub mod bennett;
pub mod chevreuse;
pub mod citlali;
pub mod columbina;
pub mod danica;
pub mod durin;
pub mod emilie;
pub mod escoffier;
pub mod falls;
pub mod faruzan;
pub mod fischl;
pub mod flins;
pub mod furina;
pub mod hutao;
pub mod iansan;
pub mod illuga;
pub mod ineffa;
pub mod kaeya;
pub mod kazuha;
pub mod kinich;
pub mod alhaitham;
pub mod yoimiya;
pub mod clorinde;
pub mod navia;
pub mod wriothesley;
pub mod sara;
pub mod aino;
pub mod chasca;
pub mod jahoda;
pub mod dahlia;
pub mod ifa;
pub mod collei;
pub mod thoma;
pub mod lanyan;
pub mod lyney;
pub mod keqing;
pub mod beidou;
pub mod jean;
pub mod ayato;
pub mod mona;
pub mod xiao;
pub mod rosaria;
pub mod diona;
pub mod chongyun;
pub mod ningguang;
pub mod gorou;
pub mod layla;
pub mod yanfei;
pub mod sethos;
pub mod barbara;
pub mod dori;
pub mod yunjin;
pub mod charlotte;
pub mod noelle;
pub mod candace;
pub mod dehya;
pub mod lisa;
pub mod gaming;
pub mod sayu;
pub mod razor;
pub mod qiqi;
pub mod yaoyao;
pub mod kirara;
pub mod kaveh;
pub mod amber;
pub mod luminedendro;
pub mod luminehydro;
pub mod luminepyro;
pub mod kachina;
pub mod nefer;
pub mod diluc;
pub mod xinyan;
pub mod freminet;
pub mod lynette;
pub mod mika;
pub mod heizou;
pub mod venti;
pub mod tartaglia;
pub mod klee;
pub mod eula;
pub mod itto;
pub mod cyno;
pub mod wanderer;
pub mod aloy;
pub mod sigewinne;
pub mod lumineanemo;
pub mod lumineelectro;
pub mod luminegeo;
pub mod xianyun;
pub mod vodyanitsa;
pub mod vesna;
pub mod lohen;
pub mod chiori;
pub mod tighnari;
pub mod mualani;
pub mod ganyu;
pub mod kokomi;
pub mod kuki;
pub mod lauma;
pub mod linnea;
pub mod luminecryo;
pub mod traveler;
pub mod mitya;
pub mod mizuki;
pub mod nahida;
pub mod neuvillette;
pub mod nicole;
pub mod nilou;
pub mod odette;
pub mod ororon;
pub mod prune;
pub mod raiden;
pub mod sandrone;
pub mod shenhe;
pub mod skirk;
pub mod sucrose;
pub mod valeriy;
pub mod varesa;
pub mod varka;
pub mod watcher;
pub mod xiangling;
pub mod mavuika;
pub mod xilonen;
pub mod xingqiu;
pub mod yaemiko;
pub mod yelan;
pub mod zhongli;
pub mod zibai;

use crate::game::{HEXEREI, REVELATION, upgraded};
use crate::num::{Real, num};
use std::collections::BTreeMap;

use super::action::{ActionInfo, Frames, frames_all};
use super::character::{Body, Kit};
use super::combat::{AttackInfo, AttackPattern, CbFn, Pos};
use super::data::At;
use super::geom::Point;
use super::tables::icd;
use super::types::{Action, AnimState, Element, StrikeType, TargetRef, WeaponClass, st, tag};
pub(crate) use super::equip::one_stat;
use super::{Sim, SimResult};

/// Все герои, которых умеет ананке.
pub const CHARACTERS: [&str; 131] = [
    "anastasya", "yaemiko", "danica", "odette", "varka", "prune", "nicole", "durin", "flins", "ineffa", "columbina", "sucrose", "sandrone",
    "mitya", "valeriy", "yumemizukimizuki", "luminecryo", "faruzan", "alyosha", "bennett", "xiangling", "xingqiu", "fischl", "kaedeharakazuha",
    "kaeya", "raidenshogun", "furina", "hutao", "nahida", "kukishinobu", "albedo", "zhongli", "lauma", "illuga", "linnea", "zibai", "yelan",
    "arlecchino",
    "citlali",
    "xilonen",
    "mavuika",
    "neuvillette",
    "escoffier",
    "skirk",
    "iansan",
    "chevreuse",
    "nilou",
    "sangonomiyakokomi",
    "ororon",
    "baizhu",
    "shenhe",
    "kamisatoayaka",
    "varesa",
    "mualani",
    "ganyu",
    "alhaitham",
    "yoimiya",
    "clorinde",
    "navia",
    "wriothesley",
    "kujousara",
    "aino",
    "tighnari",
    "chiori",
    "chasca",
    "jahoda",
    "dahlia",
    "ifa",
    "collei",
    "thoma",
    "lanyan",
    "lyney",
    "keqing",
    "beidou",
    "jean",
    "kamisatoayato",
    "mona",
    "xiao",
    "rosaria",
    "diona",
    "chongyun",
    "ningguang",
    "gorou",
    "layla",
    "yanfei",
    "sethos",
    "barbara",
    "dori",
    "yunjin",
    "charlotte",
    "noelle",
    "candace",
    "dehya",
    "lisa",
    "gaming",
    "sayu",
    "razor",
    "qiqi",
    "yaoyao",
    "kirara",
    "kaveh",
    "amber",
    "luminedendro",
    "luminehydro",
    "luminepyro",
    "kachina",
    "nefer",
    "diluc",
    "xinyan",
    "freminet",
    "lynette",
    "mika",
    "shikanoinheizou",
    "venti",
    "tartaglia",
    "klee",
    "eula",
    "aratakiitto",
    "cyno",
    "wanderer",
    "aloy",
    "sigewinne",
    "lumineanemo",
    "lumineelectro",
    "luminegeo",
    "xianyun",
    "vodyanitsa",
    "vesna",
    "lohen",
    "emilie",
    "kinich",
];

pub fn kit(key: &str) -> Option<&'static dyn Kit> {
    Some(match key {
        "danica" => &danica::Danica,
        "yaemiko" => &yaemiko::Yae,
        "odette" => &odette::Odette,
        "anastasya" => &anastasya::Anastasya,
        "varka" => &varka::Varka,
        "prune" => &prune::Prune,
        "nicole" => &nicole::Nicole,
        "durin" => &durin::Durin,
        "flins" => &flins::Flins,
        "columbina" => &columbina::Columbina,
        "ineffa" => &ineffa::Ineffa,
        "sucrose" => &sucrose::Sucrose,
        "sandrone" => &sandrone::Sandrone,
        "mitya" => &mitya::Mitya,
        "yumemizukimizuki" => &mizuki::Mizuki,
        "faruzan" => &faruzan::Faruzan,
        "luminecryo" => &luminecryo::LumineCryo,
        "valeriy" => &valeriy::Valeriy,
        "alyosha" => &alyosha::Alyosha,
        "bennett" => &bennett::Bennett,
        "xiangling" => &xiangling::Xiangling,
        "xingqiu" => &xingqiu::Xingqiu,
        "arlecchino" => &arlecchino::Arlecchino,
        "citlali" => &citlali::Citlali,
        "xilonen" => &xilonen::Xilonen,
        "mavuika" => &mavuika::Mavuika,
        "neuvillette" => &neuvillette::Neuvillette,
        "escoffier" => &escoffier::Escoffier,
        "skirk" => &skirk::Skirk,
        "iansan" => &iansan::Iansan,
        "chevreuse" => &chevreuse::Chevreuse,
        "nilou" => &nilou::Nilou,
        "emilie" => &emilie::Emilie,
        "kinich" => &kinich::Kinich,
        "sangonomiyakokomi" => &kokomi::Kokomi,
        "ororon" => &ororon::Ororon,
        "baizhu" => &baizhu::Baizhu,
        "shenhe" => &shenhe::Shenhe,
        "kamisatoayaka" => &ayaka::Ayaka,
        "varesa" => &varesa::Varesa,
        "mualani" => &mualani::Mualani,
        "ganyu" => &ganyu::Ganyu,
        "alhaitham" => &alhaitham::Alhaitham,
        "yoimiya" => &yoimiya::Yoimiya,
        "clorinde" => &clorinde::Clorinde,
        "navia" => &navia::Navia,
        "wriothesley" => &wriothesley::Wriothesley,
        "kujousara" => &sara::Sara,
        "aino" => &aino::Aino,
        "tighnari" => &tighnari::Tighnari,
        "chiori" => &chiori::Chiori,
        "chasca" => &chasca::Chasca,
        "jahoda" => &jahoda::Jahoda,
        "dahlia" => &dahlia::Dahlia,
        "ifa" => &ifa::Ifa,
        "collei" => &collei::Collei,
        "thoma" => &thoma::Thoma,
        "lanyan" => &lanyan::LanYan,
        "lyney" => &lyney::Lyney,
        "keqing" => &keqing::Keqing,
        "beidou" => &beidou::Beidou,
        "jean" => &jean::Jean,
        "kamisatoayato" => &ayato::Ayato,
        "mona" => &mona::Mona,
        "xiao" => &xiao::Xiao,
        "rosaria" => &rosaria::Rosaria,
        "diona" => &diona::Diona,
        "chongyun" => &chongyun::Chongyun,
        "ningguang" => &ningguang::Ningguang,
        "gorou" => &gorou::Gorou,
        "layla" => &layla::Layla,
        "yanfei" => &yanfei::Yanfei,
        "sethos" => &sethos::Sethos,
        "barbara" => &barbara::Barbara,
        "dori" => &dori::Dori,
        "yunjin" => &yunjin::Yunjin,
        "charlotte" => &charlotte::Charlotte,
        "noelle" => &noelle::Noelle,
        "candace" => &candace::Candace,
        "dehya" => &dehya::Dehya,
        "lisa" => &lisa::Lisa,
        "gaming" => &gaming::Gaming,
        "sayu" => &sayu::Sayu,
        "razor" => &razor::Razor,
        "qiqi" => &qiqi::Qiqi,
        "yaoyao" => &yaoyao::Yaoyao,
        "kirara" => &kirara::Kirara,
        "kaveh" => &kaveh::Kaveh,
        "amber" => &amber::Amber,
        "luminedendro" => &luminedendro::LumineDendro,
        "luminehydro" => &luminehydro::LumineHydro,
        "luminepyro" => &luminepyro::LuminePyro,
        "kachina" => &kachina::Kachina,
        "nefer" => &nefer::Nefer,
        "diluc" => &diluc::Diluc,
        "xinyan" => &xinyan::Xinyan,
        "freminet" => &freminet::Freminet,
        "lynette" => &lynette::Lynette,
        "mika" => &mika::Mika,
        "shikanoinheizou" => &heizou::Heizou,
        "venti" => &venti::Venti,
        "tartaglia" => &tartaglia::Tartaglia,
        "klee" => &klee::Klee,
        "eula" => &eula::Eula,
        "aratakiitto" => &itto::Itto,
        "cyno" => &cyno::Cyno,
        "wanderer" => &wanderer::Wanderer,
        "aloy" => &aloy::Aloy,
        "sigewinne" => &sigewinne::Sigewinne,
        "lumineanemo" => &lumineanemo::LumineAnemo,
        "lumineelectro" => &lumineelectro::LumineElectro,
        "luminegeo" => &luminegeo::LumineGeo,
        "xianyun" => &xianyun::Xianyun,
        "vodyanitsa" => &vodyanitsa::Vodyanitsa,
        "vesna" => &vesna::Vesna,
        "lohen" => &lohen::Lohen,
        "yelan" => &yelan::Yelan,
        "fischl" => &fischl::Fischl,
        "kaedeharakazuha" => &kazuha::Kazuha,
        "kaeya" => &kaeya::Kaeya,
        "raidenshogun" => &raiden::Raiden,
        "furina" => &furina::Furina,
        "hutao" => &hutao::HuTao,
        "nahida" => &nahida::Nahida,
        "kukishinobu" => &kuki::Kuki,
        "albedo" => &albedo::Albedo,
        "zhongli" => &zhongli::Zhongli,
        "lauma" => &lauma::Lauma,
        "illuga" => &illuga::Illuga,
        "linnea" => &linnea::Linnea,
        "zibai" => &zibai::Zibai,
        _ => return None,
    })
}

pub fn weapon_class(key: &str) -> Option<WeaponClass> {
    Some(match key {
        "danica" | "varka" | "sandrone" | "mavuika" | "kinich" | "navia" | "aino" | "beidou" | "chongyun" | "dori" | "noelle" | "dehya" | "gaming" | "sayu" | "razor" | "kaveh" | "diluc" | "xinyan" | "freminet" | "eula" | "aratakiitto" => WeaponClass::Claymore,
        "yaemiko" | "prune" | "nicole" | "columbina" | "sucrose" | "mitya" | "yumemizukimizuki" | "nahida" | "lauma" | "citlali" | "neuvillette" | "sangonomiyakokomi" | "baizhu" | "varesa" | "mualani" | "wriothesley" | "ifa" | "lanyan" | "mona" | "ningguang" | "yanfei" | "barbara" | "charlotte" | "lisa" | "nefer" | "shikanoinheizou" | "klee" | "wanderer" | "xianyun" | "vodyanitsa" => WeaponClass::Catalyst,
        "odette" | "durin" | "valeriy" | "luminecryo" | "bennett" | "xingqiu" | "kaedeharakazuha" | "kaeya" | "furina" | "kukishinobu" | "albedo" | "zibai" | "xilonen" | "skirk" | "nilou" | "kamisatoayaka" | "alhaitham" | "clorinde" | "chiori" | "dahlia" | "keqing" | "jean" | "kamisatoayato" | "layla" | "qiqi" | "kirara" | "luminedendro" | "luminehydro" | "luminepyro" | "lynette" | "lumineanemo" | "lumineelectro" | "luminegeo" | "vesna" => WeaponClass::Sword,
        "anastasya" | "faruzan" | "fischl" | "linnea" | "yelan" | "ororon" | "ganyu" | "yoimiya" | "kujousara" | "tighnari" | "chasca" | "jahoda" | "collei" | "lyney" | "diona" | "gorou" | "sethos" | "amber" | "venti" | "tartaglia" | "aloy" | "sigewinne" => WeaponClass::Bow,
        "flins" | "ineffa" | "alyosha" | "xiangling" | "raidenshogun" | "hutao" | "zhongli" | "illuga" | "arlecchino" | "escoffier" | "iansan" | "chevreuse" | "emilie" | "shenhe" | "thoma" | "xiao" | "rosaria" | "yunjin" | "candace" | "yaoyao" | "kachina" | "mika" | "cyno" | "lohen" => WeaponClass::Spear,
        _ => return None,
    })
}

/// Characters of Natlan: they set off Nightsoul Bursts.
pub fn from_natlan(key: &str) -> bool {
    matches!(key, "citlali" | "xilonen" | "mavuika" | "iansan" | "kinich" | "ororon" | "varesa" | "mualani" | "chasca" | "ifa" | "kachina")
}

/// Direct Lunar-Bloom damage of the character's mastery.
pub(super) fn lunar_bloom(c: usize, abil: &str, mult: f64) -> AttackInfo {
    AttackInfo { durability: 0.0, use_em: true, ignore_def_percent: 1.0, ..hit(c, abil, tag::DIRECT_LUNAR_BLOOM, Element::Dendro, mult) }
}

/// Characters of Fontaine.
pub fn from_fontaine(key: &str) -> bool {
    matches!(key, "charlotte" | "chevreuse" | "clorinde" | "emilie" | "escoffier" | "freminet" | "furina" | "lynette" | "lyney" | "navia" | "neuvillette" | "wriothesley")
}

/// Создание персонажа: энергия, число ударов обычной атаки, созвездия талантов, состояние.
pub fn new_char(sim: &mut Sim, c: usize, params: &BTreeMap<String, i64>) -> SimResult<()> {
    let key = sim.chars[c].key.clone();
    match key.as_str() {
        "danica" => danica::new(sim, c, params),
        "yaemiko" => yaemiko::new(sim, c, params),
        "odette" => odette::new(sim, c, params),
        "anastasya" => anastasya::new(sim, c, params),
        "varka" => varka::new(sim, c, params),
        "prune" => prune::new(sim, c, params),
        "nicole" => nicole::new(sim, c, params),
        "durin" => durin::new(sim, c, params),
        "flins" => flins::new(sim, c, params),
        "columbina" => columbina::new(sim, c, params),
        "ineffa" => ineffa::new(sim, c, params),
        "sucrose" => sucrose::new(sim, c, params),
        "sandrone" => sandrone::new(sim, c, params),
        "mitya" => mitya::new(sim, c, params),
        "yumemizukimizuki" => mizuki::new(sim, c, params),
        "faruzan" => faruzan::new(sim, c, params),
        "luminecryo" => luminecryo::new(sim, c, params),
        "valeriy" => valeriy::new(sim, c, params),
        "alyosha" => alyosha::new(sim, c, params),
        "bennett" => bennett::new(sim, c, params),
        "xiangling" => xiangling::new(sim, c, params),
        "xingqiu" => xingqiu::new(sim, c, params),
        "arlecchino" => arlecchino::new(sim, c, params),
        "citlali" => citlali::new(sim, c, params),
        "xilonen" => xilonen::new(sim, c, params),
        "mavuika" => mavuika::new(sim, c, params),
        "neuvillette" => neuvillette::new(sim, c, params),
        "escoffier" => escoffier::new(sim, c, params),
        "skirk" => skirk::new(sim, c, params),
        "iansan" => iansan::new(sim, c, params),
        "chevreuse" => chevreuse::new(sim, c, params),
        "nilou" => nilou::new(sim, c, params),
        "emilie" => emilie::new(sim, c, params),
        "kinich" => kinich::new(sim, c, params),
        "sangonomiyakokomi" => kokomi::new(sim, c, params),
        "ororon" => ororon::new(sim, c, params),
        "baizhu" => baizhu::new(sim, c, params),
        "shenhe" => shenhe::new(sim, c, params),
        "kamisatoayaka" => ayaka::new(sim, c, params),
        "varesa" => varesa::new(sim, c, params),
        "mualani" => mualani::new(sim, c, params),
        "ganyu" => ganyu::new(sim, c, params),
        "alhaitham" => alhaitham::new(sim, c, params),
        "yoimiya" => yoimiya::new(sim, c, params),
        "clorinde" => clorinde::new(sim, c, params),
        "navia" => navia::new(sim, c, params),
        "wriothesley" => wriothesley::new(sim, c, params),
        "kujousara" => sara::new(sim, c, params),
        "aino" => aino::new(sim, c, params),
        "tighnari" => tighnari::new(sim, c, params),
        "chiori" => chiori::new(sim, c, params),
        "chasca" => chasca::new(sim, c, params),
        "jahoda" => jahoda::new(sim, c, params),
        "dahlia" => dahlia::new(sim, c, params),
        "ifa" => ifa::new(sim, c, params),
        "collei" => collei::new(sim, c, params),
        "thoma" => thoma::new(sim, c, params),
        "lanyan" => lanyan::new(sim, c, params),
        "lyney" => lyney::new(sim, c, params),
        "keqing" => keqing::new(sim, c, params),
        "beidou" => beidou::new(sim, c, params),
        "jean" => jean::new(sim, c, params),
        "kamisatoayato" => ayato::new(sim, c, params),
        "mona" => mona::new(sim, c, params),
        "xiao" => xiao::new(sim, c, params),
        "rosaria" => rosaria::new(sim, c, params),
        "diona" => diona::new(sim, c, params),
        "chongyun" => chongyun::new(sim, c, params),
        "ningguang" => ningguang::new(sim, c, params),
        "gorou" => gorou::new(sim, c, params),
        "layla" => layla::new(sim, c, params),
        "yanfei" => yanfei::new(sim, c, params),
        "sethos" => sethos::new(sim, c, params),
        "barbara" => barbara::new(sim, c, params),
        "dori" => dori::new(sim, c, params),
        "yunjin" => yunjin::new(sim, c, params),
        "charlotte" => charlotte::new(sim, c, params),
        "noelle" => noelle::new(sim, c, params),
        "candace" => candace::new(sim, c, params),
        "dehya" => dehya::new(sim, c, params),
        "lisa" => lisa::new(sim, c, params),
        "gaming" => gaming::new(sim, c, params),
        "sayu" => sayu::new(sim, c, params),
        "razor" => razor::new(sim, c, params),
        "qiqi" => qiqi::new(sim, c, params),
        "yaoyao" => yaoyao::new(sim, c, params),
        "kirara" => kirara::new(sim, c, params),
        "kaveh" => kaveh::new(sim, c, params),
        "amber" => amber::new(sim, c, params),
        "luminedendro" => luminedendro::new(sim, c, params),
        "luminehydro" => luminehydro::new(sim, c, params),
        "luminepyro" => luminepyro::new(sim, c, params),
        "kachina" => kachina::new(sim, c, params),
        "nefer" => nefer::new(sim, c, params),
        "diluc" => diluc::new(sim, c, params),
        "xinyan" => xinyan::new(sim, c, params),
        "freminet" => freminet::new(sim, c, params),
        "lynette" => lynette::new(sim, c, params),
        "mika" => mika::new(sim, c, params),
        "shikanoinheizou" => heizou::new(sim, c, params),
        "venti" => venti::new(sim, c, params),
        "tartaglia" => tartaglia::new(sim, c, params),
        "klee" => klee::new(sim, c, params),
        "eula" => eula::new(sim, c, params),
        "aratakiitto" => itto::new(sim, c, params),
        "cyno" => cyno::new(sim, c, params),
        "wanderer" => wanderer::new(sim, c, params),
        "aloy" => aloy::new(sim, c, params),
        "sigewinne" => sigewinne::new(sim, c, params),
        "lumineanemo" => lumineanemo::new(sim, c, params),
        "lumineelectro" => lumineelectro::new(sim, c, params),
        "luminegeo" => luminegeo::new(sim, c, params),
        "xianyun" => xianyun::new(sim, c, params),
        "vodyanitsa" => vodyanitsa::new(sim, c, params),
        "vesna" => vesna::new(sim, c, params),
        "lohen" => lohen::new(sim, c, params),
        "yelan" => yelan::new(sim, c, params),
        "fischl" => fischl::new(sim, c, params),
        "kaedeharakazuha" => kazuha::new(sim, c, params),
        "kaeya" => kaeya::new(sim, c, params),
        "raidenshogun" => raiden::new(sim, c, params),
        "furina" => furina::new(sim, c, params),
        "hutao" => hutao::new(sim, c, params),
        "nahida" => nahida::new(sim, c, params),
        "kukishinobu" => kuki::new(sim, c, params),
        "albedo" => albedo::new(sim, c, params),
        "zhongli" => zhongli::new(sim, c, params),
        "lauma" => lauma::new(sim, c, params),
        "illuga" => illuga::new(sim, c, params),
        "linnea" => linnea::new(sim, c, params),
        "zibai" => zibai::new(sim, c, params),
        _ => Err(format!("character {key} is not implemented yet")),
    }
}

pub(crate) fn body(key: &str) -> Body {
    match key {
        "odette" | "columbina" | "ineffa" | "sucrose" | "sandrone" | "yumemizukimizuki" | "faruzan" | "luminecryo" | "xiangling" | "fischl" | "furina" | "hutao" | "kukishinobu" | "linnea" | "citlali" | "skirk" | "escoffier" | "chevreuse" | "nilou" | "sangonomiyakokomi" | "emilie" | "kamisatoayaka" | "varesa" | "mualani" | "ganyu" | "yoimiya" | "chiori" | "jahoda" | "collei" | "lanyan" | "keqing" | "mona" | "layla" | "yanfei" | "barbara" | "yunjin" | "charlotte" | "noelle" | "kirara" | "amber" | "luminedendro" | "luminehydro" | "luminepyro" | "xinyan" | "lynette" | "aloy" | "lumineanemo" | "lumineelectro" | "luminegeo" | "vodyanitsa" | "vesna" => Body::Girl,
        "varka" | "flins" | "valeriy" | "kaeya" | "zhongli" | "neuvillette" | "ororon" | "baizhu" | "alhaitham" | "wriothesley" | "ifa" | "thoma" | "kamisatoayato" | "kaveh" | "diluc" | "tartaglia" | "aratakiitto" => Body::Male,
        "prune" | "nahida" | "iansan" | "aino" | "diona" | "dori" | "sayu" | "qiqi" | "yaoyao" | "kachina" | "klee" | "sigewinne" => Body::Loli,
        "durin" | "mitya" | "alyosha" | "bennett" | "xingqiu" | "kaedeharakazuha" | "albedo" | "illuga" | "kinich" | "tighnari" | "dahlia" | "lyney" | "xiao" | "chongyun" | "gorou" | "sethos" | "gaming" | "razor" | "freminet" | "mika" | "shikanoinheizou" | "venti" | "cyno" | "wanderer" | "lohen" => Body::Boy,
        _ => Body::Lady,
    }
}

// --- stacks that run out one by one ---

/// Stacks of a character: whose they are and when each was gained.
#[derive(Clone, Default)]
struct Stacks {
    gained: Vec<(&'static str, At)>,
}

crate::canon_struct!(Stacks { gained });

/// One more stack: with `max` of them it takes the place of the oldest.
pub fn add_stack(sim: &mut Sim, c: usize, key: &'static str, max: usize, dur: i32) {
    let f = sim.f;
    let all = &mut sim.ext::<Stacks>(c).gained;
    if all.iter().filter(|s| s.0 == key).count() >= max {
        let oldest = all.iter().position(|s| s.0 == key).expect("a stack");
        all.remove(oldest);
    }
    all.push((key, At(f)));
    let run_out = |sim: &mut Sim, &(c, key, At(f)): &(usize, &'static str, At)| {
        let all = &mut sim.ext::<Stacks>(c).gained;
        if let Some(i) = all.iter().position(|s| s.0 == key && s.1.0 == f) {
            all.remove(i);
        }
    };
    sim.queue_char_task(c, (c, key, At(f)), run_out, dur);
}

/// How many stacks there are now.
pub fn stacks(sim: &Sim, c: usize, key: &str) -> usize {
    sim.ext_ref::<Stacks>(c).map_or(0, |s| s.gained.iter().filter(|s| s.0 == key).count())
}

// --- кадры ---

/// Все действия после `n` кадров.
pub fn abil(n: i32) -> Frames {
    frames_all(n)
}

/// Обычная атака: всё через `n`, но прицел, навык, взрыв, рывок, прыжок и смена — с попадания.
pub fn normal_cancel(hitmark: i32, n: i32) -> Frames {
    let mut t = frames_all(n);
    for a in [Action::Aim, Action::Skill, Action::Burst, Action::Dash, Action::Jump, Action::Swap] {
        t[a as usize] = hitmark;
    }
    t
}

pub fn set(mut t: Frames, a: Action, n: i32) -> Frames {
    t[a as usize] = n;
    t
}

pub fn atk_spd_adjust(f: i32, atkspd: f64) -> i32 {
    let a = atkspd.min(0.6);
    f - (a.min(0.1 + (a - 0.1) / 2.0) * f as f64) as i32
}

/// Кадры обычной атаки: по текущему удару и скорости атаки на момент начала.
pub fn attack_info(sim: &Sim, c: usize, table: &[Frames], animation_length: i32, can_queue_after: i32) -> ActionInfo {
    let n = sim.chars[c].normal_counter as usize;
    let spd = sim.char_stat(c, st::ATKSPD).pin();
    let t = table[n];
    ActionInfo::new((t, spd), |_, a, (t, spd)| atk_spd_adjust(t[a as usize], *spd), animation_length, can_queue_after, AnimState::NormalAttack)
}

/// То же с замахом: он прибавляется уже после скорости атаки.
pub fn attack_info_windup(sim: &Sim, c: usize, table: &[Frames], hitmark: i32, windup: i32) -> ActionInfo {
    let n = sim.chars[c].normal_counter as usize;
    let spd = sim.char_stat(c, st::ATKSPD).pin();
    let t = table[n];
    ActionInfo::new(
        (t, spd, windup),
        |_, a, (t, spd, w)| atk_spd_adjust(t[a as usize], *spd) + w,
        t[Action::Invalid as usize] + windup,
        hitmark + windup,
        AnimState::NormalAttack,
    )
}

/// Кадры умения, сдвинутые на `offset`.
pub fn abil_info_offset(t: Frames, can_queue_after: i32, offset: i32, state: AnimState) -> ActionInfo {
    ActionInfo::new((t, offset), |_, a, (t, o)| t[a as usize] + o, t[Action::Invalid as usize] + offset, can_queue_after + offset, state)
}

/// Таблица: все действия через `n`, перечисленные — через свои кадры.
pub fn table(n: i32, v: &[(Action, i32)]) -> Frames {
    v.iter().fold(abil(n), |t, &(a, n)| set(t, a, n))
}

/// Whether the character has these upgrades: yes, unless the config turns them off.
pub fn hexerei(p: &BTreeMap<String, i64>) -> bool {
    upgraded(p, HEXEREI)
}
pub fn revelation(p: &BTreeMap<String, i64>) -> bool {
    upgraded(p, REVELATION)
}

pub fn abil_info(t: Frames, can_queue_after: i32, state: AnimState) -> ActionInfo {
    ActionInfo::from_table(t, t[Action::Invalid as usize], can_queue_after, state)
}

// --- hits ---

/// A hit with the values most hits share: 25 of gauge, no ICD.
pub fn hit(c: usize, abil: impl Into<String>, attack_tag: u8, element: Element, mult: f64) -> AttackInfo {
    AttackInfo {
        actor: c,
        abil: abil.into(),
        attack_tag,
        icd_tag: icd::TAG_NONE,
        icd_group: icd::GROUP_DEFAULT,
        element,
        durability: 25.0,
        mult: num(mult),
        ..Default::default()
    }
}

/// Normal attack hit of a melee weapon; `halt` is the hitlag in seconds.
pub fn melee_hit(c: usize, n: usize, strike_type: StrikeType, mult: f64, halt: f64) -> AttackInfo {
    AttackInfo {
        icd_tag: icd::TAG_NORMAL_ATTACK,
        strike_type,
        hitlag_factor: 0.01,
        hitlag_halt_frames: halt * 60.0,
        can_be_defense_halted: true,
        ..hit(c, format!("Normal {n}"), tag::NORMAL, Element::Physical, mult)
    }
}

/// The share of a ring from which a hit with this reach gets to the enemy. gcsim takes a random point of the ring, here
/// every enemy is hit with this chance.
pub fn ring_share(at: Point, (from, to): (f64, f64), enemy: Point, reach: f64) -> f64 {
    const N: i32 = 400;
    let near = (0..N).filter(|&k| {
        let r = (from * from + (k as f64 + 0.5) / N as f64 * (to * to - from * from)).sqrt();
        // the golden angle spreads the points evenly
        let a = k as f64 * 2.399963229728653;
        let (x, y) = (at.x + r * a.cos() - enemy.x, at.y + r * a.sin() - enemy.y);
        x * x + y * y <= reach * reach
    });
    near.count() as f64 / N as f64
}

/// Queues the hit on the character's own time, which hitlag stops; stats are taken at the hit.
pub fn queue_own_hit(sim: &mut Sim, c: usize, ai: AttackInfo, ap: AttackPattern, delay: i32, cbs: Vec<Option<CbFn>>) {
    sim.queue_char_task(c, (ai, ap, cbs), |sim, (ai, ap, cbs)| sim.queue_attack(ai.clone(), ap.clone(), 0, 0, cbs.clone()), delay);
}

// --- формы атак ---

pub const PLAYER: Pos = Pos::Target(TargetRef::Player);

/// An arrow at the enemy.
pub fn arrow(sim: &Sim) -> AttackPattern {
    sim.combat.box_hit(PLAYER, sim.primary(), Some(pt(0.0, -0.5)), 0.1, 1.0)
}

pub fn pt(x: f64, y: f64) -> Point {
    super::geom::pt(x, y)
}

impl Sim {
    pub fn circle_on_player(&self, offset: Option<Point>, r: f64) -> AttackPattern {
        self.combat.circle_on_target(PLAYER, offset, r)
    }
    pub fn box_on_player(&self, offset: Option<Point>, w: f64, h: f64) -> AttackPattern {
        self.combat.box_on_target(PLAYER, offset, w, h)
    }
    pub fn primary(&self) -> Pos {
        Pos::Target(self.combat.primary_target())
    }
    /// Множитель таланта по таблице (уровень — индекс).
    pub fn tal(&self, t: &[f64], lvl: i64) -> f64 {
        t[lvl as usize]
    }
}
