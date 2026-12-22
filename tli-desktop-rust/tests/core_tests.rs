use tli_assistant::calculator::{calculate_build_dps, calculate_marginal_gains, compare_builds};
use tli_assistant::models::{
    BuildContext, DamageBucket, EquipmentItem, GearKind, GearSlot, SkillSetup, SlateNode,
    SupportCategory, SupportGem, VerificationStatus,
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
            kind: GearKind::Crafted,
            is_two_handed: false,
            base_type: "法杖".into(),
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
        vec![30.0, 32.0, 35.5]
    );

    // Passive aura raw text should apply to DPS calculation
    let base = calculate_build_dps(&ctx, false);
    ctx.passive_skills[2].name = "增傷光環".to_string();
    ctx.passive_skills[2].passive_raw_text = "額外 +25% 傷害".to_string();
    let with_aura = calculate_build_dps(&ctx, false);
    let ratio = with_aura.estimated_dps / base.estimated_dps;
    assert!((ratio - 1.25).abs() < 0.01);
}

#[test]
fn test_skill_level_scaling_and_support_category() {
    let mut spell = SkillSetup::default();
    assert_eq!(spell.level, 20);
    assert!(spell.is_spell);

    // Lv.20 exact spell stats
    spell.apply_skill_level_scaling(100.0, 200.0, 1.40, 2.5, 8.0, true, 20);
    assert_eq!(spell.level, 20);
    assert_eq!(spell.verification_status, VerificationStatus::Verified);
    assert_eq!(spell.base_flat_min, 100.0);
    assert_eq!(spell.base_flat_max, 200.0);
    assert_eq!(spell.added_damage_effectiveness, 1.40);
    assert_eq!(spell.base_speed, 2.5);
    assert_eq!(spell.base_crit_chance_pct, 8.0);

    // Lv.21 spell: flat * 1.105^1, effectiveness unchanged
    spell.apply_skill_level_scaling(100.0, 200.0, 1.40, 2.5, 8.0, true, 21);
    assert_eq!(spell.level, 21);
    assert!((spell.base_flat_min - 110.5).abs() < 1e-6);
    assert!((spell.base_flat_max - 221.0).abs() < 1e-6);
    assert!((spell.added_damage_effectiveness - 1.40).abs() < 1e-9);

    // Lv.30 spell: flat * 1.105^10, effectiveness unchanged
    spell.apply_skill_level_scaling(100.0, 200.0, 1.40, 2.5, 8.0, true, 30);
    assert_eq!(spell.level, 30);
    let expected_lv30_mult = 1.105_f64.powi(10);
    assert!((spell.base_flat_min - 100.0 * expected_lv30_mult).abs() < 1e-6);
    assert!((spell.base_flat_max - 200.0 * expected_lv30_mult).abs() < 1e-6);
    assert!((spell.added_damage_effectiveness - 1.40).abs() < 1e-9);

    // Attack skill (!is_spell): Lv.20 vs Lv.21 vs Lv.30
    let mut attack = SkillSetup::default();
    attack.apply_skill_level_scaling(50.0, 90.0, 2.00, 1.8, 7.5, false, 20);
    assert!(!attack.is_spell);
    assert_eq!(attack.base_flat_min, 50.0);
    assert_eq!(attack.added_damage_effectiveness, 2.00);

    attack.apply_skill_level_scaling(50.0, 90.0, 2.00, 1.8, 7.5, false, 21);
    assert!((attack.base_flat_min - 50.0 * 1.06).abs() < 1e-6);
    assert!((attack.added_damage_effectiveness - 2.00 * 1.035).abs() < 1e-6);

    attack.apply_skill_level_scaling(50.0, 90.0, 2.00, 1.8, 7.5, false, 30);
    assert!((attack.base_flat_min - 50.0 * 1.06_f64.powi(10)).abs() < 1e-6);
    assert!((attack.added_damage_effectiveness - 2.00 * (1.0 + 0.035 * 10.0)).abs() < 1e-6);

    // SupportCategory default & special variants
    assert_eq!(SupportCategory::default(), SupportCategory::NormalActive);
    let noble = SupportGem {
        name: "裂變火球：炎爆 (華貴)".to_string(),
        icon_url: String::new(),
        more_pct: 42.0,
        category: SupportCategory::Noble,
        desc: String::new(),
    };
    assert_eq!(noble.category, SupportCategory::Noble);
}

