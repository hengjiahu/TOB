use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VerificationStatus {
    Verified,
    Unverified,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DamageBucket {
    FlatDamage,
    IncreasedDamage,
    MoreDamage,
    DamageTaken,
    CritRating,
    FlatCritRating,
    MoreCritRating,
    CritDamage,
    AttackCastSpeed,
    MoreSpeed,
    Penetration,
    DoubleDamageChance,
    DamageConversion,
    GainAsExtra,
    AttributeFlat,
    AttributePct,
    LifeFlat,
    LifeInc,
    LifeMore,
    ManaFlat,
    ManaInc,
    ManaMore,
    EnergyShieldFlat,
    EnergyShieldInc,
    EnergyShieldMore,
    ArmorFlat,
    ArmorInc,
    ArmorMore,
    EvasionFlat,
    EvasionInc,
    EvasionMore,
    Resistance,
    MaxResistance,
    BlockChance,
    DamageMitigation,
    SkillAreaPct,
    ProjectileCount,
    ProjectileSpeedPct,
    MoreProjectileSpeedPct,
    MoveSpeedPct,
    MoreMoveSpeedPct,
    ReapRecoveryPct,
    AuraEffectPct,
    SealedManaCompPct,
    BlockRatioPct,
    DamageBufferPct,
    DefensePct,
    NonPhysArmorEffPct,
    AilmentAvoidPct,
    SkillLevel,
    SkillCooldownPct,
    SkillDurationPct,
    IncomingDamageConversion,
    LuckyEffect,
    SpellBurstMax,
    SpellBurstChargeSpeed,
    MoreSpellBurstChargeSpeed,
    #[serde(other)]
    Unclassified,
}

impl DamageBucket {
    pub fn label_zh(&self) -> &'static str {
        match self {
            DamageBucket::FlatDamage => "附加點傷",
            DamageBucket::IncreasedDamage => "傷害加成 (Inc 加算)",
            DamageBucket::MoreDamage => "額外傷害 (More 疊乘)",
            DamageBucket::DamageTaken => "敵人承受傷害 (Taken)",
            DamageBucket::CritRating => "暴擊值加成 (Inc)",
            DamageBucket::FlatCritRating => "基礎暴擊值",
            DamageBucket::MoreCritRating => "額外暴擊值 (More)",
            DamageBucket::CritDamage => "暴擊傷害",
            DamageBucket::AttackCastSpeed => "攻/施速加成 (Inc)",
            DamageBucket::MoreSpeed => "額外攻/施速 (More)",
            DamageBucket::Penetration => "抗性/護甲穿透",
            DamageBucket::DoubleDamageChance => "雙倍傷害機率",
            DamageBucket::DamageConversion => "傷害轉化",
            DamageBucket::GainAsExtra => "額外獲得屬性傷害",
            DamageBucket::AttributeFlat => "基礎屬性 (力/敏/智)",
            DamageBucket::AttributePct => "屬性百分比加成",
            DamageBucket::LifeFlat => "最大生命",
            DamageBucket::LifeInc => "最大生命加成 (Inc)",
            DamageBucket::LifeMore => "額外最大生命 (More)",
            DamageBucket::ManaFlat => "最大魔力",
            DamageBucket::ManaInc => "最大魔力加成 (Inc)",
            DamageBucket::ManaMore => "額外最大魔力 (More)",
            DamageBucket::EnergyShieldFlat => "最大護盾",
            DamageBucket::EnergyShieldInc => "最大護盾加成 (Inc)",
            DamageBucket::EnergyShieldMore => "額外最大護盾 (More)",
            DamageBucket::ArmorFlat => "護甲值",
            DamageBucket::ArmorInc => "護甲值加成 (Inc)",
            DamageBucket::ArmorMore => "額外護甲值 (More)",
            DamageBucket::EvasionFlat => "閃避值",
            DamageBucket::EvasionInc => "閃避值加成 (Inc)",
            DamageBucket::EvasionMore => "額外閃避值 (More)",
            DamageBucket::Resistance => "元素/腐蝕抗性",
            DamageBucket::MaxResistance => "抗性上限",
            DamageBucket::BlockChance => "格擋率",
            DamageBucket::DamageMitigation => "傷害減免",
            DamageBucket::SkillAreaPct => "技能範圍",
            DamageBucket::ProjectileCount => "投射物數量",
            DamageBucket::ProjectileSpeedPct => "投射物速度 (Inc)",
            DamageBucket::MoreProjectileSpeedPct => "額外投射物速度 (More)",
            DamageBucket::MoveSpeedPct => "移動速度 (Inc)",
            DamageBucket::MoreMoveSpeedPct => "額外移動速度 (More)",
            DamageBucket::ReapRecoveryPct => "收割冷卻回復",
            DamageBucket::AuraEffectPct => "光環效果",
            DamageBucket::SealedManaCompPct => "魔力封印補償",
            DamageBucket::BlockRatioPct => "格擋比例",
            DamageBucket::DamageBufferPct => "受傷緩衝",
            DamageBucket::DefensePct => "防禦值加成",
            DamageBucket::NonPhysArmorEffPct => "非物理護甲有效率",
            DamageBucket::AilmentAvoidPct => "避免元素異常狀態",
            DamageBucket::SkillLevel => "技能等級",
            DamageBucket::SkillCooldownPct => "冷卻恢復速度",
            DamageBucket::SkillDurationPct => "技能持續時間",
            DamageBucket::IncomingDamageConversion => "承受傷害轉化",
            DamageBucket::LuckyEffect => "幸運效果",
            DamageBucket::SpellBurstMax => "法術迸發上限",
            DamageBucket::SpellBurstChargeSpeed => "法術迸發充能速度 (Inc)",
            DamageBucket::MoreSpellBurstChargeSpeed => "額外法術迸發充能速度 (More)",
            DamageBucket::Unclassified => "未分類",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GearSlot {
    WeaponMain,
    WeaponOff,
    Helm,
    Chest,
    Gloves,
    Boots,
    Belt,
    Necklace,
    RingLeft,
    RingRight,
}

impl GearSlot {
    pub fn all() -> &'static [GearSlot] {
        &[
            GearSlot::Helm,
            GearSlot::Chest,
            GearSlot::Necklace,
            GearSlot::Gloves,
            GearSlot::Belt,
            GearSlot::Boots,
            GearSlot::RingLeft,
            GearSlot::RingRight,
            GearSlot::WeaponMain,
            GearSlot::WeaponOff,
        ]
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            GearSlot::WeaponMain => "主手武器",
            GearSlot::WeaponOff => "副手武器",
            GearSlot::Helm => "頭部",
            GearSlot::Chest => "胸甲",
            GearSlot::Gloves => "手套",
            GearSlot::Boots => "鞋子",
            GearSlot::Belt => "腰帶",
            GearSlot::Necklace => "項鍊",
            GearSlot::RingLeft => "左戒指",
            GearSlot::RingRight => "右戒指",
        }
    }

    pub fn is_weapon(&self) -> bool {
        matches!(self, GearSlot::WeaponMain | GearSlot::WeaponOff)
    }

    /// 渴血賽季（Vorax Limb）對應部位基底（武器不可為渴血裝備）
    pub fn vorax_limb_info(&self) -> Option<(&'static str, &'static str)> {
        match self {
            GearSlot::Helm => Some(("渴血肢體：腦部", "可縫合頭部、項鍊詞綴與傳奇核心器官")),
            GearSlot::Necklace => Some(("渴血肢體：頸部", "可縫合頭部、項鍊詞綴與傳奇核心器官")),
            GearSlot::Chest => Some(("渴血肢體：胸部", "可縫合手套、胸甲詞綴與傳奇核心器官")),
            GearSlot::Gloves => Some(("渴血肢體：手部", "可縫合手套、胸甲詞綴與傳奇核心器官")),
            GearSlot::Boots => Some(("渴血肢體：腿部", "可縫合鞋子、腰帶、戒指詞綴與傳奇核心器官")),
            GearSlot::Belt => Some(("渴血肢體：腰部", "可縫合鞋子、腰帶、戒指詞綴與傳奇核心器官")),
            GearSlot::RingLeft | GearSlot::RingRight => {
                Some(("渴血肢體：指部", "可縫合鞋子、腰帶、戒指詞綴與傳奇核心器官"))
            }
            GearSlot::WeaponMain | GearSlot::WeaponOff => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum GearKind {
    #[default]
    Crafted,   // 自製裝備
    Legendary, // 傳奇裝備
    Vorax,     // 渴血裝備（僅限非武器部位，全身限 1 件）
}

impl GearKind {
    pub fn label_zh(&self) -> &'static str {
        match self {
            GearKind::Crafted => "自製裝備",
            GearKind::Legendary => "傳奇裝備",
            GearKind::Vorax => "渴血裝備",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParsedAffix {
    pub raw_text: String,
    pub stat_id: Option<String>,
    pub bucket: DamageBucket,
    pub values: Vec<f64>,
    pub confidence: f32,
    pub verification_status: VerificationStatus,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GearAffixSection {
    Base,          // 基礎詞綴
    CorrodedBase,  // 侵蝕基底詞綴
    TowerSequence, // 高塔序列（中階序列 / 高階序列）
    BeltBlending,  // 腰帶調香（中型天賦 / 核心天賦 / 異香天賦）
    Prefix,        // 前綴（自製 / 渴血）
    Suffix,        // 後綴（自製 / 渴血）
    Legendary,     // 傳奇固有詞綴
    VoraxOrgan,    // 渴血縫合傳奇核心詞綴
}

impl GearAffixSection {
    pub fn label_zh(&self) -> &'static str {
        match self {
            GearAffixSection::Base => "基礎",
            GearAffixSection::CorrodedBase => "侵蝕基底",
            GearAffixSection::TowerSequence => "高塔序列",
            GearAffixSection::BeltBlending => "腰帶調香",
            GearAffixSection::Prefix => "前綴",
            GearAffixSection::Suffix => "後綴",
            GearAffixSection::Legendary => "傳奇",
            GearAffixSection::VoraxOrgan => "傳奇核心",
        }
    }
}

/// 結構化單條裝備詞綴（支援 91TOB 風格滑桿數值微調、階級切換、以及侵蝕前後詞條切換）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GearAffixEntry {
    pub section: GearAffixSection,
    #[serde(default)]
    pub tier: String,
    #[serde(default)]
    pub lib: String,
    pub normal_template: String,
    #[serde(default)]
    pub corroded_template: String,
    #[serde(default)]
    pub is_corroded: bool,
    #[serde(default)]
    pub values: Vec<f64>,
    #[serde(default)]
    pub family_idx: Option<usize>,
}

/// 從編年史詞綴範本中擷取所有 `(min–max)` 數值區間
pub fn parse_template_ranges(template: &str) -> Vec<(f64, f64)> {
    let mut ranges = Vec::new();
    let bytes = template.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'(' {
            if let Some(rel_end) = template[i + 1..].find(')') {
                let inner = &template[i + 1..i + 1 + rel_end];
                if let Some((a, b)) = split_range_pair(inner) {
                    ranges.push((a, b));
                }
                i = i + 1 + rel_end + 1;
                continue;
            }
        }
        i += 1;
    }
    ranges
}

fn split_range_pair(inner: &str) -> Option<(f64, f64)> {
    let s = inner.trim();
    // Support en-dash '–', em-dash '—', tilde '~', or hyphen '-' (careful with negative numbers like -20–-10)
    for sep in ['–', '—', '~'] {
        if let Some(pos) = s.find(sep) {
            let left = s[..pos].trim().parse::<f64>().ok()?;
            let right = s[pos + sep.len_utf8()..].trim().parse::<f64>().ok()?;
            return Some((left.min(right), left.max(right)));
        }
    }
    // Fallback hyphen '-' not at index 0
    if s.len() > 1 {
        if let Some(rel) = s[1..].find('-') {
            let pos = 1 + rel;
            let left = s[..pos].trim().parse::<f64>().ok()?;
            let right = s[pos + 1..].trim().parse::<f64>().ok()?;
            return Some((left.min(right), left.max(right)));
        }
    }
    None
}

/// 將詞綴範本中的所有 `(min–max)` 替換為使用者調整後的具體數值
pub fn render_template_with_values(template: &str, values: &[f64]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut i = 0;
    let mut val_idx = 0;
    while i < template.len() {
        if template.as_bytes()[i] == b'(' {
            if let Some(rel_end) = template[i + 1..].find(')') {
                let inner = &template[i + 1..i + 1 + rel_end];
                if let Some((lo, hi)) = split_range_pair(inner) {
                    let v = values.get(val_idx).copied().unwrap_or(hi);
                    val_idx += 1;
                    let is_int = (lo.fract().abs() < 1e-6) && (hi.fract().abs() < 1e-6);
                    if is_int {
                        out.push_str(&format!("{:.0}", v.round()));
                    } else {
                        out.push_str(&format!("{:.1}", v));
                    }
                    i = i + 1 + rel_end + 1;
                    continue;
                }
            }
        }
        let ch = template[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

impl GearAffixEntry {
    pub fn from_template(
        section: GearAffixSection,
        tier: impl Into<String>,
        lib: impl Into<String>,
        normal_template: impl Into<String>,
        corroded_template: impl Into<String>,
        is_corroded: bool,
        family_idx: Option<usize>,
    ) -> Self {
        let normal = normal_template.into();
        let corroded = corroded_template.into();
        let active = if is_corroded && !corroded.is_empty() {
            corroded.as_str()
        } else {
            normal.as_str()
        };
        let values = parse_template_ranges(active)
            .into_iter()
            .map(|(_, hi)| hi)
            .collect();
        Self {
            section,
            tier: tier.into(),
            lib: lib.into(),
            normal_template: normal,
            corroded_template: corroded,
            is_corroded,
            values,
            family_idx,
        }
    }

    pub fn active_template(&self) -> &str {
        if self.is_corroded && !self.corroded_template.is_empty() {
            &self.corroded_template
        } else {
            &self.normal_template
        }
    }

    pub fn can_corrode_upgrade(&self) -> bool {
        !self.corroded_template.is_empty() && self.corroded_template != self.normal_template
    }

    /// 切換範本或侵蝕狀態後，依比例同步各區間滑桿數值（預設滿 Roll）
    pub fn sync_values_to_active_template(&mut self) {
        let ranges = parse_template_ranges(self.active_template());
        self.values = ranges.into_iter().map(|(_, hi)| hi).collect();
    }

    pub fn rendered_text(&self) -> String {
        render_template_with_values(self.active_template(), &self.values)
    }

    /// 轉為計算機可解析格式（保留武器本地詞條的「該裝備」前綴避免重複計入全域，僅正規化防具防禦詞條與簡繁字）
    pub fn calc_text(&self) -> String {
        self.rendered_text()
            .replace("該裝備護甲值", "護甲值")
            .replace("該裝備閃避值", "閃避值")
            .replace("該裝備護盾", "護盾")
            .replace("爆擊", "暴擊")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EquipmentItem {
    pub id: String,
    pub name: String,
    pub slot: GearSlot,
    #[serde(default)]
    pub icon_url: String,
    #[serde(default)]
    pub kind: GearKind,
    #[serde(default)]
    pub is_two_handed: bool,
    #[serde(default)]
    pub base_type: String,
    #[serde(default)]
    pub corroded: bool,
    #[serde(default)]
    pub req_level: u32,
    #[serde(default)]
    pub base_stats: String,
    #[serde(default)]
    pub structured_affixes: Vec<GearAffixEntry>,
    pub affixes: Vec<ParsedAffix>,
}

/// 神格石板 / 天賦板模組
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlateNode {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub affixes: Vec<ParsedAffix>,
}

/// 英雄特性與追憶 (Lv.1 / Lv.45 本源 / Lv.60 守己 / Lv.75 奮進)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HeroMemorySlot {
    pub level: u32,
    pub slot_label: String,
    pub name: String,
    pub enabled: bool,
    pub raw_text: String,
    #[serde(default = "default_enhance_level")]
    pub enhance_level: u32,
    #[serde(default)]
    pub profit_loss_active: bool,
    #[serde(default)]
    pub base_stat_idx: usize,
    #[serde(default)]
    pub revival_idx: usize,
    #[serde(default)]
    pub fixed_affixes: [(usize, f64); 2],
    #[serde(default)]
    pub random_affixes: [(usize, f64); 2],
}

fn default_enhance_level() -> u32 {
    50
}

/// 藥香師 賽琪（甘草前調）藥香瓶單一藥材選擇（連動第 2 主動技能槽位：基礎藥香瓶）
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HerbSelection {
    pub herb_id: String,
    #[serde(default = "default_herb_level")]
    pub level: u8,
}

fn default_herb_level() -> u8 {
    5
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HerbCategory {
    Damage,
    Defense,
    Utility,
}

impl HerbCategory {
    pub fn label_zh(self) -> &'static str {
        match self {
            HerbCategory::Damage => "傷害藥材",
            HerbCategory::Defense => "防禦藥材",
            HerbCategory::Utility => "功能藥材",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct HerbDef {
    pub id: &'static str,
    pub name: &'static str,
    pub category: HerbCategory,
    /// Lv.1 ～ Lv.5 數值（依 TLIDB `Licorice_Note`）
    pub values: [f64; 5],
    pub desc_fmt: &'static str,
    /// 用於 calculator.rs 解析的標準繁中詞條模板（`{v}` 會替換為當前等級數值）
    pub calc_mod_fmt: &'static str,
}

impl HerbDef {
    pub fn value_at(&self, level: u8) -> f64 {
        let idx = (level.clamp(1, 5) - 1) as usize;
        self.values[idx]
    }

    pub fn format_desc(&self, level: u8) -> String {
        let v = self.value_at(level);
        self.desc_fmt.replace("{v}", &format!("{:.0}", v))
    }

    pub fn format_calc_mod(&self, level: u8) -> String {
        if self.calc_mod_fmt.is_empty() {
            return String::new();
        }
        let v = self.value_at(level);
        self.calc_mod_fmt.replace("{v}", &format!("{:.0}", v))
    }
}

/// 藥香師 賽琪（甘草前調）TLIDB 全 9 種藥材（3 傷害 / 3 防禦 / 3 功能）
pub const LICORICE_HERB_DEFS: &[HerbDef] = &[
    // 傷害藥材
    HerbDef {
        id: "sharp_leaf",
        name: "銳葉草",
        category: HerbCategory::Damage,
        values: [8.0, 9.0, 10.0, 11.0, 12.0],
        desc_fmt: "你和召喚物暴擊時，額外 +{v}% 傷害",
        calc_mod_fmt: "額外 +{v}% 傷害",
    },
    HerbDef {
        id: "twin_thorn",
        name: "雙棘花",
        category: HerbCategory::Damage,
        values: [10.0, 11.0, 12.0, 13.0, 14.0],
        desc_fmt: "收割時，+{v}% 的機率收割兩次",
        calc_mod_fmt: "",
    },
    HerbDef {
        id: "spore_mist",
        name: "彌散孢子",
        category: HerbCategory::Damage,
        values: [5.0, 6.0, 7.0, 8.0, 9.0],
        desc_fmt: "施放該技能時，15 米內的敵人額外 +{v}% 受到的傷害，最多 2 層，持續 8 秒",
        calc_mod_fmt: "敵人額外 +{v}% 受到的傷害",
    },
    // 防禦藥材
    HerbDef {
        id: "tough_moss",
        name: "韌苔",
        category: HerbCategory::Defense,
        values: [6.0, 7.0, 8.0, 9.0, 10.0],
        desc_fmt: "存在任意召喚物時，額外 -{v}% 受到的傷害（至多額外 -60%）",
        calc_mod_fmt: "額外 -{v}% 受到的傷害",
    },
    HerbDef {
        id: "ghost_stamen",
        name: "幽靈花蕊",
        category: HerbCategory::Defense,
        values: [6.0, 7.0, 8.0, 9.0, 10.0],
        desc_fmt: "{v}% 的傷害優先抵扣魔力",
        calc_mod_fmt: "",
    },
    HerbDef {
        id: "chameleon_vine",
        name: "變色藤",
        category: HerbCategory::Defense,
        values: [6.0, 7.0, 8.0, 9.0, 10.0],
        desc_fmt: "{v}% 受到的物理傷害轉化為隨機元素傷害",
        calc_mod_fmt: "",
    },
    // 功能藥材（不受靈藥技能效果影響，間隔 0.5 秒）
    HerbDef {
        id: "pod_shell",
        name: "莢果殼",
        category: HerbCategory::Utility,
        values: [3.0, 4.0, 5.0, 5.0, 6.0],
        desc_fmt: "暴擊時，該技能獲得 {v} 充能進度（不受靈藥技能效果影響，間隔 0.5 秒）",
        calc_mod_fmt: "",
    },
    HerbDef {
        id: "gladiolus_leaf",
        name: "劍蘭葉片",
        category: HerbCategory::Utility,
        values: [3.0, 4.0, 5.0, 5.0, 6.0],
        desc_fmt: "造成收割時，該技能獲得 {v} 充能進度（不受靈藥技能效果影響，間隔 0.5 秒）",
        calc_mod_fmt: "",
    },
    HerbDef {
        id: "tumbleweed_seed",
        name: "風滾草種籽",
        category: HerbCategory::Utility,
        values: [2.0, 3.0, 4.0, 4.0, 5.0],
        desc_fmt: "每移動 6 米，該技能獲得 {v} 充能進度（不受靈藥技能效果影響，間隔 0.5 秒）",
        calc_mod_fmt: "",
    },
];

pub fn find_herb_def(herb_id: &str) -> Option<&'static HerbDef> {
    LICORICE_HERB_DEFS.iter().find(|h| h.id == herb_id)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HeroConfig {
    pub hero_name: String,
    pub trait_name: String,
    /// 角色等級（1–100，預設 95；影響官方基礎生命 50+13×(lv-1)、基礎魔力 40+5×(lv-1) 與等級能量）
    #[serde(default = "default_character_level")]
    pub character_level: u32,
    #[serde(default = "default_hero_icon_url")]
    pub icon_url: String,
    pub trait_raw_text: String,
    pub memories: Vec<HeroMemorySlot>,
    /// 由復甦詞綴（「基礎特性新增槽位」或「人造月亮」）解鎖的 Lv.1 額外追憶槽位
    #[serde(default)]
    pub lv1_extra_memory: Option<HeroMemorySlot>,
    /// Lv.45 / Lv.60 / Lv.75 各階選中的英雄特性天賦節點索引（需對應追憶已裝備才會生效）
    #[serde(default = "default_selected_trait_nodes")]
    pub selected_trait_nodes: [Option<usize>; 3],
    /// 藥香師 賽琪（甘草前調）藥香瓶藥材特性選擇（槽位 0/1 = 基礎藥香瓶 2 藥材；槽位 2 = Lv.45 辛味通竅鹽額外藥材）
    #[serde(default)]
    pub herb_choices: [Option<HerbSelection>; 3],
}

fn default_character_level() -> u32 {
    95
}

fn default_selected_trait_nodes() -> [Option<usize>; 3] {
    [Some(0), Some(0), Some(0)]
}

impl HeroConfig {
    /// 有效角色等級（1–100；相容舊存檔 0 時自動回退 95）
    pub fn effective_character_level(&self) -> u32 {
        if self.character_level == 0 {
            95
        } else {
            self.character_level.clamp(1, 100)
        }
    }

    /// 官方編年史基礎最大生命：Lv.1 初始 50 點，每升 1 級 +13 點（Lv.95 = 1272，Lv.100 = 1337）
    pub fn base_max_life(&self) -> f64 {
        50.0 + 13.0 * (self.effective_character_level() - 1) as f64
    }

    /// 官方編年史基礎最大魔力：Lv.1 初始 40 點，每升 1 級 +5 點（Lv.95 = 510，Lv.100 = 535）
    pub fn base_max_mana(&self) -> f64 {
        40.0 + 5.0 * (self.effective_character_level() - 1) as f64
    }

    /// 檢查單一追憶槽是否已裝備且啟用
    pub fn is_memory_equipped(&self, idx: usize) -> bool {
        self.memories.get(idx).is_some_and(|m| {
            m.enabled && (!m.name.trim().is_empty() || !m.raw_text.trim().is_empty())
        })
    }

    /// 前置追憶未安裝，後面的追憶槽不能安裝（Lv.45 -> Lv.60 -> Lv.75）
    pub fn is_memory_slot_unlocked(&self, idx: usize) -> bool {
        match idx {
            0 => true,
            1 => self.is_memory_equipped(0),
            2 => self.is_memory_equipped(0) && self.is_memory_equipped(1),
            _ => false,
        }
    }

    /// 有裝備對應追憶（且前置追憶皆已安裝）才能開啟該階英雄特性天賦
    pub fn is_trait_tier_unlocked(&self, tier_idx: usize) -> bool {
        match tier_idx {
            0 => self.is_memory_equipped(0),
            1 => self.is_memory_equipped(0) && self.is_memory_equipped(1),
            2 => {
                self.is_memory_equipped(0)
                    && self.is_memory_equipped(1)
                    && self.is_memory_equipped(2)
            }
            _ => false,
        }
    }

    /// 檢查其他普通追憶槽是否已選擇復甦詞綴（遊戲規則：角色最多安裝 1 枚已復甦的英雄追憶）
    pub fn revival_conflict_slot(&self, editing_idx: usize) -> Option<usize> {
        self.memories
            .iter()
            .enumerate()
            .take(3)
            .find(|(i, m)| *i != editing_idx && m.revival_idx > 0)
            .map(|(i, _)| i)
    }

    /// 取得目前生效中的復甦追憶槽位與其復甦詞綴（最多 1 條）
    pub fn active_revival_slot(
        &self,
    ) -> Option<(usize, &'static crate::tlidb_revival::MemoryRevivalAffix)> {
        for (idx, mem) in self.memories.iter().enumerate().take(3) {
            if self.is_trait_tier_unlocked(idx) && mem.revival_idx > 0 {
                let affix = crate::tlidb_revival::get_revival_affix(mem.revival_idx);
                if !affix.title.is_empty() && affix.id != "none" {
                    return Some((idx, affix));
                }
            }
        }
        None
    }

    /// 若目前生效的復甦詞綴解鎖了 Lv.1 基礎特性額外追憶槽位，回傳槽位規則
    pub fn lv1_extra_slot_grant(&self) -> Option<crate::tlidb_revival::ExtraSlotGrant> {
        self.active_revival_slot()
            .and_then(|(_, affix)| affix.extra_slot)
    }
}

fn default_hero_icon_url() -> String {
    "https://cdn.tlidb.com/UI/Textures/Common/Icon/Portrait/Rehan/UI_Portrait_Rehan_01_128.webp"
        .to_string()
}

impl HeroConfig {
    /// 全新空白英雄配置（新用戶初次開啟或重置時使用）
    pub fn blank() -> Self {
        Self {
            hero_name: String::new(),
            trait_name: String::new(),
            character_level: default_character_level(),
            icon_url: String::new(),
            trait_raw_text: String::new(),
            memories: vec![
                HeroMemorySlot {
                    level: 45,
                    slot_label: "本源的追憶 (Lv.45)".to_string(),
                    name: String::new(),
                    enabled: true,
                    raw_text: String::new(),
                    enhance_level: 50,
                    profit_loss_active: false,
                    base_stat_idx: 0,
                    revival_idx: 0,
                    fixed_affixes: [(0, 0.0), (0, 0.0)],
                    random_affixes: [(0, 0.0), (0, 0.0)],
                },
                HeroMemorySlot {
                    level: 60,
                    slot_label: "守己的追憶 (Lv.60)".to_string(),
                    name: String::new(),
                    enabled: true,
                    raw_text: String::new(),
                    enhance_level: 50,
                    profit_loss_active: false,
                    base_stat_idx: 0,
                    revival_idx: 0,
                    fixed_affixes: [(0, 0.0), (0, 0.0)],
                    random_affixes: [(0, 0.0), (0, 0.0)],
                },
                HeroMemorySlot {
                    level: 75,
                    slot_label: "奮進的追憶 (Lv.75)".to_string(),
                    name: String::new(),
                    enabled: true,
                    raw_text: String::new(),
                    enhance_level: 50,
                    profit_loss_active: false,
                    base_stat_idx: 0,
                    revival_idx: 0,
                    fixed_affixes: [(0, 0.0), (0, 0.0)],
                    random_affixes: [(0, 0.0), (0, 0.0)],
                },
            ],
            lv1_extra_memory: None,
            selected_trait_nodes: [None, None, None],
            herb_choices: [None, None, None],
        }
    }
}

impl Default for HeroConfig {
    fn default() -> Self {
        Self {
            hero_name: "狂人 雷恩".to_string(),
            trait_name: "怒火".to_string(),
            character_level: default_character_level(),
            icon_url: default_hero_icon_url(),
            trait_raw_text: String::new(),
            memories: vec![
                HeroMemorySlot {
                    level: 45,
                    slot_label: "本源的追憶 (Lv.45)".to_string(),
                    name: String::new(),
                    enabled: true,
                    raw_text: String::new(),
                    enhance_level: 50,
                    profit_loss_active: false,
                    base_stat_idx: 0,
                    revival_idx: 0,
                    fixed_affixes: [(0, 0.0), (0, 0.0)],
                    random_affixes: [(0, 0.0), (0, 0.0)],
                },
                HeroMemorySlot {
                    level: 60,
                    slot_label: "守己的追憶 (Lv.60)".to_string(),
                    name: String::new(),
                    enabled: true,
                    raw_text: String::new(),
                    enhance_level: 50,
                    profit_loss_active: false,
                    base_stat_idx: 0,
                    revival_idx: 0,
                    fixed_affixes: [(0, 0.0), (0, 0.0)],
                    random_affixes: [(0, 0.0), (0, 0.0)],
                },
                HeroMemorySlot {
                    level: 75,
                    slot_label: "奮進的追憶 (Lv.75)".to_string(),
                    name: String::new(),
                    enabled: true,
                    raw_text: String::new(),
                    enhance_level: 50,
                    profit_loss_active: false,
                    base_stat_idx: 0,
                    revival_idx: 0,
                    fixed_affixes: [(0, 0.0), (0, 0.0)],
                    random_affixes: [(0, 0.0), (0, 0.0)],
                },
            ],
            lv1_extra_memory: None,
            selected_trait_nodes: default_selected_trait_nodes(),
            herb_choices: [None, None, None],
        }
    }
}

/// 契靈與命運槽位
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PactspiritSlot {
    pub name: String,
    pub enabled: bool,
    pub raw_text: String,
}

impl Default for PactspiritSlot {
    fn default() -> Self {
        Self {
            name: String::new(),
            enabled: true,
            raw_text: String::new(),
        }
    }
}

/// 條件式增益（對應「條件」分頁）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConditionBuff {
    pub id: String,
    pub name: String,
    pub description: String,
    pub enabled: bool,
    pub raw_text: String,
}

pub fn default_conditions() -> Vec<ConditionBuff> {
    vec![
        ConditionBuff {
            id: "focus_blessing".into(),
            name: "聚能祝福 (4層)".into(),
            description: "每層提供額外傷害（預設範例 4 層共 額外 +16% 傷害）".into(),
            enabled: false,
            raw_text: "額外 +16% 傷害".into(),
        },
        ConditionBuff {
            id: "agility_blessing".into(),
            name: "靈動祝福 (4層)".into(),
            description: "提供攻施速與額外速度（預設範例 +16% 攻擊與施法速度）".into(),
            enabled: false,
            raw_text: "+16% 攻擊與施法速度".into(),
        },
        ConditionBuff {
            id: "curse_vuln".into(),
            name: "敵人處於詛咒 / 脆弱".into(),
            description: "敵人承受額外傷害（預設範例 敵人承受 +18% 傷害）".into(),
            enabled: false,
            raw_text: "敵人承受 +18% 傷害".into(),
        },
        ConditionBuff {
            id: "recent_crit".into(),
            name: "近期造成暴擊".into(),
            description: "觸發暴傷增益（預設範例 +40% 暴擊傷害）".into(),
            enabled: false,
            raw_text: "+40% 暴擊傷害".into(),
        },
        ConditionBuff {
            id: "double_dmg_burst".into(),
            name: "爆發狀態 (雙倍傷害)".into(),
            description: "觸發雙倍傷害機率加成（預設範例 +20% 雙倍傷害機率）".into(),
            enabled: false,
            raw_text: "+20% 雙倍傷害機率".into(),
        },
    ]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SupportCategory {
    #[default]
    NormalActive,
    PassiveOnly,
    ActivationMedium, // ◆ 觸媒
    Noble,            // ★ 華貴
    Sublime,          // ★ 崇高
}

/// 單顆輔助技能寶石（用於 5 連星盤系統）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SupportGem {
    pub name: String,
    pub icon_url: String,
    #[serde(default = "default_skill_level")]
    pub level: u32,
    pub more_pct: f64,
    #[serde(default)]
    pub category: SupportCategory,
    #[serde(default)]
    pub desc: String,
}

impl SupportGem {
    /// 崇高／華貴輔助技能為星級制（1–5★，不隨技能等級縮放；每星提供額外 +4% 傷害，滿星 5★ = +20%）
    pub fn is_star_tier(&self) -> bool {
        matches!(self.category, SupportCategory::Noble | SupportCategory::Sublime)
            || self.name.contains("（華貴）")
            || self.name.contains("（崇高）")
    }

    /// 取得星級（1–5★）；相容舊版存檔預設 level=20 視為滿星 5★
    pub fn effective_stars(&self) -> u32 {
        if self.level == 0 {
            1
        } else if self.level > 5 {
            5
        } else {
            self.level
        }
    }

    /// 顯示用等級／星級標籤（一般輔助 `Lv.20`，華貴／崇高 `5★`）
    pub fn tier_label(&self) -> String {
        if self.is_star_tier() {
            format!("{}★", self.effective_stars())
        } else {
            format!("Lv.{}", self.level)
        }
    }

    /// 依崇高／華貴星級（1–5★）換算總 More%：
    /// 資料庫基準值 `base_5star_more_pct` 已含滿星 5★ (+20%)，
    /// 實際星級 `s` 提供額外 +(4×s)% 疊乘，故 `mult(s) = (1 + base_5star/100) × (1 + 0.04×s) / 1.20`。
    pub fn scale_star_more_pct(base_5star_more_pct: f64, stars: u32) -> f64 {
        let s = stars.clamp(1, 5) as f64;
        let base_mult = (1.0 + base_5star_more_pct / 100.0).max(0.0);
        let star_mult = (1.0 + 0.04 * s) / 1.20;
        let combined_pct = (base_mult * star_mult - 1.0) * 100.0;
        (combined_pct * 10.0).round() / 10.0
    }

    /// 依輔助技能等級（1–30，以 Lv.20 為編年史基準）換算 More 增傷百分比
    pub fn scale_more_pct_for_level(base_lv20_more_pct: f64, level: u32) -> f64 {
        if base_lv20_more_pct.abs() < 1e-6 {
            return 0.0;
        }
        let lv = level.clamp(1, 30) as f64;
        let mult = (1.0 + 0.025 * (lv - 20.0)).max(0.20);
        (base_lv20_more_pct * mult * 10.0).round() / 10.0
    }
}

fn default_skill_level() -> u32 {
    20
}

fn default_is_spell() -> bool {
    true
}

fn default_true() -> bool {
    true
}

/// 主動 / 被動技能與 5 孔輔助連結槽
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillLinkSlot {
    pub is_passive: bool,
    pub name: String,
    pub icon_url: String,
    #[serde(default = "default_skill_level")]
    pub level: u32,
    pub supports: [Option<SupportGem>; 5],
    /// For passive/aura skills: optional flat/inc/more contribution when equipped
    #[serde(default)]
    pub passive_raw_text: String,
    /// Whether this passive/aura skill is toggled on
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// 模組化技能專屬隨機詞綴（程式／協定，最多選 3 條）
    #[serde(default)]
    pub modular_affixes: Vec<String>,
}

impl SkillLinkSlot {
    pub fn empty(is_passive: bool) -> Self {
        Self {
            is_passive,
            name: String::new(),
            icon_url: String::new(),
            level: 20,
            supports: [None, None, None, None, None],
            passive_raw_text: String::new(),
            enabled: true,
            modular_affixes: Vec::new(),
        }
    }

    pub fn is_modular_skill(&self) -> bool {
        self.name.trim().starts_with("模組：")
    }
}

pub fn default_active_skills() -> Vec<SkillLinkSlot> {
    vec![
        SkillLinkSlot {
            is_passive: false,
            name: "裂變火球".to_string(),
            icon_url: default_skill_icon_url(),
            level: 20,
            supports: [
                Some(SupportGem {
                    name: "法術集中".to_string(),
                    icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Support_SpellConcentration_128.webp".to_string(),
                    level: 20,
                    more_pct: 30.0,
                    category: SupportCategory::NormalActive,
                    desc: "輔助範圍法術技能。；被輔助技能 -15% 技能範圍；被輔助技能額外 +30% 傷害".to_string(),
                }),
                Some(SupportGem {
                    name: "過載".to_string(),
                    icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/UI_Skill_Overload_Icon_128.webp".to_string(),
                    level: 20,
                    more_pct: 32.0,
                    category: SupportCategory::NormalActive,
                    desc: "輔助法術技能。；每有 1 層聚能祝福，被輔助技能額外 +4% 傷害，上限 8 層".to_string(),
                }),
                Some(SupportGem {
                    name: "提高暴擊傷害".to_string(),
                    icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Support_IncreasedCriticalDamage_128.webp".to_string(),
                    level: 20,
                    more_pct: 35.5,
                    category: SupportCategory::NormalActive,
                    desc: "輔助擊中敵人的技能。；被輔助技能暴擊時，額外 35.5% 傷害".to_string(),
                }),
                None,
                None,
            ],
            passive_raw_text: String::new(),
            enabled: true,
            modular_affixes: Vec::new(),
        },
        SkillLinkSlot::empty(false),
        SkillLinkSlot::empty(false),
        SkillLinkSlot::empty(false),
        SkillLinkSlot::empty(false),
    ]
}

pub fn default_passive_skills() -> Vec<SkillLinkSlot> {
    vec![
        SkillLinkSlot {
            is_passive: true,
            name: "魔力沸騰".to_string(),
            icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Skill_BoilingMana_128.webp".to_string(),
            level: 20,
            supports: [None, None, None, None, None],
            passive_raw_text: "額外 +16.65% 法術傷害".to_string(),
            enabled: true,
            modular_affixes: Vec::new(),
        },
        SkillLinkSlot {
            is_passive: true,
            name: "石膚術".to_string(),
            icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Skill_StoneSkin_128.webp".to_string(),
            level: 20,
            supports: [None, None, None, None, None],
            passive_raw_text: String::new(),
            enabled: true,
            modular_affixes: Vec::new(),
        },
        SkillLinkSlot::empty(true),
        SkillLinkSlot::empty(true),
    ]
}

/// 主動技能 / 輔助技能連結
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillSetup {
    pub name: String,
    #[serde(default = "default_skill_icon_url")]
    pub icon_url: String,
    #[serde(default = "default_skill_level")]
    pub level: u32,
    #[serde(default = "default_is_spell")]
    pub is_spell: bool,
    pub base_flat_min: f64,
    pub base_flat_max: f64,
    pub added_damage_effectiveness: f64,
    pub base_speed: f64,
    pub base_crit_chance_pct: f64,
    pub base_crit_damage_pct: f64,
    pub support_more_multipliers_pct: Vec<f64>,
    #[serde(default = "default_support_names")]
    pub support_names: Vec<String>,
    /// 單次施法命中段數（多投射物霰彈 / 重疊爆炸命中數，預設 1）
    #[serde(default = "default_hit_count_per_cast")]
    pub hit_count_per_cast: u32,
    pub verification_status: VerificationStatus,
}

impl SkillSetup {
    #[allow(clippy::too_many_arguments)]
    pub fn apply_skill_level_scaling(
        &mut self,
        lv20_flat_min: f64,
        lv20_flat_max: f64,
        lv20_eff: f64,
        base_speed: f64,
        base_crit_pct: f64,
        is_spell: bool,
        level: u32,
    ) {
        let clamped = level.clamp(1, 30);
        self.level = clamped;
        self.is_spell = is_spell;
        self.base_speed = base_speed;
        self.base_crit_chance_pct = base_crit_pct;
        self.verification_status = VerificationStatus::Verified;

        if clamped == 20 {
            self.base_flat_min = lv20_flat_min;
            self.base_flat_max = lv20_flat_max;
            self.added_damage_effectiveness = lv20_eff;
        } else if is_spell {
            let mult = 1.105_f64.powi((clamped as i32) - 20);
            self.base_flat_min = lv20_flat_min * mult;
            self.base_flat_max = lv20_flat_max * mult;
            self.added_damage_effectiveness = lv20_eff;
        } else {
            let delta = (clamped as i32) - 20;
            let flat_mult = 1.06_f64.powi(delta);
            let eff = (lv20_eff * (1.0 + 0.035 * ((clamped as f64) - 20.0))).max(0.1);
            self.base_flat_min = lv20_flat_min * flat_mult;
            self.base_flat_max = lv20_flat_max * flat_mult;
            self.added_damage_effectiveness = eff;
        }
    }
}

fn default_support_names() -> Vec<String> {
    vec![
        "元素融合".to_string(),
        "精準施法".to_string(),
        "暴擊強化".to_string(),
    ]
}

fn default_skill_icon_url() -> String {
    "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/CommonSkill/128/Icon_Skill_Fireball_128.webp"
        .to_string()
}

fn default_hit_count_per_cast() -> u32 {
    1
}

impl SkillSetup {
    /// 全新空白主技能設定（未裝備任何主動技能時使用）
    pub fn blank() -> Self {
        Self {
            name: String::new(),
            icon_url: String::new(),
            level: 20,
            is_spell: true,
            base_flat_min: 0.0,
            base_flat_max: 0.0,
            added_damage_effectiveness: 1.0,
            base_speed: 1.0,
            base_crit_chance_pct: 5.0,
            base_crit_damage_pct: 150.0,
            support_more_multipliers_pct: Vec::new(),
            support_names: Vec::new(),
            hit_count_per_cast: 1,
            verification_status: VerificationStatus::Unverified,
        }
    }
}

impl Default for SkillSetup {
    fn default() -> Self {
        Self {
            name: "裂變火球".to_string(),
            icon_url: default_skill_icon_url(),
            level: 20,
            is_spell: true,
            base_flat_min: 80.0,
            base_flat_max: 120.0,
            added_damage_effectiveness: 1.0,
            base_speed: 2.0,
            base_crit_chance_pct: 5.0,
            base_crit_damage_pct: 150.0,
            support_more_multipliers_pct: vec![25.0, 20.0, 15.0],
            support_names: default_support_names(),
            hit_count_per_cast: 1,
            verification_status: VerificationStatus::Unverified,
        }
    }
}

/// 角色面板基準（從遊戲截圖 OCR 或手動輸入取得，作為初版 BD 快照）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BaselineBuckets {
    pub flat_damage_min: f64,
    pub flat_damage_max: f64,
    pub increased_damage_pct: f64,
    pub more_multipliers_pct: Vec<f64>,
    #[serde(default)]
    pub taken_damage_pct: f64,
    pub increased_crit_rating_pct: f64,
    pub crit_damage_pct: f64,
    pub increased_speed_pct: f64,
    pub penetration_pct: f64,
    pub enemy_resistance_pct: f64,
    #[serde(default = "default_enemy_armor_mit_pct")]
    pub enemy_armor_mit_pct: f64,
    #[serde(default = "default_enemy_non_phys_armor_eff")]
    pub enemy_non_phys_armor_eff: f64,
    #[serde(default)]
    pub double_damage_chance_pct: f64,
}

fn default_enemy_armor_mit_pct() -> f64 {
    60.0
}

fn default_enemy_non_phys_armor_eff() -> f64 {
    0.6
}

impl BaselineBuckets {
    /// 全新空白傷害桶（歸零，預設 Lv.75 木樁基準：抗性 40%、護甲減傷 60%、非物理護甲有效率 60%）
    pub fn blank() -> Self {
        Self {
            flat_damage_min: 0.0,
            flat_damage_max: 0.0,
            increased_damage_pct: 0.0,
            more_multipliers_pct: Vec::new(),
            taken_damage_pct: 0.0,
            increased_crit_rating_pct: 0.0,
            crit_damage_pct: 150.0,
            increased_speed_pct: 0.0,
            penetration_pct: 0.0,
            enemy_resistance_pct: 40.0,
            enemy_armor_mit_pct: 60.0,
            enemy_non_phys_armor_eff: 0.6,
            double_damage_chance_pct: 0.0,
        }
    }
}

impl Default for BaselineBuckets {
    fn default() -> Self {
        Self {
            flat_damage_min: 0.0,
            flat_damage_max: 0.0,
            increased_damage_pct: 150.0,
            more_multipliers_pct: vec![30.0],
            taken_damage_pct: 0.0,
            increased_crit_rating_pct: 100.0,
            crit_damage_pct: 150.0,
            increased_speed_pct: 20.0,
            penetration_pct: 0.0,
            enemy_resistance_pct: 40.0,
            enemy_armor_mit_pct: 60.0,
            enemy_non_phys_armor_eff: 0.6,
            double_damage_chance_pct: 0.0,
        }
    }
}

/// 生存與等效生命池 (EHP) 基準面板
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DefenseBaseline {
    pub max_life: f64,
    pub max_energy_shield: f64,
    pub armor: f64,
    #[serde(default)]
    pub evasion: f64,
    #[serde(default = "default_base_mana")]
    pub max_mana: f64,
    #[serde(default)]
    pub strength: f64,
    #[serde(default)]
    pub dexterity: f64,
    #[serde(default)]
    pub intelligence: f64,
    pub fire_res_pct: f64,
    pub cold_res_pct: f64,
    pub lightning_res_pct: f64,
    pub erosion_res_pct: f64,
    pub global_dr_pct: f64,
}

fn default_base_mana() -> f64 {
    490.0
}

impl DefenseBaseline {
    /// 全新空白防禦面板（未裝備／無天賦時皆為 0）
    pub fn blank() -> Self {
        Self {
            max_life: 0.0,
            max_energy_shield: 0.0,
            armor: 0.0,
            evasion: 0.0,
            max_mana: 0.0,
            strength: 0.0,
            dexterity: 0.0,
            intelligence: 0.0,
            fire_res_pct: 0.0,
            cold_res_pct: 0.0,
            lightning_res_pct: 0.0,
            erosion_res_pct: 0.0,
            global_dr_pct: 0.0,
        }
    }
}

impl Default for DefenseBaseline {
    fn default() -> Self {
        Self {
            max_life: 3500.0,
            max_energy_shield: 1500.0,
            armor: 12000.0,
            evasion: 0.0,
            max_mana: default_base_mana(),
            strength: 0.0,
            dexterity: 0.0,
            intelligence: 0.0,
            fire_res_pct: 75.0,
            cold_res_pct: 75.0,
            lightning_res_pct: 75.0,
            erosion_res_pct: 40.0,
            global_dr_pct: 10.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuildContext {
    pub build_name: String,
    pub season: String,
    #[serde(default)]
    pub hero: HeroConfig,
    pub main_skill: SkillSetup,
    #[serde(default = "default_active_skills")]
    pub active_skills: Vec<SkillLinkSlot>,
    #[serde(default = "default_passive_skills")]
    pub passive_skills: Vec<SkillLinkSlot>,
    pub baseline: BaselineBuckets,
    #[serde(default)]
    pub defense: DefenseBaseline,
    pub equipped: BTreeMap<GearSlot, EquipmentItem>,
    pub slates: Vec<SlateNode>,
    #[serde(default)]
    pub slate_board: crate::slates::SlateBoard,
    #[serde(default = "default_pactspirits")]
    pub pactspirits: Vec<PactspiritSlot>,
    #[serde(default)]
    pub pact_board: crate::pacts::PactBoard,
    #[serde(default)]
    pub talent_board: crate::talents::TalentBoard,
    #[serde(default = "default_conditions")]
    pub conditions: Vec<ConditionBuff>,
    #[serde(default)]
    pub custom_mods_text: String,
    #[serde(default)]
    pub follower: crate::tlidb_followers::FollowerSetup,
}

impl BuildContext {
    /// 主手裝備雙手武器時，副手槽位必須鎖定禁止輸入
    pub fn is_offhand_locked(&self) -> bool {
        self.equipped
            .get(&GearSlot::WeaponMain)
            .is_some_and(|w| w.is_two_handed)
    }

    /// 取得目前全身已裝備渴血裝備的槽位（全身最多僅限 1 件）
    pub fn current_vorax_slot(&self) -> Option<GearSlot> {
        self.equipped
            .iter()
            .find(|(slot, it)| !slot.is_weapon() && it.kind == GearKind::Vorax)
            .map(|(slot, _)| *slot)
    }

    /// 將主動技能槽位 0（主技能）的名稱、圖示與 5 孔輔助寶石同步到 `main_skill`
    #[allow(dead_code)]
    pub fn sync_main_skill_from_active_slot0(&mut self) {
        if let Some(slot0) = self.active_skills.first() {
            if slot0.name.is_empty() {
                self.main_skill = SkillSetup::blank();
                return;
            }
            self.main_skill.name = slot0.name.clone();
            self.main_skill.icon_url = slot0.icon_url.clone();
            self.main_skill.level = slot0.level.clamp(1, 30);
            if let Some(entry) = crate::tlidb_skills::FULL_ACTIVE_SKILLS
                .iter()
                .find(|s| s.name == slot0.name)
            {
                self.main_skill.is_spell = entry.is_spell;
                self.main_skill.base_crit_chance_pct = entry.base_crit_pct;
            } else if self.main_skill.is_spell {
                self.main_skill.base_crit_chance_pct = 5.0;
            }
            self.main_skill.support_more_multipliers_pct.clear();
            self.main_skill.support_names.clear();
            for gem in slot0.supports.iter().flatten() {
                self.main_skill.support_more_multipliers_pct.push(gem.more_pct);
                self.main_skill.support_names.push(gem.name.clone());
            }
        }
    }

    /// 建立完全空白的新角色構築（供新用戶首次開啟與一鍵重置使用）
    pub fn blank() -> Self {
        Self {
            build_name: "新建構築".to_string(),
            season: "SS-Current".to_string(),
            hero: HeroConfig::blank(),
            main_skill: SkillSetup::blank(),
            active_skills: (0..5).map(|_| SkillLinkSlot::empty(false)).collect(),
            passive_skills: (0..4).map(|_| SkillLinkSlot::empty(true)).collect(),
            baseline: BaselineBuckets::blank(),
            defense: DefenseBaseline::blank(),
            equipped: BTreeMap::new(),
            slates: Vec::new(),
            slate_board: crate::slates::SlateBoard::default(),
            pactspirits: default_pactspirits(),
            pact_board: crate::pacts::PactBoard::default(),
            talent_board: crate::talents::TalentBoard::default(),
            conditions: default_conditions(),
            custom_mods_text: String::new(),
            follower: Default::default(),
        }
    }
}

fn default_pactspirits() -> Vec<PactspiritSlot> {
    vec![
        PactspiritSlot {
            name: "契靈槽位 #1".to_string(),
            enabled: true,
            raw_text: String::new(),
        },
        PactspiritSlot {
            name: "契靈槽位 #2".to_string(),
            enabled: true,
            raw_text: String::new(),
        },
        PactspiritSlot {
            name: "契靈槽位 #3".to_string(),
            enabled: true,
            raw_text: String::new(),
        },
    ]
}

impl Default for BuildContext {
    fn default() -> Self {
        Self {
            build_name: "初版 BD 快照".to_string(),
            season: "SS-Current".to_string(),
            hero: HeroConfig::default(),
            main_skill: SkillSetup::default(),
            active_skills: default_active_skills(),
            passive_skills: default_passive_skills(),
            baseline: BaselineBuckets::default(),
            defense: DefenseBaseline::default(),
            equipped: BTreeMap::new(),
            slates: Vec::new(),
            slate_board: crate::slates::SlateBoard::default(),
            pactspirits: default_pactspirits(),
            pact_board: crate::pacts::PactBoard::default(),
            talent_board: crate::talents::TalentBoard::default(),
            conditions: default_conditions(),
            custom_mods_text: String::new(),
            follower: Default::default(),
        }
    }
}
