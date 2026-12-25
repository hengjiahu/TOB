use std::fmt::Write as _;

use crate::calculator::{BuildDiff, BucketSourceItem, MarginalGainEntry};
use crate::effects::StatusKind;
use crate::models::{BuildContext, GearSlot};
use crate::pacts::{evaluate_pact_board, DualKismetStatus, PactEffectInactiveReason};
use crate::slates::evaluate_slate_board;
use crate::talents::evaluate_talent_board;
use crate::tlidb_followers::find_follower_letter;
use crate::tlidb_talents::find_core_talent;

/// 將 DPS 數值格式化為人類可讀單位（萬 / 億 / 兆 / 京）
pub fn format_dps_human(dps: f64) -> String {
    let abs = dps.abs();
    if abs >= 1e16 {
        format!("{:.2} 京", dps / 1e16)
    } else if abs >= 1e12 {
        format!("{:.2} 兆", dps / 1e12)
    } else if abs >= 1e8 {
        format!("{:.2} 億", dps / 1e8)
    } else if abs >= 1e4 {
        format!("{:.2} 萬", dps / 1e4)
    } else {
        format!("{:.1}", dps)
    }
}

/// 保守估算中英混合文字的 Token 數（供右側預覽與複製回饋使用）
pub fn estimate_tokens(text: &str) -> usize {
    let mut cjk = 0usize;
    let mut other = 0usize;
    for ch in text.chars() {
        if ch.is_ascii() {
            other += 1;
        } else {
            cjk += 1;
        }
    }
    ((cjk as f64 * 1.1) + (other as f64 * 0.28)).ceil() as usize
}

fn fmt_bucket_sources(out: &mut String, label: &str, items: &[BucketSourceItem]) {
    if items.is_empty() {
        return;
    }
    let parts: Vec<String> = items
        .iter()
        .map(|it| {
            let det = it.detail.trim();
            if det.is_empty() {
                format!("{}={}", it.source, it.value_text)
            } else {
                format!("{}({}:{})", it.source, det, it.value_text)
            }
        })
        .collect();
    let _ = writeln!(out, "  - {}（{} 項）：{}", label, items.len(), parts.join("；"));
}

fn item_affix_summary(item: &crate::models::EquipmentItem) -> String {
    if !item.structured_affixes.is_empty() {
        item.structured_affixes
            .iter()
            .map(|e| {
                let corr = if e.is_corroded { "·侵蝕" } else { "" };
                let tier = if e.tier.trim().is_empty() {
                    String::new()
                } else {
                    format!("·{}", e.tier.trim())
                };
                let text = e.rendered_text();
                format!("[{}{}{}] {}", e.section.label_zh(), tier, corr, text)
            })
            .collect::<Vec<_>>()
            .join("；")
    } else {
        item.affixes
            .iter()
            .map(|a| a.raw_text.trim().to_string())
            .filter(|t| !t.is_empty())
            .collect::<Vec<_>>()
            .join("；")
    }
}