#[test]
fn test_91tob_slate_board_geometry_copy_dedup_and_dps() {
    use tli_assistant::slates::{
        evaluate_slate_board, is_playable_cell, CopyDirection, SlateBoard, SlateKind, BOARD_SIZE,
    };

    // 1. Verify exact 6×6 octagonal 2-4-6-6-4-2 = 24 playable cells
    let mut playable = 0;
    for y in 0..BOARD_SIZE as i32 {
        for x in 0..BOARD_SIZE as i32 {
            if is_playable_cell(x, y) {
                playable += 1;
            }
        }
    }
    assert_eq!(playable, 24);
    assert!(!is_playable_cell(0, 0));
    assert!(is_playable_cell(2, 0));
    assert!(is_playable_cell(0, 2));

    // 2. Placement limits & Pluto mutual exclusion
    let mut board = SlateBoard::default();
    let trial_uid = board.try_add_slate(SlateKind::PlutoTrial).expect("add PlutoTrial");
    assert!(board.try_add_slate(SlateKind::PlutoTaint).is_err());
    assert!(board.try_add_slate(SlateKind::PlutoExile).is_err());
    board.remove(trial_uid);

    // 3. Replicate 91TOB exact scenario:
    //    SixGodSquare (2×2) at (2, 0) with "+18% 傷害" (Medium) + "格擋回復 (上限:1)" (LegendaryMedium)
    //    CornerOfDivinity with duplicate "格擋回復 (上限:1)"
    //    WhereStarsGather adjacent to SixGodSquare -> copies ONLY normal Medium "+18% 傷害", NOT LegendaryMedium!
    let sq_uid = board.try_add_slate(SlateKind::SixGodSquare).expect("add 2x2");
    assert!(board.try_move_to(sq_uid, 2, 0));
    if let Some(s) = board.get_mut(sq_uid) {
        s.talent_ids[0] = Some("med_dmg_18".to_string());
        s.talent_ids[1] = Some("leg_block_rec_u1".to_string());
    }

    let stars_uid = board
        .try_add_slate(SlateKind::WhereStarsGather)
        .expect("add WhereStarsGather");
    // Place WhereStarsGather at (2, 1) so its top arm (4,1) and left arm (2,2) touch SixGodSquare (2..=3, 0..=1)
    assert!(board.try_move_to(stars_uid, 2, 1));
    // Cannot add second WhereStarsGather (limit 1)
    assert!(board.try_add_slate(SlateKind::WhereStarsGather).is_err());

    let corner_uid = board
        .try_add_slate(SlateKind::CornerOfDivinity)
        .expect("add CornerOfDivinity");
    if let Some(s) = board.get_mut(corner_uid) {
        s.talent_ids[0] = Some("leg_block_rec_u1".to_string()); // duplicate unique_limit!
        s.talent_ids[1] = Some("leg_more_15_u1".to_string()); // +15% More
    }

    let eval = evaluate_slate_board(&board);
    // Active: med_dmg_18 (original) + leg_block_rec_u1 (first) + leg_more_15_u1 + med_dmg_18 (copied by WhereStarsGather) = 4
    // Inactive: leg_block_rec_u1 (duplicate) = 1
    assert_eq!(eval.active_entries.len(), 4);
    assert_eq!(eval.inactive_entries.len(), 1);

    // 4. Verify MothFire copies directional neighbor's last non-core talent and boosts DPS
    let moth_uid = board.try_add_slate(SlateKind::MothFire).expect("add MothFire");
    assert!(board.try_move_to(moth_uid, 1, 1)); // directly left of SixGodSquare at (2, 1)
    if let Some(m) = board.get_mut(moth_uid) {
        m.copy_dir = CopyDirection::Right;
    }

    let mut ctx = BuildContext::default();
    ctx.main_skill.verification_status = VerificationStatus::Verified;
    let base_dps = calculate_build_dps(&ctx, false).estimated_dps;
    ctx.slate_board = board;
    let with_slates_dps = calculate_build_dps(&ctx, false).estimated_dps;
    assert!(with_slates_dps > base_dps * 1.20);
}

