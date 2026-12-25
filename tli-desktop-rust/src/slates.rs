use crate::models::{DamageBucket, ParsedAffix, VerificationStatus};
use crate::ocr::{expand_affix_lines, is_scaling_affix_line, parse_affix_line};
use crate::tlidb_slates::FULL_SLATE_TALENTS;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

pub const BOARD_SIZE: usize = 6;

/// 6×6 八角切角棋盤（2 - 4 - 6 - 6 - 4 - 2，共 24 個可放置格，12 個角落禁用格）
pub fn is_playable_cell(x: i32, y: i32) -> bool {
    match y {
        0 | 5 => x == 2 || x == 3,
        1 | 4 => (1..=4).contains(&x),
        2 | 3 => (0..=5).contains(&x),
        _ => false,
    }
}

/// 六神神系（用於六神石板與天賦分類）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum GodKind {
    #[default]
    Might,     // 巨力之神
    Hunting,   // 狩獵之神
    Knowledge, // 知識之神
    War,       // 征戰之神
    Deception, // 欺詐之神
    Machines,  // 機械之神
}

impl GodKind {
    pub fn all() -> &'static [GodKind] {
        &[
            GodKind::Might,
            GodKind::Hunting,
            GodKind::Knowledge,
            GodKind::War,
            GodKind::Deception,
            GodKind::Machines,
        ]
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            GodKind::Might => "巨力之神",
            GodKind::Hunting => "狩獵之神",
            GodKind::Knowledge => "知識之神",
            GodKind::War => "征戰之神",
            GodKind::Deception => "欺詐之神",
            GodKind::Machines => "機械之神",
        }
    }

    pub fn short_zh(&self) -> &'static str {
        match self {
            GodKind::Might => "巨力",
            GodKind::Hunting => "狩獵",
            GodKind::Knowledge => "知識",
            GodKind::War => "征戰",
            GodKind::Deception => "欺詐",
            GodKind::Machines => "機械",
        }
    }
}

/// 天賦階級（對應 91TOB 菱形色標與複製規則）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TalentTier {
    Minor,           // 青藍菱形：小型天賦
    Medium,          // 紫色菱形：普通中型天賦
    LegendaryMedium, // 橘金菱形：傳奇中型天賦
    Core,            // 緋紅菱形：核心天賦 / 新神吞噬天賦
    PlutoBrand,      // 幽藍菱形：冥王烙印天賦 / 權柄
}

impl TalentTier {
    #[allow(dead_code)]
    pub fn label_zh(&self) -> &'static str {
        match self {
            TalentTier::Minor => "小型天賦",
            TalentTier::Medium => "中型天賦",
            TalentTier::LegendaryMedium => "傳奇中型天賦",
            TalentTier::Core => "核心天賦",
            TalentTier::PlutoBrand => "冥王烙印",
        }
    }
}

/// 複製方向（用於 星星蛾火 / 寰空神隙）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum CopyDirection {
    #[default]
    Up,
    Down,
    Left,
    Right,
}

impl CopyDirection {
    pub fn all_four() -> &'static [CopyDirection] {
        &[
            CopyDirection::Up,
            CopyDirection::Down,
            CopyDirection::Left,
            CopyDirection::Right,
        ]
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            CopyDirection::Up => "上方相鄰石板",
            CopyDirection::Down => "下方相鄰石板",
            CopyDirection::Left => "左側相鄰石板",
            CopyDirection::Right => "右側相鄰石板",
        }
    }

    pub fn offset(&self) -> (i32, i32) {
        match self {
            CopyDirection::Up => (0, -1),
            CopyDirection::Down => (0, 1),
            CopyDirection::Left => (-1, 0),
            CopyDirection::Right => (1, 0),
        }
    }

    pub fn arrow_zh(&self) -> &'static str {
        match self {
            CopyDirection::Up => "↑",
            CopyDirection::Down => "↓",
            CopyDirection::Left => "←",
            CopyDirection::Right => "→",
        }
    }
}

/// 91TOB 完整 14 種神格石板分類
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SlateKind {
    // 1. 冥王的神格（互斥限 1 塊）
    PlutoTrial, // 冥王的神格：審判
    PlutoTaint, // 冥王的神格：浸染
    PlutoExile, // 冥王的神格：放逐
    // 2. 六神石板（4 種俄羅斯方塊形狀，可重複置入）
    SixGodZ,
    SixGodL,
    SixGodT,
    SixGodSquare,
    // 3. 傳奇 / 新神 / 相鄰複製石板（7 種）
    PedigreeOfGods,   // 神之譜系（7 格，限 1）
    FallingStarlight, // 群星輝隕（1×2，不限）
    CornerOfDivinity, // 神性一角（3 格 L，不限）
    MothFire,         // 星星蛾火（1×1，不限）
    PrairieFire,      // 蛾火燎原之刻（1×1，限 1）
    VoidRift,         // 寰空神隙（1×4，限 1）
    WhereStarsGather, // 眾星歸所（8 格風車，限 1）
}

impl SlateKind {
    pub fn all() -> &'static [SlateKind] {
        &[
            SlateKind::PlutoTrial,
            SlateKind::PlutoTaint,
            SlateKind::PlutoExile,
            SlateKind::SixGodZ,
            SlateKind::SixGodL,
            SlateKind::SixGodT,
            SlateKind::SixGodSquare,
            SlateKind::PedigreeOfGods,
            SlateKind::FallingStarlight,
            SlateKind::CornerOfDivinity,
            SlateKind::MothFire,
            SlateKind::PrairieFire,
            SlateKind::VoidRift,
            SlateKind::WhereStarsGather,
        ]
    }

    pub fn name_zh(&self) -> &'static str {
        match self {
            SlateKind::PlutoTrial => "冥王的神格：審判",
            SlateKind::PlutoTaint => "冥王的神格：浸染",
            SlateKind::PlutoExile => "冥王的神格：放逐",
            SlateKind::SixGodZ => "六神石板 · Z型",
            SlateKind::SixGodL => "六神石板 · L型",
            SlateKind::SixGodT => "六神石板 · T型",
            SlateKind::SixGodSquare => "六神石板 · 方塊",
            SlateKind::PedigreeOfGods => "神之譜系",
            SlateKind::FallingStarlight => "群星輝隕",
            SlateKind::CornerOfDivinity => "神性一角",
            SlateKind::MothFire => "星星蛾火",
            SlateKind::PrairieFire => "蛾火燎原之刻",
            SlateKind::VoidRift => "寰空神隙",
            SlateKind::WhereStarsGather => "眾星歸所",
        }
    }

    pub fn short_label_zh(&self) -> &'static str {
        match self {
            SlateKind::PlutoTrial => "審判",
            SlateKind::PlutoTaint => "浸染",
            SlateKind::PlutoExile => "放逐",
            SlateKind::SixGodZ => "六神 Z",
            SlateKind::SixGodL => "六神 L",
            SlateKind::SixGodT => "六神 T",
            SlateKind::SixGodSquare => "六神 方",
            SlateKind::PedigreeOfGods => "神之譜系",
            SlateKind::FallingStarlight => "群星輝隕",
            SlateKind::CornerOfDivinity => "神性一角",
            SlateKind::MothFire => "星星蛾火",
            SlateKind::PrairieFire => "蛾火燎原",
            SlateKind::VoidRift => "寰空神隙",
            SlateKind::WhereStarsGather => "眾星歸所",
        }
    }

    pub fn is_pluto(&self) -> bool {
        matches!(
            self,
            SlateKind::PlutoTrial | SlateKind::PlutoTaint | SlateKind::PlutoExile
        )
    }

    pub fn is_six_god(&self) -> bool {
        matches!(
            self,
            SlateKind::SixGodZ | SlateKind::SixGodL | SlateKind::SixGodT | SlateKind::SixGodSquare
        )
    }

    pub fn max_count(&self) -> Option<usize> {
        match self {
            SlateKind::PlutoTrial
            | SlateKind::PlutoTaint
            | SlateKind::PlutoExile
            | SlateKind::PedigreeOfGods
            | SlateKind::PrairieFire
            | SlateKind::VoidRift
            | SlateKind::WhereStarsGather => Some(1),
            _ => None,
        }
    }

    pub fn can_rotate(&self) -> bool {
        matches!(
            self,
            SlateKind::SixGodZ
                | SlateKind::SixGodL
                | SlateKind::SixGodT
                | SlateKind::SixGodSquare
                | SlateKind::FallingStarlight
                | SlateKind::CornerOfDivinity
                | SlateKind::VoidRift
                | SlateKind::PlutoTrial
                | SlateKind::PlutoTaint
        )
    }

    pub fn can_flip_h(&self) -> bool {
        matches!(
            self,
            SlateKind::SixGodZ
                | SlateKind::SixGodL
                | SlateKind::SixGodT
                | SlateKind::SixGodSquare
                | SlateKind::PedigreeOfGods
                | SlateKind::CornerOfDivinity
                | SlateKind::VoidRift
                | SlateKind::PlutoTrial
        )
    }

    pub fn can_flip_v(&self) -> bool {
        matches!(
            self,
            SlateKind::SixGodZ
                | SlateKind::SixGodL
                | SlateKind::SixGodT
                | SlateKind::SixGodSquare
                | SlateKind::CornerOfDivinity
                | SlateKind::PlutoTrial
        )
    }

    pub fn base_cells(&self, variant: u8) -> Vec<(i32, i32)> {
        match self {
            SlateKind::PlutoTrial => {
                if variant == 1 {
                    // 殘缺神格 (2格，中間保留2格連線空間)
                    vec![(0, 0), (3, 0)]
                } else {
                    // 完整神格 (3格直角角型，中間保留連線空間)
                    vec![(0, 0), (3, 0), (0, 3)]
                }
            }
            SlateKind::PlutoTaint => {
                if variant == 1 {
                    vec![(0, 0), (1, 0)]
                } else {
                    vec![(0, 0), (1, 0), (2, 0)]
                }
            }
            SlateKind::PlutoExile => match variant % 4 {
                0 | 2 => vec![(0, 2), (1, 1), (2, 0)],
                _ => vec![(0, 0), (1, 1), (2, 2)],
            },
            SlateKind::SixGodZ => vec![(0, 0), (1, 0), (1, 1), (2, 1)],
            SlateKind::SixGodL => vec![(0, 0), (0, 1), (1, 1), (2, 1)],
            SlateKind::SixGodT => vec![(1, 0), (0, 1), (1, 1), (2, 1)],
            SlateKind::SixGodSquare => vec![(0, 0), (1, 0), (0, 1), (1, 1)],
            SlateKind::PedigreeOfGods => vec![
                (0, 0),
                (1, 0),
                (0, 1),
                (1, 1),
                (2, 1),
                (1, 2),
                (2, 2),
            ],
            SlateKind::FallingStarlight => vec![(0, 0), (1, 0)],
            SlateKind::CornerOfDivinity => vec![(0, 0), (1, 0), (0, 1)],
            SlateKind::MothFire => vec![(0, 0)],
            SlateKind::PrairieFire => vec![(0, 0)],
            SlateKind::VoidRift => vec![(0, 0), (1, 0), (2, 0), (3, 0)],
            SlateKind::WhereStarsGather => vec![
                (2, 0),
                (0, 1),
                (1, 1),
                (2, 1),
                (1, 2),
                (2, 2),
                (3, 2),
                (1, 3),
            ],
        }
    }

    /// 每個石板類型的詞綴槽位數（不含特殊固定複製說明）
    pub fn slot_count(&self, variant: u8) -> usize {
        match self {
            SlateKind::SixGodZ
            | SlateKind::SixGodL
            | SlateKind::SixGodT
            | SlateKind::SixGodSquare => 5,
            SlateKind::PedigreeOfGods => 4,
            SlateKind::FallingStarlight => 4,
            SlateKind::CornerOfDivinity => 2,
            // 冥王：2 固定天賦 + (完整 3 / 殘缺 2) 烙印天賦；放逐額外 +2 權柄槽
            SlateKind::PlutoTrial | SlateKind::PlutoTaint => {
                if variant == 1 {
                    4
                } else {
                    5
                }
            }
            SlateKind::PlutoExile => 7, // 2 權柄 + 2 固定 + 3 烙印
            SlateKind::MothFire
            | SlateKind::PrairieFire
            | SlateKind::VoidRift
            | SlateKind::WhereStarsGather => 0,
        }
    }
}

