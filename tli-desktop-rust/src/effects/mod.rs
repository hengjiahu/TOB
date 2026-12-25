//! 領域核心骨架（`effects`）
//!
//! 將遊戲詞條抽象為型別安全的結構化領域模型，取代計算引擎中脆弱的正則與斷句字串猜測。
//! 目前已完整落地 17 個子模組（`aura`、`blessing`、`buffs`、`catalog`、`conditions`、
//! `curses`、`fervor`、`frostbite`、`linkage`、`parse_helpers`、`phantom`、`scaling`、
//! `spell_burst`、`status`、`subengines`、`weapon` 等），使 `calculator.rs` 達成零 `Regex::new`。

/// 5 大傷害類型（依火炬編年史官方轉化優先級：物理 → 閃電 → 冰冷 → 火焰 → 腐蝕）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElemIdx {
    Phys = 0,
    Lightning = 1,
    Cold = 2,
    Fire = 3,
    Erosion = 4,
}

impl ElemIdx {
    pub const ALL: [ElemIdx; 5] = [
        ElemIdx::Phys,
        ElemIdx::Lightning,
        ElemIdx::Cold,
        ElemIdx::Fire,
        ElemIdx::Erosion,
    ];

    pub fn from_tag(tag: &str) -> Option<Self> {
        match tag {
            "phys" => Some(Self::Phys),
            "lightning" => Some(Self::Lightning),
            "cold" => Some(Self::Cold),
            "fire" => Some(Self::Fire),
            "erosion" => Some(Self::Erosion),
            _ => None,
        }
    }

    pub(crate) fn bit(self) -> u8 {
        1u8 << (self as u8)
    }
}

pub mod aura;
pub mod blessing;
pub mod buffs;
pub mod catalog;
pub mod conditions;
pub mod curses;
pub mod fervor;
pub mod frostbite;
pub mod linkage;
pub mod parse_helpers;
pub mod phantom;
pub mod scaling;
pub mod spell_burst;
pub mod status;
pub mod subengines;
pub mod weapon;

use serde::{Deserialize, Serialize};
pub use aura::{
    extract_granted_auras, is_lich_dirge_aura_bonus, parse_comp_to_aura_ratio,
    parse_fixed_support_mana_mult_pct, scale_aura_stat_numbers, scan_sealed_mana_pct,
    scan_specific_aura_effects, scan_specific_aura_seal_comp,
};
pub use blessing::{BlessingScalingRule, BlessingState, BlessingSystem, BlessingTarget};
pub use buffs::{AggressionQuicknessSystem, BuffKind, BuffState, BuffsEvalInput};
pub use conditions::{discover_all_conditions, stable_condition_key, DetectedCondition, SituationalToggles};
pub use curses::{AppliedCurse, CurseEvalInput, CurseKind, CurseSystem};
pub use fervor::{FervorScalingRule, FervorSystem};
pub use frostbite::FrostbiteEvaluation;
pub use linkage::{AfflictionState, LinkageEvaluation};
pub(crate) use parse_helpers::parse_target_res_reduction;
pub use phantom::PhantomMods;
pub use scaling::{
    parse_scaling_rule, resolve_attr_value, AttrSource, ScalingKind, ScalingRule, SealResource,
    SealUnit, SkillLvScope, StatResource,
};
pub use spell_burst::{
    parse_charge_speed_to_hit_more, parse_ms_cap_spell_burst_bonus, parse_solid_river_threshold_pct,
    scan_per_sb_max_rules, scan_squidnova_cap_bonus, scan_squidnova_effect_pct,
    scan_squidnova_more_dmg_pct, PerSbMaxRule, PerSbMaxTarget,
};
pub use status::{
    ConditionalStatusNote, StatusDefenseState, StatusDefenseSystem, StatusEffect, StatusGroup,
    StatusKind, StatusScope,
};
pub use subengines::{DotSubEngineResult, MinionSubEngineResult};
pub use weapon::{
    parse_base_weapon_crit, parse_base_weapon_speed, parse_fixed_weapon_crit,
    parse_fixed_weapon_speed, parse_local_weapon_crit_pct, parse_local_weapon_damage_pct,
    parse_local_weapon_flat_damage, parse_local_weapon_speed_pct, text_has_conspire,
    text_has_together, WeaponCrossSlotBonuses,
};

/// 效果作用主體（嚴格隔離玩家、召喚物與敵人，避免誤套）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Subject {
    Player,
    Minion,
    Enemy,
    PlayerAndMinion,
}

