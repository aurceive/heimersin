// Сгенерировано tools/gcsim/gen_gcsim.py из данных gcsim; не править руками.

//! Метки и группы ICD gcsim: таймер сброса, последовательности нанесения стихии и урона.

pub const ICD_TAGS: [&str; 94] = [
    "ICDTagNone",
    "ICDTagAinoBurstMoonHit",
    "ICDTagAnastasyaHonorNA",
    "ICDTagBloomDamage",
    "ICDTagBountifulCoreDamage",
    "ICDTagBurgeonDamage",
    "ICDTagBurningDamage",
    "ICDTagCharlotteKamera",
    "ICDTagCharlotteMark",
    "ICDTagChascaBurst",
    "ICDTagChascaShadowhunt",
    "ICDTagChascaShining",
    "ICDTagChascaTap",
    "ICDTagChioriSkill",
    "ICDTagCitlaliFrostfallStorm",
    "ICDTagCitlaliSpiritVessel",
    "ICDTagColleiSprout",
    "ICDTagCynoBolt",
    "ICDTagDash",
    "ICDTagDoriC2",
    "ICDTagDoriChargingStation",
    "ICDTagDurinBurstBlack",
    "ICDTagDurinBurstTornado",
    "ICDTagDurinBurstWhite",
    "ICDTagECDamage",
    "ICDTagElementalArt",
    "ICDTagElementalArtAnemo",
    "ICDTagElementalArtCryo",
    "ICDTagElementalArtElectro",
    "ICDTagElementalArtHold",
    "ICDTagElementalArtHydro",
    "ICDTagElementalArtPyro",
    "ICDTagElementalBurst",
    "ICDTagElementalBurstAnemo",
    "ICDTagElementalBurstCryo",
    "ICDTagElementalBurstElectro",
    "ICDTagElementalBurstHydro",
    "ICDTagElementalBurstPyro",
    "ICDTagEmilieLumidouce",
    "ICDTagExtraAttack",
    "ICDTagFurinaChevalmarin",
    "ICDTagFurinaUsher",
    "ICDTagHyperbloomDamage",
    "ICDTagIfaSedationMark",
    "ICDTagIfaSkill",
    "ICDTagJahodaCons",
    "ICDTagKinichLoopShot",
    "ICDTagKinichScalespikerCannon",
    "ICDTagKleeFireDamage",
    "ICDTagLanyanRingAttack",
    "ICDTagLanyanRingAttackMix",
    "ICDTagLisaElectro",
    "ICDTagLyneyEndBoom",
    "ICDTagLyneyEndBoomEnhanced",
    "ICDTagMavuikaFlamestrider",
    "ICDTagMonaWaterDamage",
    "ICDTagNahidaC6",
    "ICDTagNahidaSkill",
    "ICDTagNeuvilletteC6",
    "ICDTagNilouTranquilityAura",
    "ICDTagNormalAttack",
    "ICDTagOdetteDanceDuo",
    "ICDTagOroronElmentalBurst",
    "ICDTagOverloadDamage",
    "ICDTagQiqiElementalArt",
    "ICDTagSandroneBeam",
    "ICDTagSandroneExtraAttackLaser",
    "ICDTagSandroneExtraAttackSweepingFire",
    "ICDTagShatter",
    "ICDTagSkirkCons",
    "ICDTagSuperconductDamage",
    "ICDTagSwirlCryo",
    "ICDTagSwirlElectro",
    "ICDTagSwirlHydro",
    "ICDTagSwirlPyro",
    "ICDTagTartagliaRiptideFlash",
    "ICDTagTravelerBlazingThreshold",
    "ICDTagTravelerCryoIcicle",
    "ICDTagTravelerDewdrop",
    "ICDTagTravelerEnhancedCA",
    "ICDTagTravelerHoldDMG",
    "ICDTagTravelerScorchingThreshold",
    "ICDTagTravelerWakeOfEarth",
    "ICDTagVaresaCombatCycle",
    "ICDTagVarkaExtraAttackElem",
    "ICDTagVarkaExtraAttackWind",
    "ICDTagVarkaNormalAttackElem",
    "ICDTagVarkaNormalAttackWind",
    "ICDTagWandererA4",
    "ICDTagWandererC6",
    "ICDTagXilonenSkate",
    "ICDTagYanfeiFire",
    "ICDTagYelanBreakthrough",
    "ICDTagYelanBurst",
];

