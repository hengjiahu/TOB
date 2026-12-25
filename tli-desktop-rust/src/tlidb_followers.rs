//! SS14 賽季「塔羅斯的困獸」追隨者靜態資料目錄、資料模型與主語過濾器。
//!
//! 規則對齊使用者確認之實機規格：
//! - 追隨者 5 階品質與顏色：
//!   - 普通 (`Normal`): 白 — 0 個可安裝槽位
//!   - 魔法 (`Magic`): 藍 — 1 個可安裝槽位
//!   - 稀有 (`Rare`): 紫 — 2 個可安裝槽位
//!   - 卓越 (`Exalted`): 橙 — 2 個可安裝槽位
//!   - 至臻 (`Supreme`): 紅 — 2 個可安裝槽位 + 專屬稱號詞綴
//! - 每個追隨者另擁有 **1 個固有專屬技能**（不可替換）
//!
//! 計算防呆原則：所有詞條進入玩家計算管線前，必須經過 [`classify_follower_affix`] 主語過濾
//! 與 [`classify_follower_category`] 5 類分組（A 常駐 / B 條件覆蓋 / C 疊層滑桿 / D 機制質變 / E 僅自身阻擋）。

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// 追隨者四大基礎原型
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FollowerArchetype {
    LoneWolf,
    Mammoth,
    WitchRat,
    LionQueen,
}

impl FollowerArchetype {
    pub fn all() -> &'static [FollowerArchetype] {
        &[
            FollowerArchetype::LoneWolf,
            FollowerArchetype::Mammoth,
            FollowerArchetype::WitchRat,
            FollowerArchetype::LionQueen,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::LoneWolf => "獨狼",
            Self::Mammoth => "猛獁象",
            Self::WitchRat => "巫鼠",
            Self::LionQueen => "獅后",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::LoneWolf => "獨狼",
            Self::Mammoth => "猛獁",
            Self::WitchRat => "巫鼠",
            Self::LionQueen => "獅后",
        }
    }

    /// 該原型預設的固有專屬技能名稱（用於基礎引薦信）
    pub fn default_exclusive_skill(self) -> &'static str {
        match self {
            Self::LoneWolf => "塔羅斯：狂猛戰吼",
            Self::Mammoth => "塔羅斯：暴怒戰吼",
            Self::WitchRat => "塔羅斯：黑洞",
            Self::LionQueen => "塔羅斯：裂相電矢",
        }
    }

    /// 該原型對應的 TLIDB 官方頭像圖示檔名（內嵌於 `assets/followers/icons/`）
    pub fn icon_file(self) -> &'static str {
        match self {
            Self::LoneWolf => "UI_mercenary_headicon_langnv_Icon1_112.webp",
            Self::Mammoth => "UI_mercenary_headicon_mengmaxiang_Icon1_112.webp",
            Self::WitchRat => "UI_mercenary_headicon_shunan_Icon1_112.webp",
            Self::LionQueen => "UI_mercenary_headicon_cishi_Icon1_112.webp",
        }
    }
}

/// 追隨者 5 階稀有度（白/藍/紫/橙/紅，決定可安裝主動技能槽位數與技能階級）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum FollowerRarity {
    #[default]
    Normal,
    Magic,
    Rare,
    /// 第四階：卓越（橙色；保留 `Legendary` serde 別名以相容早期存檔）
    #[serde(alias = "Legendary")]
    Exalted,
    Supreme,
}

impl FollowerRarity {
    pub fn base_selectable() -> &'static [FollowerRarity] {
        &[
            FollowerRarity::Normal,
            FollowerRarity::Magic,
            FollowerRarity::Rare,
            FollowerRarity::Exalted,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Normal => "普通",
            Self::Magic => "魔法",
            Self::Rare => "稀有",
            Self::Exalted => "卓越",
            Self::Supreme => "至臻",
        }
    }

    /// 可額外安裝的塔羅斯主動技能槽位上限（不含 1 個固有專屬技能）。
    ///
    /// - 普通：0 格
    /// - 魔法：1 格
    /// - 稀有 / 卓越 / 至臻：2 格
    pub fn max_installable_slots(self) -> usize {
        match self {
            Self::Normal => 0,
            Self::Magic => 1,
            Self::Rare | Self::Exalted | Self::Supreme => 2,
        }
    }

    /// 對應的塔羅斯技能階級（Ⅰ / Ⅱ / Ⅲ）
    pub fn skill_tier(self) -> u8 {
        match self {
            Self::Normal | Self::Magic => 1,
            Self::Rare => 2,
            Self::Exalted | Self::Supreme => 3,
        }
    }

    pub fn skill_tier_roman(self) -> &'static str {
        match self.skill_tier() {
            1 => "Ⅰ",
            2 => "Ⅱ",
            _ => "Ⅲ",
        }
    }
}

/// 單條追隨者詞條的主語判定結果
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AffixScope {
    /// 明確作用於玩家、友軍或敵人承傷（允許放行至計算管線）
    PlayerOrAlly,
    /// 僅作用於追隨者自身、該技能或無法確認作用於玩家（阻擋，僅卡片顯示）
    FollowerOnly,
}

/// 右側「生效開關與條件」的 5 類分組
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AffixCategory {
    /// A. 常駐光環／直接連動（預設 ON）
    PermanentAura,
    /// B. 條件覆蓋類（Buff / 敵人 Debuff）
    ConditionalBuff,
    /// C. 可疊層／數量滑桿類
    Stackable,
    /// D. 機制質變／輔助授予類
    MechanicGrant,
    /// E. 僅追隨者自身（阻擋，不可勾選）
    FollowerOnly,
}

impl AffixCategory {
    pub fn label(self) -> &'static str {
        match self {
            Self::PermanentAura => "A. 常駐光環／直接連動",
            Self::ConditionalBuff => "B. 條件覆蓋（Buff / 敵人 Debuff）",
            Self::Stackable => "C. 可疊層／數量滑桿",
            Self::MechanicGrant => "D. 機制質變／輔助授予",
            Self::FollowerOnly => "E. 僅追隨者自身（已阻擋）",
        }
    }
}

/// 單條疊層滑桿設定：(預設層數, 上限層數, 單位標籤)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StackSliderSpec {
    pub default_val: u32,
    pub max_val: u32,
    pub unit: &'static str,
}

/// 分類結果：組別、預設是否勾選、選用疊層滑桿規格
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AffixClassification {
    pub category: AffixCategory,
    pub default_on: bool,
    pub stack_spec: Option<StackSliderSpec>,
}

/// 判斷單條詞條是否允許進入玩家計算管線（主語隔離核心）。
pub fn classify_follower_affix(line: &str) -> AffixScope {
    let s = line.trim();
    if s.is_empty() {
        return AffixScope::FollowerOnly;
    }

    let mentions_player_or_ally = s.contains("玩家")
        || s.contains("友軍")
        || s.contains("友军")
        || s.contains("你和友軍")
        || s.contains("你和友军")
        || s.contains("你施加");

    let mentions_enemy_taken = s.contains("受到的傷害")
        || s.contains("受到的伤害")
        || s.contains("受到的物理傷害")
        || s.contains("受到的物理伤害")
        || s.contains("受到的持續傷害")
        || s.contains("受到的非腐蝕傷害")
        || s.contains("受到的非腐蚀伤害")
        || s.contains("施加狼爪印記")
        || s.contains("施加癱瘓")
        || s.contains("施加軟弱")
        || s.contains("施加虛弱")
        || s.contains("施加致盲")
        || s.contains("施加減速")
        || s.contains("施加閃電滲透")
        || s.contains("施加冰冷滲透")
        || s.contains("元素抗性")
        || s.contains("護甲")
        || s.contains("护甲")
        || s.contains("受到堡壘外敵人的傷害");

    let mentions_mechanic = s.contains("淘汰生命")
        || s.contains("被 20 級")
        || s.contains("被20級")
        || s.contains("秘法陣")
        || s.contains("秘源擴散")
        || s.contains("投射物增效")
        || s.contains("極寒彈道");

    if mentions_player_or_ally || mentions_enemy_taken || mentions_mechanic {
        return AffixScope::PlayerOrAlly;
    }

    AffixScope::FollowerOnly
}

/// 將單條追隨者詞條分入 5 類 UI 開關群組。
pub fn classify_follower_category(line: &str) -> AffixClassification {
    if classify_follower_affix(line) == AffixScope::FollowerOnly {
        return AffixClassification {
            category: AffixCategory::FollowerOnly,
            default_on: false,
            stack_spec: None,
        };
    }

    let s = line.trim();

    // C. 可疊層／數量滑桿類
    if s.contains("每有一種異常") || s.contains("異常催化") {
        return AffixClassification {
            category: AffixCategory::Stackable,
            default_on: false,
            stack_spec: Some(StackSliderSpec {
                default_val: 2,
                max_val: 6,
                unit: "種異常",
            }),
        };
    }
    if s.contains("凋零獲得額外效果") || s.contains("非腐蝕傷害（疊乘）") {
        return AffixClassification {
            category: AffixCategory::Stackable,
            default_on: false,
            stack_spec: Some(StackSliderSpec {
                default_val: 10,
                max_val: 30,
                unit: "層凋零",
            }),
        };
    }
    if s.contains("臨時生命") && s.contains("上限 8 層") {
        return AffixClassification {
            category: AffixCategory::Stackable,
            default_on: false,
            stack_spec: Some(StackSliderSpec {
                default_val: 4,
                max_val: 8,
                unit: "層",
            }),
        };
    }
    if s.contains("每層+10% 技能範圍") || (s.contains("每層") && s.contains("上限 5 層")) {
        return AffixClassification {
            category: AffixCategory::Stackable,
            default_on: false,
            stack_spec: Some(StackSliderSpec {
                default_val: 3,
                max_val: 5,
                unit: "層",
            }),
        };
    }
    if s.contains("收割時間") && (s.contains("上限 10 層") || s.contains("上限10")) {
        return AffixClassification {
            category: AffixCategory::Stackable,
            default_on: false,
            stack_spec: Some(StackSliderSpec {
                default_val: 5,
                max_val: 10,
                unit: "層收割",
            }),
        };
    }
    if s.contains("受到的法術傷害（疊乘）") && s.contains("上限 2 層") {
        return AffixClassification {
            category: AffixCategory::Stackable,
            default_on: false,
            stack_spec: Some(StackSliderSpec {
                default_val: 2,
                max_val: 2,
                unit: "層",
            }),
        };
    }
    if s.contains("額外 +10% 受到的傷害") && s.contains("最多疊加 5 層") {
        return AffixClassification {
            category: AffixCategory::Stackable,
            default_on: false,
            stack_spec: Some(StackSliderSpec {
                default_val: 2,
                max_val: 5,
                unit: "層",
            }),
        };
    }
    if s.contains("額外 +6% 攻擊傷害和攻擊造成的異常傷害") {
        return AffixClassification {
            category: AffixCategory::Stackable,
            default_on: false,
            stack_spec: Some(StackSliderSpec {
                default_val: 2,
                max_val: 6,
                unit: "層戰吼",
            }),
        };
    }
    if s.contains("額外 +7% 斬擊傷害（疊乘）") {
        return AffixClassification {
            category: AffixCategory::Stackable,
            default_on: false,
            stack_spec: Some(StackSliderSpec {
                default_val: 4,
                max_val: 8,
                unit: "層斬擊",
            }),
        };
    }
    if s.contains("額外 0.9% 幻影傷害（疊乘）") {
        return AffixClassification {
            category: AffixCategory::Stackable,
            default_on: false,
            stack_spec: Some(StackSliderSpec {
                default_val: 20,
                max_val: 60,
                unit: "層幻影",
            }),
        };
    }
    if s.contains("法術迸發施放的技能額外 +15% 傷害") {
        return AffixClassification {
            category: AffixCategory::Stackable,
            default_on: false,
            stack_spec: Some(StackSliderSpec {
                default_val: 2,
                max_val: 5,
                unit: "個哨衛",
            }),
        };
    }

    // D. 機制質變／輔助授予類
    if s.contains("破格")
        || s.contains("被 20 級")
        || s.contains("被20級")
        || s.contains("淘汰生命")
        || s.contains("致命一擊")
        || s.contains("堡壘外敵人的傷害")
    {
        return AffixClassification {
            category: AffixCategory::MechanicGrant,
            default_on: false,
            stack_spec: None,
        };
    }

    // A. 常駐光環／直接連動
    if s.contains("擁有法術激進")
        || s.contains("法術激進效果")
        || s.contains("戰吼技能的效果")
        || s.contains("元素護盾")
        || s.contains("協同祝福")
        || s.contains("每擁有 1 層任意祝福")
        || s.contains("控制類狀態效果")
    {
        return AffixClassification {
            category: AffixCategory::PermanentAura,
            default_on: true,
            stack_spec: None,
        };
    }

    // B. 條件覆蓋類（預設：低機率或長冷卻關閉，其餘常駐 Buff 可快速開關）
    let default_on = !s.contains("每隔") && !s.contains("20% 機率") && !s.contains("暴擊時");
    AffixClassification {
        category: AffixCategory::ConditionalBuff,
        default_on,
        stack_spec: None,
    }
}

