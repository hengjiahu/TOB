use crate::assets::{default_gear_slot_icon_url, IconCache};
use crate::models::{
    parse_template_ranges, BuildContext, EquipmentItem, GearAffixEntry, GearAffixSection,
    GearKind, GearSlot, ParsedAffix, VerificationStatus,
};
use crate::ocr::parse_affix_block;
use crate::tlidb_crafted::{
    corroded_base_affixes_for_base_type, craft_bases_for_slot, craft_pool_for_base_type,
    tower_sequences_for_base_type, vorax_bases_for_slot, vorax_eligible_legendary_slots,
    CraftAffixFamily, TlidbCraftBase, TLIDB_BELT_BLENDING,
};
use crate::tlidb_gear::{legendaries_for_slot, TlidbLegendaryGear, TLIDB_LEGENDARY_GEAR};
use crate::tlidb_legendary_randoms::{legendary_random_pool, LegendaryRandomPool, TLIDB_LEGENDARY_RANDOM_POOLS};
use crate::ui_widgets::{
    paint_image_contain, scaled_size, ui_font_scale, ARCANE_BLUE, ARCANE_CYAN, BG_INNER_CARD,
    BG_PANEL_DARK, BRONZE_DARK, EMBER_GOLD, EMBER_ORANGE, GREEN_UP, RARITY_LEGENDARY,
    RARITY_PRECIOUS, RARITY_RARE, STEEL_BORDER, STEEL_DARK, TEXT_LIGHT, TEXT_MUTED,
};
use eframe::egui;

