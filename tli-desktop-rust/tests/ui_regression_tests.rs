use eframe::egui;
use tli_assistant::app::{NavPage, TliDesktopApp};
use tli_assistant::slates::{GodKind, SlateKind};
use tli_assistant::tlidb_slates::FULL_SLATE_TALENTS;

fn run_headless_frame(
    ctx: &egui::Context,
    app: &mut TliDesktopApp,
    width: f32,
    height: f32,
) -> (egui::Rect, egui::FullOutput) {
    let raw_input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(width, height),
        )),
        ..Default::default()
    };
    let output = ctx.run(raw_input, |ctx| {
        app.render_ui_frame(ctx);
    });
    (ctx.used_rect(), output)
}

#[test]
fn test_ui_regression_all_pages_multi_resolution_and_font_scales_no_overflow() {
    let viewports = [(1180.0_f32, 720.0_f32), (1480.0, 880.0), (1920.0, 1080.0)];
    let font_scales = [0.85_f32, 1.00, 1.15, 1.30, 1.40];
    let pages = [
        NavPage::Armory,
        NavPage::Talents,
        NavPage::Slates,
        NavPage::PactAndFate,
        NavPage::Follower,
        NavPage::Settings,
    ];

    let ctx = egui::Context::default();
    let mut app = TliDesktopApp::new_for_ctx(&ctx);

    // Populate Divinity Slate board with multiple slates + long TLIDB core/legendary talents
    app.sandbox_bd_mut().slate_board = tli_assistant::slates::SlateBoard::default();
    let sq_uid = app
        .sandbox_bd_mut()
        .slate_board
        .try_add_slate(SlateKind::SixGodSquare)
        .unwrap();
    if let Some(s) = app.sandbox_bd_mut().slate_board.get_mut(sq_uid) {
        s.god = GodKind::Might;
        s.talent_ids[0] = FULL_SLATE_TALENTS
            .iter()
            .find(|t| t.god == Some(GodKind::Might) && t.unique_limit)
            .map(|t| t.id.to_string());
        s.custom_raw_text = "額外 +18% 火焰傷害 （神格生效上限：1）".to_string();
    }
    let ped_uid = app
        .sandbox_bd_mut()
        .slate_board
        .try_add_slate(SlateKind::PedigreeOfGods)
        .unwrap();
    if let Some(s) = app.sandbox_bd_mut().slate_board.get_mut(ped_uid) {
        // Assign the longest New God Core talent (100+ chars) to stress-test wrapping!
        s.talent_ids[3] = FULL_SLATE_TALENTS
            .iter()
            .find(|t| t.text.contains("龍息絕"))
            .map(|t| t.id.to_string());
    }

    for &(w, h) in &viewports {
        for &scale in &font_scales {
            app.set_font_scale(&ctx, scale);
            for &page in &pages {
                app.set_nav_page(page);
                // Test both Overview mode and Selected Slate mode on Slates page
                let selections = if page == NavPage::Slates {
                    vec![None, Some(sq_uid), Some(ped_uid)]
                } else {
                    vec![None]
                };

                for sel in selections {
                    app.slate_editor_ui_mut().selected_uid = sel;
                    // Run 2 frames so egui layout settles
                    let _ = run_headless_frame(&ctx, &mut app, w, h);
                    let (used, output) = run_headless_frame(&ctx, &mut app, w, h);

                    assert!(
                        used.right().is_finite() && used.bottom().is_finite(),
                        "NaN/Inf rect on {:?} at {}x{} scale={}",
                        page,
                        w,
                        h,
                        scale
                    );
                    if used.right() > w + 4.0 {
                        let culprits: Vec<_> = output
                            .shapes
                            .iter()
                            .filter_map(|cs| {
                                let r = cs.shape.visual_bounding_rect();
                                if r.right() > w + 2.0 {
                                    Some(format!("y={:.0}..{:.0} x={:.0}..{:.0}", r.top(), r.bottom(), r.left(), r.right()))
                                } else {
                                    None
                                }
                            })
                            .take(6)
                            .collect();
                        panic!(
                            "Horizontal overflow detected on {:?} (sel={:?}) at {}x{} scale={}: used_right={:.1} > width={:.1}; culprits={:?}",
                            page, sel, w, h, scale, used.right(), w, culprits
                        );
                    }
                    assert!(
                        used.bottom() <= h + 4.0,
                        "Vertical overflow detected on {:?} (sel={:?}) at {}x{} scale={}: used_bottom={:.1} > height={:.1}",
                        page,
                        sel,
                        w,
                        h,
                        scale,
                        used.bottom(),
                        h
                    );
                    assert!(
                        !output.shapes.is_empty(),
                        "Empty render output on {:?} at {}x{}",
                        page,
                        w,
                        h
                    );
                }
            }
        }
    }
}

#[test]
fn test_ui_regression_slates_page_full_bleed_utilization_and_in_dropdown_search() {
    let ctx = egui::Context::default();
    let mut app = TliDesktopApp::new_for_ctx(&ctx);
    app.set_nav_page(NavPage::Slates);
    app.sandbox_bd_mut().slate_board = tli_assistant::slates::SlateBoard::default();

    let uid = app
        .sandbox_bd_mut()
        .slate_board
        .try_add_slate(SlateKind::PedigreeOfGods)
        .unwrap();
    app.slate_editor_ui_mut().selected_uid = Some(uid);
    app.slate_editor_ui_mut().slot_searches[3] = "龍息絕".to_string();

    for &(w, h) in &[(1480.0_f32, 880.0_f32), (1920.0_f32, 1080.0_f32)] {
        app.set_font_scale(&ctx, 1.25);
        let _ = run_headless_frame(&ctx, &mut app, w, h);
        let (used, _) = run_headless_frame(&ctx, &mut app, w, h);

        // Full-bleed check: Slate page fills >= 95% of viewport width & height (no empty right/bottom void!)
        assert!(
            used.width() >= w * 0.95,
            "Slate page did not fill full width at {}x{}: used_w={:.1}",
            w,
            h,
            used.width()
        );
        assert!(
            used.height() >= h * 0.95,
            "Slate page did not fill full height at {}x{}: used_h={:.1}",
            w,
            h,
            used.height()
        );
        // Zero overflow check
        assert!(used.right() <= w + 2.0);
        assert!(used.bottom() <= h + 2.0);
    }
}

