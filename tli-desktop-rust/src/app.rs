use crate::assets::{
    default_gear_slot_icon_url, extract_template_numbers, format_affix_template_with_values,
    skill_matches_tag, IconCache, AFFIX_CATEGORIES, AFFIX_TEMPLATES, GEAR_PRESETS, HERO_PRESETS,
    MEMORY_PRESETS, SKILL_FILTER_TAGS, SKILL_PRESETS, SUPPORT_PRESETS,
};
use crate::calculator::{calculate_marginal_gains, compare_builds, BuildDiff};
use crate::capture::{capture_clipboard_image_base64, capture_primary_screen_base64};
use crate::llm::{extract_tooltip_lines_from_image, LlmConfig, LlmProviderKind};
use crate::models::{
    BuildContext, DamageBucket, EquipmentItem, GearSlot, ParsedAffix, SlateNode, VerificationStatus,
};
use crate::ocr::parse_affix_block;
use crate::ui_widgets::{
    beveled_panel, paint_beveled_frame, paint_cyan_circuit_lines, paint_geared_hex_socket,
    paint_gradient_bar, paint_segmented_res_bar, paint_support_gem_socket, ARCANE_BLUE,
    ARCANE_CYAN, BG_CANVAS, BG_INNER_CARD, BG_PANEL_DARK, BG_RAIL, BRONZE_BORDER, BRONZE_DARK,
    EMBER_GOLD, EMBER_ORANGE, GREEN_UP, RARITY_LEGENDARY, RARITY_PRECIOUS, RARITY_RARE, RED_DOWN,
    STEEL_BORDER, STEEL_DARK, TEXT_LIGHT, TEXT_MUTED,
};
use eframe::egui;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NavPage {
    Armory,
    SlatesAndPact,
    CustomAndDefense,
    Settings,
}

impl NavPage {
    fn all() -> &'static [(NavPage, &'static str, &'static str)] {
        &[
            (NavPage::Armory, "🔥", "軍械庫"),
            (NavPage::SlatesAndPact, "🪨", "石板契靈"),
            (NavPage::CustomAndDefense, "📝", "詞條生存"),
            (NavPage::Settings, "⚙", "設定"),
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RightTab {
    Stats,
    Formula,
    Conditions,
    Analysis,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GearModalTab {
    Presets,
    Craft,
    OcrAndRaw,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ActiveModal {
    None,
    HeroPicker,
    MemoryEditor(usize),
    CoreSkill,
    SupportGem(usize),
    Equipment(GearSlot),
}

pub struct TliDesktopApp {
    baseline_bd: BuildContext,
    sandbox_bd: BuildContext,
    include_unverified: bool,
    nav_page: NavPage,
    right_tab: RightTab,
    active_modal: ActiveModal,
    icon_cache: IconCache,

    // Modal editors state
    gear_modal_tab: GearModalTab,
    edit_gear_name: String,
    edit_gear_icon_url: String,
    edit_gear_text: String,
    edit_gear_preview: Vec<ParsedAffix>,
    edit_support_name: String,
    edit_support_more: f64,

    // Modal search & crafting filters
    hero_search: String,
    skill_search: String,
    skill_filter_tag: String,
    support_search: String,
    craft_category: String,
    craft_template_idx: usize,
    craft_val1: f64,
    craft_val2: f64,
    mem_craft_category: String,
    mem_craft_template_idx: usize,
    mem_craft_val1: f64,
    mem_craft_val2: f64,

    // Slate editor state
    new_slate_name: String,
    new_slate_text: String,

    // Pluggable LLM config
    llm_config: LlmConfig,
    status_message: String,
}

impl TliDesktopApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        configure_cjk_fonts(&cc.egui_ctx);
        apply_style_c_theme(&cc.egui_ctx);
        let initial = BuildContext::default();
        let (init_v1, init_v2) = AFFIX_TEMPLATES
            .first()
            .map(|t| extract_template_numbers(t.mod_text))
            .unwrap_or((25.0, 50.0));
        Self {
            baseline_bd: initial.clone(),
            sandbox_bd: initial,
            include_unverified: false,
            nav_page: NavPage::Armory,
            right_tab: RightTab::Stats,
            active_modal: ActiveModal::None,
            icon_cache: IconCache::new(),
            gear_modal_tab: GearModalTab::Presets,
            edit_gear_name: String::new(),
            edit_gear_icon_url: String::new(),
            edit_gear_text: String::new(),
            edit_gear_preview: Vec::new(),
            edit_support_name: String::new(),
            edit_support_more: 25.0,
            hero_search: String::new(),
            skill_search: String::new(),
            skill_filter_tag: "全部".to_string(),
            support_search: String::new(),
            craft_category: "全部".to_string(),
            craft_template_idx: 0,
            craft_val1: init_v1,
            craft_val2: init_v2,
            mem_craft_category: "全部".to_string(),
            mem_craft_template_idx: 0,
            mem_craft_val1: init_v1,
            mem_craft_val2: init_v2,
            new_slate_name: "神格石板 #1".to_string(),
            new_slate_text: "額外 +12% 傷害\n+25% 暴擊傷害".to_string(),
            llm_config: LlmConfig::default(),
            status_message: "就緒：直接點擊英雄、追憶、六角核心技能、輔助寶石或 5×2 裝備格即可開啟彈窗選配。".to_string(),
        }
    }

    fn open_gear_modal(&mut self, slot: GearSlot) {
        if let Some(item) = self.sandbox_bd.equipped.get(&slot) {
            self.edit_gear_name = item.name.clone();
            self.edit_gear_icon_url = if item.icon_url.is_empty() {
                default_gear_slot_icon_url(slot).to_string()
            } else {
                item.icon_url.clone()
            };
            self.edit_gear_text = item
                .affixes
                .iter()
                .map(|a| a.raw_text.as_str())
                .collect::<Vec<_>>()
                .join("\n");
            self.edit_gear_preview = item.affixes.clone();
            self.gear_modal_tab = GearModalTab::Craft;
        } else {
            self.edit_gear_name = format!("新{}", slot.label_zh());
            self.edit_gear_icon_url = default_gear_slot_icon_url(slot).to_string();
            self.edit_gear_text.clear();
            self.edit_gear_preview.clear();
            self.gear_modal_tab = GearModalTab::Presets;
        }
        self.active_modal = ActiveModal::Equipment(slot);
    }

    fn sync_edit_gear_text_from_preview(&mut self) {
        self.edit_gear_text = self
            .edit_gear_preview
            .iter()
            .map(|a| a.raw_text.as_str())
            .collect::<Vec<_>>()
            .join("\n");
    }

    fn open_support_modal(&mut self, slot_idx: usize) {
        self.support_search.clear();
        if let Some(&m) = self
            .sandbox_bd
            .main_skill
            .support_more_multipliers_pct
            .get(slot_idx)
        {
            self.edit_support_more = m;
            self.edit_support_name = self
                .sandbox_bd
                .main_skill
                .support_names
                .get(slot_idx)
                .cloned()
                .unwrap_or_else(|| format!("輔助技能 #{}", slot_idx + 1));
        } else {
            self.edit_support_more = 25.0;
            self.edit_support_name = format!("輔助技能 #{}", slot_idx + 1);
        }
        self.active_modal = ActiveModal::SupportGem(slot_idx);
    }

    fn run_image_ocr(&mut self, target_slot: GearSlot, img_result: Result<(String, usize, usize), String>) {
        match img_result {
            Ok((b64, w, h)) => {
                self.status_message = format!(
                    "已擷取影像 ({}x{})，正在透過 {} 解析...",
                    w,
                    h,
                    self.llm_config.provider.label()
                );
                match extract_tooltip_lines_from_image(&self.llm_config, &b64) {
                    Ok(lines) => {
                        self.edit_gear_name = format!("OCR {}", target_slot.label_zh());
                        self.edit_gear_icon_url = default_gear_slot_icon_url(target_slot).to_string();
                        self.edit_gear_text = lines.join("\n");
                        self.edit_gear_preview = parse_affix_block(&self.edit_gear_text, 0.80, 0.85);
                        self.gear_modal_tab = GearModalTab::OcrAndRaw;
                        self.active_modal = ActiveModal::Equipment(target_slot);
                        self.status_message = format!(
                            "OCR 解析完成：共 {} 條詞綴（請在彈窗確認後儲存）。",
                            self.edit_gear_preview.len()
                        );
                    }
                    Err(err) => {
                        self.status_message = format!("影像解析失敗：{}", err);
                    }
                }
            }
            Err(err) => {
                self.status_message = err;
            }
        }
    }
}

fn item_rarity_color(item: Option<&EquipmentItem>) -> egui::Color32 {
    let Some(it) = item else {
        return STEEL_BORDER;
    };
    let has_more_or_taken = it.affixes.iter().any(|a| {
        matches!(
            a.bucket,
            DamageBucket::MoreDamage | DamageBucket::DamageTaken | DamageBucket::DoubleDamageChance
        )
    });
    if it.affixes.len() >= 4 || has_more_or_taken {
        RARITY_LEGENDARY
    } else if it.affixes.len() >= 2 {
        RARITY_PRECIOUS
    } else {
        RARITY_RARE
    }
}

fn format_dps_human(dps: f64) -> String {
    if dps >= 1_000_000.0 {
        format!("{:.2}M", dps / 1_000_000.0)
    } else if dps >= 10_000.0 {
        format!("{:.1}K", dps / 1_000.0)
    } else {
        format!("{:.2}", dps)
    }
}

impl eframe::App for TliDesktopApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.icon_cache.poll(ctx);
        let diff = compare_builds(&self.baseline_bd, &self.sandbox_bd, self.include_unverified);

        // 1. Style C Beveled Bronze-Steel Top HUD Bar
        egui::TopBottomPanel::top("style_c_top_hud")
            .frame(egui::Frame::none().fill(BG_CANVAS).inner_margin(egui::Margin::symmetric(10.0, 8.0)))
            .show(ctx, |ui| {
                let bg_idx = ui.painter().add(egui::Shape::Noop);
                let inner_idx = ui.painter().add(egui::Shape::Noop);
                let resp = egui::Frame::none()
                    .inner_margin(egui::Margin::symmetric(14.0, 8.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            // Circular Hero Portrait + Bronze Ring
                            let (h_rect, h_resp) = ui.allocate_exact_size(egui::vec2(48.0, 48.0), egui::Sense::click());
                            ui.painter().circle(
                                h_rect.center(),
                                23.0,
                                BG_INNER_CARD,
                                egui::Stroke::new(2.4_f32, BRONZE_BORDER),
                            );
                            if let Some(tex) = self.icon_cache.get_or_request(ctx, &self.sandbox_bd.hero.icon_url) {
                                egui::Image::new(tex)
                                    .rounding(egui::Rounding::same(22.0))
                                    .paint_at(ui, h_rect.shrink(3.0));
                            }
                            if h_resp.on_hover_text("點擊開啟英雄選擇與特性彈窗").clicked() {
                                self.active_modal = ActiveModal::HeroPicker;
                            }

                            // Mini Core Skill Gear Badge
                            let (s_rect, s_resp) = ui.allocate_exact_size(egui::vec2(40.0, 40.0), egui::Sense::click());
                            ui.painter().circle(
                                s_rect.center(),
                                18.5,
                                BG_INNER_CARD,
                                egui::Stroke::new(2.0_f32, EMBER_ORANGE),
                            );
                            if let Some(tex) = self.icon_cache.get_or_request(ctx, &self.sandbox_bd.main_skill.icon_url) {
                                egui::Image::new(tex)
                                    .rounding(egui::Rounding::same(16.0))
                                    .paint_at(ui, s_rect.shrink(3.0));
                            }
                            if s_resp.on_hover_text("點擊編輯核心技能數值").clicked() {
                                self.active_modal = ActiveModal::CoreSkill;
                            }

                            ui.add_space(6.0);
                            // Big Style C Ember-Orange DPS Readout + Green Diff Pill
                            ui.colored_label(
                                EMBER_ORANGE,
                                egui::RichText::new(format_dps_human(diff.sandbox_dps))
                                    .size(26.0)
                                    .strong(),
                            );
                            ui.colored_label(
                                TEXT_LIGHT,
                                egui::RichText::new("DPS").size(16.0).strong(),
                            );

                            let (pill_bg, pill_fg) = if diff.delta_pct > 0.05 {
                                (egui::Color32::from_rgb(18, 66, 42), GREEN_UP)
                            } else if diff.delta_pct < -0.05 {
                                (egui::Color32::from_rgb(76, 22, 26), RED_DOWN)
                            } else {
                                (egui::Color32::from_rgb(28, 36, 48), TEXT_MUTED)
                            };
                            egui::Frame::none()
                                .fill(pill_bg)
                                .stroke(egui::Stroke::new(1.0_f32, pill_fg.gamma_multiply(0.6)))
                                .rounding(egui::Rounding::same(12.0))
                                .inner_margin(egui::Margin::symmetric(9.0, 3.0))
                                .show(ui, |ui| {
                                    ui.colored_label(
                                        pill_fg,
                                        egui::RichText::new(format!("{:+.1}%", diff.delta_pct)).size(13.0).strong(),
                                    );
                                });

                            ui.add_space(10.0);
                            if ui.button("📌 鎖定初版").clicked() {
                                self.baseline_bd = self.sandbox_bd.clone();
                                self.status_message = "已將目前構築鎖定為「初版 BD 基準快照」。".to_string();
                            }
                            if ui.button("↩ 還原").clicked() {
                                self.sandbox_bd = self.baseline_bd.clone();
                                self.status_message = "已還原至初版 BD 基準快照。".to_string();
                            }

                            // Right side: Style C Glowing Cyan OCR Button + Import/Export
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let ocr_btn = egui::Button::new(
                                    egui::RichText::new("📋 剪貼簿截圖 OCR")
                                        .size(13.5)
                                        .color(TEXT_LIGHT)
                                        .strong(),
                                )
                                .fill(egui::Color32::from_rgb(22, 68, 92))
                                .stroke(egui::Stroke::new(1.5_f32, ARCANE_CYAN))
                                .rounding(egui::Rounding::same(6.0))
                                .min_size(egui::vec2(150.0, 34.0));
                                if ui.add(ocr_btn).clicked() {
                                    let res = capture_clipboard_image_base64();
                                    self.run_image_ocr(GearSlot::WeaponMain, res);
                                }

                                if ui.button("💾 匯出").clicked() {
                                    if let Some(path) = rfd::FileDialog::new()
                                        .set_file_name("tli_build.json")
                                        .save_file()
                                    {
                                        if let Ok(json) = serde_json::to_string_pretty(&self.sandbox_bd) {
                                            let _ = std::fs::write(&path, json);
                                            self.status_message = format!("已匯出至 {}", path.display());
                                        }
                                    }
                                }
                                if ui.button("📂 匯入").clicked() {
                                    if let Some(path) = rfd::FileDialog::new()
                                        .add_filter("JSON", &["json"])
                                        .pick_file()
                                    {
                                        if let Ok(content) = std::fs::read_to_string(&path) {
                                            if let Ok(loaded) = serde_json::from_str::<BuildContext>(&content) {
                                                self.sandbox_bd = loaded.clone();
                                                self.baseline_bd = loaded;
                                                self.status_message = format!("已匯入 BD：{}", path.display());
                                            }
                                        }
                                    }
                                }
                            });
                        });
                    });

                let rect = resp.response.rect;
                ui.painter().set(
                    bg_idx,
                    egui::Shape::rect_filled(rect, egui::Rounding::same(8.0), BG_PANEL_DARK),
                );
                ui.painter().set(
                    inner_idx,
                    egui::Shape::rect_stroke(rect, egui::Rounding::same(8.0), egui::Stroke::new(2.0_f32, BRONZE_BORDER)),
                );
            });

        // 2. Bottom Compact Status Bar
        egui::TopBottomPanel::bottom("status_bar")
            .frame(
                egui::Frame::none()
                    .fill(BG_RAIL)
                    .stroke(egui::Stroke::new(1.0_f32, STEEL_DARK))
                    .inner_margin(egui::Margin::symmetric(12.0, 4.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.colored_label(TEXT_MUTED, &self.status_message);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.checkbox(&mut self.include_unverified, "模擬包含 Unverified");
                        ui.separator();
                        if ui.small_button("🔄 重試圖示").clicked() {
                            self.icon_cache.retry_failed();
                        }
                        ui.colored_label(
                            TEXT_MUTED,
                            format!(
                                "TLIDB 圖示快取: {} (佇列 {})",
                                self.icon_cache.loaded_count(),
                                self.icon_cache.pending_count()
                            ),
                        );
                    });
                });
            });

        // 3. Style B Narrow Left Navigation Rail
        egui::SidePanel::left("style_b_left_rail")
            .resizable(false)
            .exact_width(74.0)
            .frame(
                egui::Frame::none()
                    .fill(BG_RAIL)
                    .stroke(egui::Stroke::new(1.0_f32, STEEL_DARK))
                    .inner_margin(egui::Margin::symmetric(5.0, 10.0)),
            )
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    for (page, icon, label) in NavPage::all() {
                        let active = self.nav_page == *page;
                        let (rect, resp) = ui.allocate_exact_size(egui::vec2(62.0, 56.0), egui::Sense::click());
                        let bg = if active {
                            egui::Color32::from_rgb(36, 28, 28)
                        } else if resp.hovered() {
                            egui::Color32::from_rgb(22, 28, 40)
                        } else {
                            egui::Color32::TRANSPARENT
                        };
                        ui.painter().rect_filled(rect, egui::Rounding::same(8.0), bg);
                        if active {
                            let ind = egui::Rect::from_min_size(
                                egui::pos2(rect.left(), rect.top() + 8.0),
                                egui::vec2(3.5, rect.height() - 16.0),
                            );
                            ui.painter().rect_filled(ind, egui::Rounding::same(2.0), EMBER_ORANGE);
                        }
                        let fg = if active { EMBER_ORANGE } else if resp.hovered() { TEXT_LIGHT } else { TEXT_MUTED };
                        ui.painter().text(
                            egui::pos2(rect.center().x, rect.center().y - 9.0),
                            egui::Align2::CENTER_CENTER,
                            *icon,
                            egui::FontId::proportional(19.0),
                            fg,
                        );
                        ui.painter().text(
                            egui::pos2(rect.center().x, rect.center().y + 14.0),
                            egui::Align2::CENTER_CENTER,
                            *label,
                            egui::FontId::proportional(11.0),
                            fg,
                        );
                        if resp.clicked() {
                            self.nav_page = *page;
                        }
                        ui.add_space(6.0);
                    }
                });
            });

        // 4. Center Workspace
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(BG_CANVAS).inner_margin(egui::Margin::same(14.0)))
            .show(ctx, |ui| match self.nav_page {
                NavPage::Armory => self.ui_armory_split_view(ui, &diff),
                NavPage::SlatesAndPact => self.ui_slates_pact_page(ui),
                NavPage::CustomAndDefense => self.ui_custom_defense_page(ui),
                NavPage::Settings => self.ui_settings_page(ui),
            });

        // 5. Floating Modal Popups (NO page jumping!)
        self.render_active_modal(ctx);
    }
}