const CORRODED_RED: egui::Color32 = egui::Color32::from_rgb(248, 76, 98);
const VORAX_CRIMSON: egui::Color32 = egui::Color32::from_rgb(228, 48, 76);
const BLENDING_LILAC: egui::Color32 = egui::Color32::from_rgb(206, 147, 248);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GearEditorView {
    #[default]
    BasePicker,
    ItemEditor,
    OcrText,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PickerKindFilter {
    #[default]
    All,
    Legendary,
    Crafted,
    Vorax,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AffixPickerTarget {
    Base,
    CorrodedBase,
    TowerSequence,
    BeltBlending,
    LegendaryRandom { entry_idx: usize },
    Prefix { edit_idx: Option<usize> },
    Suffix { edit_idx: Option<usize> },
    VoraxOrgan { edit_idx: Option<usize> },
}

pub enum GearModalAction {
    None,
    SaveItem {
        item: EquipmentItem,
        remove_vorax_slot: Option<GearSlot>,
    },
    Unequip,
    RequestClipboardOcr,
    RequestScreenOcr,
    OpenAiSettings,
    Close,
}

#[derive(Debug, Clone)]
pub struct GearEditorState {
    pub view: GearEditorView,
    pub picker_kind: PickerKindFilter,
    pub picker_sub_filter: String,
    pub picker_search: String,

    // Active draft item
    pub name: String,
    pub icon_url: String,
    pub kind: GearKind,
    pub is_two_handed: bool,
    pub base_type: String,
    pub req_level: u32,
    pub base_stats: String,
    pub corroded: bool,
    pub entries: Vec<GearAffixEntry>,

    // OCR / raw text fallback
    pub ocr_text: String,
    pub ocr_preview: Vec<ParsedAffix>,

    // Inline searchable affix picker
    pub affix_picker: Option<AffixPickerTarget>,
    pub affix_search: String,
    pub affix_lib_filter: String,
}

impl Default for GearEditorState {
    fn default() -> Self {
        Self {
            view: GearEditorView::BasePicker,
            picker_kind: PickerKindFilter::All,
            picker_sub_filter: "全部".to_string(),
            picker_search: String::new(),
            name: String::new(),
            icon_url: String::new(),
            kind: GearKind::Crafted,
            is_two_handed: false,
            base_type: String::new(),
            req_level: 86,
            base_stats: String::new(),
            corroded: false,
            entries: Vec::new(),
            ocr_text: String::new(),
            ocr_preview: Vec::new(),
            affix_picker: None,
            affix_search: String::new(),
            affix_lib_filter: "全部".to_string(),
        }
    }
}

impl GearEditorState {
    pub fn open_for_slot(&mut self, slot: GearSlot, existing: Option<&EquipmentItem>) {
        self.picker_search.clear();
        self.picker_sub_filter = "全部".to_string();
        self.affix_picker = None;
        self.affix_search.clear();
        self.affix_lib_filter = "全部".to_string();

        if let Some(item) = existing {
            self.name = item.name.clone();
            self.icon_url = if item.icon_url.is_empty() {
                default_gear_slot_icon_url(slot).to_string()
            } else {
                item.icon_url.clone()
            };
            self.kind = item.kind;
            self.is_two_handed = item.is_two_handed;
            self.base_type = item.base_type.clone();
            self.req_level = if item.req_level > 0 { item.req_level } else { 86 };
            self.base_stats = item.base_stats.clone();
            self.corroded = item.corroded;

            if !item.structured_affixes.is_empty() {
                self.entries = item.structured_affixes.clone();
            } else if item.kind == GearKind::Legendary {
                // Reconstruct structured legendary entries from TLIDB catalog if available
                if let Some(preset) = TLIDB_LEGENDARY_GEAR.iter().find(|g| g.name == item.name) {
                    self.entries = build_legendary_entries(preset);
                } else {
                    self.entries = item
                        .affixes
                        .iter()
                        .map(|a| {
                            GearAffixEntry::from_template(
                                GearAffixSection::Legendary,
                                "",
                                "傳奇",
                                &a.raw_text,
                                "",
                                false,
                                None,
                            )
                        })
                        .collect();
                }
            } else {
                let default_sec = if item.kind == GearKind::Vorax {
                    GearAffixSection::Prefix
                } else {
                    GearAffixSection::Prefix
                };
                self.entries = item
                    .affixes
                    .iter()
                    .map(|a| {
                        GearAffixEntry::from_template(
                            default_sec,
                            "T0",
                            "自訂詞綴",
                            &a.raw_text,
                            "",
                            false,
                            None,
                        )
                    })
                    .collect();
            }

            self.ocr_text = item
                .affixes
                .iter()
                .map(|a| a.raw_text.as_str())
                .collect::<Vec<_>>()
                .join("\n");
            self.ocr_preview = item.affixes.clone();
            self.view = GearEditorView::ItemEditor;
        } else {
            self.name = format!("新{}", slot.label_zh());
            self.icon_url = default_gear_slot_icon_url(slot).to_string();
            self.kind = GearKind::Crafted;
            self.is_two_handed = false;
            self.base_type.clear();
            self.req_level = 86;
            self.base_stats.clear();
            self.corroded = false;
            self.entries.clear();
            self.ocr_text.clear();
            self.ocr_preview.clear();
            self.picker_kind = PickerKindFilter::All;
            self.view = GearEditorView::BasePicker;
        }
    }

    pub fn load_ocr_result(&mut self, slot: GearSlot, lines: &[String]) {
        self.name = format!("OCR {}", slot.label_zh());
        self.icon_url = default_gear_slot_icon_url(slot).to_string();
        self.kind = GearKind::Crafted;
        self.ocr_text = lines.join("\n");
        self.ocr_preview = parse_affix_block(&self.ocr_text, 0.80, 0.85);
        self.entries = self
            .ocr_preview
            .iter()
            .map(|a| {
                GearAffixEntry::from_template(
                    GearAffixSection::Prefix,
                    "T0",
                    "OCR",
                    &a.raw_text,
                    "",
                    false,
                    None,
                )
            })
            .collect();
        self.view = GearEditorView::OcrText;
    }

    pub fn load_legendary(&mut self, slot: GearSlot, preset: &TlidbLegendaryGear) {
        self.name = preset.name.to_string();
        self.icon_url = preset.icon_url.to_string();
        self.kind = GearKind::Legendary;
        self.is_two_handed = slot == GearSlot::WeaponMain && preset.is_two_handed;
        self.base_type = preset.base_type.to_string();
        self.req_level = 86;
        self.base_stats.clear();
        self.corroded = false;
        self.entries = build_legendary_entries(preset);
        self.affix_picker = None;
        self.view = GearEditorView::ItemEditor;
    }

    pub fn load_craft_base(&mut self, slot: GearSlot, base: &TlidbCraftBase) {
        self.name = base.name.to_string();
        self.icon_url = base.icon_url.to_string();
        self.kind = if base.is_vorax && !slot.is_weapon() {
            GearKind::Vorax
        } else {
            GearKind::Crafted
        };
        self.is_two_handed = slot == GearSlot::WeaponMain && base.is_two_handed;
        self.base_type = base.base_type.to_string();
        self.req_level = if base.req_level > 0 { base.req_level } else { 86 };
        self.base_stats = base.base_stats.to_string();
        self.corroded = false;
        self.entries.clear();
        self.affix_picker = None;
        self.view = GearEditorView::ItemEditor;
    }

    pub fn build_equipment_item(&self, slot: GearSlot) -> EquipmentItem {
        let final_kind = if slot.is_weapon() && self.kind == GearKind::Vorax {
            GearKind::Crafted
        } else {
            self.kind
        };
        let final_2h = slot == GearSlot::WeaponMain && self.is_two_handed;

        let affixes = if self.view == GearEditorView::OcrText {
            self.ocr_preview.clone()
        } else {
            let calc_block = self
                .entries
                .iter()
                .map(|e| e.calc_text())
                .collect::<Vec<_>>()
                .join("\n");
            parse_affix_block(&calc_block, 0.95, 0.85)
        };

        let any_corroded = self.corroded
            || self
                .entries
                .iter()
                .any(|e| e.is_corroded || e.section == GearAffixSection::CorrodedBase);

        EquipmentItem {
            id: format!("item_{:?}", slot),
            name: if self.name.trim().is_empty() {
                format!("自訂{}", slot.label_zh())
            } else {
                self.name.clone()
            },
            slot,
            icon_url: self.icon_url.clone(),
            kind: final_kind,
            is_two_handed: final_2h,
            base_type: self.base_type.clone(),
            corroded: any_corroded,
            req_level: self.req_level,
            base_stats: self.base_stats.clone(),
            structured_affixes: self.entries.clone(),
            affixes,
        }
    }

    fn sync_corroded_flag(&mut self) {
        if self
            .entries
            .iter()
            .any(|e| e.is_corroded || e.section == GearAffixSection::CorrodedBase)
        {
            self.corroded = true;
        }
    }
}

pub fn build_legendary_entries(preset: &TlidbLegendaryGear) -> Vec<GearAffixEntry> {
    let normal_lines: Vec<&str> = preset
        .raw_affixes
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    let corr_lines: Vec<&str> = preset
        .corroded_affixes
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();

    // When raw_affixes contains <...> random placeholders, TLIDB's corroded_affixes list
    // often omits those placeholders, so naive index-based pairing shifts all later lines!
    // Only advance `corr_cursor` on non-placeholder lines when counts differ.
    let same_len = normal_lines.len() == corr_lines.len();
    let mut corr_cursor = 0usize;

    normal_lines
        .iter()
        .map(|norm| {
            let is_placeholder = norm.starts_with('<') && norm.ends_with('>');
            if is_placeholder {
                if same_len {
                    corr_cursor += 1;
                }
                GearAffixEntry::from_template(
                    GearAffixSection::Legendary,
                    "",
                    *norm,
                    *norm,
                    "",
                    false,
                    None,
                )
            } else {
                let corr = corr_lines.get(corr_cursor).copied().unwrap_or("");
                corr_cursor += 1;
                GearAffixEntry::from_template(
                    GearAffixSection::Legendary,
                    "",
                    "傳奇",
                    *norm,
                    corr,
                    false,
                    None,
                )
            }
        })
        .collect()
}

/// 渲染 91TOB 風格兩階段裝備編輯器（底材選擇 ↔ 左編輯 / 右即時預覽）
#[allow(clippy::too_many_arguments)]
pub fn show_gear_editor_modal(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    slot: GearSlot,
    state: &mut GearEditorState,
    build_ctx: &BuildContext,
    icon_cache: &mut IconCache,
    is_currently_equipped: bool,
    vorax_conflict_slot: Option<GearSlot>,
    ai_connected: bool,
    ai_supports_vision: bool,
    inner_w: f32,
    inner_h: f32,
) -> GearModalAction {
    let mut action = GearModalAction::None;

    if slot.is_weapon() && state.picker_kind == PickerKindFilter::Vorax {
        state.picker_kind = PickerKindFilter::All;
    }

    ui.set_min_width(inner_w);
    ui.set_max_width(inner_w);
    ui.set_max_height(inner_h);

    match state.view {
        GearEditorView::BasePicker => {
            show_base_picker_view(
                ui,
                ctx,
                slot,
                state,
                icon_cache,
                is_currently_equipped,
                ai_connected,
                ai_supports_vision,
                inner_w,
                inner_h,
                &mut action,
            );
        }
        GearEditorView::ItemEditor => {
            show_item_editor_view(
                ui,
                ctx,
                slot,
                state,
                build_ctx,
                icon_cache,
                is_currently_equipped,
                vorax_conflict_slot,
                inner_w,
                inner_h,
                &mut action,
            );
        }
        GearEditorView::OcrText => {
            show_ocr_view(
                ui,
                slot,
                state,
                is_currently_equipped,
                ai_connected,
                ai_supports_vision,
                inner_h,
                &mut action,
            );
        }
    }

    action
}

#[allow(clippy::too_many_arguments)]
fn show_base_picker_view(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    slot: GearSlot,
    state: &mut GearEditorState,
    icon_cache: &mut IconCache,
    is_currently_equipped: bool,
    ai_connected: bool,
    ai_supports_vision: bool,
    inner_w: f32,
    inner_h: f32,
    action: &mut GearModalAction,
) {
    // Top bar Row 1: kind tabs + Unequip/Close (拆為兩列避免大字體時右側按鈕被擠成一條)
    ui.horizontal(|ui| {
        ui.selectable_value(&mut state.picker_kind, PickerKindFilter::All, "全部裝備");
        ui.selectable_value(&mut state.picker_kind, PickerKindFilter::Legendary, "📦 傳奇裝備");
        ui.selectable_value(&mut state.picker_kind, PickerKindFilter::Crafted, "🛠 自製底材");
        if !slot.is_weapon() {
            ui.selectable_value(&mut state.picker_kind, PickerKindFilter::Vorax, "◆ 渴血肢體");
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("✖ 關閉").clicked() {
                *action = GearModalAction::Close;
            }
            if is_currently_equipped && ui.button("🗑 卸下").clicked() {
                *action = GearModalAction::Unequip;
            }
        });
    });
    // Top bar Row 2: search + OCR shortcut
    ui.horizontal_wrapped(|ui| {
        ui.label("🔍 搜尋:");
        ui.add(
            egui::TextEdit::singleline(&mut state.picker_search)
                .hint_text("搜尋裝備名稱、底材或詞綴...")
                .desired_width((240.0 * ui_font_scale(ui)).clamp(200.0, 320.0)),
        );
        if !state.picker_search.is_empty() && ui.small_button("清除").clicked() {
            state.picker_search.clear();
        }
        ui.separator();
        let ocr_ready = ai_connected && ai_supports_vision;
        let ocr_tab_lbl = if ocr_ready {
            "📷 截圖 OCR / 文字"
        } else {
            "🔒 截圖 OCR / 文字"
        };
        let resp = ui.button(ocr_tab_lbl);
        if resp.clicked() {
            state.view = GearEditorView::OcrText;
        }
        if !ocr_ready {
            let tip = if !ai_connected {
                "截圖 OCR 需先至「⚙ 設定」連接 AI 模型才可使用（手動貼上文字詞綴仍可使用）"
            } else {
                "目前選用的 AI 模型僅支援文字，請切換支援圖片的模型才可使用截圖 OCR"
            };
            resp.on_hover_text(tip);
        }
    });
    ui.separator();

    // 91TOB Two-Pane Split: Left Category Tree + Right Searchable Grid
    let categories: &[(&str, bool)] = match slot {
        GearSlot::WeaponMain => &[
            ("全部", false),
            ("單手武器", true),
            ("爪", false),
            ("匕首", false),
            ("單手劍", false),
            ("單手錘", false),
            ("單手斧", false),
            ("法杖", false),
            ("靈杖", false),
            ("魔杖", false),
            ("手杖", false),
            ("手槍", false),
            ("雙手武器", true),
            ("雙手劍", false),
            ("雙手錘", false),
            ("雙手斧", false),
            ("錫杖", false),
            ("長杖", false),
            ("弓", false),
            ("弩", false),
            ("火槍", false),
            ("火砲", false),
        ],
        GearSlot::WeaponOff => &[
            ("全部", false),
            ("盾牌", true),
            ("力量盾牌", false),
            ("敏捷盾牌", false),
            ("智慧盾牌", false),
            ("單手武器雙持", true),
            ("單手劍", false),
            ("匕首", false),
            ("爪", false),
            ("單手錘", false),
            ("單手斧", false),
            ("法杖", false),
            ("靈杖", false),
            ("魔杖", false),
            ("手杖", false),
            ("手槍", false),
        ],
        GearSlot::Helm | GearSlot::Chest | GearSlot::Gloves | GearSlot::Boots => &[
            ("全部", false),
            ("力量", false),
            ("敏捷", false),
            ("智慧", false),
            ("渴血肢體", false),
        ],
        GearSlot::RingLeft | GearSlot::RingRight => &[
            ("全部", false),
            ("戒指", false),
            ("靈戒", false),
            ("渴血肢體", false),
        ],
        GearSlot::Necklace | GearSlot::Belt => &[("全部", false), ("一般底材", false), ("渴血肢體", false)],
    };

    if !categories.iter().any(|(c, _)| *c == state.picker_sub_filter) {
        state.picker_sub_filter = "全部".to_string();
    }

    let left_w = 136.0_f32;
    let right_w = (inner_w - left_w - 14.0).max(300.0);
    let split_h = ui.available_height().min(inner_h - 56.0).max(200.0);

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;

        // LEFT: Category Tree — MUST use allocate_ui_with_layout(top_down) so Frame never inherits left_to_right!
        ui.allocate_ui_with_layout(
            egui::vec2(left_w, split_h),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_min_width(left_w);
                ui.set_max_width(left_w);
                ui.set_max_height(split_h);
                egui::Frame::none()
                    .fill(BG_INNER_CARD)
                    .stroke(egui::Stroke::new(1.0_f32, STEEL_DARK))
                    .rounding(egui::Rounding::same(6.0))
                    .inner_margin(egui::Margin::same(6.0))
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.set_width((left_w - 14.0).max(80.0));
                            egui::ScrollArea::vertical()
                                .id_salt("gear_cat_tree_scroll")
                                .max_height((split_h - 14.0).max(120.0))
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    for (cat, is_group_hdr) in categories {
                                        let selected = state.picker_sub_filter == *cat;
                                        let lbl = if *is_group_hdr {
                                            egui::RichText::new(format!("▸ {}", cat))
                                                .strong()
                                                .color(if selected { EMBER_GOLD } else { ARCANE_CYAN })
                                                .size(scaled_size(ui, 11.5))
                                        } else {
                                            egui::RichText::new(*cat)
                                                .color(if selected { EMBER_GOLD } else { TEXT_LIGHT })
                                                .size(scaled_size(ui, 11.5))
                                        };
                                        if ui.selectable_label(selected, lbl).clicked() {
                                            state.picker_sub_filter = (*cat).to_string();
                                        }
                                    }
                                });
                        });
                    });
            },
        );

        // RIGHT: Mixed or Filtered Equipment Cards (Crafted Bases + Vorax + Legendaries)
        ui.allocate_ui_with_layout(
            egui::vec2(right_w, split_h),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_min_width(right_w);
                ui.set_max_width(right_w);
                ui.set_max_height(split_h);
                let q = state.picker_search.trim().to_lowercase();
                let sub = state.picker_sub_filter.clone();

                let total_craft_cnt = craft_bases_for_slot(slot, false).len();
                let total_leg_cnt = legendaries_for_slot(slot).len();
                let total_vorax_cnt = if slot.is_weapon() { 0 } else { vorax_bases_for_slot(slot).len() };

                let show_vorax = !slot.is_weapon()
                    && matches!(state.picker_kind, PickerKindFilter::All | PickerKindFilter::Vorax)
                    && (sub == "全部" || sub == "渴血肢體");
                let show_crafted = matches!(state.picker_kind, PickerKindFilter::All | PickerKindFilter::Crafted)
                    && sub != "渴血肢體";
                let show_leg = matches!(state.picker_kind, PickerKindFilter::All | PickerKindFilter::Legendary)
                    && sub != "渴血肢體";

                let vorax_list: Vec<&TlidbCraftBase> = if show_vorax {
                    vorax_bases_for_slot(slot)
                        .into_iter()
                        .filter(|b| {
                            q.is_empty()
                                || b.name.to_lowercase().contains(&q)
                                || b.base_type.to_lowercase().contains(&q)
                        })
                        .collect()
                } else {
                    Vec::new()
                };

                let craft_list: Vec<&TlidbCraftBase> = if show_crafted {
                    craft_bases_for_slot(slot, false)
                        .into_iter()
                        .filter(|b| {
                            let sub_ok = match sub.as_str() {
                                "全部" | "一般底材" => true,
                                "單手武器" | "單手武器雙持" => b.slot == GearSlot::WeaponMain && !b.is_two_handed,
                                "雙手武器" => b.is_two_handed,
                                "盾牌" => b.slot == GearSlot::WeaponOff,
                                other => b.base_type.contains(other),
                            };
                            let q_ok = q.is_empty()
                                || b.name.to_lowercase().contains(&q)
                                || b.base_type.to_lowercase().contains(&q)
                                || b.base_stats.to_lowercase().contains(&q);
                            sub_ok && q_ok
                        })
                        .collect()
                } else {
                    Vec::new()
                };

                let leg_list: Vec<&TlidbLegendaryGear> = if show_leg {
                    legendaries_for_slot(slot)
                        .into_iter()
                        .filter(|p| {
                            let sub_ok = match sub.as_str() {
                                "全部" | "一般底材" => true,
                                "單手武器" | "單手武器雙持" => p.slot == GearSlot::WeaponMain && !p.is_two_handed,
                                "雙手武器" => p.is_two_handed,
                                "盾牌" => p.slot == GearSlot::WeaponOff,
                                other => p.base_type.contains(other),
                            };
                            let q_ok = q.is_empty()
                                || p.name.to_lowercase().contains(&q)
                                || p.base_type.to_lowercase().contains(&q)
                                || p.raw_affixes.to_lowercase().contains(&q);
                            sub_ok && q_ok
                        })
                        .collect()
                } else {
                    Vec::new()
                };

                ui.weak(format!(
                    "本部位收錄：傳奇 {} 件 · 自製底材 {} 件{}｜目前篩選顯示 {} 件",
                    total_leg_cnt,
                    total_craft_cnt,
                    if !slot.is_weapon() {
                        format!(" · 渴血肢體 {} 件", total_vorax_cnt)
                    } else {
                        String::new()
                    },
                    vorax_list.len() + craft_list.len() + leg_list.len()
                ));
                ui.add_space(4.0);

                let cols = if right_w >= 760.0 { 3 } else { 2 };
                let card_w = ((right_w - 22.0 - ((cols - 1) as f32) * 8.0) / (cols as f32))
                    .floor()
                    .max(150.0);

                egui::ScrollArea::vertical()
                    .id_salt("gear_base_picker_grid_scroll")
                    .max_height((split_h - 32.0).max(160.0))
                    .show(ui, |ui| {
                        // 1. Vorax Limbs
                        if !vorax_list.is_empty() {
                            ui.colored_label(
                                VORAX_CRIMSON,
                                egui::RichText::new("◆ 渴血裝備底材（全身限 1 件 · 支援縫合詞綴與傳奇核心）")
                                    .strong()
                                    .size(scaled_size(ui, 12.0)),
                            );
                            ui.add_space(3.0);
                            let mut picked_vorax: Option<&TlidbCraftBase> = None;
                            egui::Grid::new("picker_vorax_grid")
                                .spacing([8.0, 8.0])
                                .show(ui, |ui| {
                                    for (i, b) in vorax_list.iter().enumerate() {
                                        if paint_craft_base_card(ui, ctx, icon_cache, b, card_w, VORAX_CRIMSON) {
                                            picked_vorax = Some(*b);
                                        }
                                        if (i + 1) % cols == 0 {
                                            ui.end_row();
                                        }
                                    }
                                });
                            if let Some(b) = picked_vorax {
                                state.load_craft_base(slot, b);
                                return;
                            }
                            ui.add_space(8.0);
                        }

                        // 2. Crafted Bases
                        if !craft_list.is_empty() {
                            ui.colored_label(
                                RARITY_PRECIOUS,
                                egui::RichText::new(format!(
                                    "🛠 自製裝備底材（共 {} 件 · 已依需求等級由高至低排序）",
                                    craft_list.len()
                                ))
                                .strong()
                                .size(scaled_size(ui, 12.0)),
                            );
                            ui.add_space(3.0);
                            let mut picked_craft: Option<&TlidbCraftBase> = None;
                            egui::Grid::new("picker_craft_grid")
                                .spacing([8.0, 8.0])
                                .show(ui, |ui| {
                                    for (i, b) in craft_list.iter().enumerate() {
                                        if paint_craft_base_card(ui, ctx, icon_cache, b, card_w, RARITY_PRECIOUS) {
                                            picked_craft = Some(*b);
                                        }
                                        if (i + 1) % cols == 0 {
                                            ui.end_row();
                                        }
                                    }
                                });
                            if let Some(b) = picked_craft {
                                state.load_craft_base(slot, b);
                                return;
                            }
                            ui.add_space(8.0);
                        }

                        // 3. Legendaries
                        if !leg_list.is_empty() {
                            ui.colored_label(
                                RARITY_LEGENDARY,
                                egui::RichText::new(format!(
                                    "📦 傳奇裝備（共 {} 件 · 選擇後可微調詞條數值與切換侵蝕升階）",
                                    leg_list.len()
                                ))
                                .strong()
                                .size(scaled_size(ui, 12.0)),
                            );
                            ui.add_space(3.0);
                            let mut picked_leg: Option<&TlidbLegendaryGear> = None;
                            egui::Grid::new("picker_leg_grid")
                                .spacing([8.0, 8.0])
                                .show(ui, |ui| {
                                    for (i, p) in leg_list.iter().enumerate() {
                                        if paint_legendary_card(ui, ctx, icon_cache, slot, p, card_w) {
                                            picked_leg = Some(*p);
                                        }
                                        if (i + 1) % cols == 0 {
                                            ui.end_row();
                                        }
                                    }
                                });
                            if let Some(p) = picked_leg {
                                state.load_legendary(slot, p);
                            }
                        }
                    });
            },
        );
    });
}