/// 引薦信靜態目錄條目
#[derive(Debug, Clone, Copy)]
pub struct FollowerLetterEntry {
    pub id: &'static str,
    pub display_name: &'static str,
    pub character_name: &'static str,
    pub archetype: FollowerArchetype,
    pub is_supreme: bool,
    pub exclusive_skill: &'static str,
    pub affix_lines: &'static [&'static str],
    pub summary_tag: &'static str,
}

/// 全量引薦信靜態目錄（4 張基礎原型 + 12 張至臻稱號，對齊 TLIDB SS14）
pub static FOLLOWER_LETTERS: &[FollowerLetterEntry] = &[
    // ── 4 張基礎原型引薦信 ──
    FollowerLetterEntry {
        id: "base_lone_wolf",
        display_name: "引薦信：獨狼",
        character_name: "獨狼",
        archetype: FollowerArchetype::LoneWolf,
        is_supreme: false,
        exclusive_skill: "塔羅斯：狂猛戰吼",
        affix_lines: &[],
        summary_tag: "基礎原型 · 可切換普通 / 魔法 / 稀有 / 卓越",
    },
    FollowerLetterEntry {
        id: "base_mammoth",
        display_name: "引薦信：猛獁象",
        character_name: "猛獁象",
        archetype: FollowerArchetype::Mammoth,
        is_supreme: false,
        exclusive_skill: "塔羅斯：暴怒戰吼",
        affix_lines: &[],
        summary_tag: "基礎原型 · 可切換普通 / 魔法 / 稀有 / 卓越",
    },
    FollowerLetterEntry {
        id: "base_witch_rat",
        display_name: "引薦信：巫鼠",
        character_name: "巫鼠",
        archetype: FollowerArchetype::WitchRat,
        is_supreme: false,
        exclusive_skill: "塔羅斯：黑洞",
        affix_lines: &[],
        summary_tag: "基礎原型 · 可切換普通 / 魔法 / 稀有 / 卓越",
    },
    FollowerLetterEntry {
        id: "base_lion_queen",
        display_name: "引薦信：獅后",
        character_name: "獅后",
        archetype: FollowerArchetype::LionQueen,
        is_supreme: false,
        exclusive_skill: "塔羅斯：裂相電矢",
        affix_lines: &[],
        summary_tag: "基礎原型 · 可切換普通 / 魔法 / 稀有 / 卓越",
    },
    // ── 獨狼至臻（3 位）──
    FollowerLetterEntry {
        id: "396500",
        display_name: "銀月的鋒刃",
        character_name: "塞勒涅",
        archetype: FollowerArchetype::LoneWolf,
        is_supreme: true,
        exclusive_skill: "塔羅斯：狂猛戰吼",
        affix_lines: &[
            "使用攻擊技能時，閃現至敵人身邊，間隔 0.5 秒",
            "近戰技能擊中時，淘汰生命值低於 12% 的敵人",
        ],
        summary_tag: "機制 · 近戰 12% 斬殺淘汰",
    },
    FollowerLetterEntry {
        id: "396501",
        display_name: "追凶利爪",
        character_name: "阿塔蘭塔",
        archetype: FollowerArchetype::LoneWolf,
        is_supreme: true,
        exclusive_skill: "塔羅斯：狂猛戰吼",
        affix_lines: &[
            "每隔 10 秒，若玩家 12 米內有敵人，對 6 米內的敵人施加狼爪印記，使其額外 +25% 受到的物理傷害，持續 5 秒",
        ],
        summary_tag: "條件增傷 · 物理承傷 +25%",
    },
    FollowerLetterEntry {
        id: "396502",
        display_name: "群狼之嘯",
        character_name: "盧帕",
        archetype: FollowerArchetype::LoneWolf,
        is_supreme: true,
        exclusive_skill: "塔羅斯：狂猛戰吼",
        affix_lines: &["追隨者和玩家 +20% 戰吼技能的效果"],
        summary_tag: "光環 · 戰吼效果 +20%",
    },
    // ── 猛獁象至臻（3 位）──
    FollowerLetterEntry {
        id: "396510",
        display_name: "鐵幕",
        character_name: "埃阿斯",
        archetype: FollowerArchetype::Mammoth,
        is_supreme: true,
        exclusive_skill: "塔羅斯：暴怒戰吼",
        affix_lines: &[
            "玩家受到致命一擊時，使玩家立即恢復 100% 最大生命值，且額外 -50% 受到的傷害，持續 5 秒（間隔 60 秒）",
        ],
        summary_tag: "條件生存 · 免死 + 減傷 50%",
    },
    FollowerLetterEntry {
        id: "396511",
        display_name: "荒原的蠻王",
        character_name: "尤彌爾",
        archetype: FollowerArchetype::Mammoth,
        is_supreme: true,
        exclusive_skill: "塔羅斯：暴怒戰吼",
        affix_lines: &["+100% 斬擊技能範圍", "斬擊擊中敵人時，對敵人施加蠻王威懾"],
        summary_tag: "追隨者強化 · 蠻王威懾",
    },
    FollowerLetterEntry {
        id: "396512",
        display_name: "有罪之軀",
        character_name: "西格弗裡德",
        archetype: FollowerArchetype::Mammoth,
        is_supreme: true,
        exclusive_skill: "塔羅斯：暴怒戰吼",
        affix_lines: &[
            "每隔 10 秒，若玩家 8 米內有敵人，發出戰吼。每影響一個敵人，使玩家獲得等同於 2% 當前生命值的臨時生命，持續 5 秒，上限 8 層",
        ],
        summary_tag: "條件生存 · 臨時生命上限 16%",
    },
    // ── 巫鼠至臻（3 位）──
    FollowerLetterEntry {
        id: "396520",
        display_name: "蜷尾哨兵",
        character_name: "派普",
        archetype: FollowerArchetype::WitchRat,
        is_supreme: true,
        exclusive_skill: "塔羅斯：黑洞",
        affix_lines: &[
            "每隔 10 秒，若玩家 8 米內有敵人，在周圍隨機位置放置一個鼠衛兵，持續 5 秒",
            "鼠衛兵一定範圍內的友軍額外 +25% 法術傷害",
        ],
        summary_tag: "條件增傷 · 法術額外 +25%",
    },
    FollowerLetterEntry {
        id: "396521",
        display_name: "鼠疫",
        character_name: "布波",
        archetype: FollowerArchetype::WitchRat,
        is_supreme: true,
        exclusive_skill: "塔羅斯：黑洞",
        affix_lines: &[
            "額外 -30% 凋零持續時間",
            "施加的凋零獲得額外效果：額外 +1% 受到的非腐蝕傷害（疊乘）",
        ],
        summary_tag: "異常連動 · 非腐蝕承傷疊乘",
    },
    FollowerLetterEntry {
        id: "396522",
        display_name: "暴走悍鼠",
        character_name: "羅賓漢",
        archetype: FollowerArchetype::WitchRat,
        is_supreme: true,
        exclusive_skill: "塔羅斯：黑洞",
        affix_lines: &[
            "+2 投射物數量",
            "+100% 投射物速度",
            "投射物技能暴擊時，使敵人額外 +12% 受到的傷害，持續 1 秒",
        ],
        summary_tag: "投射物 · 暴擊敵人承傷 +12%",
    },
    // ── 獅后至臻（3 位）──
    FollowerLetterEntry {
        id: "396530",
        display_name: "金鬃堡壘",
        character_name: "萊奧諾拉",
        archetype: FollowerArchetype::LionQueen,
        is_supreme: true,
        exclusive_skill: "塔羅斯：裂相電矢",
        affix_lines: &[
            "創建一道以玩家為中心的堡壘，玩家額外 -20% 受到堡壘外敵人的傷害",
        ],
        summary_tag: "條件生存 · 堡壘外減傷 20%",
    },
    FollowerLetterEntry {
        id: "396531",
        display_name: "光明後裔",
        character_name: "阿麗安羅德",
        archetype: FollowerArchetype::LionQueen,
        is_supreme: true,
        exclusive_skill: "塔羅斯：裂相電矢",
        affix_lines: &[
            "玩家獲得一個吸收至多 2500 點元素傷害的元素護盾（吸收比例 100%，碎後 8 秒復原）",
        ],
        summary_tag: "生存 · 2500 元素護盾",
    },
    FollowerLetterEntry {
        id: "396532",
        display_name: "征服之詠",
        character_name: "伊什塔爾",
        archetype: FollowerArchetype::LionQueen,
        is_supreme: true,
        exclusive_skill: "塔羅斯：裂相電矢",
        affix_lines: &[
            "+50% 法術技能範圍",
            "+25% 施法速度",
            "你和友軍擁有法術激進",
            "+50% 你施加的法術激進效果",
        ],
        summary_tag: "常駐強連動 · 法術激進 +50% 效",
    },
];

pub fn find_follower_letter(id: &str) -> Option<&'static FollowerLetterEntry> {
    FOLLOWER_LETTERS.iter().find(|e| e.id == id)
}

/// 塔羅斯技能標籤快選清單（對齊遊戲內左側篩選列）
pub const TARTARUS_FILTER_TAGS: &[&str] = &[
    "法術", "攻擊", "位移", "戰吼", "物理", "冰冷", "火焰", "閃電", "腐蝕", "投射物", "範圍",
    "持續", "近戰", "遠程", "揮斬", "影襲", "射線", "地面", "哨衛", "激發", "防護", "恢復",
];

/// 塔羅斯／始源塔羅斯主動技能靜態目錄條目
#[derive(Debug, Clone, Copy)]
pub struct TartarusSkillEntry {
    pub name: &'static str,
    pub is_origin: bool,
    pub icon_file: &'static str,
    pub summary: &'static str,
    /// 可裝備此技能的追隨者原型（嚴格對齊 TLIDB）
    pub allowed_archetypes: &'static [FollowerArchetype],
    /// 技能標籤（供左側標籤快選與卡片徽章顯示）
    pub tags: &'static [&'static str],
    /// 技能本體明確影響玩家／友軍／敵人承傷的詞條（自動送入右側 5 類審計）
    pub player_affix_lines: &'static [&'static str],
}

impl TartarusSkillEntry {
    #[inline]
    pub fn can_be_used_by(&self, arch: FollowerArchetype) -> bool {
        self.allowed_archetypes.contains(&arch)
    }

