//! SS14「追隨者」獨立分頁 UI（對齊 Style C 古銅金深色金屬風格與實機技能選擇介面）。
//!
//! 品質色碼：普通（白）／魔法（藍）／稀有（紫）／卓越（橙）／至臻（紅）。
//! 已內嵌 TLIDB 官方 49 張圖示（4 追隨者頭像 + 27 塔羅斯技能 + 18 始源塔羅斯技能）。
//! 三欄配置：
//! - 左欄 (`◆ 引薦信與稱號 ◆`)：4 原型篩選 + 搜尋框 + 含真實頭像的引薦信列表（4 基礎 + 12 至臻稱號）
//! - 中欄 (`◆ 塔羅斯技能與歷練 ◆`)：啟用開關、品質槽位、3 張大圖示技能卡（固有技能最多 2 詞／不可歷練；槽位 1、2 最多 3 詞；最多 1 始源技能）+ 視覺化技能選擇器
//! - 右欄 (`◆ 生效開關與條件 ◆`)：5 類分組開關（A 常駐 / B 條件覆蓋 / C 疊層滑桿 / D 機制質變 / E 僅自身折疊阻擋區）。

use crate::tlidb_followers::{
    audit_follower_affixes, classify_follower_affix, classify_follower_category,
    find_skill_icon_by_name, find_support_affix, find_tartarus_skill, follower_has_glacial_trajectory,
    follower_icon_bytes, AffixCategory, AffixScope, FollowerArchetype, FollowerRarity,
    FollowerSetup, TartarusSkillEntry, FOLLOWER_LETTERS, MYSTIC_SPREAD_STACK_KEY,
    ORIGIN_TARTARUS_SKILLS, PROJ_AMP_STACK_KEY, TARTARUS_FILTER_TAGS, TARTARUS_SKILLS,
    allowed_support_affixes_for_skill,
};
use crate::ui_widgets::{
    scaled_size, BG_INNER_CARD, BG_PANEL_DARK, BRONZE_BORDER, EMBER_GOLD, EMBER_ORANGE, GREEN_UP,
    RARITY_LEGENDARY, RARITY_PRECIOUS, STEEL_BORDER, TEXT_LIGHT, TEXT_MUTED,
};
use eframe::egui;
use std::collections::HashMap;

/// 目前開啟的技能選擇器目標槽位
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkillPickerTarget {
    /// 固有／初始技能（僅非始源，最多 2 詞）
    Exclusive,
    /// 可安裝主動技能槽位 1 / 2（0 或 1；最多 3 詞，全場最多 1 個始源）
    Installed(usize),
}

/// 左側標籤快選狀態
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PickerTagFilter {
    #[default]
    All,
    Origin,
    Tag(&'static str),
}

pub struct FollowerUiState {
    pub archetype_filter: Option<FollowerArchetype>,
    pub search_query: String,
    /// 輔助詞條下拉選單搜尋文字（0..2 為固有技能 2 詞，其餘為安裝槽位各 3 詞）
    pub support_search: [[String; 3]; 3],
    /// 視覺化技能選擇器狀態
    pub picker_target: Option<SkillPickerTarget>,
    pub picker_tag: PickerTagFilter,
    pub picker_search: String,
    pub picker_only_compatible: bool,
    pub picker_hover_skill: Option<(&'static str, bool)>,
    /// 已解碼的 TLIDB 追隨者／技能圖示材質快取
    icon_cache: HashMap<&'static str, Option<egui::TextureHandle>>,
}

impl Default for FollowerUiState {
    fn default() -> Self {
        Self {
            archetype_filter: None,
            search_query: String::new(),
            support_search: Default::default(),
            picker_target: None,
            picker_tag: PickerTagFilter::All,
            picker_search: String::new(),
            picker_only_compatible: true,
            picker_hover_skill: None,
            icon_cache: HashMap::new(),
        }
    }
}

fn load_or_get_icon<'a>(
    cache: &'a mut HashMap<&'static str, Option<egui::TextureHandle>>,
    ctx: &egui::Context,
    filename: &'static str,
) -> Option<&'a egui::TextureHandle> {
    if !cache.contains_key(filename) {
        let decoded = follower_icon_bytes(filename).and_then(|bytes| {
            let dyn_img = image::load_from_memory(bytes).ok()?;
            let rgba = dyn_img.to_rgba8();
            let size = [rgba.width() as usize, rgba.height() as usize];
            let color_image = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
            Some(ctx.load_texture(
                format!("follower_icon::{filename}"),
                color_image,
                egui::TextureOptions::LINEAR,
            ))
        });
        cache.insert(filename, decoded);
    }
    cache.get(filename).and_then(|opt| opt.as_ref())
}

fn render_icon(
    ui: &mut egui::Ui,
    cache: &mut HashMap<&'static str, Option<egui::TextureHandle>>,
    filename: &'static str,
    size: f32,
    border: egui::Color32,
) {
    let ctx = ui.ctx().clone();
    let frame = egui::Frame::none()
        .fill(egui::Color32::from_rgb(18, 22, 29))
        .stroke(egui::Stroke::new(1.2_f32, border))
        .rounding(egui::Rounding::same(5.0))
        .inner_margin(egui::Margin::same(1.5));
    frame.show(ui, |ui| {
        if let Some(tex) = load_or_get_icon(cache, &ctx, filename) {
            ui.add(
                egui::Image::new(tex)
                    .fit_to_exact_size(egui::vec2(size, size))
                    .rounding(egui::Rounding::same(4.0)),
            );
        } else {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
            ui.painter()
                .rect_filled(rect, 4.0, egui::Color32::from_rgb(34, 40, 50));
        }
    });
}

fn render_clickable_big_icon(
    ui: &mut egui::Ui,
    cache: &mut HashMap<&'static str, Option<egui::TextureHandle>>,
    filename: Option<&'static str>,
    size: f32,
    border: egui::Color32,
    badge_text: Option<&str>,
    badge_color: egui::Color32,
    enabled: bool,
) -> egui::Response {
    let ctx = ui.ctx().clone();
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (outer_rect, resp) = ui.allocate_exact_size(egui::vec2(size + 6.0, size + 6.0), sense);
    let hover = enabled && resp.hovered();
    let stroke_col = if hover { EMBER_GOLD } else { border };
    let stroke_w = if hover { 2.0_f32 } else { 1.4_f32 };

    ui.painter().rect_filled(
        outer_rect,
        egui::Rounding::same(7.0),
        egui::Color32::from_rgb(16, 20, 28),
    );
    ui.painter().rect_stroke(
        outer_rect,
        egui::Rounding::same(7.0),
        egui::Stroke::new(stroke_w, stroke_col),
    );

    let inner = outer_rect.shrink(3.0);
    if let Some(fname) = filename {
        if let Some(tex) = load_or_get_icon(cache, &ctx, fname) {
            let tint = if enabled {
                egui::Color32::WHITE
            } else {
                egui::Color32::from_gray(135)
            };
            ui.painter().image(
                tex.id(),
                inner,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                tint,
            );
        }
    } else {
        ui.painter().rect_filled(
            inner,
            egui::Rounding::same(5.0),
            egui::Color32::from_rgb(28, 34, 44),
        );
        ui.painter().text(
            inner.center(),
            egui::Align2::CENTER_CENTER,
            "+",
            crate::ui_widgets::scaled_font(ui, 24.0),
            if hover { EMBER_GOLD } else { TEXT_MUTED },
        );
    }

    if let Some(bt) = badge_text {
        let badge_rect = egui::Rect::from_min_size(
            egui::pos2(outer_rect.left() + 2.0, outer_rect.bottom() - 16.0),
            egui::vec2(outer_rect.width() - 4.0, 14.0),
        );
        ui.painter().rect_filled(
            badge_rect,
            egui::Rounding::same(3.0),
            egui::Color32::from_rgba_unmultiplied(12, 14, 20, 215),
        );
        ui.painter().text(
            badge_rect.center(),
            egui::Align2::CENTER_CENTER,
            bt,
            crate::ui_widgets::scaled_font(ui, 10.0),
            badge_color,
        );
    }

    if hover {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// 追隨者 5 階品質色碼：普通(白) / 魔法(藍) / 稀有(紫) / 卓越(橙) / 至臻(紅)
fn rarity_accent(rarity: FollowerRarity) -> egui::Color32 {
    match rarity {
        FollowerRarity::Normal => TEXT_LIGHT,
        FollowerRarity::Magic => egui::Color32::from_rgb(92, 168, 255),
        FollowerRarity::Rare => RARITY_PRECIOUS,
        FollowerRarity::Exalted => RARITY_LEGENDARY,
        FollowerRarity::Supreme => egui::Color32::from_rgb(245, 92, 92),
    }
}

fn panel_frame() -> egui::Frame {
    egui::Frame::none()
        .fill(BG_PANEL_DARK)
        .stroke(egui::Stroke::new(1.2_f32, BRONZE_BORDER))
        .rounding(egui::Rounding::same(6.0))
        .inner_margin(egui::Margin::same(12.0))
}

fn inner_card_frame(border: egui::Color32) -> egui::Frame {
    egui::Frame::none()
        .fill(BG_INNER_CARD)
        .stroke(egui::Stroke::new(1.0_f32, border))
        .rounding(egui::Rounding::same(5.0))
        .inner_margin(egui::Margin::same(10.0))
}

fn section_header(ui: &mut egui::Ui, title: &str) {
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(format!("◆ {title} ◆"))
                .size(scaled_size(ui, 15.0))
                .strong()
                .color(EMBER_GOLD),
        );
    });
    ui.add_space(6.0);
}