/// 單筆天賦詞綴定義（固定預設計算值，支援唯一上限標記）
#[derive(Debug, Clone)]
pub struct SlateTalentDef {
    pub id: &'static str,
    pub tier: TalentTier,
    pub god: Option<GodKind>,
    pub text: &'static str,
    /// 可被 8 大乘區直接解析的標準數值詞條（支援多行）
    pub calc_mod: &'static str,
    /// 是否具備「（神格生效上限：1）」唯一生效限制
    pub unique_limit: bool,
}

/// 依據各神系與階級建構的完整精選天賦資料庫（繁體中文，與 8 大乘區引擎無縫對應）
pub const SLATE_TALENTS: &[SlateTalentDef] = &[
    // ==================== 小型天賦 (Minor) ====================
    SlateTalentDef { id: "min_dmg_10", tier: TalentTier::Minor, god: None, text: "+10% 傷害", calc_mod: "+10% 傷害", unique_limit: false },
    SlateTalentDef { id: "min_atk_12", tier: TalentTier::Minor, god: Some(GodKind::Might), text: "+12% 攻擊傷害", calc_mod: "+12% 攻擊傷害", unique_limit: false },
    SlateTalentDef { id: "min_spell_12", tier: TalentTier::Minor, god: Some(GodKind::Knowledge), text: "+12% 法術傷害", calc_mod: "+12% 法術傷害", unique_limit: false },
    SlateTalentDef { id: "min_elem_12", tier: TalentTier::Minor, god: Some(GodKind::Knowledge), text: "+12% 元素傷害", calc_mod: "+12% 元素傷害", unique_limit: false },
    SlateTalentDef { id: "min_fire_14", tier: TalentTier::Minor, god: Some(GodKind::Might), text: "+14% 火焰傷害", calc_mod: "+14% 火焰傷害", unique_limit: false },
    SlateTalentDef { id: "min_cold_14", tier: TalentTier::Minor, god: Some(GodKind::Knowledge), text: "+14% 冰冷傷害", calc_mod: "+14% 冰冷傷害", unique_limit: false },
    SlateTalentDef { id: "min_light_14", tier: TalentTier::Minor, god: Some(GodKind::Hunting), text: "+14% 閃電傷害", calc_mod: "+14% 閃電傷害", unique_limit: false },
    SlateTalentDef { id: "min_phys_14", tier: TalentTier::Minor, god: Some(GodKind::War), text: "+14% 物理傷害", calc_mod: "+14% 物理傷害", unique_limit: false },
    SlateTalentDef { id: "min_erosion_14", tier: TalentTier::Minor, god: Some(GodKind::Deception), text: "+14% 腐蝕傷害", calc_mod: "+14% 腐蝕傷害", unique_limit: false },
    SlateTalentDef { id: "min_spd_4", tier: TalentTier::Minor, god: Some(GodKind::Hunting), text: "+4% 攻擊與施法速度", calc_mod: "+4% 攻擊與施法速度", unique_limit: false },
    SlateTalentDef { id: "min_crit_18", tier: TalentTier::Minor, god: Some(GodKind::Hunting), text: "+18% 暴擊值", calc_mod: "+18% 暴擊值", unique_limit: false },
    SlateTalentDef { id: "min_cdmg_12", tier: TalentTier::Minor, god: Some(GodKind::War), text: "+12% 暴擊傷害", calc_mod: "+12% 暴擊傷害", unique_limit: false },
    SlateTalentDef { id: "min_pen_3", tier: TalentTier::Minor, god: Some(GodKind::Knowledge), text: "+3% 元素抗性穿透", calc_mod: "+3% 元素抗性穿透", unique_limit: false },
    SlateTalentDef { id: "min_minion_14", tier: TalentTier::Minor, god: Some(GodKind::Machines), text: "+14% 召喚物傷害", calc_mod: "+14% 傷害", unique_limit: false },
    SlateTalentDef { id: "min_life_4", tier: TalentTier::Minor, god: Some(GodKind::Might), text: "+4% 最大生命", calc_mod: "", unique_limit: false },
    SlateTalentDef { id: "min_es_5", tier: TalentTier::Minor, god: Some(GodKind::Knowledge), text: "+5% 最大護盾", calc_mod: "", unique_limit: false },

    // ==================== 普通中型天賦 (Medium — 可被「眾星歸所」複製！) ====================
    SlateTalentDef { id: "med_dmg_18", tier: TalentTier::Medium, god: None, text: "+18% 傷害", calc_mod: "+18% 傷害", unique_limit: false },
    SlateTalentDef { id: "med_atk_24", tier: TalentTier::Medium, god: Some(GodKind::Might), text: "+24% 攻擊傷害", calc_mod: "+24% 攻擊傷害", unique_limit: false },
    SlateTalentDef { id: "med_spell_24", tier: TalentTier::Medium, god: Some(GodKind::Knowledge), text: "+24% 法術傷害", calc_mod: "+24% 法術傷害", unique_limit: false },
    SlateTalentDef { id: "med_elem_24", tier: TalentTier::Medium, god: Some(GodKind::Knowledge), text: "+24% 元素傷害", calc_mod: "+24% 元素傷害", unique_limit: false },
    SlateTalentDef { id: "med_fire_28", tier: TalentTier::Medium, god: Some(GodKind::Might), text: "+28% 火焰傷害", calc_mod: "+28% 火焰傷害", unique_limit: false },
    SlateTalentDef { id: "med_cold_28", tier: TalentTier::Medium, god: Some(GodKind::Knowledge), text: "+28% 冰冷傷害", calc_mod: "+28% 冰冷傷害", unique_limit: false },
    SlateTalentDef { id: "med_light_28", tier: TalentTier::Medium, god: Some(GodKind::Hunting), text: "+28% 閃電傷害", calc_mod: "+28% 閃電傷害", unique_limit: false },
    SlateTalentDef { id: "med_phys_28", tier: TalentTier::Medium, god: Some(GodKind::War), text: "+28% 物理傷害", calc_mod: "+28% 物理傷害", unique_limit: false },
    SlateTalentDef { id: "med_erosion_28", tier: TalentTier::Medium, god: Some(GodKind::Deception), text: "+28% 腐蝕傷害", calc_mod: "+28% 腐蝕傷害", unique_limit: false },
    SlateTalentDef { id: "med_more_8", tier: TalentTier::Medium, god: Some(GodKind::War), text: "額外 +8% 傷害", calc_mod: "額外 +8% 傷害", unique_limit: false },
    SlateTalentDef { id: "med_more_elem_9", tier: TalentTier::Medium, god: Some(GodKind::Knowledge), text: "額外 +9% 元素傷害", calc_mod: "額外 +9% 元素傷害", unique_limit: false },
    SlateTalentDef { id: "med_spd_9", tier: TalentTier::Medium, god: Some(GodKind::Hunting), text: "+9% 攻擊與施法速度", calc_mod: "+9% 攻擊與施法速度", unique_limit: false },
    SlateTalentDef { id: "med_crit_40", tier: TalentTier::Medium, god: Some(GodKind::Hunting), text: "+40% 暴擊值", calc_mod: "+40% 暴擊值", unique_limit: false },
    SlateTalentDef { id: "med_cdmg_25", tier: TalentTier::Medium, god: Some(GodKind::War), text: "+25% 暴擊傷害", calc_mod: "+25% 暴擊傷害", unique_limit: false },
    SlateTalentDef { id: "med_pen_6", tier: TalentTier::Medium, god: Some(GodKind::Knowledge), text: "+6% 元素抗性穿透", calc_mod: "+6% 元素抗性穿透", unique_limit: false },
    SlateTalentDef { id: "med_dbl_6", tier: TalentTier::Medium, god: Some(GodKind::War), text: "+6% 雙倍傷害機率", calc_mod: "+6% 雙倍傷害機率", unique_limit: false },
    SlateTalentDef { id: "med_taken_7", tier: TalentTier::Medium, god: Some(GodKind::Deception), text: "敵人承受 +7% 傷害", calc_mod: "敵人承受 +7% 傷害", unique_limit: false },
    SlateTalentDef { id: "med_flat_fire", tier: TalentTier::Medium, god: Some(GodKind::Might), text: "附加 18 - 36 點火焰傷害", calc_mod: "附加 18 - 36 點火焰傷害", unique_limit: false },
    SlateTalentDef { id: "med_flat_light", tier: TalentTier::Medium, god: Some(GodKind::Hunting), text: "附加 8 - 46 點閃電傷害", calc_mod: "附加 8 - 46 點閃電傷害", unique_limit: false },
    SlateTalentDef { id: "med_minion_more_8", tier: TalentTier::Medium, god: Some(GodKind::Machines), text: "召喚物額外 +8% 傷害", calc_mod: "額外 +8% 傷害", unique_limit: false },
    SlateTalentDef { id: "med_aura_eff_8", tier: TalentTier::Medium, god: Some(GodKind::Machines), text: "+8% 光環效果", calc_mod: "", unique_limit: false },
    SlateTalentDef { id: "med_max_res_2", tier: TalentTier::Medium, god: Some(GodKind::Might), text: "+2% 最大元素抗性", calc_mod: "", unique_limit: false },

    // ==================== 傳奇中型天賦 (Legendary Medium — 不可被「眾星歸所」複製，多數含上限 1) ====================
    SlateTalentDef { id: "leg_more_15_u1", tier: TalentTier::LegendaryMedium, god: Some(GodKind::War), text: "額外 +15% 傷害 （神格生效上限：1）", calc_mod: "額外 +15% 傷害", unique_limit: true },
    SlateTalentDef { id: "leg_taken_12_u1", tier: TalentTier::LegendaryMedium, god: Some(GodKind::Deception), text: "敵人承受 +12% 傷害 （神格生效上限：1）", calc_mod: "敵人承受 +12% 傷害", unique_limit: true },
    SlateTalentDef { id: "leg_dbl_12_u1", tier: TalentTier::LegendaryMedium, god: Some(GodKind::War), text: "+12% 雙倍傷害機率 （神格生效上限：1）", calc_mod: "+12% 雙倍傷害機率", unique_limit: true },
    SlateTalentDef { id: "leg_pen_12_u1", tier: TalentTier::LegendaryMedium, god: Some(GodKind::Knowledge), text: "+12% 元素抗性穿透 （神格生效上限：1）", calc_mod: "+12% 元素抗性穿透", unique_limit: true },
    SlateTalentDef { id: "leg_cdmg_45_u1", tier: TalentTier::LegendaryMedium, god: Some(GodKind::Hunting), text: "+45% 暴擊傷害 （神格生效上限：1）", calc_mod: "+45% 暴擊傷害", unique_limit: true },
    SlateTalentDef { id: "leg_more_spd_10_u1", tier: TalentTier::LegendaryMedium, god: Some(GodKind::Hunting), text: "額外 +10% 攻擊與施法速度 （神格生效上限：1）", calc_mod: "額外 +10% 攻擊與施法速度", unique_limit: true },
    SlateTalentDef { id: "leg_focus_bless_u1", tier: TalentTier::LegendaryMedium, god: Some(GodKind::Knowledge), text: "+1 聚能祝福層數上限；每層聚能祝福額外 +4% 傷害 （神格生效上限：1）", calc_mod: "額外 +16% 傷害", unique_limit: true },
    SlateTalentDef { id: "leg_agility_bless_u1", tier: TalentTier::LegendaryMedium, god: Some(GodKind::Hunting), text: "+1 靈動祝福層數上限；每層靈動祝福 +6% 攻施速 （神格生效上限：1）", calc_mod: "+24% 攻擊與施法速度", unique_limit: true },
    SlateTalentDef { id: "leg_tenacity_bless_u1", tier: TalentTier::LegendaryMedium, god: Some(GodKind::Might), text: "每有 1 層堅韌祝福，+2% 生命自然回復速度；額外 +10% 物理與火焰傷害 （神格生效上限：1）", calc_mod: "額外 +10% 傷害", unique_limit: true },
    SlateTalentDef { id: "leg_block_rec_u1", tier: TalentTier::LegendaryMedium, god: Some(GodKind::War), text: "格擋時，10% 機率回復 15% 生命、護盾和魔力 （神格生效上限：1）", calc_mod: "", unique_limit: true },
    SlateTalentDef { id: "leg_skill_lv1_all", tier: TalentTier::LegendaryMedium, god: Some(GodKind::Knowledge), text: "+1 全部技能等級（估算約 額外 +10% 傷害）", calc_mod: "額外 +10% 傷害", unique_limit: false },
    SlateTalentDef { id: "leg_skill_lv2_elem_u1", tier: TalentTier::LegendaryMedium, god: Some(GodKind::Knowledge), text: "+2 元素技能等級（估算約 額外 +18% 傷害） （神格生效上限：1）", calc_mod: "額外 +18% 傷害", unique_limit: true },
    SlateTalentDef { id: "leg_skill_lv2_minion_u1", tier: TalentTier::LegendaryMedium, god: Some(GodKind::Machines), text: "+2 召喚技能等級（估算約 額外 +18% 傷害） （神格生效上限：1）", calc_mod: "額外 +18% 傷害", unique_limit: true },
    SlateTalentDef { id: "leg_flat_elem_u1", tier: TalentTier::LegendaryMedium, god: Some(GodKind::Might), text: "附加 35 - 75 點火焰傷害 （神格生效上限：1）", calc_mod: "附加 35 - 75 點火焰傷害", unique_limit: true },
    SlateTalentDef { id: "leg_erosion_taken_u1", tier: TalentTier::LegendaryMedium, god: Some(GodKind::Deception), text: "敵人處於凋零時，敵人承受 +14% 傷害 （神格生效上限：1）", calc_mod: "敵人承受 +14% 傷害", unique_limit: true },
    SlateTalentDef { id: "leg_crit_luck_u1", tier: TalentTier::LegendaryMedium, god: Some(GodKind::Hunting), text: "暴擊值幸運；+60% 暴擊值 （神格生效上限：1）", calc_mod: "+60% 暴擊值", unique_limit: true },

    // ==================== 核心天賦 (Core — 含新神六大吞噬天賦 + 六神核心天賦，不可複製) ====================
    SlateTalentDef { id: "core_new_dragon", tier: TalentTier::Core, god: Some(GodKind::Might), text: "【新神】龍息絕：新神正在吞噬巨力的恩澤 — 額外 +25% 傷害，附加 40 - 80 點火焰傷害 （神格生效上限：1）", calc_mod: "額外 +25% 傷害\n附加 40 - 80 點火焰傷害", unique_limit: true },
    SlateTalentDef { id: "core_new_stars", tier: TalentTier::Core, god: Some(GodKind::Hunting), text: "【新神】繁星墜：新神正在吞噬狩獵的恩澤 — 額外 +22% 傷害，額外 +12% 攻擊與施法速度 （神格生效上限：1）", calc_mod: "額外 +22% 傷害\n額外 +12% 攻擊與施法速度", unique_limit: true },
    SlateTalentDef { id: "core_new_dream", tier: TalentTier::Core, god: Some(GodKind::Knowledge), text: "【新神】長夢醒：新神正在吞噬知識的恩澤 — 額外 +26% 法術傷害，+15% 元素抗性穿透 （神格生效上限：1）", calc_mod: "額外 +26% 法術傷害\n+15% 元素抗性穿透", unique_limit: true },
    SlateTalentDef { id: "core_new_war", tier: TalentTier::Core, god: Some(GodKind::War), text: "【新神】征伐終：新神正在吞噬征戰的恩澤 — 額外 +24% 傷害，+15% 雙倍傷害機率 （神格生效上限：1）", calc_mod: "額外 +24% 傷害\n+15% 雙倍傷害機率", unique_limit: true },
    SlateTalentDef { id: "core_new_lie", tier: TalentTier::Core, god: Some(GodKind::Deception), text: "【新神】誑語破：新神正在吞噬欺詐的恩澤 — 敵人承受 +20% 傷害，額外 +15% 傷害 （神格生效上限：1）", calc_mod: "敵人承受 +20% 傷害\n額外 +15% 傷害", unique_limit: true },
    SlateTalentDef { id: "core_new_wall", tier: TalentTier::Core, god: Some(GodKind::Machines), text: "【新神】高城覆：新神正在吞噬機械的恩澤 — 額外 +28% 傷害，+30% 暴擊傷害 （神格生效上限：1）", calc_mod: "額外 +28% 傷害\n+30% 暴擊傷害", unique_limit: true },
    SlateTalentDef { id: "core_might_resolve", tier: TalentTier::Core, god: Some(GodKind::Might), text: "【巨力】勢大力沉：額外 +20% 攻擊傷害，+10% 雙倍傷害機率 （神格生效上限：1）", calc_mod: "額外 +20% 攻擊傷害\n+10% 雙倍傷害機率", unique_limit: true },
    SlateTalentDef { id: "core_hunt_gale", tier: TalentTier::Core, god: Some(GodKind::Hunting), text: "【狩獵】行色匆匆：額外 +18% 傷害，+20% 攻擊與施法速度 （神格生效上限：1）", calc_mod: "額外 +18% 傷害\n+20% 攻擊與施法速度", unique_limit: true },
    SlateTalentDef { id: "core_know_beacon", tier: TalentTier::Core, god: Some(GodKind::Knowledge), text: "【知識】燈塔：法術迸發上限 +2 （神格生效上限：1）", calc_mod: "法術迸發上限 +2", unique_limit: true },
    SlateTalentDef { id: "core_war_blood", tier: TalentTier::Core, god: Some(GodKind::War), text: "【征戰】以戰養戰：額外 +20% 傷害，+50% 暴擊傷害 （神格生效上限：1）", calc_mod: "額外 +20% 傷害\n+50% 暴擊傷害", unique_limit: true },
    SlateTalentDef { id: "core_decep_dirty", tier: TalentTier::Core, god: Some(GodKind::Deception), text: "【欺詐】卑劣手段：敵人承受 +18% 傷害 （神格生效上限：1）", calc_mod: "敵人承受 +18% 傷害", unique_limit: true },
    SlateTalentDef { id: "core_mach_overclock", tier: TalentTier::Core, god: Some(GodKind::Machines), text: "【機械】超頻運作：額外 +20% 傷害，+15% 攻擊與施法速度 （神格生效上限：1）", calc_mod: "額外 +20% 傷害\n+15% 攻擊與施法速度", unique_limit: true },

    // ==================== 冥王專屬：權柄 / 烙印天賦 (PlutoBrand) ====================
    SlateTalentDef { id: "pluto_exile_break", tier: TalentTier::PlutoBrand, god: None, text: "放逐：破擊 — 施加癱瘓且額外 +20% 攻擊傷害 （神格生效上限：1）", calc_mod: "額外 +20% 攻擊傷害", unique_limit: true },
    SlateTalentDef { id: "pluto_exile_slash", tier: TalentTier::PlutoBrand, god: None, text: "放逐：斬擊 — 核心斬擊額外 +22% 傷害 （神格生效上限：1）", calc_mod: "額外 +22% 傷害", unique_limit: true },
    SlateTalentDef { id: "pluto_exile_shadow", tier: TalentTier::PlutoBrand, god: None, text: "放逐：影襲 — 敵人承受 +16% 傷害 （神格生效上限：1）", calc_mod: "敵人承受 +16% 傷害", unique_limit: true },
    SlateTalentDef { id: "pluto_exile_burst", tier: TalentTier::PlutoBrand, god: None, text: "放逐：迸發 — 額外 +24% 法術傷害 （神格生效上限：1）", calc_mod: "額外 +24% 法術傷害", unique_limit: true },
    SlateTalentDef { id: "pluto_exile_omen", tier: TalentTier::PlutoBrand, god: None, text: "放逐：惡兆 — +15% 雙倍傷害機率 （神格生效上限：1）", calc_mod: "+15% 雙倍傷害機率", unique_limit: true },
    SlateTalentDef { id: "pluto_exile_swamp", tier: TalentTier::PlutoBrand, god: None, text: "放逐：迷沼 — 敵人承受 +18% 傷害 （神格生效上限：1）", calc_mod: "敵人承受 +18% 傷害", unique_limit: true },
    SlateTalentDef { id: "pluto_exile_proj", tier: TalentTier::PlutoBrand, god: None, text: "放逐：投射 — 額外 +20% 傷害，+10% 抗性穿透 （神格生效上限：1）", calc_mod: "額外 +20% 傷害\n+10% 元素抗性穿透", unique_limit: true },
    SlateTalentDef { id: "pluto_brand_more_15", tier: TalentTier::PlutoBrand, god: None, text: "【烙印】額外 +15% 傷害", calc_mod: "額外 +15% 傷害", unique_limit: false },
    SlateTalentDef { id: "pluto_brand_taken_10", tier: TalentTier::PlutoBrand, god: None, text: "【烙印】敵人承受 +10% 傷害", calc_mod: "敵人承受 +10% 傷害", unique_limit: false },
    SlateTalentDef { id: "pluto_brand_cdmg_40", tier: TalentTier::PlutoBrand, god: None, text: "【烙印】+40% 暴擊傷害", calc_mod: "+40% 暴擊傷害", unique_limit: false },
    SlateTalentDef { id: "pluto_brand_spd_15", tier: TalentTier::PlutoBrand, god: None, text: "【烙印】+15% 攻擊與施法速度", calc_mod: "+15% 攻擊與施法速度", unique_limit: false },
    SlateTalentDef { id: "pluto_brand_pen_10", tier: TalentTier::PlutoBrand, god: None, text: "【烙印】+10% 元素抗性穿透", calc_mod: "+10% 元素抗性穿透", unique_limit: false },
    SlateTalentDef { id: "pluto_brand_dbl_10", tier: TalentTier::PlutoBrand, god: None, text: "【烙印】+10% 雙倍傷害機率", calc_mod: "+10% 雙倍傷害機率", unique_limit: false },
];