    #[inline]
    pub fn has_tag(&self, tag: &str) -> bool {
        self.tags.contains(&tag)
    }
}

/// 全量 27 種塔羅斯主動技能靜態目錄（對齊 TLIDB SS14）
pub static TARTARUS_SKILLS: &[TartarusSkillEntry] = &[
    TartarusSkillEntry {
        name: "塔羅斯：黑洞",
        is_origin: false,
        icon_file: "UI_Skill_BlackHole_mercenary_Icon_128.webp",
        summary: "腐蝕持續 / 反向擊退 / 友軍額外 +8% 加劇效果",
        allowed_archetypes: &[FollowerArchetype::WitchRat, FollowerArchetype::LionQueen],
        tags: &["法術", "持續", "腐蝕", "範圍"],
        player_affix_lines: &["該技能造成傷害時，使友軍額外 +8% 加劇效果，持續 4 秒"],
    },
    TartarusSkillEntry {
        name: "塔羅斯：雷光刺擊",
        is_origin: false,
        icon_file: "UI_Skill_LightningStab_mercenary_Icon_128.webp",
        summary: "攻擊閃電 / 幻影擊中使玩家獲得迷蹤",
        allowed_archetypes: &[FollowerArchetype::LoneWolf],
        tags: &["攻擊", "閃電", "範圍", "近戰", "影襲"],
        player_affix_lines: &["該技能幻影擊中時，使玩家獲得迷蹤"],
    },
    TartarusSkillEntry {
        name: "塔羅斯：閃電風暴",
        is_origin: false,
        icon_file: "UI_Skill_ThunderStorm_mercenary_Icon_128.webp",
        summary: "法術閃電 / 追蹤風暴 / 施加麻痺",
        allowed_archetypes: &[FollowerArchetype::LionQueen, FollowerArchetype::WitchRat],
        tags: &["法術", "閃電", "範圍", "持續"],
        player_affix_lines: &[],
    },
    TartarusSkillEntry {
        name: "塔羅斯：雙重突刺",
        is_origin: false,
        icon_file: "UI_Skill_DoubleStab_mercenary_Icon_128.webp",
        summary: "攻擊物理 / 附近友軍獲得剛猛",
        allowed_archetypes: &[FollowerArchetype::LoneWolf],
        tags: &["攻擊", "近戰", "物理", "影襲", "範圍"],
        player_affix_lines: &["該技能造成傷害時，自身和附近友軍獲得剛猛，持續 4 秒"],
    },
    TartarusSkillEntry {
        name: "塔羅斯：生命藥水",
        is_origin: false,
        icon_file: "UI_Skill_shengmingyaoshui_mercenary_Icon_128.webp",
        summary: "友軍每秒回 3% 生命 / 低血急補 30%",
        allowed_archetypes: &[FollowerArchetype::Mammoth, FollowerArchetype::LoneWolf],
        tags: &["持續", "法術", "防護"],
        player_affix_lines: &["施放該技能使友軍每秒恢復 3% 最大生命，持續 4 秒（低血時恢復 30%，間隔 10 秒）"],
    },
    TartarusSkillEntry {
        name: "塔羅斯：冰錐術",
        is_origin: false,
        icon_file: "UI_Skill_ConeOfCold_mercenary_Icon_128.webp",
        summary: "法術冰冷 / 彈射 +3 次",
        allowed_archetypes: &[FollowerArchetype::LionQueen, FollowerArchetype::WitchRat],
        tags: &["法術", "投射物", "冰冷", "直射"],
        player_affix_lines: &[],
    },
    TartarusSkillEntry {
        name: "塔羅斯：裂相電矢",
        is_origin: false,
        icon_file: "UI_Skill_SplitSpear_mercenary_Icon_128.webp",
        summary: "法術閃電 / 必定暴擊並施加標記",
        allowed_archetypes: &[FollowerArchetype::LionQueen, FollowerArchetype::WitchRat],
        tags: &["法術", "投射物", "直射", "閃電"],
        player_affix_lines: &[],
    },
    TartarusSkillEntry {
        name: "塔羅斯：爆裂燧星",
        is_origin: false,
        icon_file: "UI_Skill_StarExplosion_mercenary_Icon_128.webp",
        summary: "法術火焰 / 施加火焰滲透（+100% 效果）",
        allowed_archetypes: &[FollowerArchetype::LionQueen, FollowerArchetype::WitchRat],
        tags: &["法術", "投射物", "直射", "火焰", "範圍"],
        player_affix_lines: &[],
    },
    TartarusSkillEntry {
        name: "塔羅斯：專注斬",
        is_origin: false,
        icon_file: "UI_Skill_FocusedStrike_mercenary_Icon_128.webp",
        summary: "攻擊物理 / 斬擊使友軍獲得戰意",
        allowed_archetypes: &[FollowerArchetype::Mammoth],
        tags: &["攻擊", "近戰", "範圍", "物理", "揮斬"],
        player_affix_lines: &["該技能斬擊時，自身和周圍友軍獲得戰意，持續 4 秒"],
    },
    TartarusSkillEntry {
        name: "塔羅斯：冰凌斬",
        is_origin: false,
        icon_file: "UI_Skill_FrostSlash_mercenary_Icon_128.webp",
        summary: "攻擊冰冷 / 周圍友軍 +40% 冰結效果",
        allowed_archetypes: &[FollowerArchetype::Mammoth],
        tags: &["攻擊", "近戰", "範圍", "冰冷", "揮斬"],
        player_affix_lines: &["該技能斬擊時，周圍友軍 +40% 冰結效果，持續 4 秒"],
    },
    TartarusSkillEntry {
        name: "塔羅斯：寒冰傳送",
        is_origin: false,
        icon_file: "UI_Skill_IceBlink_mercenary_Icon_128.webp",
        summary: "位移 / 冰冷擊中並施加冰結",
        allowed_archetypes: &[FollowerArchetype::LoneWolf, FollowerArchetype::LionQueen, FollowerArchetype::WitchRat],
        tags: &["法術", "冰冷", "範圍", "位移"],
        player_affix_lines: &[],
    },
    TartarusSkillEntry {
        name: "塔羅斯：迅法幻身",
        is_origin: false,
        icon_file: "UI_Skill_QuicklyPhantom_mercenary_Icon_128.webp",
        summary: "敵人額外 +12% 受到的法術傷害",
        allowed_archetypes: &[FollowerArchetype::LoneWolf, FollowerArchetype::LionQueen, FollowerArchetype::WitchRat],
        tags: &["法術", "物理", "範圍", "持續", "激發", "位移"],
        player_affix_lines: &["該技能擊中時，使敵人額外 +12% 受到的法術傷害"],
    },
    TartarusSkillEntry {
        name: "塔羅斯：閃現",
        is_origin: false,
        icon_file: "UI_Skill_Blink_mercenary_Icon_128.webp",
        summary: "友軍 +5% 持續時間與 +5% 冷卻恢復",
        allowed_archetypes: &[FollowerArchetype::LoneWolf, FollowerArchetype::LionQueen, FollowerArchetype::Mammoth, FollowerArchetype::WitchRat],
        tags: &["位移", "法術"],
        player_affix_lines: &["施放該技能時，友軍 +5% 技能效果持續時間和 +5% 冷卻恢復速度，持續 4 秒"],
    },
    TartarusSkillEntry {
        name: "塔羅斯：躍擊",
        is_origin: false,
        icon_file: "UI_Skill_Leapslam_mercenary_Icon_128.webp",
        summary: "友軍 +40% 技能範圍（4s）",
        allowed_archetypes: &[FollowerArchetype::Mammoth],
        tags: &["位移", "攻擊", "近戰", "物理", "破擊", "範圍"],
        player_affix_lines: &["該技能擊中時，使自身和友軍 +40% 技能範圍，持續 4 秒"],
    },
    TartarusSkillEntry {
        name: "塔羅斯：迅影奔襲",
        is_origin: false,
        icon_file: "UI_Skill_CutForward_mercenary_Icon_128.webp",
        summary: "友軍 +40% 投射物速度（4s）",
        allowed_archetypes: &[FollowerArchetype::WitchRat],
        tags: &["攻擊", "範圍", "物理", "位移", "遠程"],
        player_affix_lines: &["施放該技能時，使自身和友軍 +40% 投射物速度，持續 4 秒"],
    },
    TartarusSkillEntry {
        name: "塔羅斯：衝鋒戰吼",
        is_origin: false,
        icon_file: "UI_Skill_AncestralCry_mercenary_Icon_128.webp",
        summary: "戰吼 · 友軍 +32% 攻擊速度（3s）",
        allowed_archetypes: &[FollowerArchetype::LoneWolf, FollowerArchetype::Mammoth],
        tags: &["戰吼", "範圍", "持續"],
        player_affix_lines: &["戰吼：友軍 +32% 攻擊速度，持續 3 秒"],
    },
    TartarusSkillEntry {
        name: "塔羅斯：破勢戰吼",
        is_origin: false,
        icon_file: "UI_Skill_ComboBattleCry_mercenary_Icon_128.webp",
        summary: "戰吼 · 友軍攻擊 +20% 雙倍傷害機率（3s）",
        allowed_archetypes: &[FollowerArchetype::Mammoth, FollowerArchetype::LoneWolf],
        tags: &["戰吼", "範圍", "持續"],
        player_affix_lines: &["戰吼：友軍攻擊技能 +20% 機率造成雙倍傷害，持續 3 秒"],
    },
    TartarusSkillEntry {
        name: "塔羅斯：暴怒戰吼",
        is_origin: false,
        icon_file: "UI_Skill_RageCry_mercenary_Icon_128.webp",
        summary: "戰吼 · 友軍 +80% 攻擊技能範圍（3s）",
        allowed_archetypes: &[FollowerArchetype::Mammoth, FollowerArchetype::LoneWolf],
        tags: &["戰吼", "範圍", "持續"],
        player_affix_lines: &["戰吼：友軍 +80% 攻擊技能範圍，持續 3 秒"],
    },
    TartarusSkillEntry {
        name: "塔羅斯：狂猛戰吼",
        is_origin: false,
        icon_file: "UI_Skill_WildCry_mercenary_Icon_128.webp",
        summary: "戰吼 · 友軍 +160% 攻擊暴擊值（3s）",
        allowed_archetypes: &[FollowerArchetype::LoneWolf, FollowerArchetype::Mammoth],
        tags: &["戰吼", "範圍", "持續"],
        player_affix_lines: &["戰吼：友軍 +160% 攻擊暴擊值，持續 3 秒"],
    },
    TartarusSkillEntry {
        name: "塔羅斯：復甦戰吼",
        is_origin: false,
        icon_file: "UI_Skill_Bang_mercenary_Icon_128.webp",
        summary: "戰吼 · 友軍 +12% 生命退還與 -12% 間隔",
        allowed_archetypes: &[FollowerArchetype::LoneWolf, FollowerArchetype::Mammoth],
        tags: &["戰吼", "範圍", "持續", "恢復"],
        player_affix_lines: &["戰吼：友軍 +12% 生命退還，額外 -12% 生命退還間隔，持續 3 秒"],
    },
    TartarusSkillEntry {
        name: "塔羅斯：冥淵之手",
        is_origin: false,
        icon_file: "UI_Skill_Nethergrasp_mercenary_Icon_128.webp",
        summary: "淘汰 <8% 生命 / 友軍恢復 5% 生命護盾",
        allowed_archetypes: &[FollowerArchetype::WitchRat, FollowerArchetype::LionQueen],
        tags: &["法術", "腐蝕", "範圍", "持續", "地面"],
        player_affix_lines: &["該技能造成傷害時，淘汰生命值低於 8% 的敵人"],
    },
    TartarusSkillEntry {
        name: "塔羅斯：寒霜地面",
        is_origin: false,
        icon_file: "UI_Skill_IceArea_mercenary_Icon_128.webp",
        summary: "持續冰冷傷害 / 施加冰結",
        allowed_archetypes: &[FollowerArchetype::LionQueen, FollowerArchetype::WitchRat],
        tags: &["法術", "冰冷", "範圍", "持續", "地面"],
        player_affix_lines: &[],
    },
    TartarusSkillEntry {
        name: "塔羅斯：凋零刺擊",
        is_origin: false,
        icon_file: "UI_Skill_ViperStab_mercenary_Icon_128.webp",
        summary: "攻擊腐蝕 / 擊中施加凋零",
        allowed_archetypes: &[FollowerArchetype::LoneWolf],
        tags: &["攻擊", "近戰", "影襲", "腐蝕", "範圍", "持續"],
        player_affix_lines: &[],
    },
    TartarusSkillEntry {
        name: "塔羅斯：碎冰刺擊",
        is_origin: false,
        icon_file: "UI_Skill_FrostStab_mercenary_Icon_128.webp",
        summary: "附近友軍額外 +12% 幻影傷害（4s）",
        allowed_archetypes: &[FollowerArchetype::LoneWolf],
        tags: &["攻擊", "近戰", "投射物", "影襲", "冰冷", "範圍", "直射"],
        player_affix_lines: &["該技能擊中時，使附近友軍額外 +12% 幻影傷害，持續 4 秒"],
    },
    TartarusSkillEntry {
        name: "塔羅斯：潮汐之泉",
        is_origin: false,
        icon_file: "UI_Skill_Torrent_mercenary_Icon_128.webp",
        summary: "水域內友軍法術 +20% 雙倍傷害機率",
        allowed_archetypes: &[FollowerArchetype::LionQueen, FollowerArchetype::WitchRat],
        tags: &["法術", "持續", "冰冷", "範圍", "地面"],
        player_affix_lines: &["水域內友軍的法術技能 +20% 機率造成雙倍傷害"],
    },
    TartarusSkillEntry {
        name: "塔羅斯：雷暴射線",
        is_origin: false,
        icon_file: "UI_Skill_ThunderstormRay_Icon_128.webp",
        summary: "敵人額外 +5% 受到的法術傷害（上限 2 層）",
        allowed_archetypes: &[FollowerArchetype::LionQueen, FollowerArchetype::WitchRat],
        tags: &["法術", "閃電", "範圍", "持續", "射線"],
        player_affix_lines: &["該技能最近每擊中一次，使敵人額外 +5% 受到的法術傷害（疊乘），上限 2 層"],
    },
    TartarusSkillEntry {
        name: "塔羅斯：追獵星芒",
        is_origin: false,
        icon_file: "UI_Skill_FollowStar_mercenary_Icon_128.webp",
        summary: "友軍亢奮：額外 +8% 持續傷害",
        allowed_archetypes: &[FollowerArchetype::WitchRat, FollowerArchetype::LionQueen],
        tags: &["法術", "持續", "投射物", "範圍", "激發"],
        player_affix_lines: &["友軍在區域內時獲得亢奮：額外 +8% 持續傷害"],
    },
];