/// 產出全量零截斷、高密度分層 Markdown 診斷摘要（共用給外部 LLM 複製、站內直連 AI 與問題回報快照）
pub fn build_full_analysis_summary(
    baseline: &BuildContext,
    sandbox: &BuildContext,
    diff: &BuildDiff,
    marginal_gains: &[MarginalGainEntry],
) -> String {
    let res = &diff.sandbox_result;
    let b = &res.buckets;
    let s = &res.sheet;
    let surv = &res.survival;
    let src = &res.sources;
    let mut out = String::with_capacity(8192);

    // ── 一、計算假設、資料可信度與構築總覽 ──
    let _ = writeln!(out, "【一、計算假設、資料可信度與構築總覽】");
    let _ = writeln!(
        out,
        "- 構築名稱：{}｜英雄：{}（{}，角色 Lv.{}）",
        sandbox.build_name,
        sandbox.hero.hero_name,
        sandbox.hero.trait_name,
        sandbox.hero.effective_character_level(),
    );
    if !sandbox.hero.trait_raw_text.trim().is_empty() {
        let _ = writeln!(
            out,
            "- 英雄特性主文：{}",
            sandbox.hero.trait_raw_text.trim().replace('\n', "；")
        );
    }
    let trait_levels = crate::calculator::compute_hero_trait_levels(sandbox);
    let moon_active = sandbox
        .hero
        .lv1_extra_slot_grant()
        .is_some_and(|g| g.is_artificial_moon);
    let _ = writeln!(
        out,
        "- 英雄特性等級：Lv.1 核心={}｜Lv.45 本源={}｜Lv.60 守己={}｜Lv.75 奮進={}{}",
        trait_levels[0],
        trait_levels[1],
        trait_levels[2],
        trait_levels[3],
        if moon_active { "（🌙 人造月亮已啟用）" } else { "" }
    );
    if let Some(spec) =
        crate::tlidb_traits::find_hero_trait_spec(&sandbox.hero.hero_name, &sandbox.hero.trait_name)
    {
        let lv1_desc = spec.lv1.format_desc_with_moon(trait_levels[0], moon_active);
        let _ = writeln!(
            out,
            "- 核心特性 [{} Lv.{}]：{}",
            spec.lv1.name,
            trait_levels[0],
            lv1_desc.replace('\n', "；")
        );
        let mut node_lines = Vec::new();
        for (idx, choice) in sandbox.hero.selected_trait_nodes.iter().enumerate() {
            let tier_lbl = ["Lv.45", "Lv.60", "Lv.75"][idx];
            let nodes = spec.tier_nodes(idx);
            if nodes.is_empty() {
                continue;
            }
            let picked = choice.unwrap_or(0).min(nodes.len() - 1);
            let node = &nodes[picked];
            let tier_lv = trait_levels[idx + 1];
            if sandbox.hero.is_trait_tier_unlocked(idx) && tier_lv > 0 {
                node_lines.push(format!(
                    "{} {} (Lv.{})：{}",
                    tier_lbl,
                    node.name,
                    tier_lv,
                    node.desc_at(tier_lv)
                ));
            } else {
                node_lines.push(format!("{} {} (未裝對應追憶未解鎖)", tier_lbl, node.name));
            }
        }
        if !node_lines.is_empty() {
            let _ = writeln!(out, "- 已選特性節點：{}", node_lines.join("｜"));
        }
    } else {
        let selected_nodes: Vec<String> = sandbox
            .hero
            .selected_trait_nodes
            .iter()
            .enumerate()
            .filter_map(|(idx, choice)| {
                let lv = match idx {
                    0 => "Lv.45",
                    1 => "Lv.60",
                    _ => "Lv.75",
                };
                let mem_ok = sandbox.hero.is_memory_equipped(idx);
                choice.map(|c| {
                    format!(
                        "{}=節點#{}{}",
                        lv,
                        c + 1,
                        if mem_ok { "" } else { "(未裝對應追憶未解鎖)" }
                    )
                })
            })
            .collect();
        if !selected_nodes.is_empty() {
            let _ = writeln!(out, "- 已選特性節點：{}", selected_nodes.join("、"));
        }
    }
    let herbs: Vec<String> = sandbox
        .hero
        .herb_choices
        .iter()
        .enumerate()
        .filter_map(|(i, h)| {
            h.as_ref()
                .map(|hb| format!("槽{}={} Lv.{}", i + 1, hb.herb_id, hb.level))
        })
        .collect();
    if !herbs.is_empty() {
        let _ = writeln!(out, "- 藥香瓶藥材選擇：{}", herbs.join("、"));
    }

    // 敵人計算基準與資料可信度
    let _ = writeln!(
        out,
        "- 模擬器目標基準：敵人基礎抗性 {:.1}%｜敵人基礎護甲減傷 {:.1}%｜非物理護甲有效率 {:.0}%",
        sandbox.baseline.enemy_resistance_pct,
        sandbox.baseline.enemy_armor_mit_pct,
        sandbox.baseline.enemy_non_phys_armor_eff * 100.0,
    );
    let _ = writeln!(
        out,
        "- 詞條可信度統計：已納入計算 {} 條｜未驗證詞條 {} 條",
        res.active_affix_count, res.unverified_count
    );
    if !res.unverified_notes.is_empty() {
        let _ = writeln!(
            out,
            "- ⚠ 未驗證詞條清單（模擬器未計入或需人工核對，不可視為已生效）：{}",
            res.unverified_notes.join("；")
        );
    }
    if !sandbox.custom_mods_text.trim().is_empty() {
        let _ = writeln!(
            out,
            "- ⚠ 手動模擬覆寫詞條（custom_mods_text，已混入本結果，可能偏離遊戲內實裝）：{}",
            sandbox.custom_mods_text.trim().replace('\n', "；")
        );
    }

    // 技能與光環
    let _ = writeln!(
        out,
        "- 主技能：{}（基礎 Lv.{} / 有效 Lv.{}，等級加成 {:+}）｜標籤：{}",
        sandbox.main_skill.name,
        s.main_skill_base_level,
        s.main_skill_effective_level,
        s.skill_level_bonus,
        if s.skill_tags.is_empty() {
            "無"
        } else {
            &s.skill_tags
        },
    );
    if !s.main_attr_label.is_empty() {
        let _ = writeln!(
            out,
            "- 主屬性換算：{}（額外增傷 +{:.1}%）",
            s.main_attr_label, s.main_attr_more_pct
        );
    }
    if let Some(slot0) = sandbox.active_skills.first() {
        let main_supports: Vec<String> = slot0
            .supports
            .iter()
            .flatten()
            .map(|g| format!("{} Lv.{}", g.name, g.level))
            .collect();
        let _ = writeln!(
            out,
            "- 主技能輔助：{}",
            if main_supports.is_empty() {
                "無".to_string()
            } else {
                main_supports.join("、")
            }
        );
        if !slot0.modular_affixes.is_empty() {
            let _ = writeln!(
                out,
                "- 主技能模組化詞綴：{}",
                slot0.modular_affixes.join("；")
            );
        }
    } else if !sandbox.main_skill.support_names.is_empty() {
        let _ = writeln!(
            out,
            "- 主技能輔助：{}",
            sandbox.main_skill.support_names.join("、")
        );
    }
    // 修正既有 Bug：統一讀取參數 diff.sandbox_result.granted_supports
    if !res.granted_supports.is_empty() {
        let granted_strs: Vec<String> = res
            .granted_supports
            .iter()
            .map(|g| {
                if g.effective_level != g.base_level {
                    format!(
                        "{} Lv.{}→Lv.{} [{}]",
                        g.name, g.base_level, g.effective_level, g.source
                    )
                } else {
                    format!("{} Lv.{} [{}]", g.name, g.effective_level, g.source)
                }
            })
            .collect();
        let _ = writeln!(out, "- 生效賦予輔助：{}", granted_strs.join("、"));
    }
    let slv = &s.support_lv_bonuses;
    if slv.all != 0
        || slv.support != 0
        || slv.spell != 0
        || slv.attack != 0
        || slv.proj != 0
        || slv.phys != 0
        || slv.erosion != 0
        || slv.fire != 0
        || slv.cold != 0
        || slv.lightning != 0
    {
        let _ = writeln!(
            out,
            "- 技能/輔助等級加成明細：全+{}/輔助+{}/法+{}/攻+{}/投+{}/物+{}/蝕+{}/火+{}/冰+{}/電+{}",
            slv.all,
            slv.support,
            slv.spell,
            slv.attack,
            slv.proj,
            slv.phys,
            slv.erosion,
            slv.fire,
            slv.cold,
            slv.lightning
        );
    }
    let other_actives: Vec<String> = sandbox
        .active_skills
        .iter()
        .skip(1)
        .filter(|sk| sk.enabled && !sk.name.trim().is_empty())
        .map(|sk| {
            let sups: Vec<String> = sk
                .supports
                .iter()
                .flatten()
                .map(|g| format!("{} Lv.{}", g.name, g.level))
                .collect();
            let mods = if sk.modular_affixes.is_empty() {
                String::new()
            } else {
                format!(" {{模組:{}}} ", sk.modular_affixes.join(","))
            };
            if sups.is_empty() {
                format!("{} Lv.{}{}", sk.name, sk.level, mods)
            } else {
                format!("{} Lv.{} [{}]{}", sk.name, sk.level, sups.join("+"), mods)
            }
        })
        .collect();
    if !other_actives.is_empty() {
        let _ = writeln!(out, "- 其他啟用主動技能：{}", other_actives.join("｜"));
    }
    let auras: Vec<String> = s
        .aura_statuses
        .iter()
        .filter(|a| a.enabled)
        .map(|a| {
            let seal_kind = if a.is_life_seal {
                "生命封印"
            } else {
                "魔力封印"
            };
            let warn = if a.over_budget {
                " ⚠超載未生效"
            } else if !a.active {
                " (未生效)"
            } else {
                ""
            };
            format!(
                "{} Lv.{}({} {:.1}%, 效果×{:.2}{})",
                a.name, a.effective_level, seal_kind, a.actual_seal_pct, a.aura_effect_mult, warn
            )
        })
        .collect();
    if !auras.is_empty() {
        let _ = writeln!(out, "- 啟用被動光環：{}", auras.join("｜"));
    }
    let passive_details: Vec<String> = sandbox
        .passive_skills
        .iter()
        .filter(|sk| sk.enabled && !sk.name.trim().is_empty())
        .filter_map(|sk| {
            let sups: Vec<String> = sk
                .supports
                .iter()
                .flatten()
                .map(|g| format!("{} Lv.{}", g.name, g.level))
                .collect();
            let raw = sk.passive_raw_text.trim().replace('\n', "；");
            if sups.is_empty() && raw.is_empty() {
                return None;
            }
            Some(format!(
                "{}[{}]{}",
                sk.name,
                sups.join("+"),
                if raw.is_empty() {
                    String::new()
                } else {
                    format!("({})", raw)
                }
            ))
        })
        .collect();
    if !passive_details.is_empty() {
        let _ = writeln!(out, "- 被動光環輔助/原文：{}", passive_details.join("｜"));
    }

    // ── 二、DPS、資源續航與 8 大傷害乘區（全量來源零截斷） ──
    let _ = writeln!(out, "\n【二、DPS 與 8 大傷害乘區完整計算】");
    let _ = writeln!(
        out,
        "- 總估算直擊 DPS：{}（單次均傷 {:.1} × 有效速度 {:.2}/s × 單次命中 {} 次；浮動區間 {:.0}%~{:.0}%）",
        format_dps_human(diff.sandbox_dps),
        res.avg_hit,
        b.effective_speed,
        s.hit_count_per_cast.max(1),
        s.hit_min_ratio * 100.0,
        s.hit_max_ratio * 100.0,
    );
    if s.estimated_dot_dps > 1.0 {
        let _ = writeln!(
            out,
            "- 持續傷害 (DoT) 估算 DPS：{}",
            format_dps_human(s.estimated_dot_dps)
        );
    }
    if s.estimated_minion_dps > 1.0 {
        let _ = writeln!(
            out,
            "- 召喚物估算 DPS：{}",
            format_dps_human(s.estimated_minion_dps)
        );
    }
    if s.spell_burst_max > 0 {
        let _ = writeln!(
            out,
            "- 法術迸發：上限 {} 層｜充能速度 {:.1}%（Inc +{:.1}% / More +{:.1}%，充能 {:.2}s，約 {:.2} 次/s；PlaySafe={} / InsatiableGreed={}）",
            s.spell_burst_max,
            s.spell_burst_charge_speed_pct,
            s.spell_burst_charge_inc_pct,
            s.spell_burst_charge_more_pct,
            s.spell_burst_charge_time_sec,
            s.spell_burst_casts_per_sec,
            s.has_play_safe,
            s.has_insatiable_greed,
        );
    }
    let _ = writeln!(
        out,
        "1. 基礎點傷均值：{:.1}（技能基礎 {:.1} + 附加點傷 {:.1}；物 {:.0}-{:.0} / 火 {:.0}-{:.0} / 冰 {:.0}-{:.0} / 電 {:.0}-{:.0} / 蝕 {:.0}-{:.0}）",
        b.base_flat_avg,
        b.skill_flat_avg,
        b.added_flat_avg,
        s.added_phys.0,
        s.added_phys.1,
        s.added_fire.0,
        s.added_fire.1,
        s.added_cold.0,
        s.added_cold.1,
        s.added_lightning.0,
        s.added_lightning.1,
        s.added_erosion.0,
        s.added_erosion.1,
    );
    let _ = writeln!(
        out,
        "2. 傷害加成 Inc（加算）：+{:.1}%（倍率 ×{:.3}）",
        b.total_inc_pct, b.increased_factor
    );
    let _ = writeln!(
        out,
        "3. 額外傷害 More（疊乘）：總倍率 ×{:.3}（共 {} 項來源）",
        b.more_factor,
        src.more.len()
    );
    let _ = writeln!(
        out,
        "4. 敵人承受傷害 Taken：+{:.1}%（倍率 ×{:.3}）",
        b.total_taken_pct, b.taken_factor
    );
    let uncapped_crit_pct = (s.effective_crit_rating / 100.0).max(0.0);
    let _ = writeln!(
        out,
        "5. 暴擊乘區：有效暴擊率 {:.2}%（未封頂理論 {:.2}%，基礎暴擊值 {:.0} / Inc +{:.0}% / More ×{:.2} / 總暴擊值 {:.0}{}）｜暴擊傷害 {:.1}% → 期望倍率 ×{:.3}",
        b.effective_crit_chance_pct,
        uncapped_crit_pct,
        b.base_crit_rating_sum,
        b.crit_rating_inc_pct,
        b.crit_rating_more_factor,
        s.effective_crit_rating,
        if s.lucky_crit { "，幸運暴擊" } else { "" },
        b.effective_crit_damage_pct,
        b.crit_factor,
    );
    let _ = writeln!(
        out,
        "6. 雙倍傷害機率：{:.1}%（未封頂 {:.1}%，期望倍率 ×{:.3}）",
        b.double_damage_chance_pct,
        b.double_damage_chance_uncapped_pct,
        b.double_damage_factor
    );
    let _ = writeln!(
        out,
        "7. 攻擊／施法速度：Inc +{:.1}% / More ×{:.2} → 有效速度 {:.2}/s（主手 {:.2} / 副手 {:.2}）",
        b.total_speed_inc_pct,
        b.speed_more_factor,
        b.effective_speed,
        s.main_hand_speed,
        s.off_hand_speed,
    );
    let _ = writeln!(
        out,
        "8. 抗性穿透與減抗：總穿透 {:.1}%（火 {:.0}% / 冰 {:.0}% / 電 {:.0}% / 蝕 {:.0}% / 護甲穿透 {:.0}%）｜敵人有效抗性 {:.1}% → 抗性倍率 ×{:.3}",
        b.total_penetration_pct,
        s.pen_fire_pct,
        s.pen_cold_pct,
        s.pen_lightning_pct,
        s.pen_erosion_pct,
        s.pen_armor_pct,
        b.effective_enemy_res_pct,
        b.resistance_factor,
    );
    if s.lucky_damage || s.very_lucky_damage {
        let _ = writeln!(
            out,
            "- 幸運傷害：{}（期望倍率 ×{:.3}）",
            if s.very_lucky_damage {
                "極度幸運"
            } else {
                "幸運"
            },
            s.lucky_damage_mult
        );
    }
    if s.frostbite_active || s.freeze_active {
        let _ = writeln!(
            out,
            "- 冰結/凍結狀態：冰結={}（評分 {:.0}/上限 {:.0}，效果 +{:.0}%，承受冰傷 +{:.0}%）｜凍結={}",
            s.frostbite_active,
            s.frostbite_rating,
            s.frostbite_hard_cap,
            s.frostbite_effect_pct,
            s.frostbite_cold_taken_pct,
            s.freeze_active,
        );
    }
    if !s.enemy_debuffs.is_empty() {
        let _ = writeln!(out, "- 敵人 Debuff：{}", s.enemy_debuffs.join("、"));
    }
    if s.three_saints_blocked_elem_levels > 0 {
        let _ = writeln!(
            out,
            "- 三聖攔截元素技能等級：{}",
            s.three_saints_blocked_elem_levels
        );
    }

    // 完整 10 桶乘區來源明細（零截斷）
    let _ = writeln!(out, "- 完整 10 桶乘區來源明細（零截斷）：");
    fmt_bucket_sources(&mut out, "基礎點傷 Flat", &src.flat);
    fmt_bucket_sources(&mut out, "傷害加成 Inc", &src.inc);
    fmt_bucket_sources(&mut out, "額外傷害 More", &src.more);
    fmt_bucket_sources(&mut out, "敵人承受 Taken", &src.taken);
    fmt_bucket_sources(&mut out, "暴擊傷害 CritDmg", &src.crit);
    fmt_bucket_sources(&mut out, "基礎暴擊值 CritFlat", &src.crit_rating_flat);
    fmt_bucket_sources(&mut out, "暴擊值加成 CritPct", &src.crit_rating_pct);
    fmt_bucket_sources(&mut out, "雙倍傷害 DoubleDmg", &src.double_dmg);
    fmt_bucket_sources(&mut out, "穿透/減抗 Pen", &src.penetration);
    fmt_bucket_sources(&mut out, "攻施速 Speed", &src.speed);

    // ── 三、系統實測：邊際收益排行 ──
    let _ = writeln!(
        out,
        "\n【三、系統實測：邊際收益排行（由高到低，可直接辨識最缺與最稀釋）】"
    );
    if marginal_gains.is_empty() {
        let _ = writeln!(out, "- （尚無邊際收益資料，請先點擊計算面板傷害）");
    } else {
        for (idx, g) in marginal_gains.iter().enumerate() {
            let _ = writeln!(
                out,
                "- #{} {}：+{:.2}% DPS（+{}）",
                idx + 1,
                g.label,
                g.delta_pct,
                format_dps_human(g.delta_dps)
            );
        }
    }

    // ── 四、自動溢出、無效詞條與資源續航稽核 ──
    let _ = writeln!(out, "\n【四、自動溢出、無效詞條與資源續航稽核】");
    if uncapped_crit_pct > 100.5 {
        let _ = writeln!(
            out,
            "⚠ 暴擊率溢出：理論暴擊率 {:.1}%（超出 100% 上限 {:.1}%，約溢出 {:.0} 點暴擊值）",
            uncapped_crit_pct,
            uncapped_crit_pct - 100.0,
            (s.effective_crit_rating - 10_000.0).max(0.0)
        );
    } else {
        let _ = writeln!(
            out,
            "- 暴擊率：{:.1}% / 100%（距滿暴差 {:.1}%）",
            b.effective_crit_chance_pct,
            (100.0 - b.effective_crit_chance_pct).max(0.0)
        );
    }
    if b.double_damage_chance_uncapped_pct > 100.05 {
        let _ = writeln!(
            out,
            "⚠ 雙倍傷害溢出：{:.1}%（總 {:.1}%，超出 100% 上限 {:.1}%）",
            b.double_damage_chance_pct,
            b.double_damage_chance_uncapped_pct,
            b.double_damage_chance_uncapped_pct - 100.0
        );
    } else {
        let _ = writeln!(
            out,
            "- 雙倍傷害：{:.1}% / 100%（尚有 {:.1}% 空間）",
            b.double_damage_chance_pct,
            (100.0 - b.double_damage_chance_pct).max(0.0)
        );
    }
    for (label, eff, uncapped, cap) in [
        ("火抗", s.fire_res_pct, s.fire_res_uncapped_pct, s.fire_res_cap),
        ("冰抗", s.cold_res_pct, s.cold_res_uncapped_pct, s.cold_res_cap),
        (
            "電抗",
            s.lightning_res_pct,
            s.lightning_res_uncapped_pct,
            s.lightning_res_cap,
        ),
        (
            "蝕抗",
            s.erosion_res_pct,
            s.erosion_res_uncapped_pct,
            s.erosion_res_cap,
        ),
    ] {
        if eff < cap - 0.5 {
            let _ = writeln!(
                out,
                "⚠ {}未滿：{:.0}% / 上限 {:.0}%（缺口 {:.0}%）",
                label,
                eff,
                cap,
                cap - eff
            );
        } else if uncapped > eff + 0.5 {
            let overflow = uncapped - eff;
            if overflow > 15.0 {
                let _ = writeln!(
                    out,
                    "⚠ {}明顯溢出：{:.0}%({:.0}%) / 上限 {:.0}%（多出 {:.0}%，可挪用詞綴）",
                    label, eff, uncapped, cap, overflow
                );
            } else {
                let _ = writeln!(
                    out,
                    "- {}達標：{:.0}%({:.0}%) / 上限 {:.0}%（超出 {:.0}%）",
                    label, eff, uncapped, cap, overflow
                );
            }
        } else {
            let _ = writeln!(out, "- {}達標：{:.0}% / 上限 {:.0}%", label, eff, cap);
        }
    }
    if s.attack_block_uncapped_pct > s.block_cap_pct + 0.5
        || s.spell_block_uncapped_pct > s.block_cap_pct + 0.5
    {
        let _ = writeln!(
            out,
            "⚠ 格擋率溢出：攻格 {:.1}%（總 {:.1}%）/ 法格 {:.1}%（總 {:.1}%）（上限 {:.0}%）",
            s.attack_block_pct,
            s.attack_block_uncapped_pct,
            s.spell_block_pct,
            s.spell_block_uncapped_pct,
            s.block_cap_pct
        );
    }
    if s.block_ratio_uncapped_pct > s.block_ratio_cap_pct + 0.5 {
        let _ = writeln!(
            out,
            "⚠ 格擋比例溢出：{:.1}%（總 {:.1}%，上限 {:.0}%）",
            s.block_ratio_pct, s.block_ratio_uncapped_pct, s.block_ratio_cap_pct
        );
    }
    if s.ailment_avoid_uncapped_pct > 100.5 || s.status_defense.elemental_avoid_overflow_pct > 0.5 {
        let _ = writeln!(
            out,
            "⚠ 避免元素異常溢出：{:.1}%（未裁切 {:.1}%，真實溢出 {:.1}%，上限 100%）",
            s.ailment_avoid_pct,
            s.ailment_avoid_uncapped_pct,
            s.status_defense.elemental_avoid_overflow_pct
        );
    }
    if s.armor_phys_mit_raw_pct > 80.5 {
        let _ = writeln!(
            out,
            "⚠ 護甲物理減免溢出：{:.1}%（總 {:.1}%，上限 80%）",
            s.armor_phys_mit_pct, s.armor_phys_mit_raw_pct
        );
    }
    if s.dodge_raw_pct > s.dodge_cap_pct + 0.5 {
        let _ = writeln!(
            out,
            "⚠ 閃避率溢出：{:.1}%（總 {:.1}%，上限 {:.0}%）",
            s.attack_dodge_pct, s.dodge_raw_pct, s.dodge_cap_pct
        );
    }
    for (label, eff, uncapped) in [
        ("全域傷害減免", s.global_dr_pct, s.global_dr_uncapped_pct),
        ("物理傷害減免", s.phys_dr_pct, s.phys_dr_uncapped_pct),
        ("元素傷害減免", s.elem_dr_pct, s.elem_dr_uncapped_pct),
        ("擊中傷害減免", s.hit_dr_pct, s.hit_dr_uncapped_pct),
    ] {
        if uncapped > 90.5 {
            let _ = writeln!(
                out,
                "⚠ {}溢出：{:.1}%（總 {:.1}%，超出 90% 上限 {:.1}%）",
                label,
                eff,
                uncapped,
                uncapped - 90.0
            );
        }
    }
    let over_auras: Vec<&str> = s
        .aura_statuses
        .iter()
        .filter(|a| a.enabled && a.over_budget)
        .map(|a| a.name.as_str())
        .collect();
    if !over_auras.is_empty() {
        let _ = writeln!(
            out,
            "⚠ 封印超載導致光環失效：{}（魔力封印 {:.1}% / 生命封印 {:.1}% / 封印補償 +{:.1}%）",
            over_auras.join("、"),
            s.sealed_mana_pct,
            s.sealed_life_pct,
            s.sealed_mana_comp_pct
        );
    } else {
        let _ = writeln!(
            out,
            "- 魔力/生命封印：魔力 {:.1}% / 生命 {:.1}%（封印補償 +{:.1}%，光環效果 +{:.1}%）",
            s.sealed_mana_pct, s.sealed_life_pct, s.sealed_mana_comp_pct, s.aura_effect_pct
        );
    }
    if s.energy_used > s.energy_max {
        let _ = writeln!(
            out,
            "⚠ 技能能量超載：已用 {} / 上限 {}",
            s.energy_used, s.energy_max
        );
    } else {
        let _ = writeln!(out, "- 技能能量：{} / {}", s.energy_used, s.energy_max);
    }

    // 資源續航摘要
    let sus = &s.sustain;
    let _ = writeln!(
        out,
        "- 資源續航 [{}]：可持續覆蓋率 {:.0}%｜未封印血 {:.0}/魔 {:.0}｜消耗倍率 ×{:.2}（耗血模式={} {:.0}%）｜魔力淨收支 {:+.1}/s（耗 {:.1} / 回 {:.1}＋擊回 {:.1}）｜生命淨收支 {:+.1}/s（耗 {:.1} / 回 {:.1}＋偷取 {:.1}）｜自動觸發={}｜消耗流派={}",
        sus.status_label,
        sus.sustainable_uptime_pct,
        sus.unsealed_life,
        sus.unsealed_mana,
        sus.cost_multiplier,
        sus.uses_life_cost,
        sus.life_cost_conv_pct,
        sus.mana_net_per_sec,
        sus.mana_cost_per_sec,
        sus.mana_regen_per_sec,
        sus.mana_on_hit_per_sec,
        sus.life_net_per_sec,
        sus.life_cost_per_sec,
        sus.life_regen_per_sec,
        sus.life_leech_per_sec,
        sus.is_auto_triggered,
        sus.is_resource_spender_build,
    );

    // ── 五、生存防禦、機制狀態與條件開關 ──
    let _ = writeln!(out, "\n【五、生存防禦、機制狀態與條件開關】");
    let _ = writeln!(
        out,
        "- 三圍與屬性轉換：力量 {:.0}（生命 +{:.0}）/ 敏捷 {:.0}（閃避 +{:.0}%）/ 智慧 {:.0}（魔力 +{:.0}，護盾 +{:.0}%）",
        s.strength,
        s.life_from_str,
        s.dexterity,
        s.evasion_inc_from_dex,
        s.intelligence,
        s.mana_from_int,
        s.es_inc_from_int,
    );
    let _ = writeln!(
        out,
        "- 資源池：最大生命 {:.0}（Inc +{:.0}% / More +{:.0}%）｜最大護盾 {:.0}（Inc +{:.0}% / More +{:.0}%）｜最大魔力 {:.0}｜總血盾池 {:.0}",
        s.max_life,
        s.life_inc_pct,
        s.life_more_pct,
        s.max_energy_shield,
        s.es_inc_pct,
        s.es_more_pct,
        s.max_mana,
        surv.total_pool,
    );
    let _ = writeln!(
        out,
        "- 護甲與閃避：護甲 {:.0}（物理減傷 {:.1}% / 非物理減傷 {:.1}% / 非物理有效率 {:.0}%）｜閃避 {:.0}（攻閃 {:.1}% / 法閃 {:.1}%）",
        s.armor,
        s.armor_phys_mit_pct,
        s.armor_non_phys_mit_pct,
        s.non_phys_armor_eff_pct,
        s.evasion,
        s.attack_dodge_pct,
        s.spell_dodge_pct,
    );
    let _ = writeln!(
        out,
        "- 減傷與格擋：攻格 {:.1}% / 法格 {:.1}%（上限 {:.0}%，格擋比例 {:.0}%{}）｜全局減傷 {:.1}% / 擊中減傷 {:.1}% / 物理減傷 {:.1}% / 元素減傷 {:.1}% / 持續減傷 {:.1}% / 受傷緩衝 {:.1}% / 避免異常 {:.0}%",
        s.attack_block_pct,
        s.spell_block_pct,
        s.block_cap_pct,
        s.block_ratio_pct,
        if s.lucky_block { "，幸運格擋" } else { "" },
        s.global_dr_pct,
        s.hit_dr_pct,
        s.phys_dr_pct,
        s.elem_dr_pct,
        s.dot_dr_pct,
        s.damage_buffer_pct,
        s.ailment_avoid_pct,
    );
    if !s.incoming_conv_summary.is_empty() {
        let _ = writeln!(out, "- 承受傷害轉化：{}", s.incoming_conv_summary.join("、"));
    }
    let sd_notes: Vec<String> = StatusKind::ALL
        .iter()
        .enumerate()
        .filter_map(|(idx, kind)| {
            let st = s.status_defense.player.get(idx)?;
            if st.immune || st.damage_immune || st.avoid_pct > 0.1 || st.effect_inc_pct.abs() > 0.1
            {
                let mut flags = Vec::new();
                if st.immune {
                    flags.push("免疫".to_string());
                }
                if st.damage_immune {
                    flags.push("傷害免疫".to_string());
                }
                if st.avoid_pct > 0.1 {
                    flags.push(format!("避免{:.0}%", st.avoid_pct));
                }
                if st.effect_inc_pct.abs() > 0.1 {
                    flags.push(format!("效果{:+.0}%", st.effect_inc_pct));
                }
                Some(format!("{}({})", kind.label_zh(), flags.join(",")))
            } else {
                None
            }
        })
        .collect();
    if !sd_notes.is_empty() {
        let _ = writeln!(
            out,
            "- 異常與控制防禦（全元素免疫={}，抵抗核心={}）：{}",
            s.status_defense.elemental_all_immune,
            s.status_defense.resistance_core_active,
            sd_notes.join("、")
        );
    }
    let _ = writeln!(
        out,
        "- 有效血量 EHP：物理 {:.0} / 火 {:.0} / 冰 {:.0} / 電 {:.0} / 蝕 {:.0}",
        surv.ehp_phys, surv.ehp_fire, surv.ehp_cold, surv.ehp_lightning, surv.ehp_erosion
    );
    let _ = writeln!(
        out,
        "- 單次最大承傷 Max Hit：物理 {:.0} / 火 {:.0} / 冰 {:.0} / 電 {:.0} / 蝕 {:.0}",
        s.max_hit_phys, s.max_hit_fire, s.max_hit_cold, s.max_hit_lightning, s.max_hit_erosion
    );

    // 三祝福、戰意、激進/迅捷、詛咒、連動與藥劑
    let bs = &s.blessing_system;
    let fs = &s.fervor_system;
    let _ = writeln!(
        out,
        "- 祝福與戰意：聚能 {}/{}(源={})｜靈動 {}/{}(源={})｜堅韌 {}/{}(源={})｜戰意 {:.0}(效果 +{:.0}%, 源={}, 固定={:?})",
        bs.focus.active_stacks,
        bs.focus.max_stacks,
        bs.focus.has_source,
        bs.agility.active_stacks,
        bs.agility.max_stacks,
        bs.agility.has_source,
        bs.tenacity.active_stacks,
        bs.tenacity.max_stacks,
        bs.tenacity.has_source,
        fs.rating,
        fs.effect_pct,
        fs.has_source,
        fs.fixed_rating,
    );
    let bf = &s.buffs_system;
    let _ = writeln!(
        out,
        "- 激進與迅捷：攻擊激進(生效={}, 效果 +{:.0}%)｜法術激進(生效={}, 效果 +{:.0}%)｜迅捷(生效={}, 效果 +{:.0}%)｜三思而行(持有={}, 層={})",
        bf.attack_aggression.active,
        bf.attack_aggression.effect_pct,
        bf.spell_aggression.active,
        bf.spell_aggression.effect_pct,
        bf.quickness.active,
        bf.quickness.effect_pct,
        bf.has_think_thrice,
        bf.think_thrice_active_stacks,
    );
    let cs = &s.curse_system;
    if !cs.active_curses.is_empty() || !cs.dropped_curses.is_empty() {
        let act: Vec<String> = cs
            .active_curses
            .iter()
            .map(|c| {
                format!(
                    "{} Lv.{}(承受+{:.0}%)",
                    c.kind.label_zh(),
                    c.effective_level,
                    c.taken_pct
                )
            })
            .collect();
        let drop: Vec<String> = cs
            .dropped_curses
            .iter()
            .map(|c| {
                format!(
                    "{}({})",
                    c.kind.label_zh(),
                    c.dropped_reason.as_deref().unwrap_or("超上限")
                )
            })
            .collect();
        let _ = writeln!(
            out,
            "- 詛咒系統（上限 {}）：生效 [{}]{}",
            cs.max_curses,
            act.join("、"),
            if drop.is_empty() {
                String::new()
            } else {
                format!("｜⚠被擠掉 [{}]", drop.join("、"))
            }
        );
    }
    let lk = &s.linkage_eval;
    let mut lk_parts = Vec::new();
    if let Some(g) = lk.gale_ratio_pct {
        lk_parts.push(format!("狂風={:.0}%", g));
    }
    if !lk.proj_speed_to_inc_ratios.is_empty() {
        lk_parts.push(format!("投速→投傷×{}", lk.proj_speed_to_inc_ratios.len()));
    }
    if !lk.area_to_dmg_rules.is_empty() {
        lk_parts.push(format!("範圍→範傷×{}", lk.area_to_dmg_rules.len()));
    }
    if !lk.area_to_proj_speed_rules.is_empty() {
        lk_parts.push(format!("範圍→投速×{}", lk.area_to_proj_speed_rules.len()));
    }
    if !lk.move_speed_to_stat_rules.is_empty() {
        lk_parts.push(format!("移速→冷卻/速×{}", lk.move_speed_to_stat_rules.len()));
    }
    if !lk.life_to_es_pcts.is_empty() {
        lk_parts.push(format!("生命→護盾×{}", lk.life_to_es_pcts.len()));
    }
    if !lk_parts.is_empty() {
        let _ = writeln!(out, "- 跨屬性連動：{}", lk_parts.join("、"));
    }
    let _ = writeln!(
        out,
        "- 機能與藥劑：移速 +{:.0}%（{:.1} m/s）｜範圍 +{:.0}%｜投射物 {:+}（速度 {:+.0}%，Inc +{:.0}%/More +{:.0}%）｜冷卻 +{:.0}%｜持續 +{:.0}%｜收割冷卻 +{:.0}%｜惡化上限 {:.0}%｜藥劑倍率 ×{:.2}（Inc +{:.0}%/More +{:.0}%，藥理學={}，人造月亮={}）",
        s.move_speed_total_pct,
        s.move_speed_mps,
        s.skill_area_pct,
        s.projectile_count,
        s.effective_proj_speed_pct,
        s.proj_speed_inc_pct,
        s.proj_speed_more_pct,
        s.skill_cooldown_pct,
        s.skill_duration_pct,
        s.reap_recovery_pct,
        s.affliction_max_pct,
        s.elixir_effect_mult,
        s.elixir_effect_inc_pct,
        s.elixir_effect_more_pct,
        s.elixir_has_pharmacology,
        s.elixir_bottle_moon_active,
    );

    // 戰鬥條件與情境手動開關
    let active_conds: Vec<String> = sandbox
        .conditions
        .iter()
        .filter(|c| c.enabled)
        .map(|c| {
            let raw = c.raw_text.trim().replace('\n', "；");
            if raw.is_empty() {
                c.name.clone()
            } else {
                format!("{}（{}）", c.name, raw)
            }
        })
        .collect();
    let inactive_cond_count = sandbox.conditions.iter().filter(|c| !c.enabled).count();
    let _ = writeln!(
        out,
        "- 生效戰鬥條件（未啟用 {} 項）：{}",
        inactive_cond_count,
        if active_conds.is_empty() {
            "無".to_string()
        } else {
            active_conds.join("｜")
        }
    );
    let ro = &sandbox.resource_overrides;
    if ro.focus_blessing_stacks.is_some()
        || ro.agility_blessing_stacks.is_some()
        || ro.tenacity_blessing_stacks.is_some()
        || ro.fervor_rating.is_some()
    {
        let _ = writeln!(
            out,
            "- 資源手動覆寫：聚能={:?} / 靈動={:?} / 堅韌={:?} / 戰意={:?}",
            ro.focus_blessing_stacks,
            ro.agility_blessing_stacks,
            ro.tenacity_blessing_stacks,
            ro.fervor_rating
        );
    }
    let st = &sandbox.situational_toggles;
    let mut sit_parts = Vec::new();
    if st.in_divine_realm {
        sit_parts.push("處於神域內".to_string());
    }
    if st.channelling_min_overflow != 0 {
        sit_parts.push(format!("引導溢出={}", st.channelling_min_overflow));
    }
    if st.magus_elem_origins_active {
        sit_parts.push("元素魔靈三源齊開".to_string());
    }
    if st.magus_dot_origins_active {
        sit_parts.push("持續魔靈雙源齊開".to_string());
    }
    if st.temporary_recovery_buff_active {
        sit_parts.push("恢復技能4秒臨時效果".to_string());
    }
    if st.scorching_hot_stacks != 0 {
        sit_parts.push(format!("炙手可熱={}層", st.scorching_hot_stacks));
    }
    if st.recent_consumed_agility_blessing {
        sit_parts.push("最近消耗靈動祝福".to_string());
    }
    if st.on_kill_attack_aggression {
        sit_parts.push("擊敗獲得攻擊激進".to_string());
    }
    if st.think_thrice_stacks != 0 {
        sit_parts.push(format!("三思而行={}層", st.think_thrice_stacks));
    }
    if !sit_parts.is_empty() {
        let _ = writeln!(out, "- 情境手動開關：{}", sit_parts.join("、"));
    }

    // ── 六、完整配裝與系統配置明細（零截斷） ──
    let _ = writeln!(out, "\n【六、當前配裝與系統配置明細（零截斷）】");
    let mut gear_count = 0usize;
    for &slot in GearSlot::all() {
        if let Some(item) = sandbox.equipped.get(&slot) {
            gear_count += 1;
            let mut tags = vec![item.kind.label_zh().to_string()];
            if !item.base_type.trim().is_empty() {
                tags.push(item.base_type.trim().to_string());
            }
            if item.is_two_handed {
                tags.push("雙手".to_string());
            }
            if item.corroded {
                tags.push("已侵蝕".to_string());
            }
            if item.req_level > 0 {
                tags.push(format!("需求Lv.{}", item.req_level));
            }
            let base_s = if item.base_stats.trim().is_empty() {
                String::new()
            } else {
                format!("｜基底:{}", item.base_stats.trim().replace('\n', "/"))
            };
            let aff = item_affix_summary(item);
            let _ = writeln!(
                out,
                "- [{}] {}（{}）{}：{}",
                slot.label_zh(),
                item.name,
                tags.join("·"),
                base_s,
                if aff.is_empty() {
                    "（無詞綴）".to_string()
                } else {
                    aff
                }
            );
        }
    }
    if gear_count == 0 {
        let _ = writeln!(out, "- 裝備：目前尚未裝備任何部位");
    }

    // 英雄追憶（含強化等級、復甦與額外 Lv.1 槽）
    let mut mems: Vec<String> = sandbox
        .hero
        .memories
        .iter()
        .enumerate()
        .filter(|(idx, _)| sandbox.hero.is_memory_equipped(*idx))
        .map(|(idx, m)| {
            let lv = match idx {
                0 => "Lv.45",
                1 => "Lv.60",
                _ => "Lv.75",
            };
            let body = m.raw_text.replace('\n', "；");
            let rev = if m.revival_idx > 0 {
                format!("·復甦#{}", m.revival_idx)
            } else {
                String::new()
            };
            format!("{} {}（強化+{}{}；{}）", lv, m.name, m.enhance_level, rev, body)
        })
        .collect();
    if let Some(extra) = &sandbox.hero.lv1_extra_memory {
        if extra.enabled {
            let body = extra.raw_text.replace('\n', "；");
            mems.push(format!(
                "Lv.1額外 {}（強化+{}；{}）",
                extra.name, extra.enhance_level, body
            ));
        }
    }
    if !mems.is_empty() {
        let _ = writeln!(out, "- 英雄追憶：{}", mems.join("｜"));
    }

    // 天賦盤（含核心天賦、異度稜鏡、逆像與全量詞條）
    let talent_eval = evaluate_talent_board(&sandbox.talent_board);
    if talent_eval.total_points > 0 || !talent_eval.entries.is_empty() {
        let slot_summaries: Vec<String> = sandbox
            .talent_board
            .slots
            .iter()
            .enumerate()
            .filter_map(|(i, slot)| {
                let tree = slot.tree_slug.as_deref()?;
                let c12 = slot
                    .core_12_id
                    .as_deref()
                    .and_then(find_core_talent)
                    .map(|c| c.name)
                    .unwrap_or("未選");
                let c24 = slot
                    .core_24_id
                    .as_deref()
                    .and_then(find_core_talent)
                    .map(|c| c.name)
                    .unwrap_or("未選");
                Some(format!("板{}={} (12核心:{}/24核心:{})", i + 1, tree, c12, c24))
            })
            .collect();
        let prism_note = sandbox
            .talent_board
            .placed_prism
            .as_ref()
            .map(|p| format!("稜鏡={}@板{}({},{})", p.prism_id, p.slot_idx + 1, p.x, p.y))
            .unwrap_or_default();
        let inverse_note = sandbox
            .talent_board
            .placed_inverse
            .as_ref()
            .map(|p| {
                format!(
                    "逆像={}@板{}({},{})",
                    p.inverse_id,
                    p.slot_idx + 1,
                    p.x,
                    p.y
                )
            })
            .unwrap_or_default();
        let all_t: Vec<String> = talent_eval
            .entries
            .iter()
            .map(|(k, v)| format!("{}:{}", k, v))
            .collect();
        let _ = writeln!(
            out,
            "- 天賦盤（總投入 {} 點，{}；{}；{}）：{}",
            talent_eval.total_points,
            slot_summaries.join(" / "),
            if prism_note.is_empty() {
                "無異度稜鏡"
            } else {
                &prism_note
            },
            if inverse_note.is_empty() {
                "無逆像"
            } else {
                &inverse_note
            },
            all_t.join("；")
        );
    }

    // 神格石板（全量生效/失效 + 冥王規則狀態 + 違規原因與警告）
    let slate_eval = evaluate_slate_board(&sandbox.slate_board);
    if !slate_eval.active_entries.is_empty()
        || !slate_eval.inactive_entries.is_empty()
        || !slate_eval.invalid_slate_reasons.is_empty()
        || !slate_eval.warnings.is_empty()
    {
        let active_s: Vec<String> = slate_eval
            .active_entries
            .iter()
            .map(|e| {
                let copy_tag = if e.is_copied { "[複製/投影]" } else { "" };
                format!("{}{}", copy_tag, e.display_text)
            })
            .collect();
        let _ = writeln!(
            out,
            "- 神格石板（生效 {} 條 / 失效 {} 條｜放逐: 相鄰{}/不相鄰{} 啟動={}｜審判增幅板數 {}｜侵染投影板數 {}）：{}",
            slate_eval.active_entries.len(),
            slate_eval.inactive_entries.len(),
            slate_eval.exile_counts.0,
            slate_eval.exile_counts.1,
            slate_eval.exile_activated,
            slate_eval.trial_boost_pct_by_uid.len(),
            slate_eval.taint_ratio_by_uid.len(),
            active_s.join("；")
        );
        if !slate_eval.inactive_entries.is_empty() {
            let inactive_s: Vec<String> = slate_eval
                .inactive_entries
                .iter()
                .map(|e| {
                    format!(
                        "{}({})",
                        e.display_text,
                        e.inactive_reason.as_deref().unwrap_or("未生效")
                    )
                })
                .collect();
            let _ = writeln!(out, "  └ ⚠ 失效石板詞條：{}", inactive_s.join("；"));
        }
        if !slate_eval.invalid_slate_reasons.is_empty() {
            let reasons: Vec<String> = slate_eval
                .invalid_slate_reasons
                .iter()
                .map(|(uid, r)| format!("UID {}: {}", uid, r))
                .collect();
            let _ = writeln!(out, "  └ ⚠ 違規石板：{}", reasons.join("；"));
        }
        if !slate_eval.warnings.is_empty() {
            let _ = writeln!(
                out,
                "  └ ⚠ 石板規則警告：{}",
                slate_eval.warnings.join("；")
            );
        }
    }

    // 契靈與天命（上限 + 全量生效/未生效/雙生成對）
    let pact_eval = evaluate_pact_board(&sandbox.pact_board);
    if !pact_eval.effects.is_empty() || !pact_eval.warnings.is_empty() {
        let lim = &pact_eval.limits;
        let active_p: Vec<String> = pact_eval
            .effects
            .iter()
            .filter(|e| e.active)
            .map(|e| {
                let dual = match e.dual_status {
                    DualKismetStatus::NotDual => "",
                    DualKismetStatus::ActivePaired => "[雙生成對 2/2]",
                    DualKismetStatus::Unpaired => "[雙生未配對]",
                    DualKismetStatus::OverLimit => "[雙生超上限]",
                };
                format!("{}{}:{}", dual, e.title, e.raw_text)
            })
            .collect();
        let inactive_p: Vec<String> = pact_eval
            .effects
            .iter()
            .filter(|e| {
                !e.active && e.inactive_reason != PactEffectInactiveReason::DualPairedSecond
            })
            .map(|e| {
                let reason = match e.inactive_reason {
                    PactEffectInactiveReason::DualUnpaired => "雙生未配對（需 2 顆）",
                    PactEffectInactiveReason::DualOverLimit => "雙生超上限（限 2 顆）",
                    PactEffectInactiveReason::SlotOverLimit => "小/中天命槽位超限",
                    PactEffectInactiveReason::None | PactEffectInactiveReason::DualPairedSecond => {
                        "未生效"
                    }
                };
                format!("{}({})", e.title, reason)
            })
            .collect();
        let _ = writeln!(
            out,
            "- 契靈與天命（小天命 {}/{}，中天命 {}/{}，擴充格 {}/{}）：生效 {} 條 → {}",
            lim.used_micro,
            lim.max_micro,
            lim.used_medium,
            lim.max_medium,
            lim.total_expanded_slots,
            lim.max_expanded_slots,
            active_p.len(),
            active_p.join("；")
        );
        if !inactive_p.is_empty() {
            let _ = writeln!(out, "  └ ⚠ 未生效天命：{}", inactive_p.join("；"));
        }
        if !pact_eval.warnings.is_empty() {
            let _ = writeln!(out, "  └ ⚠ 契靈警告：{}", pact_eval.warnings.join("；"));
        }
    }

    // 追隨者（Follower）
    let fw = &sandbox.follower;
    if fw.enabled {
        let letter_label = find_follower_letter(&fw.letter_id)
            .map(|e| e.display_name)
            .unwrap_or(fw.letter_id.as_str());
        let installed: Vec<String> = fw
            .installed_skills
            .iter()
            .filter(|sk| !sk.skill_name.trim().is_empty())
            .map(|sk| {
                let sups: Vec<&str> = sk
                    .supports
                    .iter()
                    .map(|x| x.trim())
                    .filter(|x| !x.is_empty())
                    .collect();
                format!(
                    "{}{}[{}]",
                    if sk.is_origin { "[始源]" } else { "" },
                    sk.skill_name,
                    sups.join("+")
                )
            })
            .collect();
        let conds: Vec<String> = fw
            .active_conditions
            .iter()
            .filter(|(_, on)| **on)
            .map(|(k, _)| {
                let st = fw
                    .stack_counts
                    .get(k)
                    .map(|n| format!("×{}", n))
                    .unwrap_or_default();
                format!("{}{}", k, st)
            })
            .collect();
        let _ = writeln!(
            out,
            "- 追隨者：{}（{}）｜固有技能：{} [{}]｜安裝技能：{}｜啟用條件：{}{} ",
            letter_label,
            fw.rarity.label(),
            fw.exclusive_skill,
            fw.exclusive_supports.join("+"),
            if installed.is_empty() {
                "無".to_string()
            } else {
                installed.join("、")
            },
            if conds.is_empty() {
                "無".to_string()
            } else {
                conds.join("、")
            },
            if fw.custom_affix_text.trim().is_empty() {
                String::new()
            } else {
                format!("｜自訂詞條:{}", fw.custom_affix_text.trim().replace('\n', "；"))
            }
        );
    }

    // 自訂模擬詞條
    if !sandbox.custom_mods_text.trim().is_empty() {
        let _ = writeln!(
            out,
            "- 自訂模擬詞條（custom_mods_text）：{}",
            sandbox.custom_mods_text.trim().replace('\n', "；")
        );
    }

    // 保留參數使用提示，若外部只呼叫單純摘要則基準相關差異留給 build_diff_section
    let _ = baseline;

    out
}