pub const TAG_NONE: u16 = 0;
pub const TAG_AINO_BURST_MOON_HIT: u16 = 1;
pub const TAG_ANASTASYA_HONOR_NA: u16 = 2;
pub const TAG_BLOOM_DAMAGE: u16 = 3;
pub const TAG_BOUNTIFUL_CORE_DAMAGE: u16 = 4;
pub const TAG_BURGEON_DAMAGE: u16 = 5;
pub const TAG_BURNING_DAMAGE: u16 = 6;
pub const TAG_CHARLOTTE_KAMERA: u16 = 7;
pub const TAG_CHARLOTTE_MARK: u16 = 8;
pub const TAG_CHASCA_BURST: u16 = 9;
pub const TAG_CHASCA_SHADOWHUNT: u16 = 10;
pub const TAG_CHASCA_SHINING: u16 = 11;
pub const TAG_CHASCA_TAP: u16 = 12;
pub const TAG_CHIORI_SKILL: u16 = 13;
pub const TAG_CITLALI_FROSTFALL_STORM: u16 = 14;
pub const TAG_CITLALI_SPIRIT_VESSEL: u16 = 15;
pub const TAG_COLLEI_SPROUT: u16 = 16;
pub const TAG_CYNO_BOLT: u16 = 17;
pub const TAG_DASH: u16 = 18;
pub const TAG_DORI_C2: u16 = 19;
pub const TAG_DORI_CHARGING_STATION: u16 = 20;
pub const TAG_DURIN_BURST_BLACK: u16 = 21;
pub const TAG_DURIN_BURST_TORNADO: u16 = 22;
pub const TAG_DURIN_BURST_WHITE: u16 = 23;
pub const TAG_EC_DAMAGE: u16 = 24;
pub const TAG_ELEMENTAL_ART: u16 = 25;
pub const TAG_ELEMENTAL_ART_ANEMO: u16 = 26;
pub const TAG_ELEMENTAL_ART_CRYO: u16 = 27;
pub const TAG_ELEMENTAL_ART_ELECTRO: u16 = 28;
pub const TAG_ELEMENTAL_ART_HOLD: u16 = 29;
pub const TAG_ELEMENTAL_ART_HYDRO: u16 = 30;
pub const TAG_ELEMENTAL_ART_PYRO: u16 = 31;
pub const TAG_ELEMENTAL_BURST: u16 = 32;
pub const TAG_ELEMENTAL_BURST_ANEMO: u16 = 33;
pub const TAG_ELEMENTAL_BURST_CRYO: u16 = 34;
pub const TAG_ELEMENTAL_BURST_ELECTRO: u16 = 35;
pub const TAG_ELEMENTAL_BURST_HYDRO: u16 = 36;
pub const TAG_ELEMENTAL_BURST_PYRO: u16 = 37;
pub const TAG_EMILIE_LUMIDOUCE: u16 = 38;
pub const TAG_EXTRA_ATTACK: u16 = 39;
pub const TAG_FURINA_CHEVALMARIN: u16 = 40;
pub const TAG_FURINA_USHER: u16 = 41;
pub const TAG_HYPERBLOOM_DAMAGE: u16 = 42;
pub const TAG_IFA_SEDATION_MARK: u16 = 43;
pub const TAG_IFA_SKILL: u16 = 44;
pub const TAG_JAHODA_CONS: u16 = 45;
pub const TAG_KINICH_LOOP_SHOT: u16 = 46;
pub const TAG_KINICH_SCALESPIKER_CANNON: u16 = 47;
pub const TAG_KLEE_FIRE_DAMAGE: u16 = 48;
pub const TAG_LANYAN_RING_ATTACK: u16 = 49;
pub const TAG_LANYAN_RING_ATTACK_MIX: u16 = 50;
pub const TAG_LISA_ELECTRO: u16 = 51;
pub const TAG_LYNEY_END_BOOM: u16 = 52;
pub const TAG_LYNEY_END_BOOM_ENHANCED: u16 = 53;
pub const TAG_MAVUIKA_FLAMESTRIDER: u16 = 54;
pub const TAG_MONA_WATER_DAMAGE: u16 = 55;
pub const TAG_NAHIDA_C6: u16 = 56;
pub const TAG_NAHIDA_SKILL: u16 = 57;
pub const TAG_NEUVILLETTE_C6: u16 = 58;
pub const TAG_NILOU_TRANQUILITY_AURA: u16 = 59;
pub const TAG_NORMAL_ATTACK: u16 = 60;
pub const TAG_ODETTE_DANCE_DUO: u16 = 61;
pub const TAG_ORORON_ELMENTAL_BURST: u16 = 62;
pub const TAG_OVERLOAD_DAMAGE: u16 = 63;
pub const TAG_QIQI_ELEMENTAL_ART: u16 = 64;
pub const TAG_SANDRONE_BEAM: u16 = 65;
pub const TAG_SANDRONE_EXTRA_ATTACK_LASER: u16 = 66;
pub const TAG_SANDRONE_EXTRA_ATTACK_SWEEPING_FIRE: u16 = 67;
pub const TAG_SHATTER: u16 = 68;
pub const TAG_SKIRK_CONS: u16 = 69;
pub const TAG_SUPERCONDUCT_DAMAGE: u16 = 70;
pub const TAG_SWIRL_CRYO: u16 = 71;
pub const TAG_SWIRL_ELECTRO: u16 = 72;
pub const TAG_SWIRL_HYDRO: u16 = 73;
pub const TAG_SWIRL_PYRO: u16 = 74;
pub const TAG_TARTAGLIA_RIPTIDE_FLASH: u16 = 75;
pub const TAG_TRAVELER_BLAZING_THRESHOLD: u16 = 76;
pub const TAG_TRAVELER_CRYO_ICICLE: u16 = 77;
pub const TAG_TRAVELER_DEWDROP: u16 = 78;
pub const TAG_TRAVELER_ENHANCED_CA: u16 = 79;
pub const TAG_TRAVELER_HOLD_DMG: u16 = 80;
pub const TAG_TRAVELER_SCORCHING_THRESHOLD: u16 = 81;
pub const TAG_TRAVELER_WAKE_OF_EARTH: u16 = 82;
pub const TAG_VARESA_COMBAT_CYCLE: u16 = 83;
pub const TAG_VARKA_EXTRA_ATTACK_ELEM: u16 = 84;
pub const TAG_VARKA_EXTRA_ATTACK_WIND: u16 = 85;
pub const TAG_VARKA_NORMAL_ATTACK_ELEM: u16 = 86;
pub const TAG_VARKA_NORMAL_ATTACK_WIND: u16 = 87;
pub const TAG_WANDERER_A4: u16 = 88;
pub const TAG_WANDERER_C6: u16 = 89;
pub const TAG_XILONEN_SKATE: u16 = 90;
pub const TAG_YANFEI_FIRE: u16 = 91;
pub const TAG_YELAN_BREAKTHROUGH: u16 = 92;
pub const TAG_YELAN_BURST: u16 = 93;