/// 全量 18 種始源塔羅斯主動技能靜態目錄（對齊 TLIDB SS14）
pub static ORIGIN_TARTARUS_SKILLS: &[TartarusSkillEntry] = &[
    TartarusSkillEntry {
        name: "始源塔羅斯：黑洞",
        is_origin: true,
        icon_file: "UI_Skill_BlackHole_mercenary_Fuwen_Icon_128.webp",
        summary: "持續物理 / 反向擊退 / 獲得相性偏移",
        allowed_archetypes: &[FollowerArchetype::WitchRat],
        tags: &["法術", "範圍", "持續", "物理", "激發"],
        player_affix_lines: &[],
    },
    TartarusSkillEntry {
        name: "始源塔羅斯：灼熱波紋",
        is_origin: true,
        icon_file: "UI_Skill_BurningWave_mercenary_Fuwen_Icon_128.webp",
        summary: "收割 1s 持續傷害 / 友軍 +30% 收割時間（×10）",
        allowed_archetypes: &[FollowerArchetype::WitchRat],
        tags: &["法術", "範圍", "火焰"],
        player_affix_lines: &["最近每造成1次收割，追隨者和友軍 +30% 收割時間，上限 10 層"],
    },
    TartarusSkillEntry {
        name: "始源塔羅斯：專注斬",
        is_origin: true,
        icon_file: "UI_Skill_FocusedStrike_mercenary_Fuwen_Icon_128.webp",
        summary: "斬擊後玩家獲 8 層御敵 / 施放失 3 層",
        allowed_archetypes: &[FollowerArchetype::Mammoth],
        tags: &["攻擊", "近戰", "範圍", "物理", "揮斬"],
        player_affix_lines: &["該技能施放斬擊時，玩家在 1 秒後獲得 8 層御敵"],
    },
    TartarusSkillEntry {
        name: "始源塔羅斯：裂變火球",
        is_origin: true,
        icon_file: "UI_Skill_Fireball_mercenary_Fuwen_Icon_128.webp",
        summary: "法術火焰 / 三種元素諧振施加元素滲透",
        allowed_archetypes: &[FollowerArchetype::LionQueen],
        tags: &["法術", "投射物", "火焰", "範圍", "直射"],
        player_affix_lines: &[],
    },
    TartarusSkillEntry {
        name: "始源塔羅斯：暴走巨刃",
        is_origin: true,
        icon_file: "UI_Skill_ViolentSweep_mercenary_Fuwen_Icon_128.webp",
        summary: "擊中創傷敵人使其額外 +30% 物理承傷",
        allowed_archetypes: &[FollowerArchetype::Mammoth],
        tags: &["攻擊", "近戰", "範圍", "物理", "揮斬", "持續"],
        player_affix_lines: &["該技能擊中創傷的敵人時，使其額外 +30% 受到的物理傷害，持續 4 秒"],
    },
    TartarusSkillEntry {
        name: "始源塔羅斯：惡意枷鎖",
        is_origin: true,
        icon_file: "UI_Skill_EvilChain_mercenary_Fuwen_Icon_128.webp",
        summary: "法術腐蝕 / 目標控制類施加惡意",
        allowed_archetypes: &[FollowerArchetype::WitchRat],
        tags: &["法術", "腐蝕", "連鎖", "範圍"],
        player_affix_lines: &[],
    },
    TartarusSkillEntry {
        name: "始源塔羅斯：雷影斬",
        is_origin: true,
        icon_file: "UI_Skill_ThunderSlash_mercenary_Fuwen_Icon_128.webp",
        summary: "友軍額外 +7% 斬擊傷害（疊乘上限 8 層）",
        allowed_archetypes: &[FollowerArchetype::Mammoth],
        tags: &["攻擊", "閃電", "範圍", "近戰", "揮斬"],
        player_affix_lines: &["最近每施放一次斬擊，追隨者和附近友軍額外 +7% 斬擊傷害（疊乘），至多疊加 8 層"],
    },
    TartarusSkillEntry {
        name: "始源塔羅斯：碎冰刺擊",
        is_origin: true,
        icon_file: "UI_Skill_FrostStab_mercenary_Fuwen_Icon_128.webp",
        summary: "友軍額外 +0.9% 幻影傷害（疊乘上限 60 層）",
        allowed_archetypes: &[FollowerArchetype::LoneWolf],
        tags: &["攻擊", "近戰", "投射物", "影襲", "冰冷", "範圍", "直射"],
        player_affix_lines: &["最近每擊中一次，追隨者和附近友軍額外 0.9% 幻影傷害（疊乘），至多疊加 60 層"],
    },
    TartarusSkillEntry {
        name: "始源塔羅斯：寒冰射擊",
        is_origin: true,
        icon_file: "UI_Skill_Iceshot_mercenary_Fuwen_Icon_128.webp",
        summary: "附近友軍獲得投射物增效",
        allowed_archetypes: &[FollowerArchetype::WitchRat],
        tags: &["冰冷", "投射物", "攻擊", "遠程", "範圍", "直射"],
        player_affix_lines: &["最近每發射 1 個投射物，自身和附近友軍獲得一層投射物增效"],
    },
    TartarusSkillEntry {
        name: "始源塔羅斯：狂猛戰吼",
        is_origin: true,
        icon_file: "UI_Skill_WildCry_mercenary_Fuwen_Icon_128.webp",
        summary: "戰吼 · 友軍額外 +6% 攻擊與異常傷（×6）",
        allowed_archetypes: &[FollowerArchetype::LoneWolf],
        tags: &["戰吼", "範圍", "持續"],
        player_affix_lines: &["施放該技能發出戰吼：每施放一個戰吼技能，使友軍額外 +6% 攻擊傷害和攻擊造成的異常傷害，最多疊加 6 層"],
    },
    TartarusSkillEntry {
        name: "始源塔羅斯：暴怒戰吼",
        is_origin: true,
        icon_file: "UI_Skill_RageCry_mercenary_Fuwen_Icon_128.webp",
        summary: "戰吼 · 敵人額外 +50% 受到的攻擊擊中傷害",
        allowed_archetypes: &[FollowerArchetype::Mammoth],
        tags: &["戰吼", "範圍", "持續"],
        player_affix_lines: &["減益效果存在時，敵人額外 +50% 受到的攻擊擊中傷害，持續 4 秒"],
    },
    TartarusSkillEntry {
        name: "始源塔羅斯：秘法陣",
        is_origin: true,
        icon_file: "UI_Skill_SoulStealArea_mercenary_Fuwen_Icon_128.webp",
        summary: "友軍獲 1 層秘源擴散（迸發連動）",
        allowed_archetypes: &[FollowerArchetype::LionQueen],
        tags: &["法術", "持續", "範圍", "激發"],
        player_affix_lines: &["施放該技能使友軍獲得 1 層秘源擴散"],
    },
    TartarusSkillEntry {
        name: "始源塔羅斯：聚焰之核",
        is_origin: true,
        icon_file: "UI_Skill_FirePile_mercenary_Fuwen_Icon_128.webp",
        summary: "火焰哨衛 / 隨機施加控制類狀態",
        allowed_archetypes: &[FollowerArchetype::LionQueen],
        tags: &["法術", "範圍", "火焰", "持續", "哨衛"],
        player_affix_lines: &[],
    },
    TartarusSkillEntry {
        name: "始源塔羅斯：暗影衝刺",
        is_origin: true,
        icon_file: "UI_Skill_ShadowDash_mercenary_Fuwen_Icon_128.webp",
        summary: "敵人額外 +10% 受到的傷害（最多 5 層）",
        allowed_archetypes: &[FollowerArchetype::LoneWolf],
        tags: &["法術", "位移", "持續", "腐蝕"],
        player_affix_lines: &["對敵人施加減益：額外 +10% 受到的傷害，持續 4 秒，最多疊加 5 層"],
    },
    TartarusSkillEntry {
        name: "始源塔羅斯：絕境陣",
        is_origin: true,
        icon_file: "UI_Skill_DesperateFormation_mercenary_Fuwen_Icon_128.webp",
        summary: "絕境哨衛 / 額外 4 詛咒（也會對玩家施加）",
        allowed_archetypes: &[FollowerArchetype::LionQueen],
        tags: &["法術", "範圍", "持續", "哨衛", "防護"],
        player_affix_lines: &["施加詛咒時也會對玩家施加詛咒"],
    },
    TartarusSkillEntry {
        name: "始源塔羅斯：射術羈絆",
        is_origin: true,
        icon_file: "UI_Skill_ShootFetters_mercenary_Fuwen_Icon_128.webp",
        summary: "哨衛上限 +1 / 迸發額外 +15%×5 / 非哨衛 -50%",
        allowed_archetypes: &[FollowerArchetype::WitchRat],
        tags: &["法術", "範圍", "持續", "哨衛", "激發"],
        player_affix_lines: &[
            "玩家額外 -50% 非哨衛技能傷害",
            "自身和玩家每有 1 個哨衛，玩家法術迸發施放的技能額外 +15% 傷害，上限 5 層",
        ],
    },
    TartarusSkillEntry {
        name: "始源塔羅斯：寒冰盾",
        is_origin: true,
        icon_file: "UI_Skill_IceShield_mercenary_Fuwen_Icon_128.webp",
        summary: "友軍抗性上限視為有效抗性（-10% 上限）",
        allowed_archetypes: &[FollowerArchetype::LionQueen],
        tags: &["法術", "持續", "冰冷", "防護"],
        player_affix_lines: &["友軍受到傷害時 +100% 機率將元素和腐蝕抗性上限視為有效抗性，-10% 元素和腐蝕抗性上限"],
    },
    TartarusSkillEntry {
        name: "始源塔羅斯：螺旋擊",
        is_origin: true,
        icon_file: "UI_Skill_WhirlingBlade_mercenary_Fuwen_Icon_128.webp",
        summary: "灰幕造成凋零時玩家獲得 1 層潛行",
        allowed_archetypes: &[FollowerArchetype::LoneWolf],
        tags: &["攻擊", "腐蝕", "範圍", "近戰", "位移", "敏捷"],
        player_affix_lines: &["灰幕狀態下造成凋零時，自身和玩家獲得 1 層潛行"],
    },
];