fn render_tag_chips(ui: &mut egui::Ui, tags: &[&str], is_origin: bool) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(4.0, 3.0);
        if is_origin {
            egui::Frame::none()
                .fill(egui::Color32::from_rgb(68, 30, 88))
                .stroke(egui::Stroke::new(0.8_f32, RARITY_PRECIOUS))
                .rounding(egui::Rounding::same(3.0))
                .inner_margin(egui::Margin::symmetric(5.0, 1.0))
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new("始源")
                            .size(scaled_size(ui, 10.2))
                            .strong()
                            .color(egui::Color32::from_rgb(232, 186, 255)),
                    );
                });
        }
        for &tag in tags {
            let tint = match tag {
                "火焰" => egui::Color32::from_rgb(255, 138, 86),
                "冰冷" => egui::Color32::from_rgb(108, 206, 255),
                "閃電" => egui::Color32::from_rgb(255, 224, 102),
                "腐蝕" => egui::Color32::from_rgb(212, 138, 255),
                "物理" => egui::Color32::from_rgb(212, 202, 184),
                "戰吼" => egui::Color32::from_rgb(255, 178, 92),
                "位移" => egui::Color32::from_rgb(98, 224, 178),
                _ => TEXT_MUTED,
            };
            egui::Frame::none()
                .fill(egui::Color32::from_rgb(24, 29, 38))
                .stroke(egui::Stroke::new(0.7_f32, STEEL_BORDER))
                .rounding(egui::Rounding::same(3.0))
                .inner_margin(egui::Margin::symmetric(4.5, 1.0))
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(tag)
                            .size(scaled_size(ui, 10.0))
                            .color(tint),
                    );
                });
        }
    });
}

/// 可直接搜尋並點選的「輔助／歷練詞條」下拉選單
fn render_support_affix_picker(
    ui: &mut egui::Ui,
    id_salt: &str,
    placeholder: &str,
    skill_name: &str,
    is_origin: bool,
    is_temper_slot: bool,
    value: &mut String,
    search_buf: &mut String,
) {
    let matched = find_support_affix(value);
    let display_text = if value.trim().is_empty() {
        placeholder.to_string()
    } else if let Some(entry) = matched {
        format!("{} · {}", entry.name, entry.category)
    } else {
        value.trim().to_string()
    };
    let text_color = if value.trim().is_empty() {
        TEXT_MUTED
    } else if matched.is_some_and(|e| {
        matches!(
            e.category,
            "友軍增益" | "友軍生存" | "異常連動" | "敵人減益" | "機制斬殺"
        )
    }) {
        GREEN_UP
    } else {
        TEXT_LIGHT
    };

    let popup_w = ui.available_width().clamp(280.0, 440.0);
    let btn_w = ui.available_width().max(150.0);
    let popup_id = ui.make_persistent_id(format!("support_affix_popup_{id_salt}"));
    let btn_resp = ui.add_sized(
        egui::vec2(btn_w, 24.0),
        egui::Button::new(
            egui::RichText::new(display_text)
                .size(scaled_size(ui, 11.4))
                .color(text_color),
        )
        .fill(egui::Color32::from_rgb(24, 29, 39))
        .stroke(egui::Stroke::new(1.0_f32, STEEL_BORDER)),
    );
    if btn_resp.clicked() {
        ui.memory_mut(|mem| mem.toggle_popup(popup_id));
    }

    egui::popup_below_widget(
        ui,
        popup_id,
        &btn_resp,
        egui::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            ui.set_min_width(popup_w.min(340.0));
            ui.set_max_width(popup_w);
            ui.horizontal(|ui| {
                let clear_btn_w = 54.0_f32;
                let input_w = (ui.available_width() - clear_btn_w - 8.0).max(120.0);
                ui.add(
                    egui::TextEdit::singleline(search_buf)
                        .hint_text("搜尋詞條名稱或效果...")
                        .desired_width(input_w),
                );
                if ui
                    .add_sized(egui::vec2(clear_btn_w, 22.0), egui::Button::new("清除"))
                    .clicked()
                {
                    value.clear();
                    search_buf.clear();
                    ui.memory_mut(|mem| mem.close_popup());
                }
            });
            if !search_buf.trim().is_empty()
                && ui
                    .small_button(format!("直接套用自訂文字：{}", search_buf.trim()))
                    .clicked()
            {
                *value = search_buf.trim().to_string();
                search_buf.clear();
                ui.memory_mut(|mem| mem.close_popup());
            }

            let (allowed_list, is_exact) =
                allowed_support_affixes_for_skill(skill_name, is_origin, is_temper_slot);
            if !is_exact {
                ui.label(
                    egui::RichText::new("此技能尚未收錄專屬詞條池，暫顯示通用詞條庫")
                        .size(scaled_size(ui, 10.2))
                        .color(TEXT_MUTED),
                );
            } else if is_temper_slot {
                ui.label(
                    egui::RichText::new("歷練專屬池（空輔助技能欄位）")
                        .size(scaled_size(ui, 10.2))
                        .color(EMBER_GOLD),
                );
            }
            ui.separator();

            let q = search_buf.trim().to_lowercase();
            egui::ScrollArea::vertical()
                .max_height(220.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    let mut shown = 0usize;
                    for entry in allowed_list {
                        if !q.is_empty() {
                            let hay = format!("{} {} {}", entry.name, entry.category, entry.effect)
                                .to_lowercase();
                            if !hay.contains(&q) {
                                continue;
                            }
                        }
                        shown += 1;
                        let is_selected = matched.is_some_and(|m| m.name == entry.name);
                        let cat_col = match entry.category {
                            "友軍增益" | "異常連動" | "機制斬殺" => GREEN_UP,
                            "友軍生存" => egui::Color32::from_rgb(98, 198, 255),
                            "敵人減益" => EMBER_GOLD,
                            "控場減益" => RARITY_PRECIOUS,
                            _ => TEXT_MUTED,
                        };
                        let label = format!("[{}] {} — {}", entry.category, entry.name, entry.effect);
                        if ui
                            .add(
                                egui::SelectableLabel::new(
                                    is_selected,
                                    egui::RichText::new(label)
                                        .size(scaled_size(ui, 11.2))
                                        .color(if is_selected { EMBER_GOLD } else { cat_col }),
                                ),
                            )
                            .clicked()
                        {
                            *value = entry.formatted_line();
                            search_buf.clear();
                            ui.memory_mut(|mem| mem.close_popup());
                        }
                    }
                    if shown == 0 {
                        ui.label(
                            egui::RichText::new("找不到符合搜尋條件的輔助詞條")
                                .size(scaled_size(ui, 11.0))
                                .color(TEXT_MUTED),
                        );
                    }
                });
        },
    );
}