/// 91TOB 真實石板背景貼圖 URL（由 IconCache 非同步下載並快取至本機）
pub fn slate_texture_url(kind: SlateKind, god: GodKind) -> &'static str {
    match kind {
        SlateKind::SixGodZ
        | SlateKind::SixGodL
        | SlateKind::SixGodT
        | SlateKind::SixGodSquare => match god {
            GodKind::Might => "https://www.91tob.com/divinity-slate-icons/six-gods-might-bg.webp",
            GodKind::Hunting => "https://www.91tob.com/divinity-slate-icons/six-gods-hunting-bg.webp",
            GodKind::Knowledge => "https://www.91tob.com/divinity-slate-icons/six-gods-knowledge-bg.webp",
            GodKind::War => "https://www.91tob.com/divinity-slate-icons/six-gods-war-bg.webp",
            GodKind::Deception => "https://www.91tob.com/divinity-slate-icons/six-gods-deception-bg.webp",
            GodKind::Machines => "https://www.91tob.com/divinity-slate-icons/six-gods-machines-bg.webp",
        },
        SlateKind::PlutoTrial | SlateKind::PlutoTaint | SlateKind::PlutoExile => {
            "https://www.91tob.com/divinity-slate-icons/hades-judgment-cell.webp"
        }
        SlateKind::PedigreeOfGods => {
            "https://cdn.tlidb.com/UIV2/Common/Icon/UI/Textures/TalentSlate/NoAtlas_112_160/UI_MI_TalantNG_Gold_ZZ1_0_Icon_112.webp"
        }
        SlateKind::PrairieFire => "https://www.91tob.com/divinity-slate-icons/UI_T_Nebula_09_BG.webp",
        _ => "https://www.91tob.com/divinity-slate-icons/UI_T_Nebula_08_BG_2%201.webp",
    }
}