#[test]
fn test_ui_regression_equipment_modal_and_status_bar_no_overflow() {
    use tli_assistant::models::{GearAffixEntry, GearAffixSection, GearSlot};
    use tli_assistant::tlidb_crafted::{craft_bases_for_slot, TLIDB_BELT_BLENDING};
    use tli_assistant::tlidb_gear::TLIDB_LEGENDARY_GEAR;

    let ctx = egui::Context::default();
    let mut app = TliDesktopApp::new_for_ctx(&ctx);
    app.set_nav_page(NavPage::Armory);

    let viewports = [(1180.0_f32, 720.0_f32), (1480.0, 880.0), (1920.0, 1080.0)];
    let font_scales = [1.0_f32, 1.25, 1.40];

    fn collect_text_shapes<'a>(
        shapes: &'a [egui::epaint::ClippedShape],
        out: &mut Vec<(String, egui::Rect)>,
    ) {
        for cs in shapes {
            match &cs.shape {
                egui::Shape::Text(ts) => {
                    out.push((ts.galley.text().to_string(), ts.visual_bounding_rect()));
                }
                egui::Shape::Vec(v) => {
                    for s in v {
                        if let egui::Shape::Text(ts) = s {
                            out.push((ts.galley.text().to_string(), ts.visual_bounding_rect()));
                        }
                    }
                }
                _ => {}
            }
        }
    }

    for &(w, h) in &viewports {
        for &scale in &font_scales {
            app.set_font_scale(&ctx, scale);

            // 1. Stage 1: BasePicker view on WeaponMain (22 weapon categories must stack VERTICALLY, not horizontally!)
            app.open_equipment_modal_for_test(GearSlot::WeaponMain);
            app.gear_editor_mut().view = tli_assistant::gear_ui::GearEditorView::BasePicker;
            let _ = run_headless_frame(&ctx, &mut app, w, h);
            let (used, out1) = run_headless_frame(&ctx, &mut app, w, h);
            assert!(
                used.right() <= w + 4.0 && used.bottom() <= h + 4.0,
                "Equipment BasePicker overflow at {}x{} scale={}: used={:?}",
                w, h, scale, used
            );
            let mut texts1 = Vec::new();
            collect_text_shapes(&out1.shapes, &mut texts1);
            // Verify "雙手劍" and "爪" are stacked vertically in left column (same X within 30px, NOT pushed horizontally!)
            if let (Some((_, r_claw)), Some((_, r_2hs))) = (
                texts1.iter().find(|(t, _)| t == "爪"),
                texts1.iter().find(|(t, _)| t == "雙手劍"),
            ) {
                assert!(
                    (r_2hs.left() - r_claw.left()).abs() < 30.0,
                    "Weapon category tree leaked horizontally at {}x{} scale={}: 爪={:?}, 雙手劍={:?}",
                    w, h, scale, r_claw, r_2hs
                );
                assert!(
                    r_2hs.top() > r_claw.top(),
                    "雙手劍 should be below 爪 vertically: 爪={:?}, 雙手劍={:?}",
                    r_claw, r_2hs
                );
            }

            // 2. Stage 1: BasePicker view on Belt (must show real belts, no 鼠尾草, vertical left tree)
            app.open_equipment_modal_for_test(GearSlot::Belt);
            app.gear_editor_mut().view = tli_assistant::gear_ui::GearEditorView::BasePicker;
            let _ = run_headless_frame(&ctx, &mut app, w, h);
            let (used_belt, out_belt) = run_headless_frame(&ctx, &mut app, w, h);
            assert!(
                used_belt.right() <= w + 4.0 && used_belt.bottom() <= h + 4.0,
                "Belt BasePicker overflow at {}x{} scale={}: used={:?}",
                w, h, scale, used_belt
            );
            let mut texts_belt = Vec::new();
            collect_text_shapes(&out_belt.shapes, &mut texts_belt);
            assert!(
                !texts_belt.iter().any(|(t, _)| t.contains("鼠尾草")),
                "Belt BasePicker must not display blending herb 鼠尾草!"
            );

            // 3. Stage 2: ItemEditor view on Belt with Blending + Prefix + Suffix
            // Verify Right Preview Card stacks VERTICALLY (no 1-char vertical squished columns!)
            let belt_base = craft_bases_for_slot(GearSlot::Belt, false)[0];
            app.gear_editor_mut().load_craft_base(GearSlot::Belt, belt_base);
            app.gear_editor_mut().entries.push(GearAffixEntry::from_template(
                GearAffixSection::BeltBlending,
                TLIDB_BELT_BLENDING[0].tier,
                "調香",
                TLIDB_BELT_BLENDING[0].text,
                "",
                false,
                None,
            ));
            app.gear_editor_mut().entries.push(GearAffixEntry::from_template(
                GearAffixSection::Prefix,
                "T0",
                "進階詞綴",
                "+65% 加劇效果",
                "",
                false,
                None,
            ));
            let _ = run_headless_frame(&ctx, &mut app, w, h);
            let (used2, out2) = run_headless_frame(&ctx, &mut app, w, h);
            assert!(
                used2.right() <= w + 4.0 && used2.bottom() <= h + 4.0,
                "Equipment ItemEditor overflow at {}x{} scale={}: used={:?}",
                w, h, scale, used2
            );
            let mut texts2 = Vec::new();
            collect_text_shapes(&out2.shapes, &mut texts2);
            if let Some((_, r_save)) = texts2.iter().find(|(t, _)| t.contains("確認裝備")) {
                assert!(
                    r_save.height() < 50.0 && r_save.width() > 40.0,
                    "確認裝備 button text squished vertically (horizontal layout leak!) at {}x{} scale={}: rect={:?}",
                    w, h, scale, r_save
                );
            }
            for (t, r) in &texts2 {
                if t.contains("即時解析：") {
                    assert!(
                        r.height() < 80.0,
                        "Right preview summary squished into vertical column at {}x{} scale={}: rect={:?}",
                        w, h, scale, r
                    );
                }
            }

            // 4. Stage 2: Legendary WeaponMain ItemEditor
            app.open_equipment_modal_for_test(GearSlot::WeaponMain);
            let leg = &TLIDB_LEGENDARY_GEAR[0];
            app.gear_editor_mut().load_legendary(GearSlot::WeaponMain, leg);
            let _ = run_headless_frame(&ctx, &mut app, w, h);
            let (used3, _) = run_headless_frame(&ctx, &mut app, w, h);
            assert!(
                used3.right() <= w + 4.0 && used3.bottom() <= h + 4.0,
                "Legendary ItemEditor overflow at {}x{} scale={}: used={:?}",
                w, h, scale, used3
            );
        }
    }
}

