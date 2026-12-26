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
    EsRechargeSpeedPct,
    CullThresholdPct,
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
            DamageBucket::EsRechargeSpeedPct => "護盾充能速度",
            DamageBucket::CullThresholdPct => "生命淘汰門檻",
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
    let (left_s, right_s) = crate::effects::parse_helpers::split_range_dash(inner)?;
    let left = left_s.trim().parse::<f64>().ok()?;
    let right = right_s.trim().parse::<f64>().ok()?;
    Some((left.min(right), left.max(right)))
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

    /// 轉為計算機可解析格式（保留「該裝備…」前綴以區分武器／防具本地詞條與全域詞條，僅統一簡繁字）
    pub fn calc_text(&self) -> String {
        self.rendered_text().replace("爆擊", "暴擊")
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

/// 傳奇裝備最多可侵蝕強化的詞條數量
pub const MAX_LEGENDARY_CORRODED_AFFIXES: usize = 2;
/// 非手套傳奇裝備最多可擁有的侵蝕基礎詞數量（僅災燼手套特例允許最多 4 條且可與侵蝕強化並存）
pub const MAX_LEGENDARY_NON_GLOVE_CORRODED_BASE: usize = 1;

impl EquipmentItem {
    /// 判斷是否為盾牌裝備（副手可裝備武器或盾牌，盾牌具護甲/閃避/護盾底材而非武器攻擊面板）
    pub fn is_shield(&self) -> bool {
        self.base_type.contains("盾")
            || (self.slot == GearSlot::WeaponOff
                && (self.base_stats.contains("護甲")
                    || self.base_stats.contains("閃避")
                    || self.base_stats.contains("護盾")))
    }

    /// 檢查並清洗傳奇裝備侵蝕規則：
    /// 1. 傳奇裝備最多 2 條侵蝕強化詞。
    /// 2. 侵蝕基礎詞與傳奇侵蝕強化詞不可同時存在（僅手套部位因災燼手套特例允許並存）。
    /// 3. 非手套傳奇裝備侵蝕基礎詞上限 1 條（手套特例最多 4 條）。
    pub fn sanitize_legendary_corruption(&mut self, slot: GearSlot) -> Vec<String> {
        let mut warnings = Vec::new();
        if self.kind != GearKind::Legendary {
            return warnings;
        }
        let allows_dual_corrode = slot == GearSlot::Gloves;
        let max_corr_base = if allows_dual_corrode {
            4
        } else {
            MAX_LEGENDARY_NON_GLOVE_CORRODED_BASE
        };
        let mut modified = false;

        if !self.structured_affixes.is_empty() {
            // 1. 限制侵蝕基礎詞數量
            let mut corr_base_seen = 0usize;
            let before_len = self.structured_affixes.len();
            self.structured_affixes.retain(|e| {
                if e.section == GearAffixSection::CorrodedBase {
                    corr_base_seen += 1;
                    corr_base_seen <= max_corr_base
                } else {
                    true
                }
            });
            if self.structured_affixes.len() < before_len {
                modified = true;
                warnings.push(format!(
                    "[{}] {}：侵蝕基礎詞超出上限（最多 {} 條），已移除多餘條目",
                    slot.label_zh(),
                    self.name,
                    max_corr_base
                ));
            }

            // 2. 限制傳奇侵蝕強化詞最多 2 條
            let mut corr_leg_count = 0usize;
            let mut reverted_excess = 0usize;
            for entry in &mut self.structured_affixes {
                if entry.section == GearAffixSection::Legendary && entry.is_corroded {
                    corr_leg_count += 1;
                    if corr_leg_count > MAX_LEGENDARY_CORRODED_AFFIXES {
                        entry.is_corroded = false;
                        entry.sync_values_to_active_template();
                        reverted_excess += 1;
                        modified = true;
                    }
                }
            }
            if reverted_excess > 0 {
                warnings.push(format!(
                    "[{}] {}：傳奇裝備最多 {} 條侵蝕強化詞，已將多出的 {} 條還原為未侵蝕",
                    slot.label_zh(),
                    self.name,
                    MAX_LEGENDARY_CORRODED_AFFIXES,
                    reverted_excess
                ));
            }

            // 3. 非手套部位：侵蝕基礎詞與傳奇侵蝕強化詞嚴格互斥
            let has_corr_base = self
                .structured_affixes
                .iter()
                .any(|e| e.section == GearAffixSection::CorrodedBase);
            let has_corr_leg = self
                .structured_affixes
                .iter()
                .any(|e| e.section == GearAffixSection::Legendary && e.is_corroded);
            if !allows_dual_corrode && has_corr_base && has_corr_leg {
                self.structured_affixes
                    .retain(|e| e.section != GearAffixSection::CorrodedBase);
                modified = true;
                warnings.push(format!(
                    "[{}] {}：非手套傳奇裝備不可同時擁有「侵蝕基礎詞」與「侵蝕強化詞」（僅災燼手套特例），已移除侵蝕基礎詞",
                    slot.label_zh(),
                    self.name
                ));
            }

            if modified {
                let calc_block = self
                    .structured_affixes
                    .iter()
                    .map(|e| e.calc_text())
                    .collect::<Vec<_>>()
                    .join("\n");
                self.affixes = crate::ocr::parse_affix_block(&calc_block, 0.95, 0.85);
                self.corroded = self
                    .structured_affixes
                    .iter()
                    .any(|e| e.is_corroded || e.section == GearAffixSection::CorrodedBase);
            }
        }
        warnings
    }

    /// 強制以 `structured_affixes` 重建 `affixes`，封死 JSON 手動偷改 `affixes` 造假數值／虛構詞條的漏洞；
    /// 同時針對自製裝備檢查非編年史標準前後綴（`family_idx.is_none()`）發出警示。
    pub fn sync_affixes_from_structured(&mut self, slot: GearSlot) -> Vec<String> {
        let mut warnings = Vec::new();
        if self.structured_affixes.is_empty() {
            return warnings;
        }
        let calc_block = self
            .structured_affixes
            .iter()
            .map(|e| e.calc_text())
            .collect::<Vec<_>>()
            .join("\n");
        let rebuilt = crate::ocr::parse_affix_block(&calc_block, 0.95, 0.85);

        let norm = |list: &[ParsedAffix]| -> Vec<String> {
            list.iter()
                .map(|a| a.raw_text.trim().replace('爆', "暴").replace(' ', ""))
                .filter(|s| !s.is_empty())
                .collect()
        };
        let prev_norm = norm(&self.affixes);
        let next_norm = norm(&rebuilt);
        if prev_norm != next_norm {
            warnings.push(format!(
                "[{}] {}：偵測到 JSON `affixes` 與結構化詞條不一致（疑遭手動竄改），已強制依 `structured_affixes` 重建",
                slot.label_zh(),
                self.name
            ));
        }
        self.affixes = rebuilt;
        self.corroded = self
            .structured_affixes
            .iter()
            .any(|e| e.is_corroded || e.section == GearAffixSection::CorrodedBase);

        if self.kind == GearKind::Crafted {
            let custom_ps_cnt = self
                .structured_affixes
                .iter()
                .filter(|e| {
                    matches!(e.section, GearAffixSection::Prefix | GearAffixSection::Suffix)
                        && e.family_idx.is_none()
                        && !e.calc_text().trim().is_empty()
                })
                .count();
            if custom_ps_cnt > 0 {
                warnings.push(format!(
                    "[{}] {}：偵測到 {} 條非編年史標準前後綴（family_idx 為空，疑似手動拼裝詞條），請確認裝備來源",
                    slot.label_zh(),
                    self.name,
                    custom_ps_cnt
                ));
            }
        }
        warnings
    }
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
        calc_mod_fmt: "{v}% 受到的物理傷害轉化為隨機元素傷害",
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

    /// 強制校驗英雄追憶復甦規則：全角色普通 3 槽最多僅能安裝 1 枚復甦追憶，且 Lv.1 額外追憶槽位不可帶復甦詞
    pub fn sanitize_revival_rules(&mut self) -> Vec<String> {
        let mut warnings = Vec::new();
        let mut revival_used = false;
        let slot_labels = ["Lv.45 本源", "Lv.60 守己", "Lv.75 奮進"];
        for (idx, mem) in self.memories.iter_mut().enumerate().take(3) {
            if mem.revival_idx >= crate::tlidb_revival::TLIDB_REVIVAL_AFFIXES.len() {
                mem.revival_idx = 0;
            }
            let has_raw_revival = mem.raw_text.lines().any(is_revival_affix_line);
            let has_revival = mem.revival_idx > 0 || has_raw_revival;
            if has_revival {
                if revival_used {
                    let prev_rev_idx = mem.revival_idx;
                    mem.revival_idx = 0;
                    mem.raw_text = strip_revival_from_memory_raw(&mem.raw_text, prev_rev_idx);
                    warnings.push(format!(
                        "[追憶 · {}] 角色同時最多僅能安裝 1 顆復甦追憶，已清除超出的復甦詞綴",
                        slot_labels[idx]
                    ));
                } else {
                    revival_used = true;
                }
            }
        }
        if let Some(extra) = &mut self.lv1_extra_memory {
            let has_raw = extra.raw_text.lines().any(is_revival_affix_line);
            if extra.revival_idx > 0 || has_raw {
                let prev_rev_idx = extra.revival_idx;
                extra.revival_idx = 0;
                extra.raw_text = strip_revival_from_memory_raw(&extra.raw_text, prev_rev_idx);
                warnings.push("[追憶 · Lv.1 額外槽位] 額外追憶槽位不可攜帶復甦詞綴，已自動清除".to_string());
            }
        }
        warnings
    }
}

/// 判斷追憶單行詞條是否屬於「復甦詞綴」（僅比對明確的復甦標記、標題與完整描述，避免誤傷一般固定／隨機詞綴如「額外 +20% 傷害」）
pub fn is_revival_affix_line(line: &str) -> bool {
    let t = line.trim();
    if t.is_empty() {
        return false;
    }
    if t.contains("[復甦]")
        || t.contains("【復甦】")
        || t.contains("復甦詞綴")
        || t.contains("[复苏]")
        || t.contains("【复苏】")
        || t.contains("人造月亮")
    {
        return true;
    }
    crate::tlidb_revival::TLIDB_REVIVAL_AFFIXES
        .iter()
        .skip(1)
        .any(|aff| {
            (!aff.title.is_empty() && t.contains(aff.title))
                || (!aff.description.is_empty() && t == aff.description.trim())
        })
}

/// 從追憶 raw_text 中移除復甦詞綴行（若有指定 `revival_idx`，亦精準移除該復甦詞寫入的 `calc_mod_text` 行）
pub fn strip_revival_from_memory_raw(raw: &str, revival_idx: usize) -> String {
    let mut target_calc_lines: Vec<String> = if revival_idx > 0 {
        crate::tlidb_revival::get_revival_affix(revival_idx)
            .calc_mod_text
            .lines()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect()
    } else {
        Vec::new()
    };
    raw.lines()
        .filter(|line| {
            if is_revival_affix_line(line) {
                return false;
            }
            let t = line.trim();
            if let Some(pos) = target_calc_lines.iter().position(|c| c == t) {
                target_calc_lines.remove(pos);
                return false;
            }
            true
        })
        .collect::<Vec<_>>()
        .join("\n")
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

/// 條件頁手動覆寫三大祝福層數與戰意點數（`None` = 預設滿層／固定值／100 點）
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ConditionResourceOverrides {
    pub focus_blessing_stacks: Option<i32>,
    pub agility_blessing_stacks: Option<i32>,
    pub tenacity_blessing_stacks: Option<i32>,
    pub fervor_rating: Option<f64>,
}

pub fn default_conditions() -> Vec<ConditionBuff> {
    vec![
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
    #[serde(default = "default_enemy_resistance_pct")]
    pub enemy_resistance_pct: f64,
    #[serde(default = "default_enemy_armor_mit_pct")]
    pub enemy_armor_mit_pct: f64,
    #[serde(default = "default_enemy_non_phys_armor_eff")]
    pub enemy_non_phys_armor_eff: f64,
    #[serde(default)]
    pub double_damage_chance_pct: f64,
}

/// 終局目標防禦基準（對齊 Lv.85 幽邃以上／首領征伐·邪龍）
pub const ENDGAME_ENEMY_RESISTANCE_PCT: f64 = 60.0;
pub const ENDGAME_ENEMY_ARMOR_MIT_PCT: f64 = 80.0;
pub const ENDGAME_ENEMY_NON_PHYS_ARMOR_EFF: f64 = 0.6;

fn default_enemy_resistance_pct() -> f64 {
    ENDGAME_ENEMY_RESISTANCE_PCT
}

fn default_enemy_armor_mit_pct() -> f64 {
    ENDGAME_ENEMY_ARMOR_MIT_PCT
}

fn default_enemy_non_phys_armor_eff() -> f64 {
    ENDGAME_ENEMY_NON_PHYS_ARMOR_EFF
}

impl BaselineBuckets {
    /// 全新空白傷害桶（歸零，預設 Lv.85 終局基準：抗性 60%、護甲減傷 80%、非物理護甲有效率 60%）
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
            enemy_resistance_pct: ENDGAME_ENEMY_RESISTANCE_PCT,
            enemy_armor_mit_pct: ENDGAME_ENEMY_ARMOR_MIT_PCT,
            enemy_non_phys_armor_eff: ENDGAME_ENEMY_NON_PHYS_ARMOR_EFF,
            double_damage_chance_pct: 0.0,
        }
    }

    /// 強制對齊終局 Lv.85 敵人防禦基準（抗性 60% · 護甲減傷 80% · 非物理護甲有效率 60%）；若有改動回傳 true
    pub fn enforce_endgame_lv85_target(&mut self) -> bool {
        let changed = (self.enemy_resistance_pct - ENDGAME_ENEMY_RESISTANCE_PCT).abs() > 0.01
            || (self.enemy_armor_mit_pct - ENDGAME_ENEMY_ARMOR_MIT_PCT).abs() > 0.01
            || (self.enemy_non_phys_armor_eff - ENDGAME_ENEMY_NON_PHYS_ARMOR_EFF).abs() > 0.001;
        if changed {
            self.enemy_resistance_pct = ENDGAME_ENEMY_RESISTANCE_PCT;
            self.enemy_armor_mit_pct = ENDGAME_ENEMY_ARMOR_MIT_PCT;
            self.enemy_non_phys_armor_eff = ENDGAME_ENEMY_NON_PHYS_ARMOR_EFF;
        }
        changed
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
            enemy_resistance_pct: ENDGAME_ENEMY_RESISTANCE_PCT,
            enemy_armor_mit_pct: ENDGAME_ENEMY_ARMOR_MIT_PCT,
            enemy_non_phys_armor_eff: ENDGAME_ENEMY_NON_PHYS_ARMOR_EFF,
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
    /// 條件頁三大祝福層數與戰意點數滑桿覆寫（無產出手段時強制鎖定為 0）
    #[serde(default)]
    pub resource_overrides: ConditionResourceOverrides,
    /// 條件頁統一情境手動開關（神域內、引導溢出、魔靈之源、恢復技能臨時狀態）
    #[serde(default)]
    pub situational_toggles: crate::effects::SituationalToggles,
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

    /// 統一 BD 規則校驗與自動清洗（供 JSON 匯入與載入存檔時呼叫，防止任何繞過 UI 的違規配置）
    pub fn sanitize_and_validate(&mut self) -> Vec<String> {
        let mut warnings = Vec::new();
        self.hero.character_level = self.hero.character_level.clamp(1, 100);

        // 1. 英雄追憶復甦上限（全角色最多 1 顆）
        warnings.extend(self.hero.sanitize_revival_rules());

        // 2. 傳奇裝備侵蝕規則（最多 2 條侵蝕強化；非手套不可與侵蝕基礎詞並存）+ 強制由 structured_affixes 同步 affixes 防竄改
        let slots: Vec<GearSlot> = self.equipped.keys().copied().collect();
        for slot in slots {
            if let Some(item) = self.equipped.get_mut(&slot) {
                warnings.extend(item.sanitize_legendary_corruption(slot));
                warnings.extend(item.sync_affixes_from_structured(slot));
            }
        }

        // 3. 雙手武器鎖定副手 & 全身渴血限 1 件提示
        if self.is_offhand_locked() && self.equipped.contains_key(&GearSlot::WeaponOff) {
            warnings.push("[副手武器] 主手已裝備雙手武器，副手詞綴將不計入計算".to_string());
        }
        let vorax_cnt = self
            .equipped
            .iter()
            .filter(|(s, it)| !s.is_weapon() && it.kind == GearKind::Vorax)
            .count();
        if vorax_cnt > 1 {
            warnings.push(format!("[渴血裝備] 全身最多裝備 1 件渴血裝備（目前 {} 件），超出部分將不計入計算", vorax_cnt));
        }

        // 4. 神格石板盤面與規則檢核（並清除已棄用的舊版 slates 欄位，防止繞過 6×6 棋盤檢核）
        if !self.slates.is_empty() {
            let legacy_cnt = self.slates.len();
            self.slates.clear();
            warnings.push(format!(
                "[神格石板] 偵測到 {} 塊舊版未驗證石板（slates 欄位），已清除以防繞過 6×6 八角棋盤規則",
                legacy_cnt
            ));
        }
        let slate_eval = crate::slates::evaluate_slate_board(&self.slate_board);
        warnings.extend(slate_eval.warnings);

        // 5. 契約天命數量上限檢核
        let pact_eval = crate::pacts::evaluate_pact_board(&self.pact_board);
        warnings.extend(pact_eval.warnings);

        // 6. 自訂詞條（custom_mods_text）警示：避免手動塞入高額額外傷害被誤認為純裝備計算結果
        let custom_lines = self
            .custom_mods_text
            .lines()
            .map(|l| l.trim())
            .filter(|l| !l.is_empty() && !l.starts_with("//") && !l.starts_with('#'))
            .count();
        if custom_lines > 0 {
            warnings.push(format!(
                "[自訂詞條] 目前啟用 {} 條手動自訂詞條（custom_mods_text），DPS 含手動覆寫加成，非純裝備與天賦計算結果",
                custom_lines
            ));
        }

        warnings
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

    /// 強制對齊終局 Lv.85 敵人防禦基準；若有調整回傳 true
    pub fn enforce_endgame_lv85_target(&mut self) -> bool {
        self.baseline.enforce_endgame_lv85_target()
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
            resource_overrides: ConditionResourceOverrides::default(),
            situational_toggles: crate::effects::SituationalToggles::default(),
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
            resource_overrides: ConditionResourceOverrides::default(),
            situational_toggles: crate::effects::SituationalToggles::default(),
            custom_mods_text: String::new(),
            follower: Default::default(),
        }
    }
}

#[cfg(test)]
mod rule_validation_tests {
    use super::*;
    use crate::pacts::{evaluate_pact_board, PactBoard};
    use crate::slates::{evaluate_slate_board, GodKind, PlacedSlate, SlateBoard, SlateKind};

    fn make_leg_entry(norm: &str, corr: &str, is_corroded: bool) -> GearAffixEntry {
        GearAffixEntry::from_template(
            GearAffixSection::Legendary,
            "傳奇",
            "傳奇",
            norm,
            corr,
            is_corroded,
            None,
        )
    }

    fn make_corr_base_entry(norm: &str) -> GearAffixEntry {
        GearAffixEntry::from_template(
            GearAffixSection::CorrodedBase,
            "侵蝕基底",
            "侵蝕基底",
            norm,
            "",
            false,
            None,
        )
    }

    #[test]
    fn legendary_non_glove_caps_at_two_corroded_and_forbids_corroded_base_combo() {
        let mut item = EquipmentItem {
            id: "test_helm".into(),
            name: "測試傳奇頭".into(),
            slot: GearSlot::Helm,
            icon_url: String::new(),
            kind: GearKind::Legendary,
            is_two_handed: false,
            base_type: "力量頭盔".into(),
            corroded: true,
            req_level: 80,
            base_stats: String::new(),
            structured_affixes: vec![
                make_corr_base_entry("+10% 最大生命"),
                make_leg_entry("+10% 傷害", "+20% 傷害", true),
                make_leg_entry("+10% 法術傷害", "+20% 法術傷害", true),
                make_leg_entry("+10% 元素傷害", "+20% 元素傷害", true),
            ],
            affixes: vec![],
        };
        let warns = item.sanitize_legendary_corruption(GearSlot::Helm);
        assert!(warns.len() >= 2, "應回報超額侵蝕強化與互斥警告: {:?}", warns);
        let corr_leg = item
            .structured_affixes
            .iter()
            .filter(|e| e.section == GearAffixSection::Legendary && e.is_corroded)
            .count();
        let corr_base = item
            .structured_affixes
            .iter()
            .filter(|e| e.section == GearAffixSection::CorrodedBase)
            .count();
        assert_eq!(corr_leg, 2);
        assert_eq!(corr_base, 0);
    }

    #[test]
    fn legendary_glove_allows_aember_base_plus_two_corroded_affixes() {
        let mut item = EquipmentItem {
            id: "test_gloves".into(),
            name: "原初災燼".into(),
            slot: GearSlot::Gloves,
            icon_url: String::new(),
            kind: GearKind::Legendary,
            is_two_handed: false,
            base_type: "力量手套".into(),
            corroded: true,
            req_level: 80,
            base_stats: String::new(),
            structured_affixes: vec![
                make_corr_base_entry("+10% 傷害"),
                make_corr_base_entry("+10% 法術傷害"),
                make_corr_base_entry("+10% 元素傷害"),
                make_corr_base_entry("+10% 攻擊速度"),
                make_leg_entry("+10% 傷害", "+20% 傷害", true),
                make_leg_entry("+10% 暴擊傷害", "+25% 暴擊傷害", true),
            ],
            affixes: vec![],
        };
        let warns = item.sanitize_legendary_corruption(GearSlot::Gloves);
        assert!(warns.is_empty(), "災燼手套特例不應報錯: {:?}", warns);
        assert_eq!(
            item.structured_affixes
                .iter()
                .filter(|e| e.section == GearAffixSection::CorrodedBase)
                .count(),
            4
        );
        assert_eq!(
            item.structured_affixes
                .iter()
                .filter(|e| e.section == GearAffixSection::Legendary && e.is_corroded)
                .count(),
            2
        );
    }

    #[test]
    fn hero_memories_enforce_single_revival() {
        let mut hero = HeroConfig::default();
        hero.memories[0].revival_idx = 1;
        hero.memories[0].raw_text = "[復甦] 測試復甦1\n+10% 傷害".into();
        hero.memories[1].revival_idx = 2;
        hero.memories[1].raw_text = "[復甦] 測試復甦2\n+15% 傷害".into();
        let warns = hero.sanitize_revival_rules();
        assert_eq!(warns.len(), 1);
        assert_eq!(hero.memories[0].revival_idx, 1);
        assert_eq!(hero.memories[1].revival_idx, 0);
        assert!(!hero.memories[1].raw_text.contains("[復甦]"));
        assert!(hero.memories[1].raw_text.contains("+15% 傷害"));
    }

    #[test]
    fn slate_board_rejects_corner_cells_and_overlaps() {
        let mut board = SlateBoard::default();
        // (0, 0) 是 6x6 八角切角棋盤的禁用角落格！
        board.slates.push(PlacedSlate {
            uid: 1,
            kind: SlateKind::FallingStarlight,
            god: GodKind::Knowledge,
            x: 0,
            y: 0,
            rotation: 0,
            flip_h: false,
            flip_v: false,
            variant: 0,
            talent_ids: vec![Some("min_dmg_10".into())],
            custom_raw_text: String::new(),
            copy_dir: crate::slates::CopyDirection::Right,
        });
        let eval = evaluate_slate_board(&board);
        assert!(eval.invalid_slate_reasons.contains_key(&1));
        assert!(eval.active_entries.is_empty());
    }

    #[test]
    fn pact_board_caps_micro_destinies_at_limit() {
        let mut board = PactBoard::default();
        // 3 sectors × 6 micro ring slots = 18 micro destinies (limit is 9 without undetermined expansion!)
        for sec in &mut board.sectors {
            for r_idx in 0..9 {
                if r_idx % 3 != 2 {
                    sec.ring_overrides[r_idx] = Some("micro_dmg_1".into());
                }
            }
        }
        // 找一個真實存在的小型命運 ID 來填入
        if let Some(micro_def) = crate::tlidb_pacts::DESTINY_DEFS
            .iter()
            .find(|d| d.destiny_type == crate::tlidb_pacts::DestinyType::MicroFate)
        {
            for sec in &mut board.sectors {
                for r_idx in 0..9 {
                    if r_idx % 3 != 2 {
                        sec.ring_overrides[r_idx] = Some(micro_def.id.to_string());
                    }
                }
            }
            let eval = evaluate_pact_board(&board);
            let active_micro = eval.effects.iter().filter(|e| e.is_overridden && e.active).count();
            assert_eq!(active_micro, eval.limits.max_micro);
        }
    }

    #[test]
    fn tampered_affixes_overwritten_by_structured() {
        let mut item = EquipmentItem {
            id: "test_wand".into(),
            name: "測試法杖".into(),
            slot: GearSlot::WeaponMain,
            icon_url: String::new(),
            kind: GearKind::Crafted,
            is_two_handed: false,
            base_type: "法杖".into(),
            corroded: false,
            req_level: 86,
            base_stats: String::new(),
            structured_affixes: vec![GearAffixEntry::from_template(
                GearAffixSection::Prefix,
                "T0",
                "",
                "+110% 暴擊傷害",
                "",
                false,
                None,
            )],
            affixes: vec![],
        };
        // 模擬惡意 JSON 偷改 affixes 塞入高額虛構詞條
        item.affixes = crate::ocr::parse_affix_block("額外 +180% 擊中傷害\n+999% 暴擊傷害", 0.95, 0.85);
        let warns = item.sync_affixes_from_structured(GearSlot::WeaponMain);
        assert!(warns.iter().any(|w| w.contains("疑遭手動竄改")));
        assert!(warns.iter().any(|w| w.contains("非編年史標準前後綴")));
        assert_eq!(item.affixes.len(), 1);
        assert!(item.affixes[0].raw_text.contains("110%"));
    }

    #[test]
    fn resource_sustain_blood_magic_and_mana_stacking() {
        // 1. 耗血流派（秘法：魔力消耗的 100% 轉換為生命消耗）
        let mut bm = BuildContext::default();
        bm.custom_mods_text = "魔力消耗的 100% 轉換為生命消耗\n+20% 生命返還".to_string();
        let bm_res = crate::calculator::calculate_build_dps(&bm, true);
        let sus = &bm_res.sheet.sustain;
        assert!(sus.uses_life_cost, "秘法應啟用生命消耗");
        assert!((sus.life_cost_conv_pct - 100.0).abs() < 1e-6);
        assert!(sus.mana_cost_per_cast < 1e-6);
        assert!(sus.life_cost_per_cast > 0.0);
        assert!(sus.life_leech_per_sec > 0.0, "生命返還應計入每秒生命回復");

        // 2. 萬藍流派（複合詞綴 +18% 最大魔力， +140 技能消耗 + 魔力自然恢復速度 + 額外消耗魔力）
        let mut ms = BuildContext::default();
        ms.custom_mods_text =
            "+5000 最大魔力\n+18% 最大魔力， +140 技能消耗\n+150% 魔力自然恢復速度\n施放時消耗 5% 最大魔力"
                .to_string();
        let ms_res = crate::calculator::calculate_build_dps(&ms, true);
        let ms_sus = &ms_res.sheet.sustain;
        let expected_ms_regen = (7.0 + ms_res.sheet.max_mana * 0.0175) * 2.5;
        assert!(
            (ms_sus.mana_regen_per_sec - expected_ms_regen).abs() < 0.5,
            "應符合編年史官方魔力自然恢復公式 (7 + 1.75% 最大魔力) × (1 + 150%) = {:.1}，實際為 {}",
            expected_ms_regen,
            ms_sus.mana_regen_per_sec
        );
        assert!(
            ms_sus.mana_cost_per_cast > 350.0,
            "複合詞綴 +140 技能消耗與 5% 最大魔力耗藍應正確疊加，實際為 {}",
            ms_sus.mana_cost_per_cast
        );

        // 3. -X 技能消耗壓低耗藍至接近 0，即使魔力封印高仍可 100% 永續
        let mut reduced = BuildContext::default();
        reduced.custom_mods_text = "-12 技能消耗\n-12 技能消耗".to_string();
        let red_res = crate::calculator::calculate_build_dps(&reduced, true);
        assert!(
            red_res.sheet.sustain.mana_cost_per_cast < 1e-6,
            "-24 技能消耗應將一般技能耗藍壓至 0，實際為 {}",
            red_res.sheet.sustain.mana_cost_per_cast
        );
        assert!(
            (red_res.sheet.sustain.sustainable_uptime_pct - 100.0).abs() < 1e-6,
            "耗藍壓至 0 時應為 100% 永續"
        );

        // 4. 萬藍核心傳奇（冰川魔盾 + 暴君的鐵腕 + 生息代償）最近 4 秒消耗魔力動態堆傷
        let mut ms_stacked = ms.clone();
        ms_stacked.custom_mods_text.push_str(
            "\n最近每消耗 1000 魔力，攻擊和法術附加 15 - 26 點物理傷害，最多疊加 200 層\
             \n最近每消耗 880 魔力， +5% 暴擊值和暴擊傷害\
             \n最近每消耗 100 魔力， +6% 法術傷害，最高 216%",
        );
        let ms_stacked_res = crate::calculator::calculate_build_dps(&ms_stacked, true);
        assert!(
            ms_stacked_res.estimated_dps > ms_res.estimated_dps * 1.25,
            "冰川魔盾 + 暴君的鐵腕 + 生息代償應透過最近 4 秒實戰耗藍顯著堆高 DPS（原 {:.1} -> 疊加 {:.1}）",
            ms_res.estimated_dps,
            ms_stacked_res.estimated_dps
        );

        // 5. 大法師之手（技能消耗固定為 X + 每有 75 最大魔力額外 +1% 法術傷害，至多 70%）
        let mut archmage_base = BuildContext::default();
        archmage_base.custom_mods_text = "+8000 最大魔力\n+200% 魔力自然恢復速度".to_string();
        let arch_base_res = crate::calculator::calculate_build_dps(&archmage_base, true);
        let mut archmage = archmage_base.clone();
        archmage.custom_mods_text.push_str(
            "\n額外 +25% 最大魔力\
             \n技能消耗固定為 100\
             \n每有 75 最大魔力，額外 +1% 法術傷害，至多 70%",
        );
        let arch_res = crate::calculator::calculate_build_dps(&archmage, true);
        assert!(
            (arch_res.sheet.sustain.mana_cost_per_cast - 100.0).abs() < 1.0,
            "大法師之手應將技能消耗固定為 100，實際為 {}",
            arch_res.sheet.sustain.mana_cost_per_cast
        );
        assert!(
            arch_res.estimated_dps > arch_base_res.estimated_dps * 1.5,
            "大法師之手應依最大魔力提供最高 70% 額外法術傷害（原 {:.1} -> 裝備後 {:.1}）",
            arch_base_res.estimated_dps,
            arch_res.estimated_dps
        );

        // 6. 舞鋒者的雙指（「使用技能時，消耗 10% 當前生命」含全形逗號）+ 觸媒：靜止攻擊（持續「使用」，非觸發）
        let mut bm_finger = bm.clone();
        bm_finger.custom_mods_text.push_str(
            "\n+3000 最大生命\
             \n使用技能時，消耗 10% 當前生命\
             \n最近每消耗 3300 生命，攻擊附加 21 - 27 點物理傷害，最多疊加 170 層",
        );
        if let Some(slot0) = bm_finger.active_skills.first_mut() {
            slot0.supports[0] = Some(SupportGem {
                name: "觸媒：靜止攻擊".to_string(),
                icon_url: String::new(),
                level: 20,
                more_pct: 41.9,
                category: SupportCategory::ActivationMedium,
                desc: "靜止時，自動使用被輔助攻擊技能持續攻擊 25 米內最近的敵人；被輔助技能被 (16–20) 級定力輔助".to_string(),
            });
        }
        bm_finger.sync_main_skill_from_active_slot0();
        let bm_finger_res = crate::calculator::calculate_build_dps(&bm_finger, true);
        assert!(
            !bm_finger_res.sheet.sustain.is_auto_triggered,
            "觸媒：靜止攻擊為「持續使用」而非觸發，應正常計入資源消耗"
        );
        assert!(
            bm_finger_res.sheet.sustain.life_cost_per_cast > bm_finger_res.sheet.max_life * 0.09,
            "舞鋒者的雙指「使用技能時，消耗 10% 當前生命」應正確計入單次耗血，實際為 {}",
            bm_finger_res.sheet.sustain.life_cost_per_cast
        );

        // 7. 攻擊技能（碎冰刺擊）裝備傳奇單手劍（臨別索求，無內建 base_stats）應自動回退 Lv.86 單手劍底材並產出正常 DPS
        let mut atk = BuildContext::default();
        atk.main_skill.name = "碎冰刺擊".to_string();
        atk.main_skill.is_spell = false;
        atk.main_skill.base_flat_min = 0.0;
        atk.main_skill.base_flat_max = 0.0;
        atk.main_skill.added_damage_effectiveness = 3.23;
        if let Some(slot0) = atk.active_skills.first_mut() {
            slot0.name = "碎冰刺擊".to_string();
            slot0.supports[0] = Some(SupportGem {
                name: "觸媒：靜止攻擊".to_string(),
                icon_url: String::new(),
                level: 20,
                more_pct: 41.9,
                category: SupportCategory::ActivationMedium,
                desc: "靜止時，自動使用被輔助攻擊技能持續攻擊 25 米內最近的敵人；被輔助技能被 (16–20) 級定力輔助".to_string(),
            });
        }
        atk.sync_main_skill_from_active_slot0();
        atk.equipped.insert(
            GearSlot::WeaponMain,
            EquipmentItem {
                id: "item_WeaponMain".to_string(),
                name: "臨別索求".to_string(),
                slot: GearSlot::WeaponMain,
                icon_url: String::new(),
                kind: GearKind::Legendary,
                is_two_handed: false,
                base_type: "單手劍".to_string(),
                corroded: false,
                req_level: 86,
                base_stats: String::new(),
                structured_affixes: vec![],
                affixes: crate::ocr::parse_affix_block(
                    "+130% 該裝備物理傷害\n+35% 該裝備攻擊暴擊值\n+25% 該裝備攻擊速度",
                    0.95,
                    0.85,
                ),
            },
        );
        let atk_res = crate::calculator::calculate_build_dps(&atk, true);
        assert!(
            atk_res.estimated_dps > 1000.0,
            "攻擊技能裝備傳奇單手劍臨別索求應套用武器基礎傷害並產出正常 DPS，實際為 {}",
            atk_res.estimated_dps
        );

        // 8. 實際穿戴於裝備欄的冰川魔盾（非自訂文字）不可被 is_conditional_affix_line 攔截：
        // 未達 1000 耗藍門檻時應顯示 0 層提示；達門檻時應實質增加點傷與 DPS
        let mut shield_low = atk.clone();
        shield_low.equipped.insert(
            GearSlot::WeaponOff,
            EquipmentItem {
                id: "item_WeaponOff".to_string(),
                name: "冰川魔盾".to_string(),
                slot: GearSlot::WeaponOff,
                icon_url: String::new(),
                kind: GearKind::Legendary,
                is_two_handed: false,
                base_type: "智慧盾牌".to_string(),
                corroded: true,
                req_level: 82,
                base_stats: String::new(),
                structured_affixes: vec![],
                affixes: crate::ocr::parse_affix_block(
                    "+420 最大魔力\n每秒自然恢復 360 魔力\n最近每消耗 1000 魔力，攻擊和法術附加 23 - 28 點物理傷害，最多疊加 200 層",
                    0.95,
                    0.85,
                ),
            },
        );
        let shield_low_res = crate::calculator::calculate_build_dps(&shield_low, true);
        assert!(
            shield_low_res
                .sources
                .flat
                .iter()
                .any(|s| s.detail.contains("最近每消耗") && s.value_text.contains("0 層")),
            "穿戴冰川魔盾但 4 秒耗藍未達 1000 時，點傷面板應顯示 0 層門檻提示，實際 sources.flat = {:?}",
            shield_low_res.sources.flat
        );
        let mut shield_high = shield_low.clone();
        shield_high.custom_mods_text = "+4000 最大魔力\n+200% 魔力自然恢復速度\n技能消耗固定為 400".to_string();
        let shield_high_res = crate::calculator::calculate_build_dps(&shield_high, true);
        assert!(
            shield_high_res.estimated_dps > shield_low_res.estimated_dps * 1.15,
            "穿戴冰川魔盾且 4 秒耗藍超過 1000 時，點傷應實際疊層並顯著提升 DPS（原 {:.1} -> 疊層後 {:.1}）",
            shield_low_res.estimated_dps,
            shield_high_res.estimated_dps
        );

        // 9. 冰結 (Frostbite) 與 冰封 (Freeze) 驗證：
        // 基礎 10 + 90 冰結值上限 = 100 → 應觸發冰結（+100% 冰冷承傷）與冰封，並顯著提升碎冰刺擊 DPS
        let mut fb_bd = atk.clone();
        fb_bd.custom_mods_text =
            "[凍傷] 造成擊中冰冷傷害時，施加冰結\n+50 冰結值上限\n+40 冰結值上限".to_string();
        let fb_res = crate::calculator::calculate_build_dps(&fb_bd, true);
        assert!(fb_res.sheet.frostbite_active, "應觸發冰結狀態");
        assert!(fb_res.sheet.freeze_active, "冰結值達 100 應觸發冰封狀態");
        assert!(
            (fb_res.sheet.frostbite_rating - 100.0).abs() < 1e-6,
            "冰結值應為 100，實際為 {}",
            fb_res.sheet.frostbite_rating
        );
        assert!(
            (fb_res.sheet.frostbite_cold_taken_pct - 100.0).abs() < 1e-6,
            "100 冰結值（0% 冰結效果）應提供 +100% 冰冷承傷，實際為 {}",
            fb_res.sheet.frostbite_cold_taken_pct
        );
        assert!(
            fb_res.estimated_dps > atk_res.estimated_dps * 2.2,
            "100 冰結值（+100% 冰冷承傷）+ 碎冰刺擊內建冰結連動應使 DPS 超過 2.2 倍（無冰結 {:.1} -> 100 冰結 {:.1}）",
            atk_res.estimated_dps,
            fb_res.estimated_dps
        );

        // 10. 傳奇項鍊【幻影】「滿魔時，每封印 13% 生命，+1 核心技能等級」驗證：
        // 透過精密封印轉化使生命封印 >= 26%（且魔力封印 0%），主技能有效等級應增加且 DPS 顯著上升
        let mut phantasm_bd = atk.clone();
        let mut aura_slot = SkillLinkSlot::empty(true);
        aura_slot.name = "狂猛".to_string();
        aura_slot.supports[0] = Some(SupportGem {
            name: "精密 封印轉化".to_string(),
            icon_url: String::new(),
            level: 20,
            more_pct: 0.0,
            category: SupportCategory::PassiveOnly,
            desc: String::new(),
        });
        aura_slot.supports[1] = Some(SupportGem {
            name: "精密 節流".to_string(),
            icon_url: String::new(),
            level: 20,
            more_pct: 0.0,
            category: SupportCategory::PassiveOnly,
            desc: String::new(),
        });
        phantasm_bd.passive_skills = vec![aura_slot];
        let phantasm_base_res = crate::calculator::calculate_build_dps(&phantasm_bd, true);
        phantasm_bd.equipped.insert(
            GearSlot::Necklace,
            EquipmentItem {
                id: "item_Necklace".to_string(),
                name: "幻影".to_string(),
                slot: GearSlot::Necklace,
                icon_url: String::new(),
                kind: GearKind::Legendary,
                is_two_handed: false,
                base_type: "項鍊".to_string(),
                corroded: true,
                req_level: 86,
                base_stats: String::new(),
                structured_affixes: vec![],
                affixes: crate::ocr::parse_affix_block(
                    "+150 最大魔力\n滿魔時，每封印 13% 生命，+1 核心技能等級\n滿魔時，你擁有 20 級法術增幅\n+100% 最大魔力",
                    0.95,
                    0.85,
                ),
            },
        );
        let phantasm_res = crate::calculator::calculate_build_dps(&phantasm_bd, true);
        let expected_bonus = (phantasm_res.sheet.sealed_life_pct / 13.0).floor() as u32;
        assert!(expected_bonus >= 1, "測試前提應至少封印 13% 生命，實際為 {:.1}%", phantasm_res.sheet.sealed_life_pct);
        assert_eq!(
            phantasm_res.sheet.main_skill_effective_level,
            phantasm_base_res.sheet.main_skill_effective_level + expected_bonus,
            "幻影每封印 13% 生命應增加 {} 級核心技能等級（基礎 {} -> 應為 {}，實際 {}）",
            expected_bonus,
            phantasm_base_res.sheet.main_skill_effective_level,
            phantasm_base_res.sheet.main_skill_effective_level + expected_bonus,
            phantasm_res.sheet.main_skill_effective_level
        );

        // 11. 自製戒指底材「+4% 元素抗性」+ 相連複合詞綴「+16% 元素抗性+16% 腐蝕抗性」驗證：
        // 應同時提供 +20% 火焰/冰冷/閃電抗性 與 +16% 腐蝕抗性
        let mut ring_bd = atk.clone();
        ring_bd.equipped.insert(
            GearSlot::RingLeft,
            EquipmentItem {
                id: "item_RingLeft".to_string(),
                name: "千虹輝映之佑戒".to_string(),
                slot: GearSlot::RingLeft,
                icon_url: String::new(),
                kind: GearKind::Crafted,
                is_two_handed: false,
                base_type: "戒指".to_string(),
                corroded: false,
                req_level: 82,
                base_stats: "+4% 元素抗性".to_string(),
                structured_affixes: vec![],
                affixes: crate::ocr::parse_affix_block(
                    "+16% 元素抗性+16% 腐蝕抗性",
                    0.95,
                    0.85,
                ),
            },
        );
        let ring_res = crate::calculator::calculate_build_dps(&ring_bd, true);
        let d_fire = ring_res.sheet.fire_res_uncapped_pct - atk_res.sheet.fire_res_uncapped_pct;
        let d_cold = ring_res.sheet.cold_res_uncapped_pct - atk_res.sheet.cold_res_uncapped_pct;
        let d_light =
            ring_res.sheet.lightning_res_uncapped_pct - atk_res.sheet.lightning_res_uncapped_pct;
        let d_ero = ring_res.sheet.erosion_res_uncapped_pct - atk_res.sheet.erosion_res_uncapped_pct;
        assert!(
            (d_fire - 20.0).abs() < 1e-6
                && (d_cold - 20.0).abs() < 1e-6
                && (d_light - 20.0).abs() < 1e-6,
            "千虹輝映之佑戒應淨增 +20% 火/冰/電抗性，實際淨增 火={:.1}% 冰={:.1}% 電={:.1}%",
            d_fire,
            d_cold,
            d_light
        );
        assert!(
            (d_ero - 16.0).abs() < 1e-6,
            "千虹輝映之佑戒應淨增 +16% 腐蝕抗性，實際淨增 {:.1}%",
            d_ero
        );
    }

    #[test]
    fn verify_exported_bds() {
        let paths = [
            r"C:\Users\JC\Downloads\exports\bd3_youga1_fifth_vel_mana.json",
            r"C:\Users\JC\Downloads\exports\bd3_youga1_fifth_vel_mana (1).json",
            r"C:\Users\JC\Downloads\exports\test_blood_magic_sustain.json",
            r"C:\Users\JC\Downloads\exports\test_mana_stacking_sustain.json",
            r"C:\Users\JC\Downloads\exports\test_mana.json",
        ];
        for p in paths {
            let Ok(content) = std::fs::read_to_string(p) else {
                println!("[skip] 找不到本機檔案：{}", p);
                continue;
            };
            let mut bd: BuildContext =
                serde_json::from_str(&content).expect("JSON 反序列化失敗");
            bd.sync_main_skill_from_active_slot0();
            let warnings = bd.sanitize_and_validate();
            let slate_eval = evaluate_slate_board(&bd.slate_board);
            let pact_eval = evaluate_pact_board(&bd.pact_board);
            let dps_res = crate::calculator::calculate_build_dps(&bd, true);

            println!("\n=== 檢驗檔案：{} ===", p);
            println!("• 偵測到違規總數：{} 項", warnings.len());
            for (i, w) in warnings.iter().enumerate() {
                println!("  {}. {}", i + 1, w);
            }
            println!(
                "• 神格石板：總置入 {} 塊 / 違規停用 {} 塊 / 生效詞條 {} 條",
                bd.slate_board.slates.len(),
                slate_eval.invalid_slate_reasons.len(),
                slate_eval.active_entries.len()
            );
            println!(
                "• 契約天命：小型 {}/{}、中型 {}/{}、實際生效覆蓋命運 {} 條",
                pact_eval.limits.used_micro,
                pact_eval.limits.max_micro,
                pact_eval.limits.used_medium,
                pact_eval.limits.max_medium,
                pact_eval.effects.iter().filter(|e| e.is_overridden && e.active).count()
            );
            let rev_cnt = bd
                .hero
                .memories
                .iter()
                .take(3)
                .filter(|m| m.revival_idx > 0 || m.raw_text.lines().any(is_revival_affix_line))
                .count();
            println!("• 英雄追憶：清洗後含復甦追憶數 = {}（上限 1）", rev_cnt);
            println!(
                "• 清洗後理論 DPS：{:.2}（單擊 {:.2} · 攻施速 {:.2}/s · hit_count_per_cast={} · 核心Lv={}）",
                dps_res.estimated_dps,
                dps_res.avg_hit,
                dps_res.buckets.effective_speed,
                bd.main_skill.hit_count_per_cast,
                dps_res.sheet.main_skill_effective_level
            );
            let sh = &dps_res.sheet;
            let su = &sh.sustain;
            println!(
                "• 面板：力={:.0} 敏={:.0} 智={:.0} | 血={:.0} 盾={:.0} 魔={:.0} (inc={:.1}% more={:.1}%) | 封印 魔={:.1}% 血={:.1}% 補償={:.1}%",
                sh.strength, sh.dexterity, sh.intelligence,
                sh.max_life, sh.max_energy_shield, sh.max_mana, sh.mana_inc_pct, sh.mana_more_pct,
                sh.sealed_mana_pct, sh.sealed_life_pct, sh.sealed_mana_comp_pct
            );
            println!(
                "• 抗性(未限)：火={:.1}% 冰={:.1}% 電={:.1}% 腐={:.1}% | 冰結={:.0} 冰封={}",
                sh.fire_res_uncapped_pct, sh.cold_res_uncapped_pct, sh.lightning_res_uncapped_pct, sh.erosion_res_uncapped_pct,
                sh.frostbite_rating, sh.freeze_active
            );
            println!(
                "• 資源續航：單次耗魔={:.1} 每秒耗魔={:.1} 每秒回魔={:.1} 淨回魔={:+.1} | 淨回血={:+.1} | 狀態={}",
                su.mana_cost_per_cast, su.mana_cost_per_sec, su.mana_recovery_per_sec, su.mana_net_per_sec,
                su.life_net_per_sec, su.status_label
            );

            assert!(rev_cnt <= 1, "復甦追憶不得超過 1 顆");
            for (_slot, item) in &bd.equipped {
                if item.kind == GearKind::Legendary && !item.structured_affixes.is_empty() {
                    let corr_leg = item
                        .structured_affixes
                        .iter()
                        .filter(|e| e.section == GearAffixSection::Legendary && e.is_corroded)
                        .count();
                    assert!(corr_leg <= MAX_LEGENDARY_CORRODED_AFFIXES);
                }
            }
            assert!(
                pact_eval.effects.iter().filter(|e| e.is_overridden && e.active).count()
                    <= pact_eval.limits.max_micro + pact_eval.limits.max_medium
            );
        }
    }

    #[test]
    fn current_mana_cost_and_mana_parser_regressions() {
        // 1. 「消耗 X% 當前魔力」不應誤乘最大魔力導致每秒耗藍爆表與卡藍，穩態耗藍應收斂至回魔上限
        let mut bd = BuildContext::default();
        bd.custom_mods_text = "\
            +30000 最大魔力\n\
            每秒自然恢復 3% 魔力\n\
            技能消耗固定為 86\n\
            +400% 攻擊與施法速度\n\
            施放核心技能時，消耗 4% 當前魔力，間隔 0.03 秒\n\
            施放核心技能時，消耗 5.6% 當前魔力，間隔 0.03 秒"
            .to_string();
        let res = crate::calculator::calculate_build_dps(&bd, true);
        let sus = &res.sheet.sustain;
        assert_eq!(sus.cur_mana_cost_entries.len(), 2);
        assert!(
            sus.mana_cost_per_sec <= sus.mana_recovery_per_sec + 0.5,
            "消耗當前魔力的穩態每秒耗藍 ({:.1}) 不可超過每秒回魔 ({:.1})",
            sus.mana_cost_per_sec,
            sus.mana_recovery_per_sec
        );
        assert!(
            (sus.sustainable_uptime_pct - 100.0).abs() < 1e-6,
            "回魔大於基礎固定耗藍時，「消耗當前魔力」不應造成卡藍（實際永續率 {:.1}%）",
            sus.sustainable_uptime_pct
        );

        // 2. 契靈「女武神的夜巡」不應把「每消耗 2% 最大魔力，獲得一層女武神頌」誤算成 +2% 最大魔力
        let mut pact_bd = BuildContext::default();
        pact_bd.pact_board.sectors[0].pact_slug = Some("Valkyrie%27s_Night_Patrol".to_string());
        pact_bd.pact_board.sectors[0].level = 6;
        let pact_res = crate::calculator::calculate_build_dps(&pact_bd, true);
        assert!(
            pact_res.sheet.mana_inc_pct.abs() < 1e-6,
            "女武神的夜巡「每消耗 2% 最大魔力」不可誤判為 +2% 最大魔力，實際 mana_inc_pct = {}",
            pact_res.sheet.mana_inc_pct
        );

        // 3. 異度稜鏡【神機妙算】裝備於天賦板時，不可重複多加一次額外 +13% 最大魔力
        let mut prism_bd = BuildContext::default();
        let mut shield_slot = SkillLinkSlot::empty(false);
        shield_slot.name = "寒冰盾".to_string();
        prism_bd.active_skills = vec![shield_slot];
        prism_bd.talent_board.select_tree(0, "Goddess_of_Knowledge");
        prism_bd.talent_board.select_tree(1, "Prophet");
        let mut prism = crate::talents::PrismConfig::default_new("prism-1".to_string());
        prism.item_slug = "Ethereal_Prism:_Keen_Intellect".to_string();
        prism.rarity = crate::talents::PrismRarity::Legendary;
        prism.base_affix_id = "1204210081".to_string();
        prism.keep_original_core_penalty = Some(2);
        prism_bd.talent_board.prism_inventory.push(prism);
        prism_bd.talent_board.place_prism(1, "prism-1".to_string(), 3, 0).unwrap();
        let prism_res = crate::calculator::calculate_build_dps(&prism_bd, true);
        assert!(
            (prism_res.sheet.mana_more_pct - 13.0).abs() < 0.2,
            "神機妙算搭配 1 個主動防護技能應只提供 13% 額外最大魔力（不可雙算），實際為 {:.2}%",
            prism_res.sheet.mana_more_pct
        );
    }
}
