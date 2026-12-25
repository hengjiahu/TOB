//! 異常狀態、控制類狀態與詛咒防禦領域模型
//!
//! 統一封裝 TLIDB 實際四大群組（元素異常、非元素持續異常、控制類狀態、詛咒）
//! 的「免疫 / 避免機率 / 溢出避免 / 受到效果倍率 / 持續傷害免疫與 Inc/More 承傷」，
//! 並嚴格隔離玩家與召喚物狀態。

use super::{ConditionEvalState, Effect, EffectKind};
use serde::{Deserialize, Serialize};

/// TLIDB 實際出現的 11 種異常與負面狀態
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum StatusKind {
    // 元素異常
    Ignite,
    Frostbite,
    Freeze,
    Numbed,
    // 非元素持續異常
    Trauma,
    Wilt,
    // 控制類狀態
    Slow,
    Blind,
    Weakness,
    Paralysis,
    // 其他負面狀態
    Curse,
}

impl StatusKind {
    pub const COUNT: usize = 11;

    pub const ALL: [StatusKind; Self::COUNT] = [
        StatusKind::Ignite,
        StatusKind::Frostbite,
        StatusKind::Freeze,
        StatusKind::Numbed,
        StatusKind::Trauma,
        StatusKind::Wilt,
        StatusKind::Slow,
        StatusKind::Blind,
        StatusKind::Weakness,
        StatusKind::Paralysis,
        StatusKind::Curse,
    ];

    pub const ELEMENTAL_AILMENTS: [StatusKind; 4] = [
        StatusKind::Ignite,
        StatusKind::Frostbite,
        StatusKind::Freeze,
        StatusKind::Numbed,
    ];

    pub const DOT_AILMENTS: [StatusKind; 2] = [StatusKind::Trauma, StatusKind::Wilt];

    pub const CONTROL_EFFECTS: [StatusKind; 4] = [
        StatusKind::Slow,
        StatusKind::Blind,
        StatusKind::Weakness,
        StatusKind::Paralysis,
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            StatusKind::Ignite => "點燃",
            StatusKind::Frostbite => "冰結",
            StatusKind::Freeze => "冰封",
            StatusKind::Numbed => "麻痺",
            StatusKind::Trauma => "創傷",
            StatusKind::Wilt => "凋零",
            StatusKind::Slow => "減速",
            StatusKind::Blind => "致盲",
            StatusKind::Weakness => "虛弱",
            StatusKind::Paralysis => "癱瘓",
            StatusKind::Curse => "詛咒",
        }
    }

    pub fn group_label_zh(self) -> &'static str {
        match self {
            StatusKind::Ignite | StatusKind::Frostbite | StatusKind::Freeze | StatusKind::Numbed => {
                "元素異常"
            }
            StatusKind::Trauma | StatusKind::Wilt => "非元素持續異常",
            StatusKind::Slow
            | StatusKind::Blind
            | StatusKind::Weakness
            | StatusKind::Paralysis => "控制類狀態",
            StatusKind::Curse => "詛咒",
        }
    }

    /// 是否屬持續傷害型異常（用於判斷是否需顯示持續傷害承傷欄位）
    pub fn has_dot_damage(self) -> bool {
        matches!(self, StatusKind::Ignite | StatusKind::Trauma | StatusKind::Wilt)
    }
}

/// 狀態群組（用於詞條「免疫元素異常狀態」「免疫控制類狀態」等批量展開）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StatusGroup {
    ElementalAilments,
    DotAilments,
    AllAilments,
    ControlEffects,
    AllStatuses,
}

impl StatusGroup {
    pub fn expand(self) -> &'static [StatusKind] {
        match self {
            StatusGroup::ElementalAilments => &[
                StatusKind::Ignite,
                StatusKind::Frostbite,
                StatusKind::Freeze,
                StatusKind::Numbed,
            ],
            StatusGroup::DotAilments => &[StatusKind::Trauma, StatusKind::Wilt],
            StatusGroup::AllAilments => &[
                StatusKind::Ignite,
                StatusKind::Frostbite,
                StatusKind::Freeze,
                StatusKind::Numbed,
                StatusKind::Trauma,
                StatusKind::Wilt,
            ],
            StatusGroup::ControlEffects => &[
                StatusKind::Slow,
                StatusKind::Blind,
                StatusKind::Weakness,
                StatusKind::Paralysis,
            ],
            StatusGroup::AllStatuses => &StatusKind::ALL,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            StatusGroup::ElementalAilments => "元素異常",
            StatusGroup::DotAilments => "持續異常",
            StatusGroup::AllAilments => "全部異常",
            StatusGroup::ControlEffects => "控制類狀態",
            StatusGroup::AllStatuses => "全部狀態",
        }
    }
}

