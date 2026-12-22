use crate::models::{BuildContext, DamageBucket, GearKind, GearSlot, ParsedAffix, VerificationStatus};
use crate::ocr::parse_affix_block;
use crate::pacts::evaluate_pact_board;
use crate::slates::evaluate_slate_board;
use crate::tlidb_traits::find_hero_trait_spec;
use serde::{Deserialize, Serialize};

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
    pub active_affix_count: usize,
    pub unverified_count: usize,
    pub unverified_notes: Vec<String>,
    #[serde(default)]
    pub sources: BucketSources,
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

#[derive(Default)]
struct AggregatedStats {
    flat_min: f64,
    flat_max: f64,
    increased_pct: f64,
    more_pct: Vec<f64>,
    taken_pct: f64,
    crit_rating_pct: f64,
    crit_damage_pct: f64,
    speed_pct: f64,
    more_speed_pct: Vec<f64>,
    penetration_pct: f64,
    double_damage_pct: f64,
    active_affix_count: usize,
    unverified_notes: Vec<String>,
    sources: BucketSources,
}

fn collect_affix(
    acc: &mut AggregatedStats,
    affix: &ParsedAffix,
    source_label: &str,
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

    acc.active_affix_count += 1;
    let src = source_label.to_string();
    let det = affix.raw_text.clone();
    match affix.bucket {
        DamageBucket::FlatDamage => {
            let min_v = affix.values[0];
            let max_v = if affix.values.len() > 1 {
                affix.values[1]
            } else {
                min_v
            };
            acc.flat_min += min_v;
            acc.flat_max += max_v;
            acc.sources.flat.push(BucketSourceItem {
                source: src,
                detail: det,
                value_text: format!("{:.0}~{:.0}", min_v, max_v),
            });
        }
        DamageBucket::IncreasedDamage => {
            acc.increased_pct += affix.values[0];
            acc.sources.inc.push(BucketSourceItem {
                source: src,
                detail: det,
                value_text: format!("+{:.1}%", affix.values[0]),
            });
        }
        DamageBucket::MoreDamage => {
            acc.more_pct.push(affix.values[0]);
            acc.sources.more.push(BucketSourceItem {
                source: src,
                detail: det,
                value_text: format!("×{:.3} ({:+.1}%)", 1.0 + affix.values[0] / 100.0, affix.values[0]),
            });
        }
        DamageBucket::DamageTaken => {
            acc.taken_pct += affix.values[0];
            acc.sources.taken.push(BucketSourceItem {
                source: src,
                detail: det,
                value_text: format!("+{:.1}%", affix.values[0]),
            });
        }
        DamageBucket::CritRating => {
            acc.crit_rating_pct += affix.values[0];
            acc.sources.crit.push(BucketSourceItem {
                source: src,
                detail: det,
                value_text: format!("+{:.1}% 暴擊值", affix.values[0]),
            });
        }
        DamageBucket::CritDamage => {
            acc.crit_damage_pct += affix.values[0];
            acc.sources.crit.push(BucketSourceItem {
                source: src,
                detail: det,
                value_text: format!("+{:.1}% 暴傷", affix.values[0]),
            });
        }
        DamageBucket::AttackCastSpeed => {
            acc.speed_pct += affix.values[0];
            acc.sources.speed.push(BucketSourceItem {
                source: src,
                detail: det,
                value_text: format!("+{:.1}% 速", affix.values[0]),
            });
        }
        DamageBucket::MoreSpeed => {
            acc.more_speed_pct.push(affix.values[0]);
            acc.sources.speed.push(BucketSourceItem {
                source: src,
                detail: det,
                value_text: format!("額外 {:+.1}% 速", affix.values[0]),
            });
        }
        DamageBucket::Penetration => {
            acc.penetration_pct += affix.values[0];
            acc.sources.penetration.push(BucketSourceItem {
                source: src,
                detail: det,
                value_text: format!("+{:.1}% 穿透", affix.values[0]),
            });
        }
        DamageBucket::DoubleDamageChance => {
            acc.double_damage_pct += affix.values[0];
            acc.sources.double_dmg.push(BucketSourceItem {
                source: src,
                detail: det,
                value_text: format!("+{:.1}% 雙倍", affix.values[0]),
            });
        }
        DamageBucket::Unclassified => {}
    }
}

fn collect_text_block(
    acc: &mut AggregatedStats,
    raw_text: &str,
    source_label: &str,
    include_unverified: bool,
) {
    if raw_text.trim().is_empty() {
        return;
    }
    let affixes = parse_affix_block(raw_text, 0.95, 0.85);
    for affix in &affixes {
        collect_affix(acc, affix, source_label, include_unverified);
    }
}