#[test]
fn test_tlidb_full_slate_pool_god_reset_and_unique_limit_dps() {
    use tli_assistant::slates::{
        allowed_talents_for_slot, evaluate_slate_board, GodKind, SlateBoard, SlateKind,
    };
    use tli_assistant::tlidb_slates::FULL_SLATE_TALENTS;

    // 1. Full TLIDB catalog has > 1,200 talents and distinct per-god pools
    assert!(FULL_SLATE_TALENTS.len() >= 1200);
    let (_, might_pool) = allowed_talents_for_slot(SlateKind::SixGodSquare, GodKind::Might, 0, 0);
    let (_, know_pool) = allowed_talents_for_slot(SlateKind::SixGodSquare, GodKind::Knowledge, 0, 0);
    assert!(might_pool.len() >= 140);
    assert!(know_pool.len() >= 140);
    assert_ne!(might_pool[0].id, know_pool[0].id);

    // 2. Switching Six Gods resets selected affixes on that slate
    let mut board = SlateBoard::default();
    let uid1 = board.try_add_slate(SlateKind::SixGodSquare).unwrap();
    {
        let s = board.get_mut(uid1).unwrap();
        s.god = GodKind::Might;
        s.talent_ids[0] = Some(might_pool[0].id.to_string());
        assert!(s.set_god_and_reset_talents(GodKind::Knowledge));
        assert!(s.talent_ids.iter().all(|t| t.is_none()));
    }

    // 3. Unique limit ("限1" / "神格生效上限：1") ONLY applies ONCE to total DPS!
    let uid2 = board.try_add_slate(SlateKind::CornerOfDivinity).unwrap();
    board.get_mut(uid1).unwrap().custom_raw_text = "額外 +20% 傷害 （限1）".to_string();
    board.get_mut(uid2).unwrap().custom_raw_text = "額外 +20% 傷害 （限1）".to_string();

    let eval = evaluate_slate_board(&board);
    assert_eq!(eval.active_entries.len(), 1);
    assert_eq!(eval.inactive_entries.len(), 1);

    let mut ctx = BuildContext::default();
    ctx.main_skill.verification_status = VerificationStatus::Verified;
    let base_dps = calculate_build_dps(&ctx, false).estimated_dps;
    ctx.slate_board = board;
    let unique_dps = calculate_build_dps(&ctx, false).estimated_dps;
    // Exactly 1.20x (NOT 1.20 * 1.20 = 1.44x!)
    let ratio = unique_dps / base_dps;
    assert!((ratio - 1.20).abs() < 0.01, "expected 1.20x, got {}", ratio);
}