#[test]
fn test_ui_regression_docked_dummy_panel_keeps_right_panel_and_no_overflow() {
    let ctx = egui::Context::default();
    let mut app = TliDesktopApp::new_for_ctx(&ctx);
    app.sandbox_bd_mut().slate_board = tli_assistant::slates::SlateBoard::default();
    app.set_dummy_dock_open(true);

    fn collect_text_shapes<'a>(
        shapes: &'a [egui::epaint::ClippedShape],
        out: &mut Vec<(String, egui::Rect)>,
    ) {
        for cs in shapes {
            match &cs.shape {
                egui::Shape::Text(ts) => {
                    out.push((ts.galley.text().to_string(), ts.visual_bounding_rect()));
                }
                egui::Shape::Vec(v) => {
                    for s in v {
                        if let egui::Shape::Text(ts) = s {
                            out.push((ts.galley.text().to_string(), ts.visual_bounding_rect()));
                        }
                    }
                }
                _ => {}
            }
        }
    }

    let viewports = [(1180.0_f32, 720.0_f32), (1480.0, 880.0), (1920.0, 1080.0)];
    let font_scales = [1.0_f32, 1.25, 1.40];
    let pages = [NavPage::Armory, NavPage::Talents];

    for &(w, h) in &viewports {
        for &scale in &font_scales {
            app.set_font_scale(&ctx, scale);
            for &page in &pages {
                app.set_nav_page(page);
                let _ = run_headless_frame(&ctx, &mut app, w, h);
                let (used, out) = run_headless_frame(&ctx, &mut app, w, h);

                if used.right() > w + 4.0 || used.bottom() > h + 4.0 {
                    let culprits: Vec<_> = out
                        .shapes
                        .iter()
                        .filter_map(|cs| {
                            let r = cs.shape.visual_bounding_rect();
                            if r.right() > w + 2.0 || r.bottom() > h + 2.0 {
                                let label = match &cs.shape {
                                    egui::Shape::Text(ts) => ts.galley.text().to_string(),
                                    _ => format!("{:?}", std::mem::discriminant(&cs.shape)),
                                };
                                Some(format!("{} [y={:.0}..{:.0} x={:.0}..{:.0}]", label, r.top(), r.bottom(), r.left(), r.right()))
                            } else {
                                None
                            }
                        })
                        .take(10)
                        .collect();
                    panic!(
                        "Docked Dummy overflow on {:?} at {}x{} scale={}: used={:?}; culprits={:?}",
                        page, w, h, scale, used, culprits
                    );
                }

                let mut texts = Vec::new();
                collect_text_shapes(&out.shapes, &mut texts);

                let right_panel_hdr = texts
                    .iter()
                    .find(|(t, _)| t.contains("數值與計算面板"))
                    .expect("右側「數值與計算面板」必須在打樁開啟時全程保持可見");
                assert!(
                    right_panel_hdr.1.left() > w * 0.55,
                    "右側「數值與計算面板」位置異常 at {}x{} scale={}: {:?}",
                    w, h, scale, right_panel_hdr.1
                );

                let dummy_hdr = texts
                    .iter()
                    .find(|(t, _)| t.contains("無敵二號"))
                    .expect("停靠式打樁面板無敵二號模式切換鈕必須可見");
                assert!(
                    dummy_hdr.1.right() < right_panel_hdr.1.left() + 8.0,
                    "打樁面板不可覆蓋右側「數值與計算面板」 at {}x{} scale={}: dummy={:?} right={:?}",
                    w, h, scale, dummy_hdr.1, right_panel_hdr.1
                );

                assert!(
                    texts.iter().any(|(t, _)| t.contains("首領征伐·邪龍")),
                    "停靠式打樁面板頂欄必須顯示「首領征伐·邪龍」模式切換鈕 at {}x{} scale={}",
                    w, h, scale
                );

                assert!(
                    texts.iter().any(|(t, _)| t.contains("預估邪龍 3 分鐘")),
                    "無敵二號模式必須顯示「預估邪龍 3 分鐘」精簡摘要列 at {}x{} scale={}",
                    w, h, scale
                );

                assert!(
                    texts.iter().any(|(t, _)| t.contains("實戰狀態與疊加監控")),
                    "「實戰狀態與疊加監控」區塊必須存在 at {}x{} scale={}",
                    w, h, scale
                );

                assert!(
                    texts.iter().any(|(t, _)| t.contains("關閉打樁")),
                    "打樁開啟時頂部切換按鈕必須明確顯示「關閉打樁」 at {}x{} scale={}",
                    w, h, scale
                );
            }
        }
    }

    app.set_dummy_dock_open(false);
    let (_, out_closed) = run_headless_frame(&ctx, &mut app, 1480.0, 880.0);
    let mut closed_texts = Vec::new();
    collect_text_shapes(&out_closed.shapes, &mut closed_texts);
    assert!(
        !closed_texts.iter().any(|(t, _)| t.contains("關閉打樁")),
        "關閉打樁後頂部按鈕不可再顯示「關閉打樁」"
    );
    assert!(
        closed_texts.iter().any(|(t, _)| t == "打樁" || t == "打樁 ●"),
        "關閉打樁後頂部按鈕應顯示「打樁」"
    );
}