fn calculate_survival(ctx: &BuildContext) -> SurvivalBreakdown {
    let d = &ctx.defense;
    let total_pool = (d.max_life + d.max_energy_shield).max(0.0);
    let global_factor = (1.0 - (d.global_dr_pct / 100.0).clamp(0.0, 0.90)).max(0.10);

    // Approximate armor physical mitigation (standard ARPG curve, capped at 90%)
    let armor_mit = if d.armor > 0.0 {
        (d.armor / (d.armor + 5000.0)).min(0.90)
    } else {
        0.0
    };
    let phys_taken = ((1.0 - armor_mit) * global_factor).max(0.05);

    let elem_ehp = |res_pct: f64| -> f64 {
        let clamped_res = res_pct.clamp(-100.0, 90.0);
        let taken = ((1.0 - clamped_res / 100.0) * global_factor).max(0.05);
        (total_pool / taken).round()
    };

    SurvivalBreakdown {
        total_pool: total_pool.round(),
        phys_mitigation_pct: (armor_mit * 100.0 * 10.0).round() / 10.0,
        ehp_phys: (total_pool / phys_taken).round(),
        ehp_fire: elem_ehp(d.fire_res_pct),
        ehp_cold: elem_ehp(d.cold_res_pct),
        ehp_lightning: elem_ehp(d.lightning_res_pct),
        ehp_erosion: elem_ehp(d.erosion_res_pct),
    }
}