fn render_toggle_group(
    ui: &mut egui::Ui,
    title: &str,
    accent: egui::Color32,
    lines: &[String],
    setup: &mut FollowerSetup,
) {
    if lines.is_empty() {
        return;
    }
    ui.label(
        egui::RichText::new(title)
            .size(scaled_size(ui, 12.5))
            .strong()
            .color(accent),
    );
    ui.add_space(4.0);
    for line in lines {
        let cls = classify_follower_category(line);
        let entry = setup
            .active_conditions
            .entry(line.clone())
            .or_insert(cls.default_on);
        let is_on = *entry;
        inner_card_frame(if is_on { accent } else { STEEL_BORDER }).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.checkbox(
                entry,
                egui::RichText::new(line)
                    .size(scaled_size(ui, 11.8))
                    .color(if is_on { TEXT_LIGHT } else { TEXT_MUTED }),
            );
        });
        ui.add_space(4.0);
    }
    ui.add_space(6.0);
}

/// 緊湊型技能選擇彈窗：固定視窗尺寸不爆版、支援 Esc 關閉、橫向精簡標籤快選 + 大圖示網格
fn render_skill_picker_modal(
    ctx: &egui::Context,
    setup: &mut FollowerSetup,
    state: &mut FollowerUiState,
) {
    let Some(target) = state.picker_target else {
        return;
    };

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        state.picker_target = None;
        return;
    }

    let current_arch = setup
        .active_letter()
        .map(|l| l.archetype)
        .unwrap_or(FollowerArchetype::LionQueen);
    let allow_origin = match target {
        SkillPickerTarget::Exclusive => false,
        SkillPickerTarget::Installed(idx) => !setup.other_slot_is_origin(idx),
    };
    let origin_blocked_reason = match target {
        SkillPickerTarget::Exclusive => Some("固有技能不可裝始源"),
        SkillPickerTarget::Installed(idx) if setup.other_slot_is_origin(idx) => {
            Some("最多裝 1 個始源技能")
        }
        _ => None,
    };
    if !allow_origin && state.picker_tag == PickerTagFilter::Origin {
        state.picker_tag = PickerTagFilter::All;
    }

    let title = match target {
        SkillPickerTarget::Exclusive => {
            format!("選擇固有技能（{} · 最多 2 詞 · 不可歷練）", current_arch.label())
        }
        SkillPickerTarget::Installed(idx) => {
            format!(
                "選擇技能槽位 {}（{} · 最多 3 詞）",
                idx + 1,
                current_arch.label()
            )
        }
    };

    let screen = ctx.screen_rect();
    let win_w = (screen.width() * 0.68).clamp(500.0, 680.0);
    let win_h = (screen.height() * 0.64).clamp(360.0, 480.0);

    let mut open = true;
    let mut close_clicked = false;
    let mut picked: Option<(&'static str, bool)> = None;

    egui::Window::new(title)
        .id(egui::Id::new("follower_skill_picker_modal"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .constrain(true)
        .fixed_size(egui::vec2(win_w, win_h))
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .frame(
            egui::Frame::window(&ctx.style())
                .fill(BG_PANEL_DARK)
                .stroke(egui::Stroke::new(1.5_f32, BRONZE_BORDER))
                .rounding(egui::Rounding::same(8.0))
                .inner_margin(egui::Margin::same(10.0)),
        )
        .show(ctx, |ui| {
            // ── 頂部列：搜尋框 + 僅顯示可用 + 卸下 / 關閉 ──
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut state.picker_search)
                        .hint_text("搜尋名稱 / 標籤...")
                        .desired_width(180.0),
                );
                ui.checkbox(
                    &mut state.picker_only_compatible,
                    egui::RichText::new(format!("僅「{}」可用", current_arch.label()))
                        .size(scaled_size(ui, 11.4))
                        .color(EMBER_GOLD),
                );
                if let Some(reason) = origin_blocked_reason {
                    ui.label(
                        egui::RichText::new(format!("⚠ {reason}"))
                            .size(scaled_size(ui, 10.6))
                            .color(EMBER_GOLD),
                    );
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("關閉").clicked() {
                        close_clicked = true;
                    }
                    if matches!(target, SkillPickerTarget::Installed(_))
                        && ui.button("卸下").clicked()
                    {
                        if let SkillPickerTarget::Installed(idx) = target {
                            setup.installed_skills[idx].skill_name.clear();
                            setup.installed_skills[idx].is_origin = false;
                        }
                        close_clicked = true;
                    }
                });
            });

            ui.add_space(4.0);

            // ── 精簡橫向標籤快選列（僅顯示目前技能池存在的標籤，避免撐高視窗）──
            let mut active_tags: Vec<&'static str> = Vec::new();
            let check_pool = |entry: &TartarusSkillEntry, tags: &mut Vec<&'static str>| {
                if entry.is_origin && !allow_origin {
                    return;
                }
                if state.picker_only_compatible && !entry.can_be_used_by(current_arch) {
                    return;
                }
                for &t in entry.tags {
                    if TARTARUS_FILTER_TAGS.contains(&t) && !tags.contains(&t) {
                        tags.push(t);
                    }
                }
            };
            for e in TARTARUS_SKILLS.iter() {
                check_pool(e, &mut active_tags);
            }
            if allow_origin {
                for e in ORIGIN_TARTARUS_SKILLS.iter() {
                    check_pool(e, &mut active_tags);
                }
            }
            if let PickerTagFilter::Tag(t) = state.picker_tag {
                if !active_tags.contains(&t) {
                    active_tags.push(t);
                }
            }

            ui.horizontal_wrapped(|ui| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                ui.spacing_mut().item_spacing = egui::vec2(5.0, 4.0);
                let chip = |ui: &mut egui::Ui,
                            label: &str,
                            active: bool,
                            accent: egui::Color32,
                            enabled: bool| {
                    ui.add_enabled_ui(enabled, |ui| {
                        ui.selectable_label(
                            active,
                            egui::RichText::new(label)
                                .size(scaled_size(ui, 11.0))
                                .strong()
                                .color(if !enabled {
                                    TEXT_MUTED.gamma_multiply(0.45)
                                } else if active {
                                    accent
                                } else {
                                    TEXT_LIGHT
                                }),
                        )
                        .clicked()
                    })
                    .inner
                };

                if chip(
                    ui,
                    "全部",
                    state.picker_tag == PickerTagFilter::All,
                    EMBER_GOLD,
                    true,
                ) {
                    state.picker_tag = PickerTagFilter::All;
                }
                if chip(
                    ui,
                    "始源",
                    state.picker_tag == PickerTagFilter::Origin,
                    RARITY_PRECIOUS,
                    allow_origin,
                ) {
                    state.picker_tag = PickerTagFilter::Origin;
                }
                for &tag in &active_tags {
                    if chip(
                        ui,
                        tag,
                        state.picker_tag == PickerTagFilter::Tag(tag),
                        EMBER_ORANGE,
                        true,
                    ) {
                        state.picker_tag = PickerTagFilter::Tag(tag);
                    }
                }
            });

            ui.add_space(4.0);
            ui.separator();
            ui.add_space(4.0);

            // ── 中央技能圖示網格（固定可用高度，不把視窗撐爆）──
            let q = state.picker_search.trim().to_lowercase();
            let cur_name = match target {
                SkillPickerTarget::Exclusive => setup.exclusive_skill.as_str(),
                SkillPickerTarget::Installed(idx) => {
                    setup.installed_skills[idx].skill_name.as_str()
                }
            };
            let cur_origin = match target {
                SkillPickerTarget::Exclusive => false,
                SkillPickerTarget::Installed(idx) => setup.installed_skills[idx].is_origin,
            };

            let mut candidates: Vec<&'static TartarusSkillEntry> = Vec::new();
            let push_if_match =
                |entry: &'static TartarusSkillEntry, out: &mut Vec<&'static TartarusSkillEntry>| {
                    if entry.is_origin && !allow_origin {
                        return;
                    }
                    if state.picker_only_compatible && !entry.can_be_used_by(current_arch) {
                        return;
                    }
                    match state.picker_tag {
                        PickerTagFilter::All => {}
                        PickerTagFilter::Origin => {
                            if !entry.is_origin {
                                return;
                            }
                        }
                        PickerTagFilter::Tag(t) => {
                            if !entry.has_tag(t) {
                                return;
                            }
                        }
                    }
                    if !q.is_empty() {
                        let hay = format!(
                            "{} {} {}",
                            entry.name,
                            entry.summary,
                            entry.tags.join(" ")
                        )
                        .to_lowercase();
                        if !hay.contains(&q) {
                            return;
                        }
                    }
                    out.push(entry);
                };

            if state.picker_tag == PickerTagFilter::Origin {
                for e in ORIGIN_TARTARUS_SKILLS.iter() {
                    push_if_match(e, &mut candidates);
                }
            } else {
                for e in TARTARUS_SKILLS.iter() {
                    push_if_match(e, &mut candidates);
                }
                if allow_origin {
                    for e in ORIGIN_TARTARUS_SKILLS.iter() {
                        push_if_match(e, &mut candidates);
                    }
                }
            }

            let preview_h = 54.0_f32;
            let grid_h = (ui.available_height() - preview_h - 10.0).max(140.0);
            let grid_w = ui.available_width().max(260.0);
            let mut hovered_entry: Option<&'static TartarusSkillEntry> = None;

            egui::ScrollArea::vertical()
                .id_salt("picker_icon_grid")
                .max_height(grid_h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if candidates.is_empty() {
                        ui.add_space(20.0);
                        ui.label(
                            egui::RichText::new("沒有符合條件的技能（可切換標籤或取消「僅可用」）")
                                .size(scaled_size(ui, 11.8))
                                .color(TEXT_MUTED),
                        );
                        return;
                    }

                    let tile_w = 88.0_f32;
                    let cols = ((grid_w - 12.0) / (tile_w + 6.0)).floor().max(2.0) as usize;

                    for row in candidates.chunks(cols) {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            for &entry in row {
                                let compat = entry.can_be_used_by(current_arch);
                                let is_cur = cur_name == entry.name && cur_origin == entry.is_origin;
                                let is_dup_other = match target {
                                    SkillPickerTarget::Exclusive => setup
                                        .installed_skills
                                        .iter()
                                        .any(|s| s.is_origin == entry.is_origin && s.skill_name == entry.name),
                                    SkillPickerTarget::Installed(idx) => {
                                        let dup_exclusive = !entry.is_origin
                                            && setup.exclusive_skill == entry.name;
                                        let dup_other_slot = setup
                                            .installed_skills
                                            .iter()
                                            .enumerate()
                                            .any(|(i, s)| {
                                                i != idx
                                                    && s.is_origin == entry.is_origin
                                                    && s.skill_name == entry.name
                                            });
                                        dup_exclusive || dup_other_slot
                                    }
                                };
                                let selectable = compat && !is_dup_other;
                                let border = if is_cur {
                                    EMBER_GOLD
                                } else if !selectable {
                                    egui::Color32::from_rgb(56, 60, 70)
                                } else if entry.is_origin {
                                    RARITY_PRECIOUS
                                } else {
                                    BRONZE_BORDER
                                };

                                let short_name = entry
                                    .name
                                    .strip_prefix("始源塔羅斯：")
                                    .or_else(|| entry.name.strip_prefix("塔羅斯："))
                                    .unwrap_or(entry.name);

                                let resp = ui
                                    .allocate_ui_with_layout(
                                        egui::vec2(tile_w, 90.0),
                                        egui::Layout::top_down(egui::Align::Center),
                                        |ui| {
                                            let badge = if !compat {
                                                Some("不可用")
                                            } else if is_dup_other {
                                                Some("已佔用")
                                            } else if entry.is_origin {
                                                Some("始源")
                                            } else if is_cur {
                                                Some("已裝備")
                                            } else {
                                                None
                                            };
                                            let badge_col = if !compat {
                                                egui::Color32::from_rgb(245, 92, 92)
                                            } else if is_dup_other {
                                                EMBER_ORANGE
                                            } else if entry.is_origin {
                                                egui::Color32::from_rgb(232, 186, 255)
                                            } else {
                                                EMBER_GOLD
                                            };
                                            let icon_resp = render_clickable_big_icon(
                                                ui,
                                                &mut state.icon_cache,
                                                Some(entry.icon_file),
                                                56.0,
                                                border,
                                                badge,
                                                badge_col,
                                                selectable,
                                            );
                                            ui.label(
                                                egui::RichText::new(short_name)
                                                    .size(scaled_size(ui, 10.6))
                                                    .strong()
                                                    .color(if !selectable {
                                                        TEXT_MUTED
                                                    } else if is_cur {
                                                        EMBER_GOLD
                                                    } else {
                                                        TEXT_LIGHT
                                                    }),
                                            );
                                            icon_resp
                                        },
                                    )
                                    .inner;

                                if resp.hovered() {
                                    hovered_entry = Some(entry);
                                    state.picker_hover_skill =
                                        Some((entry.name, entry.is_origin));
                                }
                                if selectable && resp.clicked() {
                                    picked = Some((entry.name, entry.is_origin));
                                }
                            }
                        });
                        ui.add_space(6.0);
                    }
                });

            // ── 底部即時預覽列（始終可見不裁切）──
            ui.add_space(4.0);
            let preview_entry = hovered_entry.or_else(|| {
                state
                    .picker_hover_skill
                    .and_then(|(n, o)| find_tartarus_skill(n, o))
            });
            inner_card_frame(BRONZE_BORDER).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.set_min_height(42.0);
                if let Some(entry) = preview_entry {
                    ui.horizontal(|ui| {
                        render_icon(
                            ui,
                            &mut state.icon_cache,
                            entry.icon_file,
                            36.0,
                            if entry.is_origin {
                                RARITY_PRECIOUS
                            } else {
                                BRONZE_BORDER
                            },
                        );
                        ui.add_space(6.0);
                        ui.vertical(|ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(
                                    egui::RichText::new(format!(
                                        "{}{}",
                                        entry.name,
                                        setup.rarity.skill_tier_roman()
                                    ))
                                    .size(scaled_size(ui, 12.0))
                                    .strong()
                                    .color(if entry.is_origin {
                                        egui::Color32::from_rgb(232, 186, 255)
                                    } else {
                                        EMBER_GOLD
                                    }),
                                );
                                render_tag_chips(ui, entry.tags, entry.is_origin);
                            });
                            ui.label(
                                egui::RichText::new(entry.summary)
                                    .size(scaled_size(ui, 10.8))
                                    .color(if entry.player_affix_lines.is_empty() {
                                        TEXT_MUTED
                                    } else {
                                        GREEN_UP
                                    }),
                            );
                        });
                    });
                } else {
                    ui.label(
                        egui::RichText::new("滑鼠停駐預覽標籤與效果；點擊圖示立即裝備（Esc 可關閉）。")
                            .size(scaled_size(ui, 11.0))
                            .color(TEXT_MUTED),
                    );
                }
            });
        });

    if let Some((name, is_origin)) = picked {
        match target {
            SkillPickerTarget::Exclusive => {
                setup.exclusive_skill = name.to_string();
            }
            SkillPickerTarget::Installed(idx) => {
                setup.installed_skills[idx].skill_name = name.to_string();
                setup.installed_skills[idx].is_origin = is_origin;
            }
        }
        state.picker_target = None;
    } else if !open || close_clicked {
        state.picker_target = None;
    }
}