#[test]
fn test_ui_regression_dragon_mode_no_overflow_and_controls() {
    use tli_assistant::app::DummySimMode;

    let ctx = egui::Context::default();
    let mut app = TliDesktopApp::new_for_ctx(&ctx);
    app.sandbox_bd_mut().slate_board = tli_assistant::slates::SlateBoard::default();
    app.set_dummy_mode_for_test(&ctx, DummySimMode::Dragon);

    fn collect_text_shapes<'a>(
        shapes: &'a [egui::epaint::ClippedShape],
        out: &mut Vec<(String, egui::Rect)>,
    ) {
        for cs in shapes {
            match &cs.shape {
                egui::Shape::Text(ts) => {
                    out.push((ts.galley.text().to_string(), ts.visual_bounding_rect()));
                }
                egui::Shape::Vec(v) => {
                    for s in v {
                        if let egui::Shape::Text(ts) = s {
                            out.push((ts.galley.text().to_string(), ts.visual_bounding_rect()));
                        }
                    }
                }
                _ => {}
            }
        }
    }

    let viewports = [(1180.0_f32, 720.0_f32), (1480.0, 880.0), (1920.0, 1080.0)];
    let font_scales = [1.0_f32, 1.25, 1.40];

    for &(w, h) in &viewports {
        for &scale in &font_scales {
            app.set_font_scale(&ctx, scale);
            let _ = run_headless_frame(&ctx, &mut app, w, h);
            let (used, out) = run_headless_frame(&ctx, &mut app, w, h);

            assert!(
                used.right() <= w + 4.0 && used.bottom() <= h + 4.0,
                "Dragon mode overflow at {}x{} scale={}: used={:?}",
                w, h, scale, used
            );

            let mut texts = Vec::new();
            collect_text_shapes(&out.shapes, &mut texts);

            let right_panel_hdr = texts
                .iter()
                .find(|(t, _)| t.contains("數值與計算面板"))
                .expect("邪龍模式開啟時右側「數值與計算面板」必須保持可見");
            assert!(
                right_panel_hdr.1.left() > w * 0.55,
                "右側面板位置異常 at {}x{} scale={}: {:?}",
                w, h, scale, right_panel_hdr.1
            );

            assert!(
                texts.iter().any(|(t, _)| t.contains("當前突破層數")),
                "邪龍模式必須顯示「當前突破層數」卡片 at {}x{} scale={}",
                w, h, scale
            );
            assert!(
                texts.iter().any(|(t, _)| t.contains("邪龍衝層曲線")),
                "邪龍模式必須顯示「邪龍衝層曲線」圖表 at {}x{} scale={}",
                w, h, scale
            );
            assert!(
                texts.iter().any(|(t, _)| t == "30x"),
                "邪龍模式底部控制列必須顯示「30x」快轉倍速 at {}x{} scale={}",
                w, h, scale
            );
        }
    }
}

