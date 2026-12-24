use tli_assistant::calculator::{calculate_build_dps, calculate_marginal_gains, compare_builds};
use tli_assistant::models::{
    BuildContext, DamageBucket, EquipmentItem, GearKind, GearSlot, SkillLinkSlot, SkillSetup,
    SlateNode, SupportCategory, SupportGem, VerificationStatus,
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
            corroded: false,
            req_level: 86,
            base_stats: String::new(),
            structured_affixes: Vec::new(),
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
        level: 20,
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

#[test]
fn test_pact_constellation_geometry_zero_overlap_all_51_nodes() {
    use eframe::egui;
    use tli_assistant::pact_ui::compute_sector_geometry;
    use tli_assistant::pacts::UndeterminedChildKind;

    // Worst case: all 3 sectors expanded with 5 MEDIUM child slots (largest node radii!)
    let worst_children = [UndeterminedChildKind::Medium; 5];
    for &radius_max in &[180.0_f32, 240.0, 320.0] {
        let center = egui::pos2(400.0, 400.0);
        let mut all_nodes: Vec<(String, egui::Pos2, f32)> = Vec::new();
        for s in 0..3 {
            let g = compute_sector_geometry(center, radius_max, s, &worst_children);
            all_nodes.push((format!("s{}_avatar", s), g.avatar.0, g.avatar.1));
            all_nodes.push((format!("s{}_core", s), g.core.0, g.core.1));
            all_nodes.push((format!("s{}_undet_root", s), g.undet_root.0, g.undet_root.1));
            for (r, &(pt, rad)) in g.rings.iter().enumerate() {
                all_nodes.push((format!("s{}_ring{}", s, r), pt, rad));
            }
            for (c, &(pt, rad)) in g.undet_children.iter().enumerate() {
                all_nodes.push((format!("s{}_child{}", s, c), pt, rad));
            }
        }
        assert_eq!(all_nodes.len(), 51);
        for i in 0..all_nodes.len() {
            for j in (i + 1)..all_nodes.len() {
                let (ref n1, p1, r1) = all_nodes[i];
                let (ref n2, p2, r2) = all_nodes[j];
                let dist = p1.distance(p2);
                let min_allowed = r1 + r2 + 2.0;
                assert!(
                    dist >= min_allowed,
                    "Node overlap at R={}: {} and {} have dist={:.1} < {:.1}",
                    radius_max,
                    n1,
                    n2,
                    dist,
                    min_allowed
                );
            }
        }
    }
}

#[test]
fn test_mothfire_and_prairiefire_copied_display_and_exact_dps() {
    use tli_assistant::slates::{evaluate_slate_board, CopyDirection, SlateBoard, SlateKind};

    let mut base_ctx = BuildContext::default();
    base_ctx.main_skill.verification_status = VerificationStatus::Verified;
    let base_dps = calculate_build_dps(&base_ctx, false).estimated_dps;

    // 1. Place a SixGodSquare at (2, 2) with custom "+20% More Damage" (non-unique)
    let mut board = SlateBoard::default();
    let sq_uid = board.try_add_slate(SlateKind::SixGodSquare).unwrap();
    assert!(board.try_move_to(sq_uid, 2, 2));
    board.get_mut(sq_uid).unwrap().custom_raw_text = "額外 +20% 傷害".to_string();

    let mut ctx1 = base_ctx.clone();
    ctx1.slate_board = board.clone();
    let single_dps = calculate_build_dps(&ctx1, false).estimated_dps;
    assert!(
        ((single_dps / base_dps) - 1.20).abs() < 0.005,
        "single slate expected 1.20x, got {}",
        single_dps / base_dps
    );

    // 2. Place MothFire at (1, 2) pointing Right -> copies SixGodSquare's last non-core affix
    let moth_uid = board.try_add_slate(SlateKind::MothFire).unwrap();
    assert!(board.try_move_to(moth_uid, 1, 2));
    board.get_mut(moth_uid).unwrap().copy_dir = CopyDirection::Right;

    let eval_moth = evaluate_slate_board(&board);
    let moth_copied = eval_moth.copied_entries_for(moth_uid);
    assert_eq!(moth_copied.len(), 1);
    assert!(moth_copied[0].active);
    assert!(moth_copied[0].copied_from_label.is_some());
    assert!(moth_copied[0].parsed_dps_summary().is_some());
    assert_eq!(eval_moth.active_copied_count_for(moth_uid), 1);

    let mut ctx2 = base_ctx.clone();
    ctx2.slate_board = board.clone();
    let moth_dps = calculate_build_dps(&ctx2, false).estimated_dps;
    // 1.20 * 1.20 = 1.44x!
    assert!(
        ((moth_dps / base_dps) - 1.44).abs() < 0.005,
        "MothFire copy expected 1.44x, got {}",
        moth_dps / base_dps
    );

    // 3. Place PrairieFire at (2, 1) adjacent to SixGodSquare(2,2) and FallingStarlight at (2, 0)
    let star_uid = board.try_add_slate(SlateKind::FallingStarlight).unwrap();
    assert!(board.try_move_to(star_uid, 2, 0));
    board.get_mut(star_uid).unwrap().custom_raw_text = "額外 +10% 傷害".to_string();

    let prairie_uid = board.try_add_slate(SlateKind::PrairieFire).unwrap();
    assert!(board.try_move_to(prairie_uid, 2, 1));

    let eval_prairie = evaluate_slate_board(&board);
    let prairie_copied = eval_prairie.copied_entries_for(prairie_uid);
    assert_eq!(prairie_copied.len(), 2);
    assert!(prairie_copied.iter().all(|e| e.active && e.parsed_dps_summary().is_some()));

    let mut ctx3 = base_ctx.clone();
    ctx3.slate_board = board.clone();
    let prairie_dps = calculate_build_dps(&ctx3, false).estimated_dps;
    // Original sq (1.20) * MothFire copy sq (1.20) * Original corner (1.10) * PrairieFire copies sq (1.20) & corner (1.10)
    let expected_ratio = 1.20_f64.powi(3) * 1.10_f64.powi(2);
    assert!(
        ((prairie_dps / base_dps) - expected_ratio).abs() < 0.01,
        "PrairieFire copy expected {:.4}x, got {:.4}x",
        expected_ratio,
        prairie_dps / base_dps
    );

    // 4. Unique-limit ("限1") affix copied by MothFire must show on MothFire as inactive and NOT double-count DPS
    let mut u_board = SlateBoard::default();
    let u_sq = u_board.try_add_slate(SlateKind::SixGodSquare).unwrap();
    assert!(u_board.try_move_to(u_sq, 2, 2));
    u_board.get_mut(u_sq).unwrap().custom_raw_text = "額外 +25% 傷害 （神格生效上限：1）".to_string();
    let u_moth = u_board.try_add_slate(SlateKind::MothFire).unwrap();
    assert!(u_board.try_move_to(u_moth, 1, 2));
    u_board.get_mut(u_moth).unwrap().copy_dir = CopyDirection::Right;

    let u_eval = evaluate_slate_board(&u_board);
    let u_moth_copied = u_eval.copied_entries_for(u_moth);
    assert_eq!(u_moth_copied.len(), 1);
    assert!(!u_moth_copied[0].active);
    assert!(u_moth_copied[0].inactive_reason.is_some());
    assert_eq!(u_eval.active_copied_count_for(u_moth), 0);

    let mut u_ctx = base_ctx.clone();
    u_ctx.slate_board = u_board;
    let u_dps = calculate_build_dps(&u_ctx, false).estimated_dps;
    assert!(
        ((u_dps / base_dps) - 1.25).abs() < 0.005,
        "Unique-limit copied affix expected 1.25x, got {}",
        u_dps / base_dps
    );
}

#[test]
fn test_tlidb_inc_vs_more_attributes_conversion_and_armor_sheet() {
    // 1. Strict Inc (加算) vs More (額外疊乘) & Guardrails
    let inc1 = parse_affix_line("+100% 傷害", 0.95, 0.85);
    let more1 = parse_affix_line("額外 +50% 投射物傷害", 0.95, 0.85);
    let more_neg = parse_affix_line("額外 -20% 傷害", 0.95, 0.85);
    let dr_mod = parse_affix_line("20% 全域傷害減免", 0.95, 0.85);
    let conv_mod = parse_affix_line("50% 物理傷害轉化為火焰傷害", 0.95, 0.85);
    assert_eq!(inc1.bucket, DamageBucket::IncreasedDamage);
    assert_eq!(more1.bucket, DamageBucket::MoreDamage);
    assert_eq!(more_neg.bucket, DamageBucket::MoreDamage);
    assert_eq!(more_neg.values, vec![-20.0]);
    assert_eq!(dr_mod.bucket, DamageBucket::DamageMitigation);
    assert_eq!(conv_mod.bucket, DamageBucket::DamageConversion);

    // Build with 0% baseline Inc, 裂變火球 (主屬性: 智慧, 標籤: 法術, 投射物, 火焰, 範圍, 直射, 智慧)
    let mut ctx = BuildContext::default();
    ctx.main_skill.verification_status = VerificationStatus::Verified;
    ctx.baseline.increased_damage_pct = 0.0;
    ctx.baseline.more_multipliers_pct.clear();
    ctx.main_skill.support_more_multipliers_pct.clear();
    ctx.passive_skills.clear();

    let base = calculate_build_dps(&ctx, false);

    // Additive Inc: +100% + +100% = +200% => 3.0x
    let mut inc_ctx = ctx.clone();
    inc_ctx.custom_mods_text = "+100% 傷害\n+100% 火焰傷害".to_string();
    let inc_res = calculate_build_dps(&inc_ctx, false);
    assert!(((inc_res.estimated_dps / base.estimated_dps) - 3.0).abs() < 0.01);

    // Multiplicative More: 額外 +50% × 額外 +50% = 1.5 * 1.5 = 2.25x (NOT 2.0x!)
    let mut more_ctx = ctx.clone();
    more_ctx.custom_mods_text = "額外 +50% 投射物傷害\n額外 +50% 火焰傷害".to_string();
    let more_res = calculate_build_dps(&more_ctx, false);
    assert!(((more_res.estimated_dps / base.estimated_dps) - 2.25).abs() < 0.01);

    // 2. Tag filtering: 裂變火球 is Spell, so "+100% 攻擊傷害" must NOT apply!
    let mut wrong_tag_ctx = ctx.clone();
    wrong_tag_ctx.custom_mods_text = "+100% 攻擊傷害".to_string();
    let wrong_tag_res = calculate_build_dps(&wrong_tag_ctx, false);
    assert!((wrong_tag_res.estimated_dps - base.estimated_dps).abs() < 0.01);

    // 3. TLIDB Official Attributes:
    //    裂變火球 main stat = 智慧 -> +100 智慧 = 額外 +50% 傷害 (1.50x), +50 魔力, +5% 護盾加成
    let mut int_ctx = ctx.clone();
    int_ctx.custom_mods_text = "+100 智慧\n+100 力量\n+100 敏捷".to_string();
    let int_res = calculate_build_dps(&int_ctx, false);
    assert!(
        ((int_res.estimated_dps / base.estimated_dps) - 1.50).abs() < 0.01,
        "100 智慧 on 裂變火球 should give 1.50x More, got {:.4}x",
        int_res.estimated_dps / base.estimated_dps
    );
    assert_eq!(int_res.sheet.strength, 100.0);
    assert_eq!(int_res.sheet.dexterity, 100.0);
    assert_eq!(int_res.sheet.intelligence, 100.0);
    assert!((int_res.sheet.life_from_str - 20.0).abs() < 0.1);
    assert!((int_res.sheet.mana_from_int - 50.0).abs() < 0.1);
    assert!((int_res.sheet.es_inc_from_int - 5.0).abs() < 0.01);
    assert!((int_res.sheet.evasion_inc_from_dex - 2.0).abs() < 0.01);

    // Dual main-stat skill 專注斬 (力量, 敏捷): +100 力量 + +100 敏捷 => sum 200 * 0.5% = +100% (2.0x, NOT 2.25x!)
    let mut dual_ctx = ctx.clone();
    dual_ctx.main_skill.name = "專注斬".to_string();
    dual_ctx.main_skill.is_spell = false;
    let dual_base = calculate_build_dps(&dual_ctx, false);
    dual_ctx.custom_mods_text = "+100 力量\n+100 敏捷".to_string();
    let dual_res = calculate_build_dps(&dual_ctx, false);
    assert!(
        ((dual_res.estimated_dps / dual_base.estimated_dps) - 2.0).abs() < 0.01,
        "Dual main-stat 100 Str + 100 Dex should sum first to 2.0x, got {:.4}x",
        dual_res.estimated_dps / dual_base.estimated_dps
    );

    // 4. TLIDB Official Armor Formula: 30000 / (0.9 * 30000 + 30000) = 52.6%, non-phys = 31.6%
    let mut armor_ctx = ctx.clone();
    armor_ctx.defense.armor = 30000.0;
    armor_ctx.defense.erosion_res_pct = 60.0;
    let armor_res = calculate_build_dps(&armor_ctx, false);
    assert!((armor_res.sheet.armor_phys_mit_pct - 52.6).abs() < 0.2);
    assert!((armor_res.sheet.armor_non_phys_mit_pct - 31.6).abs() < 0.2);
    assert!((armor_res.sheet.ailment_avoid_pct - 60.0).abs() < 0.1);
}

#[test]
fn test_tlidb_revival_affixes_lv1_extra_slot_and_trait_icons() {
    use tli_assistant::assets::format_memory_base_stat_scaled;
    use tli_assistant::models::HeroMemorySlot;
    use tli_assistant::tlidb_revival::{
        available_revival_indices, get_revival_affix, ExtraSlotMemoryKind, TLIDB_REVIVAL_AFFIXES,
    };
    use tli_assistant::tlidb_traits::HERO_TRAIT_SPECS;

    // 1. All 28 hero traits & all 195 trait nodes must have official TLIDB icon URLs
    assert_eq!(HERO_TRAIT_SPECS.len(), 28);
    let mut node_count = 0usize;
    for spec in HERO_TRAIT_SPECS {
        assert!(spec.lv1.icon_url.starts_with("https://cdn.tlidb.com/"));
        node_count += 1;
        for tier in [spec.lv45, spec.lv60, spec.lv75] {
            for n in tier {
                assert!(
                    n.icon_url.starts_with("https://cdn.tlidb.com/") && n.icon_url.ends_with(".webp"),
                    "Missing TLIDB icon_url on {} {} -> {}",
                    spec.hero_name,
                    spec.trait_name,
                    n.name
                );
                node_count += 1;
            }
        }
    }
    assert_eq!(node_count, 195);

    // 2. Complete TLIDB revival pool + hero-exclusive filtering
    assert!(TLIDB_REVIVAL_AFFIXES.len() >= 80);
    let sage_avail = available_revival_indices("藥香師 賽琪", "甘草前調");
    let sage_ids: Vec<&str> = sage_avail.iter().map(|&i| get_revival_affix(i).id).collect();
    assert!(sage_ids.contains(&"moon_origin"));
    assert!(sage_ids.contains(&"sage1_panacea_side_effect"));
    assert!(sage_ids.contains(&"sage1_pharmacology"));
    assert!(!sage_ids.contains(&"rehan1_hero_wit"));

    // 3. 1-only revived memory enforcement + Lv.1 extra memory slot unlock & DPS calculation
    let mut ctx = BuildContext::default();
    ctx.main_skill.verification_status = VerificationStatus::Verified;
    let base_dps = calculate_build_dps(&ctx, false).estimated_dps;

    let moon_origin_idx = TLIDB_REVIVAL_AFFIXES
        .iter()
        .position(|a| a.id == "moon_origin")
        .expect("moon_origin present");
    ctx.hero.memories[0].name = "至臻·+132% 傷害".to_string();
    ctx.hero.memories[0].raw_text = "+132% 傷害".to_string();
    ctx.hero.memories[0].revival_idx = moon_origin_idx;

    // Slot 1 & 2 must see conflict with slot 0; slot 0 itself has no conflict
    assert_eq!(ctx.hero.revival_conflict_slot(0), None);
    assert_eq!(ctx.hero.revival_conflict_slot(1), Some(0));
    assert_eq!(ctx.hero.revival_conflict_slot(2), Some(0));

    // Artificial Moon: Origin unlocks Lv.1 extra Origin slot (max Lv.50, -60% penalty)
    let grant = ctx.hero.lv1_extra_slot_grant().expect("extra slot unlocked");
    assert_eq!(grant.kind, ExtraSlotMemoryKind::Origin);
    assert_eq!(grant.max_enhance_level, 50);
    assert!((grant.penalty_pct - (-60.0)).abs() < 1e-6);
    assert!(grant.is_artificial_moon);

    // Base stat with -60% penalty: 132 * 0.4 = 52.8 -> +53% 傷害
    let penalized_base = format_memory_base_stat_scaled(45, 0, 50, false, grant.penalty_pct);
    assert_eq!(penalized_base, "+53% 傷害");

    // Equip Lv.1 extra memory with +20% More fixed affix and verify DPS increases
    let before_extra_dps = calculate_build_dps(&ctx, false).estimated_dps;
    assert!(before_extra_dps > base_dps);
    ctx.hero.lv1_extra_memory = Some(HeroMemorySlot {
        level: 45,
        slot_label: "Lv.1 額外追憶 · 本源的追憶".to_string(),
        name: "至臻·+53% 傷害".to_string(),
        enabled: true,
        raw_text: "額外 +20% 傷害".to_string(),
        enhance_level: 50,
        profit_loss_active: false,
        base_stat_idx: 0,
        revival_idx: 0,
        fixed_affixes: [(0, 0.0), (0, 0.0)],
        random_affixes: [(0, 0.0), (0, 0.0)],
    });
    let after_extra_dps = calculate_build_dps(&ctx, false).estimated_dps;
    assert!(
        ((after_extra_dps / before_extra_dps) - 1.20).abs() < 0.01,
        "Lv.1 extra memory +20% More should yield 1.20x DPS, got {:.4}x",
        after_extra_dps / before_extra_dps
    );
}

#[test]
fn test_llm_providers_presets_vision_prompt_and_ollama_url() {
    use tli_assistant::llm::{
        build_analysis_prompt, models_list_endpoint, ollama_tags_url, LlmConfig, LlmProviderKind,
    };

    // 1. Every provider (including Anthropic) has up-to-date presets and valid defaults
    assert!(LlmProviderKind::ALL.contains(&LlmProviderKind::Anthropic));
    for &kind in LlmProviderKind::ALL {
        assert!(!kind.model_presets().is_empty());
        assert!(!kind.default_model().is_empty());
        assert!(!kind.default_base_url().is_empty());
        assert!(!kind.provider_guide_note().is_empty());
    }
    assert_eq!(LlmProviderKind::Gemini.default_model(), "gemini-3.8-flash");
    assert_eq!(LlmProviderKind::OpenAI.default_model(), "gpt-5.6-luna");
    assert_eq!(LlmProviderKind::Anthropic.default_model(), "claude-sonnet-5-6");
    assert_eq!(LlmProviderKind::DeepSeek.default_model(), "deepseek-flash");

    // 2. Connection readiness & vision check
    let mut cfg = LlmConfig::default();
    assert_eq!(cfg.provider, LlmProviderKind::Gemini);
    assert!(!cfg.is_connected());
    cfg.api_key = "AIzaTestKey123".to_string();
    assert!(cfg.is_connected());
    assert!(cfg.supports_vision());
    assert!(models_list_endpoint(&cfg).contains("/models?key=AIzaTestKey123"));

    // Anthropic direct provider
    cfg.provider = LlmProviderKind::Anthropic;
    cfg.base_url = LlmProviderKind::Anthropic.default_base_url().to_string();
    cfg.model = LlmProviderKind::Anthropic.default_model().to_string();
    assert!(cfg.supports_vision());
    assert_eq!(models_list_endpoint(&cfg), "https://api.anthropic.com/v1/models");

    // DeepSeek text-only models must report supports_vision == false
    cfg.provider = LlmProviderKind::DeepSeek;
    cfg.model = "deepseek-flash".to_string();
    assert!(!cfg.supports_vision());

    // Ollama does not require API key; vision depends on model
    cfg.provider = LlmProviderKind::Ollama;
    cfg.api_key.clear();
    cfg.base_url = "http://localhost:11434/v1".to_string();
    cfg.model = "qwen2.5vl:7b".to_string();
    assert!(cfg.is_connected());
    assert!(cfg.supports_vision());
    cfg.model = "qwen3:8b".to_string();
    assert!(!cfg.supports_vision());

    // 3. Ollama /api/tags URL normalization
    assert_eq!(
        ollama_tags_url("http://localhost:11434/v1"),
        "http://localhost:11434/api/tags"
    );
    assert_eq!(
        ollama_tags_url("http://127.0.0.1:11434/"),
        "http://127.0.0.1:11434/api/tags"
    );

    // 4. Shared analysis prompt contains required sections and summary
    let prompt = build_analysis_prompt("英雄: 冰焰吉瑪\nDPS: 123456");
    assert!(prompt.contains("火炬之光：無限"));
    assert!(prompt.contains("核心瓶頸診斷"));
    assert!(prompt.contains("冰焰吉瑪"));

    // 5. Backward compatibility with existing saved JSON
    let legacy_json = r#"{"provider":"OpenAI","api_key":"sk-abc","model":"gpt-4o-mini","base_url":"https://api.openai.com/v1"}"#;
    let parsed: LlmConfig = serde_json::from_str(legacy_json).expect("legacy LlmConfig deserializes");
    assert_eq!(parsed.provider, LlmProviderKind::OpenAI);
    assert!(parsed.is_connected());
}

#[test]
fn test_tlidb_crafted_vorax_and_legendary_corrosion_editor() {
    use tli_assistant::gear_ui::GearEditorState;
    use tli_assistant::models::{
        parse_template_ranges, GearAffixEntry, GearAffixSection, GearKind,
    };
    use tli_assistant::tlidb_crafted::{
        corroded_base_affixes_for_base_type, craft_bases_for_slot, craft_pool_for_base_type,
        vorax_bases_for_slot,
    };
    use tli_assistant::tlidb_gear::TLIDB_LEGENDARY_GEAR;

    // 1. All 10 slots must have crafted base items with real TLIDB icons
    for slot in GearSlot::all() {
        let bases = craft_bases_for_slot(*slot, false);
        assert!(
            !bases.is_empty(),
            "Slot {:?} should have TLIDB crafted bases",
            slot
        );
        assert!(
            bases[0].icon_url.starts_with("https://cdn.tlidb.com/"),
            "Base icon should come from TLIDB CDN"
        );
    }

    // 2. All 8 non-weapon slots must have Vorax Limb bases & craft pools
    for slot in GearSlot::all().iter().filter(|s| !s.is_weapon()) {
        let vbases = vorax_bases_for_slot(*slot);
        assert!(!vbases.is_empty(), "Slot {:?} should have Vorax Limb base", slot);
        let pool = craft_pool_for_base_type(vbases[0].base_type)
            .expect("Vorax Limb should have a TLIDB craft pool");
        assert!(!pool.prefixes.is_empty() && !pool.suffixes.is_empty());
    }

    // 3. Crafted Sword pool has base affixes, corroded base affixes, Tower Sequences, and T0+ corroded prefixes
    let sword_pool = craft_pool_for_base_type("單手劍").expect("單手劍 pool");
    assert!(!sword_pool.base_affixes.is_empty());
    assert!(!sword_pool.corroded_base_affixes.is_empty());
    assert!(sword_pool.prefixes.iter().any(|f| f.has_t0_plus()));
    let sword_seqs = tli_assistant::tlidb_crafted::tower_sequences_for_base_type("單手劍");
    assert!(sword_seqs.iter().any(|s| s.tier == "中階序列"));
    assert!(sword_seqs.iter().any(|s| s.tier == "高階序列"));
    let shield_seqs = tli_assistant::tlidb_crafted::tower_sequences_for_base_type("力量盾牌");
    assert!(!shield_seqs.is_empty());

    // 4. Legendary selection -> editable rolls -> toggle TLIDB corroded affix + corroded base affix
    let thunder_branch = TLIDB_LEGENDARY_GEAR
        .iter()
        .find(|g| g.name == "雷枝")
        .expect("雷枝 legendary");
    assert!(
        !thunder_branch.corroded_affixes.is_empty(),
        "雷枝 should have TLIDB corroded affixes"
    );

    let mut editor = GearEditorState::default();
    editor.load_legendary(GearSlot::WeaponMain, thunder_branch);
    assert_eq!(editor.kind, GearKind::Legendary);
    assert!(!editor.entries.is_empty());

    // First line of 雷枝: normal (1-2)-(90-96) -> corroded (1-3)-(136-144)
    let first = &mut editor.entries[0];
    assert!(first.can_corrode_upgrade());
    let norm_ranges = parse_template_ranges(first.active_template());
    assert_eq!(norm_ranges.len(), 2);
    // Adjust slider to min roll
    first.values = vec![norm_ranges[0].0, norm_ranges[1].0];
    assert!(first.rendered_text().contains("1 - 90"));

    // Toggle to Corroded (已侵蝕詞條提升)
    first.is_corroded = true;
    first.sync_values_to_active_template();
    assert!(
        first.rendered_text().contains("144"),
        "Corroded 雷枝 should upgrade lightning max to 144, got: {}",
        first.rendered_text()
    );

    // Add a Corroded Base Affix (侵蝕基礎詞)
    let corr_bases = corroded_base_affixes_for_base_type("單手劍");
    assert!(!corr_bases.is_empty());
    editor.entries.push(GearAffixEntry::from_template(
        GearAffixSection::CorrodedBase,
        "侵蝕基底",
        "侵蝕基底",
        corr_bases[0],
        corr_bases[0],
        true,
        None,
    ));

    let item = editor.build_equipment_item(GearSlot::WeaponMain);
    assert!(item.corroded);
    assert!(!item.structured_affixes.is_empty());
    assert!(!item.affixes.is_empty());

    // 5. Belt bases must be real belts (NOT blending herbs like 鼠尾草), plus Vorax & 97 Blending affixes
    let belt_bases = craft_bases_for_slot(GearSlot::Belt, false);
    assert_eq!(belt_bases.len(), 12, "Belt should have 12 real TLIDB crafted bases");
    assert!(
        belt_bases.iter().all(|b| !b.name.contains("鼠尾草") && b.req_level >= 1),
        "Belt crafted bases must not contain blending herb materials"
    );
    let belt_vorax = vorax_bases_for_slot(GearSlot::Belt);
    assert_eq!(belt_vorax.len(), 2, "Belt should have 2 Vorax Limb bases");
    let belt_legs = tli_assistant::tlidb_gear::legendaries_for_slot(GearSlot::Belt);
    assert!(belt_legs.len() >= 30, "Belt should have 30+ legendaries");

    let blendings = tli_assistant::tlidb_crafted::TLIDB_BELT_BLENDING;
    assert_eq!(blendings.len(), 97, "TLIDB_BELT_BLENDING should contain all 97 recipes");
    assert!(blendings.iter().any(|b| b.tier == "中型天賦"));
    assert!(blendings.iter().any(|b| b.tier == "核心天賦"));
    assert!(blendings.iter().any(|b| b.tier == "異香天賦"));

    // Attach a Belt Blending affix and verify it compiles into item.affixes
    let mut belt_editor = GearEditorState::default();
    belt_editor.load_craft_base(GearSlot::Belt, belt_bases[0]);
    belt_editor.entries.push(GearAffixEntry::from_template(
        GearAffixSection::BeltBlending,
        blendings[0].tier,
        format!("調香 · {}", blendings[0].recipe),
        blendings[0].text,
        "",
        false,
        None,
    ));
    let belt_item = belt_editor.build_equipment_item(GearSlot::Belt);
    assert!(belt_item.structured_affixes.iter().any(|e| e.section == GearAffixSection::BeltBlending));

    // 6. Legendary <...> random affix pools & corroded alignment (獨行者之靴 & 悼神)
    let lone_walker = TLIDB_LEGENDARY_GEAR
        .iter()
        .find(|g| g.name == "獨行者之靴")
        .expect("獨行者之靴 legendary");
    let lw_entries = tli_assistant::gear_ui::build_legendary_entries(lone_walker);
    assert_eq!(lw_entries.len(), 4);
    assert_eq!(lw_entries[0].lib, "<你擁有隨機 20 級精密增傷光環>");
    // Line 1 (+50% 移動速度) MUST pair with +(55–65)% 移動速度, NOT shifted!
    assert!(lw_entries[1].normal_template.contains("移動速度"));
    assert!(lw_entries[1].corroded_template.contains("移動速度"));
    assert!(lw_entries[2].normal_template.contains("光環效果"));
    assert!(lw_entries[2].corroded_template.contains("光環效果"));
    assert!(lw_entries[3].normal_template.contains("魔力封印補償"));
    assert!(lw_entries[3].corroded_template.contains("魔力封印補償"));

    let lw_pool = tli_assistant::tlidb_legendary_randoms::legendary_random_pool(
        "獨行者之靴",
        "<你擁有隨機 20 級精密增傷光環>",
    )
    .expect("獨行者之靴 random aura pool");
    assert_eq!(lw_pool.options.len(), 4);
    assert!(lw_pool.options.iter().all(|o| o.normal.contains("20 級精密") && o.corroded.contains("(25–30) 級精密")));

    let pantheon = TLIDB_LEGENDARY_GEAR
        .iter()
        .find(|g| g.name == "悼神")
        .expect("悼神 legendary");
    let pan_entries = tli_assistant::gear_ui::build_legendary_entries(pantheon);
    assert!(pan_entries.iter().any(|e| e.lib == "<隨機六神的悼言>"));
    assert!(pan_entries.iter().any(|e| e.lib == "<隨機六神及次級神明的悼言>"));
    let pan_pool1 = tli_assistant::tlidb_legendary_randoms::legendary_random_pool("悼神", "<隨機六神的悼言>")
        .expect("悼神 六神悼言 pool");
    let pan_pool2 = tli_assistant::tlidb_legendary_randoms::legendary_random_pool("悼神", "<隨機六神及次級神明的悼言>")
        .expect("悼神 次級神明悼言 pool");
    assert_eq!(pan_pool1.options.len(), 6);
    assert_eq!(pan_pool2.options.len(), 24);
}

#[test]
fn test_tlidb_memory_fixed_and_random_affixes_real_catalog() {
    use tli_assistant::assets::{MEMORY_FIXED_AFFIXES, MEMORY_RANDOM_AFFIXES};

    // 1. 編年史真實詞庫筆數：固有詞綴 77 筆 + 未選擇 = 78；隨機詞綴 144 筆 + 未選擇 = 145
    assert_eq!(MEMORY_FIXED_AFFIXES.len(), 78);
    assert_eq!(MEMORY_RANDOM_AFFIXES.len(), 145);

    // 2. 固有詞綴階級為 T1..=T3，且包含真實編年史詞條、不含舊佔位假詞
    for o in &MEMORY_FIXED_AFFIXES[1..] {
        assert!((1..=3).contains(&o.tier), "fixed tier out of range: {}", o.label);
        let formatted = o.format_with_scale(o.max_val, 1.0);
        assert!(!formatted.is_empty());
        assert!(!formatted.contains("{v}") && !formatted.contains("{v2}"), "unreplaced placeholder in {}", formatted);
    }
    assert!(MEMORY_FIXED_AFFIXES.iter().any(|o| o.label == "[T1] +2 英雄特性等級"));
    assert!(MEMORY_FIXED_AFFIXES.iter().any(|o| o.label == "[T1] +(38–42)% 暴擊傷害"));
    assert!(MEMORY_FIXED_AFFIXES.iter().any(|o| o.label == "[T1] +(2–4)% 火焰抗性上限"));
    assert!(MEMORY_FIXED_AFFIXES.iter().any(|o| o.label == "[T1] (-60–-40)% 受到詛咒效果"));
    assert!(MEMORY_FIXED_AFFIXES.iter().any(|o| o.label == "[T1] 免疫點燃傷害；-100% 受到點燃效果"));
    assert!(!MEMORY_FIXED_AFFIXES.iter().any(|o| o.label.contains("元素抗性穿透")));

    // 3. 隨機詞綴階級覆蓋 T0..=T3（每階 36 筆），且支援單值、範圍、雙數值與懲罰縮放
    for t in 0..=3u8 {
        let count = MEMORY_RANDOM_AFFIXES[1..].iter().filter(|o| o.tier == t).count();
        assert_eq!(count, 36, "random tier T{} should have 36 entries", t);
    }
    for o in &MEMORY_RANDOM_AFFIXES[1..] {
        let formatted = o.format_with_scale(o.max_val, 0.40);
        assert!(!formatted.is_empty());
        assert!(!formatted.contains("{v}") && !formatted.contains("{v2}"), "unreplaced placeholder in {}", formatted);
    }

    // 4. 驗證雙數值連攜詞綴與 Lv.1 額外槽位懲罰縮放
    let combo = MEMORY_RANDOM_AFFIXES
        .iter()
        .find(|o| o.tier == 0 && o.label.contains("連攜起手技"))
        .expect("T0 combo random affix");
    assert_eq!(
        combo.format_with_scale(12.0, 1.0),
        "連攜起手技額外 +12% 攻擊和施法速度；連攜終結技 +40% 爆擊傷害"
    );
    assert_eq!(
        combo.format_with_scale(10.0, 1.0),
        "連攜起手技額外 +10% 攻擊和施法速度；連攜終結技 +31% 爆擊傷害"
    );
    assert_eq!(
        combo.format_with_scale(10.0, 0.5),
        "連攜起手技額外 +5% 攻擊和施法速度；連攜終結技 +16% 爆擊傷害"
    );
}

#[test]
fn test_blank_initial_build_is_completely_empty_and_safe() {
    let mut blank = BuildContext::blank();
    assert!(blank.hero.hero_name.is_empty());
    assert!(blank.hero.trait_name.is_empty());
    assert!(blank.hero.icon_url.is_empty());
    assert!(blank.main_skill.name.is_empty());
    assert!(blank.active_skills.iter().all(|s| s.name.is_empty()));
    assert!(blank.passive_skills.iter().all(|s| s.name.is_empty()));
    assert!(blank.equipped.is_empty());
    assert!(blank.slates.is_empty());
    assert!(blank.conditions.iter().all(|c| !c.enabled));

    let res = calculate_build_dps(&blank, false);
    assert!(res.estimated_dps.is_finite());
    assert_eq!(res.estimated_dps, 0.0);

    // 清空主動技能槽 0 後同步主技能應歸零
    let mut non_empty = BuildContext::default();
    non_empty.active_skills[0] = tli_assistant::models::SkillLinkSlot::empty(false);
    non_empty.sync_main_skill_from_active_slot0();
    assert!(non_empty.main_skill.name.is_empty());
    assert_eq!(non_empty.main_skill.base_flat_min, 0.0);
    assert_eq!(non_empty.main_skill.base_flat_max, 0.0);

    // 基準與沙盒皆為空白時 diff 不應出現 NaN
    let diff = compare_builds(&blank, &blank, false);
    assert!(diff.sandbox_dps.is_finite());
    assert!(diff.delta_pct.is_finite());
    blank.sync_main_skill_from_active_slot0();
    assert!(blank.main_skill.name.is_empty());
}

#[test]
fn test_skill_filter_tags_all_non_empty_and_multi_select() {
    use tli_assistant::assets::{
        skill_tags_match_all, PASSIVE_SKILL_FILTER_TAGS, SKILL_FILTER_TAGS,
    };
    use tli_assistant::tlidb_skills::{FULL_ACTIVE_SKILLS, FULL_PASSIVE_SKILLS};

    // 1. 主動技能每個快篩標籤在編年史資料中皆至少命中 1 個技能
    for &tag in SKILL_FILTER_TAGS.iter().filter(|&&t| t != "全部") {
        let filters = vec![tag.to_string()];
        let count = FULL_ACTIVE_SKILLS
            .iter()
            .filter(|s| skill_tags_match_all(s.tags, &filters))
            .count();
        assert!(
            count > 0,
            "主動技能快篩標籤「{}」在 FULL_ACTIVE_SKILLS 中無任何命中技能",
            tag
        );
    }

    // 2. 被動技能每個快篩標籤在編年史資料中皆至少命中 1 個技能
    for &tag in PASSIVE_SKILL_FILTER_TAGS.iter().filter(|&&t| t != "全部") {
        let filters = vec![tag.to_string()];
        let count = FULL_PASSIVE_SKILLS
            .iter()
            .filter(|p| skill_tags_match_all(p.tags, &filters))
            .count();
        assert!(
            count > 0,
            "被動技能快篩標籤「{}」在 FULL_PASSIVE_SKILLS 中無任何命中技能",
            tag
        );
    }

    // 3. 驗證靈藥、法術+範圍、火焰+投射物等多標籤交集篩選
    let elixir_filters = vec!["靈藥".to_string()];
    let elixirs: Vec<_> = FULL_ACTIVE_SKILLS
        .iter()
        .filter(|s| skill_tags_match_all(s.tags, &elixir_filters))
        .collect();
    assert!(elixirs.len() >= 10, "應命中多個靈藥技能");
    assert!(elixirs.iter().all(|s| s.tags.contains("靈藥")));

    let spell_area_filters = vec!["法術".to_string(), "範圍".to_string()];
    let spell_areas: Vec<_> = FULL_ACTIVE_SKILLS
        .iter()
        .filter(|s| skill_tags_match_all(s.tags, &spell_area_filters))
        .collect();
    assert!(!spell_areas.is_empty());
    assert!(spell_areas
        .iter()
        .all(|s| s.tags.contains("法術") && s.tags.contains("範圍")));

    let fire_proj_filters = vec!["火焰".to_string(), "投射物".to_string()];
    let fire_projs: Vec<_> = FULL_ACTIVE_SKILLS
        .iter()
        .filter(|s| skill_tags_match_all(s.tags, &fire_proj_filters))
        .collect();
    assert!(!fire_projs.is_empty());
    assert!(fire_projs
        .iter()
        .all(|s| s.tags.contains("火焰") && s.tags.contains("投射物")));
}

#[test]
fn test_spell_crit_rating_formula_and_affix_parsing() {
    use tli_assistant::tlidb_skills::FULL_ACTIVE_SKILLS;

    // 1. 所有法術主動技能的初始基礎暴擊值皆為 500（5.0%）
    for s in FULL_ACTIVE_SKILLS.iter().filter(|s| s.is_spell) {
        assert!(
            (s.base_crit_pct - 5.0).abs() < 1e-9,
            "法術技能 {} 的初始基礎暴擊值應為 500 (5.0%)，實際為 {}",
            s.name,
            s.base_crit_pct
        );
    }

    // 2. 驗證公式：初始 500 + 100 基礎暴擊值 + 200% 暴擊值
    //    最終暴擊值 = (500 + 100) * (1 + 2.0) = 1800
    //    最終暴擊率 = (500 + 100) / 100 * (1 + 2.0) = 6 * 3 = 18%
    let mut ctx = BuildContext::blank();
    ctx.main_skill.is_spell = true;
    ctx.main_skill.base_crit_chance_pct = 5.0; // 初始 500
    ctx.main_skill.base_flat_min = 100.0;
    ctx.main_skill.base_flat_max = 100.0;

    ctx.equipped.insert(
        GearSlot::RingLeft,
        EquipmentItem {
            id: "r_crit".into(),
            name: "暴擊測試戒指".into(),
            slot: GearSlot::RingLeft,
            icon_url: String::new(),
            kind: GearKind::Crafted,
            is_two_handed: false,
            base_type: "戒指".into(),
            corroded: false,
            req_level: 86,
            base_stats: String::new(),
            structured_affixes: Vec::new(),
            affixes: vec![
                parse_affix_line("+100 暴擊值", 0.99, 0.7),
                parse_affix_line("+200% 暴擊值", 0.99, 0.7),
            ],
        },
    );

    let res = calculate_build_dps(&ctx, false);
    assert!(
        (res.sheet.effective_crit_rating - 1800.0).abs() < 1e-6,
        "最終暴擊值應為 1800，實際為 {}",
        res.sheet.effective_crit_rating
    );
    assert!(
        (res.buckets.effective_crit_chance_pct - 18.0).abs() < 1e-6,
        "最終暴擊率應為 18.0%，實際為 {}",
        res.buckets.effective_crit_chance_pct
    );

    // 3. 加入額外 +50% 暴擊值（More）：(500 + 100) / 100 * (1 + 2.0) * (1 + 0.5) = 27%（最終暴擊值 2700）
    ctx.equipped
        .get_mut(&GearSlot::RingLeft)
        .unwrap()
        .affixes
        .push(parse_affix_line("額外 +50% 暴擊值", 0.99, 0.7));
    let res_more = calculate_build_dps(&ctx, false);
    assert!(
        (res_more.sheet.effective_crit_rating - 2700.0).abs() < 1e-6,
        "加額外 50% 後最終暴擊值應為 2700，實際為 {}",
        res_more.sheet.effective_crit_rating
    );
    assert!(
        (res_more.buckets.effective_crit_chance_pct - 27.0).abs() < 1e-6,
        "加額外 50% 後最終暴擊率應為 27.0%，實際為 {}",
        res_more.buckets.effective_crit_chance_pct
    );

    // 4. 詞條解析涵蓋各種常見寫法與作用域隔離
    let flat_basic = parse_affix_line("+100 基礎暴擊值", 0.99, 0.7);
    assert_eq!(flat_basic.bucket, DamageBucket::FlatCritRating);
    assert_eq!(flat_basic.values, vec![100.0]);

    let flat_suffix = parse_affix_line("法術暴擊值 +120", 0.99, 0.7);
    assert_eq!(flat_suffix.bucket, DamageBucket::FlatCritRating);
    assert_eq!(flat_suffix.stat_id.as_deref(), Some("flat_crit_rating_spell"));
    assert_eq!(flat_suffix.values, vec![120.0]);

    let inc_both = parse_affix_line("+200% 攻擊與法術暴擊值", 0.99, 0.7);
    assert_eq!(inc_both.bucket, DamageBucket::CritRating);
    assert_eq!(inc_both.stat_id.as_deref(), Some("crit_rating"));
    assert_eq!(inc_both.values, vec![200.0]);

    let inc_suffix = parse_affix_line("法術暴擊值 +150%", 0.99, 0.7);
    assert_eq!(inc_suffix.bucket, DamageBucket::CritRating);
    assert_eq!(inc_suffix.stat_id.as_deref(), Some("crit_rating_spell"));
    assert_eq!(inc_suffix.values, vec![150.0]);

    let minion_crit = parse_affix_line("+15% 召喚物暴擊值", 0.99, 0.7);
    assert_ne!(
        minion_crit.bucket,
        DamageBucket::CritRating,
        "召喚物暴擊值不可誤計入角色本體暴擊率"
    );

    // 5. 攻擊技能看主手武器暴擊值（底材 600 + 本地 +30% 該裝備攻擊暴擊值 = 780），
    //    再加全域 +100 攻擊暴擊值（基礎合計 880）與 +200% 暴擊值 → 880 / 100 * 3 = 26.4%（最終暴擊值 2640）
    let mut atk_ctx = BuildContext::blank();
    atk_ctx.main_skill.is_spell = false;
    atk_ctx.main_skill.base_crit_chance_pct = 5.0;
    atk_ctx.main_skill.base_flat_min = 100.0;
    atk_ctx.main_skill.base_flat_max = 100.0;

    let test_weapon = EquipmentItem {
        id: "w_crit".into(),
        name: "測試長劍".into(),
        slot: GearSlot::WeaponMain,
        icon_url: String::new(),
        kind: GearKind::Crafted,
        is_two_handed: false,
        base_type: "單手劍".into(),
        corroded: false,
        req_level: 86,
        base_stats: "120 - 160 物理傷害\n600 暴擊值\n1.5 攻擊速度".into(),
        structured_affixes: Vec::new(),
        affixes: vec![parse_affix_line("+30% 該裝備攻擊暴擊值", 0.99, 0.7)],
    };
    atk_ctx.equipped.insert(GearSlot::WeaponMain, test_weapon.clone());
    atk_ctx.equipped.insert(
        GearSlot::RingLeft,
        EquipmentItem {
            id: "r_atk_crit".into(),
            name: "攻擊暴擊戒指".into(),
            slot: GearSlot::RingLeft,
            icon_url: String::new(),
            kind: GearKind::Crafted,
            is_two_handed: false,
            base_type: "戒指".into(),
            corroded: false,
            req_level: 86,
            base_stats: String::new(),
            structured_affixes: Vec::new(),
            affixes: vec![
                parse_affix_line("+100 攻擊暴擊值", 0.99, 0.7),
                parse_affix_line("+200% 暴擊值", 0.99, 0.7),
            ],
        },
    );

    let atk_res = calculate_build_dps(&atk_ctx, false);
    assert!(
        (atk_res.sheet.effective_crit_rating - 2640.0).abs() < 1e-6,
        "攻擊技能依主手武器計算最終暴擊值應為 2640，實際為 {}",
        atk_res.sheet.effective_crit_rating
    );
    assert!(
        (atk_res.buckets.effective_crit_chance_pct - 26.4).abs() < 1e-6,
        "攻擊技能依主手武器計算最終暴擊率應為 26.4%，實際為 {}",
        atk_res.buckets.effective_crit_chance_pct
    );

    // 6. 同一把武器裝在法術技能上時，法術仍從初始 500 暴擊值起算，不吃武器底材與本地暴擊詞條
    let mut spell_with_weapon = BuildContext::blank();
    spell_with_weapon.main_skill.is_spell = true;
    spell_with_weapon.main_skill.base_crit_chance_pct = 5.0;
    spell_with_weapon.main_skill.base_flat_min = 100.0;
    spell_with_weapon.main_skill.base_flat_max = 100.0;
    spell_with_weapon
        .equipped
        .insert(GearSlot::WeaponMain, test_weapon);
    let spell_res = calculate_build_dps(&spell_with_weapon, false);
    assert!(
        (spell_res.sheet.effective_crit_rating - 500.0).abs() < 1e-6,
        "法術技能不應受武器底材與本地暴擊詞條影響，應為 500，實際為 {}",
        spell_res.sheet.effective_crit_rating
    );
    assert!(
        (spell_res.buckets.effective_crit_chance_pct - 5.0).abs() < 1e-6,
        "法術技能無額外加成時最終暴擊率應為 5.0%，實際為 {}",
        spell_res.buckets.effective_crit_chance_pct
    );

    // 7. 特例【盛氣凌人】：法術技能啟用盛氣凌人時，附加主手武器暴擊值(780) 的 75% (= 585) 至法術基礎暴擊值
    //    基礎暴擊值合計 = 500 + 585 = 1085；再加 +200% 暴擊值 → 1085 / 100 * 3 = 32.55%（最終暴擊值 3255）
    spell_with_weapon.custom_mods_text =
        "【盛氣凌人】附加主手武器暴擊值的 75% 至法術技能基礎暴擊值\n+200% 暴擊值".into();
    let tp_res = calculate_build_dps(&spell_with_weapon, false);
    assert!(
        (tp_res.sheet.effective_crit_rating - 3255.0).abs() < 1e-6,
        "盛氣凌人應將主手武器暴擊值 75% (585) 附加至法術基礎暴擊值，最終暴擊值應為 3255，實際為 {}",
        tp_res.sheet.effective_crit_rating
    );
    assert!(
        (tp_res.buckets.effective_crit_chance_pct - 32.55).abs() < 1e-6,
        "盛氣凌人最終暴擊率應為 32.55%，實際為 {}",
        tp_res.buckets.effective_crit_chance_pct
    );

    // 8. 舊存檔殘留 base_crit_chance_pct = 7.0 時，法術初始暴擊值仍必須強制校正為 500 (5.0%)
    let mut legacy_spell = BuildContext::blank();
    legacy_spell.active_skills[0].name = "裂變火球".into();
    legacy_spell.main_skill.name = "裂變火球".into();
    legacy_spell.main_skill.is_spell = true;
    legacy_spell.main_skill.base_crit_chance_pct = 7.0;
    let legacy_res = calculate_build_dps(&legacy_spell, false);
    assert!(
        (legacy_res.sheet.effective_crit_rating - 500.0).abs() < 1e-6,
        "即使舊存檔殘留 7.0%，法術初始暴擊值仍須為 500，實際為 {}",
        legacy_res.sheet.effective_crit_rating
    );
    legacy_spell.sync_main_skill_from_active_slot0();
    assert!((legacy_spell.main_skill.base_crit_chance_pct - 5.0).abs() < 1e-6);
}

#[test]
fn test_equipment_affix_comprehensive_fixes() {
    use tli_assistant::calculator::discover_conditional_debuffs;
    use tli_assistant::models::ConditionBuff;
    use tli_assistant::ocr::parse_affix_block;

    // 1. Compound affix splitting
    let comp_attr = parse_affix_block("+20 力量與智慧", 0.95, 0.85);
    assert_eq!(comp_attr.len(), 2);
    assert_eq!(comp_attr[0].bucket, DamageBucket::AttributeFlat);
    assert_eq!(comp_attr[1].bucket, DamageBucket::AttributeFlat);

    let comp_pool = parse_affix_block("+25% 最大生命、最大魔力和最大護盾", 0.95, 0.85);
    assert_eq!(comp_pool.len(), 3);
    assert_eq!(comp_pool[0].bucket, DamageBucket::LifeInc);
    assert_eq!(comp_pool[1].bucket, DamageBucket::ManaInc);
    assert_eq!(comp_pool[2].bucket, DamageBucket::EnergyShieldInc);

    let comp_def = parse_affix_block("+2080 點護甲和閃避值", 0.95, 0.85);
    assert_eq!(comp_def.len(), 2);
    assert_eq!(comp_def[0].bucket, DamageBucket::ArmorFlat);
    assert_eq!(comp_def[1].bucket, DamageBucket::EvasionFlat);

    let comp_max_res = parse_affix_block("+2% 元素和腐蝕抗性上限", 0.95, 0.85);
    assert_eq!(comp_max_res.len(), 2);
    assert_eq!(comp_max_res[0].stat_id.as_deref(), Some("max_resistance_elem"));
    assert_eq!(comp_max_res[1].stat_id.as_deref(), Some("max_resistance_erosion"));

    // 2. Incoming damage conversion must NOT be treated as outgoing attack conversion
    let in_conv = parse_affix_line("受到的 50% 物理傷害轉化為火焰傷害", 0.95, 0.85);
    assert_eq!(in_conv.bucket, DamageBucket::IncomingDamageConversion);

    // 3. Mixed "傷害和召喚物傷害" must apply to non-minion builds
    let mixed = parse_affix_line("額外 +20% 傷害和召喚物傷害", 0.95, 0.85);
    assert_eq!(mixed.bucket, DamageBucket::MoreDamage);
    assert!(!mixed.stat_id.as_deref().unwrap_or("").contains("minion"));

    // 4. Conditional affix gating + auto-discovery in Conditions panel
    let mut ctx = BuildContext::default();
    ctx.main_skill.verification_status = VerificationStatus::Verified;
    let base_dps = calculate_build_dps(&ctx, false).estimated_dps;

    let cond_line = "滿血時，額外 +30% 傷害";
    ctx.equipped.insert(
        GearSlot::Helm,
        EquipmentItem {
            id: "h_cond".into(),
            name: "條件頭盔".into(),
            slot: GearSlot::Helm,
            icon_url: String::new(),
            kind: GearKind::Legendary,
            is_two_handed: false,
            base_type: "頭部".into(),
            corroded: false,
            req_level: 86,
            base_stats: String::new(),
            structured_affixes: Vec::new(),
            affixes: vec![parse_affix_line(cond_line, 0.95, 0.85)],
        },
    );
    // Before toggling ON in Conditions panel, DPS must NOT change
    let before_toggle = calculate_build_dps(&ctx, false).estimated_dps;
    assert!((before_toggle - base_dps).abs() < 0.01);

    // discover_conditional_debuffs must auto-surface it
    let discovered = discover_conditional_debuffs(&ctx);
    assert!(discovered.iter().any(|(_, raw)| raw == cond_line));

    // After toggling ON in Conditions panel, DPS increases by 1.30x
    ctx.conditions.push(ConditionBuff {
        id: "test_cond".into(),
        name: "滿血測試".into(),
        description: String::new(),
        enabled: true,
        raw_text: cond_line.to_string(),
    });
    let after_toggle = calculate_build_dps(&ctx, false).estimated_dps;
    assert!(((after_toggle / base_dps) - 1.30).abs() < 0.01);

    // 5. Dynamic scaling ("每 10 點力量，額外 +8% 火焰傷害") + new buckets
    let mut scale_ctx = BuildContext::default();
    scale_ctx.main_skill.verification_status = VerificationStatus::Verified;
    scale_ctx.defense.strength = 50.0; // 5 stacks -> +40% More fire
    scale_ctx.defense.armor = 30000.0;
    scale_ctx.equipped.insert(
        GearSlot::Chest,
        EquipmentItem {
            id: "c_scale".into(),
            name: "縮放測試胸甲".into(),
            slot: GearSlot::Chest,
            icon_url: String::new(),
            kind: GearKind::Legendary,
            is_two_handed: false,
            base_type: "胸甲".into(),
            corroded: false,
            req_level: 86,
            base_stats: String::new(),
            structured_affixes: Vec::new(),
            affixes: vec![
                parse_affix_line("每 10 點力量，額外 +8% 火焰傷害", 0.95, 0.85),
                parse_affix_line("+20% 格擋比例", 0.95, 0.85),
                parse_affix_line("+35% 避免元素異常狀態", 0.95, 0.85),
                parse_affix_line("對非物理傷害，+15% 護甲有效率", 0.95, 0.85),
                parse_affix_line("+2 火焰技能等級", 0.95, 0.85),
                parse_affix_line("暴擊幸運", 0.95, 0.85),
            ],
        },
    );
    let sr = calculate_build_dps(&scale_ctx, false);
    assert!((sr.sheet.block_ratio_pct - 70.0).abs() < 0.01);
    assert!(sr.sheet.ailment_avoid_pct >= 35.0);
    assert!((sr.sheet.non_phys_armor_eff_pct - 15.0).abs() < 0.01);
    assert_eq!(sr.sheet.skill_level_bonus, 2);
    assert!(sr.sheet.lucky_crit);
}

#[test]
fn test_sealed_mana_life_and_comp_stat_sources() {
    use tli_assistant::models::{SkillLinkSlot, SupportCategory, SupportGem};

    let mut ctx = BuildContext::blank();
    ctx.main_skill.name = "寒冰環".to_string();
    ctx.main_skill.is_spell = true;
    ctx.defense.intelligence = 200.0;
    ctx.custom_mods_text = "+30% 魔力封印補償\n+20% 光環效果".to_string();

    let mut mana_aura = SkillLinkSlot::empty(true);
    mana_aura.name = "元素抵抗".to_string();
    mana_aura.enabled = true;
    mana_aura.supports[0] = Some(SupportGem {
        name: "節流".to_string(),
        icon_url: String::new(),
        more_pct: 0.0,
        level: 20,
        category: SupportCategory::PassiveOnly,
        desc: "+10% 魔力封印補償".to_string(),
    });

    let mut life_aura = SkillLinkSlot::empty(true);
    life_aura.name = "能量壁壘".to_string();
    life_aura.enabled = true;
    life_aura.supports[0] = Some(SupportGem {
        name: "封印轉化".to_string(),
        icon_url: String::new(),
        more_pct: 0.0,
        level: 20,
        category: SupportCategory::PassiveOnly,
        desc: "該技能的魔力封印替代為生命封印".to_string(),
    });
    life_aura.supports[1] = Some(SupportGem {
        name: "精密 節流".to_string(),
        icon_url: String::new(),
        more_pct: 0.0,
        level: 20,
        category: SupportCategory::PassiveOnly,
        desc: "被輔助技能 +25% 魔力封印補償".to_string(),
    });

    ctx.passive_skills = vec![mana_aura, life_aura];

    let res = calculate_build_dps(&ctx, false);
    assert!((res.sheet.sealed_mana_comp_pct - 30.0).abs() < 1e-6);
    assert!((res.sheet.aura_effect_pct - 20.0).abs() < 1e-6);
    assert!(res.sheet.sealed_mana_pct > 0.0);
    assert!(res.sheet.sealed_life_pct > 0.0);

    let comp_srcs = res.stat_sources.get("魔力封印補償").expect("魔力封印補償應有來源");
    assert!(!comp_srcs.is_empty());
    assert!(comp_srcs.iter().any(|s| s.value_text.contains("+30.0%")));

    let aura_srcs = res.stat_sources.get("光環效果").expect("光環效果應有來源");
    assert!(!aura_srcs.is_empty());
    assert!(aura_srcs.iter().any(|s| s.value_text.contains("+20.0%")));

    let mana_seal_srcs = res.stat_sources.get("已封印魔力").expect("已封印魔力應有來源");
    assert_eq!(mana_seal_srcs.len(), 1);
    assert_eq!(mana_seal_srcs[0].source, "被動:元素抵抗");
    assert!(mana_seal_srcs[0].detail.contains("全域 +30.0%"));
    assert!(mana_seal_srcs[0].detail.contains("局部 +10.0%"));

    let life_seal_srcs = res.stat_sources.get("已封印生命").expect("已封印生命應有來源");
    assert_eq!(life_seal_srcs.len(), 1);
    assert_eq!(life_seal_srcs[0].source, "被動:能量壁壘");
    assert!(life_seal_srcs[0].detail.contains("封印轉化"));

    let energy_srcs = res.stat_sources.get("能量").expect("能量應有來源");
    assert_eq!(energy_srcs.len(), 2);
}

#[test]
fn test_cr_fixes_scaling_dirge_swiftness_elixir_ocr() {
    use tli_assistant::assets::memory_enhance_meta;
    use tli_assistant::models::{HerbSelection, HeroMemorySlot, SkillLinkSlot};
    use tli_assistant::ocr::expand_affix_lines;

    // 1. memory_enhance_meta(0) 應回傳 0 加成，Lv.1..=19 才回傳 +1
    assert_eq!(memory_enhance_meta(0), ("普通", 0, 0.0));
    assert_eq!(memory_enhance_meta(1), ("普通", 1, 0.2727));

    // 2. expand_affix_lines 保留條件前綴與黏連「額外」字樣
    let tri = expand_affix_lines("擁有迅捷時， +18% 攻擊速度、施法速度和移動速度");
    assert_eq!(
        tri,
        vec![
            "擁有迅捷時， +18% 攻擊與施法速度".to_string(),
            "擁有迅捷時， +18% 移動速度".to_string(),
        ]
    );
    let glued = expand_affix_lines("+6% 攻擊與施法速度額外 +10% 召喚物傷害");
    assert_eq!(
        glued,
        vec![
            "+6% 攻擊與施法速度".to_string(),
            "額外 +10% 召喚物傷害".to_string(),
        ]
    );

    // 3. 動態點傷縮放（每 10 點力量，附加 3 - 5 點火焰傷害）應進入 added_fire，不可誤算入 Inc%
    let mut flat_ctx = BuildContext::blank();
    flat_ctx.main_skill.name = "裂變火球".to_string();
    flat_ctx.main_skill.is_spell = true;
    flat_ctx.defense.strength = 100.0; // 10 層 -> +30 - 50 火焰點傷
    flat_ctx.custom_mods_text =
        "每 10 點力量，附加 3 - 5 點火焰傷害\n每擁有 50 點力量，額外 +10% 火焰傷害".to_string();
    let flat_res = calculate_build_dps(&flat_ctx, false);
    assert!(
        (flat_res.sheet.added_fire.0 - 30.0).abs() < 1e-6
            && (flat_res.sheet.added_fire.1 - 50.0).abs() < 1e-6,
        "動態附加點傷應為 (30, 50)，實際為 {:?}",
        flat_res.sheet.added_fire
    );
    assert!(
        flat_res.buckets.total_inc_pct.abs() < 1e-6,
        "動態附加點傷不可誤算入 Inc%，實際 total_inc_pct = {}",
        flat_res.buckets.total_inc_pct
    );
    assert!(
        (flat_res.buckets.more_factor - 1.20).abs() < 1e-3,
        "每擁有 50 點力量額外 +10%（2 層 = +20%），實際 more_factor = {}",
        flat_res.buckets.more_factor
    );

    // 4. 征戰之神的悼言支援「暴擊時」侵蝕詞綴 + 迅捷寫入正確 stat_sources 鍵名
    let mut dirge_ctx = BuildContext::blank();
    dirge_ctx.main_skill.name = "裂變火球".to_string();
    dirge_ctx.main_skill.is_spell = true;
    dirge_ctx.custom_mods_text = "征戰之神的悼言\n暴擊時，額外 +20% 傷害\n擁有迅捷".to_string();
    let dirge_res = calculate_build_dps(&dirge_ctx, false);
    assert!((dirge_res.buckets.effective_crit_chance_pct - 100.0).abs() < 1e-6);
    assert!(
        (dirge_res.buckets.more_factor - 1.20).abs() < 1e-3,
        "征戰之神的悼言「暴擊時」應套用 ×1.20 More，實際為 {}",
        dirge_res.buckets.more_factor
    );
    assert!(dirge_res.sheet.move_speed_inc_pct >= 10.0);
    assert!(dirge_res.stat_sources.contains_key("移動速度加成"));
    assert!(dirge_res.stat_sources.contains_key("移動速度 (增加)"));

    // 5. 人造月亮僅作用於甘草前調藥香瓶，不影響全域主動靈藥（如疾速滴露）
    let mut moon_ctx = BuildContext::blank();
    moon_ctx.main_skill.name = "裂變火球".to_string();
    moon_ctx.main_skill.is_spell = true;
    moon_ctx.hero.hero_name = "藥香師 賽琪".to_string();
    moon_ctx.hero.trait_name = "甘草前調".to_string();
    // 啟用 Lv.45 槽位的人造月亮復甦（索引 1: moon_origin），並於 Lv.1 額外追憶裝上 Lv.50 (+3) + 詞綴 +1 達成 Lv.5
    moon_ctx.hero.memories[0].name = "本源追憶".to_string();
    moon_ctx.hero.memories[0].enabled = true;
    moon_ctx.hero.memories[0].revival_idx = 1;
    moon_ctx.hero.lv1_extra_memory = Some(HeroMemorySlot {
        level: 45,
        slot_label: "本源的追憶 (Lv.1 額外)".to_string(),
        name: "測試本源".to_string(),
        enabled: true,
        raw_text: "+1 英雄特性等級".to_string(),
        enhance_level: 50,
        profit_loss_active: false,
        base_stat_idx: 0,
        revival_idx: 0,
        fixed_affixes: [(0, 0.0); 2],
        random_affixes: [(0, 0.0); 2],
    });
    moon_ctx.hero.herb_choices[0] = Some(HerbSelection {
        herb_id: "sharp_leaf".to_string(),
        level: 5,
    });
    let mut haste_elixir = SkillLinkSlot::empty(false);
    haste_elixir.name = "疾速滴露".to_string();
    haste_elixir.enabled = true;
    moon_ctx.active_skills.push(haste_elixir);
    let moon_res = calculate_build_dps(&moon_ctx, false);
    assert_eq!(moon_res.sheet.trait_levels[0], 5);
    assert!(moon_res.sheet.elixir_bottle_moon_active);
    assert!(
        (moon_res.sheet.elixir_effect_mult - 1.0).abs() < 1e-6,
        "全域靈藥倍率不應混入人造月亮 1.12，實際為 {}",
        moon_res.sheet.elixir_effect_mult
    );
    assert!(
        (moon_res.sheet.move_speed_inc_pct - 32.0).abs() < 1e-6,
        "疾速滴露應維持基礎 +32% 移速（不受人造月亮影響），實際為 {}",
        moon_res.sheet.move_speed_inc_pct
    );
}

#[test]
fn test_three_saints_decimal_skill_level_from_inverse_image() {
    // 逆像倍率 -40% 會把 "+1 火焰技能等級" 縮放成 "+0.6 火焰技能等級"
    // 過去 skill_level 正則僅匹配整數 ([+-]?\d+)，會誤抓小數點後的 6 變成 +6 等
    let parsed_fire = parse_affix_line("+0.6 火焰技能等級", 0.95, 0.85);
    assert_eq!(parsed_fire.stat_id.as_deref(), Some("skill_lv_fire"));
    assert_eq!(parsed_fire.values.len(), 1);
    assert!(
        (parsed_fire.values[0] - 0.6).abs() < 1e-6,
        "應解析為 0.6 而非 6.0，實際為 {:?}",
        parsed_fire.values
    );

    let parsed_proj = parse_affix_line("+0.6 投射物數量", 0.95, 0.85);
    assert!(
        (parsed_proj.values[0] - 0.6).abs() < 1e-6,
        "投射物數量應解析為 0.6，實際為 {:?}",
        parsed_proj.values
    );

    let parsed_burst = parse_affix_line("+0.6 法術迸發上限", 0.95, 0.85);
    assert!(
        (parsed_burst.values[0] - 0.6).abs() < 1e-6,
        "法術迸發上限應解析為 0.6，實際為 {:?}",
        parsed_burst.values
    );

    // 驗證三聖等級總和：抗性 90% / 21% = 4 + 天賦面板 1 + 逆像(+0.6→四捨五入 1) = 6
    let mut ctx = BuildContext::default();
    ctx.main_skill.name = "裂變火球".to_string();
    ctx.main_skill.is_spell = true;
    ctx.main_skill.base_flat_min = 100.0;
    ctx.main_skill.base_flat_max = 100.0;
    ctx.custom_mods_text = [
        "+30% 元素抗性上限",
        "+90% 元素抗性",
        "每擁有 21% 有效元素抗性， +1 對應元素的技能等級",
        "三聖神諭",
        "+1 火焰技能等級",
        "+1 冰冷技能等級",
        "+1 閃電技能等級",
        "+0.6 火焰技能等級",
        "+0.6 冰冷技能等級",
        "+0.6 閃電技能等級",
    ]
    .join("\n");

    let res = calculate_build_dps(&ctx, false);
    let three_saints_more: Vec<_> = res
        .sources
        .more
        .iter()
        .filter(|s| s.source == "三聖:三聖神諭")
        .collect();
    assert_eq!(three_saints_more.len(), 3, "應有三元素各自的三聖神諭乘區");
    for item in &three_saints_more {
        assert!(
            item.detail.contains("技能等級 6 級（生效 6 級"),
            "預期應為 6 級（生效 6 級），實際為: {}",
            item.detail
        );
    }
}

#[test]
fn test_gear_slot_order_and_law_of_greed_and_spell_burst() {
    use tli_assistant::tlidb_gear::TLIDB_LEGENDARY_GEAR;
    use tli_assistant::tlidb_legendary_randoms::legendary_random_pool;

    // 1. 裝備 2×5 排版順序：頭 衣 / 項鍊 手 / 腰帶 鞋子 / 戒指 戒指 / 主手 副手
    assert_eq!(
        GearSlot::all(),
        [
            GearSlot::Helm,
            GearSlot::Chest,
            GearSlot::Necklace,
            GearSlot::Gloves,
            GearSlot::Belt,
            GearSlot::Boots,
            GearSlot::RingLeft,
            GearSlot::RingRight,
            GearSlot::WeaponMain,
            GearSlot::WeaponOff,
        ]
    );

    // 2. 不軌律第三條詞綴為 <> 可選隨機詞綴池（3 條常規 + 侵蝕版本）
    let law = TLIDB_LEGENDARY_GEAR
        .iter()
        .find(|g| g.name == "不軌律")
        .expect("應包含傳奇項鍊 不軌律");
    assert!(law.raw_affixes.contains("<隨機一條法術迸發上限詞綴>"));
    let entries = tli_assistant::gear_ui::build_legendary_entries(law);
    assert_eq!(entries.len(), 4);
    assert_eq!(entries[2].lib, "<隨機一條法術迸發上限詞綴>");
    let pool = legendary_random_pool("不軌律", "<隨機一條法術迸發上限詞綴>")
        .expect("不軌律應有法術迸發上限隨機詞綴池");
    assert_eq!(pool.options.len(), 3);
    assert!(pool.options.iter().all(|o| o.normal.contains("每有 1 層法術迸發上限") && o.corroded.contains("每有 1 層法術迸發上限")));

    // 3. 法術迸發上限、充能速度、慾求無厭、穩紮穩打、不軌律縮放與封印魔力完整驗證
    let mut ctx = BuildContext::blank();
    ctx.main_skill.name = "裂變火球".to_string();
    ctx.main_skill.is_spell = true;
    ctx.main_skill.base_flat_min = 100.0;
    ctx.main_skill.base_flat_max = 100.0;
    ctx.hero.hero_name = "逃脫者 賓".to_string();
    ctx.hero.trait_name = "創想鬼才".to_string(); // Lv.1 提供 法術迸發上限 +1

    ctx.custom_mods_text = [
        "法術迸發上限 +2",
        "+20% 法術迸發充能速度",
        "+40% 攻擊速度",       // 純攻速：慾求無厭 150% -> +60% 充能 Inc
        "+30% 施法速度",       // 純施速：穩紮穩打 100% -> +30% 充能 Inc
        "+20% 攻擊與施法速度", // 混合：攻速 +20% (×1.5=+30%) + 施速 +20% (×1.0=+20%) = +50% 充能 Inc
        "額外 +20% 施法速度",  // 穩紮穩打 100% -> 額外 +20% 充能 More
        "對施法速度的加成與額外加成的 100% 同樣作用於法術迸發充能速度；額外 -33% 法術迸發充能速度；法術迸發釋放的技能額外 +40% 擊中傷害",
        "每有 1 層法術迸發上限， +80% 傷害，最多 +320%",
        "封印 10% 最大魔力，獲得慾求無厭",
    ]
    .join("\n");

    let res = calculate_build_dps(&ctx, false);
    // 法術迸發上限 = 1 (賓創想鬼才) + 2 = 3
    assert_eq!(res.sheet.spell_burst_max, 3, "法術迸發上限應為 3");
    assert!(res.sheet.has_play_safe);
    assert!(res.sheet.has_insatiable_greed);
    assert!((res.sheet.sealed_mana_pct - 10.0).abs() < 1e-4, "不軌律應封印 10% 最大魔力");

    // 充能速度 Inc = 20 (直接) + 50 (穩紮穩打: 30+20) + 90 (慾求無厭: (40+20)*1.5) = 160%
    assert!(
        (res.sheet.spell_burst_charge_inc_pct - 160.0).abs() < 1e-4,
        "充能速度 Inc 應為 160.0%，實際為 {}",
        res.sheet.spell_burst_charge_inc_pct
    );

    // 充能速度 More = (1 + 0.20) * (1 - 0.33) = 1.2 * 0.67 = 0.804 -> -19.6%
    let expected_more_factor = 1.20 * 0.67;
    let expected_mult = (1.0 + 1.60) * expected_more_factor; // 2.6 * 0.804 = 2.0904
    assert!(
        (res.sheet.spell_burst_charge_speed_pct - expected_mult * 100.0).abs() < 0.05,
        "充能恢復速度應為 {:.2}%，實際為 {:.2}%",
        expected_mult * 100.0,
        res.sheet.spell_burst_charge_speed_pct
    );
    let expected_time = (2.0 / expected_mult * 100.0).round() / 100.0;
    assert!(
        (res.sheet.spell_burst_charge_time_sec - expected_time).abs() < 0.02,
        "充能時間應為 {:.2} 秒，實際為 {:.2} 秒",
        expected_time,
        res.sheet.spell_burst_charge_time_sec
    );

    // 不軌律每層 +80% 傷害 × 3 層 = +240% Inc
    assert!(
        (res.buckets.total_inc_pct - 240.0).abs() < 1e-4,
        "不軌律 3 層迸發上限應提供 +240% Inc，實際為 {}",
        res.buckets.total_inc_pct
    );
    // 賓 Lv.1 (+20% More) × 穩紮穩打 (+40% More，不重複計入) = 1.68
    assert!(
        (res.buckets.more_factor - (1.20 * 1.40)).abs() < 1e-3,
        "穩紮穩打 +40% 擊中傷害不可重複計入，預期 ×1.68，實際 ×{:.4}",
        res.buckets.more_factor
    );

    // 4. 燈塔 (+2) 與 彩墨朵朵 Lv.6 (門檻 ≥4 層觸發魷型大爆發 → 再 +1 法術迸發上限、+24% 迸發擊中、+8% 法術傷害)
    let mut sq_ctx = BuildContext::blank();
    sq_ctx.main_skill.name = "裂變火球".to_string();
    sq_ctx.main_skill.is_spell = true;
    sq_ctx.main_skill.base_flat_min = 100.0;
    sq_ctx.main_skill.base_flat_max = 100.0;
    sq_ctx.pact_board.sectors[0].pact_slug = Some("Squiddle".to_string());
    sq_ctx.pact_board.sectors[0].level = 6;
    sq_ctx.custom_mods_text = "法術迸發上限 +2".to_string();
    let res_below = calculate_build_dps(&sq_ctx, false);
    assert_eq!(res_below.sheet.spell_burst_max, 2, "未達 4 層門檻時彩墨朵朵不應額外 +1");

    // 啟用知識之神核心天賦「燈塔」(data_id = 30001100)：2 + 2 = 4 層，達標後彩墨朵朵 Lv.6 再 +1 = 5 層
    sq_ctx.talent_board.slots[0].tree_slug = Some("Goddess_of_Knowledge".to_string());
    sq_ctx.talent_board.slots[0].core_12_id = Some("30001100".to_string());
    let res_with_beacon = calculate_build_dps(&sq_ctx, false);
    assert_eq!(
        res_with_beacon.sheet.spell_burst_max, 5,
        "加上燈塔(+2)達 4 層後，彩墨朵朵 Lv.6 應再 +1 成為 5 層，實際為 {}",
        res_with_beacon.sheet.spell_burst_max
    );
    assert!(
        (res_with_beacon.buckets.more_factor - (1.24 * 1.08)).abs() < 1e-3,
        "彩墨朵朵 Lv.6 魷型大爆發應套用 ×1.24 × 1.08 = ×1.3392，實際為 ×{:.4}",
        res_with_beacon.buckets.more_factor
    );
}

#[test]
fn test_skill_level_modifiers_and_three_saints_exception() {
    // 1. 無三聖時：法術(+4) + 核心(+2) + 全部(+1) + 閃電(+2) = +9 等，且被動光環「法術增幅」吃 全部(+1) + 法術(+4) + 被動(+2) = +7 等
    let mut ctx = BuildContext::blank();
    ctx.main_skill.name = "閃電鏈".to_string();
    ctx.main_skill.is_spell = true;
    ctx.main_skill.level = 20;
    ctx.main_skill.base_flat_min = 100.0;
    ctx.main_skill.base_flat_max = 100.0;
    ctx.custom_mods_text = [
        "+4 法術技能等級",
        "+2 核心技能等級",
        "+1 全部技能等級",
        "+2 閃電技能等級",
        "+2 被動技能等級",
    ]
    .join("\n");

    let mut spell_aura = SkillLinkSlot::empty(true);
    spell_aura.name = "法術增幅".to_string();
    spell_aura.enabled = true;
    spell_aura.level = 20;
    ctx.passive_skills = vec![spell_aura];

    let res_no_saints = calculate_build_dps(&ctx, false);
    assert_eq!(res_no_saints.sheet.main_skill_base_level, 20);
    assert_eq!(res_no_saints.sheet.skill_level_bonus, 9);
    assert_eq!(res_no_saints.sheet.main_skill_effective_level, 29);
    assert_eq!(res_no_saints.sheet.three_saints_blocked_elem_levels, 0);
    let expected_flat_9 = (100.0 * 1.105_f64.powi(9) * 100.0).round() / 100.0;
    assert!(
        (res_no_saints.buckets.skill_flat_avg - expected_flat_9).abs() < 0.05,
        "主技能 +9 等應縮放基礎點傷至 {:.2}，實際 {:.2}",
        expected_flat_9,
        res_no_saints.buckets.skill_flat_avg
    );
    let aura_st = res_no_saints
        .sheet
        .aura_statuses
        .iter()
        .find(|a| a.name == "法術增幅")
        .expect("應有法術增幅狀態");
    assert_eq!(aura_st.level_bonus, 7);
    assert_eq!(aura_st.effective_level, 27);

    // 2. 啟用三聖神諭：只阻斷「+2 閃電技能等級」，其餘 法術(+4) + 核心(+2) + 全部(+1) = +7 等仍照常生效！
    ctx.custom_mods_text.push_str("\n三聖神諭");
    let res_saints = calculate_build_dps(&ctx, false);
    assert_eq!(res_saints.sheet.three_saints_blocked_elem_levels, 2);
    assert_eq!(res_saints.sheet.skill_level_bonus, 7);
    assert_eq!(res_saints.sheet.main_skill_effective_level, 27);
    let expected_flat_7 = (100.0 * 1.105_f64.powi(7) * 100.0).round() / 100.0;
    assert!(
        (res_saints.buckets.skill_flat_avg - expected_flat_7).abs() < 0.05,
        "三聖僅阻斷閃電+2，法術/核心/全部+7 仍應生效至 {:.2}，實際 {:.2}",
        expected_flat_7,
        res_saints.buckets.skill_flat_avg
    );
}

#[test]
fn test_support_gem_level_scaling_for_restrain_and_seal_conversion() {
    let run_with_support = |sup_name: &str, sup_lv: u32, extra_comp: &str| -> f64 {
        let mut ctx = BuildContext::blank();
        ctx.main_skill.name = "閃電鏈".to_string();
        ctx.main_skill.is_spell = true;
        ctx.custom_mods_text = extra_comp.to_string();
        let mut aura = SkillLinkSlot::empty(true);
        aura.name = "法術增幅".to_string(); // 基礎封印 50%
        aura.enabled = true;
        aura.supports[0] = Some(SupportGem {
            name: sup_name.to_string(),
            icon_url: String::new(),
            more_pct: 0.0,
            level: sup_lv,
            category: SupportCategory::PassiveOnly,
            desc: String::new(),
        });
        ctx.passive_skills = vec![aura];
        let res = calculate_build_dps(&ctx, false);
        res.sheet.aura_statuses[0].actual_seal_pct
    };

    // 節流：Lv.1 (+0.5%) -> Lv.20 (+10.0%) -> Lv.30 (+15.0%)
    let r1 = run_with_support("節流", 1, "");
    let r20 = run_with_support("節流", 20, "");
    let r30 = run_with_support("節流", 30, "");
    assert!((r1 - 50.0 / 1.005).abs() < 1e-3, "節流 Lv.1 應為 {:.3}%，實際 {:.3}%", 50.0 / 1.005, r1);
    assert!((r20 - 50.0 / 1.10).abs() < 1e-3, "節流 Lv.20 應為 {:.3}%，實際 {:.3}%", 50.0 / 1.10, r20);
    assert!((r30 - 50.0 / 1.15).abs() < 1e-3, "節流 Lv.30 應為 {:.3}%，實際 {:.3}%", 50.0 / 1.15, r30);
    assert!(r1 > r20 && r20 > r30);

    // 精密 節流：Lv.1 (+15.5%) -> Lv.20 (+25.0%) -> Lv.30 (+30.0%)
    let pr1 = run_with_support("精密 節流", 1, "");
    let pr20 = run_with_support("精密 節流", 20, "");
    assert!((pr1 - 50.0 / 1.155).abs() < 1e-3);
    assert!((pr20 - 50.0 / 1.25).abs() < 1e-3);
    assert!(pr1 > pr20 && pr20 < r20);

    // 封印轉化：Lv.1 (-70.0%) -> Lv.20 (-65.25%) -> Lv.30 (-62.75%)
    let sc1 = run_with_support("封印轉化", 1, "+100% 魔力封印補償");
    let sc20 = run_with_support("封印轉化", 20, "+100% 魔力封印補償");
    let sc30 = run_with_support("封印轉化", 30, "+100% 魔力封印補償");
    assert!((sc1 - 50.0 / 2.0 / 0.30).abs() < 1e-3);
    assert!((sc20 - 50.0 / 2.0 / 0.3475).abs() < 1e-3);
    assert!((sc30 - 50.0 / 2.0 / 0.3725).abs() < 1e-3);
    assert!(sc1 > sc20 && sc20 > sc30);

    // 精密 封印轉化：Lv.7 (-57.0%) -> Lv.20 (-50.5%) -> Lv.30 (-45.5%)
    let psc7 = run_with_support("精密 封印轉化", 7, "+100% 魔力封印補償");
    let psc20 = run_with_support("精密 封印轉化", 20, "+100% 魔力封印補償");
    let psc30 = run_with_support("精密 封印轉化", 30, "+100% 魔力封印補償");
    assert!((psc7 - 50.0 / 2.0 / 0.43).abs() < 1e-3);
    assert!((psc20 - 50.0 / 2.0 / 0.495).abs() < 1e-3);
    assert!((psc30 - 50.0 / 2.0 / 0.545).abs() < 1e-3);
    assert!(psc7 > psc20 && psc20 > psc30 && psc20 < sc20);
}

#[test]
fn test_projectile_speed_and_gale_linkage() {
    use tli_assistant::slates::{SlateBoard, SlateKind};

    // 1. 詞條解析：投射物速度 Inc 與 額外投射物速度 More 必須分桶，且「同樣作用於」不可誤判為靜態常數
    let inc_ps = parse_affix_line("+40% 投射物速度", 1.0, 0.85);
    assert_eq!(inc_ps.bucket, DamageBucket::ProjectileSpeedPct);
    assert_eq!(inc_ps.values, vec![40.0]);

    let more_ps = parse_affix_line("額外 +25% 投射物速度", 1.0, 0.85);
    assert_eq!(more_ps.bucket, DamageBucket::MoreProjectileSpeedPct);
    assert_eq!(more_ps.values, vec![25.0]);

    let gale_line = parse_affix_line("對投射物速度加成的 60% 同樣作用於對投射物傷害的額外加成", 1.0, 0.85);
    assert_eq!(gale_line.bucket, DamageBucket::Unclassified);

    // 2. 狂風連動：僅取投射物速度 Inc% 的 60% 轉為 More%（不可吃 More 投射物速度！）
    let mut ctx = BuildContext::blank();
    ctx.main_skill.name = "裂變火球".to_string(); // 具備「投射物」標籤
    ctx.main_skill.is_spell = true;
    ctx.main_skill.base_flat_min = 100.0;
    ctx.main_skill.base_flat_max = 100.0;
    ctx.custom_mods_text = [
        "+100% 投射物速度",
        "額外 +50% 投射物速度",
        "對投射物速度加成的 60% 同樣作用於對投射物傷害的額外加成",
    ]
    .join("\n");

    let res = calculate_build_dps(&ctx, false);
    assert!((res.sheet.proj_speed_inc_pct - 100.0).abs() < 1e-4);
    assert!((res.sheet.proj_speed_more_pct - 50.0).abs() < 1e-4);
    // 有效投射物速度 = (1 + 1.0) * (1 + 0.5) - 1 = 200%
    assert!((res.sheet.effective_proj_speed_pct - 200.0).abs() < 1e-3);
    // 狂風只吃 100% Inc 的 60% = +60% More (×1.60)
    assert!(
        (res.buckets.more_factor - 1.60).abs() < 1e-3,
        "狂風應僅將 100% 投射物速度 Inc 轉為 ×1.60 額外傷害，實際 ×{:.4}",
        res.buckets.more_factor
    );

    // 3. 狂風全域限生效一次（自訂詞條 + 神格石板 core_hunting_255 同時存在仍僅 ×1.60）
    let mut board = SlateBoard::default();
    let uid = board.try_add_slate(SlateKind::PedigreeOfGods).expect("add Pedigree");
    if let Some(s) = board.get_mut(uid) {
        s.talent_ids[0] = Some("core_hunting_255".to_string());
    }
    ctx.slate_board = board;
    let res_dup = calculate_build_dps(&ctx, false);
    assert!(
        (res_dup.buckets.more_factor - 1.60).abs() < 1e-3,
        "狂風不可重複疊乘，預期 ×1.60，實際 ×{:.4}",
        res_dup.buckets.more_factor
    );

    // 4. 非投射物技能（旋風斬）不可觸發狂風增傷
    let mut non_proj = ctx.clone();
    non_proj.main_skill.name = "旋風斬".to_string();
    non_proj.main_skill.is_spell = false;
    let res_non_proj = calculate_build_dps(&non_proj, false);
    assert!(
        (res_non_proj.buckets.more_factor - 1.0).abs() < 1e-3,
        "非投射物技能不應吃狂風增傷，實際 ×{:.4}",
        res_non_proj.buckets.more_factor
    );

    // 5. 輔助技能「疾風投射」自動提供投射物速度並連動狂風
    let mut sup_ctx = BuildContext::blank();
    sup_ctx.main_skill.name = "裂變火球".to_string();
    sup_ctx.main_skill.is_spell = true;
    sup_ctx.main_skill.base_flat_min = 100.0;
    sup_ctx.main_skill.base_flat_max = 100.0;
    sup_ctx.main_skill.support_names = vec!["疾風投射".to_string()];
    sup_ctx.main_skill.support_more_multipliers_pct = vec![0.0];
    sup_ctx.custom_mods_text = "對投射物速度加成的 60% 同樣作用於對投射物傷害的額外加成".to_string();
    let res_sup = calculate_build_dps(&sup_ctx, false);
    assert!(
        res_sup.sheet.proj_speed_inc_pct > 0.0,
        "疾風投射輔助應自動計入投射物速度 Inc，實際為 {}",
        res_sup.sheet.proj_speed_inc_pct
    );
    assert!(
        res_sup.buckets.more_factor > 1.0,
        "疾風投射的投射物速度應透過狂風轉化為額外傷害，實際 ×{:.4}",
        res_sup.buckets.more_factor
    );
}

#[test]
fn test_damage_conversion_gain_as_extra_and_support_mechanics() {
    // 1. 超過 100% 轉傷依權重等比例縮放 + 雙標籤 Inc 加算
    let mut ctx = BuildContext::blank();
    ctx.main_skill.name = "五彩魔矢".to_string(); // 物理基底法術
    ctx.main_skill.is_spell = true;
    ctx.main_skill.base_flat_min = 100.0;
    ctx.main_skill.base_flat_max = 100.0;
    ctx.custom_mods_text = [
        "80% 物理傷害轉化為閃電傷害",
        "80% 物理傷害轉化為火焰傷害",
        "+100% 物理傷害",
        "+100% 火焰傷害",
    ]
    .join("\n");
    let res = calculate_build_dps(&ctx, false);
    // 總點傷不應膨脹超過 100（50 閃電 + 50 火焰）
    assert!(
        (res.buckets.base_flat_avg - 100.0).abs() < 1e-3,
        "超過 100% 轉傷應等比例縮放為總和 100%，實際 {:.3}",
        res.buckets.base_flat_avg
    );
    // 閃電切片吃物理 +100% Inc；火焰切片吃物理 +100% + 火焰 +100% = +200% Inc；平均 Inc = 150%
    assert!(
        (res.buckets.total_inc_pct - 150.0).abs() < 1e-2,
        "轉化後應同時吃來源與目標元素 Inc，預期均權 +150%，實際 {:.2}%",
        res.buckets.total_inc_pct
    );

    // 2. 「元素」來源轉傷與額外獲得 + 目標「元素」均分三元素（不 3 倍高估）
    let mut elem_ctx = BuildContext::blank();
    elem_ctx.main_skill.name = "裂變火球".to_string(); // 火焰
    elem_ctx.main_skill.is_spell = true;
    elem_ctx.main_skill.base_flat_min = 100.0;
    elem_ctx.main_skill.base_flat_max = 100.0;
    elem_ctx.custom_mods_text = [
        "50% 元素傷害轉化為腐蝕傷害",
        "額外獲得 20% 元素傷害的腐蝕傷害",
    ]
    .join("\n");
    let res_elem = calculate_build_dps(&elem_ctx, false);
    assert!(
        (res_elem.buckets.base_flat_avg - 120.0).abs() < 1e-2,
        "元素轉腐蝕 50% + 額外獲得 20% 應使總基礎傷害為 120，實際 {:.2}",
        res_elem.buckets.base_flat_avg
    );

    let mut phys_to_elem = BuildContext::blank();
    phys_to_elem.main_skill.name = "五彩魔矢".to_string(); // 物理
    phys_to_elem.main_skill.is_spell = true;
    phys_to_elem.main_skill.base_flat_min = 100.0;
    phys_to_elem.main_skill.base_flat_max = 100.0;
    phys_to_elem.custom_mods_text = "額外獲得 30% 物理傷害的元素傷害".to_string();
    let res_p2e = calculate_build_dps(&phys_to_elem, false);
    assert!(
        (res_p2e.buckets.base_flat_avg - 130.0).abs() < 1e-2,
        "額外獲得 30% 物理傷害的元素傷害應均分三元素共 +30%（130），不可 3 倍高估，實際 {:.2}",
        res_p2e.buckets.base_flat_avg
    );

    // 3. 主動輔助「物理轉火焰」自動套用轉傷與額外獲得，且不重複計算 manual More%
    let mut sup_conv = BuildContext::blank();
    sup_conv.main_skill.name = "五彩魔矢".to_string(); // 物理
    sup_conv.main_skill.is_spell = true;
    sup_conv.main_skill.base_flat_min = 100.0;
    sup_conv.main_skill.base_flat_max = 100.0;
    sup_conv.main_skill.support_names = vec!["物理轉火焰".to_string()];
    sup_conv.main_skill.support_more_multipliers_pct = vec![20.0];
    sup_conv.custom_mods_text = "+100% 火焰傷害".to_string();
    let res_sup = calculate_build_dps(&sup_conv, false);
    // 物理轉火焰（100% 物理轉火焰 + 額外獲得物理傷害的火焰傷害），因此總基礎傷害 > 100 且全吃 +100% 火焰傷害
    assert!(
        res_sup.buckets.base_flat_avg > 100.0,
        "物理轉火焰輔助應提供額外獲得火焰傷害，實際基礎均傷 {:.2}",
        res_sup.buckets.base_flat_avg
    );
    assert!(
        (res_sup.buckets.total_inc_pct - 100.0).abs() < 1e-2,
        "物理轉火焰輔助應將物理全轉火焰並完整吃 +100% 火焰傷害，實際 {:.2}%",
        res_sup.buckets.total_inc_pct
    );
    assert!(
        (res_sup.buckets.more_factor - 1.20).abs() < 1e-3,
        "不應重複計算已在 support_more_multipliers_pct 的 +20% More，實際 ×{:.4}",
        res_sup.buckets.more_factor
    );
}

#[test]
fn test_pluto_trial_taint_exile_ss14_rules() {
    use tli_assistant::slates::{evaluate_slate_board, PlacedSlate, SlateBoard, SlateKind};

    // 1. 冥王：審判（基底 +40%、自身烙印 -30%、至高烙印 1197(+5%) / 1232(+3% More/塊)）
    let mut trial_board = SlateBoard::default();
    // variant 0 (3 格): (1,1), (4,1), (1,4)，槽位數 5 (index 2,3,4 為 3 個烙印)
    let mut trial = PlacedSlate::new(1, SlateKind::PlutoTrial, 1, 1);
    trial.talent_ids[2] = Some("pluto_brand_sup_1197".to_string()); // +5% 連線增幅
    trial.talent_ids[3] = Some("pluto_brand_sup_1232".to_string()); // 每塊連線石板 額外 +3% 傷害
    trial.talent_ids[4] = Some("pluto_brand_sup_1205".to_string()); // 自身烙印（應受 -30% -> scale 0.70）
    // (2,1) 位於 (1,1) 與 (4,1) 正交連線上
    let mut moth = PlacedSlate::new(2, SlateKind::MothFire, 2, 1);
    moth.custom_raw_text = "+10% 傷害".to_string();
    trial_board.slates.push(trial);
    trial_board.slates.push(moth);

    let trial_eval = evaluate_slate_board(&trial_board);
    assert!(trial_eval.trial_boosted_uids.contains(&2), "連線中間石板應受審判增幅");
    // 星星蛾火非六神：40% + 5% (1197) = 45%
    assert!(
        (trial_eval.trial_boost_pct_by_uid[&2] - 45.0).abs() < 1e-4,
        "審判基底 40% + 1197(+5%) 應為 45%，實際 {}",
        trial_eval.trial_boost_pct_by_uid[&2]
    );
    // 審判自身烙印 slot 4 應為 scale_factor = 0.70 (-30%)
    let own_brand = trial_eval
        .active_entries
        .iter()
        .find(|e| e.source_slate_uid == 1 && e.talent_id.as_deref() == Some("pluto_brand_sup_1205"))
        .expect("應找到審判自身烙印");
    assert!(
        (own_brand.scale_factor - 0.70).abs() < 1e-4,
        "審判自身烙印應為 -30% (0.70)，實際 {}",
        own_brand.scale_factor
    );
    // 至高烙印 1232：1 塊連線石板 -> 額外 +3% 傷害
    assert!(
        trial_eval
            .active_entries
            .iter()
            .any(|e| e.talent_id.as_deref() == Some("pluto_dyn_1232") && e.calc_mod.contains("3%")),
        "審判至高烙印 1232 應產生動態 額外 +3% 傷害"
    );

    // 2. 冥王：浸染（基底 12% + 1198(+12%) + 1203(+30% 未滿 24 格) = 54%，且 meta 烙印不遞迴投影）
    let mut taint_board = SlateBoard::default();
    // variant 0 (3 格): (1,2), (2,2), (3,2)，槽位數 5 (index 2,3,4 為 3 個烙印)
    let mut taint = PlacedSlate::new(10, SlateKind::PlutoTaint, 1, 2);
    taint.talent_ids[2] = Some("pluto_brand_sup_1198".to_string()); // +12%
    taint.talent_ids[3] = Some("pluto_brand_sup_1203".to_string()); // +30% 空位獨裁
    taint.talent_ids[4] = Some("pluto_brand_sup_1205".to_string()); // 一般烙印（應被投影）
    let neighbor = PlacedSlate::new(11, SlateKind::MothFire, 2, 1); // 與 (2,2) 正交相鄰
    taint_board.slates.push(taint);
    taint_board.slates.push(neighbor);

    let taint_eval = evaluate_slate_board(&taint_board);
    assert!(taint_eval.taint_projected_uids.contains(&11));
    assert!(
        (taint_eval.taint_ratio_by_uid[&11] - 0.54).abs() < 1e-4,
        "浸染基底 12% + 1198(12%) + 1203(30%) 應為 54%，實際 {:.3}",
        taint_eval.taint_ratio_by_uid[&11]
    );
    // 確認 1198 / 1203 不被遞迴投影，只有 1205 被投影
    assert!(!taint_eval
        .active_entries
        .iter()
        .any(|e| e.talent_id.as_deref() == Some("taint_11_pluto_brand_sup_1198")));
    assert!(taint_eval
        .active_entries
        .iter()
        .any(|e| e.talent_id.as_deref() == Some("taint_11_pluto_brand_sup_1205")
            && (e.scale_factor - 0.54).abs() < 1e-4));

    // 3. 冥王：放逐（未達相鄰>=4且不相鄰>=4時權柄必須標記未激活；達標後激活並正確計算 1.03^non_adj 疊乘）
    let mut exile_board = SlateBoard::default();
    let mut exile = PlacedSlate::new(20, SlateKind::PlutoExile, 1, 1); // (1,3), (2,2), (3,1)
    exile.talent_ids[0] = Some("pluto_exile_break".to_string()); // 破擊權柄
    exile.talent_ids[2] = Some("pluto_brand_sup_1228".to_string()); // 每塊不相鄰 額外 +3% 護甲（疊乘）
    for slot in 3..exile.talent_ids.len() {
        exile.talent_ids[slot] = Some("pluto_brand_sup_1205".to_string());
    }
    exile_board.slates.push(exile);
    // 僅放 1 塊石板時，adj=0, non_adj=0 -> 權柄必為未激活
    let exile_inactive = evaluate_slate_board(&exile_board);
    assert!(!exile_inactive.exile_activated);
    assert!(
        exile_inactive
            .inactive_entries
            .iter()
            .any(|e| e.talent_id.as_deref() == Some("pluto_exile_break")),
        "放逐未達相鄰>=4且不相鄰>=4時，權柄應進入 inactive_entries"
    );

    // 圍繞放逐放 4 塊相鄰 + 4 塊不相鄰的 1x1 星星蛾火
    let e_cells = exile_board.slates[0].world_cells();
    let mut adj_added = 0;
    let mut non_adj_added = 0;
    let mut next_uid = 21u64;
    for y in 0..6 {
        for x in 0..6 {
            if !tli_assistant::slates::is_playable_cell(x, y) || e_cells.contains(&(x, y)) {
                continue;
            }
            let is_adj = e_cells
                .iter()
                .any(|&(ex, ey)| (ex - x).abs() + (ey - y).abs() == 1);
            if is_adj && adj_added < 4 {
                exile_board
                    .slates
                    .push(PlacedSlate::new(next_uid, SlateKind::MothFire, x, y));
                next_uid += 1;
                adj_added += 1;
            } else if !is_adj && non_adj_added < 4 {
                exile_board
                    .slates
                    .push(PlacedSlate::new(next_uid, SlateKind::MothFire, x, y));
                next_uid += 1;
                non_adj_added += 1;
            }
        }
    }
    assert_eq!(adj_added, 4);
    assert_eq!(non_adj_added, 4);
    let exile_active = evaluate_slate_board(&exile_board);
    assert!(exile_active.exile_activated, "4 相鄰 + 4 不相鄰應激活放逐");
    assert!(exile_active
        .active_entries
        .iter()
        .any(|e| e.talent_id.as_deref() == Some("pluto_exile_break")));
    // 1.03^4 - 1 = 12.55%
    let dyn_armor = exile_active
        .active_entries
        .iter()
        .find(|e| e.talent_id.as_deref() == Some("pluto_dyn_1228"))
        .expect("應產生放逐疊乘護甲詞條");
    assert!(
        dyn_armor.calc_mod.contains("12.55%"),
        "4 塊不相鄰應為 1.03^4 - 1 = 12.55%，實際：{}",
        dyn_armor.calc_mod
    );
}

#[test]
fn test_cross_stat_linkages_post_stat_scaling_and_crit_typo_norm() {
    // 1. 「爆擊」錯別字正規化
    let crit_r = parse_affix_line("+120% 爆擊值", 1.0, 0.85);
    assert_eq!(crit_r.bucket, DamageBucket::CritRating);
    assert_eq!(crit_r.values, vec![120.0]);
    let crit_d = parse_affix_line("+45% 爆擊傷害", 1.0, 0.85);
    assert_eq!(crit_d.bucket, DamageBucket::CritDamage);
    assert_eq!(crit_d.values, vec![45.0]);

    // 2. 技能範圍→範圍傷害、最大生命%→護盾、攻擊格擋→法術格擋、護甲動態縮放（含上限裁切）
    let mut ctx = BuildContext::blank();
    ctx.main_skill.name = "裂變火球".to_string(); // 具備「範圍」標籤
    ctx.main_skill.is_spell = true;
    ctx.main_skill.base_flat_min = 100.0;
    ctx.main_skill.base_flat_max = 100.0;
    ctx.defense.max_life = 4000.0;
    ctx.defense.armor = 15000.0;
    ctx.custom_mods_text = [
        "+60% 技能範圍",
        "對技能範圍加成的 50% 同樣作用於範圍傷害",
        "附加等同於最大生命 10% 的護盾",
        "+35% 攻擊格擋率",
        "攻擊格擋率同樣作用於法術格擋率",
        "每 1000 點護甲值，+2% 傷害，上限 20%",
    ]
    .join("\n");

    let res = calculate_build_dps(&ctx, false);
    // 技能範圍 60% × 50% = +30% Inc；護甲 15000 / 1000 × 2% = 30% 但上限 20% -> 合計 +50% Inc
    assert!(
        (res.buckets.total_inc_pct - 50.0).abs() < 1e-2,
        "範圍連動(+30%) + 護甲縮放上限(+20%) 應合計 +50% Inc，實際 {:.2}%",
        res.buckets.total_inc_pct
    );
    // 4000 生命 × 10% = +400 護盾
    assert!(
        (res.sheet.max_energy_shield - 400.0).abs() < 1.0,
        "附加最大生命 10% 護盾應為 400，實際 {}",
        res.sheet.max_energy_shield
    );
    // 攻擊格擋同步至法術格擋 = 35%
    assert!(
        (res.sheet.spell_block_pct - 35.0).abs() < 1e-3,
        "法術格擋率應同步攻擊格擋率 35%，實際 {}",
        res.sheet.spell_block_pct
    );
}

#[test]
fn test_full_slate_catalog_zero_double_counted_calc_mod() {
    use tli_assistant::tlidb_slates::FULL_SLATE_TALENTS;

    let mut double_counted = Vec::new();
    let mut exile_count = 0usize;
    for t in FULL_SLATE_TALENTS {
        if t.id.starts_with("pluto_exile_") {
            exile_count += 1;
            assert!(
                !t.calc_mod.trim().is_empty(),
                "冥王放逐權柄 {} 不可為空 calc_mod",
                t.id
            );
        }
        let lines: Vec<&str> = t.calc_mod.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
        if lines.len() >= 2 {
            for i in 0..(lines.len() - 1) {
                if let Some(stripped) = lines[i].strip_prefix("額外 ") {
                    if stripped.trim() == lines[i + 1] {
                        double_counted.push(format!("{} => {}", t.id, t.calc_mod));
                    }
                }
            }
        }
    }
    assert_eq!(exile_count, 10, "應有完整 10 條冥王放逐權柄");
    assert!(
        double_counted.is_empty(),
        "神格石板目錄不應再存在「額外 +X% Y / +X% Y」雙重計算詞條，發現 {} 筆：{:?}",
        double_counted.len(),
        double_counted
    );
}

#[test]
fn test_three_blessings_cross_cap_and_scaling() {
    let mut ctx = BuildContext::blank();
    ctx.main_skill.name = "裂變火球".to_string();
    ctx.main_skill.is_spell = true;
    ctx.main_skill.base_flat_min = 100.0;
    ctx.main_skill.base_flat_max = 100.0;
    ctx.defense.max_life = 5000.0;
    ctx.custom_mods_text = [
        "獲得聚能祝福",
        "獲得靈動祝福",
        "獲得堅韌祝福",
        "+2 堅韌祝福層數上限",
        "對堅韌祝福的層數上限加成同樣作用於聚能祝福",
        "每擁有 1 層聚能祝福，+10% 傷害",
    ]
    .join("\n");

    let res = calculate_build_dps(&ctx, false);
    // 堅韌上限 = 4 + 2 = 6；聚能上限同步 +2 = 6；靈動上限 = 4
    assert_eq!(res.sheet.tenacity_blessing_max, 6);
    assert_eq!(res.sheet.focus_blessing_max, 6);
    assert_eq!(res.sheet.agility_blessing_max, 4);
    assert_eq!(res.sheet.focus_blessing_stacks, 6);
    assert_eq!(res.sheet.agility_blessing_stacks, 4);
    assert_eq!(res.sheet.tenacity_blessing_stacks, 6);
    // 每層聚能祝福 +10% 傷害 × 6 層 = +60% Inc
    assert!(
        (res.buckets.total_inc_pct - 60.0).abs() < 1e-2,
        "6 層聚能祝福縮放應提供 +60% Inc，實際 {:.2}%",
        res.buckets.total_inc_pct
    );
    // 靈動祝福 4 層 × +4% = +16% 攻施速
    assert!(
        res.buckets.effective_speed > ctx.main_skill.base_speed * 1.15,
        "4 層靈動祝福應提供 +16% 攻施速，實際 {:.3}",
        res.buckets.effective_speed
    );
    // 聚能 6×5%=+30% (1.30) × 靈動 4×2%=+8% (1.08) = 1.404
    assert!(
        res.buckets.more_factor > 1.38,
        "聚能 + 靈動祝福額外傷害應疊乘至約 ×1.404，實際 ×{:.4}",
        res.buckets.more_factor
    );
    // 堅韌 6 層 (0.96^6 ≈ 0.7828) 應顯著提高最大承傷
    let mut no_bless = BuildContext::blank();
    no_bless.main_skill = ctx.main_skill.clone();
    no_bless.defense.max_life = 5000.0;
    let base_res = calculate_build_dps(&no_bless, false);
    assert!(
        res.sheet.max_hit_phys > base_res.sheet.max_hit_phys * 1.20,
        "6 層堅韌祝福應提升最大承傷 >20%，實際 {} vs {}",
        res.sheet.max_hit_phys,
        base_res.sheet.max_hit_phys
    );
}

#[test]
fn test_fervor_aggression_auto_curses_dirge_and_area_cap() {
    let mut ctx = BuildContext::blank();
    ctx.main_skill.name = "裂變火球".to_string();
    ctx.main_skill.is_spell = true;
    ctx.main_skill.base_flat_min = 100.0;
    ctx.main_skill.base_flat_max = 100.0;
    ctx.custom_mods_text = [
        "萬夫之勇",
        "+50% 戰意效果",
        "擁有法術激進",
        "+30% 法術激進效果",
        "觸發 20 級膽怯詛咒",
        "+10% 火焰抗性上限",
        "督軍的悼言",
        "+300% 技能範圍",
        "技能範圍的增加和減少的 60% 同樣作用於範圍傷害，最多 +100%",
    ]
    .join("\n");

    let res = calculate_build_dps(&ctx, false);
    // 萬夫之勇固定 130 戰意、戰意效果 +50% -> 130 * 2% * 1.5 = +390% 暴擊值
    assert!((res.sheet.fervor_rating - 130.0).abs() < 1e-4);
    assert!((res.sheet.fervor_effect_pct - 50.0).abs() < 1e-4);
    assert!(
        res.sheet.effective_crit_rating >= 500.0 * 4.89,
        "130 戰意 +50% 效果應大幅提升有效暴擊值，實際 {}",
        res.sheet.effective_crit_rating
    );
    // 法術激進 (+10% × 1.3 = +13% 施速與 +13% 法術傷害)
    assert!(
        res.buckets.effective_speed > ctx.main_skill.base_speed * 1.12,
        "法術激進 +30% 效果應提供 +13% 施速，實際 {:.3}",
        res.buckets.effective_speed
    );
    // 技能範圍 300% × 60% = 180%，但受上限 +100% 裁切；加法術激進 +13% = +113% Inc
    assert!(
        (res.buckets.total_inc_pct - 113.0).abs() < 1e-2,
        "範圍上限(+100%) + 法術激進(+13%) 應為 +113% Inc，實際 {:.2}%",
        res.buckets.total_inc_pct
    );
    // 20 級膽怯詛咒 = 10 + 19*0.5 = +19.5% 承受傷害
    assert!(
        res.buckets.taken_factor >= 1.19,
        "20 級膽怯自動詛咒應使敵人承受傷害 >= ×1.195，實際 ×{:.3}",
        res.buckets.taken_factor
    );
    assert!(
        res.sheet.enemy_debuffs.iter().any(|s| s.contains("膽怯詛咒")),
        "敵人減益列表應包含膽怯詛咒"
    );
    // 督軍的悼言：火焰上限 +10% (70%) 同步至冰冷與閃電上限 70%
    assert!((res.sheet.fire_res_cap - 70.0).abs() < 1e-4);
    assert!((res.sheet.cold_res_cap - 70.0).abs() < 1e-4);
    assert!((res.sheet.lightning_res_cap - 70.0).abs() < 1e-4);
}

#[test]
fn test_shotgunning_dot_affliction_true_flame_and_minion_sentry() {
    // 1. 散彈多發命中（hit_count_per_cast = 3）直接 3 倍總 DPS
    let mut base = BuildContext::blank();
    base.main_skill.name = "裂變火球".to_string();
    base.main_skill.is_spell = true;
    base.main_skill.base_flat_min = 100.0;
    base.main_skill.base_flat_max = 100.0;
    base.main_skill.hit_count_per_cast = 1;
    let res1 = calculate_build_dps(&base, false);

    let mut sg = base.clone();
    sg.main_skill.hit_count_per_cast = 3;
    let res3 = calculate_build_dps(&sg, false);
    assert_eq!(res3.sheet.hit_count_per_cast, 3);
    assert!(
        (res3.estimated_dps - res1.estimated_dps * 3.0).abs() < 1e-2,
        "hit_count_per_cast=3 應精準 3 倍總 DPS，實際 {:.2} vs {:.2}",
        res3.estimated_dps,
        res1.estimated_dps * 3.0
    );

    // 2. 加劇 + 真實之焰（65% 加劇轉火焰擊中額外傷害）+ 持續傷害與收割子引擎
    let mut dot_ctx = base.clone();
    dot_ctx.custom_mods_text = [
        "真實之焰",
        "+50% 加劇效果",
        "+80% 持續傷害",
        "額外 +25% 持續傷害",
        "收割 0.5 秒的持續傷害",
        "+40% 收割回復速度",
    ]
    .join("\n");
    let res_dot = calculate_build_dps(&dot_ctx, false);
    // 加劇上限 100 × 1.5 = 150%；真實之焰 150% × 65% = +97.5% More 火焰擊中傷害
    assert!((res_dot.sheet.affliction_max_pct - 150.0).abs() < 1e-3);
    assert!(
        (res_dot.buckets.more_factor - 1.975).abs() < 1e-2,
        "真實之焰應將 150% 加劇的 65% (+97.5%) 轉為火焰擊中額外傷害，實際 ×{:.4}",
        res_dot.buckets.more_factor
    );
    assert!(
        res_dot.sheet.estimated_dot_dps > 0.0,
        "應輸出非零持續/異常 DPS 估算，實際 {}",
        res_dot.sheet.estimated_dot_dps
    );

    // 3. 哨衛 + 同頻共振（角色攻施速 100% 同步至哨衛頻率）
    let mut sentry_ctx = base.clone();
    sentry_ctx.custom_mods_text = [
        "+50% 哨衛傷害",
        "+1 哨衛數量上限",
        "同頻共振",
        "+100% 施法速度",
    ]
    .join("\n");
    let res_sentry = calculate_build_dps(&sentry_ctx, false);
    assert!(
        res_sentry.sheet.estimated_minion_dps > 0.0,
        "哨衛 + 同頻共振應輸出非零召喚物/哨衛 DPS 估算，實際 {}",
        res_sentry.sheet.estimated_minion_dps
    );
}