pub const ICD_GROUPS: [&str; 70] = [
    "ICDGroupDefault",
    "ICDGroupPoleExtraAttack",
    "ICDGroupReactionA",
    "ICDGroupReactionB",
    "ICDGroupBurning",
    "ICDGroupAinoBurstMoonHit",
    "ICDGroupAlhaithamExtraAttack",
    "ICDGroupAlhaithamProjectionAttack",
    "ICDGroupAlyoshaBurst",
    "ICDGroupAmber",
    "ICDGroupAnastasyaHonorNA",
    "ICDGroupAnastasyaSkill",
    "ICDGroupArlecchinoElementalArt",
    "ICDGroupAyakaExtraAttack",
    "ICDGroupBaizhuC2",
    "ICDGroupCharlotteKamera",
    "ICDGroupCharlotteMark",
    "ICDGroupChascaBurst",
    "ICDGroupChascaShadowhunt",
    "ICDGroupChascaShining",
    "ICDGroupChascaTap",
    "ICDGroupChevreuseBurstMines",
    "ICDGroupChioriSkill",
    "ICDGroupCitlaliFrostfallStorm",
    "ICDGroupClorindeElementalArt",
    "ICDGroupColleiBurst",
    "ICDGroupCynoBolt",
    "ICDGroupDiluc",
    "ICDGroupDoriBurst",
    "ICDGroupDurinBurstBlack",
    "ICDGroupDurinBurstWhite",
    "ICDGroupDurinSkill",
    "ICDGroupEmilieLumidouce",
    "ICDGroupEscoffierSkill",
    "ICDGroupFischl",
    "ICDGroupFurinaSalonSolitaire",
    "ICDGroupIfaSedationMark",
    "ICDGroupIfaSkillHit",
    "ICDGroupJahodaBurst",
    "ICDGroupJahodaCons",
    "ICDGroupKinichLoopShot",
    "ICDGroupKinichScalespikerCannon",
    "ICDGroupLanyanRingAttack",
    "ICDGroupLanyanRingAttackMix",
    "ICDGroupLayla",
    "ICDGroupLyneyExtra",
    "ICDGroupMizukiSkill",
    "ICDGroupNahidaSkill",
    "ICDGroupNaviaBurst",
    "ICDGroupNilou",
    "ICDGroupOdetteDanceDuo",
    "ICDGroupOroronElementalBurst",
    "ICDGroupSandroneSweepingFire",
    "ICDGroupSigewinne",
    "ICDGroupSigewinneBurst",
    "ICDGroupTighnari",
    "ICDGroupTravelerBurst",
    "ICDGroupTravelerCryoIcicle",
    "ICDGroupTravelerDewdrop",
    "ICDGroupValeriyBurst",
    "ICDGroupVenti",
    "ICDGroupVesnaSkill",
    "ICDGroupWandererA4",
    "ICDGroupWandererC6",
    "ICDGroupXiaoDash",
    "ICDGroupYaeCharged",
    "ICDGroupYaoyaoRadishBurst",
    "ICDGroupYaoyaoRadishSkill",
    "ICDGroupYelanBreakthrough",
    "ICDGroupYelanBurst",
];

