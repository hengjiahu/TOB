use crate::assets::{MEMORY_ICON_DISCIPLINE, MEMORY_ICON_ORIGIN, MEMORY_ICON_PROGRESS};

/// 追憶復甦「新增基礎特性槽位 / 人造月亮」所解鎖的 Lv.1 額外追憶類型
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtraSlotMemoryKind {
    Origin,     // 本源的追憶 (Lv.45 基底)
    Discipline, // 守己的追憶 (Lv.60 基底)
    Progress,   // 奮進的追憶 (Lv.75 基底)
}

impl ExtraSlotMemoryKind {
    pub fn level(&self) -> u32 {
        match self {
            ExtraSlotMemoryKind::Origin => 45,
            ExtraSlotMemoryKind::Discipline => 60,
            ExtraSlotMemoryKind::Progress => 75,
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            ExtraSlotMemoryKind::Origin => "本源的追憶",
            ExtraSlotMemoryKind::Discipline => "守己的追憶",
            ExtraSlotMemoryKind::Progress => "奮進的追憶",
        }
    }

    pub fn icon_key(&self) -> &'static str {
        match self {
            ExtraSlotMemoryKind::Origin => MEMORY_ICON_ORIGIN,
            ExtraSlotMemoryKind::Discipline => MEMORY_ICON_DISCIPLINE,
            ExtraSlotMemoryKind::Progress => MEMORY_ICON_PROGRESS,
        }
    }
}

/// 復甦詞綴解鎖 Lv.1 額外追憶槽位的規格
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExtraSlotGrant {
    pub kind: ExtraSlotMemoryKind,
    /// 允許安裝的最高強化等級：30（稀有及以下）、40（卓越及以下）、50（至臻及以下）
    pub max_enhance_level: u32,
    /// 該槽位追憶的基礎屬性與隨機詞綴數值懲罰百分比（例如 -33.0, -58.0, -60.0）
    pub penalty_pct: f64,
    /// 是否為「人造月亮」詞綴（基礎特性達最高級時獲得額外詞綴）
    pub is_artificial_moon: bool,
}

impl ExtraSlotGrant {
    pub fn max_quality_label(&self) -> &'static str {
        match self.max_enhance_level {
            0..=29 => "魔法及以下",
            30..=39 => "稀有及以下",
            40..=49 => "卓越及以下",
            _ => "至臻及以下",
        }
    }
}

/// 單一條 TLIDB / 91TOB 追憶復甦詞綴（含一般復甦詞綴、額外槽位詞綴、通用月相與英雄專屬月相）
#[derive(Debug, Clone)]
pub struct MemoryRevivalAffix {
    pub id: &'static str,
    /// 階級：""（無）、"T0"（月相/傳奇）、"T1"、"T2"、"T3"
    pub tier: &'static str,
    /// 下拉選單精簡顯示標題
    pub title: &'static str,
    /// 編年史完整繁體中文詞綴效果說明
    pub description: &'static str,
    /// 進入傷害/屬性計算器的對應詞綴文本（依條件或常駐數值）
    pub calc_mod_text: &'static str,
    /// 若為英雄特性限定月相復甦詞，標註 (英雄名稱, 特性名稱)
    pub hero_filter: Option<(&'static str, &'static str)>,
    /// 若此復甦詞解鎖 Lv.1 基礎特性額外追憶槽位，提供槽位規則
    pub extra_slot: Option<ExtraSlotGrant>,
}

/// 根據索引安全取得復甦詞綴（超出範圍時回傳索引 0「無復甦詞綴」）
pub fn get_revival_affix(idx: usize) -> &'static MemoryRevivalAffix {
    TLIDB_REVIVAL_AFFIXES
        .get(idx)
        .unwrap_or(&TLIDB_REVIVAL_AFFIXES[0])
}

/// 取得對當前英雄與特性可用的復甦詞綴索引清單（永遠包含索引 0「無」＋通用詞綴＋該英雄專屬月相）
pub fn available_revival_indices(hero_name: &str, trait_name: &str) -> Vec<usize> {
    TLIDB_REVIVAL_AFFIXES
        .iter()
        .enumerate()
        .filter(|(_, a)| match a.hero_filter {
            None => true,
            Some((h, t)) => h == hero_name && t == trait_name,
        })
        .map(|(i, _)| i)
        .collect()
}