#[test]
fn test_91tob_pact_board_limits_override_undetermined_dual_and_dps() {
    use tli_assistant::pacts::{
        compute_board_limits, evaluate_pact_board, DualKismetStatus, PactBoard,
        UndeterminedChildKind, BASE_MEDIUM_DESTINY_LIMIT, BASE_MICRO_DESTINY_LIMIT,
    };
    use tli_assistant::tlidb_pacts::{DestinyType, DESTINY_DEFS, PACTSPIRIT_DEFS, RING_NODE_DEFS};

    // 1. Full 91TOB + TLIDB dataset counts
    assert_eq!(PACTSPIRIT_DEFS.len(), 109);
    assert_eq!(RING_NODE_DEFS.len(), 154);
    assert_eq!(DESTINY_DEFS.len(), 192);

    let micro_id = DESTINY_DEFS
        .iter()
        .find(|d| d.destiny_type == DestinyType::MicroFate && d.affix_text.contains("攻擊傷害"))
        .expect("micro attack damage destiny")
        .id
        .to_string();
    let med_id = DESTINY_DEFS
        .iter()
        .find(|d| d.destiny_type == DestinyType::MediumFate)
        .expect("medium destiny")
        .id
        .to_string();
    let dual_id = DESTINY_DEFS
        .iter()
        .find(|d| d.destiny_type == DestinyType::DualKismet)
        .expect("dual kismet")
        .id
        .to_string();

    let mut board = PactBoard::default();
    board.sectors[0].set_pact(Some(PACTSPIRIT_DEFS[0].slug.to_string()));
    board.sectors[0].level = 6;

    // 2. Base limits: 9 small, 4 medium
    let lim0 = compute_board_limits(&board);
    assert_eq!(lim0.max_micro, BASE_MICRO_DESTINY_LIMIT);
    assert_eq!(lim0.max_medium, BASE_MEDIUM_DESTINY_LIMIT);

    // Fill 9 small ring slots across sectors 0 and 1 (small ring indices: 0,1,3,4,6,7)
    let small_slots = [
        (0, 0),
        (0, 1),
        (0, 3),
        (0, 4),
        (0, 6),
        (0, 7),
        (1, 0),
        (1, 1),
        (1, 3),
    ];
    for &(s, r) in &small_slots {
        board
            .try_set_ring_destiny(s, r, Some(micro_id.clone()))
            .expect("within 9 small limit");
    }
    // 10th small destiny MUST fail before Undetermined Fate expansion
    assert!(board.try_set_ring_destiny(1, 4, Some(micro_id.clone())).is_err());

    // Fill 4 medium ring slots (medium ring indices: 2,5,8)
    let med_slots = [(0, 2), (0, 5), (0, 8), (1, 2)];
    for &(s, r) in &med_slots {
        board
            .try_set_ring_destiny(s, r, Some(med_id.clone()))
            .expect("within 4 medium limit");
    }
    // 5th medium destiny MUST fail before Undetermined Fate expansion
    assert!(board.try_set_ring_destiny(1, 5, Some(med_id.clone())).is_err());

    // 3. Undetermined Fate expansion increases small/medium limits!
    board.sectors[2].apply_undetermined_layout(&[
        UndeterminedChildKind::Micro,
        UndeterminedChildKind::Micro,
        UndeterminedChildKind::Medium,
        UndeterminedChildKind::Medium,
    ]);
    let lim1 = compute_board_limits(&board);
    assert_eq!(lim1.max_micro, 11);
    assert_eq!(lim1.max_medium, 6);

    // Now installing 10th small & 5th/6th medium succeeds!
    board
        .try_set_ring_destiny(1, 4, Some(micro_id.clone()))
        .expect("10th small allowed after undetermined expansion");
    board
        .try_set_undetermined_child_destiny(2, 2, Some(dual_id.clone()))
        .expect("1st dual kismet");

    // 4. Dual Kismet pairing rule: 1 copy = Unpaired (inactive), 2 copies = ActivePaired (applied ONCE)
    let eval_unpaired = evaluate_pact_board(&board);
    assert_eq!(
        eval_unpaired.dual_status_by_node.get(&(2, 2, true)),
        Some(&DualKismetStatus::Unpaired)
    );
    let dual_active_cnt_1 = eval_unpaired
        .effects
        .iter()
        .filter(|e| e.dual_status == DualKismetStatus::ActivePaired && e.active)
        .count();
    assert_eq!(dual_active_cnt_1, 0);

    board
        .try_set_undetermined_child_destiny(2, 3, Some(dual_id.clone()))
        .expect("2nd dual kismet");
    let eval_paired = evaluate_pact_board(&board);
    assert_eq!(
        eval_paired.dual_status_by_node.get(&(2, 2, true)),
        Some(&DualKismetStatus::ActivePaired)
    );
    assert_eq!(
        eval_paired.dual_status_by_node.get(&(2, 3, true)),
        Some(&DualKismetStatus::ActivePaired)
    );
    let dual_active_cnt_2 = eval_paired
        .effects
        .iter()
        .filter(|e| e.dual_status == DualKismetStatus::ActivePaired && e.active)
        .count();
    assert_eq!(dual_active_cnt_2, 1, "Paired Dual Kismet must apply exactly ONCE");

    // 5. DPS engine integration
    let mut ctx = BuildContext::default();
    ctx.main_skill.verification_status = VerificationStatus::Verified;
    let base_dps = calculate_build_dps(&ctx, false).estimated_dps;
    ctx.pact_board = board;
    let with_pact_dps = calculate_build_dps(&ctx, false).estimated_dps;
    assert!(
        with_pact_dps > base_dps,
        "Expected PactBoard to increase DPS ({} vs {})",
        with_pact_dps,
        base_dps
    );
}