/// 塔羅斯技能輔助／歷練詞條靜態條目（可直接於 UI 選取，並自動送入右側主語審計）
#[derive(Debug, Clone, Copy)]
pub struct TartarusSupportAffix {
    pub name: &'static str,
    pub effect: &'static str,
    pub category: &'static str,
}

impl TartarusSupportAffix {
    pub fn formatted_line(&self) -> String {
        format!("{}: {}", self.name, self.effect)
    }
}

/// 常用塔羅斯隨機輔助／歷練詞條目錄（對齊 TLIDB SS14）
pub static TARTARUS_SUPPORT_AFFIXES: &[TartarusSupportAffix] = &[
    // ── 增傷 / 輔助玩家 ──
    TartarusSupportAffix { name: "法術激進", effect: "施放該技能時，有+20% 機率使自身和友軍獲得法術激進，持續4 秒", category: "友軍增益" },
    TartarusSupportAffix { name: "過載", effect: "施放該技能時，使自身和友軍獲得3 層聚能祝福", category: "友軍增益" },
    TartarusSupportAffix { name: "堅韌戰吼", effect: "施放該技能時，使自身和友軍獲得3 層堅韌祝福", category: "友軍增益" },
    TartarusSupportAffix { name: "同步提速", effect: "使用該技能時，使自身和友軍獲得迅捷，持續4 秒", category: "友軍增益" },
    TartarusSupportAffix { name: "戰術配合", effect: "使用該技能時，給予自身和附近友軍+30% 傷害，持續3 秒", category: "友軍增益" },
    TartarusSupportAffix { name: "加固陣線", effect: "使用該技能時，給予自身和附近友軍+1600 護甲值，持續3 秒", category: "友軍生存" },
    TartarusSupportAffix { name: "機動迴避", effect: "使用該技能時，給予自身和附近友軍+1600 閃避值，持續3 秒", category: "友軍生存" },
    TartarusSupportAffix { name: "穩定充能", effect: "使用該技能時，給予自身和附近友軍+15% 護盾充能速度，持續3 秒", category: "友軍生存" },
    TartarusSupportAffix { name: "活性激化", effect: "使用該技能時，給予自身和附近友軍+15% 生命自然恢復速度，持續3 秒", category: "友軍生存" },
    TartarusSupportAffix { name: "強效麻痺", effect: "該技能造成傷害時，+20% 玩家的麻痺效果，持續4 秒", category: "異常連動" },
    TartarusSupportAffix { name: "強效邪祟", effect: "該技能造成傷害時，+75% 玩家的邪祟效果，持續4 秒", category: "異常連動" },
    TartarusSupportAffix { name: "痛楚加劇", effect: "該技能造成傷害時，清除10 點加劇值，間隔2 秒，並使目標額外+12% 受到的持續傷害，持續8 秒", category: "敵人減益" },
    TartarusSupportAffix { name: "弱化元素", effect: "該技能擊中敵人時，使其-5% 元素抗性，額外-5% 造成的元素傷害，持續4 秒", category: "敵人減益" },
    TartarusSupportAffix { name: "臨界淘汰", effect: "該技能造成傷害時，淘汰生命低於8% 的敵人", category: "機制斬殺" },
    // ── 控場 / 減益 ──
    TartarusSupportAffix { name: "威壓", effect: "施放被輔助技能時，對自身周圍10 米內的敵人施加癱瘓", category: "控場減益" },
    TartarusSupportAffix { name: "強權", effect: "該技能造成傷害時，對敵人施加軟弱", category: "控場減益" },
    TartarusSupportAffix { name: "機率虛弱", effect: "施放被輔助技能時，有100% 機率對自身周圍10 米內的敵人施加虛弱", category: "控場減益" },
    TartarusSupportAffix { name: "致盲", effect: "施放該技能時，對周圍10 米內的敵人施加致盲", category: "控場減益" },
    TartarusSupportAffix { name: "機率減速", effect: "施放被輔助技能時，有100% 機率對自身周圍10 米內的敵人施加減速", category: "控場減益" },
    // ── 迸發 / 技能強化（追隨者自身）──
    TartarusSupportAffix { name: "迸發加壓", effect: "法術迸發上限+1", category: "技能強化" },
    TartarusSupportAffix { name: "迸發過載", effect: "法術迸發上限+2；該技能+1 秒冷卻時間，並且無法啟動法術迸發", category: "技能強化" },
    TartarusSupportAffix { name: "高壓電", effect: "該技能暴擊時，施加閃電滲透", category: "技能強化" },
    TartarusSupportAffix { name: "速決", effect: "該技能額外+100% 攻擊和施法速度", category: "技能強化" },
    TartarusSupportAffix { name: "提高暴擊值", effect: "該技能必定暴擊", category: "技能強化" },
    TartarusSupportAffix { name: "繳械", effect: "施放該技能後，繳械自身6 秒；被繳械時，追隨者+50% 施法速度，+100% 技能範圍", category: "技能強化" },
    TartarusSupportAffix { name: "範圍增大", effect: "該技能+150% 技能範圍", category: "技能強化" },
    TartarusSupportAffix { name: "催化劑", effect: "+50 每秒施加加劇值", category: "技能強化" },
    TartarusSupportAffix { name: "加速冷卻", effect: "該技能額外+30% 冷卻恢復速度", category: "技能強化" },
    TartarusSupportAffix { name: "擊敗冷卻", effect: "擊敗敵人時，該技能-10% 當前冷卻時間，間隔0.2 秒", category: "技能強化" },
    TartarusSupportAffix { name: "苦痛收割", effect: "造成持續傷害時，收割 0.1 秒持續傷害，該效果對同一目標有1 秒恢復時間", category: "技能強化" },
    TartarusSupportAffix { name: "迅捷幻影", effect: "該技能+1 幻影數量", category: "技能強化" },
    // ── 投射物 / 持續 / 異常 / 始源秘法陣專屬詞條（TLIDB 驗證）──
    TartarusSupportAffix { name: "散射", effect: "該技能+4 投射物數量，該技能+200% 投射物速度", category: "技能強化" },
    TartarusSupportAffix { name: "投射物返回", effect: "該技能發射的投射物返回自身，永久穿透", category: "技能強化" },
    TartarusSupportAffix { name: "彈射", effect: "該技能+5 彈射次數", category: "技能強化" },
    TartarusSupportAffix { name: "額外點燃", effect: "該技能附加1-1 基礎點燃傷害，該技能+100% 點燃機率", category: "技能強化" },
    TartarusSupportAffix { name: "強烈侵蝕", effect: "該技能附加1-1 基礎凋零傷害，該技能+100% 凋零機率", category: "技能強化" },
    TartarusSupportAffix { name: "持續時間延長", effect: "該技能額外+30% 持續時間", category: "技能強化" },
    TartarusSupportAffix { name: "變形：咒術擴張", effect: "每消耗1層法術迸發層數，+30% 機率額外獲得1 層秘源擴散，該技能+50% 技能範圍", category: "友軍增益" },
    TartarusSupportAffix { name: "增幅：咒力充盈", effect: "+2 秘源擴散上限", category: "友軍增益" },
    TartarusSupportAffix { name: "全面壓制", effect: "+20% 玩家和追隨者的控制類狀態效果", category: "友軍增益" },
    TartarusSupportAffix { name: "異常催化", effect: "10 米內的敵人每有一種異常狀態，額外+2% 受到的傷害（疊乘）", category: "敵人減益" },
    TartarusSupportAffix { name: "協同祝福", effect: "玩家每擁有1 層任意祝福，+6% 傷害", category: "友軍增益" },
    TartarusSupportAffix { name: "破格：咒法傾瀉", effect: "友軍秘源擴散達到上限時，還會為友軍自身觸發1 級秘法陣，間隔2 秒", category: "友軍增益" },
    // ── 始源塔羅斯：寒冰射擊專屬詞條（TLIDB 驗證）──
    TartarusSupportAffix { name: "凜冽冰凍", effect: "該技能對冰結值達到1 及以上的敵人，造成傷害時施加冰冷滲透", category: "技能強化" },
    TartarusSupportAffix { name: "沉默", effect: "施放該技能後，沉默自身6 秒；被沉默時，追隨者+50% 攻擊速度，+100% 技能範圍", category: "技能強化" },
    TartarusSupportAffix { name: "變形：冰環散射", effect: "該技能+5 投射物數量，該技能環狀發射投射物", category: "技能強化" },
    TartarusSupportAffix { name: "增幅：深層積累", effect: "+10 投射物增效層數上限", category: "友軍增益" },
    TartarusSupportAffix { name: "越界淘汰", effect: "該技能造成傷害時，淘汰生命低於12% 的敵人", category: "機制斬殺" },
    TartarusSupportAffix { name: "破格：極寒彈道", effect: "投射物增效獲得額外基礎效果：每層額外+0.4% 冰冷傷害", category: "友軍增益" },
];

