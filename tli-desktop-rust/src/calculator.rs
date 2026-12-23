use crate::models::{
    BuildContext, DamageBucket, EquipmentItem, GearKind, GearSlot, ParsedAffix, VerificationStatus,
};
use crate::ocr::parse_affix_block;
use crate::pacts::evaluate_pact_board;
use crate::slates::evaluate_slate_board;
use crate::talents::evaluate_talent_board;
use crate::tlidb_skills::FULL_ACTIVE_SKILLS;
use crate::tlidb_traits::find_hero_trait_spec;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

/// 解析主手武器的基礎暴擊值（含武器底材暴擊值與「該裝備攻擊暴擊值 / 該裝備暴擊值」本地詞條）。
/// 依火炬編年史規則：攻擊技能的基礎暴擊值取武器面板暴擊值；若武器未標示底材暴擊值則預設 500。
fn compute_weapon_crit_rating(weapon: &EquipmentItem, include_unverified: bool) -> (f64, String) {
    static BASE_CRIT_RE: OnceLock<Regex> = OnceLock::new();
    let re = BASE_CRIT_RE.get_or_init(|| {
        Regex::new(r"(?i)(\d+(?:\.\d+)?)\s*(?:暴[擊击]值|Critical Strike Rating)").unwrap()
    });

    let base_from_stats = re
        .captures(&weapon.base_stats)
        .and_then(|c| c.get(1))
        .and_then(|m| m.as_str().parse::<f64>().ok())
        .unwrap_or(500.0);

    let mut local_flat = 0.0;
    let mut local_pct = 0.0;
    for affix in &weapon.affixes {
        if !include_unverified && affix.verification_status != VerificationStatus::Verified {
            continue;
        }
        let sid = affix.stat_id.as_deref().unwrap_or("");
        let is_local = sid.ends_with("_local")
            || affix.raw_text.contains("該裝備")
            || affix.raw_text.contains("该装备");
        if !is_local {
            continue;
        }
        let v0 = affix.values.first().copied().unwrap_or(0.0);
        match affix.bucket {
            DamageBucket::FlatCritRating => local_flat += v0,
            DamageBucket::CritRating => local_pct += v0,
            _ => {}
        }
    }

    let weapon_crit = ((base_from_stats + local_flat) * (1.0 + local_pct / 100.0)).max(0.0);
    let detail = if local_flat.abs() > 1e-6 || local_pct.abs() > 1e-6 {
        format!(
            "武器暴擊值（底材 {:.0}{:+.0} × (1{:+.1}%)）",
            base_from_stats, local_flat, local_pct
        )
    } else {
        format!("武器底材暴擊值 {:.0}", base_from_stats)
    };
    (weapon_crit, detail)
}

/// 5 大傷害類型（依火炬編年史官方轉化優先級：物理 → 閃電 → 冰冷 → 火焰 → 腐蝕）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ElemIdx {
    Phys = 0,
    Lightning = 1,
    Cold = 2,
    Fire = 3,
    Erosion = 4,
}

impl ElemIdx {
    const ALL: [ElemIdx; 5] = [
        ElemIdx::Phys,
        ElemIdx::Lightning,
        ElemIdx::Cold,
        ElemIdx::Fire,
        ElemIdx::Erosion,
    ];

    fn from_tag(tag: &str) -> Option<Self> {
        match tag {
            "phys" => Some(Self::Phys),
            "lightning" => Some(Self::Lightning),
            "cold" => Some(Self::Cold),
            "fire" => Some(Self::Fire),
            "erosion" => Some(Self::Erosion),
            _ => None,
        }
    }

    fn bit(self) -> u8 {
        1u8 << (self as u8)
    }
}

#[derive(Debug, Clone)]
struct SkillProfile {
    is_spell: bool,
    has_melee: bool,
    has_ranged: bool,
    has_proj: bool,
    has_area: bool,
    has_dot: bool,
    has_minion: bool,
    has_str: bool,
    has_dex: bool,
    has_int: bool,
    primary_elem: ElemIdx,
    known_in_tlidb: bool,
    tags_display: String,
}