#[test]
fn test_ui_regression_lv85_lock_and_independent_dummy_levels() {
    use tli_assistant::app::DummySimMode;

    fn collect_text_shapes<'a>(
        shapes: &'a [egui::epaint::ClippedShape],
        out: &mut Vec<(String, egui::Rect)>,
    ) {
        for cs in shapes {
            match &cs.shape {
                egui::Shape::Text(ts) => {
                    out.push((ts.galley.text().to_string(), ts.visual_bounding_rect()));
                }
                egui::Shape::Vec(v) => {
                    for s in v {
                        if let egui::Shape::Text(ts) = s {
                            out.push((ts.galley.text().to_string(), ts.visual_bounding_rect()));
                        }
                    }
                }
                _ => {}
            }
        }
    }

    let ctx = egui::Context::default();
    let mut app = TliDesktopApp::new_for_ctx(&ctx);
    *app.sandbox_bd_mut() = tli_assistant::models::BuildContext::default();
    app.sandbox_bd_mut().active_skills[0].name = "裂變火球".to_string();
    app.sandbox_bd_mut().active_skills[0].level = 20;
    app.sandbox_bd_mut().active_skills[0].enabled = true;
    app.sandbox_bd_mut().main_skill.base_flat_min = 640.0;
    app.sandbox_bd_mut().main_skill.base_flat_max = 960.0;
    app.sandbox_bd_mut().custom_mods_text = "+100% 元素抗性穿透\n+32% 護甲減傷穿透".to_string();
    app.recalculate_for_test();

    let lv85_dps = app.sandbox_dps_for_test();
    assert!(lv85_dps > 0.0, "Lv.85 基準 DPS 必須大於 0");
    assert!((app.sandbox_bd_mut().baseline.enemy_resistance_pct - 60.0).abs() < 1e-6);
    assert!((app.sandbox_bd_mut().baseline.enemy_armor_mit_pct - 80.0).abs() < 1e-6);

    // 1. 開啟打樁面板預設 Lv.85
    app.set_dummy_dock_open(true);
    assert_eq!(app.dummy_level_for_test(), 85);
    assert!((app.dummy_target_dps_for_test() - lv85_dps).abs() < 1e-4);

    // 2. 切到 Lv.40 木樁：打樁目標 DPS 顯著上升，但主面板 Lv.85 DPS 與 sandbox_bd 完全不受影響
    app.set_dummy_level_for_test(40);
    assert_eq!(app.dummy_level_for_test(), 40);
    let lv40_dummy_dps = app.dummy_target_dps_for_test();
    assert!(
        lv40_dummy_dps > lv85_dps * 1.5,
        "Lv.40 獨立木樁 DPS ({:.1}) 應顯著高於 Lv.85 基準 ({:.1})",
        lv40_dummy_dps,
        lv85_dps
    );
    assert!(
        (app.sandbox_dps_for_test() - lv85_dps).abs() < 1e-6,
        "切換無敵二號至 Lv.40 絕不可改變上方預估 DPS"
    );
    assert!((app.sandbox_bd_mut().baseline.enemy_resistance_pct - 60.0).abs() < 1e-6);
    assert!((app.sandbox_bd_mut().baseline.enemy_armor_mit_pct - 80.0).abs() < 1e-6);

    // 3. 開啟期間從無敵二號(Lv.40) → 邪龍 → 切回無敵二號，保留剛才選的 Lv.40，且主構築與邪龍始終為 Lv.85
    app.set_dummy_mode_for_test(&ctx, DummySimMode::Dragon);
    assert_eq!(app.dummy_level_for_test(), 40);
    assert!((app.dummy_target_dps_for_test() - lv85_dps).abs() < 1e-6);
    assert!((app.sandbox_dps_for_test() - lv85_dps).abs() < 1e-6);

    app.set_dummy_mode_for_test(&ctx, DummySimMode::Dummy);
    assert_eq!(app.dummy_level_for_test(), 40);
    assert!((app.dummy_target_dps_for_test() - lv40_dummy_dps).abs() < 1e-4);

    // 4. 多解析度與縮放檢查：Dummy(Lv.40) + 右側 Formula 頁籤（顯示唯讀 Lv.85 基準、無「建議切 Lv.85」警告、標頭全列 Y 軸齊平且右側貼齊右緣）
    app.set_right_tab_formula_for_test();
    for &(w, h) in &[(1180.0_f32, 720.0_f32), (1480.0, 880.0), (1920.0, 1080.0)] {
        for &scale in &[1.0_f32, 1.25, 1.40] {
            app.set_font_scale(&ctx, scale);
            let _ = run_headless_frame(&ctx, &mut app, w, h);
            let (used, out) = run_headless_frame(&ctx, &mut app, w, h);
            assert!(
                used.right() <= w + 4.0 && used.bottom() <= h + 4.0,
                "Lv.40 Dummy + Formula overflow at {}x{} scale={}: used={:?}",
                w, h, scale, used
            );
            let mut texts = Vec::new();
            collect_text_shapes(&out.shapes, &mut texts);
            assert!(
                texts.iter().any(|(t, _)| t.contains("Lv.85 · 抗性 60% · 護甲 80%")),
                "右側計算頁籤應顯示唯讀 Lv.85 終局基準 at {}x{} scale={}",
                w, h, scale
            );
            assert!(
                !texts.iter().any(|(t, _)| t.contains("建議切 Lv.85")),
                "無敵二號預估邪龍列不應再顯示「建議切 Lv.85」警告"
            );

            // 幾何對齊與防撐高斷言：頂部 Lv.85 膠囊垂直中心貼近 DPS 且高度不撐爆
            if let (Some((_, r_dps)), Some((_, r_lv85))) = (
                texts.iter().find(|(t, _)| t == "DPS"),
                texts.iter().find(|(t, _)| t == "Lv.85"),
            ) {
                assert!(
                    (r_lv85.center().y - r_dps.center().y).abs() <= 8.0,
                    "頂部 Lv.85 應與 DPS 垂直對齊 at {}x{} scale={}: dps={:?}, lv85={:?}",
                    w, h, scale, r_dps, r_lv85
                );
                assert!(
                    r_lv85.height() < 36.0,
                    "頂部 Lv.85 膠囊不可縱向撐爆 at {}x{} scale={}: rect={:?}",
                    w, h, scale, r_lv85
                );
            }

            // 打樁標頭列：無敵二號 / 首領征伐·邪龍 / 防禦膠囊三者 Y 軸中心齊平（偏差 <= 2.5px）
            if let (Some((_, r_d)), Some((_, r_dr)), Some((_, r_cap))) = (
                texts.iter().find(|(t, _)| t == "無敵二號"),
                texts.iter().find(|(t, _)| t == "首領征伐·邪龍"),
                texts.iter().find(|(t, _)| t.contains("Lv.40·抗0%")),
            ) {
                assert!(
                    (r_d.center().y - r_dr.center().y).abs() <= 2.5
                        && (r_d.center().y - r_cap.center().y).abs() <= 2.5,
                    "打樁標頭左側元件 Y 軸未齊平 at {}x{} scale={}: dummy={:?}, dragon={:?}, cap={:?}",
                    w, h, scale, r_d, r_dr, r_cap
                );
            }

            // 打樁標頭右側木樁選單應貼近面板右緣（不再飄在面板中段）
            if let (Some((_, r_right_panel)), Some((_, r_combo))) = (
                texts.iter().find(|(t, _)| t.contains("數值與計算面板")),
                texts.iter().find(|(t, _)| t == "Lv.40 木樁"),
            ) {
                assert!(
                    r_combo.right() > r_right_panel.left() * 0.60,
                    "打樁標頭右側下拉選單未貼近面板右緣 at {}x{} scale={}: combo={:?}, right_panel={:?}",
                    w, h, scale, r_combo, r_right_panel
                );
            }
        }
    }

    // 5. 關閉打樁面板並重開，木樁等級重設回 Lv.85
    app.set_dummy_dock_open(false);
    assert_eq!(app.dummy_level_for_test(), 85);
    app.set_dummy_dock_open(true);
    assert_eq!(app.dummy_level_for_test(), 85);
    assert!((app.dummy_target_dps_for_test() - lv85_dps).abs() < 1e-6);
}