/// 依 TLIDB 驗證的各塔羅斯／始源塔羅斯技能專屬可選輔助詞條池（Ⅰ/Ⅱ/Ⅲ 共用基礎名稱）
/// - `is_temper_slot = false`：前 2 詞（含固有技能），僅取 TLIDB「隨機輔助技能」池（`空輔助技能欄位` 以上）
/// - `is_temper_slot = true`：第 3 詞（歷練），僅取 TLIDB「空輔助技能欄位」以下專屬池
pub fn allowed_support_affixes_for_skill(
    skill_name: &str,
    is_origin: bool,
    is_temper_slot: bool,
) -> (Vec<&'static TartarusSupportAffix>, bool) {
    let base = normalize_skill_base_name(skill_name);
    let pools: Option<(&'static [&'static str], &'static [&'static str])> = match (is_origin, base) {
        (true, "始源塔羅斯：秘法陣") => Some((
            &[
                "範圍增大",
                "迸發加壓",
                "迸發過載",
                "加速冷卻",
                "持續時間延長",
                "擊敗冷卻",
                "繳械",
                "活性激化",
                "威壓",
                "變形：咒術擴張",
                "增幅：咒力充盈",
            ],
            &["全面壓制", "異常催化", "協同祝福", "破格：咒法傾瀉"],
        )),
        (true, "始源塔羅斯：寒冰射擊") => Some((
            &[
                "散射",
                "投射物返回",
                "彈射",
                "額外點燃",
                "速決",
                "提高暴擊值",
                "凜冽冰凍",
                "沉默",
                "強烈侵蝕",
                "變形：冰環散射",
                "增幅：深層積累",
            ],
            &["全面壓制", "異常催化", "協同祝福", "越界淘汰", "破格：極寒彈道"],
        )),
        (false, "塔羅斯：裂相電矢") => Some((
            &[
                "散射",
                "投射物返回",
                "彈射",
                "額外點燃",
                "高壓電",
                "迸發加壓",
                "迸發過載",
                "繳械",
                "強烈侵蝕",
                "強效麻痺",
                "威壓",
            ],
            &["法術激進", "過載", "強權", "弱化元素", "臨界淘汰"],
        )),
        (false, "塔羅斯：閃電風暴") => Some((
            &[
                "範圍增大",
                "額外點燃",
                "高壓電",
                "迸發加壓",
                "催化劑",
                "痛楚加劇",
                "加速冷卻",
                "擊敗冷卻",
                "繳械",
                "強烈侵蝕",
                "苦痛收割",
                "強效麻痺",
                "威壓",
            ],
            &["法術激進", "強權", "機率虛弱", "機率減速", "臨界淘汰"],
        )),
        (false, "塔羅斯：雷暴射線") => Some((
            &[
                "高壓電",
                "速決",
                "提高暴擊值",
                "迸發加壓",
                "迸發過載",
                "繳械",
                "強效麻痺",
                "戰術配合",
                "加固陣線",
                "機動迴避",
                "威壓",
            ],
            &["法術激進", "過載", "強權", "弱化元素", "臨界淘汰"],
        )),
        (false, "塔羅斯：黑洞") => Some((
            &[
                "範圍增大",
                "催化劑",
                "痛楚加劇",
                "加速冷卻",
                "擊敗冷卻",
                "繳械",
                "苦痛收割",
                "強效邪祟",
                "穩定充能",
                "活性激化",
                "威壓",
            ],
            &["強權", "機率虛弱", "致盲", "機率減速", "臨界淘汰"],
        )),
        _ => None,
    };

    if let Some((normal_names, temper_names)) = pools {
        let names = if is_temper_slot {
            temper_names
        } else {
            normal_names
        };
        let mut out = Vec::with_capacity(names.len());
        for &n in names {
            if let Some(entry) = TARTARUS_SUPPORT_AFFIXES.iter().find(|e| e.name == n) {
                out.push(entry);
            }
        }
        (out, true)
    } else {
        (TARTARUS_SUPPORT_AFFIXES.iter().collect(), false)
    }
}

pub fn find_support_affix(text: &str) -> Option<&'static TartarusSupportAffix> {
    let t = text.trim();
    if t.is_empty() {
        return None;
    }
    let head = t.split([':', '：']).next().unwrap_or(t).trim();
    TARTARUS_SUPPORT_AFFIXES
        .iter()
        .find(|e| e.name == head || e.name == t || t.contains(e.effect))
}

pub fn expand_support_affix_line(text: &str) -> String {
    let t = text.trim();
    if let Some(entry) = find_support_affix(t) {
        if !t.contains(':') && !t.contains('：') {
            return entry.formatted_line();
        }
    }
    t.to_string()
}

fn normalize_skill_base_name(name: &str) -> &str {
    let s = name.trim();
    for suffix in ["Ⅰ", "Ⅱ", "Ⅲ", "I", "II", "III"] {
        if let Some(stripped) = s.strip_suffix(suffix) {
            return stripped.trim();
        }
    }
    s
}

pub fn find_tartarus_skill(name: &str, is_origin: bool) -> Option<&'static TartarusSkillEntry> {
    let base = normalize_skill_base_name(name);
    if base.is_empty() {
        return None;
    }
    let list = if is_origin {
        ORIGIN_TARTARUS_SKILLS
    } else {
        TARTARUS_SKILLS
    };
    list.iter().find(|e| {
        e.name == base
            || e.name
                .strip_prefix("塔羅斯：")
                .or_else(|| e.name.strip_prefix("始源塔羅斯："))
                == Some(base)
    })
}

pub fn find_skill_icon_by_name(name: &str) -> Option<&'static str> {
    let base = normalize_skill_base_name(name);
    if base.is_empty() {
        return None;
    }
    let prefer_origin = base.starts_with("始源");
    if prefer_origin {
        if let Some(e) = find_tartarus_skill(base, true) {
            return Some(e.icon_file);
        }
    }
    find_tartarus_skill(base, false)
        .or_else(|| find_tartarus_skill(base, true))
        .map(|e| e.icon_file)
}

/// 讀取內嵌於執行檔內的追隨者／塔羅斯技能圖示原始位元組（49 張 TLIDB 官方 `.webp`）
pub fn follower_icon_bytes(filename: &str) -> Option<&'static [u8]> {
    Some(match filename {
        // 4 張追隨者頭像
        "UI_mercenary_headicon_langnv_Icon1_112.webp" => include_bytes!("../assets/followers/icons/UI_mercenary_headicon_langnv_Icon1_112.webp"),
        "UI_mercenary_headicon_mengmaxiang_Icon1_112.webp" => include_bytes!("../assets/followers/icons/UI_mercenary_headicon_mengmaxiang_Icon1_112.webp"),
        "UI_mercenary_headicon_shunan_Icon1_112.webp" => include_bytes!("../assets/followers/icons/UI_mercenary_headicon_shunan_Icon1_112.webp"),
        "UI_mercenary_headicon_cishi_Icon1_112.webp" => include_bytes!("../assets/followers/icons/UI_mercenary_headicon_cishi_Icon1_112.webp"),
        // 27 張塔羅斯技能
        "UI_Skill_AncestralCry_mercenary_Icon_128.webp" => include_bytes!("../assets/followers/icons/UI_Skill_AncestralCry_mercenary_Icon_128.webp"),
        "UI_Skill_Bang_mercenary_Icon_128.webp" => include_bytes!("../assets/followers/icons/UI_Skill_Bang_mercenary_Icon_128.webp"),
        "UI_Skill_BlackHole_mercenary_Icon_128.webp" => include_bytes!("../assets/followers/icons/UI_Skill_BlackHole_mercenary_Icon_128.webp"),
        "UI_Skill_Blink_mercenary_Icon_128.webp" => include_bytes!("../assets/followers/icons/UI_Skill_Blink_mercenary_Icon_128.webp"),
        "UI_Skill_ComboBattleCry_mercenary_Icon_128.webp" => include_bytes!("../assets/followers/icons/UI_Skill_ComboBattleCry_mercenary_Icon_128.webp"),
        "UI_Skill_ConeOfCold_mercenary_Icon_128.webp" => include_bytes!("../assets/followers/icons/UI_Skill_ConeOfCold_mercenary_Icon_128.webp"),
        "UI_Skill_CutForward_mercenary_Icon_128.webp" => include_bytes!("../assets/followers/icons/UI_Skill_CutForward_mercenary_Icon_128.webp"),
        "UI_Skill_DoubleStab_mercenary_Icon_128.webp" => include_bytes!("../assets/followers/icons/UI_Skill_DoubleStab_mercenary_Icon_128.webp"),
        "UI_Skill_FocusedStrike_mercenary_Icon_128.webp" => include_bytes!("../assets/followers/icons/UI_Skill_FocusedStrike_mercenary_Icon_128.webp"),
        "UI_Skill_FollowStar_mercenary_Icon_128.webp" => include_bytes!("../assets/followers/icons/UI_Skill_FollowStar_mercenary_Icon_128.webp"),
        "UI_Skill_FrostSlash_mercenary_Icon_128.webp" => include_bytes!("../assets/followers/icons/UI_Skill_FrostSlash_mercenary_Icon_128.webp"),
        "UI_Skill_FrostStab_mercenary_Icon_128.webp" => include_bytes!("../assets/followers/icons/UI_Skill_FrostStab_mercenary_Icon_128.webp"),
        "UI_Skill_IceArea_mercenary_Icon_128.webp" => include_bytes!("../assets/followers/icons/UI_Skill_IceArea_mercenary_Icon_128.webp"),
        "UI_Skill_IceBlink_mercenary_Icon_128.webp" => include_bytes!("../assets/followers/icons/UI_Skill_IceBlink_mercenary_Icon_128.webp"),
        "UI_Skill_Leapslam_mercenary_Icon_128.webp" => include_bytes!("../assets/followers/icons/UI_Skill_Leapslam_mercenary_Icon_128.webp"),
        "UI_Skill_LightningStab_mercenary_Icon_128.webp" => include_bytes!("../assets/followers/icons/UI_Skill_LightningStab_mercenary_Icon_128.webp"),
        "UI_Skill_Nethergrasp_mercenary_Icon_128.webp" => include_bytes!("../assets/followers/icons/UI_Skill_Nethergrasp_mercenary_Icon_128.webp"),
        "UI_Skill_QuicklyPhantom_mercenary_Icon_128.webp" => include_bytes!("../assets/followers/icons/UI_Skill_QuicklyPhantom_mercenary_Icon_128.webp"),
        "UI_Skill_RageCry_mercenary_Icon_128.webp" => include_bytes!("../assets/followers/icons/UI_Skill_RageCry_mercenary_Icon_128.webp"),
        "UI_Skill_shengmingyaoshui_mercenary_Icon_128.webp" => include_bytes!("../assets/followers/icons/UI_Skill_shengmingyaoshui_mercenary_Icon_128.webp"),
        "UI_Skill_SplitSpear_mercenary_Icon_128.webp" => include_bytes!("../assets/followers/icons/UI_Skill_SplitSpear_mercenary_Icon_128.webp"),
        "UI_Skill_StarExplosion_mercenary_Icon_128.webp" => include_bytes!("../assets/followers/icons/UI_Skill_StarExplosion_mercenary_Icon_128.webp"),
        "UI_Skill_ThunderStorm_mercenary_Icon_128.webp" => include_bytes!("../assets/followers/icons/UI_Skill_ThunderStorm_mercenary_Icon_128.webp"),
        "UI_Skill_ThunderstormRay_Icon_128.webp" => include_bytes!("../assets/followers/icons/UI_Skill_ThunderstormRay_Icon_128.webp"),
        "UI_Skill_Torrent_mercenary_Icon_128.webp" => include_bytes!("../assets/followers/icons/UI_Skill_Torrent_mercenary_Icon_128.webp"),
        "UI_Skill_ViperStab_mercenary_Icon_128.webp" => include_bytes!("../assets/followers/icons/UI_Skill_ViperStab_mercenary_Icon_128.webp"),
        "UI_Skill_WildCry_mercenary_Icon_128.webp" => include_bytes!("../assets/followers/icons/UI_Skill_WildCry_mercenary_Icon_128.webp"),
        // 18 張始源塔羅斯技能
        "UI_Skill_BlackHole_mercenary_Fuwen_Icon_128.webp" => include_bytes!("../assets/followers/icons/UI_Skill_BlackHole_mercenary_Fuwen_Icon_128.webp"),
        "UI_Skill_BurningWave_mercenary_Fuwen_Icon_128.webp" => include_bytes!("../assets/followers/icons/UI_Skill_BurningWave_mercenary_Fuwen_Icon_128.webp"),
        "UI_Skill_DesperateFormation_mercenary_Fuwen_Icon_128.webp" => include_bytes!("../assets/followers/icons/UI_Skill_DesperateFormation_mercenary_Fuwen_Icon_128.webp"),
        "UI_Skill_EvilChain_mercenary_Fuwen_Icon_128.webp" => include_bytes!("../assets/followers/icons/UI_Skill_EvilChain_mercenary_Fuwen_Icon_128.webp"),
        "UI_Skill_Fireball_mercenary_Fuwen_Icon_128.webp" => include_bytes!("../assets/followers/icons/UI_Skill_Fireball_mercenary_Fuwen_Icon_128.webp"),
        "UI_Skill_FirePile_mercenary_Fuwen_Icon_128.webp" => include_bytes!("../assets/followers/icons/UI_Skill_FirePile_mercenary_Fuwen_Icon_128.webp"),
        "UI_Skill_FocusedStrike_mercenary_Fuwen_Icon_128.webp" => include_bytes!("../assets/followers/icons/UI_Skill_FocusedStrike_mercenary_Fuwen_Icon_128.webp"),
        "UI_Skill_FrostStab_mercenary_Fuwen_Icon_128.webp" => include_bytes!("../assets/followers/icons/UI_Skill_FrostStab_mercenary_Fuwen_Icon_128.webp"),
        "UI_Skill_IceShield_mercenary_Fuwen_Icon_128.webp" => include_bytes!("../assets/followers/icons/UI_Skill_IceShield_mercenary_Fuwen_Icon_128.webp"),
        "UI_Skill_Iceshot_mercenary_Fuwen_Icon_128.webp" => include_bytes!("../assets/followers/icons/UI_Skill_Iceshot_mercenary_Fuwen_Icon_128.webp"),
        "UI_Skill_RageCry_mercenary_Fuwen_Icon_128.webp" => include_bytes!("../assets/followers/icons/UI_Skill_RageCry_mercenary_Fuwen_Icon_128.webp"),
        "UI_Skill_ShadowDash_mercenary_Fuwen_Icon_128.webp" => include_bytes!("../assets/followers/icons/UI_Skill_ShadowDash_mercenary_Fuwen_Icon_128.webp"),
        "UI_Skill_ShootFetters_mercenary_Fuwen_Icon_128.webp" => include_bytes!("../assets/followers/icons/UI_Skill_ShootFetters_mercenary_Fuwen_Icon_128.webp"),
        "UI_Skill_SoulStealArea_mercenary_Fuwen_Icon_128.webp" => include_bytes!("../assets/followers/icons/UI_Skill_SoulStealArea_mercenary_Fuwen_Icon_128.webp"),
        "UI_Skill_ThunderSlash_mercenary_Fuwen_Icon_128.webp" => include_bytes!("../assets/followers/icons/UI_Skill_ThunderSlash_mercenary_Fuwen_Icon_128.webp"),
        "UI_Skill_ViolentSweep_mercenary_Fuwen_Icon_128.webp" => include_bytes!("../assets/followers/icons/UI_Skill_ViolentSweep_mercenary_Fuwen_Icon_128.webp"),
        "UI_Skill_WhirlingBlade_mercenary_Fuwen_Icon_128.webp" => include_bytes!("../assets/followers/icons/UI_Skill_WhirlingBlade_mercenary_Fuwen_Icon_128.webp"),
        "UI_Skill_WildCry_mercenary_Fuwen_Icon_128.webp" => include_bytes!("../assets/followers/icons/UI_Skill_WildCry_mercenary_Fuwen_Icon_128.webp"),
        _ => return None,
    })
}