/// 編年史全量追憶復甦詞庫（依 TLIDB `Memory_Revival` 83 條詞庫 + 91TOB 結構整理）
pub const TLIDB_REVIVAL_AFFIXES: &[MemoryRevivalAffix] = &[
    // 0: 無復甦詞綴
    MemoryRevivalAffix {
        id: "none",
        tier: "",
        title: "（無復甦詞綴）",
        description: "",
        calc_mod_text: "",
        hero_filter: None,
        extra_slot: None,
    },
    // =========================================================================
    // 一、人造月亮（T0 特殊月相：解鎖 Lv.1 至臻及以下槽位 + 基礎特性滿級額外詞綴）
    // =========================================================================
    MemoryRevivalAffix {
        id: "moon_origin",
        tier: "T0",
        title: "[人造月亮：本源] 新增 Lv.1 本源槽位（至臻及以下，基礎/隨機 -60%）",
        description: "[人造月亮：本源] 基礎特性新增特殊追憶槽位，可以安裝至臻及以下品質的本源追憶，該槽位安裝的追憶，其基礎屬性和隨機詞綴數值減少 60%；基礎特性達到最高級會獲得額外詞綴",
        calc_mod_text: "",
        hero_filter: None,
        extra_slot: Some(ExtraSlotGrant {
            kind: ExtraSlotMemoryKind::Origin,
            max_enhance_level: 50,
            penalty_pct: -60.0,
            is_artificial_moon: true,
        }),
    },
    MemoryRevivalAffix {
        id: "moon_discipline",
        tier: "T0",
        title: "[人造月亮：守己] 新增 Lv.1 守己槽位（至臻及以下，基礎/隨機 -60%）",
        description: "[人造月亮：守己] 基礎特性新增特殊追憶槽位，可以安裝至臻及以下品質的守己追憶，該槽位安裝的追憶，其基礎屬性和隨機詞綴數值減少 60%；基礎特性達到最高級會獲得額外詞綴",
        calc_mod_text: "",
        hero_filter: None,
        extra_slot: Some(ExtraSlotGrant {
            kind: ExtraSlotMemoryKind::Discipline,
            max_enhance_level: 50,
            penalty_pct: -60.0,
            is_artificial_moon: true,
        }),
    },
    MemoryRevivalAffix {
        id: "moon_progress",
        tier: "T0",
        title: "[人造月亮：奮進] 新增 Lv.1 奮進槽位（至臻及以下，基礎/隨機 -60%）",
        description: "[人造月亮：奮進] 基礎特性新增特殊追憶槽位，可以安裝至臻及以下品質的奮進追憶，該槽位安裝的追憶，其基礎屬性和隨機詞綴數值減少 60%；基礎特性達到最高級會獲得額外詞綴",
        calc_mod_text: "",
        hero_filter: None,
        extra_slot: Some(ExtraSlotGrant {
            kind: ExtraSlotMemoryKind::Progress,
            max_enhance_level: 50,
            penalty_pct: -60.0,
            is_artificial_moon: true,
        }),
    },
    // =========================================================================
    // 二、基礎特性新增額外追憶槽位（T1 卓越及以下 -58% / T2 稀有及以下 -33%）
    // =========================================================================
    MemoryRevivalAffix {
        id: "slot_origin_t1",
        tier: "T1",
        title: "基礎特性新增槽位：卓越及以下本源追憶（基礎/隨機 -58%）",
        description: "基礎特性新增基礎特性槽位，可以安裝卓越及以下品質的本源追憶，該槽位安裝的追憶，其基礎屬性和隨機詞綴數值 -58%（範圍 -60% ~ -55%）",
        calc_mod_text: "",
        hero_filter: None,
        extra_slot: Some(ExtraSlotGrant {
            kind: ExtraSlotMemoryKind::Origin,
            max_enhance_level: 40,
            penalty_pct: -58.0,
            is_artificial_moon: false,
        }),
    },
    MemoryRevivalAffix {
        id: "slot_origin_t2",
        tier: "T2",
        title: "基礎特性新增槽位：稀有及以下本源追憶（基礎/隨機 -33%）",
        description: "基礎特性新增基礎特性槽位，可以安裝稀有及以下品質的本源追憶，該槽位安裝的追憶，其基礎屬性和隨機詞綴數值 -33%（範圍 -35% ~ -30%）",
        calc_mod_text: "",
        hero_filter: None,
        extra_slot: Some(ExtraSlotGrant {
            kind: ExtraSlotMemoryKind::Origin,
            max_enhance_level: 30,
            penalty_pct: -33.0,
            is_artificial_moon: false,
        }),
    },
    MemoryRevivalAffix {
        id: "slot_discipline_t1",
        tier: "T1",
        title: "基礎特性新增槽位：卓越及以下守己追憶（基礎/隨機 -58%）",
        description: "基礎特性新增基礎特性槽位，可以安裝卓越及以下品質的守己追憶，該槽位安裝的追憶，其基礎屬性和隨機詞綴數值 -58%（範圍 -60% ~ -55%）",
        calc_mod_text: "",
        hero_filter: None,
        extra_slot: Some(ExtraSlotGrant {
            kind: ExtraSlotMemoryKind::Discipline,
            max_enhance_level: 40,
            penalty_pct: -58.0,
            is_artificial_moon: false,
        }),
    },
    MemoryRevivalAffix {
        id: "slot_discipline_t2",
        tier: "T2",
        title: "基礎特性新增槽位：稀有及以下守己追憶（基礎/隨機 -33%）",
        description: "基礎特性新增基礎特性槽位，可以安裝稀有及以下品質的守己追憶，該槽位安裝的追憶，其基礎屬性和隨機詞綴數值 -33%（範圍 -35% ~ -30%）",
        calc_mod_text: "",
        hero_filter: None,
        extra_slot: Some(ExtraSlotGrant {
            kind: ExtraSlotMemoryKind::Discipline,
            max_enhance_level: 30,
            penalty_pct: -33.0,
            is_artificial_moon: false,
        }),
    },
    MemoryRevivalAffix {
        id: "slot_progress_t1",
        tier: "T1",
        title: "基礎特性新增槽位：卓越及以下奮進追憶（基礎/隨機 -58%）",
        description: "基礎特性新增基礎特性槽位，可以安裝卓越及以下品質的奮進追憶，該槽位安裝的追憶，其基礎屬性和隨機詞綴數值 -58%（範圍 -60% ~ -55%）",
        calc_mod_text: "",
        hero_filter: None,
        extra_slot: Some(ExtraSlotGrant {
            kind: ExtraSlotMemoryKind::Progress,
            max_enhance_level: 40,
            penalty_pct: -58.0,
            is_artificial_moon: false,
        }),
    },
    MemoryRevivalAffix {
        id: "slot_progress_t2",
        tier: "T2",
        title: "基礎特性新增槽位：稀有及以下奮進追憶（基礎/隨機 -33%）",
        description: "基礎特性新增基礎特性槽位，可以安裝稀有及以下品質的奮進追憶，該槽位安裝的追憶，其基礎屬性和隨機詞綴數值 -33%（範圍 -35% ~ -30%）",
        calc_mod_text: "",
        hero_filter: None,
        extra_slot: Some(ExtraSlotGrant {
            kind: ExtraSlotMemoryKind::Progress,
            max_enhance_level: 30,
            penalty_pct: -33.0,
            is_artificial_moon: false,
        }),
    },
    // =========================================================================
    // 三、通用復甦詞綴（編年史 10 組 × T1/T2/T3）
    // =========================================================================
    MemoryRevivalAffix {
        id: "all_attr_t1",
        tier: "T1",
        title: "-20% 全屬性 / +99 全屬性",
        description: "-20% 全屬性；+(98–100) 全屬性",
        calc_mod_text: "-20% 全屬性\n+99 全屬性",
        hero_filter: None,
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "all_attr_t2",
        tier: "T2",
        title: "-15% 全屬性 / +74 全屬性",
        description: "-15% 全屬性；+(72–75) 全屬性",
        calc_mod_text: "-15% 全屬性\n+74 全屬性",
        hero_filter: None,
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "all_attr_t3",
        tier: "T3",
        title: "-10% 全屬性 / +49 全屬性",
        description: "-10% 全屬性；+(47–50) 全屬性",
        calc_mod_text: "-10% 全屬性\n+49 全屬性",
        hero_filter: None,
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "minion_drain_t1",
        tier: "T1",
        title: "每秒失 50 血 80 盾；血/盾≥50% 額外 +25% 召喚物傷害",
        description: "每秒失去 50 點生命和 80 點護盾；生命或護盾大於等於 50% 時，額外 +(24–25)% 召喚物傷害",
        calc_mod_text: "額外 +25% 召喚物傷害",
        hero_filter: None,
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "minion_drain_t2",
        tier: "T2",
        title: "每秒失 30 血 50 盾；血/盾≥50% 額外 +19% 召喚物傷害",
        description: "每秒失去 30 點生命和 50 點護盾；生命或護盾大於等於 50% 時，額外 +(18–20)% 召喚物傷害",
        calc_mod_text: "額外 +19% 召喚物傷害",
        hero_filter: None,
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "minion_drain_t3",
        tier: "T3",
        title: "每秒失 15 血 30 盾；血/盾≥50% 額外 +14% 召喚物傷害",
        description: "每秒失去 15 點生命和 30 點護盾；生命或護盾大於等於 50% 時，額外 +(13–15)% 召喚物傷害",
        calc_mod_text: "額外 +14% 召喚物傷害",
        hero_filter: None,
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "core_atk_dd_t1",
        tier: "T1",
        title: "核心攻擊 +2% 攻速(6層)；滿層每第 4 次必雙倍傷害",
        description: "最近每施放一次核心攻擊技能，+2% 攻擊速度，上限 6 層；滿層時，每施放第 4 次核心攻擊技能，該次技能必定造成雙倍傷害（哨衛和引導技能除外）",
        calc_mod_text: "+12% 攻擊速度\n+25% 雙倍傷害機率",
        hero_filter: None,
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "core_atk_dd_t2",
        tier: "T2",
        title: "核心攻擊 +2% 攻速(6層)；滿層每第 6 次必雙倍傷害",
        description: "最近每施放一次核心攻擊技能，+2% 攻擊速度，上限 6 層；滿層時，每施放第 6 次核心攻擊技能，該次技能必定造成雙倍傷害（哨衛和引導技能除外）",
        calc_mod_text: "+12% 攻擊速度\n+16.7% 雙倍傷害機率",
        hero_filter: None,
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "core_atk_dd_t3",
        tier: "T3",
        title: "核心攻擊 +1% 攻速(6層)；滿層每第 6 次必雙倍傷害",
        description: "最近每施放一次核心攻擊技能，+1% 攻擊速度，上限 6 層；滿層時，每施放第 6 次核心攻擊技能，該次技能必定造成雙倍傷害（哨衛和引導技能除外）",
        calc_mod_text: "+6% 攻擊速度\n+16.7% 雙倍傷害機率",
        hero_filter: None,
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "torment_reap_t1",
        tier: "T1",
        title: "折磨：額外 +4% 收割恢復速度；獲折磨回復 7% 已損血盾",
        description: "折磨獲得額外效果：額外 +4% 收割恢復速度；獲得折磨時，恢復 (6–7)% 已損生命和護盾，間隔 0.3 秒",
        calc_mod_text: "+4% 收割冷卻回復速度",
        hero_filter: None,
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "torment_reap_t2",
        tier: "T2",
        title: "折磨：額外 +3% 收割恢復速度；獲折磨回復 5% 已損血盾",
        description: "折磨獲得額外效果：額外 +3% 收割恢復速度；獲得折磨時，恢復 (4–5)% 已損生命和護盾，間隔 0.3 秒",
        calc_mod_text: "+3% 收割冷卻回復速度",
        hero_filter: None,
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "torment_reap_t3",
        tier: "T3",
        title: "折磨：額外 +2% 收割恢復速度；獲折磨回復 3% 已損血盾",
        description: "折磨獲得額外效果：額外 +2% 收割恢復速度；獲得折磨時，恢復 (2–3)% 已損生命和護盾，間隔 0.5 秒",
        calc_mod_text: "+2% 收割冷卻回復速度",
        hero_filter: None,
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "int_spell_crit_t1",
        tier: "T1",
        title: "每 1 點智慧 +1.4% 法術暴擊值（上限 +208%）",
        description: "每 1 點智慧，1.4% 法術暴擊值，上限 +(205–210)%",
        calc_mod_text: "每 1 點智慧，+1.4% 法術暴擊值，上限 +208%",
        hero_filter: None,
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "int_spell_crit_t2",
        tier: "T2",
        title: "每 1 點智慧 +1% 法術暴擊值（上限 +155%）",
        description: "每 1 點智慧，+1% 法術暴擊值，上限 +(148–160)%",
        calc_mod_text: "每 1 點智慧，+1% 法術暴擊值，上限 +155%",
        hero_filter: None,
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "int_spell_crit_t3",
        tier: "T3",
        title: "每 1 點智慧 +1% 法術暴擊值（上限 +105%）",
        description: "每 1 點智慧，+1% 法術暴擊值，上限 +(96–110)%",
        calc_mod_text: "每 1 點智慧，+1% 法術暴擊值，上限 +105%",
        hero_filter: None,
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "lightning_numbed_t1",
        tier: "T1",
        title: "每 10 次閃電傷害施 5 層麻痺；+5% 麻痺效果",
        description: "每造成 10 次閃電傷害，對周圍 10 米內的敵人施加 5 層麻痺，間隔 0.5 秒；+5% 麻痺效果",
        calc_mod_text: "",
        hero_filter: None,
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "lightning_numbed_t2",
        tier: "T2",
        title: "每 10 次閃電傷害施 1 層麻痺；+5% 麻痺效果",
        description: "每造成 10 次閃電傷害，對周圍 10 米內的敵人施加 1 層麻痺，間隔 0.5 秒；+(4–5)% 麻痺效果",
        calc_mod_text: "",
        hero_filter: None,
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "lightning_numbed_t3",
        tier: "T3",
        title: "每 10 次閃電傷害施 1 層麻痺；-10% 麻痺效果",
        description: "每造成 10 次閃電傷害，對周圍 10 米內的敵人施加 1 層麻痺，間隔 0.5 秒；-10% 麻痺效果",
        calc_mod_text: "",
        hero_filter: None,
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "frostbite_crit_t1",
        tier: "T1",
        title: "對冰結的敵人，+147 暴擊值",
        description: "對冰結的敵人，+(144–150) 暴擊值",
        calc_mod_text: "+147 暴擊值",
        hero_filter: None,
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "frostbite_crit_t2",
        tier: "T2",
        title: "對冰結的敵人，+107 暴擊值",
        description: "對冰結的敵人，+(104–110) 暴擊值",
        calc_mod_text: "+107 暴擊值",
        hero_filter: None,
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "frostbite_crit_t3",
        tier: "T3",
        title: "對冰結的敵人，+72 暴擊值",
        description: "對冰結的敵人，+(68–75) 暴擊值",
        calc_mod_text: "+72 暴擊值",
        hero_filter: None,
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "nearby_aggravate_t1",
        tier: "T1",
        title: "20 米內每名敵人 +19% 加劇效果（上限 +120%）",
        description: "周圍 20 米內每有一個敵人，+(18–20)% 加劇效果，上限 +120%",
        calc_mod_text: "",
        hero_filter: None,
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "nearby_aggravate_t2",
        tier: "T2",
        title: "20 米內每名敵人 +14% 加劇效果（上限 +90%）",
        description: "周圍 20 米內每有一個敵人，+(13–15)% 加劇效果，上限 +90%",
        calc_mod_text: "",
        hero_filter: None,
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "nearby_aggravate_t3",
        tier: "T3",
        title: "20 米內每名敵人 +9% 加劇效果（上限 +60%）",
        description: "周圍 20 米內每有一個敵人，+(8–10)% 加劇效果，上限 +60%",
        calc_mod_text: "",
        hero_filter: None,
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "trauma_armor_pen_t1",
        tier: "T1",
        title: "對創傷狀態的敵人，+19% 護甲減傷穿透",
        description: "對創傷狀態下的敵人，+(18–20)% 護甲減傷穿透",
        calc_mod_text: "+19% 護甲穿透",
        hero_filter: None,
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "trauma_armor_pen_t2",
        tier: "T2",
        title: "對創傷狀態的敵人，+14% 護甲減傷穿透",
        description: "對創傷狀態下的敵人，+(13–15)% 護甲減傷穿透",
        calc_mod_text: "+14% 護甲穿透",
        hero_filter: None,
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "trauma_armor_pen_t3",
        tier: "T3",
        title: "對創傷狀態的敵人，+9% 護甲減傷穿透",
        description: "對創傷狀態下的敵人，+(8–10)% 護甲減傷穿透",
        calc_mod_text: "+9% 護甲穿透",
        hero_filter: None,
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "erosion_wilt_t1",
        tier: "T1",
        title: "腐蝕傷害加成的 20% 作用於惡化傷害（上限 +40%）",
        description: "對腐蝕傷害加成的 20% 同樣作用於惡化傷害，上限 +40%",
        calc_mod_text: "",
        hero_filter: None,
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "erosion_wilt_t2",
        tier: "T2",
        title: "腐蝕傷害加成的 15% 作用於惡化傷害（上限 +29%）",
        description: "對腐蝕傷害加成的 15% 同樣作用於惡化傷害，上限 +(27–30)%",
        calc_mod_text: "",
        hero_filter: None,
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "erosion_wilt_t3",
        tier: "T3",
        title: "腐蝕傷害加成的 10% 作用於惡化傷害（上限 +19%）",
        description: "對腐蝕傷害加成的 10% 同樣作用於惡化傷害，上限 +(18–20)%",
        calc_mod_text: "",
        hero_filter: None,
        extra_slot: None,
    },
    // =========================================================================
    // 四、通用命名月相復甦詞綴（T0 特殊隨機詞綴）
    // =========================================================================
    MemoryRevivalAffix {
        id: "second_will",
        tier: "T0",
        title: "[第二意志的亂絮] 造傷時隨機施加控制狀態",
        description: "[第二意志的亂絮] 造成傷害時，隨機施加一種控制類狀態（冰封和擊退除外），且優先施加未施加的狀態，該效果有 1 秒間隔",
        calc_mod_text: "",
        hero_filter: None,
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "rainbow_reaction",
        tier: "T0",
        title: "[反作用力之虹] 溢出避免元素異常轉抗性上限/反轉敵抗",
        description: "[反作用力之虹] 每擁有 2% 溢出的避免元素異常機率，+0.7% 機率受到元素傷害時將元素抗性上限視為有效元素抗性；每擁有 2% 溢出的避免元素異常機率，+0.7% 機率造成元素傷害時使敵人元素抗性反轉",
        calc_mod_text: "",
        hero_filter: None,
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "night_falls",
        tier: "T0",
        title: "[夜幕將至] 異常持續 -50%；收割額外結算 35% 剩餘持續傷",
        description: "[夜幕將至] 額外 -50% 異常狀態持續時間；收割時，額外結算 35% 的剩餘總持續傷害，然後移除目標具有的所有持續傷害",
        calc_mod_text: "",
        hero_filter: None,
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "evo_cruelty",
        tier: "T0",
        title: "[過激進化論：暴虐] 魔靈之源 40% 加成作用於暴虐光環",
        description: "[過激進化論：暴虐] 對魔靈之源效果最終加成的 40% 同樣作用於暴虐的光環效果加成",
        calc_mod_text: "",
        hero_filter: None,
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "evo_spell_amp",
        tier: "T0",
        title: "[過激進化論：法術增幅] 魔靈之源 40% 加成作用於法術增幅",
        description: "[過激進化論：法術增幅] 對魔靈之源效果最終加成的 40% 同樣作用於法術增幅的光環效果加成",
        calc_mod_text: "",
        hero_filter: None,
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "evo_rad_order",
        tier: "T0",
        title: "[過激進化論：激進號令] 魔靈之源 40% 加成作用於激進號令",
        description: "[過激進化論：激進號令] 對魔靈之源效果最終加成的 40% 同樣作用於激進號令的光環效果加成",
        calc_mod_text: "",
        hero_filter: None,
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "evo_deep_pain",
        tier: "T0",
        title: "[過激進化論：深層苦痛] 魔靈之源 40% 加成作用於深層苦痛",
        description: "[過激進化論：深層苦痛] 對魔靈之源效果最終加成的 40% 同樣作用於深層苦痛的光環效果加成",
        calc_mod_text: "",
        hero_filter: None,
        extra_slot: None,
    },
    // =========================================================================
    // 五、全 28 英雄特性限定月相復甦詞綴（T0，依當前英雄與特性自動顯示）
    // =========================================================================
    MemoryRevivalAffix {
        id: "rehan1_hero_wit",
        tier: "T0",
        title: "[英雄的多謀]（怒火專屬）爆裂改為爆裂術並支援法術迸發",
        description: "[英雄的多謀] 爆裂更改為爆裂術，且允許啟動法術迸發；該特性中所有限定攻擊觸發的條件改為由擊中觸發；使用近戰生成怒氣改為使用技能時生成怒氣",
        calc_mod_text: "",
        hero_filter: Some(("狂人 雷恩", "怒火")),
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "rehan1_roar",
        tier: "T0",
        title: "[震怒高吼]（怒火專屬）暴氣攻擊暴擊觸發爆裂（-20% 爆裂傷）",
        description: "[震怒高吼] 暴氣狀態下，攻擊暴擊時觸發一次爆裂（冷卻 0.3 秒）；額外 -20% 爆裂傷害",
        calc_mod_text: "",
        hero_filter: Some(("狂人 雷恩", "怒火")),
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "rehan2_ancient_hate",
        tier: "T0",
        title: "[先古憎惡]（怒影專屬）護盾退還間隔作用於生命退還",
        description: "[先古憎惡] 對護盾退還間隔的額外加成也會作用於生命退還間隔（上限 -65%）；慍怒之靈 2 秒內每使用一次攻擊技能，額外 +3% 自身受到擊中傷害（上限 30%）；使用技能消耗 30% 當前生命",
        calc_mod_text: "",
        hero_filter: Some(("狂人 雷恩", "怒影")),
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "rehan2_starfall",
        tier: "T0",
        title: "[目擊星墜的荒原]（怒影專屬）慍怒之靈改用遠距離投射物",
        description: "[目擊星墜的荒原] 慍怒之靈現在只會使用遠距離攻擊投射物技能；使用遠距離技能生成 15 點怒氣；+1 投射物數量、+1 彈射、+1 穿透、+11% 投射物尺寸，最大距離 33% 機率返回",
        calc_mod_text: "",
        hero_filter: Some(("狂人 雷恩", "怒影")),
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "carino1_arsenal",
        tier: "T0",
        title: "[皇家軍火庫]（榮光遊俠專屬）華貴+投速 / 崇高額外 +10% 投射傷",
        description: "[皇家軍火庫] 每啟動一個華貴輔助，+50% 投射物速度（上限 150%）；每啟動一個崇高輔助，額外 +10% 投射物傷害（上限 30%）",
        calc_mod_text: "額外 +10% 傷害",
        hero_filter: Some(("聖槍 卡里諾", "榮光遊俠")),
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "carino2_night_slip",
        tier: "T0",
        title: "[潛入夜色]（致命掠影專屬）+2 偏斜上限；有偏斜額外 +20% 投射傷",
        description: "[潛入夜色] +2 偏斜上限；受擊時不再消耗偏斜，但偏斜只持續 3 秒；擁有偏斜時，額外 +20% 投射物傷害",
        calc_mod_text: "額外 +20% 傷害",
        hero_filter: Some(("聖槍 卡里諾", "致命掠影")),
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "carino3_shackle",
        tier: "T0",
        title: "[自縛枷鎖]（戰火狂徒專屬）停移額外 +30% 升溫與 +20% 格擋",
        description: "[自縛枷鎖] 停止移動後，額外 +30% 升溫效果、+20% 攻擊與法術格擋率、+20% 格擋比例上限（持續 8 秒）；移動時 -60% 元素與腐蝕抗性上限",
        calc_mod_text: "",
        hero_filter: Some(("聖槍 卡里諾", "戰火狂徒")),
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "erika1_night_hunt",
        tier: "T0",
        title: "[貓咪的徹夜遊獵]（疾風追獵專屬）對勁敵疊遊興獲狩獵本能",
        description: "[貓咪的徹夜遊獵] 對勁敵造成傷害時，獲得一層遊興（間隔 1 秒）；擁有 5 層遊興時，獲得狩獵本能",
        calc_mod_text: "",
        hero_filter: Some(("貓眼 艾瑞卡", "疾風追獵")),
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "erika2_tail_charge",
        tier: "T0",
        title: "[貓尾充電中]（電光貓影專屬）貓貓靈影可暴擊並強化麻痺 50%",
        description: "[貓尾充電中] 貓貓靈影現在可以暴擊；貓貓靈影暴擊時，在 10 秒內施加的麻痺效果額外提高 50%",
        calc_mod_text: "",
        hero_filter: Some(("貓眼 艾瑞卡", "電光貓影")),
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "erika3_vengeful_spirit",
        tier: "T0",
        title: "[復仇夜兇靈]（尋仇之刺專屬）每 3 次尋仇召喚幻影額外 +30% 傷",
        description: "[復仇夜兇靈] 每施放三次尋仇，生成一個幻影對 9 米內的隨機目標額外施放一次尋仇；額外 +30% 生成幻影的傷害",
        calc_mod_text: "",
        hero_filter: Some(("貓眼 艾瑞卡", "尋仇之刺")),
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "bing1_gift_bomb",
        tier: "T0",
        title: "[賓哥大禮爆]（爆破新星專屬）炸彈依暴率生成 3 個備用炸彈",
        description: "[賓哥大禮爆] 炸彈造成傷害時可額外生成 3 個備用炸彈，生成機率為炸彈暴擊率的 35%；額外 -60% 備用炸彈傷害",
        calc_mod_text: "",
        hero_filter: Some(("逃脫者 賓", "爆破新星")),
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "bing2_idea_maker",
        tier: "T0",
        title: "[金點子製造機]（創想鬼才專屬）+2 奇思爆破投射物與 +100% 奇思效果",
        description: "[金點子製造機] +2 奇思爆破投射物數量，+100% 奇思效果，+40% 奇思訊號效果",
        calc_mod_text: "",
        hero_filter: Some(("逃脫者 賓", "創想鬼才")),
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "gemma1_three_apertures",
        tier: "T0",
        title: "[三竅的心相]（冰火融合專屬）核心技能被 40 級高階元素衝擊輔助",
        description: "[三竅的心相] 核心技能被 40 級高階元素衝擊輔助",
        calc_mod_text: "",
        hero_filter: Some(("冰燄 吉瑪", "冰火融合")),
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "gemma2_first_snow",
        tier: "T0",
        title: "[第一片畸雪飄落時]（冰結之心專屬）異常/控制/詛咒視為額外冰結值",
        description: "[第一片畸雪飄落時] 額外 -50% 冰結效果；敵人身上每種控制類狀態、異常狀態和詛咒都視為額外擁有 50 點冰結值（上限 350）",
        calc_mod_text: "",
        hero_filter: Some(("冰燄 吉瑪", "冰結之心")),
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "gemma3_sweet_pain",
        tier: "T0",
        title: "[甜痛]（歡愉之焰專屬）99% 火焰轉腐蝕＋20 級精密侵蝕貫注",
        description: "[甜痛] 99% 火焰傷害轉化為腐蝕傷害；擁有 20 級精密侵蝕貫注增益；擁有 20 級腐化之靈的魔靈之源效果",
        calc_mod_text: "",
        hero_filter: Some(("冰燄 吉瑪", "歡愉之焰")),
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "thea1_agility",
        tier: "T0",
        title: "[神示的所在：靈動]（眾神之偉智專屬）+2 靈動祝福層數上限",
        description: "[神示的所在：靈動] +2 靈動祝福層數上限",
        calc_mod_text: "",
        hero_filter: Some(("神諭者 希雅", "眾神之偉智")),
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "thea1_focus",
        tier: "T0",
        title: "[神示的所在：聚能]（眾神之偉智專屬）+2 聚能祝福層數上限",
        description: "[神示的所在：聚能] +2 聚能祝福層數上限",
        calc_mod_text: "",
        hero_filter: Some(("神諭者 希雅", "眾神之偉智")),
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "thea1_tenacity",
        tier: "T0",
        title: "[神示的所在：堅韌]（眾神之偉智專屬）+2 堅韌祝福層數上限",
        description: "[神示的所在：堅韌] +2 堅韌祝福層數上限",
        calc_mod_text: "",
        hero_filter: Some(("神諭者 希雅", "眾神之偉智")),
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "thea2_threshold",
        tier: "T0",
        title: "[邁過神域之檻]（眾神之化身專屬）神域內免控免咒；神域外 +1 全祝福上限",
        description: "[邁過神域之檻] 在神域內時，免疫控制類狀態和詛咒；在神域外時，+1 所有祝福層數上限",
        calc_mod_text: "",
        hero_filter: Some(("神諭者 希雅", "眾神之化身")),
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "thea3_inverted_shrine",
        tier: "T0",
        title: "[倒置神龕]（瀆神專屬）對己施褻瀆；有褻瀆額外 +50% 腐蝕傷害",
        description: "[倒置神龕] 對敵人施加褻瀆時，同時對自己施加褻瀆；擁有褻瀆時，額外 +50% 腐蝕傷害",
        calc_mod_text: "額外 +50% 傷害",
        hero_filter: Some(("神諭者 希雅", "瀆神")),
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "youga1_mind_guide",
        tier: "T0",
        title: "[意念制導專家]（時空幻象專屬）幻象同步消耗尤加法術迸發",
        description: "[意念制導專家] 時空幻象消耗法術迸發時，也會嘗試為尤加消耗法術迸發；額外 -20% 法術迸發擊中傷害",
        calc_mod_text: "",
        hero_filter: Some(("時空見證者 尤加", "時空幻象")),
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "youga1_fifth_velocity",
        tier: "T0",
        title: "[第五宇宙速度]（時空幻象專屬）使用技能立即獲 2 層法術迸發",
        description: "[第五宇宙速度] 額外 -99% 法術迸發充能速度；使用技能時，有 100% 機率立即獲得 2 層法術迸發充能（間隔 0.03 秒）；額外 -20% 法術迸發擊中傷害",
        calc_mod_text: "",
        hero_filter: Some(("時空見證者 尤加", "時空幻象")),
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "youga2_other_me",
        tier: "T0",
        title: "[致另一個時空的我]（時空流逝專屬）扭曲時空造傷收割 1 秒持續傷",
        description: "[致另一個時空的我] 對扭曲時空中的敵人造成傷害時，收割 1 秒持續傷害（同一目標 2 秒恢復時間）；扭曲時空的施放間隔降低為 1 秒",
        calc_mod_text: "",
        hero_filter: Some(("時空見證者 尤加", "時空流逝")),
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "youga2_private_universe",
        tier: "T0",
        title: "[私人宇宙]（時空流逝專屬）扭曲時空範圍 +200% 且只跟隨玩家",
        description: "[私人宇宙] 額外 +200% 扭曲時空技能範圍；+40% 時空亂流的持續時間；扭曲時空只會跟隨玩家",
        calc_mod_text: "",
        hero_filter: Some(("時空見證者 尤加", "時空流逝")),
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "youga3_plus_one",
        tier: "T0",
        title: "[+1 全宇宙尤加存在上限]（最終之人專屬）額外支配第 4 個滿級英雄特性",
        description: "[+1 全宇宙尤加存在上限] 當啟動前三個特性後，可額外支配第四個英雄特性且該特性直接榮升滿級",
        calc_mod_text: "",
        hero_filter: Some(("時空見證者 尤加", "最終之人")),
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "moto1_machine_joy",
        tier: "T0",
        title: "[機魂之悅]（號令徵召專屬）擊中疊加額外 +3% 超載效果（30 層）",
        description: "[機魂之悅] 擊中時，額外 +3% 超載效果，最多疊加 30 層（疊乘），施放特性技能時清空層數",
        calc_mod_text: "",
        hero_filter: Some(("指揮官 莫托", "號令徵召")),
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "moto2_mech_peril",
        tier: "T0",
        title: "[智械危矣]（衝鋒徵召專屬）智械附加玩家 9% 生命與 6% 護盾基底",
        description: "[智械危矣] 智械召喚物附加玩家 9% 最大生命的基礎生命；智械召喚物附加玩家 6% 最大護盾的基礎護盾",
        calc_mod_text: "",
        hero_filter: Some(("指揮官 莫托", "衝鋒徵召")),
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "rosa1_sanctuary",
        tier: "T0",
        title: "[聖域與地獄之間]（聖庭戰車專屬）施放特性技能獲向聖光懺悔 8 秒",
        description: "[聖域與地獄之間] 施放特性技能後，獲得向聖光懺悔，持續 8 秒",
        calc_mod_text: "",
        hero_filter: Some(("光曜 羅莎", "聖庭戰車")),
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "rosa2_mithril",
        tier: "T0",
        title: "[秘銀所洗去的]（無垢之刃專屬）冰結/點燃/麻痺觸發對應聖洗 8 秒",
        description: "[秘銀所洗去的] 施加冰結時獲得聖洗：冷漠；施加點燃時獲得聖洗：暴怒；施加麻痺時獲得聖洗：怠惰（各持續 8 秒）",
        calc_mod_text: "",
        hero_filter: Some(("光曜 羅莎", "無垢之刃")),
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "iris1_spring_rain",
        tier: "T0",
        title: "[春日雨露均沾]（生長的微風專屬）潤物可施給智械並額外增傷至 +300%",
        description: "[春日雨露均沾] 潤物可以施加給智械召喚物；存在魔靈時每 10 點生長值使智械額外 +5% 傷害（上限 +300%）；模組化技能冷卻降至 0.1 秒",
        calc_mod_text: "",
        hero_filter: Some(("遺世魔靈 伊瑞斯", "生長的微風")),
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "iris1_nature_party",
        tier: "T0",
        title: "[自然派對]（生長的微風專屬）潤物依五大魔靈附加專屬額外效果",
        description: "[自然派對] 潤物依魔靈屬性附加額外基礎效果（寒冰回血盾/雷霆麻痺增傷/火焰暴傷/磐石承傷物點傷/腐化施惡化）",
        calc_mod_text: "",
        hero_filter: Some(("遺世魔靈 伊瑞斯", "生長的微風")),
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "iris2_soft_storm",
        tier: "T0",
        title: "[柔性風暴]（守望的暖風專屬）守望期間每 2 次強化技能觸發終極技能",
        description: "[柔性風暴] 守望狀態期間，魔靈每使用 2 次強化技能觸發終極技能；魔靈無法主動使用終極技能，額外 -45% 終極技能傷害",
        calc_mod_text: "",
        hero_filter: Some(("遺世魔靈 伊瑞斯", "守望的暖風")),
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "iris2_wind_blows",
        tier: "T0",
        title: "[大風吹大風吹]（守望的暖風專屬）終極技能 +1 暖風上限（至 7 層）",
        description: "[大風吹大風吹] 守望狀態期間，魔靈每使用 1 次終極技能，+1 暖風層數上限（上限 7 層，持續至重聚）",
        calc_mod_text: "",
        hero_filter: Some(("遺世魔靈 伊瑞斯", "守望的暖風")),
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "selena1_endless_tide",
        tier: "T0",
        title: "[海潮永不息]（與海潮同歌專屬）吟遊視為高歌且不減移速",
        description: "[海潮永不息] 吟遊狀態下，視為處於高歌狀態；高歌狀態下，不再額外減少移動速度",
        calc_mod_text: "",
        hero_filter: Some(("汐語 賽琳娜", "與海潮同歌")),
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "selena2_red_shoes",
        tier: "T0",
        title: "[殘忍紅舞鞋]（與深海共舞專屬）移速加成 38% 轉敵人承受額外傷害（上限 75%）",
        description: "[殘忍紅舞鞋] 核心地面技能持續期間，每秒受移速加成 8% 的血盾真傷（上限 15%）；範圍內敵人額外提高承受傷害，等同移速加成的 38%（上限 75%）",
        calc_mod_text: "",
        hero_filter: Some(("汐語 賽琳娜", "與深海共舞")),
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "sage1_panacea_side_effect",
        tier: "T0",
        title: "[萬靈藥的副作用]（甘草前調專屬）藥香瓶附加未選藥材效果（-50% 靈藥效果）",
        description: "[萬靈藥的副作用] 藥香瓶附加未選擇的藥材效果，已選擇的藥材及其效果不再生效；-50% 靈藥技能效果",
        calc_mod_text: "",
        hero_filter: Some(("藥香師 賽琪", "甘草前調")),
        extra_slot: None,
    },
    MemoryRevivalAffix {
        id: "sage1_pharmacology",
        tier: "T0",
        title: "[基礎藥理學抄本]（甘草前調專屬）額外 +80% 基礎藥香瓶藥材效果",
        description: "[基礎藥理學抄本] 額外 +80% 基礎藥香瓶附加的藥材效果",
        calc_mod_text: "",
        hero_filter: Some(("藥香師 賽琪", "甘草前調")),
        extra_slot: None,
    },
];