fn paint_craft_base_card(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    icon_cache: &mut IconCache,
    base: &TlidbCraftBase,
    card_w: f32,
    accent: egui::Color32,
) -> bool {
    let (rect, r) = ui.allocate_exact_size(egui::vec2(card_w, 78.0), egui::Sense::click());
    let hovered = r.hovered();
    ui.painter().rect(
        rect,
        egui::Rounding::same(6.0),
        if hovered {
            egui::Color32::from_rgb(26, 34, 48)
        } else {
            BG_INNER_CARD
        },
        egui::Stroke::new(
            if hovered { 1.8_f32 } else { 1.1_f32 },
            if hovered { ARCANE_CYAN } else { accent.gamma_multiply(0.75) },
        ),
    );
    let icon_r = egui::Rect::from_min_size(
        egui::pos2(rect.left() + 7.0, rect.top() + 7.0),
        egui::vec2(44.0, 64.0),
    );
    if ui.is_rect_visible(icon_r) {
        if let Some(tex) = icon_cache.get_or_request(ctx, base.icon_url) {
            paint_image_contain(ui, tex, icon_r, 4.0);
        }
    }
    let clip = ui.painter().with_clip_rect(rect.shrink(4.0));
    let lv_badge = if base.req_level > 0 {
        format!("Lv.{}", base.req_level)
    } else {
        "肢體".to_string()
    };
    let hand_tag = if base.is_two_handed { "[雙手] " } else { "" };
    clip.text(
        egui::pos2(icon_r.right() + 8.0, rect.top() + 17.0),
        egui::Align2::LEFT_CENTER,
        format!("{}{}", hand_tag, base.name),
        egui::FontId::proportional(scaled_size(ui, 11.8)),
        accent,
    );
    clip.text(
        egui::pos2(icon_r.right() + 8.0, rect.top() + 34.0),
        egui::Align2::LEFT_CENTER,
        format!("{} · {}", base.base_type, lv_badge),
        egui::FontId::proportional(scaled_size(ui, 10.0)),
        TEXT_MUTED,
    );
    if let Some(first_stat) = base.base_stats.lines().next() {
        let short_s: String = first_stat.chars().take(24).collect();
        clip.text(
            egui::pos2(icon_r.right() + 8.0, rect.top() + 54.0),
            egui::Align2::LEFT_CENTER,
            short_s,
            egui::FontId::proportional(scaled_size(ui, 10.0)),
            TEXT_LIGHT,
        );
    }
    let tip = format!(
        "【{} · {}】{}\n{}\n\n點擊進入自製/打造詞綴編輯器",
        base.base_type, lv_badge, base.name, base.base_stats
    );
    r.on_hover_text(tip).clicked()
}

fn paint_legendary_card(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    icon_cache: &mut IconCache,
    slot: GearSlot,
    preset: &TlidbLegendaryGear,
    card_w: f32,
) -> bool {
    let (rect, r) = ui.allocate_exact_size(egui::vec2(card_w, 86.0), egui::Sense::click());
    let hovered = r.hovered();
    ui.painter().rect(
        rect,
        egui::Rounding::same(6.0),
        if hovered {
            egui::Color32::from_rgb(30, 34, 46)
        } else {
            BG_INNER_CARD
        },
        egui::Stroke::new(
            if hovered { 1.8_f32 } else { 1.1_f32 },
            if hovered { ARCANE_CYAN } else { RARITY_LEGENDARY },
        ),
    );
    let icon_r = egui::Rect::from_min_size(
        egui::pos2(rect.left() + 7.0, rect.top() + 7.0),
        egui::vec2(46.0, 72.0),
    );
    if ui.is_rect_visible(icon_r) {
        if let Some(tex) = icon_cache.get_or_request(ctx, preset.icon_url) {
            paint_image_contain(ui, tex, icon_r, 4.0);
        }
    }
    let clip = ui.painter().with_clip_rect(rect.shrink(4.0));
    let hand_tag = if slot == GearSlot::WeaponMain {
        if preset.is_two_handed { "[雙手] " } else { "[單手] " }
    } else {
        ""
    };
    clip.text(
        egui::pos2(icon_r.right() + 8.0, rect.top() + 16.0),
        egui::Align2::LEFT_CENTER,
        format!("{}{} ({})", hand_tag, preset.name, preset.base_type),
        egui::FontId::proportional(scaled_size(ui, 11.6)),
        if preset.is_two_handed { EMBER_ORANGE } else { RARITY_LEGENDARY },
    );
    for (li, aff) in preset.raw_affixes.lines().take(3).enumerate() {
        let short_aff: String = aff.chars().take(22).collect();
        clip.text(
            egui::pos2(icon_r.right() + 8.0, rect.top() + 34.0 + (li as f32) * 14.5),
            egui::Align2::LEFT_CENTER,
            short_aff,
            egui::FontId::proportional(scaled_size(ui, 9.8)),
            TEXT_LIGHT,
        );
    }
    let has_corr = !preset.corroded_affixes.is_empty();
    let tip = format!(
        "【{}】{}\n{}{}\n\n點擊進入詞條數值調整與侵蝕編輯",
        preset.base_type,
        preset.name,
        preset.raw_affixes,
        if has_corr {
            "\n\n★ 編年史已收錄此傳奇之「已侵蝕」詞條提升資料"
        } else {
            ""
        }
    );
    r.on_hover_text(tip).clicked()
}

fn show_item_editor_view(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    slot: GearSlot,
    state: &mut GearEditorState,
    build_ctx: &BuildContext,
    icon_cache: &mut IconCache,
    is_currently_equipped: bool,
    vorax_conflict_slot: Option<GearSlot>,
    inner_w: f32,
    inner_h: f32,
    action: &mut GearModalAction,
) {
    let vorax_blocked = state.kind == GearKind::Vorax && vorax_conflict_slot.is_some();

    // Top Navigation Strip (< 返回裝備列表 | 基底資訊 | 已侵蝕開關)
    // Top bar Row 1: 返回 + 裝備類型 + 右側操作按鈕（拆兩列避免按鈕被擠壓）
    let mut go_back = false;
    ui.horizontal(|ui| {
        if ui.button("⬅ 返回裝備列表").clicked() {
            state.affix_picker = None;
            state.view = GearEditorView::BasePicker;
            go_back = true;
            return;
        }
        ui.separator();
        let kind_col = match state.kind {
            GearKind::Vorax => VORAX_CRIMSON,
            GearKind::Legendary => RARITY_LEGENDARY,
            GearKind::Crafted => RARITY_PRECIOUS,
        };
        ui.colored_label(
            kind_col,
            egui::RichText::new(format!(
                "[{} · {}]",
                state.kind.label_zh(),
                if state.base_type.is_empty() {
                    slot.label_zh()
                } else {
                    state.base_type.as_str()
                }
            ))
            .strong(),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("✖ 關閉").clicked() {
                *action = GearModalAction::Close;
            }
            if ui.button("📷 OCR/文字").clicked() {
                state.ocr_text = state
                    .entries
                    .iter()
                    .map(|e| e.rendered_text())
                    .collect::<Vec<_>>()
                    .join("\n");
                state.ocr_preview = parse_affix_block(&state.ocr_text, 0.95, 0.85);
                state.view = GearEditorView::OcrText;
            }
        });
    });
    if go_back {
        return;
    }
    // Top bar Row 2: 侵蝕開關與雙手提示
    ui.horizontal_wrapped(|ui| {
        let corr_btn = egui::Button::new(
            egui::RichText::new(if state.corroded {
                "🔥 已侵蝕 (Corroded)"
            } else {
                "○ 未侵蝕"
            })
            .size(scaled_size(ui, 11.5))
            .color(if state.corroded {
                egui::Color32::WHITE
            } else {
                TEXT_MUTED
            }),
        )
        .fill(if state.corroded {
            egui::Color32::from_rgb(165, 32, 52)
        } else {
            BG_INNER_CARD
        })
        .stroke(egui::Stroke::new(
            1.2_f32,
            if state.corroded { CORRODED_RED } else { STEEL_BORDER },
        ));
        if ui.add(corr_btn).clicked() {
            state.corroded = !state.corroded;
        }
        if state.is_two_handed {
            ui.separator();
            ui.colored_label(EMBER_ORANGE, "⚠ 雙手武器（將鎖定副手）");
        }
    });
    ui.separator();

    // Two-Column 91TOB Layout: Left (~61%) Affix Editor | Right (~37%) Live Preview Card
    let right_w = (inner_w * 0.37).clamp(260.0, 340.0);
    let left_w = (inner_w - right_w - 14.0).max(280.0);
    let panel_h = ui.available_height().min(inner_h - 54.0).max(200.0);

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;

        // ==================== LEFT COLUMN: AFFIX EDITOR ====================
        ui.allocate_ui_with_layout(
            egui::vec2(left_w, panel_h),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_min_width(left_w);
                ui.set_max_width(left_w);
                ui.set_max_height(panel_h);

                // Vorax whole-body 1-piece conflict banner
                if let Some(other) = vorax_conflict_slot {
                    if state.kind == GearKind::Vorax {
                        egui::Frame::none()
                            .fill(egui::Color32::from_rgb(44, 18, 24))
                            .stroke(egui::Stroke::new(1.2_f32, VORAX_CRIMSON))
                            .rounding(egui::Rounding::same(6.0))
                            .inner_margin(egui::Margin::same(8.0))
                            .show(ui, |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    ui.colored_label(
                                        EMBER_GOLD,
                                        format!("⚠ 全身已於 [{}] 穿戴渴血裝備（上限 1 件）", other.label_zh()),
                                    );
                                    if ui
                                        .button(format!("🔄 卸下 [{}] 並改裝於此", other.label_zh()))
                                        .clicked()
                                    {
                                        *action = GearModalAction::SaveItem {
                                            item: state.build_equipment_item(slot),
                                            remove_vorax_slot: Some(other),
                                        };
                                    }
                                });
                            });
                        ui.add_space(6.0);
                    }
                }

                // Inline Searchable Affix Picker Overlay (when user clicks "+ 添加..." or "更換")
                if let Some(target) = state.affix_picker {
                    show_inline_affix_picker(ui, slot, state, target, panel_h);
                    return;
                }

                egui::ScrollArea::vertical()
                    .id_salt("gear_left_editor_scroll")
                    .max_height(panel_h)
                    .show(ui, |ui| {
                        // 1. Corroded Base Affix Section (available for Legendary, Crafted, and Vorax!)
                        show_corroded_base_section(ui, slot, state);
                        ui.add_space(6.0);

                        // 1.2 Belt Blending Section (腰帶調香 — available for Belt slot!)
                        if slot == GearSlot::Belt {
                            show_belt_blending_section(ui, state);
                            ui.add_space(6.0);
                        }

                        match state.kind {
                            GearKind::Legendary => {
                                show_legendary_affix_editor(ui, slot, state);
                            }
                            GearKind::Crafted => {
                                show_crafted_affix_editor(ui, state, false);
                            }
                            GearKind::Vorax => {
                                show_crafted_affix_editor(ui, state, true);
                                ui.add_space(6.0);
                                show_vorax_organ_section(ui, state);
                            }
                        }
                    });
            },
        );

        // ==================== RIGHT COLUMN: 91TOB LIVE ITEM CARD ====================
        // MUST use allocate_ui_with_layout(top_down) so Frame never inherits horizontal layout!
        ui.allocate_ui_with_layout(
            egui::vec2(right_w, panel_h),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_min_width(right_w);
                ui.set_max_width(right_w);
                ui.set_max_height(panel_h);
                egui::Frame::none()
                    .fill(BG_PANEL_DARK)
                    .stroke(egui::Stroke::new(
                        1.6_f32,
                        if state.corroded {
                            CORRODED_RED
                        } else {
                            match state.kind {
                                GearKind::Vorax => VORAX_CRIMSON,
                                GearKind::Legendary => RARITY_LEGENDARY,
                                GearKind::Crafted => RARITY_PRECIOUS,
                            }
                        },
                    ))
                    .rounding(egui::Rounding::same(8.0))
                    .inner_margin(egui::Margin::same(10.0))
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            let inner_card_w = (right_w - 22.0).max(200.0);
                            ui.set_min_width(inner_card_w);
                            ui.set_max_width(inner_card_w);
                            show_right_live_preview_card(
                                ui,
                                ctx,
                                slot,
                                state,
                                build_ctx,
                                icon_cache,
                                is_currently_equipped,
                                vorax_blocked,
                                (panel_h - 22.0).max(180.0),
                                action,
                            );
                        });
                    });
            },
        );
    });
}