impl TliDesktopApp {
    /// Style C 主畫面：左右對稱斜角金屬面板（左：英雄+3追憶列 + 六角技能5輔 + 5×2裝備庫；右：4分頁數據HUD）
    fn ui_armory_split_view(&mut self, ui: &mut egui::Ui, diff: &BuildDiff) {
        let total_w = ui.available_width();
        let gap = 12.0_f32;
        let scrollbar_clearance = 18.0_f32;
        let usable_w = (total_w - gap - scrollbar_clearance).max(600.0);
        let left_w = (usable_w * 0.51).floor();
        let right_w = (usable_w - left_w).floor();

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;

            // LEFT BRONZE-BEVELED ARMORY PANEL
            ui.allocate_ui_with_layout(
                egui::vec2(left_w, ui.available_height()),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("left_armory_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            beveled_panel(ui, BRONZE_BORDER, BRONZE_DARK, |ui| {
                                self.ui_hero_and_memories_row(ui);
                                ui.add_space(10.0);
                                self.ui_core_skill_tree(ui);
                                ui.add_space(10.0);
                                self.ui_equipment_5x2_grid(ui);
                            });
                        });
                },
            );

            ui.add_space(gap);

            // RIGHT STEEL-BEVELED ANALYTICS PANEL
            ui.allocate_ui_with_layout(
                egui::vec2(right_w, ui.available_height()),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("right_analytics_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            beveled_panel(ui, STEEL_BORDER, STEEL_DARK, |ui| {
                                self.ui_right_analytics_tabs(ui, diff);
                            });
                        });
                },
            );
        });
    }

    /// 1. 91TOB 精簡結構：左側英雄頭像卡 + 右側 3 枚追憶卡 (Lv.45 / Lv.60 / Lv.75)
    fn ui_hero_and_memories_row(&mut self, ui: &mut egui::Ui) {
        let total_w = ui.available_width();
        let hero_w = (total_w * 0.30).clamp(118.0, 152.0);
        let gap = 8.0_f32;
        let mem_area_w = (total_w - hero_w - gap).max(210.0);
        let mem_card_w = ((mem_area_w - gap * 2.0) / 3.0).max(66.0);
        let row_h = 92.0_f32;

        let mut clicked_hero = false;
        let mut clicked_memory: Option<usize> = None;

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;

            // Left: Clickable Hero Portrait Card
            let (h_rect, h_resp) = ui.allocate_exact_size(egui::vec2(hero_w, row_h), egui::Sense::click());
            let h_hover = h_resp.hovered();
            ui.painter().rect_filled(
                h_rect.expand(1.5),
                egui::Rounding::same(8.0),
                EMBER_ORANGE.gamma_multiply(if h_hover { 0.30 } else { 0.16 }),
            );
            ui.painter().rect(
                h_rect,
                egui::Rounding::same(6.0),
                BG_INNER_CARD,
                egui::Stroke::new(
                    if h_hover { 2.2_f32 } else { 1.6_f32 },
                    if h_hover { ARCANE_CYAN } else { EMBER_ORANGE },
                ),
            );

            let img_rect = egui::Rect::from_min_max(
                egui::pos2(h_rect.left() + 3.0, h_rect.top() + 3.0),
                egui::pos2(h_rect.right() - 3.0, h_rect.bottom() - 28.0),
            );
            if let Some(tex) = self.icon_cache.get_or_request(ui.ctx(), &self.sandbox_bd.hero.icon_url) {
                egui::Image::new(tex)
                    .rounding(egui::Rounding::same(4.0))
                    .paint_at(ui, img_rect);
            }
            let bar_rect = egui::Rect::from_min_max(
                egui::pos2(h_rect.left() + 2.0, h_rect.bottom() - 28.0),
                egui::pos2(h_rect.right() - 2.0, h_rect.bottom() - 2.0),
            );
            ui.painter().rect_filled(
                bar_rect,
                egui::Rounding::same(3.0),
                egui::Color32::from_rgba_unmultiplied(10, 14, 22, 225),
            );
            ui.painter().text(
                egui::pos2(bar_rect.center().x, bar_rect.center().y - 5.5),
                egui::Align2::CENTER_CENTER,
                &self.sandbox_bd.hero.hero_name,
                egui::FontId::proportional(11.0),
                EMBER_GOLD,
            );
            ui.painter().text(
                egui::pos2(bar_rect.center().x, bar_rect.center().y + 6.5),
                egui::Align2::CENTER_CENTER,
                &self.sandbox_bd.hero.trait_name,
                egui::FontId::proportional(9.5),
                TEXT_MUTED,
            );
            let trait_lines = self
                .sandbox_bd
                .hero
                .trait_raw_text
                .lines()
                .filter(|l| !l.trim().is_empty())
                .count();
            if trait_lines > 0 {
                ui.painter().text(
                    egui::pos2(h_rect.right() - 5.0, h_rect.top() + 5.0),
                    egui::Align2::RIGHT_TOP,
                    format!("+{}詞", trait_lines),
                    egui::FontId::proportional(9.5),
                    GREEN_UP,
                );
            }
            if h_resp
                .on_hover_text("點擊開啟英雄選擇與特性彈窗（可搜尋全部英雄與自訂特性詞條）")
                .clicked()
            {
                clicked_hero = true;
            }

            // Right: 3 Clickable Memory Cards (Lv.45 / Lv.60 / Lv.75)
            let short_titles = ["Lv.45 本源追憶", "Lv.60 守己追憶", "Lv.75 奮進追憶"];
            let accent_cols = [ARCANE_CYAN, RARITY_PRECIOUS, EMBER_GOLD];

            for idx in 0..3 {
                let mem = self.sandbox_bd.hero.memories.get(idx);
                let title = short_titles[idx];
                let accent = accent_cols[idx];
                let (m_rect, m_resp) = ui.allocate_exact_size(egui::vec2(mem_card_w, row_h), egui::Sense::click());
                let m_hover = m_resp.hovered();

                let (is_enabled, equipped_name, affix_count, raw_preview) = if let Some(m) = mem {
                    let count = m.raw_text.lines().filter(|l| !l.trim().is_empty()).count();
                    (m.enabled, m.name.trim().to_string(), count, m.raw_text.trim().to_string())
                } else {
                    (false, String::new(), 0, String::new())
                };
                let has_content = !equipped_name.is_empty() || affix_count > 0;

                if (has_content && is_enabled) || m_hover {
                    ui.painter().rect_filled(
                        m_rect.expand(1.5),
                        egui::Rounding::same(8.0),
                        accent.gamma_multiply(if m_hover { 0.24 } else { 0.12 }),
                    );
                }
                ui.painter().rect(
                    m_rect,
                    egui::Rounding::same(6.0),
                    BG_INNER_CARD,
                    egui::Stroke::new(
                        if m_hover || (has_content && is_enabled) { 1.8_f32 } else { 1.1_f32 },
                        if m_hover {
                            ARCANE_CYAN
                        } else if has_content && is_enabled {
                            accent
                        } else {
                            STEEL_BORDER
                        },
                    ),
                );

                // Top level strip
                let hdr_rect = egui::Rect::from_min_max(
                    egui::pos2(m_rect.left() + 2.0, m_rect.top() + 2.0),
                    egui::pos2(m_rect.right() - 2.0, m_rect.top() + 22.0),
                );
                ui.painter().rect_filled(
                    hdr_rect,
                    egui::Rounding::same(4.0),
                    egui::Color32::from_rgb(24, 30, 44),
                );
                ui.painter().text(
                    hdr_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    title,
                    egui::FontId::proportional(10.0),
                    if has_content && is_enabled { accent } else { TEXT_MUTED },
                );

                // Center equipped name
                let display_name = if !equipped_name.is_empty() {
                    equipped_name.as_str()
                } else if affix_count > 0 {
                    "已自訂追憶"
                } else {
                    "點擊選配追憶"
                };
                ui.painter().text(
                    egui::pos2(m_rect.center().x, m_rect.center().y + 3.0),
                    egui::Align2::CENTER_CENTER,
                    display_name,
                    egui::FontId::proportional(11.0),
                    if has_content && is_enabled {
                        TEXT_LIGHT
                    } else if has_content {
                        TEXT_MUTED
                    } else {
                        TEXT_MUTED.gamma_multiply(0.8)
                    },
                );

                // Bottom status pill
                let status_str = if !is_enabled && has_content {
                    "已停用".to_string()
                } else if affix_count > 0 {
                    format!("✔ {} 條詞綴", affix_count)
                } else {
                    "+ 空槽位".to_string()
                };
                ui.painter().text(
                    egui::pos2(m_rect.center().x, m_rect.bottom() - 12.0),
                    egui::Align2::CENTER_CENTER,
                    status_str,
                    egui::FontId::proportional(9.5),
                    if !is_enabled && has_content {
                        RED_DOWN
                    } else if affix_count > 0 {
                        GREEN_UP
                    } else {
                        TEXT_MUTED
                    },
                );

                let tooltip = if raw_preview.is_empty() {
                    format!("【{}】空槽位\n點擊開啟追憶快選與詞綴打造彈窗", title)
                } else {
                    format!("【{}】{}\n{}\n\n(點擊編輯追憶)", title, display_name, raw_preview)
                };
                if m_resp.on_hover_text(tooltip).clicked() {
                    clicked_memory = Some(idx);
                }
            }
        });

        if clicked_hero {
            self.hero_search.clear();
            self.active_modal = ActiveModal::HeroPicker;
        }
        if let Some(idx) = clicked_memory {
            self.active_modal = ActiveModal::MemoryEditor(idx);
        }
    }

    /// 2. Style C 核心技能與輔助（六角齒輪 + 青藍電路導線 + 上3下2共5顆輔助寶石）
    fn ui_core_skill_tree(&mut self, ui: &mut egui::Ui) {
        let frame_bg_idx = ui.painter().add(egui::Shape::Noop);
        let resp = egui::Frame::none()
            .inner_margin(egui::Margin::same(10.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::centered_and_justified(egui::Direction::LeftToRight), |ui| {
                        ui.colored_label(
                            TEXT_LIGHT,
                            egui::RichText::new(format!("核心技能與輔助 · {}", self.sandbox_bd.main_skill.name))
                                .size(13.5)
                                .strong(),
                        );
                    });
                });
                ui.add_space(6.0);

                let circuit_layer_idx = ui.painter().add(egui::Shape::Noop);
                let mut hex_anchor = egui::Pos2::ZERO;
                let mut top_centers = Vec::new();
                let mut bot_centers = Vec::new();
                let mut clicked_hex = false;
                let mut clicked_support: Option<usize> = None;

                ui.horizontal(|ui| {
                    ui.add_space(10.0);
                    let (h_resp, anchor) = paint_geared_hex_socket(
                        ui,
                        &mut self.icon_cache,
                        &self.sandbox_bd.main_skill.icon_url,
                        &self.sandbox_bd.main_skill.name,
                        42.0,
                    );
                    hex_anchor = anchor;
                    if h_resp.on_hover_text("點擊開啟核心技能與基礎數值彈窗").clicked() {
                        clicked_hex = true;
                    }

                    ui.add_space(32.0);
                    ui.vertical(|ui| {
                        // Top row: Support slots 0, 1, 2
                        ui.horizontal(|ui| {
                            for slot_i in 0..3 {
                                let name = self.sandbox_bd.main_skill.support_names.get(slot_i).map(|s| s.as_str());
                                let more = self.sandbox_bd.main_skill.support_more_multipliers_pct.get(slot_i).copied();
                                let (r, c) = paint_support_gem_socket(ui, slot_i, name, more);
                                top_centers.push(c);
                                if r.on_hover_text("點擊編輯此輔助寶石（名稱 / More% / 移除）").clicked() {
                                    clicked_support = Some(slot_i);
                                }
                            }
                        });
                        ui.add_space(4.0);
                        // Bottom row: Support slots 3, 4
                        ui.horizontal(|ui| {
                            ui.add_space(22.0);
                            for slot_i in 3..5 {
                                let name = self.sandbox_bd.main_skill.support_names.get(slot_i).map(|s| s.as_str());
                                let more = self.sandbox_bd.main_skill.support_more_multipliers_pct.get(slot_i).copied();
                                let (r, c) = paint_support_gem_socket(ui, slot_i, name, more);
                                bot_centers.push(c);
                                if r.on_hover_text("點擊編輯此輔助寶石（名稱 / More% / 移除）").clicked() {
                                    clicked_support = Some(slot_i);
                                }
                            }
                        });
                    });
                });

                // Paint cyan glowing circuit lines cleanly behind sockets
                let _ = circuit_layer_idx;
                paint_cyan_circuit_lines(ui.painter(), hex_anchor, &top_centers, &bot_centers);

                if clicked_hex {
                    self.active_modal = ActiveModal::CoreSkill;
                }
                if let Some(s_idx) = clicked_support {
                    self.open_support_modal(s_idx);
                }
            });

        ui.painter().set(
            frame_bg_idx,
            egui::Shape::rect_filled(resp.response.rect, egui::Rounding::same(6.0), BG_INNER_CARD),
        );
        ui.painter().rect_stroke(
            resp.response.rect,
            egui::Rounding::same(6.0),
            egui::Stroke::new(1.0_f32, STEEL_DARK),
        );
    }

    /// 3. Style C 裝備庫（5×2 精簡正方形圖示格，懸停看詞條，點擊開彈窗）
    fn ui_equipment_5x2_grid(&mut self, ui: &mut egui::Ui) {
        let frame_bg_idx = ui.painter().add(egui::Shape::Noop);
        let resp = egui::Frame::none()
            .inner_margin(egui::Margin::same(10.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::centered_and_justified(egui::Direction::LeftToRight), |ui| {
                        ui.colored_label(
                            TEXT_LIGHT,
                            egui::RichText::new("裝備庫（點擊任一槽位開彈窗編輯 / OCR）").size(13.5).strong(),
                        );
                    });
                });
                ui.add_space(8.0);

                let slots = GearSlot::all();
                let mut clicked_slot: Option<GearSlot> = None;

                egui::Grid::new("armory_5x2_grid")
                    .spacing([10.0, 10.0])
                    .show(ui, |ui| {
                        let tile_w = ((ui.available_width() - 40.0) / 5.0).clamp(64.0, 92.0);
                        for (i, slot) in slots.iter().enumerate() {
                            let item = self.sandbox_bd.equipped.get(slot);
                            let rarity_col = item_rarity_color(item);
                            let equipped = item.is_some();

                            ui.vertical_centered(|ui| {
                                let (rect, r) = ui.allocate_exact_size(egui::vec2(tile_w, tile_w), egui::Sense::click());
                                let hovered = r.hovered();

                                if equipped || hovered {
                                    ui.painter().rect_filled(
                                        rect.expand(2.5),
                                        egui::Rounding::same(8.0),
                                        rarity_col.gamma_multiply(if hovered { 0.34 } else { 0.18 }),
                                    );
                                }
                                ui.painter().rect(
                                    rect,
                                    egui::Rounding::same(6.0),
                                    egui::Color32::from_rgb(18, 22, 32),
                                    egui::Stroke::new(if equipped || hovered { 2.0_f32 } else { 1.2_f32 }, rarity_col),
                                );

                                let icon_url = item
                                    .and_then(|it| if it.icon_url.is_empty() { None } else { Some(it.icon_url.as_str()) })
                                    .unwrap_or_else(|| default_gear_slot_icon_url(*slot));
                                if let Some(tex) = self.icon_cache.get_or_request(ui.ctx(), icon_url) {
                                    egui::Image::new(tex)
                                        .rounding(egui::Rounding::same(4.0))
                                        .paint_at(ui, rect.shrink(6.0));
                                }

                                // Small corner tag showing affix count or empty
                                let badge = if let Some(it) = item {
                                    format!("{}詞", it.affixes.len())
                                } else {
                                    "空".to_string()
                                };
                                ui.painter().text(
                                    egui::pos2(rect.right() - 5.0, rect.bottom() - 5.0),
                                    egui::Align2::RIGHT_BOTTOM,
                                    badge,
                                    egui::FontId::proportional(10.0),
                                    if equipped { EMBER_GOLD } else { TEXT_MUTED },
                                );

                                let label = item.map(|it| it.name.as_str()).unwrap_or_else(|| slot.label_zh());
                                ui.colored_label(
                                    if equipped { TEXT_LIGHT } else { TEXT_MUTED },
                                    egui::RichText::new(label).size(11.0),
                                );

                                // Rich hover tooltip with affixes
                                let tooltip = if let Some(it) = item {
                                    let lines: Vec<String> = it.affixes.iter().map(|a| format!("• {}", a.raw_text)).collect();
                                    format!("【{}】{}\n{}\n\n(點擊編輯或 OCR 替換)", slot.label_zh(), it.name, lines.join("\n"))
                                } else {
                                    format!("【{}】空槽位\n點擊開啟裝備編輯 / 截圖 OCR 彈窗", slot.label_zh())
                                };
                                if r.on_hover_text(tooltip).clicked() {
                                    clicked_slot = Some(*slot);
                                }
                            });

                            if (i + 1) % 5 == 0 {
                                ui.end_row();
                            }
                        }
                    });

                if let Some(s) = clicked_slot {
                    self.open_gear_modal(s);
                }
            });

        ui.painter().set(
            frame_bg_idx,
            egui::Shape::rect_filled(resp.response.rect, egui::Rounding::same(6.0), BG_INNER_CARD),
        );
        ui.painter().rect_stroke(
            resp.response.rect,
            egui::Rounding::same(6.0),
            egui::Stroke::new(1.0_f32, STEEL_DARK),
        );
    }

    /// Style C 右側 4 分頁數據分析面板
    fn ui_right_analytics_tabs(&mut self, ui: &mut egui::Ui, diff: &BuildDiff) {
        // 4 Style C Beveled Tabs
        let tab_w = ((ui.available_width() - 18.0) / 4.0).max(70.0);
        ui.horizontal(|ui| {
            for (tab, label) in [
                (RightTab::Stats, "屬性"),
                (RightTab::Formula, "算式"),
                (RightTab::Conditions, "條件"),
                (RightTab::Analysis, "邊際分析"),
            ] {
                let selected = self.right_tab == tab;
                let (rect, resp) = ui.allocate_exact_size(egui::vec2(tab_w, 32.0), egui::Sense::click());
                paint_beveled_frame(
                    ui.painter(),
                    rect,
                    if selected { egui::Color32::from_rgb(38, 30, 28) } else { BG_INNER_CARD },
                    if selected { EMBER_ORANGE } else { STEEL_BORDER },
                    STEEL_DARK,
                    5.0,
                    false,
                );
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    label,
                    egui::FontId::proportional(13.0),
                    if selected { EMBER_GOLD } else { TEXT_LIGHT },
                );
                if resp.clicked() {
                    self.right_tab = tab;
                }
            }
        });

        ui.add_space(10.0);

        match self.right_tab {
            RightTab::Stats => self.ui_right_stats_overview(ui, diff),
            RightTab::Formula => self.ui_right_formula_view(ui, diff),
            RightTab::Conditions => self.ui_right_conditions_view(ui),
            RightTab::Analysis => self.ui_right_analysis_full(ui),
        }
    }

    /// Style C 右側主視圖：生存與有效生命 + 2×2 分段抗性條 + 邊際收益排行 Top 4
    fn ui_right_stats_overview(&mut self, ui: &mut egui::Ui, diff: &BuildDiff) {
        let s = &diff.sandbox_result.survival;
        let d = &self.sandbox_bd.defense;

        // 1. Survivability & EHP Card
        egui::Frame::none()
            .fill(BG_INNER_CARD)
            .stroke(egui::Stroke::new(1.0_f32, STEEL_DARK))
            .rounding(egui::Rounding::same(6.0))
            .inner_margin(egui::Margin::same(10.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.colored_label(TEXT_LIGHT, egui::RichText::new("生存與有效生命 (Survivability & EHP)").size(13.5).strong());
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.colored_label(EMBER_GOLD, egui::RichText::new(format!("EHP (物理): {:.0}", s.ehp_phys)).size(14.0).strong());
                    ui.separator();
                    ui.colored_label(TEXT_MUTED, format!("有效生命護甲減傷: {:.1}%", s.phys_mitigation_pct));
                });
                ui.add_space(6.0);
                ui.columns(2, |cols| {
                    cols[0].horizontal(|ui| {
                        ui.label("最大生命");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.strong(format!("{:.0} / {:.0}", d.max_life, d.max_life));
                        });
                    });
                    paint_gradient_bar(&mut cols[0], 1.0, GREEN_UP, EMBER_ORANGE, 8.0);

                    cols[1].horizontal(|ui| {
                        ui.label("護盾");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.strong(format!("{:.0} / {:.0}", d.max_energy_shield, d.max_energy_shield));
                        });
                    });
                    paint_gradient_bar(&mut cols[1], 1.0, ARCANE_BLUE, ARCANE_CYAN, 8.0);
                });
            });

        ui.add_space(8.0);

        // 2. Elemental & Erosion Resistances (2×2 Segmented Bars!)
        egui::Frame::none()
            .fill(BG_INNER_CARD)
            .stroke(egui::Stroke::new(1.0_f32, STEEL_DARK))
            .rounding(egui::Rounding::same(6.0))
            .inner_margin(egui::Margin::same(10.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.colored_label(TEXT_LIGHT, egui::RichText::new("元素與侵蝕抗性 (Elemental & Erosion Resistances)").size(13.5).strong());
                ui.add_space(6.0);
                ui.columns(2, |cols| {
                    paint_segmented_res_bar(&mut cols[0], "🔥", "火焰抗性", d.fire_res_pct, 75.0, EMBER_ORANGE);
                    cols[0].add_space(6.0);
                    paint_segmented_res_bar(&mut cols[0], "⚡", "閃電抗性", d.lightning_res_pct, 75.0, EMBER_GOLD);

                    paint_segmented_res_bar(&mut cols[1], "❄", "冰冷抗性", d.cold_res_pct, 75.0, ARCANE_CYAN);
                    cols[1].add_space(6.0);
                    paint_segmented_res_bar(&mut cols[1], "☠", "侵蝕抗性", d.erosion_res_pct, 75.0, RARITY_PRECIOUS);
                });
            });

        ui.add_space(8.0);

        // 3. Marginal Gain Rankings Top 4 Preview (just like Style C!)
        egui::Frame::none()
            .fill(BG_INNER_CARD)
            .stroke(egui::Stroke::new(1.0_f32, STEEL_DARK))
            .rounding(egui::Rounding::same(6.0))
            .inner_margin(egui::Margin::same(10.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.colored_label(TEXT_LIGHT, egui::RichText::new("邊際收益排行 (Marginal Gain Rankings)").size(13.5).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("查看全部 ➡").clicked() {
                            self.right_tab = RightTab::Analysis;
                        }
                    });
                });
                ui.add_space(6.0);

                let gains = calculate_marginal_gains(&self.sandbox_bd, self.include_unverified);
                let max_pct = gains.first().map(|g| g.delta_pct.max(1.0)).unwrap_or(1.0);
                for (idx, g) in gains.iter().take(4).enumerate() {
                    ui.horizontal(|ui| {
                        ui.colored_label(TEXT_MUTED, format!("#{}", idx + 1));
                        ui.label(&g.label);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.colored_label(EMBER_ORANGE, egui::RichText::new(format!("+{:.1}% DPS gain", g.delta_pct)).strong());
                        });
                    });
                    paint_gradient_bar(ui, (g.delta_pct / max_pct) as f32, EMBER_ORANGE, EMBER_GOLD, 7.0);
                    ui.add_space(5.0);
                }
            });
    }

    fn ui_right_formula_view(&self, ui: &mut egui::Ui, diff: &BuildDiff) {
        let res = &diff.sandbox_result;
        let b = &res.buckets;

        egui::Frame::none()
            .fill(BG_INNER_CARD)
            .stroke(egui::Stroke::new(1.0_f32, STEEL_DARK))
            .rounding(egui::Rounding::same(6.0))
            .inner_margin(egui::Margin::same(10.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.colored_label(ARCANE_CYAN, egui::RichText::new("透明傷害計算公式 (8 大乘區)").strong());
                ui.add_space(4.0);
                ui.monospace("DPS = Flat × Inc × More × Taken × Crit × Dbl × Res × Spd");
                ui.monospace(format!(
                    "    = {:.1} × {:.2} × {:.2} × {:.2} × {:.2} × {:.2} × {:.2} × {:.2}",
                    b.base_flat_avg, b.increased_factor, b.more_factor, b.taken_factor,
                    b.crit_factor, b.double_damage_factor, b.resistance_factor, b.effective_speed
                ));
                ui.colored_label(EMBER_ORANGE, egui::RichText::new(format!("    = {:.2} DPS", res.estimated_dps)).monospace().strong());

                ui.add_space(8.0);
                egui::Grid::new("v3_formula_grid").striped(true).num_columns(3).show(ui, |ui| {
                    ui.strong("乘區");
                    ui.strong("目前數值");
                    ui.strong("對比初版");
                    ui.end_row();
                    let rows = [
                        ("1. 基礎點傷", format!("{:.2}", b.base_flat_avg), diff.flat_delta_pct),
                        ("2. 傷害加成 (Inc)", format!("×{:.3} (+{:.0}%)", b.increased_factor, b.total_inc_pct), diff.inc_delta_pct),
                        ("3. 額外傷害 (More)", format!("×{:.3}", b.more_factor), diff.more_delta_pct),
                        ("4. 敵人承受 (Taken)", format!("×{:.3} (+{:.0}%)", b.taken_factor, b.total_taken_pct), diff.taken_delta_pct),
                        ("5. 暴擊期望 (Crit)", format!("×{:.3} ({:.0}%/{:.0}%)", b.crit_factor, b.effective_crit_chance_pct, b.effective_crit_damage_pct), diff.crit_delta_pct),
                        ("6. 雙倍傷害期望", format!("×{:.3} ({:.0}%)", b.double_damage_factor, b.double_damage_chance_pct), diff.double_dmg_delta_pct),
                        ("7. 抗性與穿透", format!("×{:.3}", b.resistance_factor), diff.res_delta_pct),
                        ("8. 攻/施速", format!("{:.2}/s", b.effective_speed), diff.speed_delta_pct),
                    ];
                    for (name, val, delta) in rows {
                        ui.label(name);
                        ui.label(val);
                        let col = if delta > 0.05 { GREEN_UP } else if delta < -0.05 { RED_DOWN } else { TEXT_MUTED };
                        ui.colored_label(col, format!("{:+.2}%", delta));
                        ui.end_row();
                    }
                });
            });

        ui.add_space(8.0);
        egui::Frame::none()
            .fill(BG_INNER_CARD)
            .stroke(egui::Stroke::new(1.0_f32, STEEL_DARK))
            .rounding(egui::Rounding::same(6.0))
            .inner_margin(egui::Margin::same(10.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.strong(format!("詞條解析診斷（已生效 {} / Unverified {}）", res.active_affix_count, res.unverified_count));
                if res.unverified_notes.is_empty() {
                    ui.colored_label(GREEN_UP, "✔ 所有詞條均已驗證並參與計算。");
                } else {
                    for note in &res.unverified_notes {
                        ui.colored_label(RARITY_RARE, format!("• {}", note));
                    }
                }
            });
    }

    fn ui_right_conditions_view(&mut self, ui: &mut egui::Ui) {
        for cond in &mut self.sandbox_bd.conditions {
            let border = if cond.enabled { EMBER_ORANGE } else { STEEL_DARK };
            egui::Frame::none()
                .fill(BG_INNER_CARD)
                .stroke(egui::Stroke::new(if cond.enabled { 1.5_f32 } else { 1.0_f32 }, border))
                .rounding(egui::Rounding::same(6.0))
                .inner_margin(egui::Margin::same(8.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.checkbox(&mut cond.enabled, egui::RichText::new(&cond.name).strong());
                    ui.weak(&cond.description);
                    ui.horizontal(|ui| {
                        ui.label("詞條:");
                        ui.text_edit_singleline(&mut cond.raw_text);
                    });
                });
            ui.add_space(5.0);
        }
    }

    fn ui_right_analysis_full(&mut self, ui: &mut egui::Ui) {
        let gains = calculate_marginal_gains(&self.sandbox_bd, self.include_unverified);
        let max_pct = gains.first().map(|g| g.delta_pct.max(1.0)).unwrap_or(1.0);

        for (idx, g) in gains.iter().enumerate() {
            egui::Frame::none()
                .fill(BG_INNER_CARD)
                .stroke(egui::Stroke::new(1.0_f32, STEEL_DARK))
                .rounding(egui::Rounding::same(6.0))
                .inner_margin(egui::Margin::same(8.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.strong(format!("#{} {}", idx + 1, g.label));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("➕ 加入自訂").clicked() {
                                if !self.sandbox_bd.custom_mods_text.is_empty() {
                                    self.sandbox_bd.custom_mods_text.push('\n');
                                }
                                self.sandbox_bd.custom_mods_text.push_str(&g.mod_text);
                                self.status_message = format!("已加入自訂詞條：{}", g.mod_text);
                            }
                            ui.colored_label(EMBER_ORANGE, format!("+{:.2}%", g.delta_pct));
                        });
                    });
                    paint_gradient_bar(ui, (g.delta_pct / max_pct) as f32, EMBER_ORANGE, EMBER_GOLD, 7.0);
                });
            ui.add_space(5.0);
        }
    }

    /// 浮動彈窗編輯器（點擊英雄 / 追憶 / 核心技能 / 輔助寶石 / 裝備格時原地彈出，91TOB 式快選 + 詞綴打造）
    fn render_active_modal(&mut self, ctx: &egui::Context) {
        let mut close = false;
        match self.active_modal.clone() {
            ActiveModal::None => {}
            ActiveModal::HeroPicker => {
                egui::Window::new("🧙 英雄選擇與特性設定")
                    .collapsible(false)
                    .resizable(true)
                    .default_width(620.0)
                    .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ctx, |ui| {
                        ui.horizontal(|ui| {
                            ui.label("🔍 搜尋英雄／特性:");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.hero_search)
                                    .hint_text("輸入關鍵字（如 雷恩、冰燄、怒火...）")
                                    .desired_width(240.0),
                            );
                            if !self.hero_search.is_empty() && ui.small_button("清除").clicked() {
                                self.hero_search.clear();
                            }
                        });
                        ui.add_space(6.0);

                        let query = self.hero_search.trim().to_lowercase();
                        let filtered: Vec<_> = HERO_PRESETS
                            .iter()
                            .filter(|h| {
                                query.is_empty()
                                    || h.hero_name.to_lowercase().contains(&query)
                                    || h.trait_name.to_lowercase().contains(&query)
                                    || h.short_label.to_lowercase().contains(&query)
                            })
                            .collect();

                        egui::ScrollArea::vertical()
                            .id_salt("modal_hero_grid_scroll")
                            .max_height(240.0)
                            .show(ui, |ui| {
                                if filtered.is_empty() {
                                    ui.colored_label(TEXT_MUTED, "查無符合條件的英雄。");
                                } else {
                                    egui::Grid::new("modal_hero_picker_grid")
                                        .spacing([8.0, 8.0])
                                        .show(ui, |ui| {
                                            for (i, preset) in filtered.iter().enumerate() {
                                                let selected =
                                                    self.sandbox_bd.hero.hero_name == preset.hero_name
                                                        && self.sandbox_bd.hero.trait_name == preset.trait_name;
                                                let (rect, r) = ui.allocate_exact_size(
                                                    egui::vec2(106.0, 92.0),
                                                    egui::Sense::click(),
                                                );
                                                let hovered = r.hovered();
                                                if selected {
                                                    ui.painter().rect_filled(
                                                        rect.expand(1.5),
                                                        egui::Rounding::same(8.0),
                                                        EMBER_ORANGE.gamma_multiply(0.28),
                                                    );
                                                }
                                                ui.painter().rect(
                                                    rect,
                                                    egui::Rounding::same(6.0),
                                                    BG_INNER_CARD,
                                                    egui::Stroke::new(
                                                        if selected { 2.0_f32 } else { 1.1_f32 },
                                                        if selected {
                                                            EMBER_ORANGE
                                                        } else if hovered {
                                                            ARCANE_CYAN
                                                        } else {
                                                            STEEL_BORDER
                                                        },
                                                    ),
                                                );
                                                let img_rect = egui::Rect::from_min_max(
                                                    egui::pos2(rect.left() + 3.0, rect.top() + 3.0),
                                                    egui::pos2(rect.right() - 3.0, rect.bottom() - 28.0),
                                                );
                                                if let Some(tex) =
                                                    self.icon_cache.get_or_request(ctx, preset.icon_url)
                                                {
                                                    egui::Image::new(tex)
                                                        .rounding(egui::Rounding::same(4.0))
                                                        .paint_at(ui, img_rect);
                                                }
                                                let bar = egui::Rect::from_min_max(
                                                    egui::pos2(rect.left() + 2.0, rect.bottom() - 28.0),
                                                    egui::pos2(rect.right() - 2.0, rect.bottom() - 2.0),
                                                );
                                                ui.painter().rect_filled(
                                                    bar,
                                                    egui::Rounding::same(3.0),
                                                    egui::Color32::from_rgba_unmultiplied(10, 14, 22, 225),
                                                );
                                                ui.painter().text(
                                                    egui::pos2(bar.center().x, bar.center().y - 5.5),
                                                    egui::Align2::CENTER_CENTER,
                                                    preset.short_label,
                                                    egui::FontId::proportional(10.5),
                                                    if selected { EMBER_GOLD } else { TEXT_LIGHT },
                                                );
                                                ui.painter().text(
                                                    egui::pos2(bar.center().x, bar.center().y + 6.0),
                                                    egui::Align2::CENTER_CENTER,
                                                    preset.trait_name,
                                                    egui::FontId::proportional(9.5),
                                                    TEXT_MUTED,
                                                );
                                                if r.on_hover_text(format!(
                                                    "{} · {}",
                                                    preset.hero_name, preset.trait_name
                                                ))
                                                .clicked()
                                                {
                                                    self.sandbox_bd.hero.hero_name =
                                                        preset.hero_name.to_string();
                                                    self.sandbox_bd.hero.trait_name =
                                                        preset.trait_name.to_string();
                                                    self.sandbox_bd.hero.icon_url =
                                                        preset.icon_url.to_string();
                                                    self.status_message = format!(
                                                        "已切換英雄：{} ({})",
                                                        preset.hero_name, preset.trait_name
                                                    );
                                                }
                                                if (i + 1) % 5 == 0 {
                                                    ui.end_row();
                                                }
                                            }
                                        });
                                }
                            });

                        ui.separator();
                        ui.horizontal(|ui| {
                            ui.label("英雄名稱:");
                            ui.text_edit_singleline(&mut self.sandbox_bd.hero.hero_name);
                            ui.label("特性名稱:");
                            ui.text_edit_singleline(&mut self.sandbox_bd.hero.trait_name);
                        });
                        ui.label("英雄特性自訂詞條（每行一條，即時併入 DPS 計算）：");
                        ui.add(
                            egui::TextEdit::multiline(&mut self.sandbox_bd.hero.trait_raw_text)
                                .desired_rows(3)
                                .desired_width(f32::INFINITY)
                                .hint_text("例如：\n額外 +18% 火焰傷害\n+15% 攻擊與施法速度"),
                        );
                        ui.add_space(6.0);
                        if ui.button("✔ 完成並關閉").clicked() {
                            close = true;
                        }
                    });
            }
            ActiveModal::MemoryEditor(mem_idx) => {
                let Some(mem_level) = self.sandbox_bd.hero.memories.get(mem_idx).map(|m| m.level) else {
                    self.active_modal = ActiveModal::None;
                    return;
                };
                let slot_title = self
                    .sandbox_bd
                    .hero
                    .memories
                    .get(mem_idx)
                    .map(|m| m.slot_label.clone())
                    .unwrap_or_else(|| format!("追憶 #{}", mem_idx + 1));

                egui::Window::new(format!("✨ 編輯英雄追憶：{}", slot_title))
                    .collapsible(false)
                    .resizable(true)
                    .default_width(580.0)
                    .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ctx, |ui| {
                        // Top enable toggle & name
                        if let Some(mem) = self.sandbox_bd.hero.memories.get_mut(mem_idx) {
                            ui.horizontal(|ui| {
                                ui.checkbox(&mut mem.enabled, "啟用此追憶");
                                ui.separator();
                                ui.label("追憶名稱:");
                                ui.text_edit_singleline(&mut mem.name);
                            });
                        }

                        ui.add_space(4.0);
                        ui.colored_label(
                            EMBER_GOLD,
                            egui::RichText::new(format!("📦 Lv.{} 追憶預設快選（點擊套用）", mem_level)).strong(),
                        );
                        ui.add_space(4.0);

                        let matching_presets: Vec<_> = MEMORY_PRESETS
                            .iter()
                            .filter(|p| p.level == mem_level)
                            .collect();
                        ui.horizontal_wrapped(|ui| {
                            for preset in matching_presets {
                                egui::Frame::none()
                                    .fill(BG_INNER_CARD)
                                    .stroke(egui::Stroke::new(1.0_f32, STEEL_BORDER))
                                    .rounding(egui::Rounding::same(6.0))
                                    .inner_margin(egui::Margin::same(8.0))
                                    .show(ui, |ui| {
                                        ui.set_max_width(172.0);
                                        ui.colored_label(
                                            ARCANE_CYAN,
                                            egui::RichText::new(preset.name).size(12.0).strong(),
                                        );
                                        ui.label(
                                            egui::RichText::new(preset.description)
                                                .size(10.5)
                                                .color(TEXT_MUTED),
                                        );
                                        for a in preset.default_affixes {
                                            ui.label(
                                                egui::RichText::new(format!("• {}", a))
                                                    .size(10.5)
                                                    .color(TEXT_LIGHT),
                                            );
                                        }
                                        if ui.small_button("⚡ 套用此追憶").clicked() {
                                            if let Some(mem) =
                                                self.sandbox_bd.hero.memories.get_mut(mem_idx)
                                            {
                                                mem.name = preset.name.to_string();
                                                mem.raw_text = preset.default_affixes.join("\n");
                                                mem.enabled = true;
                                                self.status_message =
                                                    format!("已套用追憶：{}", preset.name);
                                            }
                                        }
                                    });
                            }
                        });

                        ui.separator();
                        ui.colored_label(
                            ARCANE_CYAN,
                            egui::RichText::new("🛠 快速加入追憶詞綴").strong(),
                        );
                        ui.horizontal_wrapped(|ui| {
                            for &cat in AFFIX_CATEGORIES {
                                let selected = self.mem_craft_category == cat;
                                if ui.selectable_label(selected, cat).clicked() {
                                    self.mem_craft_category = cat.to_string();
                                    if let Some(first_i) = AFFIX_TEMPLATES
                                        .iter()
                                        .position(|t| cat == "全部" || t.category == cat)
                                    {
                                        self.mem_craft_template_idx = first_i;
                                        let (v1, v2) = extract_template_numbers(
                                            AFFIX_TEMPLATES[first_i].mod_text,
                                        );
                                        self.mem_craft_val1 = v1;
                                        self.mem_craft_val2 = v2;
                                    }
                                }
                            }
                        });

                        let current_tmpl = AFFIX_TEMPLATES
                            .get(self.mem_craft_template_idx)
                            .unwrap_or(&AFFIX_TEMPLATES[0]);
                        ui.horizontal(|ui| {
                            egui::ComboBox::from_id_salt("mem_affix_combo")
                                .selected_text(format!(
                                    "[{}] {}",
                                    current_tmpl.category, current_tmpl.label
                                ))
                                .width(210.0)
                                .show_ui(ui, |ui| {
                                    for (i, t) in AFFIX_TEMPLATES.iter().enumerate() {
                                        if self.mem_craft_category != "全部"
                                            && t.category != self.mem_craft_category
                                        {
                                            continue;
                                        }
                                        if ui
                                            .selectable_label(
                                                self.mem_craft_template_idx == i,
                                                format!("{} ({})", t.label, t.mod_text),
                                            )
                                            .clicked()
                                        {
                                            self.mem_craft_template_idx = i;
                                            let (v1, v2) = extract_template_numbers(t.mod_text);
                                            self.mem_craft_val1 = v1;
                                            self.mem_craft_val2 = v2;
                                        }
                                    }
                                });

                            let is_flat = current_tmpl.category == "基礎點傷";
                            ui.label(if is_flat { "最小:" } else { "數值:" });
                            ui.add(egui::DragValue::new(&mut self.mem_craft_val1).speed(1.0));
                            if is_flat {
                                ui.label("最大:");
                                ui.add(egui::DragValue::new(&mut self.mem_craft_val2).speed(1.0));
                            }
                            if ui.button("➕ 加入詞綴").clicked() {
                                let formatted = format_affix_template_with_values(
                                    current_tmpl,
                                    self.mem_craft_val1,
                                    self.mem_craft_val2,
                                );
                                if let Some(mem) = self.sandbox_bd.hero.memories.get_mut(mem_idx) {
                                    if !mem.raw_text.trim().is_empty() {
                                        mem.raw_text.push('\n');
                                    }
                                    mem.raw_text.push_str(&formatted);
                                }
                            }
                        });

                        ui.add_space(4.0);
                        ui.label("追憶詞綴文字（每行一條）：");
                        if let Some(mem) = self.sandbox_bd.hero.memories.get_mut(mem_idx) {
                            ui.add(
                                egui::TextEdit::multiline(&mut mem.raw_text)
                                    .desired_rows(4)
                                    .desired_width(f32::INFINITY)
                                    .hint_text("每行一條詞綴，例如：額外 +15% 傷害"),
                            );
                            let parsed = parse_affix_block(&mem.raw_text, 0.95, 0.85);
                            if !parsed.is_empty() {
                                ui.weak(format!("即時解析（共 {} 條）：", parsed.len()));
                                for a in &parsed {
                                    let col = if a.verification_status == VerificationStatus::Verified
                                    {
                                        GREEN_UP
                                    } else {
                                        RARITY_RARE
                                    };
                                    ui.colored_label(
                                        col,
                                        format!("• {} → {}", a.raw_text, a.bucket.label_zh()),
                                    );
                                }
                            }
                        }

                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if ui.button("✔ 完成並關閉").clicked() {
                                close = true;
                            }
                            if ui.button("🗑 清空此追憶").clicked() {
                                if let Some(mem) = self.sandbox_bd.hero.memories.get_mut(mem_idx) {
                                    mem.name.clear();
                                    mem.raw_text.clear();
                                }
                            }
                        });
                    });
            }
            ActiveModal::CoreSkill => {
                egui::Window::new("⚡ 核心主動技能與角色基準乘區")
                    .collapsible(false)
                    .resizable(true)
                    .default_width(640.0)
                    .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ctx, |ui| {
                        ui.horizontal(|ui| {
                            ui.label("🔍 搜尋技能:");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.skill_search)
                                    .hint_text("輸入技能名稱...")
                                    .desired_width(180.0),
                            );
                            if !self.skill_search.is_empty() && ui.small_button("清除").clicked() {
                                self.skill_search.clear();
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
                            for &tag in SKILL_FILTER_TAGS {
                                let sel = self.skill_filter_tag == tag;
                                if ui.selectable_label(sel, tag).clicked() {
                                    self.skill_filter_tag = tag.to_string();
                                }
                            }
                        });
                        ui.add_space(4.0);

                        let q = self.skill_search.trim().to_lowercase();
                        let filtered_skills: Vec<_> = SKILL_PRESETS
                            .iter()
                            .filter(|s| {
                                (q.is_empty() || s.name.to_lowercase().contains(&q))
                                    && skill_matches_tag(s.name, &self.skill_filter_tag)
                            })
                            .collect();

                        egui::ScrollArea::vertical()
                            .id_salt("modal_skill_picker_scroll")
                            .max_height(170.0)
                            .show(ui, |ui| {
                                if filtered_skills.is_empty() {
                                    ui.colored_label(TEXT_MUTED, "查無符合條件的主動技能。");
                                } else {
                                    egui::Grid::new("modal_skill_picker")
                                        .spacing([8.0, 8.0])
                                        .show(ui, |ui| {
                                            for (i, preset) in filtered_skills.iter().enumerate() {
                                                let selected =
                                                    self.sandbox_bd.main_skill.name == preset.name;
                                                ui.vertical_centered(|ui| {
                                                    let (rect, r) = ui.allocate_exact_size(
                                                        egui::vec2(48.0, 48.0),
                                                        egui::Sense::click(),
                                                    );
                                                    ui.painter().rect(
                                                        rect,
                                                        egui::Rounding::same(6.0),
                                                        BG_INNER_CARD,
                                                        egui::Stroke::new(
                                                            if selected { 2.0_f32 } else { 1.0_f32 },
                                                            if selected {
                                                                ARCANE_CYAN
                                                            } else if r.hovered() {
                                                                EMBER_ORANGE
                                                            } else {
                                                                STEEL_BORDER
                                                            },
                                                        ),
                                                    );
                                                    if let Some(tex) = self
                                                        .icon_cache
                                                        .get_or_request(ctx, preset.icon_url)
                                                    {
                                                        egui::Image::new(tex)
                                                            .rounding(egui::Rounding::same(4.0))
                                                            .paint_at(ui, rect.shrink(3.0));
                                                    }
                                                    if r.on_hover_text(preset.name).clicked() {
                                                        self.sandbox_bd.main_skill.name =
                                                            preset.name.to_string();
                                                        self.sandbox_bd.main_skill.icon_url =
                                                            preset.icon_url.to_string();
                                                        self.status_message =
                                                            format!("已切換核心技能：{}", preset.name);
                                                    }
                                                    ui.label(
                                                        egui::RichText::new(preset.name)
                                                            .size(10.5)
                                                            .color(if selected {
                                                                ARCANE_CYAN
                                                            } else {
                                                                TEXT_LIGHT
                                                            }),
                                                    );
                                                });
                                                if (i + 1) % 8 == 0 {
                                                    ui.end_row();
                                                }
                                            }
                                        });
                                }
                            });

                        ui.separator();
                        ui.horizontal(|ui| {
                            ui.label("技能名稱:");
                            ui.text_edit_singleline(&mut self.sandbox_bd.main_skill.name);
                            let mut verified = self.sandbox_bd.main_skill.verification_status
                                == VerificationStatus::Verified;
                            if ui.checkbox(&mut verified, "已對照 TLIDB 驗證").changed() {
                                self.sandbox_bd.main_skill.verification_status = if verified {
                                    VerificationStatus::Verified
                                } else {
                                    VerificationStatus::Unverified
                                };
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.label("最小點傷:");
                            ui.add(
                                egui::DragValue::new(&mut self.sandbox_bd.main_skill.base_flat_min)
                                    .speed(1.0),
                            );
                            ui.label("最大點傷:");
                            ui.add(
                                egui::DragValue::new(&mut self.sandbox_bd.main_skill.base_flat_max)
                                    .speed(1.0),
                            );
                            ui.label("點傷效用:");
                            ui.add(
                                egui::DragValue::new(
                                    &mut self.sandbox_bd.main_skill.added_damage_effectiveness,
                                )
                                .speed(0.05),
                            );
                            ui.label("基礎攻施速:");
                            ui.add(
                                egui::DragValue::new(&mut self.sandbox_bd.main_skill.base_speed)
                                    .speed(0.05),
                            );
                            ui.label("基礎暴率%:");
                            ui.add(
                                egui::DragValue::new(
                                    &mut self.sandbox_bd.main_skill.base_crit_chance_pct,
                                )
                                .speed(0.5),
                            );
                        });
                        ui.separator();
                        ui.strong("角色基準面板（天賦／光環總和）");
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Inc %:");
                            ui.add(
                                egui::DragValue::new(
                                    &mut self.sandbox_bd.baseline.increased_damage_pct,
                                )
                                .speed(2.0),
                            );
                            ui.label("敵人承受 %:");
                            ui.add(
                                egui::DragValue::new(
                                    &mut self.sandbox_bd.baseline.taken_damage_pct,
                                )
                                .speed(1.0),
                            );
                            ui.label("暴擊值 %:");
                            ui.add(
                                egui::DragValue::new(
                                    &mut self.sandbox_bd.baseline.increased_crit_rating_pct,
                                )
                                .speed(2.0),
                            );
                            ui.label("暴傷 %:");
                            ui.add(
                                egui::DragValue::new(&mut self.sandbox_bd.baseline.crit_damage_pct)
                                    .speed(2.0),
                            );
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.label("攻施速 %:");
                            ui.add(
                                egui::DragValue::new(
                                    &mut self.sandbox_bd.baseline.increased_speed_pct,
                                )
                                .speed(1.0),
                            );
                            ui.label("雙倍機率 %:");
                            ui.add(
                                egui::DragValue::new(
                                    &mut self.sandbox_bd.baseline.double_damage_chance_pct,
                                )
                                .speed(1.0),
                            );
                            ui.label("抗性穿透 %:");
                            ui.add(
                                egui::DragValue::new(&mut self.sandbox_bd.baseline.penetration_pct)
                                    .speed(1.0),
                            );
                            ui.label("目標抗性 %:");
                            ui.add(
                                egui::DragValue::new(
                                    &mut self.sandbox_bd.baseline.enemy_resistance_pct,
                                )
                                .speed(1.0),
                            );
                        });
                        ui.add_space(6.0);
                        if ui.button("✔ 完成並關閉").clicked() {
                            close = true;
                        }
                    });
            }
            ActiveModal::SupportGem(slot_idx) => {
                egui::Window::new(format!("💎 選配輔助寶石槽 #{}", slot_idx + 1))
                    .collapsible(false)
                    .resizable(true)
                    .default_width(480.0)
                    .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ctx, |ui| {
                        ui.horizontal(|ui| {
                            ui.label("🔍 搜尋輔助技能:");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.support_search)
                                    .hint_text("輸入輔助名稱或效果...")
                                    .desired_width(200.0),
                            );
                            if !self.support_search.is_empty() && ui.small_button("清除").clicked() {
                                self.support_search.clear();
                            }
                        });
                        ui.add_space(4.0);

                        let q = self.support_search.trim().to_lowercase();
                        egui::ScrollArea::vertical()
                            .id_salt("modal_support_list_scroll")
                            .max_height(220.0)
                            .show(ui, |ui| {
                                for preset in SUPPORT_PRESETS {
                                    if !q.is_empty()
                                        && !preset.name.to_lowercase().contains(&q)
                                        && !preset.description.to_lowercase().contains(&q)
                                    {
                                        continue;
                                    }
                                    let selected = self.edit_support_name == preset.name;
                                    let frame = egui::Frame::none()
                                        .fill(if selected {
                                            egui::Color32::from_rgb(28, 42, 58)
                                        } else {
                                            BG_INNER_CARD
                                        })
                                        .stroke(egui::Stroke::new(
                                            if selected { 1.6_f32 } else { 1.0_f32 },
                                            if selected { ARCANE_CYAN } else { STEEL_DARK },
                                        ))
                                        .rounding(egui::Rounding::same(6.0))
                                        .inner_margin(egui::Margin::symmetric(8.0, 6.0));
                                    frame.show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.horizontal(|ui| {
                                            let (icon_rect, _) = ui.allocate_exact_size(
                                                egui::vec2(30.0, 30.0),
                                                egui::Sense::hover(),
                                            );
                                            if let Some(tex) =
                                                self.icon_cache.get_or_request(ctx, preset.icon_url)
                                            {
                                                egui::Image::new(tex)
                                                    .rounding(egui::Rounding::same(15.0))
                                                    .paint_at(ui, icon_rect);
                                            }
                                            ui.vertical(|ui| {
                                                ui.horizontal(|ui| {
                                                    ui.colored_label(
                                                        if selected { EMBER_GOLD } else { TEXT_LIGHT },
                                                        egui::RichText::new(preset.name).strong(),
                                                    );
                                                    ui.colored_label(
                                                        GREEN_UP,
                                                        format!(
                                                            "+{:.0}% More",
                                                            preset.default_more_pct
                                                        ),
                                                    );
                                                });
                                                ui.label(
                                                    egui::RichText::new(preset.description)
                                                        .size(10.5)
                                                        .color(TEXT_MUTED),
                                                );
                                            });
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    if ui.small_button("選取").clicked() {
                                                        self.edit_support_name =
                                                            preset.name.to_string();
                                                        self.edit_support_more =
                                                            preset.default_more_pct;
                                                    }
                                                },
                                            );
                                        });
                                    });
                                    ui.add_space(4.0);
                                }
                            });

                        ui.separator();
                        ui.strong("自訂名稱與額外傷害 (More %) 覆寫：");
                        ui.horizontal(|ui| {
                            ui.label("輔助技能名稱:");
                            ui.text_edit_singleline(&mut self.edit_support_name);
                        });
                        ui.horizontal(|ui| {
                            ui.label("額外傷害 (More %):");
                            ui.add(
                                egui::DragValue::new(&mut self.edit_support_more)
                                    .speed(0.5)
                                    .suffix("%"),
                            );
                        });
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            let save_btn = egui::Button::new(
                                egui::RichText::new("✔ 儲存此輔助槽")
                                    .color(egui::Color32::WHITE)
                                    .strong(),
                            )
                            .fill(EMBER_ORANGE);
                            if ui.add(save_btn).clicked() {
                                let skill = &mut self.sandbox_bd.main_skill;
                                if slot_idx < skill.support_more_multipliers_pct.len() {
                                    skill.support_more_multipliers_pct[slot_idx] =
                                        self.edit_support_more;
                                    while skill.support_names.len() <= slot_idx {
                                        skill.support_names.push(format!(
                                            "輔助 #{}",
                                            skill.support_names.len() + 1
                                        ));
                                    }
                                    skill.support_names[slot_idx] = self.edit_support_name.clone();
                                } else {
                                    skill
                                        .support_more_multipliers_pct
                                        .push(self.edit_support_more);
                                    while skill.support_names.len() + 1
                                        < skill.support_more_multipliers_pct.len()
                                    {
                                        skill.support_names.push(format!(
                                            "輔助 #{}",
                                            skill.support_names.len() + 1
                                        ));
                                    }
                                    skill.support_names.push(self.edit_support_name.clone());
                                }
                                self.status_message = format!(
                                    "已更新輔助槽 #{}：{} (+{:.0}% More)",
                                    slot_idx + 1,
                                    self.edit_support_name,
                                    self.edit_support_more
                                );
                                close = true;
                            }
                            if slot_idx
                                < self.sandbox_bd.main_skill.support_more_multipliers_pct.len()
                                && ui.button("🗑 移除此輔助").clicked()
                            {
                                self.sandbox_bd
                                    .main_skill
                                    .support_more_multipliers_pct
                                    .remove(slot_idx);
                                if slot_idx < self.sandbox_bd.main_skill.support_names.len() {
                                    self.sandbox_bd.main_skill.support_names.remove(slot_idx);
                                }
                                close = true;
                            }
                            if ui.button("取消").clicked() {
                                close = true;
                            }
                        });
                    });
            }
            ActiveModal::Equipment(slot) => {
                egui::Window::new(format!("⚔ 編輯裝備槽位：{}", slot.label_zh()))
                    .collapsible(false)
                    .resizable(true)
                    .default_width(600.0)
                    .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ctx, |ui| {
                        // Top item name + icon preview
                        ui.horizontal(|ui| {
                            let (i_rect, _) = ui
                                .allocate_exact_size(egui::vec2(34.0, 34.0), egui::Sense::hover());
                            ui.painter().rect(
                                i_rect,
                                egui::Rounding::same(5.0),
                                BG_INNER_CARD,
                                egui::Stroke::new(1.2_f32, BRONZE_BORDER),
                            );
                            let icon_url = if self.edit_gear_icon_url.is_empty() {
                                default_gear_slot_icon_url(slot)
                            } else {
                                self.edit_gear_icon_url.as_str()
                            };
                            if let Some(tex) = self.icon_cache.get_or_request(ctx, icon_url) {
                                egui::Image::new(tex)
                                    .rounding(egui::Rounding::same(4.0))
                                    .paint_at(ui, i_rect.shrink(3.0));
                            }
                            ui.label("裝備名稱:");
                            ui.text_edit_singleline(&mut self.edit_gear_name);
                            ui.colored_label(
                                TEXT_MUTED,
                                format!("({} 條詞綴)", self.edit_gear_preview.len()),
                            );
                        });

                        ui.add_space(6.0);
                        // 3 Clean 91TOB-style Tabs
                        ui.horizontal(|ui| {
                            for (tab, label) in [
                                (GearModalTab::Presets, "📦 裝備快選"),
                                (GearModalTab::Craft, "🛠 詞綴打造"),
                                (GearModalTab::OcrAndRaw, "📷 截圖 OCR / 文字"),
                            ] {
                                let selected = self.gear_modal_tab == tab;
                                let btn = egui::Button::new(
                                    egui::RichText::new(label)
                                        .color(if selected { EMBER_GOLD } else { TEXT_LIGHT })
                                        .strong(),
                                )
                                .fill(if selected {
                                    egui::Color32::from_rgb(48, 32, 24)
                                } else {
                                    BG_INNER_CARD
                                })
                                .stroke(egui::Stroke::new(
                                    if selected { 1.5_f32 } else { 1.0_f32 },
                                    if selected { EMBER_ORANGE } else { STEEL_BORDER },
                                ));
                                if ui.add(btn).clicked() {
                                    self.gear_modal_tab = tab;
                                }
                            }
                        });
                        ui.separator();

                        match self.gear_modal_tab {
                            GearModalTab::Presets => {
                                ui.weak(format!(
                                    "選擇 {} 的預設裝備範本（點擊即可載入並可再到「詞綴打造」微調）：",
                                    slot.label_zh()
                                ));
                                ui.add_space(4.0);
                                let presets: Vec<_> =
                                    GEAR_PRESETS.iter().filter(|p| p.slot == slot).collect();
                                egui::ScrollArea::vertical()
                                    .id_salt("modal_gear_presets_scroll")
                                    .max_height(280.0)
                                    .show(ui, |ui| {
                                        for preset in presets {
                                            let r_col = if preset.rarity_label == "傳奇" {
                                                RARITY_LEGENDARY
                                            } else {
                                                RARITY_PRECIOUS
                                            };
                                            egui::Frame::none()
                                                .fill(BG_INNER_CARD)
                                                .stroke(egui::Stroke::new(1.2_f32, r_col.gamma_multiply(0.75)))
                                                .rounding(egui::Rounding::same(6.0))
                                                .inner_margin(egui::Margin::same(8.0))
                                                .show(ui, |ui| {
                                                    ui.set_width(ui.available_width());
                                                    ui.horizontal(|ui| {
                                                        let (p_rect, _) = ui.allocate_exact_size(
                                                            egui::vec2(44.0, 44.0),
                                                            egui::Sense::hover(),
                                                        );
                                                        ui.painter().rect(
                                                            p_rect,
                                                            egui::Rounding::same(5.0),
                                                            egui::Color32::from_rgb(14, 18, 26),
                                                            egui::Stroke::new(1.2_f32, r_col),
                                                        );
                                                        if let Some(tex) = self
                                                            .icon_cache
                                                            .get_or_request(ctx, preset.icon_url)
                                                        {
                                                            egui::Image::new(tex)
                                                                .rounding(egui::Rounding::same(4.0))
                                                                .paint_at(ui, p_rect.shrink(3.0));
                                                        }

                                                        ui.vertical(|ui| {
                                                            ui.horizontal(|ui| {
                                                                ui.colored_label(
                                                                    r_col,
                                                                    format!(
                                                                        "[{}]",
                                                                        preset.rarity_label
                                                                    ),
                                                                );
                                                                ui.colored_label(
                                                                    TEXT_LIGHT,
                                                                    egui::RichText::new(preset.name)
                                                                        .strong(),
                                                                );
                                                            });
                                                            for line in preset.default_affixes {
                                                                ui.label(
                                                                    egui::RichText::new(format!(
                                                                        "• {}",
                                                                        line
                                                                    ))
                                                                    .size(11.0)
                                                                    .color(TEXT_MUTED),
                                                                );
                                                            }
                                                        });

                                                        ui.with_layout(
                                                            egui::Layout::right_to_left(
                                                                egui::Align::Center,
                                                            ),
                                                            |ui| {
                                                                if ui.button("⚡ 選用並載入").clicked() {
                                                                    self.edit_gear_name =
                                                                        preset.name.to_string();
                                                                    self.edit_gear_icon_url =
                                                                        preset.icon_url.to_string();
                                                                    self.edit_gear_text = preset
                                                                        .default_affixes
                                                                        .join("\n");
                                                                    self.edit_gear_preview =
                                                                        parse_affix_block(
                                                                            &self.edit_gear_text,
                                                                            0.98,
                                                                            0.85,
                                                                        );
                                                                    self.gear_modal_tab =
                                                                        GearModalTab::Craft;
                                                                    self.status_message = format!(
                                                                        "已載入範本：{}（點擊「裝上此槽位」生效）",
                                                                        preset.name
                                                                    );
                                                                }
                                                            },
                                                        );
                                                    });
                                                });
                                            ui.add_space(6.0);
                                        }
                                    });
                            }
                            GearModalTab::Craft => {
                                ui.colored_label(
                                    ARCANE_CYAN,
                                    egui::RichText::new("1. 選擇詞綴分類與數值").strong(),
                                );
                                ui.horizontal_wrapped(|ui| {
                                    for &cat in AFFIX_CATEGORIES {
                                        let sel = self.craft_category == cat;
                                        if ui.selectable_label(sel, cat).clicked() {
                                            self.craft_category = cat.to_string();
                                            if let Some(first_i) = AFFIX_TEMPLATES
                                                .iter()
                                                .position(|t| cat == "全部" || t.category == cat)
                                            {
                                                self.craft_template_idx = first_i;
                                                let (v1, v2) = extract_template_numbers(
                                                    AFFIX_TEMPLATES[first_i].mod_text,
                                                );
                                                self.craft_val1 = v1;
                                                self.craft_val2 = v2;
                                            }
                                        }
                                    }
                                });

                                let tmpl = AFFIX_TEMPLATES
                                    .get(self.craft_template_idx)
                                    .unwrap_or(&AFFIX_TEMPLATES[0]);
                                ui.horizontal(|ui| {
                                    egui::ComboBox::from_id_salt("gear_craft_affix_combo")
                                        .selected_text(format!("[{}] {}", tmpl.category, tmpl.label))
                                        .width(220.0)
                                        .show_ui(ui, |ui| {
                                            for (i, t) in AFFIX_TEMPLATES.iter().enumerate() {
                                                if self.craft_category != "全部"
                                                    && t.category != self.craft_category
                                                {
                                                    continue;
                                                }
                                                if ui
                                                    .selectable_label(
                                                        self.craft_template_idx == i,
                                                        format!("{} ({})", t.label, t.mod_text),
                                                    )
                                                    .clicked()
                                                {
                                                    self.craft_template_idx = i;
                                                    let (v1, v2) =
                                                        extract_template_numbers(t.mod_text);
                                                    self.craft_val1 = v1;
                                                    self.craft_val2 = v2;
                                                }
                                            }
                                        });

                                    let is_flat = tmpl.category == "基礎點傷";
                                    ui.label(if is_flat { "最小:" } else { "數值:" });
                                    ui.add(egui::DragValue::new(&mut self.craft_val1).speed(1.0));
                                    if is_flat {
                                        ui.label("最大:");
                                        ui.add(egui::DragValue::new(&mut self.craft_val2).speed(1.0));
                                    }
                                });

                                let preview_line = format_affix_template_with_values(
                                    tmpl,
                                    self.craft_val1,
                                    self.craft_val2,
                                );
                                ui.horizontal(|ui| {
                                    ui.colored_label(
                                        EMBER_GOLD,
                                        format!("預覽：{}", preview_line),
                                    );
                                    if ui.button("➕ 加入詞綴").clicked() {
                                        let parsed = parse_affix_block(&preview_line, 0.99, 0.85);
                                        self.edit_gear_preview.extend(parsed);
                                        self.sync_edit_gear_text_from_preview();
                                    }
                                });

                                ui.separator();
                                ui.colored_label(
                                    EMBER_GOLD,
                                    egui::RichText::new(format!(
                                        "2. 目前裝備詞綴清單（共 {} 條）",
                                        self.edit_gear_preview.len()
                                    ))
                                    .strong(),
                                );
                                egui::ScrollArea::vertical()
                                    .id_salt("modal_gear_craft_list_scroll")
                                    .max_height(180.0)
                                    .show(ui, |ui| {
                                        if self.edit_gear_preview.is_empty() {
                                            ui.colored_label(
                                                TEXT_MUTED,
                                                "目前尚無詞綴，請從上方加入或切換至「裝備快選」。",
                                            );
                                        } else {
                                            let mut remove_idx: Option<usize> = None;
                                            for (idx, affix) in
                                                self.edit_gear_preview.iter().enumerate()
                                            {
                                                ui.horizontal(|ui| {
                                                    if ui.small_button("✖").clicked() {
                                                        remove_idx = Some(idx);
                                                    }
                                                    let col = if affix.verification_status
                                                        == VerificationStatus::Verified
                                                    {
                                                        GREEN_UP
                                                    } else {
                                                        RARITY_RARE
                                                    };
                                                    ui.colored_label(
                                                        col,
                                                        format!("[{}]", affix.bucket.label_zh()),
                                                    );
                                                    ui.label(&affix.raw_text);
                                                });
                                            }
                                            if let Some(rm) = remove_idx {
                                                self.edit_gear_preview.remove(rm);
                                                self.sync_edit_gear_text_from_preview();
                                            }
                                        }
                                    });
                            }
                            GearModalTab::OcrAndRaw => {
                                ui.horizontal(|ui| {
                                    if ui.button("📋 剪貼簿截圖 OCR (Win+Shift+S)").clicked() {
                                        let res = capture_clipboard_image_base64();
                                        self.run_image_ocr(slot, res);
                                    }
                                    if ui.button("🖥 主螢幕擷取 OCR").clicked() {
                                        let res = capture_primary_screen_base64()
                                            .map(|(b, w, h)| (b, w as usize, h as usize));
                                        self.run_image_ocr(slot, res);
                                    }
                                });
                                ui.label("裝備詞綴（每行一條，支援繁／簡中與英文）：");
                                if ui
                                    .add(
                                        egui::TextEdit::multiline(&mut self.edit_gear_text)
                                            .desired_rows(5)
                                            .desired_width(f32::INFINITY),
                                    )
                                    .changed()
                                {
                                    self.edit_gear_preview =
                                        parse_affix_block(&self.edit_gear_text, 0.95, 0.85);
                                }

                                ui.add_space(4.0);
                                ui.weak("即時解析結果（Unverified 可點擊人工確認）：");
                                egui::ScrollArea::vertical()
                                    .id_salt("modal_gear_ocr_preview_scroll")
                                    .max_height(130.0)
                                    .show(ui, |ui| {
                                        for affix in &mut self.edit_gear_preview {
                                            ui.horizontal(|ui| {
                                                let (badge, col) = match affix.verification_status {
                                                    VerificationStatus::Verified => {
                                                        ("OK", GREEN_UP)
                                                    }
                                                    VerificationStatus::Unverified => {
                                                        ("UNVERIFIED", RARITY_RARE)
                                                    }
                                                };
                                                ui.colored_label(col, format!("[{}]", badge));
                                                ui.label(format!(
                                                    "{} → {} {:?}",
                                                    affix.raw_text,
                                                    affix.bucket.label_zh(),
                                                    affix.values
                                                ));
                                                if affix.verification_status
                                                    == VerificationStatus::Unverified
                                                    && ui.small_button("人工確認").clicked()
                                                {
                                                    affix.verification_status =
                                                        VerificationStatus::Verified;
                                                }
                                            });
                                        }
                                    });
                            }
                        }

                        ui.add_space(8.0);
                        ui.separator();
                        ui.horizontal(|ui| {
                            let save_btn = egui::Button::new(
                                egui::RichText::new("✔ 裝上此槽位")
                                    .color(egui::Color32::WHITE)
                                    .strong(),
                            )
                            .fill(EMBER_ORANGE);
                            if ui.add(save_btn).clicked() {
                                let item = EquipmentItem {
                                    id: format!("item_{:?}", slot),
                                    name: self.edit_gear_name.clone(),
                                    slot,
                                    icon_url: if self.edit_gear_icon_url.is_empty() {
                                        default_gear_slot_icon_url(slot).to_string()
                                    } else {
                                        self.edit_gear_icon_url.clone()
                                    },
                                    affixes: self.edit_gear_preview.clone(),
                                };
                                self.sandbox_bd.equipped.insert(slot, item);
                                self.status_message = format!("已更新 [{}] 裝備。", slot.label_zh());
                                close = true;
                            }
                            if self.sandbox_bd.equipped.contains_key(&slot)
                                && ui.button("🗑 卸下裝備").clicked()
                            {
                                self.sandbox_bd.equipped.remove(&slot);
                                self.status_message = format!("已卸下 [{}] 裝備。", slot.label_zh());
                                close = true;
                            }
                            if ui.button("取消").clicked() {
                                close = true;
                            }
                        });
                    });
            }
        }
        if close {
            self.active_modal = ActiveModal::None;
        }
    }

    fn ui_slates_pact_page(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            beveled_panel(ui, BRONZE_BORDER, BRONZE_DARK, |ui| {
                ui.colored_label(EMBER_GOLD, egui::RichText::new("🪨 神格石板 / 天賦板").size(15.0).strong());
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label("石板名稱:");
                    ui.text_edit_singleline(&mut self.new_slate_name);
                    if ui.button("➕ 加入石板").clicked() {
                        let affixes = parse_affix_block(&self.new_slate_text, 0.95, 0.85);
                        self.sandbox_bd.slates.push(SlateNode {
                            id: format!("slate_{}", self.sandbox_bd.slates.len() + 1),
                            name: self.new_slate_name.clone(),
                            enabled: true,
                            affixes,
                        });
                    }
                });
                ui.add(egui::TextEdit::multiline(&mut self.new_slate_text).desired_rows(2).desired_width(f32::INFINITY));
                ui.add_space(6.0);
                let mut remove_idx: Option<usize> = None;
                for (idx, slate) in self.sandbox_bd.slates.iter_mut().enumerate() {
                    ui.group(|ui| {
                        ui.horizontal(|ui| {
                            ui.checkbox(&mut slate.enabled, &slate.name);
                            if ui.small_button("刪除").clicked() {
                                remove_idx = Some(idx);
                            }
                        });
                        for affix in &slate.affixes {
                            ui.label(format!("  • {} ({})", affix.raw_text, affix.bucket.label_zh()));
                        }
                    });
                }
                if let Some(idx) = remove_idx {
                    self.sandbox_bd.slates.remove(idx);
                }
            });

            ui.add_space(12.0);

            beveled_panel(ui, STEEL_BORDER, STEEL_DARK, |ui| {
                ui.colored_label(ARCANE_CYAN, egui::RichText::new("🐾 契靈 & 命運 (3 槽位)").size(15.0).strong());
                ui.add_space(6.0);
                ui.columns(3, |cols| {
                    for (idx, pact) in self.sandbox_bd.pactspirits.iter_mut().enumerate() {
                        if let Some(col) = cols.get_mut(idx) {
                            col.group(|ui| {
                                ui.horizontal(|ui| {
                                    ui.checkbox(&mut pact.enabled, "");
                                    ui.text_edit_singleline(&mut pact.name);
                                });
                                ui.add(
                                    egui::TextEdit::multiline(&mut pact.raw_text)
                                        .desired_rows(3)
                                        .desired_width(f32::INFINITY)
                                        .hint_text("契靈詞條（每行一條）"),
                                );
                            });
                        }
                    }
                });
            });
        });
    }

    fn ui_custom_defense_page(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            beveled_panel(ui, BRONZE_BORDER, BRONZE_DARK, |ui| {
                ui.colored_label(EMBER_GOLD, egui::RichText::new("📝 自訂詞條（一行一條，即時計算）").size(15.0).strong());
                ui.weak("範例：+25% 火焰傷害、額外 +15% 傷害、敵人承受 +10% 傷害、+20% 雙倍傷害機率");
                ui.add_space(4.0);
                ui.add(
                    egui::TextEdit::multiline(&mut self.sandbox_bd.custom_mods_text)
                        .desired_rows(6)
                        .desired_width(f32::INFINITY),
                );
            });

            ui.add_space(12.0);

            beveled_panel(ui, STEEL_BORDER, STEEL_DARK, |ui| {
                ui.colored_label(ARCANE_CYAN, egui::RichText::new("🛡 生存與四抗數值面板").size(15.0).strong());
                ui.add_space(6.0);
                let d = &mut self.sandbox_bd.defense;
                ui.horizontal_wrapped(|ui| {
                    ui.label("最大生命:");
                    ui.add(egui::DragValue::new(&mut d.max_life).speed(50.0));
                    ui.label("最大護盾:");
                    ui.add(egui::DragValue::new(&mut d.max_energy_shield).speed(50.0));
                    ui.label("護甲:");
                    ui.add(egui::DragValue::new(&mut d.armor).speed(200.0));
                    ui.label("全域減傷 %:");
                    ui.add(egui::DragValue::new(&mut d.global_dr_pct).speed(1.0));
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label("火抗 %:");
                    ui.add(egui::DragValue::new(&mut d.fire_res_pct).speed(1.0));
                    ui.label("冰抗 %:");
                    ui.add(egui::DragValue::new(&mut d.cold_res_pct).speed(1.0));
                    ui.label("電抗 %:");
                    ui.add(egui::DragValue::new(&mut d.lightning_res_pct).speed(1.0));
                    ui.label("侵蝕抗 %:");
                    ui.add(egui::DragValue::new(&mut d.erosion_res_pct).speed(1.0));
                });
            });
        });
    }

    fn ui_settings_page(&mut self, ui: &mut egui::Ui) {
        beveled_panel(ui, STEEL_BORDER, STEEL_DARK, |ui| {
            ui.colored_label(ARCANE_CYAN, egui::RichText::new("⚙ 多模態 OCR / LLM Provider 設定").size(15.0).strong());
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                for kind in [
                    LlmProviderKind::Gemini,
                    LlmProviderKind::OpenAI,
                    LlmProviderKind::DeepSeek,
                    LlmProviderKind::Ollama,
                ] {
                    if ui
                        .selectable_value(&mut self.llm_config.provider, kind, kind.label())
                        .clicked()
                    {
                        self.llm_config.base_url = kind.default_base_url().to_string();
                        self.llm_config.model = kind.default_model().to_string();
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.label("API Key:");
                ui.add(egui::TextEdit::singleline(&mut self.llm_config.api_key).password(true));
            });
            ui.horizontal(|ui| {
                ui.label("Model:");
                ui.text_edit_singleline(&mut self.llm_config.model);
            });
            ui.horizontal(|ui| {
                ui.label("Base URL:");
                ui.text_edit_singleline(&mut self.llm_config.base_url);
            });
            ui.add_space(10.0);
            ui.separator();
            if ui.button("🔄 重置整個 BD 為預設範例").clicked() {
                let fresh = BuildContext::default();
                self.sandbox_bd = fresh.clone();
                self.baseline_bd = fresh;
                self.status_message = "已重置為預設範例 BD。".to_string();
            }
        });
    }
}