/// 效果覆蓋範圍：單一狀態或狀態群組
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StatusScope {
    Single(StatusKind),
    Group(StatusGroup),
}

impl StatusScope {
    pub fn for_each_status(self, mut f: impl FnMut(StatusKind)) {
        match self {
            StatusScope::Single(k) => f(k),
            StatusScope::Group(g) => {
                for &k in g.expand() {
                    f(k);
                }
            }
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            StatusScope::Single(k) => k.label_zh(),
            StatusScope::Group(g) => g.label_zh(),
        }
    }
}

/// 異常與控制狀態的結構化修正動作
#[derive(Debug, Clone, PartialEq)]
pub enum StatusEffect {
    Immune { scope: StatusScope },
    AvoidPct { scope: StatusScope, pct: f64 },
    EffectIncPct { scope: StatusScope, pct: f64 },
    DamageImmune { scope: StatusScope },
    DamageTakenIncPct { scope: StatusScope, pct: f64 },
    DamageTakenMorePct { scope: StatusScope, pct: f64 },
}

impl StatusEffect {
    pub fn short_label(&self) -> String {
        match self {
            StatusEffect::Immune { scope } => format!("免疫{}", scope.label_zh()),
            StatusEffect::AvoidPct { scope, pct } => format!("{:+.0}% 避免{}", pct, scope.label_zh()),
            StatusEffect::EffectIncPct { scope, pct } => {
                format!("{:+.0}% 受到{}效果", pct, scope.label_zh())
            }
            StatusEffect::DamageImmune { scope } => format!("免疫{}傷害", scope.label_zh()),
            StatusEffect::DamageTakenIncPct { scope, pct } => {
                format!("{:+.0}% 受到{}傷害", pct, scope.label_zh())
            }
            StatusEffect::DamageTakenMorePct { scope, pct } => {
                format!("額外 {:+.0}% 受到{}傷害", pct, scope.label_zh())
            }
        }
    }
}

/// 單一狀態的防禦物件（封裝免疫／避免／效果／傷害承傷）
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct StatusDefenseState {
    /// 狀態完全免疫：為 true 時最終受到機率強制為 0%
    pub immune: bool,
    /// 避免機率（上限 100%）
    pub avoid_pct: f64,
    /// 未裁切避免機率（保留溢出值供統計或連動使用）
    pub avoid_uncapped_pct: f64,
    /// 受到該狀態效果的加算變化（%）
    pub effect_inc_pct: f64,
    /// 該狀態持續傷害完全免疫（狀態本身仍可能存在）
    pub damage_immune: bool,
    /// 受到該狀態持續傷害的加算變化（%）
    pub damage_taken_inc_pct: f64,
    /// 受到該狀態持續傷害的疊乘倍率（預設 1.0）
    pub damage_taken_more_factor: f64,
    /// 生效來源清單（供 UI hover / 除錯追蹤）
    pub sources: Vec<String>,
}

impl Default for StatusDefenseState {
    fn default() -> Self {
        Self {
            immune: false,
            avoid_pct: 0.0,
            avoid_uncapped_pct: 0.0,
            effect_inc_pct: 0.0,
            damage_immune: false,
            damage_taken_inc_pct: 0.0,
            damage_taken_more_factor: 1.0,
            sources: Vec::new(),
        }
    }
}

impl StatusDefenseState {
    /// 最終受到該狀態的機率（0–100%）：免疫時強制歸 0%
    pub fn effective_receive_chance_pct(&self) -> f64 {
        if self.immune {
            0.0
        } else {
            (100.0 - self.avoid_pct).clamp(0.0, 100.0)
        }
    }

    /// 最終受到該狀態效果的倍率（例如 -95% → 0.05x）
    pub fn effect_mult(&self) -> f64 {
        (1.0 + self.effect_inc_pct / 100.0).max(0.0)
    }

    /// 最終受到該狀態持續傷害的倍率（免疫傷害時回傳 0.0）
    pub fn damage_taken_mult(&self) -> f64 {
        if self.damage_immune {
            0.0
        } else {
            (1.0 + self.damage_taken_inc_pct / 100.0).max(0.0) * self.damage_taken_more_factor.max(0.0)
        }
    }