/// 判斷詞條文字是否帶有「限1 / 神格生效上限：1」唯一生效標記
pub fn text_has_unique_limit(text: &str) -> bool {
    text.contains("神格生效上限：1")
        || text.contains("神格生效上限:1")
        || text.contains("神格生效上限： 1")
        || text.contains("神格生效上限: 1")
        || text.contains("限1")
        || text.contains("限 1")
        || text.contains("上限：1")
        || text.contains("上限:1")
}

/// 正規化「限1」去重鍵值（移除複製/審判標記與空白，確保同一條限1詞條全域只生效一次）
fn unique_dedup_key(talent_id: Option<&str>, display_text: &str) -> String {
    if let Some(id) = talent_id {
        if !id.is_empty() {
            return format!("id:{}", id);
        }
    }
    let stripped = display_text
        .split(" [")
        .next()
        .unwrap_or(display_text)
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>();
    format!("txt:{}", stripped)
}

pub fn find_talent(id: &str) -> Option<&'static SlateTalentDef> {
    FULL_SLATE_TALENTS
        .iter()
        .find(|t| t.id == id)
        .or_else(|| SLATE_TALENTS.iter().find(|t| t.id == id))
}

/// 依照石板類型、所選神系與槽位索引，回傳該槽位允許選擇的完整編年史天賦清單
pub fn allowed_talents_for_slot(
    kind: SlateKind,
    god: GodKind,
    _variant: u8,
    slot_idx: usize,
) -> (&'static str, Vec<&'static SlateTalentDef>) {
    let filter_tiers =
        |tiers: &[TalentTier], god_filter: Option<GodKind>| -> Vec<&'static SlateTalentDef> {
            FULL_SLATE_TALENTS
                .iter()
                .filter(|t| {
                    tiers.contains(&t.tier)
                        && match god_filter {
                            Some(g) => t.god == Some(g),
                            None => true,
                        }
                })
                .collect()
        };

    match kind {
        SlateKind::SixGodZ
        | SlateKind::SixGodL
        | SlateKind::SixGodT
        | SlateKind::SixGodSquare => (
            "固有屬性（本神系小型 / 中型 / 傳奇中型）",
            filter_tiers(
                &[TalentTier::Minor, TalentTier::Medium, TalentTier::LegendaryMedium],
                Some(god),
            ),
        ),
        SlateKind::PedigreeOfGods => match slot_idx {
            0 | 1 => (
                "固有屬性（全神系小型 / 中型 / 傳奇中型）",
                filter_tiers(
                    &[TalentTier::Minor, TalentTier::Medium, TalentTier::LegendaryMedium],
                    None,
                ),
            ),
            2 => (
                "固有屬性（中型 / 傳奇中型 / 核心天賦）",
                filter_tiers(
                    &[TalentTier::Medium, TalentTier::LegendaryMedium, TalentTier::Core],
                    None,
                ),
            ),
            _ => ("核心天賦（含新神吞噬天賦）", filter_tiers(&[TalentTier::Core], None)),
        },
        SlateKind::FallingStarlight => match slot_idx {
            0 | 1 => ("小型天賦（全神系）", filter_tiers(&[TalentTier::Minor], None)),
            2 => (
                "小型 / 中型 / 傳奇中型（全神系）",
                filter_tiers(
                    &[TalentTier::Minor, TalentTier::Medium, TalentTier::LegendaryMedium],
                    None,
                ),
            ),
            _ => (
                "中型 / 傳奇中型天賦（全神系）",
                filter_tiers(&[TalentTier::Medium, TalentTier::LegendaryMedium], None),
            ),
        },
        SlateKind::CornerOfDivinity => (
            "傳奇中型天賦（全神系 250 筆）",
            filter_tiers(&[TalentTier::LegendaryMedium], None),
        ),
        SlateKind::PlutoTrial | SlateKind::PlutoTaint => {
            if slot_idx < 2 {
                let mut opts: Vec<&'static SlateTalentDef> = Vec::new();
                opts.extend(FULL_SLATE_TALENTS.iter().filter(|t| t.id.starts_with("pluto_brand_")));
                opts.extend(FULL_SLATE_TALENTS.iter().filter(|t| t.id.starts_with("pluto_fixed_leg_")));
                opts.extend(FULL_SLATE_TALENTS.iter().filter(|t| t.id.starts_with("pluto_fixed_med_")));
                opts.extend(FULL_SLATE_TALENTS.iter().filter(|t| t.id.starts_with("pluto_fixed_min_")));
                ("固定天賦（至臻冥王置頂 + 冥王傳奇 / 中型 / 小型）", opts)
            } else {
                // 優先將至臻冥王天賦點（55 筆）與冥王固定天賦（61 筆）置頂，避免被六神 1100+ 筆擠出前 150 筆視窗
                let mut opts: Vec<&'static SlateTalentDef> = Vec::new();
                opts.extend(FULL_SLATE_TALENTS.iter().filter(|t| t.id.starts_with("pluto_brand_")));
                opts.extend(FULL_SLATE_TALENTS.iter().filter(|t| t.id.starts_with("pluto_fixed_leg_")));
                opts.extend(FULL_SLATE_TALENTS.iter().filter(|t| t.id.starts_with("pluto_fixed_med_")));
                opts.extend(FULL_SLATE_TALENTS.iter().filter(|t| t.id.starts_with("pluto_fixed_min_")));
                opts.extend(FULL_SLATE_TALENTS.iter().filter(|t| {
                    matches!(
                        t.tier,
                        TalentTier::Minor | TalentTier::Medium | TalentTier::LegendaryMedium
                    )
                }));
                ("烙印天賦點（至臻冥王置頂 + 冥王全詞 + 六神）", opts)
            }
        }
        SlateKind::PlutoExile => match slot_idx {
            0 => (
                "冥王的權柄（放逐流派機制 10 選 1）",
                FULL_SLATE_TALENTS
                    .iter()
                    .filter(|t| t.id.starts_with("pluto_exile_"))
                    .collect(),
            ),
            1 | 2 | 3 => {
                let mut opts: Vec<&'static SlateTalentDef> = Vec::new();
                opts.extend(FULL_SLATE_TALENTS.iter().filter(|t| t.id.starts_with("pluto_brand_")));
                opts.extend(FULL_SLATE_TALENTS.iter().filter(|t| t.id.starts_with("pluto_fixed_leg_")));
                opts.extend(FULL_SLATE_TALENTS.iter().filter(|t| t.id.starts_with("pluto_fixed_med_")));
                opts.extend(FULL_SLATE_TALENTS.iter().filter(|t| t.id.starts_with("pluto_fixed_min_")));
                ("固定天賦（至臻冥王置頂 + 冥王傳奇 / 中型 / 小型）", opts)
            }
            _ => {
                let mut opts: Vec<&'static SlateTalentDef> = Vec::new();
                opts.extend(FULL_SLATE_TALENTS.iter().filter(|t| t.id.starts_with("pluto_brand_")));
                opts.extend(FULL_SLATE_TALENTS.iter().filter(|t| t.id.starts_with("pluto_fixed_leg_")));
                opts.extend(FULL_SLATE_TALENTS.iter().filter(|t| t.id.starts_with("pluto_fixed_med_")));
                opts.extend(FULL_SLATE_TALENTS.iter().filter(|t| t.id.starts_with("pluto_fixed_min_")));
                opts.extend(FULL_SLATE_TALENTS.iter().filter(|t| {
                    matches!(
                        t.tier,
                        TalentTier::Minor | TalentTier::Medium | TalentTier::LegendaryMedium
                    )
                }));
                ("烙印天賦點（至臻冥王置頂 + 冥王全詞 + 六神）", opts)
            }
        },
        _ => ("", Vec::new()),
    }
}

/// 盤面上已置入的單塊神格石板
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlacedSlate {
    pub uid: u64,
    pub kind: SlateKind,
    pub god: GodKind,
    pub x: i32,
    pub y: i32,
    /// 旋轉次數 (0..=3，每次順時針 90°)
    #[serde(default)]
    pub rotation: u8,
    #[serde(default)]
    pub flip_h: bool,
    #[serde(default)]
    pub flip_v: bool,
    /// 冥王變體（審判/浸染：0=完整3格, 1=殘缺2格；放逐：0=左上, 1=右上, 2=右下, 3=左下）
    #[serde(default)]
    pub variant: u8,
    /// 相鄰複製方向（星星蛾火：上下左右；寰空神隙：左右/上下）
    #[serde(default)]
    pub copy_dir: CopyDirection,
    /// 各天賦槽所選的天賦 ID（None 表示空置）
    #[serde(default)]
    pub talent_ids: Vec<Option<String>>,
    /// 選填：自訂 / OCR 附加詞條（一行一條），相容賽季最新詞條
    #[serde(default)]
    pub custom_raw_text: String,
}

impl PlacedSlate {
    pub fn new(uid: u64, kind: SlateKind, x: i32, y: i32) -> Self {
        let count = kind.slot_count(0);
        Self {
            uid,
            kind,
            god: GodKind::War,
            x,
            y,
            rotation: 0,
            flip_h: false,
            flip_v: false,
            variant: 0,
            copy_dir: match kind {
                SlateKind::VoidRift => CopyDirection::Left,
                _ => CopyDirection::Up,
            },
            talent_ids: vec![None; count],
            custom_raw_text: String::new(),
        }
    }

    pub fn ensure_slot_len(&mut self) {
        let target = self.kind.slot_count(self.variant);
        self.talent_ids.resize(target, None);
    }

    /// 切換六神神系時重置該石板目前已選擇的詞條（因六神各有獨立詞庫）
    pub fn set_god_and_reset_talents(&mut self, next_god: GodKind) -> bool {
        if self.god == next_god {
            return false;
        }
        self.god = next_god;
        let count = self.kind.slot_count(self.variant);
        self.talent_ids = vec![None; count];
        true
    }

    /// 計算經過旋轉與翻轉後的正規化相對座標（min_x=0, min_y=0）
    pub fn local_cells(&self) -> Vec<(i32, i32)> {
        transform_cells(
            &self.kind.base_cells(self.variant),
            self.rotation,
            self.flip_h,
            self.flip_v,
        )
    }

    /// 計算目前在 6×6 棋盤上的實際佔用格座標
    pub fn world_cells(&self) -> Vec<(i32, i32)> {
        self.local_cells()
            .into_iter()
            .map(|(dx, dy)| (self.x + dx, self.y + dy))
            .collect()
    }

    /// 取得此石板已填入的冥王烙印天賦數量與上限 (filled, required)
    pub fn pluto_brand_progress(&self) -> (usize, usize) {
        match self.kind {
            SlateKind::PlutoTrial | SlateKind::PlutoTaint => {
                let req = if self.variant == 1 { 2 } else { 3 };
                let filled = self
                    .talent_ids
                    .iter()
                    .skip(2)
                    .take(req)
                    .filter(|s| s.is_some())
                    .count();
                (filled, req)
            }
            SlateKind::PlutoExile => {
                let filled = self
                    .talent_ids
                    .iter()
                    .skip(4)
                    .take(3)
                    .filter(|s| s.is_some())
                    .count();
                (filled, 3)
            }
            _ => (0, 0),
        }
    }
}

pub fn transform_cells(
    base: &[(i32, i32)],
    rotation: u8,
    flip_h: bool,
    flip_v: bool,
) -> Vec<(i32, i32)> {
    let mut pts: Vec<(i32, i32)> = base
        .iter()
        .map(|&(mut x, mut y)| {
            if flip_h {
                x = -x;
            }
            if flip_v {
                y = -y;
            }
            for _ in 0..(rotation % 4) {
                let nx = -y;
                let ny = x;
                x = nx;
                y = ny;
            }
            (x, y)
        })
        .collect();
    let min_x = pts.iter().map(|p| p.0).min().unwrap_or(0);
    let min_y = pts.iter().map(|p| p.1).min().unwrap_or(0);
    for p in &mut pts {
        p.0 -= min_x;
        p.1 -= min_y;
    }
    pts
}

