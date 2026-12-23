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
        NavPage::Slates,
        NavPage::PactAndFate,
        NavPage::CustomAndDefense,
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
    use tli_assistant::models::GearSlot;
    use tli_assistant::tlidb_gear::TLIDB_LEGENDARY_GEAR;

    let ctx = egui::Context::default();
    let mut app = TliDesktopApp::new_for_ctx(&ctx);
    app.set_nav_page(NavPage::Armory);

    let viewports = [(1180.0_f32, 720.0_f32), (1480.0, 880.0), (1920.0, 1080.0)];
    let font_scales = [1.0_f32, 1.25, 1.40];

    for &(w, h) in &viewports {
        for &scale in &font_scales {
            app.set_font_scale(&ctx, scale);

            // 1. Stage 1: BasePicker view on WeaponMain
            app.open_equipment_modal_for_test(GearSlot::WeaponMain);
            app.gear_editor_mut().view = tli_assistant::gear_ui::GearEditorView::BasePicker;
            let _ = run_headless_frame(&ctx, &mut app, w, h);
            let (used, _) = run_headless_frame(&ctx, &mut app, w, h);
            assert!(
                used.right() <= w + 4.0 && used.bottom() <= h + 4.0,
                "Equipment BasePicker overflow at {}x{} scale={}: used={:?}",
                w, h, scale, used
            );

            // 2. Stage 2: ItemEditor view with Legendary + Corroded affixes
            let leg = &TLIDB_LEGENDARY_GEAR[0];
            app.gear_editor_mut().load_legendary(GearSlot::WeaponMain, leg);
            let _ = run_headless_frame(&ctx, &mut app, w, h);
            let (used2, _) = run_headless_frame(&ctx, &mut app, w, h);
            assert!(
                used2.right() <= w + 4.0 && used2.bottom() <= h + 4.0,
                "Equipment ItemEditor overflow at {}x{} scale={}: used={:?}",
                w, h, scale, used2
            );
        }
    }
}