const MAX_CORRODED_BASE_AFFIXES: usize = 4;

fn show_corroded_base_section(ui: &mut egui::Ui, slot: GearSlot, state: &mut GearEditorState) {
    let corr_pool = corroded_base_affixes_for_base_type(&state.base_type);
    let corr_indices: Vec<usize> = state
        .entries
        .iter()
        .enumerate()
        .filter(|(_, e)| e.section == GearAffixSection::CorrodedBase)
        .map(|(i, _)| i)
        .collect();
    let is_first_aember_glove = slot == GearSlot::Gloves && state.kind == GearKind::Legendary;
    let is_non_glove_legendary = state.kind == GearKind::Legendary && slot != GearSlot::Gloves;
    let has_corroded_leg_affix = state
        .entries
        .iter()
        .any(|e| e.section == GearAffixSection::Legendary && e.is_corroded);
    let blocked_by_leg_corrode = is_non_glove_legendary && has_corroded_leg_affix;
    let max_corr_base = if is_non_glove_legendary {
        crate::models::MAX_LEGENDARY_NON_GLOVE_CORRODED_BASE
    } else {
        MAX_CORRODED_BASE_AFFIXES
    };

    egui::Frame::none()
        .fill(egui::Color32::from_rgb(28, 16, 22))
        .stroke(egui::Stroke::new(1.0_f32, CORRODED_RED.gamma_multiply(0.65)))
        .rounding(egui::Rounding::same(6.0))
        .inner_margin(egui::Margin::same(8.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let title = if is_first_aember_glove {
                    format!(
                        "🔥 侵蝕／災燼基礎詞綴（{}/{} · 災燼手套特例）",
                        corr_indices.len(),
                        max_corr_base
                    )
                } else {
                    format!(
                        "🔥 侵蝕基礎詞綴（{}/{}）",
                        corr_indices.len(),
                        max_corr_base
                    )
                };
                ui.colored_label(CORRODED_RED, egui::RichText::new(title).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if !blocked_by_leg_corrode && corr_indices.len() < max_corr_base {
                        let btn_lbl = if is_first_aember_glove {
                            "+ 添加災燼基礎詞"
                        } else if corr_pool.is_empty() {
                            "+ 選擇通用侵蝕基底"
                        } else {
                            "+ 添加侵蝕基礎詞"
                        };
                        if ui.small_button(btn_lbl).clicked() {
                            state.affix_search.clear();
                            state.affix_picker = Some(AffixPickerTarget::CorrodedBase);
                        }
                    }
                });
            });
            if is_first_aember_glove {
                ui.colored_label(
                    EMBER_GOLD,
                    egui::RichText::new("災燼手套特例：原初災燼經褻瀆侵蝕可保留最多 4 條災燼基礎詞，並可同時擁有最多 2 條傳奇侵蝕強化詞。")
                        .size(scaled_size(ui, 10.5)),
                );
            } else if blocked_by_leg_corrode {
                ui.colored_label(
                    EMBER_ORANGE,
                    egui::RichText::new("⚠ 非手套傳奇裝備不可同時擁有「侵蝕基礎詞」與「傳奇侵蝕強化詞」（請先還原傳奇侵蝕詞）。")
                        .size(scaled_size(ui, 10.5)),
                );
            }
            if corr_indices.is_empty() && !blocked_by_leg_corrode {
                if is_non_glove_legendary {
                    ui.weak("非手套傳奇裝備最多 1 條侵蝕基礎詞，且與下方「傳奇侵蝕強化詞」互斥。");
                } else {
                    ui.weak(format!("支援添加「侵蝕基礎詞」（最多 {} 條；編年史依裝備底材提供專屬詞池）。", max_corr_base));
                }
            } else {
                let mut to_remove: Option<usize> = None;
                for idx in corr_indices {
                    if show_affix_entry_row(ui, &mut state.entries[idx], idx, false, true) {
                        to_remove = Some(idx);
                    }
                }
                if let Some(rm) = to_remove {
                    state.entries.remove(rm);
                }
            }
        });
}

fn show_belt_blending_section(ui: &mut egui::Ui, state: &mut GearEditorState) {
    let blend_indices: Vec<usize> = state
        .entries
        .iter()
        .enumerate()
        .filter(|(_, e)| e.section == GearAffixSection::BeltBlending)
        .map(|(i, _)| i)
        .collect();

    egui::Frame::none()
        .fill(egui::Color32::from_rgb(24, 20, 34))
        .stroke(egui::Stroke::new(1.0_f32, BLENDING_LILAC.gamma_multiply(0.6)))
        .rounding(egui::Rounding::same(6.0))
        .inner_margin(egui::Margin::same(8.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.colored_label(
                    BLENDING_LILAC,
                    egui::RichText::new(format!("🌸 腰帶調香詞綴（{}/1）", blend_indices.len())).strong(),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if blend_indices.is_empty() && ui.small_button("+ 選擇調香詞綴").clicked() {
                        state.affix_search.clear();
                        state.affix_lib_filter = "全部".to_string();
                        state.affix_picker = Some(AffixPickerTarget::BeltBlending);
                    }
                });
            });
            if blend_indices.is_empty() {
                ui.weak("腰帶專屬「調香秘儀」詞條（收錄編年史 97 條中型天賦／核心天賦／異香天賦）。");
            } else {
                let mut rm = None;
                for idx in blend_indices {
                    if show_affix_entry_row(ui, &mut state.entries[idx], idx, false, true) {
                        rm = Some(idx);
                    }
                }
                if let Some(i) = rm {
                    state.entries.remove(i);
                }
            }
        });
}

fn show_legendary_affix_editor(ui: &mut egui::Ui, slot: GearSlot, state: &mut GearEditorState) {
    let leg_indices: Vec<usize> = state
        .entries
        .iter()
        .enumerate()
        .filter(|(_, e)| e.section == GearAffixSection::Legendary)
        .map(|(i, _)| i)
        .collect();
    let has_corroded_base = state
        .entries
        .iter()
        .any(|e| e.section == GearAffixSection::CorrodedBase);
    let allows_dual_corrode = slot == GearSlot::Gloves;
    let blocked_by_base = !allows_dual_corrode && has_corroded_base;
    let max_corrode = crate::models::MAX_LEGENDARY_CORRODED_AFFIXES;

    egui::Frame::none()
        .fill(BG_INNER_CARD)
        .stroke(egui::Stroke::new(1.0_f32, RARITY_LEGENDARY.gamma_multiply(0.6)))
        .rounding(egui::Rounding::same(6.0))
        .inner_margin(egui::Margin::same(8.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let corroded_cnt = leg_indices
                .iter()
                .filter(|&&i| state.entries[i].is_corroded)
                .count();
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(
                    RARITY_LEGENDARY,
                    egui::RichText::new(format!("📦 傳奇詞條微調與侵蝕升階（{} 條）", leg_indices.len()))
                        .strong(),
                );
                ui.colored_label(
                    if corroded_cnt >= max_corrode {
                        CORRODED_RED
                    } else {
                        TEXT_MUTED
                    },
                    egui::RichText::new(format!("· 侵蝕強化 {}/{}", corroded_cnt, max_corrode))
                        .size(scaled_size(ui, 11.0)),
                );
            });
            ui.horizontal_wrapped(|ui| {
                if ui.small_button("✨ 全部滿 Roll").clicked() {
                    for &idx in &leg_indices {
                        state.entries[idx].sync_values_to_active_template();
                    }
                }
                if ui.small_button("↺ 還原未侵蝕").clicked() {
                    for &idx in &leg_indices {
                        state.entries[idx].is_corroded = false;
                        state.entries[idx].sync_values_to_active_template();
                    }
                }
            });
            if blocked_by_base {
                ui.colored_label(
                    EMBER_ORANGE,
                    egui::RichText::new("⚠ 已添加侵蝕基礎詞，非手套傳奇裝備不可同時開啟傳奇侵蝕強化（僅災燼手套特例）。")
                        .size(scaled_size(ui, 10.5)),
                );
            } else {
                ui.weak("可逐條拖曳滑桿微調數值，或挑選最多 2 條開啟「侵蝕強化」切換為編年史紅字版本。");
            }
            ui.add_space(4.0);

            let mut flipped_corroded = false;
            let mut open_random_picker: Option<usize> = None;
            let item_name = state.name.clone();
            for idx in leg_indices {
                let cur_corroded_cnt = state
                    .entries
                    .iter()
                    .filter(|e| e.section == GearAffixSection::Legendary && e.is_corroded)
                    .count();
                let corrode_lock_reason: Option<&str> = if state.entries[idx].is_corroded {
                    None
                } else if blocked_by_base {
                    Some("非手套傳奇裝備不可同時擁有「侵蝕基礎詞」與「侵蝕強化詞」")
                } else if cur_corroded_cnt >= max_corrode {
                    Some("傳奇裝備最多只能侵蝕強化 2 條詞綴")
                } else {
                    None
                };
                let before = state.entries[idx].is_corroded;
                let placeholder_key = state.entries[idx].lib.clone();
                let maybe_pool = if placeholder_key.starts_with('<') && placeholder_key.ends_with('>') {
                    legendary_random_pool(&item_name, &placeholder_key)
                } else {
                    let cur_norm = state.entries[idx].normal_template.trim();
                    let matched = TLIDB_LEGENDARY_RANDOM_POOLS.iter().find(|p| {
                        p.item_name == item_name
                            && p.options.iter().any(|o| o.normal == cur_norm || o.corroded == cur_norm)
                    });
                    if let Some(p) = matched {
                        state.entries[idx].lib = p.placeholder.to_string();
                    }
                    matched
                };
                if let Some(pool) = maybe_pool {
                    if show_legendary_random_entry_row(
                        ui,
                        &mut state.entries[idx],
                        idx,
                        pool,
                        corrode_lock_reason,
                    ) {
                        open_random_picker = Some(idx);
                    }
                } else {
                    let _ = show_affix_entry_row_with_lock(
                        ui,
                        &mut state.entries[idx],
                        idx,
                        true,
                        false,
                        corrode_lock_reason,
                    );
                }
                if state.entries[idx].is_corroded && !before {
                    flipped_corroded = true;
                }
            }
            if flipped_corroded {
                state.corroded = true;
            }
            if let Some(ei) = open_random_picker {
                state.affix_search.clear();
                state.affix_picker = Some(AffixPickerTarget::LegendaryRandom { entry_idx: ei });
            }
        });
}

