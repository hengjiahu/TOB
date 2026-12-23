use crate::models::GearSlot;
use eframe::egui;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};

#[derive(Debug, Clone)]
pub struct HeroPreset {
    pub hero_name: &'static str,
    pub trait_name: &'static str,
    pub short_label: &'static str,
    pub icon_url: &'static str,
}

#[derive(Debug, Clone)]
pub struct SkillPreset {
    pub name: &'static str,
    pub icon_url: &'static str,
}

#[derive(Debug, Clone)]
pub struct PassiveSkillPreset {
    pub name: &'static str,
    pub icon_url: &'static str,
    pub default_mod_text: &'static str,
    pub description: &'static str,
}

/// 取得指定英雄對應的所有特性（1~3 個，依 TLIDB 編年史）
pub fn traits_for_hero(hero_name: &str) -> Vec<&'static HeroPreset> {
    HERO_PRESETS
        .iter()
        .filter(|h| h.hero_name == hero_name)
        .collect()
}

/// 取得所有不重複的英雄代表（每位英雄取第一特性作為主頭像）
pub fn unique_heroes() -> Vec<&'static HeroPreset> {
    let mut seen = Vec::new();
    let mut out = Vec::new();
    for h in HERO_PRESETS {
        if !seen.contains(&h.hero_name) {
            seen.push(h.hero_name);
            out.push(h);
        }
    }
    out
}