pub fn calculate_build_dps(ctx: &BuildContext, include_unverified: bool) -> DpsResult {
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
            collect_affix(&mut agg, affix, &src_tag, include_unverified);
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
            include_unverified,
        );
    }

    // 3. Hero Trait (Lv.1 core + unlocked Lv.45/60/75 trait nodes) & Prerequisite-Gated Memories
    collect_text_block(&mut agg, &ctx.hero.trait_raw_text, "英雄特性自訂", include_unverified);
    let trait_spec = find_hero_trait_spec(&ctx.hero.hero_name, &ctx.hero.trait_name);
    if let Some(spec) = trait_spec {
        if !spec.lv1.calc_mod_text.is_empty() {
            collect_text_block(
                &mut agg,
                spec.lv1.calc_mod_text,
                &format!("英雄特性:Lv.1 {}", spec.lv1.name),
                include_unverified,
            );
        }
    }
    let tier_labels = ["Lv.45", "Lv.60", "Lv.75"];
    for (idx, mem) in ctx.hero.memories.iter().enumerate() {
        // Strict prerequisite chain: Lv.60/75 memories & traits only take effect when prior memories are equipped!
        if !ctx.hero.is_trait_tier_unlocked(idx) {
            continue;
        }
        collect_text_block(&mut agg, &mem.raw_text, &mem.slot_label, include_unverified);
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
                        include_unverified,
                    );
                }
            }
        }
    }

    // 4. Pactspirits (legacy free-text slots + 91TOB 3-sector PactBoard)
    for pact in &ctx.pactspirits {
        if pact.enabled {
            collect_text_block(&mut agg, &pact.raw_text, &pact.name, include_unverified);
        }
    }
    let pact_eval = evaluate_pact_board(&ctx.pact_board);
    for (src_label, affix) in pact_eval.to_parsed_affixes() {
        collect_affix(
            &mut agg,
            &affix,
            &format!("契約:{}", src_label),
            include_unverified,
        );
    }

    // 5. Enabled Conditions
    for cond in &ctx.conditions {
        if cond.enabled {
            collect_text_block(
                &mut agg,
                &cond.raw_text,
                &format!("條件:{}", cond.name),
                include_unverified,
            );
        }
    }

    // 6. Passive / Aura Skills
    for passive in &ctx.passive_skills {
        if !passive.passive_raw_text.trim().is_empty() {
            let label = if passive.name.trim().is_empty() {
                "被動光環".to_string()
            } else {
                format!("被動:{}", passive.name)
            };
            collect_text_block(&mut agg, &passive.passive_raw_text, &label, include_unverified);
        }
    }

    // 7. Custom Modifiers (one per line)
    collect_text_block(&mut agg, &ctx.custom_mods_text, "自訂詞條", include_unverified);

    // --- Standard Torchlight: Infinite Multiplier Pipeline ---
    // 1. Base Flat Damage
    let skill_flat_avg = (ctx.main_skill.base_flat_min + ctx.main_skill.base_flat_max) / 2.0;
    let added_min = ctx.baseline.flat_damage_min + agg.flat_min;
    let added_max = ctx.baseline.flat_damage_max + agg.flat_max;
    let added_flat_avg = ((added_min + added_max) / 2.0) * ctx.main_skill.added_damage_effectiveness;
    let base_flat_avg = skill_flat_avg + added_flat_avg;

    // 2. Increased Damage (Additive)
    let total_inc_pct = ctx.baseline.increased_damage_pct + agg.increased_pct;
    let increased_factor = (1.0 + total_inc_pct / 100.0).max(0.0);

    // 3. More Damage (Multiplicative: baseline + skill supports + gear/slates/conditions/custom)
    let mut more_factor = 1.0;
    for m in &ctx.baseline.more_multipliers_pct {
        more_factor *= (1.0 + m / 100.0).max(0.0);
        agg.sources.more.push(BucketSourceItem {
            source: "基礎設定".to_string(),
            detail: format!("基礎額外傷害 {:+.1}%", m),
            value_text: format!("×{:.3}", 1.0 + m / 100.0),
        });
    }
    for (idx, m) in ctx.main_skill.support_more_multipliers_pct.iter().enumerate() {
        more_factor *= (1.0 + m / 100.0).max(0.0);
        let sup_name = ctx
            .main_skill
            .support_names
            .get(idx)
            .cloned()
            .unwrap_or_else(|| format!("輔助槽 #{}", idx + 1));
        agg.sources.more.push(BucketSourceItem {
            source: format!("輔助技能:{}", sup_name),
            detail: format!("{} ({:+.1}%)", sup_name, m),
            value_text: format!("×{:.3}", 1.0 + m / 100.0),
        });
    }
    for m in &agg.more_pct {
        more_factor *= (1.0 + m / 100.0).max(0.0);
    }

    // 4. Enemy Damage Taken (Additive among Taken sources, independent multiplier bucket)
    let total_taken_pct = ctx.baseline.taken_damage_pct + agg.taken_pct;
    let taken_factor = (1.0 + total_taken_pct / 100.0).max(0.0);

    // 5. Crit Expected Multiplier
    let base_crit_chance = ctx.main_skill.base_crit_chance_pct / 100.0;
    let total_crit_rating = ctx.baseline.increased_crit_rating_pct + agg.crit_rating_pct;
    let effective_crit_chance = (base_crit_chance * (1.0 + total_crit_rating / 100.0)).clamp(0.0, 1.0);
    let total_crit_dmg_pct = (ctx.baseline.crit_damage_pct + agg.crit_damage_pct).max(100.0);
    let effective_crit_dmg = total_crit_dmg_pct / 100.0;
    let crit_factor = 1.0 + effective_crit_chance * (effective_crit_dmg - 1.0);

    // 6. Double Damage Expected Multiplier
    let double_damage_chance_pct =
        (ctx.baseline.double_damage_chance_pct + agg.double_damage_pct).clamp(0.0, 100.0);
    let double_damage_factor = 1.0 + double_damage_chance_pct / 100.0;

    // 7. Attack / Cast Speed (Inc * More)
    let total_speed_inc_pct = ctx.baseline.increased_speed_pct + agg.speed_pct;
    let mut speed_more_factor = 1.0;
    for ms in &agg.more_speed_pct {
        speed_more_factor *= (1.0 + ms / 100.0).max(0.0);
    }
    let effective_speed = (ctx.main_skill.base_speed
        * (1.0 + total_speed_inc_pct / 100.0)
        * speed_more_factor)
        .max(0.01);

    // 8. Enemy Resistance & Penetration
    let total_penetration_pct = ctx.baseline.penetration_pct + agg.penetration_pct;
    let effective_enemy_res_pct = ctx.baseline.enemy_resistance_pct - total_penetration_pct;
    let resistance_factor = (1.0 - effective_enemy_res_pct / 100.0).max(0.0);

    let avg_hit = base_flat_avg
        * increased_factor
        * more_factor
        * taken_factor
        * crit_factor
        * double_damage_factor
        * resistance_factor;
    let estimated_dps = avg_hit * effective_speed;

    DpsResult {
        estimated_dps: (estimated_dps * 100.0).round() / 100.0,
        avg_hit: (avg_hit * 100.0).round() / 100.0,
        buckets: BucketBreakdown {
            skill_flat_avg: (skill_flat_avg * 100.0).round() / 100.0,
            added_flat_avg: (added_flat_avg * 100.0).round() / 100.0,
            base_flat_avg: (base_flat_avg * 100.0).round() / 100.0,
            total_inc_pct,
            increased_factor,
            more_factor,
            total_taken_pct,
            taken_factor,
            crit_factor,
            effective_crit_chance_pct: effective_crit_chance * 100.0,
            effective_crit_damage_pct: total_crit_dmg_pct,
            double_damage_chance_pct,
            double_damage_factor,
            total_speed_inc_pct,
            speed_more_factor,
            effective_speed,
            total_penetration_pct,
            effective_enemy_res_pct,
            resistance_factor,
        },
        survival: calculate_survival(ctx),
        active_affix_count: agg.active_affix_count,
        unverified_count: agg.unverified_notes.len(),
        unverified_notes: agg.unverified_notes,
        sources: agg.sources,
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