/// 顯示傳奇裝備之 `<隨機...>` 可選詞條列：
/// - 選項 <= 10 條時直接提供內嵌下拉選單（如獨行者之靴 4 精密光環、悼神六神悼言 6 選 1）
/// - 選項 > 10 條時提供搜尋選擇器按鈕（如悼神次級神明 24 條、幻造奇美拉 65 條）
fn show_legendary_random_entry_row(
    ui: &mut egui::Ui,
    entry: &mut GearAffixEntry,
    idx: usize,
    pool: &'static LegendaryRandomPool,
    corrode_lock_reason: Option<&str>,
) -> bool {
    let mut open_picker = false;
    let is_red = entry.is_corroded;
    let is_unpicked = entry.normal_template.starts_with('<') && entry.normal_template.ends_with('>');

    egui::Frame::none()
        .fill(egui::Color32::from_rgb(24, 22, 36))
        .stroke(egui::Stroke::new(
            1.1_f32,
            if is_red {
                CORRODED_RED
            } else if is_unpicked {
                EMBER_GOLD.gamma_multiply(0.8)
            } else {
                ARCANE_CYAN.gamma_multiply(0.65)
            },
        ))
        .rounding(egui::Rounding::same(5.0))
        .inner_margin(egui::Margin::same(6.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(
                    EMBER_GOLD,
                    egui::RichText::new(format!("🎲 {}", pool.placeholder))
                        .strong()
                        .size(scaled_size(ui, 10.5)),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if pool.options.len() > 10 {
                        let btn_lbl = if is_unpicked {
                            format!("🎯 選擇詞條（{} 選 1）", pool.options.len())
                        } else {
                            format!("🔄 更換（{} 選 1）", pool.options.len())
                        };
                        if ui.small_button(btn_lbl).clicked() {
                            open_picker = true;
                        }
                    }
                    if !is_unpicked && entry.can_corrode_upgrade() {
                        let enabled = entry.is_corroded || corrode_lock_reason.is_none();
                        let btn = egui::Button::new(
                            egui::RichText::new(if entry.is_corroded {
                                "🔥 已侵蝕強化"
                            } else {
                                "未侵蝕"
                            })
                            .size(scaled_size(ui, 10.5))
                            .color(if entry.is_corroded {
                                egui::Color32::WHITE
                            } else {
                                TEXT_MUTED
                            }),
                        )
                        .fill(if entry.is_corroded {
                            egui::Color32::from_rgb(165, 32, 52)
                        } else {
                            BG_PANEL_DARK
                        });
                        let resp = ui.add_enabled(enabled, btn);
                        if let Some(reason) = corrode_lock_reason {
                            resp.clone().on_disabled_hover_text(reason);
                        }
                        if resp.clicked() {
                            entry.is_corroded = !entry.is_corroded;
                            entry.sync_values_to_active_template();
                        }
                    }
                });
            });

            if pool.options.len() <= 10 {
                let selected_label = if is_unpicked {
                    format!("請選擇（共 {} 種）...", pool.options.len())
                } else {
                    entry.rendered_text()
                };
                egui::ComboBox::from_id_salt(("leg_rand_combo", idx))
                    .width((ui.available_width() - 8.0).max(200.0))
                    .selected_text(selected_label)
                    .show_ui(ui, |ui| {
                        for opt in pool.options {
                            let is_sel = entry.normal_template == opt.normal;
                            let display = if entry.is_corroded && !opt.corroded.is_empty() {
                                opt.corroded
                            } else {
                                opt.normal
                            };
                            if ui.selectable_label(is_sel, display).clicked() {
                                entry.normal_template = opt.normal.to_string();
                                entry.corroded_template = opt.corroded.to_string();
                                entry.sync_values_to_active_template();
                            }
                        }
                    });
            } else if !is_unpicked {
                ui.colored_label(
                    if is_red { CORRODED_RED } else { TEXT_LIGHT },
                    entry.rendered_text(),
                );
            } else {
                ui.weak("尚未選擇此隨機詞條，請點擊右上角「選擇詞條」從編年史詞池中挑選。");
            }

            if !is_unpicked {
                show_entry_value_sliders(ui, entry);
            }
        });
    ui.add_space(3.0);
    open_picker
}

fn show_crafted_affix_editor(ui: &mut egui::Ui, state: &mut GearEditorState, is_vorax: bool) {
    let pool = craft_pool_for_base_type(&state.base_type);

    // 1. 基礎詞綴 (0/2)
    let base_indices: Vec<usize> = state
        .entries
        .iter()
        .enumerate()
        .filter(|(_, e)| e.section == GearAffixSection::Base)
        .map(|(i, _)| i)
        .collect();
    egui::Frame::none()
        .fill(BG_INNER_CARD)
        .stroke(egui::Stroke::new(1.0_f32, ARCANE_CYAN.gamma_multiply(0.45)))
        .rounding(egui::Rounding::same(6.0))
        .inner_margin(egui::Margin::same(8.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.colored_label(
                    ARCANE_CYAN,
                    egui::RichText::new(format!("基礎詞綴（{}/2）", base_indices.len())).strong(),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if base_indices.len() < 2 && ui.small_button("+ 添加基礎詞綴").clicked() {
                        state.affix_search.clear();
                        state.affix_picker = Some(AffixPickerTarget::Base);
                    }
                });
            });
            let mut rm = None;
            for idx in base_indices {
                if show_affix_entry_row(ui, &mut state.entries[idx], idx, false, true) {
                    rm = Some(idx);
                }
            }
            if let Some(i) = rm {
                state.entries.remove(i);
            }
        });

    ui.add_space(6.0);

    // 1.5 高塔序列 (0/1) — 僅限支援序列的武器與盾牌底材（與 91TOB / 遊戲內一致）
    if !is_vorax && !tower_sequences_for_base_type(&state.base_type).is_empty() {
        let seq_indices: Vec<usize> = state
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| e.section == GearAffixSection::TowerSequence)
            .map(|(i, _)| i)
            .collect();
        egui::Frame::none()
            .fill(egui::Color32::from_rgb(20, 28, 34))
            .stroke(egui::Stroke::new(1.0_f32, GREEN_UP.gamma_multiply(0.55)))
            .rounding(egui::Rounding::same(6.0))
            .inner_margin(egui::Margin::same(8.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.colored_label(
                        GREEN_UP,
                        egui::RichText::new(format!("🗼 高塔序列（{}/1）", seq_indices.len())).strong(),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if seq_indices.is_empty() && ui.small_button("+ 添加高塔序列").clicked() {
                            state.affix_search.clear();
                            state.affix_lib_filter = "全部".to_string();
                            state.affix_picker = Some(AffixPickerTarget::TowerSequence);
                        }
                    });
                });
                if seq_indices.is_empty() {
                    ui.weak("可選擇該底材專屬之「中階序列」或「高階序列」（編年史全量收錄）。");
                } else {
                    let mut rm = None;
                    for idx in seq_indices {
                        if show_affix_entry_row(ui, &mut state.entries[idx], idx, false, true) {
                            rm = Some(idx);
                        }
                    }
                    if let Some(i) = rm {
                        state.entries.remove(i);
                    }
                }
            });
        ui.add_space(6.0);
    }

    // 2. 前綴 (0/3)
    show_prefix_or_suffix_section(
        ui,
        state,
        pool.map(|p| p.prefixes).unwrap_or(&[]),
        GearAffixSection::Prefix,
        if is_vorax { "縫合前綴" } else { "前綴" },
    );

    ui.add_space(6.0);

    // 3. 後綴 (0/3)
    show_prefix_or_suffix_section(
        ui,
        state,
        pool.map(|p| p.suffixes).unwrap_or(&[]),
        GearAffixSection::Suffix,
        if is_vorax { "縫合後綴" } else { "後綴" },
    );
}

fn show_prefix_or_suffix_section(
    ui: &mut egui::Ui,
    state: &mut GearEditorState,
    families: &[CraftAffixFamily],
    section: GearAffixSection,
    title: &str,
) {
    let indices: Vec<usize> = state
        .entries
        .iter()
        .enumerate()
        .filter(|(_, e)| e.section == section)
        .map(|(i, _)| i)
        .collect();

    egui::Frame::none()
        .fill(BG_INNER_CARD)
        .stroke(egui::Stroke::new(1.0_f32, STEEL_BORDER))
        .rounding(egui::Rounding::same(6.0))
        .inner_margin(egui::Margin::same(8.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.colored_label(
                    EMBER_GOLD,
                    egui::RichText::new(format!("{}（{}/3）", title, indices.len())).strong(),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if indices.len() < 3 && ui.small_button(format!("+ 添加{}", title)).clicked() {
                        state.affix_search.clear();
                        state.affix_lib_filter = "全部".to_string();
                        state.affix_picker = Some(if section == GearAffixSection::Prefix {
                            AffixPickerTarget::Prefix { edit_idx: None }
                        } else {
                            AffixPickerTarget::Suffix { edit_idx: None }
                        });
                    }
                });
            });

            let mut to_remove: Option<usize> = None;
            let mut to_replace: Option<usize> = None;
            let mut any_corroded_on = false;

            for idx in indices {
                let entry = &mut state.entries[idx];
                egui::Frame::none()
                    .fill(egui::Color32::from_rgb(20, 26, 38))
                    .stroke(egui::Stroke::new(
                        1.0_f32,
                        if entry.is_corroded {
                            CORRODED_RED
                        } else {
                            BRONZE_DARK
                        },
                    ))
                    .rounding(egui::Rounding::same(5.0))
                    .inner_margin(egui::Margin::same(6.0))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal_wrapped(|ui| {
                            // Library tag
                            if !entry.lib.is_empty() {
                                let lcol = if entry.lib.contains("至臻") {
                                    RARITY_LEGENDARY
                                } else if entry.lib.contains("進階") {
                                    RARITY_PRECIOUS
                                } else {
                                    ARCANE_BLUE
                                };
                                ui.colored_label(lcol, egui::RichText::new(format!("[{}]", entry.lib)).size(scaled_size(ui, 10.5)));
                            }

                            // Tier ComboBox (T0+ / T0 / T1 / T2 / T3) if linked to a TLIDB family
                            if let Some(fam) = entry.family_idx.and_then(|fi| families.get(fi)) {
                                let prev_tier = entry.tier.clone();
                                egui::ComboBox::from_id_salt(("affix_tier", idx))
                                    .width(56.0)
                                    .selected_text(&entry.tier)
                                    .show_ui(ui, |ui| {
                                        if fam.has_t0_plus() {
                                            ui.selectable_value(&mut entry.tier, "T0+".to_string(), "T0+ (侵蝕)");
                                        }
                                        if !fam.t0.is_empty() {
                                            ui.selectable_value(&mut entry.tier, "T0".to_string(), "T0");
                                        }
                                        if !fam.t1.is_empty() {
                                            ui.selectable_value(&mut entry.tier, "T1".to_string(), "T1");
                                        }
                                        if !fam.t2.is_empty() {
                                            ui.selectable_value(&mut entry.tier, "T2".to_string(), "T2");
                                        }
                                        if !fam.t3.is_empty() {
                                            ui.selectable_value(&mut entry.tier, "T3".to_string(), "T3");
                                        }
                                    });
                                if entry.tier != prev_tier {
                                    entry.is_corroded = entry.tier == "T0+";
                                    if entry.is_corroded {
                                        entry.corroded_template = fam.t0_plus.to_string();
                                        any_corroded_on = true;
                                    } else {
                                        entry.normal_template = fam.text_for_tier(&entry.tier).to_string();
                                    }
                                    entry.sync_values_to_active_template();
                                }

                                // Quick 侵蝕升階 T0+ Toggle (matching 91TOB's 未侵蝕 switch!)
                                if fam.has_t0_plus() {
                                    let normal_fallback = if !fam.t0.is_empty() {
                                        Some("T0")
                                    } else if !fam.t1.is_empty() {
                                        Some("T1")
                                    } else if !fam.t2.is_empty() {
                                        Some("T2")
                                    } else if !fam.t3.is_empty() {
                                        Some("T3")
                                    } else {
                                        None
                                    };
                                    if let Some(fallback_tier) = normal_fallback {
                                        let btn = egui::Button::new(
                                            egui::RichText::new(if entry.is_corroded {
                                                "🔥 已侵蝕 T0+"
                                            } else {
                                                "未侵蝕"
                                            })
                                            .size(scaled_size(ui, 10.5))
                                            .color(if entry.is_corroded {
                                                egui::Color32::WHITE
                                            } else {
                                                TEXT_MUTED
                                            }),
                                        )
                                        .fill(if entry.is_corroded {
                                            egui::Color32::from_rgb(165, 32, 52)
                                        } else {
                                            BG_PANEL_DARK
                                        });
                                        if ui.add(btn).clicked() {
                                            entry.is_corroded = !entry.is_corroded;
                                            if entry.is_corroded {
                                                entry.tier = "T0+".to_string();
                                                entry.corroded_template = fam.t0_plus.to_string();
                                                any_corroded_on = true;
                                            } else {
                                                entry.tier = fallback_tier.to_string();
                                                entry.normal_template = fam.text_for_tier(&entry.tier).to_string();
                                            }
                                            entry.sync_values_to_active_template();
                                        }
                                    } else {
                                        // 僅限侵蝕 T0+ 的詞綴（如 +13 輔助技能等級），強制維持 T0+ 避免文案空白
                                        if !entry.is_corroded || entry.corroded_template.is_empty() {
                                            entry.is_corroded = true;
                                            entry.tier = "T0+".to_string();
                                            entry.corroded_template = fam.t0_plus.to_string();
                                            entry.sync_values_to_active_template();
                                            any_corroded_on = true;
                                        }
                                        ui.colored_label(
                                            egui::Color32::from_rgb(248, 113, 113),
                                            egui::RichText::new("🔥 僅限侵蝕 T0+").size(scaled_size(ui, 10.5)),
                                        );
                                    }
                                }
                            }

                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button("✖").clicked() {
                                    to_remove = Some(idx);
                                }
                                if ui.small_button("更換").clicked() {
                                    to_replace = Some(idx);
                                }
                            });
                        });

                        let text_col = if entry.is_corroded { CORRODED_RED } else { TEXT_LIGHT };
                        ui.colored_label(text_col, entry.rendered_text());
                        show_entry_value_sliders(ui, entry);
                    });
                ui.add_space(3.0);
            }

            if any_corroded_on {
                state.corroded = true;
            }
            if let Some(rm) = to_remove {
                state.entries.remove(rm);
            } else if let Some(rep) = to_replace {
                state.affix_search.clear();
                state.affix_lib_filter = "全部".to_string();
                state.affix_picker = Some(if section == GearAffixSection::Prefix {
                    AffixPickerTarget::Prefix { edit_idx: Some(rep) }
                } else {
                    AffixPickerTarget::Suffix { edit_idx: Some(rep) }
                });
            }
        });
}