pub const GROUP_DEFAULT: u16 = 0;
pub const GROUP_POLE_EXTRA_ATTACK: u16 = 1;
pub const GROUP_REACTION_A: u16 = 2;
pub const GROUP_REACTION_B: u16 = 3;
pub const GROUP_BURNING: u16 = 4;
pub const GROUP_AINO_BURST_MOON_HIT: u16 = 5;
pub const GROUP_ALHAITHAM_EXTRA_ATTACK: u16 = 6;
pub const GROUP_ALHAITHAM_PROJECTION_ATTACK: u16 = 7;
pub const GROUP_ALYOSHA_BURST: u16 = 8;
pub const GROUP_AMBER: u16 = 9;
pub const GROUP_ANASTASYA_HONOR_NA: u16 = 10;
pub const GROUP_ANASTASYA_SKILL: u16 = 11;
pub const GROUP_ARLECCHINO_ELEMENTAL_ART: u16 = 12;
pub const GROUP_AYAKA_EXTRA_ATTACK: u16 = 13;
pub const GROUP_BAIZHU_C2: u16 = 14;
pub const GROUP_CHARLOTTE_KAMERA: u16 = 15;
pub const GROUP_CHARLOTTE_MARK: u16 = 16;
pub const GROUP_CHASCA_BURST: u16 = 17;
pub const GROUP_CHASCA_SHADOWHUNT: u16 = 18;
pub const GROUP_CHASCA_SHINING: u16 = 19;
pub const GROUP_CHASCA_TAP: u16 = 20;
pub const GROUP_CHEVREUSE_BURST_MINES: u16 = 21;
pub const GROUP_CHIORI_SKILL: u16 = 22;
pub const GROUP_CITLALI_FROSTFALL_STORM: u16 = 23;
pub const GROUP_CLORINDE_ELEMENTAL_ART: u16 = 24;
pub const GROUP_COLLEI_BURST: u16 = 25;
pub const GROUP_CYNO_BOLT: u16 = 26;
pub const GROUP_DILUC: u16 = 27;
pub const GROUP_DORI_BURST: u16 = 28;
pub const GROUP_DURIN_BURST_BLACK: u16 = 29;
pub const GROUP_DURIN_BURST_WHITE: u16 = 30;
pub const GROUP_DURIN_SKILL: u16 = 31;
pub const GROUP_EMILIE_LUMIDOUCE: u16 = 32;
pub const GROUP_ESCOFFIER_SKILL: u16 = 33;
pub const GROUP_FISCHL: u16 = 34;
pub const GROUP_FURINA_SALON_SOLITAIRE: u16 = 35;
pub const GROUP_IFA_SEDATION_MARK: u16 = 36;
pub const GROUP_IFA_SKILL_HIT: u16 = 37;
pub const GROUP_JAHODA_BURST: u16 = 38;
pub const GROUP_JAHODA_CONS: u16 = 39;
pub const GROUP_KINICH_LOOP_SHOT: u16 = 40;
pub const GROUP_KINICH_SCALESPIKER_CANNON: u16 = 41;
pub const GROUP_LANYAN_RING_ATTACK: u16 = 42;
pub const GROUP_LANYAN_RING_ATTACK_MIX: u16 = 43;
pub const GROUP_LAYLA: u16 = 44;
pub const GROUP_LYNEY_EXTRA: u16 = 45;
pub const GROUP_MIZUKI_SKILL: u16 = 46;
pub const GROUP_NAHIDA_SKILL: u16 = 47;
pub const GROUP_NAVIA_BURST: u16 = 48;
pub const GROUP_NILOU: u16 = 49;
pub const GROUP_ODETTE_DANCE_DUO: u16 = 50;
pub const GROUP_ORORON_ELEMENTAL_BURST: u16 = 51;
pub const GROUP_SANDRONE_SWEEPING_FIRE: u16 = 52;
pub const GROUP_SIGEWINNE: u16 = 53;
pub const GROUP_SIGEWINNE_BURST: u16 = 54;
pub const GROUP_TIGHNARI: u16 = 55;
pub const GROUP_TRAVELER_BURST: u16 = 56;
pub const GROUP_TRAVELER_CRYO_ICICLE: u16 = 57;
pub const GROUP_TRAVELER_DEWDROP: u16 = 58;
pub const GROUP_VALERIY_BURST: u16 = 59;
pub const GROUP_VENTI: u16 = 60;
pub const GROUP_VESNA_SKILL: u16 = 61;
pub const GROUP_WANDERER_A4: u16 = 62;
pub const GROUP_WANDERER_C6: u16 = 63;
pub const GROUP_XIAO_DASH: u16 = 64;
pub const GROUP_YAE_CHARGED: u16 = 65;
pub const GROUP_YAOYAO_RADISH_BURST: u16 = 66;
pub const GROUP_YAOYAO_RADISH_SKILL: u16 = 67;
pub const GROUP_YELAN_BREAKTHROUGH: u16 = 68;
pub const GROUP_YELAN_BURST: u16 = 69;