pub const PASSIVE_SKILL_PRESETS: &[PassiveSkillPreset] = &[
    PassiveSkillPreset { name: "法術增幅", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/UI_SkillIcon_Skill_ElementalEnhance_Icon_128.webp", default_mod_text: "額外 +18% 法術傷害", description: "光環：大幅提升法術額外傷害" },
    PassiveSkillPreset { name: "武器增幅", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/UI_SkillIcon_Skill_Weapon_Icon_128.webp", default_mod_text: "額外 +18% 攻擊傷害", description: "光環：大幅提升武器攻擊額外傷害" },
    PassiveSkillPreset { name: "烈焰充能", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/UI_SkillIcon_Skill_FireAura_Icon_128.webp", default_mod_text: "額外 +16% 火焰傷害", description: "光環：強化火焰輸出與點燃" },
    PassiveSkillPreset { name: "冰寒領域", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/UI_SkillIcon_Skill_IceAura_Icon_128.webp", default_mod_text: "額外 +16% 冰冷傷害", description: "光環：強化冰冷傷害與冰結" },
    PassiveSkillPreset { name: "電能轉化", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/UI_SkillIcon_Skill_LightingAura_Icon_128.webp", default_mod_text: "額外 +16% 閃電傷害", description: "光環：強化閃電傷害與感電" },
    PassiveSkillPreset { name: "腐蝕增幅", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/UI_SkillIcon_Skill_ChaosEnhance_Icon_128.webp", default_mod_text: "額外 +18% 腐蝕傷害", description: "光環：強化腐蝕與凋零輸出" },
    PassiveSkillPreset { name: "精準投射", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/UI_SkillIcon_Skill_PreciseProjectile_Icon_128.webp", default_mod_text: "額外 +18% 傷害", description: "光環：強化投射物傷害與速度" },
    PassiveSkillPreset { name: "疾速", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/UI_SkillIcon_Skill_Haste_Icon_128.webp", default_mod_text: "+20% 攻擊與施法速度", description: "光環：提升攻擊、施法與移動速度" },
    PassiveSkillPreset { name: "狂猛", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/UI_SkillIcon_Skill_Rabid_Icon_128.webp", default_mod_text: "+18% 攻擊速度", description: "光環：提升攻速與近戰手感" },
    PassiveSkillPreset { name: "暴虐", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/UI_Skill_AttackEnhance_Icon_128.webp", default_mod_text: "額外 +16% 物理傷害", description: "光環：強化物理與攻擊輸出" },
    PassiveSkillPreset { name: "深層苦痛", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/UI_SkillIcon_Skill_DeepPain_Icon_128.webp", default_mod_text: "敵人承受 +14% 傷害", description: "光環：放大異常狀態與持續傷害" },
    PassiveSkillPreset { name: "銳利貫注", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Skill_PhysicalBless_128.webp", default_mod_text: "附加 30 - 60 點物理傷害", description: "貫注：附加物理點傷與破甲" },
    PassiveSkillPreset { name: "寒冰貫注", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Skill_IceBless_128.webp", default_mod_text: "附加 30 - 60 點冰冷傷害", description: "貫注：附加冰冷點傷" },
    PassiveSkillPreset { name: "雷霆貫注", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Skill_ThunderBless_128.webp", default_mod_text: "附加 20 - 80 點閃電傷害", description: "貫注：附加閃電點傷" },
    PassiveSkillPreset { name: "靈敏", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/UI_SkillIcon_Skill_Agility_Icon_128.webp", default_mod_text: "+50% 暴擊值", description: "光環：提升閃避與暴擊穩定度" },
    PassiveSkillPreset { name: "激進號令", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/UI_Skill_MinionEnhance_Icon_128.webp", default_mod_text: "額外 +15% 傷害", description: "光環：強化召喚物與友軍輸出" },
    PassiveSkillPreset { name: "元素抵抗", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/UI_SkillIcon_Skill_ElementalResistance_Icon_128.webp", default_mod_text: "", description: "防禦光環：大幅提升元素抗性與抗性上限" },
    PassiveSkillPreset { name: "能量壁壘", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/UI_SkillIcon_Skill_EnergyFort_Icon_128.webp", default_mod_text: "", description: "防禦光環：提升最大護盾與充能" },
    PassiveSkillPreset { name: "魔源", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/UI_SkillIcon_Skill_SourceOfMana_Icon_128.webp", default_mod_text: "", description: "輔助光環：提供魔力回復與封印補償" },
    PassiveSkillPreset { name: "召喚火焰之靈", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/UI_SkillIcon_Skill_SummonFireElement_Icon_128.webp", default_mod_text: "+45% 火焰傷害", description: "魔靈：常駐魔靈增益，提供火焰增傷" },
];

#[derive(Debug, Clone)]
pub struct SupportPreset {
    pub name: &'static str,
    pub icon_url: &'static str,
    pub default_more_pct: f64,
    pub description: &'static str,
}

#[derive(Debug, Clone)]
pub struct GearPreset {
    pub name: &'static str,
    pub slot: GearSlot,
    #[allow(dead_code)]
    pub rarity_label: &'static str,
    pub is_two_handed: bool,
    pub base_type: &'static str,
    pub icon_url: &'static str,
    pub default_affixes: &'static [&'static str],
}

/// 武器基底分類（名稱, 是否為雙手武器）
pub const WEAPON_BASE_TYPES: &[(&str, bool)] = &[
    ("單手劍", false),
    ("法杖", false),
    ("單手錘", false),
    ("單手斧", false),
    ("爪", false),
    ("匕首", false),
    ("手槍", false),
    ("靈杖", false),
    ("單手權杖", false),
    ("雙手劍", true),
    ("雙手斧", true),
    ("雙手錘", true),
    ("弓", true),
    ("弩", true),
    ("火槍", true),
    ("火砲", true),
    ("錫杖", true),
    ("長杖", true),
];

/// 渴血裝備（Vorax Limb）專屬縫合詞綴範本（階級, 名稱, 詞綴）
pub const VORAX_AFFIX_TEMPLATES: &[(&str, &str, &str)] = &[
    ("至臻器官", "額外 +18% 元素傷害", "額外 +18% 元素傷害"),
    ("至臻器官", "額外 +16% 傷害", "額外 +16% 傷害"),
    ("至臻器官", "敵人承受 +14% 傷害", "敵人承受 +14% 傷害"),
    ("至臻器官", "+20% 元素抗性穿透", "+20% 元素抗性穿透"),
    ("至臻器官", "+16% 雙倍傷害機率", "+16% 雙倍傷害機率"),
    ("至臻器官", "額外 +14% 攻擊與施法速度", "額外 +14% 攻擊與施法速度"),
    ("至臻器官", "+70% 暴擊傷害", "+70% 暴擊傷害"),
    ("至臻器官", "+100% 暴擊值", "+100% 暴擊值"),
    ("傳奇核心", "核心器官：額外 +24% 傷害", "額外 +24% 傷害"),
    ("傳奇核心", "核心器官：敵人承受 +18% 傷害", "敵人承受 +18% 傷害"),
    ("傳奇核心", "核心器官：+22% 雙倍傷害機率", "+22% 雙倍傷害機率"),
    ("傳奇核心", "核心器官：附加 45 - 90 點元素傷害", "附加 45 - 90 點元素傷害"),
    ("畸化侵蝕", "畸化進階：額外 +10% 傷害", "額外 +10% 傷害"),
    ("畸化侵蝕", "畸化進階：+12% 元素抗性穿透", "+12% 元素抗性穿透"),
];

#[derive(Debug, Clone)]
pub struct MemoryPreset {
    pub level: u32,
    pub name: &'static str,
    pub description: &'static str,
    pub default_affixes: &'static [&'static str],
}

#[derive(Debug, Clone)]
pub struct AffixTemplate {
    pub category: &'static str,
    pub label: &'static str,
    pub mod_text: &'static str,
}

pub const HERO_PRESETS: &[HeroPreset] = &[
    HeroPreset { hero_name: "狂人 雷恩", trait_name: "怒火", short_label: "雷恩·怒火", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Portrait/Rehan/UI_Portrait_Rehan_01_128.webp" },
    HeroPreset { hero_name: "狂人 雷恩", trait_name: "怒影", short_label: "雷恩·怒影", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Portrait/Rehan/UI_Portrait_Rehan_02_128.webp" },
    HeroPreset { hero_name: "聖槍 卡里諾", trait_name: "榮光遊俠", short_label: "卡里諾·榮光", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Portrait/Carino/UI_Portrait_Carino_01_128.webp" },
    HeroPreset { hero_name: "聖槍 卡里諾", trait_name: "致命掠影", short_label: "卡里諾·掠影", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Portrait/Carino/UI_Portrait_Carino_02_128.webp" },
    HeroPreset { hero_name: "聖槍 卡里諾", trait_name: "戰火狂徒", short_label: "卡里諾·戰火", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Portrait/Carino/UI_Portrait_Carino_03_128.webp" },
    HeroPreset { hero_name: "貓眼 艾瑞卡", trait_name: "疾風追獵", short_label: "艾瑞卡·疾風", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Portrait/Erika/UI_Portrait_Erika_01_128.webp" },
    HeroPreset { hero_name: "貓眼 艾瑞卡", trait_name: "電光貓影", short_label: "艾瑞卡·電光", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Portrait/Erika/UI_Portrait_Erika_02_128.webp" },
    HeroPreset { hero_name: "貓眼 艾瑞卡", trait_name: "尋仇之刺", short_label: "艾瑞卡·尋仇", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Portrait/Erika/UI_Portrait_Erika_03_128.webp" },
    HeroPreset { hero_name: "逃脫者 賓", trait_name: "爆破新星", short_label: "賓·爆破", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Portrait/Bing/UI_Portrait_Bing_01_128.webp" },
    HeroPreset { hero_name: "逃脫者 賓", trait_name: "創想鬼才", short_label: "賓·創想", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Portrait/Bing/UI_Portrait_Bing_02_128.webp" },
    HeroPreset { hero_name: "冰燄 吉瑪", trait_name: "冰火融合", short_label: "吉瑪·冰火", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Portrait/Gemma/UI_Portrait_Gemma_01_128.webp" },
    HeroPreset { hero_name: "冰燄 吉瑪", trait_name: "冰結之心", short_label: "吉瑪·冰結", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Portrait/Gemma/UI_Portrait_Gemma_02_128.webp" },
    HeroPreset { hero_name: "冰燄 吉瑪", trait_name: "歡愉之焰", short_label: "吉瑪·歡愉", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Portrait/Gemma/UI_Portrait_Gemma_03_128.webp" },
    HeroPreset { hero_name: "神諭者 希雅", trait_name: "眾神之偉智", short_label: "希雅·偉智", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Portrait/Thea/UI_Portrait_Thea_01_128.webp" },
    HeroPreset { hero_name: "神諭者 希雅", trait_name: "眾神之化身", short_label: "希雅·化身", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Portrait/Thea/UI_Portrait_Thea_02_128.webp" },
    HeroPreset { hero_name: "神諭者 希雅", trait_name: "瀆神", short_label: "希雅·瀆神", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Portrait/Thea/UI_Portrait_Thea_03_128.webp" },
    HeroPreset { hero_name: "時空見證者 尤加", trait_name: "時空幻象", short_label: "尤加·幻象", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Portrait/Youga/UI_Portrait_Youga_01_128.webp" },
    HeroPreset { hero_name: "時空見證者 尤加", trait_name: "時空流逝", short_label: "尤加·流逝", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Portrait/Youga/UI_Portrait_Youga_02_128.webp" },
    HeroPreset { hero_name: "時空見證者 尤加", trait_name: "最終之人", short_label: "尤加·最終", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Portrait/Youga/UI_Portrait_Youga_03_128.webp" },
    HeroPreset { hero_name: "指揮官 莫托", trait_name: "號令徵召", short_label: "莫托·號令", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Portrait/Moto/UI_Portrait_Moto_01_128.webp" },
    HeroPreset { hero_name: "指揮官 莫托", trait_name: "衝鋒徵召", short_label: "莫托·衝鋒", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Portrait/Moto/UI_Portrait_Moto_02_128.webp" },
    HeroPreset { hero_name: "光曜 羅莎", trait_name: "聖庭戰車", short_label: "羅莎·戰車", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Portrait/Rosa/UI_Portrait_Rosa_01_128.webp" },
    HeroPreset { hero_name: "光曜 羅莎", trait_name: "無垢之刃", short_label: "羅莎·無垢", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Portrait/Rosa/UI_Portrait_Rosa_02_128.webp" },
    HeroPreset { hero_name: "遺世魔靈 伊瑞斯", trait_name: "生長的微風", short_label: "伊瑞斯·微風", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Portrait/Iris/UI_Portrait_Iris_01_128.webp" },
    HeroPreset { hero_name: "遺世魔靈 伊瑞斯", trait_name: "守望的暖風", short_label: "伊瑞斯·暖風", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Portrait/Iris/UI_Portrait_Iris_02_128.webp" },
    HeroPreset { hero_name: "汐語 賽琳娜", trait_name: "與海潮同歌", short_label: "賽琳娜·海潮", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Portrait/Selena/UI_Portrait_Selena_01_128.webp" },
    HeroPreset { hero_name: "汐語 賽琳娜", trait_name: "與深海共舞", short_label: "賽琳娜·深海", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Portrait/Selena/UI_Portrait_Selena_02_128.webp" },
    HeroPreset { hero_name: "藥香師 賽琪", trait_name: "甘草前調", short_label: "賽琪·甘草", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Portrait/Sage/UI_Portrait_Sage_01_128.webp" },
];

pub const SKILL_PRESETS: &[SkillPreset] = &[
    // 火焰 (10)
    SkillPreset { name: "裂變火球", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Skill_Fireball_128.webp" },
    SkillPreset { name: "灰燼之鎚", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Skill_Emberslam_128.webp" },
    SkillPreset { name: "炮轟", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Skill_Strafe_128.webp" },
    SkillPreset { name: "標記箭雨", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/UI_Skill_MarkerArrow_Icon_128.webp" },
    SkillPreset { name: "火箭跳", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Skill_RocketJump_128.webp" },
    SkillPreset { name: "烈焰斬", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Skill_FlameSlash_128.webp" },
    SkillPreset { name: "燃燒射擊", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/UI_SkillIcon_Skill_FireShoot_Icon_128.webp" },
    SkillPreset { name: "烈焰之徑", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Skill_FlameRoad_128.webp" },
    SkillPreset { name: "聚焰之核", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/UI_SkillIcon_Skill_FirePile_Icon_128.webp" },
    SkillPreset { name: "灼熱射線", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/UI_SkillIcon_Skill_FireRay_Icon_128.webp" },
    // 冰冷 (10)
    SkillPreset { name: "寒冰射擊", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Skill_Iceshot_128.webp" },
    SkillPreset { name: "寒霜破擊", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Skill_IceCrash_128.webp" },
    SkillPreset { name: "冰凌斬", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Skill_FrostSlash_128.webp" },
    SkillPreset { name: "碎冰刺擊", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Skill_FrostStab_128.webp" },
    SkillPreset { name: "寒冰盾", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Skill_IceShield_128.webp" },
    SkillPreset { name: "暴風雪", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Skill_Blizzard_128.webp" },
    SkillPreset { name: "冰環術", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Skill_IceRing_128.webp" },
    SkillPreset { name: "冰錐術", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Skill_ConeOfCold_128.webp" },
    SkillPreset { name: "寒霜地面", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Skill_IceArea_128.webp" },
    SkillPreset { name: "寒冰傳送", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Skill_IceBlink_128.webp" },
    // 閃電 (7)
    SkillPreset { name: "充能猛擊", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Skill_ChargedSmash_128.webp" },
    SkillPreset { name: "閃電射擊", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/UI_SkillIcon_Skill_LightningShoot_Icon_128.webp" },
    SkillPreset { name: "電光彈", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Skill_LightningBullet_128.webp" },
    SkillPreset { name: "雷雲放射", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Skill_Nimbus_128.webp" },
    SkillPreset { name: "閃電鏈", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Skill_LightningChain_128.webp" },
    SkillPreset { name: "電火花", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Skill_SparkBullet_128.webp" },
    SkillPreset { name: "閃電風暴", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Skill_ThunderStorm_128.webp" },
    // 物理 (10)
    SkillPreset { name: "躍擊", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Skill_Leapslam_128.webp" },
    SkillPreset { name: "旋風斬", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Skill_Cyclone_128.webp" },
    SkillPreset { name: "專注斬", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Skill_FocusedStrike_128.webp" },
    SkillPreset { name: "暴走巨刃", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Skill_ViolentSweep_128.webp" },
    SkillPreset { name: "雙重突刺", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Skill_DoubleStab_128.webp" },
    SkillPreset { name: "分裂射擊", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Skill_SplitArrow_128.webp" },
    SkillPreset { name: "不竭彈雨", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/UI_SkillIcon_Skill_ChargedRainOfBullets_Icon_128.webp" },
    SkillPreset { name: "野蠻衝鋒", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Skill_SavageCharge_128.webp" },
    SkillPreset { name: "五彩魔矢", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Skill_Prismaticbolt_128.webp" },
    SkillPreset { name: "環繞飛刃", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/UI_SKill_DiffusionBlade_Icon_128.webp" },
    // 腐蝕 (8)
    SkillPreset { name: "凋零刺擊", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Skill_ViperStab_128.webp" },
    SkillPreset { name: "侵蝕彈", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Skill_PoisonBullet_128.webp" },
    SkillPreset { name: "侵蝕投擲", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Skill_VenomThrow_128.webp" },
    SkillPreset { name: "暗影彈", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Skill_Shadowbolt_128.webp" },
    SkillPreset { name: "暗影之沼", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Skill_Shadowswamp_128.webp" },
    SkillPreset { name: "暗影衝刺", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/UI_SkillIcon_Skill_ShadowDash_Icon_128.webp" },
    SkillPreset { name: "攝念奪識", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Skill_LifeLeech_128.webp" },
    SkillPreset { name: "枯萎射線", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/UI_SkillIcon_Skill_ChaosRay_Icon_128.webp" },
    // 輔助 / 位移 / 防護 (3)
    SkillPreset { name: "閃現", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/UI_SkillIcon_Skill_Blink_Icon_128.webp" },
    SkillPreset { name: "石膚術", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Skill_StoneSkin_128.webp" },
    SkillPreset { name: "魔力沸騰", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Skill_BoilingMana_128.webp" },
];

pub const SKILL_FILTER_TAGS: &[&str] = &[
    "全部",
    "火焰",
    "冰冷",
    "閃電",
    "腐蝕",
    "物理",
    "輔助/位移",
];

/// 依技能名稱推斷元素/標籤（保持 SkillPreset 結構不變，方便外部擴充詞庫）
pub fn skill_matches_tag(skill_name: &str, tag: &str) -> bool {
    if tag == "全部" {
        return true;
    }
    match tag {
        "火焰" => ["火", "焰", "灰燼", "燃", "熔", "爆", "灼", "炮轟", "標記箭雨"].iter().any(|k| skill_name.contains(k)),
        "冰冷" => ["冰", "寒", "霜", "雪", "凍"].iter().any(|k| skill_name.contains(k)),
        "閃電" => ["雷", "電", "霆", "弧", "充能猛擊"].iter().any(|k| skill_name.contains(k)),
        "腐蝕" => ["暗", "影", "腐", "蝕", "毒", "凋", "枯萎", "攝念"].iter().any(|k| skill_name.contains(k)),
        "物理" => ["斬", "刃", "鎚", "錘", "箭", "炮", "躍", "刺", "擊", "拳", "彈雨", "衝鋒", "魔矢"].iter().any(|k| skill_name.contains(k)),
        "輔助/位移" => ["閃現", "戰吼", "石膚", "位移", "傳送", "沸騰", "衝刺", "五彩"].iter().any(|k| skill_name.contains(k)),
        _ => true,
    }
}

pub const SUPPORT_PRESETS: &[SupportPreset] = &[
    SupportPreset { name: "法術集中", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Support_SpellConcentration_128.webp", default_more_pct: 30.0, description: "法術核心增傷輔助，提供穩定額外法術傷害" },
    SupportPreset { name: "過載", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/UI_Skill_Overload_Icon_128.webp", default_more_pct: 32.0, description: "高倍率額外傷害輔助（消耗較高魔力）" },
    SupportPreset { name: "連續攻擊", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Support_Multistrike_128.webp", default_more_pct: 28.0, description: "近戰攻擊核心，額外觸發連續打擊與攻速" },
    SupportPreset { name: "提高暴擊值", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Support_IncreasedCriticalRate_128.webp", default_more_pct: 22.0, description: "顯著提升技能暴擊值與暴擊穩定度" },
    SupportPreset { name: "提高暴擊傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Support_IncreasedCriticalDamage_128.webp", default_more_pct: 28.0, description: "高暴擊流派核心輔助，大幅提升暴傷期望" },
    SupportPreset { name: "附加火焰傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Support_AddedFireDamage_128.webp", default_more_pct: 24.0, description: "附加高額火焰點傷並強化火焰輸出" },
    SupportPreset { name: "附加冰冷傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Support_AddedIceDamage_128.webp", default_more_pct: 24.0, description: "附加高額冰冷點傷並強化冰結效果" },
    SupportPreset { name: "附加腐蝕傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Support_AddedChaosDamage_128.webp", default_more_pct: 26.0, description: "附加腐蝕點傷並提升腐蝕流派總傷" },
    SupportPreset { name: "速決", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Support_FasterCasting_128.webp", default_more_pct: 25.0, description: "額外提升施法速度與技能釋放頻率" },
    SupportPreset { name: "高壓電", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Support_HighVoltage_128.webp", default_more_pct: 28.0, description: "閃電技能專用增傷與感電強化" },
    SupportPreset { name: "額外點燃", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Support_Rekindle_128.webp", default_more_pct: 26.0, description: "強化火焰與點燃持續傷害" },
    SupportPreset { name: "凜冽冰凍", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Support_Frozen_128.webp", default_more_pct: 26.0, description: "強化冰冷傷害與冰結控制效益" },
    SupportPreset { name: "強烈侵蝕", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Support_Hypertoxin_128.webp", default_more_pct: 28.0, description: "大幅強化腐蝕與凋零傷害" },
    SupportPreset { name: "傷口加深", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Support_DeeperWound_128.webp", default_more_pct: 26.0, description: "物理與創傷流派核心額外傷害輔助" },
    SupportPreset { name: "物理轉火焰", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Support_PhysicalToFire_128.webp", default_more_pct: 24.0, description: "物理傷害轉化為火焰並獲得額外火焰傷" },
    SupportPreset { name: "閃電轉冰冷", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Support_LightningToIce_128.webp", default_more_pct: 24.0, description: "閃電傷害轉化為冰冷並獲得額外冰冷傷" },
    SupportPreset { name: "散射", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Support_ExtraProjectiles_128.webp", default_more_pct: 20.0, description: "增加額外投射物數量，大幅提升刷圖覆蓋" },
    SupportPreset { name: "投射物分裂", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Support_Split_128.webp", default_more_pct: 18.0, description: "命中目標時分裂投射物" },
    SupportPreset { name: "彈射", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Support_Bounce_128.webp", default_more_pct: 20.0, description: "投射物在敵人間彈射，提升群體輸出" },
    SupportPreset { name: "範圍擴大", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Support_IncreasedArea_128.webp", default_more_pct: 16.0, description: "擴大技能作用範圍並附帶少量增傷" },
    SupportPreset { name: "耗能轉化", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/UI_SkillIcon_Support_BloodMagic_Icon_128.webp", default_more_pct: 22.0, description: "轉化消耗並提供額外技能增傷" },
    SupportPreset { name: "持續時間延長", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Support_IncreasedDuration_128.webp", default_more_pct: 15.0, description: "延長持續技能與地面效果時間" },
    SupportPreset { name: "近戰擊退", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Support_MeleeKnockback_128.webp", default_more_pct: 18.0, description: "近戰命中附帶擊退與額外物理傷害" },
    SupportPreset { name: "急速位移", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Support_FasterTravel_128.webp", default_more_pct: 10.0, description: "提升位移技能冷卻回復與機動性" },
];

pub const GEAR_PRESETS: &[GearPreset] = &[
    // 主手武器 (5)
    GearPreset { name: "臨別索求 (單手劍)", slot: GearSlot::WeaponMain, rarity_label: "傳奇", is_two_handed: false, base_type: "單手劍", icon_url: "https://cdn.tlidb.com/UIV2/Common/Icon/UI/Textures/EquipCommon/NoAtlas_112_160/Icon_Equip_Weapon_1HSword_Epic_001_112.webp", default_affixes: &["附加 45 - 85 點火焰傷害", "+75% 火焰傷害", "額外 +18% 火焰傷害", "+45% 暴擊傷害"] },
    GearPreset { name: "終夜狂宴 (單手斧)", slot: GearSlot::WeaponMain, rarity_label: "傳奇", is_two_handed: false, base_type: "單手斧", icon_url: "https://cdn.tlidb.com/UIV2/Common/Icon/UI/Textures/EquipCommon/NoAtlas_112_160/Icon_Equip_Weapon_1HAxe_Epic_101_112.webp", default_affixes: &["附加 55 - 105 點物理傷害", "+90% 攻擊傷害", "+20% 攻擊速度", "+60% 暴擊值"] },
    // 主手武器（單手 4 + 雙手 5，雙手裝備後自動鎖定副手！）
    GearPreset { name: "碎星之刃 (單手劍)", slot: GearSlot::WeaponMain, rarity_label: "傳奇", is_two_handed: false, base_type: "單手劍", icon_url: "https://cdn.tlidb.com/UIV2/Common/Icon/UI/Textures/EquipCommon/NoAtlas_112_160/Icon_Equip_Weapon_1HSword_Epic_001_112.webp", default_affixes: &["附加 35 - 70 點物理傷害", "+70% 攻擊傷害", "+18% 攻擊速度", "+45% 暴擊傷害"] },
    GearPreset { name: "虛空秘紋法杖 (單手法杖)", slot: GearSlot::WeaponMain, rarity_label: "傳奇", is_two_handed: false, base_type: "法杖", icon_url: "https://cdn.tlidb.com/UIV2/Common/Icon/UI/Textures/EquipCommon/NoAtlas_112_160/Icon_Equip_Weapon_Wand_Epic_001_112.webp", default_affixes: &["附加 35 - 75 點火焰傷害", "+80% 法術傷害", "+20% 施法速度", "+14% 元素抗性穿透"] },
    GearPreset { name: "鋼鐵凝滯 (單手錘)", slot: GearSlot::WeaponMain, rarity_label: "傳奇", is_two_handed: false, base_type: "單手錘", icon_url: "https://cdn.tlidb.com/UIV2/Common/Icon/UI/Textures/EquipCommon/NoAtlas_112_160/Icon_Equip_Weapon_1HMace_Epic_001_112.webp", default_affixes: &["附加 40 - 80 點閃電傷害", "+80% 元素傷害", "+18% 施法速度", "+15% 雙倍傷害機率"] },
    GearPreset { name: "交錯者 (雙手劍)", slot: GearSlot::WeaponMain, rarity_label: "傳奇", is_two_handed: true, base_type: "雙手劍", icon_url: "https://cdn.tlidb.com/UIV2/Common/Icon/UI/Textures/EquipCommon/NoAtlas_112_160/Icon_Equip_Weapon_2HSword_Epic_001_112.webp", default_affixes: &["附加 90 - 170 點物理傷害", "額外 +28% 傷害", "+22% 攻擊速度", "+60% 暴擊傷害"] },
    GearPreset { name: "亡鳥的逆羽 (雙手劍)", slot: GearSlot::WeaponMain, rarity_label: "傳奇", is_two_handed: true, base_type: "雙手劍", icon_url: "https://cdn.tlidb.com/UIV2/Common/Icon/UI/Textures/EquipCommon/NoAtlas_112_160/Icon_Equip_Weapon_2HSword_Epic_101_112.webp", default_affixes: &["附加 75 - 145 點火焰傷害", "額外 +32% 火焰傷害", "+20% 火焰抗性穿透"] },
    GearPreset { name: "阿米尼烏斯斷頭台 (雙手斧)", slot: GearSlot::WeaponMain, rarity_label: "傳奇", is_two_handed: true, base_type: "雙手斧", icon_url: "https://cdn.tlidb.com/UIV2/Common/Icon/UI/Textures/EquipCommon/NoAtlas_112_160/Icon_Equip_Weapon_2HAxe_Epic_101_112.webp", default_affixes: &["附加 80 - 150 點物理傷害", "額外 +25% 傷害", "+50% 暴擊傷害"] },
    GearPreset { name: "無盡黃昏之弓 (雙手弓)", slot: GearSlot::WeaponMain, rarity_label: "傳奇", is_two_handed: true, base_type: "弓", icon_url: "https://cdn.tlidb.com/UIV2/Common/Icon/UI/Textures/EquipCommon/NoAtlas_112_160/Icon_Equip_Weapon_Bow_Epic_001_112.webp", default_affixes: &["附加 50 - 95 點冰冷傷害", "+85% 元素傷害", "+22% 攻擊速度", "+15% 雙倍傷害機率"] },
    GearPreset { name: "智者遠見 (雙手錫杖)", slot: GearSlot::WeaponMain, rarity_label: "傳奇", is_two_handed: true, base_type: "錫杖", icon_url: "https://cdn.tlidb.com/UIV2/Common/Icon/UI/Textures/EquipCommon/NoAtlas_112_160/Icon_Equip_Weapon_Staff_Epic_001_112.webp", default_affixes: &["附加 65 - 125 點閃電傷害", "額外 +30% 法術傷害", "+24% 施法速度", "+18% 元素抗性穿透"] },
    // 副手 (3)
    GearPreset { name: "奧術秘能之盾", slot: GearSlot::WeaponOff, rarity_label: "傳奇", is_two_handed: false, base_type: "盾牌", icon_url: "https://cdn.tlidb.com/UIV2/Common/Icon/UI/Textures/EquipCommon/NoAtlas_112_160/Icon_Equip_Weapon_Shield_Epic_103_112.webp", default_affixes: &["+55% 法術傷害", "+65% 暴擊值", "額外 +12% 傷害"] },
    GearPreset { name: "電能增幅器", slot: GearSlot::WeaponOff, rarity_label: "傳奇", is_two_handed: false, base_type: "盾牌", icon_url: "https://cdn.tlidb.com/UIV2/Common/Icon/UI/Textures/EquipCommon/NoAtlas_112_160/Icon_Equip_Weapon_Shield_Epic_105_112.webp", default_affixes: &["附加 25 - 60 點閃電傷害", "+15% 元素抗性穿透", "+35% 暴擊傷害"] },
    GearPreset { name: "怯懦者的反擊", slot: GearSlot::WeaponOff, rarity_label: "傳奇", is_two_handed: false, base_type: "盾牌", icon_url: "https://cdn.tlidb.com/UIV2/Common/Icon/UI/Textures/EquipCommon/NoAtlas_112_160/Icon_Equip_Weapon_Shield_Epic_001_112.webp", default_affixes: &["+50% 攻擊傷害", "敵人承受 +10% 傷害", "+40% 暴擊傷害"] },
    // 頭部 (3)
    GearPreset { name: "混沌遺言", slot: GearSlot::Helm, rarity_label: "傳奇", is_two_handed: false, base_type: "頭部", icon_url: "https://cdn.tlidb.com/UIV2/Common/Icon/UI/Textures/EquipCommon/NoAtlas_112_160/Icon_Equip_Helmet_Epic_403_112.webp", default_affixes: &["+45% 元素傷害", "敵人承受 +12% 傷害", "+40% 暴擊傷害"] },
    GearPreset { name: "敞開心扉", slot: GearSlot::Helm, rarity_label: "傳奇", is_two_handed: false, base_type: "頭部", icon_url: "https://cdn.tlidb.com/UIV2/Common/Icon/UI/Textures/EquipCommon/NoAtlas_112_160/Icon_Equip_Helmet_Epic_405_112.webp", default_affixes: &["+75% 暴擊值", "+35% 暴擊傷害", "+12% 攻擊與施法速度"] },
    GearPreset { name: "邪龍頭冠", slot: GearSlot::Helm, rarity_label: "傳奇", is_two_handed: false, base_type: "頭部", icon_url: "https://cdn.tlidb.com/UIV2/Common/Icon/UI/Textures/EquipCommon/NoAtlas_112_160/Icon_Equip_Helmet_Epic_201_112.webp", default_affixes: &["額外 +14% 傷害", "+12% 元素抗性穿透"] },
    // 胸甲 (3)
    GearPreset { name: "瓦拉岡悲風", slot: GearSlot::Chest, rarity_label: "傳奇", is_two_handed: false, base_type: "胸甲", icon_url: "https://cdn.tlidb.com/UIV2/Common/Icon/UI/Textures/EquipCommon/NoAtlas_112_160/Icon_Equip_Armor_Epic_445_112.webp", default_affixes: &["+60% 元素傷害", "額外 +15% 傷害", "+10% 雙倍傷害機率"] },
    GearPreset { name: "捨本之痛", slot: GearSlot::Chest, rarity_label: "傳奇", is_two_handed: false, base_type: "胸甲", icon_url: "https://cdn.tlidb.com/UIV2/Common/Icon/UI/Textures/EquipCommon/NoAtlas_112_160/Icon_Equip_Armor_Epic_444_112.webp", default_affixes: &["額外 +20% 傷害", "+45% 暴擊傷害"] },
    GearPreset { name: "龍息護甲", slot: GearSlot::Chest, rarity_label: "傳奇", is_two_handed: false, base_type: "胸甲", icon_url: "https://cdn.tlidb.com/UIV2/Common/Icon/UI/Textures/EquipCommon/NoAtlas_112_160/Icon_Equip_Armor_Epic_404_112.webp", default_affixes: &["+55% 火焰傷害", "+15% 火焰抗性穿透", "+12% 攻擊與施法速度"] },
    // 手套 (3)
    GearPreset { name: "斷海", slot: GearSlot::Gloves, rarity_label: "傳奇", is_two_handed: false, base_type: "手套", icon_url: "https://cdn.tlidb.com/UIV2/Common/Icon/UI/Textures/EquipCommon/NoAtlas_112_160/Icon_Equip_Gloves_Epic_417_112.webp", default_affixes: &["+20% 攻擊與施法速度", "附加 15 - 35 點閃電傷害", "+40% 暴擊傷害"] },
    GearPreset { name: "孤誓之握", slot: GearSlot::Gloves, rarity_label: "傳奇", is_two_handed: false, base_type: "手套", icon_url: "https://cdn.tlidb.com/UIV2/Common/Icon/UI/Textures/EquipCommon/NoAtlas_112_160/Icon_Equip_Gloves_Epic_425_112.webp", default_affixes: &["額外 +12% 傷害", "+55% 暴擊值"] },
    GearPreset { name: "暴君的凶焰", slot: GearSlot::Gloves, rarity_label: "傳奇", is_two_handed: false, base_type: "手套", icon_url: "https://cdn.tlidb.com/UIV2/Common/Icon/UI/Textures/EquipCommon/NoAtlas_112_160/Icon_Equip_Gloves_Epic_426_112.webp", default_affixes: &["附加 20 - 40 點火焰傷害", "+12% 火焰抗性穿透", "+50% 暴擊值"] },
    // 鞋子 (3)
    GearPreset { name: "追跡者步履", slot: GearSlot::Boots, rarity_label: "傳奇", is_two_handed: false, base_type: "鞋子", icon_url: "https://cdn.tlidb.com/UIV2/Common/Icon/UI/Textures/EquipCommon/NoAtlas_112_160/Icon_Equip_Shoes_Epic_431_112.webp", default_affixes: &["+16% 攻擊與施法速度", "+35% 元素傷害", "+8% 雙倍傷害機率"] },
    GearPreset { name: "堅定步伐", slot: GearSlot::Boots, rarity_label: "傳奇", is_two_handed: false, base_type: "鞋子", icon_url: "https://cdn.tlidb.com/UIV2/Common/Icon/UI/Textures/EquipCommon/NoAtlas_112_160/Icon_Equip_Shoes_Epic_403_112.webp", default_affixes: &["+12% 元素抗性穿透", "+40% 元素傷害", "+25% 暴擊傷害"] },
    GearPreset { name: "動力作戰脛甲", slot: GearSlot::Boots, rarity_label: "傳奇", is_two_handed: false, base_type: "鞋子", icon_url: "https://cdn.tlidb.com/UIV2/Common/Icon/UI/Textures/EquipCommon/NoAtlas_112_160/Icon_Equip_Shoes_Epic_409_112.webp", default_affixes: &["額外 +10% 攻擊與施法速度", "+30% 暴擊傷害"] },
    // 腰帶 (3)
    GearPreset { name: "盤根", slot: GearSlot::Belt, rarity_label: "傳奇", is_two_handed: false, base_type: "腰帶", icon_url: "https://cdn.tlidb.com/UIV2/Common/Icon/UI/Textures/EquipCommon/NoAtlas_112_160/Icon_Equip_Belt_Epic_222_112.webp", default_affixes: &["額外 +12% 傷害", "+45% 元素傷害", "+12% 雙倍傷害機率"] },
    GearPreset { name: "混亂元素腰帶", slot: GearSlot::Belt, rarity_label: "傳奇", is_two_handed: false, base_type: "腰帶", icon_url: "https://cdn.tlidb.com/UIV2/Common/Icon/UI/Textures/EquipCommon/NoAtlas_112_160/Icon_Equip_Belt_Epic_406_112.webp", default_affixes: &["+15% 元素抗性穿透", "+50% 元素傷害", "+10% 雙倍傷害機率"] },
    GearPreset { name: "永燃雷火", slot: GearSlot::Belt, rarity_label: "傳奇", is_two_handed: false, base_type: "腰帶", icon_url: "https://cdn.tlidb.com/UIV2/Common/Icon/UI/Textures/EquipCommon/NoAtlas_112_160/Icon_Equip_Belt_Epic_414_112.webp", default_affixes: &["敵人承受 +10% 傷害", "+35% 暴擊傷害", "+10% 攻擊與施法速度"] },
    // 項鍊 (3)
    GearPreset { name: "逆反", slot: GearSlot::Necklace, rarity_label: "傳奇", is_two_handed: false, base_type: "項鍊", icon_url: "https://cdn.tlidb.com/UIV2/Common/Icon/UI/Textures/EquipCommon/NoAtlas_112_160/Icon_Equip_Amulet_Epic_331_112.webp", default_affixes: &["額外 +15% 元素傷害", "+55% 暴擊傷害", "+15% 元素抗性穿透"] },
    GearPreset { name: "旋流之心", slot: GearSlot::Necklace, rarity_label: "傳奇", is_two_handed: false, base_type: "項鍊", icon_url: "https://cdn.tlidb.com/UIV2/Common/Icon/UI/Textures/EquipCommon/NoAtlas_112_160/Icon_Equip_Amulet_Epic_402_112.webp", default_affixes: &["+18% 攻擊與施法速度", "敵人承受 +12% 傷害", "+60% 暴擊值"] },
    GearPreset { name: "瑪格努斯的心火", slot: GearSlot::Necklace, rarity_label: "傳奇", is_two_handed: false, base_type: "項鍊", icon_url: "https://cdn.tlidb.com/UIV2/Common/Icon/UI/Textures/EquipCommon/NoAtlas_112_160/Icon_Equip_Amulet_Epic_406_112.webp", default_affixes: &["附加 25 - 50 點火焰傷害", "額外 +14% 火焰傷害", "+45% 暴擊傷害"] },
    // 左戒指 (3)
    GearPreset { name: "狂怒之心", slot: GearSlot::RingLeft, rarity_label: "傳奇", is_two_handed: false, base_type: "戒指", icon_url: "https://cdn.tlidb.com/UIV2/Common/Icon/UI/Textures/EquipCommon/NoAtlas_112_160/Icon_Equip_Ring_Epic_222_112.webp", default_affixes: &["附加 18 - 36 點火焰傷害", "+45% 火焰傷害", "+30% 暴擊傷害"] },
    GearPreset { name: "號令指環", slot: GearSlot::RingLeft, rarity_label: "傳奇", is_two_handed: false, base_type: "戒指", icon_url: "https://cdn.tlidb.com/UIV2/Common/Icon/UI/Textures/EquipCommon/NoAtlas_112_160/Icon_Equip_Ring_Epic_407_112.webp", default_affixes: &["+14% 施法速度", "+40% 法術傷害", "+10% 雙倍傷害機率"] },
    GearPreset { name: "喑腐神智", slot: GearSlot::RingLeft, rarity_label: "傳奇", is_two_handed: false, base_type: "戒指", icon_url: "https://cdn.tlidb.com/UIV2/Common/Icon/UI/Textures/EquipCommon/NoAtlas_112_160/Icon_Equip_Ring_Epic_201_112.webp", default_affixes: &["附加 20 - 40 點腐蝕傷害", "敵人承受 +12% 傷害"] },
    // 右戒指 (3)
    GearPreset { name: "躁動冰河", slot: GearSlot::RingRight, rarity_label: "傳奇", is_two_handed: false, base_type: "戒指", icon_url: "https://cdn.tlidb.com/UIV2/Common/Icon/UI/Textures/EquipCommon/NoAtlas_112_160/Icon_Equip_Ring_Epic_408_112.webp", default_affixes: &["附加 18 - 36 點冰冷傷害", "敵人承受 +10% 傷害", "+50% 暴擊值"] },
    GearPreset { name: "狂怒之心 (右戒)", slot: GearSlot::RingRight, rarity_label: "傳奇", is_two_handed: false, base_type: "戒指", icon_url: "https://cdn.tlidb.com/UIV2/Common/Icon/UI/Textures/EquipCommon/NoAtlas_112_160/Icon_Equip_Ring_Epic_222_112.webp", default_affixes: &["附加 20 - 40 點物理傷害", "+15% 攻擊速度", "+35% 暴擊傷害"] },
    GearPreset { name: "號令指環 (右戒)", slot: GearSlot::RingRight, rarity_label: "傳奇", is_two_handed: false, base_type: "戒指", icon_url: "https://cdn.tlidb.com/UIV2/Common/Icon/UI/Textures/EquipCommon/NoAtlas_112_160/Icon_Equip_Ring_Epic_407_112.webp", default_affixes: &["額外 +10% 傷害", "+40% 暴擊傷害"] },
];

#[derive(Debug, Clone)]
pub struct MemoryBaseOption {
    pub label: &'static str,
    pub max_val_lv50: f64,
    pub unit: &'static str,
    pub mod_suffix: &'static str,
}

#[derive(Debug, Clone)]
pub struct MemoryAffixOption {
    pub label: &'static str,
    pub min_val: f64,
    pub max_val: f64,
    pub template: &'static str, // uses "{v}" placeholder
}

pub fn memory_base_options(level: u32) -> &'static [MemoryBaseOption] {
    match level {
        45 => &[
            MemoryBaseOption { label: "+% 傷害", max_val_lv50: 132.0, unit: "%", mod_suffix: "傷害" },
            MemoryBaseOption { label: "+% 召喚物傷害", max_val_lv50: 132.0, unit: "%", mod_suffix: "召喚物傷害" },
            MemoryBaseOption { label: "+ 力量", max_val_lv50: 110.0, unit: "", mod_suffix: "力量" },
            MemoryBaseOption { label: "+ 敏捷", max_val_lv50: 110.0, unit: "", mod_suffix: "敏捷" },
            MemoryBaseOption { label: "+ 智慧", max_val_lv50: 110.0, unit: "", mod_suffix: "智慧" },
        ],
        60 => &[
            MemoryBaseOption { label: "+ 最大生命", max_val_lv50: 403.0, unit: "", mod_suffix: "最大生命" },
            MemoryBaseOption { label: "+ 最大護盾", max_val_lv50: 642.0, unit: "", mod_suffix: "最大護盾" },
            MemoryBaseOption { label: "+ 護甲值", max_val_lv50: 5280.0, unit: "", mod_suffix: "護甲值" },
            MemoryBaseOption { label: "+ 閃避值", max_val_lv50: 5280.0, unit: "", mod_suffix: "閃避值" },
            MemoryBaseOption { label: "+ 最大魔力", max_val_lv50: 220.0, unit: "", mod_suffix: "最大魔力" },
        ],
        _ => &[
            MemoryBaseOption { label: "+% 攻擊速度", max_val_lv50: 44.0, unit: "%", mod_suffix: "攻擊速度" },
            MemoryBaseOption { label: "+% 施法速度", max_val_lv50: 44.0, unit: "%", mod_suffix: "施法速度" },
            MemoryBaseOption { label: "+% 移動速度", max_val_lv50: 30.0, unit: "%", mod_suffix: "移動速度" },
            MemoryBaseOption { label: "+% 召喚物攻擊速度", max_val_lv50: 44.0, unit: "%", mod_suffix: "召喚物攻擊速度" },
            MemoryBaseOption { label: "+% 召喚物施法速度", max_val_lv50: 44.0, unit: "%", mod_suffix: "召喚物施法速度" },
        ],
    }
}

pub const MEMORY_ICON_ORIGIN: &str = "embedded://memory/origin";
pub const MEMORY_ICON_DISCIPLINE: &str = "embedded://memory/discipline";
pub const MEMORY_ICON_PROGRESS: &str = "embedded://memory/progress";

const MEMORY_ORIGIN_BYTES: &[u8] = include_bytes!("../assets/memories/memory-of-origin.webp");
const MEMORY_DISCIPLINE_BYTES: &[u8] = include_bytes!("../assets/memories/memory-of-discipline.webp");
const MEMORY_PROGRESS_BYTES: &[u8] = include_bytes!("../assets/memories/memory-of-progress.webp");

pub fn memory_icon_for_level(level: u32) -> &'static str {
    match level {
        45 => MEMORY_ICON_ORIGIN,
        60 => MEMORY_ICON_DISCIPLINE,
        _ => MEMORY_ICON_PROGRESS,
    }
}

pub fn memory_enhance_meta(enhance_level: u32) -> (&'static str, u32, f64) {
    match enhance_level {
        0..=19 => ("普通", 0, 0.2727),
        20..=29 => ("魔法", 1, 0.4545),
        30..=39 => ("稀有", 2, 0.6364),
        40..=49 => ("卓越", 2, 0.8182),
        _ => ("至臻", 3, 1.0000),
    }
}

pub fn format_memory_base_stat(level: u32, base_idx: usize, enhance_level: u32, profit_loss: bool) -> String {
    format_memory_base_stat_scaled(level, base_idx, enhance_level, profit_loss, 0.0)
}

pub fn format_memory_base_stat_scaled(
    level: u32,
    base_idx: usize,
    enhance_level: u32,
    profit_loss: bool,
    penalty_pct: f64,
) -> String {
    let opts = memory_base_options(level);
    let opt = opts.get(base_idx).unwrap_or(&opts[0]);
    let (_, _, scale) = memory_enhance_meta(enhance_level);
    let mut val = opt.max_val_lv50 * scale;
    if profit_loss {
        val *= 1.30;
    }
    if penalty_pct.abs() > 0.01 {
        val *= (1.0 + penalty_pct / 100.0).max(0.0);
    }
    format!("+{:.0}{} {}", val.round(), opt.unit, opt.mod_suffix)
}

pub const MEMORY_FIXED_AFFIXES: &[MemoryAffixOption] = &[
    MemoryAffixOption { label: "（未選擇固有詞綴）", min_val: 0.0, max_val: 0.0, template: "" },
    MemoryAffixOption { label: "+% 攻擊與施法速度 (T0)", min_val: 8.0, max_val: 20.0, template: "+{v}% 攻擊與施法速度" },
    MemoryAffixOption { label: "+% 暴擊傷害 (T0)", min_val: 20.0, max_val: 55.0, template: "+{v}% 暴擊傷害" },
    MemoryAffixOption { label: "+% 暴擊值 (T0)", min_val: 30.0, max_val: 80.0, template: "+{v}% 暴擊值" },
    MemoryAffixOption { label: "+% 元素抗性穿透 (T0)", min_val: 6.0, max_val: 16.0, template: "+{v}% 元素抗性穿透" },
    MemoryAffixOption { label: "額外 +% 傷害 (T0)", min_val: 6.0, max_val: 16.0, template: "額外 +{v}% 傷害" },
    MemoryAffixOption { label: "敵人承受 +% 傷害 (T0)", min_val: 5.0, max_val: 14.0, template: "敵人承受 +{v}% 傷害" },
    MemoryAffixOption { label: "+% 雙倍傷害機率 (T0)", min_val: 5.0, max_val: 14.0, template: "+{v}% 雙倍傷害機率" },
    MemoryAffixOption { label: "+% 冷卻回復速度 (T0)", min_val: 10.0, max_val: 28.0, template: "+{v}% 冷卻回復速度" },
    MemoryAffixOption { label: "+% 最大生命 (T0)", min_val: 8.0, max_val: 20.0, template: "+{v}% 最大生命" },
    MemoryAffixOption { label: "+% 最大護盾 (T0)", min_val: 10.0, max_val: 24.0, template: "+{v}% 最大護盾" },
];

pub const MEMORY_RANDOM_AFFIXES: &[MemoryAffixOption] = &[
    MemoryAffixOption { label: "（未選擇隨機詞綴）", min_val: 0.0, max_val: 0.0, template: "" },
    MemoryAffixOption { label: "+% 暴擊值 (T0)", min_val: 25.0, max_val: 75.0, template: "+{v}% 暴擊值" },
    MemoryAffixOption { label: "+% 暴擊傷害 (T0)", min_val: 18.0, max_val: 48.0, template: "+{v}% 暴擊傷害" },
    MemoryAffixOption { label: "+% 攻擊與施法速度 (T0)", min_val: 6.0, max_val: 18.0, template: "+{v}% 攻擊與施法速度" },
    MemoryAffixOption { label: "+% 元素傷害 (T0)", min_val: 25.0, max_val: 65.0, template: "+{v}% 元素傷害" },
    MemoryAffixOption { label: "+% 火焰傷害 (T0)", min_val: 25.0, max_val: 70.0, template: "+{v}% 火焰傷害" },
    MemoryAffixOption { label: "+% 冰冷傷害 (T0)", min_val: 25.0, max_val: 70.0, template: "+{v}% 冰冷傷害" },
    MemoryAffixOption { label: "+% 閃電傷害 (T0)", min_val: 25.0, max_val: 70.0, template: "+{v}% 閃電傷害" },
    MemoryAffixOption { label: "+% 物理傷害 (T0)", min_val: 25.0, max_val: 70.0, template: "+{v}% 物理傷害" },
    MemoryAffixOption { label: "+% 腐蝕傷害 (T0)", min_val: 25.0, max_val: 70.0, template: "+{v}% 腐蝕傷害" },
    MemoryAffixOption { label: "+% 最大生命 / 護盾 (T0)", min_val: 6.0, max_val: 18.0, template: "+{v}% 最大生命" },
];

pub const MEMORY_PRESETS: &[MemoryPreset] = &[];

pub const AFFIX_CATEGORIES: &[&str] = &[
    "全部",
    "基礎點傷",
    "傷害加成 Inc",
    "額外傷害 More",
    "敵人承受 Taken",
    "暴擊",
    "攻施速",
    "穿透",
    "雙倍傷害",
];

pub const AFFIX_TEMPLATES: &[AffixTemplate] = &[
    // 基礎點傷
    AffixTemplate {
        category: "基礎點傷",
        label: "附加火焰點傷",
        mod_text: "附加 25 - 50 點火焰傷害",
    },
    AffixTemplate {
        category: "基礎點傷",
        label: "附加冰冷點傷",
        mod_text: "附加 25 - 50 點冰冷傷害",
    },
    AffixTemplate {
        category: "基礎點傷",
        label: "附加閃電點傷",
        mod_text: "附加 15 - 65 點閃電傷害",
    },
    AffixTemplate {
        category: "基礎點傷",
        label: "附加物理點傷",
        mod_text: "附加 30 - 60 點物理傷害",
    },
    AffixTemplate {
        category: "基礎點傷",
        label: "附加腐蝕點傷",
        mod_text: "附加 25 - 50 點腐蝕傷害",
    },
    // 傷害加成 Inc
    AffixTemplate {
        category: "傷害加成 Inc",
        label: "+% 元素傷害",
        mod_text: "+45% 元素傷害",
    },
    AffixTemplate {
        category: "傷害加成 Inc",
        label: "+% 火焰傷害",
        mod_text: "+50% 火焰傷害",
    },
    AffixTemplate {
        category: "傷害加成 Inc",
        label: "+% 冰冷傷害",
        mod_text: "+50% 冰冷傷害",
    },
    AffixTemplate {
        category: "傷害加成 Inc",
        label: "+% 閃電傷害",
        mod_text: "+50% 閃電傷害",
    },
    AffixTemplate {
        category: "傷害加成 Inc",
        label: "+% 法術傷害",
        mod_text: "+55% 法術傷害",
    },
    AffixTemplate {
        category: "傷害加成 Inc",
        label: "+% 攻擊傷害",
        mod_text: "+55% 攻擊傷害",
    },
    // 額外傷害 More
    AffixTemplate {
        category: "額外傷害 More",
        label: "額外 +% 傷害",
        mod_text: "額外 +15% 傷害",
    },
    AffixTemplate {
        category: "額外傷害 More",
        label: "額外 +% 元素傷害",
        mod_text: "額外 +16% 元素傷害",
    },
    AffixTemplate {
        category: "額外傷害 More",
        label: "額外 +% 火焰傷害",
        mod_text: "額外 +18% 火焰傷害",
    },
    AffixTemplate {
        category: "額外傷害 More",
        label: "額外 +% 法術傷害",
        mod_text: "額外 +15% 法術傷害",
    },
    // 敵人承受 Taken
    AffixTemplate {
        category: "敵人承受 Taken",
        label: "敵人承受 +% 傷害",
        mod_text: "敵人承受 +12% 傷害",
    },
    AffixTemplate {
        category: "敵人承受 Taken",
        label: "敵人承受 +% 元素傷害",
        mod_text: "敵人承受 +15% 元素傷害",
    },
    // 暴擊
    AffixTemplate {
        category: "暴擊",
        label: "+% 暴擊值",
        mod_text: "+60% 暴擊值",
    },
    AffixTemplate {
        category: "暴擊",
        label: "+% 暴擊傷害",
        mod_text: "+40% 暴擊傷害",
    },
    // 攻施速
    AffixTemplate {
        category: "攻施速",
        label: "+% 攻擊與施法速度",
        mod_text: "+16% 攻擊與施法速度",
    },
    AffixTemplate {
        category: "攻施速",
        label: "額外 +% 攻擊與施法速度",
        mod_text: "額外 +10% 攻擊與施法速度",
    },
    // 穿透
    AffixTemplate {
        category: "穿透",
        label: "+% 元素抗性穿透",
        mod_text: "+15% 元素抗性穿透",
    },
    AffixTemplate {
        category: "穿透",
        label: "+% 火焰抗性穿透",
        mod_text: "+18% 火焰抗性穿透",
    },
    AffixTemplate {
        category: "穿透",
        label: "+% 冰冷抗性穿透",
        mod_text: "+18% 冰冷抗性穿透",
    },
    AffixTemplate {
        category: "穿透",
        label: "+% 閃電抗性穿透",
        mod_text: "+18% 閃電抗性穿透",
    },
    // 雙倍傷害
    AffixTemplate {
        category: "雙倍傷害",
        label: "+% 雙倍傷害機率",
        mod_text: "+12% 雙倍傷害機率",
    },
];

/// 從詞綴範本抽取預設數值（點傷回傳 (min, max)，單數值回傳 (val, val)）
pub fn extract_template_numbers(mod_text: &str) -> (f64, f64) {
    let mut nums = Vec::new();
    let mut cur = String::new();
    for ch in mod_text.chars() {
        if ch.is_ascii_digit() || ch == '.' {
            cur.push(ch);
        } else if !cur.is_empty() {
            if let Ok(v) = cur.parse::<f64>() {
                nums.push(v);
            }
            cur.clear();
        }
    }
    if !cur.is_empty() {
        if let Ok(v) = cur.parse::<f64>() {
            nums.push(v);
        }
    }
    match nums.len() {
        0 => (15.0, 30.0),
        1 => (nums[0], nums[0]),
        _ => (nums[0], nums[1]),
    }
}

/// 將使用者自訂數值套入詞綴範本字串
pub fn format_affix_template_with_values(template: &AffixTemplate, val1: f64, val2: f64) -> String {
    let fmt = |v: f64| -> String {
        if (v - v.round()).abs() < 1e-6 {
            format!("{:.0}", v)
        } else {
            format!("{:.1}", v)
        }
    };
    let mut out = String::new();
    let mut num_idx = 0usize;
    let mut in_num = false;
    for ch in template.mod_text.chars() {
        if ch.is_ascii_digit() || ch == '.' {
            if !in_num {
                in_num = true;
                let replacement = if num_idx == 0 { fmt(val1) } else { fmt(val2.max(val1)) };
                out.push_str(&replacement);
                num_idx += 1;
            }
        } else {
            in_num = false;
            out.push(ch);
        }
    }
    out
}

pub fn default_gear_slot_icon_url(slot: GearSlot) -> &'static str {
    match slot {
        GearSlot::WeaponMain => "https://cdn.tlidb.com/UIV2/Common/Icon/UI/Textures/EquipCommon/NoAtlas_112_160/Icon_Equip_Weapon_1HSword_Norm_001_112.webp",
        GearSlot::WeaponOff => "https://cdn.tlidb.com/UIV2/Common/Icon/UI/Textures/EquipCommon/NoAtlas_112_160/Icon_Equip_Shield_Int_Norm_001_112.webp",
        GearSlot::Helm => "https://cdn.tlidb.com/UIV2/Common/Icon/UI/Textures/EquipCommon/NoAtlas_112_160/Icon_Equip_Helmet_Str_Norm_001_112.webp",
        GearSlot::Chest => "https://cdn.tlidb.com/UIV2/Common/Icon/UI/Textures/EquipCommon/NoAtlas_112_160/Icon_Equip_Armor_Str_Norm_001_112.webp",
        GearSlot::Gloves => "https://cdn.tlidb.com/UIV2/Common/Icon/UI/Textures/EquipCommon/NoAtlas_112_160/Icon_Equip_Gloves_Str_Norm_001_112.webp",
        GearSlot::Boots => "https://cdn.tlidb.com/UIV2/Common/Icon/UI/Textures/EquipCommon/NoAtlas_112_160/Icon_Equip_Shoes_Str_Norm_001_112.webp",
        GearSlot::Belt => "https://cdn.tlidb.com/UIV2/Common/Icon/UI/Textures/EquipCommon/NoAtlas_112_160/Icon_Equip_Belt_Norm_004_01_112.webp",
        GearSlot::Necklace => "https://cdn.tlidb.com/UIV2/Common/Icon/UI/Textures/EquipCommon/NoAtlas_112_160/Icon_Equip_Amulet_Norm_005_02_112.webp",
        GearSlot::RingLeft => "https://cdn.tlidb.com/UIV2/Common/Icon/UI/Textures/EquipCommon/NoAtlas_112_160/Icon_Equip_Ring_Norm_002_01_112.webp",
        GearSlot::RingRight => "https://cdn.tlidb.com/UIV2/Common/Icon/UI/Textures/EquipCommon/NoAtlas_112_160/Icon_Equip_Ring_Norm_003_02_112.webp",
    }
}

struct LoadedImage {
    url: String,
    result: Result<egui::ColorImage, String>,
}

struct IconJob {
    url: String,
    cache_path: PathBuf,
    ctx: egui::Context,
}

/// 非同步圖片載入器 + 本機磁碟快取（固定 6 執行緒池 + 復用 HTTP Client，不卡頓 UI）
pub struct IconCache {
    textures: HashMap<String, egui::TextureHandle>,
    pending: HashSet<String>,
    failed: HashSet<String>,
    job_tx: Sender<IconJob>,
    rx: Receiver<LoadedImage>,
    cache_dir: PathBuf,
}

impl IconCache {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel::<LoadedImage>();
        let (job_tx, job_rx) = mpsc::channel::<IconJob>();
        let shared_rx = std::sync::Arc::new(std::sync::Mutex::new(job_rx));
        let cache_dir = resolve_cache_dir();
        let _ = std::fs::create_dir_all(&cache_dir);

        // Fixed 6-worker pool reusing a single HTTP client per worker (eliminates thread storms!)
        for _ in 0..6 {
            let worker_rx = std::sync::Arc::clone(&shared_rx);
            let worker_tx = tx.clone();
            std::thread::spawn(move || {
                let client = reqwest::blocking::Client::builder()
                    .timeout(std::time::Duration::from_secs(10))
                    .user_agent("TLI-Assistant/1.0")
                    .build()
                    .ok();
                loop {
                    let job = {
                        let Ok(guard) = worker_rx.lock() else {
                            break;
                        };
                        guard.recv()
                    };
                    let Ok(job) = job else {
                        break;
                    };
                    let res = load_or_fetch_image(client.as_ref(), &job.url, &job.cache_path);
                    let _ = worker_tx.send(LoadedImage {
                        url: job.url,
                        result: res,
                    });
                    job.ctx.request_repaint();
                }
            });
        }

        Self {
            textures: HashMap::new(),
            pending: HashSet::new(),
            failed: HashSet::new(),
            job_tx,
            rx,
            cache_dir,
        }
    }

    pub fn poll(&mut self, ctx: &egui::Context) {
        while let Ok(msg) = self.rx.try_recv() {
            self.pending.remove(&msg.url);
            match msg.result {
                Ok(color_image) => {
                    let handle = ctx.load_texture(
                        msg.url.clone(),
                        color_image,
                        egui::TextureOptions::LINEAR,
                    );
                    self.textures.insert(msg.url, handle);
                }
                Err(_) => {
                    self.failed.insert(msg.url);
                }
            }
        }
    }

    pub fn retry_failed(&mut self) {
        self.failed.clear();
    }

    pub fn loaded_count(&self) -> usize {
        self.textures.len()
    }

    pub fn pending_count(&self) -> usize {
        self.pending.len()
    }

    pub fn get_or_request(&mut self, ctx: &egui::Context, url: &str) -> Option<&egui::TextureHandle> {
        if url.is_empty() {
            return None;
        }
        if self.textures.contains_key(url) {
            return self.textures.get(url);
        }
        if let Some(embedded_bytes) = match url {
            MEMORY_ICON_ORIGIN => Some(MEMORY_ORIGIN_BYTES),
            MEMORY_ICON_DISCIPLINE => Some(MEMORY_DISCIPLINE_BYTES),
            MEMORY_ICON_PROGRESS => Some(MEMORY_PROGRESS_BYTES),
            _ => None,
        } {
            if let Ok(dyn_img) = image::load_from_memory(embedded_bytes) {
                let rgba = dyn_img.to_rgba8();
                let size = [rgba.width() as usize, rgba.height() as usize];
                let color_image = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                let handle = ctx.load_texture(
                    url.to_string(),
                    color_image,
                    egui::TextureOptions::LINEAR,
                );
                self.textures.insert(url.to_string(), handle);
                return self.textures.get(url);
            }
            self.failed.insert(url.to_string());
            return None;
        }
        if !self.pending.contains(url) && !self.failed.contains(url) {
            self.pending.insert(url.to_string());
            let _ = self.job_tx.send(IconJob {
                url: url.to_string(),
                cache_path: self.cache_dir.join(sanitize_filename(url)),
                ctx: ctx.clone(),
            });
        }
        None
    }
}

fn resolve_cache_dir() -> PathBuf {
    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        return PathBuf::from(local_app_data)
            .join("tli-assistant")
            .join("icon_cache");
    }
    std::env::temp_dir().join("tli-assistant-icon-cache")
}

fn sanitize_filename(url: &str) -> String {
    let mut parts = url.rsplit('/');
    let last = parts.next().unwrap_or("icon.webp");
    let prev = parts.next().unwrap_or("");
    let combined = if !prev.is_empty() && !prev.contains(':') {
        format!("{}_{}", prev, last)
    } else {
        last.to_string()
    };
    combined
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-' { c } else { '_' })
        .collect()
}

fn load_or_fetch_image(
    client: Option<&reqwest::blocking::Client>,
    url: &str,
    cache_path: &PathBuf,
) -> Result<egui::ColorImage, String> {
    let bytes = if let Ok(cached) = std::fs::read(cache_path) {
        if !cached.is_empty() {
            cached
        } else {
            fetch_and_cache(client, url, cache_path)?
        }
    } else {
        fetch_and_cache(client, url, cache_path)?
    };

    let dyn_img = image::load_from_memory(&bytes).map_err(|e| format!("decode error: {}", e))?;
    let rgba = dyn_img.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    Ok(egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()))
}

fn fetch_and_cache(
    client: Option<&reqwest::blocking::Client>,
    url: &str,
    cache_path: &PathBuf,
) -> Result<Vec<u8>, String> {
    let owned_client;
    let c = match client {
        Some(existing) => existing,
        None => {
            owned_client = reqwest::blocking::Client::builder()
                .timeout(std::time::Duration::from_secs(10))
                .user_agent("TLI-Assistant/1.0")
                .build()
                .map_err(|e| e.to_string())?;
            &owned_client
        }
    };

    let resp = c.get(url).send().map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status()));
    }
    let bytes = resp.bytes().map_err(|e| e.to_string())?.to_vec();
    let _ = std::fs::write(cache_path, &bytes);
    Ok(bytes)
}