fn resolve_skill_profile(ctx: &BuildContext) -> SkillProfile {
    if let Some(entry) = FULL_ACTIVE_SKILLS.iter().find(|s| s.name == ctx.main_skill.name) {
        let t = entry.tags;
        let primary_elem = if t.contains("火焰") {
            ElemIdx::Fire
        } else if t.contains("冰冷") {
            ElemIdx::Cold
        } else if t.contains("閃電") {
            ElemIdx::Lightning
        } else if t.contains("腐蝕") {
            ElemIdx::Erosion
        } else {
            ElemIdx::Phys
        };
        SkillProfile {
            is_spell: entry.is_spell,
            has_melee: t.contains("近戰"),
            has_ranged: t.contains("遠程"),
            has_proj: t.contains("投射物"),
            has_area: t.contains("範圍"),
            has_dot: t.contains("持續"),
            has_minion: t.contains("召喚"),
            has_str: t.contains("力量"),
            has_dex: t.contains("敏捷"),
            has_int: t.contains("智慧"),
            primary_elem,
            known_in_tlidb: true,
            tags_display: t.to_string(),
        }
    } else {
        SkillProfile {
            is_spell: ctx.main_skill.is_spell,
            has_melee: !ctx.main_skill.is_spell,
            has_ranged: false,
            has_proj: true,
            has_area: true,
            has_dot: false,
            has_minion: false,
            has_str: !ctx.main_skill.is_spell,
            has_dex: false,
            has_int: ctx.main_skill.is_spell,
            primary_elem: if ctx.main_skill.is_spell {
                ElemIdx::Fire
            } else {
                ElemIdx::Phys
            },
            known_in_tlidb: false,
            tags_display: if ctx.main_skill.is_spell {
                "法術, 自訂".to_string()
            } else {
                "攻擊, 自訂".to_string()
            },
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BucketBreakdown {
    pub skill_flat_avg: f64,
    pub added_flat_avg: f64,
    pub base_flat_avg: f64,
    pub total_inc_pct: f64,
    pub increased_factor: f64,
    pub more_factor: f64,
    pub total_taken_pct: f64,
    pub taken_factor: f64,
    pub crit_factor: f64,
    pub effective_crit_chance_pct: f64,
    pub effective_crit_damage_pct: f64,
    #[serde(default)]
    pub base_crit_rating_sum: f64,
    #[serde(default)]
    pub crit_rating_inc_pct: f64,
    #[serde(default = "default_one_f64")]
    pub crit_rating_more_factor: f64,
    pub double_damage_chance_pct: f64,
    pub double_damage_factor: f64,
    pub total_speed_inc_pct: f64,
    pub speed_more_factor: f64,
    pub effective_speed: f64,
    pub total_penetration_pct: f64,
    pub effective_enemy_res_pct: f64,
    pub resistance_factor: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SurvivalBreakdown {
    pub total_pool: f64,
    pub phys_mitigation_pct: f64,
    pub ehp_phys: f64,
    pub ehp_fire: f64,
    pub ehp_cold: f64,
    pub ehp_lightning: f64,
    pub ehp_erosion: f64,
}

/// 91TOB 完整 10 大分區屬性面板數值快照
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PassiveAuraStatus {
    pub name: String,
    pub base_seal_pct: f64,
    pub actual_seal_pct: f64,
    pub is_life_seal: bool,
    pub aura_effect_mult: f64,
    pub enabled: bool,
    pub active: bool,
    pub over_budget: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CharacterSheet {
    // 1. 總覽 / 技能標籤
    pub skill_tags: String,
    pub is_spell: bool,
    pub main_attr_label: String,
    pub main_attr_more_pct: f64,

    // 2. 基礎
    pub strength: f64,
    pub dexterity: f64,
    pub intelligence: f64,
    pub max_life: f64,
    pub life_inc_pct: f64,
    pub life_more_pct: f64,
    pub life_from_str: f64,
    pub max_mana: f64,
    pub mana_inc_pct: f64,
    pub mana_more_pct: f64,
    pub mana_from_int: f64,
    pub sealed_mana_comp_pct: f64,
    pub aura_effect_pct: f64,
    pub sealed_mana_pct: f64,
    pub sealed_life_pct: f64,
    pub aura_statuses: Vec<PassiveAuraStatus>,
    pub max_energy_shield: f64,
    pub es_inc_pct: f64,
    pub es_more_pct: f64,
    pub es_inc_from_int: f64,
    pub energy_used: u32,
    pub energy_max: u32,

    // 3. 抗性（有效 / 未封頂 / 上限）
    pub fire_res_pct: f64,
    pub cold_res_pct: f64,
    pub lightning_res_pct: f64,
    pub erosion_res_pct: f64,
    pub fire_res_cap: f64,
    pub cold_res_cap: f64,
    pub lightning_res_cap: f64,
    pub erosion_res_cap: f64,

    // 4. 傷害細項
    pub main_hand_speed: f64,
    pub off_hand_speed: f64,
    pub effective_crit_rating: f64,
    pub added_phys: (f64, f64),
    pub added_fire: (f64, f64),
    pub added_cold: (f64, f64),
    pub added_lightning: (f64, f64),
    pub added_erosion: (f64, f64),
    pub pen_fire_pct: f64,
    pub pen_cold_pct: f64,
    pub pen_lightning_pct: f64,
    pub pen_erosion_pct: f64,
    pub pen_armor_pct: f64,
    pub skill_area_pct: f64,
    pub projectile_count: i32,
    pub reap_recovery_pct: f64,

    // 5. 生存
    pub armor: f64,
    pub armor_inc_pct: f64,
    pub armor_more_pct: f64,
    pub armor_phys_mit_pct: f64,
    pub armor_non_phys_mit_pct: f64,
    pub evasion: f64,
    pub evasion_inc_pct: f64,
    pub evasion_more_pct: f64,
    pub evasion_inc_from_dex: f64,
    pub attack_dodge_pct: f64,
    pub spell_dodge_pct: f64,
    pub block_cap_pct: f64,
    pub attack_block_pct: f64,
    pub spell_block_pct: f64,
    pub hit_dr_pct: f64,
    pub global_dr_pct: f64,
    pub phys_dr_pct: f64,
    pub elem_dr_pct: f64,
    pub ailment_avoid_pct: f64,
    pub dot_dr_pct: f64,

    // 7 & 8. 最大承受傷害（Max Hit）
    pub max_hit_phys: f64,
    pub max_hit_fire: f64,
    pub max_hit_cold: f64,
    pub max_hit_lightning: f64,
    pub max_hit_erosion: f64,

    // 9. 其他
    pub move_speed_inc_pct: f64,
    pub move_speed_more_pct: f64,
    pub move_speed_total_pct: f64,
    pub move_speed_mps: f64,

    // 10. 敵人 Debuff
    pub enemy_debuffs: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BucketSourceItem {
    pub source: String,
    pub detail: String,
    pub value_text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BucketSources {
    pub flat: Vec<BucketSourceItem>,
    pub inc: Vec<BucketSourceItem>,
    pub more: Vec<BucketSourceItem>,
    pub taken: Vec<BucketSourceItem>,
    pub crit: Vec<BucketSourceItem>,
    #[serde(default)]
    pub crit_rating_flat: Vec<BucketSourceItem>,
    #[serde(default)]
    pub crit_rating_pct: Vec<BucketSourceItem>,
    pub double_dmg: Vec<BucketSourceItem>,
    pub penetration: Vec<BucketSourceItem>,
    pub speed: Vec<BucketSourceItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DpsResult {
    pub estimated_dps: f64,
    pub avg_hit: f64,
    pub buckets: BucketBreakdown,
    pub survival: SurvivalBreakdown,
    #[serde(default)]
    pub sheet: CharacterSheet,
    pub active_affix_count: usize,
    pub unverified_count: usize,
    pub unverified_notes: Vec<String>,
    #[serde(default)]
    pub sources: BucketSources,
    /// 屬性面板點擊展開用：各屬性名稱 -> 貢獻來源清單
    #[serde(default)]
    pub stat_sources: std::collections::BTreeMap<String, Vec<BucketSourceItem>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuildDiff {
    pub baseline_dps: f64,
    pub sandbox_dps: f64,
    pub delta_dps: f64,
    pub delta_pct: f64,
    pub flat_delta_pct: f64,
    pub inc_delta_pct: f64,
    pub more_delta_pct: f64,
    pub taken_delta_pct: f64,
    pub crit_delta_pct: f64,
    pub double_dmg_delta_pct: f64,
    pub speed_delta_pct: f64,
    pub res_delta_pct: f64,
    pub baseline_result: DpsResult,
    pub sandbox_result: DpsResult,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarginalGainEntry {
    pub label: String,
    pub mod_text: String,
    pub delta_dps: f64,
    pub delta_pct: f64,
}

#[derive(Debug, Clone)]
struct ElemModEntry {
    /// 元素過濾遮罩：0x1F 表示全元素適用；否則對應 5 種傷害位元
    elem_mask: u8,
    value_pct: f64,
}

#[derive(Default)]
struct AggregatedStats {
    // 5 元素附加點傷 (min, max)
    added_flat: [(f64, f64); 5],
    // 傷害轉化矩陣 [from][to] (%)
    conversions: [[f64; 5]; 5],
    // 額外獲得屬性傷害矩陣 [from][to] (%)
    gain_as_extra: [[f64; 5]; 5],

    // 傷害加成（Inc 加算）與 額外傷害（More 疊乘）
    inc_mods: Vec<ElemModEntry>,
    more_mods: Vec<ElemModEntry>,

    taken_pct: f64,
    flat_crit_rating: f64,
    crit_rating_pct: f64,
    more_crit_rating_pct: Vec<f64>,
    crit_damage_pct: f64,
    speed_pct: f64,
    more_speed_pct: Vec<f64>,

    // 分元素穿透 + 護甲減傷穿透
    pen_elem: [f64; 5],
    pen_armor_pct: f64,
    double_damage_pct: f64,

    // 基礎屬性
    str_flat: f64,
    dex_flat: f64,
    int_flat: f64,
    str_pct: f64,
    dex_pct: f64,
    int_pct: f64,

    // 生命 / 護盾 / 魔力
    life_flat: f64,
    life_inc: f64,
    life_more: Vec<f64>,
    es_flat: f64,
    es_inc: f64,
    es_more: Vec<f64>,
    mana_flat: f64,
    mana_inc: f64,
    mana_more: Vec<f64>,

    // 護甲 / 閃避 / 抗性 / 格擋 / 減傷
    armor_flat: f64,
    armor_inc: f64,
    armor_more: Vec<f64>,
    evasion_flat: f64,
    evasion_inc: f64,
    evasion_more: Vec<f64>,
    res_add: [f64; 4],     // fire, cold, lightning, erosion
    max_res_add: [f64; 4], // fire, cold, lightning, erosion
    attack_block_pct: f64,
    spell_block_pct: f64,
    global_dr_pct: f64,
    phys_dr_pct: f64,
    elem_dr_pct: f64,
    hit_dr_pct: f64,
    dot_dr_pct: f64,

    // 功能性
    skill_area_pct: f64,
    projectile_count: i32,
    move_speed_inc: f64,
    move_speed_more: Vec<f64>,
    reap_recovery_pct: f64,
    aura_effect_pct: f64,
    sealed_mana_comp_pct: f64,

    // 特殊傳奇詞綴（三相 / 三聖 / 悼神）
    trinity_pen_from_min_res: bool,
    trinity_law_tier: u8, // 0=無, 1=三相律法(五倍), 2=三相聖律(六倍)
    three_saints_res_per_lv: Option<f64>,
    three_saints_mantra_tier: u8, // 0=無, 1=三聖真言(+36%), 2=三聖神諭(+39%)
    dirge_knowledge: bool,
    dirge_war_always_crit: bool,
    dirge_warlord_fire_cap_share: bool,

    active_affix_count: usize,
    unverified_notes: Vec<String>,
    sources: BucketSources,
    stat_sources: std::collections::BTreeMap<String, Vec<BucketSourceItem>>,
}

/// 檢查詞條的技能型態作用域是否符合當前主技能（攻擊/法術/近戰/投射物/範圍/持續/召喚）
fn scope_matches_skill(stat_id: &str, skill: &SkillProfile) -> bool {
    let tokens: Vec<&str> = stat_id.split('_').collect();
    if tokens.contains(&"spell") && !skill.is_spell {
        return false;
    }
    if tokens.contains(&"attack") && skill.is_spell {
        return false;
    }
    if tokens.contains(&"cast") && !skill.is_spell {
        return false;
    }
    if skill.known_in_tlidb {
        if tokens.contains(&"melee") && !skill.has_melee {
            return false;
        }
        if tokens.contains(&"ranged") && !skill.has_ranged {
            return false;
        }
        if tokens.contains(&"proj") && !skill.has_proj {
            return false;
        }
        if tokens.contains(&"area") && !skill.has_area {
            return false;
        }
        if tokens.contains(&"dot") && !skill.has_dot {
            return false;
        }
        if tokens.contains(&"minion") && !skill.has_minion {
            return false;
        }
    }
    true
}

/// 從 stat_id 萃取元素遮罩（0x1F = 全元素適用）
fn elem_mask_from_stat_id(stat_id: &str) -> u8 {
    let tokens: Vec<&str> = stat_id.split('_').collect();
    if tokens.contains(&"phys") {
        ElemIdx::Phys.bit()
    } else if tokens.contains(&"fire") {
        ElemIdx::Fire.bit()
    } else if tokens.contains(&"cold") {
        ElemIdx::Cold.bit()
    } else if tokens.contains(&"lightning") {
        ElemIdx::Lightning.bit()
    } else if tokens.contains(&"erosion") {
        ElemIdx::Erosion.bit()
    } else if tokens.contains(&"elem") {
        ElemIdx::Fire.bit() | ElemIdx::Cold.bit() | ElemIdx::Lightning.bit()
    } else {
        0x1F // 全部傷害類型適用
    }
}

fn collect_affix(
    acc: &mut AggregatedStats,
    affix: &ParsedAffix,
    source_label: &str,
    skill: &SkillProfile,
    include_unverified: bool,
) {
    if affix.verification_status == VerificationStatus::Unverified {
        acc.unverified_notes
            .push(format!("[{}] {}", source_label, affix.raw_text));
        if !include_unverified {
            return;
        }
    }

    if affix.values.is_empty() {
        return;
    }

    let sid = affix.stat_id.as_deref().unwrap_or("");
    let src = source_label.to_string();
    let det = affix.raw_text.clone();
    let v0 = affix.values[0];

    match affix.bucket {
        DamageBucket::FlatDamage => {
            if !scope_matches_skill(sid, skill) {
                acc.unverified_notes
                    .push(format!("[未生效:技能型態不符][{}] {}", source_label, det));
                return;
            }
            acc.active_affix_count += 1;
            let min_v = v0;
            let max_v = if affix.values.len() > 1 {
                affix.values[1]
            } else {
                min_v
            };
            let elem = if sid.contains("phys") {
                ElemIdx::Phys
            } else if sid.contains("fire") {
                ElemIdx::Fire
            } else if sid.contains("cold") {
                ElemIdx::Cold
            } else if sid.contains("lightning") {
                ElemIdx::Lightning
            } else if sid.contains("erosion") {
                ElemIdx::Erosion
            } else {
                skill.primary_elem
            };
            acc.added_flat[elem as usize].0 += min_v;
            acc.added_flat[elem as usize].1 += max_v;
            acc.sources.flat.push(BucketSourceItem {
                source: src,
                detail: det,
                value_text: format!("{:.0}~{:.0}", min_v, max_v),
            });
        }
        DamageBucket::DamageConversion => {
            acc.active_affix_count += 1;
            if let Some(rest) = sid.strip_prefix("conv_") {
                if let Some((from_s, to_s)) = rest.split_once("_to_") {
                    if let (Some(f), Some(t)) = (ElemIdx::from_tag(from_s), ElemIdx::from_tag(to_s)) {
                        // 火炬編年史：只能從低優先級轉化為高優先級（物理→閃電→冰冷→火焰→腐蝕）
                        if (f as usize) < (t as usize) {
                            acc.conversions[f as usize][t as usize] += v0.max(0.0);
                        }
                    }
                }
            }
        }
        DamageBucket::GainAsExtra => {
            acc.active_affix_count += 1;
            if let Some(rest) = sid.strip_prefix("gain_") {
                if let Some((from_s, to_s)) = rest.split_once("_to_") {
                    if let (Some(f), Some(t)) = (ElemIdx::from_tag(from_s), ElemIdx::from_tag(to_s)) {
                        acc.gain_as_extra[f as usize][t as usize] += v0.max(0.0);
                    }
                }
            }
        }
        DamageBucket::IncreasedDamage => {
            if !scope_matches_skill(sid, skill) {
                acc.unverified_notes
                    .push(format!("[未生效:技能型態不符][{}] {}", source_label, det));
                return;
            }
            acc.active_affix_count += 1;
            let mask = elem_mask_from_stat_id(sid);
            acc.inc_mods.push(ElemModEntry {
                elem_mask: mask,
                value_pct: v0,
            });
            acc.sources.inc.push(BucketSourceItem {
                source: src,
                detail: det,
                value_text: format!("{:+.1}% (Inc)", v0),
            });
        }
        DamageBucket::MoreDamage => {
            if !scope_matches_skill(sid, skill) {
                acc.unverified_notes
                    .push(format!("[未生效:技能型態不符][{}] {}", source_label, det));
                return;
            }
            acc.active_affix_count += 1;
            let mask = elem_mask_from_stat_id(sid);
            acc.more_mods.push(ElemModEntry {
                elem_mask: mask,
                value_pct: v0,
            });
            acc.sources.more.push(BucketSourceItem {
                source: src,
                detail: det,
                value_text: format!("×{:.3} (額外 {:+.1}%)", (1.0 + v0 / 100.0).max(0.0), v0),
            });
        }
        DamageBucket::DamageTaken => {
            acc.active_affix_count += 1;
            acc.taken_pct += v0;
            acc.sources.taken.push(BucketSourceItem {
                source: src,
                detail: det,
                value_text: format!("{:+.1}%", v0),
            });
        }
        DamageBucket::FlatCritRating => {
            if sid.ends_with("_local") || !scope_matches_skill(sid, skill) {
                return;
            }
            acc.active_affix_count += 1;
            acc.flat_crit_rating += v0;
            let item = BucketSourceItem {
                source: src,
                detail: det,
                value_text: format!("{:+.0} 基礎暴擊值", v0),
            };
            acc.sources.crit_rating_flat.push(item.clone());
            acc.sources.crit.push(item);
        }
        DamageBucket::CritRating => {
            if sid.ends_with("_local") || !scope_matches_skill(sid, skill) {
                return;
            }
            acc.active_affix_count += 1;
            acc.crit_rating_pct += v0;
            let item = BucketSourceItem {
                source: src,
                detail: det,
                value_text: format!("{:+.1}% 暴擊值", v0),
            };
            acc.sources.crit_rating_pct.push(item.clone());
            acc.sources.crit.push(item);
        }
        DamageBucket::MoreCritRating => {
            if !scope_matches_skill(sid, skill) {
                return;
            }
            acc.active_affix_count += 1;
            acc.more_crit_rating_pct.push(v0);
            let item = BucketSourceItem {
                source: src,
                detail: det,
                value_text: format!("額外 {:+.1}% 暴擊值", v0),
            };
            acc.sources.crit_rating_pct.push(item.clone());
            acc.sources.crit.push(item);
        }
        DamageBucket::CritDamage => {
            if !scope_matches_skill(sid, skill) {
                return;
            }
            acc.active_affix_count += 1;
            acc.crit_damage_pct += v0;
            acc.sources.crit.push(BucketSourceItem {
                source: src,
                detail: det,
                value_text: format!("{:+.1}% 暴傷", v0),
            });
        }
        DamageBucket::AttackCastSpeed => {
            if !scope_matches_skill(sid, skill) {
                return;
            }
            acc.active_affix_count += 1;
            acc.speed_pct += v0;
            acc.sources.speed.push(BucketSourceItem {
                source: src,
                detail: det,
                value_text: format!("{:+.1}% 速 (Inc)", v0),
            });
        }
        DamageBucket::MoreSpeed => {
            if !scope_matches_skill(sid, skill) {
                return;
            }
            acc.active_affix_count += 1;
            acc.more_speed_pct.push(v0);
            acc.sources.speed.push(BucketSourceItem {
                source: src,
                detail: det,
                value_text: format!("額外 {:+.1}% 速 (More)", v0),
            });
        }
        DamageBucket::Penetration => {
            acc.active_affix_count += 1;
            if sid == "pen_armor" {
                acc.pen_armor_pct += v0;
            } else if sid == "pen_fire" {
                acc.pen_elem[ElemIdx::Fire as usize] += v0;
            } else if sid == "pen_cold" {
                acc.pen_elem[ElemIdx::Cold as usize] += v0;
            } else if sid == "pen_lightning" {
                acc.pen_elem[ElemIdx::Lightning as usize] += v0;
            } else if sid == "pen_erosion" {
                acc.pen_elem[ElemIdx::Erosion as usize] += v0;
            } else if sid == "pen_elem" {
                acc.pen_elem[ElemIdx::Fire as usize] += v0;
                acc.pen_elem[ElemIdx::Cold as usize] += v0;
                acc.pen_elem[ElemIdx::Lightning as usize] += v0;
            } else {
                // 通用抗性穿透：作用於全部非物理元素與腐蝕
                acc.pen_elem[ElemIdx::Fire as usize] += v0;
                acc.pen_elem[ElemIdx::Cold as usize] += v0;
                acc.pen_elem[ElemIdx::Lightning as usize] += v0;
                acc.pen_elem[ElemIdx::Erosion as usize] += v0;
            }
            acc.sources.penetration.push(BucketSourceItem {
                source: src,
                detail: det,
                value_text: format!("{:+.1}% 穿透", v0),
            });
        }
        DamageBucket::DoubleDamageChance => {
            acc.active_affix_count += 1;
            acc.double_damage_pct += v0;
            acc.sources.double_dmg.push(BucketSourceItem {
                source: src,
                detail: det,
                value_text: format!("{:+.1}% 雙倍", v0),
            });
        }
        DamageBucket::AttributeFlat => {
            acc.active_affix_count += 1;
            let txt = affix.raw_text.as_str();
            let val = format!("{:+.0}", v0);
            if sid.ends_with("_all") {
                acc.str_flat += v0;
                acc.dex_flat += v0;
                acc.int_flat += v0;
                push_stat_src(acc, "力量", source_label, txt, val.clone());
                push_stat_src(acc, "敏捷", source_label, txt, val.clone());
                push_stat_src(acc, "智慧", source_label, txt, val);
            } else if sid.ends_with("_str") {
                acc.str_flat += v0;
                push_stat_src(acc, "力量", source_label, txt, val);
            } else if sid.ends_with("_dex") {
                acc.dex_flat += v0;
                push_stat_src(acc, "敏捷", source_label, txt, val);
            } else if sid.ends_with("_int") {
                acc.int_flat += v0;
                push_stat_src(acc, "智慧", source_label, txt, val);
            }
        }
        DamageBucket::AttributePct => {
            acc.active_affix_count += 1;
            let txt = affix.raw_text.as_str();
            let val = format!("{:+.1}%", v0);
            if sid.ends_with("_all") {
                acc.str_pct += v0;
                acc.dex_pct += v0;
                acc.int_pct += v0;
                push_stat_src(acc, "力量", source_label, txt, val.clone());
                push_stat_src(acc, "敏捷", source_label, txt, val.clone());
                push_stat_src(acc, "智慧", source_label, txt, val);
            } else if sid.ends_with("_str") {
                acc.str_pct += v0;
                push_stat_src(acc, "力量", source_label, txt, val);
            } else if sid.ends_with("_dex") {
                acc.dex_pct += v0;
                push_stat_src(acc, "敏捷", source_label, txt, val);
            } else if sid.ends_with("_int") {
                acc.int_pct += v0;
                push_stat_src(acc, "智慧", source_label, txt, val);
            }
        }
        DamageBucket::LifeFlat => {
            acc.active_affix_count += 1;
            acc.life_flat += v0;
            push_stat_src(acc, "生命", source_label, &affix.raw_text, format!("{:+.0}", v0));
        }
        DamageBucket::LifeInc => {
            acc.active_affix_count += 1;
            acc.life_inc += v0;
            push_stat_src(acc, "生命", source_label, &affix.raw_text, format!("{:+.1}%", v0));
        }
        DamageBucket::LifeMore => {
            acc.active_affix_count += 1;
            acc.life_more.push(v0);
            push_stat_src(acc, "生命", source_label, &affix.raw_text, format!("額外 {:+.1}%", v0));
        }
        DamageBucket::EnergyShieldFlat => {
            acc.active_affix_count += 1;
            acc.es_flat += v0;
            push_stat_src(acc, "護盾", source_label, &affix.raw_text, format!("{:+.0}", v0));
        }
        DamageBucket::EnergyShieldInc => {
            acc.active_affix_count += 1;
            acc.es_inc += v0;
            push_stat_src(acc, "護盾", source_label, &affix.raw_text, format!("{:+.1}%", v0));
        }
        DamageBucket::EnergyShieldMore => {
            acc.active_affix_count += 1;
            acc.es_more.push(v0);
            push_stat_src(acc, "護盾", source_label, &affix.raw_text, format!("額外 {:+.1}%", v0));
        }
        DamageBucket::ManaFlat => {
            acc.active_affix_count += 1;
            acc.mana_flat += v0;
            push_stat_src(acc, "魔力", source_label, &affix.raw_text, format!("{:+.0}", v0));
        }
        DamageBucket::ManaInc => {
            acc.active_affix_count += 1;
            acc.mana_inc += v0;
            push_stat_src(acc, "魔力", source_label, &affix.raw_text, format!("{:+.1}%", v0));
        }
        DamageBucket::ManaMore => {
            acc.active_affix_count += 1;
            acc.mana_more.push(v0);
            push_stat_src(acc, "魔力", source_label, &affix.raw_text, format!("額外 {:+.1}%", v0));
        }
        DamageBucket::ArmorFlat => {
            acc.active_affix_count += 1;
            acc.armor_flat += v0;
            push_stat_src(acc, "護甲值", source_label, &affix.raw_text, format!("{:+.0}", v0));
        }
        DamageBucket::ArmorInc => {
            acc.active_affix_count += 1;
            acc.armor_inc += v0;
            push_stat_src(acc, "護甲值", source_label, &affix.raw_text, format!("{:+.1}%", v0));
        }
        DamageBucket::ArmorMore => {
            acc.active_affix_count += 1;
            acc.armor_more.push(v0);
            push_stat_src(acc, "護甲值", source_label, &affix.raw_text, format!("額外 {:+.1}%", v0));
        }
        DamageBucket::EvasionFlat => {
            acc.active_affix_count += 1;
            acc.evasion_flat += v0;
            push_stat_src(acc, "閃避值", source_label, &affix.raw_text, format!("{:+.0}", v0));
        }
        DamageBucket::EvasionInc => {
            acc.active_affix_count += 1;
            acc.evasion_inc += v0;
            push_stat_src(acc, "閃避值", source_label, &affix.raw_text, format!("{:+.1}%", v0));
        }
        DamageBucket::EvasionMore => {
            acc.active_affix_count += 1;
            acc.evasion_more.push(v0);
            push_stat_src(acc, "閃避值", source_label, &affix.raw_text, format!("額外 {:+.1}%", v0));
        }
        DamageBucket::Resistance => {
            acc.active_affix_count += 1;
            let txt = affix.raw_text.as_str();
            let val = format!("{:+.1}%", v0);
            if sid.ends_with("_fire") {
                acc.res_add[0] += v0;
                push_stat_src(acc, "火焰抗性", source_label, txt, val);
            } else if sid.ends_with("_cold") {
                acc.res_add[1] += v0;
                push_stat_src(acc, "冰冷抗性", source_label, txt, val);
            } else if sid.ends_with("_lightning") {
                acc.res_add[2] += v0;
                push_stat_src(acc, "閃電抗性", source_label, txt, val);
            } else if sid.ends_with("_erosion") {
                acc.res_add[3] += v0;
                push_stat_src(acc, "腐蝕抗性", source_label, txt, val);
            } else if sid.ends_with("_elem") {
                acc.res_add[0] += v0;
                acc.res_add[1] += v0;
                acc.res_add[2] += v0;
                push_stat_src(acc, "火焰抗性", source_label, txt, val.clone());
                push_stat_src(acc, "冰冷抗性", source_label, txt, val.clone());
                push_stat_src(acc, "閃電抗性", source_label, txt, val);
            } else {
                for r in &mut acc.res_add {
                    *r += v0;
                }
                for k in ["火焰抗性", "冰冷抗性", "閃電抗性", "腐蝕抗性"] {
                    push_stat_src(acc, k, source_label, txt, val.clone());
                }
            }
        }
        DamageBucket::MaxResistance => {
            acc.active_affix_count += 1;
            let txt = affix.raw_text.as_str();
            let val = format!("{:+.1}% 上限", v0);
            if sid.ends_with("_fire") {
                acc.max_res_add[0] += v0;
                push_stat_src(acc, "火焰抗性", source_label, txt, val);
            } else if sid.ends_with("_cold") {
                acc.max_res_add[1] += v0;
                push_stat_src(acc, "冰冷抗性", source_label, txt, val);
            } else if sid.ends_with("_lightning") {
                acc.max_res_add[2] += v0;
                push_stat_src(acc, "閃電抗性", source_label, txt, val);
            } else if sid.ends_with("_erosion") {
                acc.max_res_add[3] += v0;
                push_stat_src(acc, "腐蝕抗性", source_label, txt, val);
            } else if sid.ends_with("_elem") {
                acc.max_res_add[0] += v0;
                acc.max_res_add[1] += v0;
                acc.max_res_add[2] += v0;
                push_stat_src(acc, "火焰抗性", source_label, txt, val.clone());
                push_stat_src(acc, "冰冷抗性", source_label, txt, val.clone());
                push_stat_src(acc, "閃電抗性", source_label, txt, val);
            } else {
                for r in &mut acc.max_res_add {
                    *r += v0;
                }
                for k in ["火焰抗性", "冰冷抗性", "閃電抗性", "腐蝕抗性"] {
                    push_stat_src(acc, k, source_label, txt, val.clone());
                }
            }
        }
        DamageBucket::BlockChance => {
            acc.active_affix_count += 1;
            if sid == "block_attack" {
                acc.attack_block_pct += v0;
            } else if sid == "block_spell" {
                acc.spell_block_pct += v0;
            } else {
                acc.attack_block_pct += v0;
                acc.spell_block_pct += v0;
            }
        }
        DamageBucket::DamageMitigation => {
            acc.active_affix_count += 1;
            match sid {
                "dr_phys" => acc.phys_dr_pct += v0.abs(),
                "dr_elem" => acc.elem_dr_pct += v0.abs(),
                "dr_hit" => acc.hit_dr_pct += v0.abs(),
                "dr_dot" => acc.dot_dr_pct += v0.abs(),
                _ => acc.global_dr_pct += v0.abs(),
            }
        }
        DamageBucket::SkillAreaPct => {
            acc.active_affix_count += 1;
            acc.skill_area_pct += v0;
        }
        DamageBucket::ProjectileCount => {
            acc.active_affix_count += 1;
            acc.projectile_count += v0.round() as i32;
        }
        DamageBucket::MoveSpeedPct => {
            acc.active_affix_count += 1;
            acc.move_speed_inc += v0;
        }
        DamageBucket::MoreMoveSpeedPct => {
            acc.active_affix_count += 1;
            acc.move_speed_more.push(v0);
        }
        DamageBucket::ReapRecoveryPct => {
            acc.active_affix_count += 1;
            acc.reap_recovery_pct += v0;
        }
        DamageBucket::AuraEffectPct => {
            acc.active_affix_count += 1;
            acc.aura_effect_pct += v0;
        }
        DamageBucket::SealedManaCompPct => {
            acc.active_affix_count += 1;
            acc.sealed_mana_comp_pct += v0;
        }
        DamageBucket::Unclassified => {}
    }
}

fn collect_text_block(
    acc: &mut AggregatedStats,
    raw_text: &str,
    source_label: &str,
    skill: &SkillProfile,
    include_unverified: bool,
) {
    if raw_text.trim().is_empty() {
        return;
    }
    let affixes = parse_affix_block(raw_text, 0.95, 0.85);
    for affix in &affixes {
        collect_affix(acc, affix, source_label, skill, include_unverified);
    }
}

fn push_stat_src(
    acc: &mut AggregatedStats,
    key: &str,
    source: &str,
    detail: &str,
    value_text: String,
) {
    acc.stat_sources
        .entry(key.to_string())
        .or_default()
        .push(BucketSourceItem {
            source: source.to_string(),
            detail: detail.to_string(),
            value_text,
        });
}

fn parse_three_saints_step(text: &str) -> Option<f64> {
    // 例如：每擁有 27% 有效元素抗性， +1 對應元素的技能等級
    // 或：每擁有 (21–27)% 有效元素抗性， +1 對應元素的技能等級
    if !text.contains("有效元素抗性") || !text.contains("技能等級") {
        return None;
    }
    let after = text.split("每擁有").nth(1)?;
    let before_pct = after.split('%').next()?.trim().trim_matches(|c| c == '(' || c == ')');
    if let Some((_, right)) = before_pct.split_once('–').or_else(|| before_pct.split_once('-')) {
        right.trim().parse::<f64>().ok().filter(|v| *v > 0.0)
    } else {
        before_pct.parse::<f64>().ok().filter(|v| *v > 0.0)
    }
}

fn default_one_f64() -> f64 {
    1.0
}

/// 解析「-20% 目標冰冷、閃電、腐蝕抗性」等條件減抗詞條
fn parse_target_res_reduction(text: &str) -> Option<(f64, Vec<ElemIdx>)> {
    if !text.contains("目標") && !text.contains("敵人") {
        return None;
    }
    if !text.contains("抗性") {
        return None;
    }
    let mut amount = 0.0_f64;
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '-' || chars[i] == '－' {
            let mut j = i + 1;
            let mut num = String::new();
            while j < chars.len() && (chars[j].is_ascii_digit() || chars[j] == '.') {
                num.push(chars[j]);
                j += 1;
            }
            if j < chars.len() && chars[j] == '%' {
                if let Ok(v) = num.parse::<f64>() {
                    if v > 0.0 {
                        amount = v;
                        break;
                    }
                }
            }
        }
        i += 1;
    }
    if amount <= 0.0 {
        return None;
    }
    let mut elems = Vec::new();
    let after_target = text
        .split("目標")
        .nth(1)
        .or_else(|| text.split("敵人").nth(1))
        .unwrap_or(text);
    if after_target.contains("元素") {
        elems.extend([ElemIdx::Fire, ElemIdx::Cold, ElemIdx::Lightning]);
    } else {
        if after_target.contains("火") {
            elems.push(ElemIdx::Fire);
        }
        if after_target.contains("冰") {
            elems.push(ElemIdx::Cold);
        }
        if after_target.contains("電") || after_target.contains("閃電") {
            elems.push(ElemIdx::Lightning);
        }
        if after_target.contains("腐蝕") || after_target.contains("侵蝕") {
            elems.push(ElemIdx::Erosion);
        }
    }
    if elems.is_empty() {
        None
    } else {
        Some((amount, elems))
    }
}

/// 掃描裝備中含條件觸發的目標減抗／額外承傷詞條，供「條件」分頁自動列為可勾選項目
pub fn discover_conditional_debuffs(ctx: &BuildContext) -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = Vec::new();
    let is_conditional = |t: &str| -> bool {
        (t.contains('時') || t.contains("最近")) && (parse_target_res_reduction(t).is_some() || (t.contains("敵人") && t.contains("受到的傷害")) || (t.contains("目標") && t.contains("受到的傷害")))
    };
    for (slot, item) in &ctx.equipped {
        for affix in &item.affixes {
            for line in affix.raw_text.lines() {
                let trimmed = line.trim();
                if !trimmed.is_empty() && is_conditional(trimmed) {
                    let label = format!("[{}] {}", slot.label_zh(), trimmed.chars().take(18).collect::<String>());
                    if !found.iter().any(|(_, txt)| txt == trimmed) {
                        found.push((label, trimmed.to_string()));
                    }
                }
            }
        }
    }
    found
}

fn product_more(list: &[f64]) -> f64 {
    list.iter()
        .fold(1.0, |acc, m| acc * (1.0 + m / 100.0).max(0.0))
}

pub fn calculate_build_dps(ctx: &BuildContext, include_unverified: bool) -> DpsResult {
    let skill = resolve_skill_profile(ctx);
    let mut agg = AggregatedStats::default();

    if ctx.main_skill.verification_status == VerificationStatus::Unverified {
        agg.unverified_notes
            .push(format!("[主技能] {} 數值尚未驗證", ctx.main_skill.name));
    }

    // 1. Equipped items (strictly enforcing 2H locks Off-Hand & global max 1 Vorax gear!)
    let offhand_locked = ctx.is_offhand_locked();
    let mut vorax_count = 0usize;
    for (slot, item) in &ctx.equipped {
        if *slot == GearSlot::WeaponOff && offhand_locked {
            agg.unverified_notes
                .push("[副手武器] 主手已裝備雙手武器，副手詞綴已自動鎖定不計入".to_string());
            continue;
        }
        if item.kind == GearKind::Vorax {
            if slot.is_weapon() {
                agg.unverified_notes
                    .push(format!("[{}] 武器部位不可裝備渴血裝備，未計入", slot.label_zh()));
                continue;
            }
            vorax_count += 1;
            if vorax_count > 1 {
                agg.unverified_notes.push(format!(
                    "[{}] 全身最多僅能裝備 1 件渴血裝備，超出部分未計入",
                    slot.label_zh()
                ));
                continue;
            }
        }
        let src_tag = if item.kind == GearKind::Vorax {
            format!("{}·渴血", slot.label_zh())
        } else {
            slot.label_zh().to_string()
        };
        for affix in &item.affixes {
            let t = affix.raw_text.as_str();
            if t.contains("最低有效元素抗性") && t.contains("元素抗性穿透") {
                agg.trinity_pen_from_min_res = true;
            }
            if t.contains("三相聖律") {
                agg.trinity_law_tier = agg.trinity_law_tier.max(2);
            } else if t.contains("三相律法") {
                agg.trinity_law_tier = agg.trinity_law_tier.max(1);
            }
            if let Some(step) = parse_three_saints_step(t) {
                agg.three_saints_res_per_lv = Some(
                    agg.three_saints_res_per_lv
                        .map(|prev| prev.min(step))
                        .unwrap_or(step),
                );
            }
            if t.contains("三聖神諭") {
                agg.three_saints_mantra_tier = agg.three_saints_mantra_tier.max(2);
            } else if t.contains("三聖真言") {
                agg.three_saints_mantra_tier = agg.three_saints_mantra_tier.max(1);
            }
            // 悼神（悼言核心機制）
            if t.contains("巨力之神的悼言") {
                agg.life_more.push(60.0);
                agg.armor_more.push(60.0);
                agg.evasion_more.push(60.0);
                agg.es_more.push(60.0);
                for k in ["生命", "護甲值", "閃避值", "護盾"] {
                    push_stat_src(&mut agg, k, &src_tag, "巨力之神的悼言", "額外 +60%".to_string());
                }
            }
            if t.contains("知識之神的悼言") {
                agg.dirge_knowledge = true;
            }
            if t.contains("征戰之神的悼言") {
                agg.dirge_war_always_crit = true;
            }
            if t.contains("督軍的悼言") {
                agg.dirge_warlord_fire_cap_share = true;
            }
            if t.contains("元素師的悼言") {
                agg.pen_elem[ElemIdx::Fire as usize] += 35.0;
                agg.pen_elem[ElemIdx::Cold as usize] += 35.0;
                agg.pen_elem[ElemIdx::Lightning as usize] += 35.0;
                agg.sources.penetration.push(BucketSourceItem {
                    source: src_tag.clone(),
                    detail: "元素師的悼言：周圍 20 公尺內的敵人 -35% 元素抗性".to_string(),
                    value_text: "+35.0% 元素減抗".to_string(),
                });
                for k in ["火焰穿透", "冰冷穿透", "閃電穿透"] {
                    push_stat_src(&mut agg, k, &src_tag, "元素師的悼言", "+35.0% 減抗".to_string());
                }
            }
            if t.contains("德魯伊的悼言") {
                agg.global_dr_pct += 25.0;
            }
            if t.contains("影舞者的悼言") {
                agg.more_mods.push(ElemModEntry {
                    elem_mask: ElemIdx::Phys.bit(),
                    value_pct: 20.0,
                });
                agg.sources.more.push(BucketSourceItem {
                    source: src_tag.clone(),
                    detail: "影舞者的悼言：額外 +20% 物理傷害".to_string(),
                    value_text: "×1.20 (+20.0%)".to_string(),
                });
            }
            collect_affix(&mut agg, affix, &src_tag, &skill, include_unverified);
        }
    }

    // 2. Divinity Slates / Talent nodes (legacy list + 91TOB 6×6 SlateBoard)
    for slate in &ctx.slates {
        if !slate.enabled {
            continue;
        }
        for affix in &slate.affixes {
            collect_affix(
                &mut agg,
                affix,
                &format!("石板:{}", slate.name),
                &skill,
                include_unverified,
            );
        }
    }
    let board_eval = evaluate_slate_board(&ctx.slate_board);
    for (src_label, affix) in board_eval.to_parsed_affixes() {
        collect_affix(
            &mut agg,
            &affix,
            &format!("神格石板:{}", src_label),
            &skill,
            include_unverified,
        );
    }

    // 3. Hero Trait (Lv.1 core + unlocked Lv.45/60/75 trait nodes) & Prerequisite-Gated Memories
    collect_text_block(
        &mut agg,
        &ctx.hero.trait_raw_text,
        "英雄特性自訂",
        &skill,
        include_unverified,
    );
    let trait_spec = find_hero_trait_spec(&ctx.hero.hero_name, &ctx.hero.trait_name);
    if let Some(spec) = trait_spec {
        if !spec.lv1.calc_mod_text.is_empty() {
            collect_text_block(
                &mut agg,
                spec.lv1.calc_mod_text,
                &format!("英雄特性:Lv.1 {}", spec.lv1.name),
                &skill,
                include_unverified,
            );
        }
    }
    // 藥香師 賽琪（甘草前調）藥香瓶藥材特性效果（連動主動技能 #2）
    if ctx.hero.trait_name == "甘草前調" {
        let lv45_unlocked = ctx.hero.is_trait_tier_unlocked(0);
        for (slot_i, sel_opt) in ctx.hero.herb_choices.iter().enumerate() {
            if slot_i == 2 && !lv45_unlocked {
                continue;
            }
            if let Some(sel) = sel_opt {
                if let Some(herb) = crate::models::find_herb_def(&sel.herb_id) {
                    let mod_txt = herb.format_calc_mod(sel.level);
                    if !mod_txt.is_empty() {
                        collect_text_block(
                            &mut agg,
                            &mod_txt,
                            &format!("藥香瓶:{} Lv.{}", herb.name, sel.level),
                            &skill,
                            include_unverified,
                        );
                    }
                }
            }
        }
    }
    let tier_labels = ["Lv.45", "Lv.60", "Lv.75"];
    for (idx, mem) in ctx.hero.memories.iter().enumerate() {
        if !ctx.hero.is_trait_tier_unlocked(idx) {
            continue;
        }
        collect_text_block(&mut agg, &mem.raw_text, &mem.slot_label, &skill, include_unverified);
        if let Some(spec) = trait_spec {
            let nodes = spec.tier_nodes(idx);
            if !nodes.is_empty() {
                let picked = ctx.hero.selected_trait_nodes[idx]
                    .unwrap_or(0)
                    .min(nodes.len() - 1);
                let node = &nodes[picked];
                if !node.calc_mod_text.is_empty() {
                    collect_text_block(
                        &mut agg,
                        node.calc_mod_text,
                        &format!("英雄特性:{} {}", tier_labels[idx], node.name),
                        &skill,
                        include_unverified,
                    );
                }
            }
        }
    }
    // Lv.1 額外追憶槽位（由復甦詞綴「基礎特性新增槽位」或「人造月亮」解鎖）
    if let Some(grant) = ctx.hero.lv1_extra_slot_grant() {
        if let Some(extra) = &ctx.hero.lv1_extra_memory {
            if extra.enabled && !extra.raw_text.trim().is_empty() {
                collect_text_block(
                    &mut agg,
                    &extra.raw_text,
                    &format!("Lv.1 額外追憶:{}", grant.kind.label_zh()),
                    &skill,
                    include_unverified,
                );
            }
        }
    }

    // 4. Pactspirits
    for pact in &ctx.pactspirits {
        if pact.enabled {
            collect_text_block(&mut agg, &pact.raw_text, &pact.name, &skill, include_unverified);
        }
    }
    let pact_eval = evaluate_pact_board(&ctx.pact_board);
    for (src_label, affix) in pact_eval.to_parsed_affixes() {
        collect_affix(
            &mut agg,
            &affix,
            &format!("契約:{}", src_label),
            &skill,
            include_unverified,
        );
    }

    // 4.5 天賦樹、核心天賦、異度稜鏡與逆像詞條
    let talent_eval = evaluate_talent_board(&ctx.talent_board);
    for (src_label, raw_text) in &talent_eval.entries {
        collect_text_block(
            &mut agg,
            raw_text,
            src_label,
            &skill,
            include_unverified,
        );
    }

    // 5. Enabled Conditions
    for cond in &ctx.conditions {
        if cond.enabled {
            let cond_src = format!("條件:{}", cond.name);
            collect_text_block(
                &mut agg,
                &cond.raw_text,
                &cond_src,
                &skill,
                include_unverified,
            );
            // 條件目標減抗（例如「法術擊中造成火焰傷害時，-20% 目標冰冷、閃電、腐蝕抗性」）
            for line in cond.raw_text.lines() {
                if let Some((amt, elems)) = parse_target_res_reduction(line) {
                    for e in elems {
                        agg.pen_elem[e as usize] += amt;
                        let key = match e {
                            ElemIdx::Fire => "火焰穿透",
                            ElemIdx::Cold => "冰冷穿透",
                            ElemIdx::Lightning => "閃電穿透",
                            ElemIdx::Erosion => "腐蝕穿透",
                            ElemIdx::Phys => continue,
                        };
                        push_stat_src(
                            &mut agg,
                            key,
                            &cond_src,
                            line.trim(),
                            format!("+{:.1}% 減抗", amt),
                        );
                    }
                    agg.sources.penetration.push(BucketSourceItem {
                        source: cond_src.clone(),
                        detail: line.trim().to_string(),
                        value_text: format!("-{:.0}% 目標抗性", amt),
                    });
                    agg.active_affix_count += 1;
                }
            }
        }
    }

    // 6. Passive / Aura Skills (with Sealed Mana / Life Compensation & Aura Effect)
    let mut total_sealed_mana_pct = 0.0_f64;
    let mut total_sealed_life_pct = 0.0_f64;
    let mut aura_statuses: Vec<PassiveAuraStatus> = Vec::new();

    let enabled_aura_count: usize = ctx
        .passive_skills
        .iter()
        .filter(|p| p.enabled && !p.name.trim().is_empty())
        .count();

    let parse_signed_pct_before = |text: &str, keyword: &str| -> Option<f64> {
        let idx = text.find(keyword)?;
        let prefix = text[..idx].trim_end();
        let prefix = prefix.strip_suffix('%')?.trim_end();
        let bytes = prefix.as_bytes();
        let mut start = bytes.len();
        while start > 0 {
            let b = bytes[start - 1];
            if b.is_ascii_digit() || b == b'.' {
                start -= 1;
            } else {
                break;
            }
        }
        if start == bytes.len() {
            return None;
        }
        let val: f64 = prefix[start..].parse().ok()?;
        let sign_part = prefix[..start].trim_end();
        if sign_part.ends_with('-') || sign_part.ends_with('−') {
            Some(-val)
        } else {
            Some(val)
        }
    };

    let scale_aura_text = |raw: &str, mult: f64| -> String {
        if (mult - 1.0).abs() < 1e-4 {
            return raw.to_string();
        }
        let mut out_parts: Vec<String> = Vec::new();
        for seg in raw.split(|c| c == '；' || c == ';' || c == '\n') {
            let seg = seg.trim();
            if seg.is_empty() {
                continue;
            }
            if seg.contains("不受光環效果影響") {
                out_parts.push(seg.to_string());
                continue;
            }
            let mut scaled = String::with_capacity(seg.len() + 8);
            let chars: Vec<char> = seg.chars().collect();
            let mut i = 0;
            while i < chars.len() {
                if chars[i].is_ascii_digit() {
                    let start = i;
                    while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                        i += 1;
                    }
                    let num_str: String = chars[start..i].iter().collect();
                    if let Ok(v) = num_str.parse::<f64>() {
                        let s = if v.fract().abs() < 1e-6 && (v * mult).fract().abs() < 1e-2 {
                            format!("{:.0}", v * mult)
                        } else {
                            format!("{:.2}", v * mult)
                        };
                        scaled.push_str(&s);
                    } else {
                        scaled.push_str(&num_str);
                    }
                } else {
                    scaled.push(chars[i]);
                    i += 1;
                }
            }
            out_parts.push(scaled);
        }
        out_parts.join("；")
    };

    for passive in &ctx.passive_skills {
        let pname = passive.name.trim();
        if pname.is_empty() {
            continue;
        }
        let base_seal_pct = crate::tlidb_skills::FULL_PASSIVE_SKILLS
            .iter()
            .find(|e| e.name == pname)
            .map(|e| e.seal_mana_pct)
            .unwrap_or(0.0);

        let mut local_comp = 0.0_f64;
        let mut more_comp_mult = 1.0_f64;
        let mut is_life_seal = false;
        let mut local_aura_eff_pct = 0.0_f64;
        let mut cost_mult = 1.0_f64;

        for sup in passive.supports.iter().flatten() {
            let sname = sup.name.trim();
            let sdesc = sup.desc.as_str();
            if sname.contains("封印轉化") || sdesc.contains("替代為生命封印") {
                is_life_seal = true;
            }
            if sname == "多則能成" || sname == "精密多則能成" {
                local_aura_eff_pct += 6.0 * (enabled_aura_count.min(5) as f64);
            } else if sname == "節流" || sname == "精密節流" {
                local_comp += 0.10;
            }
            for seg in sdesc.split(|c| c == '；' || c == ';' || c == '\n') {
                let seg = seg.trim();
                if seg.is_empty() {
                    continue;
                }
                if let Some(v) = parse_signed_pct_before(seg, "魔力封印補償") {
                    if seg.contains("額外") {
                        more_comp_mult *= (1.0 + v / 100.0).max(0.05);
                    } else if sname != "節流" && sname != "精密節流" {
                        local_comp += v / 100.0;
                    }
                }
                if let Some(v) = parse_signed_pct_before(seg, "光環效果") {
                    if !seg.contains("每受") && !seg.contains("多則能成") {
                        local_aura_eff_pct += v;
                    }
                }
                if let Some(v) = parse_signed_pct_before(seg, "魔力消耗倍率") {
                    cost_mult *= (1.0 + v / 100.0).max(0.05);
                }
            }
        }

        let global_comp = agg.sealed_mana_comp_pct / 100.0;
        let actual_seal_pct = if base_seal_pct > 0.0 {
            base_seal_pct / (1.0 + global_comp + local_comp).max(0.05) / more_comp_mult.max(0.05) * cost_mult
        } else {
            0.0
        };

        let (active, over_budget) = if !passive.enabled {
            (false, false)
        } else if base_seal_pct <= 0.0 {
            (true, false)
        } else if is_life_seal {
            if total_sealed_life_pct + actual_seal_pct < 100.0 {
                total_sealed_life_pct += actual_seal_pct;
                (true, false)
            } else {
                (false, true)
            }
        } else if total_sealed_mana_pct + actual_seal_pct <= 100.0 + 1e-6 {
            total_sealed_mana_pct += actual_seal_pct;
            (true, false)
        } else {
            (false, true)
        };

        let aura_effect_mult = (1.0 + (agg.aura_effect_pct + local_aura_eff_pct) / 100.0).max(0.0);
        aura_statuses.push(PassiveAuraStatus {
            name: pname.to_string(),
            base_seal_pct,
            actual_seal_pct,
            is_life_seal,
            aura_effect_mult,
            enabled: passive.enabled,
            active,
            over_budget,
        });

        if active && !passive.passive_raw_text.trim().is_empty() {
            let label = format!("被動:{}", pname);
            let scaled_text = scale_aura_text(&passive.passive_raw_text, aura_effect_mult);
            collect_text_block(&mut agg, &scaled_text, &label, &skill, include_unverified);
        }
    }

    // 7. Custom Modifiers
    collect_text_block(&mut agg, &ctx.custom_mods_text, "自訂詞條", &skill, include_unverified);

    // =========================================================================
    // A. 核心屬性計算（依火炬編年史 TLIDB 官方規則）
    //    - 每 1 點 [力量/敏捷/智慧] 額外增加 0.5% 主屬性包含該屬性的技能傷害（多主屬性先加總再算一次額外）
    //    - 每 1 點力量 +0.2 最大生命
    //    - 每 1 點敏捷 +0.02% 閃避值加成
    //    - 每 1 點智慧 +0.05% 最大護盾加成、+0.5 最大魔力
    // =========================================================================
    let d = &ctx.defense;
    let final_str = ((d.strength + agg.str_flat) * (1.0 + agg.str_pct / 100.0)).max(0.0);
    let final_dex = ((d.dexterity + agg.dex_flat) * (1.0 + agg.dex_pct / 100.0)).max(0.0);
    let final_int = ((d.intelligence + agg.int_flat) * (1.0 + agg.int_pct / 100.0)).max(0.0);

    let mut main_attr_sum = 0.0;
    let mut main_attr_parts: Vec<&str> = Vec::new();
    if skill.has_str {
        main_attr_sum += final_str;
        main_attr_parts.push("力量");
    }
    if skill.has_dex {
        main_attr_sum += final_dex;
        main_attr_parts.push("敏捷");
    }
    if skill.has_int {
        main_attr_sum += final_int;
        main_attr_parts.push("智慧");
    }
    let main_attr_label = if main_attr_parts.is_empty() {
        "無".to_string()
    } else {
        main_attr_parts.join("+")
    };
    let main_attr_more_pct = if agg.dirge_knowledge {
        let min_attr = final_str.min(final_dex).min(final_int).max(0.0);
        let bonus = ((min_attr / 3.0).floor() * 2.0).clamp(0.0, 80.0);
        let eq_count = [final_str, final_dex, final_int]
            .iter()
            .filter(|v| (**v - min_attr).abs() < 0.5)
            .count();
        let total_mult = (1.0 + bonus / 100.0).powi(eq_count as i32);
        let eq_more = (total_mult - 1.0) * 100.0;
        if eq_more > 0.001 {
            agg.sources.more.push(BucketSourceItem {
                source: "知識之神的悼言".to_string(),
                detail: format!("最低屬性 {:.0} ÷ 3 × 2% = +{:.0}%（上限 80%，相等 {} 項疊乘）", min_attr, bonus, eq_count),
                value_text: format!("×{:.3} (+{:.1}%)", total_mult, eq_more),
            });
        }
        eq_more
    } else {
        let v = main_attr_sum * 0.5;
        if v > 0.001 {
            agg.sources.more.push(BucketSourceItem {
                source: format!("主屬性({})", main_attr_label),
                detail: format!("主屬性總和 {:.0} × 0.5%（編年史疊乘規則）", main_attr_sum),
                value_text: format!("×{:.3} (+{:.1}%)", 1.0 + v / 100.0, v),
            });
        }
        v
    };

    // =========================================================================
    // B. 5 元素基礎點傷 + 傷害轉化（物理→閃電→冰冷→火焰→腐蝕）+ 額外獲得屬性傷害
    // =========================================================================
    let skill_flat_avg = (ctx.main_skill.base_flat_min + ctx.main_skill.base_flat_max) / 2.0;
    let baseline_added_avg = (ctx.baseline.flat_damage_min + ctx.baseline.flat_damage_max) / 2.0;

    let mut raw_elem_flat = [0.0_f64; 5];
    raw_elem_flat[skill.primary_elem as usize] +=
        skill_flat_avg + baseline_added_avg * ctx.main_skill.added_damage_effectiveness;

    let mut total_added_flat_avg = baseline_added_avg * ctx.main_skill.added_damage_effectiveness;
    for e in ElemIdx::ALL {
        let (mn, mx) = agg.added_flat[e as usize];
        let avg = ((mn + mx) / 2.0) * ctx.main_skill.added_damage_effectiveness;
        raw_elem_flat[e as usize] += avg;
        total_added_flat_avg += avg;
    }

    // 追蹤每個傷害切片：(最終元素, 歷史來源+目標元素遮罩, 點傷值)
    // 被轉化的傷害同時享受來源與目標元素的 Inc/More 加成（且同條詞綴只加一次）
    let mut slices: Vec<(ElemIdx, u8, f64)> = Vec::new();
    for e in ElemIdx::ALL {
        let v = raw_elem_flat[e as usize];
        if v > 0.0 {
            slices.push((e, e.bit(), v));
        }
    }
    // 按編年史優先級 0(Phys) -> 1(Lightning) -> 2(Cold) -> 3(Fire) -> 4(Erosion) 依序轉化與額外獲得
    for from_i in 0..5 {
        let mut next_slices: Vec<(ElemIdx, u8, f64)> = Vec::new();
        // 計算從 from_i 轉出的總比例（超過 100% 依權重重分配）
        let conv_sum: f64 = (from_i + 1..5).map(|to_i| agg.conversions[from_i][to_i]).sum();
        let conv_scale = if conv_sum > 100.0 { 100.0 / conv_sum } else { 1.0 };

        for (cur_elem, mask, amt) in slices {
            if cur_elem as usize != from_i {
                next_slices.push((cur_elem, mask, amt));
                continue;
            }
            // Gain as Extra（額外獲得不扣除原傷害）
            for to_i in 0..5 {
                let g_pct = agg.gain_as_extra[from_i][to_i];
                if g_pct > 0.0 {
                    let to_e = ElemIdx::ALL[to_i];
                    next_slices.push((to_e, mask | to_e.bit(), amt * (g_pct / 100.0)));
                }
            }
            // Conversion（低→高優先級轉化）
            let mut converted_ratio = 0.0;
            for to_i in (from_i + 1)..5 {
                let c_pct = agg.conversions[from_i][to_i] * conv_scale;
                if c_pct > 0.0 {
                    let ratio = c_pct / 100.0;
                    let to_e = ElemIdx::ALL[to_i];
                    next_slices.push((to_e, mask | to_e.bit(), amt * ratio));
                    converted_ratio += ratio;
                }
            }
            let remain = (1.0 - converted_ratio).max(0.0);
            if remain > 1e-6 {
                next_slices.push((cur_elem, mask, amt * remain));
            }
        }
        slices = next_slices;
    }

    let base_flat_avg: f64 = slices.iter().map(|(_, _, amt)| *amt).sum();

    // =========================================================================
    // C. 全域共用乘區：More（輔助 + 基礎 + 主屬性）、Taken、Crit、Double、Speed
    // =========================================================================
    let mut global_more_factor = 1.0;
    for m in &ctx.baseline.more_multipliers_pct {
        global_more_factor *= (1.0 + m / 100.0).max(0.0);
        agg.sources.more.push(BucketSourceItem {
            source: "基礎設定".to_string(),
            detail: format!("基礎額外傷害 {:+.1}%", m),
            value_text: format!("×{:.3}", (1.0 + m / 100.0).max(0.0)),
        });
    }
    for (idx, m) in ctx.main_skill.support_more_multipliers_pct.iter().enumerate() {
        global_more_factor *= (1.0 + m / 100.0).max(0.0);
        let sup_name = ctx
            .main_skill
            .support_names
            .get(idx)
            .cloned()
            .unwrap_or_else(|| format!("輔助槽 #{}", idx + 1));
        agg.sources.more.push(BucketSourceItem {
            source: format!("輔助技能:{}", sup_name),
            detail: format!("{} ({:+.1}%)", sup_name, m),
            value_text: format!("×{:.3}", (1.0 + m / 100.0).max(0.0)),
        });
    }
    if main_attr_more_pct > 0.001 {
        global_more_factor *= 1.0 + main_attr_more_pct / 100.0;
    }

    // Taken（敵人承受傷害）
    let total_taken_pct = ctx.baseline.taken_damage_pct + agg.taken_pct;
    let taken_factor = (1.0 + total_taken_pct / 100.0).max(0.0);

    // Crit（火炬編年史：
    //       法術技能初始暴擊值為 500；攻擊技能基礎暴擊值取主手武器暴擊值（含武器底材與「該裝備攻擊暴擊值」本地詞條）；
    //       特例【盛氣凌人】（異度稜鏡／神格石板）：附加主手武器暴擊值的 75% 至法術技能基礎暴擊值；
    //       最終暴擊值 = (基礎暴擊值 + 基礎暴擊值加成) × (1 + 暴擊值%加算) × Π(1 + 額外暴擊值%)；
    //       最終暴擊率(%) = (基礎暴擊值合計 / 100) × (1 + 暴擊值%加算) × Π(1 + 額外暴擊值%) = 最終暴擊值 / 100，上限 100%）
    let text_has_towering_presence = |s: &str| {
        s.contains("盛氣凌人")
            || s.contains("盛氣臨人")
            || s.contains("盛气凌人")
            || s.contains("盛气临人")
            || s.contains("附加主手武器暴擊值的 75%")
            || s.contains("附加主手武器爆擊值的 75%")
    };
    let has_towering_presence = talent_eval
        .entries
        .iter()
        .any(|(src, txt)| text_has_towering_presence(src) || text_has_towering_presence(txt))
        || board_eval.active_entries.iter().any(|e| {
            e.talent_id.as_deref() == Some("core_any_1105")
                || text_has_towering_presence(&e.display_text)
        })
        || ctx
            .slates
            .iter()
            .filter(|s| s.enabled)
            .any(|s| s.affixes.iter().any(|a| text_has_towering_presence(&a.raw_text)))
        || text_has_towering_presence(&ctx.custom_mods_text);

    let (skill_base_crit_rating, crit_base_src, crit_base_detail) = if ctx.main_skill.is_spell {
        if has_towering_presence {
            if let Some(weapon) = ctx.equipped.get(&GearSlot::WeaponMain) {
                let (w_crit, _) = compute_weapon_crit_rating(weapon, include_unverified);
                let tp_bonus = w_crit * 0.75;
                if tp_bonus > 0.0 {
                    agg.flat_crit_rating += tp_bonus;
                    agg.sources.crit.push(BucketSourceItem {
                        source: "盛氣凌人".to_string(),
                        detail: format!(
                            "附加主手武器【{}】暴擊值({:.0}) 的 75% 至法術基礎暴擊值",
                            weapon.name, w_crit
                        ),
                        value_text: format!("{:+.0} 基礎暴擊值", tp_bonus),
                    });
                }
            }
        }
        (
            ctx.main_skill.base_crit_chance_pct * 100.0,
            "技能基礎".to_string(),
            "法術初始暴擊值".to_string(),
        )
    } else if let Some(weapon) = ctx.equipped.get(&GearSlot::WeaponMain) {
        let (w_crit, w_detail) = compute_weapon_crit_rating(weapon, include_unverified);
        (w_crit, format!("主手武器:{}", weapon.name), w_detail)
    } else {
        (
            ctx.main_skill.base_crit_chance_pct * 100.0,
            "技能基礎".to_string(),
            "攻擊初始暴擊值（未裝備武器）".to_string(),
        )
    };
    let base_crit_rating = skill_base_crit_rating + agg.flat_crit_rating;
    let total_crit_rating_pct = ctx.baseline.increased_crit_rating_pct + agg.crit_rating_pct;
    let crit_rating_more_factor = product_more(&agg.more_crit_rating_pct);
    let final_crit_rating =
        (base_crit_rating * (1.0 + total_crit_rating_pct / 100.0) * crit_rating_more_factor)
            .max(0.0);
    let effective_crit_chance_pct = if agg.dirge_war_always_crit {
        100.0
    } else {
        ((base_crit_rating / 100.0) * (1.0 + total_crit_rating_pct / 100.0) * crit_rating_more_factor)
            .clamp(0.0, 100.0)
    };
    let effective_crit_chance = effective_crit_chance_pct / 100.0;
    let total_crit_dmg_pct = (ctx.baseline.crit_damage_pct + agg.crit_damage_pct).max(100.0);
    let effective_crit_dmg = total_crit_dmg_pct / 100.0;
    let crit_factor = 1.0 + effective_crit_chance * (effective_crit_dmg - 1.0);
    let crit_base_item = BucketSourceItem {
        source: crit_base_src,
        detail: crit_base_detail,
        value_text: format!("{:.0} 基礎暴擊值", skill_base_crit_rating),
    };
    agg.sources.crit_rating_flat.insert(0, crit_base_item.clone());
    agg.sources.crit.insert(0, crit_base_item);

    // Double Damage（擊中雙倍傷害）
    let double_damage_chance_pct =
        (ctx.baseline.double_damage_chance_pct + agg.double_damage_pct).clamp(0.0, 100.0);
    let double_damage_factor = 1.0 + double_damage_chance_pct / 100.0;

    // Attack / Cast Speed（Inc 加算 × More 疊乘）
    let total_speed_inc_pct = ctx.baseline.increased_speed_pct + agg.speed_pct;
    let speed_more_factor = product_more(&agg.more_speed_pct);
    let effective_speed = (ctx.main_skill.base_speed
        * (1.0 + total_speed_inc_pct / 100.0)
        * speed_more_factor)
        .max(0.01);

    // 抗性與上限（基礎上限 60% 與編年史最高 90% 上限）
    // 提前計算，供「三相」「三聖」等依賴有效元素抗性的特殊傳奇詞綴套用至面板與傷害計算
    let fire_cap_bonus = agg.max_res_add[0];
    let fire_cap = (60.0 + fire_cap_bonus).clamp(0.0, 90.0);
    let cold_cap = (60.0 + if agg.dirge_warlord_fire_cap_share { fire_cap_bonus } else { agg.max_res_add[1] }).clamp(0.0, 90.0);
    let light_cap = (60.0 + if agg.dirge_warlord_fire_cap_share { fire_cap_bonus } else { agg.max_res_add[2] }).clamp(0.0, 90.0);
    let ero_cap = (60.0 + agg.max_res_add[3]).clamp(0.0, 90.0);

    let fire_res = (d.fire_res_pct + agg.res_add[0]).clamp(-100.0, fire_cap);
    let cold_res = (d.cold_res_pct + agg.res_add[1]).clamp(-100.0, cold_cap);
    let light_res = (d.lightning_res_pct + agg.res_add[2]).clamp(-100.0, light_cap);
    let ero_res = (d.erosion_res_pct + agg.res_add[3]).clamp(-100.0, ero_cap);

    // 特殊傳奇詞綴：「三相」
    if agg.trinity_pen_from_min_res {
        let min_eff = fire_res.min(cold_res).min(light_res).max(0.0);
        if min_eff > 0.0 {
            agg.pen_elem[ElemIdx::Fire as usize] += min_eff;
            agg.pen_elem[ElemIdx::Cold as usize] += min_eff;
            agg.pen_elem[ElemIdx::Lightning as usize] += min_eff;
            agg.sources.penetration.push(BucketSourceItem {
                source: "三相".to_string(),
                detail: "獲得等同於自身最低有效元素抗性的元素抗性穿透".to_string(),
                value_text: format!("+{:.1}% 元素穿透", min_eff),
            });
            for k in ["火焰穿透", "冰冷穿透", "閃電穿透"] {
                push_stat_src(
                    &mut agg,
                    k,
                    "三相",
                    "最低有效元素抗性轉元素穿透",
                    format!("+{:.1}%", min_eff),
                );
            }
        }
    }
    if agg.trinity_law_tier > 0 && !skill.is_spell {
        let (name, mult, avg_mult) = if agg.trinity_law_tier >= 2 {
            ("三相聖律", 6.0, 6.0 / 3.0)
        } else {
            ("三相律法", 5.0, 5.0 / 3.0)
        };
        let eq_more_pct = (avg_mult - 1.0) * 100.0;
        let elem_mask = ElemIdx::Fire.bit() | ElemIdx::Cold.bit() | ElemIdx::Lightning.bit();
        agg.more_mods.push(ElemModEntry {
            elem_mask,
            value_pct: eq_more_pct,
        });
        agg.sources.more.push(BucketSourceItem {
            source: format!("三相:{}", name),
            detail: format!("攻擊擊中隨機擇一元素造成 {:.0} 倍元素傷害（三元素期望均值 ×{:.2}）", mult, avg_mult),
            value_text: format!("×{:.2} (+{:.1}%)", avg_mult, eq_more_pct),
        });
    }

    // 特殊傳奇詞綴：「三聖」
    if agg.three_saints_mantra_tier > 0 && skill.is_spell {
        let step = agg.three_saints_res_per_lv.unwrap_or(27.0);
        let (name, per_lv_pct) = if agg.three_saints_mantra_tier >= 2 {
            ("三聖神諭", 39.0)
        } else {
            ("三聖真言", 36.0)
        };
        let per_elem = [
            (ElemIdx::Fire, "火焰", fire_res),
            (ElemIdx::Cold, "冰冷", cold_res),
            (ElemIdx::Lightning, "閃電", light_res),
        ];
        for (elem, el_name, eff_res) in per_elem {
            let lv = (eff_res.max(0.0) / step).floor().clamp(0.0, 9.0) as i32;
            if lv > 0 {
                let mult = (1.0_f64 + per_lv_pct / 100.0).powi(lv);
                let eq_more_pct = (mult - 1.0) * 100.0;
                agg.more_mods.push(ElemModEntry {
                    elem_mask: elem.bit(),
                    value_pct: eq_more_pct,
                });
                agg.sources.more.push(BucketSourceItem {
                    source: format!("三聖:{}", name),
                    detail: format!("{}有效抗性 {:.0}% ÷ {:.0}% = {} 級 × 每級額外 +{:.0}%（疊乘，上限 9 級）", el_name, eff_res, step, lv, per_lv_pct),
                    value_text: format!("×{:.2} (+{:.1}%)", mult, eq_more_pct),
                });
            }
        }
    }

    // =========================================================================
    // D. 逐切片套用：Inc（加算） × More（疊乘） × 抗性與穿透
    // =========================================================================
    let mut weighted_inc_sum = 0.0;
    let mut weighted_more_sum = 0.0;
    let mut weighted_res_factor_sum = 0.0;
    let mut weighted_pen_sum = 0.0;
    let mut pre_global_hit_sum = 0.0;

    for (final_elem, mask, amt) in &slices {
        // Inc 加算：所有符合該切片元素遮罩（含轉化來源元素）的非額外百分比加成直接相加
        let slice_inc_pct = ctx.baseline.increased_damage_pct
            + agg
                .inc_mods
                .iter()
                .filter(|m| (m.elem_mask & mask) != 0)
                .map(|m| m.value_pct)
                .sum::<f64>();
        let slice_inc_factor = (1.0 + slice_inc_pct / 100.0).max(0.0);

        // More 疊乘：所有符合該切片元素遮罩的「額外」詞綴逐條相乘
        let mut slice_more_factor = global_more_factor;
        for m in &agg.more_mods {
            if (m.elem_mask & mask) != 0 {
                slice_more_factor *= (1.0 + m.value_pct / 100.0).max(0.0);
            }
        }

        // 抗性與穿透（物理吃護甲減傷穿透；元素/腐蝕吃對應抗性穿透）
        let (pen_pct, res_factor) = if *final_elem == ElemIdx::Phys {
            let eff_phys_pen = ctx.baseline.penetration_pct + agg.pen_armor_pct;
            let eff_res = ctx.baseline.enemy_resistance_pct - eff_phys_pen;
            (eff_phys_pen, (1.0 - eff_res / 100.0).max(0.0))
        } else {
            let eff_pen = ctx.baseline.penetration_pct + agg.pen_elem[*final_elem as usize];
            let eff_res = ctx.baseline.enemy_resistance_pct - eff_pen;
            (eff_pen, (1.0 - eff_res / 100.0).max(0.0))
        };

        let slice_dmg = amt * slice_inc_factor * slice_more_factor * res_factor;
        pre_global_hit_sum += slice_dmg;
        weighted_inc_sum += amt * slice_inc_pct;
        weighted_more_sum += amt * slice_more_factor;
        weighted_res_factor_sum += amt * res_factor;
        weighted_pen_sum += amt * pen_pct;
    }

    let (eff_inc_pct, eff_more_factor, eff_res_factor, eff_pen_pct) = if base_flat_avg > 0.0 {
        (
            weighted_inc_sum / base_flat_avg,
            weighted_more_sum / base_flat_avg,
            weighted_res_factor_sum / base_flat_avg,
            weighted_pen_sum / base_flat_avg,
        )
    } else {
        let fallback_pen = ctx.baseline.penetration_pct
            + agg.pen_elem[skill.primary_elem as usize];
        let fallback_res = (1.0 - (ctx.baseline.enemy_resistance_pct - fallback_pen) / 100.0).max(0.0);
        (ctx.baseline.increased_damage_pct, global_more_factor, fallback_res, fallback_pen)
    };
    let eff_inc_factor = (1.0 + eff_inc_pct / 100.0).max(0.0);
    let eff_enemy_res_pct = ctx.baseline.enemy_resistance_pct - eff_pen_pct;

    let avg_hit = pre_global_hit_sum * taken_factor * crit_factor * double_damage_factor;
    let estimated_dps = avg_hit * effective_speed;

    // =========================================================================
    // E. 生存、資源、護甲公式（依火炬編年史 TLIDB 官方公式）與 91TOB 完整屬性面板
    // =========================================================================
    let life_from_str = final_str * 0.2;
    let evasion_inc_from_dex = final_dex * 0.02;
    let es_inc_from_int = final_int * 0.05;
    let mana_from_int = final_int * 0.5;

    let life_more_factor = product_more(&agg.life_more);
    let final_life = ((d.max_life + agg.life_flat + life_from_str)
        * (1.0 + agg.life_inc / 100.0)
        * life_more_factor)
        .max(1.0);

    let es_total_inc = agg.es_inc + es_inc_from_int;
    let es_more_factor = product_more(&agg.es_more);
    let final_es = ((d.max_energy_shield + agg.es_flat)
        * (1.0 + es_total_inc / 100.0)
        * es_more_factor)
        .max(0.0);

    let mana_more_factor = product_more(&agg.mana_more);
    let final_mana = ((d.max_mana + agg.mana_flat + mana_from_int)
        * (1.0 + agg.mana_inc / 100.0)
        * mana_more_factor)
        .max(0.0);

    let armor_more_factor = product_more(&agg.armor_more);
    let final_armor = ((d.armor + agg.armor_flat)
        * (1.0 + agg.armor_inc / 100.0)
        * armor_more_factor)
        .max(0.0);

    let evasion_total_inc = agg.evasion_inc + evasion_inc_from_dex;
    let evasion_more_factor = product_more(&agg.evasion_more);
    let final_evasion = ((d.evasion + agg.evasion_flat)
        * (1.0 + evasion_total_inc / 100.0)
        * evasion_more_factor)
        .max(0.0);

    // 火炬編年史官方護甲公式（敵人 90 級：3000 + 300×90 = 30000；上限 80%；非物理生效 60%）
    let armor_phys_mit = if final_armor > 0.0 {
        (final_armor / (0.9 * final_armor + 30000.0)).clamp(0.0, 0.80)
    } else {
        0.0
    };
    let armor_non_phys_mit = (armor_phys_mit * 0.60).clamp(0.0, 0.80);

    // 閃避率估算（同階曲線，上限 75%）
    let dodge_chance = if final_evasion > 0.0 {
        (final_evasion / (final_evasion + 20000.0)).clamp(0.0, 0.75)
    } else {
        0.0
    };

    // （抗性與上限已提前至 Section D 前計算，基礎 60%，最高 90%）

    let total_global_dr = (d.global_dr_pct + agg.global_dr_pct).clamp(0.0, 90.0);
    let global_factor = (1.0 - total_global_dr / 100.0).max(0.10);
    let phys_dr_factor = (1.0 - agg.phys_dr_pct.clamp(0.0, 90.0) / 100.0).max(0.10);
    let elem_dr_factor = (1.0 - agg.elem_dr_pct.clamp(0.0, 90.0) / 100.0).max(0.10);
    let hit_dr_factor = (1.0 - agg.hit_dr_pct.clamp(0.0, 90.0) / 100.0).max(0.10);

    let total_pool = final_life + final_es;
    let phys_taken = ((1.0 - armor_phys_mit) * global_factor * phys_dr_factor * hit_dr_factor).max(0.04);
    let max_hit_phys = (total_pool / phys_taken).round();

    let calc_elem_max_hit = |res_pct: f64, is_elem: bool| -> f64 {
        let extra = if is_elem { elem_dr_factor } else { 1.0 };
        let taken = ((1.0 - res_pct / 100.0) * (1.0 - armor_non_phys_mit) * global_factor * extra * hit_dr_factor)
            .max(0.04);
        (total_pool / taken).round()
    };
    let max_hit_fire = calc_elem_max_hit(fire_res, true);
    let max_hit_cold = calc_elem_max_hit(cold_res, true);
    let max_hit_light = calc_elem_max_hit(light_res, true);
    let max_hit_ero = calc_elem_max_hit(ero_res, false);

    // 期望閃避 + 格擋等效放大 EHP
    let block_cap = 60.0;
    let atk_block = agg.attack_block_pct.clamp(0.0, block_cap);
    let spl_block = agg.spell_block_pct.clamp(0.0, block_cap);
    let avg_block_mit = ((atk_block + spl_block) * 0.5 / 100.0) * 0.5; // 基礎格擋比例 50%
    let avoidance_mult = 1.0 / ((1.0 - dodge_chance) * (1.0 - avg_block_mit)).max(0.15);

    let ehp_phys = (max_hit_phys * avoidance_mult).round();
    let ehp_fire = (max_hit_fire * avoidance_mult).round();
    let ehp_cold = (max_hit_cold * avoidance_mult).round();
    let ehp_light = (max_hit_light * avoidance_mult).round();
    let ehp_ero = (max_hit_ero * avoidance_mult).round();

    let ms_more_factor = product_more(&agg.move_speed_more);
    let ms_total_factor = (1.0 + agg.move_speed_inc / 100.0) * ms_more_factor;
    let ms_total_pct = (ms_total_factor - 1.0) * 100.0;
    let ms_mps = (6.0 * ms_total_factor).max(1.0);

    // 計算技能能量使用量（每顆主動/輔助估算）
    let energy_used: u32 = ctx
        .active_skills
        .iter()
        .chain(ctx.passive_skills.iter())
        .filter(|s| !s.name.trim().is_empty())
        .map(|s| 15 + s.supports.iter().flatten().count() as u32 * 18)
        .sum();

    let mut enemy_debuffs = Vec::new();
    if total_taken_pct.abs() > 0.05 {
        enemy_debuffs.push(format!("敵人承受 {:+.1}% 傷害", total_taken_pct));
    }
    if agg.pen_elem[ElemIdx::Fire as usize] > 0.0 {
        enemy_debuffs.push(format!("火焰抗性穿透 +{:.1}%", agg.pen_elem[ElemIdx::Fire as usize]));
    }
    if agg.pen_elem[ElemIdx::Cold as usize] > 0.0 {
        enemy_debuffs.push(format!("冰冷抗性穿透 +{:.1}%", agg.pen_elem[ElemIdx::Cold as usize]));
    }
    if agg.pen_elem[ElemIdx::Lightning as usize] > 0.0 {
        enemy_debuffs.push(format!("閃電抗性穿透 +{:.1}%", agg.pen_elem[ElemIdx::Lightning as usize]));
    }
    if agg.pen_elem[ElemIdx::Erosion as usize] > 0.0 {
        enemy_debuffs.push(format!("腐蝕抗性穿透 +{:.1}%", agg.pen_elem[ElemIdx::Erosion as usize]));
    }
    if agg.pen_armor_pct > 0.0 {
        enemy_debuffs.push(format!("護甲減傷穿透 +{:.1}%", agg.pen_armor_pct));
    }

    let offhand_speed = if !skill.is_spell && !offhand_locked && ctx.equipped.contains_key(&GearSlot::WeaponOff) {
        effective_speed
    } else {
        0.0
    };

    let sheet = CharacterSheet {
        skill_tags: skill.tags_display,
        is_spell: skill.is_spell,
        main_attr_label,
        main_attr_more_pct,
        strength: final_str.round(),
        dexterity: final_dex.round(),
        intelligence: final_int.round(),
        max_life: final_life.round(),
        life_inc_pct: agg.life_inc,
        life_more_pct: (life_more_factor - 1.0) * 100.0,
        life_from_str: (life_from_str * 10.0).round() / 10.0,
        max_mana: final_mana.round(),
        mana_inc_pct: agg.mana_inc,
        mana_more_pct: (mana_more_factor - 1.0) * 100.0,
        mana_from_int: (mana_from_int * 10.0).round() / 10.0,
        sealed_mana_comp_pct: agg.sealed_mana_comp_pct,
        aura_effect_pct: agg.aura_effect_pct,
        sealed_mana_pct: total_sealed_mana_pct,
        sealed_life_pct: total_sealed_life_pct,
        aura_statuses,
        max_energy_shield: final_es.round(),
        es_inc_pct: es_total_inc,
        es_more_pct: (es_more_factor - 1.0) * 100.0,
        es_inc_from_int: (es_inc_from_int * 100.0).round() / 100.0,
        energy_used,
        energy_max: 525,
        fire_res_pct: fire_res,
        cold_res_pct: cold_res,
        lightning_res_pct: light_res,
        erosion_res_pct: ero_res,
        fire_res_cap: fire_cap,
        cold_res_cap: cold_cap,
        lightning_res_cap: light_cap,
        erosion_res_cap: ero_cap,
        main_hand_speed: effective_speed,
        off_hand_speed: offhand_speed,
        effective_crit_rating: final_crit_rating.round(),
        added_phys: agg.added_flat[ElemIdx::Phys as usize],
        added_fire: agg.added_flat[ElemIdx::Fire as usize],
        added_cold: agg.added_flat[ElemIdx::Cold as usize],
        added_lightning: agg.added_flat[ElemIdx::Lightning as usize],
        added_erosion: agg.added_flat[ElemIdx::Erosion as usize],
        pen_fire_pct: ctx.baseline.penetration_pct + agg.pen_elem[ElemIdx::Fire as usize],
        pen_cold_pct: ctx.baseline.penetration_pct + agg.pen_elem[ElemIdx::Cold as usize],
        pen_lightning_pct: ctx.baseline.penetration_pct + agg.pen_elem[ElemIdx::Lightning as usize],
        pen_erosion_pct: ctx.baseline.penetration_pct + agg.pen_elem[ElemIdx::Erosion as usize],
        pen_armor_pct: agg.pen_armor_pct,
        skill_area_pct: agg.skill_area_pct,
        projectile_count: agg.projectile_count,
        reap_recovery_pct: agg.reap_recovery_pct,
        armor: final_armor.round(),
        armor_inc_pct: agg.armor_inc,
        armor_more_pct: (armor_more_factor - 1.0) * 100.0,
        armor_phys_mit_pct: (armor_phys_mit * 1000.0).round() / 10.0,
        armor_non_phys_mit_pct: (armor_non_phys_mit * 1000.0).round() / 10.0,
        evasion: final_evasion.round(),
        evasion_inc_pct: evasion_total_inc,
        evasion_more_pct: (evasion_more_factor - 1.0) * 100.0,
        evasion_inc_from_dex: (evasion_inc_from_dex * 100.0).round() / 100.0,
        attack_dodge_pct: (dodge_chance * 1000.0).round() / 10.0,
        spell_dodge_pct: (dodge_chance * 1000.0).round() / 10.0,
        block_cap_pct: block_cap,
        attack_block_pct: atk_block,
        spell_block_pct: spl_block,
        hit_dr_pct: agg.hit_dr_pct,
        global_dr_pct: total_global_dr,
        phys_dr_pct: agg.phys_dr_pct,
        elem_dr_pct: agg.elem_dr_pct,
        ailment_avoid_pct: ero_res.clamp(0.0, 100.0),
        dot_dr_pct: agg.dot_dr_pct,
        max_hit_phys,
        max_hit_fire,
        max_hit_cold,
        max_hit_lightning: max_hit_light,
        max_hit_erosion: max_hit_ero,
        move_speed_inc_pct: agg.move_speed_inc,
        move_speed_more_pct: (ms_more_factor - 1.0) * 100.0,
        move_speed_total_pct: ms_total_pct,
        move_speed_mps: (ms_mps * 100.0).round() / 100.0,
        enemy_debuffs,
    };

    let survival = SurvivalBreakdown {
        total_pool: total_pool.round(),
        phys_mitigation_pct: sheet.armor_phys_mit_pct,
        ehp_phys,
        ehp_fire,
        ehp_cold,
        ehp_lightning: ehp_light,
        ehp_erosion: ehp_ero,
    };

    DpsResult {
        estimated_dps: (estimated_dps * 100.0).round() / 100.0,
        avg_hit: (avg_hit * 100.0).round() / 100.0,
        buckets: BucketBreakdown {
            skill_flat_avg: (skill_flat_avg * 100.0).round() / 100.0,
            added_flat_avg: (total_added_flat_avg * 100.0).round() / 100.0,
            base_flat_avg: (base_flat_avg * 100.0).round() / 100.0,
            total_inc_pct: eff_inc_pct,
            increased_factor: eff_inc_factor,
            more_factor: eff_more_factor,
            total_taken_pct,
            taken_factor,
            crit_factor,
            effective_crit_chance_pct: effective_crit_chance * 100.0,
            effective_crit_damage_pct: total_crit_dmg_pct,
            base_crit_rating_sum: base_crit_rating,
            crit_rating_inc_pct: total_crit_rating_pct,
            crit_rating_more_factor,
            double_damage_chance_pct,
            double_damage_factor,
            total_speed_inc_pct,
            speed_more_factor,
            effective_speed,
            total_penetration_pct: eff_pen_pct,
            effective_enemy_res_pct: eff_enemy_res_pct,
            resistance_factor: eff_res_factor,
        },
        survival,
        sheet,
        active_affix_count: agg.active_affix_count,
        unverified_count: agg.unverified_notes.len(),
        unverified_notes: agg.unverified_notes,
        sources: agg.sources,
        stat_sources: agg.stat_sources,
    }
}

fn pct_diff(next: f64, prev: f64) -> f64 {
    if prev <= 0.0 {
        0.0
    } else {
        ((next - prev) / prev) * 100.0
    }
}

pub fn compare_builds(
    baseline: &BuildContext,
    sandbox: &BuildContext,
    include_unverified: bool,
) -> BuildDiff {
    let base_res = calculate_build_dps(baseline, include_unverified);
    let sand_res = calculate_build_dps(sandbox, include_unverified);

    let delta_dps = sand_res.estimated_dps - base_res.estimated_dps;
    let delta_pct = pct_diff(sand_res.estimated_dps, base_res.estimated_dps);

    BuildDiff {
        baseline_dps: base_res.estimated_dps,
        sandbox_dps: sand_res.estimated_dps,
        delta_dps,
        delta_pct,
        flat_delta_pct: pct_diff(
            sand_res.buckets.base_flat_avg,
            base_res.buckets.base_flat_avg,
        ),
        inc_delta_pct: pct_diff(
            sand_res.buckets.increased_factor,
            base_res.buckets.increased_factor,
        ),
        more_delta_pct: pct_diff(sand_res.buckets.more_factor, base_res.buckets.more_factor),
        taken_delta_pct: pct_diff(sand_res.buckets.taken_factor, base_res.buckets.taken_factor),
        crit_delta_pct: pct_diff(sand_res.buckets.crit_factor, base_res.buckets.crit_factor),
        double_dmg_delta_pct: pct_diff(
            sand_res.buckets.double_damage_factor,
            base_res.buckets.double_damage_factor,
        ),
        speed_delta_pct: pct_diff(
            sand_res.buckets.effective_speed,
            base_res.buckets.effective_speed,
        ),
        res_delta_pct: pct_diff(
            sand_res.buckets.resistance_factor,
            base_res.buckets.resistance_factor,
        ),
        baseline_result: base_res,
        sandbox_result: sand_res,
    }
}

/// 本機即時邊際收益分析（不修改原 BuildContext，測試每種常見詞條帶來的 DPS 提升%）
pub fn calculate_marginal_gains(
    ctx: &BuildContext,
    include_unverified: bool,
) -> Vec<MarginalGainEntry> {
    let base_dps = calculate_build_dps(ctx, include_unverified).estimated_dps;
    let candidates = [
        ("額外 +10% 傷害 (More)", "額外 +10% 傷害"),
        ("敵人承受 +10% 傷害 (Taken)", "敵人承受 +10% 傷害"),
        ("+100% 傷害加成 (Inc)", "+100% 傷害"),
        ("+50% 暴擊傷害", "+50% 暴擊傷害"),
        ("+100% 暴擊值", "+100% 暴擊值"),
        ("+15% 攻擊與施法速度", "+15% 攻擊與施法速度"),
        ("+10% 抗性穿透", "+10% 抗性穿透"),
        ("+10% 雙倍傷害機率", "+10% 雙倍傷害機率"),
        ("+40 全屬性 (主屬性額外增傷)", "+40 全屬性"),
        ("附加 30 - 60 點傷", "附加 30 - 60 點火焰傷害"),
    ];

    let mut results: Vec<MarginalGainEntry> = candidates
        .iter()
        .map(|(label, mod_text)| {
            let mut probe = ctx.clone();
            if !probe.custom_mods_text.is_empty() {
                probe.custom_mods_text.push('\n');
            }
            probe.custom_mods_text.push_str(mod_text);
            let next_dps = calculate_build_dps(&probe, include_unverified).estimated_dps;
            MarginalGainEntry {
                label: (*label).to_string(),
                mod_text: (*mod_text).to_string(),
                delta_dps: ((next_dps - base_dps) * 100.0).round() / 100.0,
                delta_pct: pct_diff(next_dps, base_dps),
            }
        })
        .collect();

    results.sort_by(|a, b| {
        b.delta_pct
            .partial_cmp(&a.delta_pct)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    results
}