/// 單個可安裝的塔羅斯／始源塔羅斯技能槽位
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TartarusSkillSlot {
    #[serde(default)]
    pub skill_name: String,
    #[serde(default)]
    pub is_origin: bool,
    /// 最多 3 格輔助／歷練詞條
    #[serde(default = "default_support_slots")]
    pub supports: Vec<String>,
}

fn default_support_slots() -> Vec<String> {
    vec![String::new(), String::new(), String::new()]
}

fn default_exclusive_support_slots() -> Vec<String> {
    vec![String::new(), String::new()]
}

/// 掛載於 `BuildContext` 上的追隨者構築狀態
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FollowerSetup {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub letter_id: String,
    #[serde(default)]
    pub rarity: FollowerRarity,
    /// 固有／初始技能名稱（可於該追隨者可用的非始源塔羅斯技能中選取；不可歷練）
    #[serde(default)]
    pub exclusive_skill: String,
    /// 固有／初始技能最多 2 條輔助詞條（不可歷練）
    #[serde(default = "default_exclusive_support_slots")]
    pub exclusive_supports: Vec<String>,
    /// 最多 2 個可安裝主動技能槽位（普通=0 / 魔法=1 / 稀有以上=2；最多 1 個始源技能）
    #[serde(default)]
    pub installed_skills: [TartarusSkillSlot; 2],
    /// 玩家手動貼上補充的追隨者詞條（每行一條，同樣經過主語過濾）
    #[serde(default)]
    pub custom_affix_text: String,
    /// 右側「生效開關」各放行詞條的啟用狀態（key -> enabled）
    #[serde(default)]
    pub active_conditions: BTreeMap<String, bool>,
    /// C 類可疊層詞條的目前層數（key -> stacks）
    #[serde(default)]
    pub stack_counts: BTreeMap<String, u32>,
}

impl Default for FollowerSetup {
    fn default() -> Self {
        Self {
            enabled: false,
            letter_id: "396532".to_string(),
            rarity: FollowerRarity::Supreme,
            exclusive_skill: "塔羅斯：裂相電矢".to_string(),
            exclusive_supports: default_exclusive_support_slots(),
            installed_skills: [TartarusSkillSlot::default(), TartarusSkillSlot::default()],
            custom_affix_text: String::new(),
            active_conditions: BTreeMap::new(),
            stack_counts: BTreeMap::new(),
        }
    }
}

impl FollowerSetup {
    /// 依據選中的引薦信套用預設稀有度與固有專屬技能
    pub fn apply_letter(&mut self, entry: &FollowerLetterEntry) {
        let prev_arch = self.active_letter().map(|l| l.archetype);
        self.letter_id = entry.id.to_string();
        self.exclusive_skill = entry.exclusive_skill.to_string();
        if prev_arch != Some(entry.archetype) {
            // 切換追隨者原型時，清理已不再相容的已安裝技能
            for slot in &mut self.installed_skills {
                if let Some(sk) = find_tartarus_skill(&slot.skill_name, slot.is_origin) {
                    if !sk.can_be_used_by(entry.archetype) {
                        slot.skill_name.clear();
                    }
                }
            }
        }
        if entry.is_supreme {
            self.rarity = FollowerRarity::Supreme;
        } else if self.rarity == FollowerRarity::Supreme {
            self.rarity = FollowerRarity::Rare;
        }
    }

    pub fn active_letter(&self) -> Option<&'static FollowerLetterEntry> {
        find_follower_letter(&self.letter_id)
    }

    /// 當前稀有度解鎖的可安裝主動技能槽位數（0 / 1 / 2）
    pub fn unlocked_installable_slots(&self) -> usize {
        self.rarity.max_installable_slots()
    }

    /// 檢查另一個可安裝槽位是否已佔用「始源塔羅斯」名額（全場最多 1 個）
    pub fn other_slot_is_origin(&self, idx: usize) -> bool {
        self.installed_skills
            .iter()
            .enumerate()
            .any(|(i, s)| i != idx && s.is_origin && !s.skill_name.trim().is_empty())
    }

    /// 讀取單條放行詞條的生效開關狀態
    pub fn is_condition_enabled(&self, key: &str, default_on: bool) -> bool {
        *self.active_conditions.get(key).unwrap_or(&default_on)
    }
}

/// 經過主語過濾與 5 類分組後的審計結果（供 UI 與計算管線共用）
#[derive(Debug, Clone, Default)]
pub struct FollowerAffixAudit {
    pub allowed_for_player: Vec<String>,
    pub blocked_follower_only: Vec<String>,
    pub permanent_auras: Vec<String>,
    pub conditional_buffs: Vec<String>,
    pub stackables: Vec<(String, StackSliderSpec)>,
    pub mechanic_grants: Vec<String>,
}

/// 收集目前追隨者設定的所有詞條，並嚴格執行主語過濾與 5 類分組（未啟用時仍回傳清單供 UI 預覽）。
pub fn audit_follower_affixes(setup: &FollowerSetup) -> FollowerAffixAudit {
    let mut audit = FollowerAffixAudit::default();

    let mut raw_lines: Vec<String> = Vec::new();
    if let Some(letter) = setup.active_letter() {
        for &line in letter.affix_lines {
            raw_lines.push(line.to_string());
        }
    }

    if let Some(excl) = find_tartarus_skill(&setup.exclusive_skill, false) {
        for &line in excl.player_affix_lines {
            raw_lines.push(line.to_string());
        }
    }
    for sup in setup.exclusive_supports.iter().take(2) {
        let trimmed = sup.trim();
        if !trimmed.is_empty() {
            raw_lines.push(expand_support_affix_line(trimmed));
        }
    }

    let unlocked = setup.unlocked_installable_slots();
    for slot in setup.installed_skills.iter().take(unlocked) {
        if let Some(skill) = find_tartarus_skill(&slot.skill_name, slot.is_origin) {
            for &line in skill.player_affix_lines {
                raw_lines.push(line.to_string());
            }
        }
        for sup in slot.supports.iter().take(3) {
            let trimmed = sup.trim();
            if !trimmed.is_empty() {
                raw_lines.push(expand_support_affix_line(trimmed));
            }
        }
    }

    for line in setup.custom_affix_text.lines() {
        let trimmed = line.trim();
        if !trimmed.is_empty() {
            raw_lines.push(trimmed.to_string());
        }
    }

    for line in raw_lines {
        let cls = classify_follower_category(&line);
        match cls.category {
            AffixCategory::FollowerOnly => audit.blocked_follower_only.push(line),
            AffixCategory::PermanentAura => {
                audit.allowed_for_player.push(line.clone());
                audit.permanent_auras.push(line);
            }
            AffixCategory::ConditionalBuff => {
                audit.allowed_for_player.push(line.clone());
                audit.conditional_buffs.push(line);
            }
            AffixCategory::Stackable => {
                // 加入 allowed_for_player 維持 UI 計數與摺疊外框顯示，實際計算於 active_player_calc_lines 改走 stackables 滑桿邏輯
                audit.allowed_for_player.push(line.clone());
                let spec = cls.stack_spec.unwrap_or(StackSliderSpec {
                    default_val: 1,
                    max_val: 10,
                    unit: "層",
                });
                audit.stackables.push((line, spec));
            }
            AffixCategory::MechanicGrant => {
                audit.allowed_for_player.push(line.clone());
                audit.mechanic_grants.push(line);
            }
        }
    }

    let has_arcane_circle = setup
        .installed_skills
        .iter()
        .take(unlocked)
        .any(|s| s.is_origin && normalize_skill_base_name(&s.skill_name) == "始源塔羅斯：秘法陣");
    let has_mystic_cap_plus2 = setup
        .installed_skills
        .iter()
        .take(unlocked)
        .flat_map(|s| s.supports.iter().take(3))
        .any(|sup| sup.contains("咒力充盈") || sup.contains("+2 秘源擴散上限"));

    if has_arcane_circle {
        let cap = if has_mystic_cap_plus2 { 6 } else { 4 };
        audit.stackables.push((
            MYSTIC_SPREAD_STACK_KEY.to_string(),
            StackSliderSpec {
                default_val: cap,
                max_val: cap,
                unit: "層",
            },
        ));
    }

    let has_ice_shot = setup
        .installed_skills
        .iter()
        .take(unlocked)
        .any(|s| s.is_origin && normalize_skill_base_name(&s.skill_name) == "始源塔羅斯：寒冰射擊");
    let has_proj_amp_cap_plus10 = setup
        .installed_skills
        .iter()
        .take(unlocked)
        .flat_map(|s| s.supports.iter().take(3))
        .any(|sup| sup.contains("深層積累") || sup.contains("+10 投射物增效層數上限"));

    if has_ice_shot {
        let cap = if has_proj_amp_cap_plus10 { 50 } else { 40 };
        audit.stackables.push((
            PROJ_AMP_STACK_KEY.to_string(),
            StackSliderSpec {
                default_val: cap,
                max_val: cap,
                unit: "層",
            },
        ));
    }

    audit
}