    pub fn apply_effect(&mut self, eff: &StatusEffect, source_label: &str) {
        let entry = if source_label.is_empty() {
            eff.short_label()
        } else {
            format!("{}：{}", source_label, eff.short_label())
        };
        if !self.sources.contains(&entry) {
            self.sources.push(entry);
        }
        match eff {
            StatusEffect::Immune { .. } => {
                self.immune = true;
            }
            StatusEffect::AvoidPct { pct, .. } => {
                self.avoid_uncapped_pct = (self.avoid_uncapped_pct + *pct).max(0.0);
                self.avoid_pct = self.avoid_uncapped_pct.clamp(0.0, 100.0);
            }
            StatusEffect::EffectIncPct { pct, .. } => {
                self.effect_inc_pct += *pct;
            }
            StatusEffect::DamageImmune { .. } => {
                self.damage_immune = true;
            }
            StatusEffect::DamageTakenIncPct { pct, .. } => {
                self.damage_taken_inc_pct += *pct;
            }
            StatusEffect::DamageTakenMorePct { pct, .. } => {
                self.damage_taken_more_factor *= (1.0 + *pct / 100.0).max(0.0);
            }
        }
    }
}

/// 因條件未滿足或尚未串接而未生效的異常狀態條目（供 UI 展開提示）
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ConditionalStatusNote {
    pub source: String,
    pub summary: String,
    pub reason: String,
}

/// 玩家與召喚物完整的異常與控制防禦系統
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct StatusDefenseSystem {
    pub player: Vec<StatusDefenseState>,
    pub minion: Vec<StatusDefenseState>,
    /// 真實「避免元素異常」未裁切總值（不含免疫補滿，供 `[反作用力之虹]` 等計算溢出）
    pub elemental_avoid_uncapped_pct: f64,
    /// 真實「避免元素異常」超過 100% 的溢出量
    pub elemental_avoid_overflow_pct: f64,
    /// 玩家是否已免疫全部 4 種元素異常（點燃／冰結／冰封／麻痺）
    pub elemental_all_immune: bool,
    /// 是否持有核心天賦 `[抵抗]`（腐蝕抗性轉元素異常避免）
    pub resistance_core_active: bool,
    /// 玩家元素異常避免來源明細（同步回填 `stat_sources["元素異常避免機率"]`）
    pub elemental_avoid_sources: Vec<(String, String, String)>,
    /// 條件未滿足或尚未串接的狀態防禦條目
    pub inactive_notes: Vec<ConditionalStatusNote>,
}

impl Default for StatusDefenseSystem {
    fn default() -> Self {
        Self {
            player: vec![StatusDefenseState::default(); StatusKind::COUNT],
            minion: vec![StatusDefenseState::default(); StatusKind::COUNT],
            elemental_avoid_uncapped_pct: 0.0,
            elemental_avoid_overflow_pct: 0.0,
            elemental_all_immune: false,
            resistance_core_active: false,
            elemental_avoid_sources: Vec::new(),
            inactive_notes: Vec::new(),
        }
    }
}

impl StatusDefenseSystem {
    pub fn ensure_len(&mut self) {
        if self.player.len() < StatusKind::COUNT {
            self.player.resize(StatusKind::COUNT, StatusDefenseState::default());
        }
        if self.minion.len() < StatusKind::COUNT {
            self.minion.resize(StatusKind::COUNT, StatusDefenseState::default());
        }
    }

    pub fn player_state(&self, kind: StatusKind) -> &StatusDefenseState {
        self.player
            .get(kind.index())
            .expect("StatusDefenseSystem player vec length mismatch")
    }

    pub fn minion_state(&self, kind: StatusKind) -> &StatusDefenseState {
        self.minion
            .get(kind.index())
            .expect("StatusDefenseSystem minion vec length mismatch")
    }

    /// 真實避免元素異常機率（上限 100%，不含免疫補滿）
    pub fn elemental_avoid_capped_pct(&self) -> f64 {
        self.elemental_avoid_uncapped_pct.clamp(0.0, 100.0)
    }

    /// 供舊欄位 `CharacterSheet.ailment_avoid_pct` 使用的相容值：
    /// 若四項元素異常已全部免疫則回傳 100.0，否則回傳上限 100% 的避免機率
    pub fn compat_ailment_avoid_pct(&self) -> f64 {
        if self.elemental_all_immune {
            100.0
        } else {
            self.elemental_avoid_capped_pct()
        }
    }