/// 產生「基準快照 vs 沙盒試裝」專屬對比區塊（供 `CompareDiff` 主題使用）
pub fn build_diff_section(
    baseline: &BuildContext,
    sandbox: &BuildContext,
    diff: &BuildDiff,
) -> String {
    let mut out = String::with_capacity(2048);
    let _ = writeln!(out, "【零、基準快照 vs 沙盒試裝對比明細】");
    let _ = writeln!(
        out,
        "- 直擊 DPS：{} → {}（變化 {:+}，{:+.2}%）",
        format_dps_human(diff.baseline_dps),
        format_dps_human(diff.sandbox_dps),
        diff.delta_dps.round() as i64,
        diff.delta_pct,
    );
    let _ = writeln!(
        out,
        "- 八大乘區變化：點傷 {:+.2}%｜Inc {:+.2}%｜More {:+.2}%｜Taken {:+.2}%｜暴擊 {:+.2}%｜雙倍 {:+.2}%｜攻施速 {:+.2}%｜抗性穿透 {:+.2}%",
        diff.flat_delta_pct,
        diff.inc_delta_pct,
        diff.more_delta_pct,
        diff.taken_delta_pct,
        diff.crit_delta_pct,
        diff.double_dmg_delta_pct,
        diff.speed_delta_pct,
        diff.res_delta_pct,
    );

    let bs = &diff.baseline_result.survival;
    let ss = &diff.sandbox_result.survival;
    let _ = writeln!(
        out,
        "- 生存 EHP 變化：血盾池 {:.0}→{:.0}｜物 {:.0}→{:.0}｜火 {:.0}→{:.0}｜冰 {:.0}→{:.0}｜電 {:.0}→{:.0}｜蝕 {:.0}→{:.0}",
        bs.total_pool,
        ss.total_pool,
        bs.ehp_phys,
        ss.ehp_phys,
        bs.ehp_fire,
        ss.ehp_fire,
        bs.ehp_cold,
        ss.ehp_cold,
        bs.ehp_lightning,
        ss.ehp_lightning,
        bs.ehp_erosion,
        ss.ehp_erosion,
    );

    // 配置差異明細
    let mut diffs = Vec::new();
    if baseline.main_skill.name != sandbox.main_skill.name {
        diffs.push(format!(
            "主技能：{} → {}",
            baseline.main_skill.name, sandbox.main_skill.name
        ));
    }
    for &slot in GearSlot::all() {
        let b_item = baseline.equipped.get(&slot);
        let s_item = sandbox.equipped.get(&slot);
        match (b_item, s_item) {
            (None, None) => {}
            (Some(bi), None) => diffs.push(format!("[{}] 卸下 {}", slot.label_zh(), bi.name)),
            (None, Some(si)) => diffs.push(format!(
                "[{}] 新增 {}（{}）",
                slot.label_zh(),
                si.name,
                item_affix_summary(si)
            )),
            (Some(bi), Some(si)) => {
                let ba = item_affix_summary(bi);
                let sa = item_affix_summary(si);
                if bi.name != si.name || bi.corroded != si.corroded || ba != sa {
                    diffs.push(format!(
                        "[{}] {} → {}（原：{} ｜ 新：{}）",
                        slot.label_zh(),
                        bi.name,
                        si.name,
                        ba,
                        sa
                    ));
                }
            }
        }
    }
    if baseline.custom_mods_text.trim() != sandbox.custom_mods_text.trim() {
        diffs.push(format!(
            "自訂模擬詞條：「{}」→「{}」",
            baseline.custom_mods_text.trim().replace('\n', "；"),
            sandbox.custom_mods_text.trim().replace('\n', "；")
        ));
    }
    if baseline.follower.enabled != sandbox.follower.enabled
        || baseline.follower.letter_id != sandbox.follower.letter_id
        || baseline.follower.exclusive_skill != sandbox.follower.exclusive_skill
    {
        diffs.push(format!(
            "追隨者配置有變更（啟用 {}→{}，信件 {}→{}）",
            baseline.follower.enabled,
            sandbox.follower.enabled,
            baseline.follower.letter_id,
            sandbox.follower.letter_id
        ));
    }
    if diffs.is_empty() && diff.delta_pct.abs() < 1e-4 {
        let _ = writeln!(
            out,
            "- ⚠ 目前基準快照與沙盒試裝無配置差異（DPS 變化為 0）；請提醒玩家可先固定基準快照後再更換裝備/詞條進行比較，本次改為健檢當前構築。"
        );
    } else if !diffs.is_empty() {
        let _ = writeln!(out, "- 變更明細：");
        for d in diffs {
            let _ = writeln!(out, "  - {}", d);
        }
    }
    out
}
