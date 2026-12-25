use crate::models::{
    BuildContext, DamageBucket, EquipmentItem, GearKind, GearSlot, HeroMemorySlot, ParsedAffix,
    VerificationStatus,
};
use crate::ocr::{is_conditional_affix_line, is_scaling_affix_line, parse_affix_block};
use crate::pacts::evaluate_pact_board;
use crate::slates::evaluate_slate_board;
use crate::talents::evaluate_talent_board;
use crate::tlidb_skills::{find_modular_affix, FULL_ACTIVE_SKILLS, FULL_SUPPORT_SKILLS};
use crate::tlidb_traits::find_hero_trait_spec;
use serde::{Deserialize, Serialize};

/// 判斷詞條是否為武器本地屬性詞綴（保留「該裝備 / 該武器」語意，避免被 `calc_text()` 移除後誤判為全域）。
fn is_local_gear_prefix(s: &str) -> bool {
    s.contains("該裝備") || s.contains("该装备") || s.contains("該武器") || s.contains("该武器")
}

/// 判斷詞條是否為武器本地面板詞綴（物理/元素/腐蝕傷害、附加點傷、攻擊暴擊值、攻擊速度），
/// 這些詞條已計入武器本地面板，絕不可重複當作全域詞綴計算。
fn is_local_weapon_affix_line(s: &str) -> bool {
    is_local_gear_prefix(s)
        && (s.contains("傷害")
            || s.contains("伤害")
            || s.contains("暴擊")
            || s.contains("暴击")
            || s.contains("爆擊")
            || s.contains("爆击")
            || s.contains("攻擊速度")
            || s.contains("攻击速度")
            || s.contains("攻速"))
}

/// 相容舊版存檔：模擬舊版 `calc_text()` 移除武器本地「該裝備」前綴後的文字，
/// 以便比對並略過舊存檔 `item.affixes` 中殘留的重複全域詞條。
fn legacy_calc_stripped_weapon_line(s: &str) -> String {
    s.trim()
        .replace("該裝備附加", "附加")
        .replace("该装备附加", "附加")
        .replace("該裝備物理傷害", "物理傷害")
        .replace("该装备物理伤害", "物理伤害")
        .replace("該裝備攻擊速度", "攻擊速度")
        .replace("该装备攻击速度", "攻击速度")
        .replace("該裝備攻擊暴擊值", "攻擊暴擊值")
        .replace("该装备攻击暴击值", "攻击暴击值")
        .replace("爆擊", "暴擊")
        .replace("爆击", "暴击")
}

/// 取得裝備的原始詞條文字列表（優先使用 `structured_affixes` 以保留「該裝備」前綴與高塔序列）。
fn weapon_raw_affix_lines(weapon: &EquipmentItem) -> Vec<String> {
    if !weapon.structured_affixes.is_empty() {
        weapon
            .structured_affixes
            .iter()
            .flat_map(|e| {
                let t = e.rendered_text();
                t.split(['\n', '；', ';'])
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
            })
            .collect()
    } else {
        weapon
            .affixes
            .iter()
            .map(|a| a.raw_text.clone())
            .collect()
    }
}

/// 若武器 `base_stats` 為空（例如編年史傳奇武器未內建底材行），依 `base_type` 自動回退同類最高級（Lv.86）底材的 `base_stats`
fn effective_weapon_base_stats<'a>(weapon: &'a EquipmentItem) -> &'a str {
    let raw = weapon.base_stats.trim();
    if !raw.is_empty() {
        return raw;
    }
    let bt = weapon.base_type.trim();
    if bt.is_empty() {
        return "";
    }
    crate::tlidb_crafted::TLIDB_CRAFT_BASES
        .iter()
        .filter(|b| b.base_type == bt && !b.base_stats.trim().is_empty())
        .max_by_key(|b| b.req_level)
        .map(|b| b.base_stats)
        .unwrap_or("")
}

/// 解析主手/副手武器的基礎暴擊值（含武器底材暴擊值與「該裝備/該武器攻擊暴擊值」本地詞條）。
/// 依火炬編年史規則：攻擊技能的基礎暴擊值取武器面板暴擊值；若武器未標示底材暴擊值則預設 500。
pub(crate) fn compute_weapon_crit_rating(weapon: &EquipmentItem, include_unverified: bool) -> (f64, String) {
    let eff_base = effective_weapon_base_stats(weapon);
    let base_from_stats = crate::effects::parse_base_weapon_crit(eff_base).unwrap_or(500.0);

    let mut local_flat = 0.0;
    let mut local_pct = 0.0;
    if !weapon.structured_affixes.is_empty() {
        for line in weapon_raw_affix_lines(weapon) {
            if !is_local_gear_prefix(&line) {
                continue;
            }
            if let Some(v) = crate::effects::parse_local_weapon_crit_pct(&line) {
                local_pct += v;
            } else if let Some(v) = crate::effects::parse_base_weapon_crit(&line) {
                let n = crate::effects::weapon::normalize_weapon_text(&line);
                if n.contains("該裝備") || n.contains("該武器") {
                    local_flat += v;
                }
            }
        }
    } else {
        for affix in &weapon.affixes {
            if !include_unverified && affix.verification_status != VerificationStatus::Verified {
                continue;
            }
            let sid = affix.stat_id.as_deref().unwrap_or("");
            let is_local = sid.ends_with("_local") || is_local_gear_prefix(&affix.raw_text);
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

/// 解析武器底材的攻擊速度並套用「該裝備/該武器攻擊速度」本地加成（零 Regex）。
pub(crate) fn compute_weapon_attack_speed(weapon: &EquipmentItem) -> Option<(f64, String)> {
    let base_speed = crate::effects::parse_base_weapon_speed(effective_weapon_base_stats(weapon))?;
    let mut local_pct = 0.0;
    for line in weapon_raw_affix_lines(weapon) {
        if let Some(v) = crate::effects::parse_local_weapon_speed_pct(&line) {
            local_pct += v;
        }
    }
    let final_speed = (base_speed * (1.0 + local_pct / 100.0)).max(0.01);
    let detail = if local_pct.abs() > 1e-6 {
        format!("武器攻速（底材 {:.2} × (1{:+.1}%) = {:.2}）", base_speed, local_pct, final_speed)
    } else {
        format!("武器底材攻速 {:.2}", base_speed)
    };
    Some((final_speed, detail))
}

/// 解析單把武器的「本地基礎點傷（底材＋本地附加）」與「本地 % 加成」及本地附加均值（供合謀併入主手基礎池後再乘主手本地 %，零 Regex）。
pub(crate) fn compute_weapon_base_and_local_pct(
    weapon: &EquipmentItem,
) -> ([(f64, f64); 5], [f64; 5], f64) {
    let mut dmg = [(0.0_f64, 0.0_f64); 5];
    for seg in effective_weapon_base_stats(weapon).split(|c| c == '\n' || c == '；' || c == ';') {
        if let Some((e, mn, mx)) = crate::effects::parse_local_weapon_flat_damage(seg) {
            dmg[e as usize].0 += mn;
            dmg[e as usize].1 += mx;
        }
    }

    let mut local_pct = [0.0_f64; 5];
    let mut local_flat_sum = 0.0_f64;
    for line in weapon_raw_affix_lines(weapon) {
        if !is_local_gear_prefix(&line) {
            continue;
        }
        if let Some((e, mn, mx)) = crate::effects::parse_local_weapon_flat_damage(&line) {
            let n = crate::effects::weapon::normalize_weapon_text(&line);
            if n.contains("該裝備附加") || n.contains("該武器附加") {
                dmg[e as usize].0 += mn;
                dmg[e as usize].1 += mx;
                local_flat_sum += (mn + mx) / 2.0;
            }
        }
        if let Some((mask, v)) = crate::effects::parse_local_weapon_damage_pct(&line) {
            for e in ElemIdx::ALL {
                if (mask & e.bit()) != 0 {
                    local_pct[e as usize] += v;
                }
            }
        }
    }
    (dmg, local_pct, local_flat_sum)
}

/// 解析單把武器的 5 元素最終面板點傷（含底材點傷、本地附加點傷、本地 % 物理/元素/腐蝕傷害，與額外基礎傷害倍率）。
pub(crate) fn compute_weapon_damage(
    weapon: &EquipmentItem,
    extra_more_pct: f64,
) -> ([(f64, f64); 5], String) {
    let (mut dmg, local_pct, local_flat_sum) = compute_weapon_base_and_local_pct(weapon);
    let more_mult = (1.0 + extra_more_pct / 100.0).max(0.0);
    for i in 0..5 {
        let scale = (1.0 + local_pct[i] / 100.0).max(0.0) * more_mult;
        dmg[i].0 *= scale;
        dmg[i].1 *= scale;
    }
    let detail = format!(
        "{}（本地附加均值 {:.1} / 本地物理 {:+.0}%{}）",
        weapon.name,
        local_flat_sum,
        local_pct[ElemIdx::Phys as usize],
        if extra_more_pct.abs() > 1e-6 {
            format!(" / 額外 {:+.0}%", extra_more_pct)
        } else {
            String::new()
        }
    );
    (dmg, detail)
}

/// 裝備編輯器與介面用的「武器最終面板」快照（含本地詞綴，並納入合謀／合力／高塔序列／群魔之手等跨部位加成）。
#[derive(Debug, Clone)]
pub struct EffectiveWeaponPanel {
    pub local_dmg: [(f64, f64); 5],
    pub final_dmg: [(f64, f64); 5],
    pub local_crit_rating: f64,
    pub final_crit_rating: f64,
    pub local_attack_speed: Option<f64>,
    pub final_attack_speed: Option<f64>,
    pub active_modifiers: Vec<String>,
}

/// 計算單把武器在目前構築下（套用合謀、合力、斷腕、高塔主手傷害、群魔之手副手基礎傷害／主手暴擊／固定攻速等）的最終面板數值。
pub fn compute_effective_weapon_panel(
    ctx: &BuildContext,
    slot: GearSlot,
    preview_weapon: &EquipmentItem,
) -> EffectiveWeaponPanel {
    let mut preview_ctx = ctx.clone();
    preview_ctx.equipped.insert(slot, preview_weapon.clone());

    let all_active_texts = collect_all_active_texts(&preview_ctx);
    let talent_eval = evaluate_talent_board(&preview_ctx.talent_board);
    let board_eval = evaluate_slate_board(&preview_ctx.slate_board);

    let w_cross = crate::effects::WeaponCrossSlotBonuses::scan(&all_active_texts);
    let mainhand_more_pct = w_cross.mainhand_more_pct
        + if preview_weapon.is_two_handed {
            w_cross.two_handed_base_more_pct
        } else {
            0.0
        };
    let offhand_more_pct = w_cross.offhand_more_pct;
    let mainhand_crit_pct = w_cross.mainhand_crit_pct;
    let fixed_weapon_speed = w_cross.fixed_weapon_speed;
    let fixed_weapon_crit = w_cross.fixed_weapon_crit;

    let has_conspire = w_cross.has_conspire
        || talent_eval.entries.iter().any(|(src, txt)| {
            crate::effects::text_has_conspire(src) || crate::effects::text_has_conspire(txt)
        })
        || board_eval.active_entries.iter().any(|e| {
            crate::effects::text_has_conspire(&e.display_text)
                || crate::effects::text_has_conspire(&e.source_label)
        })
        || preview_ctx.slates.iter().filter(|s| s.enabled).any(|s| {
            s.affixes
                .iter()
                .any(|a| crate::effects::text_has_conspire(&a.raw_text))
        });

    let has_together_60 = w_cross.has_together
        || talent_eval.entries.iter().any(|(src, txt)| {
            src.ends_with("合力") || src.contains("·合力") || crate::effects::text_has_together(txt)
        })
        || board_eval.active_entries.iter().any(|e| {
            e.talent_id.as_deref() == Some("core_hunting_297")
                || e.source_label.contains("合力")
                || crate::effects::text_has_together(&e.display_text)
        })
        || preview_ctx.slates.iter().filter(|s| s.enabled).any(|s| {
            s.affixes
                .iter()
                .any(|a| crate::effects::text_has_together(&a.raw_text))
        });

    let together_final_pct =
        (if has_together_60 { 60.0 } else { 0.0 }) + w_cross.offhand_to_final_pct;

    let (local_dmg, _) = compute_weapon_damage(preview_weapon, 0.0);
    let (local_crit_rating, _) = compute_weapon_crit_rating(preview_weapon, true);
    let local_attack_speed = compute_weapon_attack_speed(preview_weapon).map(|(s, _)| s);

    let mut final_dmg = local_dmg;
    let mut active_modifiers: Vec<String> = Vec::new();

    if slot == GearSlot::WeaponMain {
        let off_dmg_opt = if !preview_weapon.is_two_handed {
            preview_ctx
                .equipped
                .get(&GearSlot::WeaponOff)
                .map(|off_w| compute_weapon_damage(off_w, offhand_more_pct).0)
        } else {
            None
        };
        if has_conspire {
            if let Some(off_dmg) = off_dmg_opt {
                // 合謀：副手傷害先併入主手基礎點傷池，再一起吃主手的「該裝備%物理/元素/腐蝕傷害」
                let (mut main_base, main_local_pct, _) = compute_weapon_base_and_local_pct(preview_weapon);
                for i in 0..5 {
                    main_base[i].0 += off_dmg[i].0;
                    main_base[i].1 += off_dmg[i].1;
                    let scale = (1.0 + main_local_pct[i] / 100.0).max(0.0);
                    final_dmg[i].0 = main_base[i].0 * scale;
                    final_dmg[i].1 = main_base[i].1 * scale;
                }
                active_modifiers.push("合謀 +100%副手(併入基礎再吃主手%)".to_string());
            }
        }
        if mainhand_more_pct.abs() > 1e-6 {
            let mh_mult = (1.0 + mainhand_more_pct / 100.0).max(0.0);
            for i in 0..5 {
                final_dmg[i].0 *= mh_mult;
                final_dmg[i].1 *= mh_mult;
            }
            active_modifiers.push(format!("主手傷害 {:+.0}%", mainhand_more_pct));
        }
        if together_final_pct > 0.0 {
            if let Some(off_dmg) = off_dmg_opt {
                let ratio = together_final_pct / 100.0;
                for i in 0..5 {
                    final_dmg[i].0 += off_dmg[i].0 * ratio;
                    final_dmg[i].1 += off_dmg[i].1 * ratio;
                }
                active_modifiers.push(format!("合力 +{:.0}%副手", together_final_pct));
            }
        }
    } else if slot == GearSlot::WeaponOff && offhand_more_pct.abs() > 1e-6 {
        final_dmg = compute_weapon_damage(preview_weapon, offhand_more_pct).0;
        active_modifiers.push(format!("副手基礎傷害 {:+.0}%", offhand_more_pct));
    }

    let final_crit_rating = if let Some(fc) = fixed_weapon_crit {
        active_modifiers.push(format!("固定暴擊值 {:.0}", fc));
        fc
    } else if slot == GearSlot::WeaponMain && mainhand_crit_pct.abs() > 1e-6 {
        active_modifiers.push(format!("主手暴擊 {:+.0}%", mainhand_crit_pct));
        (local_crit_rating * (1.0 + mainhand_crit_pct / 100.0)).max(0.0)
    } else {
        local_crit_rating
    };

    let final_attack_speed = if let Some(fs) = fixed_weapon_speed {
        active_modifiers.push(format!("固定攻速 {:.2}", fs));
        Some(fs)
    } else {
        local_attack_speed
    };

    EffectiveWeaponPanel {
        local_dmg,
        final_dmg,
        local_crit_rating,
        final_crit_rating,
        local_attack_speed,
        final_attack_speed,
        active_modifiers,
    }
}

/// 偵測裝備、高塔序列、天賦、神格石板、追憶、特性與自訂詞條中是否啟用「核心技能/戰吼技能 被 X 級的 Y 輔助」（零 Regex，支援雙輔助與範圍等級）。
fn extract_granted_core_supports_with_source(items: &[(String, String)]) -> Vec<(String, u32, String)> {
    let mut out = Vec::new();
    for (source, block) in items {
        for (name, lv, _cond) in crate::effects::parse_helpers::extract_granted_supports(block) {
            out.push((name, lv, source.clone()));
        }
    }
    out
}

/// 輔助技能等級加成快照（供五連星盤 UI 與 Tooltip 顯示每個輔助技能的實際生效等級與加成明細）
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SupportLevelBonuses {
    pub all: i32,
    pub support: i32,
    pub spell: i32,
    pub attack: i32,
    pub proj: i32,
    pub phys: i32,
    pub erosion: i32,
    pub fire: i32,
    pub cold: i32,
    pub lightning: i32,
    pub three_saints_mantra_tier: u8,
}

impl SupportLevelBonuses {
    fn from_agg(agg: &AggregatedStats) -> Self {
        Self {
            all: agg.skill_lv_all,
            support: agg.skill_lv_support,
            spell: agg.skill_lv_spell,
            attack: agg.skill_lv_attack,
            proj: agg.skill_lv_proj,
            phys: agg.skill_lv_phys,
            erosion: agg.skill_lv_erosion,
            fire: agg.elem_skill_lv_fire,
            cold: agg.elem_skill_lv_cold,
            lightning: agg.elem_skill_lv_lightning,
            three_saints_mantra_tier: agg.three_saints_mantra_tier,
        }
    }

    /// 依輔助技能標籤計算可吃到的技能等級加成（遊戲規則：凡輔助技能皆吃符合標籤的技能等級加成）。
    pub fn bonus_for_tags(&self, tags: &str) -> i32 {
        let mut bonus = self.all + self.support;
        if tags.contains("法術") || tags.contains("法术") {
            bonus += self.spell;
        }
        if tags.contains("攻擊") || tags.contains("攻击") {
            bonus += self.attack;
        }
        if tags.contains("投射物") {
            bonus += self.proj;
        }
        if tags.contains("物理") {
            bonus += self.phys;
        }
        if tags.contains("腐蝕") || tags.contains("腐蚀") {
            bonus += self.erosion;
        }
        if self.three_saints_mantra_tier == 0 {
            let mut elem_bonus = 0_i32;
            if tags.contains("火焰") {
                elem_bonus = elem_bonus.max(self.fire);
            }
            if tags.contains("冰冷") {
                elem_bonus = elem_bonus.max(self.cold);
            }
            if tags.contains("閃電") || tags.contains("闪电") {
                elem_bonus = elem_bonus.max(self.lightning);
            }
            bonus += elem_bonus;
        }
        bonus
    }

    /// 回傳符合該輔助技能標籤的等級加成明細（供 Tooltip 提示）
    pub fn breakdown_for_tags(&self, tags: &str) -> Vec<String> {
        let mut parts = Vec::new();
        if self.all != 0 {
            parts.push(format!("全部技能 {:+}", self.all));
        }
        if self.support != 0 {
            parts.push(format!("輔助技能 {:+}", self.support));
        }
        if (tags.contains("法術") || tags.contains("法术")) && self.spell != 0 {
            parts.push(format!("法術技能 {:+}", self.spell));
        }
        if (tags.contains("攻擊") || tags.contains("攻击")) && self.attack != 0 {
            parts.push(format!("攻擊技能 {:+}", self.attack));
        }
        if tags.contains("投射物") && self.proj != 0 {
            parts.push(format!("投射物技能 {:+}", self.proj));
        }
        if tags.contains("物理") && self.phys != 0 {
            parts.push(format!("物理技能 {:+}", self.phys));
        }
        if (tags.contains("腐蝕") || tags.contains("腐蚀")) && self.erosion != 0 {
            parts.push(format!("腐蝕技能 {:+}", self.erosion));
        }
        if self.three_saints_mantra_tier == 0 {
            let mut elem_bonus = 0_i32;
            let mut elem_label = "";
            if tags.contains("火焰") && self.fire > elem_bonus {
                elem_bonus = self.fire;
                elem_label = "火焰技能";
            }
            if tags.contains("冰冷") && self.cold > elem_bonus {
                elem_bonus = self.cold;
                elem_label = "冰冷技能";
            }
            if (tags.contains("閃電") || tags.contains("闪电")) && self.lightning > elem_bonus {
                elem_bonus = self.lightning;
                elem_label = "閃電技能";
            }
            if elem_bonus != 0 {
                parts.push(format!("{} {:+}", elem_label, elem_bonus));
            }
        }
        parts
    }

    /// 依輔助技能名稱查詢編年史標籤並回傳 `(總加成, 明細列表)`
    pub fn bonus_for_support_name(&self, name: &str) -> (i32, Vec<String>) {
        let tags = FULL_SUPPORT_SKILLS
            .iter()
            .find(|s| s.name == name)
            .map(|s| s.tags)
            .unwrap_or("");
        (self.bonus_for_tags(tags), self.breakdown_for_tags(tags))
    }
}

/// 依輔助技能標籤計算可吃到的技能等級加成（遊戲規則：凡「被…輔助」皆吃符合標籤的技能等級加成）。
fn compute_support_skill_level_bonus(tags: &str, agg: &AggregatedStats) -> i32 {
    SupportLevelBonuses::from_agg(agg).bonus_for_tags(tags)
}

fn text_has_towering_presence(s: &str) -> bool {
    s.contains("盛氣凌人")
        || s.contains("盛氣臨人")
        || s.contains("盛气凌人")
        || s.contains("盛气临人")
        || s.contains("附加主手武器暴擊值的 75%")
        || s.contains("附加主手武器爆擊值的 75%")
        || s.contains("附加主手武器傷害的 100% 至法術")
}

/// 5 大傷害類型已下沉至 `effects::ElemIdx` 以消除 `effects` → `calculator` 循環依賴
pub use crate::effects::ElemIdx;

#[derive(Debug, Clone)]
struct SkillProfile {
    is_spell: bool,
    /// 無垢之刃／月華斬：「對於法術傷害的加成與額外加成同樣作用於攻擊傷害」
    spell_dmg_applies_to_attack: bool,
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
    let spell_dmg_applies_to_attack = ctx.hero.trait_name == "無垢之刃"
        || ctx.main_skill.name == "月華斬"
        || (ctx.custom_mods_text.contains("法術傷害") && ctx.custom_mods_text.contains("同樣作用於攻擊傷害"))
        || ctx.custom_mods_text.contains("法傷加成作用於攻擊傷害");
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
            spell_dmg_applies_to_attack,
            has_melee: t.contains("近戰"),
            has_ranged: t.contains("遠程"),
            has_proj: t.contains("投射物"),
            has_area: t.contains("範圍"),
            has_dot: t.contains("持續"),
            has_minion: t.contains("召喚") || t.contains("哨衛"),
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
            spell_dmg_applies_to_attack,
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
    #[serde(default)]
    pub double_damage_chance_uncapped_pct: f64,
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
fn default_aura_level() -> u32 {
    20
}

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
    #[serde(default = "default_aura_level")]
    pub base_level: u32,
    #[serde(default)]
    pub level_bonus: i32,
    #[serde(default = "default_aura_level")]
    pub effective_level: u32,
}

#[derive(Debug, Clone, Default)]
pub struct SupportSealAuraParams {
    pub local_comp: f64,
    pub more_comp_mult: f64,
    pub is_life_seal: bool,
    pub local_aura_eff_pct: f64,
    pub cost_mult: f64,
}

/// 依輔助技能名稱與等級（1..=30，基準 Lv.20）計算光環/被動相關的封印補償、生命轉化與光環效果參數。
/// 數據對齊 TLIDB（節流、精密 節流、封印轉化、精密 封印轉化、多則能成、律己等）。
pub fn support_level_seal_and_aura_params(
    name: &str,
    level: u32,
    desc: &str,
    enabled_aura_count: usize,
) -> SupportSealAuraParams {
    let mut out = SupportSealAuraParams {
        more_comp_mult: 1.0,
        cost_mult: 1.0,
        ..Default::default()
    };
    let norm = name.trim().replace(' ', "");
    let lv = level.clamp(1, 60) as f64;
    let is_precise = norm.starts_with("精密");
    let mut handled_comp = false;
    let mut handled_more_comp = false;
    let mut handled_aura_eff = false;

    if norm.contains("封印轉化") || norm.contains("封印转化") || desc.contains("替代為生命封印") {
        out.is_life_seal = true;
        // 封印轉化：Lv.1 -70%, Lv.20 -65.25% (+0.25%/lv)
        // 精密 封印轉化：Lv.7 -57.0%, Lv.11 -55.0%, Lv.20 -50.5% (+0.5%/lv)
        let penalty_pct = if is_precise {
            (60.5 - 0.5 * lv).clamp(0.0, 95.0)
        } else {
            (70.25 - 0.25 * lv).clamp(0.0, 95.0)
        };
        out.more_comp_mult *= (1.0 - penalty_pct / 100.0).max(0.05);
        handled_more_comp = true;
    }

    if norm == "節流" || norm == "节流" {
        // 節流：+0.5%/lv（Lv.20 = +10%）
        out.local_comp += (0.5 * lv) / 100.0;
        handled_comp = true;
    } else if norm == "精密節流" || norm == "精密节流" {
        // 精密 節流：+(15.0 + 0.5*lv)%（Lv.1 = +15.5%, Lv.20 = +25%）
        out.local_comp += (15.0 + 0.5 * lv) / 100.0;
        handled_comp = true;
    } else if norm == "多則能成" || norm == "精密多則能成" || norm == "多则能成" || norm == "精密多则能成" {
        // TLIDB 官方原文（tlidb_skills.rs:475）：+6% 光環效果，上限 5 層
        let per_aura = (6.0 + 0.2 * (lv - 20.0)).max(1.0);
        out.local_aura_eff_pct += per_aura * (enabled_aura_count.min(5) as f64);
        handled_aura_eff = true;
    } else if norm == "律己" || norm == "精密律己" {
        // TLIDB 官方原文（tlidb_skills.rs:476）：精密 律己 +35% 魔力封印補償；額外 -19% 光環效果
        let base_lv20 = if is_precise { 35.0 } else { 8.0 };
        let comp_pct = (base_lv20 + 0.5 * (lv - 20.0)).max(0.5);
        out.local_comp += comp_pct / 100.0;
        if is_precise {
            out.local_aura_eff_pct += -19.0;
            handled_aura_eff = true;
        }
        handled_comp = true;
    }

    let lv_scale = (1.0 + 0.025 * (lv - 20.0)).clamp(0.25, 2.0);
    for seg in desc.split(|c| c == '；' || c == ';' || c == '\n') {
        let seg = seg.trim();
        if seg.is_empty() {
            continue;
        }
        if let Some(v) = parse_signed_pct_before(seg, "魔力封印補償") {
            if seg.contains("額外") {
                if !handled_more_comp {
                    out.more_comp_mult *= (1.0 + v / 100.0).max(0.05);
                }
            } else if !handled_comp {
                out.local_comp += (v * lv_scale) / 100.0;
            }
        }
        if let Some(v) = parse_signed_pct_before(seg, "光環效果") {
            if !handled_aura_eff && !seg.contains("每受") && !seg.contains("多則能成") {
                out.local_aura_eff_pct += v * lv_scale;
            }
        }
        if let Some(v) = parse_signed_pct_before(seg, "魔力消耗倍率") {
            out.cost_mult *= (1.0 + v / 100.0).max(0.05);
        }
    }
    out
}

/// 供 UI 顯示目前等級下該輔助的封印補償/光環數值摘要
pub fn support_level_seal_and_aura_summary(name: &str, level: u32, desc: &str) -> Option<String> {
    let norm = name.trim().replace(' ', "");
    let clamped = level.clamp(1, 60);
    let lv = clamped as f64;
    let is_precise = norm.starts_with("精密");
    if norm == "節流" || norm == "节流" {
        return Some(format!("Lv.{}：+{:.1}% 魔力封印補償", clamped, 0.5 * lv));
    }
    if norm == "精密節流" || norm == "精密节流" {
        return Some(format!("Lv.{}：+{:.1}% 魔力封印補償", clamped, 15.0 + 0.5 * lv));
    }
    if norm.contains("封印轉化") || norm.contains("封印转化") || desc.contains("替代為生命封印") {
        let penalty_pct = if is_precise {
            (60.5 - 0.5 * lv).clamp(0.0, 95.0)
        } else {
            (70.25 - 0.25 * lv).clamp(0.0, 95.0)
        };
        return Some(format!(
            "Lv.{}：轉為生命封印｜額外 -{:.2}% 魔力封印補償",
            clamped, penalty_pct
        ));
    }
    if norm == "多則能成" || norm == "精密多則能成" || norm == "多则能成" || norm == "精密多则能成" {
        let per_aura = (6.0 + 0.2 * (lv - 20.0)).max(1.0);
        return Some(format!("Lv.{}：每個光環 +{:.1}% 光環效果（最多 5 個）", clamped, per_aura));
    }
    if norm == "律己" || norm == "精密律己" {
        let base_lv20 = if is_precise { 35.0 } else { 8.0 };
        let comp_pct = (base_lv20 + 0.5 * (lv - 20.0)).max(0.5);
        if is_precise {
            return Some(format!("Lv.{}：+{:.1}% 魔力封印補償｜額外 -19.0% 光環效果", clamped, comp_pct));
        }
        return Some(format!("Lv.{}：+{:.1}% 魔力封印補償", clamped, comp_pct));
    }
    let params = support_level_seal_and_aura_params(name, clamped, desc, 1);
    if params.local_comp.abs() > 1e-4 || params.local_aura_eff_pct.abs() > 1e-4 {
        let mut parts = Vec::new();
        if params.local_comp.abs() > 1e-4 {
            parts.push(format!("{:+.1}% 封印補償", params.local_comp * 100.0));
        }
        if params.local_aura_eff_pct.abs() > 1e-4 {
            parts.push(format!("{:+.1}% 光環效果", params.local_aura_eff_pct));
        }
        return Some(format!("Lv.{}：{}", clamped, parts.join(" / ")));
    }
    None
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
    pub elixir_effect_inc_pct: f64,
    pub elixir_effect_more_pct: f64,
    pub elixir_effect_mult: f64,
    #[serde(default)]
    pub trait_levels: [u8; 4],
    #[serde(default)]
    pub elixir_has_pharmacology: bool,
    #[serde(default)]
    pub elixir_bottle_moon_active: bool,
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
    #[serde(default)]
    pub fire_res_uncapped_pct: f64,
    #[serde(default)]
    pub cold_res_uncapped_pct: f64,
    #[serde(default)]
    pub lightning_res_uncapped_pct: f64,
    #[serde(default)]
    pub erosion_res_uncapped_pct: f64,
    pub fire_res_cap: f64,
    pub cold_res_cap: f64,
    pub lightning_res_cap: f64,
    pub erosion_res_cap: f64,

    // 4. 傷害細項
    pub main_hand_speed: f64,
    pub off_hand_speed: f64,
    #[serde(default)]
    pub is_dual_wield: bool,
    #[serde(default)]
    pub main_hand_single_speed: f64,
    #[serde(default)]
    pub off_hand_single_speed: f64,
    #[serde(default)]
    pub off_hand_is_shield: bool,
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
    #[serde(default)]
    pub proj_speed_inc_pct: f64,
    #[serde(default)]
    pub proj_speed_more_pct: f64,
    #[serde(default)]
    pub effective_proj_speed_pct: f64,
    #[serde(default)]
    pub hit_count_per_cast: u32,
    #[serde(default)]
    pub focus_blessing_stacks: i32,
    #[serde(default)]
    pub focus_blessing_max: i32,
    #[serde(default)]
    pub agility_blessing_stacks: i32,
    #[serde(default)]
    pub agility_blessing_max: i32,
    #[serde(default)]
    pub tenacity_blessing_stacks: i32,
    #[serde(default)]
    pub tenacity_blessing_max: i32,
    #[serde(default)]
    pub fervor_rating: f64,
    #[serde(default)]
    pub fervor_effect_pct: f64,
    /// 三大祝福領域狀態物件（含 has_source / max / active_stacks / 跨上限連動）
    #[serde(default)]
    pub blessing_system: crate::effects::BlessingSystem,
    /// 戰意領域狀態物件（含 has_source / fixed_rating / effect_pct / rating）
    #[serde(default)]
    pub fervor_system: crate::effects::FervorSystem,
    /// 攻擊激進／法術激進／迅捷領域狀態物件
    #[serde(default)]
    pub buffs_system: crate::effects::AggressionQuicknessSystem,
    /// 自動／光環詛咒領域狀態物件（含 7 種詛咒與上限管理）
    #[serde(default)]
    pub curse_system: crate::effects::CurseSystem,
    /// 跨屬性連動與加劇狀態快照
    #[serde(default)]
    pub linkage_eval: crate::effects::LinkageEvaluation,
    #[serde(default)]
    pub affliction_max_pct: f64,
    #[serde(default)]
    pub estimated_dot_dps: f64,
    #[serde(default)]
    pub estimated_minion_dps: f64,
    pub reap_recovery_pct: f64,
    #[serde(default)]
    pub spell_burst_max: i32,
    #[serde(default)]
    pub spell_burst_charge_inc_pct: f64,
    #[serde(default)]
    pub spell_burst_charge_more_pct: f64,
    #[serde(default)]
    pub spell_burst_charge_speed_pct: f64,
    #[serde(default)]
    pub spell_burst_charge_time_sec: f64,
    #[serde(default)]
    pub spell_burst_casts_per_sec: f64,
    #[serde(default)]
    pub has_play_safe: bool,
    #[serde(default)]
    pub has_insatiable_greed: bool,

    // 5. 生存
    pub armor: f64,
    pub armor_inc_pct: f64,
    pub armor_more_pct: f64,
    pub armor_phys_mit_pct: f64,
    #[serde(default)]
    pub armor_phys_mit_raw_pct: f64,
    pub armor_non_phys_mit_pct: f64,
    pub evasion: f64,
    pub evasion_inc_pct: f64,
    pub evasion_more_pct: f64,
    pub evasion_inc_from_dex: f64,
    pub attack_dodge_pct: f64,
    pub spell_dodge_pct: f64,
    #[serde(default)]
    pub dodge_raw_pct: f64,
    #[serde(default)]
    pub dodge_cap_pct: f64,
    pub block_cap_pct: f64,
    pub attack_block_pct: f64,
    #[serde(default)]
    pub attack_block_uncapped_pct: f64,
    pub spell_block_pct: f64,
    #[serde(default)]
    pub spell_block_uncapped_pct: f64,
    pub hit_dr_pct: f64,
    #[serde(default)]
    pub hit_dr_uncapped_pct: f64,
    pub global_dr_pct: f64,
    #[serde(default)]
    pub global_dr_uncapped_pct: f64,
    pub phys_dr_pct: f64,
    #[serde(default)]
    pub phys_dr_uncapped_pct: f64,
    pub elem_dr_pct: f64,
    #[serde(default)]
    pub elem_dr_uncapped_pct: f64,
    pub ailment_avoid_pct: f64,
    #[serde(default)]
    pub ailment_avoid_uncapped_pct: f64,
    /// 真實「避免元素異常」超過 100% 的溢出量（不含免疫補滿，供 `[反作用力之虹]` 等計算）
    #[serde(default)]
    pub elemental_avoid_overflow_pct: f64,
    /// 結構化異常與控制類狀態防禦系統（玩家／召喚物隔離）
    #[serde(default)]
    pub status_defense: crate::effects::StatusDefenseSystem,
    #[serde(default)]
    pub block_ratio_uncapped_pct: f64,
    #[serde(default)]
    pub block_ratio_cap_pct: f64,
    pub dot_dr_pct: f64,

    // 7 & 8. 最大承受傷害（Max Hit）
    pub max_hit_phys: f64,
    pub max_hit_fire: f64,
    pub max_hit_cold: f64,
    pub max_hit_lightning: f64,
    pub max_hit_erosion: f64,
    #[serde(default)]
    pub incoming_conv_summary: Vec<String>,

    // 9. 其他
    pub move_speed_inc_pct: f64,
    pub move_speed_more_pct: f64,
    pub move_speed_total_pct: f64,
    pub move_speed_mps: f64,

    // 9b. 裝備進階統計（格擋比例 / 受傷緩衝 / 防禦值 / 非物理護甲有效率 / 技能等級 / 冷卻 / 持續時間 / 幸運）
    #[serde(default)]
    pub block_ratio_pct: f64,
    #[serde(default)]
    pub damage_buffer_pct: f64,
    #[serde(default)]
    pub defense_inc_pct: f64,
    #[serde(default)]
    pub non_phys_armor_eff_pct: f64,
    #[serde(default)]
    pub skill_level_bonus: i32,
    #[serde(default = "default_aura_level")]
    pub main_skill_base_level: u32,
    #[serde(default = "default_aura_level")]
    pub main_skill_effective_level: u32,
    #[serde(default)]
    pub three_saints_blocked_elem_levels: i32,
    #[serde(default)]
    pub skill_cooldown_pct: f64,
    #[serde(default)]
    pub skill_duration_pct: f64,
    #[serde(default)]
    pub es_recharge_speed_pct: f64,
    #[serde(default)]
    pub cull_threshold_pct: f64,
    #[serde(default)]
    pub licorice_slot2_valid: bool,
    #[serde(default)]
    pub dot_subengine: Option<DotSubEngineSummary>,
    #[serde(default)]
    pub minion_subengine: Option<MinionSubEngineSummary>,
    #[serde(default)]
    pub lucky_crit: bool,
    #[serde(default)]
    pub lucky_damage: bool,
    #[serde(default)]
    pub very_lucky_damage: bool,
    #[serde(default)]
    pub lucky_damage_mult: f64,
    #[serde(default)]
    pub hit_min_ratio: f64,
    #[serde(default)]
    pub hit_max_ratio: f64,
    #[serde(default)]
    pub lucky_block: bool,

    // 10. 敵人 Debuff（含冰結 / 冰封）
    pub enemy_debuffs: Vec<String>,
    #[serde(default)]
    pub frostbite_active: bool,
    #[serde(default)]
    pub frostbite_rating: f64,
    #[serde(default)]
    pub frostbite_hard_cap: f64,
    #[serde(default)]
    pub frostbite_effect_pct: f64,
    #[serde(default)]
    pub frostbite_cold_taken_pct: f64,
    #[serde(default)]
    pub freeze_active: bool,

    // 11. 消耗流派（耗血 / 萬藍）資源收支摘要
    #[serde(default)]
    pub sustain: ResourceSustainSummary,
    // 12. 輔助技能等級加成快照（供五連星盤 UI 顯示一般/精密輔助技能的實際生效等級與明細）
    #[serde(default)]
    pub support_lv_bonuses: SupportLevelBonuses,
    // 13. 實戰打樁狀態可視化快照（近 4 秒穩態消耗、激發／防護觸發清單、動態疊加詞條明細）
    #[serde(default)]
    pub recent_4s_mana_spent: f64,
    #[serde(default)]
    pub recent_4s_life_spent: f64,
    #[serde(default)]
    pub active_empower_skill_count: usize,
    #[serde(default)]
    pub active_defensive_skill_count: usize,
    #[serde(default)]
    pub active_curse_skill_count: usize,
    #[serde(default)]
    pub empower_triggers: Vec<TriggerEffectSnapshot>,
    #[serde(default)]
    pub dynamic_stacks: Vec<DynamicStackSnapshot>,
}

/// 激發／防護技能觸發與覆蓋率快照（供無敵二號停靠面板可視化）
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TriggerEffectSnapshot {
    pub source: String,
    pub name: String,
    pub level: u32,
    pub uptime_pct: f64,
    pub effect_summary: String,
    pub active: bool,
    pub inactive_reason: Option<String>,
}

/// 資源消耗類動態疊加詞條快照（供無敵二號近 4 秒滑動視窗即時縮放與進度條顯示）
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DynamicStackSnapshot {
    pub source: String,
    pub rule_text: String,
    pub effect_text: String,
    /// `"mana"` 或 `"life"`
    pub resource: String,
    pub window_secs: f64,
    pub unit_is_pct: bool,
    pub step: f64,
    /// 穩態估算窗口消耗量（未達門檻時亦保留理論消耗，若 `unit_is_pct` 則代表百分比數值）
    pub steady_metric: f64,
    /// 穩態窗口消耗資源絕對值（用於進度條分母）
    pub steady_spent_abs: f64,
    /// 計算資源池（最大魔力或最大生命，用於百分比換算）
    pub pool_max: f64,
    pub steady_stacks: f64,
    pub raw_steady_stacks: f64,
    /// `None` 代表無層數上限（無限疊加）
    pub stack_cap: Option<f64>,
    pub value_cap: Option<f64>,
    /// 本詞條於穩態時對各桶的實際增量（供打樁零卡頓動態縮放）
    pub delta_flat_avg: f64,
    pub delta_inc_pct: f64,
    pub delta_more_pct: f64,
    pub delta_crit_rating_pct: f64,
    pub delta_crit_dmg_pct: f64,
    pub delta_speed_pct: f64,
    pub delta_pen_pct: f64,
    pub steady_value_summary: String,
    pub has_value_cap_hit: bool,
}

/// 耗血／萬藍等資源消耗流派之血量與魔力收支摘要（供面板診斷與無敵二號打樁即時模擬）
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ResourceSustainSummary {
    pub unsealed_life: f64,
    pub unsealed_mana: f64,
    pub uses_life_cost: bool,
    pub life_cost_conv_pct: f64,
    pub base_skill_mana_cost: f64,
    pub cost_multiplier: f64,
    pub mana_cost_per_cast: f64,
    pub life_cost_per_cast: f64,
    pub casts_per_sec: f64,
    pub mana_cost_per_sec: f64,
    pub life_cost_per_sec: f64,
    /// 純每秒持續固定扣藍（如魔力沸騰，不含單次施放固定耗藍與百分比當前魔力消耗）
    #[serde(default)]
    pub mana_drain_per_sec: f64,
    /// 「施放/使用...消耗 X% 當前魔力（可選間隔秒數）」條目，供打樁機按當時剩餘魔力逐次扣除
    #[serde(default)]
    pub cur_mana_cost_entries: Vec<(f64, Option<f64>)>,
    pub mana_regen_speed_inc_pct: f64,
    pub mana_regen_per_sec: f64,
    pub mana_on_hit_per_sec: f64,
    pub mana_recovery_per_sec: f64,
    pub life_regen_speed_inc_pct: f64,
    pub life_regen_per_sec: f64,
    pub life_leech_per_sec: f64,
    pub life_recovery_per_sec: f64,
    pub mana_net_per_sec: f64,
    pub life_net_per_sec: f64,
    pub sustainable_uptime_pct: f64,
    pub is_auto_triggered: bool,
    pub is_resource_spender_build: bool,
    pub status_label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DotSubEngineSummary {
    pub has_dot_skill: bool,
    pub base_hit_sum: f64,
    pub inc_pct: f64,
    pub more_list: Vec<f64>,
    pub affliction_max_pct: f64,
    pub dot_curse_taken_pct: f64,
    pub reap_sec: f64,
    pub reap_recovery_pct: f64,
    pub estimated_dps: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MinionSubEngineSummary {
    pub has_minion_skill: bool,
    pub is_sentry: bool,
    pub base_avg_hit: f64,
    pub inc_pct: f64,
    pub more_list: Vec<f64>,
    pub speed_inc_pct: f64,
    pub speed_more_list: Vec<f64>,
    pub effective_freq: f64,
    pub base_count: i32,
    pub count_bonus: i32,
    pub total_count: i32,
    pub has_same_freq_resonance: bool,
    pub estimated_dps: f64,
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
    #[serde(default)]
    pub flat_by_elem: [Vec<BucketSourceItem>; 5],
    pub inc: Vec<BucketSourceItem>,
    #[serde(default)]
    pub inc_weights: Vec<f64>,
    pub more: Vec<BucketSourceItem>,
    #[serde(default)]
    pub more_weights: Vec<f64>,
    pub taken: Vec<BucketSourceItem>,
    pub crit: Vec<BucketSourceItem>,
    #[serde(default)]
    pub crit_rating_flat: Vec<BucketSourceItem>,
    #[serde(default)]
    pub crit_rating_pct: Vec<BucketSourceItem>,
    #[serde(default)]
    pub crit_damage: Vec<BucketSourceItem>,
    pub double_dmg: Vec<BucketSourceItem>,
    pub penetration: Vec<BucketSourceItem>,
    #[serde(default)]
    pub pen_armor: Vec<BucketSourceItem>,
    #[serde(default)]
    pub pen_by_elem: [Vec<BucketSourceItem>; 5],
    #[serde(default)]
    pub pen_weights: Vec<f64>,
    pub speed: Vec<BucketSourceItem>,
}

/// 生效的賦予輔助技能資訊（供主技能面板下方顯示與 BD 診斷快照輸出）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GrantedSupportInfo {
    pub name: String,
    pub icon_url: String,
    pub base_level: u32,
    pub effective_level: u32,
    pub level_bonus: i32,
    pub source: String,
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
    /// 生效的賦予輔助技能清單（裝備 / 高塔序列 / 天賦 / 石板 / 自訂詞條）
    #[serde(default)]
    pub granted_supports: Vec<GrantedSupportInfo>,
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
    /// 同詞綴額外傷害合併鍵（官方規則：相同額外傷害詞綴先加總再進入疊乘；`None` 表示獨立疊乘）
    group_key: Option<String>,
}

/// 判斷該額外傷害 (More) 來源是否屬於獨立疊乘來源（計算層與 UI 明細共用單一規則）
fn is_independent_more_source(source: &str) -> bool {
    source.starts_with("主動輔助:")
        || source.starts_with("賦予輔助:")
        || source.starts_with("被動:")
        || source.starts_with("裝備光環:")
        || source.starts_with("藥香瓶:")
        || source.starts_with("神格石板:")
        || source.starts_with("悼言:")
        || source.starts_with("三聖")
        || source.starts_with("英雄特性")
        || source.starts_with("主屬性")
        || source.starts_with("技能等級")
        || source.starts_with("基線")
}

/// 將額外傷害詞綴去數值化為合併鍵，使相同詞綴（如主副手＋戒指的「法術迸發釋放的技能額外 +X% 擊中傷害」）先加總再疊乘。
/// 若詞條明寫「疊乘」則回傳 `None`（維持逐條疊乘）。
fn normalize_more_affix_key(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.contains("疊乘") || trimmed.contains("叠乘") {
        return None;
    }
    // 簡繁統一常見字，避免簡繁混用導致同詞未合併
    let unified: String = trimmed
        .chars()
        .map(|c| match c {
            '额' => '額',
            '伤' => '傷',
            '击' => '擊',
            '术' => '術',
            '发' => '發',
            '释' => '釋',
            '护' => '護',
            '电' => '電',
            '蚀' => '蝕',
            '圣' => '聖',
            '层' => '層',
            '与' => '與',
            '时' => '時',
            '对' => '對',
            '为' => '為',
            '点' => '點',
            '单' => '單',
            '双' => '雙',
            '连' => '連',
            _ => c,
        })
        .collect();

    // 處理 OCR 黏連前綴（例：「法術迸發上限 +1法術迸發釋放的技能額外 +13% 擊中傷害」）：
    // 若「額外」之前不含「每」（非疊層詞條），且出現「數字後緊接中文字」的分句點，切取後方真正的額外傷害子句。
    let clause: &str = if let Some(more_pos) = unified.find("額外") {
        let prefix = &unified[..more_pos];
        if !prefix.contains('每') {
            let mut split_idx = 0usize;
            let mut prev_digit = false;
            for (idx, ch) in prefix.char_indices() {
                if prev_digit && !ch.is_ascii() && !ch.is_whitespace() && !matches!(ch, '（' | '）' | '，' | '。' | '：' | '；' | '＋' | '－' | '％') {
                    split_idx = idx;
                }
                prev_digit = ch.is_ascii_digit() || ch == '%';
            }
            &unified[split_idx..]
        } else {
            &unified
        }
    } else {
        &unified
    };

    // 去除結尾括號附註（如「（4 層）」）再抽離純文字鍵
    let clean_clause = clause.split("（").next().unwrap_or(clause);
    let mut key = String::with_capacity(clean_clause.len());
    for ch in clean_clause.chars() {
        if ch.is_ascii_digit()
            || matches!(
                ch,
                '+' | '-' | '＋' | '－' | '.' | '%' | '–' | '—' | '~' | '(' | ')' | '（' | '）'
                    | ',' | '，' | ';' | '；' | ':' | '：' | '。'
            )
            || ch.is_whitespace()
        {
            continue;
        }
        key.push(ch);
    }
    if key.is_empty() {
        None
    } else {
        Some(key)
    }
}

/// 將 UI 明細 `sources.more` 中共享相同 `normalize_more_affix_key` 的項目合併為單一加總列，
/// 讓顯示明細與實際疊乘公式（同詞先加總再疊乘）完全一致，並保留每個條目的元素遮罩供切片權重對帳。
fn merge_more_sources_for_display_with_masks(
    items: Vec<BucketSourceItem>,
    mask_by_idx: &std::collections::HashMap<usize, u8>,
) -> (Vec<BucketSourceItem>, Vec<u8>) {
    fn extract_pct(val_text: &str) -> Option<f64> {
        let start = val_text.find('(')?;
        let inner = &val_text[start + 1..];
        let end = inner.find('%')?;
        let slice = inner[..end].trim();
        let num_str = slice
            .rsplit(|c: char| !(c.is_ascii_digit() || c == '.' || c == '+' || c == '-'))
            .next()?;
        num_str.parse::<f64>().ok()
    }

    struct GroupAcc {
        sources: Vec<String>,
        pcts: Vec<f64>,
        total_pct: f64,
        first_item: BucketSourceItem,
        elem_mask: u8,
    }

    enum OutSlot {
        Single(BucketSourceItem, u8),
        GroupIdx(usize),
    }

    let mut slots: Vec<OutSlot> = Vec::with_capacity(items.len());
    let mut groups: Vec<GroupAcc> = Vec::new();
    let mut key_to_group: std::collections::HashMap<String, usize> = std::collections::HashMap::new();

    for (idx, item) in items.into_iter().enumerate() {
        let mask = mask_by_idx.get(&idx).copied().unwrap_or(0x1F);
        let is_independent = is_independent_more_source(&item.source);

        if !is_independent {
            if let (Some(k), Some(pct)) = (normalize_more_affix_key(&item.detail), extract_pct(&item.value_text)) {
                if let Some(&gidx) = key_to_group.get(&k) {
                    let g = &mut groups[gidx];
                    g.sources.push(item.source);
                    g.pcts.push(pct);
                    g.total_pct += pct;
                    g.elem_mask |= mask;
                } else {
                    let gidx = groups.len();
                    key_to_group.insert(k, gidx);
                    groups.push(GroupAcc {
                        sources: vec![item.source.clone()],
                        pcts: vec![pct],
                        total_pct: pct,
                        first_item: item,
                        elem_mask: mask,
                    });
                    slots.push(OutSlot::GroupIdx(gidx));
                }
                continue;
            }
        }
        slots.push(OutSlot::Single(item, mask));
    }

    let mut out_items = Vec::with_capacity(slots.len());
    let mut out_masks = Vec::with_capacity(slots.len());
    for slot in slots {
        match slot {
            OutSlot::Single(it, m) => {
                out_items.push(it);
                out_masks.push(m);
            }
            OutSlot::GroupIdx(gidx) => {
                let g = &groups[gidx];
                if g.pcts.len() <= 1 {
                    out_items.push(g.first_item.clone());
                    out_masks.push(g.elem_mask);
                } else {
                    let pct_breakdown: Vec<String> = g.pcts.iter().map(|p| format!("{:+.1}%", p)).collect();
                    out_items.push(BucketSourceItem {
                        source: format!("同詞加總×{} ({})", g.pcts.len(), g.sources.join(" + ")),
                        detail: format!("{}（各件明細：{}）", g.first_item.detail, pct_breakdown.join(" / ")),
                        value_text: format!(
                            "×{:.3} (合計 {:+.1}%)",
                            (1.0 + g.total_pct / 100.0).max(0.0),
                            g.total_pct
                        ),
                    });
                    out_masks.push(g.elem_mask);
                }
            }
        }
    }
    (out_items, out_masks)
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
    dot_taken_pct: f64,
    es_recharge_speed_pct: f64,
    cull_threshold_pct: f64,
    licorice_slot2_valid: bool,
    flat_crit_rating: f64,
    crit_rating_pct: f64,
    more_crit_rating_pct: Vec<f64>,
    crit_damage_pct: f64,
    speed_pct: f64,
    more_speed_pct: Vec<f64>,
    // 獨立追蹤攻速 / 施法速度（供 慾求無厭 / 穩紮穩打 轉換至法術迸發充能速度，不受主技能型態過濾）
    attack_speed_inc_pct: f64,
    cast_speed_inc_pct: f64,
    cast_speed_more_pct: Vec<f64>,
    // 法術迸發（上限與充能速度）
    spell_burst_max: i32,
    spell_burst_charge_inc_pct: f64,
    spell_burst_charge_more_pct: Vec<f64>,
    play_safe_more_charge_parsed: bool,
    play_safe_more_dmg_parsed: bool,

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

    // 資源消耗與回復（耗血 / 萬藍收支）
    mana_regen_speed_inc: f64,
    mana_regen_pct_sec: f64,
    mana_regen_flat_sec: f64,
    mana_on_hit_flat: f64,
    mana_on_hit_pct: f64,
    mana_on_hit_icd_flat_sec: f64,
    mana_on_hit_icd_pct_sec: f64,
    life_regen_speed_inc: f64,
    life_regen_pct_sec: f64,
    life_regen_flat_sec: f64,
    life_return_inc: f64,
    life_on_hit_flat: f64,
    life_on_hit_pct: f64,
    life_on_hit_icd_flat_sec: f64,
    life_on_hit_icd_pct_sec: f64,
    mana_cost_inc_pct: f64,
    mana_cost_more_pct: Vec<f64>,
    mana_cost_flat_add: f64,
    /// 固定技能消耗覆蓋（如「大法師之手」：技能消耗固定為 1–100）
    mana_cost_fixed_override: Option<f64>,
    mana_cost_to_life_pct: f64,
    extra_mana_cost_pct_max: f64,
    /// 施放核心技能時額外消耗當前魔力%（如秘術師「施放核心技能時，消耗 4% 當前魔力」；不導致卡招，穩態耗藍收斂至回魔空間）
    extra_mana_cost_pct_cur: f64,
    cur_mana_cost_sources: Vec<(f64, Option<f64>)>,
    extra_life_cost_pct_max: f64,
    extra_mana_drain_pct_sec: f64,
    extra_life_drain_pct_sec: f64,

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
    proj_speed_inc_pct: f64,
    proj_speed_more_pct: Vec<f64>,
    move_speed_inc: f64,
    move_speed_more: Vec<f64>,
    reap_recovery_pct: f64,
    aura_effect_pct: f64,
    sealed_mana_comp_pct: f64,

    // 進階裝備統計 / 動態縮放 / 固定覆寫
    block_ratio_pct: f64,
    damage_buffer_pct: f64,
    defense_inc_pct: f64,
    non_phys_armor_eff_pct: f64,
    /// 已收集的結構化異常／控制狀態效果（由 `effects::StatusDefenseSystem` 統一結算）
    status_effects: Vec<crate::effects::Effect>,
    skill_level_bonus: i32,
    skill_lv_all: i32,
    skill_lv_active: i32,
    skill_lv_passive: i32,
    skill_lv_core: i32,
    skill_lv_support: i32,
    skill_lv_spell: i32,
    skill_lv_attack: i32,
    skill_lv_proj: i32,
    skill_lv_phys: i32,
    skill_lv_erosion: i32,
    skill_cooldown_pct: f64,
    skill_duration_pct: f64,
    incoming_conv: [[f64; 5]; 5],
    lucky_crit: bool,
    lucky_damage: bool,
    very_lucky_damage: bool,
    unlucky_damage: bool,
    lucky_block: bool,
    no_main_attr_more: bool,
    crit_no_extra_dmg: bool,
    cannot_block_attack: bool,
    fixed_fire_res: Option<f64>,
    fixed_weapon_crit: Option<f64>,
    fixed_weapon_speed: Option<f64>,
    fixed_move_speed_pct: Option<f64>,
    scaling_lines: Vec<(String, String, f64)>,

    // 特殊傳奇詞綴（三相 / 三聖 / 悼神）
    trinity_pen_from_min_res: bool,
    trinity_law_tier: u8, // 0=無, 1=三相律法(五倍), 2=三相聖律(六倍)
    three_saints_res_per_lv: Option<f64>,
    three_saints_mantra_tier: u8, // 0=無, 1=三聖真言(+36%), 2=三聖神諭(+39%)
    elem_skill_lv_fire: i32,
    elem_skill_lv_cold: i32,
    elem_skill_lv_lightning: i32,
    elem_skill_lv_applied_to_main: i32,
    dirge_knowledge: bool,
    dirge_war_always_crit: bool,
    dirge_warlord_fire_cap_share: bool,

    active_affix_count: usize,
    unverified_notes: Vec<String>,
    sources: BucketSources,
    stat_sources: std::collections::BTreeMap<String, Vec<BucketSourceItem>>,
    empower_triggers: Vec<TriggerEffectSnapshot>,
    dynamic_stacks: Vec<DynamicStackSnapshot>,
    recent_4s_mana_spent: f64,
    recent_4s_life_spent: f64,
    active_empower_skill_count: usize,
    active_defensive_skill_count: usize,
    active_curse_skill_count: usize,
    inc_mask_by_idx: std::collections::HashMap<usize, u8>,
    more_mask_by_idx: std::collections::HashMap<usize, u8>,
    pen_mask_by_idx: std::collections::HashMap<usize, u8>,
    dot_only_inc_indices: std::collections::HashSet<usize>,
    dot_only_more_indices: std::collections::HashSet<usize>,
    minion_only_inc_indices: std::collections::HashSet<usize>,
    minion_only_more_indices: std::collections::HashSet<usize>,
}

fn push_inc_source(acc: &mut AggregatedStats, item: BucketSourceItem, mask: u8) {
    let idx = acc.sources.inc.len();
    acc.inc_mask_by_idx.insert(idx, mask);
    acc.sources.inc.push(item);
}

fn push_more_source(acc: &mut AggregatedStats, item: BucketSourceItem, mask: u8) {
    let idx = acc.sources.more.len();
    acc.more_mask_by_idx.insert(idx, mask);
    acc.sources.more.push(item);
}

fn push_pen_source(acc: &mut AggregatedStats, item: BucketSourceItem, mask: u8) {
    let idx = acc.sources.penetration.len();
    acc.pen_mask_by_idx.insert(idx, mask);
    acc.sources.penetration.push(item);
}

/// 檢查詞條的技能型態作用域是否符合當前主技能（攻擊/法術/近戰/投射物/範圍/持續/召喚）
fn scope_matches_skill(stat_id: &str, skill: &SkillProfile) -> bool {
    let tokens: Vec<&str> = stat_id.split('_').collect();
    if tokens.contains(&"bothatkspell") {
        // 複合「攻擊和法術」詞綴對攻擊與法術皆放行，只繼續檢查近戰/遠程/投射物/範圍/持續/召喚等其餘標籤
    } else {
        if tokens.contains(&"spell") && !skill.is_spell {
            let is_spell_dmg = (stat_id.starts_with("inc_") || stat_id.starts_with("more_"))
                && !tokens.contains(&"crit")
                && !tokens.contains(&"speed")
                && !tokens.contains(&"burst")
                && !tokens.contains(&"flat");
            if !(skill.spell_dmg_applies_to_attack && is_spell_dmg) {
                return false;
            }
        }
        if tokens.contains(&"attack") && skill.is_spell {
            return false;
        }
        if tokens.contains(&"cast") && !skill.is_spell {
            return false;
        }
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

/// 解析「關鍵字緊鄰前方」的帶正負號數值（回傳 `(數值, 是否為百分比)`），避免複合詞綴抓錯前面的數字
/// 例如：`+18% 最大魔力， +140 技能消耗` 查 `技能消耗` 會精準回傳 `Some((140.0, false))`
fn parse_signed_num_before(s: &str, keyword: &str) -> Option<(f64, bool)> {
    let idx = s.find(keyword)?;
    let prefix = s[..idx].trim_end();
    if prefix.is_empty() {
        return None;
    }
    let (prefix_no_pct, is_pct) = if let Some(stripped) = prefix.strip_suffix('%') {
        (stripped.trim_end(), true)
    } else {
        (prefix, false)
    };
    let chars: Vec<char> = prefix_no_pct.chars().collect();
    if chars.is_empty() {
        return None;
    }
    let mut end = chars.len();
    let mut start = end;
    while start > 0 && (chars[start - 1].is_ascii_digit() || chars[start - 1] == '.') {
        start -= 1;
    }
    if start == end {
        return None;
    }
    let mut neg = false;
    if start > 0 && (chars[start - 1] == '-' || chars[start - 1] == '－') {
        neg = true;
    } else if start > 0 && chars[start - 1] == '+' {
        // explicit positive sign
    }
    let num_str: String = chars[start..end].iter().collect();
    let v = num_str.parse::<f64>().ok()?;
    end = start;
    let _ = end;
    Some((if neg { -v } else { v }, is_pct))
}

/// 解析血／藍消耗與回復詞綴（涵蓋魔力/生命自然恢復速度、每秒回復、返還、擊中回復、魔耗轉血耗、±X 技能消耗與額外耗藍/耗血）
fn collect_sustain_affix_line(
    acc: &mut AggregatedStats,
    raw: &str,
    source_label: &str,
    is_spell: bool,
) {
    let t = raw.trim();
    if t.is_empty() {
        return;
    }
    let norm = t
        .replace('复', "復")
        .replace('还', "還")
        .replace('转', "轉")
        .replace('为', "為")
        .replace('击', "擊")
        .replace('额', "額")
        .replace('点', "點")
        .replace('术', "術");

    let parse_first_num = |s: &str| -> Option<f64> {
        let chars: Vec<char> = s.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            if chars[i].is_ascii_digit()
                || ((chars[i] == '+' || chars[i] == '-' || chars[i] == '－')
                    && i + 1 < chars.len()
                    && chars[i + 1].is_ascii_digit())
            {
                let neg = chars[i] == '-' || chars[i] == '－';
                let mut j = if chars[i] == '+' || neg { i + 1 } else { i };
                let mut buf = String::new();
                while j < chars.len() && (chars[j].is_ascii_digit() || chars[j] == '.') {
                    buf.push(chars[j]);
                    j += 1;
                }
                if let Ok(v) = buf.parse::<f64>() {
                    return Some(if neg { -v } else { v });
                }
            }
            i += 1;
        }
        None
    };

    if let Some(v) = parse_signed_pct_before(&norm, "魔力自然恢復速度")
        .or_else(|| parse_signed_pct_before(&norm, "魔力自然回復速度"))
        .or_else(|| parse_signed_pct_before(&norm, "魔力再生"))
    {
        acc.mana_regen_speed_inc += v;
        push_stat_src(acc, "魔力自然恢復速度", source_label, t, format!("{:+.1}%", v));
    }
    if let Some(v) = parse_signed_pct_before(&norm, "生命自然恢復速度")
        .or_else(|| parse_signed_pct_before(&norm, "生命自然回復速度"))
    {
        acc.life_regen_speed_inc += v;
        push_stat_src(acc, "生命自然恢復速度", source_label, t, format!("{:+.1}%", v));
    }
    if let Some(v) = parse_signed_pct_before(&norm, "生命返還") {
        acc.life_return_inc += v;
        push_stat_src(acc, "生命返還", source_label, t, format!("{:+.1}%", v));
    }
    if (norm.contains("每秒自然回復")
        || norm.contains("每秒回復")
        || norm.contains("每秒自然恢復")
        || norm.contains("每秒恢復"))
        && !norm.contains("魔靈重聚")
    {
        if let Some(v) = parse_first_num(&norm) {
            if norm.contains("魔力") {
                if norm.contains('%') {
                    acc.mana_regen_pct_sec += v;
                    push_stat_src(acc, "每秒魔力回復", source_label, t, format!("+{:.2}% 最大魔力/s", v));
                } else {
                    acc.mana_regen_flat_sec += v;
                    push_stat_src(acc, "每秒魔力回復", source_label, t, format!("+{:.1} /s", v));
                }
            } else if norm.contains("生命") {
                if norm.contains('%') {
                    acc.life_regen_pct_sec += v;
                    push_stat_src(acc, "每秒生命回復", source_label, t, format!("+{:.2}% 最大生命/s", v));
                } else {
                    acc.life_regen_flat_sec += v;
                    push_stat_src(acc, "每秒生命回復", source_label, t, format!("+{:.1} /s", v));
                }
            }
        }
    }
    if norm.contains("擊中時回復")
        || norm.contains("擊中回復")
        || norm.contains("擊中時恢復")
        || norm.contains("擊中恢復")
        || norm.contains("擊中時，恢復")
        || norm.contains("擊中時,恢復")
        || norm.contains("擊中時，回復")
        || norm.contains("擊中時,回復")
    {
        if let Some(v) = parse_first_num(&norm) {
            // 若帶有「間隔 X 秒」內建冷卻（如秘術師「擊中時，恢復 18 魔力，間隔0.1秒」），依冷卻上限換算每秒最大回復
            let icd_sec = norm
                .find("間隔")
                .or_else(|| norm.find("间隔"))
                .and_then(|pos| parse_first_num(&norm[pos..]))
                .filter(|&s| s > 0.0);
            if norm.contains("魔力") {
                if let Some(icd) = icd_sec {
                    let per_sec = v / icd;
                    if norm.contains('%') {
                        acc.mana_on_hit_icd_pct_sec += per_sec;
                        push_stat_src(acc, "擊中回復魔力(間隔上限)", source_label, t, format!("+{:.2}%/s", per_sec));
                    } else {
                        acc.mana_on_hit_icd_flat_sec += per_sec;
                        push_stat_src(acc, "擊中回復魔力(間隔上限)", source_label, t, format!("+{:.1}/s", per_sec));
                    }
                } else {
                    if norm.contains('%') {
                        acc.mana_on_hit_pct += v;
                    } else {
                        acc.mana_on_hit_flat += v;
                    }
                    push_stat_src(acc, "擊中回復魔力", source_label, t, format!("+{:.1}", v));
                }
            } else if norm.contains("生命") {
                if let Some(icd) = icd_sec {
                    let per_sec = v / icd;
                    if norm.contains('%') {
                        acc.life_on_hit_icd_pct_sec += per_sec;
                        push_stat_src(acc, "擊中回復生命(間隔上限)", source_label, t, format!("+{:.2}%/s", per_sec));
                    } else {
                        acc.life_on_hit_icd_flat_sec += per_sec;
                        push_stat_src(acc, "擊中回復生命(間隔上限)", source_label, t, format!("+{:.1}/s", per_sec));
                    }
                } else {
                    if norm.contains('%') {
                        acc.life_on_hit_pct += v;
                    } else {
                        acc.life_on_hit_flat += v;
                    }
                    push_stat_src(acc, "擊中回復生命", source_label, t, format!("+{:.1}", v));
                }
            }
        }
    }
    if norm.contains("魔力消耗")
        && (norm.contains("轉換為生命消耗") || norm.contains("轉化為生命消耗") || norm.contains("替代為生命消耗"))
    {
        let conv = parse_first_num(&norm).unwrap_or(100.0).clamp(0.0, 100.0);
        acc.mana_cost_to_life_pct = (acc.mana_cost_to_life_pct + conv).min(100.0);
        push_stat_src(acc, "魔耗轉血耗", source_label, t, format!("{:.0}%", conv));
    }

    // 大法師之手等固定技能消耗覆蓋（「技能消耗固定為 100」）
    if let Some(pos) = norm.find("技能消耗固定為").or_else(|| norm.find("技能消耗固定为")) {
        let after = &norm[pos..];
        if let Some(v) = parse_first_num(after) {
            acc.mana_cost_fixed_override = Some(v.max(0.0));
            push_stat_src(acc, "固定技能消耗覆蓋", source_label, t, format!("固定 {:.0}", v.max(0.0)));
        }
    }

    // 技能消耗（支援官方完整寫法：-4 技能消耗、-4 攻擊技能消耗、-4 法術技能消耗、+18% 最大魔力，+140 技能消耗、+8% 技能消耗、額外 +25% 技能消耗、魔力消耗倍率）
    let mut matched_skill_cost = false;
    let cost_keywords: &[(&str, Option<bool>)] = &[
        ("攻擊技能消耗", Some(false)),
        ("法術技能消耗", Some(true)),
        ("技能魔力消耗", None),
        ("魔力消耗倍率", None),
        ("技能消耗", None),
    ];
    for &(kw, req_spell) in cost_keywords {
        if !norm.contains(kw) {
            continue;
        }
        if let Some(need_spell) = req_spell {
            if need_spell != is_spell {
                matched_skill_cost = true;
                break;
            }
        }
        if let Some((v, is_pct)) = parse_signed_num_before(&norm, kw) {
            if is_pct {
                // 判斷「額外」是否在該關鍵字所在分句內
                let kw_pos = norm.find(kw).unwrap_or(0);
                let clause_start = norm[..kw_pos]
                    .rfind(|c| c == '，' || c == ',' || c == '；' || c == ';')
                    .map(|p| p + 1)
                    .unwrap_or(0);
                let clause = &norm[clause_start..kw_pos];
                if clause.contains("額外") {
                    acc.mana_cost_more_pct.push(v);
                } else {
                    acc.mana_cost_inc_pct += v;
                }
                push_stat_src(acc, "技能消耗倍率", source_label, t, format!("{:+.1}%", v));
            } else {
                acc.mana_cost_flat_add += v;
                push_stat_src(acc, "固定技能消耗", source_label, t, format!("{:+.1}", v));
            }
            matched_skill_cost = true;
            break;
        }
    }
    let _ = matched_skill_cost;

    if (norm.contains("額外消耗")
        || norm.contains("施放時消耗")
        || norm.contains("施放核心技能時，消耗")
        || norm.contains("施放核心技能時,消耗")
        || norm.contains("施放核心技能時消耗")
        || norm.contains("使用技能時消耗")
        || norm.contains("使用技能時，消耗")
        || norm.contains("使用技能時,消耗")
        || norm.contains("使用技能消耗"))
        && norm.contains('%')
    {
        if let Some(v) = parse_first_num(&norm) {
            if norm.contains("魔力") {
                if norm.contains("當前魔力") || norm.contains("当前魔力") {
                    let icd_sec = norm
                        .find("間隔")
                        .or_else(|| norm.find("间隔"))
                        .and_then(|pos| parse_first_num(&norm[pos..]))
                        .filter(|&s| s > 0.0);
                    acc.extra_mana_cost_pct_cur += v.abs();
                    acc.cur_mana_cost_sources.push((v.abs(), icd_sec));
                    let detail = if let Some(s) = icd_sec {
                        format!("{:.1}% 當前魔力 (間隔 {:.2}s)", v.abs(), s)
                    } else {
                        format!("{:.1}% 當前魔力", v.abs())
                    };
                    push_stat_src(acc, "施放消耗當前魔力", source_label, t, detail);
                } else {
                    acc.extra_mana_cost_pct_max += v.abs();
                    push_stat_src(acc, "額外百分比耗藍", source_label, t, format!("{:.1}%", v.abs()));
                }
            } else if norm.contains("生命") {
                acc.extra_life_cost_pct_max += v.abs();
                push_stat_src(acc, "額外百分比耗血", source_label, t, format!("{:.1}%", v.abs()));
            }
        }
    }
    if (norm.contains("每秒失去") || norm.contains("每秒消耗")) && norm.contains('%') {
        if let Some(v) = parse_first_num(&norm) {
            if norm.contains("魔力") {
                acc.extra_mana_drain_pct_sec += v.abs();
                push_stat_src(acc, "每秒持續耗藍", source_label, t, format!("{:.1}%/s", v.abs()));
            } else if norm.contains("生命") {
                acc.extra_life_drain_pct_sec += v.abs();
                push_stat_src(acc, "每秒持續耗血", source_label, t, format!("{:.1}%/s", v.abs()));
            }
        }
    }
}

fn collect_affix(
    acc: &mut AggregatedStats,
    affix: &ParsedAffix,
    source_label: &str,
    skill: &SkillProfile,
    include_unverified: bool,
) {
    // 舊版存檔可能將新支援詞條（例如「60% 受到的腐蝕傷害轉化為冰冷傷害」）快取為 Unclassified；即時重解析以確保自動生效
    if affix.bucket == DamageBucket::Unclassified && !affix.raw_text.trim().is_empty() {
        let reparsed = crate::ocr::parse_affix_block(&affix.raw_text, affix.confidence.max(0.9), 0.85);
        if reparsed
            .iter()
            .any(|p| p.bucket != DamageBucket::Unclassified && !p.values.is_empty())
        {
            for p in &reparsed {
                if p.bucket != DamageBucket::Unclassified {
                    collect_affix(acc, p, source_label, skill, include_unverified);
                }
            }
            return;
        }
    }
    // 無論主計算桶是否分類，先同步擷取血／藍消耗與回復詞綴
    collect_sustain_affix_line(acc, &affix.raw_text, source_label, skill.is_spell);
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

    // 武器本地詞條（該裝備附加點傷 / 該裝備物理傷害 / 該裝備攻擊暴擊值 / 該裝備攻擊速度）已由武器本地面板計算，絕不可當全域詞綴重複計入
    if is_local_weapon_affix_line(&affix.raw_text)
        && matches!(
            affix.bucket,
            DamageBucket::FlatDamage
                | DamageBucket::IncreasedDamage
                | DamageBucket::CritRating
                | DamageBucket::FlatCritRating
                | DamageBucket::AttackCastSpeed
        )
    {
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
            let flat_item = BucketSourceItem {
                source: src,
                detail: det,
                value_text: format!("{:.0}~{:.0}", min_v, max_v),
            };
            acc.sources.flat_by_elem[elem as usize].push(flat_item.clone());
            acc.sources.flat.push(flat_item);
        }
        DamageBucket::DamageConversion => {
            acc.active_affix_count += 1;
            if let Some(rest) = sid.strip_prefix("conv_") {
                if let Some((from_s, to_s)) = rest.split_once("_to_") {
                    let from_elems: &[ElemIdx] = match from_s {
                        "elem" => &[ElemIdx::Lightning, ElemIdx::Cold, ElemIdx::Fire],
                        _ => ElemIdx::from_tag(from_s)
                            .map(|e| match e {
                                ElemIdx::Phys => &[ElemIdx::Phys][..],
                                ElemIdx::Lightning => &[ElemIdx::Lightning][..],
                                ElemIdx::Cold => &[ElemIdx::Cold][..],
                                ElemIdx::Fire => &[ElemIdx::Fire][..],
                                ElemIdx::Erosion => &[ElemIdx::Erosion][..],
                            })
                            .unwrap_or(&[]),
                    };
                    let to_elems: &[ElemIdx] = match to_s {
                        "elem" => &[ElemIdx::Lightning, ElemIdx::Cold, ElemIdx::Fire],
                        _ => ElemIdx::from_tag(to_s)
                            .map(|e| match e {
                                ElemIdx::Phys => &[ElemIdx::Phys][..],
                                ElemIdx::Lightning => &[ElemIdx::Lightning][..],
                                ElemIdx::Cold => &[ElemIdx::Cold][..],
                                ElemIdx::Fire => &[ElemIdx::Fire][..],
                                ElemIdx::Erosion => &[ElemIdx::Erosion][..],
                            })
                            .unwrap_or(&[]),
                    };
                    let split = if to_s == "elem" && !to_elems.is_empty() {
                        v0.max(0.0) / (to_elems.len() as f64)
                    } else {
                        v0.max(0.0)
                    };
                    let mut applied = false;
                    for &f in from_elems {
                        for &t in to_elems {
                            // 火炬編年史：只能從低優先級轉化為高優先級（物理→閃電→冰冷→火焰→腐蝕）
                            if (f as usize) < (t as usize) {
                                acc.conversions[f as usize][t as usize] += split;
                                applied = true;
                            }
                        }
                    }
                    if applied {
                        push_stat_src(
                            acc,
                            "傷害轉化",
                            source_label,
                            &affix.raw_text,
                            format!("{}→{} {:.0}%", from_s, to_s, v0.max(0.0)),
                        );
                    }
                }
            }
        }
        DamageBucket::GainAsExtra => {
            acc.active_affix_count += 1;
            if let Some(rest) = sid.strip_prefix("gain_") {
                if let Some((from_s, to_s)) = rest.split_once("_to_") {
                    let from_elems: &[ElemIdx] = match from_s {
                        "elem" => &[ElemIdx::Lightning, ElemIdx::Cold, ElemIdx::Fire],
                        "non_erosion" => &[ElemIdx::Phys, ElemIdx::Lightning, ElemIdx::Cold, ElemIdx::Fire],
                        "non_phys" => &[ElemIdx::Lightning, ElemIdx::Cold, ElemIdx::Fire, ElemIdx::Erosion],
                        "non_fire" => &[ElemIdx::Phys, ElemIdx::Lightning, ElemIdx::Cold, ElemIdx::Erosion],
                        "non_cold" => &[ElemIdx::Phys, ElemIdx::Lightning, ElemIdx::Fire, ElemIdx::Erosion],
                        "non_lightning" => &[ElemIdx::Phys, ElemIdx::Cold, ElemIdx::Fire, ElemIdx::Erosion],
                        "non_elem" => &[ElemIdx::Phys, ElemIdx::Erosion],
                        _ => ElemIdx::from_tag(from_s)
                            .map(|e| match e {
                                ElemIdx::Phys => &[ElemIdx::Phys][..],
                                ElemIdx::Lightning => &[ElemIdx::Lightning][..],
                                ElemIdx::Cold => &[ElemIdx::Cold][..],
                                ElemIdx::Fire => &[ElemIdx::Fire][..],
                                ElemIdx::Erosion => &[ElemIdx::Erosion][..],
                            })
                            .unwrap_or(&[]),
                    };
                    let to_elems: &[ElemIdx] = match to_s {
                        "elem" => &[ElemIdx::Lightning, ElemIdx::Cold, ElemIdx::Fire],
                        _ => ElemIdx::from_tag(to_s)
                            .map(|e| match e {
                                ElemIdx::Phys => &[ElemIdx::Phys][..],
                                ElemIdx::Lightning => &[ElemIdx::Lightning][..],
                                ElemIdx::Cold => &[ElemIdx::Cold][..],
                                ElemIdx::Fire => &[ElemIdx::Fire][..],
                                ElemIdx::Erosion => &[ElemIdx::Erosion][..],
                            })
                            .unwrap_or(&[]),
                    };
                    // 若目標為「元素傷害」（隨機/均分三元素），總額外比例除以 3 避免 3 倍高估
                    let per_target = if to_s == "elem" && !to_elems.is_empty() {
                        v0.max(0.0) / (to_elems.len() as f64)
                    } else {
                        v0.max(0.0)
                    };
                    let mut applied = false;
                    for &f in from_elems {
                        for &t in to_elems {
                            acc.gain_as_extra[f as usize][t as usize] += per_target;
                            applied = true;
                        }
                    }
                    if applied {
                        push_stat_src(
                            acc,
                            "額外獲得屬性傷害",
                            source_label,
                            &affix.raw_text,
                            format!("{}→額外{} +{:.1}%", from_s, to_s, v0.max(0.0)),
                        );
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
            let inc_idx = acc.inc_mods.len();
            if sid.split('_').any(|t| t == "dot") {
                acc.dot_only_inc_indices.insert(inc_idx);
            }
            if sid.split('_').any(|t| t == "minion") {
                acc.minion_only_inc_indices.insert(inc_idx);
            }
            acc.inc_mods.push(ElemModEntry {
                elem_mask: mask,
                value_pct: v0,
                group_key: None,
            });
            push_inc_source(
                acc,
                BucketSourceItem {
                    source: src,
                    detail: det,
                    value_text: format!("{:+.1}% (Inc)", v0),
                },
                mask,
            );
        }
        DamageBucket::MoreDamage => {
            if !scope_matches_skill(sid, skill) {
                acc.unverified_notes
                    .push(format!("[未生效:技能型態不符][{}] {}", source_label, det));
                return;
            }
            acc.active_affix_count += 1;
            let mask = elem_mask_from_stat_id(sid);
            let is_independent_source = is_independent_more_source(source_label);
            let group_key = if is_independent_source {
                None
            } else {
                normalize_more_affix_key(&affix.raw_text)
            };
            if (affix.raw_text.contains("法術迸發釋放") || affix.raw_text.contains("法术迸发释放"))
                && (v0 - 40.0).abs() < 0.5
            {
                acc.play_safe_more_dmg_parsed = true;
            }
            let more_idx = acc.more_mods.len();
            if sid.split('_').any(|t| t == "dot") {
                acc.dot_only_more_indices.insert(more_idx);
            }
            if sid.split('_').any(|t| t == "minion") {
                acc.minion_only_more_indices.insert(more_idx);
            }
            acc.more_mods.push(ElemModEntry {
                elem_mask: mask,
                value_pct: v0,
                group_key,
            });
            push_more_source(
                acc,
                BucketSourceItem {
                    source: src,
                    detail: det,
                    value_text: format!("×{:.3} (額外 {:+.1}%)", (1.0 + v0 / 100.0).max(0.0), v0),
                },
                mask,
            );
        }
        DamageBucket::DamageTaken => {
            acc.active_affix_count += 1;
            if sid == "taken_dot" {
                acc.dot_taken_pct += v0;
                push_stat_src(acc, "持續傷害承受", source_label, &affix.raw_text, format!("{:+.1}% (DoT)", v0));
            } else {
                acc.taken_pct += v0;
                acc.sources.taken.push(BucketSourceItem {
                    source: src,
                    detail: det,
                    value_text: format!("{:+.1}%", v0),
                });
            }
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
            let item = BucketSourceItem {
                source: src,
                detail: det,
                value_text: format!("{:+.1}% 暴傷", v0),
            };
            acc.sources.crit_damage.push(item.clone());
            acc.sources.crit.push(item);
        }
        DamageBucket::AttackCastSpeed => {
            if !sid.ends_with("_minion") {
                if sid == "attack_cast_speed_attack" {
                    acc.attack_speed_inc_pct += v0;
                } else if sid == "attack_cast_speed_cast" {
                    acc.cast_speed_inc_pct += v0;
                } else {
                    acc.attack_speed_inc_pct += v0;
                    acc.cast_speed_inc_pct += v0;
                }
            }
            if !scope_matches_skill(sid, skill) {
                return;
            }
            acc.active_affix_count += 1;
            acc.speed_pct += v0;
            acc.sources.speed.push(BucketSourceItem {
                source: src.clone(),
                detail: det.clone(),
                value_text: format!("{:+.1}% 速 (Inc)", v0),
            });
            push_stat_src(acc, "攻擊與施法速度", &src, &det, format!("{:+.1}% (Inc)", v0));
        }
        DamageBucket::MoreSpeed => {
            if !sid.ends_with("_minion") && (sid == "more_speed_cast" || sid == "more_speed") {
                acc.cast_speed_more_pct.push(v0);
            }
            if !scope_matches_skill(sid, skill) {
                return;
            }
            acc.active_affix_count += 1;
            acc.more_speed_pct.push(v0);
            acc.sources.speed.push(BucketSourceItem {
                source: src.clone(),
                detail: det.clone(),
                value_text: format!("額外 {:+.1}% 速 (More)", v0),
            });
            push_stat_src(acc, "攻擊與施法速度", &src, &det, format!("額外 {:+.1}% (More)", v0));
        }
        DamageBucket::Penetration => {
            acc.active_affix_count += 1;
            let pen_item = BucketSourceItem {
                source: src,
                detail: det,
                value_text: format!("{:+.1}% 穿透", v0),
            };
            let pen_mask = if sid == "pen_armor" {
                acc.pen_armor_pct += v0;
                acc.sources.pen_armor.push(pen_item.clone());
                0x20
            } else if sid == "pen_fire" {
                acc.pen_elem[ElemIdx::Fire as usize] += v0;
                acc.sources.pen_by_elem[ElemIdx::Fire as usize].push(pen_item.clone());
                ElemIdx::Fire.bit()
            } else if sid == "pen_cold" {
                acc.pen_elem[ElemIdx::Cold as usize] += v0;
                acc.sources.pen_by_elem[ElemIdx::Cold as usize].push(pen_item.clone());
                ElemIdx::Cold.bit()
            } else if sid == "pen_lightning" {
                acc.pen_elem[ElemIdx::Lightning as usize] += v0;
                acc.sources.pen_by_elem[ElemIdx::Lightning as usize].push(pen_item.clone());
                ElemIdx::Lightning.bit()
            } else if sid == "pen_erosion" {
                acc.pen_elem[ElemIdx::Erosion as usize] += v0;
                acc.sources.pen_by_elem[ElemIdx::Erosion as usize].push(pen_item.clone());
                ElemIdx::Erosion.bit()
            } else if sid == "pen_elem" {
                for e in [ElemIdx::Fire, ElemIdx::Cold, ElemIdx::Lightning] {
                    acc.pen_elem[e as usize] += v0;
                    acc.sources.pen_by_elem[e as usize].push(pen_item.clone());
                }
                ElemIdx::Fire.bit() | ElemIdx::Cold.bit() | ElemIdx::Lightning.bit()
            } else {
                // 通用抗性穿透：作用於全部非物理元素與腐蝕
                for e in [ElemIdx::Fire, ElemIdx::Cold, ElemIdx::Lightning, ElemIdx::Erosion] {
                    acc.pen_elem[e as usize] += v0;
                    acc.sources.pen_by_elem[e as usize].push(pen_item.clone());
                }
                ElemIdx::Fire.bit() | ElemIdx::Cold.bit() | ElemIdx::Lightning.bit() | ElemIdx::Erosion.bit()
            };
            push_pen_source(acc, pen_item, pen_mask);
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
            let val = format!("{:+.0}", v0);
            push_stat_src(acc, "護甲值", source_label, &affix.raw_text, val.clone());
            push_stat_src(acc, "護甲值基礎", source_label, &affix.raw_text, val);
        }
        DamageBucket::ArmorInc => {
            acc.active_affix_count += 1;
            acc.armor_inc += v0;
            let val = format!("{:+.1}%", v0);
            push_stat_src(acc, "護甲值", source_label, &affix.raw_text, val.clone());
            push_stat_src(acc, "護甲值加成", source_label, &affix.raw_text, val);
        }
        DamageBucket::ArmorMore => {
            acc.active_affix_count += 1;
            acc.armor_more.push(v0);
            let val = format!("額外 {:+.1}%", v0);
            push_stat_src(acc, "護甲值", source_label, &affix.raw_text, val.clone());
            push_stat_src(acc, "護甲值額外加成", source_label, &affix.raw_text, val);
        }
        DamageBucket::EvasionFlat => {
            acc.active_affix_count += 1;
            acc.evasion_flat += v0;
            let val = format!("{:+.0}", v0);
            push_stat_src(acc, "閃避值", source_label, &affix.raw_text, val.clone());
            push_stat_src(acc, "閃避值基礎", source_label, &affix.raw_text, val);
        }
        DamageBucket::EvasionInc => {
            acc.active_affix_count += 1;
            acc.evasion_inc += v0;
            let val = format!("{:+.1}%", v0);
            push_stat_src(acc, "閃避值", source_label, &affix.raw_text, val.clone());
            push_stat_src(acc, "閃避值加成", source_label, &affix.raw_text, val);
        }
        DamageBucket::EvasionMore => {
            acc.active_affix_count += 1;
            acc.evasion_more.push(v0);
            let val = format!("額外 {:+.1}%", v0);
            push_stat_src(acc, "閃避值", source_label, &affix.raw_text, val.clone());
            push_stat_src(acc, "閃避值額外加成", source_label, &affix.raw_text, val);
        }
        DamageBucket::Resistance => {
            acc.active_affix_count += 1;
            let txt = affix.raw_text.as_str();
            // 相容舊版 tli_build.json 快取：誤歸入 Resistance 的「穿透」或「敵人抗性」詞綴自動導正至敵方抗性/穿透桶
            if txt.contains("穿透") {
                let is_both = txt.contains("元素")
                    && (txt.contains("腐蝕") || txt.contains("腐蚀") || txt.contains("侵蝕") || txt.contains("侵蚀"));
                if is_both {
                    for p in &mut acc.pen_elem {
                        *p += v0;
                    }
                } else if sid.ends_with("_fire") {
                    acc.pen_elem[ElemIdx::Fire as usize] += v0;
                } else if sid.ends_with("_cold") {
                    acc.pen_elem[ElemIdx::Cold as usize] += v0;
                } else if sid.ends_with("_lightning") {
                    acc.pen_elem[ElemIdx::Lightning as usize] += v0;
                } else if sid.ends_with("_erosion") {
                    acc.pen_elem[ElemIdx::Erosion as usize] += v0;
                } else if sid.ends_with("_elem") {
                    acc.pen_elem[ElemIdx::Fire as usize] += v0;
                    acc.pen_elem[ElemIdx::Cold as usize] += v0;
                    acc.pen_elem[ElemIdx::Lightning as usize] += v0;
                } else {
                    for p in &mut acc.pen_elem {
                        *p += v0;
                    }
                }
                acc.sources.penetration.push(BucketSourceItem {
                    source: source_label.to_string(),
                    detail: txt.to_string(),
                    value_text: format!("{:+.1}% 穿透", v0),
                });
                return;
            }
            if txt.contains("敵人") || txt.contains("敌人") {
                let pen_delta = -v0;
                if sid.ends_with("_fire") {
                    acc.pen_elem[ElemIdx::Fire as usize] += pen_delta;
                } else if sid.ends_with("_cold") {
                    acc.pen_elem[ElemIdx::Cold as usize] += pen_delta;
                } else if sid.ends_with("_lightning") {
                    acc.pen_elem[ElemIdx::Lightning as usize] += pen_delta;
                } else if sid.ends_with("_erosion") {
                    acc.pen_elem[ElemIdx::Erosion as usize] += pen_delta;
                } else if sid.ends_with("_elem") {
                    acc.pen_elem[ElemIdx::Fire as usize] += pen_delta;
                    acc.pen_elem[ElemIdx::Cold as usize] += pen_delta;
                    acc.pen_elem[ElemIdx::Lightning as usize] += pen_delta;
                } else {
                    for p in &mut acc.pen_elem {
                        *p += pen_delta;
                    }
                }
                acc.sources.penetration.push(BucketSourceItem {
                    source: source_label.to_string(),
                    detail: txt.to_string(),
                    value_text: format!("敵人抗性 {:+.1}% (等效穿透 {:+.1}%)", v0, pen_delta),
                });
                return;
            }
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
            let val = format!("{:+.1}%", v0);
            if sid == "block_attack" {
                acc.attack_block_pct += v0;
                push_stat_src(acc, "攻擊格擋率", source_label, &affix.raw_text, val);
            } else if sid == "block_spell" {
                acc.spell_block_pct += v0;
                push_stat_src(acc, "法術格擋率", source_label, &affix.raw_text, val);
            } else {
                acc.attack_block_pct += v0;
                acc.spell_block_pct += v0;
                push_stat_src(acc, "攻擊格擋率", source_label, &affix.raw_text, val.clone());
                push_stat_src(acc, "法術格擋率", source_label, &affix.raw_text, val);
            }
        }
        DamageBucket::DamageMitigation => {
            acc.active_affix_count += 1;
            let v = v0.abs();
            let val = format!("-{:.1}% 受傷", v);
            match sid {
                "dr_phys" => {
                    acc.phys_dr_pct += v;
                    push_stat_src(acc, "物理傷害減免", source_label, &affix.raw_text, val);
                }
                "dr_elem" => {
                    acc.elem_dr_pct += v;
                    push_stat_src(acc, "元素傷害減免", source_label, &affix.raw_text, val);
                }
                "dr_hit" => {
                    acc.hit_dr_pct += v;
                    push_stat_src(acc, "擊中傷害減免", source_label, &affix.raw_text, val);
                }
                "dr_dot" => {
                    acc.dot_dr_pct += v;
                    push_stat_src(acc, "持續傷害減免", source_label, &affix.raw_text, val);
                }
                _ => {
                    acc.global_dr_pct += v;
                    push_stat_src(acc, "全域傷害減免", source_label, &affix.raw_text, val);
                }
            }
        }
        DamageBucket::SkillAreaPct => {
            acc.active_affix_count += 1;
            acc.skill_area_pct += v0;
            push_stat_src(acc, "技能範圍加成", source_label, &affix.raw_text, format!("{:+.1}%", v0));
        }
        DamageBucket::ProjectileCount => {
            acc.active_affix_count += 1;
            let n = v0.round() as i32;
            acc.projectile_count += n;
            push_stat_src(acc, "投射物數量", source_label, &affix.raw_text, format!("{:+}", n));
        }
        DamageBucket::ProjectileSpeedPct => {
            acc.active_affix_count += 1;
            acc.proj_speed_inc_pct += v0;
            push_stat_src(
                acc,
                "投射物速度",
                source_label,
                &affix.raw_text,
                format!("{:+.1}% (Inc)", v0),
            );
        }
        DamageBucket::MoreProjectileSpeedPct => {
            acc.active_affix_count += 1;
            acc.proj_speed_more_pct.push(v0);
            push_stat_src(
                acc,
                "投射物速度",
                source_label,
                &affix.raw_text,
                format!("額外 {:+.1}% (More)", v0),
            );
        }
        DamageBucket::MoveSpeedPct => {
            acc.active_affix_count += 1;
            acc.move_speed_inc += v0;
            let val = format!("{:+.1}%", v0);
            push_stat_src(acc, "移動速度 (增加)", source_label, &affix.raw_text, val.clone());
            push_stat_src(acc, "移動速度加成", source_label, &affix.raw_text, val);
        }
        DamageBucket::MoreMoveSpeedPct => {
            acc.active_affix_count += 1;
            acc.move_speed_more.push(v0);
            let val = format!("額外 {:+.1}%", v0);
            push_stat_src(acc, "移動速度 (額外)", source_label, &affix.raw_text, val.clone());
            push_stat_src(acc, "移動速度加成", source_label, &affix.raw_text, val);
        }
        DamageBucket::ReapRecoveryPct => {
            acc.active_affix_count += 1;
            acc.reap_recovery_pct += v0;
            push_stat_src(acc, "收割回復速度", source_label, &affix.raw_text, format!("{:+.1}%", v0));
        }
        DamageBucket::AuraEffectPct => {
            acc.active_affix_count += 1;
            acc.aura_effect_pct += v0;
            push_stat_src(acc, "光環效果", source_label, &affix.raw_text, format!("{:+.1}%", v0));
        }
        DamageBucket::SealedManaCompPct => {
            acc.active_affix_count += 1;
            acc.sealed_mana_comp_pct += v0;
            push_stat_src(acc, "魔力封印補償", source_label, &affix.raw_text, format!("{:+.1}%", v0));
        }
        DamageBucket::BlockRatioPct => {
            acc.active_affix_count += 1;
            acc.block_ratio_pct += v0;
            push_stat_src(acc, "格擋比例", source_label, &affix.raw_text, format!("{:+.1}%", v0));
        }
        DamageBucket::DamageBufferPct => {
            acc.active_affix_count += 1;
            acc.damage_buffer_pct += v0;
            push_stat_src(acc, "受傷緩衝", source_label, &affix.raw_text, format!("{:+.1}%", v0));
        }
        DamageBucket::DefensePct => {
            acc.active_affix_count += 1;
            acc.defense_inc_pct += v0;
            let val = format!("{:+.1}% 防禦值", v0);
            push_stat_src(acc, "護甲值", source_label, &affix.raw_text, val.clone());
            push_stat_src(acc, "閃避值", source_label, &affix.raw_text, val.clone());
            push_stat_src(acc, "護盾", source_label, &affix.raw_text, val);
        }
        DamageBucket::NonPhysArmorEffPct => {
            acc.active_affix_count += 1;
            acc.non_phys_armor_eff_pct += v0;
            push_stat_src(acc, "護甲非物理傷害減免", source_label, &affix.raw_text, format!("{:+.1}% 有效率", v0));
        }
        DamageBucket::AilmentAvoidPct => {
            // 異常避免／免疫改由 `effects::StatusDefenseSystem` 單一權威來源結算，
            // 此處僅計入 active_affix_count，不重複累加。
            acc.active_affix_count += 1;
        }
        DamageBucket::SkillLevel => {
            let lv = v0.round() as i32;
            match sid {
                "skill_lv_all" => acc.skill_lv_all += lv,
                "skill_lv_active" => acc.skill_lv_active += lv,
                "skill_lv_passive" => acc.skill_lv_passive += lv,
                "skill_lv_core" => acc.skill_lv_core += lv,
                "skill_lv_support" => acc.skill_lv_support += lv,
                "skill_lv_spell" => acc.skill_lv_spell += lv,
                "skill_lv_attack" => acc.skill_lv_attack += lv,
                "skill_lv_proj" => acc.skill_lv_proj += lv,
                "skill_lv_phys" => acc.skill_lv_phys += lv,
                "skill_lv_erosion" => acc.skill_lv_erosion += lv,
                "skill_lv_fire" => acc.elem_skill_lv_fire += lv,
                "skill_lv_cold" => acc.elem_skill_lv_cold += lv,
                "skill_lv_lightning" => acc.elem_skill_lv_lightning += lv,
                "skill_lv_elem" => {
                    acc.elem_skill_lv_fire += lv;
                    acc.elem_skill_lv_cold += lv;
                    acc.elem_skill_lv_lightning += lv;
                }
                _ => {}
            }
            let is_elem_lv = matches!(
                sid,
                "skill_lv_fire" | "skill_lv_cold" | "skill_lv_lightning" | "skill_lv_elem"
            );
            let matches_skill_lv = match sid {
                "skill_lv_all" | "skill_lv_active" | "skill_lv_core" => true,
                "skill_lv_spell" => skill.is_spell,
                "skill_lv_attack" => !skill.is_spell,
                "skill_lv_proj" => skill.has_proj,
                "skill_lv_fire" => skill.primary_elem == ElemIdx::Fire,
                "skill_lv_cold" => skill.primary_elem == ElemIdx::Cold,
                "skill_lv_lightning" => skill.primary_elem == ElemIdx::Lightning,
                "skill_lv_phys" => skill.primary_elem == ElemIdx::Phys,
                "skill_lv_erosion" => skill.primary_elem == ElemIdx::Erosion,
                "skill_lv_elem" => matches!(skill.primary_elem, ElemIdx::Fire | ElemIdx::Cold | ElemIdx::Lightning),
                _ => false,
            };
            if matches_skill_lv {
                acc.active_affix_count += 1;
                acc.skill_level_bonus += lv;
                if is_elem_lv {
                    acc.elem_skill_lv_applied_to_main += lv;
                }
                push_stat_src(acc, "技能等級", source_label, &affix.raw_text, format!("{:+} 等", lv));
            }
        }
        DamageBucket::SkillCooldownPct => {
            acc.active_affix_count += 1;
            acc.skill_cooldown_pct += v0;
            push_stat_src(acc, "冷卻恢復速度", source_label, &affix.raw_text, format!("{:+.1}%", v0));
        }
        DamageBucket::SkillDurationPct => {
            acc.active_affix_count += 1;
            acc.skill_duration_pct += v0;
            push_stat_src(acc, "技能持續時間", source_label, &affix.raw_text, format!("{:+.1}%", v0));
        }
        DamageBucket::IncomingDamageConversion => {
            acc.active_affix_count += 1;
            let amt = v0.max(0.0);
            if let Some(rest) = sid.strip_prefix("inconv_") {
                if let Some((from_s, to_s)) = rest.split_once("_to_") {
                    let from_elems: &[ElemIdx] = match from_s {
                        "elem" => &[ElemIdx::Lightning, ElemIdx::Cold, ElemIdx::Fire],
                        _ => ElemIdx::from_tag(from_s)
                            .map(|e| match e {
                                ElemIdx::Phys => &[ElemIdx::Phys][..],
                                ElemIdx::Lightning => &[ElemIdx::Lightning][..],
                                ElemIdx::Cold => &[ElemIdx::Cold][..],
                                ElemIdx::Fire => &[ElemIdx::Fire][..],
                                ElemIdx::Erosion => &[ElemIdx::Erosion][..],
                            })
                            .unwrap_or(&[]),
                    };
                    let to_elems: &[ElemIdx] = match to_s {
                        "elem" => &[ElemIdx::Lightning, ElemIdx::Cold, ElemIdx::Fire],
                        _ => ElemIdx::from_tag(to_s)
                            .map(|e| match e {
                                ElemIdx::Phys => &[ElemIdx::Phys][..],
                                ElemIdx::Lightning => &[ElemIdx::Lightning][..],
                                ElemIdx::Cold => &[ElemIdx::Cold][..],
                                ElemIdx::Fire => &[ElemIdx::Fire][..],
                                ElemIdx::Erosion => &[ElemIdx::Erosion][..],
                            })
                            .unwrap_or(&[]),
                    };
                    let share = if to_elems.len() > 1 {
                        amt / (to_elems.len() as f64)
                    } else {
                        amt
                    };
                    for &f in from_elems {
                        for &t in to_elems {
                            if f != t {
                                acc.incoming_conv[f as usize][t as usize] += share;
                            }
                        }
                    }
                    push_stat_src(
                        acc,
                        "承受傷害轉化",
                        source_label,
                        &affix.raw_text,
                        format!("{:.1}%", amt),
                    );
                }
            }
        }
        DamageBucket::LuckyEffect => {
            acc.active_affix_count += 1;
            match sid {
                "lucky_crit" => acc.lucky_crit = true,
                "lucky_block" => acc.lucky_block = true,
                "very_lucky_damage" => acc.very_lucky_damage = true,
                "unlucky_damage" => acc.unlucky_damage = true,
                _ => acc.lucky_damage = true,
            }
        }
        DamageBucket::SpellBurstMax => {
            acc.active_affix_count += 1;
            let n = v0.round() as i32;
            acc.spell_burst_max += n;
            push_stat_src(acc, "法術迸發上限", source_label, &affix.raw_text, format!("{:+}", n));
        }
        DamageBucket::SpellBurstChargeSpeed => {
            acc.active_affix_count += 1;
            acc.spell_burst_charge_inc_pct += v0;
            let val = format!("{:+.1}%", v0);
            push_stat_src(acc, "法術迸發充能速度 (Inc)", source_label, &affix.raw_text, val);
            push_stat_src(
                acc,
                "法術迸發充能恢復速度",
                source_label,
                &affix.raw_text,
                format!("{:+.1}% (Inc)", v0),
            );
        }
        DamageBucket::MoreSpellBurstChargeSpeed => {
            acc.active_affix_count += 1;
            acc.spell_burst_charge_more_pct.push(v0);
            if (v0 + 33.0).abs() < 0.5 {
                acc.play_safe_more_charge_parsed = true;
            }
            let val = format!("額外 {:+.1}%", v0);
            push_stat_src(acc, "法術迸發充能速度 (More)", source_label, &affix.raw_text, val);
            push_stat_src(
                acc,
                "法術迸發充能恢復速度",
                source_label,
                &affix.raw_text,
                format!("額外 {:+.1}% (More)", v0),
            );
        }
        DamageBucket::EsRechargeSpeedPct => {
            acc.active_affix_count += 1;
            acc.es_recharge_speed_pct += v0;
            push_stat_src(acc, "護盾充能速度", source_label, &affix.raw_text, format!("{:+.1}%", v0));
        }
        DamageBucket::CullThresholdPct => {
            acc.active_affix_count += 1;
            acc.cull_threshold_pct = acc.cull_threshold_pct.max(v0);
            push_stat_src(acc, "生命淘汰門檻", source_label, &affix.raw_text, format!("低於 {:.1}% 淘汰", v0));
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
    collect_text_block_inner(acc, raw_text, source_label, skill, include_unverified, false);
}

fn collect_text_block_conditional_filtered(
    acc: &mut AggregatedStats,
    raw_text: &str,
    source_label: &str,
    skill: &SkillProfile,
    include_unverified: bool,
) {
    collect_text_block_inner(acc, raw_text, source_label, skill, include_unverified, true);
}

fn collect_text_block_inner(
    acc: &mut AggregatedStats,
    raw_text: &str,
    source_label: &str,
    skill: &SkillProfile,
    include_unverified: bool,
    filter_conditions: bool,
) {
    if raw_text.trim().is_empty() {
        return;
    }
    collect_status_effects(acc, raw_text, source_label);
    let affixes = parse_affix_block(raw_text, 0.95, 0.85);
    for affix in &affixes {
        let t = affix.raw_text.trim();
        if filter_conditions && crate::effects::conditions::should_expose_as_condition(t) {
            continue;
        }
        if is_scaling_affix_line(t) && !t.contains("有效元素抗性") {
            acc.scaling_lines.push((source_label.to_string(), t.to_string(), 1.0));
            continue;
        }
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

/// 收集單段或多行文字中的結構化異常／控制狀態效果（保留完整來源標籤）
fn collect_status_effects(acc: &mut AggregatedStats, raw_text: &str, source_label: &str) {
    if raw_text.trim().is_empty() {
        return;
    }
    let parsed = crate::effects::catalog::extract_status_effects(raw_text, source_label);
    if !parsed.is_empty() {
        acc.status_effects.extend(parsed);
    }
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

pub(crate) use crate::effects::parse_target_res_reduction;

/// 掃描全來源（裝備／石板／天賦／追憶／雙生天命）中所有含條件觸發的詞條，
/// 委派至 `effects::conditions::discover_all_conditions` 統一管理。
pub fn discover_conditional_debuffs(ctx: &BuildContext) -> Vec<(String, String)> {
    crate::effects::discover_all_conditions(ctx)
        .into_iter()
        .map(|d| (d.label, d.raw_text))
        .collect()
}

/// 從指定關鍵字後方擷取第一個數字（支援正負號與小數點）
fn extract_first_number_after(text: &str, kw: &str) -> Option<f64> {
    let after = text.split(kw).nth(1)?;
    let mut num = String::new();
    let mut started = false;
    for ch in after.chars() {
        if !started {
            if ch.is_ascii_digit() || ch == '-' || ch == '+' || ch == '.' {
                started = true;
                if ch != '+' {
                    num.push(ch);
                }
            }
        } else if ch.is_ascii_digit() || ch == '.' {
            num.push(ch);
        } else {
            break;
        }
    }
    num.parse::<f64>().ok()
}

/// 共用動態縮放效果套用器（支援上限/最多裁切、點傷、暴擊、攻施速、投射物速度、穿透、Inc/More 傷害）
fn apply_scaled_effect(
    agg: &mut AggregatedStats,
    src: String,
    line: &str,
    eff: &str,
    stacks: f64,
    scale_factor: f64,
    skill: &SkillProfile,
) -> bool {
    // 先處理「最多疊加 N 層」層數上限，並將該段移除避免被 value cap 誤截成數值上限（零 Regex）
    let (stack_cap_opt, eff_stripped) = crate::effects::parse_helpers::strip_stack_cap(eff);
    let stacks = if let Some(max_s) = stack_cap_opt {
        stacks.min(max_s)
    } else {
        stacks
    };

    // 若單行包含多段逗號分隔效果（例如「+5 法術爆擊值， +10% 法術爆擊值」），逐段獨立套用
    let raw_parts: Vec<&str> = eff_stripped
        .split(|c| c == '，' || c == ',' || c == '；' || c == ';')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    let mut merged_clauses: Vec<String> = Vec::new();
    for part in raw_parts {
        // 數值上限子句（例如「上限 20%」、「至多 70%」）歸併回前一個效果子句
        if (part.starts_with("上限") || part.starts_with("最多") || part.starts_with("最高") || part.starts_with("至多"))
            && !merged_clauses.is_empty()
        {
            if let Some(last) = merged_clauses.last_mut() {
                last.push('，');
                last.push_str(part);
            }
        } else {
            merged_clauses.push(part.to_string());
        }
    }
    if merged_clauses.len() > 1 {
        let mut any_ok = false;
        for clause in merged_clauses {
            if apply_scaled_effect(agg, src.clone(), line, &clause, stacks, scale_factor, skill) {
                any_ok = true;
            }
        }
        return any_ok;
    }
    let single_eff = merged_clauses
        .into_iter()
        .next()
        .unwrap_or_else(|| eff_stripped.to_string());
    let eff_norm = single_eff.replace('爆', "暴");
    let elem_mask = if eff_norm.contains("物理") {
        ElemIdx::Phys.bit()
    } else if eff_norm.contains("火焰") {
        ElemIdx::Fire.bit()
    } else if eff_norm.contains("冰冷") {
        ElemIdx::Cold.bit()
    } else if eff_norm.contains("閃電") || eff_norm.contains("闪电") {
        ElemIdx::Lightning.bit()
    } else if eff_norm.contains("腐蝕") || eff_norm.contains("腐蚀") || eff_norm.contains("侵蝕") {
        ElemIdx::Erosion.bit()
    } else if eff_norm.contains("元素") {
        ElemIdx::Fire.bit() | ElemIdx::Cold.bit() | ElemIdx::Lightning.bit()
    } else {
        0x1F
    };

    // 避免套用不符當前攻擊/法術型態的動態縮放（若同時含「攻擊和法術」如冰川魔盾，兩者皆適用）
    // 若角色具「無垢之刃」或「月華斬」，法術傷害的 Inc / More 同樣作用於攻擊傷害
    let mentions_spell = eff_norm.contains("法術") || eff_norm.contains("法术");
    let mentions_atk = eff_norm.contains("攻擊") || eff_norm.contains("攻击");
    if mentions_spell && !mentions_atk && !skill.is_spell {
        let is_spell_dmg = (eff_norm.contains("傷害") || eff_norm.contains("伤害"))
            && !eff_norm.contains("附加")
            && !eff_norm.contains("速度")
            && !eff_norm.contains("暴擊")
            && !eff_norm.contains("暴击");
        if !(skill.spell_dmg_applies_to_attack && is_spell_dmg) {
            return false;
        }
    }
    if mentions_atk && !mentions_spell && skill.is_spell {
        return false;
    }

    // 優先攔截動態附加點傷（零 Regex）
    if eff_norm.contains("附加") {
        if let Some((v_min, v_max)) = crate::effects::parse_helpers::parse_flat_damage_range(&eff_norm) {
            let add_min = v_min * scale_factor * stacks;
            let add_max = v_max * scale_factor * stacks;
            let target_elems: Vec<ElemIdx> = if elem_mask == 0x1F {
                vec![skill.primary_elem]
            } else {
                ElemIdx::ALL
                    .into_iter()
                    .filter(|e| (elem_mask & e.bit()) != 0)
                    .collect()
            };
            for e in &target_elems {
                agg.added_flat[*e as usize].0 += add_min;
                agg.added_flat[*e as usize].1 += add_max;
            }
            let avg = (add_min + add_max) * 0.5 * (target_elems.len() as f64);
            agg.sources.flat.push(BucketSourceItem {
                source: src,
                detail: format!("{}（{:.0} 層）", line, stacks),
                value_text: format!("+{:.0} - {:.0}（均傷 +{:.1}）", add_min, add_max, avg),
            });
            agg.active_affix_count += 1;
            return true;
        }
    }

    let Some((raw_per_stack, val_is_pct)) =
        crate::effects::parse_helpers::extract_effect_number_and_pct(&eff_norm)
    else {
        return false;
    };
    let per_stack = raw_per_stack * scale_factor;
    let mut total = per_stack * stacks;
    if let Some(cap_v) = crate::effects::parse_helpers::parse_value_cap(&eff_norm) {
        let cap_scaled = cap_v * scale_factor;
        if cap_scaled < 0.0 {
            if total < cap_scaled {
                total = cap_scaled;
            }
        } else if total > 0.0 {
            total = total.min(cap_scaled);
        } else if total < 0.0 {
            total = total.max(-cap_scaled);
        }
    }
    let is_more = eff_norm.contains("額外") || eff_norm.contains("额外");

    if eff_norm.contains("魔力自然恢復速度") || eff_norm.contains("魔力自然回復速度") {
        agg.mana_regen_speed_inc += total;
        push_stat_src(agg, "魔力自然恢復速度", &src, &format!("{}（{:.0} 層）", line, stacks), format!("{:+.1}%", total));
    } else if eff_norm.contains("暴擊傷害") || eff_norm.contains("暴击伤害") || eff_norm.contains("暴擊值") || eff_norm.contains("暴击值") {
        // 支援複合詞綴（如暴君的鐵腕「+5% 暴擊值和暴擊傷害」）同時套用暴擊值與暴擊傷害
        if eff_norm.contains("暴擊傷害") || eff_norm.contains("暴击伤害") {
            agg.crit_damage_pct += total;
            let item = BucketSourceItem {
                source: src.clone(),
                detail: format!("{}（{:.0} 層）", line, stacks),
                value_text: format!("{:+.1}% 暴傷", total),
            };
            agg.sources.crit_damage.push(item.clone());
            agg.sources.crit.push(item);
        }
        if eff_norm.contains("暴擊值") || eff_norm.contains("暴击值") {
            if val_is_pct {
                if is_more {
                    agg.more_crit_rating_pct.push(total);
                } else {
                    agg.crit_rating_pct += total;
                }
                let item = BucketSourceItem {
                    source: src,
                    detail: format!("{}（{:.0} 層）", line, stacks),
                    value_text: format!("{:+.1}% 暴擊值", total),
                };
                agg.sources.crit_rating_pct.push(item.clone());
                agg.sources.crit.push(item);
            } else {
                agg.flat_crit_rating += total;
                let item = BucketSourceItem {
                    source: src,
                    detail: format!("{}（{:.0} 層）", line, stacks),
                    value_text: format!("{:+.1} 基礎暴擊值", total),
                };
                agg.sources.crit_rating_flat.push(item.clone());
                agg.sources.crit.push(item);
            }
        }
    } else if eff_norm.contains("投射物速度") {
        if is_more {
            agg.proj_speed_more_pct.push(total);
        } else {
            agg.proj_speed_inc_pct += total;
        }
        push_stat_src(agg, "投射物速度", &src, &format!("{}（{:.0} 層）", line, stacks), format!("{:+.1}%", total));
    } else if eff_norm.contains("速度") && !eff_norm.contains("移動") && !eff_norm.contains("移动") {
        let has_atk = eff_norm.contains("攻擊") || eff_norm.contains("攻击") || eff_norm.contains("攻速");
        let has_cast = eff_norm.contains("施法");
        if is_more {
            agg.more_speed_pct.push(total);
            if has_cast || !has_atk {
                agg.cast_speed_more_pct.push(total);
            }
        } else {
            agg.speed_pct += total;
            if has_atk && !has_cast {
                agg.attack_speed_inc_pct += total;
            } else if has_cast && !has_atk {
                agg.cast_speed_inc_pct += total;
            } else {
                agg.attack_speed_inc_pct += total;
                agg.cast_speed_inc_pct += total;
            }
        }
    } else if eff_norm.contains("穿透") {
        if eff_norm.contains("護甲") || eff_norm.contains("护甲") {
            agg.pen_armor_pct += total;
        } else if elem_mask == (ElemIdx::Fire.bit() | ElemIdx::Cold.bit() | ElemIdx::Lightning.bit()) {
            agg.pen_elem[ElemIdx::Fire as usize] += total;
            agg.pen_elem[ElemIdx::Cold as usize] += total;
            agg.pen_elem[ElemIdx::Lightning as usize] += total;
        } else if eff_norm.contains("火焰") {
            agg.pen_elem[ElemIdx::Fire as usize] += total;
        } else if eff_norm.contains("冰冷") {
            agg.pen_elem[ElemIdx::Cold as usize] += total;
        } else if eff_norm.contains("閃電") || eff_norm.contains("闪电") {
            agg.pen_elem[ElemIdx::Lightning as usize] += total;
        } else if eff_norm.contains("腐蝕") || eff_norm.contains("腐蚀") {
            agg.pen_elem[ElemIdx::Erosion as usize] += total;
        }
    } else if eff_norm.contains("傷害") || eff_norm.contains("伤害") {
        if is_more {
            let group_key = if is_independent_more_source(&src) {
                None
            } else {
                normalize_more_affix_key(line)
            };
            agg.more_mods.push(ElemModEntry {
                elem_mask,
                value_pct: total,
                group_key,
            });
            push_more_source(
                agg,
                BucketSourceItem {
                    source: src,
                    detail: format!("{}（{:.0} 層）", line, stacks),
                    value_text: format!("×{:.3} ({:+.1}%)", 1.0 + total / 100.0, total),
                },
                elem_mask,
            );
        } else {
            agg.inc_mods.push(ElemModEntry {
                elem_mask,
                value_pct: total,
                group_key: None,
            });
            push_inc_source(
                agg,
                BucketSourceItem {
                    source: src,
                    detail: format!("{}（{:.0} 層）", line, stacks),
                    value_text: format!("{:+.1}%", total),
                },
                elem_mask,
            );
        }
    } else {
        return false;
    }
    agg.active_affix_count += 1;
    true
}

/// 依據最終角色屬性（力量/敏捷/智慧/全屬性/最高/最低屬性）套用動態縮放詞綴（由 `effects::scaling` 驅動，零 Regex）
fn apply_scaling_lines(
    agg: &mut AggregatedStats,
    final_str: f64,
    final_dex: f64,
    final_int: f64,
    skill: &SkillProfile,
) {
    let lines = std::mem::take(&mut agg.scaling_lines);
    let mut remaining: Vec<(String, String, f64)> = Vec::new();
    for (src, line, scale_factor) in lines {
        let Some(rule) = crate::effects::parse_scaling_rule(&line) else {
            remaining.push((src, line, scale_factor));
            continue;
        };
        if !rule.subject.applies_to_player() {
            continue;
        }
        let crate::effects::ScalingKind::PerAttr { source, step } = rule.kind else {
            remaining.push((src, line, scale_factor));
            continue;
        };
        let attr_val = crate::effects::resolve_attr_value(source, final_str, final_dex, final_int);
        let stacks = (attr_val / step).floor();
        if stacks <= 0.0 {
            continue;
        }
        apply_scaled_effect(
            agg,
            src,
            &rule.raw_text,
            &rule.effect_text,
            stacks,
            scale_factor,
            skill,
        );
    }
    agg.scaling_lines = remaining;
}

/// 次階段動態縮放：依據護甲值、閃避值、最大生命/護盾/魔力、封印生命/魔力（嚴格區分百分比與絕對點數）、
/// 最近消耗魔力/生命（嚴格隔離召喚物主體與時間窗）、技能等級與角色等級套用動態詞綴（零 Regex）
#[allow(clippy::too_many_arguments)]
fn apply_post_stat_scaling_lines(
    agg: &mut AggregatedStats,
    skill: &SkillProfile,
    pre_life: f64,
    pre_es: f64,
    pre_mana: f64,
    pre_armor: f64,
    pre_evasion: f64,
    sealed_life_pct: f64,
    sealed_mana_pct: f64,
    recent_4s_mana_spent: f64,
    recent_4s_life_spent: f64,
    main_skill_lv: i32,
) {
    let lines = std::mem::take(&mut agg.scaling_lines);
    for (src, line, scale_factor) in lines {
        let Some(rule) = crate::effects::parse_scaling_rule(&line) else {
            continue;
        };
        // 嚴格隔離純召喚物／智械召喚物專屬縮放（如「量子匯流」）
        if !rule.subject.applies_to_player() {
            continue;
        }
        match rule.kind {
            crate::effects::ScalingKind::PerRecentSpend {
                resource,
                unit,
                step,
                window_secs,
            } => {
                let raw_spent_4s = match resource {
                    crate::effects::SealResource::Mana => recent_4s_mana_spent,
                    crate::effects::SealResource::Life => recent_4s_life_spent,
                };
                let pool = match resource {
                    crate::effects::SealResource::Mana => pre_mana,
                    crate::effects::SealResource::Life => pre_life,
                };
                let spent_in_window = if window_secs < 4.0 {
                    raw_spent_4s * (window_secs / 4.0)
                } else {
                    raw_spent_4s
                };
                let metric = match unit {
                    crate::effects::SealUnit::Flat => spent_in_window,
                    crate::effects::SealUnit::Percent => {
                        if pool > 0.0 {
                            (spent_in_window / pool) * 100.0
                        } else {
                            0.0
                        }
                    }
                };
                let stacks = (metric / step).floor();
                let (stack_cap, eff_stripped) =
                    crate::effects::parse_helpers::strip_stack_cap(&rule.effect_text);
                let value_cap = crate::effects::parse_helpers::parse_value_cap(&eff_stripped);
                let eff_stacks = if let Some(max_s) = stack_cap {
                    stacks.min(max_s)
                } else {
                    stacks
                };
                let pre_flat_sum: f64 = agg
                    .added_flat
                    .iter()
                    .map(|&(mn, mx)| (mn + mx) * 0.5)
                    .sum();
                let pre_inc_len = agg.inc_mods.len();
                let pre_more_len = agg.more_mods.len();
                let pre_crit_dmg = agg.crit_damage_pct;
                let pre_crit_rate = agg.crit_rating_pct;
                let pre_speed = agg.speed_pct;
                let pre_pen_sum: f64 = agg.pen_armor_pct + agg.pen_elem.iter().sum::<f64>();

                if stacks > 0.0 {
                    apply_scaled_effect(
                        agg,
                        src.clone(),
                        &rule.raw_text,
                        &rule.effect_text,
                        stacks,
                        scale_factor,
                        skill,
                    );
                } else {
                    let res_lbl = match resource {
                        crate::effects::SealResource::Mana => "魔力",
                        crate::effects::SealResource::Life => "生命",
                    };
                    let unit_lbl = if unit == crate::effects::SealUnit::Percent {
                        "%"
                    } else {
                        ""
                    };
                    let item = BucketSourceItem {
                        source: src.clone(),
                        detail: format!(
                            "{}（近 {:.0} 秒耗{} {:.1}{} / {:.1}{} → 0 層，未達門檻）",
                            rule.raw_text, window_secs, res_lbl, metric, unit_lbl, step, unit_lbl
                        ),
                        value_text: "0 層 (未達門檻)".to_string(),
                    };
                    if rule.effect_text.contains("附加")
                        && (rule.effect_text.contains("傷害") || rule.effect_text.contains("伤害"))
                    {
                        agg.sources.flat.push(item);
                    } else if rule.effect_text.contains("暴擊") || rule.effect_text.contains("暴击") {
                        agg.sources.crit.push(item);
                    } else if rule.effect_text.contains("額外") || rule.effect_text.contains("额外") {
                        agg.sources.more.push(item);
                    } else if rule.effect_text.contains("傷害") || rule.effect_text.contains("伤害") {
                        agg.sources.inc.push(item);
                    }
                }

                let post_flat_sum: f64 = agg
                    .added_flat
                    .iter()
                    .map(|&(mn, mx)| (mn + mx) * 0.5)
                    .sum();
                let delta_flat_avg = (post_flat_sum - pre_flat_sum).max(0.0);
                let delta_inc_pct: f64 = agg.inc_mods[pre_inc_len..]
                    .iter()
                    .map(|m| m.value_pct)
                    .sum();
                let more_prod: f64 = agg.more_mods[pre_more_len..]
                    .iter()
                    .fold(1.0_f64, |acc, m| acc * (1.0 + m.value_pct / 100.0).max(0.0));
                let delta_more_pct = (more_prod - 1.0) * 100.0;
                let delta_crit_dmg_pct = agg.crit_damage_pct - pre_crit_dmg;
                let delta_crit_rating_pct = agg.crit_rating_pct - pre_crit_rate;
                let delta_speed_pct = agg.speed_pct - pre_speed;
                let post_pen_sum: f64 = agg.pen_armor_pct + agg.pen_elem.iter().sum::<f64>();
                let delta_pen_pct = post_pen_sum - pre_pen_sum;

                let mut summary_parts: Vec<String> = Vec::new();
                if delta_flat_avg.abs() > 0.05 {
                    summary_parts.push(format!("附加均傷 +{:.1}", delta_flat_avg));
                }
                if delta_more_pct.abs() > 0.05 {
                    summary_parts.push(format!("額外 {:+.1}%", delta_more_pct));
                }
                if delta_inc_pct.abs() > 0.05 {
                    summary_parts.push(format!("傷害 {:+.1}%", delta_inc_pct));
                }
                if delta_crit_rating_pct.abs() > 0.05 {
                    summary_parts.push(format!("暴擊值 {:+.1}%", delta_crit_rating_pct));
                }
                if delta_crit_dmg_pct.abs() > 0.05 {
                    summary_parts.push(format!("暴傷 {:+.1}%", delta_crit_dmg_pct));
                }
                if delta_speed_pct.abs() > 0.05 {
                    summary_parts.push(format!("速度 {:+.1}%", delta_speed_pct));
                }
                if delta_pen_pct.abs() > 0.05 {
                    summary_parts.push(format!("穿透 {:+.1}%", delta_pen_pct));
                }
                let steady_value_summary = if summary_parts.is_empty() {
                    if stacks <= 0.0 {
                        "0 層（未達門檻）".to_string()
                    } else {
                        format!("{:.0} 層（非當前技能型態或已截斷）", eff_stacks)
                    }
                } else {
                    summary_parts.join(" · ")
                };
                let has_value_cap_hit = if let Some(vcap) = value_cap {
                    let cap_scaled = vcap.abs() * scale_factor;
                    delta_inc_pct.abs() >= cap_scaled - 0.05
                        || delta_more_pct.abs() >= cap_scaled - 0.05
                        || delta_crit_dmg_pct.abs() >= cap_scaled - 0.05
                        || delta_crit_rating_pct.abs() >= cap_scaled - 0.05
                        || delta_speed_pct.abs() >= cap_scaled - 0.05
                } else {
                    false
                };
                agg.dynamic_stacks.push(DynamicStackSnapshot {
                    source: src,
                    rule_text: rule.raw_text,
                    effect_text: rule.effect_text,
                    resource: match resource {
                        crate::effects::SealResource::Mana => "mana".to_string(),
                        crate::effects::SealResource::Life => "life".to_string(),
                    },
                    window_secs,
                    unit_is_pct: unit == crate::effects::SealUnit::Percent,
                    step,
                    steady_metric: metric,
                    steady_spent_abs: spent_in_window,
                    pool_max: pool,
                    steady_stacks: eff_stacks,
                    raw_steady_stacks: stacks,
                    stack_cap,
                    value_cap,
                    delta_flat_avg,
                    delta_inc_pct,
                    delta_more_pct,
                    delta_crit_rating_pct,
                    delta_crit_dmg_pct,
                    delta_speed_pct,
                    delta_pen_pct,
                    steady_value_summary,
                    has_value_cap_hit,
                });
            }
            crate::effects::ScalingKind::PerStat { resource, step } => {
                let stat_val = match resource {
                    crate::effects::StatResource::Armor => pre_armor,
                    crate::effects::StatResource::Evasion => pre_evasion,
                    crate::effects::StatResource::MaxEs => pre_es,
                    crate::effects::StatResource::MaxMana => pre_mana,
                    crate::effects::StatResource::MaxLife => pre_life,
                };
                let stacks = (stat_val / step).floor();
                if stacks > 0.0 {
                    apply_scaled_effect(
                        agg,
                        src,
                        &rule.raw_text,
                        &rule.effect_text,
                        stacks,
                        scale_factor,
                        skill,
                    );
                }
            }
            crate::effects::ScalingKind::PerSeal {
                resource,
                unit,
                step,
            } => {
                if rule.requires_full_mana && sealed_mana_pct > 0.05 {
                    continue;
                }
                // 修復舊 Bug：「每封印 100 魔力」採絕對魔力點數，「每封印 1% 生命」採百分比
                let sealed_val = match (resource, unit) {
                    (crate::effects::SealResource::Life, crate::effects::SealUnit::Percent) => {
                        sealed_life_pct
                    }
                    (crate::effects::SealResource::Mana, crate::effects::SealUnit::Percent) => {
                        sealed_mana_pct
                    }
                    (crate::effects::SealResource::Life, crate::effects::SealUnit::Flat) => {
                        pre_life * (sealed_life_pct / 100.0)
                    }
                    (crate::effects::SealResource::Mana, crate::effects::SealUnit::Flat) => {
                        pre_mana * (sealed_mana_pct / 100.0)
                    }
                };
                let stacks = (sealed_val / step).floor();
                if stacks > 0.0 {
                    apply_scaled_effect(
                        agg,
                        src,
                        &rule.raw_text,
                        &rule.effect_text,
                        stacks,
                        scale_factor,
                        skill,
                    );
                }
            }
            crate::effects::ScalingKind::PerSkillLv { scope, step } => {
                let lv_val = match scope {
                    crate::effects::SkillLvScope::Spell => {
                        (agg.skill_lv_spell + agg.skill_lv_all).max(0) as f64
                    }
                    crate::effects::SkillLvScope::Attack => {
                        (agg.skill_lv_attack + agg.skill_lv_all).max(0) as f64
                    }
                    crate::effects::SkillLvScope::Active => {
                        (agg.skill_lv_active + agg.skill_lv_all).max(0) as f64
                    }
                    crate::effects::SkillLvScope::Passive => {
                        (agg.skill_lv_passive + agg.skill_lv_all).max(0) as f64
                    }
                    crate::effects::SkillLvScope::Core => {
                        (agg.skill_lv_core + agg.skill_lv_all).max(0) as f64
                    }
                    crate::effects::SkillLvScope::Phys => {
                        (agg.skill_lv_phys + agg.skill_lv_all).max(0) as f64
                    }
                    crate::effects::SkillLvScope::Erosion => {
                        (agg.skill_lv_erosion + agg.skill_lv_all).max(0) as f64
                    }
                    _ => main_skill_lv.max(0) as f64,
                };
                let stacks = (lv_val / step).floor();
                if stacks > 0.0 {
                    apply_scaled_effect(
                        agg,
                        src,
                        &rule.raw_text,
                        &rule.effect_text,
                        stacks,
                        scale_factor,
                        skill,
                    );
                }
            }
            crate::effects::ScalingKind::PerCharLv { step } => {
                let stacks = (95.0 / step).floor();
                if stacks > 0.0 {
                    apply_scaled_effect(
                        agg,
                        src,
                        &rule.raw_text,
                        &rule.effect_text,
                        stacks,
                        scale_factor,
                        skill,
                    );
                }
            }
            crate::effects::ScalingKind::PerAttr { .. } => {}
        }
    }
}

fn product_more(list: &[f64]) -> f64 {
    list.iter()
        .fold(1.0, |acc, m| acc * (1.0 + m / 100.0).max(0.0))
}

/// 追蹤每個傷害切片：`(最終元素, 歷史來源+目標元素遮罩, 最小點傷, 最大點傷)`。
/// 被轉化的傷害同時享受來源與目標元素的 Inc/More 加成（且同條詞綴只加一次）。
fn build_damage_slices(
    raw_min: &[f64; 5],
    raw_max: &[f64; 5],
    conversions: &[[f64; 5]; 5],
    gain_as_extra: &[[f64; 5]; 5],
) -> Vec<(ElemIdx, u8, f64, f64)> {
    let mut sl: Vec<(ElemIdx, u8, f64, f64)> = Vec::new();
    for e in ElemIdx::ALL {
        let mn = raw_min[e as usize];
        let mx = raw_max[e as usize];
        if mn > 0.0 || mx > 0.0 {
            sl.push((e, e.bit(), mn, mx));
        }
    }
    // 按編年史優先級 0(Phys) -> 1(Lightning) -> 2(Cold) -> 3(Fire) -> 4(Erosion) 依序轉化與額外獲得
    for from_i in 0..5 {
        let mut next_slices: Vec<(ElemIdx, u8, f64, f64)> = Vec::new();
        let conv_sum: f64 = (from_i + 1..5).map(|to_i| conversions[from_i][to_i]).sum();
        let conv_scale = if conv_sum > 100.0 {
            100.0 / conv_sum
        } else {
            1.0
        };

        for (cur_elem, mask, mn, mx) in sl {
            if cur_elem as usize != from_i {
                next_slices.push((cur_elem, mask, mn, mx));
                continue;
            }
            for to_i in 0..5 {
                let g_pct = gain_as_extra[from_i][to_i];
                if g_pct > 0.0 {
                    let to_e = ElemIdx::ALL[to_i];
                    let r = g_pct / 100.0;
                    next_slices.push((to_e, mask | to_e.bit(), mn * r, mx * r));
                }
            }
            let mut converted_ratio = 0.0;
            for to_i in (from_i + 1)..5 {
                let c_pct = conversions[from_i][to_i] * conv_scale;
                if c_pct > 0.0 {
                    let ratio = c_pct / 100.0;
                    let to_e = ElemIdx::ALL[to_i];
                    next_slices.push((to_e, mask | to_e.bit(), mn * ratio, mx * ratio));
                    converted_ratio += ratio;
                }
            }
            let remain = (1.0 - converted_ratio).max(0.0);
            if remain > 1e-6 {
                next_slices.push((cur_elem, mask, mn * remain, mx * remain));
            }
        }
        sl = next_slices;
    }
    sl
}

struct BuildInputs {
    skill: SkillProfile,
    agg: AggregatedStats,
    offhand_locked: bool,
    board_eval: crate::slates::SlateBoardEval,
    pact_eval: crate::pacts::PactBoardEval,
    talent_eval: crate::talents::TalentBoardEval,
    granted_supports: Vec<GrantedSupportInfo>,
    all_active_texts: Vec<String>,
    blessing_sys: crate::effects::BlessingSystem,
    fervor_sys: crate::effects::FervorSystem,
    linkage_eval: crate::effects::LinkageEvaluation,
    ranger_dirge_aggression_active: bool,
    trait_levels: [u8; 4],
    final_elixir_inc_pct: f64,
    final_elixir_more_mult: f64,
    has_pharmacology: bool,
    final_elixir_mult: f64,
    elixir_bottle_moon_active: bool,
    total_sealed_mana_pct: f64,
    total_sealed_life_pct: f64,
    aura_statuses: Vec<PassiveAuraStatus>,
}

struct PhaseAOutput {
    final_str: f64,
    final_dex: f64,
    final_int: f64,
    main_attr_label: String,
    main_attr_more_pct: f64,
}

struct PhaseBOutput {
    three_saints_blocked_elem_levels: i32,
    main_skill_base_level: u32,
    main_skill_effective_level: u32,
    over20_tier1: u32,
    over20_tier2: u32,
    skill_over20_more_factor: f64,
    effective_added_dmg_eff: f64,
    skill_flat_avg: f64,
    raw_elem_min: [f64; 5],
    raw_elem_max: [f64; 5],
    total_added_flat_avg: f64,
    has_towering_presence: bool,
    w_cross: crate::effects::WeaponCrossSlotBonuses,
    main_is_two_handed: bool,
    has_conspire: bool,
    together_final_pct: f64,
    slices: Vec<(ElemIdx, u8, f64, f64)>,
    base_flat_avg: f64,
}

struct PhaseC1Output {
    global_more_factor: f64,
    focus_blessing_max: i32,
    agility_blessing_max: i32,
    tenacity_blessing_max: i32,
    focus_blessing_stacks: i32,
    agility_blessing_stacks: i32,
    tenacity_blessing_stacks: i32,
    tenacity_dr_factor: f64,
    fervor_rating: f64,
    fervor_effect_pct: f64,
    dot_curse_taken_pct: f64,
    buffs_sys: crate::effects::AggressionQuicknessSystem,
    curse_sys: crate::effects::CurseSystem,
    auto_curse_notes: Vec<String>,
    base_taken_pct: f64,
    fire_cap: f64,
    cold_cap: f64,
    light_cap: f64,
    ero_cap: f64,
    fire_res_uncapped: f64,
    cold_res_uncapped: f64,
    light_res_uncapped: f64,
    ero_res_uncapped: f64,
    fire_res: f64,
    cold_res: f64,
    light_res: f64,
    ero_res: f64,
    frostbite_active: bool,
    frostbite_rating: f64,
    frostbite_hard_cap: f64,
    frostbite_effect_pct: f64,
    frostbite_cold_taken_pct: f64,
    freeze_active: bool,
    skill_base_crit_rating: f64,
    crit_base_src: String,
    crit_base_detail: String,
    cannot_frostbite: bool,
    frostbite_max_bonus: f64,
    base_speed_used: f64,
    main_hand_single_base_speed: f64,
    off_hand_single_base_speed: Option<f64>,
    is_dual_wield: bool,
    off_hand_is_shield: bool,
    effective_speed: f64,
}

struct PhaseC2Output {
    has_play_safe: bool,
    has_insatiable_greed: bool,
    spell_burst_max: i32,
    sb_charge_inc_pct: f64,
    sb_charge_more_pct: f64,
    sb_charge_speed_pct: f64,
    sb_charge_time_sec: f64,
    sb_casts_per_sec: f64,
    auto_spell_burst_active: bool,
}

struct PhaseC34Output {
    total_speed_inc_pct: f64,
    speed_more_factor: f64,
    effective_speed: f64,
    base_crit_rating: f64,
    total_crit_rating_pct: f64,
    crit_rating_more_factor: f64,
    final_crit_rating: f64,
    effective_crit_chance: f64,
    effective_crit_chance_pct: f64,
    total_crit_dmg_pct: f64,
    crit_factor: f64,
    double_damage_chance_uncapped_pct: f64,
    double_damage_chance_pct: f64,
    double_damage_factor: f64,
    affliction_max_pct: f64,
}

struct PhaseDOutput {
    eff_inc_pct: f64,
    eff_inc_factor: f64,
    eff_more_factor: f64,
    eff_taken_pct: f64,
    eff_taken_factor: f64,
    eff_res_factor: f64,
    eff_pen_pct: f64,
    eff_enemy_res_pct: f64,
    eff_lucky_damage: bool,
    eff_very_lucky_damage: bool,
    hit_min_ratio: f64,
    hit_max_ratio: f64,
    lucky_damage_mult: f64,
    avg_hit: f64,
    hit_count_per_cast: u32,
    dps_effective_speed: f64,
    estimated_dps: f64,
    estimated_dot_dps: f64,
    estimated_minion_dps: f64,
    dot_subengine: Option<DotSubEngineSummary>,
    minion_subengine: Option<MinionSubEngineSummary>,
}

fn collect_build_inputs(ctx: &BuildContext, include_unverified: bool) -> BuildInputs {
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
        // 防呆計算層執法：傳奇裝備侵蝕上限 + 強制以 structured_affixes 同步 affixes 防 JSON 竄改
        let mut sanitized_item_owned: Option<EquipmentItem> = None;
        if !item.structured_affixes.is_empty() {
            let mut tmp = item.clone();
            let mut item_warns = Vec::new();
            if tmp.kind == GearKind::Legendary {
                item_warns.extend(tmp.sanitize_legendary_corruption(*slot));
            }
            item_warns.extend(tmp.sync_affixes_from_structured(*slot));
            if !item_warns.is_empty() {
                agg.unverified_notes.extend(item_warns);
                sanitized_item_owned = Some(tmp);
            }
        }
        let eff_item: &EquipmentItem = sanitized_item_owned.as_ref().unwrap_or(item);
        let src_tag = if eff_item.kind == GearKind::Vorax {
            format!("{}·渴血", slot.label_zh())
        } else {
            slot.label_zh().to_string()
        };
        // 相容舊版存檔：若武器 structured_affixes 含有「該裝備…」本地詞條，紀錄舊版 calc_text() 去前綴後的文字次數，避免重複當全域詞綴計算
        let mut local_legacy_counts: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
        if slot.is_weapon() && !eff_item.structured_affixes.is_empty() {
            for raw_line in weapon_raw_affix_lines(eff_item) {
                if is_local_weapon_affix_line(&raw_line) {
                    let stripped = legacy_calc_stripped_weapon_line(&raw_line);
                    *local_legacy_counts.entry(stripped).or_insert(0) += 1;
                }
            }
        }
        // 非武器裝備與副手盾牌底材＋「該裝備護甲值/閃避值/護盾」逐件本地結算（先計算 (底材+本地平值) × (1+本地%)，不可把 %該裝備防禦 當成全域 Inc）
        let is_armor_or_shield = !slot.is_weapon() || (*slot == GearSlot::WeaponOff && eff_item.is_shield());
        if is_armor_or_shield {
            let mut local_armor_flat = 0.0_f64;
            let mut local_armor_pct = 0.0_f64;
            let mut local_evasion_flat = 0.0_f64;
            let mut local_evasion_pct = 0.0_f64;
            let mut local_es_flat = 0.0_f64;
            let mut local_es_pct = 0.0_f64;
            let mut non_local_base_lines: Vec<String> = Vec::new();

            if !eff_item.base_stats.trim().is_empty() {
                for raw_line in eff_item.base_stats.replace('、', "\n").lines() {
                    let t = raw_line.trim();
                    if t.is_empty() || t.starts_with("0 ") {
                        continue;
                    }
                    if crate::ocr::is_local_armor_affix_line(t) || t.contains("護甲值") || t.contains("閃避值") || t.contains("護盾") {
                        let parsed_base = parse_affix_block(t, 0.96, 0.85);
                        let mut consumed = false;
                        for p in &parsed_base {
                            if let Some(&v) = p.values.first() {
                                match p.bucket {
                                    DamageBucket::ArmorFlat => { local_armor_flat += v; consumed = true; }
                                    DamageBucket::ArmorInc => { local_armor_pct += v; consumed = true; }
                                    DamageBucket::EvasionFlat => { local_evasion_flat += v; consumed = true; }
                                    DamageBucket::EvasionInc => { local_evasion_pct += v; consumed = true; }
                                    DamageBucket::EnergyShieldFlat => { local_es_flat += v; consumed = true; }
                                    DamageBucket::EnergyShieldInc => { local_es_pct += v; consumed = true; }
                                    _ => {}
                                }
                            }
                        }
                        if consumed {
                            continue;
                        }
                    }
                    non_local_base_lines.push(t.to_string());
                }
            }
            if !non_local_base_lines.is_empty() {
                collect_text_block(
                    &mut agg,
                    &non_local_base_lines.join("\n"),
                    &format!("{}(底材)", src_tag),
                    &skill,
                    include_unverified,
                );
            }
            for affix in &eff_item.affixes {
                if crate::ocr::is_local_armor_affix_line(&affix.raw_text) {
                    if let Some(&v) = affix.values.first() {
                        match affix.bucket {
                            DamageBucket::ArmorFlat => local_armor_flat += v,
                            DamageBucket::ArmorInc => local_armor_pct += v,
                            DamageBucket::EvasionFlat => local_evasion_flat += v,
                            DamageBucket::EvasionInc => local_evasion_pct += v,
                            DamageBucket::EnergyShieldFlat => local_es_flat += v,
                            DamageBucket::EnergyShieldInc => local_es_pct += v,
                            _ => {}
                        }
                    }
                }
            }
            if local_armor_flat > 0.0 || local_armor_pct.abs() > 1e-4 {
                let eff_armor = (local_armor_flat * (1.0 + local_armor_pct / 100.0)).max(0.0);
                if eff_armor > 0.0 {
                    agg.armor_flat += eff_armor;
                    let det = format!("底材/平值 {:.0} × (1{:+.1}% 本地)", local_armor_flat, local_armor_pct);
                    let val = format!("+{:.0}", eff_armor);
                    push_stat_src(&mut agg, "護甲值", &format!("{}(本地結算)", src_tag), &det, val.clone());
                    push_stat_src(&mut agg, "護甲值基礎", &format!("{}(本地結算)", src_tag), &det, val);
                    agg.active_affix_count += 1;
                }
            }
            if local_evasion_flat > 0.0 || local_evasion_pct.abs() > 1e-4 {
                let eff_eva = (local_evasion_flat * (1.0 + local_evasion_pct / 100.0)).max(0.0);
                if eff_eva > 0.0 {
                    agg.evasion_flat += eff_eva;
                    let det = format!("底材/平值 {:.0} × (1{:+.1}% 本地)", local_evasion_flat, local_evasion_pct);
                    let val = format!("+{:.0}", eff_eva);
                    push_stat_src(&mut agg, "閃避值", &format!("{}(本地結算)", src_tag), &det, val.clone());
                    push_stat_src(&mut agg, "閃避值基礎", &format!("{}(本地結算)", src_tag), &det, val);
                    agg.active_affix_count += 1;
                }
            }
            if local_es_flat > 0.0 || local_es_pct.abs() > 1e-4 {
                let eff_es = (local_es_flat * (1.0 + local_es_pct / 100.0)).max(0.0);
                if eff_es > 0.0 {
                    agg.es_flat += eff_es;
                    let det = format!("底材/平值 {:.0} × (1{:+.1}% 本地)", local_es_flat, local_es_pct);
                    push_stat_src(&mut agg, "護盾", &format!("{}(本地結算)", src_tag), &det, format!("+{:.0}", eff_es));
                    agg.active_affix_count += 1;
                }
            }
        }
        for affix in &eff_item.affixes {
            let t = affix.raw_text.as_str();
            if is_armor_or_shield && crate::ocr::is_local_armor_affix_line(t) {
                continue;
            }
            if slot.is_weapon() && !eff_item.is_shield() {
                if is_local_weapon_affix_line(t) {
                    continue;
                }
                if !local_legacy_counts.is_empty() {
                    let norm = t.trim().replace("爆擊", "暴擊").replace("爆击", "暴击");
                    if let Some(cnt) = local_legacy_counts.get_mut(&norm) {
                        if *cnt > 0 {
                            *cnt -= 1;
                            continue;
                        }
                    }
                }
            }
            // 在條件篩選與 continue 之前先收集結構化異常／控制狀態效果，
            // 確保如「靈動祝福達到上限時，免疫麻痺」「擁有護盾時，免疫冰封」能進入 Condition 評估
            collect_status_effects(&mut agg, t, &src_tag);
            // 主手/副手武器傷害倍率、合謀、合力與賦予核心輔助技能由專用區塊結算，避免掉入 Unclassified 誤報未驗證
            if t.contains("主手武器傷害")
                || t.contains("主手武器伤害")
                || t.contains("副手武器基礎傷害")
                || t.contains("副手武器基础伤害")
                || t.contains("副手武器傷害")
                || t.contains("副手武器伤害")
                || t.contains("主手武器暴擊值")
                || t.contains("主手武器暴击值")
                || t.contains("合謀")
                || t.contains("合谋")
                || t.contains("核心技能被")
            {
                continue;
            }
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
            // 悼神（悼言核心機制）已統一移至步驟 6a 跨來源去重處理
            // 固定數值覆寫與特殊限制詞條
            if t.contains("主屬性基礎不再額外增加傷害") || t.contains("主属性基础不再额外增加伤害") {
                agg.no_main_attr_more = true;
            }
            if t.contains("暴擊無法造成額外傷害") || t.contains("暴击无法造成额外伤害") {
                agg.crit_no_extra_dmg = true;
            }
            if t.contains("無法格擋攻擊") || t.contains("无法格挡攻击") {
                agg.cannot_block_attack = true;
            }
            if t.contains("火焰抗性固定為") {
                if let Some(v) = extract_first_number_after(t, "火焰抗性固定為") {
                    agg.fixed_fire_res = Some(v);
                }
            }
            if t.contains("武器暴擊值固定為") {
                if let Some(v) = extract_first_number_after(t, "武器暴擊值固定為") {
                    agg.fixed_weapon_crit = Some(v);
                }
            }
            if t.contains("武器攻擊速度固定為") {
                if let Some(v) = extract_first_number_after(t, "武器攻擊速度固定為") {
                    agg.fixed_weapon_speed = Some(v);
                }
            }
            if t.contains("移動速度固定為基礎值的") {
                if let Some(v) = extract_first_number_after(t, "移動速度固定為基礎值的") {
                    agg.fixed_move_speed_pct = Some(v);
                }
            }
            // 條件觸發詞條：不在常駐階段直接套用，統一由右側「條件」面板提供勾選生效
            if is_conditional_affix_line(t) {
                continue;
            }
            // 動態縮放詞條（「每 10 點力量...」等）：延後至角色最終屬性算出後依實際數值套用
            if is_scaling_affix_line(t) && !t.contains("有效元素抗性") {
                agg.scaling_lines.push((src_tag.clone(), t.to_string(), 1.0));
                continue;
            }
            collect_affix(&mut agg, affix, &src_tag, &skill, include_unverified);
        }
    }

    // 2. Divinity Slates / Talent nodes (legacy list + 91TOB 6×6 SlateBoard)
    for slate in &ctx.slates {
        if !slate.enabled {
            continue;
        }
        let s_src = format!("石板:{}", slate.name);
        for affix in &slate.affixes {
            collect_status_effects(&mut agg, &affix.raw_text, &s_src);
            if crate::effects::conditions::should_expose_as_condition(&affix.raw_text) {
                continue;
            }
            collect_affix(
                &mut agg,
                affix,
                &s_src,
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
    // 將石板上的動態縮放詞綴與資源續航詞綴（如 -4 技能消耗、[秘法]、回藍/回血，這些詞條常不在 calc_mod 中）完整送入計算
    for entry in &board_eval.active_entries {
        let slate_src = format!("神格石板:{}", entry.source_label);
        let disp_clean = entry.display_text.split(" [").next().unwrap_or(&entry.display_text);
        let scaled_effects = crate::effects::catalog::extract_status_effects_scaled(
            disp_clean,
            &slate_src,
            entry.scale_factor,
        );
        if !scaled_effects.is_empty() {
            agg.status_effects.extend(scaled_effects);
        }
        for raw_line in disp_clean.lines() {
            if !crate::effects::conditions::should_expose_as_condition(raw_line) {
                collect_sustain_affix_line(&mut agg, raw_line, &slate_src, skill.is_spell);
            }
        }
        let base_txt = if !entry.calc_mod.trim().is_empty() {
            entry.calc_mod.as_str()
        } else {
            disp_clean
        };
        for raw_line in base_txt.lines() {
            let trimmed = raw_line.trim();
            if trimmed.is_empty()
                || !is_scaling_affix_line(trimmed)
                || crate::effects::conditions::should_expose_as_condition(trimmed)
            {
                continue;
            }
            // 排除由專用區塊處理的元詞條（審判/侵染/放逐動態條目、祝福上限、抗性穿透等）
            if trimmed.contains("有效元素抗性")
                || trimmed.contains("審判效果啟動")
                || trimmed.contains("侵染效果啟動")
                || trimmed.contains("放逐效果啟動")
                || trimmed.contains("祝福")
                || trimmed.contains("法術迸發上限")
            {
                continue;
            }
            agg.scaling_lines.push((
                slate_src.clone(),
                trimmed.to_string(),
                entry.scale_factor,
            ));
        }
    }

    // 3. Hero Trait (Lv.1 core + unlocked Lv.45/60/75 trait nodes) & Prerequisite-Gated Memories
    let trait_levels = compute_hero_trait_levels(ctx);
    let moon_active = ctx
        .hero
        .lv1_extra_slot_grant()
        .is_some_and(|g| g.is_artificial_moon);
    collect_text_block(
        &mut agg,
        &ctx.hero.trait_raw_text,
        "英雄特性自訂",
        &skill,
        include_unverified,
    );
    let trait_spec = find_hero_trait_spec(&ctx.hero.hero_name, &ctx.hero.trait_name);
    if let Some(spec) = trait_spec {
        let lv1_lv = trait_levels[0];
        let lv1_mod = spec.lv1.calc_mod_at(lv1_lv);
        if !lv1_mod.is_empty() {
            collect_text_block(
                &mut agg,
                lv1_mod,
                &format!("英雄特性:Lv.1 {} (Lv.{})", spec.lv1.name, lv1_lv),
                &skill,
                include_unverified,
            );
        }
        if moon_active && !spec.lv1.moon_calc_mod.is_empty() {
            collect_text_block(
                &mut agg,
                spec.lv1.moon_calc_mod,
                &format!("英雄特性:Lv.1 {} [人造月亮]", spec.lv1.name),
                &skill,
                include_unverified,
            );
        }
    }
    // 藥香師 賽琪（甘草前調）藥香瓶與主動靈藥技能已移至步驟 6a（於全詞條收集完成後統一套用最終靈藥效果倍率）
    let tier_labels = ["Lv.45", "Lv.60", "Lv.75"];
    let mut revival_memory_used = false;
    for (idx, mem) in ctx.hero.memories.iter().enumerate() {
        if !ctx.hero.is_trait_tier_unlocked(idx) {
            continue;
        }
        let has_raw_revival = mem.raw_text.lines().any(crate::models::is_revival_affix_line);
        let has_revival = mem.revival_idx > 0 || has_raw_revival;
        let effective_raw = if has_revival && revival_memory_used {
            agg.unverified_notes.push(format!(
                "[追憶 · {}] 角色最多僅能安裝 1 顆復甦追憶，此槽位復甦詞綴未計入",
                tier_labels.get(idx).copied().unwrap_or("追憶")
            ));
            crate::models::strip_revival_from_memory_raw(&mem.raw_text, mem.revival_idx)
        } else {
            if has_revival {
                revival_memory_used = true;
            }
            mem.raw_text.clone()
        };
        collect_text_block_conditional_filtered(&mut agg, &effective_raw, &mem.slot_label, &skill, include_unverified);
        if let Some(spec) = trait_spec {
            let nodes = spec.tier_nodes(idx);
            if !nodes.is_empty() {
                let picked = ctx.hero.selected_trait_nodes[idx]
                    .unwrap_or(0)
                    .min(nodes.len() - 1);
                let node = &nodes[picked];
                let tier_lv = trait_levels[idx + 1];
                if node.name == "顧此失彼" && tier_lv > 0 {
                    let is_burst = ctx.main_skill.name.contains("爆裂") || skill.tags_display.contains("爆裂");
                    let burst_more = [66, 77, 88, 99, 110][(tier_lv.clamp(1, 5) - 1) as usize];
                    let mod_str = if is_burst {
                        format!("額外 +{}% 傷害", burst_more)
                    } else {
                        "額外 -80% 傷害".to_string()
                    };
                    collect_text_block(
                        &mut agg,
                        &mod_str,
                        &format!("英雄特性:{} {} (Lv.{})", tier_labels[idx], node.name, tier_lv),
                        &skill,
                        include_unverified,
                    );
                } else {
                    let mod_str = node.calc_mod_at(tier_lv);
                    if !mod_str.is_empty() {
                        collect_text_block(
                            &mut agg,
                            mod_str,
                            &format!("英雄特性:{} {} (Lv.{})", tier_labels[idx], node.name, tier_lv),
                            &skill,
                            include_unverified,
                        );
                    }
                }
            }
        }
    }
    // Lv.1 額外追憶槽位（由復甦詞綴「基礎特性新增槽位」或「人造月亮」解鎖；此槽位不可再帶復甦詞）
    if let Some(grant) = ctx.hero.lv1_extra_slot_grant() {
        if let Some(extra) = &ctx.hero.lv1_extra_memory {
            if extra.enabled && !extra.raw_text.trim().is_empty() {
                let clean_extra = crate::models::strip_revival_from_memory_raw(&extra.raw_text, extra.revival_idx);
                collect_text_block_conditional_filtered(
                    &mut agg,
                    &clean_extra,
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
            collect_text_block_conditional_filtered(
                &mut agg,
                &pact.raw_text,
                &pact.name,
                &skill,
                include_unverified,
            );
        }
    }
    let pact_eval = evaluate_pact_board(&ctx.pact_board);
    for eff in &pact_eval.effects {
        if eff.active {
            collect_status_effects(&mut agg, &eff.raw_text, &format!("契約:{}", eff.source_label));
        }
    }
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
        collect_text_block_conditional_filtered(
            &mut agg,
            raw_text,
            src_label,
            &skill,
            include_unverified,
        );
    }

    // 5. Enabled Conditions（統一使用穩定 Key `cond_*` 並相容舊 `auto_cond_*`）
    let detected_conds = crate::effects::discover_all_conditions(ctx);
    let active_cond_keys: std::collections::HashSet<String> =
        detected_conds.iter().map(|d| d.key.clone()).collect();
    let active_auto_cond_texts: std::collections::HashSet<String> =
        detected_conds.iter().map(|d| d.raw_text.clone()).collect();
    for cond in &ctx.conditions {
        if cond.enabled {
            // 相容舊存檔：硬編碼的聚能／靈動祝福範例已由 `effects::BlessingSystem` 權威接管，避免雙重計算
            if cond.id == "focus_blessing" || cond.id == "agility_blessing" {
                continue;
            }
            if cond.id.starts_with("cond_") && !active_cond_keys.contains(&cond.id) {
                continue;
            }
            if cond.id.starts_with("auto_cond_")
                && !active_auto_cond_texts.contains(cond.raw_text.trim())
            {
                continue;
            }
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

    // 5c. Active Support Skills 機制解析（補齊 FULL_SUPPORT_SKILLS 內的轉傷、額外獲得、投射物速度、點傷、暴擊、範圍等詞條，依該輔助技能有效等級縮放，且不重複計算已在 support_more_multipliers_pct 內的常規 More%）
    for (idx, sup_name) in ctx.main_skill.support_names.iter().enumerate() {
        let trimmed = sup_name.trim();
        if trimmed.is_empty() {
            continue;
        }
        let has_manual_more = ctx
            .main_skill
            .support_more_multipliers_pct
            .get(idx)
            .copied()
            .map(|v| v.abs() > 1e-4)
            .unwrap_or(false);
        if let Some(sup) = FULL_SUPPORT_SKILLS.iter().find(|s| s.name == trimmed) {
            if !sup.desc.is_empty() {
                let base_lv = ctx
                    .active_skills
                    .first()
                    .and_then(|slot0| slot0.supports.get(idx).and_then(|s| s.as_ref()))
                    .map(|g| g.level)
                    .unwrap_or(20);
                let lv_bonus = compute_support_skill_level_bonus(sup.tags, &agg);
                let effective_lv = ((base_lv as i32) + lv_bonus).clamp(1, 60) as u32;
                let lv_scale = (1.0 + 0.025 * ((effective_lv as f64) - 20.0)).max(0.20);
                let src = if effective_lv != 20 {
                    format!("主動輔助機制:{} Lv.{}", sup.name, effective_lv)
                } else {
                    format!("主動輔助機制:{}", sup.name)
                };
                collect_status_effects(&mut agg, sup.desc, &src);
                for mut a in parse_affix_block(sup.desc, 1.0, 0.85) {
                    a.verification_status = VerificationStatus::Verified;
                    if has_manual_more && a.bucket == DamageBucket::MoreDamage {
                        continue;
                    }
                    let scalable_bucket = matches!(
                        a.bucket,
                        DamageBucket::GainAsExtra
                            | DamageBucket::FlatDamage
                            | DamageBucket::IncreasedDamage
                            | DamageBucket::MoreDamage
                            | DamageBucket::ProjectileSpeedPct
                            | DamageBucket::MoreProjectileSpeedPct
                            | DamageBucket::CritRating
                            | DamageBucket::FlatCritRating
                            | DamageBucket::MoreCritRating
                            | DamageBucket::CritDamage
                            | DamageBucket::AttackCastSpeed
                            | DamageBucket::MoreSpeed
                            | DamageBucket::Penetration
                            | DamageBucket::SkillAreaPct
                            | DamageBucket::SkillCooldownPct
                            | DamageBucket::SkillDurationPct
                            | DamageBucket::DamageTaken
                            | DamageBucket::DoubleDamageChance
                    );
                    if scalable_bucket && (lv_scale - 1.0).abs() > 1e-4 {
                        for v in &mut a.values {
                            if *v > 0.0 {
                                *v *= lv_scale;
                            }
                        }
                    }
                    if scalable_bucket
                        || matches!(
                            a.bucket,
                            DamageBucket::DamageConversion | DamageBucket::ProjectileCount
                        )
                    {
                        collect_affix(&mut agg, &a, &src, &skill, true);
                    }
                }
            }
        }
    }

    // 6. Custom Modifiers（提前於賦予輔助與光環計算前收集，確保自訂詞條中的技能等級加成、魔力封印補償與光環效果會完整套用）
    collect_text_block(&mut agg, &ctx.custom_mods_text, "自訂詞條", &skill, include_unverified);

    // 6-follower. 追隨者（僅納入已啟用、通過主語過濾、且右欄開關勾選為 ON 的詞條）
    for f_line in crate::tlidb_followers::active_player_calc_lines(&ctx.follower) {
        collect_text_block(&mut agg, &f_line, "追隨者", &skill, include_unverified);
    }

    // 6-sup. 裝備 / 高塔序列 / 天賦 / 神格石板 / 追憶 / 特性 / 自訂詞條賦予的「核心技能被 X 級的 Y 輔助」
    // 遊戲規則：凡「被…輔助」皆受符合標籤的技能等級加成影響，並依有效等級縮放效果數值。
    let mut granted_supports: Vec<GrantedSupportInfo> = Vec::new();
    {
        let mut support_source_texts: Vec<(String, String)> = Vec::new();
        for (slot, item) in &ctx.equipped {
            if *slot == GearSlot::WeaponOff && offhand_locked {
                continue;
            }
            let src = if item.name.trim().is_empty() {
                slot.label_zh().to_string()
            } else {
                format!("{}:{}", slot.label_zh(), item.name.trim())
            };
            for line in weapon_raw_affix_lines(item) {
                support_source_texts.push((src.clone(), line));
            }
        }
        for e in &board_eval.active_entries {
            support_source_texts.push((format!("神格石板:{}", e.source_label), e.display_text.clone()));
        }
        for slate in ctx.slates.iter().filter(|s| s.enabled) {
            for a in &slate.affixes {
                support_source_texts.push((format!("石板:{}", slate.name), a.raw_text.clone()));
            }
        }
        for (src, txt) in &talent_eval.entries {
            support_source_texts.push((src.clone(), txt.clone()));
        }
        if !ctx.hero.trait_raw_text.trim().is_empty() {
            support_source_texts.push(("英雄特性".to_string(), ctx.hero.trait_raw_text.clone()));
        }
        if let Some(spec) = trait_spec {
            let lv1_txt = spec.lv1.format_desc_with_moon(trait_levels[0], moon_active);
            if !lv1_txt.trim().is_empty() {
                support_source_texts.push((
                    format!("英雄特性:Lv.1 {} (Lv.{})", spec.lv1.name, trait_levels[0]),
                    lv1_txt,
                ));
            }
            for idx in 0..3 {
                if !ctx.hero.is_trait_tier_unlocked(idx) {
                    continue;
                }
                let nodes = spec.tier_nodes(idx);
                if !nodes.is_empty() {
                    let picked = ctx.hero.selected_trait_nodes[idx]
                        .unwrap_or(0)
                        .min(nodes.len() - 1);
                    let node = &nodes[picked];
                    let tier_lv = trait_levels[idx + 1];
                    let node_desc = node.desc_at(tier_lv.max(1));
                    if !node_desc.trim().is_empty() {
                        support_source_texts.push((
                            format!("英雄特性:{} {} (Lv.{})", tier_labels[idx], node.name, tier_lv),
                            node_desc.to_string(),
                        ));
                    }
                }
            }
        }
        for (idx, mem) in ctx.hero.memories.iter().enumerate() {
            if ctx.hero.is_trait_tier_unlocked(idx) && !mem.raw_text.trim().is_empty() {
                support_source_texts.push((mem.slot_label.clone(), mem.raw_text.clone()));
            }
        }
        if !ctx.custom_mods_text.trim().is_empty() {
            support_source_texts.push(("自訂詞條".to_string(), ctx.custom_mods_text.clone()));
        }

        let manual_supports: std::collections::HashSet<String> = ctx
            .main_skill
            .support_names
            .iter()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        // 若多個來源賦予同名輔助技能，取最高基礎等級（維持首次出現順序）
        let mut best_by_name: Vec<(String, u32, String)> = Vec::new();
        for (sup_name, sup_lv, src) in extract_granted_core_supports_with_source(&support_source_texts) {
            if manual_supports.contains(&sup_name) {
                continue;
            }
            if let Some(existing) = best_by_name.iter_mut().find(|(n, _, _)| *n == sup_name) {
                if sup_lv > existing.1 {
                    existing.1 = sup_lv;
                    existing.2 = src;
                }
            } else {
                best_by_name.push((sup_name, sup_lv, src));
            }
        }

        for (sup_name, base_lv, origin_src) in best_by_name {
            if let Some(sup) = FULL_SUPPORT_SKILLS.iter().find(|s| s.name == sup_name) {
                let lv_bonus = compute_support_skill_level_bonus(sup.tags, &agg);
                let effective_lv = ((base_lv as i32) + lv_bonus).clamp(1, 60) as u32;
                let lv_scale = (1.0 + 0.025 * ((effective_lv as f64) - 20.0)).max(0.20);
                granted_supports.push(GrantedSupportInfo {
                    name: sup.name.to_string(),
                    icon_url: sup.icon_url.to_string(),
                    base_level: base_lv,
                    effective_level: effective_lv,
                    level_bonus: lv_bonus,
                    source: origin_src.clone(),
                });
                if !sup.desc.is_empty() {
                    let src = if effective_lv != base_lv {
                        format!("賦予輔助:{} Lv.{}→Lv.{}", sup.name, base_lv, effective_lv)
                    } else {
                        format!("賦予輔助:{} Lv.{}", sup.name, effective_lv)
                    };
                    for mut a in parse_affix_block(sup.desc, 1.0, 0.85) {
                        a.verification_status = VerificationStatus::Verified;
                        let scalable_bucket = matches!(
                            a.bucket,
                            DamageBucket::GainAsExtra
                                | DamageBucket::FlatDamage
                                | DamageBucket::IncreasedDamage
                                | DamageBucket::MoreDamage
                                | DamageBucket::ProjectileSpeedPct
                                | DamageBucket::MoreProjectileSpeedPct
                                | DamageBucket::CritRating
                                | DamageBucket::FlatCritRating
                                | DamageBucket::MoreCritRating
                                | DamageBucket::CritDamage
                                | DamageBucket::AttackCastSpeed
                                | DamageBucket::MoreSpeed
                                | DamageBucket::Penetration
                                | DamageBucket::SkillAreaPct
                                | DamageBucket::SkillCooldownPct
                                | DamageBucket::SkillDurationPct
                                | DamageBucket::DamageTaken
                                | DamageBucket::DoubleDamageChance
                        );
                        if scalable_bucket {
                            for v in &mut a.values {
                                if *v > 0.0 {
                                    *v *= lv_scale;
                                }
                            }
                        }
                        if scalable_bucket
                            || matches!(
                                a.bucket,
                                DamageBucket::DamageConversion | DamageBucket::ProjectileCount
                            )
                        {
                            collect_affix(&mut agg, &a, &src, &skill, true);
                        }
                    }
                }
            }
        }
    }

    // 6a. 靈藥效果（含藥香師甘草前調 [不凋花蜜露] / [野心家香氣] / 藥香瓶藥材 + 主動靈藥技能）、迅捷、與全套六神/次級神明悼言
    let all_active_texts = collect_all_active_texts(ctx);

    // 提前以領域物件結算三大祝福、戰意與跨屬性連動快照（供遊俠的悼言、武仙座星耀:秘源釋放、Phase C1/C3/C4 與 Phase E 異常狀態共用單一真相）
    let blessing_sys =
        crate::effects::BlessingSystem::evaluate(&all_active_texts, &ctx.resource_overrides);
    let fervor_sys =
        crate::effects::FervorSystem::evaluate(&all_active_texts, &ctx.resource_overrides);
    let has_core_gale_node = board_eval
        .active_entries
        .iter()
        .any(|e| e.talent_id.as_deref() == Some("core_hunting_255"));
    let linkage_eval =
        crate::effects::LinkageEvaluation::scan(&all_active_texts, has_core_gale_node);
    let mut ranger_dirge_aggression_active = false;

    // (0) 跨來源掃描三聖真言 / 三聖神諭與有效元素抗性轉元素技能等級（支援裝備、侵蝕、縫合與自訂詞條）
    for block in &all_active_texts {
        if block.contains("三聖神諭") || block.contains("三圣神谕") {
            agg.three_saints_mantra_tier = agg.three_saints_mantra_tier.max(2);
        } else if block.contains("三聖真言") || block.contains("三圣真言") {
            agg.three_saints_mantra_tier = agg.three_saints_mantra_tier.max(1);
        }
        for seg in block.lines() {
            if let Some(step) = parse_three_saints_step(seg) {
                agg.three_saints_res_per_lv = Some(
                    agg.three_saints_res_per_lv
                        .map(|prev| prev.min(step))
                        .unwrap_or(step),
                );
            }
        }
    }

    // (1) 悼言掃描（跨裝備 / 自訂詞條 / 條件，去重執行，涵蓋六神與次級神明）
    let mut has_hunting_dirge = false;
    let mut dirge_granted_elixirs: Vec<&'static str> = Vec::new();
    {
        let mut seen_dirges: std::collections::HashSet<&'static str> = std::collections::HashSet::new();
        for block in &all_active_texts {
            if !block.contains("悼言") {
                continue;
            }
            if block.contains("巨力之神的悼言") && seen_dirges.insert("巨力之神") {
                agg.life_more.push(60.0);
                agg.armor_more.push(60.0);
                agg.evasion_more.push(60.0);
                agg.es_more.push(60.0);
                for k in ["生命", "護甲值", "閃避值", "護盾"] {
                    push_stat_src(&mut agg, k, "悼言:巨力之神", "巨力之神的悼言", "額外 +60%".to_string());
                }
            }
            if block.contains("狩獵之神的悼言") && seen_dirges.insert("狩獵之神") {
                has_hunting_dirge = true;
            }
            if block.contains("知識之神的悼言") && seen_dirges.insert("知識之神") {
                agg.dirge_knowledge = true;
            }
            if block.contains("征戰之神的悼言") && seen_dirges.insert("征戰之神") {
                agg.dirge_war_always_crit = true;
                // 侵蝕詞條：「暴擊時，額外 +(15–20)% 傷害」（相容「爆擊時」，避免與自訂詞條重複套用）
                for seg in block.lines() {
                    let trimmed = seg.trim();
                    if (trimmed.contains("暴擊時") || trimmed.contains("爆擊時"))
                        && trimmed.contains("額外")
                        && trimmed.contains("傷害")
                        && !agg.sources.more.iter().any(|s| s.detail.trim() == trimmed)
                    {
                        if let Some(v) = parse_signed_pct_before(trimmed, "傷害") {
                            agg.more_mods.push(ElemModEntry {
                                elem_mask: 0x1F,
                                value_pct: v,
                                group_key: None,
                            });
                            agg.sources.more.push(BucketSourceItem {
                                source: "悼言:征戰之神".to_string(),
                                detail: trimmed.to_string(),
                                value_text: format!("×{:.2} ({:+.1}%)", 1.0 + v / 100.0, v),
                            });
                        }
                    }
                }
            }
            if block.contains("督軍的悼言") && seen_dirges.insert("督軍") {
                agg.dirge_warlord_fire_cap_share = true;
            }
            if block.contains("元素師的悼言") && seen_dirges.insert("元素師") {
                agg.pen_elem[ElemIdx::Fire as usize] += 35.0;
                agg.pen_elem[ElemIdx::Cold as usize] += 35.0;
                agg.pen_elem[ElemIdx::Lightning as usize] += 35.0;
                agg.sources.penetration.push(BucketSourceItem {
                    source: "悼言:元素師".to_string(),
                    detail: "元素師的悼言：周圍 20 公尺內的敵人 -35% 元素抗性".to_string(),
                    value_text: "+35.0% 元素減抗".to_string(),
                });
                for k in ["火焰穿透", "冰冷穿透", "閃電穿透"] {
                    push_stat_src(&mut agg, k, "悼言:元素師", "元素師的悼言", "+35.0% 減抗".to_string());
                }
                // 「+35% 機率避免元素異常狀態」已由 `effects::catalog` 結構化收集，避免重複計數
            }
            if block.contains("德魯伊的悼言") && seen_dirges.insert("德魯伊") {
                agg.global_dr_pct += 25.0;
            }
            if block.contains("影舞者的悼言") && seen_dirges.insert("影舞者") {
                agg.more_mods.push(ElemModEntry {
                    elem_mask: ElemIdx::Phys.bit(),
                    value_pct: 20.0,
                    group_key: None,
                });
                agg.sources.more.push(BucketSourceItem {
                    source: "悼言:影舞者".to_string(),
                    detail: "影舞者的悼言：額外 +20% 物理傷害".to_string(),
                    value_text: "×1.20 (+20.0%)".to_string(),
                });
                if block.contains("受到的物理傷害") {
                    agg.phys_dr_pct += 25.0;
                }
            }
            if block.contains("勇者的悼言") && seen_dirges.insert("勇者") {
                agg.more_mods.push(ElemModEntry {
                    elem_mask: 0x1F,
                    value_pct: 30.0,
                    group_key: None,
                });
                agg.sources.more.push(BucketSourceItem {
                    source: "悼言:勇者".to_string(),
                    detail: "勇者的悼言：進入低血狀態時，額外 +30% 傷害".to_string(),
                    value_text: "×1.30 (+30.0%)".to_string(),
                });
            }
            if block.contains("刺客的悼言") && seen_dirges.insert("刺客") {
                let layers = if block.contains("額外施加 3 層麻痺") { 4.0 } else { 1.0 };
                agg.taken_pct += 8.0 * layers;
                agg.active_affix_count += 1;
            }
            if block.contains("魔導師的悼言") && seen_dirges.insert("魔導師") {
                // 上限 4 層疊乘：每層額外 +6% 最大護盾
                for _ in 0..4 {
                    agg.es_more.push(6.0);
                }
                push_stat_src(
                    &mut agg,
                    "護盾",
                    "悼言:魔導師",
                    "最近失去滿護盾狀態時，額外 +6% 最大護盾（4 層疊乘）",
                    "×1.26 (+6%×4)".to_string(),
                );
            }
            if block.contains("遊俠的悼言") && seen_dirges.insert("遊俠") {
                // 修正：僅在實際擁有戰意時才獲得攻擊/法術激進與 +200% 激進效果，
                // 並統一交由 Phase C1 的 SS14 攻擊/法術激進 More 系統結算（不重複寫死 Inc）
                if fervor_sys.active() {
                    ranger_dirge_aggression_active = true;
                }
                if block.contains("近處敵人受到的傷害") {
                    agg.taken_pct += 30.0;
                }
            }
            if block.contains("鐵衛的悼言") && seen_dirges.insert("鐵衛") {
                agg.block_ratio_pct += 20.0;
            }
            if block.contains("異能者的悼言") && seen_dirges.insert("異能者") {
                agg.reap_recovery_pct -= 10.0;
            }
            if block.contains("巫妖的悼言") && seen_dirges.insert("巫妖") {
                let sup_cnt: usize = ctx
                    .active_skills
                    .iter()
                    .chain(ctx.passive_skills.iter())
                    .map(|s| s.supports.iter().flatten().count())
                    .sum();
                let aura_gain = (sup_cnt as f64 * 2.0).min(50.0);
                if aura_gain > 0.0 {
                    agg.aura_effect_pct += aura_gain;
                    push_stat_src(
                        &mut agg,
                        "光環效果",
                        "悼言:巫妖",
                        &format!("每裝備 1 個輔助技能 +2% 光環效果（共 {} 個，上限 50%）", sup_cnt),
                        format!("+{:.1}%", aura_gain),
                    );
                }
            }
            if block.contains("鋼鐵先鋒的悼言") && seen_dirges.insert("鋼鐵先鋒") {
                dirge_granted_elixirs.push("疾速滴露");
                dirge_granted_elixirs.push("抵抗滴露");
            }
            if block.contains("刀鋒行者的悼言") && seen_dirges.insert("刀鋒行者") {
                if let Some(mh) = ctx.equipped.get(&GearSlot::WeaponMain) {
                    let bt = mh.base_type.as_str();
                    if bt.contains("爪") && !skill.is_spell {
                        agg.more_speed_pct.push(10.0);
                        agg.sources.speed.push(BucketSourceItem {
                            source: "悼言:刀鋒行者".to_string(),
                            detail: "持爪時額外 +10% 攻速".to_string(),
                            value_text: "額外 +10.0% 速 (More)".to_string(),
                        });
                    }
                    if bt.contains("斧") {
                        agg.skill_area_pct += 100.0;
                    }
                    if bt.contains("錘") || bt.contains("鎚") {
                        agg.more_crit_rating_pct.push(15.0);
                    }
                    if bt.contains("匕首") {
                        agg.crit_damage_pct += 100.0;
                        agg.sources.crit.push(BucketSourceItem {
                            source: "悼言:刀鋒行者".to_string(),
                            detail: "持匕首時 +100% 暴擊傷害".to_string(),
                            value_text: "+100.0% 暴傷".to_string(),
                        });
                    }
                }
            }
        }
    }

    // (2) 迅捷機制已整合至 Phase C1 的 `effects::AggressionQuicknessSystem` 統一結算（零 Regex、嚴格區分主體與條件）

    // (2e) 前人未抵之境（星座詞綴：寶瓶座 / 武仙座 / 盾牌座，上限 10 層）
    // 統計全身傳奇裝備中包含的侵蝕詞綴總條數（每條 +1 層，上限 10 層）
    let legendary_corroded_affix_count: u32 = ctx
        .equipped
        .iter()
        .filter(|(slot, item)| {
            !(**slot == GearSlot::WeaponOff && offhand_locked) && item.kind == GearKind::Legendary
        })
        .map(|(_, item)| {
            let cnt = item
                .structured_affixes
                .iter()
                .filter(|a| a.is_corroded)
                .count() as u32;
            if cnt > 0 {
                cnt
            } else if item.corroded {
                1
            } else {
                0
            }
        })
        .sum();
    let constellation_stacks = legendary_corroded_affix_count.min(10);
    let mut aquarius_threshold: Option<u32> = None;
    let mut hercules_threshold: Option<u32> = None;
    let mut scutum_threshold: Option<u32> = None;
    {
        for block in &all_active_texts {
            if let Some((req, star)) = crate::effects::parse_helpers::parse_constellation_requirement(block) {
                match star {
                    "寶瓶座" => {
                        aquarius_threshold = Some(aquarius_threshold.map_or(req, |old| old.min(req)));
                    }
                    "武仙座" => {
                        hercules_threshold = Some(hercules_threshold.map_or(req, |old| old.min(req)));
                    }
                    "盾牌座" => {
                        scutum_threshold = Some(scutum_threshold.map_or(req, |old| old.min(req)));
                    }
                    _ => {}
                }
            }
        }
    }
    let mut constellation_granted_elixirs: Vec<&'static str> = Vec::new();

    // (3) 靈藥效果與額外靈藥效果（含不凋花蜜露動態轉換與寶瓶座減益）→ 套用於藥香師甘草前調藥香瓶與所有主動靈藥技能
    let (mut final_elixir_inc_pct, mut final_elixir_more_mult, has_pharmacology) =
        compute_elixir_effect_info_from_texts(&all_active_texts);
    if let Some(req) = aquarius_threshold {
        if constellation_stacks > 0 {
            let aq_more = (1.0 - 0.07 * (constellation_stacks as f64)).max(0.05);
            final_elixir_more_mult *= aq_more;
            push_stat_src(
                &mut agg,
                "靈藥效果",
                "前人未抵之境:寶瓶座",
                &format!(
                    "{} 層寶瓶座（傳奇侵蝕詞 {} 條，上限 10 層）：每層額外 -7% 靈藥技能效果、+10% 靈藥持續時間",
                    constellation_stacks, legendary_corroded_affix_count
                ),
                format!("×{:.2} ({:+.0}%)", aq_more, -7.0 * (constellation_stacks as f64)),
            );
            if constellation_stacks >= req {
                constellation_granted_elixirs.extend_from_slice(&[
                    "疾速滴露",
                    "渴飲滴露",
                    "抵抗滴露",
                    "堅固滴露",
                    "靈敏滴露",
                    "韌性滴露",
                    "痛楚滴露",
                ]);
            }
        }
    }
    // 藥香師 甘草前調 Lv.75 [不凋花蜜露]：依 Lv.75 特性等級（Lv.1–Lv.5）縮放倍率與上限
    if all_active_texts.iter().any(|b| b.contains("不凋花蜜露")) {
        let nectar_lv = trait_levels[3].clamp(1, 5) as usize;
        let (ratio, cap) = [(1.0, 30.0), (1.2, 40.0), (1.4, 50.0), (1.6, 60.0), (1.8, 70.0)][nectar_lv - 1];
        let base_inc = agg.life_inc.max(agg.mana_inc).max(0.0);
        let nectar_bonus = (base_inc * ratio).clamp(0.0, cap);
        if nectar_bonus > 0.0 {
            final_elixir_inc_pct += nectar_bonus;
            push_stat_src(
                &mut agg,
                "靈藥效果",
                &format!("英雄特性:Lv.75 不凋花蜜露 (Lv.{})", nectar_lv),
                &format!(
                    "最大生命/魔力加成 {:.1}% × {:.0}%（Lv.{} 上限 +{:.0}%）",
                    base_inc,
                    ratio * 100.0,
                    nectar_lv,
                    cap
                ),
                format!("+{:.1}%", nectar_bonus),
            );
        }
    }
    let final_elixir_mult = (1.0 + final_elixir_inc_pct / 100.0).max(0.05) * final_elixir_more_mult;
    // 人造月亮：只要裝備人造月亮復甦詞綴即直接生效（藥香瓶靈藥額外 +12% 靈藥技能效果）
    let elixir_bottle_moon_active = ctx.hero.trait_name == "甘草前調"
        && ctx
            .hero
            .lv1_extra_slot_grant()
            .is_some_and(|g| g.is_artificial_moon);
    if final_elixir_inc_pct.abs() > 1e-4 {
        push_stat_src(
            &mut agg,
            "靈藥效果",
            "靈藥效果加成 (Inc)",
            "裝備/天賦/追憶/契靈/特性合計",
            format!("{:+.1}%", final_elixir_inc_pct),
        );
    }
    if (final_elixir_more_mult - 1.0).abs() > 1e-4 {
        push_stat_src(
            &mut agg,
            "靈藥效果",
            "額外靈藥效果 (More)",
            "對症下藥 / 野心家香氣等疊乘",
            format!("×{:.2} ({:+.1}%)", final_elixir_more_mult, (final_elixir_more_mult - 1.0) * 100.0),
        );
    }
    if elixir_bottle_moon_active {
        push_stat_src(
            &mut agg,
            "靈藥效果",
            "人造月亮 (僅藥香瓶)",
            "甘草前調啟用人造月亮時，藥香瓶靈藥額外 +12% 靈藥技能效果",
            "×1.12 (+12.0%)".to_string(),
        );
    }

    // (3a) 藥香師 賽琪（甘草前調）藥香瓶藥材特性效果（僅當主動技能 #2 裝備靈藥技能時生效；支援萬靈藥的副作用反轉已選／未選藥材）
    let licorice_slot2_valid = if ctx.hero.trait_name == "甘草前調" {
        ctx.active_skills.get(1).is_some_and(|s| {
            let n = s.name.trim();
            s.enabled
                && !n.is_empty()
                && (n.contains("藥香瓶")
                    || n.contains("滴露")
                    || n.contains("凝萃")
                    || FULL_ACTIVE_SKILLS
                        .iter()
                        .find(|e| e.name == n)
                        .is_some_and(|e| e.tags.contains("靈藥")))
        })
    } else {
        false
    };
    agg.licorice_slot2_valid = licorice_slot2_valid;
    if ctx.hero.trait_name == "甘草前調" && licorice_slot2_valid {
        let licorice_lv = trait_levels[0];
        let pharma_mult = if has_pharmacology { 1.80 } else { 1.0 };
        let moon_mult = if elixir_bottle_moon_active { 1.12 } else { 1.0 };
        let lv45_unlocked = ctx.hero.is_trait_tier_unlocked(0);
        let has_panacea_side_effect = all_active_texts.iter().any(|b| b.contains("萬靈藥的副作用"));

        let mut apply_herb = |herb: &crate::models::HerbDef, src_prefix: &str| {
            if herb.calc_mod_fmt.is_empty() {
                return;
            }
            let base_v = herb.value_at(licorice_lv);
            let is_utility = herb.category == crate::models::HerbCategory::Utility;
            let total_mult = if is_utility {
                1.0
            } else {
                final_elixir_mult * pharma_mult * moon_mult
            };
            let final_v = base_v * total_mult;
            let val_str = if (final_v - final_v.round()).abs() < 0.05 {
                format!("{:.0}", final_v.round())
            } else {
                format!("{:.1}", final_v)
            };
            let mod_txt = herb.calc_mod_fmt.replace("{v}", &val_str);
            let src_lbl = if is_utility {
                format!("{}{} Lv.{}", src_prefix, herb.name, licorice_lv)
            } else {
                let mut notes = vec![format!("靈藥×{:.2}", final_elixir_mult)];
                if has_pharmacology {
                    notes.push("抄本×1.80".to_string());
                }
                if elixir_bottle_moon_active {
                    notes.push("月亮×1.12".to_string());
                }
                format!("{}{} Lv.{} ({})", src_prefix, herb.name, licorice_lv, notes.join(" × "))
            };
            collect_text_block(&mut agg, &mod_txt, &src_lbl, &skill, include_unverified);
        };

        if has_panacea_side_effect {
            let mut selected_ids: std::collections::HashSet<&str> = std::collections::HashSet::new();
            for (slot_i, sel_opt) in ctx.hero.herb_choices.iter().enumerate() {
                if slot_i == 2 && !lv45_unlocked {
                    continue;
                }
                if let Some(sel) = sel_opt {
                    selected_ids.insert(sel.herb_id.as_str());
                }
            }
            for herb in crate::models::LICORICE_HERB_DEFS {
                if !selected_ids.contains(herb.id) {
                    apply_herb(herb, "藥香瓶(副作用反轉):");
                }
            }
        } else {
            for (slot_i, sel_opt) in ctx.hero.herb_choices.iter().enumerate() {
                if slot_i == 2 && !lv45_unlocked {
                    continue;
                }
                if let Some(sel) = sel_opt {
                    if let Some(herb) = crate::models::find_herb_def(&sel.herb_id) {
                        apply_herb(herb, "藥香瓶:");
                    }
                }
            }
        }
    }

    // (3b) 主動靈藥技能效果（疾速滴露、渴飲滴露、抵抗滴露、堅固滴露、靈敏滴露、韌性滴露、各類凝萃等，全部受靈藥效果倍率加成）
    {
        let mut active_elixirs: Vec<(String, u32)> = ctx
            .active_skills
            .iter()
            .filter_map(|s| {
                let n = s.name.trim();
                if n.is_empty() {
                    None
                } else {
                    let base_lv = if s.level == 0 { 20 } else { s.level };
                    let eff_lv = ((base_lv as i32) + agg.skill_lv_all + agg.skill_lv_active).clamp(1, 40) as u32;
                    Some((n.to_string(), eff_lv))
                }
            })
            .collect();
        for granted in dirge_granted_elixirs.into_iter().chain(constellation_granted_elixirs.into_iter()) {
            if !active_elixirs.iter().any(|(n, _)| n == granted) {
                active_elixirs.push((granted.to_string(), 20));
            }
        }
        for (ename, eff_lv) in active_elixirs {
            let src_lbl = if (final_elixir_mult - 1.0).abs() > 1e-4 {
                format!("靈藥技能:{} Lv.{} (靈藥×{:.2})", ename, eff_lv, final_elixir_mult)
            } else {
                format!("靈藥技能:{} Lv.{}", ename, eff_lv)
            };
            let m = final_elixir_mult;
            let lv = eff_lv as f64;
            match ename.as_str() {
                "疾速滴露" => {
                    let v = (32.0 * m).min(150.0);
                    let txt = format!("+{:.1}% 移動速度", v);
                    collect_text_block(&mut agg, &txt, &src_lbl, &skill, include_unverified);
                }
                "渴飲滴露" => {
                    let txt = format!("+{:.1}% 暴擊值\n+{:.1}% 擊中傷害", 94.0 * m, 37.0 * m);
                    collect_text_block(&mut agg, &txt, &src_lbl, &skill, include_unverified);
                }
                "抵抗滴露" => {
                    let r = 16.0 * m;
                    let txt = format!("+{:.1}% 元素抗性\n+{:.1}% 腐蝕抗性", r, r);
                    collect_text_block(&mut agg, &txt, &src_lbl, &skill, include_unverified);
                }
                "堅固滴露" => {
                    let txt = format!("+{:.0} 護甲值", 4500.0 * m);
                    collect_text_block(&mut agg, &txt, &src_lbl, &skill, include_unverified);
                }
                "靈敏滴露" => {
                    let txt = format!("+{:.0} 閃避值", 4500.0 * m);
                    collect_text_block(&mut agg, &txt, &src_lbl, &skill, include_unverified);
                }
                "韌性滴露" => {
                    // TLIDB SS14 Lv.20 官方：+15% 受到的物理傷害轉化為隨機元素傷害，+4% 元素抗性上限（皆受靈藥效果倍率縮放）
                    let phys_to_elem = 15.0 * m;
                    let txt = format!(
                        "+{:.1}% 受到的物理傷害轉化為隨機元素傷害\n+{:.1}% 元素抗性上限",
                        phys_to_elem,
                        4.0 * m
                    );
                    collect_text_block(&mut agg, &txt, &src_lbl, &skill, include_unverified);
                }
                "痛楚滴露" => {
                    // TLIDB SS14 Lv.20 官方：+55% 加劇效果，+55% 持續傷害（受靈藥效果倍率縮放）
                    let v = 55.0 * m;
                    let txt = format!("+{:.1}% 加劇效果\n+{:.1}% 持續傷害", v, v);
                    collect_text_block(&mut agg, &txt, &src_lbl, &skill, include_unverified);
                }
                "蠍尾針凝萃" => {
                    // TLIDB SS14 官方（Lv.1–40）：
                    // 投射物速度：Lv.1–21 = 16 + lv（Lv.20 = +36%），Lv.22+ = 37 + 0.5*(lv-21)
                    // 攻擊和施法速度：Lv.1–21 = 10 + 0.5*lv（Lv.20 = +20%），Lv.22+ = 20.5 + 0.25*(lv-21)
                    // 移動速度：+15%（受靈藥效果縮放，上限 +150%）
                    let base_proj = if lv <= 21.0 { 16.0 + lv } else { 37.0 + 0.5 * (lv - 21.0) };
                    let base_spd = if lv <= 21.0 { 10.0 + 0.5 * lv } else { 20.5 + 0.25 * (lv - 21.0) };
                    let proj = base_proj * m;
                    let spd = base_spd * m;
                    let ms = (15.0 * m).min(150.0);
                    let txt = format!(
                        "+{:.1}% 投射物速度\n+{:.1}% 攻擊與施法速度\n+{:.1}% 移動速度",
                        proj, spd, ms
                    );
                    collect_text_block(&mut agg, &txt, &src_lbl, &skill, include_unverified);
                }
                "腐蟾蜍凝萃" => {
                    let txt = format!("+{:.1}% 防禦值", 20.0 * m);
                    collect_text_block(&mut agg, &txt, &src_lbl, &skill, include_unverified);
                }
                "火蜥蜴凝萃" => {
                    let pct = 15.0 * m;
                    agg.gain_as_extra[ElemIdx::Phys as usize][ElemIdx::Fire as usize] += pct;
                    agg.sources.flat.push(BucketSourceItem {
                        source: src_lbl.clone(),
                        detail: format!("附加 {:.1}% 物理傷害的火焰傷害", pct),
                        value_text: format!("+{:.1}% 物理轉額外火焰", pct),
                    });
                    agg.active_affix_count += 1;
                }
                "白犀牛凝萃" => {
                    let pct = 15.0 * m;
                    agg.gain_as_extra[ElemIdx::Phys as usize][ElemIdx::Cold as usize] += pct;
                    agg.sources.flat.push(BucketSourceItem {
                        source: src_lbl.clone(),
                        detail: format!("附加 {:.1}% 物理傷害的冰冷傷害", pct),
                        value_text: format!("+{:.1}% 物理轉額外冰冷", pct),
                    });
                    agg.active_affix_count += 1;
                }
                "雷擊木凝萃" => {
                    let pct = 15.0 * m;
                    agg.gain_as_extra[ElemIdx::Phys as usize][ElemIdx::Lightning as usize] += pct;
                    agg.lucky_damage = true;
                    agg.sources.flat.push(BucketSourceItem {
                        source: src_lbl.clone(),
                        detail: format!("附加 {:.1}% 物理傷害的閃電傷害（傷害幸運）", pct),
                        value_text: format!("+{:.1}% 物理轉額外閃電", pct),
                    });
                    agg.active_affix_count += 1;
                }
                _ => {}
            }
        }
    }

    // (3b2) 前人未抵之境：武仙座星耀（每 12 秒觸發所有 20 級激發技能）與盾牌座星耀（每 10 秒觸發所有 20 級防護技能）
    if let Some(req) = hercules_threshold {
        if constellation_stacks >= req {
            let hercules_lv_delta = -2 * (constellation_stacks as i32);
            let hercules_dur_pct = 10.0 * (constellation_stacks as f64);
            let eff_emp_lv = (20_i32 + agg.skill_lv_all + agg.skill_lv_active + agg.skill_lv_spell + hercules_lv_delta)
                .clamp(1, 40) as u32;
            let lv = eff_emp_lv as f64;
            // 激發基礎持續 6 秒 / 觸發間隔 12 秒；10 層武仙座提供 +100% 持續時間 → 12 秒無縫常駐
            let dur_mult = (1.0 + (agg.skill_duration_pct + hercules_dur_pct) / 100.0).max(0.20);
            let uptime = (6.0 * dur_mult / 12.0).clamp(0.0, 1.0);
            let tag_note = if uptime < 0.995 {
                format!("Lv.{} · 覆蓋率 {:.0}%", eff_emp_lv, uptime * 100.0)
            } else {
                format!("Lv.{} · 常駐", eff_emp_lv)
            };
            // 1. 公牛之怒（近戰技能額外傷害：Lv.1–21 = 17.0 + 0.5*lv，Lv.22+ = 27.5 + 0.3*(lv-21)）
            if skill.has_melee {
                let bull = (if lv <= 21.0 { 17.0 + 0.5 * lv } else { 27.5 + 0.3 * (lv - 21.0) }) * uptime;
                collect_text_block(
                    &mut agg,
                    &format!("額外 +{:.2}% 近戰傷害", bull),
                    &format!("武仙座星耀:公牛之怒 ({})", tag_note),
                    &skill,
                    include_unverified,
                );
                agg.empower_triggers.push(TriggerEffectSnapshot {
                    source: "武仙座星耀".to_string(),
                    name: "公牛之怒".to_string(),
                    level: eff_emp_lv,
                    uptime_pct: uptime * 100.0,
                    effect_summary: format!("額外 +{:.1}% 近戰傷害", bull),
                    active: true,
                    inactive_reason: None,
                });
            }
            // 2. 怒火狂飆（攻擊技能額外傷害：Lv.1–21 = 7.0 + 0.1*lv，Lv.22+ = 9.1 + 0.05*(lv-21)）
            if !skill.is_spell {
                let anger = (if lv <= 21.0 { 7.0 + 0.1 * lv } else { 9.1 + 0.05 * (lv - 21.0) }) * uptime;
                collect_text_block(
                    &mut agg,
                    &format!("額外 +{:.2}% 攻擊傷害", anger),
                    &format!("武仙座星耀:怒火狂飆 ({})", tag_note),
                    &skill,
                    include_unverified,
                );
                agg.empower_triggers.push(TriggerEffectSnapshot {
                    source: "武仙座星耀".to_string(),
                    name: "怒火狂飆".to_string(),
                    level: eff_emp_lv,
                    uptime_pct: uptime * 100.0,
                    effect_summary: format!("額外 +{:.1}% 攻擊傷害", anger),
                    active: true,
                    inactive_reason: None,
                });
            }
            // 3. 秘源釋放（法術傷害：Lv.1–21 = 5.0 + 0.5*lv，Lv.22+ = 15.5 + 0.3*(lv-21)；無垢之刃/月華斬亦作用於攻擊）
            {
                let unleash = (if lv <= 21.0 { 5.0 + 0.5 * lv } else { 15.5 + 0.3 * (lv - 21.0) }) * uptime;
                // 修正：改讀權威 `blessing_sys.focus.active_stacks`，不再寫死 4.0 層
                let focus_stacks = blessing_sys.focus.active_stacks as f64;
                let cast_spd = 3.0 * focus_stacks * uptime;
                let txt = if cast_spd > 0.05 {
                    format!("額外 +{:.2}% 法術傷害\n+{:.1}% 施法速度", unleash, cast_spd)
                } else {
                    format!("額外 +{:.2}% 法術傷害", unleash)
                };
                collect_text_block(
                    &mut agg,
                    &txt,
                    &format!("武仙座星耀:秘源釋放 ({})", tag_note),
                    &skill,
                    include_unverified,
                );
                agg.empower_triggers.push(TriggerEffectSnapshot {
                    source: "武仙座星耀".to_string(),
                    name: "秘源釋放".to_string(),
                    level: eff_emp_lv,
                    uptime_pct: uptime * 100.0,
                    effect_summary: if cast_spd > 0.05 {
                        format!("額外 +{:.1}% 法傷 · +{:.1}% 施法速", unleash, cast_spd)
                    } else {
                        format!("額外 +{:.1}% 法術傷害", unleash)
                    },
                    active: true,
                    inactive_reason: None,
                });
            }
            // 4. 瞄準（投射物/射線額外傷害：Lv.1–21 = 15.0 + 1.0*lv，Lv.22+ = 36.0 + 0.25*(lv-21)；同時 -16% 攻擊與施法速度）
            {
                let aim_dmg = (if lv <= 21.0 { 15.0 + lv } else { 36.0 + 0.25 * (lv - 21.0) }) * uptime;
                let aim_spd_pen = -16.0 * uptime;
                let txt = if skill.has_proj {
                    format!("額外 +{:.2}% 投射物傷害\n{:.1}% 攻擊與施法速度", aim_dmg, aim_spd_pen)
                } else {
                    format!("{:.1}% 攻擊與施法速度", aim_spd_pen)
                };
                collect_text_block(
                    &mut agg,
                    &txt,
                    &format!("武仙座星耀:瞄準 ({})", tag_note),
                    &skill,
                    include_unverified,
                );
                agg.empower_triggers.push(TriggerEffectSnapshot {
                    source: "武仙座星耀".to_string(),
                    name: "瞄準".to_string(),
                    level: eff_emp_lv,
                    uptime_pct: uptime * 100.0,
                    effect_summary: if skill.has_proj {
                        format!("額外 +{:.1}% 投射物 · {:.1}% 速", aim_dmg, aim_spd_pen)
                    } else {
                        format!("{:.1}% 攻擊與施法速度", aim_spd_pen)
                    },
                    active: true,
                    inactive_reason: None,
                });
            }
            // 5. 魔力沸騰（永久持續，額外法術傷害：10.0 + 0.35*(lv-1)）
            {
                let boil = 10.0 + 0.35 * (lv - 1.0);
                collect_text_block(
                    &mut agg,
                    &format!("額外 +{:.2}% 法術傷害", boil),
                    &format!("武仙座星耀:魔力沸騰 (Lv.{} · 常駐)", eff_emp_lv),
                    &skill,
                    include_unverified,
                );
                agg.empower_triggers.push(TriggerEffectSnapshot {
                    source: "武仙座星耀".to_string(),
                    name: "魔力沸騰".to_string(),
                    level: eff_emp_lv,
                    uptime_pct: 100.0,
                    effect_summary: format!("額外 +{:.1}% 法術傷害", boil),
                    active: true,
                    inactive_reason: None,
                });
            }
            // 6. 聚焦（單體 Boss 預設 1 層：Lv.1–21 = 1.0 + 0.1*lv，Lv.22+ = 3.1 + 0.05*(lv-21)）
            {
                let fixate = (if lv <= 21.0 { 1.0 + 0.1 * lv } else { 3.1 + 0.05 * (lv - 21.0) }) * uptime;
                collect_text_block(
                    &mut agg,
                    &format!("額外 +{:.2}% 傷害", fixate),
                    &format!("武仙座星耀:聚焦 (1層 · {})", tag_note),
                    &skill,
                    include_unverified,
                );
                agg.empower_triggers.push(TriggerEffectSnapshot {
                    source: "武仙座星耀".to_string(),
                    name: "聚焦".to_string(),
                    level: eff_emp_lv,
                    uptime_pct: uptime * 100.0,
                    effect_summary: format!("1層 · 額外 +{:.1}% 傷害", fixate),
                    active: true,
                    inactive_reason: None,
                });
            }
            // 7. 秘法陣（單體 Boss 預設 1 層：1.4 + 0.05*(lv-1) 法術額外傷害）
            {
                let circle = (1.4 + 0.05 * (lv - 1.0)) * uptime;
                collect_text_block(
                    &mut agg,
                    &format!("額外 +{:.2}% 法術傷害", circle),
                    &format!("武仙座星耀:秘法陣 (1層 · {})", tag_note),
                    &skill,
                    include_unverified,
                );
                agg.empower_triggers.push(TriggerEffectSnapshot {
                    source: "武仙座星耀".to_string(),
                    name: "秘法陣".to_string(),
                    level: eff_emp_lv,
                    uptime_pct: uptime * 100.0,
                    effect_summary: format!("1層 · 額外 +{:.1}% 法傷", circle),
                    active: true,
                    inactive_reason: None,
                });
            }
        }
    }
    if let Some(req) = scutum_threshold {
        if constellation_stacks >= req {
            let scutum_lv_delta = constellation_stacks as i32;
            let scutum_dur_pct = 10.0 * (constellation_stacks as f64);
            let eff_def_lv = (20_i32 + agg.skill_lv_all + agg.skill_lv_active + agg.skill_lv_spell + scutum_lv_delta)
                .clamp(1, 40) as u32;
            let lv = eff_def_lv as f64;
            let dur_mult = (1.0 + (agg.skill_duration_pct + scutum_dur_pct) / 100.0).max(0.20);
            let uptime = (5.0 * dur_mult / 10.0).clamp(0.0, 1.0);
            let tag_note = if uptime < 0.995 {
                format!("Lv.{} · 覆蓋率 {:.0}%", eff_def_lv, uptime * 100.0)
            } else {
                format!("Lv.{} · 常駐", eff_def_lv)
            };
            // 1. 寒冰盾（物理減傷：Lv.1–21 = 13.0 + 0.8*lv，Lv.22+ = 29.8 + 0.3*(lv-21)）
            let frost_dr = (if lv <= 21.0 { 13.0 + 0.8 * lv } else { 29.8 + 0.3 * (lv - 21.0) }) * uptime;
            collect_text_block(
                &mut agg,
                &format!("額外 -{:.1}% 受到的物理傷害", frost_dr),
                &format!("盾牌座星耀:寒冰盾 ({})", tag_note),
                &skill,
                include_unverified,
            );
            agg.empower_triggers.push(TriggerEffectSnapshot {
                source: "盾牌座星耀".to_string(),
                name: "寒冰盾".to_string(),
                level: eff_def_lv,
                uptime_pct: uptime * 100.0,
                effect_summary: format!("額外 -{:.1}% 物理受傷", frost_dr),
                active: true,
                inactive_reason: None,
            });
            // 2. 緩衝防禦（物理與元素減傷：Lv.20 = 12%）
            let buf_dr = ((12.0 + 0.2 * (lv - 20.0)).max(6.0)) * uptime;
            collect_text_block(
                &mut agg,
                &format!("額外 -{:.1}% 受到的物理傷害\n額外 -{:.1}% 受到的元素傷害", buf_dr, buf_dr),
                &format!("盾牌座星耀:緩衝防禦 ({})", tag_note),
                &skill,
                include_unverified,
            );
            agg.empower_triggers.push(TriggerEffectSnapshot {
                source: "盾牌座星耀".to_string(),
                name: "緩衝防禦".to_string(),
                level: eff_def_lv,
                uptime_pct: uptime * 100.0,
                effect_summary: format!("物/元受傷 -{:.1}%", buf_dr),
                active: true,
                inactive_reason: None,
            });
            // 3. 痛覺延遲（受傷緩衝：Lv.20 = +21%）
            let pain_buf = ((21.0 + 0.5 * (lv - 20.0)).max(10.0)) * uptime;
            collect_text_block(
                &mut agg,
                &format!("+{:.1}% 受傷緩衝", pain_buf),
                &format!("盾牌座星耀:痛覺延遲 ({})", tag_note),
                &skill,
                include_unverified,
            );
            agg.empower_triggers.push(TriggerEffectSnapshot {
                source: "盾牌座星耀".to_string(),
                name: "痛覺延遲".to_string(),
                level: eff_def_lv,
                uptime_pct: uptime * 100.0,
                effect_summary: format!("+{:.1}% 受傷緩衝", pain_buf),
                active: true,
                inactive_reason: None,
            });
            // 4. 烈火神盾（攻擊與法術格擋率：Lv.20 = +27.5%）
            let fire_blk = ((27.5 + 0.5 * (lv - 20.0)).max(15.0)) * uptime;
            collect_text_block(
                &mut agg,
                &format!("+{:.1}% 攻擊格擋率\n+{:.1}% 法術格擋率", fire_blk, fire_blk),
                &format!("盾牌座星耀:烈火神盾 ({})", tag_note),
                &skill,
                include_unverified,
            );
            agg.empower_triggers.push(TriggerEffectSnapshot {
                source: "盾牌座星耀".to_string(),
                name: "烈火神盾".to_string(),
                level: eff_def_lv,
                uptime_pct: uptime * 100.0,
                effect_summary: format!("攻/法格擋 +{:.1}%", fire_blk),
                active: true,
                inactive_reason: None,
            });
        }
    }

    // (3c) 模組化技能隨機詞綴（協定「使自身和友軍」增益）與專屬華貴/崇高輔助對召喚者的加成
    for s in &ctx.active_skills {
        if s.enabled {
            for sup in s.supports.iter().flatten() {
                if !sup.desc.is_empty() {
                    let src = format!("輔助:{}:{}", s.name, sup.name);
                    collect_status_effects(&mut agg, &sup.desc, &src);
                }
            }
        }
        if !s.is_modular_skill() {
            continue;
        }
        for affix_name in &s.modular_affixes {
            if let Some(def) = find_modular_affix(affix_name) {
                if !def.player_calc_mod.is_empty() {
                    let src_lbl = format!("模組詞綴:{}:{}", s.name, def.name);
                    collect_text_block(&mut agg, def.player_calc_mod, &src_lbl, &skill, include_unverified);
                }
            }
        }
        for sup in s.supports.iter().flatten() {
            if sup.name.contains("模組化：解耦") {
                // TLIDB SS14：召喚物至少存在 1 個時，召喚者額外傷害（T2 -6~-2% / T1 +1~3% / T0 +4~6%）
                // 相容舊暫存檔若誤存 -98.8%，自動回退至 T1 滿 Roll +3.0%
                let val = if (-6.0..=6.0).contains(&sup.more_pct) {
                    sup.more_pct
                } else {
                    3.0
                };
                if val.abs() > 1e-4 {
                    let src_lbl = format!("模組化輔助:{}:{}", s.name, sup.name);
                    let mod_str = format!("額外 {:+.1}% 傷害", val);
                    collect_text_block(&mut agg, &mod_str, &src_lbl, &skill, include_unverified);
                }
            } else if sup.name.contains("模組化：分擔") {
                // TLIDB SS14：召喚物至少存在 1 個時，受到的傷害轉移至召喚物（T2 3.0~3.5% / T1 4.0~4.5% / T0 5.0~6.0%）
                let transfer_pct = if (3.0..=6.0).contains(&sup.more_pct) {
                    sup.more_pct
                } else {
                    4.5
                };
                let src_lbl = format!("模組化輔助:{}:{}", s.name, sup.name);
                let mod_str = format!("受到的傷害額外 -{:.1}%", transfer_pct);
                collect_text_block(&mut agg, &mod_str, &src_lbl, &skill, include_unverified);
            }
        }
    }

    // 6b. 掃描裝備/天賦/追憶/自訂詞條中的動態光環效果詞綴：
    //   (a) 獨行者之靴等：「每 +3% 魔力封印補償, +2% 光環效果」/ 侵蝕「每 +1% 魔力封印補償, +1% 光環效果」
    //   (b) 特定光環效果：「+(20–30)% 法術增幅光環效果」「+120% 狂猛光環效果」等
    //   (c) 裝備賦予免費光環：「你擁有 20 級精密 法術增幅」「你擁有 (25–30) 級精密 暴虐」等
    let mut specific_aura_effs: Vec<(String, f64)> = Vec::new();
    // (光環資料, 固定等級) — 遊戲規則：「你擁有 X 級…」屬於固定等級，不吃技能等級加成
    let mut granted_auras: Vec<(&'static crate::tlidb_skills::PassiveSkillEntry, u32)> = Vec::new();
    {
        let mut spec_map = std::collections::HashMap::<String, f64>::new();
        let mut spec_seal_comp_map = std::collections::HashMap::<String, f64>::new();
        let mut has_lich_dirge = false;

        for block in &all_active_texts {
            if crate::effects::is_lich_dirge_aura_bonus(block) {
                has_lich_dirge = true;
            }
            for seg in block.split(|c| c == '；' || c == ';' || c == '\n') {
                let seg = seg.trim();
                if seg.is_empty() {
                    continue;
                }
                if let Some((step, gain)) = crate::effects::parse_comp_to_aura_ratio(seg) {
                    if step > 0.0 && agg.sealed_mana_comp_pct > 0.0 {
                        let stacks = (agg.sealed_mana_comp_pct / step).floor();
                        let bonus = stacks * gain;
                        if bonus.abs() > 1e-6 {
                            let sealed_comp_pct = agg.sealed_mana_comp_pct;
                            agg.aura_effect_pct += bonus;
                            push_stat_src(
                                &mut agg,
                                "光環效果",
                                "動態縮放:魔力封印補償",
                                seg,
                                format!(
                                    "+{:.1}% (封印補償 {:.0}% ÷ {:.0}% × {:.0}%)",
                                    bonus, sealed_comp_pct, step, gain
                                ),
                            );
                        }
                    }
                }
                crate::effects::scan_specific_aura_effects(seg, &mut spec_map);
                crate::effects::scan_specific_aura_seal_comp(seg, &mut spec_seal_comp_map);
                for (raw_name, lv, _is_cond) in crate::effects::extract_granted_auras(seg) {
                    let norm = raw_name.replace(' ', "");
                    if let Some(entry) = crate::tlidb_skills::FULL_PASSIVE_SKILLS
                        .iter()
                        .find(|e| e.name == raw_name || e.name.replace(' ', "") == norm)
                    {
                        if let Some(existing) = granted_auras.iter_mut().find(|(g, _)| g.name == entry.name) {
                            existing.1 = existing.1.max(lv);
                        } else {
                            granted_auras.push((entry, lv));
                        }
                    }
                }
            }
        }
        for (k, v) in spec_map {
            specific_aura_effs.push((k, v));
        }
        if has_lich_dirge {
            let non_exc_sup_count = ctx
                .passive_skills
                .iter()
                .filter(|p| p.enabled)
                .flat_map(|p| p.supports.iter().flatten())
                .filter(|s| {
                    !s.name.contains("觸媒")
                        && !s.name.contains("華貴")
                        && !s.name.contains("崇高")
                })
                .count()
                + ctx
                    .main_skill
                    .support_names
                    .iter()
                    .filter(|n| {
                        !n.contains("觸媒") && !n.contains("華貴") && !n.contains("崇高")
                    })
                    .count();
            let lich_bonus = ((non_exc_sup_count as f64) * 2.0).min(50.0);
            if lich_bonus > 0.0 {
                agg.aura_effect_pct += lich_bonus;
                push_stat_src(
                    &mut agg,
                    "光環效果",
                    "巫妖的悼言",
                    &format!("每裝備 1 個非專屬輔助技能 +2%（{} 個，上限 50%）", non_exc_sup_count),
                    format!("+{:.0}%", lich_bonus),
                );
            }
        }
        let _ = spec_seal_comp_map;
    }

    // 7. Passive / Aura Skills (with Sealed Mana / Life Compensation & Aura Effect)
    let mut total_sealed_mana_pct = 0.0_f64;
    let mut total_sealed_life_pct = 0.0_f64;
    let mut aura_statuses: Vec<PassiveAuraStatus> = Vec::new();

    // 裝備/詞綴直接封印魔力（零 Regex，支援 `(1–5)%` 範圍與 100% clamp）
    {
        let global_comp = agg.sealed_mana_comp_pct / 100.0;
        for block in &all_active_texts {
            for seg in block.split(|c| c == '；' || c == ';' || c == '\n') {
                let seg = seg.trim();
                let base_pct = crate::effects::scan_sealed_mana_pct(seg);
                if base_pct > 0.0 {
                    let actual = base_pct / (1.0 + global_comp).max(0.05);
                    total_sealed_mana_pct = (total_sealed_mana_pct + actual).min(100.0);
                    push_stat_src(
                        &mut agg,
                        "已封印魔力",
                        "裝備/詞綴",
                        seg,
                        format!("{:.1}%", actual),
                    );
                }
            }
        }
    }

    let slot_enabled_aura_count: usize = ctx
        .passive_skills
        .iter()
        .filter(|p| p.enabled && !p.name.trim().is_empty())
        .count();
    let extra_granted_aura_count: usize = granted_auras
        .iter()
        .filter(|(g, _)| {
            !ctx.passive_skills
                .iter()
                .any(|p| p.enabled && p.name.trim() == g.name)
        })
        .count();
    let enabled_aura_count = slot_enabled_aura_count + extra_granted_aura_count;

    // 修復舊版過度縮放：絕不將秒數、米數、層數、等級、固定上限誤乘光環倍率
    let scale_aura_text = |raw: &str, mult: f64| -> String {
        if (mult - 1.0).abs() < 1e-4 {
            return raw.to_string();
        }
        raw.split(|c| c == '；' || c == ';' || c == '\n')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|seg| {
                if seg.contains("不受光環效果影響") {
                    seg.to_string()
                } else {
                    crate::effects::scale_aura_stat_numbers(seg, mult)
                }
            })
            .collect::<Vec<_>>()
            .join("；")
    };

    // 偵測「輔助技能魔力倍率固定為 X%」（如 巫妖·獨闢蹊徑 95%、巫妖的悼言 88%，零 Regex）
    let fixed_support_mana_mult: Option<(f64, String)> = {
        let mut best: Option<(f64, String)> = None;
        for block in &all_active_texts {
            if let Some(pct) = crate::effects::parse_fixed_support_mana_mult_pct(block) {
                if pct > 0.0 {
                    let mult = pct / 100.0;
                    let label = if block.contains("巫妖的悼言") {
                        format!("巫妖的悼言 固定 {:.0}%", pct)
                    } else if block.contains("獨闢蹊徑") || block.contains("独辟蹊径") {
                        format!("獨闢蹊徑 固定 {:.0}%", pct)
                    } else {
                        format!("固定 {:.0}%", pct)
                    };
                    if best.as_ref().map(|(m, _)| mult < *m).unwrap_or(true) {
                        best = Some((mult, label));
                    }
                }
            }
        }
        best
    };

    for passive in &ctx.passive_skills {
        let pname = passive.name.trim();
        if pname.is_empty() {
            continue;
        }
        let passive_entry = crate::tlidb_skills::FULL_PASSIVE_SKILLS
            .iter()
            .find(|e| e.name == pname);
        let base_seal_pct = passive_entry.map(|e| e.seal_mana_pct).unwrap_or(0.0);
        let ptags = passive_entry.map(|e| e.tags).unwrap_or("");

        let mut passive_lv_bonus = agg.skill_lv_all + agg.skill_lv_passive;
        if ptags.contains("法術") {
            passive_lv_bonus += agg.skill_lv_spell;
        }
        if ptags.contains("攻擊") {
            passive_lv_bonus += agg.skill_lv_attack;
        }
        if ptags.contains("投射物") {
            passive_lv_bonus += agg.skill_lv_proj;
        }
        if ptags.contains("物理") {
            passive_lv_bonus += agg.skill_lv_phys;
        }
        if ptags.contains("腐蝕") {
            passive_lv_bonus += agg.skill_lv_erosion;
        }
        // 三聖真言/神諭僅阻斷冰冷/閃電/火焰元素技能等級加成，不影響全部/被動/法術/物理/腐蝕等標籤
        if agg.three_saints_mantra_tier == 0 {
            let mut elem_bonus = 0_i32;
            if ptags.contains("火焰") {
                elem_bonus = elem_bonus.max(agg.elem_skill_lv_fire);
            }
            if ptags.contains("冰冷") {
                elem_bonus = elem_bonus.max(agg.elem_skill_lv_cold);
            }
            if ptags.contains("閃電") {
                elem_bonus = elem_bonus.max(agg.elem_skill_lv_lightning);
            }
            passive_lv_bonus += elem_bonus;
        }
        let base_level = passive.level.clamp(1, 30);
        let effective_level = ((base_level as i32) + passive_lv_bonus).clamp(1, 60) as u32;
        let passive_lv_scale = (1.0 + 0.03 * ((effective_level as f64) - 20.0)).max(0.25);

        let mut local_comp = 0.0_f64;
        let mut more_comp_mult = 1.0_f64;
        let mut is_life_seal = false;
        let mut local_aura_eff_pct = 0.0_f64;
        let mut cost_mult = 1.0_f64;
        let mut sup_count: usize = 0;

        for sup in passive.supports.iter().flatten() {
            sup_count += 1;
            let sup_tags = FULL_SUPPORT_SKILLS
                .iter()
                .find(|s| s.name == sup.name)
                .map(|s| s.tags)
                .unwrap_or("");
            let sup_lv_bonus = compute_support_skill_level_bonus(sup_tags, &agg);
            let eff_sup_lv = ((sup.level as i32) + sup_lv_bonus).clamp(1, 60) as u32;
            let params = support_level_seal_and_aura_params(
                &sup.name,
                eff_sup_lv,
                &sup.desc,
                enabled_aura_count,
            );
            if params.is_life_seal {
                is_life_seal = true;
            }
            local_comp += params.local_comp;
            more_comp_mult *= params.more_comp_mult;
            local_aura_eff_pct += params.local_aura_eff_pct;
            if let Some((fixed_m, _)) = &fixed_support_mana_mult {
                cost_mult *= *fixed_m;
            } else {
                cost_mult *= params.cost_mult;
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

        if passive.enabled && base_seal_pct > 0.0 {
            let key = if is_life_seal { "已封印生命" } else { "已封印魔力" };
            let mut detail_parts = vec![format!("基礎封印 {:.1}%", base_seal_pct)];
            let total_comp_pct = (global_comp + local_comp) * 100.0;
            if total_comp_pct.abs() > 1e-4 {
                if local_comp.abs() > 1e-4 {
                    detail_parts.push(format!(
                        "補償 {:+.1}% (全域 {:+.1}% + 局部 {:+.1}%)",
                        total_comp_pct,
                        global_comp * 100.0,
                        local_comp * 100.0
                    ));
                } else {
                    detail_parts.push(format!("全域補償 {:+.1}%", global_comp * 100.0));
                }
            }
            if (more_comp_mult - 1.0).abs() > 1e-4 {
                detail_parts.push(format!("額外補償 ×{:.3}", more_comp_mult));
            }
            if (cost_mult - 1.0).abs() > 1e-4 {
                if let Some((_, ref label)) = fixed_support_mana_mult {
                    if sup_count > 0 {
                        detail_parts.push(format!("輔助魔力倍率 ×{:.3} ({} × {} 輔助)", cost_mult, label, sup_count));
                    } else {
                        detail_parts.push(format!("輔助魔力倍率 ×{:.3}", cost_mult));
                    }
                } else {
                    detail_parts.push(format!("輔助魔力倍率 ×{:.3}", cost_mult));
                }
            }
            if is_life_seal {
                detail_parts.push("封印轉化".to_string());
            }
            let val_txt = if over_budget {
                format!("{:.1}% (超上限未生效)", actual_seal_pct)
            } else {
                format!("{:.1}%", actual_seal_pct)
            };
            push_stat_src(
                &mut agg,
                key,
                &format!("被動:{}", pname),
                &detail_parts.join(" / "),
                val_txt,
            );
        }

        // 套用特定光環專屬效果（如「+30% 法術增幅光環效果」）
        let pname_nospace = pname.replace(' ', "");
        for (kw, v) in &specific_aura_effs {
            if pname_nospace.contains(kw.as_str()) {
                local_aura_eff_pct += *v;
            }
        }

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
            base_level,
            level_bonus: passive_lv_bonus,
            effective_level,
        });

        let raw_aura_text = if !passive.passive_raw_text.trim().is_empty() {
            passive.passive_raw_text.as_str()
        } else {
            passive_entry.map(|e| e.default_mod_text).unwrap_or("")
        };
        if active && !raw_aura_text.trim().is_empty() {
            let combined_mult = aura_effect_mult * passive_lv_scale;
            let label = if (aura_effect_mult - 1.0).abs() > 1e-4 || effective_level != 20 {
                format!("被動:{} (Lv.{}, 光環×{:.2})", pname, effective_level, aura_effect_mult)
            } else {
                format!("被動:{}", pname)
            };
            let scaled_text = scale_aura_text(raw_aura_text, combined_mult);
            collect_text_block(&mut agg, &scaled_text, &label, &skill, include_unverified);
        }
    }

    // 7b. 裝備賦予的免費光環（例如獨行者之靴「你擁有 20 級精密 法術增幅」），免封印、吃光環效果倍率，但「擁有」類維持固定等級不吃技能等級加成
    for (entry, granted_lv) in &granted_auras {
        let already_in_slots = ctx
            .passive_skills
            .iter()
            .any(|p| p.enabled && p.name.trim() == entry.name);
        if already_in_slots {
            continue;
        }
        let mut local_aura_eff_pct = 0.0_f64;
        let ename_nospace = entry.name.replace(' ', "");
        for (kw, v) in &specific_aura_effs {
            if ename_nospace.contains(kw.as_str()) {
                local_aura_eff_pct += *v;
            }
        }
        let aura_effect_mult = (1.0 + (agg.aura_effect_pct + local_aura_eff_pct) / 100.0).max(0.0);
        let fixed_lv = *granted_lv;
        let lv_mult = (1.0 + 0.025 * ((fixed_lv as f64) - 20.0)).max(0.20);
        let combined_mult = aura_effect_mult * lv_mult;
        aura_statuses.push(PassiveAuraStatus {
            name: format!("{} (裝備賦予)", entry.name),
            base_seal_pct: 0.0,
            actual_seal_pct: 0.0,
            is_life_seal: false,
            aura_effect_mult,
            enabled: true,
            active: true,
            over_budget: false,
            base_level: fixed_lv,
            level_bonus: 0,
            effective_level: fixed_lv,
        });
        if !entry.default_mod_text.trim().is_empty() {
            let label = if (aura_effect_mult - 1.0).abs() > 1e-4 {
                format!("裝備光環:{} Lv.{} (光環×{:.2})", entry.name, fixed_lv, aura_effect_mult)
            } else {
                format!("裝備光環:{} Lv.{}", entry.name, fixed_lv)
            };
            let scaled_text = scale_aura_text(entry.default_mod_text, combined_mult);
            collect_text_block(&mut agg, &scaled_text, &label, &skill, include_unverified);
        }
    }

    // 7c. 狩獵之神的悼言：精密疾速獲得額外效果「+120% 攻擊和施法速度」（受精密疾速的光環效果倍率加成）
    if has_hunting_dirge {
        if let Some(haste_aura) = aura_statuses
            .iter()
            .find(|a| a.active && a.name.replace(' ', "").contains("精密疾速"))
        {
            let gain = 120.0 * haste_aura.aura_effect_mult;
            agg.speed_pct += gain;
            agg.attack_speed_inc_pct += gain;
            agg.cast_speed_inc_pct += gain;
            agg.active_affix_count += 1;
            let det = format!(
                "狩獵之神的悼言：精密疾速額外效果 (+120% × 光環×{:.2})",
                haste_aura.aura_effect_mult
            );
            agg.sources.speed.push(BucketSourceItem {
                source: "悼言:狩獵之神".to_string(),
                detail: det.clone(),
                value_text: format!("+{:.1}% 速 (Inc)", gain),
            });
            push_stat_src(
                &mut agg,
                "攻擊與施法速度",
                "悼言:狩獵之神",
                &det,
                format!("+{:.1}% (Inc)", gain),
            );
        }
    }

    BuildInputs {
        skill,
        agg,
        offhand_locked,
        board_eval,
        pact_eval,
        talent_eval,
        granted_supports,
        all_active_texts,
        blessing_sys,
        fervor_sys,
        linkage_eval,
        ranger_dirge_aggression_active,
        trait_levels,
        final_elixir_inc_pct,
        final_elixir_more_mult,
        has_pharmacology,
        final_elixir_mult,
        elixir_bottle_moon_active,
        total_sealed_mana_pct,
        total_sealed_life_pct,
        aura_statuses,
    }
}

fn compute_phase_a_attributes(ctx: &BuildContext, inp: &mut BuildInputs) -> PhaseAOutput {
    let skill = &inp.skill;
    let mut agg = std::mem::take(&mut inp.agg);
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

    // 依角色最終力量/敏捷/智慧套用所有動態縮放詞綴（「每 10 點力量...」等）
    apply_scaling_lines(&mut agg, final_str, final_dex, final_int, &skill);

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
    let main_attr_more_pct = if agg.no_main_attr_more {
        0.0
    } else if agg.dirge_knowledge {
        let min_attr = final_str.min(final_dex).min(final_int).max(0.0);
        let bonus = ((min_attr / 3.0).floor() * 2.0).clamp(0.0, 80.0);
        let eq_count = [final_str, final_dex, final_int]
            .iter()
            .filter(|v| (**v - min_attr).abs() < 0.5)
            .count();
        let total_mult = (1.0 + bonus / 100.0).powi(eq_count as i32);
        let eq_more = (total_mult - 1.0) * 100.0;
        if eq_more > 0.001 {
            let det = format!("最低屬性 {:.0} ÷ 3 × 2% = +{:.0}%（上限 80%，相等 {} 項疊乘）", min_attr, bonus, eq_count);
            let val = format!("×{:.3} (+{:.1}%)", total_mult, eq_more);
            agg.sources.more.push(BucketSourceItem {
                source: "知識之神的悼言".to_string(),
                detail: det.clone(),
                value_text: val.clone(),
            });
            push_stat_src(&mut agg, "主屬性增傷 (More)", "知識之神的悼言", &det, val);
        }
        eq_more
    } else {
        let v = main_attr_sum * 0.5;
        if v > 0.001 {
            let src = format!("主屬性({})", main_attr_label);
            let det = format!("主屬性總和 {:.0} × 0.5%（編年史疊乘規則）", main_attr_sum);
            let val = format!("×{:.3} (+{:.1}%)", 1.0 + v / 100.0, v);
            agg.sources.more.push(BucketSourceItem {
                source: src.clone(),
                detail: det.clone(),
                value_text: val.clone(),
            });
            push_stat_src(&mut agg, "主屬性增傷 (More)", &src, &det, val);
        }
        v
    };

    inp.agg = agg;
    PhaseAOutput {
        final_str,
        final_dex,
        final_int,
        main_attr_label,
        main_attr_more_pct,
    }
}

fn compute_phase_b_base_damage(ctx: &BuildContext, inp: &mut BuildInputs) -> PhaseBOutput {
    let skill = &inp.skill;
    let mut agg = std::mem::take(&mut inp.agg);
    let offhand_locked = inp.offhand_locked;
    let talent_eval = &inp.talent_eval;
    let pact_eval = &inp.pact_eval;
    let _ = pact_eval;
    let board_eval = &inp.board_eval;
    let all_active_texts = std::mem::take(&mut inp.all_active_texts);
    let total_sealed_mana_pct = inp.total_sealed_mana_pct;
    let total_sealed_life_pct = inp.total_sealed_life_pct;
    // =========================================================================
    // B. 5 元素基礎點傷 + 傷害轉化（物理→閃電→冰冷→火焰→腐蝕）+ 額外獲得屬性傷害
    // =========================================================================
    // 三聖真言 / 三聖神諭：僅阻斷冰冷、閃電、火焰元素技能等級；法術/核心/全部/主動/投射物等技能等級仍照常生效
    let three_saints_blocked_elem_levels =
        if agg.three_saints_mantra_tier > 0 && agg.elem_skill_lv_applied_to_main != 0 {
            let blocked = agg.elem_skill_lv_applied_to_main;
            agg.skill_level_bonus -= blocked;
            push_stat_src(
                &mut agg,
                "技能等級",
                "三聖",
                "冰冷/閃電/火焰技能等級已轉化為元素法術額外傷害，不再提供技能等級加成",
                format!("{:+} 等", -blocked),
            );
            blocked
        } else {
            0
        };
    // 動態「每封印 X% 生命/魔力，+Y ...技能等級」（由 `effects::scaling::parse_scaling_rule` 驅動，嚴格區分百分比與絕對值）
    // 須於主技能有效等級計算前結算，讓主技能超 20 級額外傷害 (More) 與面板等級同步生效
    {
        let existing_lines = std::mem::take(&mut agg.scaling_lines);
        let mut remaining_lines = Vec::with_capacity(existing_lines.len());
        for (src, line, scale_factor) in existing_lines {
            if let Some(rule) = crate::effects::parse_scaling_rule(&line) {
                if let crate::effects::ScalingKind::PerSeal {
                    resource,
                    unit: crate::effects::SealUnit::Percent,
                    step,
                } = rule.kind
                {
                    if rule.effect_text.contains("技能等級") {
                        if rule.requires_full_mana && total_sealed_mana_pct > 0.05 {
                            push_stat_src(
                                &mut agg,
                                "技能等級",
                                &src,
                                &format!(
                                    "{}（未滿魔：魔力封印 {:.1}% → 未觸發）",
                                    rule.raw_text, total_sealed_mana_pct
                                ),
                                "+0 等".to_string(),
                            );
                            continue;
                        }
                        let lv_per_stack: i32 = rule
                            .effect_text
                            .trim_start_matches('+')
                            .chars()
                            .take_while(|c| c.is_ascii_digit())
                            .collect::<String>()
                            .parse()
                            .unwrap_or(0);
                        let sealed_val = match resource {
                            crate::effects::SealResource::Life => total_sealed_life_pct,
                            crate::effects::SealResource::Mana => total_sealed_mana_pct,
                        };
                        let kind = match resource {
                            crate::effects::SealResource::Life => "生命",
                            crate::effects::SealResource::Mana => "魔力",
                        };
                        let stacks = (sealed_val / step).floor() as i32;
                        let bonus =
                            ((stacks as f64) * (lv_per_stack as f64) * scale_factor).round() as i32;
                        if bonus != 0 {
                            let eff = &rule.effect_text;
                            let applies_to_main = if eff.contains("全部")
                                || eff.contains("主動")
                                || eff.contains("核心")
                            {
                                if eff.contains("全部") {
                                    agg.skill_lv_all += bonus;
                                } else if eff.contains("主動") {
                                    agg.skill_lv_active += bonus;
                                } else {
                                    agg.skill_lv_core += bonus;
                                }
                                true
                            } else if eff.contains("被動") {
                                agg.skill_lv_passive += bonus;
                                false
                            } else if eff.contains("輔助") {
                                agg.skill_lv_support += bonus;
                                false
                            } else if eff.contains("法術") {
                                agg.skill_lv_spell += bonus;
                                skill.is_spell
                            } else if eff.contains("攻擊") {
                                agg.skill_lv_attack += bonus;
                                !skill.is_spell
                            } else if eff.contains("投射物") {
                                agg.skill_lv_proj += bonus;
                                skill.has_proj
                            } else if eff.contains("物理") {
                                agg.skill_lv_phys += bonus;
                                skill.primary_elem == ElemIdx::Phys
                            } else if eff.contains("腐蝕") {
                                agg.skill_lv_erosion += bonus;
                                skill.primary_elem == ElemIdx::Erosion
                            } else if eff.contains("火焰") {
                                skill.primary_elem == ElemIdx::Fire
                            } else if eff.contains("冰冷") {
                                skill.primary_elem == ElemIdx::Cold
                            } else if eff.contains("閃電") {
                                skill.primary_elem == ElemIdx::Lightning
                            } else {
                                agg.skill_lv_all += bonus;
                                true
                            };
                            if applies_to_main {
                                agg.skill_level_bonus += bonus;
                            }
                            agg.active_affix_count += 1;
                            push_stat_src(
                                &mut agg,
                                "技能等級",
                                &src,
                                &format!(
                                    "{}（封印{} {:.1}% / {:.0}% = {} 層）",
                                    rule.raw_text, kind, sealed_val, step, stacks
                                ),
                                format!("{:+} 等", bonus),
                            );
                        }
                        continue;
                    }
                }
            }
            remaining_lines.push((src, line, scale_factor));
        }
        agg.scaling_lines = remaining_lines;
    }

    let main_skill_base_level = ctx.main_skill.level.clamp(1, 30);
    let main_skill_effective_level =
        ((main_skill_base_level as i32) + agg.skill_level_bonus).clamp(1, 60) as u32;
    // 官方 TLIDB（Skill_Level）規則：
    // 1. 技能等級超過 20 級後，技能基礎傷害（點傷）與點傷效用不再變化（怒火狂飆全程不隨等級提升基礎傷害）。
    // 2. 超過 20 級改為進 More（額外傷害，疊乘）：21–30 級每級額外 +10%（×1.10），31 級及以上每級額外 +8%（×1.08）。
    let sub20_flat_mult = if main_skill_effective_level < 20 && ctx.main_skill.name != "怒火狂飆" {
        (0.25 + 0.75 * ((main_skill_effective_level.saturating_sub(1)) as f64 / 19.0))
            .clamp(0.25, 1.0)
    } else {
        1.0
    };
    let over20_tier1 = main_skill_effective_level.min(30).saturating_sub(20);
    let over20_tier2 = main_skill_effective_level.saturating_sub(30);
    let skill_over20_more_factor =
        1.10_f64.powi(over20_tier1 as i32) * 1.08_f64.powi(over20_tier2 as i32);
    let effective_added_dmg_eff = ctx.main_skill.added_damage_effectiveness;
    let skill_flat_min = ctx.main_skill.base_flat_min * sub20_flat_mult;
    let skill_flat_max = ctx.main_skill.base_flat_max * sub20_flat_mult;
    let skill_flat_avg = (skill_flat_min + skill_flat_max) / 2.0;
    let baseline_added_min = ctx.baseline.flat_damage_min * effective_added_dmg_eff;
    let baseline_added_max = ctx.baseline.flat_damage_max * effective_added_dmg_eff;
    let baseline_added_avg = (baseline_added_min + baseline_added_max) / 2.0;

    let mut raw_elem_min = [0.0_f64; 5];
    let mut raw_elem_max = [0.0_f64; 5];
    raw_elem_min[skill.primary_elem as usize] += skill_flat_min + baseline_added_min;
    raw_elem_max[skill.primary_elem as usize] += skill_flat_max + baseline_added_max;

    let mut total_added_flat_avg = baseline_added_avg;
    for e in ElemIdx::ALL {
        let (mn, mx) = agg.added_flat[e as usize];
        let scaled_mn = mn * effective_added_dmg_eff;
        let scaled_mx = mx * effective_added_dmg_eff;
        raw_elem_min[e as usize] += scaled_mn;
        raw_elem_max[e as usize] += scaled_mx;
        total_added_flat_avg += (scaled_mn + scaled_mx) / 2.0;
    }

    // 盛氣凌人（附加主手武器傷害的 100% 至法術）＋合謀（附加 100% 副手武器傷害至主手武器基礎傷害）
    // ＋高塔序列（額外 +X% 主手武器傷害）＋群魔之手（額外 +X% 副手武器基礎傷害）＋刀鋒行者·合力/斷腕（附加 X% 副手武器傷害至主手武器最終傷害）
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

    // 主副手武器連動（由 `effects::WeaponCrossSlotBonuses` 統一掃描，零 Regex）
    let w_cross = crate::effects::WeaponCrossSlotBonuses::scan(&all_active_texts);
    let main_is_two_handed = ctx
        .equipped
        .get(&GearSlot::WeaponMain)
        .map(|w| w.is_two_handed)
        .unwrap_or(false);
    let mainhand_more_pct = w_cross.mainhand_more_pct
        + if main_is_two_handed {
            w_cross.two_handed_base_more_pct
        } else {
            0.0
        };
    let offhand_more_pct = w_cross.offhand_more_pct;

    let has_conspire = w_cross.has_conspire
        || talent_eval.entries.iter().any(|(src, txt)| {
            crate::effects::text_has_conspire(src) || crate::effects::text_has_conspire(txt)
        })
        || board_eval.active_entries.iter().any(|e| {
            crate::effects::text_has_conspire(&e.display_text)
                || crate::effects::text_has_conspire(&e.source_label)
        })
        || ctx.slates.iter().filter(|s| s.enabled).any(|s| {
            s.affixes
                .iter()
                .any(|a| crate::effects::text_has_conspire(&a.raw_text))
        });

    let has_together_60 = w_cross.has_together
        || talent_eval.entries.iter().any(|(src, txt)| {
            src.ends_with("合力") || src.contains("·合力") || crate::effects::text_has_together(txt)
        })
        || board_eval.active_entries.iter().any(|e| {
            e.talent_id.as_deref() == Some("core_hunting_297")
                || e.source_label.contains("合力")
                || crate::effects::text_has_together(&e.display_text)
        })
        || ctx.slates.iter().filter(|s| s.enabled).any(|s| {
            s.affixes
                .iter()
                .any(|a| crate::effects::text_has_together(&a.raw_text))
        });

    // 修正舊版誤殺不詳饋贈侵蝕上限 60% 的問題：合力與裝備詞條皆正常加總
    let together_final_pct =
        (if has_together_60 { 60.0 } else { 0.0 }) + w_cross.offhand_to_final_pct;

    // 攻擊技能基礎傷害：依 Q1 決策，mainhand_more_pct / two_handed_base_more_pct 僅放大主手武器本地基礎傷害
    // （不再錯進全域 agg.more_mods 放大飾品/技能附加點傷），與武器面板與法術盛氣凌人分支一致！
    if !ctx.main_skill.is_spell {
        if let Some(main_w) = ctx.equipped.get(&GearSlot::WeaponMain) {
            let (mut main_dmg, main_detail) = compute_weapon_damage(main_w, mainhand_more_pct);
            if w_cross.mainhand_added_phys.0 > 0.0 || w_cross.mainhand_added_phys.1 > 0.0 {
                let mh_mult = (1.0 + mainhand_more_pct / 100.0).max(0.0);
                main_dmg[ElemIdx::Phys as usize].0 += w_cross.mainhand_added_phys.0 * mh_mult;
                main_dmg[ElemIdx::Phys as usize].1 += w_cross.mainhand_added_phys.1 * mh_mult;
            }
            let off_computed = if !offhand_locked {
                ctx.equipped
                    .get(&GearSlot::WeaponOff)
                    .map(|off_w| compute_weapon_damage(off_w, offhand_more_pct))
                    .filter(|(d, _)| d.iter().any(|&(mn, mx)| mn > 0.0 || mx > 0.0))
            } else {
                None
            };
            let mut note_parts: Vec<String> = Vec::new();
            if mainhand_more_pct.abs() > 1e-6 {
                note_parts.push(format!("主手/雙手基礎 {:+.1}%", mainhand_more_pct));
            }
            if has_conspire {
                if let Some((off_dmg, off_detail)) = &off_computed {
                    let (mut main_base, main_local_pct, _) = compute_weapon_base_and_local_pct(main_w);
                    let mh_mult = (1.0 + mainhand_more_pct / 100.0).max(0.0);
                    for i in 0..5 {
                        main_base[i].0 += off_dmg[i].0;
                        main_base[i].1 += off_dmg[i].1;
                        let scale = (1.0 + main_local_pct[i] / 100.0).max(0.0) * mh_mult;
                        main_dmg[i].0 = main_base[i].0 * scale;
                        main_dmg[i].1 = main_base[i].1 * scale;
                    }
                    if w_cross.mainhand_added_phys.0 > 0.0 || w_cross.mainhand_added_phys.1 > 0.0 {
                        main_dmg[ElemIdx::Phys as usize].0 += w_cross.mainhand_added_phys.0 * mh_mult;
                        main_dmg[ElemIdx::Phys as usize].1 += w_cross.mainhand_added_phys.1 * mh_mult;
                    }
                    note_parts.push(format!("合謀 +100% 副手至基礎 {}", off_detail));
                }
            }
            if together_final_pct > 0.0 {
                if let Some((off_dmg, off_detail)) = &off_computed {
                    let ratio = together_final_pct / 100.0;
                    for i in 0..5 {
                        main_dmg[i].0 += off_dmg[i].0 * ratio;
                        main_dmg[i].1 += off_dmg[i].1 * ratio;
                    }
                    note_parts.push(format!("合力/不詳饋贈 +{:.0}% 副手至最終 {}", together_final_pct, off_detail));
                }
            } else if !has_conspire {
                // 常規雙持武器輪替攻擊：取主副手武器平均傷害（若副手為盾牌則 off_computed 為 None，不影響主手）
                if let Some((off_dmg, off_detail)) = &off_computed {
                    for i in 0..5 {
                        main_dmg[i].0 = (main_dmg[i].0 + off_dmg[i].0) * 0.5;
                        main_dmg[i].1 = (main_dmg[i].1 + off_dmg[i].1) * 0.5;
                    }
                    note_parts.push(format!("雙持輪替均攤 {}", off_detail));
                }
            }
            let mut weapon_flat_avg = 0.0_f64;
            for e in ElemIdx::ALL {
                let (mn, mx) = main_dmg[e as usize];
                if mn > 0.0 || mx > 0.0 {
                    let scaled_mn = mn * effective_added_dmg_eff;
                    let scaled_mx = mx * effective_added_dmg_eff;
                    raw_elem_min[e as usize] += scaled_mn;
                    raw_elem_max[e as usize] += scaled_mx;
                    weapon_flat_avg += (scaled_mn + scaled_mx) / 2.0;
                }
            }
            if weapon_flat_avg > 0.0 {
                total_added_flat_avg += weapon_flat_avg;
                let extra_note = if note_parts.is_empty() {
                    String::new()
                } else {
                    format!(" + {}", note_parts.join(" + "))
                };
                agg.sources.flat.push(BucketSourceItem {
                    source: "武器基礎傷害".to_string(),
                    detail: format!("{main_detail}{extra_note} × 技能倍率 {:.0}%", effective_added_dmg_eff * 100.0),
                    value_text: format!("均值 +{weapon_flat_avg:.1}"),
                });
            }
        }
    }

    if ctx.main_skill.is_spell && has_towering_presence {
        if let Some(main_w) = ctx.equipped.get(&GearSlot::WeaponMain) {
            let (mut main_dmg, main_detail) = compute_weapon_damage(main_w, 0.0);
            let off_computed = if (has_conspire || together_final_pct > 0.0) && !offhand_locked {
                ctx.equipped
                    .get(&GearSlot::WeaponOff)
                    .map(|off_w| compute_weapon_damage(off_w, offhand_more_pct))
            } else {
                None
            };

            let mut note_parts: Vec<String> = Vec::new();
            // 1) 合謀：副手傷害先併入主手基礎點傷池，再一起吃主手的「該裝備%物理/元素/腐蝕傷害」（先於主手額外倍率）
            if has_conspire {
                if let Some((off_dmg, off_detail)) = &off_computed {
                    let (mut main_base, main_local_pct, _) = compute_weapon_base_and_local_pct(main_w);
                    for i in 0..5 {
                        main_base[i].0 += off_dmg[i].0;
                        main_base[i].1 += off_dmg[i].1;
                        let scale = (1.0 + main_local_pct[i] / 100.0).max(0.0);
                        main_dmg[i].0 = main_base[i].0 * scale;
                        main_dmg[i].1 = main_base[i].1 * scale;
                    }
                    note_parts.push(format!("合謀 +100% 副手至基礎(再吃主手%) {}", off_detail));
                }
            }
            // 2) 高塔序列/裝備：額外 +X% 主手武器傷害
            if mainhand_more_pct.abs() > 1e-6 {
                let mh_mult = (1.0 + mainhand_more_pct / 100.0).max(0.0);
                for i in 0..5 {
                    main_dmg[i].0 *= mh_mult;
                    main_dmg[i].1 *= mh_mult;
                }
                note_parts.push(format!("額外 {:+.0}% 主手武器傷害", mainhand_more_pct));
            }
            // 3) 合力 / 斷腕：附加 X% 副手武器傷害至主手武器最終傷害（後於主手額外倍率）
            if together_final_pct > 0.0 {
                if let Some((off_dmg, off_detail)) = &off_computed {
                    let ratio = together_final_pct / 100.0;
                    for i in 0..5 {
                        main_dmg[i].0 += off_dmg[i].0 * ratio;
                        main_dmg[i].1 += off_dmg[i].1 * ratio;
                    }
                    note_parts.push(format!("合力 +{:.0}% 副手至最終 {}", together_final_pct, off_detail));
                }
            }

            let mut added_tp_avg = 0.0_f64;
            for e in ElemIdx::ALL {
                let (mn, mx) = main_dmg[e as usize];
                if mn > 0.0 || mx > 0.0 {
                    let scaled_mn = mn * effective_added_dmg_eff;
                    let scaled_mx = mx * effective_added_dmg_eff;
                    raw_elem_min[e as usize] += scaled_mn;
                    raw_elem_max[e as usize] += scaled_mx;
                    added_tp_avg += (scaled_mn + scaled_mx) / 2.0;
                }
            }
            if added_tp_avg > 0.0 {
                total_added_flat_avg += added_tp_avg;
                let extra_note = if note_parts.is_empty() {
                    String::new()
                } else {
                    format!(" + {}", note_parts.join(" + "))
                };
                agg.sources.flat.push(BucketSourceItem {
                    source: "盛氣凌人".to_string(),
                    detail: format!("附加主手武器傷害 100% 至法術：{main_detail}{extra_note}"),
                    value_text: format!("均值 +{added_tp_avg:.1}"),
                });
            }
        }
    }

    // 技能內建 100% 物理轉冰冷（依火炬編年史 TLIDB：碎冰刺擊 100% 物理傷害轉化為冰冷傷害）
    if ctx.main_skill.name.contains("碎冰刺擊") {
        agg.conversions[ElemIdx::Phys as usize][ElemIdx::Cold as usize] =
            agg.conversions[ElemIdx::Phys as usize][ElemIdx::Cold as usize].max(100.0);
    }

    let slices = build_damage_slices(&raw_elem_min, &raw_elem_max, &agg.conversions, &agg.gain_as_extra);
    let base_flat_avg: f64 = slices.iter().map(|(_, _, mn, mx)| (mn + mx) / 2.0).sum();

    inp.agg = agg;
    inp.all_active_texts = all_active_texts;
    PhaseBOutput {
        three_saints_blocked_elem_levels,
        main_skill_base_level,
        main_skill_effective_level,
        over20_tier1,
        over20_tier2,
        skill_over20_more_factor,
        effective_added_dmg_eff,
        skill_flat_avg,
        raw_elem_min,
        raw_elem_max,
        total_added_flat_avg,
        has_towering_presence,
        w_cross,
        main_is_two_handed,
        has_conspire,
        together_final_pct,
        slices,
        base_flat_avg,
    }
}

fn apply_phase_c1_buffs_and_curses(
    ctx: &BuildContext,
    inp: &mut BuildInputs,
    pa: &PhaseAOutput,
    pb: &mut PhaseBOutput,
    include_unverified: bool,
) -> PhaseC1Output {
    let skill = &inp.skill;
    let mut agg = std::mem::take(&mut inp.agg);
    let all_active_texts = std::mem::take(&mut inp.all_active_texts);
    let blessing_sys = &inp.blessing_sys;
    let fervor_sys = &inp.fervor_sys;
    let linkage_eval = &inp.linkage_eval;
    let ranger_dirge_aggression_active = inp.ranger_dirge_aggression_active;
    let main_attr_more_pct = pa.main_attr_more_pct;
    let main_is_two_handed = pb.main_is_two_handed;
    let slices = &mut pb.slices;
    let w_cross = &pb.w_cross;
    let offhand_locked = inp.offhand_locked;
    let has_towering_presence = pb.has_towering_presence;
    let has_conspire = pb.has_conspire;
    let together_final_pct = pb.together_final_pct;
    let d = &ctx.defense;
    let skill_over20_more_factor = pb.skill_over20_more_factor;
    let over20_tier1 = pb.over20_tier1;
    let over20_tier2 = pb.over20_tier2;
    let main_skill_base_level = pb.main_skill_base_level;
    let main_skill_effective_level = pb.main_skill_effective_level;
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
        let sup_name = ctx
            .main_skill
            .support_names
            .get(idx)
            .cloned()
            .unwrap_or_else(|| format!("輔助槽 #{}", idx + 1));
        let sup_tags = FULL_SUPPORT_SKILLS
            .iter()
            .find(|s| s.name == sup_name)
            .map(|s| s.tags)
            .unwrap_or("");
        let is_star_tier_sup = sup_name.contains("（華貴）") || sup_name.contains("（崇高）");
        let sup_lv_bonus = if is_star_tier_sup {
            0
        } else {
            compute_support_skill_level_bonus(sup_tags, &agg)
        };
        // 碎冰刺擊：冰裂（崇高）原預設 81.2% 將「額外 +20% 傷害」與「擊中冰封敵人時，額外 +51% 幻影傷害」合併；
        // 改為拆離：本體與幻影共通吃 +20%，額外 +51% 幻影傷害移至影襲幻影獨立乘區（冰封時觸發），避免重複計算。
        let is_ice_shatter_sublime = sup_name == "碎冰刺擊：冰裂（崇高）" && *m > 25.0;
        let base_m = if is_ice_shatter_sublime { 20.0 } else { *m };
        let eff_m = if sup_lv_bonus != 0 && base_m > 0.0 && !is_ice_shatter_sublime {
            base_m * (1.0 + 0.025 * (sup_lv_bonus as f64)).max(0.20)
        } else {
            base_m
        };
        global_more_factor *= (1.0 + eff_m / 100.0).max(0.0);
        let detail = if is_ice_shatter_sublime {
            "碎冰刺擊：冰裂（崇高）基礎額外 +20.0% 傷害（幻影額外 +51% 移至影襲幻影乘區結算）".to_string()
        } else if sup_lv_bonus != 0 && base_m > 0.0 {
            format!("{} ({:+.1}%，輔助等級 {:+} → {:+.1}%)", sup_name, base_m, sup_lv_bonus, eff_m)
        } else {
            format!("{} ({:+.1}%)", sup_name, eff_m)
        };
        agg.sources.more.push(BucketSourceItem {
            source: format!("輔助技能:{}", sup_name),
            detail,
            value_text: format!("×{:.3}", (1.0 + eff_m / 100.0).max(0.0)),
        });
    }
    if main_skill_effective_level > 20 {
        global_more_factor *= skill_over20_more_factor;
        let detail = if over20_tier2 > 0 {
            format!(
                "超 20 級額外傷害：21–30 級 ({} 級×1.10) × 31 級+ ({} 級×1.08)",
                over20_tier1, over20_tier2
            )
        } else {
            format!("超 20 級額外傷害：21–30 級 ({} 級×1.10)", over20_tier1)
        };
        agg.sources.more.push(BucketSourceItem {
            source: format!(
                "技能等級 (Lv.{}, 基礎 {} {:+})",
                main_skill_effective_level, main_skill_base_level, agg.skill_level_bonus
            ),
            detail,
            value_text: format!(
                "×{:.3} (+{:.1}%)",
                skill_over20_more_factor,
                (skill_over20_more_factor - 1.0) * 100.0
            ),
        });
    }
    if main_attr_more_pct > 0.001 {
        global_more_factor *= 1.0 + main_attr_more_pct / 100.0;
    }

    // =========================================================================
    // C1. 三祝福（聚能/靈動/堅韌）、戰意值、攻擊/法術激進、自動詛咒、督軍悼言與過激進化論
    // =========================================================================
    let focus_blessing_max: i32 = blessing_sys.focus.max_stacks;
    let agility_blessing_max: i32 = blessing_sys.agility.max_stacks;
    let tenacity_blessing_max: i32 = blessing_sys.tenacity.max_stacks;
    let focus_blessing_stacks: i32 = blessing_sys.focus.active_stacks;
    let agility_blessing_stacks: i32 = blessing_sys.agility.active_stacks;
    let tenacity_blessing_stacks: i32 = blessing_sys.tenacity.active_stacks;
    let tenacity_dr_factor: f64 = blessing_sys.tenacity_dr_factor();
    let fervor_rating: f64 = fervor_sys.rating;
    let fervor_effect_pct: f64 = fervor_sys.effect_pct;
    let mut dot_curse_taken_pct: f64 = 0.0;
    let prism_leg_active_max_c1 = ctx.talent_board.max_prism_legendary_active_count();
    let buffs_sys = crate::effects::AggressionQuicknessSystem::evaluate(
        &all_active_texts,
        &crate::effects::BuffsEvalInput {
            is_spell: skill.is_spell,
            fervor_active: fervor_sys.active(),
            agility_active: agility_blessing_stacks > 0,
            agility_at_cap: blessing_sys.agility.is_at_cap(),
            prism_legendary_active_max: prism_leg_active_max_c1,
            ranger_dirge_aggression_active,
            scorching_hot_stacks: ctx.situational_toggles.scorching_hot_stacks,
            recent_consumed_agility_blessing: ctx
                .situational_toggles
                .recent_consumed_agility_blessing,
            on_kill_attack_aggression: ctx.situational_toggles.on_kill_attack_aggression,
            think_thrice_stacks: ctx.situational_toggles.think_thrice_stacks,
            cat_stimulant_at_cap: ctx.situational_toggles.cat_stimulant_at_cap,
            active_entanglement_count: ctx.situational_toggles.active_entanglement_count,
        },
    );
    let curse_elem_weights: [f64; 5] = {
        let mut w = [0.0_f64; 5];
        for (fe, _, mn, mx) in slices.iter() {
            w[*fe as usize] += (mn + mx) * 0.5;
        }
        let sum: f64 = w.iter().sum();
        if sum > 0.0 {
            for v in &mut w {
                *v /= sum;
            }
        }
        w
    };
    let is_dot_focus = skill.tags_display.contains("持續")
        || skill.tags_display.contains("異常")
        || skill.tags_display.contains("凋零")
        || skill.tags_display.contains("點燃")
        || skill.tags_display.contains("創傷");
    let curse_sys = crate::effects::CurseSystem::evaluate(
        &all_active_texts,
        &crate::effects::CurseEvalInput {
            trigger_skill_lv_bonus: agg.skill_lv_all + agg.skill_lv_active + agg.skill_lv_spell,
            primary_elem: skill.primary_elem,
            elem_damage_weights: curse_elem_weights,
            is_dot_focus,
            is_two_handed: main_is_two_handed,
        },
    );
    let auto_curse_notes: Vec<String> = curse_sys.debuff_notes();
    {
        // 1) 三祝福基礎效益（由 `effects::BlessingSystem` 權威提供，零 Regex）
        if focus_blessing_stacks > 0 {
            let bonus = blessing_sys.focus_more_dmg_pct();
            agg.more_mods.push(ElemModEntry {
                elem_mask: 0x1F,
                value_pct: bonus,
                group_key: None,
            });
            agg.sources.more.push(BucketSourceItem {
                source: "聚能祝福".to_string(),
                detail: format!("{} 層聚能祝福 × 額外 +5% 傷害（編年史規則）", focus_blessing_stacks),
                value_text: format!("×{:.3} (額外 +{:.0}%)", 1.0 + bonus / 100.0, bonus),
            });
        }
        if agility_blessing_stacks > 0 {
            let spd_bonus = blessing_sys.agility_speed_inc_pct();
            let dmg_bonus = blessing_sys.agility_more_dmg_pct();
            agg.speed_pct += spd_bonus;
            agg.attack_speed_inc_pct += spd_bonus;
            agg.cast_speed_inc_pct += spd_bonus;
            agg.sources.speed.push(BucketSourceItem {
                source: "靈動祝福".to_string(),
                detail: format!("{} 層靈動祝福 × +4% 攻擊與施法速度", agility_blessing_stacks),
                value_text: format!("+{:.0}%", spd_bonus),
            });
            agg.more_mods.push(ElemModEntry {
                elem_mask: 0x1F,
                value_pct: dmg_bonus,
                group_key: None,
            });
            agg.sources.more.push(BucketSourceItem {
                source: "靈動祝福".to_string(),
                detail: format!("{} 層靈動祝福 × 額外 +2% 傷害（編年史規則）", agility_blessing_stacks),
                value_text: format!("×{:.3} (額外 +{:.0}%)", 1.0 + dmg_bonus / 100.0, dmg_bonus),
            });
        }
        if tenacity_blessing_stacks > 0 {
            push_stat_src(
                &mut agg,
                "堅韌祝福減傷",
                "堅韌祝福",
                &format!("{} 層堅韌祝福（每層額外 -4% 承傷疊乘）", tenacity_blessing_stacks),
                format!("-{:.1}% 承傷", (1.0 - tenacity_dr_factor) * 100.0),
            );
        }

        // 1b) 套用結構化祝福動態縮放／門檻／滿層規則（含任意祝福、每擁有 N 層與層數上限裁切）
        for rule in &blessing_sys.scaling_rules {
            match rule {
                crate::effects::BlessingScalingRule::PerStack {
                    target,
                    step,
                    use_cap,
                    layer_cap,
                    effect_text,
                    raw_text,
                } => {
                    let (label, raw_stacks) = match target {
                        crate::effects::BlessingTarget::Any => (
                            "任意祝福縮放".to_string(),
                            if *use_cap {
                                focus_blessing_max + agility_blessing_max + tenacity_blessing_max
                            } else {
                                blessing_sys.any_active_stacks()
                            },
                        ),
                        crate::effects::BlessingTarget::Single(kind) => {
                            let st = blessing_sys.state(*kind);
                            (
                                format!("{}縮放", kind.label_zh()),
                                if *use_cap { st.max_stacks } else { st.active_stacks },
                            )
                        }
                    };
                    let stepped = raw_stacks / (*step).max(1);
                    let capped_stacks = if let Some(max_l) = layer_cap {
                        stepped.min(*max_l)
                    } else {
                        stepped
                    };
                    if capped_stacks > 0 {
                        apply_scaled_effect(
                            &mut agg,
                            label,
                            raw_text,
                            effect_text,
                            capped_stacks as f64,
                            1.0,
                            &skill,
                        );
                    }
                }
                crate::effects::BlessingScalingRule::AtLeast {
                    kind,
                    min_stacks,
                    effect_text,
                    raw_text,
                } => {
                    let cur = blessing_sys.state(*kind).active_stacks;
                    if cur >= *min_stacks {
                        apply_scaled_effect(
                            &mut agg,
                            format!("{}門檻", kind.label_zh()),
                            raw_text,
                            effect_text,
                            1.0,
                            1.0,
                            &skill,
                        );
                    }
                }
                crate::effects::BlessingScalingRule::AtCap {
                    kind,
                    effect_text,
                    raw_text,
                } => {
                    if blessing_sys.state(*kind).is_at_cap() {
                        apply_scaled_effect(
                            &mut agg,
                            format!("{}滿層", kind.label_zh()),
                            raw_text,
                            effect_text,
                            1.0,
                            1.0,
                            &skill,
                        );
                    }
                }
            }
        }

        // 2) 戰意值（由 `effects::FervorSystem` 權威提供，零 Regex）
        if fervor_sys.active() {
            let fervor_mult = fervor_sys.effect_mult();
            let crit_gain = fervor_sys.crit_rating_inc_pct();
            agg.crit_rating_pct += crit_gain;
            agg.sources.crit.push(BucketSourceItem {
                source: "戰意值".to_string(),
                detail: format!("{:.0} 點戰意 × 2% × {:.2} 戰意效果", fervor_rating, fervor_mult),
                value_text: format!("+{:.1}% 暴擊值", crit_gain),
            });
            for rule in &fervor_sys.scaling_rules {
                let scale_mult = if rule.uses_fervor_effect { fervor_mult } else { 1.0 };
                let stacks = (fervor_rating / rule.step).floor() * scale_mult;
                if stacks > 0.0 {
                    apply_scaled_effect(
                        &mut agg,
                        "戰意縮放".to_string(),
                        &rule.raw_text,
                        &rule.effect_text,
                        stacks,
                        1.0,
                        &skill,
                    );
                }
            }
        }

        // 3) 攻擊激進 / 法術激進 / 迅捷（由 `effects::AggressionQuicknessSystem` 權威提供，零 Regex）
        if buffs_sys.quickness.active {
            let more_gain = buffs_sys.quickness_more_pct();
            let swiftness_eff_pct = buffs_sys.quickness.effect_pct;
            agg.more_speed_pct.push(more_gain);
            agg.cast_speed_more_pct.push(more_gain);
            agg.move_speed_more.push(more_gain);
            agg.skill_cooldown_pct += more_gain;
            let det = if swiftness_eff_pct.abs() > 1e-4 {
                format!(
                    "迅捷：額外 +8% 攻/施/移速與位移冷卻 × (1 + {:.0}% 迅捷效果)",
                    swiftness_eff_pct
                )
            } else {
                "迅捷：額外 +8% 攻擊、施法和移動速度、位移技能冷卻恢復時間".to_string()
            };
            agg.sources.speed.push(BucketSourceItem {
                source: "迅捷".to_string(),
                detail: det.clone(),
                value_text: format!("×{:.3} (額外 +{:.1}%)", 1.0 + more_gain / 100.0, more_gain),
            });
            let more_val = format!("額外 +{:.1}%", more_gain);
            push_stat_src(&mut agg, "移動速度 (額外)", "迅捷", &det, more_val.clone());
            push_stat_src(&mut agg, "移動速度額外加成", "迅捷", &det, more_val.clone());
            push_stat_src(&mut agg, "攻擊與施法速度 (額外)", "迅捷", &det, more_val);
            push_stat_src(
                &mut agg,
                "技能冷卻回復速度",
                "迅捷",
                &det,
                format!("+{:.1}%", more_gain),
            );
            let tt_gain = buffs_sys.think_thrice_speed_inc_pct();
            if tt_gain > 0.0 {
                agg.speed_pct += tt_gain;
                agg.attack_speed_inc_pct += tt_gain;
                agg.cast_speed_inc_pct += tt_gain;
                agg.sources.speed.push(BucketSourceItem {
                    source: "迅捷:三思而行".to_string(),
                    detail: format!(
                        "擁有迅捷時，最近每移動 3 米 +7% 攻擊與施法速度（{} 層）",
                        buffs_sys.think_thrice_active_stacks
                    ),
                    value_text: format!("+{:.1}% 速 (Inc)", tt_gain),
                });
                push_stat_src(
                    &mut agg,
                    "攻擊與施法速度",
                    "迅捷:三思而行",
                    &format!("擁有迅捷時 {} 層 (+7% × {})", buffs_sys.think_thrice_active_stacks, buffs_sys.think_thrice_active_stacks),
                    format!("+{:.1}% (Inc)", tt_gain),
                );
            }
        }
        if buffs_sys.attack_aggression.active && !skill.is_spell {
            let atk_agg_eff_pct = buffs_sys.attack_aggression.effect_pct;
            let more_gain = buffs_sys.attack_aggression_more_pct();
            let ms_gain = buffs_sys.attack_aggression_move_speed_inc_pct();
            agg.more_speed_pct.push(more_gain);
            agg.more_mods.push(ElemModEntry {
                elem_mask: 0x1F,
                value_pct: more_gain,
                group_key: Some("攻擊激進_額外攻擊傷害".to_string()),
            });
            agg.move_speed_inc += ms_gain;
            agg.sources.speed.push(BucketSourceItem {
                source: "攻擊激進".to_string(),
                detail: format!(
                    "攻擊激進（效果 {:+.0}%）：額外 +{:.1}% 攻擊速度",
                    atk_agg_eff_pct, more_gain
                ),
                value_text: format!("×{:.3} (額外 +{:.1}%)", 1.0 + more_gain / 100.0, more_gain),
            });
            agg.sources.more.push(BucketSourceItem {
                source: "攻擊激進".to_string(),
                detail: format!(
                    "攻擊激進（效果 {:+.0}%）：額外 +{:.1}% 攻擊傷害",
                    atk_agg_eff_pct, more_gain
                ),
                value_text: format!("×{:.3} (額外 +{:.1}%)", 1.0 + more_gain / 100.0, more_gain),
            });
            let ms_val = format!("+{:.1}%", ms_gain);
            push_stat_src(
                &mut agg,
                "移動速度 (增加)",
                "攻擊激進",
                &format!("攻擊激進（效果 {:+.0}%）", atk_agg_eff_pct),
                ms_val.clone(),
            );
            push_stat_src(
                &mut agg,
                "移動速度加成",
                "攻擊激進",
                &format!("攻擊激進（效果 {:+.0}%）", atk_agg_eff_pct),
                ms_val,
            );
        }
        if buffs_sys.spell_aggression.active && skill.is_spell {
            let spl_agg_eff_pct = buffs_sys.spell_aggression.effect_pct;
            let more_gain = buffs_sys.spell_aggression_more_pct();
            let cd_gain = buffs_sys.spell_aggression_cd_inc_pct();
            agg.more_speed_pct.push(more_gain);
            agg.cast_speed_more_pct.push(more_gain);
            agg.more_mods.push(ElemModEntry {
                elem_mask: 0x1F,
                value_pct: more_gain,
                group_key: Some("法術激進_額外法術傷害".to_string()),
            });
            agg.skill_cooldown_pct += cd_gain;
            agg.sources.speed.push(BucketSourceItem {
                source: "法術激進".to_string(),
                detail: format!(
                    "法術激進（效果 {:+.0}%）：額外 +{:.1}% 施法速度",
                    spl_agg_eff_pct, more_gain
                ),
                value_text: format!("×{:.3} (額外 +{:.1}%)", 1.0 + more_gain / 100.0, more_gain),
            });
            agg.sources.more.push(BucketSourceItem {
                source: "法術激進".to_string(),
                detail: format!(
                    "法術激進（效果 {:+.0}%）：額外 +{:.1}% 法術傷害",
                    spl_agg_eff_pct, more_gain
                ),
                value_text: format!("×{:.3} (額外 +{:.1}%)", 1.0 + more_gain / 100.0, more_gain),
            });
            push_stat_src(
                &mut agg,
                "技能冷卻回復速度",
                "法術激進",
                &format!("法術激進（效果 {:+.0}%）：位移技能冷卻恢復速度", spl_agg_eff_pct),
                format!("+{:.1}%", cd_gain),
            );
        }

        // 4) 自動與光環詛咒（由 `effects::CurseSystem` 權威提供，TLIDB 官方 20% + (Lv-1)×1%、含 7 種詛咒與上限管理）
        let timid_taken = curse_sys.hit_taken_pct();
        if timid_taken > 0.0 {
            agg.taken_pct += timid_taken;
            if let Some(c) = curse_sys
                .active_curses
                .iter()
                .find(|c| c.kind == crate::effects::CurseKind::Timid)
            {
                agg.sources.taken.push(BucketSourceItem {
                    source: "自動詛咒:膽怯".to_string(),
                    detail: if c.effective_level != c.base_level {
                        format!(
                            "膽怯詛咒 Lv.{}（基礎 Lv.{}，官方 20%+(Lv-1)×1%）",
                            c.effective_level, c.base_level
                        )
                    } else {
                        format!("膽怯詛咒 Lv.{}（官方 20%+(Lv-1)×1%）", c.effective_level)
                    },
                    value_text: format!("+{:.1}% 承受傷害", timid_taken),
                });
            }
        }
        dot_curse_taken_pct += curse_sys.dot_taken_pct();
        for c in &curse_sys.active_curses {
            if c.kind.target_elem().is_some() {
                agg.sources.taken.push(BucketSourceItem {
                    source: format!("自動詛咒:{}", c.kind.label_zh()),
                    detail: format!(
                        "{}詛咒 Lv.{}（元素專屬承傷，官方 20%+(Lv-1)×1%）",
                        c.kind.label_zh(),
                        c.effective_level
                    ),
                    value_text: format!("+{:.1}% 對應元素承傷", c.taken_pct),
                });
            }
        }

        // 5) 督軍的悼言（由 `effects::LinkageEvaluation` 辨識）
        if linkage_eval.warlord_dirge_res_cap_sync {
            let fire_max_delta = agg.max_res_add[0];
            if fire_max_delta.abs() > 1e-4 {
                agg.max_res_add[1] += fire_max_delta;
                agg.max_res_add[2] += fire_max_delta;
                push_stat_src(
                    &mut agg,
                    "冰冷抗性",
                    "督軍的悼言",
                    "火焰抗性上限加成 100% 同步至冰冷抗性上限",
                    format!("{:+.1}% 上限", fire_max_delta),
                );
                push_stat_src(
                    &mut agg,
                    "冰冷抗性上限",
                    "督軍的悼言",
                    "火焰抗性上限加成 100% 同步至冰冷與閃電抗性上限",
                    format!("{:+.1}%", fire_max_delta),
                );
                push_stat_src(
                    &mut agg,
                    "閃電抗性",
                    "督軍的悼言",
                    "火焰抗性上限加成 100% 同步至閃電抗性上限",
                    format!("{:+.1}% 上限", fire_max_delta),
                );
                push_stat_src(
                    &mut agg,
                    "閃電抗性上限",
                    "督軍的悼言",
                    "火焰抗性上限加成 100% 同步至冰冷與閃電抗性上限",
                    format!("{:+.1}%", fire_max_delta),
                );
            }
        }

        // 6) 過激進化論（由 `effects::LinkageEvaluation` 辨識）
        if linkage_eval.overevolution_magus_to_aura && linkage_eval.magus_origin_effect_pct > 0.0 {
            let magus_eff = linkage_eval.magus_origin_effect_pct;
            let aura_gain = magus_eff * 0.40;
            agg.aura_effect_pct += aura_gain;
            push_stat_src(
                &mut agg,
                "光環效果",
                "過激進化論",
                &format!("魔靈之源效果 ({:+.1}%) × 40%", magus_eff),
                format!("+{:.1}%", aura_gain),
            );
        }

        // 7) SS14 雙生天命官方機制連動（由 `effects::LinkageEvaluation` 提供魔靈之源／貫注效果，零 Regex）
        let ss14_magus_origin_eff_pct = linkage_eval.magus_origin_effect_pct;
        let ss14_focus_eff_pct = linkage_eval.focus_effect_pct;
        let magus_mult = (1.0 + ss14_magus_origin_eff_pct / 100.0).max(0.0);
        let focus_mult = (1.0 + ss14_focus_eff_pct / 100.0).max(0.0);

        let mut has_magus_origin_buff = ctx.active_skills.iter().any(|s| {
            s.enabled
                && (s.name.contains("火焰之靈")
                    || s.name.contains("寒冰之靈")
                    || s.name.contains("雷霆之靈")
                    || s.name.contains("磐石之靈")
                    || s.name.contains("腐化之靈"))
        });
        let mut has_focus_buff = ctx
            .active_skills
            .iter()
            .any(|s| s.enabled && s.name.contains("貫注"));
        let has_aura_buff = ctx.active_skills.iter().any(|s| {
            s.enabled
                && (s.name.contains("狂猛")
                    || s.name.contains("武器增幅")
                    || s.name.contains("法術增幅")
                    || s.name.contains("精準投射")
                    || s.name.contains("再生")
                    || s.name.contains("電能轉化")
                    || s.name.contains("冰寒領域")
                    || s.name.contains("靈敏")
                    || s.name.contains("能量壁壘")
                    || s.name.contains("魔源")
                    || s.name.contains("元素抵抗")
                    || s.name.contains("疾速")
                    || s.name.contains("深層苦痛")
                    || s.name.contains("腐蝕增幅")
                    || s.name.contains("烈焰充能")
                    || s.name.contains("堅固")
                    || s.name.contains("激進號令")
                    || s.name.contains("暴虐")
                    || s.name.contains("領域擴張")
                    || s.name.contains("異常增幅")
                    || s.name.contains("光環"))
        });

        // 7a) 火羽 / 冰花 / 雷枝 / 岩心 / 暗月（Lv.20 魔靈之源官方數值）
        let grants_fire_origin = all_active_texts
            .iter()
            .any(|b| b.contains("火焰之靈的魔靈之源效果"));
        let grants_cold_origin = all_active_texts
            .iter()
            .any(|b| b.contains("寒冰之靈的魔靈之源效果"));
        let grants_thunder_origin = all_active_texts
            .iter()
            .any(|b| b.contains("雷霆之靈的魔靈之源效果"));
        let grants_rock_origin = all_active_texts
            .iter()
            .any(|b| b.contains("磐石之靈的魔靈之源效果"));
        let grants_erosion_origin = all_active_texts
            .iter()
            .any(|b| b.contains("腐化之靈的魔靈之源效果"));

        if grants_fire_origin {
            has_magus_origin_buff = true;
            let crit_gain = 115.0 * magus_mult;
            agg.flat_crit_rating += crit_gain;
            let item = BucketSourceItem {
                source: "雙生天命:火羽".to_string(),
                detail: format!("Lv.20 火焰之靈魔靈之源 (+115 × {:.2} 效果)", magus_mult),
                value_text: format!("{:+.1} 基礎暴擊值", crit_gain),
            };
            agg.sources.crit_rating_flat.push(item.clone());
            agg.sources.crit.push(item);
            push_stat_src(
                &mut agg,
                "基礎暴擊值",
                "雙生天命:火羽",
                &format!("Lv.20 火焰之靈魔靈之源 (+115 × {:.2} 效果)", magus_mult),
                format!("+{:.1}", crit_gain),
            );
        }
        if grants_cold_origin {
            has_magus_origin_buff = true;
            let regen_pct = 3.825 * magus_mult;
            agg.life_regen_pct_sec += regen_pct;
            let regen_det = format!("Lv.20 寒冰之靈魔靈之源 (3.825% × {:.2} 效果)", magus_mult);
            let regen_val = format!("+{:.2}%/秒", regen_pct);
            push_stat_src(&mut agg, "每秒生命回復", "雙生天命:冰花", &regen_det, regen_val.clone());
            push_stat_src(&mut agg, "生命/護盾回復", "雙生天命:冰花", &regen_det, regen_val);
        }
        if grants_thunder_origin {
            has_magus_origin_buff = true;
            let spd_more = 6.0 * magus_mult;
            let dmg_more = 7.25 * magus_mult;
            agg.more_speed_pct.push(spd_more);
            agg.cast_speed_more_pct.push(spd_more);
            agg.more_mods.push(ElemModEntry {
                elem_mask: 0x1F,
                value_pct: dmg_more,
                group_key: Some("magus_origin_thunder".to_string()),
            });
            let thunder_det = format!(
                "Lv.20 雷霆之靈魔靈之源 (攻施速 +{:.2}% / 額外傷 +{:.2}%)",
                spd_more, dmg_more
            );
            let dmg_val = format!("×{:.3} (額外 +{:.2}%)", 1.0 + dmg_more / 100.0, dmg_more);
            push_more_source(
                &mut agg,
                BucketSourceItem {
                    source: "雙生天命:雷枝".to_string(),
                    detail: thunder_det.clone(),
                    value_text: dmg_val.clone(),
                },
                0x1F,
            );
            agg.sources.speed.push(BucketSourceItem {
                source: "雙生天命:雷枝".to_string(),
                detail: format!("Lv.20 雷霆之靈魔靈之源 (攻施速 +{:.2}%)", spd_more),
                value_text: format!("額外 +{:.2}% 速 (More)", spd_more),
            });
            push_stat_src(
                &mut agg,
                "額外傷害 (More)",
                "雙生天命:雷枝",
                &thunder_det,
                dmg_val,
            );
        }
        if grants_rock_origin {
            has_magus_origin_buff = true;
            let dr_pct = (8.05 * magus_mult).min(50.0);
            agg.hit_dr_pct += dr_pct;
            push_stat_src(
                &mut agg,
                "擊中傷害減免",
                "雙生天命:岩心",
                &format!("Lv.20 磐石之靈魔靈之源 (8.05% × {:.2}，上限50%)", magus_mult),
                format!("-{:.2}%", dr_pct),
            );
        }
        if grants_erosion_origin {
            has_magus_origin_buff = true;
            let dot_dr_pct = (9.15 * magus_mult).min(50.0);
            agg.dot_dr_pct += dot_dr_pct;
            push_stat_src(
                &mut agg,
                "持續傷害減免",
                "雙生天命:暗月",
                &format!("Lv.20 腐化之靈魔靈之源 (9.15% × {:.2}，上限50%)", magus_mult),
                format!("-{:.2}%", dot_dr_pct),
            );
        }

        // 7b) 針鼴（精密銳利貫注 Lv.20）/ 蝮蛇（精密侵蝕貫注 Lv.20）
        if all_active_texts
            .iter()
            .any(|b| b.contains("精密銳利貫注增益"))
        {
            has_focus_buff = true;
            let phys_more = 15.6 * focus_mult;
            agg.more_mods.push(ElemModEntry {
                elem_mask: ElemIdx::Phys.bit(),
                value_pct: phys_more,
                group_key: Some("focus_acuteness_20".to_string()),
            });
            let det = format!(
                "Lv.20 精密銳利貫注 (額外 +{:.2}% 物理傷害，效果 ×{:.2})",
                phys_more, focus_mult
            );
            let val = format!("×{:.3} (額外 +{:.2}%)", 1.0 + phys_more / 100.0, phys_more);
            push_more_source(
                &mut agg,
                BucketSourceItem {
                    source: "雙生天命:針鼴".to_string(),
                    detail: det.clone(),
                    value_text: val.clone(),
                },
                ElemIdx::Phys.bit(),
            );
            push_stat_src(
                &mut agg,
                "額外傷害 (More)",
                "雙生天命:針鼴",
                &det,
                val,
            );
        }
        if all_active_texts
            .iter()
            .any(|b| b.contains("精密侵蝕貫注增益"))
        {
            has_focus_buff = true;
            let ero_more = 15.6 * focus_mult;
            agg.more_mods.push(ElemModEntry {
                elem_mask: ElemIdx::Erosion.bit(),
                value_pct: ero_more,
                group_key: Some("focus_corrosion_20".to_string()),
            });
            let det = format!(
                "Lv.20 精密侵蝕貫注 (額外 +{:.2}% 腐蝕傷害，效果 ×{:.2})",
                ero_more, focus_mult
            );
            let val = format!("×{:.3} (額外 +{:.2}%)", 1.0 + ero_more / 100.0, ero_more);
            push_more_source(
                &mut agg,
                BucketSourceItem {
                    source: "雙生天命:蝮蛇".to_string(),
                    detail: det.clone(),
                    value_text: val.clone(),
                },
                ElemIdx::Erosion.bit(),
            );
            push_stat_src(
                &mut agg,
                "額外傷害 (More)",
                "雙生天命:蝮蛇",
                &det,
                val,
            );
        }

        // 7c) 大圖書館（每安裝一個不同名天命，額外 +2% 傷害[疊加]、受到的傷害降低 1%[疊乘]）
        if all_active_texts
            .iter()
            .any(|b| b.contains("每安裝一個不同名天命"))
        {
            let mut uniq_kismets: std::collections::HashSet<&'static str> =
                std::collections::HashSet::new();
            for sec in &ctx.pact_board.sectors {
                for ov in &sec.ring_overrides {
                    if let Some(id) = ov {
                        if let Some(d) = crate::pacts::find_destiny(id) {
                            if matches!(
                                d.destiny_type,
                                crate::tlidb_pacts::DestinyType::Kismet
                                    | crate::tlidb_pacts::DestinyType::DualKismet
                            ) {
                                uniq_kismets.insert(d.id);
                            }
                        }
                    }
                }
                if sec.undetermined_enabled {
                    for ch in sec
                        .undetermined_children
                        .iter()
                        .take(crate::pacts::MAX_UNDETERMINED_CHILD_SLOTS)
                    {
                        if let Some(id) = &ch.destiny_id {
                            if let Some(d) = crate::pacts::find_destiny(id) {
                                if matches!(
                                    d.destiny_type,
                                    crate::tlidb_pacts::DestinyType::Kismet
                                        | crate::tlidb_pacts::DestinyType::DualKismet
                                ) {
                                    uniq_kismets.insert(d.id);
                                }
                            }
                        }
                    }
                }
            }
            let cnt = uniq_kismets.len();
            if cnt > 0 {
                let more_pct = (cnt as f64) * 2.0;
                let dr_pct = (1.0 - 0.99_f64.powi(cnt as i32)) * 100.0;
                agg.more_mods.push(ElemModEntry {
                    elem_mask: 0x1F,
                    value_pct: more_pct,
                    group_key: Some("dual_kismet_great_library".to_string()),
                });
                agg.global_dr_pct += dr_pct;
                let det = format!("{} 個不同名天命：額外 +{:.0}% 傷害、減傷 {:.2}%", cnt, more_pct, dr_pct);
                let val = format!("×{:.3} (額外 +{:.0}%)", 1.0 + more_pct / 100.0, more_pct);
                push_more_source(
                    &mut agg,
                    BucketSourceItem {
                        source: "雙生天命:大圖書館".to_string(),
                        detail: det.clone(),
                        value_text: val.clone(),
                    },
                    0x1F,
                );
                push_stat_src(
                    &mut agg,
                    "額外傷害 (More)",
                    "雙生天命:大圖書館",
                    &det,
                    val,
                );
            }
        }

        // 7d) 三眼貓（同時被光環、貫注、魔靈之源影響時，額外 +30% 傷害）
        if all_active_texts
            .iter()
            .any(|b| b.contains("同時被光環、貫注、魔靈之源影響時"))
            && has_aura_buff
            && has_focus_buff
            && has_magus_origin_buff
        {
            agg.more_mods.push(ElemModEntry {
                elem_mask: 0x1F,
                value_pct: 30.0,
                group_key: Some("dual_kismet_three_eyed_cat".to_string()),
            });
            push_more_source(
                &mut agg,
                BucketSourceItem {
                    source: "雙生天命:三眼貓".to_string(),
                    detail: "同時受光環、貫注、魔靈之源影響：額外 +30% 傷害".to_string(),
                    value_text: "×1.300 (額外 +30.0%)".to_string(),
                },
                0x1F,
            );
            push_stat_src(
                &mut agg,
                "額外傷害 (More)",
                "雙生天命:三眼貓",
                "同時受光環、貫注、魔靈之源影響：額外 +30% 傷害",
                "×1.300".to_string(),
            );
        }
    }

    // 統計目前裝備的主動激發／防護／詛咒技能，供打樁可視化面板顯示
    for act in &ctx.active_skills {
        if !act.enabled || act.name.trim().is_empty() {
            continue;
        }
        if let Some(entry) = FULL_ACTIVE_SKILLS.iter().find(|e| e.name == act.name.trim()) {
            if entry.tags.contains("激發") {
                agg.active_empower_skill_count += 1;
                agg.empower_triggers.push(TriggerEffectSnapshot {
                    source: "主動激發".to_string(),
                    name: act.name.clone(),
                    level: act.level,
                    uptime_pct: 100.0,
                    effect_summary: "主動激發技能（已啟用）".to_string(),
                    active: true,
                    inactive_reason: None,
                });
            }
            if entry.tags.contains("防護") {
                agg.active_defensive_skill_count += 1;
                agg.empower_triggers.push(TriggerEffectSnapshot {
                    source: "主動防護".to_string(),
                    name: act.name.clone(),
                    level: act.level,
                    uptime_pct: 100.0,
                    effect_summary: "主動防護技能（已啟用）".to_string(),
                    active: true,
                    inactive_reason: None,
                });
            }
            if entry.tags.contains("詛咒") {
                agg.active_curse_skill_count += 1;
            }
        }
    }

    // 核心天賦【神機妙算】（異度稜鏡／神格石板）：
    // - 每裝備一個主動激發技能，額外 +13% 法術傷害（疊乘；無垢之刃/月華斬亦作用於攻擊）
    // - 每裝備一個主動詛咒技能，+6% 元素和腐蝕抗性穿透、+6% 護甲減傷穿透
    // - 每裝備一個主動防護技能，額外 +13% 最大魔力（疊乘）
    // - 每裝備一個主動位移技能，額外 +13% 施法速度（疊乘）
    if all_active_texts.iter().any(|b| {
        b.contains("神機妙算")
            || (b.contains("每裝備一個主動激發技能") && b.contains("每裝備一個主動防護技能"))
    }) {
        let mut empower_cnt = 0usize;
        let mut curse_cnt = 0usize;
        let mut defensive_cnt = 0usize;
        let mut mobility_cnt = 0usize;
        for act in &ctx.active_skills {
            if !act.enabled || act.name.trim().is_empty() {
                continue;
            }
            if let Some(entry) = FULL_ACTIVE_SKILLS.iter().find(|e| e.name == act.name.trim()) {
                if entry.tags.contains("激發") {
                    empower_cnt += 1;
                }
                if entry.tags.contains("詛咒") {
                    curse_cnt += 1;
                }
                if entry.tags.contains("防護") {
                    defensive_cnt += 1;
                }
                if entry.tags.contains("位移") {
                    mobility_cnt += 1;
                }
            }
        }
        if empower_cnt > 0 && (skill.is_spell || skill.spell_dmg_applies_to_attack) {
            for _ in 0..empower_cnt {
                agg.more_mods.push(ElemModEntry {
                    elem_mask: 0x1F,
                    value_pct: 13.0,
                    group_key: None,
                });
            }
            let mult = 1.13_f64.powi(empower_cnt as i32);
            agg.sources.more.push(BucketSourceItem {
                source: "神機妙算".to_string(),
                detail: format!("主動激發技能 ×{}：每裝備 1 個額外 +13% 法術傷害（疊乘）", empower_cnt),
                value_text: format!("×{:.3} (+{:.1}%)", mult, (mult - 1.0) * 100.0),
            });
            agg.active_affix_count += 1;
        }
        if curse_cnt > 0 {
            let pen = 6.0 * (curse_cnt as f64);
            let pen_item = BucketSourceItem {
                source: "神機妙算".to_string(),
                detail: format!(
                    "主動詛咒技能 ×{}：+{:.0}% 元素和腐蝕抗性穿透、+{:.0}% 護甲減傷穿透",
                    curse_cnt, pen, pen
                ),
                value_text: format!("+{:.0}% 穿透", pen),
            };
            for e in [ElemIdx::Fire, ElemIdx::Cold, ElemIdx::Lightning, ElemIdx::Erosion] {
                agg.pen_elem[e as usize] += pen;
                agg.sources.pen_by_elem[e as usize].push(pen_item.clone());
            }
            agg.pen_armor_pct += pen;
            agg.sources.pen_armor.push(pen_item.clone());
            push_pen_source(
                &mut agg,
                pen_item,
                ElemIdx::Fire.bit() | ElemIdx::Cold.bit() | ElemIdx::Lightning.bit() | ElemIdx::Erosion.bit() | 0x20,
            );
            agg.active_affix_count += 1;
        }
        if defensive_cnt > 0 {
            for _ in 0..defensive_cnt {
                agg.mana_more.push(13.0);
            }
            let mult = 1.13_f64.powi(defensive_cnt as i32);
            push_stat_src(
                &mut agg,
                "魔力",
                "神機妙算",
                &format!("主動防護技能 ×{}：每裝備 1 個額外 +13% 最大魔力（疊乘）", defensive_cnt),
                format!("額外 ×{:.3} (+{:.1}%)", mult, (mult - 1.0) * 100.0),
            );
            agg.active_affix_count += 1;
        }
        if mobility_cnt > 0 {
            for _ in 0..mobility_cnt {
                agg.cast_speed_more_pct.push(13.0);
                if skill.is_spell {
                    agg.more_speed_pct.push(13.0);
                }
            }
            let mult = 1.13_f64.powi(mobility_cnt as i32);
            if skill.is_spell {
                agg.sources.speed.push(BucketSourceItem {
                    source: "神機妙算".to_string(),
                    detail: format!("主動位移技能 ×{}：每裝備 1 個額外 +13% 施法速度（疊乘）", mobility_cnt),
                    value_text: format!("×{:.3} 額外速", mult),
                });
            }
            push_stat_src(
                &mut agg,
                "攻擊與施法速度",
                "神機妙算",
                &format!("主動位移技能 ×{}：每裝備 1 個額外 +13% 施法速度（疊乘）", mobility_cnt),
                format!("×{:.3} (More)", mult),
            );
            agg.active_affix_count += 1;
        }
    }

    // 冰結 (Frostbite) 與 冰封 (Freeze) 計算（由 `effects::FrostbiteEvaluation` 驅動，零 Regex）
    let has_cold_output = skill.primary_elem == ElemIdx::Cold
        || slices.iter().any(|(e, _, mn, mx)| *e == ElemIdx::Cold && (mn + mx) > 0.0);
    let active_enemy_status_count = curse_sys.active_curses.len() + usize::from(has_cold_output);
    let (
        frostbite_active,
        mut frostbite_rating,
        frostbite_hard_cap,
        frostbite_effect_pct,
        mut frostbite_cold_taken_pct,
        mut freeze_active,
    ) = crate::effects::FrostbiteEvaluation::evaluate(
        &all_active_texts,
        focus_blessing_max,
        active_enemy_status_count,
        has_cold_output,
    );
    let frostbite_effect_mult = (1.0 + frostbite_effect_pct / 100.0).max(0.0);
    let cannot_frostbite = all_active_texts
        .iter()
        .any(|b| b.contains("無法造成冰結") || b.contains("无法造成冰结"));
    let frostbite_max_bonus = (frostbite_rating - 10.0).max(0.0);
    if all_active_texts
        .iter()
        .any(|b| b.contains("先知的悼言") && b.contains("冰結值上限"))
        && frostbite_active
    {
        let elem_types = ElemIdx::ALL
            .iter()
            .filter(|e| slices.iter().any(|(fe, _, mn, mx)| fe == *e && (mn + mx) > 0.0))
            .count()
            .max(1);
        frostbite_rating =
            (frostbite_rating + (elem_types as f64) * 20.0).clamp(0.0, frostbite_hard_cap);
        frostbite_cold_taken_pct = frostbite_rating * frostbite_effect_mult;
        freeze_active = frostbite_rating >= 100.0;
    }

    if frostbite_cold_taken_pct > 0.0 {
        let freeze_note = if freeze_active { "；已觸發【冰封】" } else { "" };
        agg.sources.taken.push(BucketSourceItem {
            source: "冰結 (Frostbite)".to_string(),
            detail: format!(
                "冰結值 {:.0}/{:.0} × 冰結效果 {:.0}%（僅作用於冰冷傷害{}）",
                frostbite_rating,
                frostbite_hard_cap,
                frostbite_effect_mult * 100.0,
                freeze_note
            ),
            value_text: format!("+{:.1}% 冰冷承傷", frostbite_cold_taken_pct),
        });
    }
    // 碎冰刺擊技能內建冰結連動（依火炬編年史 TLIDB）：
    // - 擊中至少擁有 30 點冰結值的敵人時，額外 +10% 傷害
    // - 擊中至少擁有 60 點冰結值的敵人時，+1 投射物（且每 +1 投射物額外 +8% 傷害）
    if frostbite_active && ctx.main_skill.name.contains("碎冰刺擊") {
        if frostbite_rating >= 30.0 {
            agg.more_mods.push(ElemModEntry {
                elem_mask: 0x1F,
                value_pct: 10.0,
                group_key: Some("frost_spike_fb_30".to_string()),
            });
            agg.sources.more.push(BucketSourceItem {
                source: "主技能:碎冰刺擊".to_string(),
                detail: format!("敵人冰結值 {:.0} ≥ 30：額外 +10% 傷害", frostbite_rating),
                value_text: "×1.100 (+10.0%)".to_string(),
            });
        }
        if frostbite_rating >= 60.0 {
            agg.projectile_count += 1;
            agg.more_mods.push(ElemModEntry {
                elem_mask: 0x1F,
                value_pct: 8.0,
                group_key: Some("frost_spike_fb_60_proj".to_string()),
            });
            agg.sources.more.push(BucketSourceItem {
                source: "主技能:碎冰刺擊".to_string(),
                detail: format!("敵人冰結值 {:.0} ≥ 60：+1 投射物（每 +1 投射物額外 +8% 傷害）", frostbite_rating),
                value_text: "×1.080 (+8.0%)".to_string(),
            });
        }
    }

    // Taken（敵人承受傷害：全域 Taken + 冰結專屬冰冷承傷於分切片套用）
    let base_taken_pct = ctx.baseline.taken_damage_pct + agg.taken_pct;

    // Crit（火炬編年史：
    //       法術技能初始暴擊值為 500；攻擊技能基礎暴擊值取主手武器暴擊值（含武器底材與「該裝備攻擊暴擊值」本地詞條）；
    //       特例【盛氣凌人】（異度稜鏡／神格石板）：附加主手武器暴擊值的 75% 至法術技能基礎暴擊值；
    //       最終暴擊值 = (基礎暴擊值 + 基礎暴擊值加成) × (1 + 暴擊值%加算) × Π(1 + 額外暴擊值%)；
    //       最終暴擊率(%) = (基礎暴擊值合計 / 100) × (1 + 暴擊值%加算) × Π(1 + 額外暴擊值%) = 最終暴擊值 / 100，上限 100%）
    // 群魔之手等裝備詞條：主手武器暴擊值（由 `w_cross.mainhand_crit_pct` 權威提供，零 Regex）
    let mainhand_crit_pct = w_cross.mainhand_crit_pct;
    // Q2：雙持武器且無合謀/合力時，攻速與暴擊值亦取主副手平均
    let is_regular_dual_wield = !ctx.main_skill.is_spell
        && !offhand_locked
        && !has_conspire
        && together_final_pct <= 0.0
        && ctx
            .equipped
            .get(&GearSlot::WeaponOff)
            .map(|ow| {
                let (d, _) = compute_weapon_damage(ow, 0.0);
                d.iter().any(|&(mn, mx)| mn > 0.0 || mx > 0.0)
            })
            .unwrap_or(false);

    let (skill_base_crit_rating, crit_base_src, crit_base_detail) = if ctx.main_skill.is_spell {
        if has_towering_presence {
            if let Some(weapon) = ctx.equipped.get(&GearSlot::WeaponMain) {
                let w_crit = agg.fixed_weapon_crit.unwrap_or_else(|| {
                    let base_w = compute_weapon_crit_rating(weapon, include_unverified).0;
                    (base_w * (1.0 + mainhand_crit_pct / 100.0)).max(0.0)
                });
                let tp_bonus = w_crit * 0.75;
                if tp_bonus > 0.0 {
                    agg.flat_crit_rating += tp_bonus;
                    let item = BucketSourceItem {
                        source: "盛氣凌人".to_string(),
                        detail: format!(
                            "附加主手武器【{}】暴擊值({:.0}{}) 的 75% 至法術基礎暴擊值",
                            weapon.name,
                            w_crit,
                            if mainhand_crit_pct.abs() > 1e-6 {
                                format!("，含主手暴擊值 {:+.0}%", mainhand_crit_pct)
                            } else {
                                String::new()
                            }
                        ),
                        value_text: format!("{:+.0} 基礎暴擊值", tp_bonus),
                    };
                    agg.sources.crit_rating_flat.push(item.clone());
                    agg.sources.crit.push(item);
                }
            }
        }
        (
            500.0,
            "技能基礎".to_string(),
            "法術初始暴擊值".to_string(),
        )
    } else if let Some(weapon) = ctx.equipped.get(&GearSlot::WeaponMain) {
        if let Some(fixed_c) = agg.fixed_weapon_crit {
            (fixed_c, format!("主手武器:{}", weapon.name), format!("武器暴擊值固定為 {:.0}", fixed_c))
        } else {
            let (base_w, mut w_detail) = compute_weapon_crit_rating(weapon, include_unverified);
            let main_c = (base_w * (1.0 + mainhand_crit_pct / 100.0)).max(0.0);
            if mainhand_crit_pct.abs() > 1e-6 {
                w_detail.push_str(&format!(" × (1{:+.0}% 主手武器暴擊值)", mainhand_crit_pct));
            }
            if is_regular_dual_wield {
                if let Some(off_w) = ctx.equipped.get(&GearSlot::WeaponOff) {
                    let off_c = compute_weapon_crit_rating(off_w, include_unverified).0;
                    let avg_c = (main_c + off_c) * 0.5;
                    w_detail.push_str(&format!("；雙持輪替均攤副手 {:.0} → {:.0}", off_c, avg_c));
                    (avg_c, format!("雙持武器:{}/{}", weapon.name, off_w.name), w_detail)
                } else {
                    (main_c, format!("主手武器:{}", weapon.name), w_detail)
                }
            } else {
                (main_c, format!("主手武器:{}", weapon.name), w_detail)
            }
        }
    } else {
        (
            ctx.main_skill.base_crit_chance_pct * 100.0,
            "技能基礎".to_string(),
            "攻擊初始暴擊值（未裝備武器）".to_string(),
        )
    };
    // 暴擊乘區與雙倍傷害移至 C3（後置動態縮放，如至臻冥王法術等級暴擊縮放）之後結算，避免漏計後置縮放詞綴

    // Attack / Cast Speed（Inc 加算 × More 疊乘，含 Q2 雙持攻速平均、區分副手盾牌與個別武器基礎攻速）
    let total_speed_inc_pct = ctx.baseline.increased_speed_pct + agg.speed_pct;
    let speed_more_factor = product_more(&agg.more_speed_pct);
    let off_hand_is_shield = !offhand_locked
        && ctx
            .equipped
            .get(&GearSlot::WeaponOff)
            .is_some_and(|ow| ow.is_shield());
    let mut main_hand_single_base_speed = ctx.main_skill.base_speed;
    let mut off_hand_single_base_speed: Option<f64> = None;
    let mut is_dual_wield_weapons = false;
    let base_speed_used = if !skill.is_spell {
        agg.fixed_weapon_speed.unwrap_or_else(|| {
            let main_s = ctx
                .equipped
                .get(&GearSlot::WeaponMain)
                .and_then(|w| compute_weapon_attack_speed(w).map(|(s, _)| s))
                .unwrap_or(ctx.main_skill.base_speed)
                * (1.0 + w_cross.mainhand_aspd_pct / 100.0).max(0.1);
            main_hand_single_base_speed = main_s;
            if is_regular_dual_wield && !off_hand_is_shield {
                if let Some(off_s) = ctx
                    .equipped
                    .get(&GearSlot::WeaponOff)
                    .and_then(|w| compute_weapon_attack_speed(w).map(|(s, _)| s))
                {
                    is_dual_wield_weapons = true;
                    off_hand_single_base_speed = Some(off_s);
                    return (main_s + off_s) * 0.5;
                }
            }
            main_s
        })
    } else {
        ctx.main_skill.base_speed
    };
    let effective_speed = (base_speed_used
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

    let fire_res_uncapped = if let Some(fixed_f) = agg.fixed_fire_res {
        fixed_f
    } else {
        d.fire_res_pct + agg.res_add[0]
    };
    let cold_res_uncapped = d.cold_res_pct + agg.res_add[1];
    let light_res_uncapped = d.lightning_res_pct + agg.res_add[2];
    let ero_res_uncapped = d.erosion_res_pct + agg.res_add[3];

    let fire_res = if agg.fixed_fire_res.is_some() {
        fire_res_uncapped.clamp(-100.0, 90.0)
    } else {
        fire_res_uncapped.clamp(-100.0, fire_cap)
    };
    let cold_res = cold_res_uncapped.clamp(-100.0, cold_cap);
    let light_res = light_res_uncapped.clamp(-100.0, light_cap);
    let ero_res = ero_res_uncapped.clamp(-100.0, ero_cap);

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
            group_key: None,
        });
        agg.sources.more.push(BucketSourceItem {
            source: format!("三相:{}", name),
            detail: format!("攻擊擊中隨機擇一元素造成 {:.0} 倍元素傷害（三元素期望均值 ×{:.2}）", mult, avg_mult),
            value_text: format!("×{:.2} (+{:.1}%)", avg_mult, eq_more_pct),
        });
    }

    // 特殊傳奇詞綴：「三聖真言」(+36%) 與「三聖神諭」(+39%)
    // 編年史官方規則：
    //   1. 冰冷、閃電和火焰技能等級不再提供技能等級加成（已於技能等級倍率前扣除）
    //   2. 每擁有 1 級冰冷、閃電或火焰技能等級（含裝備/天賦/石板/三聖抗性轉換），額外 +36% / +39% 對應元素法術擊中傷害（疊乘，上限 9 次）
    //   3. 施放法術時，隨機選擇一種元素，使該次技能的所有擊中傷害強制轉化為該元素傷害；佔比越低，被選中機率越高
    if agg.three_saints_mantra_tier > 0 && skill.is_spell {
        let (name, per_lv_pct) = if agg.three_saints_mantra_tier >= 2 {
            ("三聖神諭", 39.0)
        } else {
            ("三聖真言", 36.0)
        };
        let res_lv_for = |eff_res: f64| -> i32 {
            if let Some(step) = agg.three_saints_res_per_lv {
                (eff_res.max(0.0) / step).floor() as i32
            } else {
                0
            }
        };
        let lv_fire = (agg.elem_skill_lv_fire + res_lv_for(fire_res)).max(0);
        let lv_cold = (agg.elem_skill_lv_cold + res_lv_for(cold_res)).max(0);
        let lv_light = (agg.elem_skill_lv_lightning + res_lv_for(light_res)).max(0);

        let sum_lv = (lv_fire + lv_cold + lv_light) as f64;
        let (p_fire, p_cold, p_light) = if sum_lv <= 0.0 || (lv_fire == lv_cold && lv_cold == lv_light) {
            (1.0 / 3.0, 1.0 / 3.0, 1.0 / 3.0)
        } else {
            (
                (sum_lv - lv_fire as f64) / (2.0 * sum_lv),
                (sum_lv - lv_cold as f64) / (2.0 * sum_lv),
                (sum_lv - lv_light as f64) / (2.0 * sum_lv),
            )
        };

        // 強制傷害類型轉換：該次法術的所有擊中傷害強制轉化為隨機選中的單一元素（不吃轉化前來源元素加成）
        let total_min_before_force: f64 = slices.iter().map(|(_, _, mn, _)| *mn).sum();
        let total_max_before_force: f64 = slices.iter().map(|(_, _, _, mx)| *mx).sum();
        if (total_min_before_force + total_max_before_force) > 0.0 {
            slices.clear();
            let forced_elems = [
                (ElemIdx::Fire, "火焰", lv_fire, p_fire),
                (ElemIdx::Cold, "冰冷", lv_cold, p_cold),
                (ElemIdx::Lightning, "閃電", lv_light, p_light),
            ];
            for (elem, el_name, raw_lv, prob) in forced_elems {
                if prob > 1e-6 {
                    slices.push((
                        elem,
                        elem.bit(),
                        total_min_before_force * prob,
                        total_max_before_force * prob,
                    ));
                }
                let cap_lv = raw_lv.min(9);
                if cap_lv > 0 {
                    let mult = (1.0_f64 + per_lv_pct / 100.0).powi(cap_lv);
                    let eq_more_pct = (mult - 1.0) * 100.0;
                    agg.more_mods.push(ElemModEntry {
                        elem_mask: elem.bit(),
                        value_pct: eq_more_pct,
                        group_key: None,
                    });
                    agg.sources.more.push(BucketSourceItem {
                        source: format!("三聖:{}", name),
                        detail: format!(
                            "{}技能等級 {} 級（生效 {} 級，強制轉化機率 {:.1}%）× 每級額外 +{:.0}%（疊乘）",
                            el_name,
                            raw_lv,
                            cap_lv,
                            prob * 100.0,
                            per_lv_pct
                        ),
                        value_text: format!("×{:.2} (+{:.1}%)", mult, eq_more_pct),
                    });
                }
            }
        }
    }

    inp.agg = agg;
    inp.all_active_texts = all_active_texts;
    PhaseC1Output {
        global_more_factor,
        focus_blessing_max,
        agility_blessing_max,
        tenacity_blessing_max,
        focus_blessing_stacks,
        agility_blessing_stacks,
        tenacity_blessing_stacks,
        tenacity_dr_factor,
        fervor_rating,
        fervor_effect_pct,
        dot_curse_taken_pct,
        buffs_sys,
        curse_sys,
        auto_curse_notes,
        base_taken_pct,
        fire_cap,
        cold_cap,
        light_cap,
        ero_cap,
        fire_res_uncapped,
        cold_res_uncapped,
        light_res_uncapped,
        ero_res_uncapped,
        fire_res,
        cold_res,
        light_res,
        ero_res,
        frostbite_active,
        frostbite_rating,
        frostbite_hard_cap,
        frostbite_effect_pct,
        frostbite_cold_taken_pct,
        freeze_active,
        skill_base_crit_rating,
        crit_base_src,
        crit_base_detail,
        cannot_frostbite,
        frostbite_max_bonus,
        base_speed_used,
        main_hand_single_base_speed,
        off_hand_single_base_speed,
        is_dual_wield: is_dual_wield_weapons,
        off_hand_is_shield,
        effective_speed,
    }
}

fn apply_phase_c2_spell_burst(
    ctx: &BuildContext,
    inp: &mut BuildInputs,
    pc1: &PhaseC1Output,
) -> PhaseC2Output {
    let skill = &inp.skill;
    let mut agg = std::mem::take(&mut inp.agg);
    let all_active_texts = std::mem::take(&mut inp.all_active_texts);
    let effective_speed = pc1.effective_speed;
    // =========================================================================
    // C2. 法術迸發機制結算（依火炬編年史 TLIDB 官方規則）
    //   - 法術迸發上限初始 0；至少需 1 層上限才啟動法術迸發充能
    //   - 基礎充能時間 2.0 秒，充能恢復速度 = (1 + Inc%) × Π(1 + More%) × 100%
    //   - 【穩紮穩打】：對施法速度的加成與額外加成的 100% 同樣作用於法術迸發充能速度；
    //                   額外 -33% 法術迸發充能速度；法術迸發釋放的技能額外 +40% 擊中傷害
    //   - 【慾求無厭】：對攻擊速度加成的 150% 同樣作用於法術迸發充能速度（僅 Inc）
    //   - 動態縮放：不軌律 / 異度稜鏡 / 凝河 / 冰海漣漪 / 雙生天命：山洪
    // =========================================================================
    let has_play_safe = all_active_texts.iter().any(|b| {
        b.contains("穩紮穩打")
            || b.contains("稳扎稳打")
            || b.contains("對施法速度的加成與額外加成的 100% 同樣作用於法術迸發充能速度")
            || b.contains("对施法速度的加成与额外加成的 100% 同样作用于法术迸发充能速度")
    });
    let has_insatiable_greed = all_active_texts.iter().any(|b| {
        b.contains("慾求無厭")
            || b.contains("欲求无厌")
            || b.contains("對攻擊速度加成的 150% 同樣作用於法術迸發充能速度")
            || b.contains("对攻击速度加成的 150% 同样作用于法术迸发充能速度")
    });
    let spell_burst_max_halved = all_active_texts
        .iter()
        .any(|b| b.contains("法術迸發上限減半") || b.contains("法术迸发上限减半"));

    // 冰海漣漪：移動速度不高於基礎值的 (200~280)% 時，法術迸發上限 +1（零 Regex）
    {
        let cur_ms_pct_of_base = if let Some(fixed_ms) = agg.fixed_move_speed_pct {
            fixed_ms
        } else {
            (1.0 + agg.move_speed_inc / 100.0) * product_more(&agg.move_speed_more) * 100.0
        };
        for block in &all_active_texts {
            for seg in block.split(|c| c == '；' || c == ';' || c == '\n') {
                let seg = seg.trim();
                if let Some((cap_pct, add_n)) = crate::effects::parse_ms_cap_spell_burst_bonus(seg) {
                    if cur_ms_pct_of_base <= cap_pct + 1e-4 {
                        agg.spell_burst_max += add_n;
                        push_stat_src(
                            &mut agg,
                            "法術迸發上限",
                            "冰海漣漪",
                            &format!("{}（當前移速 {:.0}% ≤ {:.0}%）", seg, cur_ms_pct_of_base, cap_pct),
                            format!("{:+}", add_n),
                        );
                    }
                }
            }
        }
    }

    if spell_burst_max_halved && agg.spell_burst_max > 0 {
        let before = agg.spell_burst_max;
        let after = (before as f64 / 2.0).floor() as i32;
        agg.spell_burst_max = after;
        push_stat_src(
            &mut agg,
            "法術迸發上限",
            "雙生天命:山洪",
            "法術迸發上限減半",
            format!("{} → {}", before, after),
        );
    }

    // 彩墨朵朵（魷型大爆發，由 `effects::spell_burst` 驅動，零 Regex）
    {
        let mut has_squidnova_source = false;
        let mut squidnova_eff_pct = 0.0_f64;
        let mut squidnova_spell_more_pct = 0.0_f64;
        let mut squidnova_burst_max_add = 0_i32;

        for block in &all_active_texts {
            for seg in block.split(|c| c == '；' || c == ';' || c == '\n') {
                let seg = seg.trim();
                if seg.is_empty() {
                    continue;
                }
                if seg.contains("魷型大爆發") || seg.contains("鱿型大爆發") || seg.contains("鱿型大爆发") {
                    if seg.contains("獲得 1 層") || seg.contains("獲得魷型") || seg.contains("获得 1 层") {
                        has_squidnova_source = true;
                    }
                    squidnova_eff_pct = squidnova_eff_pct.max(crate::effects::scan_squidnova_effect_pct(seg));
                    squidnova_spell_more_pct =
                        squidnova_spell_more_pct.max(crate::effects::scan_squidnova_more_dmg_pct(seg));
                    squidnova_burst_max_add =
                        squidnova_burst_max_add.max(crate::effects::scan_squidnova_cap_bonus(seg));
                }
            }
        }

        if has_squidnova_source && agg.spell_burst_max >= 4 {
            if squidnova_burst_max_add > 0 {
                agg.spell_burst_max += squidnova_burst_max_add;
                push_stat_src(
                    &mut agg,
                    "法術迸發上限",
                    "契靈:彩墨朵朵",
                    &format!("擁有魷型大爆發時，法術迸發上限 +{}（門檻 ≥4 層已達成）", squidnova_burst_max_add),
                    format!("{:+}", squidnova_burst_max_add),
                );
            }
            if skill.is_spell {
                let burst_hit_more = 16.0 * (1.0 + squidnova_eff_pct / 100.0);
                agg.more_mods.push(ElemModEntry {
                    elem_mask: 0x1F,
                    value_pct: burst_hit_more,
                    group_key: None,
                });
                agg.sources.more.push(BucketSourceItem {
                    source: "契靈:彩墨朵朵 (魷型大爆發)".to_string(),
                    detail: format!(
                        "法術迸發施放的技能額外 +16% × (1 + {:.0}% 魷型大爆發效果) 擊中傷害",
                        squidnova_eff_pct
                    ),
                    value_text: format!("×{:.3} (額外 +{:.1}%)", 1.0 + burst_hit_more / 100.0, burst_hit_more),
                });
                if squidnova_spell_more_pct > 1e-4 {
                    agg.more_mods.push(ElemModEntry {
                        elem_mask: 0x1F,
                        value_pct: squidnova_spell_more_pct,
                        group_key: None,
                    });
                    agg.sources.more.push(BucketSourceItem {
                        source: "契靈:彩墨朵朵".to_string(),
                        detail: format!("擁有魷型大爆發時，額外 +{:.0}% 法術傷害", squidnova_spell_more_pct),
                        value_text: format!(
                            "×{:.3} (額外 +{:.1}%)",
                            1.0 + squidnova_spell_more_pct / 100.0,
                            squidnova_spell_more_pct
                        ),
                    });
                }
            }
        }
    }

    if has_play_safe {
        let cast_inc_total = (if skill.is_spell { ctx.baseline.increased_speed_pct } else { 0.0 })
            + agg.cast_speed_inc_pct;
        if cast_inc_total.abs() > 1e-4 {
            agg.spell_burst_charge_inc_pct += cast_inc_total;
            let det = format!("對施法速度加成 ({:+.1}%) 的 100% 同樣作用於法術迸發充能速度", cast_inc_total);
            push_stat_src(&mut agg, "法術迸發充能速度 (Inc)", "穩紮穩打", &det, format!("{:+.1}%", cast_inc_total));
            push_stat_src(&mut agg, "法術迸發充能恢復速度", "穩紮穩打", &det, format!("{:+.1}% (Inc)", cast_inc_total));
        }
        let cast_more_factor = product_more(&agg.cast_speed_more_pct);
        if (cast_more_factor - 1.0).abs() > 1e-4 {
            let eq_more_pct = (cast_more_factor - 1.0) * 100.0;
            agg.spell_burst_charge_more_pct.push(eq_more_pct);
            let det = format!("對額外施法速度 (×{:.3}) 的 100% 同樣作用於法術迸發充能速度", cast_more_factor);
            push_stat_src(&mut agg, "法術迸發充能速度 (More)", "穩紮穩打", &det, format!("額外 {:+.1}%", eq_more_pct));
            push_stat_src(&mut agg, "法術迸發充能恢復速度", "穩紮穩打", &det, format!("額外 {:+.1}% (More)", eq_more_pct));
        }
        if !agg.play_safe_more_charge_parsed {
            agg.spell_burst_charge_more_pct.push(-33.0);
            push_stat_src(
                &mut agg,
                "法術迸發充能速度 (More)",
                "穩紮穩打",
                "額外 -33% 法術迸發充能速度",
                "額外 -33.0%".to_string(),
            );
            push_stat_src(
                &mut agg,
                "法術迸發充能恢復速度",
                "穩紮穩打",
                "額外 -33% 法術迸發充能速度",
                "額外 -33.0% (More)".to_string(),
            );
        }
        if !agg.play_safe_more_dmg_parsed && skill.is_spell && agg.spell_burst_max > 0 {
            agg.more_mods.push(ElemModEntry {
                elem_mask: 0x1F,
                value_pct: 40.0,
                group_key: Some("穩紮穩打_法術迸發擊中傷害".to_string()),
            });
            agg.sources.more.push(BucketSourceItem {
                source: "穩紮穩打".to_string(),
                detail: "法術迸發釋放的技能額外 +40% 擊中傷害".to_string(),
                value_text: "×1.400 (額外 +40.0%)".to_string(),
            });
        }
    }

    if has_insatiable_greed {
        let atk_inc_total = (if !skill.is_spell { ctx.baseline.increased_speed_pct } else { 0.0 })
            + agg.attack_speed_inc_pct;
        let gain = atk_inc_total * 1.5;
        if gain.abs() > 1e-4 {
            agg.spell_burst_charge_inc_pct += gain;
            let det = format!("對攻擊速度加成 ({:+.1}%) 的 150% 同樣作用於法術迸發充能速度", atk_inc_total);
            push_stat_src(&mut agg, "法術迸發充能速度 (Inc)", "慾求無厭", &det, format!("{:+.1}%", gain));
            push_stat_src(&mut agg, "法術迸發充能恢復速度", "慾求無厭", &det, format!("{:+.1}% (Inc)", gain));
        }
    }

    let spell_burst_max = agg.spell_burst_max.max(0);
    let sb_charge_inc_pct = agg.spell_burst_charge_inc_pct;
    let sb_charge_more_factor = product_more(&agg.spell_burst_charge_more_pct);
    let sb_charge_more_pct = (sb_charge_more_factor - 1.0) * 100.0;
    let sb_charge_mult = ((1.0 + sb_charge_inc_pct / 100.0).max(0.01) * sb_charge_more_factor).max(0.01);
    let sb_charge_speed_pct = sb_charge_mult * 100.0;
    let sb_charge_time_sec = 2.0 / sb_charge_mult;
    let sb_casts_per_sec = if spell_burst_max > 0 {
        // 滿充能啟動法術迸發：觸發核心技能本體 (1 發) + 消耗所有充能層數 (N 發) = N + 1 發（例如迸發 5 = 單輪 6 發）
        (spell_burst_max as f64 + 1.0) / sb_charge_time_sec
    } else {
        0.0
    };

    // 自動滿充能觸發法術迸發偵測（零 Regex，修正 else if 遮蔽無條件迸發的 Bug）
    let auto_spell_burst_active = if skill.is_spell && spell_burst_max > 0 {
        let mut unconditional_auto = false;
        let mut solid_river_threshold: Option<f64> = None;
        for block in &all_active_texts {
            for line in block.lines() {
                let l = line.trim();
                if let Some(th) = crate::effects::parse_solid_river_threshold_pct(l) {
                    solid_river_threshold =
                        Some(solid_river_threshold.map(|p| p.min(th)).unwrap_or(th));
                } else if (l.contains("法術迸發充能達到上限") || l.contains("法术迸发充能达到上限"))
                    && (l.contains("觸發核心") || l.contains("觸發被輔助技能") || l.contains("触发核心"))
                {
                    unconditional_auto = true;
                }
            }
        }
        if unconditional_auto {
            agg.sources.speed.push(BucketSourceItem {
                source: "自動法術迸發".to_string(),
                detail: format!(
                    "滿充能自動觸發：單輪 {}+1={} 發 ÷ {:.2}s（取代手動施速 {:.2}/s）",
                    spell_burst_max,
                    spell_burst_max + 1,
                    sb_charge_time_sec,
                    effective_speed
                ),
                value_text: format!("{:.2} 次/秒", sb_casts_per_sec),
            });
            true
        } else if let Some(th) = solid_river_threshold {
            if sb_charge_speed_pct + 1e-4 >= th {
                agg.sources.speed.push(BucketSourceItem {
                    source: "凝河:自動法術迸發".to_string(),
                    detail: format!(
                        "充能恢復速度 {:.1}% ≥ {:.0}% 門檻：單輪 {}+1={} 發 ÷ {:.2}s（取代手動施速 {:.2}/s）",
                        sb_charge_speed_pct,
                        th,
                        spell_burst_max,
                        spell_burst_max + 1,
                        sb_charge_time_sec,
                        effective_speed
                    ),
                    value_text: format!("{:.2} 次/秒", sb_casts_per_sec),
                });
                true
            } else {
                agg.sources.speed.push(BucketSourceItem {
                    source: "凝河:未達門檻".to_string(),
                    detail: format!(
                        "充能恢復速度 {:.1}% < {:.0}% 門檻，未啟動自動迸發（維持手動施速 {:.2}/s）",
                        sb_charge_speed_pct, th, effective_speed
                    ),
                    value_text: "未觸發".to_string(),
                });
                false
            }
        } else {
            false
        }
    } else {
        false
    };

    // 法術迸發動態縮放詞綴（零 Regex，修正凝河改吃總充能速度含 More）
    {
        for block in &all_active_texts {
            for seg in block.split(|c| c == '；' || c == ';' || c == '\n') {
                let seg = seg.trim();
                if seg.is_empty() {
                    continue;
                }
                if spell_burst_max > 0 {
                    for rule in crate::effects::scan_per_sb_max_rules(seg) {
                        let raw_gain = rule.per_stack_pct * spell_burst_max as f64;
                        let gain = rule.cap_pct.map(|c| raw_gain.min(c)).unwrap_or(raw_gain);
                        if gain <= 1e-4 {
                            continue;
                        }
                        let det = format!("{}（當前 {} 層上限）", seg, spell_burst_max);
                        match rule.target {
                            crate::effects::PerSbMaxTarget::SpellDamage
                            | crate::effects::PerSbMaxTarget::AllDamage => {
                                let is_spell_only =
                                    rule.target == crate::effects::PerSbMaxTarget::SpellDamage;
                                if !is_spell_only || skill.is_spell {
                                    if rule.is_more {
                                        agg.more_mods.push(ElemModEntry {
                                            elem_mask: 0x1F,
                                            value_pct: gain,
                                            group_key: None,
                                        });
                                        agg.sources.more.push(BucketSourceItem {
                                            source: "法術迸發縮放".to_string(),
                                            detail: det,
                                            value_text: format!("×{:.3} (額外 +{:.1}%)", 1.0 + gain / 100.0, gain),
                                        });
                                    } else {
                                        agg.inc_mods.push(ElemModEntry {
                                            elem_mask: 0x1F,
                                            value_pct: gain,
                                            group_key: None,
                                        });
                                        agg.sources.inc.push(BucketSourceItem {
                                            source: "法術迸發縮放".to_string(),
                                            detail: det,
                                            value_text: format!("+{:.1}% (Inc)", gain),
                                        });
                                    }
                                }
                            }
                            crate::effects::PerSbMaxTarget::SkillArea => {
                                agg.skill_area_pct += gain;
                                push_stat_src(&mut agg, "技能範圍加成", "法術迸發縮放", &det, format!("+{:.1}%", gain));
                            }
                            crate::effects::PerSbMaxTarget::MoveSpeed => {
                                agg.move_speed_inc += gain;
                                let val = format!("+{:.1}%", gain);
                                push_stat_src(&mut agg, "移動速度 (增加)", "法術迸發縮放", &det, val.clone());
                                push_stat_src(&mut agg, "移動速度加成", "法術迸發縮放", &det, val);
                            }
                            crate::effects::PerSbMaxTarget::ProjSpeed => {
                                if rule.is_more {
                                    agg.proj_speed_more_pct.push(gain);
                                } else {
                                    agg.proj_speed_inc_pct += gain;
                                }
                                push_stat_src(&mut agg, "投射物速度", "法術迸發縮放", &det, format!("+{:.1}%", gain));
                            }
                        }
                    }
                }
                if skill.is_spell && spell_burst_max > 0 {
                    if let Some((step, per_v, cap_v)) = crate::effects::parse_charge_speed_to_hit_more(seg) {
                        if step > 0.0 {
                            let total_charge_bonus_pct = (sb_charge_mult - 1.0) * 100.0;
                            let stacks = (total_charge_bonus_pct.max(0.0) / step).floor();
                            let raw_gain = stacks * per_v;
                            let gain = cap_v.map(|c| raw_gain.min(c)).unwrap_or(raw_gain);
                            if gain > 1e-4 {
                                agg.more_mods.push(ElemModEntry {
                                    elem_mask: 0x1F,
                                    value_pct: gain,
                                    group_key: None,
                                });
                                agg.sources.more.push(BucketSourceItem {
                                    source: "凝河".to_string(),
                                    detail: format!(
                                        "{}（總充能速度加成 {:+.1}% → {:.0} 層）",
                                        seg, total_charge_bonus_pct, stacks
                                    ),
                                    value_text: format!("×{:.3} (額外 +{:.1}%)", 1.0 + gain / 100.0, gain),
                                });
                            }
                        }
                    }
                }
            }
        }
    }

    inp.agg = agg;
    inp.all_active_texts = all_active_texts;
    PhaseC2Output {
        has_play_safe,
        has_insatiable_greed,
        spell_burst_max,
        sb_charge_inc_pct,
        sb_charge_more_pct,
        sb_charge_speed_pct,
        sb_charge_time_sec,
        sb_casts_per_sec,
        auto_spell_burst_active,
    }
}

fn apply_phase_c3_c4_linkage_and_affliction(
    ctx: &BuildContext,
    inp: &mut BuildInputs,
    pa: &PhaseAOutput,
    pb: &mut PhaseBOutput,
    pc1: &PhaseC1Output,
    pc2: &PhaseC2Output,
) -> PhaseC34Output {
    let skill = &inp.skill;
    let mut agg = std::mem::take(&mut inp.agg);
    let all_active_texts = std::mem::take(&mut inp.all_active_texts);
    let linkage_eval = &inp.linkage_eval;
    let d = &ctx.defense;
    let final_str = pa.final_str;
    let final_dex = pa.final_dex;
    let final_int = pa.final_int;
    let effective_added_dmg_eff = pb.effective_added_dmg_eff;
    let main_skill_effective_level = pb.main_skill_effective_level;
    let mut raw_elem_min = pb.raw_elem_min;
    let mut raw_elem_max = pb.raw_elem_max;
    let mut total_added_flat_avg = pb.total_added_flat_avg;
    let mut slices = std::mem::take(&mut pb.slices);
    let mut base_flat_avg = pb.base_flat_avg;
    let total_sealed_mana_pct = inp.total_sealed_mana_pct;
    let total_sealed_life_pct = inp.total_sealed_life_pct;
    let base_speed_used = pc1.base_speed_used;
    let effective_speed = pc1.effective_speed;
    let skill_base_crit_rating = pc1.skill_base_crit_rating;
    let crit_base_src = pc1.crit_base_src.clone();
    let crit_base_detail = pc1.crit_base_detail.clone();
    let auto_spell_burst_active = pc2.auto_spell_burst_active;
    let sb_casts_per_sec = pc2.sb_casts_per_sec;
    let spell_burst_max = pc2.spell_burst_max;
    // =========================================================================
    // C3. 跨屬性連動（狂風 / 技能範圍→範圍傷害 / 移速→冷卻或攻施速 / 最大生命→護盾）與次階段防禦/資源動態縮放
    // =========================================================================
    {
        let base_life_for_pre = if d.max_life > 0.0 {
            d.max_life
        } else {
            ctx.hero.base_max_life()
        };
        let pre_life = ((base_life_for_pre + agg.life_flat + final_str * 0.2)
            * (1.0 + agg.life_inc / 100.0)
            * product_more(&agg.life_more))
            .max(1.0);

        // 附加等同於最大生命 X% 的護盾（由 `effects::LinkageEvaluation` 預先解析，零 Regex）
        for (pct, raw) in &linkage_eval.life_to_es_pcts {
            if *pct > 0.0 {
                let bonus_es = pre_life * (*pct / 100.0);
                agg.es_flat += bonus_es;
                push_stat_src(
                    &mut agg,
                    "護盾",
                    "生命轉護盾",
                    raw,
                    format!("+{:.0} 基礎護盾（生命 {:.0} × {:.0}%）", bonus_es, pre_life, pct),
                );
            }
        }

        let pre_es = ((d.max_energy_shield + agg.es_flat)
            * (1.0 + (agg.es_inc + final_int * 0.05 + agg.defense_inc_pct) / 100.0)
            * product_more(&agg.es_more))
            .max(0.0);
        let pre_mana = ((d.max_mana + agg.mana_flat + final_int * 0.5)
            * (1.0 + agg.mana_inc / 100.0)
            * product_more(&agg.mana_more))
            .max(0.0);
        let pre_armor = ((d.armor + agg.armor_flat)
            * (1.0 + (agg.armor_inc + agg.defense_inc_pct) / 100.0)
            * product_more(&agg.armor_more))
            .max(0.0);
        let pre_evasion = ((d.evasion + agg.evasion_flat)
            * (1.0 + (agg.evasion_inc + final_dex * 0.02 + agg.defense_inc_pct) / 100.0)
            * product_more(&agg.evasion_more))
            .max(0.0);

        // 預估「最近 4 秒實戰永續消耗魔力／生命」（供冰川魔盾、暴君的鐵腕、生息代償、舞鋒者的雙指、冥河潮汐、甦醒頭顱等動態堆傷）
        let (recent_4s_mana_spent, recent_4s_life_spent) = {
            let mut pre_sup_mult = 1.0_f64;
            let mut pre_bm_sup = false;
            let mut pre_trig_sup = false;
            if let Some(slot0) = ctx.active_skills.first() {
                for sup in slot0.supports.iter().flatten() {
                    if sup.name.trim().is_empty() {
                        continue;
                    }
                    let ns = sup.name.trim().replace(' ', "");
                    if ns.contains("耗能轉化") || ns.contains("耗能转化") {
                        pre_bm_sup = true;
                    }
                    let desc = FULL_SUPPORT_SKILLS
                        .iter()
                        .find(|s| s.name == sup.name.trim())
                        .map(|s| s.desc)
                        .unwrap_or(&sup.desc);
                    // 觸媒：靜止 / 觸媒：靜止攻擊 / 觸媒：止步攻擊 是「一直保持使用」被輔助技能（正常消耗資源並觸發使用詞綴），並非無視魔力的「觸發」
                    let is_auto_use_medium = ns.contains("觸媒：靜止")
                        || ns.contains("觸媒:靜止")
                        || ns.contains("觸媒：止步攻擊")
                        || ns.contains("觸媒:止步攻擊");
                    if !is_auto_use_medium
                        && (ns.contains("暴擊時釋放")
                            || ns.contains("擊中時釋放")
                            || ns.contains("引導時釋放")
                            || ns.contains("移動時釋放")
                            || ns.contains("受傷時釋放")
                            || ns.contains("釋放時觸發")
                            || ns.contains("自動觸發")
                            || ns.contains("触发")
                            || ns.contains("觸發")
                            || (ns.contains("觸媒") && desc.contains("觸發被輔助技能")))
                    {
                        pre_trig_sup = true;
                    }
                    let sp = support_level_seal_and_aura_params(&sup.name, sup.level, desc, 1);
                    pre_sup_mult *= sp.cost_mult;
                }
            }
            let pre_base_cost = if skill.is_spell {
                if skill.tags_display.contains("引導") {
                    8.0
                } else {
                    (14.0 + ((main_skill_effective_level as f64) - 20.0).max(-10.0) * 0.35).max(4.0)
                }
            } else {
                (10.0 + ((main_skill_effective_level as f64) - 20.0).max(-10.0) * 0.25).max(3.0)
            };
            let pre_cost_mult = pre_sup_mult
                * (1.0 + agg.mana_cost_inc_pct / 100.0).max(0.1)
                * product_more(&agg.mana_cost_more_pct);
            let pre_total_cast = agg
                .mana_cost_fixed_override
                .unwrap_or_else(|| (pre_base_cost * pre_cost_mult + agg.mana_cost_flat_add).max(0.0));
            let pre_conv = if pre_bm_sup {
                1.0
            } else {
                agg.mana_cost_to_life_pct.clamp(0.0, 100.0) / 100.0
            };
            let pre_is_trig = auto_spell_burst_active || pre_trig_sup;
            let pre_mana_cast = (pre_total_cast * (1.0 - pre_conv)
                + pre_mana * (agg.extra_mana_cost_pct_max / 100.0))
            .max(0.0);
            let pre_life_cast = (pre_total_cast * pre_conv
                + pre_life * (agg.extra_life_cost_pct_max / 100.0))
            .max(0.0);
            let pre_casts_sec = if auto_spell_burst_active {
                (sb_casts_per_sec / (1.0 + spell_burst_max as f64)).max(0.0)
            } else {
                effective_speed.max(0.0)
            };
            let pre_boiling: f64 = ctx
                .active_skills
                .iter()
                .filter(|a| a.enabled && a.name.contains("魔力沸騰"))
                .map(|_| 8.0)
                .sum();
            let pre_mana_sec = pre_mana_cast * pre_casts_sec
                + pre_mana * ((agg.extra_mana_drain_pct_sec + pre_boiling) / 100.0);
            let pre_life_sec = pre_life_cast * pre_casts_sec
                + pre_life * (agg.extra_life_drain_pct_sec / 100.0);
            // 編年史官方公式：角色初始每秒自然恢復 7 魔力 + 1.75% 最大魔力（魔源等光環已透過 passive_skills 進入 agg）
            let pre_mana_rec = ((7.0
                + pre_mana * (0.0175 + agg.mana_regen_pct_sec / 100.0)
                + agg.mana_regen_flat_sec)
                * (1.0 + agg.mana_regen_speed_inc / 100.0).max(0.0)
                + (agg.mana_on_hit_flat + pre_mana * (agg.mana_on_hit_pct / 100.0)) * pre_casts_sec
                + agg.mana_on_hit_icd_flat_sec
                + pre_mana * (agg.mana_on_hit_icd_pct_sec / 100.0))
            .max(0.0);
            let pre_life_rec = ((pre_life * (agg.life_regen_pct_sec / 100.0) + agg.life_regen_flat_sec)
                * (1.0 + agg.life_regen_speed_inc / 100.0).max(0.0)
                + (if agg.life_return_inc > 0.0 {
                    pre_life * 0.10 * (1.0 + agg.life_return_inc / 100.0)
                } else {
                    0.0
                })
                + (agg.life_on_hit_flat + pre_life * (agg.life_on_hit_pct / 100.0)) * pre_casts_sec
                + agg.life_on_hit_icd_flat_sec
                + pre_life * (agg.life_on_hit_icd_pct_sec / 100.0))
            .max(0.0);
            let pre_unsealed_mana = (pre_mana * (1.0 - total_sealed_mana_pct / 100.0).max(0.0)).max(0.0);
            let pre_unsealed_life = (pre_life * (1.0 - total_sealed_life_pct / 100.0).max(0.0)).max(0.0);
            let pre_base_unaffordable =
                !pre_is_trig && pre_mana_cast > pre_unsealed_mana + 1e-6 && pre_mana_cast > 0.0;
            // 「消耗 X% 當前魔力」不導致卡招，且每次按當下剩餘藍量扣除，穩態每秒實際扣藍不超過回魔淨空間
            let pre_cur_mana_burn_sec = compute_cur_mana_burn_sec(
                &agg.cur_mana_cost_sources,
                agg.extra_mana_cost_pct_cur,
                pre_unsealed_mana,
                pre_casts_sec,
                pre_mana_rec,
                pre_mana_sec,
                pre_base_unaffordable,
            );
            let pre_total_mana_demand_sec = pre_mana_sec + pre_cur_mana_burn_sec;
            let eff_mana_sec = if pre_base_unaffordable {
                0.0
            } else if pre_is_trig {
                pre_total_mana_demand_sec.min(pre_mana_rec)
            } else if pre_total_mana_demand_sec > pre_mana_rec {
                pre_mana_rec
            } else {
                pre_total_mana_demand_sec
            };
            let eff_life_sec = if pre_life_cast >= pre_unsealed_life && pre_life_cast > 0.0 {
                0.0
            } else if pre_life_sec > pre_life_rec {
                pre_life_rec
            } else {
                pre_life_sec
            };
            // 4 秒「最近」視窗內實際可消耗量（含起始滿資源池可支應的一次性爆發上限）
            (eff_mana_sec * 4.0, eff_life_sec * 4.0)
        };

        agg.recent_4s_mana_spent = recent_4s_mana_spent;
        agg.recent_4s_life_spent = recent_4s_life_spent;

        // 套用次階段動態縮放（護甲/閃避/生命/護盾/魔力/封印生命/最近 4 秒消耗/技能等級/角色等級）
        let pre_post_flat = agg.added_flat;
        apply_post_stat_scaling_lines(
            &mut agg,
            &skill,
            pre_life,
            pre_es,
            pre_mana,
            pre_armor,
            pre_evasion,
            total_sealed_life_pct,
            total_sealed_mana_pct,
            recent_4s_mana_spent,
            recent_4s_life_spent,
            main_skill_effective_level as i32,
        );
        // 同步動態疊加快照的附加點傷至實際有效傷害效用（effective_added_dmg_eff）
        for ds in &mut agg.dynamic_stacks {
            if ds.delta_flat_avg.abs() > 1e-6 {
                ds.delta_flat_avg *= effective_added_dmg_eff;
                if let Some(pos) = ds.steady_value_summary.find("附加均傷 +") {
                    let rest = &ds.steady_value_summary[pos..];
                    let end = rest.find(" · ").map(|i| pos + i).unwrap_or(ds.steady_value_summary.len());
                    ds.steady_value_summary.replace_range(
                        pos..end,
                        &format!("附加均傷 +{:.1}", ds.delta_flat_avg),
                    );
                }
            }
        }
        // 同步後置動態縮放新增的附加點傷（如冰川魔盾「最近每消耗魔力附加物理點傷」、每擁有生命/魔力附加點傷等）進傷害切片與面板
        let mut post_flat_changed = false;
        for e in ElemIdx::ALL {
            let idx = e as usize;
            let d_mn = agg.added_flat[idx].0 - pre_post_flat[idx].0;
            let d_mx = agg.added_flat[idx].1 - pre_post_flat[idx].1;
            if d_mn.abs() > 1e-6 || d_mx.abs() > 1e-6 {
                let scaled_mn = d_mn * effective_added_dmg_eff;
                let scaled_mx = d_mx * effective_added_dmg_eff;
                raw_elem_min[idx] += scaled_mn;
                raw_elem_max[idx] += scaled_mx;
                total_added_flat_avg += (scaled_mn + scaled_mx) / 2.0;
                post_flat_changed = true;
            }
        }
        if post_flat_changed {
            slices = build_damage_slices(&raw_elem_min, &raw_elem_max, &agg.conversions, &agg.gain_as_extra);
            base_flat_avg = slices.iter().map(|(_, _, mn, mx)| (mn + mx) / 2.0).sum();
        }

        // 甦醒頭顱等耗血門檻 → 護甲減傷穿透（由 `effects::LinkageEvaluation` 預先解析，零 Regex）
        if !skill.is_spell && pre_life > 0.0 {
            for (req_pct, pen_v, _) in &linkage_eval.recent_life_pen_rules {
                if *pen_v > 0.0 && recent_4s_life_spent >= pre_life * (*req_pct / 100.0) {
                    agg.pen_armor_pct += *pen_v;
                    let det = format!(
                        "最近 4 秒耗血 {:.0} >= {:.0}% 最大生命",
                        recent_4s_life_spent, req_pct
                    );
                    let val = format!("+{:.1}% 護甲穿透", pen_v);
                    let item = BucketSourceItem {
                        source: "甦醒頭顱/耗血門檻".to_string(),
                        detail: det.clone(),
                        value_text: val.clone(),
                    };
                    agg.sources.pen_armor.push(item.clone());
                    push_pen_source(&mut agg, item, 0x20);
                    push_stat_src(
                        &mut agg,
                        "護甲減傷穿透",
                        "甦醒頭顱/耗血門檻",
                        &det,
                        val,
                    );
                }
            }
        }

        // 0) 寒枝扭結：技能範圍增減 → 投射物速度
        if agg.skill_area_pct.abs() > 1e-4 {
            for (r, raw) in &linkage_eval.area_to_proj_speed_rules {
                let bonus = agg.skill_area_pct * (*r / 100.0);
                if bonus.abs() > 1e-4 {
                    agg.proj_speed_inc_pct += bonus;
                    push_stat_src(
                        &mut agg,
                        "投射物速度",
                        "範圍轉投速",
                        raw,
                        format!("{:+.1}% (Inc)", bonus),
                    );
                }
            }
        }

        // 1) 狂風（Gale）：對投射物速度加成（僅 Inc%）的 60% 同樣作用於對投射物傷害的額外加成（More%），全域限生效 1 次
        if let Some(ratio_pct) = linkage_eval.gale_ratio_pct {
            if skill.has_proj && agg.proj_speed_inc_pct.abs() > 1e-4 {
                let more_bonus = agg.proj_speed_inc_pct * (ratio_pct / 100.0);
                if more_bonus.abs() > 1e-4 {
                    agg.more_mods.push(ElemModEntry {
                        elem_mask: 0x1F,
                        value_pct: more_bonus,
                        group_key: None,
                    });
                    let det = format!(
                        "投射物速度加成 ({:+.1}% Inc) × {:.0}% → 投射物額外傷害（不含額外投射物速度）",
                        agg.proj_speed_inc_pct, ratio_pct
                    );
                    agg.sources.more.push(BucketSourceItem {
                        source: "狂風 (投射物速度連動)".to_string(),
                        detail: det.clone(),
                        value_text: format!(
                            "×{:.3} (額外 {:+.1}%)",
                            (1.0 + more_bonus / 100.0).max(0.0),
                            more_bonus
                        ),
                    });
                    push_stat_src(
                        &mut agg,
                        "投射物速度",
                        "狂風",
                        &det,
                        format!("額外 {:+.1}% 投射物傷害", more_bonus),
                    );
                }
            }
        }

        // 1b) 盲眼之視：投射物速度加成 → 投射物傷害（Inc）
        if skill.has_proj && agg.proj_speed_inc_pct.abs() > 1e-4 {
            for (r, raw) in &linkage_eval.proj_speed_to_inc_ratios {
                let inc_bonus = agg.proj_speed_inc_pct * (*r / 100.0);
                if inc_bonus.abs() > 1e-4 {
                    agg.inc_mods.push(ElemModEntry {
                        elem_mask: 0x1F,
                        value_pct: inc_bonus,
                        group_key: None,
                    });
                    agg.sources.inc.push(BucketSourceItem {
                        source: "投射物速度連動 (Inc)".to_string(),
                        detail: raw.clone(),
                        value_text: format!("{:+.1}% (Inc)", inc_bonus),
                    });
                }
            }
        }

        // 2) 技能範圍加成同樣作用於範圍傷害（支援上限裁切與 Inc/More 區分）
        if skill.has_area && agg.skill_area_pct.abs() > 1e-4 {
            if let Some((r, is_more, cap_v, _)) = linkage_eval.area_to_dmg_rules.first() {
                let raw_bonus = agg.skill_area_pct * (*r / 100.0);
                let bonus = cap_v.map(|c| raw_bonus.min(c)).unwrap_or(raw_bonus);
                let det = if let Some(c) = cap_v {
                    format!(
                        "技能範圍加成 ({:+.1}%) × {:.0}%（上限 +{:.0}%）同樣作用於範圍傷害",
                        agg.skill_area_pct, r, c
                    )
                } else {
                    format!(
                        "技能範圍加成 ({:+.1}%) × {:.0}% 同樣作用於範圍傷害",
                        agg.skill_area_pct, r
                    )
                };
                if *is_more {
                    agg.more_mods.push(ElemModEntry {
                        elem_mask: 0x1F,
                        value_pct: bonus,
                        group_key: None,
                    });
                    agg.sources.more.push(BucketSourceItem {
                        source: "範圍連動".to_string(),
                        detail: det,
                        value_text: format!(
                            "×{:.3} (額外 {:+.1}%)",
                            (1.0 + bonus / 100.0).max(0.0),
                            bonus
                        ),
                    });
                } else {
                    agg.inc_mods.push(ElemModEntry {
                        elem_mask: 0x1F,
                        value_pct: bonus,
                        group_key: None,
                    });
                    agg.sources.inc.push(BucketSourceItem {
                        source: "範圍連動".to_string(),
                        detail: det,
                        value_text: format!("{:+.1}% (Inc)", bonus),
                    });
                }
            }
        }

        // 3) 移動速度加成同樣作用於位移冷卻回復速度 / 攻施速
        if agg.move_speed_inc.abs() > 1e-4 {
            if let Some((r, is_cd, raw)) = linkage_eval.move_speed_to_stat_rules.first() {
                let bonus = agg.move_speed_inc * (*r / 100.0);
                if *is_cd {
                    agg.skill_cooldown_pct += bonus;
                    push_stat_src(&mut agg, "技能冷卻回復速度", "移速連動", raw, format!("{:+.1}%", bonus));
                } else {
                    agg.speed_pct += bonus;
                    push_stat_src(&mut agg, "攻施速", "移速連動", raw, format!("{:+.1}%", bonus));
                }
            }
        }
    }

    // 結算暴擊乘區、雙倍傷害與更新攻施速（須在 C3 後置動態縮放與移速連動之後）
    let base_crit_rating = skill_base_crit_rating + agg.flat_crit_rating;
    let total_crit_rating_pct = ctx.baseline.increased_crit_rating_pct + agg.crit_rating_pct;
    let crit_rating_more_factor = product_more(&agg.more_crit_rating_pct);
    let final_crit_rating =
        (base_crit_rating * (1.0 + total_crit_rating_pct / 100.0) * crit_rating_more_factor)
            .max(0.0);
    let mut effective_crit_chance_pct = if agg.dirge_war_always_crit {
        100.0
    } else {
        ((base_crit_rating / 100.0) * (1.0 + total_crit_rating_pct / 100.0) * crit_rating_more_factor)
            .clamp(0.0, 100.0)
    };
    if agg.lucky_crit && effective_crit_chance_pct < 100.0 {
        let c = effective_crit_chance_pct / 100.0;
        effective_crit_chance_pct = (1.0 - (1.0 - c) * (1.0 - c)) * 100.0;
    }
    let effective_crit_chance = effective_crit_chance_pct / 100.0;
    let total_crit_dmg_pct = if agg.crit_no_extra_dmg {
        100.0
    } else {
        (ctx.baseline.crit_damage_pct + agg.crit_damage_pct).max(100.0)
    };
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
    let double_damage_chance_uncapped_pct =
        (ctx.baseline.double_damage_chance_pct + agg.double_damage_pct).max(0.0);
    let double_damage_chance_pct = double_damage_chance_uncapped_pct.clamp(0.0, 100.0);
    let double_damage_factor = 1.0 + double_damage_chance_pct / 100.0;

    // 同步 C3 後置縮放與移速連動可能新增的攻施速加成
    let total_speed_inc_pct = ctx.baseline.increased_speed_pct + agg.speed_pct;
    let speed_more_factor = product_more(&agg.more_speed_pct);
    let effective_speed = (base_speed_used
        * (1.0 + total_speed_inc_pct / 100.0)
        * speed_more_factor)
        .max(0.01);

    // =========================================================================
    // C4. 加劇 (Affliction) 與 [真實之焰]（由 `effects::LinkageEvaluation` 預先解析，零 Regex）
    // =========================================================================
    let affliction_max_pct: f64 = {
        let max_pct = linkage_eval.affliction.max_pct;
        if linkage_eval.affliction.has_true_flame && max_pct > 0.0 {
            let fire_more = max_pct * 0.65;
            agg.more_mods.push(ElemModEntry {
                elem_mask: ElemIdx::Fire.bit(),
                value_pct: fire_more,
                group_key: Some("真實之焰_加劇轉火焰擊中".to_string()),
            });
            push_more_source(
                &mut agg,
                BucketSourceItem {
                    source: "真實之焰".to_string(),
                    detail: format!("滿層加劇 ({:.1}%) × 65% 同樣作用於擊中火焰傷害", max_pct),
                    value_text: format!("×{:.3} (額外 +{:.1}% 火焰)", 1.0 + fire_more / 100.0, fire_more),
                },
                ElemIdx::Fire.bit(),
            );
        }
        max_pct
    };

    inp.agg = agg;
    inp.all_active_texts = all_active_texts;
    pb.raw_elem_min = raw_elem_min;
    pb.raw_elem_max = raw_elem_max;
    pb.total_added_flat_avg = total_added_flat_avg;
    pb.slices = slices;
    pb.base_flat_avg = base_flat_avg;
    PhaseC34Output {
        total_speed_inc_pct,
        speed_more_factor,
        effective_speed,
        base_crit_rating,
        total_crit_rating_pct,
        crit_rating_more_factor,
        final_crit_rating,
        effective_crit_chance,
        effective_crit_chance_pct,
        total_crit_dmg_pct,
        crit_factor,
        double_damage_chance_uncapped_pct,
        double_damage_chance_pct,
        double_damage_factor,
        affliction_max_pct,
    }
}

fn compute_phase_d_dps_and_subengines(
    ctx: &BuildContext,
    inp: &mut BuildInputs,
    pb: &mut PhaseBOutput,
    pc1: &PhaseC1Output,
    pc2: &PhaseC2Output,
    pc34: &PhaseC34Output,
) -> PhaseDOutput {
    let skill = &inp.skill;
    let mut agg = std::mem::take(&mut inp.agg);
    let all_active_texts = std::mem::take(&mut inp.all_active_texts);
    let slices = std::mem::take(&mut pb.slices);
    let base_flat_avg = pb.base_flat_avg;
    let global_more_factor = pc1.global_more_factor;
    let base_taken_pct = pc1.base_taken_pct;
    let base_speed_used = pc1.base_speed_used;
    let dot_curse_taken_pct = pc1.dot_curse_taken_pct;
    let curse_sys = &pc1.curse_sys;
    let frostbite_cold_taken_pct = pc1.frostbite_cold_taken_pct;
    let freeze_active = pc1.freeze_active;
    let auto_spell_burst_active = pc2.auto_spell_burst_active;
    let sb_casts_per_sec = pc2.sb_casts_per_sec;
    let total_speed_inc_pct = pc34.total_speed_inc_pct;
    let speed_more_factor = pc34.speed_more_factor;
    let effective_speed = pc34.effective_speed;
    let crit_factor = pc34.crit_factor;
    let double_damage_factor = pc34.double_damage_factor;
    let affliction_max_pct = pc34.affliction_max_pct;
    // =========================================================================
    // D. 逐切片套用：Inc（加算） × More（疊乘） × 抗性與穿透
    // =========================================================================
    let mut weighted_inc_sum = 0.0;
    let mut weighted_more_sum = 0.0;
    let mut weighted_taken_pct_sum = 0.0;
    let mut weighted_taken_factor_sum = 0.0;
    let mut weighted_res_factor_sum = 0.0;
    let mut weighted_pen_sum = 0.0;
    let mut pre_global_hit_sum = 0.0;
    let mut pre_global_hit_min = 0.0;
    let mut pre_global_hit_max = 0.0;
    let mut pre_global_non_dot_sum = 0.0;
    let mut pre_global_non_minion_sum = 0.0;

    for (final_elem, mask, mn, mx) in &slices {
        let amt = (mn + mx) * 0.5;
        // Inc 加算：所有符合該切片元素遮罩（含轉化來源元素）的非額外百分比加成直接相加
        let slice_inc_pct = ctx.baseline.increased_damage_pct
            + agg
                .inc_mods
                .iter()
                .filter(|m| (m.elem_mask & mask) != 0)
                .map(|m| m.value_pct)
                .sum::<f64>();
        let slice_inc_factor = (1.0 + slice_inc_pct / 100.0).max(0.0);

        let slice_non_dot_inc_pct = ctx.baseline.increased_damage_pct
            + agg
                .inc_mods
                .iter()
                .enumerate()
                .filter(|(idx, m)| !agg.dot_only_inc_indices.contains(idx) && (m.elem_mask & mask) != 0)
                .map(|(_, m)| m.value_pct)
                .sum::<f64>();
        let slice_non_dot_inc_factor = (1.0 + slice_non_dot_inc_pct / 100.0).max(0.0);

        let slice_non_minion_inc_pct = ctx.baseline.increased_damage_pct
            + agg
                .inc_mods
                .iter()
                .enumerate()
                .filter(|(idx, m)| !agg.minion_only_inc_indices.contains(idx) && (m.elem_mask & mask) != 0)
                .map(|(_, m)| m.value_pct)
                .sum::<f64>();
        let slice_non_minion_inc_factor = (1.0 + slice_non_minion_inc_pct / 100.0).max(0.0);

        // More 疊乘（官方公式：相同額外傷害詞綴先加總成 (1 + 合計%)，不同詞綴再彼此疊乘）
        let mut slice_more_factor = global_more_factor;
        let mut grouped_more: std::collections::BTreeMap<&str, f64> = std::collections::BTreeMap::new();
        for m in &agg.more_mods {
            if (m.elem_mask & mask) != 0 {
                if let Some(ref k) = m.group_key {
                    *grouped_more.entry(k.as_str()).or_insert(0.0) += m.value_pct;
                } else {
                    slice_more_factor *= (1.0 + m.value_pct / 100.0).max(0.0);
                }
            }
        }
        for sum_pct in grouped_more.values() {
            slice_more_factor *= (1.0 + sum_pct / 100.0).max(0.0);
        }

        let mut slice_non_dot_more_factor = global_more_factor;
        let mut grouped_non_dot: std::collections::BTreeMap<&str, f64> = std::collections::BTreeMap::new();
        for (idx, m) in agg.more_mods.iter().enumerate() {
            if !agg.dot_only_more_indices.contains(&idx) && (m.elem_mask & mask) != 0 {
                if let Some(ref k) = m.group_key {
                    *grouped_non_dot.entry(k.as_str()).or_insert(0.0) += m.value_pct;
                } else {
                    slice_non_dot_more_factor *= (1.0 + m.value_pct / 100.0).max(0.0);
                }
            }
        }
        for sum_pct in grouped_non_dot.values() {
            slice_non_dot_more_factor *= (1.0 + sum_pct / 100.0).max(0.0);
        }

        let mut slice_non_minion_more_factor = global_more_factor;
        let mut grouped_non_minion: std::collections::BTreeMap<&str, f64> = std::collections::BTreeMap::new();
        for (idx, m) in agg.more_mods.iter().enumerate() {
            if !agg.minion_only_more_indices.contains(&idx) && (m.elem_mask & mask) != 0 {
                if let Some(ref k) = m.group_key {
                    *grouped_non_minion.entry(k.as_str()).or_insert(0.0) += m.value_pct;
                } else {
                    slice_non_minion_more_factor *= (1.0 + m.value_pct / 100.0).max(0.0);
                }
            }
        }
        for sum_pct in grouped_non_minion.values() {
            slice_non_minion_more_factor *= (1.0 + sum_pct / 100.0).max(0.0);
        }

        // Q4：Taken 乘區：全域/元素詛咒為承受桶，冰結冰冷承受改採獨立乘區疊乘
        let slice_taken_pct = base_taken_pct + curse_sys.elem_taken_pct(*final_elem);
        let fb_mult = if *final_elem == ElemIdx::Cold {
            (1.0 + frostbite_cold_taken_pct / 100.0).max(0.0)
        } else {
            1.0
        };
        let slice_taken_factor = (1.0 + slice_taken_pct / 100.0).max(0.0) * fb_mult;

        // 抗性、護甲減傷與穿透（依火炬編年史 TLIDB 官方公式，人物與敵人相同算法）：
        // - 物理擊中：受敵人護甲減傷（有效率 100%）影響，並扣除護甲減傷穿透
        // - 非物理擊中（火/冰/電/腐蝕）：獨立受「元素/腐蝕抗性（扣對應抗性穿透）」×「護甲減傷 × 非物理護甲有效率(預設 0.6)（扣護甲減傷穿透）」影響
        let enemy_armor_mit = ctx.baseline.enemy_armor_mit_pct.clamp(0.0, 90.0);
        let non_phys_armor_eff = ctx.baseline.enemy_non_phys_armor_eff.clamp(0.0, 1.0);
        let (pen_pct, res_factor) = if *final_elem == ElemIdx::Phys {
            let eff_phys_pen = ctx.baseline.penetration_pct + agg.pen_armor_pct;
            let eff_armor_mit = enemy_armor_mit - eff_phys_pen;
            (eff_phys_pen, (1.0 - eff_armor_mit / 100.0).max(0.0))
        } else {
            let eff_pen = ctx.baseline.penetration_pct + agg.pen_elem[*final_elem as usize];
            let eff_res = ctx.baseline.enemy_resistance_pct - eff_pen;
            let res_mult = (1.0 - eff_res / 100.0).max(0.0);
            let eff_armor_mit = enemy_armor_mit * non_phys_armor_eff - agg.pen_armor_pct;
            let armor_mult = (1.0 - eff_armor_mit / 100.0).max(0.0);
            (eff_pen, res_mult * armor_mult)
        };

        let slice_mult = slice_inc_factor * slice_more_factor * slice_taken_factor * res_factor;
        pre_global_hit_min += mn * slice_mult;
        pre_global_hit_max += mx * slice_mult;
        pre_global_hit_sum += amt * slice_mult;
        pre_global_non_dot_sum += amt * slice_non_dot_inc_factor * slice_non_dot_more_factor * slice_taken_factor * res_factor;
        pre_global_non_minion_sum += amt * slice_non_minion_inc_factor * slice_non_minion_more_factor * slice_taken_factor * res_factor;
        weighted_inc_sum += amt * slice_inc_pct;
        weighted_more_sum += amt * slice_more_factor;
        weighted_taken_pct_sum += amt * slice_taken_pct;
        weighted_taken_factor_sum += amt * slice_taken_factor;
        weighted_res_factor_sum += amt * res_factor;
        weighted_pen_sum += amt * pen_pct;
    }

    let (eff_inc_pct, eff_more_factor, eff_taken_pct, eff_taken_factor, eff_res_factor, eff_pen_pct) = if base_flat_avg > 0.0 {
        (
            weighted_inc_sum / base_flat_avg,
            weighted_more_sum / base_flat_avg,
            weighted_taken_pct_sum / base_flat_avg,
            weighted_taken_factor_sum / base_flat_avg,
            weighted_res_factor_sum / base_flat_avg,
            weighted_pen_sum / base_flat_avg,
        )
    } else {
        let enemy_armor_mit = ctx.baseline.enemy_armor_mit_pct.clamp(0.0, 90.0);
        let non_phys_armor_eff = ctx.baseline.enemy_non_phys_armor_eff.clamp(0.0, 1.0);
        let fallback_pen = ctx.baseline.penetration_pct
            + agg.pen_elem[skill.primary_elem as usize];
        let fallback_res = if skill.primary_elem == ElemIdx::Phys {
            (1.0 - (enemy_armor_mit - (ctx.baseline.penetration_pct + agg.pen_armor_pct)) / 100.0).max(0.0)
        } else {
            let rm = (1.0 - (ctx.baseline.enemy_resistance_pct - fallback_pen) / 100.0).max(0.0);
            let am = (1.0 - (enemy_armor_mit * non_phys_armor_eff - agg.pen_armor_pct) / 100.0).max(0.0);
            rm * am
        };
        let mask = skill.primary_elem.bit();
        let fallback_inc = ctx.baseline.increased_damage_pct
            + agg
                .inc_mods
                .iter()
                .filter(|m| (m.elem_mask & mask) != 0)
                .map(|m| m.value_pct)
                .sum::<f64>();
        let mut fallback_more = global_more_factor;
        let mut grouped_more: std::collections::BTreeMap<&str, f64> = std::collections::BTreeMap::new();
        for m in &agg.more_mods {
            if (m.elem_mask & mask) != 0 {
                if let Some(ref k) = m.group_key {
                    *grouped_more.entry(k.as_str()).or_insert(0.0) += m.value_pct;
                } else {
                    fallback_more *= (1.0 + m.value_pct / 100.0).max(0.0);
                }
            }
        }
        for sum_pct in grouped_more.values() {
            fallback_more *= (1.0 + sum_pct / 100.0).max(0.0);
        }
        let fallback_taken_pct = base_taken_pct + curse_sys.elem_taken_pct(skill.primary_elem);
        let fallback_fb_mult = if skill.primary_elem == ElemIdx::Cold {
            (1.0 + frostbite_cold_taken_pct / 100.0).max(0.0)
        } else {
            1.0
        };
        let fallback_taken_factor = (1.0 + fallback_taken_pct / 100.0).max(0.0) * fallback_fb_mult;
        (fallback_inc, fallback_more, fallback_taken_pct, fallback_taken_factor, fallback_res, fallback_pen)
    };
    let eff_inc_factor = (1.0 + eff_inc_pct / 100.0).max(0.0);
    let eff_enemy_res_pct = ctx.baseline.enemy_resistance_pct - eff_pen_pct;

    // 相容舊版 tli_build.json 快取：直接掃描所有生效文字補捉「三生有幸 / 傷害非常幸運 / 傷害不幸」
    for txt in &all_active_texts {
        if txt.contains("三生有幸") || txt.contains("傷害非常幸運") || txt.contains("伤害非常幸运") {
            agg.very_lucky_damage = true;
        }
        if txt.contains("傷害不幸") || txt.contains("伤害不幸") {
            agg.unlucky_damage = true;
        }
    }
    // 依官方 TLIDB 抵銷規則：非常幸運 + 不幸 → 幸運；幸運 + 不幸 → 普通
    let (eff_very_lucky_damage, eff_lucky_damage, eff_unlucky_damage) = match (
        agg.very_lucky_damage,
        agg.lucky_damage,
        agg.unlucky_damage,
    ) {
        (true, _, false) => (true, true, false),
        (true, _, true) => (false, true, false),
        (false, true, false) => (false, true, false),
        (false, true, true) => (false, false, false),
        (false, false, true) => (false, false, true),
        (false, false, false) => (false, false, false),
    };
    // 依均勻分布 [a, b] 解析解計算精確期望倍率：
    // - 普通 (1次): E1 = (a + b) / 2
    // - 傷害幸運 (2次取大): E2 = (a + 2b) / 3 => mult = 2(a + 2b) / (3(a + b))
    // - 三生有幸／傷害非常幸運 (3次取大): E3 = (a + 3b) / 4 => mult = (a + 3b) / (2(a + b))
    // - 傷害不幸 (2次取小): Eunlucky = (2a + b) / 3 => mult = 2(2a + b) / (3(a + b))
    let (hit_min_ratio, hit_max_ratio) = if pre_global_hit_sum > 1e-9 {
        (
            (pre_global_hit_min / pre_global_hit_sum).clamp(0.0, 1.0),
            (pre_global_hit_max / pre_global_hit_sum).max(1.0),
        )
    } else {
        (1.0, 1.0)
    };
    let lucky_damage_mult = {
        let a = pre_global_hit_min;
        let b = pre_global_hit_max.max(a);
        let denom = a + b;
        if denom <= 1e-9 {
            1.0
        } else if eff_very_lucky_damage {
            (a + 3.0 * b) / (2.0 * denom)
        } else if eff_lucky_damage {
            (2.0 * (a + 2.0 * b)) / (3.0 * denom)
        } else if eff_unlucky_damage {
            (2.0 * (2.0 * a + b)) / (3.0 * denom)
        } else {
            1.0
        }
    };

    // 影襲（Shadow Strike）幻影數量與幻影傷害結算（由 `effects::PhantomMods` 驅動，零 Regex）
    let shadow_strike_phantom_mult = if skill.tags_display.contains("影襲") {
        let mut ph = crate::effects::PhantomMods::default();
        for (idx, sup_name) in ctx.main_skill.support_names.iter().enumerate() {
            if sup_name == "碎冰刺擊：冰裂（崇高）" {
                if freeze_active {
                    if let Some(&raw_m) = ctx.main_skill.support_more_multipliers_pct.get(idx) {
                        let ph_more = (((1.0 + raw_m / 100.0) / 1.20) - 1.0) * 100.0;
                        if ph_more > 0.0 {
                            ph.more_pct_list.push(ph_more);
                        }
                    }
                }
                continue;
            }
            if let Some(entry) = FULL_SUPPORT_SKILLS.iter().find(|s| s.name == sup_name.as_str()) {
                for seg in entry.desc.split(|c| c == '；' || c == ';' || c == '\n') {
                    ph.accumulate_from_segment(seg.trim());
                }
            }
        }
        for block in &all_active_texts {
            for seg in block.split(|c| c == '；' || c == ';' || c == '\n') {
                ph.accumulate_from_segment(seg.trim());
            }
        }

        let phantom_count = ph.count_expected.max(0.0);
        if phantom_count > 1e-4 {
            let total_mult = ph.total_multiplier();
            let phantom_hit_equiv = phantom_count.min(1.0) + (phantom_count - 1.0).max(0.0) * 0.30;
            let phantom_dmg_mult =
                (1.0 + ph.inc_pct / 100.0).max(0.0) * product_more(&ph.more_pct_list);
            agg.sources.more.push(BucketSourceItem {
                source: "影襲·幻影".to_string(),
                detail: format!(
                    "{:.2} 隻幻影（首隻 100% + 後續 30% 散彈衰減 = 等價 {:.2} 隻）× 幻影傷害倍率 ×{:.3} + 本體 1.0",
                    phantom_count, phantom_hit_equiv, phantom_dmg_mult
                ),
                value_text: format!("×{:.3} (+{:.1}%)", total_mult, (total_mult - 1.0) * 100.0),
            });
            total_mult
        } else {
            1.0
        }
    } else {
        1.0
    };

    let hit_count_per_cast = ctx.main_skill.hit_count_per_cast.max(1);
    let avg_hit = pre_global_hit_sum
        * crit_factor
        * double_damage_factor
        * lucky_damage_mult
        * shadow_strike_phantom_mult;
    let dps_effective_speed = if auto_spell_burst_active {
        sb_casts_per_sec
    } else {
        effective_speed
    };
    let estimated_dps = avg_hit * dps_effective_speed * (hit_count_per_cast as f64);

    // =========================================================================
    // D2. 獨立子引擎（排除已計入主池的 DoT/召喚詞綴，徹底根除雙算並輸出完整拆解快照）
    // =========================================================================
    let total_dot_taken_pct = dot_curse_taken_pct + agg.dot_taken_pct;
    let dot_sub = crate::effects::DotSubEngineResult::evaluate(
        &all_active_texts,
        &skill.tags_display,
        pre_global_non_dot_sum,
        affliction_max_pct,
        total_dot_taken_pct,
        agg.reap_recovery_pct,
    );
    let estimated_dot_dps = dot_sub.estimated_dps;
    let dot_subengine = if dot_sub.has_dot_skill {
        Some(DotSubEngineSummary {
            has_dot_skill: dot_sub.has_dot_skill,
            base_hit_sum: dot_sub.base_hit_sum,
            inc_pct: dot_sub.inc_pct,
            more_list: dot_sub.more_list.clone(),
            affliction_max_pct: dot_sub.affliction_max_pct,
            dot_curse_taken_pct: dot_sub.dot_curse_taken_pct,
            reap_sec: dot_sub.reap_sec,
            reap_recovery_pct: dot_sub.reap_recovery_pct,
            estimated_dps: dot_sub.estimated_dps,
        })
    } else {
        None
    };

    let non_minion_avg_hit = pre_global_non_minion_sum
        * crit_factor
        * double_damage_factor
        * lucky_damage_mult
        * shadow_strike_phantom_mult;
    let minion_sub = crate::effects::MinionSubEngineResult::evaluate(
        &all_active_texts,
        &skill.tags_display,
        skill.is_spell,
        non_minion_avg_hit,
        base_speed_used,
        total_speed_inc_pct,
        speed_more_factor,
    );
    let estimated_minion_dps = minion_sub.estimated_dps;
    let minion_subengine = if minion_sub.has_minion_skill {
        Some(MinionSubEngineSummary {
            has_minion_skill: minion_sub.has_minion_skill,
            is_sentry: minion_sub.is_sentry,
            base_avg_hit: minion_sub.base_avg_hit,
            inc_pct: minion_sub.inc_pct,
            more_list: minion_sub.more_list.clone(),
            speed_inc_pct: minion_sub.speed_inc_pct,
            speed_more_list: minion_sub.speed_more_list.clone(),
            effective_freq: minion_sub.effective_freq,
            base_count: minion_sub.base_count,
            count_bonus: minion_sub.count_bonus,
            total_count: minion_sub.total_count,
            has_same_freq_resonance: minion_sub.has_same_freq_resonance,
            estimated_dps: minion_sub.estimated_dps,
        })
    } else {
        None
    };

    inp.agg = agg;
    inp.all_active_texts = all_active_texts;
    pb.slices = slices;
    PhaseDOutput {
        eff_inc_pct,
        eff_inc_factor,
        eff_more_factor,
        eff_taken_pct,
        eff_taken_factor,
        eff_res_factor,
        eff_pen_pct,
        eff_enemy_res_pct,
        eff_lucky_damage,
        eff_very_lucky_damage,
        hit_min_ratio,
        hit_max_ratio,
        lucky_damage_mult,
        avg_hit,
        hit_count_per_cast,
        dps_effective_speed,
        estimated_dps,
        estimated_dot_dps,
        estimated_minion_dps,
        dot_subengine,
        minion_subengine,
    }
}

fn compute_phase_e_survival_and_status(
    ctx: &BuildContext,
    inp: BuildInputs,
    pa: PhaseAOutput,
    pb: PhaseBOutput,
    pc1: PhaseC1Output,
    pc2: PhaseC2Output,
    pc34: PhaseC34Output,
    pd: PhaseDOutput,
) -> DpsResult {
    let BuildInputs {
        skill,
        mut agg,
        offhand_locked,
        pact_eval,
        granted_supports,
        all_active_texts,
        blessing_sys,
        fervor_sys,
        linkage_eval,
        trait_levels,
        final_elixir_inc_pct,
        final_elixir_more_mult,
        has_pharmacology,
        final_elixir_mult,
        elixir_bottle_moon_active,
        total_sealed_mana_pct,
        total_sealed_life_pct,
        aura_statuses,
        ..
    } = inp;
    let PhaseAOutput {
        final_str,
        final_dex,
        final_int,
        main_attr_label,
        main_attr_more_pct,
    } = pa;
    let PhaseBOutput {
        skill_flat_avg,
        total_added_flat_avg,
        base_flat_avg,
        main_skill_base_level,
        main_skill_effective_level,
        over20_tier1,
        over20_tier2,
        skill_over20_more_factor,
        has_towering_presence,
        main_is_two_handed,
        has_conspire,
        together_final_pct,
        three_saints_blocked_elem_levels,
        ..
    } = pb;
    let slices_snapshot = pb.slices;
    let PhaseC1Output {
        focus_blessing_max,
        agility_blessing_max,
        tenacity_blessing_max,
        focus_blessing_stacks,
        agility_blessing_stacks,
        tenacity_blessing_stacks,
        tenacity_dr_factor,
        fervor_rating,
        fervor_effect_pct,
        buffs_sys,
        curse_sys,
        auto_curse_notes,
        base_taken_pct,
        fire_cap,
        cold_cap,
        light_cap,
        ero_cap,
        fire_res_uncapped,
        cold_res_uncapped,
        light_res_uncapped,
        ero_res_uncapped,
        fire_res,
        cold_res,
        light_res,
        ero_res,
        frostbite_active,
        frostbite_rating,
        frostbite_hard_cap,
        frostbite_effect_pct,
        frostbite_cold_taken_pct,
        freeze_active,
        cannot_frostbite,
        frostbite_max_bonus,
        main_hand_single_base_speed,
        off_hand_single_base_speed,
        is_dual_wield,
        off_hand_is_shield,
        ..
    } = pc1;
    let PhaseC2Output {
        has_play_safe,
        has_insatiable_greed,
        spell_burst_max,
        sb_charge_inc_pct,
        sb_charge_more_pct,
        sb_charge_speed_pct,
        sb_charge_time_sec,
        sb_casts_per_sec,
        auto_spell_burst_active,
    } = pc2;
    let PhaseC34Output {
        total_speed_inc_pct,
        speed_more_factor,
        effective_speed,
        base_crit_rating,
        total_crit_rating_pct,
        crit_rating_more_factor,
        final_crit_rating,
        effective_crit_chance,
        effective_crit_chance_pct,
        total_crit_dmg_pct,
        crit_factor,
        double_damage_chance_uncapped_pct,
        double_damage_chance_pct,
        double_damage_factor,
        affliction_max_pct,
    } = pc34;
    let PhaseDOutput {
        eff_inc_pct,
        eff_inc_factor,
        eff_more_factor,
        eff_taken_pct,
        eff_taken_factor,
        eff_res_factor,
        eff_pen_pct,
        eff_enemy_res_pct,
        eff_lucky_damage,
        eff_very_lucky_damage,
        hit_min_ratio,
        hit_max_ratio,
        lucky_damage_mult,
        avg_hit,
        hit_count_per_cast,
        dps_effective_speed,
        estimated_dps,
        estimated_dot_dps,
        estimated_minion_dps,
        dot_subengine,
        minion_subengine,
    } = pd;
    let d = &ctx.defense;
    let _ = (
        main_skill_base_level,
        main_skill_effective_level,
        over20_tier1,
        over20_tier2,
        skill_over20_more_factor,
        has_towering_presence,
        main_is_two_handed,
        has_conspire,
        together_final_pct,
        three_saints_blocked_elem_levels,
        effective_speed,
        final_crit_rating,
        effective_crit_chance_pct,
        lucky_damage_mult,
        hit_count_per_cast,
    );
    // =========================================================================
    // E. 生存、資源、護甲公式（依火炬編年史 TLIDB 官方公式）與 91TOB 完整屬性面板
    // =========================================================================
    let char_lv = ctx.hero.effective_character_level();
    let base_life = if d.max_life > 0.0 {
        d.max_life
    } else {
        ctx.hero.base_max_life()
    };
    let base_mana = if d.max_mana > 0.0 {
        d.max_mana
    } else {
        ctx.hero.base_max_mana()
    };
    let life_from_str = final_str * 0.2;
    let evasion_inc_from_dex = final_dex * 0.02;
    let es_inc_from_int = final_int * 0.05;
    let mana_from_int = final_int * 0.5;

    if d.max_life <= 0.0 {
        push_stat_src(
            &mut agg,
            "生命",
            &format!("角色基礎 Lv.{}", char_lv),
            &format!("初始 50 + 每級 13 × {}", char_lv - 1),
            format!("+{:.0}", base_life),
        );
    }
    if life_from_str > 0.05 {
        push_stat_src(
            &mut agg,
            "生命",
            "力量加成",
            &format!("力量 {:.0} × 0.2", final_str),
            format!("+{:.1}", life_from_str),
        );
    }
    if d.max_mana <= 0.0 {
        push_stat_src(
            &mut agg,
            "魔力",
            &format!("角色基礎 Lv.{}", char_lv),
            &format!("初始 40 + 每級 5 × {}", char_lv - 1),
            format!("+{:.0}", base_mana),
        );
    }
    if mana_from_int > 0.05 {
        push_stat_src(
            &mut agg,
            "魔力",
            "智慧加成",
            &format!("智慧 {:.0} × 0.5", final_int),
            format!("+{:.1}", mana_from_int),
        );
    }

    let life_more_factor = product_more(&agg.life_more);
    let final_life = ((base_life + agg.life_flat + life_from_str)
        * (1.0 + agg.life_inc / 100.0)
        * life_more_factor)
        .max(1.0);

    let es_total_inc = agg.es_inc + es_inc_from_int + agg.defense_inc_pct;
    let es_more_factor = product_more(&agg.es_more);
    let final_es = ((d.max_energy_shield + agg.es_flat)
        * (1.0 + es_total_inc / 100.0)
        * es_more_factor)
        .max(0.0);

    let mana_more_factor = product_more(&agg.mana_more);
    let final_mana = ((base_mana + agg.mana_flat + mana_from_int)
        * (1.0 + agg.mana_inc / 100.0)
        * mana_more_factor)
        .max(0.0);

    let armor_total_inc = agg.armor_inc + agg.defense_inc_pct;
    let armor_more_factor = product_more(&agg.armor_more);
    let final_armor = ((d.armor + agg.armor_flat)
        * (1.0 + armor_total_inc / 100.0)
        * armor_more_factor)
        .max(0.0);

    let evasion_total_inc = agg.evasion_inc + evasion_inc_from_dex + agg.defense_inc_pct;
    let evasion_more_factor = product_more(&agg.evasion_more);
    let final_evasion = ((d.evasion + agg.evasion_flat)
        * (1.0 + evasion_total_inc / 100.0)
        * evasion_more_factor)
        .max(0.0);

    // 火炬編年史官方護甲公式（敵人 90 級：3000 + 300×90 = 30000；上限 80%；非物理基礎生效 60% + 護甲有效率加成）
    let armor_phys_mit_raw = if final_armor > 0.0 {
        (final_armor / (0.9 * final_armor + 30000.0)).max(0.0)
    } else {
        0.0
    };
    let armor_phys_mit = armor_phys_mit_raw.clamp(0.0, 0.80);
    let non_phys_eff_ratio = (0.60 + agg.non_phys_armor_eff_pct / 100.0).clamp(0.0, 1.0);
    let armor_non_phys_mit = (armor_phys_mit * non_phys_eff_ratio).clamp(0.0, 0.85);

    // 閃避率估算（預設上限 75%，零 Regex，支援 `(2–3)%` 範圍）
    let dodge_cap_add: f64 = all_active_texts
        .iter()
        .map(|t| crate::effects::parse_helpers::scan_dodge_cap_bonus_pct(t))
        .sum();
    let dodge_cap_pct = (75.0 + dodge_cap_add).clamp(0.0, 100.0);
    let dodge_chance_raw = if final_evasion > 0.0 {
        (final_evasion / (final_evasion + 20000.0)).max(0.0)
    } else {
        0.0
    };
    let dodge_chance = dodge_chance_raw.clamp(0.0, dodge_cap_pct / 100.0);

    // （抗性與上限已提前至 Section D 前計算，基礎 60%，最高 90%）

    let global_dr_uncapped = (d.global_dr_pct + agg.global_dr_pct).max(0.0);
    let total_global_dr = global_dr_uncapped.clamp(0.0, 90.0);
    let global_factor = ((1.0 - total_global_dr / 100.0) * tenacity_dr_factor).max(0.10);
    let phys_dr_uncapped = agg.phys_dr_pct.max(0.0);
    let phys_dr_clamped = phys_dr_uncapped.clamp(0.0, 90.0);
    let elem_dr_uncapped = agg.elem_dr_pct.max(0.0);
    let elem_dr_clamped = elem_dr_uncapped.clamp(0.0, 90.0);
    let hit_dr_uncapped = agg.hit_dr_pct.max(0.0);
    let hit_dr_clamped = hit_dr_uncapped.clamp(0.0, 90.0);
    let phys_dr_factor = (1.0 - phys_dr_clamped / 100.0).max(0.10);
    let elem_dr_factor = (1.0 - elem_dr_clamped / 100.0).max(0.10);
    let hit_dr_factor = (1.0 - hit_dr_clamped / 100.0).max(0.10);

    let total_pool = final_life + final_es;
    let base_phys_taken = ((1.0 - armor_phys_mit) * global_factor * phys_dr_factor * hit_dr_factor).max(0.04);
    let elem_taken_for = |res_pct: f64, is_elem: bool| -> f64 {
        let extra = if is_elem { elem_dr_factor } else { 1.0 };
        ((1.0 - res_pct / 100.0) * (1.0 - armor_non_phys_mit) * global_factor * extra * hit_dr_factor)
            .max(0.04)
    };
    let taken_by_elem = [
        base_phys_taken,
        elem_taken_for(light_res, true),
        elem_taken_for(cold_res, true),
        elem_taken_for(fire_res, true),
        elem_taken_for(ero_res, false),
    ];
    let calc_converted_max_hit = |from_idx: usize| -> f64 {
        let mut total_conv = 0.0_f64;
        for to_idx in 0..5 {
            if to_idx != from_idx {
                total_conv += agg.incoming_conv[from_idx][to_idx];
            }
        }
        let scale = if total_conv > 100.0 { 100.0 / total_conv } else { 1.0 };
        let mut blended = 0.0_f64;
        let mut used = 0.0_f64;
        for to_idx in 0..5 {
            if to_idx != from_idx && agg.incoming_conv[from_idx][to_idx] > 0.0 {
                let r = (agg.incoming_conv[from_idx][to_idx] * scale) / 100.0;
                blended += r * taken_by_elem[to_idx];
                used += r;
            }
        }
        blended += (1.0 - used).max(0.0) * taken_by_elem[from_idx];
        (total_pool / blended.max(0.04)).round()
    };
    let max_hit_phys = calc_converted_max_hit(ElemIdx::Phys as usize);
    let max_hit_fire = calc_converted_max_hit(ElemIdx::Fire as usize);
    let max_hit_cold = calc_converted_max_hit(ElemIdx::Cold as usize);
    let max_hit_light = calc_converted_max_hit(ElemIdx::Lightning as usize);
    let max_hit_ero = calc_converted_max_hit(ElemIdx::Erosion as usize);
    let elem_zh = ["物理", "閃電", "冰冷", "火焰", "腐蝕"];
    let mut incoming_conv_summary: Vec<String> = Vec::new();
    for from_idx in 0..5 {
        let mut total_conv = 0.0_f64;
        for to_idx in 0..5 {
            if to_idx != from_idx {
                total_conv += agg.incoming_conv[from_idx][to_idx];
            }
        }
        if total_conv > 0.01 {
            let scale = if total_conv > 100.0 { 100.0 / total_conv } else { 1.0 };
            let eff_total = total_conv.min(100.0);
            let mut parts: Vec<String> = Vec::new();
            for to_idx in 0..5 {
                if to_idx != from_idx && agg.incoming_conv[from_idx][to_idx] > 0.01 {
                    parts.push(format!("{} {:.1}%", elem_zh[to_idx], agg.incoming_conv[from_idx][to_idx] * scale));
                }
            }
            incoming_conv_summary.push(format!(
                "{}承傷轉化 {:.1}%（→ {}）",
                elem_zh[from_idx],
                eff_total,
                parts.join(" / ")
            ));
        }
    }

    // 期望閃避 + 格擋（編年史官方規則：格擋率上限 100%；格擋比例基礎 30%、預設上限 60%、最高 80%）
    let block_cap = 100.0;
    let atk_block_uncapped = if agg.cannot_block_attack {
        0.0
    } else {
        agg.attack_block_pct.max(0.0)
    };
    let mut spl_block_uncapped = agg.spell_block_pct.max(0.0);
    let mut atk_block = atk_block_uncapped.clamp(0.0, block_cap);
    let mut spl_block = spl_block_uncapped.clamp(0.0, block_cap);
    if all_active_texts.iter().any(|b| {
        b.contains("攻擊格擋率同樣作用於法術格擋率")
            || b.contains("法術格擋率等於攻擊格擋率")
            || b.contains("攻击格挡率同样作用于法术格挡率")
    }) {
        spl_block_uncapped = spl_block_uncapped.max(atk_block_uncapped);
        spl_block = spl_block.max(atk_block);
    }
    if agg.lucky_block {
        let ab = atk_block / 100.0;
        let sb = spl_block / 100.0;
        atk_block = (1.0 - (1.0 - ab) * (1.0 - ab)) * 100.0;
        spl_block = (1.0 - (1.0 - sb) * (1.0 - sb)) * 100.0;
    }
    let block_ratio_cap_add: f64 = all_active_texts
        .iter()
        .map(|t| crate::effects::parse_helpers::scan_block_ratio_cap_bonus_pct(t, tenacity_blessing_stacks))
        .sum();
    let block_ratio_cap_pct = (60.0 + block_ratio_cap_add).clamp(0.0, 80.0);
    let block_ratio_uncapped_pct = (30.0 + agg.block_ratio_pct).max(0.0);
    let effective_block_ratio_pct = block_ratio_uncapped_pct.clamp(0.0, block_ratio_cap_pct);
    let avg_block_mit = ((atk_block + spl_block) * 0.5 / 100.0) * (effective_block_ratio_pct / 100.0);
    let avoidance_mult = 1.0 / ((1.0 - dodge_chance) * (1.0 - avg_block_mit)).max(0.15);

    let ehp_phys = (max_hit_phys * avoidance_mult).round();
    let ehp_fire = (max_hit_fire * avoidance_mult).round();
    let ehp_cold = (max_hit_cold * avoidance_mult).round();
    let ehp_light = (max_hit_light * avoidance_mult).round();
    let ehp_ero = (max_hit_ero * avoidance_mult).round();

    let ms_more_factor = product_more(&agg.move_speed_more);
    let ms_total_factor = if let Some(fixed_ms_pct) = agg.fixed_move_speed_pct {
        (fixed_ms_pct / 100.0).max(0.1)
    } else {
        (1.0 + agg.move_speed_inc / 100.0) * ms_more_factor
    };
    let ms_total_pct = (ms_total_factor - 1.0) * 100.0;
    let ms_mps = (6.0 * ms_total_factor).max(1.0);

    // 計算技能能量使用量：技能本體不佔用能量，僅輔助技能欄位（第 1–5 格依序 0, 10, 15, 50, 100）耗能
    const SUPPORT_SLOT_ENERGY_COSTS: [u32; 5] = [0, 10, 15, 50, 100];
    let mut energy_used: u32 = 0;
    for (kind, s) in ctx
        .active_skills
        .iter()
        .map(|s| ("主動", s))
        .chain(ctx.passive_skills.iter().map(|s| ("被動", s)))
    {
        let sname = s.name.trim();
        if sname.is_empty() {
            continue;
        }
        let unlocked_slots = s
            .supports
            .iter()
            .enumerate()
            .rev()
            .find_map(|(idx, opt)| opt.as_ref().map(|_| idx + 1))
            .unwrap_or(0)
            .min(SUPPORT_SLOT_ENERGY_COSTS.len());
        let cost: u32 = SUPPORT_SLOT_ENERGY_COSTS[..unlocked_slots].iter().sum();
        energy_used += cost;
        let detail = if unlocked_slots == 0 {
            "無輔助格（技能本體 0）".to_string()
        } else {
            let steps: Vec<String> = SUPPORT_SLOT_ENERGY_COSTS[..unlocked_slots]
                .iter()
                .map(|v| v.to_string())
                .collect();
            format!("{} 格輔助（{}）", unlocked_slots, steps.join("+"))
        };
        push_stat_src(
            &mut agg,
            "能量",
            &format!("{}:{}", kind, sname),
            &detail,
            format!("{}", cost),
        );
    }

    let mut enemy_debuffs = Vec::new();
    enemy_debuffs.extend(auto_curse_notes);
    if frostbite_active {
        let freeze_tag = if freeze_active { "，已觸發【冰封】" } else { "" };
        enemy_debuffs.push(format!(
            "冰結：冰結值 {:.0}/{:.0}（冰冷額外承傷 {:+.1}%{}）",
            frostbite_rating, frostbite_hard_cap, frostbite_cold_taken_pct, freeze_tag
        ));
    } else if cannot_frostbite {
        enemy_debuffs.push("冰結：無法造成冰結（裝備/天賦限制）".to_string());
    } else if frostbite_max_bonus > 0.0 {
        enemy_debuffs.push(format!(
            "冰結：上限 {:.0}/{:.0}（尚未觸發：需冰冷傷害或施加冰結來源）",
            frostbite_rating, frostbite_hard_cap
        ));
    }
    if base_taken_pct.abs() > 0.05 {
        enemy_debuffs.push(format!("敵人承受 {:+.1}% 傷害", base_taken_pct));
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

    let speed_total_mult = (1.0 + total_speed_inc_pct / 100.0) * speed_more_factor;
    let main_hand_single_speed = (main_hand_single_base_speed * speed_total_mult).max(0.01);
    let off_hand_single_speed = off_hand_single_base_speed
        .map(|s| (s * speed_total_mult).max(0.01))
        .unwrap_or(0.0);
    let offhand_speed = if !skill.is_spell && !offhand_locked && !off_hand_is_shield && off_hand_single_base_speed.is_some() {
        effective_speed
    } else {
        0.0
    };

    // 11. 消耗流派（耗血 / 萬藍）資源收支計算
    let unsealed_life = (final_life * (1.0 - total_sealed_life_pct / 100.0).max(0.0)).round();
    let unsealed_mana = (final_mana * (1.0 - total_sealed_mana_pct / 100.0).max(0.0)).round();

    // 註：魔源、精密魔源、再生、精密再生、召喚寒冰之靈等被動光環已於上方 passive_skills 迴圈依光環效果與技能等級計入 agg
    let mut boiling_mana_drain_pct = 0.0_f64;
    for act in &ctx.active_skills {
        if act.enabled && act.name.contains("魔力沸騰") {
            boiling_mana_drain_pct += 8.0;
        }
    }

    let mut support_cost_mult = 1.0_f64;
    let mut has_blood_magic_support = false;
    let mut has_trigger_support = false;
    let mut stationary_use_medium: Option<String> = None;
    if let Some(slot0) = ctx.active_skills.first() {
        for sup in slot0.supports.iter().flatten() {
            if sup.name.trim().is_empty() {
                continue;
            }
            let norm_sup = sup.name.trim().replace(' ', "");
            if norm_sup.contains("耗能轉化") || norm_sup.contains("耗能转化") {
                has_blood_magic_support = true;
            }
            let desc = FULL_SUPPORT_SKILLS
                .iter()
                .find(|s| s.name == sup.name.trim())
                .map(|s| s.desc)
                .unwrap_or(&sup.desc);
            // 觸媒：靜止 / 觸媒：靜止攻擊 / 觸媒：止步攻擊 是「一直保持使用」被輔助技能，正常支付血/藍消耗並驅動持續輸出，不屬於無視魔力的觸發類
            let is_auto_use_medium = norm_sup.contains("觸媒：靜止")
                || norm_sup.contains("觸媒:靜止")
                || norm_sup.contains("觸媒：止步攻擊")
                || norm_sup.contains("觸媒:止步攻擊");
            if is_auto_use_medium {
                stationary_use_medium = Some(sup.name.trim().to_string());
            } else if norm_sup.contains("暴擊時釋放")
                || norm_sup.contains("擊中時釋放")
                || norm_sup.contains("引導時釋放")
                || norm_sup.contains("移動時釋放")
                || norm_sup.contains("受傷時釋放")
                || norm_sup.contains("釋放時觸發")
                || norm_sup.contains("自動觸發")
                || norm_sup.contains("触发")
                || norm_sup.contains("觸發")
                || (norm_sup.contains("觸媒") && desc.contains("觸發被輔助技能"))
            {
                has_trigger_support = true;
            }
            let sp = support_level_seal_and_aura_params(&sup.name, sup.level, desc, 1);
            // 僅套用描述中明確標示的魔力消耗倍率，避免對不增加魔耗的輔助虛乘膨脹
            support_cost_mult *= sp.cost_mult;
        }
    }
    if let Some(ref med_name) = stationary_use_medium {
        agg.sources.speed.push(BucketSourceItem {
            source: med_name.clone(),
            detail: format!("靜止時持續「使用」被輔助技能（正常消耗資源，維持 {:.2} 次/秒）", effective_speed),
            value_text: format!("{:.2} 次/秒", effective_speed),
        });
    }

    let base_skill_mana_cost = if skill.is_spell {
        if skill.tags_display.contains("引導") {
            8.0
        } else {
            (14.0 + ((main_skill_effective_level as f64) - 20.0).max(-10.0) * 0.35).max(4.0)
        }
    } else {
        (10.0 + ((main_skill_effective_level as f64) - 20.0).max(-10.0) * 0.25).max(3.0)
    };
    let cost_multiplier = support_cost_mult
        * (1.0 + agg.mana_cost_inc_pct / 100.0).max(0.1)
        * product_more(&agg.mana_cost_more_pct);
    // 火炬規則：若有「技能消耗固定為 X」（如大法師之手）則優先鎖定基礎消耗；否則固定 ±X 技能消耗直接加減於最終單次技能消耗
    let total_base_cast_cost = agg
        .mana_cost_fixed_override
        .unwrap_or_else(|| (base_skill_mana_cost * cost_multiplier + agg.mana_cost_flat_add).max(0.0));
    let life_cost_conv_pct = if has_blood_magic_support {
        100.0
    } else {
        agg.mana_cost_to_life_pct.clamp(0.0, 100.0)
    };
    let conv_ratio = life_cost_conv_pct / 100.0;

    // 觸發類技能（凝河自動法術迸發、暴擊/引導/擊中/移動時釋放等）：
    // 觸發同樣會扣藍並隨回藍補上，但「觸發不管魔力」，沒有魔力也可以照常觸發、不會卡招。
    let is_auto_triggered = auto_spell_burst_active || has_trigger_support;
    let mana_cost_per_cast = (total_base_cast_cost * (1.0 - conv_ratio)
        + final_mana * (agg.extra_mana_cost_pct_max / 100.0))
    .max(0.0);
    let life_cost_per_cast = (total_base_cast_cost * conv_ratio
        + final_life * (agg.extra_life_cost_pct_max / 100.0))
    .max(0.0);
    let uses_life_cost = life_cost_per_cast > 1e-4 || agg.extra_life_drain_pct_sec > 1e-4;
    let is_resource_spender_build = uses_life_cost
        || agg.extra_mana_cost_pct_max > 1e-4
        || !agg.cur_mana_cost_sources.is_empty()
        || agg.extra_mana_drain_pct_sec > 1e-4
        || boiling_mana_drain_pct > 1e-4
        || agg.mana_cost_flat_add >= 30.0;

    let casts_per_sec = if auto_spell_burst_active {
        // 自動迸發每次充能滿額觸發 1 次啟動消耗（每輪釋放 1 + spell_burst_max 次法術）
        (sb_casts_per_sec / (1.0 + spell_burst_max as f64)).max(0.0)
    } else {
        effective_speed.max(0.0)
    };
    let mana_drain_per_sec =
        final_mana * ((agg.extra_mana_drain_pct_sec + boiling_mana_drain_pct) / 100.0);
    let base_mana_cost_per_sec = mana_cost_per_cast * casts_per_sec + mana_drain_per_sec;
    let life_cost_per_sec = life_cost_per_cast * casts_per_sec
        + final_life * (agg.extra_life_drain_pct_sec / 100.0);

    // 編年史官方公式 (tlidb.com/tw/Mana)：
    // 玩家初始具有每秒自然恢復 7 魔力 + 每秒自然恢復 1.75% 最大魔力
    // 每秒魔力自然恢復 = (7 + 最大魔力 × (1.75% + 詞綴%回復) + 詞綴固定回復) × (1 + 魔力自然恢復速度%)
    let total_mana_regen_speed_inc = agg.mana_regen_speed_inc;
    let mana_regen_speed_mult = (1.0 + total_mana_regen_speed_inc / 100.0).max(0.0);
    let mana_regen_per_sec = (7.0
        + final_mana * (0.0175 + agg.mana_regen_pct_sec / 100.0)
        + agg.mana_regen_flat_sec)
        * mana_regen_speed_mult;
    let eff_hits_sec = dps_effective_speed * (ctx.main_skill.hit_count_per_cast.max(1) as f64);
    let mana_on_hit_per_sec =
        (agg.mana_on_hit_flat + final_mana * (agg.mana_on_hit_pct / 100.0)) * eff_hits_sec
            + agg.mana_on_hit_icd_flat_sec
            + final_mana * (agg.mana_on_hit_icd_pct_sec / 100.0);
    let mana_recovery_per_sec = (mana_regen_per_sec + mana_on_hit_per_sec).max(0.0);

    let mana_unaffordable =
        !is_auto_triggered && mana_cost_per_cast > unsealed_mana + 1e-6 && mana_cost_per_cast > 0.0;
    let cur_mana_burn_sec = compute_cur_mana_burn_sec(
        &agg.cur_mana_cost_sources,
        agg.extra_mana_cost_pct_cur,
        unsealed_mana,
        casts_per_sec,
        mana_recovery_per_sec,
        base_mana_cost_per_sec,
        mana_unaffordable,
    );
    let mana_cost_per_sec = base_mana_cost_per_sec + cur_mana_burn_sec;

    let life_regen_speed_mult = (1.0 + agg.life_regen_speed_inc / 100.0).max(0.0);
    let life_regen_per_sec = (final_life * (agg.life_regen_pct_sec / 100.0) + agg.life_regen_flat_sec)
        * life_regen_speed_mult;
    let life_leech_per_sec = (if agg.life_return_inc > 0.0 {
        final_life * 0.10 * (1.0 + agg.life_return_inc / 100.0)
    } else {
        0.0
    }) + (agg.life_on_hit_flat + final_life * (agg.life_on_hit_pct / 100.0)) * eff_hits_sec
        + agg.life_on_hit_icd_flat_sec
        + final_life * (agg.life_on_hit_icd_pct_sec / 100.0);
    let life_recovery_per_sec = (life_regen_per_sec + life_leech_per_sec).max(0.0);

    let mana_net_per_sec = mana_recovery_per_sec - mana_cost_per_sec;
    let life_net_per_sec = life_recovery_per_sec - life_cost_per_sec;
    // 真實規則：
    // 1. 觸發類技能（is_auto_triggered）無視魔力上限與剩餘魔力，0 藍也能照常觸發（僅藍條扣減後隨回藍補上）
    // 2. 非觸發手動施放技能：只要單次耗藍 ≤ 未封印魔力且每秒回藍 ≥ 耗藍，就算封印剩餘極少魔力也不影響出招
    let life_unaffordable = life_cost_per_cast >= unsealed_life && life_cost_per_cast > 0.0;
    let mana_uptime = if is_auto_triggered {
        1.0
    } else if mana_unaffordable {
        0.0
    } else if mana_cost_per_sec <= 1e-6 {
        1.0
    } else {
        (mana_recovery_per_sec / mana_cost_per_sec).clamp(0.0, 1.0)
    };
    let life_uptime = if life_unaffordable {
        0.0
    } else if life_cost_per_sec <= 1e-6 {
        1.0
    } else {
        (life_recovery_per_sec / life_cost_per_sec).clamp(0.0, 1.0)
    };
    let sustainable_uptime_pct = (mana_uptime.min(life_uptime) * 100.0).round();
    let sustain_status_label = if life_unaffordable {
        "⛔ 可用生命不足以支付單次耗血".to_string()
    } else if life_uptime < 0.99 && life_uptime <= mana_uptime {
        format!("⚠ 耗血失衡（永續輸出約 {:.0}%）", sustainable_uptime_pct)
    } else if is_auto_triggered {
        if mana_cost_per_cast > unsealed_mana + 1e-6 || mana_net_per_sec < -0.5 {
            "✓ 觸發流派（無視魔力限制，照常觸發不卡招）".to_string()
        } else {
            "✓ 觸發流派 · 資源充裕（可永續滿載）".to_string()
        }
    } else if mana_unaffordable {
        "⛔ 可用魔力不足以施放（封印過高或單次耗藍過高）".to_string()
    } else if mana_uptime < 0.99 {
        format!("⚠ 卡藍風險（永續輸出約 {:.0}%）", sustainable_uptime_pct)
    } else if let Some(ref med_name) = stationary_use_medium {
        format!("✓ {} 持續使用 · 資源充裕（可永續滿載）", med_name)
    } else {
        "✓ 資源充裕（可永續滿載）".to_string()
    };
    let sustain = ResourceSustainSummary {
        unsealed_life,
        unsealed_mana,
        uses_life_cost,
        life_cost_conv_pct,
        base_skill_mana_cost: (base_skill_mana_cost * 10.0).round() / 10.0,
        cost_multiplier: (cost_multiplier * 100.0).round() / 100.0,
        mana_cost_per_cast: (mana_cost_per_cast * 10.0).round() / 10.0,
        life_cost_per_cast: (life_cost_per_cast * 10.0).round() / 10.0,
        casts_per_sec: (casts_per_sec * 100.0).round() / 100.0,
        mana_cost_per_sec: (mana_cost_per_sec * 10.0).round() / 10.0,
        life_cost_per_sec: (life_cost_per_sec * 10.0).round() / 10.0,
        mana_drain_per_sec: (mana_drain_per_sec * 10.0).round() / 10.0,
        cur_mana_cost_entries: agg.cur_mana_cost_sources.clone(),
        mana_regen_speed_inc_pct: total_mana_regen_speed_inc,
        mana_regen_per_sec: (mana_regen_per_sec * 10.0).round() / 10.0,
        mana_on_hit_per_sec: (mana_on_hit_per_sec * 10.0).round() / 10.0,
        mana_recovery_per_sec: (mana_recovery_per_sec * 10.0).round() / 10.0,
        life_regen_speed_inc_pct: agg.life_regen_speed_inc,
        life_regen_per_sec: (life_regen_per_sec * 10.0).round() / 10.0,
        life_leech_per_sec: (life_leech_per_sec * 10.0).round() / 10.0,
        life_recovery_per_sec: (life_recovery_per_sec * 10.0).round() / 10.0,
        mana_net_per_sec: (mana_net_per_sec * 10.0).round() / 10.0,
        life_net_per_sec: (life_net_per_sec * 10.0).round() / 10.0,
        sustainable_uptime_pct,
        is_auto_triggered,
        is_resource_spender_build,
        status_label: sustain_status_label,
    };

    // Phase E 末：由 `effects::StatusDefenseSystem` 統一結算玩家與召喚物之異常／控制狀態防禦
    let prism_leg_active_max = ctx.talent_board.max_prism_legendary_active_count();
    let dual_kismet_pair_active = pact_eval
        .dual_status_by_node
        .values()
        .any(|s| *s == crate::pacts::DualKismetStatus::ActivePaired);
    let status_cond_state = crate::effects::ConditionEvalState::from_context_and_systems(
        &blessing_sys,
        &fervor_sys,
        final_es > 0.0,
        atk_block,
        spl_block,
        prism_leg_active_max,
        ctx.situational_toggles.clone(),
    )
    .with_dual_kismet_pair_active(dual_kismet_pair_active);
    let status_defense = crate::effects::StatusDefenseSystem::evaluate(
        &agg.status_effects,
        &status_cond_state,
        ero_res,
    );
    let compat_ailment_avoid_pct = status_defense.compat_ailment_avoid_pct();
    let compat_ailment_avoid_uncapped_pct = status_defense.elemental_avoid_uncapped_pct;
    let elemental_avoid_overflow_pct = status_defense.elemental_avoid_overflow_pct;
    for (src, detail, val_txt) in &status_defense.elemental_avoid_sources {
        push_stat_src(&mut agg, "元素異常避免機率", src, detail, val_txt.clone());
    }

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
        elixir_effect_inc_pct: final_elixir_inc_pct,
        elixir_effect_more_pct: (final_elixir_more_mult - 1.0) * 100.0,
        elixir_effect_mult: final_elixir_mult,
        trait_levels,
        elixir_has_pharmacology: has_pharmacology,
        elixir_bottle_moon_active,
        sealed_mana_pct: total_sealed_mana_pct,
        sealed_life_pct: total_sealed_life_pct,
        aura_statuses,
        max_energy_shield: final_es.round(),
        es_inc_pct: es_total_inc,
        es_more_pct: (es_more_factor - 1.0) * 100.0,
        es_inc_from_int: (es_inc_from_int * 100.0).round() / 100.0,
        energy_used,
        // 官方能量上限：角色基礎與等級 (Lv.1=2 .. Lv.100=101) + 劇情任務 +3 (60級起) + 全身 Lv.80+ 裝備滿賦能 427（Lv.95 = 526，Lv.100 = 531）
        energy_max: char_lv + 1 + if char_lv >= 60 { 3 } else { 0 } + 427,
        fire_res_pct: fire_res,
        cold_res_pct: cold_res,
        lightning_res_pct: light_res,
        erosion_res_pct: ero_res,
        fire_res_uncapped_pct: fire_res_uncapped,
        cold_res_uncapped_pct: cold_res_uncapped,
        lightning_res_uncapped_pct: light_res_uncapped,
        erosion_res_uncapped_pct: ero_res_uncapped,
        fire_res_cap: fire_cap,
        cold_res_cap: cold_cap,
        lightning_res_cap: light_cap,
        erosion_res_cap: ero_cap,
        main_hand_speed: effective_speed,
        off_hand_speed: offhand_speed,
        is_dual_wield,
        main_hand_single_speed,
        off_hand_single_speed,
        off_hand_is_shield,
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
        proj_speed_inc_pct: agg.proj_speed_inc_pct,
        proj_speed_more_pct: (product_more(&agg.proj_speed_more_pct) - 1.0) * 100.0,
        effective_proj_speed_pct: ((1.0 + agg.proj_speed_inc_pct / 100.0).max(0.0)
            * product_more(&agg.proj_speed_more_pct)
            - 1.0)
            * 100.0,
        hit_count_per_cast,
        focus_blessing_stacks,
        focus_blessing_max,
        agility_blessing_stacks,
        agility_blessing_max,
        tenacity_blessing_stacks,
        tenacity_blessing_max,
        fervor_rating,
        fervor_effect_pct,
        blessing_system: blessing_sys,
        fervor_system: fervor_sys,
        buffs_system: buffs_sys,
        curse_system: curse_sys,
        linkage_eval,
        affliction_max_pct,
        estimated_dot_dps,
        estimated_minion_dps,
        dot_subengine,
        minion_subengine,
        reap_recovery_pct: agg.reap_recovery_pct,
        spell_burst_max,
        spell_burst_charge_inc_pct: sb_charge_inc_pct,
        spell_burst_charge_more_pct: sb_charge_more_pct,
        spell_burst_charge_speed_pct: sb_charge_speed_pct,
        spell_burst_charge_time_sec: (sb_charge_time_sec * 100.0).round() / 100.0,
        spell_burst_casts_per_sec: (sb_casts_per_sec * 100.0).round() / 100.0,
        has_play_safe,
        has_insatiable_greed,
        armor: final_armor.round(),
        armor_inc_pct: armor_total_inc,
        armor_more_pct: (armor_more_factor - 1.0) * 100.0,
        armor_phys_mit_pct: (armor_phys_mit * 1000.0).round() / 10.0,
        armor_phys_mit_raw_pct: (armor_phys_mit_raw * 1000.0).round() / 10.0,
        armor_non_phys_mit_pct: (armor_non_phys_mit * 1000.0).round() / 10.0,
        evasion: final_evasion.round(),
        evasion_inc_pct: evasion_total_inc,
        evasion_more_pct: (evasion_more_factor - 1.0) * 100.0,
        evasion_inc_from_dex: (evasion_inc_from_dex * 100.0).round() / 100.0,
        attack_dodge_pct: (dodge_chance * 1000.0).round() / 10.0,
        spell_dodge_pct: (dodge_chance * 1000.0).round() / 10.0,
        dodge_raw_pct: (dodge_chance_raw * 1000.0).round() / 10.0,
        dodge_cap_pct,
        block_cap_pct: block_cap,
        attack_block_pct: atk_block,
        attack_block_uncapped_pct: atk_block_uncapped,
        spell_block_pct: spl_block,
        spell_block_uncapped_pct: spl_block_uncapped,
        hit_dr_pct: hit_dr_clamped,
        hit_dr_uncapped_pct: hit_dr_uncapped,
        global_dr_pct: total_global_dr,
        global_dr_uncapped_pct: global_dr_uncapped,
        phys_dr_pct: phys_dr_clamped,
        phys_dr_uncapped_pct: phys_dr_uncapped,
        elem_dr_pct: elem_dr_clamped,
        elem_dr_uncapped_pct: elem_dr_uncapped,
        ailment_avoid_pct: compat_ailment_avoid_pct,
        ailment_avoid_uncapped_pct: compat_ailment_avoid_uncapped_pct,
        elemental_avoid_overflow_pct,
        status_defense,
        block_ratio_uncapped_pct,
        block_ratio_cap_pct,
        dot_dr_pct: agg.dot_dr_pct,
        max_hit_phys,
        max_hit_fire,
        max_hit_cold,
        max_hit_lightning: max_hit_light,
        max_hit_erosion: max_hit_ero,
        incoming_conv_summary,
        move_speed_inc_pct: agg.move_speed_inc,
        move_speed_more_pct: (ms_more_factor - 1.0) * 100.0,
        move_speed_total_pct: ms_total_pct,
        move_speed_mps: (ms_mps * 100.0).round() / 100.0,
        block_ratio_pct: effective_block_ratio_pct,
        damage_buffer_pct: agg.damage_buffer_pct,
        defense_inc_pct: agg.defense_inc_pct,
        non_phys_armor_eff_pct: agg.non_phys_armor_eff_pct,
        skill_level_bonus: agg.skill_level_bonus,
        main_skill_base_level,
        main_skill_effective_level,
        three_saints_blocked_elem_levels,
        skill_cooldown_pct: agg.skill_cooldown_pct,
        skill_duration_pct: agg.skill_duration_pct,
        es_recharge_speed_pct: agg.es_recharge_speed_pct,
        cull_threshold_pct: agg.cull_threshold_pct,
        licorice_slot2_valid: agg.licorice_slot2_valid,
        lucky_crit: agg.lucky_crit,
        lucky_damage: eff_lucky_damage,
        very_lucky_damage: eff_very_lucky_damage,
        lucky_damage_mult,
        hit_min_ratio,
        hit_max_ratio,
        lucky_block: agg.lucky_block,
        enemy_debuffs,
        frostbite_active,
        frostbite_rating,
        frostbite_hard_cap,
        frostbite_effect_pct,
        frostbite_cold_taken_pct,
        freeze_active,
        sustain,
        support_lv_bonuses: SupportLevelBonuses::from_agg(&agg),
        recent_4s_mana_spent: agg.recent_4s_mana_spent,
        recent_4s_life_spent: agg.recent_4s_life_spent,
        active_empower_skill_count: agg.active_empower_skill_count,
        active_defensive_skill_count: agg.active_defensive_skill_count,
        active_curse_skill_count: agg.active_curse_skill_count,
        empower_triggers: agg.empower_triggers,
        dynamic_stacks: agg.dynamic_stacks,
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
            total_taken_pct: eff_taken_pct,
            taken_factor: eff_taken_factor,
            crit_factor,
            effective_crit_chance_pct: effective_crit_chance * 100.0,
            effective_crit_damage_pct: total_crit_dmg_pct,
            base_crit_rating_sum: base_crit_rating,
            crit_rating_inc_pct: total_crit_rating_pct,
            crit_rating_more_factor,
            double_damage_chance_pct,
            double_damage_chance_uncapped_pct,
            double_damage_factor,
            total_speed_inc_pct,
            speed_more_factor,
            effective_speed: dps_effective_speed,
            total_penetration_pct: eff_pen_pct,
            effective_enemy_res_pct: eff_enemy_res_pct,
            resistance_factor: eff_res_factor,
        },
        survival,
        sheet,
        active_affix_count: agg.active_affix_count,
        unverified_count: agg.unverified_notes.len(),
        unverified_notes: agg.unverified_notes,
        sources: {
            let mut s = agg.sources;
            let calc_slice_weight = |mask: u8, for_pen: bool| -> f64 {
                if for_pen && (mask & 0x20) != 0 {
                    return 100.0;
                }
                if base_flat_avg > 1e-9 {
                    let matched: f64 = slices_snapshot
                        .iter()
                        .filter(|(fe, sm, _, _)| {
                            let target = if for_pen { fe.bit() } else { *sm };
                            (target & mask) != 0
                        })
                        .map(|(_, _, mn, mx)| (mn + mx) * 0.5)
                        .sum();
                    ((matched / base_flat_avg) * 100.0).clamp(0.0, 100.0)
                } else if (skill.primary_elem.bit() & mask) != 0 {
                    100.0
                } else {
                    0.0
                }
            };
            s.inc_weights = (0..s.inc.len())
                .map(|i| {
                    let m = agg.inc_mask_by_idx.get(&i).copied().unwrap_or(0x1F);
                    calc_slice_weight(m, false)
                })
                .collect();
            let (merged_more, merged_more_masks) =
                merge_more_sources_for_display_with_masks(s.more, &agg.more_mask_by_idx);
            s.more = merged_more;
            s.more_weights = merged_more_masks
                .into_iter()
                .map(|m| calc_slice_weight(m, false))
                .collect();
            s.pen_weights = (0..s.penetration.len())
                .map(|i| {
                    let m = agg.pen_mask_by_idx.get(&i).copied().unwrap_or(0x1F);
                    calc_slice_weight(m, true)
                })
                .collect();
            s
        },
        stat_sources: agg.stat_sources,
        granted_supports,
    }
}

/// 計算「消耗 X% 當前魔力」的穩態每秒實際扣藍（按剩餘藍量比例扣除、不致卡藍，且穩態消耗受限於回魔淨餘空間）
fn compute_cur_mana_burn_sec(
    cur_entries: &[(f64, Option<f64>)],
    fallback_pct: f64,
    unsealed_mana: f64,
    casts_per_sec: f64,
    mana_recovery_per_sec: f64,
    base_mana_cost_per_sec: f64,
    base_mana_unaffordable: bool,
) -> f64 {
    if casts_per_sec <= 1e-6 || base_mana_unaffordable || unsealed_mana <= 1e-6 {
        return 0.0;
    }
    let mut max_possible_sec = 0.0_f64;
    if !cur_entries.is_empty() {
        for &(pct, icd) in cur_entries {
            if pct <= 1e-6 {
                continue;
            }
            let rate = icd
                .filter(|&s| s > 1e-6)
                .map(|s| (1.0 / s).min(casts_per_sec))
                .unwrap_or(casts_per_sec);
            max_possible_sec += unsealed_mana * (pct / 100.0) * rate;
        }
    } else if fallback_pct > 1e-4 {
        max_possible_sec = unsealed_mana * (fallback_pct / 100.0) * casts_per_sec;
    }
    if max_possible_sec <= 1e-6 {
        return 0.0;
    }
    let headroom = (mana_recovery_per_sec - base_mana_cost_per_sec).max(0.0);
    headroom.min(max_possible_sec)
}

/// 計算完整構築 DPS 與生存面板（依 `docs/CALCULATION_ENGINE_SPEC.md` 分階段管線調度）
pub fn calculate_build_dps(ctx: &BuildContext, include_unverified: bool) -> DpsResult {
    let mut inp = collect_build_inputs(ctx, include_unverified);
    let pa = compute_phase_a_attributes(ctx, &mut inp);
    let mut pb = compute_phase_b_base_damage(ctx, &mut inp);
    let pc1 = apply_phase_c1_buffs_and_curses(ctx, &mut inp, &pa, &mut pb, include_unverified);
    let pc2 = apply_phase_c2_spell_burst(ctx, &mut inp, &pc1);
    let pc34 = apply_phase_c3_c4_linkage_and_affliction(ctx, &mut inp, &pa, &mut pb, &pc1, &pc2);
    let pd = compute_phase_d_dps_and_subengines(ctx, &mut inp, &mut pb, &pc1, &pc2, &pc34);
    compute_phase_e_survival_and_status(ctx, inp, pa, pb, pc1, pc2, pc34, pd)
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
    let base_res = calculate_build_dps(ctx, include_unverified);
    let base_dps = base_res.estimated_dps;
    let eval_probe = |label: String, mod_text: &str| -> MarginalGainEntry {
        let mut probe = ctx.clone();
        if !probe.custom_mods_text.is_empty() {
            probe.custom_mods_text.push('\n');
        }
        probe.custom_mods_text.push_str(mod_text);
        let next_dps = calculate_build_dps(&probe, include_unverified).estimated_dps;
        MarginalGainEntry {
            label,
            mod_text: mod_text.to_string(),
            delta_dps: ((next_dps - base_dps) * 100.0).round() / 100.0,
            delta_pct: pct_diff(next_dps, base_dps),
        }
    };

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
    ];

    let mut results: Vec<MarginalGainEntry> = candidates
        .iter()
        .map(|(label, mod_text)| eval_probe((*label).to_string(), mod_text))
        .collect();

    // 動態實測五系點傷探針，自動選出對當前構築（含轉化與抗性穿透後）收益最高的屬性
    let flat_candidates = [
        ("物理", "附加 30 - 60 點物理傷害"),
        ("火焰", "附加 30 - 60 點火焰傷害"),
        ("冰冷", "附加 30 - 60 點冰冷傷害"),
        ("閃電", "附加 30 - 60 點閃電傷害"),
        ("腐蝕", "附加 30 - 60 點腐蝕傷害"),
    ];
    let tags = &base_res.sheet.skill_tags;
    let fallback_idx = if tags.contains("火焰") {
        1
    } else if tags.contains("冰冷") {
        2
    } else if tags.contains("閃電") {
        3
    } else if tags.contains("腐蝕") {
        4
    } else {
        0
    };
    let mut best_flat: Option<MarginalGainEntry> = None;
    let mut best_delta = f64::NEG_INFINITY;
    for (idx, (elem_name, mod_text)) in flat_candidates.iter().enumerate() {
        let entry = eval_probe(
            format!("附加 30 - 60 點{}傷害（主傷屬性實測）", elem_name),
            mod_text,
        );
        let better = entry.delta_dps > best_delta + 1e-6
            || ((entry.delta_dps - best_delta).abs() <= 1e-6 && idx == fallback_idx);
        if better {
            best_delta = entry.delta_dps;
            best_flat = Some(entry);
        }
    }
    if let Some(flat_entry) = best_flat {
        results.push(flat_entry);
    }

    results.sort_by(|a, b| {
        b.delta_pct
            .partial_cmp(&a.delta_pct)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    results
}

fn parse_signed_pct_before(text: &str, keyword: &str) -> Option<f64> {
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
}

fn collect_all_active_texts(ctx: &BuildContext) -> Vec<String> {
    let mut texts: Vec<String> = Vec::new();
    let offhand_locked = ctx
        .equipped
        .get(&GearSlot::WeaponMain)
        .map(|m| m.is_two_handed)
        .unwrap_or(false);
    for (slot, item) in &ctx.equipped {
        if *slot == GearSlot::WeaponOff && offhand_locked {
            continue;
        }
        if !item.base_stats.trim().is_empty() {
            texts.push(item.base_stats.clone());
        }
        if !item.structured_affixes.is_empty() {
            for line in weapon_raw_affix_lines(item) {
                let trimmed = line.trim();
                if !trimmed.is_empty() {
                    texts.push(trimmed.to_string());
                }
            }
        } else {
            for affix in &item.affixes {
                let trimmed = affix.raw_text.trim();
                if trimmed.is_empty() {
                    continue;
                }
                // 相容舊版 tli_build.json：若前一條因舊版切詞被截斷在「最多」且本條為「+240%」這類純上限數值，自動拼接回完整句子
                if let Some(prev) = texts.last_mut() {
                    if (prev.ends_with("最多") || prev.ends_with("最多額外") || prev.ends_with("最多额外"))
                        && (trimmed.starts_with('+') || trimmed.starts_with('-'))
                        && trimmed.ends_with('%')
                        && trimmed.len() <= 10
                    {
                        prev.push(' ');
                        prev.push_str(trimmed);
                        continue;
                    }
                }
                texts.push(affix.raw_text.clone());
            }
        }
    }
    if !ctx.hero.trait_raw_text.trim().is_empty() {
        texts.push(ctx.hero.trait_raw_text.clone());
    }
    if let Some((_, rev)) = ctx.hero.active_revival_slot() {
        if !rev.description.trim().is_empty() {
            texts.push(rev.description.to_string());
        }
    }
    for (idx, mem) in ctx.hero.memories.iter().enumerate() {
        if ctx.hero.is_trait_tier_unlocked(idx) && !mem.raw_text.trim().is_empty() {
            texts.push(mem.raw_text.clone());
        }
    }
    if let Some(spec) = find_hero_trait_spec(&ctx.hero.hero_name, &ctx.hero.trait_name) {
        let trait_levels = compute_hero_trait_levels(ctx);
        let moon_active = ctx
            .hero
            .lv1_extra_slot_grant()
            .is_some_and(|g| g.is_artificial_moon);
        let lv1_txt = spec.lv1.format_desc_with_moon(trait_levels[0], moon_active);
        if !lv1_txt.trim().is_empty() {
            texts.push(format!("[{}] {}", spec.lv1.name, lv1_txt));
        }
        let lv1_mod = spec.lv1.calc_mod_at(trait_levels[0]);
        if !lv1_mod.trim().is_empty() {
            texts.push(lv1_mod.to_string());
        }
        if moon_active && !spec.lv1.moon_calc_mod.trim().is_empty() {
            texts.push(spec.lv1.moon_calc_mod.to_string());
        }
        for idx in 0..3 {
            if !ctx.hero.is_trait_tier_unlocked(idx) {
                continue;
            }
            let nodes = spec.tier_nodes(idx);
            if !nodes.is_empty() {
                let picked = ctx.hero.selected_trait_nodes[idx]
                    .unwrap_or(0)
                    .min(nodes.len() - 1);
                let node = &nodes[picked];
                let tier_lv = trait_levels[idx + 1];
                let node_desc = node.desc_at(tier_lv.max(1));
                if !node_desc.trim().is_empty() {
                    texts.push(format!("[{}] {}", node.name, node_desc));
                }
                let node_mod = node.calc_mod_at(tier_lv);
                if !node_mod.trim().is_empty() {
                    texts.push(node_mod.to_string());
                }
            }
        }
    }
    if let Some(extra) = &ctx.hero.lv1_extra_memory {
        if extra.enabled && !extra.raw_text.trim().is_empty() {
            texts.push(extra.raw_text.clone());
        }
    }
    let detected_conds = crate::effects::discover_all_conditions(ctx);
    let active_cond_keys: std::collections::HashSet<String> =
        detected_conds.iter().map(|d| d.key.clone()).collect();
    let active_auto_cond_texts: std::collections::HashSet<String> =
        detected_conds.iter().map(|d| d.raw_text.clone()).collect();
    for cond in &ctx.conditions {
        if cond.enabled && !cond.raw_text.trim().is_empty() {
            if cond.id == "focus_blessing" || cond.id == "agility_blessing" {
                continue;
            }
            if cond.id.starts_with("cond_") && !active_cond_keys.contains(&cond.id) {
                continue;
            }
            if cond.id.starts_with("auto_cond_")
                && !active_auto_cond_texts.contains(cond.raw_text.trim())
            {
                continue;
            }
            texts.push(cond.raw_text.clone());
        }
    }
    for pact in &ctx.pactspirits {
        if pact.enabled && !pact.raw_text.trim().is_empty() {
            texts.push(pact.raw_text.clone());
        }
    }
    let pact_eval = evaluate_pact_board(&ctx.pact_board);
    for eff in &pact_eval.effects {
        if eff.active && !eff.raw_text.trim().is_empty() {
            texts.push(eff.raw_text.clone());
        }
    }
    let slate_eval = evaluate_slate_board(&ctx.slate_board);
    for entry in &slate_eval.active_entries {
        if !entry.display_text.trim().is_empty() {
            texts.push(entry.display_text.clone());
        }
    }
    for (_, affix) in slate_eval.to_parsed_affixes() {
        texts.push(affix.raw_text);
    }
    let talent_eval = evaluate_talent_board(&ctx.talent_board);
    for (_, raw_text) in talent_eval.entries {
        if !raw_text.trim().is_empty() {
            texts.push(raw_text);
        }
    }
    if !ctx.custom_mods_text.trim().is_empty() {
        texts.push(ctx.custom_mods_text.clone());
    }
    for act in &ctx.active_skills {
        if !act.enabled || !act.is_modular_skill() {
            continue;
        }
        for affix_name in &act.modular_affixes {
            if let Some(def) = find_modular_affix(affix_name) {
                if !def.player_calc_mod.is_empty() {
                    texts.push(def.player_calc_mod.to_string());
                }
                let minion_mod = def.minion_calc_mod();
                if !minion_mod.is_empty() {
                    texts.push(minion_mod.to_string());
                }
            }
        }
    }
    for f_line in crate::tlidb_followers::active_player_calc_lines(&ctx.follower) {
        if !f_line.trim().is_empty() {
            texts.push(f_line);
        }
    }
    texts
}

fn parse_signed_int_before(seg: &str, keyword: &str) -> Option<i32> {
    let idx = seg.find(keyword)?;
    let prefix = seg[..idx].trim_end();
    let chars: Vec<char> = prefix.chars().collect();
    let mut end = chars.len();
    while end > 0 && chars[end - 1].is_whitespace() {
        end -= 1;
    }
    let mut start = end;
    while start > 0 && (chars[start - 1].is_ascii_digit()) {
        start -= 1;
    }
    if start == end {
        return None;
    }
    let sign = if start > 0 && (chars[start - 1] == '-' || chars[start - 1] == '－') {
        -1
    } else {
        1
    };
    let num_str: String = chars[start..end].iter().collect();
    num_str.parse::<i32>().ok().map(|v| v * sign)
}

/// 讀取單一追憶槽本身詞條上的 `+X 英雄特性等級` 加成（會同時檢查 `raw_text` 與未同步的 `fixed_affixes`）
fn memory_local_trait_level_bonus(mem: &HeroMemorySlot) -> i32 {
    if !mem.enabled {
        return 0;
    }
    let mut bonus = 0i32;
    let mut raw_has_trait_lv = false;
    for seg in mem.raw_text.split(|c| c == '；' || c == ';' || c == '\n') {
        let seg = seg.trim();
        if seg.is_empty() || seg.contains("非基礎") {
            continue;
        }
        for kw in ["英雄特性等級", "所有特性等級", "基礎特性等級"] {
            if let Some(delta) = parse_signed_int_before(seg, kw) {
                bonus += delta;
                raw_has_trait_lv = true;
                break;
            }
        }
    }
    if !raw_has_trait_lv {
        for &(aff_idx, val) in &mem.fixed_affixes {
            if aff_idx > 0 && aff_idx < crate::tlidb_memory_affixes::MEMORY_FIXED_AFFIXES.len() {
                let opt = &crate::tlidb_memory_affixes::MEMORY_FIXED_AFFIXES[aff_idx];
                if opt.template.contains("英雄特性等級")
                    || opt.template.contains("所有特性等級")
                    || opt.template.contains("基礎特性等級")
                {
                    let eff_v = if val.abs() > 0.01 { val } else { opt.max_val };
                    bonus += eff_v.round() as i32;
                }
            }
        }
    }
    bonus
}

fn accumulate_trait_level_bonuses(
    block: &str,
    global_base: &mut i32,
    global_non_base: &mut i32,
    global_all: &mut i32,
) {
    for seg in block.split(|c| c == '；' || c == ';' || c == '\n') {
        let seg = seg.trim();
        if seg.is_empty() {
            continue;
        }
        if seg.contains("非基礎") {
            for kw in ["非基礎英雄特性等級", "非基礎特性等級"] {
                if let Some(delta) = parse_signed_int_before(seg, kw) {
                    *global_non_base += delta;
                    break;
                }
            }
            continue;
        }
        if let Some(delta) = parse_signed_int_before(seg, "基礎特性等級") {
            *global_base += delta;
            continue;
        }
        for kw in ["所有特性等級", "英雄特性等級"] {
            if let Some(delta) = parse_signed_int_before(seg, kw) {
                *global_all += delta;
                break;
            }
        }
    }
}

/// 計算四階英雄特性（Lv.1 基礎 / Lv.45 本源 / Lv.60 守己 / Lv.75 奮進）各自的連動特性等級（上限 Lv.5）
/// 回傳 `(clamped_levels, uncapped_sums)`，供計算引擎與追憶編輯預覽識別溢位狀態。
pub fn compute_hero_trait_level_details(ctx: &BuildContext) -> ([u8; 4], [i32; 4]) {
    let mut global_base = 0i32;
    let mut global_non_base = 0i32;
    let mut global_all = 0i32;

    for item in ctx.equipped.values() {
        if !item.base_stats.trim().is_empty() {
            accumulate_trait_level_bonuses(
                &item.base_stats,
                &mut global_base,
                &mut global_non_base,
                &mut global_all,
            );
        }
        for affix in &item.affixes {
            if !affix.raw_text.trim().is_empty() {
                accumulate_trait_level_bonuses(
                    &affix.raw_text,
                    &mut global_base,
                    &mut global_non_base,
                    &mut global_all,
                );
            }
        }
    }
    if !ctx.hero.trait_raw_text.trim().is_empty() {
        accumulate_trait_level_bonuses(
            &ctx.hero.trait_raw_text,
            &mut global_base,
            &mut global_non_base,
            &mut global_all,
        );
    }
    if let Some((_, rev)) = ctx.hero.active_revival_slot() {
        if !rev.description.trim().is_empty() {
            accumulate_trait_level_bonuses(
                rev.description,
                &mut global_base,
                &mut global_non_base,
                &mut global_all,
            );
        }
    }
    for pact in &ctx.pactspirits {
        if pact.enabled && !pact.raw_text.trim().is_empty() {
            accumulate_trait_level_bonuses(
                &pact.raw_text,
                &mut global_base,
                &mut global_non_base,
                &mut global_all,
            );
        }
    }
    let pact_eval = evaluate_pact_board(&ctx.pact_board);
    for (_, affix) in pact_eval.to_parsed_affixes() {
        accumulate_trait_level_bonuses(
            &affix.raw_text,
            &mut global_base,
            &mut global_non_base,
            &mut global_all,
        );
    }
    let slate_eval = evaluate_slate_board(&ctx.slate_board);
    for (_, affix) in slate_eval.to_parsed_affixes() {
        accumulate_trait_level_bonuses(
            &affix.raw_text,
            &mut global_base,
            &mut global_non_base,
            &mut global_all,
        );
    }
    let talent_eval = evaluate_talent_board(&ctx.talent_board);
    for (_, raw_text) in talent_eval.entries {
        if !raw_text.trim().is_empty() {
            accumulate_trait_level_bonuses(
                &raw_text,
                &mut global_base,
                &mut global_non_base,
                &mut global_all,
            );
        }
    }
    if !ctx.custom_mods_text.trim().is_empty() {
        accumulate_trait_level_bonuses(
            &ctx.custom_mods_text,
            &mut global_base,
            &mut global_non_base,
            &mut global_all,
        );
    }

    // Slot 0: Lv.1 基礎特性（基礎 Lv.1 + Lv.1 額外追憶強化等級與詞綴加成 + 全域基礎/所有特性等級）
    let mut lv1_raw = 1i32 + global_base + global_all;
    if ctx.hero.lv1_extra_slot_grant().is_some() {
        if let Some(extra) = &ctx.hero.lv1_extra_memory {
            let ex_equipped = extra.enabled
                && (!extra.name.trim().is_empty() || !extra.raw_text.trim().is_empty());
            if ex_equipped {
                let (_, enh_bonus, _) = crate::assets::memory_enhance_meta(extra.enhance_level);
                lv1_raw += enh_bonus as i32;
                lv1_raw += memory_local_trait_level_bonus(extra);
            }
        }
    }
    let lv1_clamped = lv1_raw.clamp(1, 5) as u8;

    // 若 Lv.1 核心特性（例如「創想鬼才」Lv.5 或「人造月亮」）提供「+X 非基礎英雄特性等級」，於此補計入非基礎槽位
    if let Some(spec) = find_hero_trait_spec(&ctx.hero.hero_name, &ctx.hero.trait_name) {
        let lv1_mod = spec.lv1.calc_mod_at(lv1_clamped);
        if !lv1_mod.is_empty() {
            accumulate_trait_level_bonuses(
                lv1_mod,
                &mut global_base,
                &mut global_non_base,
                &mut global_all,
            );
        }
        let moon_active = ctx
            .hero
            .lv1_extra_slot_grant()
            .is_some_and(|g| g.is_artificial_moon);
        if moon_active && !spec.lv1.moon_calc_mod.is_empty() {
            accumulate_trait_level_bonuses(
                spec.lv1.moon_calc_mod,
                &mut global_base,
                &mut global_non_base,
                &mut global_all,
            );
        }
    }

    let mut levels = [lv1_clamped, 0, 0, 0];
    let mut uncapped = [lv1_raw, 0, 0, 0];

    // Slots 1..=3: Lv.45 / Lv.60 / Lv.75（初始為 0；裝上對應追憶後 = 追憶強化等級加成 + 該追憶詞綴加成 + 全域非基礎/所有加成）
    for idx in 0..3 {
        if !ctx.hero.is_trait_tier_unlocked(idx) {
            levels[idx + 1] = 0;
            uncapped[idx + 1] = 0;
            continue;
        }
        if let Some(mem) = ctx.hero.memories.get(idx) {
            let (_, enh_bonus, _) = crate::assets::memory_enhance_meta(mem.enhance_level);
            let local_bonus = memory_local_trait_level_bonus(mem);
            let lv = (enh_bonus as i32) + local_bonus + global_non_base + global_all;
            uncapped[idx + 1] = lv;
            levels[idx + 1] = lv.clamp(0, 5) as u8;
        }
    }

    (levels, uncapped)
}

pub fn compute_hero_trait_levels(ctx: &BuildContext) -> [u8; 4] {
    compute_hero_trait_level_details(ctx).0
}

/// 計算「甘草前調」當前等級（直接連動 Lv.1 基礎特性槽位計算結果，上限 Lv.5）
pub fn compute_licorice_note_level(ctx: &BuildContext) -> u8 {
    compute_hero_trait_levels(ctx)[0]
}

/// 從已收集的啟用詞綴文字計算全域「靈藥技能效果 / 靈藥效果」與 `[基礎藥理學抄本]`
/// 注意：人造月亮「藥香瓶靈藥額外 +12%」僅套用於藥香瓶，不計入全域主動靈藥倍率。
fn compute_elixir_effect_info_from_texts(all_active_texts: &[String]) -> (f64, f64, bool) {
    let mut inc_pct = 0.0_f64;
    let mut more_mult = 1.0_f64;
    let mut has_pharmacology = false;

    for block in all_active_texts {
        if block.contains("基礎藥理學抄本") || block.contains("基礎藥香瓶附加的藥材效果") {
            has_pharmacology = true;
        }
        for seg in block.split(|c| c == '；' || c == ';' || c == '\n') {
            let seg = seg.trim();
            if seg.is_empty()
                || seg.contains("持續時間")
                || seg.contains("不受靈藥技能效果影響")
                || seg.contains("作用於靈藥技能效果")
                || seg.contains("作用於被預備")
                || seg.contains("人造月亮")
                || seg.contains("藥香瓶")
            {
                continue;
            }
            let parsed = parse_signed_pct_before(seg, "靈藥技能效果")
                .or_else(|| parse_signed_pct_before(seg, "靈藥效果"));
            if let Some(mut v) = parsed {
                // 例如「最近每施放一次靈藥技能， +12% 靈藥技能效果，上限 3 次」→ 取滿層 3 次
                if seg.contains("每施放") || seg.contains("每使用") {
                    if let Some(n) = crate::effects::parse_helpers::parse_elixir_cap(seg) {
                        if (1.0..=20.0).contains(&n) {
                            v *= n;
                        }
                    }
                }
                if seg.contains("額外") || seg.contains("额外") {
                    more_mult *= (1.0 + v / 100.0).max(0.05);
                } else {
                    inc_pct += v;
                }
            }
        }
    }

    (inc_pct, more_mult, has_pharmacology)
}

/// 計算「靈藥技能效果 / 靈藥效果」全域加成以及是否啟用 `[基礎藥理學抄本]`
/// 回傳 `(inc_pct, more_mult, has_pharmacology)`
pub fn compute_elixir_effect_info(ctx: &BuildContext) -> (f64, f64, bool) {
    compute_elixir_effect_info_from_texts(&collect_all_active_texts(ctx))
}