#[test]
fn test_ui_regression_audit_split_buckets_weights_subengines_and_honest_slate_status() {
    use tli_assistant::models::{EquipmentItem, GearKind, GearSlot};

    fn collect_text_shapes<'a>(
        shapes: &'a [egui::epaint::ClippedShape],
        out: &mut Vec<(String, egui::Rect)>,
    ) {
        for cs in shapes {
            match &cs.shape {
                egui::Shape::Text(ts) => {
                    out.push((ts.galley.text().to_string(), ts.visual_bounding_rect()));
                }
                egui::Shape::Vec(v) => {
                    for s in v {
                        if let egui::Shape::Text(ts) = s {
                            out.push((ts.galley.text().to_string(), ts.visual_bounding_rect()));
                        }
                    }
                }
                _ => {}
            }
        }
    }

    let ctx = egui::Context::default();
    let mut app = TliDesktopApp::new_for_ctx(&ctx);

    // 1. 建立帶盾牌副手、純哨衛技能、多種石板狀態的 BD（須同步更新 active_skills[0]，因 recalculate 會以 slot 0 同步 main_skill）
    {
        let bd = app.sandbox_bd_mut();
        *bd = tli_assistant::models::BuildContext::blank();
        bd.active_skills[0].name = "寒霜之核".to_string();
        bd.active_skills[0].enabled = true;
        bd.active_skills[0].level = 20;
        bd.sync_main_skill_from_active_slot0();
        bd.equipped.insert(
            GearSlot::WeaponOff,
            EquipmentItem {
                id: "shield_ui".into(),
                name: "凜冬鐵盾".into(),
                slot: GearSlot::WeaponOff,
                icon_url: String::new(),
                kind: GearKind::Crafted,
                is_two_handed: false,
                base_type: "力量盾牌".into(),
                corroded: false,
                req_level: 80,
                base_stats: "+1200 護甲值".into(),
                structured_affixes: Vec::new(),
                affixes: Vec::new(),
            },
        );
        bd.custom_mods_text = "+50% 火焰傷害\n+30% 護盾充能速度".to_string();
        bd.slate_board = tli_assistant::slates::SlateBoard::default();
        let mut s_dmg = tli_assistant::slates::PlacedSlate::new(1, SlateKind::FallingStarlight, 0, 2);
        s_dmg.god = GodKind::Might;
        s_dmg.custom_raw_text = "+20% 冰冷傷害".to_string();
        let mut s_cond = tli_assistant::slates::PlacedSlate::new(2, SlateKind::FallingStarlight, 3, 2);
        s_cond.god = GodKind::Might;
        s_cond.custom_raw_text = "當生命低於 35% 時，額外 +15% 傷害".to_string();
        let mut s_unhandled = tli_assistant::slates::PlacedSlate::new(3, SlateKind::MothFire, 2, 1);
        s_unhandled.custom_raw_text = "未實作純機制詞條範例".to_string();
        let prairie = tli_assistant::slates::PlacedSlate::new(10, SlateKind::PrairieFire, 2, 2);
        bd.slate_board.slates = vec![s_dmg, s_cond, s_unhandled, prairie];
        bd.slate_board.next_uid = 11;
        app.slate_editor_ui_mut().selected_uid = Some(10);
    }
    app.recalculate_for_test();

    // 驗證右欄 10 分區 (Stats)、計算樹 (Formula) 與石板頁 (Slates) 在多解析度與縮放無溢出
    let configs = [
        (NavPage::Armory, false, "Stats 10 分區"),
        (NavPage::Armory, true, "Formula 計算樹"),
        (NavPage::Slates, false, "Slates 誠實狀態"),
    ];
    for &(w, h) in &[(1180.0_f32, 720.0_f32), (1480.0, 1400.0)] {
        for &scale in &[1.0_f32, 1.40] {
            app.set_font_scale(&ctx, scale);
            for &(page, use_formula, label) in &configs {
                app.set_nav_page(page);
                if use_formula {
                    app.set_right_tab_formula_for_test();
                } else {
                    app.set_right_tab_stats_for_test();
                }
                let _ = run_headless_frame(&ctx, &mut app, w, h);
                let (used, output) = run_headless_frame(&ctx, &mut app, w, h);
                assert!(
                    used.right() <= w + 4.0 && used.bottom() <= h + 4.0,
                    "Overflow on {} at {}x{} scale={}: used={:?}",
                    label,
                    w,
                    h,
                    scale,
                    used
                );

                let mut texts = Vec::new();
                collect_text_shapes(&output.shapes, &mut texts);
                if page == NavPage::Armory && use_formula {
                    if h >= 1000.0 && (scale - 1.0).abs() < 0.01 {
                        assert!(
                            texts.iter().any(|(t, _)| t.contains("子引擎 B. 哨衛 DPS")),
                            "計算樹應渲染子引擎 B. 哨衛 DPS; found={:?}",
                            texts.iter().map(|(t, _)| t.as_str()).filter(|t| t.contains("子引擎") || t.contains(". ")).collect::<Vec<_>>()
                        );
                        if let Some((_, rect)) = texts.iter().find(|(t, _)| t.contains("2. 傷害加成 (Inc)")) {
                            let click_pos = egui::pos2(rect.left() - 8.0, rect.center().y);
                            for pressed in [true, false] {
                                let raw = egui::RawInput {
                                    screen_rect: Some(egui::Rect::from_min_size(
                                        egui::Pos2::ZERO,
                                        egui::vec2(w, h),
                                    )),
                                    events: vec![
                                        egui::Event::PointerMoved(click_pos),
                                        egui::Event::PointerButton {
                                            pos: click_pos,
                                            button: egui::PointerButton::Primary,
                                            pressed,
                                            modifiers: egui::Modifiers::NONE,
                                        },
                                    ],
                                    ..Default::default()
                                };
                                let _ = ctx.run(raw, |ctx| app.render_ui_frame(ctx));
                            }
                            let (used_exp, out_exp) = run_headless_frame(&ctx, &mut app, w, h);
                            assert!(
                                used_exp.right() <= w + 4.0 && used_exp.bottom() <= h + 4.0,
                                "Expanded Formula overflow at {}x{}: used={:?}",
                                w, h, used_exp
                            );
                            let mut exp_texts = Vec::new();
                            collect_text_shapes(&out_exp.shapes, &mut exp_texts);
                            let dbg_lines: Vec<&str> = exp_texts
                                .iter()
                                .map(|(t, _)| t.as_str())
                                .filter(|t| {
                                    t.contains("權重")
                                        || t.contains("基礎 Inc")
                                        || t.contains("火焰")
                                        || t.contains("自訂")
                                })
                                .collect();
                            assert!(
                                exp_texts.iter().any(|(t, _)| t.contains("權重 0% · 無對應元素切片")),
                                "展開 2. 傷害加成 (Inc) 後應對無效 +50% 火焰傷害顯示 (權重 0% · 無對應元素切片); dbg={:?}",
                                dbg_lines
                            );
                        }
                    }
                } else if page == NavPage::Slates && h >= 1000.0 && (scale - 1.0).abs() < 0.01 {
                    assert!(
                        texts.iter().any(|(t, _)| t.contains("✔ 已計入 DPS")),
                        "Slates 應顯示誠實的 ✔ 已計入 DPS 標記; texts={:?}",
                        texts.iter().map(|(t, _)| t.as_str()).filter(|t| t.contains("DPS") || t.contains("條件") || t.contains("未計入")).collect::<Vec<_>>()
                    );
                    assert!(
                        texts.iter().any(|(t, _)| t.contains("條件詞綴（請至右側「條件」頁勾選）")),
                        "Slates 應顯示 ⏸ 條件詞綴 誠實標記"
                    );
                    assert!(
                        texts.iter().any(|(t, _)| t.contains("未計入計算（純觸發機制／尚無數值公式）")),
                        "Slates 應顯示 ⚠ 未計入計算 誠實標記; texts={:?}",
                        texts.iter().map(|(t, _)| t.as_str()).filter(|t| t.contains("已計入") || t.contains("條件") || t.contains("未計入") || t.contains("範例") || t.contains("來源")).collect::<Vec<_>>()
                    );
                }
            }
        }
    }
}