fn show_vorax_organ_section(ui: &mut egui::Ui, state: &mut GearEditorState) {
    let indices: Vec<usize> = state
        .entries
        .iter()
        .enumerate()
        .filter(|(_, e)| e.section == GearAffixSection::VoraxOrgan)
        .map(|(i, _)| i)
        .collect();

    egui::Frame::none()
        .fill(egui::Color32::from_rgb(34, 16, 22))
        .stroke(egui::Stroke::new(1.1_f32, VORAX_CRIMSON))
        .rounding(egui::Rounding::same(6.0))
        .inner_margin(egui::Margin::same(8.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.colored_label(
                    VORAX_CRIMSON,
                    egui::RichText::new(format!("◆ 縫合傳奇核心器官詞綴（{}/2）", indices.len())).strong(),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if indices.len() < 2 && ui.small_button("+ 縫合傳奇詞綴").clicked() {
                        state.affix_search.clear();
                        state.affix_picker = Some(AffixPickerTarget::VoraxOrgan { edit_idx: None });
                    }
                });
            });
            ui.weak("可從對應部位的傳奇裝備池中搜尋並縫合傳奇核心詞綴（支援數值微調與侵蝕強化）。");

            let mut rm = None;
            let mut flipped = false;
            for idx in indices {
                let before = state.entries[idx].is_corroded;
                if show_affix_entry_row(ui, &mut state.entries[idx], idx, true, true) {
                    rm = Some(idx);
                }
                if state.entries[idx].is_corroded && !before {
                    flipped = true;
                }
            }
            if flipped {
                state.corroded = true;
            }
            if let Some(i) = rm {
                state.entries.remove(i);
            }
        });
}

/// 顯示單條詞綴列（含可選的「侵蝕強化」切換按鈕、數值滑桿、刪除按鈕）
fn show_affix_entry_row(
    ui: &mut egui::Ui,
    entry: &mut GearAffixEntry,
    idx: usize,
    allow_corrode_toggle: bool,
    allow_remove: bool,
) -> bool {
    show_affix_entry_row_with_lock(ui, entry, idx, allow_corrode_toggle, allow_remove, None)
}

fn show_affix_entry_row_with_lock(
    ui: &mut egui::Ui,
    entry: &mut GearAffixEntry,
    _idx: usize,
    allow_corrode_toggle: bool,
    allow_remove: bool,
    corrode_lock_reason: Option<&str>,
) -> bool {
    let mut removed = false;
    let is_red = entry.is_corroded || entry.section == GearAffixSection::CorrodedBase;
    egui::Frame::none()
        .fill(egui::Color32::from_rgb(20, 25, 36))
        .stroke(egui::Stroke::new(
            1.0_f32,
            if is_red { CORRODED_RED } else { STEEL_DARK },
        ))
        .rounding(egui::Rounding::same(5.0))
        .inner_margin(egui::Margin::same(6.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                if is_red {
                    ui.colored_label(CORRODED_RED, egui::RichText::new("[已侵蝕]").strong().size(scaled_size(ui, 10.5)));
                }
                ui.colored_label(
                    if is_red { CORRODED_RED } else { TEXT_LIGHT },
                    entry.rendered_text(),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if allow_remove && ui.small_button("✖").clicked() {
                        removed = true;
                    }
                    if allow_corrode_toggle && entry.can_corrode_upgrade() {
                        let enabled = entry.is_corroded || corrode_lock_reason.is_none();
                        let btn = egui::Button::new(
                            egui::RichText::new(if entry.is_corroded {
                                "🔥 已侵蝕強化"
                            } else {
                                "未侵蝕"
                            })
                            .size(scaled_size(ui, 10.5))
                            .color(if entry.is_corroded {
                                egui::Color32::WHITE
                            } else {
                                TEXT_MUTED
                            }),
                        )
                        .fill(if entry.is_corroded {
                            egui::Color32::from_rgb(165, 32, 52)
                        } else {
                            BG_PANEL_DARK
                        });
                        let resp = ui.add_enabled(enabled, btn);
                        if let Some(reason) = corrode_lock_reason {
                            resp.clone().on_disabled_hover_text(reason);
                        }
                        if resp.clicked() {
                            entry.is_corroded = !entry.is_corroded;
                            entry.sync_values_to_active_template();
                        }
                    }
                });
            });
            show_entry_value_sliders(ui, entry);
        });
    ui.add_space(3.0);
    removed
}

fn show_entry_value_sliders(ui: &mut egui::Ui, entry: &mut GearAffixEntry) {
    let ranges = parse_template_ranges(entry.active_template());
    if ranges.is_empty() {
        return;
    }
    if entry.values.len() != ranges.len() {
        entry.values = ranges.iter().map(|(_, hi)| *hi).collect();
    }
    ui.horizontal_wrapped(|ui| {
        for (ri, &(lo, hi)) in ranges.iter().enumerate() {
            if (hi - lo).abs() < 1e-6 {
                continue;
            }
            let is_int = (lo.fract().abs() < 1e-6) && (hi.fract().abs() < 1e-6);
            ui.label(
                egui::RichText::new(if ranges.len() > 1 {
                    format!("數值{}:", ri + 1)
                } else {
                    "數值:".to_string()
                })
                .size(scaled_size(ui, 10.5))
                .color(TEXT_MUTED),
            );
            let slider = egui::Slider::new(&mut entry.values[ri], lo..=hi)
                .step_by(if is_int { 1.0 } else { 0.1 })
                .max_decimals(if is_int { 0 } else { 1 });
            ui.add(slider);
        }
    });
}

