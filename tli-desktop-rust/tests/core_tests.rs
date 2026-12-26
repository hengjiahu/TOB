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
    assert_eq!(DESTINY_DEFS.len(), 191);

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
    // 修正舊 Bug：未裝備核心天賦 [抵抗] 時，腐蝕抗性不可無條件轉為元素異常避免機率
    assert!(armor_res.sheet.ailment_avoid_pct.abs() < 0.1);
    let mut resist_ctx = armor_ctx.clone();
    resist_ctx.custom_mods_text =
        "[抵抗] 每有 1% 有效腐蝕抗性， +1% 機率避免元素異常狀態".to_string();
    let resist_res = calculate_build_dps(&resist_ctx, false);
    assert!((resist_res.sheet.ailment_avoid_pct - 60.0).abs() < 0.1);
    assert!(resist_res.sheet.status_defense.resistance_core_active);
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
fn test_llm_providers_presets_prompt_and_ollama_url() {
    use tli_assistant::llm::{
        build_analysis_prompt, build_analysis_prompt_with_focus, build_analysis_system_prompt,
        models_list_endpoint, ollama_tags_url, AnalysisPromptFocus, LlmConfig, LlmProviderKind,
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

    // 2. Connection readiness check
    let mut cfg = LlmConfig::default();
    assert_eq!(cfg.provider, LlmProviderKind::Gemini);
    assert!(!cfg.is_connected());
    cfg.api_key = "AIzaTestKey123".to_string();
    assert!(cfg.is_connected());
    assert!(models_list_endpoint(&cfg).contains("/models?key=AIzaTestKey123"));

    // Anthropic direct provider
    cfg.provider = LlmProviderKind::Anthropic;
    cfg.base_url = LlmProviderKind::Anthropic.default_base_url().to_string();
    cfg.model = LlmProviderKind::Anthropic.default_model().to_string();
    assert!(cfg.is_connected());
    assert_eq!(models_list_endpoint(&cfg), "https://api.anthropic.com/v1/models");

    // Ollama does not require API key
    cfg.provider = LlmProviderKind::Ollama;
    cfg.api_key.clear();
    cfg.base_url = "http://localhost:11434/v1".to_string();
    cfg.model = "qwen3:8b".to_string();
    assert!(cfg.is_connected());

    // 3. Ollama /api/tags URL normalization
    assert_eq!(
        ollama_tags_url("http://localhost:11434/v1"),
        "http://localhost:11434/api/tags"
    );
    assert_eq!(
        ollama_tags_url("http://127.0.0.1:11434/"),
        "http://127.0.0.1:11434/api/tags"
    );

    // 4. Shared SS14 guardrail system prompt and all 5 focus prompts
    let sys = build_analysis_system_prompt();
    assert!(sys.contains("SS14"));
    assert!(sys.contains("禁止重算 DPS"));
    assert!(sys.contains("[實算基準]"));
    assert!(sys.contains("[未驗證／手動模擬]"));
    assert!(sys.contains("待確認問題"));

    let sample = "英雄: 冰焰吉瑪\nDPS: 123456";
    let prompt = build_analysis_prompt(sample);
    assert!(prompt.contains("火炬之光：無限"));
    assert!(prompt.contains("核心瓶頸診斷"));
    assert!(prompt.contains("屬性溢出"));
    assert!(prompt.contains("邊際效應遞減"));
    assert!(prompt.contains("冰焰吉瑪"));

    assert_eq!(AnalysisPromptFocus::all().len(), 5);
    for &focus in AnalysisPromptFocus::all() {
        let p = build_analysis_prompt_with_focus(sample, focus);
        assert!(p.contains("火炬之光：無限"));
        assert!(p.contains("冰焰吉瑪"));
        assert!(p.contains("問題類別｜現況數值｜建議調整｜優先級"));
        assert!(p.contains("待確認問題"));
    }
    assert!(
        build_analysis_prompt_with_focus(sample, AnalysisPromptFocus::CompareDiff)
            .contains("基準快照 vs 沙盒試裝")
    );
    assert!(
        build_analysis_prompt_with_focus(sample, AnalysisPromptFocus::OverflowAudit)
            .contains("已溢出屬性清單")
    );
    assert!(
        build_analysis_prompt_with_focus(sample, AnalysisPromptFocus::SurvivalEhp)
            .contains("暴斃短板診斷")
    );

    // 5. Backward compatibility with existing saved JSON
    let legacy_json = r#"{"provider":"OpenAI","api_key":"sk-abc","model":"gpt-4o-mini","base_url":"https://api.openai.com/v1"}"#;
    let parsed: LlmConfig = serde_json::from_str(legacy_json).expect("legacy LlmConfig deserializes");
    assert_eq!(parsed.provider, LlmProviderKind::OpenAI);
    assert!(parsed.is_connected());
}

#[test]
fn test_analysis_prompt_zero_truncation_and_dynamic_marginal_probe() {
    use tli_assistant::analysis_prompt::{
        build_diff_section, build_full_analysis_summary, estimate_tokens,
    };
    use tli_assistant::calculator::{calculate_marginal_gains, compare_builds};
    use tli_assistant::models::BuildContext;

    // 1. Estimate tokens sanity
    assert!(estimate_tokens("測試 Hello World 1234") > 5);

    // 2. Cold/non-fire build must select Cold (or dominant) flat probe, never hardcoded Fire
    let mut cold_bd = BuildContext::default();
    cold_bd.main_skill.name = "寒冰射擊".to_string();
    cold_bd.custom_mods_text =
        "+400% 冰冷傷害\n+50% 冰冷抗性穿透\n額外 +20% 冰冷傷害\n-100% 火焰傷害".to_string();
    cold_bd.follower.enabled = true;
    cold_bd.follower.exclusive_skill = "寒霜脈衝".to_string();
    // Inject >16 More multipliers to verify zero truncation in summary
    for i in 1..=18 {
        cold_bd.custom_mods_text.push_str(&format!("\n額外 +{}% 傷害", i));
    }

    let gains = calculate_marginal_gains(&cold_bd, false);
    let flat_entry = gains
        .iter()
        .find(|g| g.label.contains("主傷屬性實測"))
        .expect("should contain dynamic flat damage probe");
    assert!(
        flat_entry.label.contains("冰冷"),
        "expected cold probe for cold-scaling build, got: {}",
        flat_entry.label
    );
    assert!(
        flat_entry.mod_text.contains("冰冷"),
        "expected mod_text to match cold probe, got: {}",
        flat_entry.mod_text
    );

    // 3. Full summary includes baseline, unverified/custom warning, follower, sustain, and zero truncation
    let mut diff = compare_builds(&cold_bd, &cold_bd, false);
    for i in 1..=20 {
        diff.sandbox_result
            .sources
            .more
            .push(tli_assistant::calculator::BucketSourceItem {
                source: format!("測試來源_{:02}", i),
                detail: String::new(),
                value_text: format!("+{}%", i),
            });
    }
    let summary = build_full_analysis_summary(&cold_bd, &cold_bd, &diff, &gains);
    assert!(summary.contains("敵人基礎抗性"));
    assert!(summary.contains("手動模擬覆寫詞條"));
    assert!(summary.contains("資源續航"));
    assert!(summary.contains("追隨者："));
    assert!(summary.contains("寒霜脈衝"));
    assert!(summary.contains("完整 10 桶乘區來源明細（零截斷）"));
    assert!(
        summary.contains("測試來源_20=+20%"),
        "expected item #20 in More sources to be preserved without 16-item truncation"
    );

    // 4. CompareDiff section detects identical baseline vs sandbox clearly
    let same_diff_sec = build_diff_section(&cold_bd, &cold_bd, &diff);
    assert!(same_diff_sec.contains("無配置差異"));

    // 5. CompareDiff section reports real delta when sandbox differs
    let mut upgraded_bd = cold_bd.clone();
    upgraded_bd.custom_mods_text.push_str("\n額外 +25% 傷害");
    let real_diff = compare_builds(&cold_bd, &upgraded_bd, false);
    let real_diff_sec = build_diff_section(&cold_bd, &upgraded_bd, &real_diff);
    assert!(real_diff_sec.contains("變更明細"));
    assert!(real_diff_sec.contains("自訂模擬詞條"));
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
    // 編年史官方規則：格擋比例基礎 30%，+20% = 50%（預設上限 60%）
    assert!((sr.sheet.block_ratio_pct - 50.0).abs() < 0.01);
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
    // 迅捷（TLIDB 官方 Quickness：額外 +8% 攻擊、施法、移動速度與位移技能冷卻恢復時間）
    assert!(
        (dirge_res.sheet.move_speed_more_pct - 8.0).abs() < 1e-3,
        "迅捷應提供額外 +8% 移動速度 (More)，實際 {:.2}%",
        dirge_res.sheet.move_speed_more_pct
    );
    assert!(
        (dirge_res.buckets.effective_speed - dirge_ctx.main_skill.base_speed * 1.08).abs() < 1e-2,
        "迅捷應提供額外 +8% 攻擊與施法速度 (More)，實際 {:.3}",
        dirge_res.buckets.effective_speed
    );
    assert!(dirge_res.stat_sources.contains_key("移動速度 (額外)"));
    assert!(dirge_res.stat_sources.contains_key("移動速度額外加成"));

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
    // 賓 Lv.1 僅提供法術迸發上限 +1（無額外 +20% 法術傷害），故此處僅計穩紮穩打 (+40% More，不重複計入) = 1.40
    assert!(
        (res.buckets.more_factor - 1.40).abs() < 1e-3,
        "賓 Lv.1 時穩紮穩打 +40% 擊中傷害不可重複計入，預期 ×1.40，實際 ×{:.4}",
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
    // 官方 TLIDB（Skill_Level）規則：超過 20 級基礎點傷不再變化，改計入 More（21–30 級每級 ×1.10）
    assert!(
        (res_no_saints.buckets.skill_flat_avg - 100.0).abs() < 0.05,
        "超過 20 級基礎點傷應維持 Lv.20 原值 100.0，實際 {:.2}",
        res_no_saints.buckets.skill_flat_avg
    );
    let expected_more_9 = 1.10_f64.powi(9);
    let expected_lv29_tag = format!("×{:.3}", expected_more_9);
    assert!(
        res_no_saints
            .sources
            .more
            .iter()
            .any(|m| m.source.contains("技能等級") && m.value_text.contains(&expected_lv29_tag)),
        "Lv.29 超 20 級 More 來源應包含 1.10^9 = {}，實際：{:?}",
        expected_lv29_tag,
        res_no_saints
            .sources
            .more
            .iter()
            .map(|m| (&m.source, &m.value_text))
            .collect::<Vec<_>>()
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
    assert!(
        (res_saints.buckets.skill_flat_avg - 100.0).abs() < 0.05,
        "三聖狀態下超 20 級基礎點傷仍維持 100.0，實際 {:.2}",
        res_saints.buckets.skill_flat_avg
    );
    // 驗證 31 級以上每級 +8% More（疊乘）：Lv.35 = 1.10^10 × 1.08^5
    let mut lv35_ctx = BuildContext::blank();
    lv35_ctx.main_skill.name = "閃電鏈".to_string();
    lv35_ctx.main_skill.level = 20;
    lv35_ctx.main_skill.base_flat_min = 100.0;
    lv35_ctx.main_skill.base_flat_max = 100.0;
    lv35_ctx.custom_mods_text = "+15 全部技能等級".to_string();
    let res_35 = calculate_build_dps(&lv35_ctx, false);
    assert_eq!(res_35.sheet.main_skill_effective_level, 35);
    assert!((res_35.buckets.skill_flat_avg - 100.0).abs() < 0.05);
    let expected_more_35 = 1.10_f64.powi(10) * 1.08_f64.powi(5);
    assert!(
        (res_35.buckets.more_factor - expected_more_35).abs() < 0.01,
        "Lv.35 超 20 級 More 應為 1.10^10 × 1.08^5 = {:.3}，實際 {:.3}",
        expected_more_35,
        res_35.buckets.more_factor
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
    // 星星蛾火非六神：1197 在烙印槽位 (slot 2) 受自身烙印 -30% -> 40% + 5%×0.7 = 43.5%
    assert!(
        (trial_eval.trial_boost_pct_by_uid[&2] - 43.5).abs() < 1e-4,
        "審判基底 40% + 烙印位 1197(+5%×0.7) 應為 43.5%，實際 {}",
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

    // 4. 確認冥王烙印槽位候選清單將「至臻冥王天賦點」置頂且涵蓋全部 55 條至臻烙印
    let (_, brand_opts) = tli_assistant::slates::allowed_talents_for_slot(
        SlateKind::PlutoTrial,
        tli_assistant::slates::GodKind::Might,
        0,
        2,
    );
    assert!(
        brand_opts.first().map(|t| t.id.starts_with("pluto_brand_")).unwrap_or(false),
        "冥王烙印槽位第一筆應為至臻冥王天賦點 (pluto_brand_*)，避免被前 150 筆視窗截斷"
    );
    let sup_cnt = brand_opts.iter().filter(|t| t.id.starts_with("pluto_brand_")).count();
    assert_eq!(sup_cnt, 55, "應完整收錄並顯示全部 55 條至臻冥王天賦點");
    let (_, fixed_opts) = tli_assistant::slates::allowed_talents_for_slot(
        SlateKind::PlutoTrial,
        tli_assistant::slates::GodKind::Might,
        0,
        0,
    );
    assert!(
        fixed_opts
            .first()
            .map(|t| t.id.starts_with("pluto_brand_") && t.text.contains("至臻冥王"))
            .unwrap_or(false),
        "冥王固定天賦槽位也應置頂並包含全部至臻冥王天賦點"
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
    // 法術激進（TLIDB 官方：額外 +7% 施速與額外 +7% 法術傷害、+7% 位移冷卻；× 1.30 效果 = 額外 +9.1% More）
    assert!(
        (res.buckets.effective_speed - ctx.main_skill.base_speed * 1.091).abs() < 1e-2,
        "法術激進 +30% 效果應提供額外 +9.1% 施速 (More)，實際 {:.3}",
        res.buckets.effective_speed
    );
    assert!(
        (res.buckets.more_factor - 1.091).abs() < 1e-3,
        "法術激進 +30% 效果應提供額外 +9.1% 法術傷害 (More)，實際 ×{:.4}",
        res.buckets.more_factor
    );
    // 技能範圍 300% × 60% = 180%，受上限 +100% 裁切（法術激進為 More 不進 Inc 桶）
    assert!(
        (res.buckets.total_inc_pct - 100.0).abs() < 1e-2,
        "範圍上限應為 +100% Inc，實際 {:.2}%",
        res.buckets.total_inc_pct
    );
    // 20 級膽怯詛咒（TLIDB 官方：20 + 19*1 = +39% 承受傷害）
    assert!(
        (res.buckets.taken_factor - 1.39).abs() < 1e-3,
        "20 級膽怯自動詛咒應使敵人承受傷害 ×1.39，實際 ×{:.3}",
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

    // 攻擊激進（TLIDB 官方：額外 +5% 攻速與額外 +5% 攻擊傷害、+10% 移動速度；× 1.30 效果 = 額外 +6.5% More、+13% 移速）
    let mut atk_ctx = BuildContext::blank();
    atk_ctx.main_skill.name = "旋風斬".to_string();
    atk_ctx.main_skill.is_spell = false;
    atk_ctx.main_skill.base_flat_min = 100.0;
    atk_ctx.main_skill.base_flat_max = 100.0;
    atk_ctx.custom_mods_text = "擁有攻擊激進\n+30% 攻擊激進效果".to_string();
    let atk_res = calculate_build_dps(&atk_ctx, false);
    assert!(
        (atk_res.buckets.more_factor - 1.065).abs() < 1e-3,
        "攻擊激進 +30% 效果應提供額外 +6.5% 攻擊傷害 (More)，實際 ×{:.4}",
        atk_res.buckets.more_factor
    );
    assert!(
        (atk_res.buckets.effective_speed - atk_ctx.main_skill.base_speed * 1.065).abs() < 1e-2,
        "攻擊激進 +30% 效果應提供額外 +6.5% 攻擊速度 (More)，實際 {:.3}",
        atk_res.buckets.effective_speed
    );
    assert!(
        (atk_res.sheet.move_speed_inc_pct - 13.0).abs() < 1e-2,
        "攻擊激進 +30% 效果應提供 +13% 移動速度，實際 {:.2}%",
        atk_res.sheet.move_speed_inc_pct
    );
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

    // 2. 加劇 + 真實之焰（65% 加劇轉火焰擊中額外傷害）+ 持續傷害與收割子引擎（Q4：須主技能具持續標籤）
    let mut dot_ctx = base.clone();
    dot_ctx.main_skill.name = "烈焰之徑".to_string();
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
    // 加劇上限 100 × 1.5 = 150%；真實之焰 150% × 65% = +97.5% More；烈焰之徑含「持續」標籤再吃額外 +25% 持續傷害 → 1.975 × 1.25 = 2.46875
    assert!((res_dot.sheet.affliction_max_pct - 150.0).abs() < 1e-3);
    assert!(
        (res_dot.buckets.more_factor - (1.975 * 1.25)).abs() < 1e-2,
        "真實之焰 (×1.975) × 額外 +25% 持續傷害 (×1.25) 應為 ×2.4688，實際 ×{:.4}",
        res_dot.buckets.more_factor
    );
    assert!(
        res_dot.sheet.estimated_dot_dps > 0.0,
        "應輸出非零持續/異常 DPS 估算，實際 {}",
        res_dot.sheet.estimated_dot_dps
    );

    // 3. 哨衛 + 同頻共振（Q4：須主技能具哨衛/召喚標籤）
    let mut sentry_ctx = base.clone();
    sentry_ctx.main_skill.name = "聚焰之核".to_string();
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

#[test]
fn test_solid_river_auto_spell_burst_n_plus_1_dps() {
    // 1. 凝河達標（充能恢復速度 300% >= 250%）+ 迸發上限 5 => 單輪 5+1=6 發 / (2.0/3.0)s = 9.0 次/秒，直接取代手動施速算入總 DPS
    let mut ctx = BuildContext::blank();
    ctx.main_skill.name = "裂變火球".to_string();
    ctx.main_skill.is_spell = true;
    ctx.main_skill.base_flat_min = 100.0;
    ctx.main_skill.base_flat_max = 100.0;
    ctx.main_skill.base_speed = 1.5; // 手動施速 1.5/s
    ctx.custom_mods_text = [
        "法術迸發上限 +5",
        "+200% 法術迸發充能速度",
        "迸發充能恢復速度不低於基礎值的 250% 時，法術迸發充能達到上限對 25 米內最近的敵人觸發核心技能，並嘗試激活核心法術技能的法術迸發",
    ]
    .join("\n");

    let res = calculate_build_dps(&ctx, false);
    assert_eq!(res.sheet.spell_burst_max, 5);
    assert!(
        (res.sheet.spell_burst_casts_per_sec - 9.0).abs() < 1e-2,
        "迸發 5（單輪 6 發）在 300% 充能速度（0.667s）下應為 9.0 次/秒，實際 {:.3}",
        res.sheet.spell_burst_casts_per_sec
    );
    assert!(
        (res.buckets.effective_speed - 9.0).abs() < 1e-2,
        "凝河達標時有效施放頻率應取代手動施速成為 9.0 次/秒，實際 {:.3}",
        res.buckets.effective_speed
    );
    assert!(
        (res.estimated_dps - res.avg_hit * 9.0).abs() < 0.5,
        "總 DPS 應等於 單發均傷 × 9.0，實際 {:.2} vs {:.2}",
        res.estimated_dps,
        res.avg_hit * 9.0
    );

    // 2. 充能速度提升至 +400%（總 500%，0.4s 回滿）=> 單輪 6 發 / 0.4s = 15.0 次/秒，DPS 成比例提升
    let mut faster = ctx.clone();
    faster.custom_mods_text = [
        "法術迸發上限 +5",
        "+400% 法術迸發充能速度",
        "迸發充能恢復速度不低於基礎值的 250% 時，法術迸發充能達到上限對 25 米內最近的敵人觸發核心技能，並嘗試激活核心法術技能的法術迸發",
    ]
    .join("\n");
    let res_fast = calculate_build_dps(&faster, false);
    assert!(
        (res_fast.buckets.effective_speed - 15.0).abs() < 1e-2,
        "500% 充能速度應為 15.0 次/秒，實際 {:.3}",
        res_fast.buckets.effective_speed
    );
    assert!(
        res_fast.estimated_dps > res.estimated_dps * 1.65,
        "充能越快總 DPS 應直接同比放大 (15/9 = 1.667x)，實際 {:.2} vs {:.2}",
        res_fast.estimated_dps,
        res.estimated_dps
    );

    // 3. 未達凝河 250% 門檻（僅 +100% = 200%）時，不啟動自動迸發，維持手動施速 1.5/s
    let mut under = ctx.clone();
    under.custom_mods_text = [
        "法術迸發上限 +5",
        "+100% 法術迸發充能速度",
        "迸發充能恢復速度不低於基礎值的 250% 時，法術迸發充能達到上限對 25 米內最近的敵人觸發核心技能，並嘗試激活核心法術技能的法術迸發",
    ]
    .join("\n");
    let res_under = calculate_build_dps(&under, false);
    assert!(
        (res_under.buckets.effective_speed - 1.5).abs() < 1e-2,
        "未達 250% 門檻不應觸發凝河自動迸發，應維持手動施速 1.5/s，實際 {:.3}",
        res_under.buckets.effective_speed
    );
}

#[test]
fn test_incoming_damage_conversion_erosion_to_elem_and_ehp() {
    use tli_assistant::models::{EquipmentItem, GearKind, GearSlot, ParsedAffix, VerificationStatus};

    // 1. 驗證數值前置寫法與「隨機一種元素」解析
    let p1 = parse_affix_line("60% 受到的腐蝕傷害轉化為冰冷傷害", 0.95, 0.85);
    assert_eq!(p1.bucket, DamageBucket::IncomingDamageConversion);
    assert_eq!(p1.stat_id.as_deref(), Some("inconv_erosion_to_cold"));
    assert_eq!(p1.values, vec![60.0]);

    let p2 = parse_affix_line("27% 受到的腐蝕傷害轉化為隨機一種元素傷害", 0.95, 0.85);
    assert_eq!(p2.bucket, DamageBucket::IncomingDamageConversion);
    assert_eq!(p2.stat_id.as_deref(), Some("inconv_erosion_to_elem"));
    assert_eq!(p2.values, vec![27.0]);

    // 2. 100% 腐蝕轉冰冷（含舊版存檔 Unclassified 即時重解析）=> 腐蝕 EHP 與最大承傷應等於冰冷（無視 0% 腐蝕抗性）
    let mut ctx = BuildContext::blank();
    ctx.defense.max_life = 5000.0;
    ctx.defense.cold_res_pct = 75.0;
    ctx.defense.erosion_res_pct = 0.0;
    ctx.custom_mods_text = "+15% 冰冷抗性上限\n40% 受到的腐蝕傷害轉化為冰冷傷害".to_string();
    // 模擬舊版 tli_build.json 快取為 Unclassified 的裝備詞條
    let mut chest = EquipmentItem {
        id: "test_chest_conv".to_string(),
        slot: GearSlot::Chest,
        name: "測試胸甲".to_string(),
        icon_url: String::new(),
        kind: GearKind::Crafted,
        is_two_handed: false,
        base_type: "胸甲".to_string(),
        corroded: false,
        req_level: 86,
        base_stats: String::new(),
        structured_affixes: vec![],
        affixes: vec![],
    };
    chest.affixes.push(ParsedAffix {
        raw_text: "60% 受到的腐蝕傷害轉化為冰冷傷害".to_string(),
        stat_id: None,
        bucket: DamageBucket::Unclassified,
        values: vec![],
        confidence: 0.95,
        verification_status: VerificationStatus::Unverified,
        notes: Some("legacy".to_string()),
    });
    ctx.equipped.insert(GearSlot::Chest, chest);

    let res = calculate_build_dps(&ctx, false);
    assert!(
        (res.survival.ehp_erosion - res.survival.ehp_cold).abs() < 1.0,
        "100% 腐蝕轉冰冷後，腐蝕 EHP ({}) 應完全等於冰冷 EHP ({})",
        res.survival.ehp_erosion,
        res.survival.ehp_cold
    );
    assert!(
        res.sheet.incoming_conv_summary.iter().any(|s| s.contains("腐蝕承傷轉化 100.0%")),
        "EHP 面板摘要應顯示腐蝕承傷轉化 100.0%，實際：{:?}",
        res.sheet.incoming_conv_summary
    );
}

#[test]
fn test_pluto_trial_skill_level_threshold_and_brand_penalty() {
    use tli_assistant::slates::{evaluate_slate_board, PlacedSlate, SlateBoard, SlateKind};

    // 案例 A：烙印位僅放 1235 (+10%×0.7 = +7%) => 總 +47.0% (<50%)，+1 法術技能等級維持 +1
    let mut b_47 = SlateBoard::default();
    let mut t1 = PlacedSlate::new(1, SlateKind::PlutoTrial, 1, 1);
    t1.talent_ids[2] = Some("pluto_brand_sup_1235".to_string());
    t1.talent_ids[3] = Some("pluto_brand_sup_1205".to_string());
    t1.talent_ids[4] = Some("pluto_brand_sup_1206".to_string());
    let mut s1 = PlacedSlate::new(2, SlateKind::CornerOfDivinity, 2, 1);
    s1.talent_ids[0] = Some("leg_knowledge_436".to_string()); // +1 法術技能等級
    b_47.slates.push(t1);
    b_47.slates.push(s1);
    let e47 = evaluate_slate_board(&b_47);
    assert!((e47.trial_boost_pct_by_uid[&2] - 47.0).abs() < 1e-4);
    let entry47 = e47.active_entries.iter().find(|e| e.source_slate_uid == 2).unwrap();
    assert!(entry47.display_text.contains("實得 +1"), "47% 應實得 +1，實際：{}", entry47.display_text);

    // 案例 B：烙印位放 1197 (+3.5%) + 1235 (+7%) => 總 +50.5% (>=50%)，+1 法術技能等級實得 +2
    let mut b_505 = b_47.clone();
    b_505.slates[0].talent_ids[3] = Some("pluto_brand_sup_1197".to_string());
    let e505 = evaluate_slate_board(&b_505);
    assert!((e505.trial_boost_pct_by_uid[&2] - 50.5).abs() < 1e-4);
    let entry505 = e505.active_entries.iter().find(|e| e.source_slate_uid == 2).unwrap();
    assert!(entry505.display_text.contains("實得 +2"), "50.5% 應實得 +2，實際：{}", entry505.display_text);
}

#[test]
fn test_pluto_brand_1207_spell_level_crit_scaling_multi_clause_and_cap() {
    use tli_assistant::slates::{PlacedSlate, SlateKind};

    // 1. 放固定槽位 (slot 0, scale=1.0) + 12 級法術技能等級 => 最多疊加 10 層 => +50 基礎暴擊值 & +100% 暴擊值
    let mut ctx = BuildContext::blank();
    ctx.main_skill.name = "裂變火球".to_string();
    ctx.main_skill.is_spell = true;
    ctx.main_skill.base_flat_min = 100.0;
    ctx.main_skill.base_flat_max = 100.0;
    ctx.custom_mods_text = "+12 法術技能等級".to_string();
    let base_res = calculate_build_dps(&ctx, false);

    let mut trial = PlacedSlate::new(1, SlateKind::PlutoTrial, 1, 1);
    trial.talent_ids[0] = Some("pluto_brand_sup_1207".to_string());
    ctx.slate_board.slates.push(trial);
    let fixed_res = calculate_build_dps(&ctx, false);

    assert!(
        ((fixed_res.buckets.base_crit_rating_sum - base_res.buckets.base_crit_rating_sum) - 50.0).abs() < 1e-2,
        "固定位 pluto_brand_sup_1207 滿 10 層應增加 +50 基礎法術暴擊值，實際 +{:.2}",
        fixed_res.buckets.base_crit_rating_sum - base_res.buckets.base_crit_rating_sum
    );
    assert!(
        ((fixed_res.buckets.crit_rating_inc_pct - base_res.buckets.crit_rating_inc_pct) - 100.0).abs() < 1e-2,
        "固定位 pluto_brand_sup_1207 滿 10 層應增加 +100% 法術暴擊值，實際 +{:.2}%",
        fixed_res.buckets.crit_rating_inc_pct - base_res.buckets.crit_rating_inc_pct
    );

    // 2. 改放審判烙印位 (slot 2, scale=0.70) => 滿 10 層 × 0.70 => +35 基礎暴擊值 & +70% 暴擊值
    ctx.slate_board.slates[0].talent_ids[0] = None;
    ctx.slate_board.slates[0].talent_ids[2] = Some("pluto_brand_sup_1207".to_string());
    let brand_res = calculate_build_dps(&ctx, false);
    assert!(
        ((brand_res.buckets.base_crit_rating_sum - base_res.buckets.base_crit_rating_sum) - 35.0).abs() < 1e-2,
        "烙印位 pluto_brand_sup_1207 (-30%) 應增加 +35 基礎法術暴擊值，實際 +{:.2}",
        brand_res.buckets.base_crit_rating_sum - base_res.buckets.base_crit_rating_sum
    );
    assert!(
        ((brand_res.buckets.crit_rating_inc_pct - base_res.buckets.crit_rating_inc_pct) - 70.0).abs() < 1e-2,
        "烙印位 pluto_brand_sup_1207 (-30%) 應增加 +70% 法術暴擊值，實際 +{:.2}%",
        brand_res.buckets.crit_rating_inc_pct - base_res.buckets.crit_rating_inc_pct
    );
}

#[test]
fn test_enemy_res_and_compound_penetration_never_pollute_player_res() {
    // 1. 「12米內敵人元素抗性 +20%」應作用於敵人（等效穿透 -20%），絕不可計入角色自身抗性
    let enemy_plus = parse_affix_line("12米內敵人元素抗性 +20%", 1.0, 0.85);
    assert_eq!(enemy_plus.bucket, DamageBucket::Penetration);
    assert_eq!(enemy_plus.stat_id.as_deref(), Some("pen_elem"));
    assert_eq!(enemy_plus.values, vec![-20.0]);

    let enemy_minus = parse_affix_line("12米內敵人元素抗性 -20%", 1.0, 0.85);
    assert_eq!(enemy_minus.bucket, DamageBucket::Penetration);
    assert_eq!(enemy_minus.stat_id.as_deref(), Some("pen_elem"));
    assert_eq!(enemy_minus.values, vec![20.0]);

    // 2. 「+26% 元素和腐蝕抗性穿透」應解析為全元素+腐蝕穿透 (pen_all +26%)，絕不可變為角色自身抗性
    let pen_both = parse_affix_line("+26% 元素和腐蝕抗性穿透", 1.0, 0.85);
    assert_eq!(pen_both.bucket, DamageBucket::Penetration);
    assert_eq!(pen_both.stat_id.as_deref(), Some("pen_all"));
    assert_eq!(pen_both.values, vec![26.0]);

    // 3. 實戰 DPS 與面板抗性驗證（包含舊存檔誤存為 Resistance 的相容導正）
    let mut ctx = BuildContext::blank();
    ctx.main_skill.name = "裂變火球".to_string();
    ctx.main_skill.is_spell = true;
    ctx.main_skill.base_flat_min = 100.0;
    ctx.main_skill.base_flat_max = 100.0;
    ctx.custom_mods_text = "12米內敵人元素抗性 +20%\n+26% 元素和腐蝕抗性穿透".to_string();
    let res = calculate_build_dps(&ctx, false);

    // 角色自身四抗必須完全不受這兩條詞綴影響（皆為 0%）
    assert!(
        res.sheet.fire_res_pct.abs() < 1e-4
            && res.sheet.cold_res_pct.abs() < 1e-4
            && res.sheet.lightning_res_pct.abs() < 1e-4
            && res.sheet.erosion_res_pct.abs() < 1e-4,
        "敵人抗性與抗性穿透絕不可計入角色自身抗性，實際 火/冰/電/蝕 = {:.1}/{:.1}/{:.1}/{:.1}",
        res.sheet.fire_res_pct,
        res.sheet.cold_res_pct,
        res.sheet.lightning_res_pct,
        res.sheet.erosion_res_pct
    );
    // 敵人抗性 +20% (-20% 穿透) + 26% 穿透 = 淨 +6% 穿透
    assert!(
        (res.buckets.total_penetration_pct - 6.0).abs() < 1e-2,
        "敵抗 +20%(-20%穿透) 與 +26% 穿透應合計淨穿透 +6%，實際 {:.2}%",
        res.buckets.total_penetration_pct
    );

    // 4. 韌性滴露（Lv.20 官方：+15% 物理轉隨機元素 + +4% 元素抗性上限，受靈藥效果縮放）
    let mut dew_ctx = BuildContext::blank();
    dew_ctx.main_skill.name = "裂變火球".to_string();
    dew_ctx.main_skill.is_spell = true;
    dew_ctx.defense.max_life = 5000.0;
    dew_ctx.custom_mods_text = "+90% 元素抗性\n+100% 靈藥效果".to_string();
    let mut dew_skill = SkillLinkSlot::empty(false);
    dew_skill.name = "韌性滴露".to_string();
    dew_skill.enabled = true;
    dew_ctx.active_skills.push(dew_skill);
    let dew_res = calculate_build_dps(&dew_ctx, false);
    assert!(
        dew_res
            .sheet
            .incoming_conv_summary
            .iter()
            .any(|s| s.contains("物理") && (s.contains("30.0%") || s.contains("30%"))),
        "韌性滴露 (+100% 靈藥效果) 應產生 30% 物理轉隨機元素，實際：{:?}",
        dew_res.sheet.incoming_conv_summary
    );
}

#[test]
fn test_pactspirit_resistance_and_cjk_space_affixes() {
    // 1. 驗證 TLIDB 爬取詞綴的中文字間多餘空白自動正規化（元素 抗性 / 元素 傷害 / 傷害穿透 X% 元素 抗性）
    let p_res1 = parse_affix_line("+2.5% 元素 抗性", 0.96, 0.85);
    assert_eq!(p_res1.bucket, DamageBucket::Resistance);
    assert_eq!(p_res1.stat_id.as_deref(), Some("resistance_elem"));
    assert_eq!(p_res1.values, vec![2.5]);

    let p_res2 = parse_affix_line("+5% 元素 抗性", 0.96, 0.85);
    assert_eq!(p_res2.bucket, DamageBucket::Resistance);
    assert_eq!(p_res2.stat_id.as_deref(), Some("resistance_elem"));
    assert_eq!(p_res2.values, vec![5.0]);

    let p_pen = parse_affix_line("傷害穿透 4% 元素 抗性", 0.96, 0.85);
    assert_eq!(p_pen.bucket, DamageBucket::Penetration);
    assert_eq!(p_pen.stat_id.as_deref(), Some("pen_elem"));
    assert_eq!(p_pen.values, vec![4.0]);

    let p_inc = parse_affix_line("+12% 元素 傷害", 0.96, 0.85);
    assert_eq!(p_inc.bucket, DamageBucket::IncreasedDamage);
    assert_eq!(p_inc.values, vec![12.0]);

    // 2. 實戰裝備「永恆維繫者」(Preserver_of_Eternity)：環節點含 2×「+2.5% 元素 抗性」+ 1×「+5% 元素 抗性」= +10% 元素抗性
    let mut ctx = BuildContext::blank();
    ctx.pact_board.sectors[0].pact_slug = Some("Preserver_of_Eternity".to_string());
    ctx.pact_board.sectors[0].level = 6;
    let res = calculate_build_dps(&ctx, false);
    assert!(
        (res.sheet.fire_res_pct - 10.0).abs() < 1e-4
            && (res.sheet.cold_res_pct - 10.0).abs() < 1e-4
            && (res.sheet.lightning_res_pct - 10.0).abs() < 1e-4,
        "永恆維繫者抗性天賦點應提供 +10% 火/冰/電抗性，實際 火/冰/電 = {:.1}/{:.1}/{:.1}",
        res.sheet.fire_res_pct,
        res.sheet.cold_res_pct,
        res.sheet.lightning_res_pct
    );
}

#[test]
fn test_lucky_and_thrice_lucky_exact_expected_value() {
    let make_ctx = |mods: &str| {
        let mut ctx = BuildContext::blank();
        ctx.main_skill.name = "閃電鏈".to_string();
        ctx.main_skill.is_spell = true;
        ctx.main_skill.base_flat_min = 10.0;
        ctx.main_skill.base_flat_max = 110.0; // 普通均傷 E1 = 60.0
        ctx.custom_mods_text = mods.to_string();
        ctx
    };

    let base = calculate_build_dps(&make_ctx(""), false);
    assert!((base.sheet.lucky_damage_mult - 1.0).abs() < 1e-6);

    // 1. 傷害幸運：E2 = (10 + 2*110) / 3 = 230/3 => mult = 230 / 180
    let lucky = calculate_build_dps(&make_ctx("傷害幸運"), false);
    let expected_lucky_mult = (2.0 * (10.0 + 2.0 * 110.0)) / (3.0 * (10.0 + 110.0));
    assert!(lucky.sheet.lucky_damage && !lucky.sheet.very_lucky_damage);
    assert!(
        (lucky.sheet.lucky_damage_mult - expected_lucky_mult).abs() < 1e-5,
        "傷害幸運精確倍率應為 {:.5}，實際 {:.5}",
        expected_lucky_mult,
        lucky.sheet.lucky_damage_mult
    );
    assert!((lucky.avg_hit - base.avg_hit * expected_lucky_mult).abs() < 1e-2);

    // 2. [三生有幸] 傷害非常幸運：E3 = (10 + 3*110) / 4 = 85.0 => mult = 85 / 60
    let very_lucky = calculate_build_dps(&make_ctx("[三生有幸] 傷害非常幸運"), false);
    let expected_vl_mult = (10.0 + 3.0 * 110.0) / (2.0 * (10.0 + 110.0));
    assert!(very_lucky.sheet.lucky_damage && very_lucky.sheet.very_lucky_damage);
    assert!(
        (very_lucky.sheet.lucky_damage_mult - expected_vl_mult).abs() < 1e-5,
        "三生有幸精確倍率應為 {:.5}，實際 {:.5}",
        expected_vl_mult,
        very_lucky.sheet.lucky_damage_mult
    );
    assert!((very_lucky.avg_hit - base.avg_hit * expected_vl_mult).abs() < 1e-2);

    // 3. 官方抵銷規則：非常幸運 + 不幸 → 幸運；幸運 + 不幸 → 普通
    let vl_cancel = calculate_build_dps(&make_ctx("[三生有幸] 傷害非常幸運\n傷害不幸"), false);
    assert!(vl_cancel.sheet.lucky_damage && !vl_cancel.sheet.very_lucky_damage);
    assert!((vl_cancel.sheet.lucky_damage_mult - expected_lucky_mult).abs() < 1e-5);

    let l_cancel = calculate_build_dps(&make_ctx("傷害幸運\n傷害不幸"), false);
    assert!(!l_cancel.sheet.lucky_damage && !l_cancel.sheet.very_lucky_damage);
    assert!((l_cancel.sheet.lucky_damage_mult - 1.0).abs() < 1e-6);
}

#[test]
fn test_noble_and_sublime_star_tier_scaling() {
    // 1. 純星級額外傷害（5★ = +20%）：1★~5★ 對應 +4% / +8% / +12% / +16% / +20%
    for star in 1u32..=5 {
        let expected = (star as f64) * 4.0;
        let actual = SupportGem::scale_star_more_pct(20.0, star);
        assert!(
            (actual - expected).abs() < 1e-6,
            "{}★ 應為 +{:.1}%，實際 {:.1}%",
            star,
            expected,
            actual
        );
    }

    // 2. 靈視飛彈：震盪（華貴）5★ = 1.20 × 1.24 = +48.8%；1★ = 1.04 × 1.24 = +29.0%
    assert!((SupportGem::scale_star_more_pct(48.8, 5) - 48.8).abs() < 0.05);
    assert!((SupportGem::scale_star_more_pct(48.8, 1) - 29.0).abs() < 0.05);

    // 3. 靈視飛彈：放射（崇高）5★ = 1.20 × 0.745 = -10.6%；1★ = 1.04 × 0.745 = -22.5%
    assert!((SupportGem::scale_star_more_pct(-10.6, 5) - (-10.6)).abs() < 0.05);
    assert!((SupportGem::scale_star_more_pct(-10.6, 1) - (-22.5)).abs() < 0.05);

    // 4. 舊版存檔 level=20 自動視為滿星 5★ 並顯示 5★ 標籤
    let legacy_noble = SupportGem {
        name: "靈視飛彈：震盪（華貴）".to_string(),
        icon_url: String::new(),
        level: 20,
        more_pct: 48.8,
        category: SupportCategory::Noble,
        desc: String::new(),
    };
    assert!(legacy_noble.is_star_tier());
    assert_eq!(legacy_noble.effective_stars(), 5);
    assert_eq!(legacy_noble.tier_label(), "5★");
}

#[test]
fn test_law_of_greed_cap_and_character_level_life_mana_energy() {
    use tli_assistant::models::{EquipmentItem, GearKind, GearSlot, ParsedAffix, VerificationStatus};
    use tli_assistant::ocr::parse_affix_block;

    // 1. 不軌律「每有 1 層法術迸發上限， +60% 投射物速度，最多 +240%」不可被 expand_affix_lines 截斷
    let parsed = parse_affix_block("每有 1 層法術迸發上限， +60% 投射物速度，最多 +240%", 1.0, 0.85);
    assert_eq!(parsed.len(), 1, "不軌律上限詞綴不應被切分成兩條：{:?}", parsed);
    assert!(parsed[0].raw_text.contains("最多 +240%"));

    // 2. 5 層法術迸發上限下，60% × 5 = 300% 必須被裁切在上限 +240%（含舊版存檔已截斷的相容拼接）
    let mut ctx = BuildContext::blank();
    ctx.main_skill.name = "靈視飛彈".to_string();
    ctx.main_skill.is_spell = true;
    ctx.custom_mods_text = "法術迸發上限 +5".to_string();
    ctx.equipped.insert(
        GearSlot::Necklace,
        EquipmentItem {
            id: "test_law_of_greed".to_string(),
            name: "不軌律".to_string(),
            slot: GearSlot::Necklace,
            icon_url: String::new(),
            kind: GearKind::Legendary,
            is_two_handed: false,
            base_type: "項鍊".to_string(),
            corroded: true,
            req_level: 86,
            base_stats: String::new(),
            structured_affixes: vec![],
            affixes: vec![
                ParsedAffix {
                    raw_text: "每有 1 層法術迸發上限， +60% 投射物速度，最多".to_string(),
                    stat_id: None,
                    bucket: DamageBucket::Unclassified,
                    values: vec![],
                    confidence: 1.0,
                    verification_status: VerificationStatus::Verified,
                    notes: None,
                },
                ParsedAffix {
                    raw_text: "+240%".to_string(),
                    stat_id: None,
                    bucket: DamageBucket::Unclassified,
                    values: vec![],
                    confidence: 1.0,
                    verification_status: VerificationStatus::Verified,
                    notes: None,
                },
            ],
        },
    );
    let res = calculate_build_dps(&ctx, false);
    assert!(
        (res.sheet.proj_speed_inc_pct - 240.0).abs() < 1e-3,
        "不軌律 5 層應裁切在上限 +240%，實際 {:.1}%",
        res.sheet.proj_speed_inc_pct
    );

    // 3. 角色等級預設 Lv.95：基礎生命 = 50 + 13×94 = 1272、基礎魔力 = 40 + 5×94 = 510、能量上限 = 526
    assert_eq!(ctx.hero.effective_character_level(), 95);
    assert!((res.sheet.max_life - 1272.0).abs() < 1.0, "Lv.95 基礎生命應為 1272，實際 {}", res.sheet.max_life);
    assert!((res.sheet.max_mana - 510.0).abs() < 1.0, "Lv.95 基礎魔力應為 510，實際 {}", res.sheet.max_mana);
    assert_eq!(res.sheet.energy_max, 526);

    // 4. 調整角色等級至 Lv.100：基礎生命 = 1337、基礎魔力 = 535、能量上限 = 531
    ctx.hero.character_level = 100;
    let res100 = calculate_build_dps(&ctx, false);
    assert!((res100.sheet.max_life - 1337.0).abs() < 1.0, "Lv.100 基礎生命應為 1337，實際 {}", res100.sheet.max_life);
    assert!((res100.sheet.max_mana - 535.0).abs() < 1.0, "Lv.100 基礎魔力應為 535，實際 {}", res100.sheet.max_mana);
    assert_eq!(res100.sheet.energy_max, 531);
}

#[test]
fn test_energy_slot_costs_and_lich_fixed_mana_multiplier() {
    let make_sup = |name: &str| {
        Some(SupportGem {
            name: name.to_string(),
            icon_url: String::new(),
            level: 20,
            more_pct: 0.0,
            category: SupportCategory::NormalActive,
            desc: String::new(),
        })
    };

    // 1. 能量消耗：技能本體 0，輔助格 1–5 依序 0 / 10 / 15 / 50 / 100
    let mut ctx = BuildContext::blank();
    ctx.hero.character_level = 100;
    let mut act5 = SkillLinkSlot::empty(false);
    act5.name = "靈視飛彈".to_string();
    act5.supports = [
        make_sup("A"),
        make_sup("B"),
        make_sup("C"),
        make_sup("D"),
        make_sup("E"),
    ]; // 0+10+15+50+100 = 175
    let mut act1 = SkillLinkSlot::empty(false);
    act1.name = "蠍尾針凝萃".to_string();
    act1.supports[0] = make_sup("A"); // 0
    let mut act0 = SkillLinkSlot::empty(false);
    act0.name = "模組：哥布林祭司".to_string(); // 0
    ctx.active_skills = vec![act5, act1, act0];

    let mut pas3 = SkillLinkSlot::empty(true);
    pas3.name = "精密 元素抵抗".to_string(); // base_seal_pct = 50%
    pas3.enabled = true;
    pas3.supports = [make_sup("多則能成"), make_sup("律己"), make_sup("節流"), None, None]; // 0+10+15 = 25
    ctx.passive_skills = vec![pas3];

    let base_res = calculate_build_dps(&ctx, false);
    assert_eq!(base_res.sheet.energy_max, 531);
    assert_eq!(base_res.sheet.energy_used, 175 + 0 + 0 + 25);

    // 2. 獨闢蹊徑（+4 輔助技能等級 + 輔助技能魔力倍率固定為 95%）：
    //    律己 Lv.20->24 (+8%->+10%)、節流 Lv.20->24 (+10%->+12%)，局部封印補償 1.18 -> 1.22，再乘 0.95^3
    let base_seal = base_res.sheet.aura_statuses[0].actual_seal_pct;
    assert!(base_seal > 0.0);

    let mut ctx_95 = ctx.clone();
    ctx_95.custom_mods_text = "+4 輔助技能等級\n輔助技能魔力倍率固定為 95%".to_string();
    let res_95 = calculate_build_dps(&ctx_95, false);
    let expected_95 = (50.0 / 1.22) * 0.95_f64.powi(3);
    assert!(
        (res_95.sheet.aura_statuses[0].actual_seal_pct - expected_95).abs() < 1e-3,
        "獨闢蹊徑 (+4 輔助等級 + 95% × 3 輔助) 應為 {:.3}%，實際 {:.3}%",
        expected_95,
        res_95.sheet.aura_statuses[0].actual_seal_pct
    );

    // 3. 巫妖的悼言（輔助技能魔力倍率固定為 88%）：3 顆輔助 => 實際魔力封印 × 0.88^3
    let mut ctx_88 = ctx.clone();
    ctx_88.custom_mods_text = "巫妖的悼言：輔助技能魔力倍率固定為 88%".to_string();
    let res_88 = calculate_build_dps(&ctx_88, false);
    let expected_88 = base_seal * 0.88_f64.powi(3);
    assert!(
        (res_88.sheet.aura_statuses[0].actual_seal_pct - expected_88).abs() < 1e-3,
        "巫妖的悼言 88% × 3 輔助應為 {:.3}%，實際 {:.3}%",
        expected_88,
        res_88.sheet.aura_statuses[0].actual_seal_pct
    );

    // 4. 蠍尾針凝萃 Lv.20 (+100% 靈藥效果 => m=2.0)：+72% 投射物速度、+40% 攻擊與施法速度、+30% 移動速度
    let mut sc_ctx = BuildContext::blank();
    sc_ctx.main_skill.name = "靈視飛彈".to_string();
    sc_ctx.main_skill.is_spell = true;
    sc_ctx.custom_mods_text = "+100% 靈藥效果".to_string();
    let mut sc = SkillLinkSlot::empty(false);
    sc.name = "蠍尾針凝萃".to_string();
    sc.level = 20;
    sc_ctx.active_skills.push(sc);
    let sc_res = calculate_build_dps(&sc_ctx, false);
    assert!(
        (sc_res.sheet.proj_speed_inc_pct - 72.0).abs() < 1e-2,
        "蠍尾針凝萃 Lv.20 ×2 應提供 +72% 投射物速度，實際 {:.1}%",
        sc_res.sheet.proj_speed_inc_pct
    );
    assert!(
        (sc_res.sheet.move_speed_inc_pct - 30.0).abs() < 1e-2,
        "蠍尾針凝萃 Lv.20 ×2 應提供 +30% 移動速度，實際 {:.1}%",
        sc_res.sheet.move_speed_inc_pct
    );
}

#[test]
fn test_modular_skills_tags_icons_affixes_and_supports() {
    use tli_assistant::assets::SKILL_FILTER_TAGS;
    use tli_assistant::tlidb_skills::{
        find_modular_affix, resolve_skill_icon_url, FULL_ACTIVE_SKILLS, FULL_SUPPORT_SKILLS,
        MODULAR_AFFIX_POOL,
    };

    // 1. 快選標籤清單包含「模組化」
    assert!(SKILL_FILTER_TAGS.contains(&"模組化"));

    // 2. 全部 18 個模組化技能皆有「模組化」標籤與有效官方圖示網址
    let modular_skills: Vec<_> = FULL_ACTIVE_SKILLS
        .iter()
        .filter(|s| s.name.starts_with("模組："))
        .collect();
    assert_eq!(modular_skills.len(), 18, "應收錄全部 18 個模組化技能");
    for s in &modular_skills {
        assert!(s.tags.contains("模組化"), "{} 應具備模組化標籤", s.name);
        let url = resolve_skill_icon_url(s.icon_url);
        assert!(
            url.starts_with("https://") && url.ends_with(".webp"),
            "{} 圖示網址解析異常: {}",
            s.name,
            url
        );
    }

    // 3. 隨機模組詞綴池共 27 項（17 協定 + 10 程式）且全部可查詢
    assert_eq!(MODULAR_AFFIX_POOL.len(), 27);
    assert!(find_modular_affix("投射協定").is_some());
    assert!(find_modular_affix("靈巧協定").is_some());
    assert!(find_modular_affix("增傷程式：物理").is_some());

    // 4. 模組化專屬華貴（3）與崇高（4）輔助皆標記 target_skill = "模組化"
    let mod_supports: Vec<_> = FULL_SUPPORT_SKILLS
        .iter()
        .filter(|s| s.target_skill == "模組化")
        .collect();
    assert_eq!(mod_supports.len(), 7, "應包含 3 華貴 + 4 崇高共 7 個模組化專屬輔助");

    // 5. 模組化技能協定詞綴（投射協定 +45% 投速、抵抗協定 +10% 元抗、範圍協定 +60% 範圍）與解耦（崇高）計入玩家面板
    let mut ctx = BuildContext::blank();
    ctx.main_skill.name = "靈視飛彈".to_string();
    ctx.main_skill.is_spell = true;
    ctx.main_skill.base_flat_min = 100.0;
    ctx.main_skill.base_flat_max = 100.0;
    let mut mslot = SkillLinkSlot::empty(false);
    mslot.name = "模組：哥布林祭司".to_string();
    mslot.modular_affixes = vec![
        "投射協定".to_string(),
        "抵抗協定".to_string(),
        "範圍協定".to_string(),
    ];
    mslot.supports[4] = Some(SupportGem {
        name: "模組化：解耦（崇高）".to_string(),
        icon_url: String::new(),
        level: 5,
        more_pct: -98.8,
        category: SupportCategory::Sublime,
        desc: String::new(),
    });
    ctx.active_skills.push(mslot);

    let res = calculate_build_dps(&ctx, false);
    assert!(
        (res.sheet.proj_speed_inc_pct - 45.0).abs() < 1e-2,
        "投射協定應提供玩家 +45% 投射物速度，實際 {:.1}%",
        res.sheet.proj_speed_inc_pct
    );
    assert!(
        (res.sheet.skill_area_pct - 60.0).abs() < 1e-2,
        "範圍協定應提供玩家 +60% 技能範圍，實際 {:.1}%",
        res.sheet.skill_area_pct
    );
    assert!(
        res.buckets.more_factor > 1.029,
        "模組化：解耦（崇高）應提供召喚者額外 +3% 傷害，實際 ×{:.4}",
        res.buckets.more_factor
    );
}

use tli_assistant::models::{GearAffixEntry, GearAffixSection};
use tli_assistant::ocr::parse_affix_block;

fn make_structured_gear(
    slot: GearSlot,
    name: &str,
    base_stats: &str,
    lines: &[(&str, GearAffixSection)],
) -> EquipmentItem {
    let mut structured = Vec::new();
    let mut affixes = Vec::new();
    for (txt, sec) in lines {
        let entry = GearAffixEntry {
            section: *sec,
            tier: if *sec == GearAffixSection::TowerSequence {
                "初階序列".to_string()
            } else {
                "T0".to_string()
            },
            lib: String::new(),
            normal_template: txt.to_string(),
            corroded_template: String::new(),
            is_corroded: false,
            values: Vec::new(),
            family_idx: None,
        };
        let calc = entry.calc_text();
        for mut a in parse_affix_block(&calc, 1.0, 0.85) {
            a.verification_status = VerificationStatus::Verified;
            affixes.push(a);
        }
        structured.push(entry);
    }
    EquipmentItem {
        id: format!("test_{}", name),
        slot,
        name: name.to_string(),
        base_type: "手槍".to_string(),
        kind: GearKind::Crafted,
        is_two_handed: false,
        icon_url: String::new(),
        req_level: 86,
        corroded: false,
        base_stats: base_stats.to_string(),
        affixes,
        structured_affixes: structured,
    }
}

#[test]
fn test_towering_presence_weapon_damage_conspire_and_together_no_double_count() {
    let pistol_base = "178 - 178 物理傷害\n500 暴擊值\n1.5 攻擊速度";
    let main_w = make_structured_gear(
        GearSlot::WeaponMain,
        "止戰之徒的短槍",
        pistol_base,
        &[
            ("+130% 該裝備物理傷害", GearAffixSection::Prefix),
            ("該裝備附加 49 - 59 點物理傷害", GearAffixSection::Prefix),
        ],
    );
    let off_w = make_structured_gear(
        GearSlot::WeaponOff,
        "止戰之徒的短槍(副)",
        pistol_base,
        &[
            ("+100% 該裝備物理傷害", GearAffixSection::Prefix),
            ("該裝備附加 49 - 59 點物理傷害", GearAffixSection::Prefix),
        ],
    );

    // 1. 僅主手 + 盛氣凌人：驗證本地點傷與本地%物理不重複計入全域
    let mut ctx = BuildContext::blank();
    ctx.main_skill.name = "靈視飛彈".to_string();
    ctx.main_skill.is_spell = true;
    ctx.main_skill.base_flat_min = 100.0;
    ctx.main_skill.base_flat_max = 100.0;
    ctx.main_skill.added_damage_effectiveness = 1.0;
    ctx.equipped.insert(GearSlot::WeaponMain, main_w.clone());
    ctx.custom_mods_text = "盛氣凌人".to_string();

    let res_main = calculate_build_dps(&ctx, false);
    // 主手武器均值 = (178 + 54) * (1 + 1.30) = 533.6
    assert!(
        (res_main.buckets.added_flat_avg - 533.6).abs() < 0.5,
        "主手盛氣凌人附加點傷應為 533.6（不可重複計入本地 54 點傷），實際 {:.2}",
        res_main.buckets.added_flat_avg
    );
    assert!(
        res_main.buckets.total_inc_pct.abs() < 1e-3,
        "武器本地 +130% 該裝備物理傷害不應洩漏到全域 Inc，實際 {:.2}%",
        res_main.buckets.total_inc_pct
    );

    // 2. 雙持 + 群魔之手（額外 +50% 副手武器基礎傷害 + 合謀）+ 刀鋒行者·合力（60% 至最終）+ 高塔序列（額外 +10% 主手武器傷害）
    let mut main_w_tower = main_w;
    main_w_tower.structured_affixes.push(GearAffixEntry {
        section: GearAffixSection::TowerSequence,
        tier: "初階序列".to_string(),
        lib: String::new(),
        normal_template: "額外 +10% 主手武器傷害".to_string(),
        corroded_template: String::new(),
        is_corroded: false,
        values: Vec::new(),
        family_idx: None,
    });
    ctx.equipped.insert(GearSlot::WeaponMain, main_w_tower);
    ctx.equipped.insert(GearSlot::WeaponOff, off_w);
    ctx.equipped.insert(
        GearSlot::Gloves,
        make_structured_gear(
            GearSlot::Gloves,
            "群魔之手",
            "",
            &[
                ("額外 +50% 副手武器基礎傷害", GearAffixSection::Base),
                ("合謀", GearAffixSection::Base),
            ],
        ),
    );
    ctx.custom_mods_text =
        "盛氣凌人\n【刀鋒行者·合力】雙持時，副手武器不參與攻擊；附加 60% 副手武器傷害至主手武器最終傷害"
            .to_string();

    let res_dual = calculate_build_dps(&ctx, false);
    // 副手 = (178 + 54) * 2.0 * 1.5 = 696.0
    // 合謀併入主手基礎點傷池再吃主手本地 +130% = (232.0 + 696.0) * 2.30 = 2134.4
    // 高塔序列主手額外 +10% = 2134.4 * 1.10 = 2347.84
    // 合力 +60% 副手至最終 = 2347.84 + 696.0 * 0.60 = 2765.44
    assert!(
        (res_dual.buckets.added_flat_avg - 2765.44).abs() < 0.6,
        "雙持合謀+高塔+合力後盛氣凌人附加點傷應為 2765.44，實際 {:.2}",
        res_dual.buckets.added_flat_avg
    );
    assert!(
        res_dual.buckets.total_inc_pct.abs() < 1e-3,
        "雙持本地武器%物理傷害不應洩漏到全域 Inc，實際 {:.2}%",
        res_dual.buckets.total_inc_pct
    );
}

#[test]
fn test_weapon_local_crit_rating_and_attack_speed_with_fiend_hands() {
    let pistol_base = "178 - 178 物理傷害\n500 暴擊值\n1.5 攻擊速度";
    let main_w = make_structured_gear(
        GearSlot::WeaponMain,
        "止戰之徒的短槍",
        pistol_base,
        &[
            ("+64% 該裝備攻擊暴擊值", GearAffixSection::Suffix),
            ("+80% 該裝備物理傷害；-20% 該裝備攻擊暴擊值", GearAffixSection::TowerSequence),
            ("+20% 該裝備攻擊速度", GearAffixSection::Suffix),
        ],
    );

    // 1. 法術 + 盛氣凌人：主手本地暴擊值 = 500 * (1 + 0.64 - 0.20) = 720，75% 轉移 = +540 -> 基礎暴擊值 1040
    let mut spell_ctx = BuildContext::blank();
    spell_ctx.main_skill.name = "靈視飛彈".to_string();
    spell_ctx.main_skill.is_spell = true;
    spell_ctx.main_skill.base_flat_min = 100.0;
    spell_ctx.main_skill.base_flat_max = 100.0;
    spell_ctx.equipped.insert(GearSlot::WeaponMain, main_w.clone());
    spell_ctx.custom_mods_text = "盛氣凌人".to_string();

    let r1 = calculate_build_dps(&spell_ctx, false);
    assert!(
        (r1.buckets.base_crit_rating_sum - 1040.0).abs() < 0.5,
        "盛氣凌人應將主手暴擊值 720 的 75% (+540) 加至法術基礎 500 = 1040，實際 {:.2}",
        r1.buckets.base_crit_rating_sum
    );
    assert!(
        r1.buckets.crit_rating_inc_pct.abs() < 1e-3,
        "本地該裝備攻擊暴擊值不應重複計入全域暴擊值%，實際 {:.2}%",
        r1.buckets.crit_rating_inc_pct
    );

    // 加上群魔之手 +32% 主手武器暴擊值 -> 720 * 1.32 = 950.4，75% = 712.8 -> 基礎暴擊值 1212.8
    spell_ctx.equipped.insert(
        GearSlot::Gloves,
        make_structured_gear(
            GearSlot::Gloves,
            "群魔之手",
            "",
            &[("+32% 主手武器暴擊值", GearAffixSection::Base)],
        ),
    );
    let r1b = calculate_build_dps(&spell_ctx, false);
    assert!(
        (r1b.buckets.base_crit_rating_sum - 1212.8).abs() < 0.6,
        "含群魔之手 +32% 主手武器暴擊值後基礎暴擊值應為 1212.8，實際 {:.2}",
        r1b.buckets.base_crit_rating_sum
    );

    // 2. 攻擊技能：本地 +20% 該裝備攻擊速度 -> 1.5 * 1.2 = 1.80，且不重複計入全域攻速%
    let mut atk_ctx = BuildContext::blank();
    atk_ctx.main_skill.name = "烈焰斬".to_string();
    atk_ctx.main_skill.is_spell = false;
    atk_ctx.main_skill.base_flat_min = 100.0;
    atk_ctx.main_skill.base_flat_max = 100.0;
    atk_ctx.main_skill.base_speed = 1.0;
    atk_ctx.equipped.insert(GearSlot::WeaponMain, main_w);

    let r2 = calculate_build_dps(&atk_ctx, false);
    assert!(
        (r2.buckets.effective_speed - 1.80).abs() < 1e-3,
        "攻擊技能應使用本地縮放後武器攻速 1.80，實際 {:.3}",
        r2.buckets.effective_speed
    );
    assert!(
        r2.buckets.total_speed_inc_pct.abs() < 1e-3,
        "本地該裝備攻擊速度不應重複計入全域攻速%，實際 {:.2}%",
        r2.buckets.total_speed_inc_pct
    );

    // 加上群魔之手「武器攻擊速度固定為 1.35」覆寫本地攻速
    atk_ctx.equipped.insert(
        GearSlot::Gloves,
        make_structured_gear(
            GearSlot::Gloves,
            "群魔之手",
            "",
            &[("武器攻擊速度固定為 1.35", GearAffixSection::Base)],
        ),
    );
    let r3 = calculate_build_dps(&atk_ctx, false);
    assert!(
        (r3.buckets.effective_speed - 1.35).abs() < 1e-3,
        "武器攻擊速度固定為 1.35 應正確覆寫本地攻速，實際 {:.3}",
        r3.buckets.effective_speed
    );
}

#[test]
fn test_granted_supports_tower_sequence_and_skill_level_rules() {
    let pistol_base = "178 - 178 物理傷害\n500 暴擊值\n1.5 攻擊速度";
    let main_w = make_structured_gear(
        GearSlot::WeaponMain,
        "止戰之徒的短槍",
        pistol_base,
        &[
            ("核心技能被 10 等級的疾風投射輔助", GearAffixSection::Base),
            ("核心技能被 25 級的散射輔助", GearAffixSection::TowerSequence),
            ("額外 +8% 主手武器傷害", GearAffixSection::TowerSequence),
        ],
    );
    let off_w = make_structured_gear(
        GearSlot::WeaponOff,
        "止戰之徒的短槍(副)",
        pistol_base,
        &[("核心技能被 10 級的速決輔助", GearAffixSection::Base)],
    );

    let mut ctx = BuildContext::blank();
    ctx.main_skill.name = "靈視飛彈".to_string();
    ctx.main_skill.is_spell = true;
    ctx.main_skill.base_flat_min = 100.0;
    ctx.main_skill.base_flat_max = 100.0;
    ctx.equipped.insert(GearSlot::WeaponMain, main_w);
    ctx.equipped.insert(GearSlot::WeaponOff, off_w);
    ctx.custom_mods_text = "+4 所有技能等級\n你擁有 20 級精密 法術增幅".to_string();

    let res = calculate_build_dps(&ctx, false);

    // 1. 確認三個賦予輔助技能都在 granted_supports 內且吃到 +4 所有技能等級
    let gale = res
        .granted_supports
        .iter()
        .find(|g| g.name == "疾風投射")
        .expect("應偵測到賦予輔助：疾風投射");
    assert_eq!(gale.base_level, 10);
    assert_eq!(gale.effective_level, 14);

    let quick = res
        .granted_supports
        .iter()
        .find(|g| g.name == "速決")
        .expect("應偵測到賦予輔助：速決");
    assert_eq!(quick.base_level, 10);
    assert_eq!(quick.effective_level, 14);

    let split = res
        .granted_supports
        .iter()
        .find(|g| g.name == "散射")
        .expect("應偵測到高塔序列賦予輔助：散射");
    assert_eq!(split.base_level, 25);
    assert_eq!(split.effective_level, 29);

    // 2. 驗證速決的 MoreSpeed 與疾風投射的投射物速度確實生效
    assert!(
        res.buckets.speed_more_factor > 1.15,
        "速決輔助應提供 More 攻擊和施法速度，實際 ×{:.3}",
        res.buckets.speed_more_factor
    );
    assert!(
        res.sheet.proj_speed_inc_pct > 15.0,
        "疾風投射輔助應提供投射物速度，實際 +{:.1}%",
        res.sheet.proj_speed_inc_pct
    );

    // 3. 驗證「你擁有 20 級精密 法術增幅」維持固定 Lv.20，不受 +4 所有技能等級影響
    let granted_aura = res
        .sheet
        .aura_statuses
        .iter()
        .find(|a| a.name.contains("精密 法術增幅"))
        .expect("應偵測到裝備賦予光環：精密 法術增幅");
    assert_eq!(granted_aura.base_level, 20);
    assert_eq!(granted_aura.level_bonus, 0);
    assert_eq!(granted_aura.effective_level, 20);

    // 4. 再加上 +6 投射物技能等級：疾風投射與散射（皆具投射物標籤）再升 6 級，速決不變，且 DPS 提升
    ctx.custom_mods_text
        .push_str("\n+6 投射物技能等級");
    let res_more_lv = calculate_build_dps(&ctx, false);
    let gale2 = res_more_lv
        .granted_supports
        .iter()
        .find(|g| g.name == "疾風投射")
        .unwrap();
    assert_eq!(gale2.effective_level, 20, "疾風投射應再吃 +6 投射物技能等級變成 Lv.20");
    let split2 = res_more_lv
        .granted_supports
        .iter()
        .find(|g| g.name == "散射")
        .unwrap();
    assert_eq!(split2.effective_level, 35, "散射應再吃 +6 投射物技能等級變成 Lv.35");
    assert!(
        res_more_lv.estimated_dps > res.estimated_dps,
        "提高賦予輔助技能等級應提升總 DPS ({:.2} -> {:.2})",
        res.estimated_dps,
        res_more_lv.estimated_dps
    );
}

#[test]
fn test_effective_weapon_panel_cross_slot_bonuses() {
    use tli_assistant::calculator::compute_effective_weapon_panel;

    let pistol_base = "178 - 178 物理傷害\n500 暴擊值\n1.5 攻擊速度";
    let main_w = make_structured_gear(
        GearSlot::WeaponMain,
        "止戰之徒的短槍",
        pistol_base,
        &[
            ("+130% 該裝備物理傷害", GearAffixSection::Prefix),
            ("該裝備附加 49 - 59 點物理傷害", GearAffixSection::Prefix),
            ("+64% 該裝備攻擊暴擊值", GearAffixSection::Suffix),
            ("額外 +10% 主手武器傷害", GearAffixSection::TowerSequence),
        ],
    );
    let off_w = make_structured_gear(
        GearSlot::WeaponOff,
        "止戰之徒的短槍(副)",
        pistol_base,
        &[
            ("+100% 該裝備物理傷害", GearAffixSection::Prefix),
            ("該裝備附加 49 - 59 點物理傷害", GearAffixSection::Prefix),
        ],
    );

    let mut ctx = BuildContext::blank();
    ctx.equipped.insert(GearSlot::WeaponMain, main_w.clone());
    ctx.equipped.insert(GearSlot::WeaponOff, off_w.clone());
    ctx.equipped.insert(
        GearSlot::Gloves,
        make_structured_gear(
            GearSlot::Gloves,
            "群魔之手",
            "",
            &[
                ("額外 +50% 副手武器基礎傷害", GearAffixSection::Base),
                ("合謀", GearAffixSection::Base),
                ("+32% 主手武器暴擊值", GearAffixSection::Base),
                ("武器攻擊速度固定為 1.35", GearAffixSection::Base),
            ],
        ),
    );
    ctx.custom_mods_text =
        "【刀鋒行者·合力】雙持時，副手武器不參與攻擊；附加 60% 副手武器傷害至主手武器最終傷害"
            .to_string();

    // 1. 主手面板應顯示：((232.0 + 合謀 696.0) × 2.30) × 1.10 + 合力 417.6 = 2765.44
    let main_panel = compute_effective_weapon_panel(&ctx, GearSlot::WeaponMain, &main_w);
    let main_local_avg = (main_panel.local_dmg[0].0 + main_panel.local_dmg[0].1) * 0.5;
    let main_final_avg = (main_panel.final_dmg[0].0 + main_panel.final_dmg[0].1) * 0.5;
    assert!((main_local_avg - 533.6).abs() < 0.5, "主手本地均傷應為 533.6，實際 {:.2}", main_local_avg);
    assert!((main_final_avg - 2765.44).abs() < 0.6, "主手最終均傷應為 2765.44，實際 {:.2}", main_final_avg);
    // 主手暴擊值 = 500 * 1.64 * 1.32 = 1082.4
    assert!((main_panel.final_crit_rating - 1082.4).abs() < 0.5, "主手最終暴擊值應為 1082.4，實際 {:.2}", main_panel.final_crit_rating);
    assert_eq!(main_panel.final_attack_speed, Some(1.35));
    assert!(main_panel.active_modifiers.iter().any(|m| m.contains("合謀")));
    assert!(main_panel.active_modifiers.iter().any(|m| m.contains("合力")));

    // 2. 副手面板應顯示：本地 464.0 × 1.50（群魔之手副手基礎傷害 +50%）= 696.0
    let off_panel = compute_effective_weapon_panel(&ctx, GearSlot::WeaponOff, &off_w);
    let off_final_avg = (off_panel.final_dmg[0].0 + off_panel.final_dmg[0].1) * 0.5;
    assert!((off_final_avg - 696.0).abs() < 0.5, "副手最終均傷應為 696.0，實際 {:.2}", off_final_avg);
}

#[test]
fn test_dual_kismet_wraith_and_audit() {
    use tli_assistant::pacts::evaluate_pact_board;
    use tli_assistant::tlidb_pacts::{DestinyType, DESTINY_DEFS};

    // 1. 驗證「附加25%非腐蝕傷害的腐蝕傷害」正確解析為 gain_non_erosion_to_erosion
    let parsed = parse_affix_line("附加25%非腐蝕傷害的腐蝕傷害", 0.96, 0.85);
    assert_eq!(parsed.bucket, DamageBucket::GainAsExtra);
    assert_eq!(parsed.stat_id.as_deref(), Some("gain_non_erosion_to_erosion"));
    assert_eq!(parsed.values, vec![25.0]);

    // 2. 實戰裝備一對「雙生天命：伥鬼」到天命盤，對比純火焰法術 DPS 應增加 25%（在同抗性無穿透基準下）
    let mut base_ctx = BuildContext::blank();
    base_ctx.main_skill.name = "裂變火球".to_string();
    base_ctx.main_skill.is_spell = true;
    base_ctx.main_skill.base_flat_min = 100.0;
    base_ctx.main_skill.base_flat_max = 100.0;
    base_ctx.custom_mods_text = "附加 100 - 100 點火焰傷害".to_string();
    let base_res = calculate_build_dps(&base_ctx, false);

    let mut wraith_ctx = base_ctx.clone();
    wraith_ctx.pact_board.sectors[0].ring_overrides[2] = Some("dual_kismet_wraith".to_string());
    wraith_ctx.pact_board.sectors[1].ring_overrides[2] = Some("dual_kismet_wraith".to_string());
    let eval = evaluate_pact_board(&wraith_ctx.pact_board);
    assert!(
        eval.effects.iter().any(|e| e.active && e.title.contains("倀鬼")),
        "成對安裝雙生天命：倀鬼應標記為 active"
    );
    let wraith_res = calculate_build_dps(&wraith_ctx, false);
    assert!(
        wraith_res.estimated_dps > base_res.estimated_dps * 1.24,
        "雙生天命：伥鬼應額外附加 25% 非腐蝕傷害為腐蝕傷害，實際 DPS {:.2} vs 基準 {:.2}",
        wraith_res.estimated_dps,
        base_res.estimated_dps
    );

    // 3. 盤點全部 54 個雙生天命的解析狀況（供報告與後續補齊）
    let mut fully_parsed = Vec::new();
    let mut partially_parsed = Vec::new();
    let mut unclassified = Vec::new();
    for d in DESTINY_DEFS.iter().filter(|d| d.destiny_type == DestinyType::DualKismet) {
        let clean = d
            .affix_text
            .replace("如果契約板上存在兩個該天命，啟動以下效果：\n", "")
            .replace("如果契約板上存在兩個該天命，啟動以下效果：", "");
        let affixes = tli_assistant::ocr::parse_affix_block(&clean, 0.96, 0.85);
        let ok_cnt = affixes
            .iter()
            .filter(|a| a.bucket != DamageBucket::Unclassified)
            .count();
        let bad_cnt = affixes
            .iter()
            .filter(|a| a.bucket == DamageBucket::Unclassified)
            .count();
        if bad_cnt == 0 && ok_cnt > 0 {
            fully_parsed.push(d.name);
        } else if ok_cnt > 0 {
            partially_parsed.push(d.name);
        } else {
            unclassified.push(d.name);
        }
    }
    println!(
        "DualKismet audit: total={}, full={}, partial={}, unclassified={}",
        fully_parsed.len() + partially_parsed.len() + unclassified.len(),
        fully_parsed.len(),
        partially_parsed.len(),
        unclassified.len()
    );
    println!("FULL: {:?}", fully_parsed);
    println!("PARTIAL: {:?}", partially_parsed);
    println!("UNCLASSIFIED: {:?}", unclassified);
}

#[test]
fn test_follower_rarity_slot_rules_and_catalog() {
    use std::collections::HashSet;
    use tli_assistant::tlidb_followers::{
        FollowerArchetype, FollowerRarity, FollowerSetup, FOLLOWER_LETTERS,
    };

    // 確認稀有度槽位上限：普通 0 / 魔法 1 / 稀有・卓越・至臻 2（不含 1 格固有專屬技能）
    assert_eq!(FollowerRarity::Normal.max_installable_slots(), 0);
    assert_eq!(FollowerRarity::Magic.max_installable_slots(), 1);
    assert_eq!(FollowerRarity::Rare.max_installable_slots(), 2);
    assert_eq!(FollowerRarity::Exalted.max_installable_slots(), 2);
    assert_eq!(FollowerRarity::Supreme.max_installable_slots(), 2);
    assert_eq!(FollowerRarity::Exalted.label(), "卓越");

    // 確認 4 基礎 + 12 至臻（每原型各 3 位）且 ID 唯一
    let mut ids = HashSet::new();
    for entry in FOLLOWER_LETTERS {
        assert!(ids.insert(entry.id), "重複的引薦信 ID: {}", entry.id);
    }
    assert_eq!(FOLLOWER_LETTERS.iter().filter(|e| !e.is_supreme).count(), 4);
    assert_eq!(FOLLOWER_LETTERS.iter().filter(|e| e.is_supreme).count(), 12);
    for &arch in FollowerArchetype::all() {
        let count = FOLLOWER_LETTERS
            .iter()
            .filter(|e| e.is_supreme && e.archetype == arch)
            .count();
        assert_eq!(count, 3, "原型 {:?} 至臻稱號應為 3 位", arch);
    }

    // 切換至基礎引薦信並降階為普通，槽位應正確鎖定為 0
    let mut setup = FollowerSetup::default();
    let base_wolf = FOLLOWER_LETTERS
        .iter()
        .find(|e| e.id == "base_lone_wolf")
        .unwrap();
    setup.apply_letter(base_wolf);
    setup.rarity = FollowerRarity::Normal;
    assert_eq!(setup.unlocked_installable_slots(), 0);
    setup.rarity = FollowerRarity::Magic;
    assert_eq!(setup.unlocked_installable_slots(), 1);
}

#[test]
fn test_follower_affix_subject_isolation() {
    use tli_assistant::tlidb_followers::{
        audit_follower_affixes, classify_follower_affix, AffixScope, FollowerSetup,
    };

    assert_eq!(
        classify_follower_affix("施放該技能後，繳械自身 6 秒；被繳械時，追隨者 +50% 施法速度"),
        AffixScope::FollowerOnly
    );
    assert_eq!(
        classify_follower_affix("該技能 +150% 技能範圍"),
        AffixScope::FollowerOnly
    );
    assert_eq!(
        classify_follower_affix("你和友軍擁有法術激進"),
        AffixScope::PlayerOrAlly
    );
    assert_eq!(
        classify_follower_affix("追隨者和玩家 +20% 戰吼技能的效果"),
        AffixScope::PlayerOrAlly
    );
    assert_eq!(
        classify_follower_affix("每隔 10 秒，對敵人施加狼爪印記，使其額外 +25% 受到的物理傷害"),
        AffixScope::PlayerOrAlly
    );

    let mut setup = FollowerSetup::default();
    setup.enabled = true;
    setup.custom_affix_text = "追隨者 +100% 技能範圍\n玩家額外 +12% 傷害".to_string();
    let audit = audit_follower_affixes(&setup);
    assert!(audit
        .blocked_follower_only
        .iter()
        .any(|l| l.contains("追隨者 +100% 技能範圍")));
    assert!(audit
        .allowed_for_player
        .iter()
        .any(|l| l.contains("玩家額外 +12% 傷害")));
}

#[test]
fn test_build_context_deserializes_legacy_without_follower() {
    let default_ctx = BuildContext::default();
    let mut val = serde_json::to_value(&default_ctx).unwrap();
    val.as_object_mut().unwrap().remove("follower");
    let loaded: BuildContext = serde_json::from_value(val).expect("舊存檔不含 follower 欄位時應可正常還原");
    assert!(!loaded.follower.enabled);
    assert_eq!(loaded.follower.rarity, tli_assistant::tlidb_followers::FollowerRarity::Supreme);
}

#[test]
fn test_follower_icons_and_tartarus_skill_catalogs() {
    use std::collections::HashSet;
    use tli_assistant::tlidb_followers::{
        find_skill_icon_by_name, follower_icon_bytes, FollowerArchetype, ORIGIN_TARTARUS_SKILLS,
        TARTARUS_SKILLS,
    };

    assert_eq!(TARTARUS_SKILLS.len(), 27, "塔羅斯主動技能應完整收錄 27 種");
    assert_eq!(
        ORIGIN_TARTARUS_SKILLS.len(),
        18,
        "始源塔羅斯主動技能應完整收錄 18 種"
    );

    let mut seen_icons = HashSet::new();
    for &arch in FollowerArchetype::all() {
        let icon = arch.icon_file();
        assert!(
            follower_icon_bytes(icon).is_some_and(|b| !b.is_empty()),
            "原型 {:?} 頭像圖示 {} 缺失",
            arch,
            icon
        );
        seen_icons.insert(icon);
    }
    for entry in TARTARUS_SKILLS.iter().chain(ORIGIN_TARTARUS_SKILLS.iter()) {
        assert!(
            follower_icon_bytes(entry.icon_file).is_some_and(|b| !b.is_empty()),
            "技能 {} 圖示 {} 缺失",
            entry.name,
            entry.icon_file
        );
        seen_icons.insert(entry.icon_file);
    }
    assert_eq!(seen_icons.len(), 49, "合計應內嵌 4 + 27 + 18 = 49 張官方圖示");
    assert_eq!(
        find_skill_icon_by_name("塔羅斯：狂猛戰吼Ⅲ"),
        Some("UI_Skill_WildCry_mercenary_Icon_128.webp")
    );
    assert_eq!(
        find_skill_icon_by_name("始源塔羅斯：秘法陣Ⅱ"),
        Some("UI_Skill_SoulStealArea_mercenary_Fuwen_Icon_128.webp")
    );
}

#[test]
fn test_realm_beyond_reach_constellations_and_ailment_immune() {
    use tli_assistant::models::GearKind;

    // 1. 驗證「免疫異常狀態」與「免疫元素異常狀態」皆正確解析為 +100% 異常狀態免疫
    let p1 = parse_affix_line("免疫異常狀態", 0.95, 0.85);
    assert_eq!(p1.bucket, DamageBucket::AilmentAvoidPct);
    assert_eq!(p1.values, vec![100.0]);
    let p2 = parse_affix_line("免疫元素異常狀態", 0.95, 0.85);
    assert_eq!(p2.bucket, DamageBucket::AilmentAvoidPct);
    assert_eq!(p2.values, vec![100.0]);

    // 2. 建立前人未抵之境（武仙座，門檻 8 層）+ 侵蝕傳奇裝輔助函式
    let make_corroded_leg = |slot: GearSlot, name: &str, lines: &[(&str, bool)]| {
        let mut structured = Vec::new();
        let mut affixes = Vec::new();
        for (txt, is_corr) in lines {
            structured.push(GearAffixEntry {
                section: GearAffixSection::Legendary,
                tier: String::new(),
                lib: "傳奇".to_string(),
                normal_template: (*txt).to_string(),
                corroded_template: if *is_corr { (*txt).to_string() } else { String::new() },
                is_corroded: *is_corr,
                values: vec![],
                family_idx: None,
            });
            affixes.extend(parse_affix_block(txt, 0.95, 0.85));
        }
        EquipmentItem {
            id: format!("test_{:?}", slot),
            name: name.to_string(),
            slot,
            icon_url: String::new(),
            kind: GearKind::Legendary,
            is_two_handed: false,
            base_type: "測試傳奇".to_string(),
            corroded: lines.iter().any(|(_, c)| *c),
            req_level: 86,
            base_stats: String::new(),
            structured_affixes: structured,
            affixes,
        }
    };

    let mut ctx = BuildContext::blank();
    ctx.main_skill.name = "碎冰刺擊".to_string();
    ctx.main_skill.is_spell = false;
    ctx.main_skill.base_flat_min = 100.0;
    ctx.main_skill.base_flat_max = 100.0;
    ctx.equipped.insert(
        GearSlot::Necklace,
        make_corroded_leg(
            GearSlot::Necklace,
            "前人未抵之境",
            &[
                ("+1 全部技能等級", true),
                ("免疫異常狀態", true),
                ("裝備的傳奇裝備中每包含 1 條侵蝕詞綴，獲得 1 層武仙座；至少擁有 8 層武仙座時，獲得武仙座星耀", false),
            ],
        ),
    );
    // 只有 2 條侵蝕詞綴（未達 8 層門檻）→ 不觸發武仙座星耀，但免疫異常狀態仍應為 100%
    let r_low = calculate_build_dps(&ctx, false);
    assert!((r_low.sheet.ailment_avoid_pct - 100.0).abs() < 1e-2);
    assert!(
        !r_low.sources.more.iter().any(|s| s.source.contains("武仙座星耀")),
        "僅 2 層武仙座不應觸發武仙座星耀"
    );

    // 補滿另外 3 件各含 2 條侵蝕詞的傳奇裝（合計 8 條 → 8 層武仙座，達門檻觸發武仙座星耀）
    for (slot, name) in [
        (GearSlot::Gloves, "暴君的鐵腕"),
        (GearSlot::Belt, "生息代償"),
        (GearSlot::Boots, "獨行者之靴"),
    ] {
        ctx.equipped.insert(
            slot,
            make_corroded_leg(slot, name, &[("+10 智慧", true), ("+10 智慧", true)]),
        );
    }
    let r_high = calculate_build_dps(&ctx, false);
    assert!(
        r_high.sources.more.iter().any(|s| s.source.contains("武仙座星耀:公牛之怒")),
        "達 8 層武仙座後應觸發武仙座星耀並納入公牛之怒等激發增傷"
    );
    assert!(
        r_high.estimated_dps > r_low.estimated_dps * 1.25,
        "武仙座星耀應顯著提升 DPS ({:.2} vs {:.2})",
        r_high.estimated_dps,
        r_low.estimated_dps
    );

    // 3. 驗證 SupportLevelBonuses 標籤加成快照：+1 全部（項鍊）+ 15 輔助 + 4 攻擊 → 碾壓 +20、精密 封印轉化 +16
    ctx.custom_mods_text = "+15 輔助技能等級\n+4 攻擊技能等級".to_string();
    let r_sup = calculate_build_dps(&ctx, false);
    let (crush_bonus, _) = r_sup.sheet.support_lv_bonuses.bonus_for_support_name("碾壓");
    let (seal_bonus, _) = r_sup.sheet.support_lv_bonuses.bonus_for_support_name("精密 封印轉化");
    assert_eq!(crush_bonus, 20, "碾壓（攻擊+輔助）應吃 +1全部 +15輔助 +4攻擊 = +20");
    assert_eq!(seal_bonus, 16, "精密 封印轉化（輔助）應吃 +1全部 +15輔助 = +16");
}

#[test]
fn test_effects_status_defense_lexicon_and_isolation() {
    use tli_assistant::effects::catalog::{classify_status_text, extract_status_effects, StatusMatchOutcome};
    use tli_assistant::effects::{ConditionEvalState, StatusDefenseSystem, StatusKind};

    // 1. 無標點黏連：「免疫冰結免疫減速」「免疫致盲免疫癱瘓」
    let e_glue = extract_status_effects("免疫冰結免疫減速", "溯寒者的鳴泣");
    let sys_glue = StatusDefenseSystem::evaluate(&e_glue, &ConditionEvalState::default(), 0.0);
    assert!(sys_glue.player_state(StatusKind::Frostbite).immune);
    assert_eq!(
        sys_glue.player_state(StatusKind::Frostbite).effective_receive_chance_pct(),
        0.0
    );
    assert!(sys_glue.player_state(StatusKind::Slow).immune);
    assert!(!sys_glue.player_state(StatusKind::Ignite).immune);

    // 2. 頓號／和／與列舉：「免疫創傷、點燃和凋零」「免疫癱瘓與減速」
    let mut e_list = extract_status_effects("免疫創傷、點燃和凋零", "雙重宿命");
    e_list.extend(extract_status_effects("免疫癱瘓與減速", "至臻冥王"));
    let sys_list = StatusDefenseSystem::evaluate(&e_list, &ConditionEvalState::default(), 0.0);
    for k in [
        StatusKind::Trauma,
        StatusKind::Ignite,
        StatusKind::Wilt,
        StatusKind::Paralysis,
        StatusKind::Slow,
    ] {
        assert!(sys_list.player_state(k).immune, "應免疫 {:?}", k);
    }

    // 3. 主體隔離：敵人與召喚物絕不可誤套玩家
    let mut e_iso = extract_status_effects("受到地面持續傷害的敵人免疫異常狀態", "泥偶的斷指");
    e_iso.extend(extract_status_effects(
        "猛襲者的悼言：持雙手武器時，周圍 15 公尺內敵人受到 25 級膽怯詛咒，且免疫詛咒",
        "悼言",
    ));
    e_iso.extend(extract_status_effects(
        "被輔助技能的爆炸造成傷害時，使敵人額外 +35% 受到的點燃傷害，持續 4 秒",
        "燃燒射擊：縱火",
    ));
    e_iso.extend(extract_status_effects(
        "+18% 冰冷抗性 召喚物免疫冰冷傷害 召喚物免疫冰結和冰封",
        "[先知]",
    ));
    let sys_iso = StatusDefenseSystem::evaluate(&e_iso, &ConditionEvalState::default(), 0.0);
    assert!(
        StatusKind::ALL.iter().all(|k| !sys_iso.player_state(*k).immune),
        "敵人與召喚物免疫不可套用至玩家"
    );
    assert!(
        (sys_iso.player_state(StatusKind::Ignite).damage_taken_mult() - 1.0).abs() < 1e-6,
        "對敵人增傷不可增加玩家點燃承傷"
    );
    assert!(sys_iso.minion_state(StatusKind::Frostbite).immune);
    assert!(sys_iso.minion_state(StatusKind::Freeze).immune);

    // 4. 傷害免疫 vs 狀態免疫 vs 效果倍率
    let e_mem = extract_status_effects("免疫點燃傷害；-100% 受到點燃效果", "追憶");
    let sys_mem = StatusDefenseSystem::evaluate(&e_mem, &ConditionEvalState::default(), 0.0);
    let ign = sys_mem.player_state(StatusKind::Ignite);
    assert!(!ign.immune, "免疫點燃傷害不等同免疫點燃狀態");
    assert!(ign.damage_immune);
    assert_eq!(ign.damage_taken_mult(), 0.0);
    assert_eq!(ign.effect_mult(), 0.0);

    // 5. Inc vs More 承傷分離
    let mut e_dmg = extract_status_effects("額外 -50% 受到點燃傷害", "罪火之足");
    e_dmg.extend(extract_status_effects("-30% 受到創傷傷害", "契約"));
    e_dmg.extend(extract_status_effects("-30% 受到點燃傷害", "測試"));
    let sys_dmg = StatusDefenseSystem::evaluate(&e_dmg, &ConditionEvalState::default(), 0.0);
    // 點燃：(1 - 0.30) * (1 - 0.50) = 0.35
    assert!((sys_dmg.player_state(StatusKind::Ignite).damage_taken_mult() - 0.35).abs() < 1e-4);
    assert!((sys_dmg.player_state(StatusKind::Trauma).damage_taken_mult() - 0.70).abs() < 1e-4);

    // 6. 溢出避免元素異常（免疫補滿不得混入溢出值）
    let mut e_ovf = extract_status_effects("+80% 機率避免元素異常狀態", "裝備A");
    e_ovf.extend(extract_status_effects("+50% 機率避免元素異常狀態", "裝備B"));
    e_ovf.extend(extract_status_effects("免疫元素異常狀態", "裝備C"));
    let sys_ovf = StatusDefenseSystem::evaluate(&e_ovf, &ConditionEvalState::default(), 0.0);
    assert!((sys_ovf.elemental_avoid_uncapped_pct - 130.0).abs() < 1e-6);
    assert!((sys_ovf.elemental_avoid_overflow_pct - 30.0).abs() < 1e-6);
    assert!(sys_ovf.elemental_all_immune);
    assert!((sys_ovf.compat_ailment_avoid_pct() - 100.0).abs() < 1e-6);

    let e_imm_only = extract_status_effects("免疫元素異常狀態", "裝備C");
    let sys_imm_only = StatusDefenseSystem::evaluate(&e_imm_only, &ConditionEvalState::default(), 0.0);
    assert_eq!(sys_imm_only.elemental_avoid_overflow_pct, 0.0, "免疫不可產生假溢出");
    assert_eq!(sys_imm_only.compat_ailment_avoid_pct(), 100.0);

    // 7. 條件式狀態評估
    let mut e_cond = extract_status_effects("靈動祝福達到上限時，免疫麻痺", "測試鞋");
    e_cond.extend(extract_status_effects(
        "攻擊和法術格擋率不小於 50% 時， -50% 受到的癱瘓、虛弱、減速效果",
        "至臻冥王",
    ));
    e_cond.extend(extract_status_effects("至少擁有 10 層聚能祝福上限時，免疫冰結", "[先知]"));
    e_cond.extend(extract_status_effects("擁有戰意時，免疫創傷", "破曉"));

    let unmet = ConditionEvalState::default();
    let sys_unmet = StatusDefenseSystem::evaluate(&e_cond, &unmet, 0.0);
    assert!(!sys_unmet.player_state(StatusKind::Numbed).immune);
    assert!(!sys_unmet.player_state(StatusKind::Frostbite).immune);
    assert!(!sys_unmet.player_state(StatusKind::Trauma).immune);
    assert!((sys_unmet.player_state(StatusKind::Slow).effect_mult() - 1.0).abs() < 1e-6);
    assert!(!sys_unmet.inactive_notes.is_empty());

    let met = ConditionEvalState {
        agility_blessing_stacks: 4,
        agility_blessing_max: 4,
        focus_blessing_max: 10,
        has_fervor: true,
        attack_block_pct: 50.0,
        spell_block_pct: 55.0,
        ..Default::default()
    };
    let sys_met = StatusDefenseSystem::evaluate(&e_cond, &met, 0.0);
    assert!(sys_met.player_state(StatusKind::Numbed).immune);
    assert!(sys_met.player_state(StatusKind::Frostbite).immune);
    assert!(sys_met.player_state(StatusKind::Trauma).immune);
    assert!((sys_met.player_state(StatusKind::Paralysis).effect_mult() - 0.5).abs() < 1e-6);
    assert!((sys_met.player_state(StatusKind::Weakness).effect_mult() - 0.5).abs() < 1e-6);
    assert!((sys_met.player_state(StatusKind::Slow).effect_mult() - 0.5).abs() < 1e-6);

    // 8. 確認反作用力之虹標記為 IgnoredNonDefense（不靜默漏掉）
    assert!(matches!(
        classify_status_text(
            "[反作用力之虹] 每擁有 2% 溢出的避免元素異常機率，+0.7% 機率受到元素傷害時將元素抗性上限視為有效元素抗性",
            "復甦"
        ),
        StatusMatchOutcome::IgnoredNonDefense(_)
    ));
}

#[test]
fn test_effects_full_tlidb_status_coverage_guard() {
    use tli_assistant::effects::catalog::{classify_status_text, StatusMatchOutcome};

    let src_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let re = regex::Regex::new(
        r"(?:免疫(?:元素異常|異常狀態|控制類|詛咒|點燃|冰結|冰封|麻痺|創傷|凋零|減速|致盲|虛弱|癱瘓)|避免(?:元素異常|異常狀態|控制類|詛咒)|每有\s*1%\s*有效腐蝕抗性|受到.{0,14}(?:點燃|冰結|冰封|麻痺|創傷|凋零|減速|致盲|虛弱|癱瘓|控制類|詛咒|元素異常|異常狀態)(?:效果|傷害))",
    )
    .unwrap();
    let str_re = regex::Regex::new(r#""((?:[^"\\]|\\.)*)""#).unwrap();

    let mut checked = 0usize;
    let mut missed: Vec<String> = Vec::new();
    for entry in std::fs::read_dir(&src_dir).expect("read src dir") {
        let path = entry.unwrap().path();
        let fname = path.file_name().unwrap().to_string_lossy().to_string();
        if !fname.starts_with("tlidb_") || !fname.ends_with(".rs") {
            continue;
        }
        let content = std::fs::read_to_string(&path).unwrap();
        for (line_idx, line) in content.lines().enumerate() {
            if !re.is_match(line) {
                continue;
            }
            for caps in str_re.captures_iter(line) {
                let raw = caps[1].replace("\\n", "\n");
                if !re.is_match(&raw) {
                    continue;
                }
                checked += 1;
                if matches!(
                    classify_status_text(&raw, &fname),
                    StatusMatchOutcome::NotStatusRelated
                ) {
                    missed.push(format!("{}:{}: {}", fname, line_idx + 1, raw));
                }
            }
        }
    }
    assert!(checked >= 100, "預期掃描至少 100 條 TLIDB 異常條目，實際 {}", checked);
    assert!(
        missed.is_empty(),
        "以下 TLIDB 異常／控制狀態條目未被 effects::catalog 明確分類 ({} 條):\n{}",
        missed.len(),
        missed.join("\n")
    );
}

#[test]
fn test_blessing_fervor_domain_fixes_and_overrides() {
    use tli_assistant::effects::{BlessingSystem, FervorSystem, StatusKind};
    use tli_assistant::models::{ConditionBuff, ConditionResourceOverrides};

    // 1. 公正預言原文修正 + 與焚燒不完的世界獨立轉換加總
    let texts = vec![
        "獲得聚能祝福".to_string(),
        "獲得靈動祝福".to_string(),
        "獲得堅韌祝福".to_string(),
        "+2 堅韌祝福層數上限".to_string(),
        "+3 靈動祝福層數上限".to_string(),
        "對堅韌祝福的層數上限加成同樣作用於聚能祝福".to_string(),
        "對靈動或堅韌祝福上限加成的最大值同樣作用於聚能祝福上限".to_string(),
    ];
    let bs = BlessingSystem::evaluate(&texts, &ConditionResourceOverrides::default());
    // 聚能 = 4 (基礎) + 2 (焚燒不完的世界) + 3 (公正預言 max(3,2)) = 9
    assert_eq!(bs.tenacity.max_stacks, 6);
    assert_eq!(bs.agility.max_stacks, 7);
    assert_eq!(bs.focus.max_stacks, 9);
    assert_eq!(bs.focus.active_stacks, 9);

    // 2. 無產出手段時絕不憑空造滿層（即使傳入覆寫值也強制鎖定 0）
    let no_src = vec![
        "+2 聚能祝福層數上限".to_string(),
        "每擁有 1 層聚能祝福，+10% 傷害".to_string(),
        "靈動祝福達到上限時，免疫麻痺".to_string(),
    ];
    let ov_try = ConditionResourceOverrides {
        focus_blessing_stacks: Some(5),
        agility_blessing_stacks: Some(4),
        tenacity_blessing_stacks: Some(4),
        fervor_rating: Some(80.0),
    };
    let bs_none = BlessingSystem::evaluate(&no_src, &ov_try);
    assert!(!bs_none.focus.has_source);
    assert_eq!(bs_none.focus.active_stacks, 0);
    assert!(!bs_none.agility.has_source);
    assert_eq!(bs_none.agility.active_stacks, 0);
    let fs_none = FervorSystem::evaluate(&["擁有戰意額外 +12% 傷害".to_string()], &ov_try);
    assert!(!fs_none.has_source);
    assert_eq!(fs_none.rating, 0.0);

    // 3. 破曉侵蝕黏連 + 固定戰意鎖定（不受一般滑桿覆寫）
    let dawn_texts = vec![
        "擁有戰意擁有戰意時，免疫創傷".to_string(),
        "固定擁有 77 點戰意值".to_string(),
    ];
    let fs_dawn = FervorSystem::evaluate(
        &dawn_texts,
        &ConditionResourceOverrides {
            fervor_rating: Some(10.0),
            ..Default::default()
        },
    );
    assert!(fs_dawn.has_source);
    assert_eq!(fs_dawn.fixed_rating, Some(77.0));
    assert_eq!(fs_dawn.rating, 77.0);

    // 4. 滑桿覆寫與 StatusDefenseSystem 連動 + 任意祝福縮放 + 每 N 層 + 舊條件防雙算
    let mut ctx = BuildContext::blank();
    ctx.main_skill.name = "裂變火球".to_string();
    ctx.main_skill.is_spell = true;
    ctx.main_skill.base_flat_min = 100.0;
    ctx.main_skill.base_flat_max = 100.0;
    ctx.custom_mods_text = [
        "獲得聚能祝福",
        "獲得靈動祝福",
        "+2 聚能祝福層數上限",
        "靈動祝福達到上限時，免疫麻痺",
        "每擁有 1 層任意祝福，+5% 傷害",
        "每擁有 2 層聚能祝福，+10% 暴擊傷害",
        "召喚物每擁有 10 點戰意，+50% 傷害",
    ]
    .join("\n");
    // 故意注入舊存檔遺留的 focus_blessing 條件確認不會雙算
    ctx.conditions.push(ConditionBuff {
        id: "focus_blessing".to_string(),
        name: "舊聚能祝福".to_string(),
        description: String::new(),
        enabled: true,
        raw_text: "額外 +16% 傷害".to_string(),
    });
    // 未滿層滑桿：靈動 3/4 → 不觸發免疫麻痺；聚能 5/6 → 任意祝福 8 層 = +40% Inc；(5/2=2) → +20% 暴傷
    ctx.resource_overrides.focus_blessing_stacks = Some(5);
    ctx.resource_overrides.agility_blessing_stacks = Some(3);
    let r_part = calculate_build_dps(&ctx, false);
    assert!(!r_part.sheet.status_defense.player_state(StatusKind::Numbed).immune);
    assert!((r_part.buckets.total_inc_pct - 40.0).abs() < 1e-2);
    // 聚能 5×5%=+25% (1.25) × 靈動 3×2%=+6% (1.06) = 1.325（確認舊 focus_blessing +16% 未雙算！）
    assert!(
        (r_part.buckets.more_factor - 1.325).abs() < 1e-3,
        "預期 ×1.325（無雙算），實際 ×{:.4}",
        r_part.buckets.more_factor
    );
    // 調回滿層：靈動 4/4 → 觸發免疫麻痺
    ctx.resource_overrides.agility_blessing_stacks = None;
    let r_full = calculate_build_dps(&ctx, false);
    assert!(r_full.sheet.status_defense.player_state(StatusKind::Numbed).immune);

    // 5. 遊俠的悼言：無戰意不生效，有戰意走真實法術激進 More（7% × 3 = +21% More）
    let mut dirge_ctx = BuildContext::blank();
    dirge_ctx.main_skill = ctx.main_skill.clone();
    dirge_ctx.custom_mods_text =
        "遊俠的悼言：近處沒有敵人時失去戰意；擁有戰意時獲得攻擊激進和法術激進，+200% 攻擊激進和法術激進效果".to_string();
    let r_no_fervor = calculate_build_dps(&dirge_ctx, false);
    assert!(
        (r_no_fervor.buckets.more_factor - 1.0).abs() < 1e-3,
        "無戰意時遊俠的悼言不應生效，實際 ×{:.4}",
        r_no_fervor.buckets.more_factor
    );
    dirge_ctx.custom_mods_text.push_str("\n擁有戰意");
    let r_with_fervor = calculate_build_dps(&dirge_ctx, false);
    assert!(
        (r_with_fervor.buckets.more_factor - 1.21).abs() < 1e-3,
        "有戰意時遊俠的悼言應走法術激進 More (7%×3 = ×1.21)，實際 ×{:.4}",
        r_with_fervor.buckets.more_factor
    );

    // 6. 確認 tlidb_blessing 辨識器能涵蓋主要編年史句型
    assert!(tli_assistant::effects::blessing::is_blessing_text_recognized(
        "對靈動或堅韌祝福上限加成的最大值同樣作用於聚能祝福上限"
    ));
    assert!(tli_assistant::effects::blessing::is_blessing_text_recognized(
        "每擁有 1 層任意祝福， +(9–10)% 傷害"
    ));
    assert!(tli_assistant::effects::blessing::is_blessing_text_recognized(
        "[勇者] 每有 1 層堅韌祝福， 1.5% 元素抗性和腐蝕抗性，最多疊加 18 層"
    ));
}

#[test]
fn test_phase2b_unified_conditions_stable_key_and_situational_toggles() {
    use tli_assistant::effects::{discover_all_conditions, stable_condition_key, StatusKind};
    use tli_assistant::models::ConditionBuff;

    // 1. 穩定 ConditionKey：同來源同詞條永遠一致，不同來源不碰撞
    let k1 = stable_condition_key("鞋子", "移動時，+15% 傷害");
    let k2 = stable_condition_key("鞋子", "移動時，+15% 傷害");
    let k3 = stable_condition_key("手套", "移動時，+15% 傷害");
    assert_eq!(k1, k2);
    assert_ne!(k1, k3);
    assert!(k1.starts_with("cond_"));

    // 2. 排除已由 BlessingSystem / StatusDefenseSystem 權威接管的詞條，防止雙算
    let mut ctx = BuildContext::blank();
    ctx.main_skill.name = "裂變火球".to_string();
    ctx.main_skill.is_spell = true;
    ctx.main_skill.base_flat_min = 100.0;
    ctx.main_skill.base_flat_max = 100.0;
    ctx.equipped.insert(
        GearSlot::Boots,
        EquipmentItem {
            id: "test_boots".to_string(),
            name: "測試鞋".to_string(),
            slot: GearSlot::Boots,
            icon_url: String::new(),
            kind: tli_assistant::models::GearKind::Crafted,
            is_two_handed: false,
            base_type: "力量鞋子".to_string(),
            corroded: false,
            req_level: 86,
            base_stats: String::new(),
            structured_affixes: vec![],
            affixes: vec![
                parse_affix_line("至少擁有 8 層聚能祝福時，額外 +12% 冰冷傷害", 1.0, 0.9),
                parse_affix_line("靈動祝福達到上限時，免疫麻痺", 1.0, 0.9),
                parse_affix_line("擁有戰意時，免疫創傷", 1.0, 0.9),
                parse_affix_line("最近造成暴擊時，+30% 暴擊傷害", 1.0, 0.9),
            ],
        },
    );
    let detected = discover_all_conditions(&ctx);
    assert!(
        detected.iter().any(|d| d.raw_text.contains("最近造成暴擊時")),
        "應偵測到裝備一般條件詞條"
    );
    assert!(
        !detected.iter().any(|d| d.raw_text.contains("至少擁有 8 層聚能祝福")),
        "聚能祝福門檻已由 BlessingSystem 接管，不可重複出現在條件清單雙算"
    );
    assert!(
        !detected.iter().any(|d| d.raw_text.contains("靈動祝福達到上限時")),
        "靈動祝福滿層免疫已由 StatusDefenseSystem 接管，不可重複出現"
    );
    assert!(
        !detected.iter().any(|d| d.raw_text.contains("擁有戰意時，免疫創傷")),
        "戰意免疫已由 StatusDefenseSystem 接管，不可重複出現"
    );

    // 3. 確認 cond_* 過濾生效（移除來源後即使仍留在 conditions 內也不再套用）
    ctx.conditions.push(ConditionBuff {
        id: stable_condition_key("已卸下裝備", "額外 +999% 傷害"),
        name: "殘留舊條件".to_string(),
        description: String::new(),
        enabled: true,
        raw_text: "額外 +999% 傷害".to_string(),
    });
    let r_clean = calculate_build_dps(&ctx, false);
    assert!(
        (r_clean.buckets.more_factor - 1.0).abs() < 1e-3,
        "來源已不存在的 cond_* 不可繼續生效，實際 ×{:.3}",
        r_clean.buckets.more_factor
    );

    // 4. 情境手動開關串接 ConditionEvalState → StatusDefenseSystem
    let mut sit_ctx = BuildContext::blank();
    sit_ctx.main_skill = ctx.main_skill.clone();
    sit_ctx.custom_mods_text = [
        "[邁過神域之檻] 在神域內時，免疫控制類狀態和詛咒",
        "至少溢出 3 層引導層數下限時，免疫創傷、點燃和凋零",
        "同時受到寒冰之源、火焰之源和雷霆之源影響時，你和召喚物免疫元素異常",
        "釋放被輔助技能後，在 4 秒內免疫凋零和創傷",
    ]
    .join("\n");
    let r_off = calculate_build_dps(&sit_ctx, false);
    assert!(!r_off.sheet.status_defense.player_state(StatusKind::Slow).immune);
    assert!(!r_off.sheet.status_defense.player_state(StatusKind::Curse).immune);
    assert!(!r_off.sheet.status_defense.player_state(StatusKind::Ignite).immune);
    assert!(!r_off.sheet.status_defense.player_state(StatusKind::Wilt).immune);

    sit_ctx.situational_toggles.in_divine_realm = true;
    sit_ctx.situational_toggles.channelling_min_overflow = 3;
    sit_ctx.situational_toggles.magus_elem_origins_active = true;
    let r_on = calculate_build_dps(&sit_ctx, false);
    assert!(r_on.sheet.status_defense.player_state(StatusKind::Slow).immune);
    assert!(r_on.sheet.status_defense.player_state(StatusKind::Curse).immune);
    assert!(r_on.sheet.status_defense.player_state(StatusKind::Ignite).immune);
    assert!(r_on.sheet.status_defense.player_state(StatusKind::Frostbite).immune);
    assert!(r_on.sheet.status_defense.player_state(StatusKind::Wilt).immune);
    assert!(r_on.sheet.status_defense.minion_state(StatusKind::Frostbite).immune);
}

#[test]
fn test_phase3_buffs_curses_scaling_and_linkage_domain_models() {
    use tli_assistant::effects::{
        parse_scaling_rule, resolve_attr_value, AggressionQuicknessSystem, AttrSource,
        BuffsEvalInput, CurseEvalInput, CurseKind, CurseSystem, LinkageEvaluation, ScalingKind,
        SealResource, SealUnit, Subject,
    };

    // 1. 激進與迅捷：黏連句、召喚物隔離、前綴變體、範圍值與條件預設保守
    let texts = vec![
        "擁有迅捷擁有迅捷時， +10% 攻擊速度、施法速度和移動速度".to_string(),
        "召喚物暴擊時，獲得迅捷".to_string(),
        "召喚物攻擊暴擊時，獲得攻擊激進".to_string(),
        "施放攻擊技能時，獲得攻擊激進+(85–100)% 攻擊激進效果".to_string(),
        "+50% 你施加的法術激進效果".to_string(),
        "【知識之神·炙手可熱】擁有法術激進 最近每施放一次核心法術技能，+10% 法術激進效果，最多疊加 10 層".to_string(),
        "【狩獵之神·三思而行】擁有迅捷 擁有迅捷時，最近每移動 3 米， +7% 攻擊與施法速度，最多疊加 3 次".to_string(),
    ];
    let b_default = AggressionQuicknessSystem::evaluate(
        &texts,
        &BuffsEvalInput {
            is_spell: false,
            ..Default::default()
        },
    );
    assert!(b_default.quickness.active);
    assert!(b_default.attack_aggression.active);
    assert!((b_default.attack_aggression.effect_pct - 92.5).abs() < 1e-4, "範圍 (85–100)% 應取中值 92.5%");
    assert!((b_default.spell_aggression.effect_pct - 50.0).abs() < 1e-4, "應解析「你施加的」前綴");
    assert_eq!(b_default.think_thrice_active_stacks, 0, "三思而行預設應為 0 層");

    let b_on = AggressionQuicknessSystem::evaluate(
        &texts,
        &BuffsEvalInput {
            is_spell: true,
            scorching_hot_stacks: 10,
            think_thrice_stacks: 3,
            ..Default::default()
        },
    );
    assert!((b_on.spell_aggression.effect_pct - 150.0).abs() < 1e-4, "50% + 10×10% = 150%");
    assert!((b_on.think_thrice_speed_inc_pct() - 21.0).abs() < 1e-4);

    // 召喚物專屬不可啟動玩家
    let b_minion_only = AggressionQuicknessSystem::evaluate(
        &["召喚物暴擊時，獲得迅捷".to_string(), "召喚物攻擊暴擊時，獲得攻擊激進".to_string()],
        &BuffsEvalInput::default(),
    );
    assert!(!b_minion_only.quickness.active);
    assert!(!b_minion_only.attack_aggression.active);

    // 2. 詛咒系統：TLIDB 官方 20+(Lv-1)*1%、範圍等級、併列雙詛咒、上限管理與五元素詛咒
    let c_sys = CurseSystem::evaluate(
        &[
            "對敵人造成傷害時，觸發 (15–20) 級膽怯詛咒，冷卻時間為 0.3 秒".to_string(),
            "周圍 15 米內敵人受到 20 級苦痛糾纏詛咒".to_string(),
            "猛襲者的悼言：持雙手武器時，周圍 15 公尺內敵人受到 25 級膽怯詛咒，且免疫詛咒".to_string(),
        ],
        &CurseEvalInput {
            trigger_skill_lv_bonus: 5,
            primary_elem: tli_assistant::calculator::ElemIdx::Fire,
            elem_damage_weights: [0.0, 0.0, 0.0, 1.0, 0.0],
            is_dot_focus: false,
            is_two_handed: true,
        },
    );
    assert_eq!(c_sys.max_curses, 1);
    assert_eq!(c_sys.active_curses.len(), 1);
    assert_eq!(c_sys.active_curses[0].kind, CurseKind::Timid);
    // 光環 25 級不吃 trigger bonus，觸發 (15–20)→18 級 +5 = 23 級 → 取最高 25 級 (44%)
    assert_eq!(c_sys.active_curses[0].effective_level, 25);
    assert!((c_sys.hit_taken_pct() - 44.0).abs() < 1e-4);
    assert_eq!(c_sys.dropped_curses.len(), 1);
    assert!(!c_sys.enemy_immunity_notes.is_empty());

    // 額外詛咒上限 +1 與併列雙詛咒
    let c_dual = CurseSystem::evaluate(
        &[
            "你可以施加 1 個額外詛咒".to_string(),
            "對敵人造成傷害時，觸發 10 級苦痛糾纏詛咒和膽怯詛咒，冷卻時間為 1 秒".to_string(),
        ],
        &CurseEvalInput::default(),
    );
    assert_eq!(c_dual.max_curses, 2);
    assert_eq!(c_dual.active_curses.len(), 2);
    assert!((c_dual.hit_taken_pct() - 29.0).abs() < 1e-4);
    assert!((c_dual.dot_taken_pct() - 29.0).abs() < 1e-4);

    // 五元素詛咒（熾熱）套入火焰切片
    let mut fire_ctx = BuildContext::blank();
    fire_ctx.main_skill.name = "裂變火球".to_string();
    fire_ctx.main_skill.is_spell = true;
    fire_ctx.main_skill.base_flat_min = 100.0;
    fire_ctx.main_skill.base_flat_max = 100.0;
    fire_ctx.custom_mods_text = "擊中敵人時，觸發 20 級熾熱詛咒，冷卻時間為 1 秒".to_string();
    let fire_res = calculate_build_dps(&fire_ctx, false);
    assert!(
        (fire_res.buckets.taken_factor - 1.39).abs() < 1e-3,
        "20 級熾熱詛咒應使火焰傷害承受 ×1.39，實際 ×{:.3}",
        fire_res.buckets.taken_factor
    );

    // 3. 動態縮放：嚴格區分封印絕對值 vs 百分比、最高/最低屬性、召喚物隔離
    let seal_flat = parse_scaling_rule("每封印 100 魔力，被輔助技能額外 +1% 傷害，最多額外 +60%").unwrap();
    assert_eq!(
        seal_flat.kind,
        ScalingKind::PerSeal {
            resource: SealResource::Mana,
            unit: SealUnit::Flat,
            step: 100.0,
        }
    );
    let seal_pct = parse_scaling_rule("滿魔時，每封印 (15–17)% 生命， +1 核心技能等級").unwrap();
    assert!(seal_pct.requires_full_mana);
    assert_eq!(
        seal_pct.kind,
        ScalingKind::PerSeal {
            resource: SealResource::Life,
            unit: SealUnit::Percent,
            step: 16.0,
        }
    );
    let highest = parse_scaling_rule("每 (28–30) 點力量、敏捷和智慧中的最高的屬性，額外 +1% 元素傷害，上限 +40%").unwrap();
    assert_eq!(
        highest.kind,
        ScalingKind::PerAttr {
            source: AttrSource::Highest,
            step: 29.0,
        }
    );
    assert!((resolve_attr_value(AttrSource::Highest, 100.0, 250.0, 180.0) - 250.0).abs() < 1e-6);
    assert!((resolve_attr_value(AttrSource::Lowest, 100.0, 250.0, 180.0) - 100.0).abs() < 1e-6);
    let minion_spend = parse_scaling_rule("智械召喚物最近 1 秒內每消耗 5% 生命，額外 +10% 傷害，最多疊加 13 次").unwrap();
    assert_eq!(minion_spend.subject, Subject::Minion);

    // 4. 跨屬性連動：狂風 More vs 盲眼之視 Inc、寒枝扭結、過激進化論
    let link = LinkageEvaluation::scan(
        &[
            "對於投射物速度的加成的 (50–70)% 同樣作用於投射物傷害".to_string(),
            "技能範圍的增加和減少的 (20–25)% 同樣作用於投射物速度".to_string(),
            "過激進化論".to_string(),
            "+50% 魔靈之源效果".to_string(),
            "+20 加劇值上限".to_string(),
            "+30% 加劇效果".to_string(),
            "真實之焰".to_string(),
        ],
        true,
    );
    assert_eq!(link.gale_ratio_pct, Some(60.0));
    assert_eq!(link.proj_speed_to_inc_ratios.len(), 1);
    assert!((link.proj_speed_to_inc_ratios[0].0 - 60.0).abs() < 1e-4);
    assert_eq!(link.area_to_proj_speed_rules.len(), 1);
    assert!(link.overevolution_magus_to_aura);
    assert!((link.magus_origin_effect_pct - 50.0).abs() < 1e-4);
    assert!(link.affliction.has_true_flame);
    assert!((link.affliction.max_pct - 156.0).abs() < 1e-4, "120 × 1.30 = 156%");
}

#[test]
fn test_phase4_zero_regex_calibration_and_subengine_fixes() {
    use tli_assistant::effects::parse_helpers::{
        extract_effect_number_and_pct, extract_granted_supports, parse_value_cap,
        scan_block_ratio_cap_bonus_pct,
    };
    use tli_assistant::effects::{
        extract_granted_auras, scale_aura_stat_numbers, scan_sealed_mana_pct,
        DotSubEngineResult, FrostbiteEvaluation, MinionSubEngineResult, PhantomMods,
        WeaponCrossSlotBonuses,
    };

    // 1. 武器連動：補齊雙手武器基礎傷害、主手攻擊速度、主手附加物理點傷、不誤殺 60% 不詳饋贈
    let w_cross = WeaponCrossSlotBonuses::scan(&[
        "額外 +(80–90)% 雙手武器基礎傷害".to_string(),
        "+(13–16)% 主手武器攻擊速度".to_string(),
        "附加 60% 副手武器傷害至主手武器最終傷害".to_string(),
        "主手武器 附加 10 - 20 點物理傷害".to_string(),
    ]);
    assert!((w_cross.two_handed_base_more_pct - 85.0).abs() < 1e-4);
    assert!((w_cross.mainhand_aspd_pct - 14.5).abs() < 1e-4);
    assert!((w_cross.offhand_to_final_pct - 60.0).abs() < 1e-4, "不可誤殺不詳饋贈 60%");
    assert!((w_cross.mainhand_added_phys.0 - 10.0).abs() < 1e-4);
    assert!((w_cross.mainhand_added_phys.1 - 20.0).abs() < 1e-4);

    // 2. 賦予輔助：範圍等級、雙輔助合寫、非核心前綴
    let sups = extract_granted_supports(
        "核心技能被 (15–25) 級致盲和疾風投射輔助；戰吼技能被 (10–15) 級角鬥怒吼輔助",
    );
    assert_eq!(sups.len(), 3);
    assert_eq!(sups[0].0, "致盲");
    assert_eq!(sups[0].1, 20);
    assert_eq!(sups[1].0, "疾風投射");
    assert_eq!(sups[2].0, "角鬥怒吼");

    // 3. apply_scaled_effect 輔助：負數上限、句首非效果數字、平值 vs %
    assert_eq!(parse_value_cap("額外 -10% 傷害，最多 -50%"), Some(-50.0));
    assert_eq!(extract_effect_number_and_pct("持續 4 秒，+5 暴擊值"), Some((5.0, false)));
    assert_eq!(extract_effect_number_and_pct("- 15% 傷害"), Some((-15.0, true)));

    // 4. 光環與封印：缺「你」字、排除滴露、範圍封印、安全縮放不乘秒數/米數/上限
    let auras = extract_granted_auras(
        "靜止時，擁有 25 級精密 再生；你擁有 20 級疾速滴露和抵抗滴露",
    );
    assert_eq!(auras.len(), 1);
    assert_eq!(auras[0].0, "精密 再生");
    assert_eq!(auras[0].1, 25);
    assert!((scan_sealed_mana_pct("封印 (1–5)% 最大魔力") - 3.0).abs() < 1e-4);
    let scaled = scale_aura_stat_numbers("周圍 10 米內 +10% 傷害，持續 4 秒，上限 5 層", 1.5);
    assert!(scaled.contains("10 米") && scaled.contains("15%") && scaled.contains("4 秒") && scaled.contains("5 層"), "實際：{}", scaled);

    // 5. 格擋比例上限：刀槍不入省略寫法與 [勇者] 堅韌 10 層門檻
    assert!((scan_block_ratio_cap_bonus_pct("領域內 +15% 格擋比例與上限", 0) - 15.0).abs() < 1e-4);
    assert!((scan_block_ratio_cap_bonus_pct("至少擁有 10 層堅韌祝福時， +5% 格擋比例上限", 9) - 0.0).abs() < 1e-4);
    assert!((scan_block_ratio_cap_bonus_pct("至少擁有 10 層堅韌祝福時， +5% 格擋比例上限", 10) - 5.0).abs() < 1e-4);

    // 6. 冰結：leg_knowledge_590 與 [第一片畸雪飄落時]
    let (active, rating, cap, _, _, _) = FrostbiteEvaluation::evaluate(
        &[
            "每有 1 層聚能祝福上限， +4 冰結值上限，最多疊加 18 層".to_string(),
            "[第一片畸雪飄落時]".to_string(),
        ],
        5,
        3,
        true,
    );
    assert!(active);
    assert!((cap - 350.0).abs() < 1e-4);
    assert!((rating - (10.0 + 20.0 + 150.0)).abs() < 1e-4);

    // 7. 幻影：黏連句同時抓數量與傷害、追隨者 60 層疊乘
    let mut ph = PhantomMods::default();
    ph.accumulate_from_segment("+2 幻影數量額外 +(30–40)% 幻影傷害");
    assert!((ph.count_expected - 2.0).abs() < 1e-4);
    assert_eq!(ph.more_pct_list.len(), 1);
    assert!((ph.more_pct_list[0] - 35.0).abs() < 1e-4);
    let mut ph_stack = PhantomMods::default();
    ph_stack.accumulate_from_segment("最近每擊中一次，追隨者和附近友軍額外 0.9% 幻影傷害（疊乘），至多疊加 60 層");
    assert!((ph_stack.more_pct_list[0] - ((1.009_f64.powi(60) - 1.0) * 100.0)).abs() < 1e-3);

    // 8. DoT 子引擎：根除雙算、修復「收割 0.3 秒持續傷害」、惡化傷害、Q4 獨立疊乘與標籤閘門
    let dot_non_dot = DotSubEngineResult::evaluate(
        &["額外 +25% 持續傷害".to_string()],
        "法術, 投射物, 火焰",
        100.0,
        100.0,
        39.0,
        0.0,
    );
    assert_eq!(dot_non_dot.estimated_dps, 0.0, "Q4：非 DoT 技能不可輸出假 DoT DPS");
    let dot_ok = DotSubEngineResult::evaluate(
        &[
            "額外 +25% 持續傷害".to_string(),
            "+20% 惡化傷害".to_string(),
            "+10% 火焰持續傷害".to_string(),
            "收割 0.4 秒持續傷害".to_string(),
        ],
        "法術, 持續, 火焰",
        100.0,
        100.0, // ×2.0
        39.0,  // ×1.39（獨立疊乘，非相加 2.39）
        0.0,
    );
    assert!((dot_ok.inc_pct - 30.0).abs() < 1e-4, "額外 +25% 不可混入 Inc！");
    assert_eq!(dot_ok.more_list.len(), 1);
    assert!((dot_ok.reap_sec - 0.4).abs() < 1e-4);
    let exp_dot = 100.0 * 1.30 * 1.25 * 2.0 * 1.39 * (1.0 + 0.4 * 0.25);
    assert!((dot_ok.estimated_dps - exp_dot).abs() < 1e-3, "預期 {:.2}，實際 {:.2}", exp_dot, dot_ok.estimated_dps);

    // 9. 召喚物／哨衛子引擎：根除雙算、「與」、魔靈最大數量上限、Q4 標籤閘門
    let min_non = MinionSubEngineResult::evaluate(
        &["+6% 召喚物傷害".to_string()],
        "法術, 火焰",
        true,
        100.0,
        1.0,
        0.0,
        1.0,
    );
    assert_eq!(min_non.estimated_dps, 0.0, "Q4：非召喚技能不可輸出假召喚 DPS");
    let min_ok = MinionSubEngineResult::evaluate(
        &[
            "額外 +25% 哨衛傷害".to_string(),
            "+20% 召喚物攻擊與施法速度".to_string(),
            "+1 魔靈最大數量上限".to_string(),
        ],
        "法術, 哨衛",
        true,
        100.0,
        1.0,
        0.0,
        1.0,
    );
    assert!((min_ok.inc_pct - 0.0).abs() < 1e-4, "額外 +25% 不可雙算進 Inc！");
    assert_eq!(min_ok.more_list.len(), 1);
    assert!((min_ok.speed_inc_pct - 20.0).abs() < 1e-4);
    assert_eq!(min_ok.count_bonus, 1);
}

#[test]
fn test_dummy_dynamic_stack_snapshot_mana_spend() {
    let mut ctx = BuildContext::blank();
    ctx.main_skill.name = "裂變火球".to_string();
    ctx.main_skill.is_spell = true;
    ctx.main_skill.base_flat_min = 100.0;
    ctx.main_skill.base_flat_max = 100.0;
    ctx.defense.max_mana = 12000.0;
    let mut slot = tli_assistant::models::SkillLinkSlot::empty(false);
    slot.name = "裂變火球".to_string();
    slot.enabled = true;
    slot.level = 20;
    ctx.active_skills.push(slot);
    ctx.custom_mods_text = [
        "+120 技能消耗",
        "+300% 魔力自然恢復速度",
        "最近每消耗 100 魔力，附加 2 - 4 點物理傷害",
        "最近每消耗 200 魔力，+5% 暴擊值和暴擊傷害，最多疊加 8 層",
    ]
    .join("\n");

    let res = calculate_build_dps(&ctx, false);
    assert!(
        res.sheet.recent_4s_mana_spent > 0.0,
        "應記錄穩態近 4 秒耗藍，實際 {}",
        res.sheet.recent_4s_mana_spent
    );
    assert!(
        res.sheet.dynamic_stacks.len() >= 2,
        "應產出至少 2 筆動態消耗疊加快照，實際 {}",
        res.sheet.dynamic_stacks.len()
    );
    let uncapped = res
        .sheet
        .dynamic_stacks
        .iter()
        .find(|d| d.rule_text.contains("100"))
        .expect("應含每消耗 100 魔力之無上限疊加條目");
    assert_eq!(uncapped.resource, "mana");
    assert!(uncapped.stack_cap.is_none(), "無上限詞條 stack_cap 應為 None");
    assert!(uncapped.delta_flat_avg > 0.0, "穩態應有正值附加點傷");

    let capped = res
        .sheet
        .dynamic_stacks
        .iter()
        .find(|d| d.rule_text.contains("200"))
        .expect("應含最多疊加 8 層之有上限疊加條目");
    assert_eq!(capped.stack_cap, Some(8.0));
}

#[test]
fn test_review_fixes_utf8_curse_immunity_and_situational_wiring() {
    use std::borrow::Cow;
    use tli_assistant::effects::parse_helpers::{normalize_zh_tw, parse_range_inner, split_range_dash};
    use tli_assistant::effects::{
        AggressionQuicknessSystem, BuffsEvalInput, Condition, ConditionEvalState, CurseEvalInput,
        CurseKind, CurseSystem, ElemIdx,
    };

    // 1. S1: 多字節 UTF-8 範圍切片絕不 panic
    assert_eq!(split_range_dash("火焰-10%"), Some(("火焰", "10%")));
    assert_eq!(parse_range_inner("火焰-10%"), None);
    assert_eq!(parse_range_inner("中-10"), None);
    assert_eq!(parse_range_inner("-20–-10"), Some(-15.0));
    assert_eq!(parse_range_inner("10-20"), Some(15.0));
    assert!(tli_assistant::models::parse_template_ranges("詞條 (火焰-10%) 與 (-20–-10)%").len() == 1);

    // 2. S5: 共用繁簡正規化對純繁體零配置（Cow::Borrowed），且不誤傷「回合／回氣」
    assert!(matches!(normalize_zh_tw("每回合增加 20% 傷害"), Cow::Borrowed(_)));
    let conv = normalize_zh_tw("额外 +10% 伤害，快速回气");
    assert!(matches!(conv, Cow::Owned(_)));
    assert_eq!(conv.as_ref(), "額外 +10% 傷害，快速回气");

    // 3. Sp2: 猛襲者的悼言（雙手＋額外詛咒上限仍免疫其他詛咒；單手完全不觸發）
    let dirge_texts = vec![
        "你可以施加 1 個額外詛咒".to_string(),
        "對敵人造成傷害時，觸發 20 級熾熱詛咒，冷卻時間為 0.5 秒".to_string(),
        "對敵人造成傷害時，觸發 28 級膽怯詛咒，冷卻時間為 0.5 秒".to_string(),
        "猛襲者的悼言：持雙手武器時，周圍 15 公尺內敵人受到 25 級膽怯詛咒，且免疫詛咒".to_string(),
    ];
    let c_2h = CurseSystem::evaluate(
        &dirge_texts,
        &CurseEvalInput {
            is_two_handed: true,
            primary_elem: ElemIdx::Fire,
            elem_damage_weights: [0.0, 0.0, 0.0, 1.0, 0.0],
            ..Default::default()
        },
    );
    assert_eq!(c_2h.max_curses, 2);
    assert_eq!(c_2h.active_curses.len(), 1, "雙手悼言應攔截其他詛咒");
    assert_eq!(c_2h.active_curses[0].kind, CurseKind::Timid);
    assert_eq!(c_2h.active_curses[0].effective_level, 25);
    assert!(c_2h.active_curses[0].is_aura);
    assert!(
        c_2h.dropped_curses
            .iter()
            .any(|c| c.kind == CurseKind::Blazing
                && c.dropped_reason
                    .as_deref()
                    .unwrap_or("")
                    .contains("免疫其他詛咒")),
        "熾熱應因敵人免疫其他詛咒而被排除"
    );

    let c_1h = CurseSystem::evaluate(
        &dirge_texts,
        &CurseEvalInput {
            is_two_handed: false,
            primary_elem: ElemIdx::Fire,
            elem_damage_weights: [0.0, 0.0, 0.0, 1.0, 0.0],
            ..Default::default()
        },
    );
    assert!(c_1h.enemy_immunity_notes.is_empty(), "單手不應觸發猛襲者的悼言");
    assert_eq!(c_1h.active_curses.len(), 2, "單手時兩個觸發詛咒應正常生效");
    assert!(c_1h.active_curses.iter().any(|c| c.kind == CurseKind::Blazing));
    assert!(c_1h
        .active_curses
        .iter()
        .any(|c| c.kind == CurseKind::Timid && c.effective_level == 28));

    // 4. Sp3: DualKismetActive、貓用興奮劑與啟動糾纏
    let cond_off = ConditionEvalState::default();
    assert!(cond_off.check(&Condition::DualKismetActive).is_err());
    let cond_on = ConditionEvalState::default().with_dual_kismet_pair_active(true);
    assert!(cond_on.check(&Condition::DualKismetActive).is_ok());

    let buff_texts = vec![
        "貓用興奮劑層數達到上限時，擁有攻擊激進".to_string(),
        "每有一個啟動糾纏，+25%法術激進效果".to_string(),
    ];
    let b_off = AggressionQuicknessSystem::evaluate(&buff_texts, &BuffsEvalInput::default());
    assert!(!b_off.attack_aggression.active);
    assert_eq!(b_off.spell_aggression.effect_pct, 0.0);

    let b_on = AggressionQuicknessSystem::evaluate(
        &buff_texts,
        &BuffsEvalInput {
            is_spell: true,
            cat_stimulant_at_cap: true,
            active_entanglement_count: 3,
            ..Default::default()
        },
    );
    assert!(b_on.attack_aggression.active);
    assert!((b_on.spell_aggression.effect_pct - 75.0).abs() < 1e-4);
}

#[test]
fn test_audit_affix_parsing_defense_subengines_and_catalogs() {
    use tli_assistant::calculator::{
        support_level_seal_and_aura_params, support_level_seal_and_aura_summary,
    };
    use tli_assistant::models::{
        ConditionBuff, EquipmentItem, GearKind, GearSlot, HerbSelection, HeroMemorySlot,
        PactspiritSlot, SkillLinkSlot,
    };
    use tli_assistant::ocr::is_local_armor_affix_line;
    use tli_assistant::slates::{
        GodKind, PlacedSlate, ResolvedSlateEntry, SlateEvalStatus, SlateKind, TalentTier,
    };
    use tli_assistant::tlidb_revival::TLIDB_REVIVAL_AFFIXES;
    use tli_assistant::tlidb_skills::{FULL_ACTIVE_SKILLS, FULL_PASSIVE_SKILLS};

    // 1. 「攻擊和法術」全域套用至攻擊 BD & 「收割恢復速度」/「消滅」/「護盾充能速度」不應空轉
    let atk_and_spell_flat = parse_affix_line("附加 10 - 20 點攻擊和法術物理傷害", 0.95, 0.85);
    assert_eq!(
        atk_and_spell_flat.stat_id.as_deref(),
        Some("flat_bothatkspell_phys")
    );
    let reap_rec = parse_affix_line("+25% 收割恢復速度", 0.95, 0.85);
    assert_eq!(reap_rec.bucket, DamageBucket::ReapRecoveryPct);
    let cull_aff = parse_affix_line("淘汰生命值低於 18% 的敵人", 0.95, 0.85);
    assert_eq!(cull_aff.bucket, DamageBucket::CullThresholdPct);
    let es_recharge_aff = parse_affix_line("+40% 能量護盾充能速度", 0.95, 0.85);
    assert_eq!(es_recharge_aff.bucket, DamageBucket::EsRechargeSpeedPct);

    let mut atk_ctx = BuildContext::blank();
    atk_ctx.main_skill.name = "旋風斬".to_string();
    atk_ctx.main_skill.is_spell = false;
    atk_ctx.main_skill.base_flat_min = 0.0;
    atk_ctx.main_skill.base_flat_max = 0.0;
    atk_ctx.main_skill.added_damage_effectiveness = 1.0;
    atk_ctx.custom_mods_text =
        "附加 10 - 20 點攻擊和法術物理傷害\n+50% 攻擊和法術傷害\n額外 +20% 攻擊和法術傷害\n+30% 護盾充能速度"
            .to_string();
    let atk_res = calculate_build_dps(&atk_ctx, false);
    assert!((atk_res.buckets.base_flat_avg - 15.0).abs() < 1e-4);
    assert!(atk_res.buckets.total_inc_pct >= 50.0 - 1e-4);
    assert!(atk_res.buckets.more_factor >= 1.20 - 1e-4);
    assert!(atk_res.sheet.es_recharge_speed_pct >= 30.0 - 1e-4);

    // 2. 盾牌副手底材防禦生效、不參與雙持攻速平均，且局部護甲詞綴僅放大該件防具
    assert!(is_local_armor_affix_line("+100% 該裝備護甲值"));
    assert!(!is_local_armor_affix_line("+100% 護甲值"));

    let mut shield_ctx = BuildContext::blank();
    shield_ctx.main_skill.name = "旋風斬".to_string();
    shield_ctx.main_skill.is_spell = false;
    shield_ctx.main_skill.base_speed = 1.5;
    shield_ctx.equipped.insert(
        GearSlot::WeaponOff,
        EquipmentItem {
            id: "sh1".into(),
            name: "塔盾".into(),
            slot: GearSlot::WeaponOff,
            icon_url: String::new(),
            kind: GearKind::Crafted,
            is_two_handed: false,
            base_type: "力量盾牌".into(),
            corroded: false,
            req_level: 80,
            base_stats: "+1000 護甲值".into(),
            structured_affixes: Vec::new(),
            affixes: vec![parse_affix_line("+100% 該裝備護甲值", 0.95, 0.85)],
        },
    );
    shield_ctx.equipped.insert(
        GearSlot::Chest,
        EquipmentItem {
            id: "ch1".into(),
            name: "板甲".into(),
            slot: GearSlot::Chest,
            icon_url: String::new(),
            kind: GearKind::Crafted,
            is_two_handed: false,
            base_type: "力量胸甲".into(),
            corroded: false,
            req_level: 80,
            base_stats: "+500 護甲值".into(),
            structured_affixes: Vec::new(),
            affixes: Vec::new(),
        },
    );
    let shield_res = calculate_build_dps(&shield_ctx, false);
    assert!(shield_res.sheet.off_hand_is_shield);
    assert!(!shield_res.sheet.is_dual_wield);
    assert_eq!(shield_res.sheet.off_hand_single_speed, 0.0);
    // 盾牌 1000 * (1 + 100%) = 2000 + 胸甲 500 = 2500；全域 armor_inc_pct 不可混入該裝備 +100%
    assert!(
        (shield_res.sheet.armor - 2500.0).abs() < 1e-3,
        "預期護甲 2500，實際 {}",
        shield_res.sheet.armor
    );
    assert!(
        shield_res.sheet.armor_inc_pct < 1.0,
        "局部護甲%不應灌入全域 armor_inc_pct，實際 {}",
        shield_res.sheet.armor_inc_pct
    );

    // 3. 純哨衛技能具備 has_minion == true；Minion 子引擎不重複疊乘主池同桶詞綴；taken_dot 隔離
    for sentry_name in [
        "聚焰之核",
        "雷光羈絆",
        "冰霜羈絆",
        "絕境陣",
        "寒霜之核",
        "雷降之核",
        "幽刃英靈",
        "飛箭英靈",
        "射術羈絆",
    ] {
        let entry = FULL_ACTIVE_SKILLS
            .iter()
            .find(|s| s.name == sentry_name)
            .expect("應收錄哨衛技能");
        assert!(entry.tags.contains("哨衛"));
    }

    let mut sentry_ctx = BuildContext::blank();
    sentry_ctx.main_skill.name = "寒霜之核".to_string();
    sentry_ctx.main_skill.is_spell = true;
    sentry_ctx.main_skill.base_flat_min = 500.0;
    sentry_ctx.main_skill.base_flat_max = 500.0;
    sentry_ctx.main_skill.added_damage_effectiveness = 1.0;
    let sentry_base_res = calculate_build_dps(&sentry_ctx, false);
    let m_base_sub = sentry_base_res
        .sheet
        .minion_subengine
        .as_ref()
        .expect("哨衛應啟動 Minion 子引擎");

    sentry_ctx.custom_mods_text =
        "額外 +25% 召喚物傷害\n+40% 哨衛傷害\n敵人額外受到 +30% 持續傷害".to_string();
    let sentry_res = calculate_build_dps(&sentry_ctx, false);
    let m_sub = sentry_res
        .sheet
        .minion_subengine
        .as_ref()
        .expect("哨衛應啟動 Minion 子引擎");
    assert!(m_sub.is_sentry);
    assert!(
        (m_sub.base_avg_hit - m_base_sub.base_avg_hit).abs() < 1e-3,
        "子引擎 base_avg_hit 不應提前混入主池 1.25x 召喚物 More（{} vs {}）",
        m_sub.base_avg_hit,
        m_base_sub.base_avg_hit
    );
    assert!(
        ((m_sub.estimated_dps / m_base_sub.estimated_dps) - 1.75).abs() < 1e-3,
        "哨衛子引擎 DPS 應僅計算 1 次 (1+40%)*1.25 = 1.75x，實際 {:.4}x",
        m_sub.estimated_dps / m_base_sub.estimated_dps
    );
    assert!(
        sentry_res.buckets.taken_factor <= sentry_base_res.buckets.taken_factor + 1e-6,
        "敵人額外受到 +30% 持續傷害不應污染玩家直傷 taken_factor={} (base={})",
        sentry_res.buckets.taken_factor,
        sentry_base_res.buckets.taken_factor
    );

    // 4. 統一條件閘門：未勾選條件時，石板／天賦／追憶／契靈的條件詞條不應生效
    let mut cond_ctx = BuildContext::blank();
    cond_ctx.main_skill.name = "旋風斬".to_string();
    cond_ctx.main_skill.is_spell = false;
    cond_ctx.main_skill.base_flat_min = 100.0;
    cond_ctx.main_skill.base_flat_max = 100.0;
    cond_ctx.main_skill.added_damage_effectiveness = 1.0;
    let mut ps = PlacedSlate::new(1, SlateKind::CornerOfDivinity, 1, 1);
    ps.god = GodKind::Might;
    ps.custom_raw_text = "當生命低於 35% 時，額外 +50% 傷害".to_string();
    cond_ctx.slate_board.slates.push(ps);

    cond_ctx.talent_board.slots[0].tree_slug = Some("Warrior".to_string());
    // 善始善終: "低血時，額外 +40% 攻擊傷害\n你的最大護盾恆定為 0"
    cond_ctx.talent_board.slots[0].core_24_id = Some("14001200".to_string());

    cond_ctx.hero.lv1_extra_memory = Some(HeroMemorySlot {
        level: 45,
        slot_label: "本源的追憶".into(),
        name: "測試追憶".into(),
        enabled: true,
        raw_text: "處於滿血狀態時，額外 +30% 傷害".into(),
        enhance_level: 50,
        profit_loss_active: false,
        base_stat_idx: 0,
        revival_idx: 0,
        fixed_affixes: [(0, 0.0); 2],
        random_affixes: [(0, 0.0); 2],
    });
    cond_ctx.pactspirits.push(PactspiritSlot {
        name: "測試契靈".into(),
        enabled: true,
        raw_text: "最近造成暴擊時，額外 +40% 傷害".into(),
    });
    let res_cond_off = calculate_build_dps(&cond_ctx, false);
    assert!(
        (res_cond_off.buckets.more_factor - 1.0).abs() < 1e-4,
        "條件未勾選時，石板/天賦/追憶/契靈的條件詞條不可偷跑生效，more={}",
        res_cond_off.buckets.more_factor
    );
    for (idx, cond_str) in [
        "當生命低於 35% 時，額外 +50% 傷害",
        "低血時，額外 +40% 攻擊傷害",
        "處於滿血狀態時，額外 +30% 傷害",
        "最近造成暴擊時，額外 +40% 傷害",
    ]
    .iter()
    .enumerate()
    {
        cond_ctx.conditions.push(ConditionBuff {
            id: format!("audit_cond_{}", idx),
            name: cond_str.to_string(),
            description: String::new(),
            enabled: true,
            raw_text: cond_str.to_string(),
        });
    }
    let res_cond_on = calculate_build_dps(&cond_ctx, false);
    assert!(
        res_cond_on.buckets.more_factor > 2.0,
        "勾選全部條件後應正常套用疊乘，more={}",
        res_cond_on.buckets.more_factor
    );

    // 5. 被動光環缺口修復：能量壁壘 / 元素抵抗 / 領域擴張 & 多則能成/律己數值一致
    for aura_name in ["能量壁壘", "元素抵抗", "領域擴張"] {
        let entry = FULL_PASSIVE_SKILLS
            .iter()
            .find(|p| p.name == aura_name)
            .expect("應收錄光環");
        assert!(
            !entry.default_mod_text.is_empty(),
            "{} default_mod_text 不可為空",
            aura_name
        );
    }
    let multi_params = support_level_seal_and_aura_params("多則能成", 20, "", 1);
    let multi_sum = support_level_seal_and_aura_summary("多則能成", 20, "").unwrap();
    assert!((multi_params.local_aura_eff_pct - 6.0).abs() < 1e-4);
    assert!(multi_sum.contains("+6.0%"), "summary={}", multi_sum);
    let disc_params = support_level_seal_and_aura_params("精密 律己", 20, "", 1);
    let disc_sum = support_level_seal_and_aura_summary("精密 律己", 20, "").unwrap();
    assert!((disc_params.local_comp - 0.35).abs() < 1e-4);
    assert!((disc_params.local_aura_eff_pct - (-19.0)).abs() < 1e-4);
    assert!(
        disc_sum.contains("+35.0%") && disc_sum.contains("-19.0%"),
        "summary={}",
        disc_sum
    );

    // 6. 英雄特性（狂人雷恩 顧此失彼 爆裂/非爆裂、致命掠影 Lv.1+人造月亮賦予「散射」、魔靈之源:冰花）
    let mut gucs_ctx = BuildContext::blank();
    gucs_ctx.main_skill.name = "烈焰斬".to_string();
    gucs_ctx.main_skill.is_spell = false;
    gucs_ctx.main_skill.base_flat_min = 100.0;
    gucs_ctx.main_skill.base_flat_max = 100.0;
    gucs_ctx.main_skill.added_damage_effectiveness = 1.0;
    gucs_ctx.hero.hero_name = "狂人 雷恩".to_string();
    gucs_ctx.hero.trait_name = "怒火".to_string();
    gucs_ctx.hero.memories[0].enabled = true;
    gucs_ctx.hero.memories[0].name = "本源追憶Lv45".into();
    gucs_ctx.hero.memories[1].enabled = true;
    gucs_ctx.hero.memories[1].name = "本源追憶Lv60".into();
    gucs_ctx.hero.selected_trait_nodes[0] = Some(0); // 義憤填膺 (純機制，不加全局 More)
    gucs_ctx.hero.selected_trait_nodes[1] = Some(0); // 顧此失彼
    let gucs_non_burst = calculate_build_dps(&gucs_ctx, false);
    assert!(
        (gucs_non_burst.buckets.more_factor - 0.20).abs() < 1e-4,
        "顧此失彼對非爆裂技能應為 0.20x (-80% 更多)，實際 {}",
        gucs_non_burst.buckets.more_factor
    );
    gucs_ctx.main_skill.name = "烈焰斬(爆裂)".to_string();
    let gucs_burst_lv3 = calculate_build_dps(&gucs_ctx, false);
    assert!(
        (gucs_burst_lv3.buckets.more_factor - 1.88).abs() < 1e-4,
        "顧此失彼於至臻追憶 Lv.3 對爆裂技能應為 1.88x (+88% 更多)，實際 {}",
        gucs_burst_lv3.buckets.more_factor
    );
    gucs_ctx.hero.memories[1].raw_text = "+2 英雄特性等級".to_string();
    let gucs_burst_lv5 = calculate_build_dps(&gucs_ctx, false);
    assert!(
        (gucs_burst_lv5.buckets.more_factor - 2.10).abs() < 1e-4,
        "顧此失彼達 Lv.5 對爆裂技能應為 2.10x (+110% 更多)，實際 {}",
        gucs_burst_lv5.buckets.more_factor
    );

    let idx_moon = TLIDB_REVIVAL_AFFIXES
        .iter()
        .position(|r| r.title.contains("人造月亮"))
        .unwrap();
    let mut fatal_ctx = BuildContext::blank();
    fatal_ctx.main_skill.name = "裂變火球".to_string();
    fatal_ctx.main_skill.is_spell = true;
    fatal_ctx.hero.hero_name = "聖槍 卡里諾".to_string();
    fatal_ctx.hero.trait_name = "致命掠影".to_string();
    fatal_ctx.hero.memories[0].enabled = true;
    fatal_ctx.hero.memories[0].name = "本源追憶".into();
    fatal_ctx.hero.memories[0].revival_idx = idx_moon;
    let fatal_res = calculate_build_dps(&fatal_ctx, false);
    assert!(
        fatal_res
            .granted_supports
            .iter()
            .any(|g| g.name == "散射" && g.source.contains("致命掠影")),
        "致命掠影 Lv.1+人造月亮應自動賦予「散射」，實際 {:?}",
        fatal_res.granted_supports
    );

    let mut ice_spirit_ctx = BuildContext::blank();
    ice_spirit_ctx.main_skill.name = "烈焰斬".to_string();
    ice_spirit_ctx.custom_mods_text = "獲得寒冰之靈的魔靈之源效果".to_string();
    let ice_res = calculate_build_dps(&ice_spirit_ctx, false);
    assert!(
        ice_res.sheet.sustain.life_regen_per_sec >= ice_res.sheet.max_life * 0.038,
        "魔靈之源:冰花應提供真實 3.825%/秒 生命回復，regen={} max_life={}",
        ice_res.sheet.sustain.life_regen_per_sec,
        ice_res.sheet.max_life
    );

    // 7. 復甦詞綴 all_attr_t1 -20% 全屬性 & int_spell_crit_t1 動態智慧比例
    let idx_all_attr = TLIDB_REVIVAL_AFFIXES
        .iter()
        .position(|r| r.id == "all_attr_t1")
        .unwrap();
    let idx_int_crit = TLIDB_REVIVAL_AFFIXES
        .iter()
        .position(|r| r.id == "int_spell_crit_t1")
        .unwrap();
    let mut rev_ctx = BuildContext::blank();
    rev_ctx.main_skill.name = "裂變火球".to_string();
    rev_ctx.main_skill.is_spell = true;
    rev_ctx.custom_mods_text = "+100 智慧".to_string();
    let rev_base = calculate_build_dps(&rev_ctx, false);
    rev_ctx.hero.memories[0].enabled = true;
    rev_ctx.hero.memories[0].name = "復甦測試".into();
    rev_ctx.hero.memories[0].revival_idx = idx_all_attr;
    let rev_attr_res = calculate_build_dps(&rev_ctx, false);
    assert!(
        rev_attr_res.sheet.intelligence < rev_base.sheet.intelligence + 90.0,
        "all_attr_t1 應套用 -20% 全屬性懲罰，實際 {}",
        rev_attr_res.sheet.intelligence
    );
    rev_ctx.hero.memories[0].revival_idx = idx_int_crit;
    let rev_crit_low_int = calculate_build_dps(&rev_ctx, false);
    assert!(
        rev_crit_low_int.buckets.crit_rating_inc_pct < 208.0,
        "int_spell_crit_t1 不應直接鎖死 +208%，100 智左右實際 {:.2}%",
        rev_crit_low_int.buckets.crit_rating_inc_pct
    );

    // 8. 甘草前調第 2 主動槽 gating + 萬靈藥的副作用反轉
    let idx_side_effect = TLIDB_REVIVAL_AFFIXES
        .iter()
        .position(|r| r.title.contains("萬靈藥的副作用"))
        .unwrap();
    let mut herb_ctx = BuildContext::blank();
    herb_ctx.main_skill.name = "裂變火球".to_string();
    herb_ctx.main_skill.is_spell = true;
    herb_ctx.main_skill.base_flat_min = 100.0;
    herb_ctx.main_skill.base_flat_max = 100.0;
    herb_ctx.main_skill.added_damage_effectiveness = 1.0;
    herb_ctx.hero.hero_name = "藥香師 賽琪".to_string();
    herb_ctx.hero.trait_name = "甘草前調".to_string();
    herb_ctx.hero.herb_choices[0] = Some(HerbSelection {
        herb_id: "sharp_leaf".to_string(),
        level: 5,
    });
    let res_no_slot2 = calculate_build_dps(&herb_ctx, false);
    assert!(!res_no_slot2.sheet.licorice_slot2_valid);
    assert!((res_no_slot2.buckets.more_factor - 1.0).abs() < 1e-4);

    let mut slot2 = SkillLinkSlot::empty(false);
    slot2.name = "基礎藥香瓶".to_string();
    slot2.enabled = true;
    herb_ctx.active_skills[1] = slot2;
    let res_with_slot2 = calculate_build_dps(&herb_ctx, false);
    assert!(res_with_slot2.sheet.licorice_slot2_valid);
    assert!(res_with_slot2.buckets.more_factor > 1.05);

    herb_ctx.hero.memories[0].enabled = true;
    herb_ctx.hero.memories[0].name = "本源追憶".into();
    herb_ctx.hero.memories[0].revival_idx = idx_side_effect;
    let res_side_effect = calculate_build_dps(&herb_ctx, false);
    assert!(
        (res_side_effect.buckets.more_factor - 1.0).abs() < 1e-4,
        "萬靈藥的副作用應停用已選的 sharp_leaf，more={}",
        res_side_effect.buckets.more_factor
    );
    assert!(
        res_side_effect.buckets.taken_factor > 1.0 && res_side_effect.sheet.global_dr_pct > 0.0,
        "萬靈藥的副作用應啟用未選的彌散孢子/韌苔，taken={} dr={}",
        res_side_effect.buckets.taken_factor,
        res_side_effect.sheet.global_dr_pct
    );

    // 9. inc_weights / more_weights / pen_weights 0% 標示 與 SlateEvalStatus 4 種誠實狀態
    let mut w_ctx = BuildContext::blank();
    w_ctx.main_skill.name = "裂變火球".to_string();
    w_ctx.main_skill.is_spell = true;
    w_ctx.main_skill.base_flat_min = 100.0;
    w_ctx.main_skill.base_flat_max = 100.0;
    w_ctx.main_skill.added_damage_effectiveness = 1.0;
    w_ctx.custom_mods_text = "+50% 冰冷傷害\n額外 +20% 冰冷傷害\n+15% 冰冷穿透".to_string();
    let w_res = calculate_build_dps(&w_ctx, false);
    assert!(
        w_res.sources.inc_weights.iter().any(|&w| w == 0.0),
        "純火技能對 +50% 冰冷傷害 權重應為 0%，實際 {:?}",
        w_res.sources.inc_weights
    );
    assert!(
        w_res.sources.more_weights.iter().any(|&w| w == 0.0),
        "純火技能對 額外+20% 冰冷傷害 權重應為 0%，實際 {:?}",
        w_res.sources.more_weights
    );
    assert!(
        w_res.sources.pen_weights.iter().any(|&w| w == 0.0),
        "純火技能對 +15% 冰冷穿透 權重應為 0%，實際 {:?}",
        w_res.sources.pen_weights
    );

    let mk_slate_entry = |disp: &str| ResolvedSlateEntry {
        source_slate_uid: 1,
        source_label: "六神方塊".to_string(),
        talent_id: None,
        tier: TalentTier::Minor,
        display_text: disp.to_string(),
        calc_mod: String::new(),
        scale_factor: 1.0,
        unique_limit: false,
        active: true,
        inactive_reason: None,
        is_copied: false,
        copied_from_label: None,
    };
    assert!(matches!(
        mk_slate_entry("+20% 火焰傷害").eval_status(),
        SlateEvalStatus::ParsedDirectDamage(_)
    ));
    assert!(matches!(
        mk_slate_entry("當生命低於 35% 時，額外 +20% 傷害").eval_status(),
        SlateEvalStatus::BlockedByCondition
    ));
    assert!(matches!(
        mk_slate_entry("審判效果啟動：目標每秒失去生命").eval_status(),
        SlateEvalStatus::HandledBySubsystem(_)
    ));
    assert!(matches!(
        mk_slate_entry("擊敗敵人時有機率掉落額外秘源晶簇").eval_status(),
        SlateEvalStatus::UnhandledMechanic
    ));
}

#[test]
fn test_hero_trait_memory_level_scaling_and_diffs() {
    use tli_assistant::analysis_prompt::build_full_analysis_summary;
    use tli_assistant::calculator::{
        calculate_build_dps, compare_builds, compute_hero_trait_level_details,
    };
    use tli_assistant::models::{BuildContext, HeroMemorySlot};
    use tli_assistant::tlidb_traits::{find_hero_trait_spec, HERO_TRAIT_SPECS};

    // 1. 全 28 英雄特性、195 節點皆具備完整 Lv.1–Lv.5 真實文案
    assert_eq!(HERO_TRAIT_SPECS.len(), 28);
    for spec in HERO_TRAIT_SPECS {
        assert!(!spec.lv1.desc_at(1).is_empty());
        assert!(!spec.lv1.desc_at(5).is_empty());
        for tier in [spec.lv45, spec.lv60, spec.lv75] {
            for node in tier {
                assert!(!node.desc_at(5).is_empty(), "Missing Lv.5 desc on {}", node.name);
            }
        }
    }

    // 2. 聖槍 卡里諾「榮光遊俠 + 彈藥專家」隨追憶強化等級與 +特性等級詞綴動態縮放
    let make_carino = |enh_lv: u32, extra_raw: &str| {
        let mut ctx = BuildContext::blank();
        ctx.hero.hero_name = "聖槍 卡里諾".to_string();
        ctx.hero.trait_name = "榮光遊俠".to_string();
        ctx.main_skill.name = "分裂射擊".to_string();
        ctx.main_skill.is_spell = false;
        ctx.main_skill.base_flat_min = 100.0;
        ctx.main_skill.base_flat_max = 100.0;
        ctx.hero.memories[0] = HeroMemorySlot {
            level: 45,
            slot_label: "本源的追憶 (Lv.45)".to_string(),
            name: "測試本源".to_string(),
            enabled: true,
            raw_text: extra_raw.to_string(),
            enhance_level: enh_lv,
            profit_loss_active: false,
            base_stat_idx: 0,
            revival_idx: 0,
            fixed_affixes: [(0, 0.0); 2],
            random_affixes: [(0, 0.0); 2],
        };
        ctx.hero.selected_trait_nodes[0] = Some(0); // 彈藥專家
        ctx
    };

    let c1 = make_carino(20, ""); // Lv.1 核心 (1.35) * Lv.1 彈藥專家 (1.15)
    let c3 = make_carino(50, ""); // Lv.1 核心 (1.35) * Lv.3 彈藥專家 (1.31)
    let c5 = make_carino(50, "+2 英雄特性等級"); // Lv.1 核心 (1.35) * Lv.5 彈藥專家 (1.47)
    let r1 = calculate_build_dps(&c1, false);
    let r3 = calculate_build_dps(&c3, false);
    let r5 = calculate_build_dps(&c5, false);
    assert_eq!(r1.sheet.trait_levels[1], 1);
    assert_eq!(r3.sheet.trait_levels[1], 3);
    assert_eq!(r5.sheet.trait_levels[1], 5);
    assert!(
        r3.buckets.more_factor > r1.buckets.more_factor && r5.buckets.more_factor > r3.buckets.more_factor,
        "彈藥專家 More 應隨 Lv.1→3→5 遞增：Lv.1={:.4}, Lv.3={:.4}, Lv.5={:.4}",
        r1.buckets.more_factor,
        r3.buckets.more_factor,
        r5.buckets.more_factor
    );
    assert!(
        (r3.buckets.more_factor / r1.buckets.more_factor - 1.31 / 1.15).abs() < 1e-4,
        "Lv.3/Lv.1 比值應精確對齊 1.31/1.15"
    );
    assert!(
        (r5.buckets.more_factor / r3.buckets.more_factor - 1.47 / 1.31).abs() < 1e-4,
        "Lv.5/Lv.3 比值應精確對齊 1.47/1.31"
    );
    assert!(
        r5.sources.more.iter().any(|e| e.source.contains("(Lv.5)")),
        "計算來源標籤應標註實際生效等級 (Lv.5)"
    );

    // 3. 驗證上下級對照、Lv.0 無對照、雙百分比修復與 AI 診斷提示詞同步
    let spec = find_hero_trait_spec("聖槍 卡里諾", "榮光遊俠").unwrap();
    let expert = &spec.lv45[0];
    assert!(expert.format_level_comparison(0).is_empty(), "Lv.0 不應產生等級對照");
    let cmp3 = expert.format_level_comparison(3);
    assert!(cmp3.contains("上一級 Lv.2") && cmp3.contains("下一級 Lv.4"));
    assert!(
        cmp3.contains("【+31】") && cmp3.contains("+15 / +23 / 【+31】 / +39 / +47"),
        "應標記當前等級數值且無 %% 雙重百分號：{}",
        cmp3
    );
    assert!(!cmp3.contains("%%"));
    let tr35 = expert.format_transition_diff(3, 5);
    assert!(tr35.contains("Lv.3 → Lv.5") && tr35.contains("+31%") && tr35.contains("+47%"));

    let diff5 = compare_builds(&c3, &c5, false);
    let summary = build_full_analysis_summary(&c3, &c5, &diff5, &[]);
    assert!(summary.contains("英雄特性等級：") && summary.contains("彈藥專家 (Lv.5)"));
    assert!(summary.contains("+47%"));

    // 4. 逃脫者 賓「創想鬼才」Lv.5 + 人造月亮（+1 非基礎英雄特性等級）與溢位偵測
    let mut bin_ctx = BuildContext::blank();
    bin_ctx.hero.hero_name = "逃脫者 賓".to_string();
    bin_ctx.hero.trait_name = "創想鬼才".to_string();
    bin_ctx.hero.memories[0] = HeroMemorySlot {
        level: 45,
        slot_label: "本源的追憶 (Lv.45)".to_string(),
        name: "測試本源".to_string(),
        enabled: true,
        raw_text: String::new(),
        enhance_level: 50, // +3
        profit_loss_active: false,
        base_stat_idx: 0,
        revival_idx: 1, // moon_origin (人造月亮)
        fixed_affixes: [(0, 0.0); 2],
        random_affixes: [(0, 0.0); 2],
    };
    bin_ctx.hero.lv1_extra_memory = Some(HeroMemorySlot {
        level: 45,
        slot_label: "Lv.1 額外".to_string(),
        name: "額外".to_string(),
        enabled: true,
        raw_text: "+1 英雄特性等級".to_string(),
        enhance_level: 50, // +3 -> lv1 = 1 + 3 + 1 = 5
        profit_loss_active: false,
        base_stat_idx: 0,
        revival_idx: 0,
        fixed_affixes: [(0, 0.0); 2],
        random_affixes: [(0, 0.0); 2],
    });
    let (bin_lv, bin_uncapped) = compute_hero_trait_level_details(&bin_ctx);
    assert_eq!(bin_lv[0], 5);
    // Lv.45 = 追憶+3 + 創想鬼才Lv.5(+1) + 人造月亮(+1) = 5
    assert_eq!(bin_lv[1], 5);
    assert_eq!(bin_uncapped[1], 5);

    // 5. 藥香師 賽琪「不凋花蜜露」依 Lv.75 等級縮放（Lv.1=100%/30% vs Lv.5=180%/70%）+ 人造月亮不卡 Lv.5
    let make_sage_nectar = |lv75_enh: u32, lv75_raw: &str| {
        let mut ctx = BuildContext::blank();
        ctx.hero.hero_name = "藥香師 賽琪".to_string();
        ctx.hero.trait_name = "甘草前調".to_string();
        ctx.main_skill.name = "裂變火球".to_string();
        ctx.main_skill.is_spell = true;
        ctx.custom_mods_text = "+50% 最大生命".to_string();
        for i in 0..3 {
            ctx.hero.memories[i] = HeroMemorySlot {
                level: [45, 60, 75][i],
                slot_label: format!("槽{}", i),
                name: "追憶".to_string(),
                enabled: true,
                raw_text: if i == 2 { lv75_raw.to_string() } else { String::new() },
                enhance_level: if i == 2 { lv75_enh } else { 20 },
                profit_loss_active: false,
                base_stat_idx: 0,
                revival_idx: if i == 0 { 1 } else { 0 }, // moon_origin without lv1 extra memory -> lv1=1
                fixed_affixes: [(0, 0.0); 2],
                random_affixes: [(0, 0.0); 2],
            };
        }
        ctx.hero.selected_trait_nodes[2] = Some(0); // 不凋花蜜露
        ctx
    };
    let s1 = calculate_build_dps(&make_sage_nectar(20, ""), false);
    let s5 = calculate_build_dps(&make_sage_nectar(50, "+2 英雄特性等級"), false);
    assert_eq!(s1.sheet.trait_levels[0], 1);
    assert!(s1.sheet.elixir_bottle_moon_active, "人造月亮只要裝上即生效，不卡 Lv.5");
    assert_eq!(s1.sheet.trait_levels[3], 1);
    assert_eq!(s5.sheet.trait_levels[3], 5);
    assert!(
        (s1.sheet.elixir_effect_inc_pct - 30.0).abs() < 1e-4,
        "不凋花蜜露 Lv.1 (50%*100%=50% clamped to 30%) 應為 30%，實際 {}",
        s1.sheet.elixir_effect_inc_pct
    );
    assert!(
        (s5.sheet.elixir_effect_inc_pct - 70.0).abs() < 1e-4,
        "不凋花蜜露 Lv.5 (50%*180%=90% clamped to 70%) 應為 70%，實際 {}",
        s5.sheet.elixir_effect_inc_pct
    );
}

#[test]
fn test_pact_dual_kismet_paired_second_not_reported_as_overridden() {
    use tli_assistant::analysis_prompt::build_full_analysis_summary;
    use tli_assistant::calculator::compare_builds;
    use tli_assistant::pacts::{
        evaluate_pact_board, DualKismetStatus, PactEffectInactiveReason, UndeterminedChildKind,
    };

    // 1. 成對雙生天命（環槽 + 擴充格各 1 顆「雙生天命：倀鬼」）：
    //    第 1 顆 active=true (None)，第 2 顆 active=false (DualPairedSecond)；
    //    AI 診斷提示詞應標註「[雙生成對 2/2]」且絕不可出現「(被覆蓋)」或「⚠ 未生效天命」
    let mut ctx = BuildContext::blank();
    ctx.pact_board.sectors[0].apply_undetermined_layout(&[UndeterminedChildKind::Medium]);
    ctx.pact_board
        .try_set_ring_destiny(0, 2, Some("dual_kismet_wraith".to_string()))
        .unwrap();
    ctx.pact_board
        .try_set_undetermined_child_destiny(0, 0, Some("dual_kismet_wraith".to_string()))
        .unwrap();

    let eval = evaluate_pact_board(&ctx.pact_board);
    let wraiths: Vec<_> = eval
        .effects
        .iter()
        .filter(|e| e.title.contains("雙生天命：倀鬼"))
        .collect();
    assert_eq!(wraiths.len(), 2);
    assert!(wraiths[0].active);
    assert_eq!(wraiths[0].dual_status, DualKismetStatus::ActivePaired);
    assert_eq!(wraiths[0].inactive_reason, PactEffectInactiveReason::None);
    assert!(!wraiths[1].active);
    assert_eq!(wraiths[1].dual_status, DualKismetStatus::ActivePaired);
    assert_eq!(
        wraiths[1].inactive_reason,
        PactEffectInactiveReason::DualPairedSecond
    );

    let diff = compare_builds(&ctx, &ctx, false);
    let summary = build_full_analysis_summary(&ctx, &ctx, &diff, &[]);
    assert!(
        summary.contains("[雙生成對 2/2]雙生天命：倀鬼"),
        "成對雙生天命應標註 [雙生成對 2/2]：\n{}",
        summary
    );
    assert!(
        !summary.contains("被覆蓋"),
        "成對雙生天命第 2 顆不應誤報為 (被覆蓋)：\n{}",
        summary
    );
    assert!(
        !summary.contains("⚠ 未生效天命"),
        "全數正常成對時不應出現 ⚠ 未生效天命：\n{}",
        summary
    );

    // 2. 單顆雙生天命未配對 → 應明確標示「雙生未配對（需 2 顆）」而非「被覆蓋」
    let mut unpaired_ctx = BuildContext::blank();
    unpaired_ctx
        .pact_board
        .try_set_ring_destiny(0, 2, Some("dual_kismet_wraith".to_string()))
        .unwrap();
    let unpaired_eval = evaluate_pact_board(&unpaired_ctx.pact_board);
    assert_eq!(
        unpaired_eval.effects[0].inactive_reason,
        PactEffectInactiveReason::DualUnpaired
    );
    let unpaired_diff = compare_builds(&unpaired_ctx, &unpaired_ctx, false);
    let unpaired_summary =
        build_full_analysis_summary(&unpaired_ctx, &unpaired_ctx, &unpaired_diff, &[]);
    assert!(unpaired_summary.contains("⚠ 未生效天命：雙生天命：倀鬼(雙生未配對（需 2 顆）)"));
    assert!(!unpaired_summary.contains("被覆蓋"));

    // 3. 3 顆雙生天命 → 第 3 顆應標示「雙生超上限（限 2 顆）」
    let mut over_dual_ctx = ctx.clone();
    over_dual_ctx
        .pact_board
        .try_set_ring_destiny(0, 5, Some("dual_kismet_wraith".to_string()))
        .unwrap();
    let over_dual_eval = evaluate_pact_board(&over_dual_ctx.pact_board);
    assert!(over_dual_eval
        .effects
        .iter()
        .any(|e| !e.active && e.inactive_reason == PactEffectInactiveReason::DualOverLimit));
    let over_dual_diff = compare_builds(&over_dual_ctx, &over_dual_ctx, false);
    let over_dual_summary =
        build_full_analysis_summary(&over_dual_ctx, &over_dual_ctx, &over_dual_diff, &[]);
    assert!(over_dual_summary.contains("雙生超上限（限 2 顆）"));

    // 4. 中天命槽位超限（直接繞過 try_set 塞滿 5 顆中型天命且無擴充格）→ 第 5 顆應標示「小/中天命槽位超限」
    let mut over_slot_ctx = BuildContext::blank();
    for (s, r) in [(0, 2), (0, 5), (0, 8), (1, 2), (1, 5)] {
        over_slot_ctx.pact_board.sectors[s].ring_overrides[r] = Some("kismet_ashes".to_string());
    }
    let over_slot_eval = evaluate_pact_board(&over_slot_ctx.pact_board);
    assert!(over_slot_eval
        .effects
        .iter()
        .any(|e| !e.active && e.inactive_reason == PactEffectInactiveReason::SlotOverLimit));
    let over_slot_diff = compare_builds(&over_slot_ctx, &over_slot_ctx, false);
    let over_slot_summary =
        build_full_analysis_summary(&over_slot_ctx, &over_slot_ctx, &over_slot_diff, &[]);
    assert!(over_slot_summary.contains("小/中天命槽位超限"));
}

#[test]
fn test_dragon_layer_estimation_calibration_and_progress() {
    use tli_assistant::dragon::{
        dragon_cumulative_hp, dragon_layer_hp, dragon_progress_from_total_damage,
        estimate_dragon_layers, estimate_dragon_summary, format_layer_count,
        DRAGON_DURATION_SECS, DRAGON_EARLY_BURST_SECS,
    };

    // 實測校準點：25T → 3750 層、50T → 3850 層、60T → 3876 層（每 100 層翻倍）
    assert_eq!(estimate_dragon_layers(25e12, DRAGON_DURATION_SECS), 3750);
    assert_eq!(estimate_dragon_layers(50e12, DRAGON_DURATION_SECS), 3850);
    assert_eq!(estimate_dragon_layers(60e12, DRAGON_DURATION_SECS), 3876);

    // 前 30 秒急衝（1/6 總傷 ≈ -258.5 層）與 +100 層門檻（2× DPS）
    let s25 = estimate_dragon_summary(25e12);
    assert_eq!(s25.layers_180s, 3750);
    assert_eq!(s25.layers_30s, 3491);
    assert!((s25.next_100_dps - 50e12).abs() < 1.0);
    assert_eq!(format_layer_count(s25.layers_180s), "3,750");

    // 單層血量嚴格可加總、進度落在 [0.0, 1.0] 且邊界零漂移
    let hp_3751 = dragon_layer_hp(3751);
    assert!(hp_3751 > 0.0);
    let quarter_dmg = dragon_cumulative_hp(3750.0) + hp_3751 * 0.25;
    let prog = dragon_progress_from_total_damage(quarter_dmg);
    assert_eq!(prog.cleared_layers, 3750);
    assert_eq!(prog.current_layer, 3751);
    assert!((prog.current_layer_progress - 0.25).abs() < 1e-6);

    // 邊界輸入安全防護
    assert_eq!(estimate_dragon_layers(0.0, DRAGON_EARLY_BURST_SECS), 0);
    assert_eq!(estimate_dragon_layers(f64::NAN, DRAGON_DURATION_SECS), 0);
}

#[test]
fn test_endgame_lv85_defaults_and_normalization() {
    use tli_assistant::models::{
        ENDGAME_ENEMY_ARMOR_MIT_PCT, ENDGAME_ENEMY_NON_PHYS_ARMOR_EFF,
        ENDGAME_ENEMY_RESISTANCE_PCT,
    };

    // 1. 新建空白與預設構築皆直接對齊 Lv.85 終局基準（抗性 60% · 護甲減傷 80% · 非物理有效率 0.6）
    let blank = BuildContext::blank();
    assert!((blank.baseline.enemy_resistance_pct - ENDGAME_ENEMY_RESISTANCE_PCT).abs() < 1e-6);
    assert!((blank.baseline.enemy_armor_mit_pct - ENDGAME_ENEMY_ARMOR_MIT_PCT).abs() < 1e-6);
    assert!(
        (blank.baseline.enemy_non_phys_armor_eff - ENDGAME_ENEMY_NON_PHYS_ARMOR_EFF).abs() < 1e-6
    );

    let def = BuildContext::default();
    assert!((def.baseline.enemy_resistance_pct - 60.0).abs() < 1e-6);
    assert!((def.baseline.enemy_armor_mit_pct - 80.0).abs() < 1e-6);

    // 2. 舊檔 Lv.40 (0%/20%) 與 Lv.75 (40%/60%) 可由 enforce_endgame_lv85_target() 自動校準回 Lv.85
    let mut legacy_lv40 = BuildContext::blank();
    legacy_lv40.baseline.enemy_resistance_pct = 0.0;
    legacy_lv40.baseline.enemy_armor_mit_pct = 20.0;
    assert!(legacy_lv40.enforce_endgame_lv85_target());
    assert!((legacy_lv40.baseline.enemy_resistance_pct - 60.0).abs() < 1e-6);
    assert!((legacy_lv40.baseline.enemy_armor_mit_pct - 80.0).abs() < 1e-6);
    assert!(!legacy_lv40.enforce_endgame_lv85_target());

    let mut legacy_lv75 = BuildContext::blank();
    legacy_lv75.baseline.enemy_resistance_pct = 40.0;
    legacy_lv75.baseline.enemy_armor_mit_pct = 60.0;
    assert!(legacy_lv75.enforce_endgame_lv85_target());
    assert!((legacy_lv75.baseline.enemy_resistance_pct - 60.0).abs() < 1e-6);
    assert!((legacy_lv75.baseline.enemy_armor_mit_pct - 80.0).abs() < 1e-6);

    // 3. 同一構築在 Lv.40 獨立木樁下的 DPS 應嚴格高於 Lv.85 終局基準
    let mut ctx_lv85 = BuildContext::blank();
    ctx_lv85.main_skill.name = "靈視飛彈".to_string();
    ctx_lv85.main_skill.is_spell = true;
    ctx_lv85.main_skill.base_flat_min = 640.0;
    ctx_lv85.main_skill.base_flat_max = 960.0;
    ctx_lv85.custom_mods_text = "+100% 元素抗性穿透\n+32% 護甲減傷穿透".to_string();
    let res_lv85 = calculate_build_dps(&ctx_lv85, false);

    let mut ctx_lv40 = ctx_lv85.clone();
    ctx_lv40.baseline.enemy_resistance_pct = 0.0;
    ctx_lv40.baseline.enemy_armor_mit_pct = 20.0;
    let res_lv40 = calculate_build_dps(&ctx_lv40, false);

    assert!(
        res_lv40.estimated_dps > res_lv85.estimated_dps * 1.5,
        "Lv.40 木樁 DPS 應明顯高於 Lv.85：Lv.40={:.1}, Lv.85={:.1}",
        res_lv40.estimated_dps,
        res_lv85.estimated_dps
    );
}