#[test]
fn test_ui_regression_all_modals_right_tabs_and_follower_no_overflow() {
    let viewports = [(1180.0_f32, 720.0_f32), (1440.0, 800.0), (1920.0, 1080.0)];
    let font_scales = [1.00_f32, 1.25, 1.40];

    let ctx = egui::Context::default();
    let mut app = TliDesktopApp::new_for_ctx(&ctx);
    app.sandbox_bd_mut().slate_board = tli_assistant::slates::SlateBoard::default();
    app.sandbox_bd_mut().follower.enabled = true;
    if let Some(letter) = tli_assistant::tlidb_followers::FOLLOWER_LETTERS.first() {
        app.sandbox_bd_mut().follower.apply_letter(letter);
    }
    app.sandbox_bd_mut().follower.rarity = tli_assistant::tlidb_followers::FollowerRarity::Rare;
    app.sandbox_bd_mut().follower.custom_affix_text = "+15% 額外傷害".to_string();
    app.recalculate_for_test();

    for &(w, h) in &viewports {
        for &scale in &font_scales {
            app.set_font_scale(&ctx, scale);

            // 1. All 4 right-panel tabs on Armory & Follower
            app.close_modal_for_test();
            for &page in &[NavPage::Armory, NavPage::Follower, NavPage::Settings] {
                app.set_nav_page(page);
                for tab_idx in 0..4 {
                    app.set_right_tab_index_for_test(tab_idx);
                    let _ = run_headless_frame(&ctx, &mut app, w, h);
                    let (used, output) = run_headless_frame(&ctx, &mut app, w, h);
                    assert!(
                        used.right() <= w + 4.0 && used.bottom() <= h + 4.0,
                        "Overflow on {:?} right_tab={} at {}x{} scale={}: used={:?}",
                        page,
                        tab_idx,
                        w,
                        h,
                        scale,
                        used
                    );
                    assert!(!output.shapes.is_empty());
                }
            }

            // 2. All previously uncovered utility & picker modals
            app.set_nav_page(NavPage::Armory);
            app.set_right_tab_stats_for_test();
            let modal_cases: [(&str, fn(&mut TliDesktopApp)); 5] = [
                ("HeroPicker", |a| a.open_hero_picker_for_test()),
                ("ModularAffixPicker", |a| a.open_modular_affix_picker_for_test(0)),
                ("FeedbackReport", |a| a.open_feedback_modal_for_test()),
                ("ConfirmReset", |a| a.open_confirm_reset_modal_for_test()),
                ("UpdateDialog", |a| a.open_update_dialog_for_test()),
            ];
            for (name, opener) in modal_cases {
                opener(&mut app);
                let _ = run_headless_frame(&ctx, &mut app, w, h);
                let (used, output) = run_headless_frame(&ctx, &mut app, w, h);
                assert!(
                    used.right().is_finite() && used.bottom().is_finite(),
                    "NaN/Inf rect in modal {} at {}x{} scale={}",
                    name,
                    w,
                    h,
                    scale
                );
                assert!(
                    used.right() <= w + 4.0 && used.bottom() <= h + 4.0,
                    "Overflow in modal {} at {}x{} scale={}: used={:?}",
                    name,
                    w,
                    h,
                    scale,
                    used
                );
                assert!(!output.shapes.is_empty());
            }
            app.close_modal_for_test();
        }
    }
}