fn show_inline_affix_picker(
    ui: &mut egui::Ui,
    slot: GearSlot,
    state: &mut GearEditorState,
    target: AffixPickerTarget,
    body_h: f32,
) {
    let title = match target {
        AffixPickerTarget::Base => "選擇基礎詞綴（編年史底材專屬池）",
        AffixPickerTarget::CorrodedBase => "選擇侵蝕基礎詞綴（編年史侵蝕基底池）",
        AffixPickerTarget::TowerSequence => "選擇高塔序列（中階序列 / 高階序列 · 編年史底材專屬池）",
        AffixPickerTarget::BeltBlending => "選擇腰帶調香詞綴（中型天賦 / 核心天賦 / 異香天賦 · 編年史全量 97 條）",
        AffixPickerTarget::LegendaryRandom { .. } => "選擇傳奇隨機詞條（編年史該裝備專屬詞池 · 含未侵蝕與已侵蝕版本）",
        AffixPickerTarget::Prefix { .. } => "選擇前綴詞綴（初階 / 進階 / 至臻 · 支援關鍵字即時搜尋）",
        AffixPickerTarget::Suffix { .. } => "選擇後綴詞綴（初階 / 進階 / 至臻 · 支援關鍵字即時搜尋）",
        AffixPickerTarget::VoraxOrgan { .. } => "選擇渴血縫合傳奇核心詞綴（對應部位傳奇池）",
    };

    egui::Frame::none()
        .fill(BG_INNER_CARD)
        .stroke(egui::Stroke::new(1.4_f32, ARCANE_CYAN))
        .rounding(egui::Rounding::same(6.0))
        .inner_margin(egui::Margin::same(8.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.colored_label(ARCANE_CYAN, egui::RichText::new(title).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("⬅ 取消返回").clicked() {
                        state.affix_picker = None;
                    }
                });
            });
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.label("🔍");
                ui.add(
                    egui::TextEdit::singleline(&mut state.affix_search)
                        .hint_text("輸入屬性關鍵字，例如：物理、火焰、暴擊、攻速、抗性、技能等級...")
                        .desired_width(260.0),
                );
                if !state.affix_search.is_empty() && ui.small_button("清除").clicked() {
                    state.affix_search.clear();
                }
                if matches!(
                    target,
                    AffixPickerTarget::Prefix { .. } | AffixPickerTarget::Suffix { .. }
                ) {
                    ui.separator();
                    for lf in ["全部", "初階詞綴", "進階詞綴", "至臻詞綴"] {
                        ui.selectable_value(&mut state.affix_lib_filter, lf.to_string(), lf);
                    }
                } else if target == AffixPickerTarget::TowerSequence {
                    ui.separator();
                    for lf in ["全部", "中階序列", "高階序列"] {
                        ui.selectable_value(&mut state.affix_lib_filter, lf.to_string(), lf);
                    }
                } else if target == AffixPickerTarget::BeltBlending {
                    ui.separator();
                    for lf in ["全部", "中型天賦", "核心天賦", "異香天賦"] {
                        ui.selectable_value(&mut state.affix_lib_filter, lf.to_string(), lf);
                    }
                }
            });
            ui.separator();

            let q = state.affix_search.trim().to_lowercase();
            let pool = craft_pool_for_base_type(&state.base_type);

            egui::ScrollArea::vertical()
                .id_salt("inline_affix_picker_scroll")
                .max_height((body_h - 90.0).max(240.0))
                .show(ui, |ui| match target {
                    AffixPickerTarget::Base => {
                        let list = pool.map(|p| p.base_affixes).unwrap_or(&[]);
                        let filtered: Vec<&str> = list
                            .iter()
                            .copied()
                            .filter(|s| q.is_empty() || s.to_lowercase().contains(&q))
                            .collect();
                        if filtered.is_empty() {
                            ui.weak("此底材無符合關鍵字的基礎詞綴。");
                        }
                        for txt in filtered {
                            let btn = egui::Button::new(egui::RichText::new(txt).size(scaled_size(ui, 11.5)).color(TEXT_LIGHT))
                                .fill(BG_PANEL_DARK)
                                .min_size(egui::vec2(ui.available_width() - 8.0, 26.0));
                            if ui.add(btn).clicked() {
                                state.entries.push(GearAffixEntry::from_template(
                                    GearAffixSection::Base,
                                    "基礎",
                                    "基礎詞綴",
                                    txt,
                                    "",
                                    false,
                                    None,
                                ));
                                state.affix_picker = None;
                            }
                        }
                    }
                    AffixPickerTarget::CorrodedBase => {
                        let fallback: &[&str] = &[
                            "+(15–25)% 傷害",
                            "+(8–12)% 攻擊與施法速度",
                            "+(30–50)% 暴擊值",
                            "+(20–35)% 暴擊傷害",
                            "+(6–10)% 元素抗性穿透",
                            "+(4–6)% 雙倍傷害機率",
                            "+1 所有技能等級",
                            "+(8–12)% 最大生命",
                            "+(8–12)% 最大護盾",
                        ];
                        let list = corroded_base_affixes_for_base_type(&state.base_type);
                        let active_list = if list.is_empty() { fallback } else { list };
                        let filtered: Vec<&str> = active_list
                            .iter()
                            .copied()
                            .filter(|s| q.is_empty() || s.to_lowercase().contains(&q))
                            .collect();
                        for txt in filtered {
                            let btn = egui::Button::new(
                                egui::RichText::new(format!("🔥 {}", txt))
                                    .size(scaled_size(ui, 11.5))
                                    .color(CORRODED_RED),
                            )
                            .fill(egui::Color32::from_rgb(32, 16, 22))
                            .stroke(egui::Stroke::new(0.8_f32, CORRODED_RED.gamma_multiply(0.5)))
                            .min_size(egui::vec2(ui.available_width() - 8.0, 26.0));
                            if ui.add(btn).clicked() {
                                state.entries.push(GearAffixEntry::from_template(
                                    GearAffixSection::CorrodedBase,
                                    "侵蝕基底",
                                    "侵蝕基底",
                                    txt,
                                    txt,
                                    true,
                                    None,
                                ));
                                state.corroded = true;
                                state.affix_picker = None;
                            }
                        }
                    }
                    AffixPickerTarget::TowerSequence => {
                        let list = tower_sequences_for_base_type(&state.base_type);
                        let filtered: Vec<_> = list
                            .into_iter()
                            .filter(|s| {
                                let tier_ok = state.affix_lib_filter == "全部"
                                    || s.tier == state.affix_lib_filter;
                                let q_ok = q.is_empty()
                                    || s.text.to_lowercase().contains(&q)
                                    || s.tier.to_lowercase().contains(&q)
                                    || s.chip.contains(&q);
                                tier_ok && q_ok
                            })
                            .collect();
                        ui.weak(format!("符合條件共 {} 條高塔序列：", filtered.len()));
                        ui.add_space(3.0);
                        for seq in filtered {
                            let is_high = seq.tier == "高階序列";
                            let col = if is_high { EMBER_GOLD } else { GREEN_UP };
                            let label = format!("[{} {}] {}", seq.tier, seq.chip, seq.text);
                            let btn = egui::Button::new(egui::RichText::new(label).size(scaled_size(ui, 11.3)).color(col))
                                .fill(BG_PANEL_DARK)
                                .stroke(egui::Stroke::new(0.8_f32, col.gamma_multiply(0.45)))
                                .min_size(egui::vec2(ui.available_width() - 8.0, 26.0));
                            if ui.add(btn).clicked() {
                                state.entries.push(GearAffixEntry::from_template(
                                    GearAffixSection::TowerSequence,
                                    seq.tier,
                                    format!("{} {}", seq.tier, seq.chip),
                                    seq.text,
                                    "",
                                    false,
                                    None,
                                ));
                                state.affix_picker = None;
                            }
                        }
                    }
                    AffixPickerTarget::BeltBlending => {
                        let filtered: Vec<_> = TLIDB_BELT_BLENDING
                            .iter()
                            .filter(|b| {
                                let tier_ok = state.affix_lib_filter == "全部"
                                    || b.tier == state.affix_lib_filter;
                                let q_ok = q.is_empty()
                                    || b.text.to_lowercase().contains(&q)
                                    || b.tier.to_lowercase().contains(&q)
                                    || b.recipe.to_lowercase().contains(&q);
                                tier_ok && q_ok
                            })
                            .collect();
                        ui.weak(format!("符合條件共 {} 條腰帶調香詞綴：", filtered.len()));
                        ui.add_space(3.0);
                        for b in filtered {
                            let col = match b.tier {
                                "異香天賦" => EMBER_GOLD,
                                "核心天賦" => BLENDING_LILAC,
                                _ => ARCANE_CYAN,
                            };
                            let label = format!("[{}] {}", b.tier, b.text);
                            let btn = egui::Button::new(egui::RichText::new(label).size(scaled_size(ui, 11.3)).color(col))
                                .fill(BG_PANEL_DARK)
                                .stroke(egui::Stroke::new(0.8_f32, col.gamma_multiply(0.45)))
                                .min_size(egui::vec2(ui.available_width() - 8.0, 26.0));
                            if ui
                                .add(btn)
                                .on_hover_text(format!("調香分類：{}\n配方：{}", b.tier, b.recipe))
                                .clicked()
                            {
                                state.entries.push(GearAffixEntry::from_template(
                                    GearAffixSection::BeltBlending,
                                    b.tier,
                                    format!("調香 · {}", b.recipe),
                                    b.text,
                                    "",
                                    false,
                                    None,
                                ));
                                state.affix_picker = None;
                            }
                        }
                    }
                    AffixPickerTarget::LegendaryRandom { entry_idx } => {
                        let placeholder = state
                            .entries
                            .get(entry_idx)
                            .map(|e| e.lib.clone())
                            .unwrap_or_default();
                        if let Some(pool) = legendary_random_pool(&state.name, &placeholder) {
                            let filtered: Vec<_> = pool
                                .options
                                .iter()
                                .filter(|o| {
                                    q.is_empty()
                                        || o.normal.to_lowercase().contains(&q)
                                        || o.corroded.to_lowercase().contains(&q)
                                })
                                .collect();
                            ui.weak(format!(
                                "{} — 符合條件共 {} 條（選擇後可切換侵蝕強化與滑桿微調）：",
                                pool.placeholder,
                                filtered.len()
                            ));
                            ui.add_space(3.0);
                            for opt in filtered {
                                let has_corr = !opt.corroded.is_empty() && opt.corroded != opt.normal;
                                let tip = if has_corr {
                                    format!("未侵蝕：{}\n已侵蝕：{}", opt.normal, opt.corroded)
                                } else {
                                    opt.normal.to_string()
                                };
                                let btn = egui::Button::new(
                                    egui::RichText::new(opt.normal).size(scaled_size(ui, 11.3)).color(RARITY_LEGENDARY),
                                )
                                .fill(BG_PANEL_DARK)
                                .stroke(egui::Stroke::new(0.8_f32, RARITY_LEGENDARY.gamma_multiply(0.45)))
                                .min_size(egui::vec2(ui.available_width() - 8.0, 26.0));
                                if ui.add(btn).on_hover_text(tip).clicked() {
                                    if let Some(entry) = state.entries.get_mut(entry_idx) {
                                        entry.normal_template = opt.normal.to_string();
                                        entry.corroded_template = opt.corroded.to_string();
                                        entry.sync_values_to_active_template();
                                    }
                                    state.affix_picker = None;
                                }
                            }
                        } else {
                            ui.weak("查無此傳奇隨機詞綴池。");
                        }
                    }
                    AffixPickerTarget::Prefix { edit_idx } | AffixPickerTarget::Suffix { edit_idx } => {
                        let is_prefix = matches!(target, AffixPickerTarget::Prefix { .. });
                        let fams = pool
                            .map(|p| if is_prefix { p.prefixes } else { p.suffixes })
                            .unwrap_or(&[]);
                        let filtered: Vec<(usize, &CraftAffixFamily)> = fams
                            .iter()
                            .enumerate()
                            .filter(|(_, f)| {
                                let lib_ok = state.affix_lib_filter == "全部"
                                    || f.lib.contains(&state.affix_lib_filter);
                                let q_ok = q.is_empty()
                                    || f.best_text().to_lowercase().contains(&q)
                                    || f.lib.to_lowercase().contains(&q);
                                lib_ok && q_ok
                            })
                            .collect();
                        ui.weak(format!("符合條件共 {} 組詞綴（預設套用 T0，可於編輯頁切換 T0+ 侵蝕 / T1 / T2）：", filtered.len()));
                        ui.add_space(3.0);
                        for (fi, fam) in filtered {
                            let best = fam.best_text();
                            let tag = if fam.has_t0_plus() { " · 可侵蝕T0+" } else { "" };
                            let label = format!("[{}{}] {}", fam.lib, tag, best);
                            let btn = egui::Button::new(egui::RichText::new(label).size(scaled_size(ui, 11.2)).color(TEXT_LIGHT))
                                .fill(BG_PANEL_DARK)
                                .min_size(egui::vec2(ui.available_width() - 8.0, 26.0));
                            if ui.add(btn).clicked() {
                                let (default_tier, default_corroded) = if !fam.t0.is_empty() {
                                    ("T0", false)
                                } else if !fam.t1.is_empty() {
                                    ("T1", false)
                                } else if !fam.t2.is_empty() {
                                    ("T2", false)
                                } else if !fam.t3.is_empty() {
                                    ("T3", false)
                                } else if fam.has_t0_plus() {
                                    ("T0+", true)
                                } else {
                                    ("T0", false)
                                };
                                let normal_tpl = if default_corroded {
                                    fam.t0_plus
                                } else {
                                    fam.text_for_tier(default_tier)
                                };
                                let new_entry = GearAffixEntry::from_template(
                                    if is_prefix {
                                        GearAffixSection::Prefix
                                    } else {
                                        GearAffixSection::Suffix
                                    },
                                    default_tier,
                                    fam.lib,
                                    normal_tpl,
                                    fam.t0_plus,
                                    default_corroded,
                                    Some(fi),
                                );
                                if default_corroded {
                                    state.corroded = true;
                                }
                                if let Some(ei) = edit_idx {
                                    if ei < state.entries.len() {
                                        state.entries[ei] = new_entry;
                                    }
                                } else {
                                    state.entries.push(new_entry);
                                }
                                state.affix_picker = None;
                            }
                        }
                    }
                    AffixPickerTarget::VoraxOrgan { edit_idx } => {
                        let eligible_slots = vorax_eligible_legendary_slots(slot);
                        let mut count = 0usize;
                        for leg in TLIDB_LEGENDARY_GEAR
                            .iter()
                            .filter(|g| eligible_slots.contains(&g.slot))
                        {
                            let norm_lines: Vec<&str> = leg.raw_affixes.lines().collect();
                            let corr_lines: Vec<&str> = leg.corroded_affixes.lines().collect();
                            for (li, line) in norm_lines.iter().enumerate() {
                                let line = line.trim();
                                if line.is_empty() {
                                    continue;
                                }
                                if !q.is_empty()
                                    && !line.to_lowercase().contains(&q)
                                    && !leg.name.to_lowercase().contains(&q)
                                {
                                    continue;
                                }
                                count += 1;
                                if count > 120 {
                                    break;
                                }
                                let corr = corr_lines.get(li).copied().unwrap_or("");
                                let label = format!("[{}] {}", leg.name, line);
                                let btn = egui::Button::new(
                                    egui::RichText::new(label).size(scaled_size(ui, 11.2)).color(RARITY_LEGENDARY),
                                )
                                .fill(BG_PANEL_DARK)
                                .min_size(egui::vec2(ui.available_width() - 8.0, 26.0));
                                if ui.add(btn).clicked() {
                                    let new_entry = GearAffixEntry::from_template(
                                        GearAffixSection::VoraxOrgan,
                                        "傳奇核心",
                                        leg.name,
                                        line,
                                        corr,
                                        false,
                                        None,
                                    );
                                    if let Some(ei) = edit_idx {
                                        if ei < state.entries.len() {
                                            state.entries[ei] = new_entry;
                                        }
                                    } else {
                                        state.entries.push(new_entry);
                                    }
                                    state.affix_picker = None;
                                }
                            }
                            if count > 120 {
                                break;
                            }
                        }
                        if count == 0 {
                            ui.weak("無符合關鍵字的傳奇核心詞綴，請嘗試其他搜尋字詞。");
                        } else if count > 120 {
                            ui.weak("僅顯示前 120 條結果，請輸入關鍵字進一步篩選。");
                        }
                    }
                });
        });
}