/// 整個 6×6 神格石板盤面配置（直接嵌入 BuildContext 持久化與匯入/匯出）
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SlateBoard {
    #[serde(default)]
    pub slates: Vec<PlacedSlate>,
    #[serde(default = "default_next_uid")]
    pub next_uid: u64,
}

fn default_next_uid() -> u64 {
    1
}

impl SlateBoard {
    pub fn has_any_pluto(&self) -> bool {
        self.slates.iter().any(|s| s.kind.is_pluto())
    }

    pub fn count_kind(&self, kind: SlateKind) -> usize {
        self.slates.iter().filter(|s| s.kind == kind).count()
    }

    /// 檢查是否允許從石板庫再置入此種類石板（含冥王互斥與同名上限 1 規則）
    pub fn can_add_kind(&self, kind: SlateKind) -> Result<(), String> {
        if kind.is_pluto() && self.has_any_pluto() {
            return Err(format!("{} 可置入數量已達上限（冥王的神格限裝 1 塊）", kind.name_zh()));
        }
        if let Some(limit) = kind.max_count() {
            if self.count_kind(kind) >= limit {
                return Err(format!("{} 可置入數量已達上限（限 {} 塊）", kind.name_zh(), limit));
            }
        }
        Ok(())
    }

    /// 檢查一組世界座標是否合法且不與其他石板重疊
    pub fn can_place_cells(&self, cells: &[(i32, i32)], ignore_uid: Option<u64>) -> bool {
        let mut occupied = HashSet::new();
        for s in &self.slates {
            if Some(s.uid) == ignore_uid {
                continue;
            }
            for c in s.world_cells() {
                occupied.insert(c);
            }
        }
        cells
            .iter()
            .all(|&(x, y)| is_playable_cell(x, y) && !occupied.contains(&(x, y)))
    }

    /// 自動尋找盤面第一個合法空位並置入石板（若預設旋轉放不下，會嘗試旋轉方向）
    pub fn try_add_slate(&mut self, kind: SlateKind) -> Result<u64, String> {
        self.can_add_kind(kind)?;
        let rotations: &[u8] = if kind.can_rotate() { &[0, 1, 2, 3] } else { &[0] };
        let flips: &[bool] = if kind.can_flip_h() { &[false, true] } else { &[false] };

        for &flip_h in flips {
            for &rot in rotations {
                let local = transform_cells(&kind.base_cells(0), rot, flip_h, false);
                for y in 0..BOARD_SIZE as i32 {
                    for x in 0..BOARD_SIZE as i32 {
                        let world: Vec<(i32, i32)> =
                            local.iter().map(|&(dx, dy)| (x + dx, y + dy)).collect();
                        if self.can_place_cells(&world, None) {
                            let uid = self.next_uid.max(1);
                            self.next_uid = uid + 1;
                            let mut slate = PlacedSlate::new(uid, kind, x, y);
                            slate.rotation = rot;
                            slate.flip_h = flip_h;
                            self.slates.push(slate);
                            return Ok(uid);
                        }
                    }
                }
            }
        }
        Err(format!("棋盤空間不足，無法置入「{}」", kind.name_zh()))
    }

    pub fn get(&self, uid: u64) -> Option<&PlacedSlate> {
        self.slates.iter().find(|s| s.uid == uid)
    }

    pub fn get_mut(&mut self, uid: u64) -> Option<&mut PlacedSlate> {
        self.slates.iter_mut().find(|s| s.uid == uid)
    }

    pub fn remove(&mut self, uid: u64) -> bool {
        let before = self.slates.len();
        self.slates.retain(|s| s.uid != uid);
        self.slates.len() != before
    }

    pub fn slate_at_cell(&self, x: i32, y: i32) -> Option<u64> {
        for s in &self.slates {
            if s.world_cells().contains(&(x, y)) {
                return Some(s.uid);
            }
        }
        None
    }

    pub fn try_move(&mut self, uid: u64, dx: i32, dy: i32) -> bool {
        let Some(slate) = self.get(uid).cloned() else {
            return false;
        };
        let next_cells: Vec<(i32, i32)> = slate
            .local_cells()
            .into_iter()
            .map(|(lx, ly)| (slate.x + dx + lx, slate.y + dy + ly))
            .collect();
        if self.can_place_cells(&next_cells, Some(uid)) {
            if let Some(s) = self.get_mut(uid) {
                s.x += dx;
                s.y += dy;
            }
            true
        } else {
            false
        }
    }

    pub fn try_move_to(&mut self, uid: u64, nx: i32, ny: i32) -> bool {
        let Some(slate) = self.get(uid).cloned() else {
            return false;
        };
        let next_cells: Vec<(i32, i32)> = slate
            .local_cells()
            .into_iter()
            .map(|(lx, ly)| (nx + lx, ny + ly))
            .collect();
        if self.can_place_cells(&next_cells, Some(uid)) {
            if let Some(s) = self.get_mut(uid) {
                s.x = nx;
                s.y = ny;
            }
            true
        } else {
            false
        }
    }

    pub fn try_transform(
        &mut self,
        uid: u64,
        next_rot: u8,
        next_flip_h: bool,
        next_flip_v: bool,
        next_variant: u8,
    ) -> bool {
        let Some(slate) = self.get(uid).cloned() else {
            return false;
        };
        let local = transform_cells(
            &slate.kind.base_cells(next_variant),
            next_rot,
            next_flip_h,
            next_flip_v,
        );
        // Try current position first, then slight shifts up to ±2 so rotating near edges feels effortless!
        let shifts = [
            (0, 0),
            (-1, 0),
            (1, 0),
            (0, -1),
            (0, 1),
            (-1, -1),
            (1, -1),
            (-1, 1),
            (1, 1),
            (-2, 0),
            (2, 0),
            (0, -2),
            (0, 2),
        ];
        for (sx, sy) in shifts {
            let world: Vec<(i32, i32)> = local
                .iter()
                .map(|&(lx, ly)| (slate.x + sx + lx, slate.y + sy + ly))
                .collect();
            if self.can_place_cells(&world, Some(uid)) {
                if let Some(s) = self.get_mut(uid) {
                    s.x += sx;
                    s.y += sy;
                    s.rotation = next_rot % 4;
                    s.flip_h = next_flip_h;
                    s.flip_v = next_flip_v;
                    s.variant = next_variant;
                    s.ensure_slot_len();
                }
                return true;
            }
        }
        false
    }

    pub fn has_any_configured_affixes(&self) -> bool {
        self.slates.iter().any(|s| {
            s.talent_ids.iter().any(|t| t.is_some()) || !s.custom_raw_text.trim().is_empty()
        })
    }
}

/// 單條盤面結算詞條（用於右側總覽顯示與 DPS 計算）
#[derive(Debug, Clone)]
pub struct ResolvedSlateEntry {
    pub source_slate_uid: u64,
    pub source_label: String,
    pub talent_id: Option<String>,
    pub tier: TalentTier,
    pub display_text: String,
    pub calc_mod: String,
    pub scale_factor: f64,
    pub unique_limit: bool,
    pub active: bool,
    pub inactive_reason: Option<String>,
    /// 是否為相鄰複製或浸染投影而來的詞條
    pub is_copied: bool,
    /// 複製來源石板名稱（例如「六神方塊(征戰)」）
    pub copied_from_label: Option<String>,
}

/// 清理神格石板顯示文字以便在 calc_mod 為空時進行安全回退解析
fn clean_slate_display_for_parse(text: &str) -> String {
    let mut s = text.trim().to_string();
    // Strip leading [標籤] or 【標籤】
    loop {
        if let Some(rest) = s.strip_prefix('[') {
            if let Some(idx) = rest.find(']') {
                s = rest[idx + 1..].trim_start().to_string();
                continue;
            }
        }
        if let Some(rest) = s.strip_prefix('【') {
            if let Some(idx) = rest.find('】') {
                s = rest[idx + '】'.len_utf8()..].trim_start().to_string();
                continue;
            }
        }
        break;
    }
    // Strip trailing annotations like [審判 +40%], [自訂], （神格生效上限：1）, [獨裁]
    if let Some(idx) = s.find(" [") {
        s.truncate(idx);
    }
    for marker in [
        "（神格生效上限：1）",
        "(神格生效上限：1)",
        "（神格生效上限:1）",
        "[獨裁]",
    ] {
        s = s.replace(marker, "");
    }
    s.trim().to_string()
}

/// 判斷該句是否為動態/條件/規則元詞條，不應在回退解析中被當作靜態常數詞條
fn is_non_static_slate_clause(line: &str) -> bool {
    let l = line.trim();
    if l.is_empty() {
        return true;
    }
    if is_scaling_affix_line(l) {
        return true;
    }
    for kw in [
        "同樣作用於",
        "同样作用于",
        "審判效果啟動",
        "侵染效果啟動",
        "放逐效果啟動",
        "觸發 ",
        "獲得額外效果",
        "獲得額外基礎效果",
        "基礎效果轉換為",
    ] {
        if l.contains(kw) {
            return true;
        }
    }
    false
}