/// 繪製獨立滿版「追隨者」分頁
pub fn render_follower_page(
    ui: &mut egui::Ui,
    setup: &mut FollowerSetup,
    state: &mut FollowerUiState,
) {
    let total_w = ui.available_width();
    let total_h = ui.available_height();
    let gap = 10.0_f32;
    let usable_w = (total_w - gap * 2.0).max(780.0);
    let left_w = (usable_w * 0.25).floor().clamp(235.0, 325.0);
    let right_w = (usable_w * 0.29).floor().clamp(250.0, 360.0);
    let mid_w = (usable_w - left_w - right_w).max(320.0);

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap;

        // ── 左欄：引薦信與稱號 ──
        ui.allocate_ui_with_layout(
            egui::vec2(left_w, total_h),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                panel_frame().show(ui, |ui| {
                    ui.set_min_width((left_w - 24.0).max(180.0));
                    ui.set_min_height((total_h - 24.0).max(300.0));
                    section_header(ui, "引薦信與稱號");

                    ui.horizontal_wrapped(|ui| {
                        let all_selected = state.archetype_filter.is_none();
                        if ui
                            .selectable_label(
                                all_selected,
                                egui::RichText::new("全部")
                                    .size(scaled_size(ui, 12.2))
                                    .color(if all_selected { EMBER_ORANGE } else { TEXT_MUTED }),
                            )
                            .clicked()
                        {
                            state.archetype_filter = None;
                        }
                        for &arch in FollowerArchetype::all() {
                            let selected = state.archetype_filter == Some(arch);
                            if ui
                                .selectable_label(
                                    selected,
                                    egui::RichText::new(arch.short_label())
                                        .size(scaled_size(ui, 12.2))
                                        .color(if selected { EMBER_ORANGE } else { TEXT_MUTED }),
                                )
                                .clicked()
                            {
                                state.archetype_filter = Some(arch);
                            }
                        }
                    });

                    ui.add_space(6.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut state.search_query)
                            .hint_text("搜尋引薦信、角色名或詞條...")
                            .desired_width(f32::INFINITY),
                    );
                    ui.add_space(8.0);

                    let q = state.search_query.trim().to_lowercase();
                    egui::ScrollArea::vertical()
                        .id_salt("follower_letter_list")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            for entry in FOLLOWER_LETTERS {
                                if let Some(arch) = state.archetype_filter {
                                    if entry.archetype != arch {
                                        continue;
                                    }
                                }
                                if !q.is_empty() {
                                    let hay = format!(
                                        "{} {} {} {}",
                                        entry.display_name,
                                        entry.character_name,
                                        entry.archetype.label(),
                                        entry.summary_tag
                                    )
                                    .to_lowercase();
                                    if !hay.contains(&q) {
                                        continue;
                                    }
                                }

                                let is_selected = setup.letter_id == entry.id;
                                let arch_accent = match entry.archetype {
                                    FollowerArchetype::LionQueen => EMBER_GOLD,
                                    FollowerArchetype::LoneWolf => egui::Color32::from_rgb(130, 195, 255),
                                    FollowerArchetype::Mammoth => egui::Color32::from_rgb(232, 152, 92),
                                    FollowerArchetype::WitchRat => egui::Color32::from_rgb(186, 136, 255),
                                };
                                let supreme_red = rarity_accent(FollowerRarity::Supreme);
                                let (bg_fill, border, stroke_w) = if is_selected {
                                    let tinted = egui::Color32::from_rgb(
                                        (arch_accent.r() as u16 / 5 + 16) as u8,
                                        (arch_accent.g() as u16 / 5 + 19) as u8,
                                        (arch_accent.b() as u16 / 5 + 26) as u8,
                                    );
                                    (tinted, arch_accent, 2.2_f32)
                                } else if entry.is_supreme {
                                    (BG_INNER_CARD, supreme_red.gamma_multiply(0.45), 1.0_f32)
                                } else {
                                    (BG_INNER_CARD, STEEL_BORDER, 1.0_f32)
                                };

                                let card_resp = egui::Frame::none()
                                    .fill(bg_fill)
                                    .stroke(egui::Stroke::new(stroke_w, border))
                                    .rounding(egui::Rounding::same(6.0))
                                    .inner_margin(egui::Margin::same(8.0))
                                    .show(ui, |ui| {
                                        ui.set_min_width(ui.available_width());
                                        ui.horizontal(|ui| {
                                            render_icon(
                                                ui,
                                                &mut state.icon_cache,
                                                entry.archetype.icon_file(),
                                                38.0,
                                                if is_selected { arch_accent } else { border },
                                            );
                                            ui.add_space(5.0);
                                            ui.vertical(|ui| {
                                                ui.horizontal(|ui| {
                                                    ui.label(
                                                        egui::RichText::new(format!(
                                                            "{} · {}",
                                                            entry.archetype.short_label(),
                                                            entry.display_name
                                                        ))
                                                        .size(scaled_size(ui, 12.2))
                                                        .strong()
                                                        .color(if is_selected {
                                                            arch_accent
                                                        } else {
                                                            TEXT_LIGHT
                                                        }),
                                                    );
                                                    ui.with_layout(
                                                        egui::Layout::right_to_left(egui::Align::Center),
                                                        |ui| {
                                                            let badge = if is_selected {
                                                                "已選"
                                                            } else if entry.is_supreme {
                                                                "至臻"
                                                            } else {
                                                                "基礎"
                                                            };
                                                            let badge_color = if is_selected {
                                                                arch_accent
                                                            } else if entry.is_supreme {
                                                                supreme_red.gamma_multiply(0.85)
                                                            } else {
                                                                TEXT_MUTED
                                                            };
                                                            ui.label(
                                                                egui::RichText::new(badge)
                                                                    .size(scaled_size(ui, 10.6))
                                                                    .strong()
                                                                    .color(badge_color),
                                                            );
                                                        },
                                                    );
                                                });
                                                ui.label(
                                                    egui::RichText::new(entry.summary_tag)
                                                        .size(scaled_size(ui, 10.6))
                                                        .color(if is_selected {
                                                            TEXT_LIGHT
                                                        } else {
                                                            TEXT_MUTED
                                                        }),
                                                );
                                            });
                                        });
                                    });

                                if is_selected {
                                    let bar = egui::Rect::from_min_size(
                                        card_resp.response.rect.left_top() + egui::vec2(1.0, 4.0),
                                        egui::vec2(4.0, (card_resp.response.rect.height() - 8.0).max(8.0)),
                                    );
                                    ui.painter().rect_filled(bar, egui::Rounding::same(2.0), arch_accent);
                                }

                                let resp = card_resp.response.interact(egui::Sense::click());
                                if resp.clicked() {
                                    setup.apply_letter(entry);
                                }
                                ui.add_space(6.0);
                            }
                        });
                });
            },
        );

        // ── 中欄：塔羅斯技能與歷練 ──
        ui.allocate_ui_with_layout(
            egui::vec2(mid_w, total_h),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                panel_frame().show(ui, |ui| {
                    ui.set_min_width((mid_w - 24.0).max(240.0));
                    ui.set_min_height((total_h - 24.0).max(300.0));

                    egui::ScrollArea::vertical()
                        .id_salt("follower_detail_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            section_header(ui, "塔羅斯技能與歷練");

                            let active_letter = setup.active_letter();
                            let unlocked = setup.unlocked_installable_slots();
                            let enabled_now = setup.enabled;
                            let rar_col = rarity_accent(setup.rarity);

                            let banner_bg = egui::Color32::from_rgb(
                                (rar_col.r() as u16 / 8 + 14) as u8,
                                (rar_col.g() as u16 / 8 + 17) as u8,
                                (rar_col.b() as u16 / 8 + 23) as u8,
                            );

                            // ── 頂部追隨者展示台（依當前品質顯示對應色系）──
                            egui::Frame::none()
                                .fill(banner_bg)
                                .stroke(egui::Stroke::new(
                                    1.6_f32,
                                    if enabled_now { rar_col } else { STEEL_BORDER },
                                ))
                                .rounding(egui::Rounding::same(8.0))
                                .inner_margin(egui::Margin::same(12.0))
                                .show(ui, |ui| {
                                    ui.set_min_width(ui.available_width());
                                    ui.horizontal_top(|ui| {
                                        if let Some(letter) = active_letter {
                                            render_icon(
                                                ui,
                                                &mut state.icon_cache,
                                                letter.archetype.icon_file(),
                                                104.0,
                                                rar_col,
                                            );
                                            ui.add_space(12.0);
                                        }
                                        ui.vertical(|ui| {
                                            ui.horizontal_wrapped(|ui| {
                                                let arch_name = active_letter
                                                    .map(|l| l.archetype.label())
                                                    .unwrap_or("未選擇追隨者");
                                                ui.label(
                                                    egui::RichText::new(arch_name)
                                                        .size(scaled_size(ui, 18.0))
                                                        .strong()
                                                        .color(rar_col),
                                                );
                                                ui.add_space(6.0);
                                                ui.checkbox(
                                                    &mut setup.enabled,
                                                    egui::RichText::new(if enabled_now {
                                                        "已啟用追隨者"
                                                    } else {
                                                        "啟用追隨者"
                                                    })
                                                    .size(scaled_size(ui, 12.2))
                                                    .strong()
                                                    .color(if enabled_now {
                                                        GREEN_UP
                                                    } else {
                                                        TEXT_MUTED
                                                    }),
                                                );
                                            });

                                            let subtitle = active_letter
                                                .map(|l| {
                                                    format!(
                                                        "{}（{}） · {} · 可裝 {unlocked}/2 槽 ({}階)",
                                                        l.display_name,
                                                        l.character_name,
                                                        setup.rarity.label(),
                                                        setup.rarity.skill_tier_roman()
                                                    )
                                                })
                                                .unwrap_or_else(|| "請先從左側選擇引薦信".to_string());
                                            ui.label(
                                                egui::RichText::new(subtitle)
                                                    .size(scaled_size(ui, 11.8))
                                                    .color(TEXT_LIGHT),
                                            );

                                            if active_letter.is_some_and(|l| !l.is_supreme) {
                                                ui.add_space(4.0);
                                                ui.horizontal_wrapped(|ui| {
                                                    ui.label(
                                                        egui::RichText::new("品質：")
                                                            .size(scaled_size(ui, 11.2))
                                                            .color(TEXT_MUTED),
                                                    );
                                                    for &rar in FollowerRarity::base_selectable() {
                                                        let active = setup.rarity == rar;
                                                        let label = format!(
                                                            "{} ({}槽)",
                                                            rar.label(),
                                                            rar.max_installable_slots()
                                                        );
                                                        if ui
                                                            .selectable_label(
                                                                active,
                                                                egui::RichText::new(label)
                                                                    .size(scaled_size(ui, 11.2))
                                                                    .color(if active {
                                                                        rarity_accent(rar)
                                                                    } else {
                                                                        TEXT_MUTED
                                                                    }),
                                                            )
                                                            .clicked()
                                                        {
                                                            setup.rarity = rar;
                                                        }
                                                    }
                                                });
                                            }

                                            if let Some(letter) = active_letter {
                                                if !letter.affix_lines.is_empty() {
                                                    ui.add_space(4.0);
                                                    for &line in letter.affix_lines {
                                                        let (tag, col) = match classify_follower_affix(line) {
                                                            AffixScope::PlayerOrAlly => ("[放行]", GREEN_UP),
                                                            AffixScope::FollowerOnly => ("[僅自身]", TEXT_MUTED),
                                                        };
                                                        ui.horizontal_wrapped(|ui| {
                                                            ui.label(
                                                                egui::RichText::new(tag)
                                                                    .size(scaled_size(ui, 10.6))
                                                                    .color(col),
                                                            );
                                                            ui.label(
                                                                egui::RichText::new(line)
                                                                    .size(scaled_size(ui, 11.0))
                                                                    .color(TEXT_LIGHT),
                                                            );
                                                        });
                                                    }
                                                }
                                            }
                                        });
                                    });
                                });

                            ui.add_space(10.0);

                            // ── 三欄並排技能槽位（消除右側大片空白，對齊遊戲內並排展示）──
                            let avail_w = ui.available_width();
                            let col_gap = 8.0_f32;
                            let col_w = ((avail_w - col_gap * 2.0) / 3.0).max(170.0);

                            ui.horizontal_top(|ui| {
                                ui.spacing_mut().item_spacing.x = col_gap;

                                // ── 第 1 欄：固有／初始技能（可更換、不可歷練、最多 2 詞）──
                                ui.allocate_ui_with_layout(
                                    egui::vec2(col_w, 0.0),
                                    egui::Layout::top_down(egui::Align::Min),
                                    |ui| {
                                        inner_card_frame(BRONZE_BORDER).show(ui, |ui| {
                                            ui.set_min_width((col_w - 20.0).max(145.0));
                                            let excl_entry = find_tartarus_skill(&setup.exclusive_skill, false);
                                            let excl_icon = excl_entry
                                                .map(|e| e.icon_file)
                                                .or_else(|| find_skill_icon_by_name(&setup.exclusive_skill));

                                            ui.horizontal(|ui| {
                                                ui.label(
                                                    egui::RichText::new("固有技能")
                                                        .size(scaled_size(ui, 12.2))
                                                        .strong()
                                                        .color(EMBER_GOLD),
                                                );
                                                ui.label(
                                                    egui::RichText::new("不可歷練")
                                                        .size(scaled_size(ui, 10.2))
                                                        .color(TEXT_MUTED),
                                                );
                                            });
                                            ui.add_space(6.0);

                                            ui.vertical_centered(|ui| {
                                                let icon_resp = render_clickable_big_icon(
                                                    ui,
                                                    &mut state.icon_cache,
                                                    excl_icon,
                                                    74.0,
                                                    BRONZE_BORDER,
                                                    Some("更換"),
                                                    EMBER_GOLD,
                                                    true,
                                                );
                                                if icon_resp.clicked() {
                                                    state.picker_target = Some(SkillPickerTarget::Exclusive);
                                                    state.picker_search.clear();
                                                }
                                                ui.add_space(4.0);
                                                ui.label(
                                                    egui::RichText::new(format!(
                                                        "{}{}",
                                                        setup.exclusive_skill,
                                                        setup.rarity.skill_tier_roman()
                                                    ))
                                                    .size(scaled_size(ui, 12.2))
                                                    .strong()
                                                    .color(TEXT_LIGHT),
                                                );
                                            });

                                            if let Some(sk) = excl_entry {
                                                ui.add_space(3.0);
                                                render_tag_chips(ui, sk.tags, false);
                                                ui.label(
                                                    egui::RichText::new(sk.summary)
                                                        .size(scaled_size(ui, 10.4))
                                                        .color(TEXT_MUTED),
                                                );
                                            }

                                            ui.add_space(6.0);
                                            ui.separator();
                                            ui.add_space(4.0);
                                            ui.label(
                                                egui::RichText::new("輔助詞條（最多 2 詞）")
                                                    .size(scaled_size(ui, 10.4))
                                                    .color(TEXT_MUTED),
                                            );
                                            ui.add_space(3.0);
                                            while setup.exclusive_supports.len() < 2 {
                                                setup.exclusive_supports.push(String::new());
                                            }
                                            for s_idx in 0..2 {
                                                render_support_affix_picker(
                                                    ui,
                                                    &format!("follower_excl_sup_{s_idx}"),
                                                    &format!("輔助詞條 {}", s_idx + 1),
                                                    &setup.exclusive_skill,
                                                    false,
                                                    false,
                                                    &mut setup.exclusive_supports[s_idx],
                                                    &mut state.support_search[0][s_idx],
                                                );
                                                ui.add_space(3.0);
                                            }
                                        });
                                    },
                                );

                                // ── 第 2 & 3 欄：安裝槽位 1 / 2（最多 3 詞 · 最多 1 個始源）──
                                for idx in 0..2 {
                                    let is_unlocked = idx < unlocked;
                                    let other_origin = setup.other_slot_is_origin(idx);
                                    let slot = &mut setup.installed_skills[idx];
                                    let selected_entry =
                                        find_tartarus_skill(&slot.skill_name, slot.is_origin);
                                    let selected_icon = selected_entry
                                        .map(|e| e.icon_file)
                                        .or_else(|| find_skill_icon_by_name(&slot.skill_name));
                                    let border = if !is_unlocked {
                                        egui::Color32::from_rgb(42, 48, 58)
                                    } else if slot.is_origin && !slot.skill_name.is_empty() {
                                        RARITY_PRECIOUS
                                    } else {
                                        STEEL_BORDER
                                    };

                                    ui.allocate_ui_with_layout(
                                        egui::vec2(col_w, 0.0),
                                        egui::Layout::top_down(egui::Align::Min),
                                        |ui| {
                                            inner_card_frame(border).show(ui, |ui| {
                                                ui.set_min_width((col_w - 20.0).max(145.0));
                                                ui.horizontal(|ui| {
                                                    ui.label(
                                                        egui::RichText::new(format!("技能槽位 {}", idx + 1))
                                                            .size(scaled_size(ui, 12.2))
                                                            .strong()
                                                            .color(if is_unlocked {
                                                                if slot.is_origin && !slot.skill_name.is_empty() {
                                                                    egui::Color32::from_rgb(232, 186, 255)
                                                                } else {
                                                                    TEXT_LIGHT
                                                                }
                                                            } else {
                                                                TEXT_MUTED
                                                            }),
                                                    );
                                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                        if is_unlocked && !slot.skill_name.is_empty() {
                                                            if ui.small_button("卸下").clicked() {
                                                                slot.skill_name.clear();
                                                                slot.is_origin = false;
                                                            }
                                                        } else if !is_unlocked {
                                                            let req = if idx == 0 { "魔法+" } else { "稀有+" };
                                                            ui.label(
                                                                egui::RichText::new(req)
                                                                    .size(scaled_size(ui, 10.2))
                                                                    .color(TEXT_MUTED),
                                                            );
                                                        }
                                                    });
                                                });
                                                ui.add_space(6.0);

                                                ui.vertical_centered(|ui| {
                                                    let badge = if !is_unlocked {
                                                        Some("未解鎖")
                                                    } else if slot.is_origin && !slot.skill_name.is_empty() {
                                                        Some("始源")
                                                    } else if !slot.skill_name.is_empty() {
                                                        Some("更換")
                                                    } else {
                                                        Some("選擇")
                                                    };
                                                    let badge_col = if !is_unlocked {
                                                        TEXT_MUTED
                                                    } else if slot.is_origin && !slot.skill_name.is_empty() {
                                                        egui::Color32::from_rgb(232, 186, 255)
                                                    } else {
                                                        EMBER_GOLD
                                                    };
                                                    let icon_resp = render_clickable_big_icon(
                                                        ui,
                                                        &mut state.icon_cache,
                                                        selected_icon,
                                                        74.0,
                                                        border,
                                                        badge,
                                                        badge_col,
                                                        is_unlocked,
                                                    );
                                                    if is_unlocked && icon_resp.clicked() {
                                                        state.picker_target =
                                                            Some(SkillPickerTarget::Installed(idx));
                                                        state.picker_search.clear();
                                                    }
                                                    ui.add_space(4.0);
                                                    if slot.skill_name.is_empty() {
                                                        ui.label(
                                                            egui::RichText::new(if other_origin {
                                                                "點擊選擇（始源已佔用）"
                                                            } else {
                                                                "點擊選擇技能"
                                                            })
                                                            .size(scaled_size(ui, 11.2))
                                                            .color(TEXT_MUTED),
                                                        );
                                                    } else {
                                                        ui.label(
                                                            egui::RichText::new(format!(
                                                                "{}{}",
                                                                slot.skill_name,
                                                                setup.rarity.skill_tier_roman()
                                                            ))
                                                            .size(scaled_size(ui, 12.2))
                                                            .strong()
                                                            .color(if slot.is_origin {
                                                                egui::Color32::from_rgb(232, 186, 255)
                                                            } else {
                                                                TEXT_LIGHT
                                                            }),
                                                        );
                                                    }
                                                });

                                                if let Some(sk) = selected_entry {
                                                    ui.add_space(3.0);
                                                    render_tag_chips(ui, sk.tags, sk.is_origin);
                                                    ui.label(
                                                        egui::RichText::new(sk.summary)
                                                            .size(scaled_size(ui, 10.4))
                                                            .color(if sk.player_affix_lines.is_empty() {
                                                                TEXT_MUTED
                                                            } else {
                                                                GREEN_UP
                                                            }),
                                                    );
                                                }

                                                ui.add_space(6.0);
                                                ui.separator();
                                                ui.add_space(4.0);
                                                ui.label(
                                                    egui::RichText::new("輔助／歷練（最多 3 詞）")
                                                        .size(scaled_size(ui, 10.4))
                                                        .color(TEXT_MUTED),
                                                );
                                                ui.add_space(3.0);
                                                ui.add_enabled_ui(is_unlocked, |ui| {
                                                    while slot.supports.len() < 3 {
                                                        slot.supports.push(String::new());
                                                    }
                                                    for s_idx in 0..3 {
                                                        let slot_placeholder = if s_idx == 2 {
                                                            "歷練詞條 3（專屬池）".to_string()
                                                        } else {
                                                            format!("輔助詞條 {}", s_idx + 1)
                                                        };
                                                        render_support_affix_picker(
                                                            ui,
                                                            &format!("follower_slot_{idx}_sup_{s_idx}"),
                                                            &slot_placeholder,
                                                            &slot.skill_name,
                                                            slot.is_origin,
                                                            s_idx == 2,
                                                            &mut slot.supports[s_idx],
                                                            &mut state.support_search[idx + 1][s_idx],
                                                        );
                                                        ui.add_space(3.0);
                                                    }
                                                });
                                            });
                                        },
                                    );
                                }
                            });

                            ui.add_space(10.0);

                            // 底部：手動補充詞條
                            inner_card_frame(STEEL_BORDER).show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                ui.label(
                                    egui::RichText::new(
                                        "自訂追隨者詞條（每行一條，自動分入右側 5 類）",
                                    )
                                    .size(scaled_size(ui, 12.2))
                                    .strong()
                                    .color(TEXT_LIGHT),
                                );
                                ui.add_space(4.0);
                                ui.add(
                                    egui::TextEdit::multiline(&mut setup.custom_affix_text)
                                        .desired_rows(2)
                                        .desired_width(f32::INFINITY)
                                        .hint_text("範例：\n10 米內的敵人每有一種異常狀態，額外+2% 受到的傷害（疊乘）"),
                                );
                            });
                        });
                });
            },
        );

        // ── 右欄：生效開關與條件（5 類分組）──
        ui.allocate_ui_with_layout(
            egui::vec2(right_w, total_h),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                panel_frame().show(ui, |ui| {
                    ui.set_min_width((right_w - 24.0).max(200.0));
                    ui.set_min_height((total_h - 24.0).max(300.0));

                    egui::ScrollArea::vertical()
                        .id_salt("follower_conditions_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            section_header(ui, "生效開關與條件");

                            let audit = audit_follower_affixes(setup);

                            inner_card_frame(BRONZE_BORDER).show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "放行玩家 {} 條",
                                            audit.allowed_for_player.len()
                                        ))
                                        .size(scaled_size(ui, 12.5))
                                        .strong()
                                        .color(GREEN_UP),
                                    );
                                    ui.separator();
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "阻擋僅自身 {} 條",
                                            audit.blocked_follower_only.len()
                                        ))
                                        .size(scaled_size(ui, 12.5))
                                        .color(TEXT_MUTED),
                                    );
                                });
                                ui.add_space(3.0);
                                ui.label(
                                    egui::RichText::new(if setup.enabled {
                                        "已依 5 類性質分組（開關與層數自動保存）"
                                    } else {
                                        "預覽模式：勾選中欄「啟用追隨者」即可調整開關"
                                    })
                                    .size(scaled_size(ui, 11.2))
                                    .color(TEXT_MUTED),
                                );
                            });

                            ui.add_space(8.0);

                            if !audit.allowed_for_player.is_empty() {
                                ui.add_enabled_ui(setup.enabled, |ui| {
                                    render_toggle_group(
                                        ui,
                                        AffixCategory::PermanentAura.label(),
                                        GREEN_UP,
                                        &audit.permanent_auras,
                                        setup,
                                    );

                                    render_toggle_group(
                                        ui,
                                        AffixCategory::ConditionalBuff.label(),
                                        EMBER_GOLD,
                                        &audit.conditional_buffs,
                                        setup,
                                    );

                                    if !audit.stackables.is_empty() {
                                        ui.label(
                                            egui::RichText::new(AffixCategory::Stackable.label())
                                                .size(scaled_size(ui, 12.5))
                                                .strong()
                                                .color(egui::Color32::from_rgb(92, 168, 255)),
                                        );
                                        ui.add_space(4.0);
                                        let has_glacial = follower_has_glacial_trajectory(setup);
                                        for (line, spec) in &audit.stackables {
                                            let default_on = line == MYSTIC_SPREAD_STACK_KEY
                                                || line == PROJ_AMP_STACK_KEY;
                                            let entry = setup
                                                .active_conditions
                                                .entry(line.clone())
                                                .or_insert(default_on);
                                            let is_on = *entry;
                                            let stacks = setup
                                                .stack_counts
                                                .entry(line.clone())
                                                .or_insert(spec.default_val);
                                            *stacks = (*stacks).min(spec.max_val);
                                            let cur_stacks = *stacks;
                                            inner_card_frame(if is_on {
                                                egui::Color32::from_rgb(92, 168, 255)
                                            } else {
                                                STEEL_BORDER
                                            })
                                            .show(ui, |ui| {
                                                ui.set_min_width(ui.available_width());
                                                ui.checkbox(
                                                    entry,
                                                    egui::RichText::new(line)
                                                        .size(scaled_size(ui, 11.4))
                                                        .color(if is_on {
                                                            TEXT_LIGHT
                                                        } else {
                                                            TEXT_MUTED
                                                        }),
                                                );
                                                ui.add_enabled_ui(is_on, |ui| {
                                                    ui.add(
                                                        egui::Slider::new(stacks, 0..=spec.max_val)
                                                            .suffix(format!(" {}", spec.unit)),
                                                    );
                                                });
                                                let preview_text = if line == MYSTIC_SPREAD_STACK_KEY {
                                                    let bonus = (cur_stacks as f64) * 14.0;
                                                    Some(format!(
                                                        "當前 {cur_stacks} / {} 層 → 額外 +{bonus:.0}% 法術傷害",
                                                        spec.max_val
                                                    ))
                                                } else if line == PROJ_AMP_STACK_KEY {
                                                    let proj_pct = (1.014_f64.powi(cur_stacks as i32) - 1.0) * 100.0;
                                                    if has_glacial {
                                                        let cold_pct = (1.004_f64.powi(cur_stacks as i32) - 1.0) * 100.0;
                                                        Some(format!(
                                                            "當前 {cur_stacks} / {} 層 → 額外 +{proj_pct:.1}% 投射物傷害 · 額外 +{cold_pct:.1}% 冰冷傷害",
                                                            spec.max_val
                                                        ))
                                                    } else {
                                                        Some(format!(
                                                            "當前 {cur_stacks} / {} 層 → 額外 +{proj_pct:.1}% 投射物傷害",
                                                            spec.max_val
                                                        ))
                                                    }
                                                } else {
                                                    None
                                                };
                                                if let Some(txt) = preview_text {
                                                    ui.label(
                                                        egui::RichText::new(txt)
                                                            .size(scaled_size(ui, 10.6))
                                                            .strong()
                                                            .color(if is_on && cur_stacks > 0 {
                                                                GREEN_UP
                                                            } else {
                                                                TEXT_MUTED
                                                            }),
                                                    );
                                                }
                                            });
                                            ui.add_space(4.0);
                                        }
                                        ui.add_space(6.0);
                                    }

                                    render_toggle_group(
                                        ui,
                                        AffixCategory::MechanicGrant.label(),
                                        RARITY_PRECIOUS,
                                        &audit.mechanic_grants,
                                        setup,
                                    );
                                });
                            }

                            let blocked_header = format!(
                                "{}（{} 條）",
                                AffixCategory::FollowerOnly.label(),
                                audit.blocked_follower_only.len()
                            );
                            egui::CollapsingHeader::new(
                                egui::RichText::new(blocked_header)
                                    .size(scaled_size(ui, 12.0))
                                    .color(TEXT_MUTED),
                            )
                            .default_open(false)
                            .show(ui, |ui| {
                                if audit.blocked_follower_only.is_empty() {
                                    ui.label(
                                        egui::RichText::new("無")
                                            .size(scaled_size(ui, 11.5))
                                            .color(TEXT_MUTED),
                                    );
                                } else {
                                    for line in &audit.blocked_follower_only {
                                        inner_card_frame(egui::Color32::from_rgb(42, 48, 58)).show(
                                            ui,
                                            |ui| {
                                                ui.set_min_width(ui.available_width());
                                                ui.label(
                                                    egui::RichText::new(line)
                                                        .size(scaled_size(ui, 11.2))
                                                        .color(TEXT_MUTED),
                                                );
                                            },
                                        );
                                        ui.add_space(3.0);
                                    }
                                }
                            });
                        });
                });
            },
        );
    });

    // 浮動視覺化技能選擇器視窗
    render_skill_picker_modal(ui.ctx(), setup, state);
}