fn show_right_live_preview_card(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    slot: GearSlot,
    state: &mut GearEditorState,
    build_ctx: &BuildContext,
    icon_cache: &mut IconCache,
    is_currently_equipped: bool,
    vorax_blocked: bool,
    body_h: f32,
    action: &mut GearModalAction,
) {
    let rarity_col = match state.kind {
        GearKind::Vorax => VORAX_CRIMSON,
        GearKind::Legendary => RARITY_LEGENDARY,
        GearKind::Crafted => RARITY_PRECIOUS,
    };

    // Header: Icon + Editable Name + Level/Type + Corroded Badge
    ui.horizontal(|ui| {
        let (i_rect, _) = ui.allocate_exact_size(egui::vec2(54.0, 74.0), egui::Sense::hover());
        ui.painter().rect(
            i_rect,
            egui::Rounding::same(6.0),
            BG_INNER_CARD,
            egui::Stroke::new(1.5_f32, if state.corroded { CORRODED_RED } else { rarity_col }),
        );
        let url = if state.icon_url.is_empty() {
            default_gear_slot_icon_url(slot)
        } else {
            state.icon_url.as_str()
        };
        if let Some(tex) = icon_cache.get_or_request(ctx, url) {
            paint_image_contain(ui, tex, i_rect.shrink(3.0), 4.0);
        }
        ui.vertical(|ui| {
            let display_name = if state.name.trim().is_empty() {
                format!("未命名{}", slot.label_zh())
            } else {
                state.name.clone()
            };
            ui.colored_label(
                rarity_col,
                egui::RichText::new(display_name)
                    .strong()
                    .size(scaled_size(ui, 14.5)),
            );
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(
                    rarity_col,
                    egui::RichText::new(format!(
                        "{} · Lv.{}",
                        if state.base_type.is_empty() {
                            slot.label_zh()
                        } else {
                            state.base_type.as_str()
                        },
                        state.req_level
                    ))
                    .size(scaled_size(ui, 11.0)),
                );
                if state.corroded {
                    ui.colored_label(
                        CORRODED_RED,
                        egui::RichText::new("[已侵蝕]").strong().size(scaled_size(ui, 11.0)),
                    );
                }
            });
            if !state.base_stats.is_empty() {
                ui.weak(state.base_stats.replace('\n', " · "));
            }
        });
    });

    let preview_item = state.build_equipment_item(slot);
    let is_weapon_slot = matches!(slot, GearSlot::WeaponMain | GearSlot::WeaponOff);
    let mut has_extra_weapon_line = false;
    if is_weapon_slot {
        let panel = crate::calculator::compute_effective_weapon_panel(build_ctx, slot, &preview_item);
        let dmg_arr = panel.final_dmg;
        let w_crit = panel.final_crit_rating;
        let w_aspd = panel.final_attack_speed;
        let total_min: f64 = dmg_arr.iter().map(|(mn, _)| *mn).sum();
        let total_max: f64 = dmg_arr.iter().map(|(_, mx)| *mx).sum();
        let total_avg = (total_min + total_max) * 0.5;
        let local_avg: f64 = panel
            .local_dmg
            .iter()
            .map(|(mn, mx)| (mn + mx) * 0.5)
            .sum();
        let has_cross_mods = !panel.active_modifiers.is_empty();
        has_extra_weapon_line = has_cross_mods;
        let title = if slot == GearSlot::WeaponMain && has_cross_mods {
            "⚔ 主手武器最終面板（含跨部位加成）"
        } else if slot == GearSlot::WeaponOff && has_cross_mods {
            "⚔ 副手武器最終面板（含跨部位加成）"
        } else {
            "⚔ 武器計算後面板（含本地詞綴）"
        };
        let elem_specs: [(&str, egui::Color32); 5] = [
            ("物理", TEXT_LIGHT),
            ("閃電", egui::Color32::from_rgb(102, 217, 255)),
            ("冰冷", egui::Color32::from_rgb(122, 224, 255)),
            ("火焰", egui::Color32::from_rgb(255, 140, 66)),
            ("腐蝕", egui::Color32::from_rgb(197, 134, 255)),
        ];

        ui.add_space(4.0);
        egui::Frame::none()
            .fill(BG_INNER_CARD)
            .stroke(egui::Stroke::new(1.0_f32, STEEL_BORDER))
            .rounding(egui::Rounding::same(6.0))
            .inner_margin(egui::Margin::symmetric(8.0, 6.0))
            .show(ui, |ui| {
                ui.colored_label(
                    EMBER_GOLD,
                    egui::RichText::new(title)
                        .strong()
                        .size(scaled_size(ui, 11.0)),
                );
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let mut any_elem = false;
                    for (idx, (label, col)) in elem_specs.iter().enumerate() {
                        let (mn, mx) = dmg_arr[idx];
                        if mn > 0.05 || mx > 0.05 {
                            any_elem = true;
                            ui.colored_label(
                                *col,
                                egui::RichText::new(format!("{} {:.0} - {:.0}", label, mn, mx))
                                    .strong()
                                    .size(scaled_size(ui, 11.2)),
                            );
                        }
                    }
                    if !any_elem {
                        ui.colored_label(
                            TEXT_MUTED,
                            egui::RichText::new("無底材傷害資料").size(scaled_size(ui, 10.8)),
                        );
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if total_avg > 0.05 {
                        ui.colored_label(
                            ARCANE_CYAN,
                            egui::RichText::new(format!("均傷 {:.1}", total_avg))
                                .strong()
                                .size(scaled_size(ui, 10.8)),
                        );
                    }
                    if let Some(spd) = w_aspd {
                        if total_avg > 0.05 {
                            ui.colored_label(
                                GREEN_UP,
                                egui::RichText::new(format!("武器 DPS {:.1}", total_avg * spd))
                                    .strong()
                                    .size(scaled_size(ui, 10.8)),
                            );
                        }
                        ui.colored_label(
                            TEXT_LIGHT,
                            egui::RichText::new(format!("攻速 {:.2}/s", spd))
                                .size(scaled_size(ui, 10.8)),
                        );
                    }
                    ui.colored_label(
                        EMBER_GOLD,
                        egui::RichText::new(format!("暴擊值 {:.0} ({:.2}%)", w_crit, w_crit / 100.0))
                            .size(scaled_size(ui, 10.8)),
                    );
                });
                if has_cross_mods {
                    let mut note = format!("已套用：{}", panel.active_modifiers.join(" · "));
                    if (total_avg - local_avg).abs() > 0.1 {
                        note.push_str(&format!("（本體均傷 {:.1}）", local_avg));
                    }
                    ui.colored_label(
                        TEXT_MUTED,
                        egui::RichText::new(note).size(scaled_size(ui, 10.0)),
                    );
                }
            });
    }

    ui.separator();

    // Live Rendered Affix List
    egui::ScrollArea::vertical()
        .id_salt("gear_right_preview_scroll")
        .max_height((body_h - if is_weapon_slot { if has_extra_weapon_line { 268.0 } else { 248.0 } } else { 170.0 }).max(120.0))
        .show(ui, |ui| {
            if state.entries.is_empty() {
                ui.weak("尚未添加詞綴，請從左側選擇基礎詞、前綴、後綴或侵蝕詞綴。");
            } else {
                for entry in &state.entries {
                    let is_red = entry.is_corroded || entry.section == GearAffixSection::CorrodedBase;
                    let (badge, bcol) = if entry.section == GearAffixSection::CorrodedBase {
                        ("侵蝕基底".to_string(), CORRODED_RED)
                    } else if is_red {
                        (
                            if entry.tier.is_empty() {
                                "侵蝕".to_string()
                            } else {
                                entry.tier.clone()
                            },
                            CORRODED_RED,
                        )
                    } else if entry.section == GearAffixSection::Base {
                        ("基礎".to_string(), ARCANE_CYAN)
                    } else if entry.section == GearAffixSection::TowerSequence {
                        (
                            if entry.tier.is_empty() {
                                "高塔序列".to_string()
                            } else {
                                entry.tier.clone()
                            },
                            GREEN_UP,
                        )
                    } else if entry.section == GearAffixSection::BeltBlending {
                        (
                            if entry.tier.is_empty() {
                                "腰帶調香".to_string()
                            } else {
                                format!("調香·{}", entry.tier)
                            },
                            BLENDING_LILAC,
                        )
                    } else if entry.section == GearAffixSection::VoraxOrgan {
                        ("傳奇核心".to_string(), RARITY_LEGENDARY)
                    } else if !entry.tier.is_empty() {
                        let tc = match entry.tier.as_str() {
                            "T0" => EMBER_GOLD,
                            "T1" => RARITY_PRECIOUS,
                            "T2" => ARCANE_BLUE,
                            _ => TEXT_MUTED,
                        };
                        (entry.tier.clone(), tc)
                    } else {
                        ("傳奇".to_string(), RARITY_LEGENDARY)
                    };

                    ui.horizontal_wrapped(|ui| {
                        ui.colored_label(bcol, egui::RichText::new(format!("[{}]", badge)).strong().size(scaled_size(ui, 10.5)));
                        ui.colored_label(
                            if is_red { CORRODED_RED } else { TEXT_LIGHT },
                            egui::RichText::new(entry.rendered_text()).size(scaled_size(ui, 11.2)),
                        );
                    });
                }
            }
        });

    ui.separator();
    // Live parsed summary
    let verified_cnt = preview_item
        .affixes
        .iter()
        .filter(|a| a.verification_status == VerificationStatus::Verified)
        .count();
    ui.weak(format!(
        "即時解析：共 {} 條詞綴（{} 條已納入 DPS/防禦公式計算）",
        preview_item.affixes.len(),
        verified_cnt
    ));
    ui.add_space(6.0);

    // Sticky Footer Action Buttons
    ui.horizontal(|ui| {
        let save_w = (ui.available_width() - if is_currently_equipped { 82.0 } else { 4.0 }).max(100.0);
        let save_btn = egui::Button::new(
            egui::RichText::new("✔ 確認裝備")
                .color(egui::Color32::WHITE)
                .strong()
                .size(scaled_size(ui, 13.0)),
        )
        .fill(if vorax_blocked { STEEL_DARK } else { EMBER_ORANGE })
        .min_size(egui::vec2(save_w, 34.0));
        if ui
            .add_enabled(!vorax_blocked, save_btn)
            .on_disabled_hover_text("全身限穿戴 1 件渴血裝備，請使用左側替換按鈕")
            .clicked()
        {
            state.sync_corroded_flag();
            *action = GearModalAction::SaveItem {
                item: state.build_equipment_item(slot),
                remove_vorax_slot: None,
            };
        }
        if is_currently_equipped {
            if ui
                .add(egui::Button::new("🗑 卸下").min_size(egui::vec2(72.0, 34.0)))
                .clicked()
            {
                *action = GearModalAction::Unequip;
            }
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn show_ocr_view(
    ui: &mut egui::Ui,
    slot: GearSlot,
    state: &mut GearEditorState,
    is_currently_equipped: bool,
    ai_connected: bool,
    ai_supports_vision: bool,
    body_h: f32,
    action: &mut GearModalAction,
) {
    let ocr_ready = ai_connected && ai_supports_vision;
    let disabled_tip = if !ai_connected {
        "尚未連接 AI 模型，請先至「⚙ 設定」填入 API Key 或啟動本機 Ollama 才可使用截圖 OCR。"
    } else {
        "目前選用的 AI 模型僅支援純文字，請至「⚙ 設定」切換支援圖片的模型（如 Gemini / GPT / Claude / Ollama VL）。"
    };

    // Row 1: 返回 + 裝上/卸下（避免 OCR 按鈕過長擠壓右側裝上按鈕）
    ui.horizontal(|ui| {
        if ui.button("⬅ 返回裝備列表").clicked() {
            state.view = GearEditorView::BasePicker;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let save_btn = egui::Button::new(
                egui::RichText::new("✔ 裝上此槽位").color(egui::Color32::WHITE).strong(),
            )
            .fill(EMBER_ORANGE);
            if ui.add(save_btn).clicked() {
                *action = GearModalAction::SaveItem {
                    item: state.build_equipment_item(slot),
                    remove_vorax_slot: None,
                };
            }
            if is_currently_equipped && ui.button("🗑 卸下").clicked() {
                *action = GearModalAction::Unequip;
            }
        });
    });
    // Row 2: OCR 擷取按鈕（自動換行）
    ui.horizontal_wrapped(|ui| {
        let clip_btn = egui::Button::new(if ocr_ready {
            "📋 剪貼簿截圖 OCR (Win+Shift+S)"
        } else {
            "🔒 剪貼簿截圖 OCR (需連接 AI)"
        });
        if ui
            .add_enabled(ocr_ready, clip_btn)
            .on_disabled_hover_text(disabled_tip)
            .clicked()
        {
            *action = GearModalAction::RequestClipboardOcr;
        }
        let screen_btn = egui::Button::new(if ocr_ready {
            "🖥 主螢幕擷取 OCR"
        } else {
            "🔒 主螢幕擷取 OCR (需連接 AI)"
        });
        if ui
            .add_enabled(ocr_ready, screen_btn)
            .on_disabled_hover_text(disabled_tip)
            .clicked()
        {
            *action = GearModalAction::RequestScreenOcr;
        }
    });

    if !ocr_ready {
        ui.add_space(4.0);
        egui::Frame::none()
            .fill(egui::Color32::from_rgb(38, 26, 20))
            .stroke(egui::Stroke::new(1.0_f32, crate::ui_widgets::BRONZE_BORDER))
            .rounding(egui::Rounding::same(5.0))
            .inner_margin(egui::Margin::same(6.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(
                        EMBER_GOLD,
                        egui::RichText::new(format!("🔒 {}", disabled_tip)).small(),
                    );
                    if ui.small_button("⚙ 前往設定連接 AI").clicked() {
                        *action = GearModalAction::OpenAiSettings;
                    }
                });
            });
    }
    ui.separator();
    ui.horizontal(|ui| {
        ui.label("裝備名稱:");
        ui.colored_label(
            TEXT_LIGHT,
            egui::RichText::new(if state.name.trim().is_empty() {
                "（由所選底材／傳奇自動帶入）".to_string()
            } else {
                state.name.clone()
            })
            .strong(),
        );
        ui.checkbox(&mut state.corroded, "標記為已侵蝕");
    });
    ui.add_space(4.0);
    if ui
        .add(
            egui::TextEdit::multiline(&mut state.ocr_text)
                .desired_rows(8)
                .desired_width(f32::INFINITY),
        )
        .changed()
    {
        state.ocr_preview = parse_affix_block(&state.ocr_text, 0.95, 0.85);
    }
    ui.separator();
    egui::ScrollArea::vertical()
        .max_height((body_h - 220.0).max(120.0))
        .show(ui, |ui| {
            for affix in &mut state.ocr_preview {
                ui.horizontal(|ui| {
                    let (b, c) = match affix.verification_status {
                        VerificationStatus::Verified => ("OK", GREEN_UP),
                        VerificationStatus::Unverified => ("UNVERIFIED", RARITY_RARE),
                    };
                    ui.colored_label(c, format!("[{}]", b));
                    ui.label(format!("{} → {}", affix.raw_text, affix.bucket.label_zh()));
                    if affix.verification_status == VerificationStatus::Unverified
                        && ui.small_button("人工確認").clicked()
                    {
                        affix.verification_status = VerificationStatus::Verified;
                    }
                });
            }
        });
}