pub const MYSTIC_SPREAD_STACK_KEY: &str = "秘源擴散（每層額外 +14% 法術傷害）";
pub const PROJ_AMP_STACK_KEY: &str = "投射物增效（每層額外 +1.4% 投射物傷害·疊乘）";

pub fn follower_has_glacial_trajectory(setup: &FollowerSetup) -> bool {
    let unlocked = setup.unlocked_installable_slots();
    setup
        .installed_skills
        .iter()
        .take(unlocked)
        .flat_map(|s| s.supports.iter().take(3))
        .any(|sup| sup.contains("極寒彈道") || sup.contains("每層額外+0.4% 冰冷傷害"))
}

/// 將單條已放行的追隨者詞條推理解析為計算引擎可直接讀取的標準詞條。
/// 若該詞條屬於機制標記或尚未對應數值桶位，則保留去掉前綴後的原文供 `collect_text_block` 嘗試解析。
pub fn translate_follower_line_to_calc_lines(line: &str) -> Vec<String> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let body = trimmed
        .split_once([':', '：'])
        .map(|(_, rest)| rest.trim())
        .unwrap_or(trimmed);

    let mut out: Vec<String> = Vec::new();

    if body.contains("法術激進效果") {
        if body.contains("+50%") {
            out.push("+50% 法術激進效果".to_string());
        } else {
            out.push(body.to_string());
        }
    }
    if body.contains("擁有法術激進") || body.contains("獲得法術激進") {
        out.push("擁有法術激進".to_string());
    }
    if body.contains("聚能祝福") {
        out.push("獲得 3 層聚能祝福".to_string());
    }
    if body.contains("堅韌祝福") {
        out.push("獲得 3 層堅韌祝福".to_string());
    }
    if body.contains("獲得迅捷") {
        out.push("擁有迅捷".to_string());
    }
    if body.contains("+30% 傷害") {
        out.push("+30% 傷害".to_string());
    }
    if body.contains("+1600 護甲值") {
        out.push("+1600 護甲值".to_string());
    }
    if body.contains("+1600 閃避值") {
        out.push("+1600 閃避值".to_string());
    }
    if body.contains("+15% 護盾充能速度") {
        out.push("+15% 護盾充能速度".to_string());
    }
    if body.contains("+15% 生命自然恢復速度") {
        out.push("+15% 生命自然恢復速度".to_string());
    }
    if body.contains("-5% 元素抗性") {
        out.push("-5% 敵人元素抗性".to_string());
    }
    if body.contains("額外+12% 受到的持續傷害") || body.contains("額外 +12% 受到的持續傷害") {
        out.push("敵人額外 +12% 受到的持續傷害".to_string());
    }
    if body.contains("每有一種異常狀態") && body.contains("額外+2% 受到的傷害") {
        // 保守基準：至少視為 1 種異常狀態，避免在未知 BD 異常數時虛報 DPS
        out.push("敵人額外 +2% 受到的傷害".to_string());
    }
    if body.contains("每擁有1 層任意祝福") && body.contains("+6% 傷害") {
        // 保守基準：至少視為 1 層祝福
        out.push("+6% 傷害".to_string());
    }
    if body.contains("+20% 玩家的麻痺效果") {
        out.push("+20% 麻痺效果".to_string());
    }
    if body.contains("+75% 玩家的邪祟效果") {
        out.push("+75% 邪祟效果".to_string());
    }
    if body.contains("+20% 玩家和追隨者的控制類狀態效果") {
        out.push("+20% 控制類狀態效果".to_string());
    }
    if body.contains("淘汰生命低於8% 的敵人") {
        out.push("淘汰生命低於 8% 的敵人".to_string());
    }

    if out.is_empty() {
        out.push(body.to_string());
    }
    out
}

pub fn follower_stackable_calc_and_preview(
    key: &str,
    stacks: u32,
    max_val: u32,
    has_glacial: bool,
) -> (Vec<String>, Option<String>) {
    if stacks == 0 {
        return (Vec::new(), None);
    }
    let s = stacks as f64;
    if key == MYSTIC_SPREAD_STACK_KEY {
        let bonus_pct = s * 14.0;
        return (
            vec![format!("額外 +{bonus_pct:.0}% 法術傷害")],
            Some(format!("當前 {stacks} / {max_val} 層 → 額外 +{bonus_pct:.0}% 法術傷害")),
        );
    }
    if key == PROJ_AMP_STACK_KEY {
        let proj_more_pct = (1.014_f64.powi(stacks as i32) - 1.0) * 100.0;
        let mut lines = vec![format!("額外 +{proj_more_pct:.1}% 投射物傷害")];
        let preview = if has_glacial {
            let cold_more_pct = (1.004_f64.powi(stacks as i32) - 1.0) * 100.0;
            lines.push(format!("額外 +{cold_more_pct:.1}% 冰冷傷害"));
            format!("當前 {stacks} / {max_val} 層 → 額外 +{proj_more_pct:.1}% 投射物傷害 · 額外 +{cold_more_pct:.1}% 冰冷傷害")
        } else {
            format!("當前 {stacks} / {max_val} 層 → 額外 +{proj_more_pct:.1}% 投射物傷害")
        };
        return (lines, Some(preview));
    }

    let body = key
        .split_once([':', '：'])
        .map(|(_, rest)| rest.trim())
        .unwrap_or(key);

    if body.contains("每有一種異常") || body.contains("異常催化") {
        // 疊乘每種異常 +2% 敵人承受傷害
        let pct = (1.02_f64.powi(stacks as i32) - 1.0) * 100.0;
        return (
            vec![format!("敵人額外 +{pct:.2}% 受到的傷害")],
            Some(format!("當前 {stacks} / {max_val} 種異常 → 敵人額外 +{pct:.2}% 受到的傷害")),
        );
    }
    if body.contains("每擁有1 層任意祝福") && body.contains("+6% 傷害") {
        let pct = s * 6.0;
        return (
            vec![format!("+{pct:.0}% 傷害")],
            Some(format!("當前 {stacks} / {max_val} 層祝福 → +{pct:.0}% 傷害")),
        );
    }
    if body.contains("凋零獲得額外效果") || body.contains("非腐蝕傷害（疊乘）") {
        // 非腐蝕傷害對比：簡化估算以 1.01^N 標記
        let pct = (1.01_f64.powi(stacks as i32) - 1.0) * 100.0;
        return (
            vec![format!("敵人額外 +{pct:.2}% 受到的非腐蝕傷害")],
            Some(format!("當前 {stacks} / {max_val} 層凋零 → 敵人額外 +{pct:.2}% 所受非腐蝕傷害")),
        );
    }
    if body.contains("每層+10% 技能範圍") || (body.contains("每層") && body.contains("技能範圍")) {
        let pct = s * 10.0;
        return (
            vec![format!("+{pct:.0}% 技能範圍")],
            Some(format!("當前 {stacks} / {max_val} 層 → +{pct:.0}% 技能範圍")),
        );
    }
    if body.contains("受到的法術傷害（疊乘）") {
        let pct = (1.05_f64.powi(stacks as i32) - 1.0) * 100.0;
        return (
            vec![format!("敵人額外 +{pct:.2}% 受到的法術傷害")],
            Some(format!("當前 {stacks} / {max_val} 層 → 敵人額外 +{pct:.2}% 受到的法術傷害")),
        );
    }
    if body.contains("額外 +10% 受到的傷害") && body.contains("最多疊加 5 層") {
        let pct = s * 10.0;
        return (
            vec![format!("敵人額外 +{pct:.0}% 受到的傷害")],
            Some(format!("當前 {stacks} / {max_val} 層 → 敵人額外 +{pct:.0}% 受到的傷害")),
        );
    }
    if body.contains("額外 +6% 攻擊傷害和攻擊造成的異常傷害") {
        let pct = s * 6.0;
        return (
            vec![format!("額外 +{pct:.0}% 攻擊傷害")],
            Some(format!("當前 {stacks} / {max_val} 層戰吼 → 額外 +{pct:.0}% 攻擊與異常傷害")),
        );
    }
    if body.contains("額外 +7% 斬擊傷害（疊乘）") {
        let pct = (1.07_f64.powi(stacks as i32) - 1.0) * 100.0;
        return (
            vec![format!("額外 +{pct:.1}% 傷害")],
            Some(format!("當前 {stacks} / {max_val} 層斬擊 → 額外 +{pct:.1}% 斬擊傷害")),
        );
    }
    if body.contains("額外 0.9% 幻影傷害（疊乘）") {
        let pct = (1.009_f64.powi(stacks as i32) - 1.0) * 100.0;
        return (
            vec![format!("額外 +{pct:.1}% 傷害")],
            Some(format!("當前 {stacks} / {max_val} 層幻影 → 額外 +{pct:.1}% 幻影傷害")),
        );
    }
    if body.contains("法術迸發施放的技能額外 +15% 傷害") {
        let pct = s * 15.0;
        return (
            vec![format!("額外 +{pct:.0}% 法術傷害")],
            Some(format!("當前 {stacks} / {max_val} 個哨衛 → 法術迸發額外 +{pct:.0}% 傷害")),
        );
    }
    if body.contains("收割時間") {
        let pct = s * 30.0;
        return (
            vec![format!("+{pct:.0}% 收割恢復速度")],
            Some(format!("當前 {stacks} / {max_val} 層 → +{pct:.0}% 收割時間/恢復")),
        );
    }
    if body.contains("臨時生命") {
        let pct = (s * 2.0).min(16.0);
        return (
            Vec::new(),
            Some(format!("當前 {stacks} / {max_val} 層 → +{pct:.0}% 臨時生命（僅戰時護盾參考）")),
        );
    }
    (Vec::new(), None)
}

/// 依 `setup.enabled` 與右欄個別開關 (`active_conditions`) 回傳實際送入傷害計算的詞條清單。
pub fn active_player_calc_lines(setup: &FollowerSetup) -> Vec<String> {
    if !setup.enabled {
        return Vec::new();
    }
    let audit = audit_follower_affixes(setup);
    let has_glacial = follower_has_glacial_trajectory(setup);
    let mut lines: Vec<String> = Vec::new();
    for line in audit.allowed_for_player {
        let cls = classify_follower_category(&line);
        if cls.category == AffixCategory::Stackable {
            continue;
        }
        let is_on = setup
            .active_conditions
            .get(&line)
            .copied()
            .unwrap_or(cls.default_on);
        if !is_on {
            continue;
        }
        lines.extend(translate_follower_line_to_calc_lines(&line));
    }

    for (key, spec) in audit.stackables {
        let default_on = key == MYSTIC_SPREAD_STACK_KEY || key == PROJ_AMP_STACK_KEY;
        let is_on = setup
            .active_conditions
            .get(&key)
            .copied()
            .unwrap_or(default_on);
        if !is_on {
            continue;
        }
        let stacks = setup
            .stack_counts
            .get(&key)
            .copied()
            .unwrap_or(spec.default_val)
            .min(spec.max_val);
        let (calc_lines, _) = follower_stackable_calc_and_preview(&key, stacks, spec.max_val, has_glacial);
        lines.extend(calc_lines);
    }

    lines
}