    /// 統一結算所有結構化 `Effect`
    pub fn evaluate(effects: &[Effect], cond_state: &ConditionEvalState, ero_res: f64) -> Self {
        let mut sys = Self::default();
        let mut resistance_pct_per_res = 0.0_f64;
        let mut resistance_source = String::new();
        let mut elem_avoid_sum = 0.0_f64;

        for eff in effects {
            // 敵人目標的效果（減益或敵人免疫）絕不套用至玩家／召喚物防禦狀態
            if eff.subject == super::Subject::Enemy {
                continue;
            }
            if let Err(reason) = cond_state.check(&eff.condition) {
                if eff.subject.applies_to_player() {
                    let summary = match &eff.kind {
                        EffectKind::Status(se) => se.short_label(),
                        EffectKind::CorrosiveResToElemAilmentAvoid { pct_per_res } => {
                            format!("[抵抗] 每 1% 腐蝕抗性 +{:.0}% 避免元素異常", pct_per_res)
                        }
                    };
                    sys.inactive_notes.push(ConditionalStatusNote {
                        source: eff.source_label.clone(),
                        summary,
                        reason,
                    });
                }
                continue;
            }

            match &eff.kind {
                EffectKind::CorrosiveResToElemAilmentAvoid { pct_per_res } => {
                    // 核心天賦 `[抵抗]` 限生效一次（多個同名來源不重複疊乘）
                    if eff.subject.applies_to_player() && !sys.resistance_core_active {
                        sys.resistance_core_active = true;
                        resistance_pct_per_res = *pct_per_res;
                        resistance_source = eff.source_label.clone();
                    }
                }
                EffectKind::Status(se) => {
                    let scope = match se {
                        StatusEffect::Immune { scope }
                        | StatusEffect::AvoidPct { scope, .. }
                        | StatusEffect::EffectIncPct { scope, .. }
                        | StatusEffect::DamageImmune { scope }
                        | StatusEffect::DamageTakenIncPct { scope, .. }
                        | StatusEffect::DamageTakenMorePct { scope, .. } => *scope,
                    };
                    if eff.subject.applies_to_player() {
                        scope.for_each_status(|kind| {
                            sys.player[kind.index()].apply_effect(se, &eff.source_label);
                        });
                        if let StatusEffect::AvoidPct { scope: av_scope, pct } = se {
                            if matches!(
                                av_scope,
                                StatusScope::Group(StatusGroup::ElementalAilments)
                                    | StatusScope::Group(StatusGroup::AllAilments)
                                    | StatusScope::Group(StatusGroup::AllStatuses)
                            ) {
                                elem_avoid_sum += *pct;
                                sys.elemental_avoid_sources.push((
                                    eff.source_label.clone(),
                                    eff.raw_text.clone(),
                                    format!("{:+.1}%", pct),
                                ));
                            }
                        }
                    }
                    if eff.subject.applies_to_minion() {
                        scope.for_each_status(|kind| {
                            sys.minion[kind.index()].apply_effect(se, &eff.source_label);
                        });
                    }
                }
            }
        }

        // `[抵抗]` 核心天賦：僅在擁有該天賦時才把有效腐蝕抗性轉成元素異常避免機率
        if sys.resistance_core_active && ero_res > 0.0 {
            let bonus = (ero_res * resistance_pct_per_res).max(0.0);
            let avoid_eff = StatusEffect::AvoidPct {
                scope: StatusScope::Group(StatusGroup::ElementalAilments),
                pct: bonus,
            };
            StatusScope::Group(StatusGroup::ElementalAilments).for_each_status(|kind| {
                sys.player[kind.index()].apply_effect(&avoid_eff, &resistance_source);
            });
            elem_avoid_sum += bonus;
            sys.elemental_avoid_sources.push((
                resistance_source,
                format!("有效腐蝕抗性 {:.0}% × {:.0}%（[抵抗]）", ero_res, resistance_pct_per_res),
                format!("{:+.1}%", bonus),
            ));
        }

        sys.elemental_avoid_uncapped_pct = elem_avoid_sum.max(0.0);
        sys.elemental_avoid_overflow_pct = (sys.elemental_avoid_uncapped_pct - 100.0).max(0.0);
        sys.elemental_all_immune = StatusKind::ELEMENTAL_AILMENTS
            .iter()
            .all(|k| sys.player[k.index()].immune);
        sys
    }

    /// 摘要統計：元素異常已免疫幾項（/4）
    pub fn elemental_immune_count(&self) -> usize {
        if self.player.len() < StatusKind::COUNT {
            return 0;
        }
        StatusKind::ELEMENTAL_AILMENTS
            .iter()
            .filter(|k| self.player[k.index()].immune)
            .count()
    }

    /// 摘要統計：控制類狀態已免疫幾項（/4）
    pub fn control_immune_count(&self) -> usize {
        if self.player.len() < StatusKind::COUNT {
            return 0;
        }
        StatusKind::CONTROL_EFFECTS
            .iter()
            .filter(|k| self.player[k.index()].immune)
            .count()
    }
}