fn apply_style_c_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = BG_PANEL_DARK;
    visuals.panel_fill = BG_CANVAS;
    visuals.extreme_bg_color = BG_INNER_CARD;
    visuals.faint_bg_color = BG_PANEL_DARK;
    visuals.window_stroke = egui::Stroke::new(1.5_f32, BRONZE_BORDER);
    visuals.selection.bg_fill = egui::Color32::from_rgb(76, 38, 22);
    visuals.selection.stroke = egui::Stroke::new(1.0_f32, EMBER_ORANGE);
    visuals.widgets.noninteractive.rounding = egui::Rounding::same(5.0);
    visuals.widgets.inactive.rounding = egui::Rounding::same(5.0);
    visuals.widgets.hovered.rounding = egui::Rounding::same(5.0);
    visuals.widgets.active.rounding = egui::Rounding::same(5.0);
    visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(26, 34, 48);
    visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(38, 48, 66);
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, ARCANE_CYAN);
    ctx.set_visuals(visuals);
}

fn configure_cjk_fonts(ctx: &egui::Context) {
    let candidates = [
        r"C:\Windows\Fonts\msjh.ttc",
        r"C:\Windows\Fonts\msyh.ttc",
        r"C:\Windows\Fonts\simhei.ttf",
    ];
    for path in candidates {
        if let Ok(font_bytes) = std::fs::read(path) {
            let mut fonts = egui::FontDefinitions::default();
            fonts.font_data.insert(
                "cjk_font".to_owned(),
                egui::FontData::from_owned(font_bytes),
            );
            fonts
                .families
                .entry(egui::FontFamily::Proportional)
                .or_default()
                .insert(0, "cjk_font".to_owned());
            fonts
                .families
                .entry(egui::FontFamily::Monospace)
                .or_default()
                .push("cjk_font".to_owned());
            ctx.set_fonts(fonts);
            break;
        }
    }
}