#[test]
fn test_ui_regression_e2e_simulated_interactions_and_dps_reactivity() {
    let ctx = egui::Context::default();
    let mut app = TliDesktopApp::new_for_ctx(&ctx);
    *app.sandbox_bd_mut() = tli_assistant::models::BuildContext::default();
    app.recalculate_for_test();

    // Step 1: Select hero + active skill + weapon -> DPS must become > 0
    app.sandbox_bd_mut().hero.hero_name = "聖槍 卡里諾".to_string();
    app.sandbox_bd_mut().hero.trait_name = "榮光遊俠".to_string();
    app.equip_active_skill_by_name_for_test(0, "寒冰射擊");
    app.open_equipment_modal_for_test(tli_assistant::models::GearSlot::WeaponMain);
    if let Some(base) = tli_assistant::tlidb_crafted::craft_bases_for_slot(
        tli_assistant::models::GearSlot::WeaponMain,
        false,
    )
    .first()
    {
        app.gear_editor_mut()
            .load_craft_base(tli_assistant::models::GearSlot::WeaponMain, base);
    }
    app.gear_editor_mut().entries.push(
        tli_assistant::models::GearAffixEntry::from_template(
            tli_assistant::models::GearAffixSection::Prefix,
            "T0",
            "進階詞綴",
            "該裝備物理傷害提高 +(80–95)%",
            "",
            false,
            None,
        ),
    );
    let weapon = app
        .gear_editor_mut()
        .build_equipment_item(tli_assistant::models::GearSlot::WeaponMain);
    app.sandbox_bd_mut()
        .equipped
        .insert(tli_assistant::models::GearSlot::WeaponMain, weapon);
    app.close_modal_for_test();
    app.recalculate_for_test();
    let dps_after_weapon = app.sandbox_dps_for_test();
    assert!(
        dps_after_weapon.is_finite() && dps_after_weapon > 0.0,
        "裝備主手武器與主動技能後 DPS 應 > 0，實際={}",
        dps_after_weapon
    );

    // Step 2: Add Vorax gloves with flat cold damage -> DPS must increase
    if let Some(vbase) = tli_assistant::tlidb_crafted::vorax_bases_for_slot(
        tli_assistant::models::GearSlot::Gloves,
    )
    .first()
    {
        app.gear_editor_mut()
            .load_craft_base(tli_assistant::models::GearSlot::Gloves, vbase);
    }
    app.gear_editor_mut().entries.push(
        tli_assistant::models::GearAffixEntry::from_template(
            tli_assistant::models::GearAffixSection::Prefix,
            "T1",
            "進階詞綴",
            "攻擊和法術附加 (40–48) - (54–62) 點冰冷傷害",
            "",
            false,
            None,
        ),
    );
    let gloves = app
        .gear_editor_mut()
        .build_equipment_item(tli_assistant::models::GearSlot::Gloves);
    app.sandbox_bd_mut()
        .equipped
        .insert(tli_assistant::models::GearSlot::Gloves, gloves);
    app.recalculate_for_test();
    let dps_after_gloves = app.sandbox_dps_for_test();
    assert!(
        dps_after_gloves > dps_after_weapon,
        "裝上點傷渴血手套後 DPS 應提升：before={}, after={}",
        dps_after_weapon,
        dps_after_gloves
    );

    // Step 3: Add Six-God Slate with +18% More Cold Damage -> DPS must increase
    let sq_uid = app
        .sandbox_bd_mut()
        .slate_board
        .try_add_slate(SlateKind::SixGodSquare)
        .unwrap();
    if let Some(s) = app.sandbox_bd_mut().slate_board.get_mut(sq_uid) {
        s.god = GodKind::Might;
        s.custom_raw_text = "額外 +18% 冰冷傷害 （神格生效上限：1）".to_string();
    }
    app.recalculate_for_test();
    let dps_after_slate = app.sandbox_dps_for_test();
    assert!(
        dps_after_slate > dps_after_gloves,
        "放上額外冰冷傷石板後 DPS 應提升：before={}, after={}",
        dps_after_gloves,
        dps_after_slate
    );

    // Step 4: Verify Armory 5-link pentagram at 1180x720 (100%) BEFORE widening ctx to 1440x800
    fn collect_text_shapes(
        shapes: &[egui::epaint::ClippedShape],
        out: &mut Vec<(String, egui::Rect)>,
    ) {
        for cs in shapes {
            match &cs.shape {
                egui::Shape::Text(ts) => {
                    out.push((ts.galley.text().to_string(), ts.visual_bounding_rect()));
                }
                egui::Shape::Vec(v) => {
                    for s in v {
                        if let egui::Shape::Text(ts) = s {
                            out.push((ts.galley.text().to_string(), ts.visual_bounding_rect()));
                        }
                    }
                }
                _ => {}
            }
        }
    }
    for &(w, h, scale) in &[(1180.0_f32, 720.0_f32, 1.0_f32), (1440.0, 800.0, 1.40)] {
        app.set_font_scale(&ctx, scale);
        app.set_nav_page(NavPage::Armory);
        let _ = run_headless_frame(&ctx, &mut app, w, h);
        let (used, out) = run_headless_frame(&ctx, &mut app, w, h);
        assert!(
            used.right() <= w + 4.0 && used.bottom() <= h + 4.0,
            "Armory 技能星陣在 {}x{} scale={} 不應溢位：used={:?}",
            w,
            h,
            scale,
            used
        );
        let mut arm_texts = Vec::new();
        collect_text_shapes(&out.shapes, &mut arm_texts);
        assert!(
            arm_texts
                .iter()
                .any(|(t, r)| t.contains("寒冰射擊") && r.bottom() <= h),
            "Armory 技能星陣主技能應完整可見 ({}x{} scale={})",
            w,
            h,
            scale
        );
    }

    // Step 5: Simulate real pointer click on right-panel "計算樹" tab and verify render & SkillPicker count
    app.set_font_scale(&ctx, 1.0);
    let _ = run_headless_frame(&ctx, &mut app, 1440.0, 800.0);
    let (_, out_armory) = run_headless_frame(&ctx, &mut app, 1440.0, 800.0);
    let mut texts = Vec::new();
    collect_text_shapes(&out_armory.shapes, &mut texts);
    if let Some((_, rect)) = texts.iter().find(|(t, r)| t.contains("計算") && r.left() > 800.0) {
        let click_pos = rect.center();
        for pressed in [true, false] {
            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1440.0, 800.0),
                )),
                events: vec![
                    egui::Event::PointerMoved(click_pos),
                    egui::Event::PointerButton {
                        pos: click_pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
                ..Default::default()
            };
            let _ = ctx.run(raw, |ctx| app.render_ui_frame(ctx));
        }
        let (used_after_click, out_after_click) = run_headless_frame(&ctx, &mut app, 1440.0, 800.0);
        assert!(
            used_after_click.right() <= 1444.0 && used_after_click.bottom() <= 804.0,
            "點擊右側計算樹後不應溢位：used={:?}",
            used_after_click
        );
        assert!(!out_after_click.shapes.is_empty());
    }

    let status_msg = app.status_message_for_test().to_string();
    let garbled = tli_assistant::visual_verify::scan_build_for_garbled_text(
        app.sandbox_bd_mut(),
        &status_msg,
    );
    assert!(
        garbled.is_empty(),
        "端對端構築不應出現 UTF-8 亂碼：{:?}",
        garbled
    );

    // SkillPicker title dynamically matches FULL_ACTIVE_SKILLS.len() (never stale 214)
    app.set_nav_page(NavPage::Armory);
    app.open_active_skill_picker_for_test(0);
    let _ = run_headless_frame(&ctx, &mut app, 1440.0, 800.0);
    let (_, out_sk) = run_headless_frame(&ctx, &mut app, 1440.0, 800.0);
    let mut sk_texts = Vec::new();
    collect_text_shapes(&out_sk.shapes, &mut sk_texts);
    let expected_cnt = format!(
        "編年史全 {} 項",
        tli_assistant::tlidb_skills::FULL_ACTIVE_SKILLS.len()
    );
    assert!(
        sk_texts.iter().any(|(t, _)| t.contains(&expected_cnt)),
        "主動技能選擇器標題應動態顯示 '{}'，而非過時數字",
        expected_cnt
    );
    app.close_modal_for_test();
}
