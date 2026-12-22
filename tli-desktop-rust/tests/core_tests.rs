use tli_assistant::calculator::{calculate_build_dps, calculate_marginal_gains, compare_builds};
use tli_assistant::models::{
    BuildContext, DamageBucket, EquipmentItem, GearSlot, SlateNode, VerificationStatus,
};
use tli_assistant::ocr::parse_affix_line;

#[test]
fn test_ocr_affix_verification_boundary() {
    let verified = parse_affix_line("附加 15 - 35 點火焰傷害", 0.95, 0.85);
    assert_eq!(verified.verification_status, VerificationStatus::Verified);
    assert_eq!(verified.values, vec![15.0, 35.0]);

    let low_conf = parse_affix_line("額外 +20% 傷害", 0.70, 0.85);
    assert_eq!(low_conf.verification_status, VerificationStatus::Unverified);

    let unknown = parse_affix_line("未知的賽季詞綴", 0.99, 0.85);
    assert_eq!(unknown.verification_status, VerificationStatus::Unverified);

    // Simplified Chinese + new buckets
    let taken = parse_affix_line("敌人承受 +18% 伤害", 0.95, 0.85);
    assert_eq!(taken.bucket, DamageBucket::DamageTaken);
    assert_eq!(taken.values, vec![18.0]);

    let double_dmg = parse_affix_line("+20% 双倍伤害机率", 0.95, 0.85);
    assert_eq!(double_dmg.bucket, DamageBucket::DoubleDamageChance);
    assert_eq!(double_dmg.values, vec![20.0]);
}

#[test]
fn test_baseline_vs_sandbox_slate_and_gear_diff() {
    let mut baseline = BuildContext::default();
    baseline.main_skill.verification_status = VerificationStatus::Verified;

    let mut sandbox = baseline.clone();
    sandbox.equipped.insert(
        GearSlot::WeaponMain,
        EquipmentItem {
            id: "w1".into(),
            name: "烈焰法杖".into(),
            slot: GearSlot::WeaponMain,
            icon_url: String::new(),
            affixes: vec![parse_affix_line("額外 +20% 火焰傷害", 0.95, 0.85)],
        },
    );
    sandbox.slates.push(SlateNode {
        id: "s1".into(),
        name: "石板 #1".into(),
        enabled: true,
        affixes: vec![parse_affix_line("+30% 暴擊傷害", 0.95, 0.85)],
    });

    let diff = compare_builds(&baseline, &sandbox, false);
    assert!(diff.delta_dps > 0.0);
    assert!(diff.more_delta_pct > 19.0);
    assert!(diff.crit_delta_pct > 0.0);

    // Unverified affix should be excluded when include_unverified = false
    let mut unverified_sandbox = baseline.clone();
    unverified_sandbox.slates.push(SlateNode {
        id: "s2".into(),
        name: "未驗證石板".into(),
        enabled: true,
        affixes: vec![parse_affix_line("額外 +100% 傷害", 0.50, 0.85)],
    });

    let excluded_res = calculate_build_dps(&unverified_sandbox, false);
    let base_res = calculate_build_dps(&baseline, false);
    assert_eq!(excluded_res.estimated_dps, base_res.estimated_dps);
    assert_eq!(excluded_res.unverified_count, 1);
}

#[test]
fn test_custom_mods_conditions_and_marginal_gains() {
    let mut ctx = BuildContext::default();
    ctx.main_skill.verification_status = VerificationStatus::Verified;
    let base = calculate_build_dps(&ctx, false);

    ctx.custom_mods_text = "敵人承受 +20% 傷害\n+25% 雙倍傷害機率".to_string();
    let with_custom = calculate_build_dps(&ctx, false);
    // 1.2 * 1.25 = 1.5x DPS
    let ratio = with_custom.estimated_dps / base.estimated_dps;
    assert!((ratio - 1.5).abs() < 0.01);

    // Marginal gains should return sorted non-empty ranking
    let gains = calculate_marginal_gains(&ctx, false);
    assert!(!gains.is_empty());
    assert!(gains[0].delta_pct >= gains.last().unwrap().delta_pct);
    assert!(with_custom.survival.ehp_fire > with_custom.survival.total_pool);
}

#[test]
fn test_skill_link_slots_sync_and_passive_aura_dps() {
    let mut ctx = BuildContext::default();
    ctx.main_skill.verification_status = VerificationStatus::Verified;

    assert_eq!(ctx.active_skills.len(), 5);
    assert_eq!(ctx.passive_skills.len(), 4);
    assert_eq!(ctx.active_skills[0].name, "裂變火球");
    assert_eq!(
        ctx.active_skills[0]
            .supports
            .iter()
            .flatten()
            .count(),
        3
    );

    ctx.sync_main_skill_from_active_slot0();
    assert_eq!(ctx.main_skill.name, "裂變火球");
    assert_eq!(
        ctx.main_skill.support_names,
        vec!["法術集中", "過載", "提高暴擊傷害"]
    );
    assert_eq!(
        ctx.main_skill.support_more_multipliers_pct,
        vec![30.0, 32.0, 28.0]
    );

    // Passive aura raw text should apply to DPS calculation
    let base = calculate_build_dps(&ctx, false);
    ctx.passive_skills[2].name = "增傷光環".to_string();
    ctx.passive_skills[2].passive_raw_text = "額外 +25% 傷害".to_string();
    let with_aura = calculate_build_dps(&ctx, false);
    let ratio = with_aura.estimated_dps / base.estimated_dps;
    assert!((ratio - 1.25).abs() < 0.01);
}