/// 解析單一 ResolvedSlateEntry（優先使用 calc_mod，若為空則安全回退解析 display_text；排除條件頁統一開關之詞條）
fn parse_slate_entry_affixes(entry: &ResolvedSlateEntry) -> Vec<ParsedAffix> {
    let mut lines_to_parse: Vec<String> = Vec::new();
    if !entry.calc_mod.trim().is_empty() {
        for line in entry.calc_mod.lines() {
            let trimmed = line.trim();
            if !trimmed.is_empty() {
                lines_to_parse.push(trimmed.to_string());
            }
        }
    } else {
        let cleaned = clean_slate_display_for_parse(&entry.display_text);
        if !is_non_static_slate_clause(&cleaned) {
            for sub in expand_affix_lines(&cleaned) {
                if !is_non_static_slate_clause(&sub) {
                    lines_to_parse.push(sub);
                }
            }
        }
    }

    let mut out = Vec::new();
    for line in lines_to_parse {
        if crate::effects::conditions::should_expose_as_condition(&line) {
            continue;
        }
        let mut parsed = parse_affix_line(&line, 0.96, 0.85);
        if (entry.scale_factor - 1.0).abs() > 1e-6 {
            for v in &mut parsed.values {
                *v = (*v * entry.scale_factor * 100.0).round() / 100.0;
            }
            parsed.raw_text = format!("{} (×{:.2})", parsed.raw_text, entry.scale_factor);
        }
        if parsed.bucket != DamageBucket::Unclassified
            && parsed.verification_status == VerificationStatus::Verified
        {
            out.push(parsed);
        }
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SlateEvalStatus {
    ParsedDirectDamage(String),
    HandledBySubsystem(String),
    BlockedByCondition,
    UnhandledMechanic,
}

impl ResolvedSlateEntry {
    /// 檢查此詞條是否可解析為有效 DPS 計算乘區，並回傳精簡摘要（供石板面板即時驗證）
    pub fn parsed_dps_summary(&self) -> Option<String> {
        let mut parts = Vec::new();
        for parsed in parse_slate_entry_affixes(self) {
            let val_str = if parsed.values.len() >= 2 {
                format!("{:.0}-{:.0}", parsed.values[0], parsed.values[1])
            } else if let Some(&v) = parsed.values.first() {
                if (v - v.round()).abs() < 1e-6 {
                    format!("{:+.0}", v)
                } else {
                    format!("{:+.2}", v)
                }
            } else {
                String::new()
            };
            parts.push(format!("{:?} {}", parsed.bucket, val_str).trim().to_string());
        }
        if parts.is_empty() {
            None
        } else {
            Some(parts.join(" · "))
        }
    }

    /// 誠實評估單條石板詞條是否真的參與了計算（區分直傷解析 / 專用子系統接手 / 條件開關 / 未實作純機制）
    pub fn eval_status(&self) -> SlateEvalStatus {
        if let Some(summary) = self.parsed_dps_summary() {
            return SlateEvalStatus::ParsedDirectDamage(summary);
        }
        let cleaned = clean_slate_display_for_parse(&self.display_text);
        let raw_check = if !self.calc_mod.trim().is_empty() {
            self.calc_mod.as_str()
        } else {
            cleaned.as_str()
        };
        if raw_check
            .lines()
            .any(crate::effects::conditions::should_expose_as_condition)
            || crate::effects::conditions::should_expose_as_condition(&cleaned)
        {
            return SlateEvalStatus::BlockedByCondition;
        }
        let disp = cleaned.as_str();
        if disp.contains("審判效果啟動")
            || disp.contains("侵染效果啟動")
            || disp.contains("放逐效果啟動")
        {
            return SlateEvalStatus::HandledBySubsystem("冥王神格規則".to_string());
        }
        if disp.contains("核心技能被") || disp.contains("輔助") {
            return SlateEvalStatus::HandledBySubsystem("賦予輔助技能".to_string());
        }
        if crate::effects::parse_scaling_rule(disp).is_some()
            || disp
                .lines()
                .any(|l| crate::effects::parse_scaling_rule(l).is_some())
        {
            return SlateEvalStatus::HandledBySubsystem("動態屬性縮放".to_string());
        }
        if !crate::effects::catalog::extract_status_effects_scaled(disp, "", 1.0).is_empty() {
            return SlateEvalStatus::HandledBySubsystem("異常/控制狀態防禦".to_string());
        }
        if disp.contains("祝福") {
            return SlateEvalStatus::HandledBySubsystem("三大祝福系統".to_string());
        }
        if disp.contains("戰意") {
            return SlateEvalStatus::HandledBySubsystem("戰意系統".to_string());
        }
        if disp.contains("激進") || disp.contains("迅捷") {
            return SlateEvalStatus::HandledBySubsystem("激進/迅捷增益".to_string());
        }
        if disp.contains("詛咒") || disp.contains("膽怯") || disp.contains("苦痛") || disp.contains("易傷") || disp.contains("熾熱") || disp.contains("蝕骨") || disp.contains("感電") || disp.contains("邪惡侵蝕") {
            return SlateEvalStatus::HandledBySubsystem("詛咒系統".to_string());
        }
        if disp.contains("法術迸發") || disp.contains("凝河") || disp.contains("穩紮穩打") || disp.contains("慾求無厭") {
            return SlateEvalStatus::HandledBySubsystem("法術迸發系統".to_string());
        }
        if disp.contains("加劇") || disp.contains("真實之焰") || disp.contains("冰結") || disp.contains("狂風") || disp.contains("盛氣凌人") || disp.contains("三聖") || disp.contains("三相") || disp.contains("悼言") || disp.contains("同樣作用於") {
            return SlateEvalStatus::HandledBySubsystem("跨屬性機制連動".to_string());
        }
        if disp.contains("收割") || disp.contains("召喚物") || disp.contains("哨衛") || disp.contains("魔靈") {
            return SlateEvalStatus::HandledBySubsystem("DoT/召喚子引擎".to_string());
        }
        if disp.contains("魔力自然恢復") || disp.contains("生命自然恢復") || disp.contains("技能消耗") || disp.contains("擊中時恢復") {
            return SlateEvalStatus::HandledBySubsystem("資源續航系統".to_string());
        }
        SlateEvalStatus::UnhandledMechanic
    }
}

/// 整個神格石板棋盤的即時結算結果
#[derive(Debug, Clone, Default)]
pub struct SlateBoardEval {
    pub active_entries: Vec<ResolvedSlateEntry>,
    pub inactive_entries: Vec<ResolvedSlateEntry>,
    /// 冥王：審判 連線增幅的格子與石板 UID（含至臻烙印加成後的各板精確增幅百分比，如 40.0 / 50.0）
    pub trial_line_cells: HashSet<(i32, i32)>,
    pub trial_boosted_uids: HashSet<u64>,
    pub trial_boost_pct_by_uid: HashMap<u64, f64>,
    /// 冥王：侵染 投影目標石板 UID 與各板精確投影比例（基礎 0.12，含至臻烙印加成）
    pub taint_projected_uids: HashSet<u64>,
    pub taint_ratio_by_uid: HashMap<u64, f64>,
    /// 冥王：放逐 相鄰與不相鄰石板統計 (adjacent_count, non_adjacent_count) 及是否達標激活
    pub exile_counts: (usize, usize),
    pub exile_activated: bool,
    /// 違規石板 UID -> 違規原因（超出 24 格八角棋盤禁用區、重疊、超過唯一上限等，一律不計入生效詞條）
    pub invalid_slate_reasons: HashMap<u64, String>,
    /// 盤面規則警告列表（供 UI 與 JSON 匯入提示）
    pub warnings: Vec<String>,
}

impl SlateBoardEval {
    /// 取得指定石板透過相鄰複製或投影獲得的所有詞條（先列已生效，再列未生效）
    pub fn copied_entries_for(&self, uid: u64) -> Vec<&ResolvedSlateEntry> {
        let mut out = Vec::new();
        for e in &self.active_entries {
            if e.source_slate_uid == uid && e.is_copied {
                out.push(e);
            }
        }
        for e in &self.inactive_entries {
            if e.source_slate_uid == uid && e.is_copied {
                out.push(e);
            }
        }
        out
    }

    /// 取得指定石板已生效的複製詞條數（用於棋盤角標）
    pub fn active_copied_count_for(&self, uid: u64) -> usize {
        self.active_entries
            .iter()
            .filter(|e| e.source_slate_uid == uid && e.is_copied)
            .count()
    }

    /// 將所有已生效詞條轉為 ParsedAffix 供 8 大乘區 DPS 計算引擎直接累加
    pub fn to_parsed_affixes(&self) -> Vec<(String, ParsedAffix)> {
        let mut out = Vec::new();
        for entry in &self.active_entries {
            for parsed in parse_slate_entry_affixes(entry) {
                out.push((entry.source_label.clone(), parsed));
            }
        }
        out
    }
}

/// 計算兩格之間正交直線上的所有中間格子（用於 冥王的神格：審判）
fn orthogonal_between(a: (i32, i32), b: (i32, i32)) -> Vec<(i32, i32)> {
    let mut cells = Vec::new();
    if a.0 == b.0 {
        let (lo, hi) = if a.1 < b.1 { (a.1, b.1) } else { (b.1, a.1) };
        for y in (lo + 1)..hi {
            cells.push((a.0, y));
        }
    } else if a.1 == b.1 {
        let (lo, hi) = if a.0 < b.0 { (a.0, b.0) } else { (b.0, a.0) };
        for x in (lo + 1)..hi {
            cells.push((x, a.1));
        }
    }
    cells
}

/// 完整結算 6×6 神格石板盤面：自身詞條 → 相鄰複製 → 冥王審判/浸染增幅 → 神格生效上限去重
pub fn evaluate_slate_board(board: &SlateBoard) -> SlateBoardEval {
    let mut eval = SlateBoardEval::default();
    if board.slates.is_empty() {
        return eval;
    }

    // 0. 嚴格校驗每塊石板的合法性（八角 24 格邊界、防座標重疊、冥王三板互斥限 1、唯一石板上限）
    let mut cell_owner: HashMap<(i32, i32), u64> = HashMap::new();
    let mut valid_slates: Vec<&PlacedSlate> = Vec::new();
    let mut pluto_count = 0usize;
    let mut kind_counts: HashMap<SlateKind, usize> = HashMap::new();

    for s in &board.slates {
        let cells = s.world_cells();
        let out_of_bounds = cells.iter().any(|&(x, y)| !is_playable_cell(x, y));
        let overlaps = cells.iter().any(|c| cell_owner.contains_key(c));
        let pluto_over = s.kind.is_pluto() && pluto_count >= 1;
        let cur_cnt = *kind_counts.get(&s.kind).unwrap_or(&0);
        let kind_over = s.kind.max_count().is_some_and(|max| cur_cnt >= max);

        let invalid_reason = if out_of_bounds {
            Some("超出 24 格八角棋盤有效範圍（角落禁用格不可放置）".to_string())
        } else if overlaps {
            Some("與其他石板座標重疊".to_string())
        } else if pluto_over {
            Some("冥王神格石板（審判／浸染／放逐）全盤互斥限 1 塊".to_string())
        } else if kind_over {
            Some(format!(
                "{} 超過全盤數量上限（限 {} 塊）",
                s.kind.name_zh(),
                s.kind.max_count().unwrap_or(1)
            ))
        } else {
            None
        };

        if let Some(reason) = invalid_reason {
            eval.warnings
                .push(format!("[神格石板 · {}] {}，已停用不計入 DPS", s.kind.name_zh(), reason));
            eval.invalid_slate_reasons.insert(s.uid, reason);
            continue;
        }

        if s.kind.is_pluto() {
            pluto_count += 1;
        }
        *kind_counts.entry(s.kind).or_insert(0) += 1;
        for c in cells {
            cell_owner.insert(c, s.uid);
        }
        valid_slates.push(s);
    }

    // Helper: get all orthogonally adjacent slate UIDs for a given slate
    let adjacent_uids = |slate: &PlacedSlate| -> Vec<u64> {
        let mut seen = Vec::new();
        for (x, y) in slate.world_cells() {
            for (dx, dy) in [(0, -1), (0, 1), (-1, 0), (1, 0)] {
                if let Some(&other_uid) = cell_owner.get(&(x + dx, y + dy)) {
                    if other_uid != slate.uid && !seen.contains(&other_uid) {
                        seen.push(other_uid);
                    }
                }
            }
        }
        seen
    };

    // Helper: get adjacent slate UIDs strictly in a given direction from a slate
    let directional_uids = |slate: &PlacedSlate, dir: CopyDirection| -> Vec<u64> {
        let (dx, dy) = dir.offset();
        let mut seen = Vec::new();
        for (x, y) in slate.world_cells() {
            if let Some(&other_uid) = cell_owner.get(&(x + dx, y + dy)) {
                if other_uid != slate.uid && !seen.contains(&other_uid) {
                    seen.push(other_uid);
                }
            }
        }
        seen
    };

    let adjacent_uids_8 = |slate: &PlacedSlate| -> HashSet<u64> {
        let mut seen = HashSet::new();
        for (x, y) in slate.world_cells() {
            for dy in -1..=1 {
                for dx in -1..=1 {
                    if dx == 0 && dy == 0 {
                        continue;
                    }
                    if let Some(&uid) = cell_owner.get(&(x + dx, y + dy)) {
                        if uid != slate.uid {
                            seen.insert(uid);
                        }
                    }
                }
            }
        }
        seen
    };

    let slate_by_uid: HashMap<u64, &PlacedSlate> = valid_slates.iter().map(|s| (s.uid, *s)).collect();
    let is_pluto_meta_brand = |id: &str| -> bool {
        matches!(
            id,
            "pluto_brand_sup_1197"
                | "pluto_brand_sup_1198"
                | "pluto_brand_sup_1199"
                | "pluto_brand_sup_1200"
                | "pluto_brand_sup_1201"
                | "pluto_brand_sup_1202"
                | "pluto_brand_sup_1203"
                | "pluto_brand_sup_1204"
                | "pluto_brand_sup_1226"
                | "pluto_brand_sup_1227"
                | "pluto_brand_sup_1228"
                | "pluto_brand_sup_1229"
                | "pluto_brand_sup_1230"
                | "pluto_brand_sup_1231"
                | "pluto_brand_sup_1232"
                | "pluto_brand_sup_1233"
                | "pluto_brand_sup_1234"
                | "pluto_brand_sup_1235"
                | "pluto_brand_sup_1236"
        )
    };

    // 1. Evaluate Pluto mechanics (審判 / 浸染 / 放逐) per TLIDB SS14 rules
    let mut pluto_taint_brands: Vec<&'static SlateTalentDef> = Vec::new();
    let mut pluto_dynamic_entries: Vec<ResolvedSlateEntry> = Vec::new();
    for &s in &valid_slates {
        let max_slots = s.kind.slot_count(s.variant);
        let brand_ids: HashSet<&str> = s
            .talent_ids
            .iter()
            .take(max_slots)
            .flatten()
            .map(|id| id.as_str())
            .collect();
        match s.kind {
            SlateKind::PlutoTrial => {
                let (filled, req) = s.pluto_brand_progress();
                let activated = filled >= req && req > 0;
                let nodes = s.world_cells();
                let mut connected_uids: HashSet<u64> = HashSet::new();
                for i in 0..nodes.len() {
                    for j in (i + 1)..nodes.len() {
                        for mid in orthogonal_between(nodes[i], nodes[j]) {
                            eval.trial_line_cells.insert(mid);
                            if activated {
                                if let Some(&target_uid) = cell_owner.get(&mid) {
                                    if target_uid != s.uid {
                                        connected_uids.insert(target_uid);
                                    }
                                }
                            }
                        }
                    }
                }
                if activated {
                    // 審判自身烙印槽位 (slot_idx >= 2) 受「-30% 自身的烙印天賦效果」影響 (×0.70)；
                    // 固定天賦槽位 (slot_idx < 2) 則維持 100% 原始係數，且多條同類詞綴可疊加。
                    let mut bonus_all = 0.0_f64;
                    let mut bonus_corner_star = 0.0_f64;
                    let mut bonus_six_god = 0.0_f64;
                    for (slot_idx, tid_opt) in s.talent_ids.iter().enumerate() {
                        let Some(tid) = tid_opt.as_deref() else {
                            continue;
                        };
                        let slot_mult = if slot_idx >= 2 { 0.70 } else { 1.0 };
                        match tid {
                            "pluto_brand_sup_1197" => bonus_all += 5.0 * slot_mult,
                            "pluto_brand_sup_1235" => bonus_corner_star += 10.0 * slot_mult,
                            "pluto_brand_sup_1236" => bonus_six_god += 10.0 * slot_mult,
                            _ => {}
                        }
                    }
                    for &target_uid in &connected_uids {
                        let mut boost_pct = 40.0_f64 + bonus_all; // TLIDB SS14 審判基底 +40%
                        if let Some(target) = slate_by_uid.get(&target_uid) {
                            if matches!(
                                target.kind,
                                SlateKind::CornerOfDivinity | SlateKind::FallingStarlight
                            ) {
                                boost_pct += bonus_corner_star;
                            }
                            if target.kind.is_six_god() {
                                boost_pct += bonus_six_god;
                            }
                        }
                        boost_pct = (boost_pct * 100.0).round() / 100.0;
                        eval.trial_boosted_uids.insert(target_uid);
                        eval.trial_boost_pct_by_uid.insert(target_uid, boost_pct);
                    }
                    let conn_cnt = connected_uids.len();
                    if conn_cnt > 0 {
                        if brand_ids.contains("pluto_brand_sup_1232") {
                            let val = 3 * conn_cnt;
                            pluto_dynamic_entries.push(ResolvedSlateEntry {
                                source_slate_uid: s.uid,
                                source_label: "冥王審判 · 至高烙印".to_string(),
                                talent_id: Some("pluto_dyn_1232".to_string()),
                                tier: TalentTier::PlutoBrand,
                                display_text: format!(
                                    "審判連線 {} 塊石板：額外 +{}% 傷害",
                                    conn_cnt, val
                                ),
                                calc_mod: format!("額外 +{}% 傷害", val),
                                scale_factor: 1.0,
                                unique_limit: false,
                                active: true,
                                inactive_reason: None,
                                is_copied: false,
                                copied_from_label: None,
                            });
                        }
                        if brand_ids.contains("pluto_brand_sup_1233") {
                            let val = 3 * conn_cnt;
                            pluto_dynamic_entries.push(ResolvedSlateEntry {
                                source_slate_uid: s.uid,
                                source_label: "冥王審判 · 至高烙印".to_string(),
                                talent_id: Some("pluto_dyn_1233".to_string()),
                                tier: TalentTier::PlutoBrand,
                                display_text: format!(
                                    "審判連線 {} 塊石板：+{}% 光環效果",
                                    conn_cnt, val
                                ),
                                calc_mod: format!("+{}% 光環效果", val),
                                scale_factor: 1.0,
                                unique_limit: false,
                                active: true,
                                inactive_reason: None,
                                is_copied: false,
                                copied_from_label: None,
                            });
                        }
                        if brand_ids.contains("pluto_brand_sup_1234") {
                            let val = 3 * conn_cnt;
                            pluto_dynamic_entries.push(ResolvedSlateEntry {
                                source_slate_uid: s.uid,
                                source_label: "冥王審判 · 至高烙印".to_string(),
                                talent_id: Some("pluto_dyn_1234".to_string()),
                                tier: TalentTier::PlutoBrand,
                                display_text: format!(
                                    "審判連線 {} 塊石板：+{}% 魔靈之源效果",
                                    conn_cnt, val
                                ),
                                calc_mod: format!("+{}% 魔靈之源效果", val),
                                scale_factor: 1.0,
                                unique_limit: false,
                                active: true,
                                inactive_reason: None,
                                is_copied: false,
                                copied_from_label: None,
                            });
                        }
                    }
                }
            }
            SlateKind::PlutoTaint => {
                let (filled, req) = s.pluto_brand_progress();
                if filled >= req && req > 0 {
                    for tid in s.talent_ids.iter().skip(2).flatten() {
                        if let Some(def) = find_talent(tid) {
                            if !is_pluto_meta_brand(def.id) {
                                pluto_taint_brands.push(def);
                            }
                        }
                    }
                    let has_1198 = brand_ids.contains("pluto_brand_sup_1198");
                    let has_1199 = brand_ids.contains("pluto_brand_sup_1199");
                    let has_1200 = brand_ids.contains("pluto_brand_sup_1200");
                    let has_1201 = brand_ids.contains("pluto_brand_sup_1201");
                    let has_1202 = brand_ids.contains("pluto_brand_sup_1202");
                    let has_1203 = brand_ids.contains("pluto_brand_sup_1203");
                    let has_1204 = brand_ids.contains("pluto_brand_sup_1204");
                    let has_empty_playable_cell = cell_owner.len() < 24;
                    let neighbors = if has_1204 {
                        adjacent_uids_8(s)
                    } else {
                        adjacent_uids(s).into_iter().collect()
                    };
                    for uid in neighbors {
                        let mut ratio = 0.12_f64; // TLIDB SS14 侵染基底 12% (-88%)
                        if has_1198 {
                            ratio += 0.12;
                        }
                        if has_1203 && has_empty_playable_cell {
                            ratio += 0.30;
                        }
                        if let Some(target) = slate_by_uid.get(&uid) {
                            if has_1199 && target.kind == SlateKind::PedigreeOfGods {
                                ratio += 1.00;
                            }
                            if has_1200 && target.kind == SlateKind::FallingStarlight {
                                ratio += 0.50;
                            }
                            if has_1201 && target.kind == SlateKind::CornerOfDivinity {
                                ratio += 0.30;
                            }
                            if has_1202 && target.kind.is_six_god() {
                                ratio += 0.30;
                            }
                        }
                        eval.taint_projected_uids.insert(uid);
                        eval.taint_ratio_by_uid.insert(uid, ratio);
                    }
                }
            }
            SlateKind::PlutoExile => {
                let adj = adjacent_uids(s).len();
                let total_others = valid_slates.len().saturating_sub(1);
                let non_adj = total_others.saturating_sub(adj);
                eval.exile_counts = (adj, non_adj);
                let (filled, req) = s.pluto_brand_progress();
                let activated = filled >= req && req > 0 && adj >= 4 && non_adj >= 4;
                eval.exile_activated = activated;
                if activated {
                    if brand_ids.contains("pluto_brand_sup_1226") {
                        let val = 3 * adj;
                        pluto_dynamic_entries.push(ResolvedSlateEntry {
                            source_slate_uid: s.uid,
                            source_label: "冥王放逐 · 至高烙印".to_string(),
                            talent_id: Some("pluto_dyn_1226".to_string()),
                            tier: TalentTier::PlutoBrand,
                            display_text: format!("放逐相鄰 {} 塊石板：+{}% 光環效果", adj, val),
                            calc_mod: format!("+{}% 光環效果", val),
                            scale_factor: 1.0,
                            unique_limit: false,
                            active: true,
                            inactive_reason: None,
                            is_copied: false,
                            copied_from_label: None,
                        });
                    }
                    if brand_ids.contains("pluto_brand_sup_1227") {
                        let val = 3 * adj;
                        pluto_dynamic_entries.push(ResolvedSlateEntry {
                            source_slate_uid: s.uid,
                            source_label: "冥王放逐 · 至高烙印".to_string(),
                            talent_id: Some("pluto_dyn_1227".to_string()),
                            tier: TalentTier::PlutoBrand,
                            display_text: format!(
                                "放逐相鄰 {} 塊石板：+{}% 魔力封印補償",
                                adj, val
                            ),
                            calc_mod: format!("+{}% 魔力封印補償", val),
                            scale_factor: 1.0,
                            unique_limit: false,
                            active: true,
                            inactive_reason: None,
                            is_copied: false,
                            copied_from_label: None,
                        });
                    }
                    if brand_ids.contains("pluto_brand_sup_1231") {
                        pluto_dynamic_entries.push(ResolvedSlateEntry {
                            source_slate_uid: s.uid,
                            source_label: "冥王放逐 · 至高烙印".to_string(),
                            talent_id: Some("pluto_dyn_1231".to_string()),
                            tier: TalentTier::PlutoBrand,
                            display_text: format!(
                                "放逐相鄰 {} 塊石板：+{}% 元素抗性上限",
                                adj, adj
                            ),
                            calc_mod: format!("+{}% 元素抗性上限", adj),
                            scale_factor: 1.0,
                            unique_limit: false,
                            active: true,
                            inactive_reason: None,
                            is_copied: false,
                            copied_from_label: None,
                        });
                    }
                    let compounded_pct = (1.03_f64.powi(non_adj as i32) - 1.0) * 100.0;
                    for (bid, stat_zh, dyn_id) in [
                        ("pluto_brand_sup_1228", "護甲值", "pluto_dyn_1228"),
                        ("pluto_brand_sup_1229", "閃避值", "pluto_dyn_1229"),
                        ("pluto_brand_sup_1230", "最大護盾", "pluto_dyn_1230"),
                    ] {
                        if brand_ids.contains(bid) {
                            pluto_dynamic_entries.push(ResolvedSlateEntry {
                                source_slate_uid: s.uid,
                                source_label: "冥王放逐 · 至高烙印".to_string(),
                                talent_id: Some(dyn_id.to_string()),
                                tier: TalentTier::PlutoBrand,
                                display_text: format!(
                                    "放逐不相鄰 {} 塊石板：額外 +{:.2}% {}（疊乘）",
                                    non_adj, compounded_pct, stat_zh
                                ),
                                calc_mod: format!("額外 +{:.2}% {}", compounded_pct, stat_zh),
                                scale_factor: 1.0,
                                unique_limit: false,
                                active: true,
                                inactive_reason: None,
                                is_copied: false,
                                copied_from_label: None,
                            });
                        }
                    }
                }
            }
            _ => {}
        }
    }

    // 2. Collect inherent talents per slate (before copy) — includes both catalog talents and custom lines
    #[derive(Clone)]
    struct InherentItem {
        talent_id: Option<String>,
        tier: TalentTier,
        text: String,
        calc_mod: String,
        unique_limit: bool,
    }

    let mut inherent_items: HashMap<u64, Vec<InherentItem>> = HashMap::new();
    let mut slate_labels: HashMap<u64, String> = HashMap::new();
    let mut raw_entries: Vec<ResolvedSlateEntry> = Vec::new();

    for &s in &valid_slates {
        let boost_pct = eval.trial_boost_pct_by_uid.get(&s.uid).copied();
        let scale = boost_pct.map(|p| 1.0 + p / 100.0).unwrap_or(1.0);
        let label = if s.kind.is_six_god() {
            format!("{}({})", s.kind.short_label_zh(), s.god.short_zh())
        } else {
            s.kind.name_zh().to_string()
        };
        slate_labels.insert(s.uid, label.clone());

        let max_slots = s.kind.slot_count(s.variant);
        if s.talent_ids.len() > max_slots {
            eval.warnings.push(format!(
                "[神格石板 · {}] 詞條槽位數超出上限（{}/{}），多餘詞條未計入",
                label,
                s.talent_ids.len(),
                max_slots
            ));
        }

        let mut list = Vec::new();
        for (slot_idx, tid_opt) in s.talent_ids.iter().take(max_slots).enumerate() {
            let Some(tid) = tid_opt.as_deref() else {
                continue;
            };
            if let Some(def) = find_talent(tid) {
                list.push(InherentItem {
                    talent_id: Some(def.id.to_string()),
                    tier: def.tier,
                    text: def.text.to_string(),
                    calc_mod: def.calc_mod.to_string(),
                    unique_limit: def.unique_limit,
                });

                // 冥王：審判 自身烙印天賦效果 -30%（slot_idx >= 2）；依官方 Effect_Increase 規則，核心天賦不受效果提升影響
                let is_trial_own_brand = s.kind == SlateKind::PlutoTrial && slot_idx >= 2;
                let effective_boost_pct = if def.tier == TalentTier::Core {
                    None
                } else {
                    boost_pct
                };
                let entry_scale = if is_trial_own_brand {
                    0.70
                } else if let Some(p) = effective_boost_pct {
                    1.0 + p / 100.0
                } else {
                    1.0
                };

                // 冥王：放逐 權柄（slot_idx == 0）須同時滿足烙印填滿 + 相鄰 >= 4 + 不相鄰 >= 4
                let (entry_active, entry_inactive_reason) =
                    if s.kind == SlateKind::PlutoExile && slot_idx == 0 && !eval.exile_activated {
                        let (filled, req) = s.pluto_brand_progress();
                        (
                            false,
                            Some(format!(
                                "冥王放逐未激活（需烙印 {}/{}、相鄰 {}/4、不相鄰 {}/4）",
                                filled, req, eval.exile_counts.0, eval.exile_counts.1
                            )),
                        )
                    } else {
                        (true, None)
                    };

                let disp = if let Some(p) = effective_boost_pct {
                    let pct_str = if (p - p.round()).abs() < 1e-4 {
                        format!("{:.0}%", p)
                    } else {
                        format!("{:.1}%", p)
                    };
                    // 若為技能等級詞條，直接於右側明細標示放大後四捨五入實得等級，避免看起來仍是 +1
                    let preview_tag = if def.text.contains("技能等級") || def.calc_mod.contains("技能等級") {
                        let parsed = parse_affix_line(
                            if !def.calc_mod.trim().is_empty() {
                                def.calc_mod.lines().next().unwrap_or(def.text)
                            } else {
                                def.text
                            },
                            0.96,
                            0.85,
                        );
                        if let Some(&v0) = parsed.values.first() {
                            let eff_lv = (v0 * entry_scale).round() as i32;
                            format!(" → 實得 {:+}", eff_lv)
                        } else {
                            String::new()
                        }
                    } else {
                        String::new()
                    };
                    format!("{} [審判 +{}{}]", def.text, pct_str, preview_tag)
                } else if is_trial_own_brand {
                    format!("{} [審判自身烙印 -30%]", def.text)
                } else {
                    def.text.to_string()
                };
                raw_entries.push(ResolvedSlateEntry {
                    source_slate_uid: s.uid,
                    source_label: label.clone(),
                    talent_id: Some(def.id.to_string()),
                    tier: def.tier,
                    display_text: disp,
                    calc_mod: def.calc_mod.to_string(),
                    scale_factor: entry_scale,
                    unique_limit: def.unique_limit,
                    active: entry_active,
                    inactive_reason: entry_inactive_reason,
                    is_copied: false,
                    copied_from_label: None,
                });
            }
        }

        // Optional custom/OCR lines (also eligible for MothFire/PrairieFire copy!)
        for line in s.custom_raw_text.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let ulim = text_has_unique_limit(trimmed);
            list.push(InherentItem {
                talent_id: None,
                tier: TalentTier::Medium,
                text: trimmed.to_string(),
                calc_mod: trimmed.to_string(),
                unique_limit: ulim,
            });
            raw_entries.push(ResolvedSlateEntry {
                source_slate_uid: s.uid,
                source_label: label.clone(),
                talent_id: None,
                tier: TalentTier::Medium,
                display_text: if let Some(p) = boost_pct {
                    format!("{} [自訂·審判 +{:.0}%]", trimmed, p)
                } else {
                    format!("{} [自訂]", trimmed)
                },
                calc_mod: trimmed.to_string(),
                scale_factor: scale,
                unique_limit: ulim,
                active: true,
                inactive_reason: None,
                is_copied: false,
                copied_from_label: None,
            });
        }
        inherent_items.insert(s.uid, list);
    }

    // 3. Adjacency-copying slates: 星星蛾火 / 蛾火燎原之刻 / 寰空神隙 / 眾星歸所
    // 依火炬編年史 Effect_Increase 規則：「對核心天賦和被複製的天賦不生效」，複製詞條恆為 scale_factor = 1.0
    for &s in &valid_slates {
        let scale = 1.0_f64;
        let trial_suffix = "";
        match s.kind {
            SlateKind::MothFire => {
                // 複製指定方向相鄰石板的「最後一條非核心天賦」
                for target_uid in directional_uids(s, s.copy_dir) {
                    let from_lbl = slate_labels
                        .get(&target_uid)
                        .cloned()
                        .unwrap_or_else(|| "相鄰石板".to_string());
                    if let Some(items) = inherent_items.get(&target_uid) {
                        if let Some(last_non_core) =
                            items.iter().rev().find(|d| d.tier != TalentTier::Core)
                        {
                            raw_entries.push(ResolvedSlateEntry {
                                source_slate_uid: s.uid,
                                source_label: format!(
                                    "星星蛾火(複製{}·{})",
                                    s.copy_dir.label_zh(),
                                    from_lbl
                                ),
                                talent_id: last_non_core.talent_id.clone(),
                                tier: last_non_core.tier,
                                display_text: format!(
                                    "{} [星星蛾火複製{}]",
                                    last_non_core.text, trial_suffix
                                ),
                                calc_mod: last_non_core.calc_mod.clone(),
                                scale_factor: scale,
                                unique_limit: last_non_core.unique_limit,
                                active: true,
                                inactive_reason: None,
                                is_copied: true,
                                copied_from_label: Some(from_lbl),
                            });
                        }
                    }
                }
            }
            SlateKind::PrairieFire => {
                // 複製所有相鄰石板的「最後一條非核心天賦」
                for target_uid in adjacent_uids(s) {
                    let from_lbl = slate_labels
                        .get(&target_uid)
                        .cloned()
                        .unwrap_or_else(|| "相鄰石板".to_string());
                    if let Some(items) = inherent_items.get(&target_uid) {
                        if let Some(last_non_core) =
                            items.iter().rev().find(|d| d.tier != TalentTier::Core)
                        {
                            raw_entries.push(ResolvedSlateEntry {
                                source_slate_uid: s.uid,
                                source_label: format!("蛾火燎原之刻(複製{})", from_lbl),
                                talent_id: last_non_core.talent_id.clone(),
                                tier: last_non_core.tier,
                                display_text: format!(
                                    "{} [蛾火燎原複製{}]",
                                    last_non_core.text, trial_suffix
                                ),
                                calc_mod: last_non_core.calc_mod.clone(),
                                scale_factor: scale,
                                unique_limit: last_non_core.unique_limit,
                                active: true,
                                inactive_reason: None,
                                is_copied: true,
                                copied_from_label: Some(from_lbl),
                            });
                        }
                    }
                }
            }
            SlateKind::VoidRift => {
                // 複製指定側相鄰石板的「中型或傳奇中型天賦」
                for target_uid in directional_uids(s, s.copy_dir) {
                    let from_lbl = slate_labels
                        .get(&target_uid)
                        .cloned()
                        .unwrap_or_else(|| "相鄰石板".to_string());
                    if let Some(items) = inherent_items.get(&target_uid) {
                        for item in items {
                            if matches!(
                                item.tier,
                                TalentTier::Medium | TalentTier::LegendaryMedium
                            ) {
                                raw_entries.push(ResolvedSlateEntry {
                                    source_slate_uid: s.uid,
                                    source_label: format!(
                                        "寰空神隙({}·{})",
                                        s.copy_dir.label_zh(),
                                        from_lbl
                                    ),
                                    talent_id: item.talent_id.clone(),
                                    tier: item.tier,
                                    display_text: format!(
                                        "{} [寰空神隙複製{}]",
                                        item.text, trial_suffix
                                    ),
                                    calc_mod: item.calc_mod.clone(),
                                    scale_factor: scale,
                                    unique_limit: item.unique_limit,
                                    active: true,
                                    inactive_reason: None,
                                    is_copied: true,
                                    copied_from_label: Some(from_lbl.clone()),
                                });
                            }
                        }
                    }
                }
            }
            SlateKind::WhereStarsGather => {
                // 複製全部正交相鄰石板的「普通中型天賦」（不可複製傳奇中型與核心天賦）
                for target_uid in adjacent_uids(s) {
                    let from_lbl = slate_labels
                        .get(&target_uid)
                        .cloned()
                        .unwrap_or_else(|| "相鄰石板".to_string());
                    if let Some(items) = inherent_items.get(&target_uid) {
                        for item in items {
                            if item.tier == TalentTier::Medium {
                                raw_entries.push(ResolvedSlateEntry {
                                    source_slate_uid: s.uid,
                                    source_label: format!("眾星歸所(複製{})", from_lbl),
                                    talent_id: item.talent_id.clone(),
                                    tier: item.tier,
                                    display_text: format!(
                                        "{} [眾星歸所複製{}]",
                                        item.text, trial_suffix
                                    ),
                                    calc_mod: item.calc_mod.clone(),
                                    scale_factor: scale,
                                    unique_limit: item.unique_limit,
                                    active: true,
                                    inactive_reason: None,
                                    is_copied: true,
                                    copied_from_label: Some(from_lbl.clone()),
                                });
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }

    // 4. Pluto Taint dynamic projection (12% base + Supreme Brands) onto each neighbor slate
    if !pluto_taint_brands.is_empty() && !eval.taint_projected_uids.is_empty() {
        for &target_uid in &eval.taint_projected_uids {
            let ratio = eval
                .taint_ratio_by_uid
                .get(&target_uid)
                .copied()
                .unwrap_or(0.12);
            let pct_lbl = (ratio * 100.0).round() as i32;
            for &brand in &pluto_taint_brands {
                raw_entries.push(ResolvedSlateEntry {
                    source_slate_uid: target_uid,
                    source_label: format!("冥王浸染投影({}%)", pct_lbl),
                    talent_id: Some(format!("taint_{}_{}", target_uid, brand.id)),
                    tier: TalentTier::PlutoBrand,
                    display_text: format!("{} [浸染 {}% 投影]", brand.text, pct_lbl),
                    calc_mod: brand.calc_mod.to_string(),
                    scale_factor: ratio,
                    unique_limit: false,
                    active: true,
                    inactive_reason: None,
                    is_copied: true,
                    copied_from_label: Some("冥王的神格：浸染".to_string()),
                });
            }
        }
    }

    // 4b. Append dynamic Pluto Supreme Brand entries (Trial per-connected / Exile per-adj & non-adj)
    raw_entries.extend(pluto_dynamic_entries);

    // 5. Deduplicate unique-limit affixes (`神格生效上限：1` / `限1`) -> ONLY active ONCE!
    let mut seen_unique: HashSet<String> = HashSet::new();
    for mut entry in raw_entries {
        if !entry.active {
            eval.inactive_entries.push(entry);
            continue;
        }
        let is_unique = entry.unique_limit || text_has_unique_limit(&entry.display_text);
        if is_unique {
            entry.unique_limit = true;
            let key = unique_dedup_key(entry.talent_id.as_deref(), &entry.display_text);
            if !seen_unique.insert(key) {
                entry.active = false;
                entry.inactive_reason =
                    Some("超過「限1 / 神格生效上限：1」限制（僅生效一次）".to_string());
                eval.inactive_entries.push(entry);
                continue;
            }
        }
        eval.active_entries.push(entry);
    }

    eval
}