/// Кадры до сброса счётчиков группы.
pub const ICD_RESET: [i32; 70] = [
    150,
    30,
    30,
    30,
    120,
    108,
    120,
    720,
    96,
    60,
    150,
    96,
    600,
    30,
    240,
    240,
    720,
    90,
    90,
    90,
    90,
    180,
    114,
    90,
    60,
    180,
    150,
    300,
    180,
    120,
    90,
    18,
    120,
    90,
    300,
    1800,
    120,
    720,
    900,
    900,
    120,
    72,
    150,
    150,
    180,
    60,
    72,
    60,
    720,
    114,
    180,
    180,
    84,
    120,
    114,
    150,
    480,
    150,
    90,
    120,
    60,
    120,
    60,
    120,
    6,
    30,
    90,
    150,
    18,
    120,
];

/// Множитель стихии по номеру удара в окне.
pub const ICD_ELE: [&[f64]; 70] = [
    &[1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
    &[1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
    &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
    &[1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    &[1.0, 0.0, 0.0, 0.0],
    &[1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    &[1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0],
    &[1.0, 0.0],
    &[1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
    &[1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0],
    &[1.0, 0.0],
    &[1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    &[1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    &[1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    &[1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0],
    &[1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0],
    &[1.0, 0.0, 1.0, 0.0, 1.0, 0.0],
    &[1.0, 0.0],
    &[1.0, 0.0, 1.0, 0.0, 1.0, 0.0],
    &[1.0, 0.0],
    &[1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0],
    &[1.0, 0.0, 0.0, 0.0, 0.0],
    &[1.0, 0.0],
    &[1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    &[1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    &[1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    &[1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0],
    &[1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    &[1.0, 0.0],
    &[1.0, 0.0],
    &[1.0, 0.0, 0.0],
    &[1.0, 0.0],
    &[1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    &[1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0],
    &[1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0],
    &[1.0, 0.0],
    &[1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0],
    &[1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0],
    &[1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0],
    &[1.0, 0.0, 0.0, 0.0],
    &[1.0, 0.0, 0.0, 0.0],
    &[1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
    &[1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
    &[1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0],
    &[1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    &[1.0, 0.0, 0.0, 0.0],
    &[1.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    &[1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
    &[1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0],
    &[1.0, 0.0, 0.0, 0.0],
    &[1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    &[1.0, 0.0],
    &[1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    &[1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    &[1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0],
    &[1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0],
    &[1.0, 0.0, 0.0, 0.0],
    &[1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    &[1.0, 0.0],
    &[1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
    &[1.0, 0.0],
    &[1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    &[1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    &[1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    &[1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    &[1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    &[1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    &[1.0, 0.0, 0.0, 0.0],
    &[1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
];

/// Множитель урона по номеру удара в окне.
pub const ICD_DMG: [&[f64]; 70] = [
    &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
    &[1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    &[1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    &[1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
    &[1.0, 1.0, 1.0, 1.0],
    &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
    &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
    &[1.0, 1.0, 1.0, 1.0],
    &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
    &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
    &[1.0, 1.0],
    &[1.0, 1.0, 1.0, 1.0, 1.0],
    &[1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
    &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
    &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
    &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
    &[1.0, 1.0],
    &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
    &[1.0, 1.0],
    &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
    &[1.0, 1.0, 1.0, 1.0, 1.0],
    &[1.0, 1.0],
    &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
    &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
    &[1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
    &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
    &[1.0, 1.0],
    &[1.0, 1.0],
    &[1.0, 1.0, 1.0],
    &[1.0, 1.0],
    &[1.0, 1.0, 1.0, 1.0, 1.0],
    &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
    &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
    &[1.0, 1.0],
    &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
    &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
    &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
    &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
    &[1.0, 1.0, 1.0, 1.0],
    &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
    &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
    &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
    &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
    &[1.0, 1.0, 1.0, 1.0],
    &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
    &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
    &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
    &[1.0, 1.0, 1.0, 1.0],
    &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
    &[1.0, 1.0],
    &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
    &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
    &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
    &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
    &[1.0, 1.0, 1.0, 1.0],
    &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
    &[1.0, 1.0],
    &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
    &[1.0, 1.0, 1.0, 1.0, 1.0],
    &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
    &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
    &[1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    &[1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
    &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
    &[1.0, 0.0, 0.0, 0.0],
    &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
];