impl Subject {
    pub fn label_zh(self) -> &'static str {
        match self {
            Subject::Player => "玩家",
            Subject::Minion => "召喚物",
            Subject::Enemy => "敵人",
            Subject::PlayerAndMinion => "玩家與召喚物",
        }
    }

    pub fn applies_to_player(self) -> bool {
        matches!(self, Subject::Player | Subject::PlayerAndMinion)
    }

    pub fn applies_to_minion(self) -> bool {
        matches!(self, Subject::Minion | Subject::PlayerAndMinion)
    }
}

/// 三大祝福類型
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BlessingKind {
    Focus,
    Agility,
    Tenacity,
}

impl BlessingKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            BlessingKind::Focus => "聚能祝福",
            BlessingKind::Agility => "靈動祝福",
            BlessingKind::Tenacity => "堅韌祝福",
        }
    }
}

/// 詞條觸發條件（未滿足或尚未串接的條件絕不白送給玩家）
#[derive(Debug, Clone, PartialEq)]
pub enum Condition {
    Always,
    MaxBlessing(BlessingKind),
    FocusBlessingCapAtLeast(i32),
    HasShield,
    HasFervor,
    BlockBothAtLeast(f64),
    ChannellingMinOverflow(i32),
    MagusOriginsActive(&'static [&'static str]),
    InDivineRealm,
    TemporaryBuff { label: &'static str, secs: f32 },
    PrismLegendaryActiveAtLeast(usize),
    DualKismetActive,
    Unresolved(&'static str),
}

impl Condition {
    pub fn is_always(&self) -> bool {
        matches!(self, Condition::Always)
    }
}

/// 計算管線在 Phase E 彙整的即時條件狀態
#[derive(Debug, Clone, Default)]
pub struct ConditionEvalState {
    pub focus_blessing_stacks: i32,
    pub focus_blessing_max: i32,
    pub agility_blessing_stacks: i32,
    pub agility_blessing_max: i32,
    pub tenacity_blessing_stacks: i32,
    pub tenacity_blessing_max: i32,
    pub has_shield: bool,
    pub has_fervor: bool,
    pub attack_block_pct: f64,
    pub spell_block_pct: f64,
    /// 天賦板稜鏡範圍內啟動的傳奇中型天賦數量（最大值，自動計算）
    pub prism_legendary_active_max: usize,
    /// 契約板是否存在已配對生效的雙生天命（供直接呼叫 `classify_status_text` / `extract_status_effects` 使用；正常管線亦已由 `pacts.rs` 先行剝離標題並閘門）
    pub dual_kismet_pair_active: bool,
    /// 來自右側「條件」分頁的情境手動開關
    pub situational: SituationalToggles,
}

impl ConditionEvalState {
    pub fn with_dual_kismet_pair_active(mut self, active: bool) -> Self {
        self.dual_kismet_pair_active = active;
        self
    }

    /// 直接從權威的 `BlessingSystem`、`FervorSystem`、天賦稜鏡與情境開關建構條件評估快照
    #[allow(clippy::too_many_arguments)]
    pub fn from_context_and_systems(
        blessing: &BlessingSystem,
        fervor: &FervorSystem,
        has_shield: bool,
        attack_block_pct: f64,
        spell_block_pct: f64,
        prism_legendary_active_max: usize,
        situational: SituationalToggles,
    ) -> Self {
        Self {
            focus_blessing_stacks: blessing.focus.active_stacks,
            focus_blessing_max: blessing.focus.max_stacks,
            agility_blessing_stacks: blessing.agility.active_stacks,
            agility_blessing_max: blessing.agility.max_stacks,
            tenacity_blessing_stacks: blessing.tenacity.active_stacks,
            tenacity_blessing_max: blessing.tenacity.max_stacks,
            has_shield,
            has_fervor: fervor.active(),
            attack_block_pct,
            spell_block_pct,
            prism_legendary_active_max,
            dual_kismet_pair_active: false,
            situational,
        }
    }

    /// 舊介面簡化版（測試或預設情境使用）
    pub fn from_systems(
        blessing: &BlessingSystem,
        fervor: &FervorSystem,
        has_shield: bool,
        attack_block_pct: f64,
        spell_block_pct: f64,
    ) -> Self {
        Self::from_context_and_systems(
            blessing,
            fervor,
            has_shield,
            attack_block_pct,
            spell_block_pct,
            0,
            SituationalToggles::default(),
        )
    }

    /// 回傳 `Ok(())` 代表條件滿足；`Err(reason)` 代表未滿足或尚未串接
    pub fn check(&self, cond: &Condition) -> Result<(), String> {
        match cond {
            Condition::Always => Ok(()),
            Condition::MaxBlessing(kind) => {
                let (stacks, max) = match kind {
                    BlessingKind::Focus => (self.focus_blessing_stacks, self.focus_blessing_max),
                    BlessingKind::Agility => {
                        (self.agility_blessing_stacks, self.agility_blessing_max)
                    }
                    BlessingKind::Tenacity => {
                        (self.tenacity_blessing_stacks, self.tenacity_blessing_max)
                    }
                };
                if max > 0 && stacks >= max {
                    Ok(())
                } else {
                    Err(format!("需{}達上限（目前 {}/{}）", kind.label_zh(), stacks, max))
                }
            }
            Condition::FocusBlessingCapAtLeast(req) => {
                if self.focus_blessing_max >= *req {
                    Ok(())
                } else {
                    Err(format!(
                        "需聚能祝福上限 ≥ {}（目前 {}）",
                        req, self.focus_blessing_max
                    ))
                }
            }
            Condition::HasShield => {
                if self.has_shield {
                    Ok(())
                } else {
                    Err("需擁有護盾".to_string())
                }
            }
            Condition::HasFervor => {
                if self.has_fervor {
                    Ok(())
                } else {
                    Err("需擁有戰意".to_string())
                }
            }
            Condition::BlockBothAtLeast(req) => {
                if self.attack_block_pct + 1e-6 >= *req && self.spell_block_pct + 1e-6 >= *req {
                    Ok(())
                } else {
                    Err(format!(
                        "需雙格擋皆 ≥ {:.0}%（目前 {:.1}% / {:.1}%）",
                        req, self.attack_block_pct, self.spell_block_pct
                    ))
                }
            }
            Condition::ChannellingMinOverflow(n) => {
                if self.situational.channelling_min_overflow >= *n {
                    Ok(())
                } else {
                    Err(format!(
                        "需引導層數下限溢出 ≥ {} 層（目前 {}，可於條件頁調整）",
                        n, self.situational.channelling_min_overflow
                    ))
                }
            }
            Condition::MagusOriginsActive(names) => {
                let is_elem = names.iter().any(|n| *n == "寒冰之源");
                let active = if is_elem {
                    self.situational.magus_elem_origins_active
                } else {
                    self.situational.magus_dot_origins_active
                };
                if active {
                    Ok(())
                } else {
                    Err(format!(
                        "需同時受 {} 影響（可於條件頁開啟）",
                        names.join("、")
                    ))
                }
            }
            Condition::InDivineRealm => {
                if self.situational.in_divine_realm {
                    Ok(())
                } else {
                    Err("需處於神域內（可於條件頁開啟）".to_string())
                }
            }
            Condition::TemporaryBuff { label, secs } => {
                if self.situational.temporary_recovery_buff_active {
                    Ok(())
                } else {
                    Err(format!(
                        "臨時狀態：{}（持續 {:.0} 秒，可於條件頁開啟）",
                        label, secs
                    ))
                }
            }
            Condition::PrismLegendaryActiveAtLeast(n) => {
                if self.prism_legendary_active_max >= *n {
                    Ok(())
                } else {
                    Err(format!(
                        "需稜鏡範圍內啟動 {} 個傳奇中型天賦（目前最多 {}）",
                        n, self.prism_legendary_active_max
                    ))
                }
            }
            Condition::DualKismetActive => {
                if self.dual_kismet_pair_active {
                    Ok(())
                } else {
                    Err("需契約板同時存在兩個該雙重宿命".to_string())
                }
            }
            Condition::Unresolved(reason) => Err((*reason).to_string()),
        }
    }
}

/// 結構化效果負載（後續擴充傷害／防禦／祝福時直接新增 enum 變體）
#[derive(Debug, Clone, PartialEq)]
pub enum EffectKind {
    Status(StatusEffect),
    /// 核心天賦 `[抵抗]`：每 1% 有效腐蝕抗性轉換 +N% 元素異常避免機率
    CorrosiveResToElemAilmentAvoid { pct_per_res: f64 },
}

/// 單筆完整結構化效果（含主體、條件、來源與原文）
#[derive(Debug, Clone, PartialEq)]
pub struct Effect {
    pub subject: Subject,
    pub condition: Condition,
    pub kind: EffectKind,
    pub source_label: String,
    pub raw_text: String,
}
