use crate::assets::{
    default_gear_slot_icon_url, extract_template_numbers, format_affix_template_with_values,
    format_memory_base_stat_scaled, memory_base_options, memory_enhance_meta,
    memory_icon_for_level, skill_matches_tag, traits_for_hero, IconCache, AFFIX_CATEGORIES,
    AFFIX_TEMPLATES, HERO_PRESETS, MEMORY_FIXED_AFFIXES, MEMORY_RANDOM_AFFIXES, SKILL_FILTER_TAGS,
    VORAX_AFFIX_TEMPLATES, WEAPON_BASE_TYPES,
};
use crate::tlidb_gear::legendaries_for_slot;
use crate::calculator::{
    calculate_marginal_gains, compare_builds, BucketSourceItem, BuildDiff, MarginalGainEntry,
};
use crate::capture::{capture_clipboard_image_base64, capture_primary_screen_base64};
use crate::llm::{
    analyze_build_with_llm, extract_tooltip_lines_from_image, LlmConfig, LlmProviderKind,
};
use crate::models::{
    default_conditions, BuildContext, DamageBucket, EquipmentItem, GearKind, GearSlot,
    HeroMemorySlot, ParsedAffix, SkillLinkSlot, SupportCategory, SupportGem, VerificationStatus,
};
use serde::{Deserialize, Serialize};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Instant;
use crate::ocr::parse_affix_block;
use crate::pact_ui::{show_pact_board_editor, PactUiState};
use crate::slate_ui::{SlateEditorUiState, SLATE_MODAL_FIXED_H, SLATE_MODAL_FIXED_W};
use crate::tlidb_skills::{
    ActiveSkillEntry, FULL_ACTIVE_SKILLS, FULL_PASSIVE_SKILLS, FULL_SUPPORT_SKILLS,
};
use crate::tlidb_revival::{available_revival_indices, get_revival_affix, TLIDB_REVIVAL_AFFIXES};
use crate::tlidb_traits::find_hero_trait_spec;
use crate::ui_widgets::{
    beveled_panel, memory_quality_colors, paint_91tob_memory_slot, paint_91tob_trait_icon,
    paint_beveled_frame, paint_constellation_web, paint_gradient_bar, paint_image_contain,
    paint_image_cover, paint_skill_hex_slot, paint_support_hex_slot, revival_tier_color,
    titled_bronze_panel, ARCANE_BLUE, ARCANE_CYAN, BG_CANVAS, BG_INNER_CARD, BG_PANEL_DARK,
    BG_RAIL, BRONZE_BORDER, BRONZE_DARK, EMBER_GOLD, EMBER_ORANGE, GREEN_UP, RARITY_LEGENDARY,
    RARITY_PRECIOUS, RARITY_RARE, RED_DOWN, STEEL_BORDER, STEEL_DARK, TEXT_LIGHT, TEXT_MUTED,
};
use eframe::egui;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavPage {
    Armory,
    Slates,
    PactAndFate,
    CustomAndDefense,
    Settings,
}

impl NavPage {
    fn all() -> &'static [(NavPage, &'static str, &'static str)] {
        &[
            (NavPage::Armory, "🔥", "軍械庫"),
            (NavPage::Slates, "🪨", "神格石板"),
            (NavPage::PactAndFate, "🐾", "契靈天命"),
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
    QuickPick,
    CraftAffixes,
    VoraxCraft,
    OcrAndText,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SkillSlotRef {
    Active(usize),
    Passive(usize),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ActiveModal {
    None,
    HeroPicker,
    MemoryEditor(usize),
    SkillPicker(SkillSlotRef),
    SupportPicker {
        skill: SkillSlotRef,
        support_idx: usize,
    },
    Equipment(GearSlot),
    #[allow(dead_code)]
    SlateEditor,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PersistedSession {
    baseline_bd: BuildContext,
    sandbox_bd: BuildContext,
    #[serde(default)]
    include_unverified: bool,
    #[serde(default)]
    llm_config: LlmConfig,
    #[serde(default = "default_font_scale")]
    font_scale: f32,
    #[serde(default)]
    selected_skill_is_passive: bool,
    #[serde(default)]
    selected_skill_idx: usize,
}

fn default_font_scale() -> f32 {
    1.0
}

fn session_file_path() -> PathBuf {
    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        let dir = PathBuf::from(local_app_data).join("tli-assistant");
        let _ = std::fs::create_dir_all(&dir);
        return dir.join("session_state.json");
    }
    std::env::temp_dir().join("tli-assistant-session.json")
}

fn default_initial_build() -> BuildContext {
    let mut initial = BuildContext::default();
    if let Some(fireball) = FULL_ACTIVE_SKILLS.iter().find(|s| s.name == "裂變火球") {
        initial.main_skill.apply_skill_level_scaling(
            fireball.lv20_flat_min,
            fireball.lv20_flat_max,
            fireball.lv20_effectiveness,
            fireball.base_speed,
            fireball.base_crit_pct,
            fireball.is_spell,
            20,
        );
    }
    initial.sync_main_skill_from_active_slot0();
    initial
}

fn compute_build_hash(baseline: &BuildContext, sandbox: &BuildContext, include_unverified: bool) -> u64 {
    let mut h = DefaultHasher::new();
    include_unverified.hash(&mut h);
    if let Ok(b1) = serde_json::to_vec(baseline) {
        b1.hash(&mut h);
    }
    if let Ok(b2) = serde_json::to_vec(sandbox) {
        b2.hash(&mut h);
    }
    h.finish()
}

pub struct TliDesktopApp {
    baseline_bd: BuildContext,
    sandbox_bd: BuildContext,
    include_unverified: bool,
    nav_page: NavPage,
    right_tab: RightTab,
    active_modal: ActiveModal,
    selected_skill: SkillSlotRef,
    icon_cache: IconCache,

    // Cached DPS & Marginal Gains (ONLY recomputed when user clicks「計算面板傷害」or presses F5!)
    last_calc_hash: u64,
    calc_pending: bool,
    cached_diff: BuildDiff,
    cached_gains: Vec<MarginalGainEntry>,
    last_applied_font_scale: f32,

    // Debounced auto-save state
    last_seen_hash: u64,
    last_saved_hash: u64,
    dirty_since: Option<Instant>,

    // Async AI Analysis state
    ai_analysis_running: bool,
    ai_analysis_result: String,
    ai_analysis_tx: Sender<Result<String, String>>,
    ai_analysis_rx: Receiver<Result<String, String>>,

    // Modal search & filter state
    hero_search: String,
    memory_revival_search: String,
    skill_search: String,
    skill_tag_filter: String,
    support_search: String,
    support_cat_filter: usize, // 0=全部, 1=一般輔助, 2=觸媒, 3=華貴, 4=崇高
    support_only_matching_target: bool,
    gear_search: String,
    gear_sub_filter: String,
    gear_modal_tab: GearModalTab,
    craft_category: String,
    craft_template_idx: usize,
    craft_val1: f64,
    craft_val2: f64,

    // Equipment modal buffer
    edit_gear_name: String,
    edit_gear_icon_url: String,
    edit_gear_kind: GearKind,
    edit_gear_two_handed: bool,
    edit_gear_base_type: String,
    edit_gear_text: String,
    edit_gear_preview: Vec<ParsedAffix>,

    // Slate editor state (91TOB 6×6 Divinity Slate Editor)
    slate_editor_ui: SlateEditorUiState,
    // Pactspirit constellation board state (91TOB / in-game 3-sector Destiny Board)
    pact_ui: PactUiState,

    // Pluggable LLM config & UI font scale
    llm_config: LlmConfig,
    pub font_scale: f32,
    status_message: String,
}

impl TliDesktopApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        Self::new_for_ctx(&cc.egui_ctx)
    }

    pub fn new_for_ctx(ctx: &egui::Context) -> Self {
        configure_cjk_fonts(ctx);
        apply_style_c_theme(ctx);

        let (
            baseline_bd,
            sandbox_bd,
            include_unverified,
            llm_config,
            font_scale,
            selected_skill,
            restored,
        ) = if let Ok(content) = std::fs::read_to_string(session_file_path()) {
            if let Ok(mut s) = serde_json::from_str::<PersistedSession>(&content) {
                s.baseline_bd.sync_main_skill_from_active_slot0();
                s.sandbox_bd.sync_main_skill_from_active_slot0();
                let sref = if s.selected_skill_is_passive {
                    SkillSlotRef::Passive(s.selected_skill_idx.min(3))
                } else {
                    SkillSlotRef::Active(s.selected_skill_idx.min(4))
                };
                (
                    s.baseline_bd,
                    s.sandbox_bd,
                    s.include_unverified,
                    s.llm_config,
                    s.font_scale.clamp(0.85, 1.40),
                    sref,
                    true,
                )
            } else {
                let init = default_initial_build();
                (
                    init.clone(),
                    init,
                    false,
                    LlmConfig::default(),
                    1.0,
                    SkillSlotRef::Active(0),
                    false,
                )
            }
        } else {
            let init = default_initial_build();
            (
                init.clone(),
                init,
                false,
                LlmConfig::default(),
                1.0,
                SkillSlotRef::Active(0),
                false,
            )
        };

        apply_font_scale(ctx, font_scale);

        let calc_hash = compute_build_hash(&baseline_bd, &sandbox_bd, include_unverified);
        let cached_diff = compare_builds(&baseline_bd, &sandbox_bd, include_unverified);
        let cached_gains = calculate_marginal_gains(&sandbox_bd, include_unverified);
        let (ai_analysis_tx, ai_analysis_rx) = mpsc::channel();

        let (v1, v2) = AFFIX_TEMPLATES
            .first()
            .map(|t| extract_template_numbers(t.mod_text))
            .unwrap_or((25.0, 50.0));
        Self {
            baseline_bd,
            sandbox_bd,
            include_unverified,
            nav_page: NavPage::Armory,
            right_tab: RightTab::Stats,
            active_modal: ActiveModal::None,
            selected_skill,
            icon_cache: IconCache::new(),
            last_calc_hash: calc_hash,
            calc_pending: false,
            cached_diff,
            cached_gains,
            last_applied_font_scale: font_scale,
            last_seen_hash: calc_hash,
            last_saved_hash: calc_hash,
            dirty_since: None,
            ai_analysis_running: false,
            ai_analysis_result: String::new(),
            ai_analysis_tx,
            ai_analysis_rx,
            hero_search: String::new(),
            memory_revival_search: String::new(),
            skill_search: String::new(),
            skill_tag_filter: "全部".to_string(),
            support_search: String::new(),
            support_cat_filter: 0,
            support_only_matching_target: true,
            gear_search: String::new(),
            gear_sub_filter: "全部".to_string(),
            gear_modal_tab: GearModalTab::QuickPick,
            craft_category: "全部".to_string(),
            craft_template_idx: 0,
            craft_val1: v1,
            craft_val2: v2,
            edit_gear_name: String::new(),
            edit_gear_icon_url: String::new(),
            edit_gear_kind: GearKind::Crafted,
            edit_gear_two_handed: false,
            edit_gear_base_type: String::new(),
            edit_gear_text: String::new(),
            edit_gear_preview: Vec::new(),
            slate_editor_ui: SlateEditorUiState::default(),
            pact_ui: PactUiState::default(),
            llm_config,
            font_scale,
            status_message: if restored {
                "已自動還原上次關閉前的構築紀錄（編輯將自動本地暫存）。".to_string()
            } else {
                "就緒：已載入 TLIDB 766 項完整技能（編輯將自動本地暫存）。".to_string()
            },
        }
    }

    fn save_session_now(&mut self) {
        let (is_passive, idx) = match self.selected_skill {
            SkillSlotRef::Active(i) => (false, i),
            SkillSlotRef::Passive(i) => (true, i),
        };
        let payload = PersistedSession {
            baseline_bd: self.baseline_bd.clone(),
            sandbox_bd: self.sandbox_bd.clone(),
            include_unverified: self.include_unverified,
            llm_config: self.llm_config.clone(),
            font_scale: self.font_scale,
            selected_skill_is_passive: is_passive,
            selected_skill_idx: idx,
        };
        if let Ok(json) = serde_json::to_string_pretty(&payload) {
            let _ = std::fs::write(session_file_path(), json);
            self.last_saved_hash = self.last_calc_hash;
            self.dirty_since = None;
        }
    }

    fn trigger_recalculate_now(&mut self) {
        self.sandbox_bd.sync_main_skill_from_active_slot0();
        let h = compute_build_hash(&self.baseline_bd, &self.sandbox_bd, self.include_unverified);
        self.cached_diff =
            compare_builds(&self.baseline_bd, &self.sandbox_bd, self.include_unverified);
        self.cached_gains =
            calculate_marginal_gains(&self.sandbox_bd, self.include_unverified);
        self.last_calc_hash = h;
        self.last_seen_hash = h;
        self.calc_pending = false;
        self.save_session_now();
        self.status_message = format!(
            "計算完成！當前估算 DPS：{}（已自動暫存）",
            format_dps_human(self.cached_diff.sandbox_dps)
        );
    }

    fn refresh_cache_and_autosave(&mut self) {
        // 1. Poll async AI analysis response
        while let Ok(res) = self.ai_analysis_rx.try_recv() {
            self.ai_analysis_running = false;
            match res {
                Ok(text) => {
                    self.ai_analysis_result = text;
                    self.status_message = "AI 構築深度分析已完成！".to_string();
                }
                Err(err) => {
                    self.ai_analysis_result = format!("❌ AI 分析失敗：{}", err);
                    self.status_message = format!("AI 分析失敗：{}", err);
                }
            }
        }

        // 2. Detect build changes WITHOUT auto-recalculating DPS (manual「計算面板傷害」button triggers calc!)
        let h = compute_build_hash(&self.baseline_bd, &self.sandbox_bd, self.include_unverified);
        if h != self.last_seen_hash {
            self.last_seen_hash = h;
            self.dirty_since = Some(Instant::now());
        }
        self.calc_pending = h != self.last_calc_hash;

        // 3. Debounced auto-save (0.8s after last edit) so closing the app NEVER loses work
        if let Some(since) = self.dirty_since {
            if since.elapsed().as_millis() >= 800 {
                self.save_session_now();
            }
        }
    }

    /// 供自動化 UI 回歸測試切換導覽頁、字體倍率與石板選取狀態
    #[allow(dead_code)]
    pub fn set_nav_page(&mut self, page: NavPage) {
        self.nav_page = page;
    }

    #[allow(dead_code)]
    pub fn set_font_scale(&mut self, ctx: &egui::Context, scale: f32) {
        self.font_scale = scale.clamp(0.85, 1.40);
        apply_font_scale(ctx, self.font_scale);
    }

    #[allow(dead_code)]
    pub fn sandbox_bd_mut(&mut self) -> &mut BuildContext {
        &mut self.sandbox_bd
    }

    #[allow(dead_code)]
    pub fn slate_editor_ui_mut(&mut self) -> &mut SlateEditorUiState {
        &mut self.slate_editor_ui
    }

    /// 供自動化無頭測試直接驅動完整 UI 繪製
    pub fn render_ui_frame(&mut self, ctx: &egui::Context) {
        self.icon_cache.poll(ctx);
        if (self.font_scale - self.last_applied_font_scale).abs() > 0.001 {
            apply_font_scale(ctx, self.font_scale);
            self.last_applied_font_scale = self.font_scale;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::F5)) {
            self.trigger_recalculate_now();
        }
        self.refresh_cache_and_autosave();
        self.render_all_panels(ctx);
    }

    fn apply_active_skill_level(&mut self, slot_idx: usize, level: u32) {
        let clamped = level.clamp(1, 30);
        let skill_name = if let Some(slot) = self.sandbox_bd.active_skills.get_mut(slot_idx) {
            slot.level = clamped;
            slot.name.clone()
        } else {
            return;
        };
        if slot_idx == 0 {
            if let Some(entry) = FULL_ACTIVE_SKILLS.iter().find(|s| s.name == skill_name) {
                self.sandbox_bd.main_skill.apply_skill_level_scaling(
                    entry.lv20_flat_min,
                    entry.lv20_flat_max,
                    entry.lv20_effectiveness,
                    entry.base_speed,
                    entry.base_crit_pct,
                    entry.is_spell,
                    clamped,
                );
            }
            self.sandbox_bd.sync_main_skill_from_active_slot0();
        }
    }

    fn equip_active_skill_entry(&mut self, slot_idx: usize, entry: &ActiveSkillEntry) {
        let lv = self
            .sandbox_bd
            .active_skills
            .get(slot_idx)
            .map(|s| s.level)
            .unwrap_or(20);
        if let Some(slot) = self.sandbox_bd.active_skills.get_mut(slot_idx) {
            slot.name = entry.name.to_string();
            slot.icon_url = entry.icon_url.to_string();
            slot.level = lv;
        }
        self.apply_active_skill_level(slot_idx, lv);
    }

    fn get_skill_slot(&self, sref: SkillSlotRef) -> Option<&SkillLinkSlot> {
        match sref {
            SkillSlotRef::Active(i) => self.sandbox_bd.active_skills.get(i),
            SkillSlotRef::Passive(i) => self.sandbox_bd.passive_skills.get(i),
        }
    }

    fn get_skill_slot_mut(&mut self, sref: SkillSlotRef) -> Option<&mut SkillLinkSlot> {
        match sref {
            SkillSlotRef::Active(i) => self.sandbox_bd.active_skills.get_mut(i),
            SkillSlotRef::Passive(i) => self.sandbox_bd.passive_skills.get_mut(i),
        }
    }

    fn open_gear_modal(&mut self, slot: GearSlot) {
        if slot == GearSlot::WeaponOff && self.sandbox_bd.is_offhand_locked() {
            self.status_message = "主手已裝備雙手武器，副手槽位已鎖定禁止輸入！".to_string();
            return;
        }
        self.gear_search.clear();
        self.gear_sub_filter = "全部".to_string();
        if let Some(item) = self.sandbox_bd.equipped.get(&slot) {
            self.edit_gear_name = item.name.clone();
            self.edit_gear_icon_url = if item.icon_url.is_empty() {
                default_gear_slot_icon_url(slot).to_string()
            } else {
                item.icon_url.clone()
            };
            self.edit_gear_kind = item.kind;
            self.edit_gear_two_handed = item.is_two_handed;
            self.edit_gear_base_type = item.base_type.clone();
            self.edit_gear_text = item
                .affixes
                .iter()
                .map(|a| a.raw_text.as_str())
                .collect::<Vec<_>>()
                .join("\n");
            self.edit_gear_preview = item.affixes.clone();
            self.gear_modal_tab = match item.kind {
                GearKind::Legendary => GearModalTab::QuickPick,
                GearKind::Vorax if !slot.is_weapon() => GearModalTab::VoraxCraft,
                _ => GearModalTab::CraftAffixes,
            };
        } else {
            self.edit_gear_name = format!("新{}", slot.label_zh());
            self.edit_gear_icon_url = default_gear_slot_icon_url(slot).to_string();
            self.edit_gear_kind = GearKind::Crafted;
            self.edit_gear_two_handed = false;
            self.edit_gear_base_type = if slot == GearSlot::WeaponMain {
                "單手劍".to_string()
            } else {
                slot.label_zh().to_string()
            };
            self.edit_gear_text.clear();
            self.edit_gear_preview.clear();
            self.gear_modal_tab = GearModalTab::QuickPick;
        }
        self.active_modal = ActiveModal::Equipment(slot);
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
                        self.gear_modal_tab = GearModalTab::OcrAndText;
                        self.active_modal = ActiveModal::Equipment(target_slot);
                        self.status_message = format!(
                            "OCR 解析完成：共 {} 條詞綴（請於彈窗確認後裝備）。",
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
    match it.kind {
        GearKind::Vorax => egui::Color32::from_rgb(228, 48, 76), // 渴血猩紅
        GearKind::Legendary => RARITY_LEGENDARY,
        GearKind::Crafted => {
            let has_more_or_taken = it.affixes.iter().any(|a| {
                matches!(
                    a.bucket,
                    DamageBucket::MoreDamage
                        | DamageBucket::DamageTaken
                        | DamageBucket::DoubleDamageChance
                )
            });
            if it.affixes.len() >= 4 || has_more_or_taken {
                RARITY_PRECIOUS
            } else {
                RARITY_RARE
            }
        }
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
        self.render_ui_frame(ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.save_session_now();
    }
}

impl TliDesktopApp {
    fn render_all_panels(&mut self, ctx: &egui::Context) {
        let diff = self.cached_diff.clone();

        // 1. Top HUD Bar: 1:1 Hero Portrait + Up to 3 Selectable Hero Traits + Live DPS + OCR
        egui::TopBottomPanel::top("style_c_top_hud")
            .frame(egui::Frame::none().fill(BG_CANVAS).inner_margin(egui::Margin::symmetric(10.0, 8.0)))
            .show(ctx, |ui| {
                ui.set_max_width((ctx.screen_rect().width() - 20.0).max(600.0));
                let bg_idx = ui.painter().add(egui::Shape::Noop);
                let border_idx = ui.painter().add(egui::Shape::Noop);
                let resp = egui::Frame::none()
                    .inner_margin(egui::Margin::symmetric(10.0, 6.0))
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            // 1:1 Hero Portrait (Click to open enlarged Hero Picker Modal)
                            let (h_rect, h_resp) =
                                ui.allocate_exact_size(egui::vec2(52.0, 52.0), egui::Sense::click());
                            let h_hover = h_resp.hovered();
                            ui.painter().rect(
                                h_rect,
                                egui::Rounding::same(6.0),
                                BG_INNER_CARD,
                                egui::Stroke::new(
                                    if h_hover { 2.4_f32 } else { 2.0_f32 },
                                    if h_hover { ARCANE_CYAN } else { BRONZE_BORDER },
                                ),
                            );
                            if let Some(tex) =
                                self.icon_cache.get_or_request(ctx, &self.sandbox_bd.hero.icon_url)
                            {
                                paint_image_cover(ui, tex, h_rect.shrink(2.5), 4.0, 0.25);
                            }
                            if h_resp.on_hover_text("點擊開啟英雄與特性選擇彈窗").clicked() {
                                self.hero_search.clear();
                                self.active_modal = ActiveModal::HeroPicker;
                            }

                            // Hero Name + Up to 3 Clickable Hero Traits (dynamically matched from TLIDB!)
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    ui.colored_label(
                                        EMBER_GOLD,
                                        egui::RichText::new(&self.sandbox_bd.hero.hero_name)
                                            .size(14.0)
                                            .strong(),
                                    );
                                    if ui
                                        .small_button("切換英雄")
                                        .on_hover_text("開啟全部 28 個英雄特性彈窗")
                                        .clicked()
                                    {
                                        self.hero_search.clear();
                                        self.active_modal = ActiveModal::HeroPicker;
                                    }
                                });
                                let hero_traits = traits_for_hero(&self.sandbox_bd.hero.hero_name);
                                ui.horizontal(|ui| {
                                    for tr in hero_traits {
                                        let active = self.sandbox_bd.hero.trait_name == tr.trait_name;
                                        let btn = egui::Button::new(
                                            egui::RichText::new(tr.trait_name)
                                                .size(11.5)
                                                .color(if active { egui::Color32::WHITE } else { TEXT_MUTED })
                                                .strong(),
                                        )
                                        .fill(if active {
                                            egui::Color32::from_rgb(76, 36, 22)
                                        } else {
                                            BG_INNER_CARD
                                        })
                                        .stroke(egui::Stroke::new(
                                            1.2_f32,
                                            if active { EMBER_ORANGE } else { STEEL_BORDER },
                                        ))
                                        .rounding(egui::Rounding::same(10.0));
                                        if ui.add(btn).clicked() {
                                            self.sandbox_bd.hero.trait_name = tr.trait_name.to_string();
                                            self.sandbox_bd.hero.icon_url = tr.icon_url.to_string();
                                            self.sandbox_bd.hero.selected_trait_nodes =
                                                [Some(0), Some(0), Some(0)];
                                            self.status_message = format!(
                                                "已切換特性：{} · {}",
                                                tr.hero_name, tr.trait_name
                                            );
                                        }
                                    }
                                });
                            });

                            ui.separator();

                            // Live DPS + Snapshot Diff Pill
                            ui.colored_label(
                                EMBER_ORANGE,
                                egui::RichText::new(format_dps_human(diff.sandbox_dps))
                                    .size(25.0)
                                    .strong(),
                            );
                            ui.colored_label(TEXT_LIGHT, egui::RichText::new("DPS").size(15.0).strong());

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
                                .inner_margin(egui::Margin::symmetric(8.0, 2.5))
                                .show(ui, |ui| {
                                    ui.colored_label(
                                        pill_fg,
                                        egui::RichText::new(format!("{:+.1}%", diff.delta_pct))
                                            .size(12.5)
                                            .strong(),
                                    );
                                });

                            ui.add_space(6.0);
                            let calc_hud_btn = egui::Button::new(
                                egui::RichText::new(if self.calc_pending {
                                    "⚡ 計算傷害 ●"
                                } else {
                                    "⚡ 計算傷害"
                                })
                                .size(12.5)
                                .color(TEXT_LIGHT)
                                .strong(),
                            )
                            .fill(if self.calc_pending {
                                egui::Color32::from_rgb(132, 54, 18)
                            } else {
                                egui::Color32::from_rgb(20, 62, 56)
                            })
                            .stroke(egui::Stroke::new(
                                1.4_f32,
                                if self.calc_pending { EMBER_ORANGE } else { GREEN_UP },
                            ))
                            .rounding(egui::Rounding::same(6.0));
                            if ui
                                .add(calc_hud_btn)
                                .on_hover_text("調整完裝備/技能/追憶/石板後點擊計算（快捷鍵 F5）")
                                .clicked()
                            {
                                self.trigger_recalculate_now();
                            }
                            if ui.button("📌 鎖定初版").clicked() {
                                self.baseline_bd = self.sandbox_bd.clone();
                                self.trigger_recalculate_now();
                                self.status_message = "已將目前構築鎖定為「初版 BD 基準快照」。".to_string();
                            }
                            if ui.button("↩ 還原").clicked() {
                                self.sandbox_bd = self.baseline_bd.clone();
                                self.trigger_recalculate_now();
                                self.status_message = "已還原至初版 BD 基準快照。".to_string();
                            }
                            if ui
                                .button("🗑 重置")
                                .on_hover_text("重置為預設範例構築並覆寫本地暫存")
                                .clicked()
                            {
                                let init = default_initial_build();
                                self.sandbox_bd = init.clone();
                                self.baseline_bd = init;
                                self.trigger_recalculate_now();
                                self.status_message = "已重置為預設範例構築。".to_string();
                            }

                            // Right side: OCR + Import/Export
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let ocr_btn = egui::Button::new(
                                    egui::RichText::new("📋 剪貼簿截圖 OCR")
                                        .size(13.0)
                                        .color(TEXT_LIGHT)
                                        .strong(),
                                )
                                .fill(egui::Color32::from_rgb(22, 68, 92))
                                .stroke(egui::Stroke::new(1.5_f32, ARCANE_CYAN))
                                .rounding(egui::Rounding::same(6.0))
                                .min_size(egui::vec2(142.0, 32.0));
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
                                            if let Ok(mut loaded) =
                                                serde_json::from_str::<BuildContext>(&content)
                                            {
                                                loaded.sync_main_skill_from_active_slot0();
                                                self.sandbox_bd = loaded.clone();
                                                self.baseline_bd = loaded;
                                                self.status_message =
                                                    format!("已匯入 BD：{}", path.display());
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
                    border_idx,
                    egui::Shape::rect_stroke(
                        rect,
                        egui::Rounding::same(8.0),
                        egui::Stroke::new(2.0_f32, BRONZE_BORDER),
                    ),
                );
            });

        // 2. Bottom Status Bar
        egui::TopBottomPanel::bottom("status_bar")
            .frame(
                egui::Frame::none()
                    .fill(BG_RAIL)
                    .stroke(egui::Stroke::new(1.0_f32, STEEL_DARK))
                    .inner_margin(egui::Margin::symmetric(12.0, 4.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let right_reserve = (340.0 * self.font_scale).ceil();
                    let msg_w = (ui.available_width() - right_reserve).max(120.0);
                    ui.add_sized(
                        [msg_w, 18.0 * self.font_scale],
                        egui::Label::new(egui::RichText::new(&self.status_message).color(TEXT_MUTED))
                            .truncate(),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.checkbox(&mut self.include_unverified, "模擬包含 Unverified");
                        ui.separator();
                        if ui.small_button("🔄 重試圖示").clicked() {
                            self.icon_cache.retry_failed();
                        }
                        ui.colored_label(
                            TEXT_MUTED,
                            format!(
                                "TLIDB 圖示: {} (佇列 {})",
                                self.icon_cache.loaded_count(),
                                self.icon_cache.pending_count()
                            ),
                        );
                    });
                });
            });

        // 3. Left Narrow Navigation Rail (Style B)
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
                        let (rect, resp) =
                            ui.allocate_exact_size(egui::vec2(62.0, 56.0), egui::Sense::click());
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
                            ui.painter()
                                .rect_filled(ind, egui::Rounding::same(2.0), EMBER_ORANGE);
                        }
                        let fg = if active {
                            EMBER_ORANGE
                        } else if resp.hovered() {
                            TEXT_LIGHT
                        } else {
                            TEXT_MUTED
                        };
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

        // 4. Center Content Area (2×2 Quadrant Layout on Armory page!)
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(BG_CANVAS).inner_margin(egui::Margin::same(12.0)))
            .show(ctx, |ui| match self.nav_page {
                NavPage::Armory => self.ui_armory_quadrant_layout(ui, &diff),
                NavPage::Slates => self.ui_slates_page(ui),
                NavPage::PactAndFate => self.ui_pact_fate_page(ui),
                NavPage::CustomAndDefense => self.ui_custom_defense_page(ui),
                NavPage::Settings => self.ui_settings_page(ui),
            });

        // 5. Enlarged (+50%) Floating Modals with Click-Outside-to-Close Backdrop!
        self.render_active_modal(ctx);
    }

    /// 三欄統一古銅金布局：左（追憶＋五連技能）/ 中（2×5 滿高大圖示裝備）/ 右（滿高數值與計算面板）
    fn ui_armory_quadrant_layout(&mut self, ui: &mut egui::Ui, diff: &BuildDiff) {
        let total_w = ui.available_width();
        let total_h = ui.available_height();
        let gap = 8.0_f32;
        let usable_w = (total_w - gap * 2.0 - 16.0).max(700.0);
        let left_w = (usable_w * 0.39).floor();
        let mid_w = (usable_w * 0.22).floor().clamp(196.0, 290.0);
        let right_w = (usable_w - left_w - mid_w).floor().max(240.0);

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;

            // LEFT COLUMN (~39%): Top = 英雄追憶, Bottom = 技能五連星陣 (both unified bronze-gold!)
            ui.allocate_ui_with_layout(
                egui::vec2(left_w, total_h),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_min_width(left_w);
                    ui.set_max_width(left_w);
                    egui::ScrollArea::both()
                        .id_salt("left_col_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.set_max_width((left_w - 10.0).max(200.0));
                            titled_bronze_panel(ui, "英雄特性與追憶", |ui| {
                                self.ui_memories_quadrant(ui);
                            });
                            ui.add_space(8.0);
                            titled_bronze_panel(ui, "技能五連星陣", |ui| {
                                self.ui_skills_5link_quadrant(ui);
                            });
                        });
                },
            );

            ui.add_space(gap);

            // MIDDLE COLUMN (~22%, full height): 2×5 Vertical Large Equipment Armory!
            ui.allocate_ui_with_layout(
                egui::vec2(mid_w, total_h),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_min_width(mid_w);
                    ui.set_max_width(mid_w);
                    egui::ScrollArea::vertical()
                        .id_salt("mid_gear_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.set_max_width((mid_w - 6.0).max(180.0));
                            titled_bronze_panel(ui, "裝備庫", |ui| {
                                self.ui_equipment_5x2_quadrant(ui);
                            });
                        });
                },
            );

            ui.add_space(gap);

            // RIGHT COLUMN (~39%, full height): Unified Bronze-Gold Stats & Analytics Panel!
            ui.allocate_ui_with_layout(
                egui::vec2(right_w, total_h),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_min_width(right_w);
                    ui.set_max_width(right_w);
                    egui::ScrollArea::both()
                        .id_salt("right_col_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.set_max_width((right_w - 16.0).max(220.0));
                            titled_bronze_panel(ui, "數值與計算面板", |ui| {
                                self.ui_right_analytics_tabs(ui, diff);
                            });
                        });
                },
            );
        });
    }

    /// 左上：91TOB 風格 4 欄「英雄特性與追憶」（Lv.1 核心 + Lv.45 本源 / Lv.60 守己 / Lv.75 奮進）
    /// 規則：前置追憶未安裝，後續追憶不可安裝；對應追憶安裝後才解鎖該階英雄特性天賦選擇！
    fn ui_memories_quadrant(&mut self, ui: &mut egui::Ui) {
        let total_w = ui.available_width();
        let gap = 6.0_f32;
        let col_w = ((total_w - gap * 3.0) / 4.0).max(66.0);
        let trait_icon_d = (col_w * 0.44).clamp(32.0, 38.0);
        let mem_slot_sz = (col_w - 16.0).clamp(44.0, 54.0);
        let trait_spec =
            find_hero_trait_spec(&self.sandbox_bd.hero.hero_name, &self.sandbox_bd.hero.trait_name);
        let tier_lv_labels = ["Lv.45", "Lv.60", "Lv.75"];
        let tier_names = ["本源", "守己", "奮進"];
        let prereq_names = ["", "Lv.45 本源追憶", "Lv.60 守己追憶"];
        let lv1_extra_grant = self.sandbox_bd.hero.lv1_extra_slot_grant();

        let mut clicked_mem: Option<usize> = None;
        let mut locked_mem_hint: Option<String> = None;
        let mut picked_trait_node: Option<(usize, usize)> = None;

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;

            // Column 0: Lv.1 Core Hero Trait (91TOB dark column + circular TLIDB icon + optional Lv.1 extra memory slot)
            ui.allocate_ui_with_layout(
                egui::vec2(col_w, 206.0),
                egui::Layout::top_down(egui::Align::Center),
                |ui| {
                    ui.set_min_width(col_w);
                    ui.set_max_width(col_w);
                    egui::Frame::none()
                        .fill(egui::Color32::from_rgb(0x18, 0x18, 0x1B))
                        .stroke(egui::Stroke::new(1.1_f32, egui::Color32::from_rgb(0x2E, 0x2E, 0x34)))
                        .rounding(egui::Rounding::same(5.0))
                        .inner_margin(egui::Margin::symmetric(4.0, 4.0))
                        .show(ui, |ui| {
                            ui.set_width(col_w - 8.0);
                            ui.set_min_height(198.0);
                            ui.vertical_centered(|ui| {
                                // Top level strip (91TOB header bar)
                                let (hdr_rect, _) = ui.allocate_exact_size(
                                    egui::vec2((col_w - 10.0).max(40.0), 20.0),
                                    egui::Sense::hover(),
                                );
                                ui.painter().rect_filled(
                                    hdr_rect,
                                    egui::Rounding::same(3.0),
                                    egui::Color32::from_rgb(0x13, 0x13, 0x16),
                                );
                                ui.painter().text(
                                    hdr_rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    "Lv.1",
                                    egui::FontId::proportional(11.0),
                                    TEXT_LIGHT,
                                );
                                ui.add_space(6.0);

                                // Lv.1 Core Trait circular TLIDB icon
                                let lv1_name = trait_spec
                                    .map(|s| s.lv1.name)
                                    .unwrap_or(self.sandbox_bd.hero.trait_name.as_str());
                                let lv1_desc = trait_spec
                                    .map(|s| s.lv1.desc)
                                    .unwrap_or("核心英雄特性");
                                let lv1_icon = trait_spec.map(|s| s.lv1.icon_url).unwrap_or("");
                                let moon_active = lv1_extra_grant
                                    .map(|g| g.is_artificial_moon)
                                    .unwrap_or(false);
                                let lv1_resp = paint_91tob_trait_icon(
                                    ui,
                                    &mut self.icon_cache,
                                    lv1_icon,
                                    lv1_name,
                                    trait_icon_d,
                                    true,
                                    true,
                                    false,
                                );
                                let moon_note = if moon_active {
                                    "\n\n🌙 人造月亮已啟用：基礎特性達最高級獲得額外詞綴"
                                } else {
                                    ""
                                };
                                lv1_resp.on_hover_text(format!(
                                    "【Lv.1 核心特性】{}\n{}{}",
                                    lv1_name, lv1_desc, moon_note
                                ));
                                ui.add_space(2.0);
                                ui.colored_label(
                                    if moon_active { EMBER_GOLD } else { TEXT_MUTED },
                                    egui::RichText::new(lv1_name).size(9.5),
                                );

                                // Spacer to align bottom memory slot with Lv.45/60/75 columns
                                ui.add_space(44.0);

                                // Optional Lv.1 Extra Memory Slot (unlocked by 復甦詞綴!)
                                if let Some(grant) = lv1_extra_grant {
                                    let extra = self.sandbox_bd.hero.lv1_extra_memory.as_ref();
                                    let ex_enabled = extra.map(|m| m.enabled).unwrap_or(true);
                                    let ex_enh = extra
                                        .map(|m| m.enhance_level)
                                        .unwrap_or(grant.max_enhance_level);
                                    let ex_equipped = extra.is_some_and(|m| {
                                        !m.name.trim().is_empty() || !m.raw_text.trim().is_empty()
                                    });
                                    let ex_resp = paint_91tob_memory_slot(
                                        ui,
                                        &mut self.icon_cache,
                                        mem_slot_sz,
                                        grant.kind.icon_key(),
                                        ex_enh,
                                        true,
                                        ex_equipped,
                                        ex_enabled,
                                        false,
                                        true,
                                    );
                                    let ex_tip = if ex_equipped {
                                        let (r_name, _, _) = memory_enhance_meta(ex_enh);
                                        format!(
                                            "【Lv.1 額外追憶 · {}】{} Lv.{}\n品質上限：{}｜基礎與隨機詞綴 {:.0}%\n點擊編輯或卸下",
                                            grant.kind.label_zh(),
                                            r_name,
                                            ex_enh,
                                            grant.max_quality_label(),
                                            grant.penalty_pct
                                        )
                                    } else {
                                        format!(
                                            "＋ 添加 Lv.1 額外{}（由復甦詞解鎖）\n可安裝 {}，基礎與隨機詞綴 {:.0}%",
                                            grant.kind.label_zh(),
                                            grant.max_quality_label(),
                                            grant.penalty_pct
                                        )
                                    };
                                    if ex_resp.on_hover_text(ex_tip).clicked() {
                                        clicked_mem = Some(3);
                                    }
                                    let sub_lbl = if ex_equipped {
                                        format!("額外 Lv.{}", ex_enh)
                                    } else {
                                        format!("＋{}", grant.kind.label_zh().chars().take(2).collect::<String>())
                                    };
                                    ui.colored_label(
                                        if ex_equipped { EMBER_GOLD } else { ARCANE_CYAN },
                                        egui::RichText::new(sub_lbl).size(9.0),
                                    );
                                } else {
                                    // Clean empty space (matching 91TOB when no extra slot revival is active)
                                    ui.allocate_exact_size(
                                        egui::vec2(mem_slot_sz, mem_slot_sz + 14.0),
                                        egui::Sense::hover(),
                                    );
                                }
                            });
                        });
                },
            );

            // Columns 1..=3: Lv.45 / Lv.60 / Lv.75 (Top: Circular TLIDB Trait Icons, Bottom: 91TOB Memory Slot)
            for idx in 0..3 {
                let mem_unlocked = self.sandbox_bd.hero.is_memory_slot_unlocked(idx);
                let trait_unlocked = self.sandbox_bd.hero.is_trait_tier_unlocked(idx);
                let mem = self.sandbox_bd.hero.memories.get(idx);
                let enabled = mem.map(|m| m.enabled).unwrap_or(true);
                let name = mem.map(|m| m.name.trim()).unwrap_or("");
                let enh_lv = mem.map(|m| m.enhance_level).unwrap_or(50);
                let level = mem.map(|m| m.level).unwrap_or([45, 60, 75][idx]);
                let rev_idx = mem.map(|m| m.revival_idx).unwrap_or(0);
                let has_revival = rev_idx > 0 && get_revival_affix(rev_idx).id != "none";
                let affixes_cnt = mem
                    .map(|m| m.raw_text.lines().filter(|l| !l.trim().is_empty()).count())
                    .unwrap_or(0);
                let has_data = !name.is_empty() || affixes_cnt > 0;
                let (rarity_name, _, _) = memory_enhance_meta(enh_lv);

                let tier_nodes = trait_spec.map(|s| s.tier_nodes(idx)).unwrap_or(&[]);
                let selected_node = self.sandbox_bd.hero.selected_trait_nodes[idx]
                    .unwrap_or(0)
                    .min(tier_nodes.len().saturating_sub(1));

                ui.allocate_ui_with_layout(
                    egui::vec2(col_w, 206.0),
                    egui::Layout::top_down(egui::Align::Center),
                    |ui| {
                        ui.set_min_width(col_w);
                        ui.set_max_width(col_w);
                        let col_bg = if trait_unlocked {
                            egui::Color32::from_rgb(0x18, 0x18, 0x1B)
                        } else {
                            egui::Color32::from_rgb(0x13, 0x13, 0x16)
                        };
                        let col_border = if trait_unlocked {
                            egui::Color32::from_rgb(0x2E, 0x2E, 0x36)
                        } else {
                            egui::Color32::from_rgb(0x24, 0x24, 0x2A)
                        };
                        egui::Frame::none()
                            .fill(col_bg)
                            .stroke(egui::Stroke::new(1.1_f32, col_border))
                            .rounding(egui::Rounding::same(5.0))
                            .inner_margin(egui::Margin::symmetric(4.0, 4.0))
                            .show(ui, |ui| {
                                ui.set_width(col_w - 8.0);
                                ui.set_min_height(198.0);
                                ui.vertical_centered(|ui| {
                                    // Top level strip
                                    let (hdr_rect, _) = ui.allocate_exact_size(
                                        egui::vec2((col_w - 10.0).max(40.0), 20.0),
                                        egui::Sense::hover(),
                                    );
                                    ui.painter().rect_filled(
                                        hdr_rect,
                                        egui::Rounding::same(3.0),
                                        egui::Color32::from_rgb(0x13, 0x13, 0x16),
                                    );
                                    ui.painter().text(
                                        hdr_rect.center(),
                                        egui::Align2::CENTER_CENTER,
                                        tier_lv_labels[idx],
                                        egui::FontId::proportional(11.0),
                                        if trait_unlocked { TEXT_LIGHT } else { TEXT_MUTED },
                                    );
                                    ui.add_space(6.0);

                                    // 1. TOP HALF: Circular TLIDB Hero Trait Icons (stacked vertically like 91TOB)
                                    let icons_area_h = trait_icon_d * 2.0 + 18.0;
                                    ui.allocate_ui_with_layout(
                                        egui::vec2((col_w - 10.0).max(40.0), icons_area_h),
                                        egui::Layout::top_down(egui::Align::Center),
                                        |ui| {
                                            ui.set_min_height(icons_area_h);
                                            if tier_nodes.is_empty() {
                                                ui.colored_label(
                                                    TEXT_MUTED,
                                                    egui::RichText::new("無節點").size(9.5),
                                                );
                                            } else if tier_nodes.len() <= 2 {
                                                for (n_idx, node) in tier_nodes.iter().enumerate() {
                                                    let is_sel = trait_unlocked && selected_node == n_idx;
                                                    let resp = paint_91tob_trait_icon(
                                                        ui,
                                                        &mut self.icon_cache,
                                                        node.icon_url,
                                                        node.name,
                                                        trait_icon_d,
                                                        trait_unlocked,
                                                        is_sel,
                                                        true,
                                                    );
                                                    let tip = if trait_unlocked {
                                                        format!(
                                                            "【{} {}特性天賦】{}\n{}\n\n（點擊切換此天賦）",
                                                            tier_lv_labels[idx], tier_names[idx], node.name, node.desc
                                                        )
                                                    } else {
                                                        format!(
                                                            "🔒 需先裝備「{} {}追憶」才能啟用此特性天賦\n\n【{}】\n{}",
                                                            tier_lv_labels[idx], tier_names[idx], node.name, node.desc
                                                        )
                                                    };
                                                    if resp.on_hover_text(tip).clicked() && trait_unlocked {
                                                        picked_trait_node = Some((idx, n_idx));
                                                    }
                                                    if tier_nodes.len() == 1 {
                                                        ui.add_space(2.0);
                                                        ui.colored_label(
                                                            if is_sel { TEXT_LIGHT } else { TEXT_MUTED },
                                                            egui::RichText::new(node.name).size(9.5),
                                                        );
                                                    } else if n_idx == 0 {
                                                        ui.add_space(8.0);
                                                    }
                                                }
                                            } else {
                                                // 3+ branches (e.g. 賓2 / 希雅1 / 尤加3 / 賽琳娜2): show active icon + next icon + cycle pill
                                                let cur_n = &tier_nodes[selected_node];
                                                let resp = paint_91tob_trait_icon(
                                                    ui,
                                                    &mut self.icon_cache,
                                                    cur_n.icon_url,
                                                    cur_n.name,
                                                    trait_icon_d,
                                                    trait_unlocked,
                                                    trait_unlocked,
                                                    true,
                                                );
                                                let tip = if trait_unlocked {
                                                    format!(
                                                        "【{} 特性 ({}/{})】{}\n{}\n\n（點擊輪換下一個分支天賦）",
                                                        tier_lv_labels[idx],
                                                        selected_node + 1,
                                                        tier_nodes.len(),
                                                        cur_n.name,
                                                        cur_n.desc
                                                    )
                                                } else {
                                                    format!(
                                                        "🔒 需先裝備「{} {}追憶」才能啟用\n\n【{}】\n{}",
                                                        tier_lv_labels[idx], tier_names[idx], cur_n.name, cur_n.desc
                                                    )
                                                };
                                                if resp.on_hover_text(tip).clicked() && trait_unlocked {
                                                    picked_trait_node = Some((idx, (selected_node + 1) % tier_nodes.len()));
                                                }
                                                ui.add_space(2.0);
                                                ui.colored_label(
                                                    if trait_unlocked { EMBER_GOLD } else { TEXT_MUTED },
                                                    egui::RichText::new(cur_n.name).size(9.0),
                                                );
                                                if trait_unlocked
                                                    && ui
                                                        .small_button(format!(
                                                            "換 {}/{}",
                                                            selected_node + 1,
                                                            tier_nodes.len()
                                                        ))
                                                        .clicked()
                                                {
                                                    picked_trait_node = Some((idx, (selected_node + 1) % tier_nodes.len()));
                                                }
                                            }
                                        },
                                    );

                                    ui.add_space(4.0);

                                    // 2. BOTTOM HALF: 91TOB Square Memory Slot (copied 91TOB icon + quality gradient + 3px bottom bar)
                                    let m_resp = paint_91tob_memory_slot(
                                        ui,
                                        &mut self.icon_cache,
                                        mem_slot_sz,
                                        memory_icon_for_level(level),
                                        enh_lv,
                                        mem_unlocked,
                                        has_data,
                                        enabled,
                                        has_revival,
                                        true,
                                    );

                                    let m_tip = if !mem_unlocked {
                                        format!(
                                            "🔒 尚未解鎖：請先裝備「{}」後才能安裝此追憶！",
                                            prereq_names[idx]
                                        )
                                    } else if has_data {
                                        let rev_note = if has_revival {
                                            format!("\n🌙 復甦詞綴：{}", get_revival_affix(rev_idx).title)
                                        } else {
                                            String::new()
                                        };
                                        format!(
                                            "【{} {}追憶】{} Lv.{}{}\n點擊編輯追憶詞綴或卸下",
                                            tier_lv_labels[idx], tier_names[idx], rarity_name, enh_lv, rev_note
                                        )
                                    } else {
                                        format!(
                                            "點擊裝備「{} {}追憶」並解鎖該階英雄特性天賦",
                                            tier_lv_labels[idx], tier_names[idx]
                                        )
                                    };
                                    if m_resp.on_hover_text(m_tip).clicked() {
                                        if mem_unlocked {
                                            clicked_mem = Some(idx);
                                        } else {
                                            locked_mem_hint = Some(format!(
                                                "請先裝備「{}」，才能安裝「{} {}追憶」！",
                                                prereq_names[idx], tier_lv_labels[idx], tier_names[idx]
                                            ));
                                        }
                                    }

                                    let pill_txt = if !mem_unlocked {
                                        "需前置".to_string()
                                    } else if !enabled {
                                        "已停用".to_string()
                                    } else if has_data {
                                        format!("{} Lv.{}", rarity_name, enh_lv)
                                    } else {
                                        format!("＋{}", tier_names[idx])
                                    };
                                    let (_, _, q_accent) = memory_quality_colors(enh_lv);
                                    ui.colored_label(
                                        if !mem_unlocked {
                                            TEXT_MUTED.gamma_multiply(0.55)
                                        } else if !enabled {
                                            RED_DOWN
                                        } else if has_data {
                                            q_accent
                                        } else {
                                            TEXT_MUTED
                                        },
                                        egui::RichText::new(pill_txt).size(9.0),
                                    );
                                });
                            });
                    },
                );
            }
        });

        if let Some((tier_i, node_i)) = picked_trait_node {
            self.sandbox_bd.hero.selected_trait_nodes[tier_i] = Some(node_i);
            if let Some(node) = trait_spec.and_then(|s| s.tier_nodes(tier_i).get(node_i)) {
                self.status_message = format!(
                    "已切換 {} {}特性天賦：{}",
                    tier_lv_labels[tier_i], tier_names[tier_i], node.name
                );
            }
        }
        if let Some(i) = clicked_mem {
            self.memory_revival_search.clear();
            self.active_modal = ActiveModal::MemoryEditor(i);
        }
        if let Some(msg) = locked_mem_hint {
            self.status_message = msg;
        }
    }

    /// 左下：遊戲內 5 主動 + 4 被動直列 ＋ 右側五連星陣圖（含自動 Lv.20 等級顯示）
    fn ui_skills_5link_quadrant(&mut self, ui: &mut egui::Ui) {
        // Inline skill level quick bar for currently selected skill (default Lv.20, auto-calculated!)
        let cur_lv = self
            .get_skill_slot(self.selected_skill)
            .map(|s| s.level)
            .unwrap_or(20);
        let mut new_lv = cur_lv;
        ui.horizontal(|ui| {
            ui.weak("技能等級:");
            ui.spacing_mut().slider_width = 140.0;
            ui.add(egui::Slider::new(&mut new_lv, 1..=30).text("級"));
            for preset_lv in [20u32, 25, 30] {
                if ui
                    .selectable_label(new_lv == preset_lv, format!("Lv.{}", preset_lv))
                    .clicked()
                {
                    new_lv = preset_lv;
                }
            }
        });
        if new_lv != cur_lv {
            match self.selected_skill {
                SkillSlotRef::Active(i) => self.apply_active_skill_level(i, new_lv),
                SkillSlotRef::Passive(i) => {
                    if let Some(s) = self.sandbox_bd.passive_skills.get_mut(i) {
                        s.level = new_lv;
                    }
                }
            }
        }
        ui.add_space(4.0);

        let active_badges = ["主", "右", "W", "E", "R"];
        let passive_badges = ["光1", "光2", "光3", "光4"];

        let mut clicked_select: Option<SkillSlotRef> = None;
        let mut clicked_center_skill = false;
        let mut clicked_support: Option<usize> = None;

        ui.horizontal_top(|ui| {
            // Left Vertical Column strictly fixed to 52px so it NEVER expands and pushes the right panel!
            let bar_w = 52.0_f32;
            let total_avail = ui.available_width();
            let canvas_w = (total_avail - bar_w - 14.0).max(260.0);

            ui.allocate_ui_with_layout(
                egui::vec2(bar_w, 420.0),
                egui::Layout::top_down(egui::Align::Center),
                |ui| {
                    ui.set_max_width(bar_w);
                    ui.spacing_mut().item_spacing.y = 3.0;
                    for i in 0..5 {
                        let sref = SkillSlotRef::Active(i);
                        let selected = self.selected_skill == sref;
                        let slot = self.sandbox_bd.active_skills.get(i);
                        let url = slot.map(|s| s.icon_url.as_str()).unwrap_or("");
                        let fallback = slot
                            .map(|s| if s.name.is_empty() { "+" } else { s.name.as_str() })
                            .unwrap_or("+");
                        let r = paint_skill_hex_slot(
                            ui,
                            &mut self.icon_cache,
                            url,
                            fallback,
                            18.0,
                            if i == 0 { EMBER_ORANGE } else { ARCANE_CYAN },
                            selected,
                            Some(active_badges[i]),
                        );
                        let tip = if let Some(s) = slot.filter(|s| !s.name.is_empty()) {
                            format!("主動技能 [{}]：{}\n點擊檢視/編輯五連輔助", active_badges[i], s.name)
                        } else {
                            format!("主動技能 [{}]：空槽位（點擊選取並配置技能）", active_badges[i])
                        };
                        if r.on_hover_text(tip).clicked() {
                            clicked_select = Some(sref);
                        }
                    }

                    // Fixed-width 36px divider line (NEVER use ui.separator() here, which expands full width!)
                    let (div_rect, _) = ui.allocate_exact_size(egui::vec2(38.0, 10.0), egui::Sense::hover());
                    ui.painter().line_segment(
                        [
                            egui::pos2(div_rect.left(), div_rect.center().y),
                            egui::pos2(div_rect.right(), div_rect.center().y),
                        ],
                        egui::Stroke::new(1.2_f32, STEEL_BORDER),
                    );

                    for i in 0..4 {
                        let sref = SkillSlotRef::Passive(i);
                        let selected = self.selected_skill == sref;
                        let slot = self.sandbox_bd.passive_skills.get(i);
                        let url = slot.map(|s| s.icon_url.as_str()).unwrap_or("");
                        let fallback = slot
                            .map(|s| if s.name.is_empty() { "+" } else { s.name.as_str() })
                            .unwrap_or("+");
                        let r = paint_skill_hex_slot(
                            ui,
                            &mut self.icon_cache,
                            url,
                            fallback,
                            17.0,
                            RARITY_PRECIOUS,
                            selected,
                            Some(passive_badges[i]),
                        );
                        let tip = if let Some(s) = slot.filter(|s| !s.name.is_empty()) {
                            format!("被動/光環 [{}]：{}\n點擊檢視/編輯五連輔助", passive_badges[i], s.name)
                        } else {
                            format!("被動/光環 [{}]：空槽位（點擊選取並配置光環）", passive_badges[i])
                        };
                        if r.on_hover_text(tip).clicked() {
                            clicked_select = Some(sref);
                        }
                    }
                },
            );

            ui.add_space(8.0);

            // Right Constellation Canvas: Tightly fitted next to the 9-skill column!
            let avail_w = canvas_w;
            let canvas_h = 376.0_f32;

            egui::Frame::none()
                .fill(BG_INNER_CARD)
                .stroke(egui::Stroke::new(1.0_f32, STEEL_DARK))
                .rounding(egui::Rounding::same(8.0))
                .show(ui, |ui| {
                    let (canvas_rect, _) =
                        ui.allocate_exact_size(egui::vec2(avail_w, canvas_h), egui::Sense::hover());

                    let center = egui::pos2(canvas_rect.center().x, canvas_rect.center().y + 8.0);
                    let ring_rx = (avail_w * 0.31).clamp(88.0, 142.0);
                    let ring_ry = 118.0_f32;

                    // 5 pentagon slots starting from Top and counting COUNTER-CLOCKWISE:
                    // 0 (① 上): -90°  -> 觸媒專屬位 (+一般輔助)
                    // 1 (② 左上): -162° -> 一般輔助
                    // 2 (③ 左下): +126° -> 崇高專屬位 (+一般輔助)
                    // 3 (④ 右下): +54°  -> 一般輔助
                    // 4 (⑤ 右上): -18°  -> 華貴專屬位 (+一般輔助)
                    let angles_deg: [f32; 5] = [-90.0, -162.0, 126.0, 54.0, -18.0];
                    let mut support_centers = [egui::Pos2::ZERO; 5];
                    for (idx, deg) in angles_deg.iter().enumerate() {
                        let rad = deg.to_radians();
                        support_centers[idx] = egui::pos2(
                            center.x + ring_rx * rad.cos(),
                            center.y + ring_ry * rad.sin(),
                        );
                    }

                    // 1. Draw glowing arcane pentagon web + radial spokes first!
                    paint_constellation_web(ui.painter(), center, &support_centers);

                    // Clone current slot data so we can borrow icon_cache cleanly
                    let current_slot = self.get_skill_slot(self.selected_skill).cloned();
                    let is_passive = matches!(self.selected_skill, SkillSlotRef::Passive(_));

                    // 2. Draw Center Active/Passive Skill Hexagon
                    let center_r = 34.0_f32;
                    let center_box =
                        egui::Rect::from_center_size(center, egui::vec2(center_r * 2.3, center_r * 2.3));
                    let mut center_ui = ui.new_child(egui::UiBuilder::new().max_rect(center_box));
                    let (c_url, c_name) = current_slot
                        .as_ref()
                        .map(|s| {
                            (
                                s.icon_url.as_str(),
                                if s.name.is_empty() { "+" } else { s.name.as_str() },
                            )
                        })
                        .unwrap_or(("", "+"));
                    let c_resp = paint_skill_hex_slot(
                        &mut center_ui,
                        &mut self.icon_cache,
                        c_url,
                        c_name,
                        center_r,
                        if is_passive { RARITY_PRECIOUS } else { ARCANE_CYAN },
                        true,
                        None,
                    );
                    if c_resp
                        .on_hover_text("點擊更換此槽位的主動／被動技能")
                        .clicked()
                    {
                        clicked_center_skill = true;
                    }

                    // Skill Name · Lv.XX & Role Badge right below Center Hexagon (matching approved mockup!)
                    let title_text = current_slot
                        .as_ref()
                        .filter(|s| !s.name.is_empty())
                        .map(|s| format!("{} · Lv.{}", s.name, s.level))
                        .unwrap_or_else(|| "點擊選擇技能".to_string());
                    ui.painter().text(
                        egui::pos2(center.x, center.y + center_r + 14.0),
                        egui::Align2::CENTER_CENTER,
                        title_text,
                        egui::FontId::proportional(12.5),
                        TEXT_LIGHT,
                    );
                    let role_badge = match self.selected_skill {
                        SkillSlotRef::Active(0) => "核心主動技能",
                        SkillSlotRef::Active(_) => "主動技能",
                        SkillSlotRef::Passive(_) => "被動 / 光環技能",
                    };
                    let badge_rect = egui::Rect::from_center_size(
                        egui::pos2(center.x, center.y + center_r + 32.0),
                        egui::vec2(96.0, 18.0),
                    );
                    ui.painter().rect_filled(
                        badge_rect,
                        egui::Rounding::same(9.0),
                        egui::Color32::from_rgb(28, 38, 56),
                    );
                    ui.painter().text(
                        badge_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        role_badge,
                        egui::FontId::proportional(10.5),
                        if is_passive { RARITY_PRECIOUS } else { ARCANE_CYAN },
                    );

                    // 3. Draw 5 Surrounding Support Gem Hexagons (with real TLIDB icons!)
                    let sup_r = 25.0_f32;
                    for (idx, pos) in support_centers.iter().enumerate() {
                        let gem = current_slot.as_ref().and_then(|s| s.supports[idx].as_ref());
                        let box_w = (sup_r * 2.5).max(82.0);
                        let box_h = sup_r * 2.15 + 30.0;
                        // Position box so hex_center aligns with `pos`
                        let top_left = egui::pos2(pos.x - box_w * 0.5, pos.y - sup_r * 1.08);
                        let sup_rect = egui::Rect::from_min_size(top_left, egui::vec2(box_w, box_h));
                        let mut sup_ui = ui.new_child(egui::UiBuilder::new().max_rect(sup_rect));
                        let (s_resp, _) =
                            paint_support_hex_slot(&mut sup_ui, &mut self.icon_cache, gem, sup_r, idx);
                        let slot_rule_hint = match idx {
                            0 => "第 1 格（上方）：可裝一般輔助 / ◆觸媒",
                            2 => "第 3 格（左下）：可裝一般輔助 / ★崇高",
                            4 => "第 5 格（右上）：可裝一般輔助 / ★華貴",
                            _ => "一般輔助槽位（僅可裝一般輔助）",
                        };
                        let tip = if let Some(g) = gem {
                            let more_txt = if g.more_pct.abs() < 0.05 {
                                "功能/詞綴".to_string()
                            } else {
                                format!("{:+.1}%", g.more_pct)
                            };
                            if g.desc.is_empty() {
                                format!("{} ({})\n{}\n點擊更換或清空", g.name, more_txt, slot_rule_hint)
                            } else {
                                format!("{} ({})\n{}\n\n{}\n點擊更換或清空", g.name, more_txt, g.desc, slot_rule_hint)
                            }
                        } else {
                            format!("{}\n點擊一鍵選擇輔助技能", slot_rule_hint)
                        };
                        if s_resp.on_hover_text(tip).clicked() {
                            clicked_support = Some(idx);
                        }
                    }
                });
        });

        if let Some(sref) = clicked_select {
            self.selected_skill = sref;
        }
        if clicked_center_skill {
            self.skill_search.clear();
            self.active_modal = ActiveModal::SkillPicker(self.selected_skill);
        }
        if let Some(sup_idx) = clicked_support {
            self.support_search.clear();
            self.active_modal = ActiveModal::SupportPicker {
                skill: self.selected_skill,
                support_idx: sup_idx,
            };
        }
    }

    /// 中欄滿高：2 欄 × 5 列大圖示直列裝備庫（消除留白，裝備清晰放大！）
    fn ui_equipment_5x2_quadrant(&mut self, ui: &mut egui::Ui) {
        let slots = GearSlot::all();
        let mut clicked_slot: Option<GearSlot> = None;
        let gap = 8.0_f32;
        let avail_w = ui.available_width();
        let tile_w = ((avail_w - gap) / 2.0).clamp(78.0, 124.0);
        let icon_h = (tile_w * 0.86).clamp(68.0, 102.0);
        let card_h = icon_h + 24.0;

        let offhand_locked = self.sandbox_bd.is_offhand_locked();
        let mut locked_offhand_clicked = false;

        egui::Grid::new("armory_2x5_vertical_grid")
            .spacing([gap, gap])
            .show(ui, |ui| {
                for (i, slot) in slots.iter().enumerate() {
                    let is_locked = *slot == GearSlot::WeaponOff && offhand_locked;
                    let item = if is_locked {
                        None
                    } else {
                        self.sandbox_bd.equipped.get(slot)
                    };
                    let rarity_col = item_rarity_color(item);
                    let equipped = item.is_some();

                    let (rect, r) =
                        ui.allocate_exact_size(egui::vec2(tile_w, card_h), egui::Sense::click());
                    let hovered = r.hovered() && !is_locked;

                    if equipped || hovered {
                        ui.painter().rect_filled(
                            rect.expand(2.0),
                            egui::Rounding::same(8.0),
                            rarity_col.gamma_multiply(if hovered { 0.34 } else { 0.16 }),
                        );
                    }
                    ui.painter().rect(
                        rect,
                        egui::Rounding::same(7.0),
                        if is_locked {
                            egui::Color32::from_rgb(12, 14, 20)
                        } else {
                            BG_INNER_CARD
                        },
                        egui::Stroke::new(
                            if equipped || hovered { 2.0_f32 } else { 1.2_f32 },
                            if is_locked {
                                RED_DOWN.gamma_multiply(0.55)
                            } else if equipped || hovered {
                                rarity_col
                            } else {
                                BRONZE_DARK
                            },
                        ),
                    );

                    let icon_rect = egui::Rect::from_min_size(
                        egui::pos2(rect.left() + 6.0, rect.top() + 5.0),
                        egui::vec2(tile_w - 12.0, icon_h - 6.0),
                    );
                    if is_locked {
                        ui.painter().text(
                            icon_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            "🔒\n雙手鎖定",
                            egui::FontId::proportional(11.0),
                            RED_DOWN.gamma_multiply(0.85),
                        );
                    } else {
                        let icon_url = item
                            .and_then(|it| {
                                if it.icon_url.is_empty() {
                                    None
                                } else {
                                    Some(it.icon_url.as_str())
                                }
                            })
                            .unwrap_or_else(|| default_gear_slot_icon_url(*slot));
                        if let Some(tex) = self.icon_cache.get_or_request(ui.ctx(), icon_url) {
                            paint_image_contain(ui, tex, icon_rect, 4.0);
                        }
                    }

                    if let Some(it) = item {
                        ui.painter().text(
                            egui::pos2(rect.right() - 5.0, rect.top() + 5.0),
                            egui::Align2::RIGHT_TOP,
                            format!("{}詞", it.affixes.len()),
                            egui::FontId::proportional(9.5),
                            EMBER_GOLD,
                        );
                        if it.kind == GearKind::Vorax {
                            ui.painter().text(
                                egui::pos2(rect.left() + 5.0, rect.top() + 5.0),
                                egui::Align2::LEFT_TOP,
                                "渴血",
                                egui::FontId::proportional(9.5),
                                egui::Color32::from_rgb(255, 92, 118),
                            );
                        } else if it.is_two_handed {
                            ui.painter().text(
                                egui::pos2(rect.left() + 5.0, rect.top() + 5.0),
                                egui::Align2::LEFT_TOP,
                                "雙手",
                                egui::FontId::proportional(9.5),
                                EMBER_ORANGE,
                            );
                        } else if it.kind == GearKind::Legendary {
                            ui.painter().text(
                                egui::pos2(rect.left() + 5.0, rect.top() + 5.0),
                                egui::Align2::LEFT_TOP,
                                "傳奇",
                                egui::FontId::proportional(9.0),
                                RARITY_LEGENDARY,
                            );
                        }
                    }

                    let label = if is_locked {
                        "副手(已鎖定)"
                    } else {
                        item.map(|it| it.name.as_str())
                            .unwrap_or_else(|| slot.label_zh())
                    };
                    ui.painter().text(
                        egui::pos2(rect.center().x, rect.bottom() - 12.0),
                        egui::Align2::CENTER_CENTER,
                        label,
                        egui::FontId::proportional(11.5),
                        if is_locked {
                            TEXT_MUTED.gamma_multiply(0.6)
                        } else if equipped {
                            TEXT_LIGHT
                        } else {
                            TEXT_MUTED
                        },
                    );

                    let tooltip = if is_locked {
                        "【副手武器】🔒 禁止輸入\n主手已裝備雙手武器，請先將主手換回單手武器或卸下。".to_string()
                    } else if let Some(it) = item {
                        let lines: Vec<String> =
                            it.affixes.iter().map(|a| format!("• {}", a.raw_text)).collect();
                        format!(
                            "【{} · {}】{}\n{}\n\n(點擊編輯或 OCR 替換)",
                            slot.label_zh(),
                            it.kind.label_zh(),
                            it.name,
                            lines.join("\n")
                        )
                    } else {
                        format!("【{}】空槽位\n點擊開啟傳奇／自製／渴血／OCR 彈窗", slot.label_zh())
                    };
                    if r.on_hover_text(tooltip).clicked() {
                        if is_locked {
                            locked_offhand_clicked = true;
                        } else {
                            clicked_slot = Some(*slot);
                        }
                    }

                    if (i + 1) % 2 == 0 {
                        ui.end_row();
                    }
                }
            });

        if locked_offhand_clicked {
            self.status_message = "主手已裝備雙手武器，副手槽位已鎖定禁止輸入！".to_string();
        }
        if let Some(s) = clicked_slot {
            self.open_gear_modal(s);
        }
    }

    /// 右欄滿高：91TOB 風格 4 分頁面板（屬性 / 計算 / 條件 / 分析）
    fn ui_right_analytics_tabs(&mut self, ui: &mut egui::Ui, diff: &BuildDiff) {
        let tab_w = ((ui.available_width() - 24.0) / 4.0).max(56.0);
        ui.horizontal(|ui| {
            for (tab, label) in [
                (RightTab::Stats, "屬性"),
                (RightTab::Formula, "計算"),
                (RightTab::Conditions, "條件"),
                (RightTab::Analysis, "分析"),
            ] {
                let selected = self.right_tab == tab;
                let (rect, resp) =
                    ui.allocate_exact_size(egui::vec2(tab_w, 30.0), egui::Sense::click());
                paint_beveled_frame(
                    ui.painter(),
                    rect,
                    if selected {
                        egui::Color32::from_rgb(38, 30, 28)
                    } else {
                        BG_INNER_CARD
                    },
                    if selected { EMBER_ORANGE } else { STEEL_BORDER },
                    STEEL_DARK,
                    5.0,
                    false,
                );
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    label,
                    egui::FontId::proportional(12.5),
                    if selected { EMBER_GOLD } else { TEXT_LIGHT },
                );
                if resp.clicked() {
                    self.right_tab = tab;
                }
            }
        });

        ui.add_space(6.0);
        // 91TOB-style persistent top「計算面板傷害」action button across all 4 tabs
        let calc_panel_btn = egui::Button::new(
            egui::RichText::new(if self.calc_pending {
                "▶ 計算面板傷害（偵測到新變更 · 點擊計算 / F5）"
            } else {
                "▶ 計算面板傷害（已是最新結果 · F5）"
            })
            .size(12.5)
            .color(TEXT_LIGHT)
            .strong(),
        )
        .fill(if self.calc_pending {
            egui::Color32::from_rgb(122, 50, 18)
        } else {
            egui::Color32::from_rgb(18, 58, 52)
        })
        .stroke(egui::Stroke::new(
            1.4_f32,
            if self.calc_pending { EMBER_ORANGE } else { GREEN_UP.gamma_multiply(0.85) },
        ))
        .rounding(egui::Rounding::same(6.0))
        .min_size(egui::vec2(ui.available_width(), 30.0));
        if ui.add(calc_panel_btn).clicked() {
            self.trigger_recalculate_now();
        }

        ui.add_space(6.0);
        match self.right_tab {
            RightTab::Stats => self.ui_right_stats_overview(ui, diff),
            RightTab::Formula => self.ui_right_formula_view(ui, diff),
            RightTab::Conditions => self.ui_right_conditions_view(ui),
            RightTab::Analysis => self.ui_right_analysis_full(ui, diff),
        }
    }

    /// 91TOB 完整 10 大分區屬性面板（總覽 / 基礎 / 抗性 / 傷害 / 生存 / 生命護盾魔力 / EHP / 最大承受傷害 / 其他 / 敵人 Debuff）
    fn ui_right_stats_overview(&mut self, ui: &mut egui::Ui, diff: &BuildDiff) {
        let res = &diff.sandbox_result;
        let s = &res.survival;
        let b = &res.buckets;
        let sh = &res.sheet;

        let render_attr_row = |ui: &mut egui::Ui,
                               label: &str,
                               value: &str,
                               val_col: egui::Color32,
                               tip: &str| {
            let row_h = 19.0;
            let avail_w = ui.available_width();
            let (rect, resp) =
                ui.allocate_exact_size(egui::vec2(avail_w, row_h), egui::Sense::hover());
            let painter = ui.painter();

            if resp.hovered() {
                painter.rect_filled(
                    rect,
                    egui::Rounding::same(3.0),
                    egui::Color32::from_rgba_unmultiplied(255, 190, 90, 18),
                );
            }

            let font_lbl = egui::FontId::proportional(11.5);
            let font_val = egui::FontId::proportional(11.5);

            let lbl_galley = painter.layout_no_wrap(label.to_string(), font_lbl, TEXT_MUTED);
            let val_galley = painter.layout_no_wrap(value.to_string(), font_val, val_col);

            let lbl_w = lbl_galley.size().x;
            let val_w = val_galley.size().x;
            let cy = rect.center().y;

            painter.galley(
                egui::pos2(rect.left() + 2.0, cy - lbl_galley.size().y * 0.5),
                lbl_galley,
                TEXT_MUTED,
            );
            painter.galley(
                egui::pos2(rect.right() - val_w - 2.0, cy - val_galley.size().y * 0.5),
                val_galley,
                val_col,
            );

            // 91TOB 風格虛線引導線（label ...... value）
            let dot_start = rect.left() + lbl_w + 8.0;
            let dot_end = rect.right() - val_w - 8.0;
            if dot_end > dot_start + 6.0 {
                let y = cy + 3.0;
                let mut x = dot_start;
                let dot_col = egui::Color32::from_rgba_unmultiplied(130, 145, 170, 55);
                while x < dot_end {
                    painter.circle_filled(egui::pos2(x, y), 0.7, dot_col);
                    x += 4.5;
                }
            }

            if !tip.is_empty() {
                resp.on_hover_text(tip);
            } else {
                resp.on_hover_text(format!("{}: {}", label, value));
            }
        };

        let render_section = |ui: &mut egui::Ui, title: &str, body: &dyn Fn(&mut egui::Ui)| {
            egui::Frame::none()
                .fill(BG_INNER_CARD)
                .stroke(egui::Stroke::new(1.0_f32, STEEL_DARK))
                .rounding(egui::Rounding::same(6.0))
                .inner_margin(egui::Margin::symmetric(8.0, 6.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.colored_label(
                            EMBER_GOLD,
                            egui::RichText::new(title).size(12.0).strong(),
                        );
                    });
                    ui.add_space(2.0);
                    body(ui);
                });
            ui.add_space(5.0);
        };

        let fmt_range = |(mn, mx): (f64, f64)| -> String {
            format!("{:.0} - {:.0}", mn, mx)
        };
        let speed_label = if sh.is_spell { "施法速度" } else { "攻擊速度" };

        // 1. 總覽
        render_section(ui, "總覽", &|ui| {
            render_attr_row(
                ui,
                "總 DPS",
                &format_dps_human(diff.sandbox_dps),
                EMBER_ORANGE,
                &format!(
                    "總 DPS: {:.2}（單次均傷 {:.1} × 每秒 {:.2} 次）\n主技能標籤: {}",
                    diff.sandbox_dps, res.avg_hit, b.effective_speed, sh.skill_tags
                ),
            );
            render_attr_row(
                ui,
                speed_label,
                &format!("{:.2} /s", b.effective_speed),
                ARCANE_CYAN,
                &format!(
                    "{}: {:.2}/s（加成 +{:.1}% Inc × 額外 ×{:.2} More）",
                    speed_label, b.effective_speed, b.total_speed_inc_pct, b.speed_more_factor
                ),
            );
            render_attr_row(
                ui,
                "暴擊率",
                &format!("{:.2}%", b.effective_crit_chance_pct),
                EMBER_GOLD,
                &format!(
                    "暴擊率: {:.2}%（最終暴擊值 {:.0} / 100；暴擊傷害 {:.0}%）",
                    b.effective_crit_chance_pct, sh.effective_crit_rating, b.effective_crit_damage_pct
                ),
            );
            render_attr_row(
                ui,
                "主屬性增傷 (More)",
                &format!("{} (+{:.1}%)", sh.main_attr_label, sh.main_attr_more_pct),
                if sh.main_attr_more_pct > 0.0 { GREEN_UP } else { TEXT_MUTED },
                "編年史官方規則：每 1 點主屬性額外 +0.5% 傷害（多主屬性先疊加後計算一次額外）",
            );
        });

        // 2. 基礎
        render_section(ui, "基礎", &|ui| {
            render_attr_row(
                ui,
                "力量",
                &format!("{:.0}", sh.strength),
                egui::Color32::from_rgb(235, 110, 95),
                &format!(
                    "力量: {:.0}\n編年史：每點 +0.2 最大生命（共 +{:.1}）；若為主屬性每點額外 +0.5% 傷害",
                    sh.strength, sh.life_from_str
                ),
            );
            render_attr_row(
                ui,
                "敏捷",
                &format!("{:.0}", sh.dexterity),
                GREEN_UP,
                &format!(
                    "敏捷: {:.0}\n編年史：每點 +0.02% 閃避值加成（共 +{:.2}%）；若為主屬性每點額外 +0.5% 傷害",
                    sh.dexterity, sh.evasion_inc_from_dex
                ),
            );
            render_attr_row(
                ui,
                "智慧",
                &format!("{:.0}", sh.intelligence),
                ARCANE_CYAN,
                &format!(
                    "智慧: {:.0}\n編年史：每點 +0.05% 最大護盾（共 +{:.2}%）、+0.5 最大魔力（共 +{:.1}）；若為主屬性每點額外 +0.5% 傷害",
                    sh.intelligence, sh.es_inc_from_int, sh.mana_from_int
                ),
            );
            render_attr_row(ui, "生命", &format!("{:.0}", sh.max_life), GREEN_UP, "");
            render_attr_row(ui, "魔力", &format!("{:.0}", sh.max_mana), ARCANE_BLUE, "");
            render_attr_row(
                ui,
                "魔力封印補償",
                &format!("{:.1}%", sh.sealed_mana_comp_pct),
                TEXT_LIGHT,
                "",
            );
            render_attr_row(
                ui,
                "光環效果",
                &format!("{:.1}%", sh.aura_effect_pct),
                TEXT_LIGHT,
                "",
            );
            render_attr_row(
                ui,
                "護盾",
                &format!("{:.0}/{:.0}", sh.max_energy_shield, sh.max_energy_shield),
                ARCANE_CYAN,
                "",
            );
            render_attr_row(
                ui,
                "能量",
                &format!("{}/{}", sh.energy_used, sh.energy_max),
                if sh.energy_used > sh.energy_max { RED_DOWN } else { TEXT_LIGHT },
                "技能與輔助寶石消耗的能量總計 / 上限 525",
            );
        });

        // 3. 抗性
        render_section(ui, "抗性", &|ui| {
            render_attr_row(
                ui,
                "火焰抗性",
                &format!("{:.0}% (上限 {:.0}%)", sh.fire_res_pct, sh.fire_res_cap),
                EMBER_ORANGE,
                "",
            );
            render_attr_row(
                ui,
                "冰冷抗性",
                &format!("{:.0}% (上限 {:.0}%)", sh.cold_res_pct, sh.cold_res_cap),
                ARCANE_CYAN,
                "",
            );
            render_attr_row(
                ui,
                "閃電抗性",
                &format!("{:.0}% (上限 {:.0}%)", sh.lightning_res_pct, sh.lightning_res_cap),
                EMBER_GOLD,
                "",
            );
            render_attr_row(
                ui,
                "腐蝕抗性",
                &format!("{:.0}% (上限 {:.0}%)", sh.erosion_res_pct, sh.erosion_res_cap),
                RARITY_PRECIOUS,
                &format!(
                    "腐蝕抗性: {:.0}%（編年史：每 1% 有效腐蝕抗性提供 +1% 避免元素異常機率）",
                    sh.erosion_res_pct
                ),
            );
        });

        // 4. 傷害
        render_section(ui, "傷害", &|ui| {
            render_attr_row(
                ui,
                "傷害加成 (Inc 加算)",
                &format!("{:+.1}%", b.total_inc_pct),
                EMBER_GOLD,
                "所有非「額外」的百分比傷害詞綴相加計算：(1 + 總 Inc%)",
            );
            render_attr_row(
                ui,
                "額外傷害總倍率 (More 疊乘)",
                &format!("×{:.3} ({:+.1}%)", b.more_factor, (b.more_factor - 1.0) * 100.0),
                EMBER_ORANGE,
                "所有「額外」傷害詞綴與主屬性增傷逐條相乘：Π(1 + More_i%)",
            );
            render_attr_row(
                ui,
                if sh.is_spell { "施法速度" } else { "主手攻擊速度" },
                &format!("{:.2}", sh.main_hand_speed),
                TEXT_LIGHT,
                "",
            );
            if !sh.is_spell {
                render_attr_row(
                    ui,
                    "副手攻擊速度",
                    &format!("{:.2}", sh.off_hand_speed),
                    TEXT_MUTED,
                    "",
                );
            }
            render_attr_row(
                ui,
                if sh.is_spell { "施法速度加成 (Inc)" } else { "攻擊速度加成 (Inc)" },
                &format!("{:+.1}%", b.total_speed_inc_pct),
                TEXT_LIGHT,
                "",
            );
            render_attr_row(
                ui,
                if sh.is_spell { "施法速度額外加成 (More)" } else { "攻擊速度額外加成 (More)" },
                &format!("{:+.1}%", (b.speed_more_factor - 1.0) * 100.0),
                TEXT_LIGHT,
                "",
            );
            render_attr_row(
                ui,
                if sh.is_spell { "法術暴擊率" } else { "主手攻擊暴擊率" },
                &format!("{:.2}%", b.effective_crit_chance_pct),
                EMBER_GOLD,
                "",
            );
            render_attr_row(
                ui,
                "最終暴擊值",
                &format!("{:.0}", sh.effective_crit_rating),
                TEXT_LIGHT,
                "編年史官方公式：暴擊率 = 最終暴擊值 / 100（10,000 暴擊值 = 100% 暴擊率）",
            );
            render_attr_row(
                ui,
                if sh.is_spell { "法術暴擊傷害" } else { "攻擊暴擊傷害" },
                &format!("{:.0}%", b.effective_crit_damage_pct),
                EMBER_GOLD,
                "",
            );
            let flat_prefix = if sh.is_spell { "法術" } else { "攻擊" };
            render_attr_row(
                ui,
                &format!("{}附加物理傷害", flat_prefix),
                &fmt_range(sh.added_phys),
                TEXT_LIGHT,
                "",
            );
            render_attr_row(
                ui,
                &format!("{}附加火焰傷害", flat_prefix),
                &fmt_range(sh.added_fire),
                if sh.added_fire.1 > 0.0 { EMBER_ORANGE } else { TEXT_MUTED },
                "",
            );
            render_attr_row(
                ui,
                &format!("{}附加冰冷傷害", flat_prefix),
                &fmt_range(sh.added_cold),
                if sh.added_cold.1 > 0.0 { ARCANE_CYAN } else { TEXT_MUTED },
                "",
            );
            render_attr_row(
                ui,
                &format!("{}附加閃電傷害", flat_prefix),
                &fmt_range(sh.added_lightning),
                if sh.added_lightning.1 > 0.0 { EMBER_GOLD } else { TEXT_MUTED },
                "",
            );
            render_attr_row(
                ui,
                &format!("{}附加腐蝕傷害", flat_prefix),
                &fmt_range(sh.added_erosion),
                if sh.added_erosion.1 > 0.0 { RARITY_PRECIOUS } else { TEXT_MUTED },
                "",
            );
            render_attr_row(ui, "火焰穿透", &format!("{:.1}%", sh.pen_fire_pct), TEXT_LIGHT, "");
            render_attr_row(ui, "冰冷穿透", &format!("{:.1}%", sh.pen_cold_pct), TEXT_LIGHT, "");
            render_attr_row(ui, "閃電穿透", &format!("{:.1}%", sh.pen_lightning_pct), TEXT_LIGHT, "");
            render_attr_row(ui, "腐蝕穿透", &format!("{:.1}%", sh.pen_erosion_pct), TEXT_LIGHT, "");
            render_attr_row(ui, "護甲減傷穿透", &format!("{:.1}%", sh.pen_armor_pct), TEXT_LIGHT, "");
            render_attr_row(
                ui,
                "雙倍傷害機率",
                &format!("{:.1}%", b.double_damage_chance_pct),
                if b.double_damage_chance_pct > 0.0 { EMBER_ORANGE } else { TEXT_LIGHT },
                "",
            );
            render_attr_row(ui, "技能範圍加成", &format!("{:+.1}%", sh.skill_area_pct), TEXT_LIGHT, "");
            render_attr_row(ui, "投射物數量", &format!("{:+}", sh.projectile_count), TEXT_LIGHT, "");
            render_attr_row(ui, "收割回復速度", &format!("{:+.1}%", sh.reap_recovery_pct), TEXT_LIGHT, "");
        });

        // 5. 生存
        render_section(ui, "生存", &|ui| {
            render_attr_row(ui, "護甲值", &format!("{:.0}", sh.armor), TEXT_LIGHT, "");
            render_attr_row(ui, "護甲值加成", &format!("{:+.1}%", sh.armor_inc_pct), TEXT_MUTED, "");
            render_attr_row(ui, "護甲值額外加成", &format!("{:+.1}%", sh.armor_more_pct), TEXT_MUTED, "");
            render_attr_row(
                ui,
                "護甲物理傷害減免",
                &format!("{:.1}%", sh.armor_phys_mit_pct),
                EMBER_GOLD,
                "編年史官方公式：護甲 / (0.9 × 護甲 + 30000)，上限 80%",
            );
            render_attr_row(
                ui,
                "護甲非物理傷害減免",
                &format!("{:.1}%", sh.armor_non_phys_mit_pct),
                TEXT_LIGHT,
                "編年史官方規則：對非物理傷害生效 60%",
            );
            render_attr_row(ui, "閃避值", &format!("{:.0}", sh.evasion), GREEN_UP, "");
            render_attr_row(ui, "閃避值加成", &format!("{:+.1}%", sh.evasion_inc_pct), TEXT_MUTED, "");
            render_attr_row(ui, "閃避值額外加成", &format!("{:+.1}%", sh.evasion_more_pct), TEXT_MUTED, "");
            render_attr_row(ui, "攻擊閃避率", &format!("{:.1}%", sh.attack_dodge_pct), TEXT_LIGHT, "");
            render_attr_row(ui, "法術閃避率", &format!("{:.1}%", sh.spell_dodge_pct), TEXT_LIGHT, "");
            render_attr_row(ui, "格擋率上限", &format!("{:.0}%", sh.block_cap_pct), TEXT_MUTED, "");
            render_attr_row(ui, "攻擊格擋率", &format!("{:.1}%", sh.attack_block_pct), TEXT_LIGHT, "");
            render_attr_row(ui, "法術格擋率", &format!("{:.1}%", sh.spell_block_pct), TEXT_LIGHT, "");
            render_attr_row(ui, "擊中傷害減免", &format!("{:.1}%", sh.hit_dr_pct), TEXT_LIGHT, "");
            render_attr_row(ui, "全域傷害減免", &format!("{:.1}%", sh.global_dr_pct), TEXT_LIGHT, "");
            render_attr_row(ui, "物理傷害減免", &format!("{:.1}%", sh.phys_dr_pct), TEXT_LIGHT, "");
            render_attr_row(ui, "元素傷害減免", &format!("{:.1}%", sh.elem_dr_pct), TEXT_LIGHT, "");
            render_attr_row(
                ui,
                "元素異常避免機率",
                &format!("{:.0}%", sh.ailment_avoid_pct),
                RARITY_PRECIOUS,
                "編年史官方規則：每 1% 有效腐蝕抗性提供 +1% 元素異常避免機率",
            );
            render_attr_row(ui, "持續傷害減免", &format!("{:.1}%", sh.dot_dr_pct), TEXT_LIGHT, "");
        });

        // 6. 生命 / 護盾 / 魔力
        render_section(ui, "生命 / 護盾 / 魔力", &|ui| {
            render_attr_row(ui, "生命", &format!("{:.0}", sh.max_life), GREEN_UP, "");
            render_attr_row(ui, "最大生命加成 (Inc)", &format!("{:+.1}%", sh.life_inc_pct), TEXT_MUTED, "");
            render_attr_row(ui, "最大生命額外加成", &format!("{:+.1}%", sh.life_more_pct), TEXT_MUTED, "");
            render_attr_row(ui, "最大護盾", &format!("{:.0}", sh.max_energy_shield), ARCANE_CYAN, "");
            render_attr_row(ui, "最大護盾加成 (Inc)", &format!("{:+.1}%", sh.es_inc_pct), TEXT_MUTED, "");
            render_attr_row(ui, "最大護盾額外加成", &format!("{:+.1}%", sh.es_more_pct), TEXT_MUTED, "");
            render_attr_row(ui, "魔力", &format!("{:.0}", sh.max_mana), ARCANE_BLUE, "");
            render_attr_row(ui, "最大魔力加成 (Inc)", &format!("{:+.1}%", sh.mana_inc_pct), TEXT_MUTED, "");
            render_attr_row(ui, "最大魔力額外加成", &format!("{:+.1}%", sh.mana_more_pct), TEXT_MUTED, "");
        });

        // 7. 等效生命池 EHP
        render_section(ui, "等效生命池 EHP", &|ui| {
            render_attr_row(ui, "物理 EHP", &format!("{:.0}", s.ehp_phys), TEXT_LIGHT, "");
            render_attr_row(ui, "火焰 EHP", &format!("{:.0}", s.ehp_fire), EMBER_ORANGE, "");
            render_attr_row(ui, "冰冷 EHP", &format!("{:.0}", s.ehp_cold), ARCANE_CYAN, "");
            render_attr_row(ui, "閃電 EHP", &format!("{:.0}", s.ehp_lightning), EMBER_GOLD, "");
            render_attr_row(ui, "腐蝕 EHP", &format!("{:.0}", s.ehp_erosion), RARITY_PRECIOUS, "");
        });

        // 8. 最大承受傷害
        render_section(ui, "最大承受傷害", &|ui| {
            render_attr_row(ui, "物理最大承受", &format!("{:.0}", sh.max_hit_phys), TEXT_LIGHT, "");
            render_attr_row(ui, "火焰最大承受", &format!("{:.0}", sh.max_hit_fire), EMBER_ORANGE, "");
            render_attr_row(ui, "冰冷最大承受", &format!("{:.0}", sh.max_hit_cold), ARCANE_CYAN, "");
            render_attr_row(ui, "閃電最大承受", &format!("{:.0}", sh.max_hit_lightning), EMBER_GOLD, "");
            render_attr_row(ui, "腐蝕最大承受", &format!("{:.0}", sh.max_hit_erosion), RARITY_PRECIOUS, "");
        });

        // 9. 其他
        render_section(ui, "其他", &|ui| {
            render_attr_row(ui, "移動速度加成", &format!("{:+.1}%", sh.move_speed_total_pct), TEXT_LIGHT, "");
            render_attr_row(ui, "移動速度 (增加)", &format!("{:+.1}%", sh.move_speed_inc_pct), TEXT_MUTED, "");
            render_attr_row(ui, "移動速度 (額外)", &format!("{:+.1}%", sh.move_speed_more_pct), TEXT_MUTED, "");
            render_attr_row(ui, "移動速度 (米/秒)", &format!("{:.2} 米/秒", sh.move_speed_mps), ARCANE_CYAN, "");
        });

        // 10. 敵人 Debuff
        render_section(ui, "敵人 Debuff", &|ui| {
            if sh.enemy_debuffs.is_empty() {
                render_attr_row(ui, "狀態", "當前無 Debuff", TEXT_MUTED, "");
            } else {
                for (i, d_str) in sh.enemy_debuffs.iter().enumerate() {
                    render_attr_row(ui, &format!("Debuff #{}", i + 1), d_str, EMBER_ORANGE, "");
                }
            }
        });
    }

    /// 91TOB 風格互動式計算面板：頂部技能與首領抗性切換 + 金色 DPS 總覽卡 + 可點擊展開的 8 大乘區來源樹
    fn ui_right_formula_view(&mut self, ui: &mut egui::Ui, diff: &BuildDiff) {
        let res = &diff.sandbox_result;
        let b = &res.buckets;

        // 1. Top Skill & Boss Resistance interactive selector bar (91TOB style)
        egui::Frame::none()
            .fill(BG_INNER_CARD)
            .stroke(egui::Stroke::new(1.0_f32, STEEL_DARK))
            .rounding(egui::Rounding::same(6.0))
            .inner_margin(egui::Margin::same(8.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.weak("計算技能:");
                    ui.colored_label(
                        EMBER_GOLD,
                        egui::RichText::new(format!(
                            "{} (Lv.{})",
                            self.sandbox_bd.main_skill.name, self.sandbox_bd.main_skill.level
                        ))
                        .strong(),
                    );
                });
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.weak("敵人抗性:");
                    ui.add(
                        egui::DragValue::new(&mut self.sandbox_bd.baseline.enemy_resistance_pct)
                            .speed(1.0)
                            .range(-50.0..=90.0)
                            .suffix("%"),
                    );
                    for (lbl, val) in [("木樁 0%", 0.0_f64), ("刻7 40%", 40.0), ("刻8 60%", 60.0)] {
                        let cur = (self.sandbox_bd.baseline.enemy_resistance_pct - val).abs() < 0.1;
                        if ui.selectable_label(cur, lbl).clicked() {
                            self.sandbox_bd.baseline.enemy_resistance_pct = val;
                        }
                    }
                });
            });

        ui.add_space(6.0);

        // 2. Dark Gold DPS Hero Summary Card (91TOB style)
        egui::Frame::none()
            .fill(egui::Color32::from_rgb(20, 24, 34))
            .stroke(egui::Stroke::new(1.4_f32, BRONZE_BORDER))
            .rounding(egui::Rounding::same(6.0))
            .inner_margin(egui::Margin::same(10.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.weak("估算面板 DPS");
                        ui.colored_label(
                            EMBER_GOLD,
                            egui::RichText::new(format_dps_human(res.estimated_dps))
                                .size(24.0)
                                .strong(),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let col = if diff.delta_pct > 0.05 {
                            GREEN_UP
                        } else if diff.delta_pct < -0.05 {
                            RED_DOWN
                        } else {
                            TEXT_MUTED
                        };
                        ui.colored_label(
                            col,
                            egui::RichText::new(format!("{:+.2}%", diff.delta_pct))
                                .size(13.5)
                                .strong(),
                        );
                    });
                });
                ui.colored_label(
                    TEXT_MUTED,
                    format!(
                        "單次均傷 {:.1}  /  攻施速度 {:.2}/s  /  有效詞綴 {} 條",
                        res.avg_hit, b.effective_speed, res.active_affix_count
                    ),
                );
            });

        ui.add_space(6.0);

        // 3. 91TOB-style Interactive Collapsible Multiplier Tree
        let render_bucket_node = |ui: &mut egui::Ui,
                                  id: &str,
                                  title: &str,
                                  val_str: String,
                                  val_col: egui::Color32,
                                  delta_pct: f64,
                                  base_lines: &[(&str, String)],
                                  sources: &[BucketSourceItem]| {
            egui::Frame::none()
                .fill(BG_INNER_CARD)
                .stroke(egui::Stroke::new(1.0_f32, STEEL_DARK))
                .rounding(egui::Rounding::same(5.0))
                .inner_margin(egui::Margin::symmetric(8.0, 4.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let delta_txt = if delta_pct.abs() > 0.05 {
                        format!(" ({:+.1}%)", delta_pct)
                    } else {
                        String::new()
                    };
                    let header = egui::RichText::new(format!(
                        "{}   {}   {}",
                        title, val_str, delta_txt
                    ))
                    .color(val_col)
                    .strong();
                    egui::CollapsingHeader::new(header)
                        .id_salt(id)
                        .default_open(false)
                        .show(ui, |ui| {
                            for (k, v) in base_lines {
                                ui.horizontal(|ui| {
                                    ui.colored_label(TEXT_MUTED, format!("├ {}", k));
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        ui.colored_label(TEXT_LIGHT, v);
                                    });
                                });
                            }
                            if sources.is_empty() {
                                ui.weak("└ （目前無額外裝備/輔助/詞綴來源）");
                            } else {
                                for item in sources {
                                    ui.horizontal(|ui| {
                                        ui.colored_label(ARCANE_CYAN, format!("├ [{}]", item.source));
                                        let det_w = (ui.available_width() - 80.0).max(60.0);
                                        ui.add_sized(
                                            [det_w, 16.0],
                                            egui::Label::new(
                                                egui::RichText::new(&item.detail).color(TEXT_MUTED).size(11.0),
                                            )
                                            .truncate(),
                                        );
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            ui.colored_label(val_col, egui::RichText::new(&item.value_text).size(11.0));
                                        });
                                    });
                                }
                            }
                        });
                });
            ui.add_space(4.0);
        };

        render_bucket_node(
            ui,
            "calc_node_flat",
            "1. 點傷 (Flat)",
            format!("{:.1}", b.base_flat_avg),
            EMBER_ORANGE,
            diff.flat_delta_pct,
            &[
                ("技能基礎均傷", format!("{:.1}", b.skill_flat_avg)),
                (
                    "附加點傷 × 效用",
                    format!(
                        "{:.1} (效用 {:.0}%)",
                        b.added_flat_avg,
                        self.sandbox_bd.main_skill.added_damage_effectiveness * 100.0
                    ),
                ),
            ],
            &res.sources.flat,
        );

        render_bucket_node(
            ui,
            "calc_node_inc",
            "2. 傷害加成 (Inc)",
            format!("×{:.3} (+{:.0}%)", b.increased_factor, b.total_inc_pct),
            GREEN_UP,
            diff.inc_delta_pct,
            &[("基礎 Inc", format!("+{:.0}%", self.sandbox_bd.baseline.increased_damage_pct))],
            &res.sources.inc,
        );

        render_bucket_node(
            ui,
            "calc_node_more",
            "3. 額外傷害 (More)",
            format!("×{:.3}", b.more_factor),
            ARCANE_CYAN,
            diff.more_delta_pct,
            &[("疊乘總倍率", format!("×{:.3}", b.more_factor))],
            &res.sources.more,
        );

        render_bucket_node(
            ui,
            "calc_node_taken",
            "4. 敵人承受 (Taken)",
            format!("×{:.3} (+{:.0}%)", b.taken_factor, b.total_taken_pct),
            RARITY_PRECIOUS,
            diff.taken_delta_pct,
            &[("基礎承傷", format!("+{:.0}%", self.sandbox_bd.baseline.taken_damage_pct))],
            &res.sources.taken,
        );

        render_bucket_node(
            ui,
            "calc_node_crit",
            "5. 暴擊期望 (Crit)",
            format!("×{:.3}", b.crit_factor),
            EMBER_GOLD,
            diff.crit_delta_pct,
            &[
                ("有效暴擊率", format!("{:.1}%", b.effective_crit_chance_pct)),
                ("有效暴擊傷害", format!("{:.0}%", b.effective_crit_damage_pct)),
            ],
            &res.sources.crit,
        );

        render_bucket_node(
            ui,
            "calc_node_dbl",
            "6. 雙倍傷害 (Double)",
            format!("×{:.3} ({:.0}%)", b.double_damage_factor, b.double_damage_chance_pct),
            EMBER_GOLD,
            diff.double_dmg_delta_pct,
            &[("雙倍傷害機率", format!("{:.1}%", b.double_damage_chance_pct))],
            &res.sources.double_dmg,
        );

        render_bucket_node(
            ui,
            "calc_node_res",
            "7. 抗性與穿透 (Res)",
            format!("×{:.3}", b.resistance_factor),
            ARCANE_BLUE,
            diff.res_delta_pct,
            &[
                ("敵人基礎抗性", format!("{:.0}%", self.sandbox_bd.baseline.enemy_resistance_pct)),
                ("總抗性穿透", format!("-{:.1}%", b.total_penetration_pct)),
                ("敵人有效抗性", format!("{:.1}%", b.effective_enemy_res_pct)),
            ],
            &res.sources.penetration,
        );

        render_bucket_node(
            ui,
            "calc_node_spd",
            "8. 攻 / 施速 (Speed)",
            format!("{:.2} /s", b.effective_speed),
            ARCANE_CYAN,
            diff.speed_delta_pct,
            &[
                ("技能基礎速度", format!("{:.2} /s", self.sandbox_bd.main_skill.base_speed)),
                ("速度加成 (Inc)", format!("+{:.1}%", b.total_speed_inc_pct)),
                ("額外速度 (More)", format!("×{:.3}", b.speed_more_factor)),
            ],
            &res.sources.speed,
        );

        // 4. Diagnostics: Unverified / Unparsed modifiers (91TOB style red badge)
        if !res.unverified_notes.is_empty() {
            egui::Frame::none()
                .fill(egui::Color32::from_rgb(38, 20, 24))
                .stroke(egui::Stroke::new(1.0_f32, RED_DOWN.gamma_multiply(0.75)))
                .rounding(egui::Rounding::same(5.0))
                .inner_margin(egui::Margin::symmetric(8.0, 4.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    egui::CollapsingHeader::new(
                        egui::RichText::new(format!("⚠ 未生效 / 未驗證詞條 ({} 項)", res.unverified_count))
                            .color(RED_DOWN)
                            .strong(),
                    )
                    .id_salt("calc_unverified_node")
                    .show(ui, |ui| {
                        for n in &res.unverified_notes {
                            ui.colored_label(RARITY_RARE, format!("• {}", n));
                        }
                    });
                });
            ui.add_space(6.0);
        }

        // 5. Quick baseline snapshot button inside 計算 tab
        if ui
            .button("📌 鎖定當前為對比基準快照")
            .clicked()
        {
            self.baseline_bd = self.sandbox_bd.clone();
            self.trigger_recalculate_now();
            self.status_message = "已鎖定當前計算結果為初版基準快照並寫入本地暫存。".to_string();
        }
    }

    fn ui_right_conditions_view(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.colored_label(TEXT_MUTED, "即時切換戰鬥條件狀態（自動重算 DPS）");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("↩ 恢復全部預設").clicked() {
                    self.sandbox_bd.conditions = default_conditions();
                    self.status_message = "已將所有條件恢復為預設狀態。".to_string();
                }
            });
        });
        ui.add_space(4.0);

        for cond in &mut self.sandbox_bd.conditions {
            let border = if cond.enabled { EMBER_ORANGE } else { STEEL_DARK };
            egui::Frame::none()
                .fill(BG_INNER_CARD)
                .stroke(egui::Stroke::new(if cond.enabled { 1.4_f32 } else { 1.0_f32 }, border))
                .rounding(egui::Rounding::same(6.0))
                .inner_margin(egui::Margin::same(6.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut cond.enabled, egui::RichText::new(&cond.name).strong());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let (pill_txt, pill_col) = if cond.enabled {
                                ("已生效", GREEN_UP)
                            } else {
                                ("未啟用", TEXT_MUTED)
                            };
                            ui.colored_label(pill_col, egui::RichText::new(pill_txt).size(10.5));
                        });
                    });
                    ui.horizontal(|ui| {
                        ui.weak("詞條:");
                        ui.text_edit_singleline(&mut cond.raw_text);
                    });
                });
            ui.add_space(4.0);
        }
    }

    /// 右側「分析」頁籤：僅當已連接 AI 模型時解鎖 AI 分析；未連接時覆蓋半透明遮罩顯示無法使用
    fn ui_right_analysis_full(&mut self, ui: &mut egui::Ui, diff: &BuildDiff) {
        let ai_connected = self.llm_config.is_connected();
        let start_pos = ui.cursor().min;

        let inner_resp = ui.add_enabled_ui(ai_connected, |ui| {
            // 1. AI Deep Analysis Card
            egui::Frame::none()
                .fill(BG_INNER_CARD)
                .stroke(egui::Stroke::new(1.2_f32, if ai_connected { ARCANE_CYAN } else { STEEL_DARK }))
                .rounding(egui::Rounding::same(6.0))
                .inner_margin(egui::Margin::same(8.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.colored_label(
                            ARCANE_CYAN,
                            egui::RichText::new(format!(
                                "🤖 AI 構築深度診斷（{} · {}）",
                                self.llm_config.provider.label(),
                                self.llm_config.model
                            ))
                            .strong(),
                        );
                    });
                    ui.add_space(4.0);
                    let btn_label = if self.ai_analysis_running {
                        "⏳ AI 分析中，請稍候..."
                    } else {
                        "✨ 開始 AI 分析當前構築"
                    };
                    if ui
                        .add_enabled(!self.ai_analysis_running && ai_connected, egui::Button::new(btn_label))
                        .clicked()
                    {
                        self.ai_analysis_running = true;
                        self.ai_analysis_result = "正在向 AI 傳送當前構築數據並等待分析結果...".to_string();
                        let cfg = self.llm_config.clone();
                        let tx = self.ai_analysis_tx.clone();
                        let ctx_clone = ui.ctx().clone();
                        let b = &diff.sandbox_result.buckets;
                        let summary = format!(
                            "英雄: {} ({})\n主技能: {} Lv.{}\n當前 DPS: {:.2} (單次均傷 {:.1}, 速度 {:.2}/s)\n\
                            8大乘區: 點傷 {:.1}, Inc +{:.0}%, More ×{:.2}, Taken +{:.0}%, 暴擊 {:.1}%/{:.0}%, 雙倍 {:.0}%, 有效敵抗 {:.1}%\n\
                            生存: 生命 {:.0}, 護盾 {:.0}, 護甲 {:.0}, 物理 EHP {:.0}\n\
                            輔助技能: {:?}\n\
                            邊際收益 Top 3: {:?}",
                            self.sandbox_bd.hero.hero_name,
                            self.sandbox_bd.hero.trait_name,
                            self.sandbox_bd.main_skill.name,
                            self.sandbox_bd.main_skill.level,
                            diff.sandbox_dps,
                            diff.sandbox_result.avg_hit,
                            b.effective_speed,
                            b.base_flat_avg,
                            b.total_inc_pct,
                            b.more_factor,
                            b.total_taken_pct,
                            b.effective_crit_chance_pct,
                            b.effective_crit_damage_pct,
                            b.double_damage_chance_pct,
                            b.effective_enemy_res_pct,
                            self.sandbox_bd.defense.max_life,
                            self.sandbox_bd.defense.max_energy_shield,
                            self.sandbox_bd.defense.armor,
                            diff.sandbox_result.survival.ehp_phys,
                            self.sandbox_bd.main_skill.support_names,
                            self.cached_gains
                                .iter()
                                .take(3)
                                .map(|g| format!("{} (+{:.1}%)", g.label, g.delta_pct))
                                .collect::<Vec<_>>()
                        );
                        std::thread::spawn(move || {
                            let res = analyze_build_with_llm(&cfg, &summary);
                            let _ = tx.send(res);
                            ctx_clone.request_repaint();
                        });
                    }
                    if !self.ai_analysis_result.is_empty() {
                        ui.add_space(6.0);
                        ui.label(&self.ai_analysis_result);
                    }
                });

            ui.add_space(8.0);
            ui.colored_label(EMBER_GOLD, egui::RichText::new("📊 邊際收益排行（Top 排序）").strong());
            ui.add_space(4.0);

            let gains = self.cached_gains.clone();
            let max_pct = gains.first().map(|g| g.delta_pct.max(1.0)).unwrap_or(1.0);
            for (idx, g) in gains.iter().enumerate() {
                egui::Frame::none()
                    .fill(BG_INNER_CARD)
                    .stroke(egui::Stroke::new(1.0_f32, STEEL_DARK))
                    .rounding(egui::Rounding::same(6.0))
                    .inner_margin(egui::Margin::same(6.0))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.strong(format!("#{} {}", idx + 1, g.label));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button("➕ 加入").clicked() {
                                    if !self.sandbox_bd.custom_mods_text.is_empty() {
                                        self.sandbox_bd.custom_mods_text.push('\n');
                                    }
                                    self.sandbox_bd.custom_mods_text.push_str(&g.mod_text);
                                    self.status_message = format!("已加入自訂詞條：{}", g.mod_text);
                                }
                                ui.colored_label(EMBER_ORANGE, format!("+{:.2}%", g.delta_pct));
                            });
                        });
                        paint_gradient_bar(ui, (g.delta_pct / max_pct) as f32, EMBER_ORANGE, EMBER_GOLD, 6.0);
                    });
                ui.add_space(4.0);
            }
        });

        // Frosted Dark Overlay Mask when AI is NOT connected (matching 91TOB locked-analysis UX!)
        if !ai_connected {
            let mask_rect = egui::Rect::from_min_max(
                start_pos,
                egui::pos2(
                    inner_resp.response.rect.right(),
                    inner_resp.response.rect.bottom().max(start_pos.y + 300.0),
                ),
            );
            ui.painter().rect_filled(
                mask_rect,
                egui::Rounding::same(8.0),
                egui::Color32::from_rgba_unmultiplied(10, 14, 22, 215),
            );
            ui.painter().rect_stroke(
                mask_rect,
                egui::Rounding::same(8.0),
                egui::Stroke::new(1.2_f32, BRONZE_BORDER.gamma_multiply(0.7)),
            );

            let card_rect = egui::Rect::from_center_size(
                egui::pos2(mask_rect.center().x, mask_rect.top() + 140.0),
                egui::vec2((mask_rect.width() - 32.0).clamp(220.0, 320.0), 156.0),
            );
            let mut overlay_ui = ui.new_child(egui::UiBuilder::new().max_rect(card_rect));
            egui::Frame::none()
                .fill(egui::Color32::from_rgb(18, 24, 36))
                .stroke(egui::Stroke::new(1.5_f32, BRONZE_BORDER))
                .rounding(egui::Rounding::same(8.0))
                .inner_margin(egui::Margin::same(14.0))
                .show(&mut overlay_ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.colored_label(
                            EMBER_GOLD,
                            egui::RichText::new("🔒 AI 分析功能尚未啟用").size(15.0).strong(),
                        );
                        ui.add_space(6.0);
                        ui.colored_label(
                            TEXT_MUTED,
                            "目前尚未連接 AI 模型，無法使用 AI 分析。\n請前往「⚙ 設定」填入 API Key（Gemini / OpenAI / DeepSeek）或本地 Ollama。",
                        );
                        ui.add_space(10.0);
                        let go_btn = egui::Button::new(
                            egui::RichText::new("⚙ 前往設定連接 AI")
                                .color(TEXT_LIGHT)
                                .strong(),
                        )
                        .fill(egui::Color32::from_rgb(28, 66, 92))
                        .stroke(egui::Stroke::new(1.3_f32, ARCANE_CYAN))
                        .rounding(egui::Rounding::same(6.0));
                        if ui.add(go_btn).clicked() {
                            self.nav_page = NavPage::Settings;
                        }
                    });
                });
        }
    }

    /// 放大 50% 的浮動彈窗系統 ＋ 點擊彈窗外部或按 Esc 立即關閉！
    fn render_active_modal(&mut self, ctx: &egui::Context) {
        if self.active_modal == ActiveModal::None {
            return;
        }

        // Esc key closes modal immediately
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.active_modal = ActiveModal::None;
            return;
        }

        let screen = ctx.screen_rect();
        let mut close = false;

        // Translucent click-outside backdrop (Order::Middle; modal sits on Order::Foreground)
        egui::Area::new(egui::Id::new("modal_click_outside_backdrop"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (rect, resp) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
                ui.painter().rect_filled(
                    rect,
                    egui::Rounding::ZERO,
                    egui::Color32::from_rgba_unmultiplied(6, 9, 15, 165),
                );
                if resp.clicked() {
                    close = true;
                }
            });

        let max_modal_w = (screen.width() - 80.0).max(620.0);
        let max_modal_h = (screen.height() - 80.0).max(460.0);

        match self.active_modal.clone() {
            ActiveModal::None => {}
            ActiveModal::HeroPicker => {
                let win_w = 880.0_f32.min(max_modal_w);
                egui::Window::new("🧙 英雄與特性選擇（點擊英雄頭像立即切換 · 點擊外部關閉）")
                    .order(egui::Order::Foreground)
                    .collapsible(false)
                    .resizable(true)
                    .default_width(win_w)
                    .max_height(max_modal_h)
                    .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ctx, |ui| {
                        ui.horizontal(|ui| {
                            ui.label("🔍 搜尋英雄或特性:");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.hero_search)
                                    .hint_text("例如：雷恩、吉瑪、賽琪、冰火...")
                                    .desired_width(260.0),
                            );
                            if !self.hero_search.is_empty() && ui.small_button("清除").clicked() {
                                self.hero_search.clear();
                            }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.button("✖ 關閉").clicked() {
                                    close = true;
                                }
                            });
                        });
                        ui.add_space(6.0);

                        let q = self.hero_search.trim().to_lowercase();
                        let filtered: Vec<_> = HERO_PRESETS
                            .iter()
                            .filter(|h| {
                                q.is_empty()
                                    || h.hero_name.to_lowercase().contains(&q)
                                    || h.trait_name.to_lowercase().contains(&q)
                                    || h.short_label.to_lowercase().contains(&q)
                            })
                            .collect();

                        egui::ScrollArea::vertical()
                            .id_salt("hero_picker_big_scroll")
                            .max_height((max_modal_h - 190.0).max(240.0))
                            .show(ui, |ui| {
                                egui::Grid::new("hero_picker_big_grid")
                                    .spacing([10.0, 10.0])
                                    .show(ui, |ui| {
                                        for (i, preset) in filtered.iter().enumerate() {
                                            let selected = self.sandbox_bd.hero.hero_name
                                                == preset.hero_name
                                                && self.sandbox_bd.hero.trait_name
                                                    == preset.trait_name;
                                            let (rect, r) = ui.allocate_exact_size(
                                                egui::vec2(106.0, 132.0),
                                                egui::Sense::click(),
                                            );
                                            let hovered = r.hovered();
                                            ui.painter().rect(
                                                rect,
                                                egui::Rounding::same(6.0),
                                                BG_INNER_CARD,
                                                egui::Stroke::new(
                                                    if selected { 2.2_f32 } else { 1.2_f32 },
                                                    if selected {
                                                        EMBER_ORANGE
                                                    } else if hovered {
                                                        ARCANE_CYAN
                                                    } else {
                                                        STEEL_BORDER
                                                    },
                                                ),
                                            );
                                            let img_rect = egui::Rect::from_min_size(
                                                egui::pos2(rect.left() + 4.0, rect.top() + 4.0),
                                                egui::vec2(98.0, 98.0),
                                            );
                                            if let Some(tex) =
                                                self.icon_cache.get_or_request(ctx, preset.icon_url)
                                            {
                                                paint_image_cover(ui, tex, img_rect, 4.0, 0.25);
                                            }
                                            ui.painter().text(
                                                egui::pos2(rect.center().x, rect.bottom() - 20.0),
                                                egui::Align2::CENTER_CENTER,
                                                preset.hero_name,
                                                egui::FontId::proportional(10.5),
                                                if selected { EMBER_GOLD } else { TEXT_LIGHT },
                                            );
                                            ui.painter().text(
                                                egui::pos2(rect.center().x, rect.bottom() - 8.0),
                                                egui::Align2::CENTER_CENTER,
                                                preset.trait_name,
                                                egui::FontId::proportional(10.0),
                                                TEXT_MUTED,
                                            );
                                            if r.clicked() {
                                                self.sandbox_bd.hero.hero_name =
                                                    preset.hero_name.to_string();
                                                self.sandbox_bd.hero.trait_name =
                                                    preset.trait_name.to_string();
                                                self.sandbox_bd.hero.icon_url =
                                                    preset.icon_url.to_string();
                                                self.status_message = format!(
                                                    "已選擇英雄：{} · {}",
                                                    preset.hero_name, preset.trait_name
                                                );
                                                close = true;
                                            }
                                            if (i + 1) % 7 == 0 {
                                                ui.end_row();
                                            }
                                        }
                                    });
                            });

                        ui.separator();
                        ui.label("英雄特性附加詞條（選填，一行一條）：");
                        ui.add(
                            egui::TextEdit::multiline(&mut self.sandbox_bd.hero.trait_raw_text)
                                .desired_rows(3)
                                .desired_width(f32::INFINITY)
                                .hint_text("例如：額外 +20% 火焰傷害"),
                        );
                    });
            }
            ActiveModal::MemoryEditor(mem_idx) => {
                let win_w = 920.0_f32.min(max_modal_w);
                let is_lv1_extra = mem_idx == 3;
                let extra_grant = self.sandbox_bd.hero.lv1_extra_slot_grant();
                if is_lv1_extra && extra_grant.is_none() {
                    close = true;
                }
                let hero_name_cur = self.sandbox_bd.hero.hero_name.clone();
                let trait_name_cur = self.sandbox_bd.hero.trait_name.clone();
                let conflict_slot = if !is_lv1_extra {
                    self.sandbox_bd.hero.revival_conflict_slot(mem_idx)
                } else {
                    None
                };

                // Ensure Lv.1 extra slot struct exists when editing mem_idx == 3
                if is_lv1_extra {
                    if let Some(g) = extra_grant {
                        let slot = self.sandbox_bd.hero.lv1_extra_memory.get_or_insert_with(|| {
                            HeroMemorySlot {
                                level: g.kind.level(),
                                slot_label: format!("Lv.1 額外追憶 · {}", g.kind.label_zh()),
                                name: String::new(),
                                enabled: true,
                                raw_text: String::new(),
                                enhance_level: g.max_enhance_level,
                                profit_loss_active: false,
                                base_stat_idx: 0,
                                revival_idx: 0,
                                fixed_affixes: [(0, 0.0), (0, 0.0)],
                                random_affixes: [(0, 0.0), (0, 0.0)],
                            }
                        });
                        slot.level = g.kind.level();
                        slot.slot_label = format!("Lv.1 額外追憶 · {}", g.kind.label_zh());
                        if slot.enhance_level > g.max_enhance_level {
                            slot.enhance_level = g.max_enhance_level;
                        }
                        slot.profit_loss_active = false;
                        slot.revival_idx = 0;
                    }
                }

                let (level, slot_label) = if is_lv1_extra {
                    if let Some(g) = extra_grant {
                        (g.kind.level(), format!("Lv.1 額外追憶 · {}", g.kind.label_zh()))
                    } else {
                        (45, "Lv.1 額外追憶".to_string())
                    }
                } else {
                    self.sandbox_bd
                        .hero
                        .memories
                        .get(mem_idx)
                        .map(|m| (m.level, m.slot_label.clone()))
                        .unwrap_or((45, "本源的追憶 (Lv.45)".to_string()))
                };

                let mut clear_other_revival: Option<usize> = None;
                let mut clear_lv1_extra = false;

                egui::Window::new(format!("✨ 構建追憶 · {}（點外部關閉）", slot_label))
                    .order(egui::Order::Foreground)
                    .collapsible(false)
                    .resizable(true)
                    .default_width(win_w)
                    .max_height(max_modal_h)
                    .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ctx, |ui| {
                        let mem_opt = if is_lv1_extra {
                            self.sandbox_bd.hero.lv1_extra_memory.as_mut()
                        } else {
                            self.sandbox_bd.hero.memories.get_mut(mem_idx)
                        };
                        if let Some(mem) = mem_opt {
                            let base_opts = memory_base_options(level);
                            if mem.base_stat_idx >= base_opts.len() {
                                mem.base_stat_idx = 0;
                            }
                            if mem.revival_idx >= TLIDB_REVIVAL_AFFIXES.len() {
                                mem.revival_idx = 0;
                            }
                            let min_enh: u32 = if is_lv1_extra { 10 } else { 20 };
                            let max_enh: u32 = if is_lv1_extra {
                                extra_grant.map(|g| g.max_enhance_level).unwrap_or(40)
                            } else {
                                50
                            };
                            mem.enhance_level = mem.enhance_level.clamp(min_enh, max_enh);
                            let penalty_pct = if is_lv1_extra {
                                extra_grant.map(|g| g.penalty_pct).unwrap_or(0.0)
                            } else {
                                0.0
                            };

                            let (rarity_name, trait_bonus, _) = memory_enhance_meta(mem.enhance_level);
                            let (_, _, rarity_col) = memory_quality_colors(mem.enhance_level);
                            let icon_key = memory_icon_for_level(level);

                            let mut changed = false;
                            ui.columns(2, |cols| {
                                // LEFT COLUMN: 91TOB-style Hero Memory Form
                                cols[0].horizontal(|ui| {
                                    paint_91tob_memory_slot(
                                        ui,
                                        &mut self.icon_cache,
                                        28.0,
                                        icon_key,
                                        mem.enhance_level,
                                        true,
                                        true,
                                        mem.enabled,
                                        !is_lv1_extra && mem.revival_idx > 0,
                                        false,
                                    );
                                    if ui.checkbox(&mut mem.enabled, "啟用此追憶").changed() {
                                        changed = true;
                                    }
                                    ui.colored_label(
                                        rarity_col,
                                        egui::RichText::new(format!("{} · 特性 +{}", rarity_name, trait_bonus)).strong(),
                                    );
                                });
                                if let Some(g) = extra_grant.filter(|_| is_lv1_extra) {
                                    cols[0].colored_label(
                                        ARCANE_CYAN,
                                        egui::RichText::new(format!(
                                            "🌙 Lv.1 額外槽位規則：限 {}｜基礎與隨機詞綴 {:.0}%（固有詞綴不受影響）",
                                            g.max_quality_label(),
                                            g.penalty_pct
                                        ))
                                        .size(10.5),
                                    );
                                }
                                cols[0].add_space(4.0);

                                // 1. 基礎屬性 (1 of 5 real base stats)
                                cols[0].horizontal(|ui| {
                                    ui.strong("基礎屬性:");
                                    let cur_base = format_memory_base_stat_scaled(
                                        level,
                                        mem.base_stat_idx,
                                        mem.enhance_level,
                                        mem.profit_loss_active,
                                        penalty_pct,
                                    );
                                    egui::ComboBox::from_id_salt("mem_base_stat_combo")
                                        .selected_text(cur_base)
                                        .width(230.0)
                                        .show_ui(ui, |ui| {
                                            for (i, opt) in base_opts.iter().enumerate() {
                                                let preview = format_memory_base_stat_scaled(
                                                    level,
                                                    i,
                                                    mem.enhance_level,
                                                    mem.profit_loss_active,
                                                    penalty_pct,
                                                );
                                                if ui
                                                    .selectable_value(
                                                        &mut mem.base_stat_idx,
                                                        i,
                                                        format!("{} ({})", preview, opt.label),
                                                    )
                                                    .clicked()
                                                {
                                                    changed = true;
                                                }
                                            }
                                        });
                                });

                                // 2. 強化等級 (20/30/40/50, or 10..=max for Lv.1 extra slot)
                                cols[0].horizontal(|ui| {
                                    ui.strong("強化等級:");
                                    if ui
                                        .add(egui::Slider::new(&mut mem.enhance_level, min_enh..=max_enh))
                                        .changed()
                                    {
                                        changed = true;
                                    }
                                });
                                cols[0].horizontal(|ui| {
                                    ui.weak("快捷等級:");
                                    let presets: &[u32] = if is_lv1_extra {
                                        &[10, 20, 30, 40, 50]
                                    } else {
                                        &[20, 30, 40, 50]
                                    };
                                    for &lv in presets {
                                        if lv <= max_enh
                                            && ui
                                                .selectable_label(mem.enhance_level == lv, format!("Lv.{}", lv))
                                                .clicked()
                                        {
                                            mem.enhance_level = lv;
                                            changed = true;
                                        }
                                    }
                                });

                                // 3. 盈虧開關 (only for normal 3 slots, omitted on Lv.1 extra slot like 91TOB)
                                if !is_lv1_extra {
                                    if cols[0]
                                        .checkbox(
                                            &mut mem.profit_loss_active,
                                            "盈虧修正（只修正當前追憶基礎屬性 +30%）",
                                        )
                                        .changed()
                                    {
                                        changed = true;
                                    }

                                    cols[0].separator();

                                    // 4. 復甦詞綴 (0/1, strictly 1 across all 3 normal slots!)
                                    if let Some(other_idx) = conflict_slot {
                                        let other_lbl = ["Lv.45 本源", "Lv.60 守己", "Lv.75 奮進"][other_idx];
                                        egui::Frame::none()
                                            .fill(egui::Color32::from_rgb(36, 26, 20))
                                            .stroke(egui::Stroke::new(1.0, EMBER_ORANGE.gamma_multiply(0.7)))
                                            .rounding(egui::Rounding::same(4.0))
                                            .inner_margin(egui::Margin::same(6.0))
                                            .show(&mut cols[0], |ui| {
                                                ui.colored_label(
                                                    EMBER_GOLD,
                                                    egui::RichText::new(format!(
                                                        "🌙 「{}」已選擇復甦詞綴（角色最多僅能安裝 1 枚已復甦追憶）",
                                                        other_lbl
                                                    ))
                                                    .size(10.5),
                                                );
                                                if ui
                                                    .small_button("🔄 清除他槽復甦詞並改用此槽")
                                                    .clicked()
                                                {
                                                    clear_other_revival = Some(other_idx);
                                                }
                                            });
                                    } else {
                                        let avail_indices =
                                            available_revival_indices(&hero_name_cur, &trait_name_cur);
                                        let cur_rev = get_revival_affix(mem.revival_idx);
                                        cols[0].horizontal(|ui| {
                                            ui.strong("🌙 復甦詞綴:");
                                            ui.add(
                                                egui::TextEdit::singleline(&mut self.memory_revival_search)
                                                    .hint_text("搜尋復甦詞 / 人造月亮 / 專屬...")
                                                    .desired_width(195.0),
                                            );
                                            if !self.memory_revival_search.is_empty()
                                                && ui.small_button("✕").clicked()
                                            {
                                                self.memory_revival_search.clear();
                                            }
                                        });
                                        let rev_q = self.memory_revival_search.trim().to_lowercase();
                                        let selected_rev_text = if cur_rev.tier.is_empty() {
                                            cur_rev.title.to_string()
                                        } else {
                                            format!("[{}] {}", cur_rev.tier, cur_rev.title)
                                        };
                                        egui::ComboBox::from_id_salt("mem_revival_combo")
                                            .selected_text(selected_rev_text)
                                            .width(cols[0].available_width().clamp(240.0, 410.0))
                                            .show_ui(&mut cols[0], |ui| {
                                                for idx in avail_indices {
                                                    let aff = get_revival_affix(idx);
                                                    if !rev_q.is_empty()
                                                        && idx != 0
                                                        && !aff.title.to_lowercase().contains(&rev_q)
                                                        && !aff.description.to_lowercase().contains(&rev_q)
                                                        && !aff.tier.to_lowercase().contains(&rev_q)
                                                    {
                                                        continue;
                                                    }
                                                    let label = if aff.tier.is_empty() {
                                                        aff.title.to_string()
                                                    } else {
                                                        format!("[{}] {}", aff.tier, aff.title)
                                                    };
                                                    if ui
                                                        .selectable_value(&mut mem.revival_idx, idx, label)
                                                        .clicked()
                                                    {
                                                        changed = true;
                                                    }
                                                }
                                            });
                                        let cur_rev = get_revival_affix(mem.revival_idx);
                                        if cur_rev.id != "none" {
                                            cols[0].colored_label(
                                                revival_tier_color(cur_rev.tier),
                                                egui::RichText::new(cur_rev.description).size(10.5),
                                            );
                                        }
                                    }
                                }

                                cols[0].add_space(4.0);
                                // 5. 固有詞綴 (0/2)
                                let fixed_count = mem.fixed_affixes.iter().filter(|(i, _)| *i > 0).count();
                                cols[0].strong(format!("固有詞綴 ({}/2):", fixed_count));
                                for slot_i in 0..2 {
                                    let (mut idx, mut val) = mem.fixed_affixes[slot_i];
                                    if idx >= MEMORY_FIXED_AFFIXES.len() {
                                        idx = 0;
                                    }
                                    let opt = &MEMORY_FIXED_AFFIXES[idx];
                                    cols[0].horizontal(|ui| {
                                        egui::ComboBox::from_id_salt(format!("mem_fixed_{}", slot_i))
                                            .selected_text(opt.label)
                                            .width(210.0)
                                            .show_ui(ui, |ui| {
                                                for (i, o) in MEMORY_FIXED_AFFIXES.iter().enumerate() {
                                                    if ui.selectable_value(&mut idx, i, o.label).clicked() {
                                                        val = o.max_val;
                                                        changed = true;
                                                    }
                                                }
                                            });
                                        if idx > 0 {
                                            let o = &MEMORY_FIXED_AFFIXES[idx];
                                            if val < o.min_val || val > o.max_val {
                                                val = o.max_val;
                                            }
                                            ui.colored_label(EMBER_GOLD, "T0");
                                            if ui
                                                .add(egui::Slider::new(&mut val, o.min_val..=o.max_val).max_decimals(0))
                                                .changed()
                                            {
                                                changed = true;
                                            }
                                        }
                                    });
                                    mem.fixed_affixes[slot_i] = (idx, val);
                                }

                                cols[0].add_space(4.0);
                                // 6. 隨機詞綴 (0/2)
                                let rand_count = mem.random_affixes.iter().filter(|(i, _)| *i > 0).count();
                                cols[0].strong(format!("隨機詞綴 ({}/2):", rand_count));
                                for slot_i in 0..2 {
                                    let (mut idx, mut val) = mem.random_affixes[slot_i];
                                    if idx >= MEMORY_RANDOM_AFFIXES.len() {
                                        idx = 0;
                                    }
                                    let opt = &MEMORY_RANDOM_AFFIXES[idx];
                                    cols[0].horizontal(|ui| {
                                        egui::ComboBox::from_id_salt(format!("mem_rand_{}", slot_i))
                                            .selected_text(opt.label)
                                            .width(210.0)
                                            .show_ui(ui, |ui| {
                                                for (i, o) in MEMORY_RANDOM_AFFIXES.iter().enumerate() {
                                                    if ui.selectable_value(&mut idx, i, o.label).clicked() {
                                                        val = o.max_val;
                                                        changed = true;
                                                    }
                                                }
                                            });
                                        if idx > 0 {
                                            let o = &MEMORY_RANDOM_AFFIXES[idx];
                                            if val < o.min_val || val > o.max_val {
                                                val = o.max_val;
                                            }
                                            ui.colored_label(ARCANE_CYAN, "T0");
                                            if ui
                                                .add(egui::Slider::new(&mut val, o.min_val..=o.max_val).max_decimals(0))
                                                .changed()
                                            {
                                                changed = true;
                                            }
                                        }
                                    });
                                    mem.random_affixes[slot_i] = (idx, val);
                                }

                                // Rebuild live lines & sync raw_text when changed
                                let base_line = format_memory_base_stat_scaled(
                                    level,
                                    mem.base_stat_idx,
                                    mem.enhance_level,
                                    mem.profit_loss_active,
                                    penalty_pct,
                                );
                                let cur_rev = if is_lv1_extra {
                                    get_revival_affix(0)
                                } else {
                                    get_revival_affix(mem.revival_idx)
                                };
                                let mut fixed_lines = Vec::new();
                                for &(i, v) in &mem.fixed_affixes {
                                    if i > 0 && i < MEMORY_FIXED_AFFIXES.len() {
                                        fixed_lines.push(
                                            MEMORY_FIXED_AFFIXES[i]
                                                .template
                                                .replace("{v}", &format!("{:.0}", v)),
                                        );
                                    }
                                }
                                let rand_scale = (1.0 + penalty_pct / 100.0).max(0.0);
                                let mut rand_lines = Vec::new();
                                for &(i, v) in &mem.random_affixes {
                                    if i > 0 && i < MEMORY_RANDOM_AFFIXES.len() {
                                        let eff_v = (v * rand_scale).round();
                                        rand_lines.push(
                                            MEMORY_RANDOM_AFFIXES[i]
                                                .template
                                                .replace("{v}", &format!("{:.0}", eff_v)),
                                        );
                                    }
                                }

                                if changed {
                                    mem.name = format!("{}·{}", rarity_name, base_line);
                                    let mut all_lines = vec![base_line.clone()];
                                    if !cur_rev.calc_mod_text.is_empty() {
                                        all_lines.push(cur_rev.calc_mod_text.to_string());
                                    }
                                    all_lines.extend(fixed_lines.iter().cloned());
                                    all_lines.extend(rand_lines.iter().cloned());
                                    mem.raw_text = all_lines.join("\n");
                                }

                                // RIGHT COLUMN: 91TOB Live Memory Preview Card (with 56px 91TOB icon & crescent moon!)
                                egui::Frame::none()
                                    .fill(egui::Color32::from_rgb(0x16, 0x16, 0x1A))
                                    .stroke(egui::Stroke::new(1.8_f32, rarity_col))
                                    .rounding(egui::Rounding::same(8.0))
                                    .inner_margin(egui::Margin::same(12.0))
                                    .show(&mut cols[1], |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.horizontal(|ui| {
                                            paint_91tob_memory_slot(
                                                ui,
                                                &mut self.icon_cache,
                                                56.0,
                                                icon_key,
                                                mem.enhance_level,
                                                true,
                                                true,
                                                mem.enabled,
                                                cur_rev.id != "none",
                                                false,
                                            );
                                            ui.add_space(6.0);
                                            ui.vertical(|ui| {
                                                ui.colored_label(
                                                    rarity_col,
                                                    egui::RichText::new(&slot_label).size(14.5).strong(),
                                                );
                                                ui.add_space(4.0);
                                                ui.horizontal(|ui| {
                                                    egui::Frame::none()
                                                        .fill(egui::Color32::from_rgb(0x24, 0x28, 0x34))
                                                        .rounding(egui::Rounding::same(4.0))
                                                        .inner_margin(egui::Margin::symmetric(6.0, 2.0))
                                                        .show(ui, |ui| {
                                                            ui.colored_label(
                                                                TEXT_LIGHT,
                                                                egui::RichText::new(format!("強化 {}", mem.enhance_level))
                                                                    .size(11.0),
                                                            );
                                                        });
                                                    egui::Frame::none()
                                                        .fill(egui::Color32::from_rgb(0x4A, 0x26, 0x12))
                                                        .rounding(egui::Rounding::same(4.0))
                                                        .inner_margin(egui::Margin::symmetric(6.0, 2.0))
                                                        .show(ui, |ui| {
                                                            ui.colored_label(
                                                                EMBER_GOLD,
                                                                egui::RichText::new(format!("特性 +{}", trait_bonus))
                                                                    .size(11.0)
                                                                    .strong(),
                                                            );
                                                        });
                                                });
                                            });
                                        });
                                        ui.add_space(6.0);
                                        ui.separator();

                                        ui.weak("基礎屬性");
                                        let pl_tag = if mem.profit_loss_active {
                                            " (+30% 盈虧)"
                                        } else if penalty_pct.abs() > 0.01 {
                                            " (含額外槽位修正)"
                                        } else {
                                            ""
                                        };
                                        ui.colored_label(
                                            TEXT_LIGHT,
                                            egui::RichText::new(format!("• {}{}", base_line, pl_tag))
                                                .size(13.5)
                                                .strong(),
                                        );

                                        if cur_rev.id != "none" {
                                            ui.add_space(8.0);
                                            let t_col = revival_tier_color(cur_rev.tier);
                                            egui::Frame::none()
                                                .fill(egui::Color32::from_rgba_unmultiplied(255, 255, 255, 10))
                                                .stroke(egui::Stroke::new(1.0, t_col.gamma_multiply(0.55)))
                                                .rounding(egui::Rounding::same(5.0))
                                                .inner_margin(egui::Margin::same(7.0))
                                                .show(ui, |ui| {
                                                    ui.set_width(ui.available_width());
                                                    ui.horizontal(|ui| {
                                                        ui.colored_label(
                                                            t_col,
                                                            egui::RichText::new(format!("🌙 [{}] 復甦詞綴", cur_rev.tier))
                                                                .size(11.0)
                                                                .strong(),
                                                        );
                                                    });
                                                    ui.colored_label(
                                                        TEXT_LIGHT,
                                                        egui::RichText::new(cur_rev.description).size(11.0),
                                                    );
                                                });
                                        }

                                        ui.add_space(6.0);
                                        ui.weak(format!("固有詞綴 ({}/2)", fixed_lines.len()));
                                        if fixed_lines.is_empty() {
                                            ui.colored_label(TEXT_MUTED, "（尚未選擇固有詞綴）");
                                        } else {
                                            for l in &fixed_lines {
                                                ui.colored_label(EMBER_GOLD, format!("◆ [T0] {}", l));
                                            }
                                        }

                                        ui.add_space(6.0);
                                        ui.weak(format!("隨機詞綴 ({}/2)", rand_lines.len()));
                                        if rand_lines.is_empty() {
                                            ui.colored_label(TEXT_MUTED, "（尚未選擇隨機詞綴）");
                                        } else {
                                            for l in &rand_lines {
                                                ui.colored_label(ARCANE_CYAN, format!("◆ [T0] {}", l));
                                            }
                                        }

                                        ui.add_space(12.0);
                                        ui.separator();
                                        ui.horizontal(|ui| {
                                            let save_btn = egui::Button::new(
                                                egui::RichText::new("✔ 保存並套用追憶")
                                                    .color(egui::Color32::WHITE)
                                                    .strong(),
                                            )
                                            .fill(EMBER_ORANGE);
                                            if ui.add(save_btn).clicked() {
                                                mem.name = format!("{}·{}", rarity_name, base_line);
                                                let mut all_lines = vec![base_line.clone()];
                                                if !cur_rev.calc_mod_text.is_empty() {
                                                    all_lines.push(cur_rev.calc_mod_text.to_string());
                                                }
                                                all_lines.extend(fixed_lines.iter().cloned());
                                                all_lines.extend(rand_lines.iter().cloned());
                                                mem.raw_text = all_lines.join("\n");
                                                mem.enabled = true;
                                                close = true;
                                            }
                                            if ui.button("🗑 清空追憶").clicked() {
                                                if is_lv1_extra {
                                                    clear_lv1_extra = true;
                                                } else {
                                                    mem.name.clear();
                                                    mem.raw_text.clear();
                                                    mem.revival_idx = 0;
                                                    mem.fixed_affixes = [(0, 0.0), (0, 0.0)];
                                                    mem.random_affixes = [(0, 0.0), (0, 0.0)];
                                                    mem.profit_loss_active = false;
                                                }
                                            }
                                        });
                                    });
                            });
                        }
                    });

                if let Some(other_idx) = clear_other_revival {
                    if let Some(other) = self.sandbox_bd.hero.memories.get_mut(other_idx) {
                        other.revival_idx = 0;
                        // Rebuild other slot's raw_text without revival mod
                        let base_l = format_memory_base_stat_scaled(
                            other.level,
                            other.base_stat_idx,
                            other.enhance_level,
                            other.profit_loss_active,
                            0.0,
                        );
                        let mut lines = vec![base_l];
                        for &(i, v) in &other.fixed_affixes {
                            if i > 0 && i < MEMORY_FIXED_AFFIXES.len() {
                                lines.push(
                                    MEMORY_FIXED_AFFIXES[i]
                                        .template
                                        .replace("{v}", &format!("{:.0}", v)),
                                );
                            }
                        }
                        for &(i, v) in &other.random_affixes {
                            if i > 0 && i < MEMORY_RANDOM_AFFIXES.len() {
                                lines.push(
                                    MEMORY_RANDOM_AFFIXES[i]
                                        .template
                                        .replace("{v}", &format!("{:.0}", v)),
                                );
                            }
                        }
                        other.raw_text = lines.join("\n");
                    }
                    self.status_message = "已清除他槽復甦詞綴，現在可於此追憶選擇復甦詞綴。".to_string();
                }
                if clear_lv1_extra {
                    self.sandbox_bd.hero.lv1_extra_memory = None;
                    close = true;
                }
            }
            ActiveModal::SkillPicker(sref) => {
                let is_passive = matches!(sref, SkillSlotRef::Passive(_));
                let win_w = 960.0_f32.min(max_modal_w);
                let title = if is_passive {
                    "🛡 選擇被動 / 光環技能（編年史全 55 項 · 點擊立即套用）"
                } else {
                    "⚡ 選擇主動技能（編年史全 214 項 · 預設 Lv.20 自動計算）"
                };
                egui::Window::new(title)
                    .order(egui::Order::Foreground)
                    .collapsible(false)
                    .resizable(true)
                    .default_width(win_w)
                    .max_height(max_modal_h)
                    .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ctx, |ui| {
                        let cur_lv = self.get_skill_slot(sref).map(|s| s.level).unwrap_or(20);
                        let mut next_lv = cur_lv;

                        ui.horizontal_wrapped(|ui| {
                            ui.label("🔍 搜尋技能:");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.skill_search)
                                    .hint_text("輸入技能名稱或標籤...")
                                    .desired_width(220.0),
                            );
                            if !self.skill_search.is_empty() && ui.small_button("清除").clicked() {
                                self.skill_search.clear();
                            }
                            ui.separator();
                            ui.strong("技能等級:");
                            ui.spacing_mut().slider_width = 135.0;
                            ui.add(egui::Slider::new(&mut next_lv, 1..=30).text("級"));
                            for lv in [1u32, 20, 25, 30] {
                                if ui.selectable_label(next_lv == lv, format!("Lv.{}", lv)).clicked() {
                                    next_lv = lv;
                                }
                            }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.button("✖ 關閉").clicked() {
                                    close = true;
                                }
                                if ui.button("🗑 清空此槽").clicked() {
                                    if let Some(slot) = self.get_skill_slot_mut(sref) {
                                        slot.name.clear();
                                        slot.icon_url.clear();
                                        slot.passive_raw_text.clear();
                                    }
                                    if matches!(sref, SkillSlotRef::Active(0)) {
                                        self.sandbox_bd.sync_main_skill_from_active_slot0();
                                    }
                                    close = true;
                                }
                            });
                        });

                        if next_lv != cur_lv {
                            match sref {
                                SkillSlotRef::Active(i) => self.apply_active_skill_level(i, next_lv),
                                SkillSlotRef::Passive(i) => {
                                    if let Some(s) = self.sandbox_bd.passive_skills.get_mut(i) {
                                        s.level = next_lv;
                                    }
                                }
                            }
                        }

                        if !is_passive {
                            ui.horizontal_wrapped(|ui| {
                                for tag in SKILL_FILTER_TAGS {
                                    ui.selectable_value(
                                        &mut self.skill_tag_filter,
                                        (*tag).to_string(),
                                        *tag,
                                    );
                                }
                            });
                        }

                        // Auto-computed Lv.XX read-only summary bar (NO manual number inputs!)
                        if matches!(sref, SkillSlotRef::Active(0)) {
                            let ms = &self.sandbox_bd.main_skill;
                            ui.colored_label(
                                ARCANE_CYAN,
                                format!(
                                    "📊 編年史自動計算 [{} · Lv.{}]：基礎點傷 {:.0}~{:.0} | 傷害效用 {:.0}% | 基礎速度 {:.2}/s | 基礎暴率 {:.1}%",
                                    ms.name,
                                    ms.level,
                                    ms.base_flat_min,
                                    ms.base_flat_max,
                                    ms.added_damage_effectiveness * 100.0,
                                    ms.base_speed,
                                    ms.base_crit_chance_pct
                                ),
                            );
                        }
                        ui.add_space(6.0);

                        let q = self.skill_search.trim().to_lowercase();
                        let cur_name = self
                            .get_skill_slot(sref)
                            .map(|s| s.name.clone())
                            .unwrap_or_default();

                        egui::ScrollArea::vertical()
                            .id_salt("skill_picker_full_scroll")
                            .max_height((max_modal_h - 150.0).max(260.0))
                            .show(ui, |ui| {
                                if is_passive {
                                    let filtered: Vec<_> = FULL_PASSIVE_SKILLS
                                        .iter()
                                        .filter(|p| {
                                            q.is_empty()
                                                || p.name.to_lowercase().contains(&q)
                                                || p.tags.to_lowercase().contains(&q)
                                        })
                                        .collect();
                                    egui::Grid::new("passive_skill_full_grid")
                                        .spacing([10.0, 10.0])
                                        .show(ui, |ui| {
                                            for (i, p) in filtered.iter().enumerate() {
                                                let selected = cur_name == p.name;
                                                let (rect, r) = ui.allocate_exact_size(
                                                    egui::vec2(215.0, 62.0),
                                                    egui::Sense::click(),
                                                );
                                                let hovered = r.hovered();
                                                ui.painter().rect(
                                                    rect,
                                                    egui::Rounding::same(6.0),
                                                    BG_INNER_CARD,
                                                    egui::Stroke::new(
                                                        if selected || hovered { 1.8_f32 } else { 1.0_f32 },
                                                        if selected {
                                                            RARITY_PRECIOUS
                                                        } else if hovered {
                                                            ARCANE_CYAN
                                                        } else {
                                                            BRONZE_DARK
                                                        },
                                                    ),
                                                );
                                                let icon_r = egui::Rect::from_min_size(
                                                    egui::pos2(rect.left() + 6.0, rect.top() + 7.0),
                                                    egui::vec2(48.0, 48.0),
                                                );
                                                if ui.is_rect_visible(icon_r) {
                                                    if let Some(tex) =
                                                        self.icon_cache.get_or_request(ctx, p.icon_url)
                                                    {
                                                        paint_image_cover(ui, tex, icon_r, 6.0, 0.5);
                                                    }
                                                }
                                                ui.painter().text(
                                                    egui::pos2(icon_r.right() + 8.0, rect.top() + 18.0),
                                                    egui::Align2::LEFT_CENTER,
                                                    p.name,
                                                    egui::FontId::proportional(13.0),
                                                    if selected { EMBER_GOLD } else { TEXT_LIGHT },
                                                );
                                                let sub = if p.default_mod_text.is_empty() {
                                                    p.tags
                                                } else {
                                                    p.default_mod_text
                                                };
                                                ui.painter().text(
                                                    egui::pos2(icon_r.right() + 8.0, rect.top() + 40.0),
                                                    egui::Align2::LEFT_CENTER,
                                                    sub,
                                                    egui::FontId::proportional(10.5),
                                                    ARCANE_CYAN,
                                                );
                                                if r.on_hover_text(format!("{} ({})", p.name, p.tags)).clicked() {
                                                    if let Some(slot) = self.get_skill_slot_mut(sref) {
                                                        slot.name = p.name.to_string();
                                                        slot.icon_url = p.icon_url.to_string();
                                                        slot.passive_raw_text =
                                                            p.default_mod_text.to_string();
                                                    }
                                                    self.status_message =
                                                        format!("已裝備被動/光環：{}", p.name);
                                                    close = true;
                                                }
                                                if (i + 1) % 4 == 0 {
                                                    ui.end_row();
                                                }
                                            }
                                        });
                                } else {
                                    let filtered: Vec<_> = FULL_ACTIVE_SKILLS
                                        .iter()
                                        .filter(|s| {
                                            (self.skill_tag_filter == "全部"
                                                || s.tags.contains(&self.skill_tag_filter)
                                                || skill_matches_tag(s.name, &self.skill_tag_filter))
                                                && (q.is_empty()
                                                    || s.name.to_lowercase().contains(&q)
                                                    || s.tags.to_lowercase().contains(&q))
                                        })
                                        .collect();
                                    let mut picked: Option<&ActiveSkillEntry> = None;
                                    egui::Grid::new("active_skill_full_grid")
                                        .spacing([8.0, 8.0])
                                        .show(ui, |ui| {
                                            for (i, s) in filtered.iter().enumerate() {
                                                let selected = cur_name == s.name;
                                                let (rect, r) = ui.allocate_exact_size(
                                                    egui::vec2(104.0, 96.0),
                                                    egui::Sense::click(),
                                                );
                                                let hovered = r.hovered();
                                                ui.painter().rect(
                                                    rect,
                                                    egui::Rounding::same(6.0),
                                                    BG_INNER_CARD,
                                                    egui::Stroke::new(
                                                        if selected || hovered { 2.0_f32 } else { 1.1_f32 },
                                                        if selected {
                                                            EMBER_ORANGE
                                                        } else if hovered {
                                                            ARCANE_CYAN
                                                        } else {
                                                            BRONZE_DARK
                                                        },
                                                    ),
                                                );
                                                let icon_r = egui::Rect::from_center_size(
                                                    egui::pos2(rect.center().x, rect.top() + 36.0),
                                                    egui::vec2(54.0, 54.0),
                                                );
                                                if ui.is_rect_visible(icon_r) {
                                                    if let Some(tex) =
                                                        self.icon_cache.get_or_request(ctx, s.icon_url)
                                                    {
                                                        paint_image_cover(ui, tex, icon_r, 6.0, 0.5);
                                                    }
                                                }
                                                ui.painter().text(
                                                    egui::pos2(rect.center().x, rect.bottom() - 14.0),
                                                    egui::Align2::CENTER_CENTER,
                                                    s.name,
                                                    egui::FontId::proportional(11.0),
                                                    if selected { EMBER_GOLD } else { TEXT_LIGHT },
                                                );
                                                let tip = format!(
                                                    "{}\n標籤：{}\nLv.20 效用 {:.0}% | 速度 {:.2}/s",
                                                    s.name,
                                                    s.tags,
                                                    s.lv20_effectiveness * 100.0,
                                                    s.base_speed
                                                );
                                                if r.on_hover_text(tip).clicked() {
                                                    picked = Some(*s);
                                                }
                                                if (i + 1) % 8 == 0 {
                                                    ui.end_row();
                                                }
                                            }
                                        });
                                    if let Some(entry) = picked {
                                        if let SkillSlotRef::Active(idx) = sref {
                                            self.equip_active_skill_entry(idx, entry);
                                        }
                                        self.status_message =
                                            format!("已裝備主動技能：{} (預設自動計算 Lv.20)", entry.name);
                                        close = true;
                                    }
                                }
                            });
                    });
            }
            ActiveModal::SupportPicker { skill, support_idx } => {
                let is_passive_skill = matches!(skill, SkillSlotRef::Passive(_));
                let allow_medium = !is_passive_skill && support_idx == 0;
                let allow_sublime = support_idx == 2;
                let allow_noble = support_idx == 4;
                let slot_special_tag = match support_idx {
                    0 => if is_passive_skill { "第 1 格 · 上方" } else { "第 1 格 · 上方（觸媒專屬位）" },
                    1 => "第 2 格 · 左上（一般輔助位）",
                    2 => "第 3 格 · 左下（崇高專屬位）",
                    3 => "第 4 格 · 右下（一般輔助位）",
                    4 => "第 5 格 · 右上（華貴專屬位）",
                    _ => "輔助槽位",
                };
                // Auto-reset category tab if the current slot doesn't allow it
                if (self.support_cat_filter == 2 && !allow_medium)
                    || (self.support_cat_filter == 3 && !allow_noble)
                    || (self.support_cat_filter == 4 && !allow_sublime)
                {
                    self.support_cat_filter = 0;
                }
                let target_skill_name = self
                    .get_skill_slot(skill)
                    .map(|s| s.name.clone())
                    .unwrap_or_default();
                let win_w = 940.0_f32.min(max_modal_w);
                let title = if is_passive_skill {
                    format!("💎 被動/光環專用輔助（{} · 點擊立即套用）", slot_special_tag)
                } else {
                    format!("💎 主動技能輔助選擇（{} · 點擊立即套用）", slot_special_tag)
                };
                egui::Window::new(title)
                    .order(egui::Order::Foreground)
                    .collapsible(false)
                    .resizable(true)
                    .default_width(win_w)
                    .max_height(max_modal_h)
                    .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ctx, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label("🔍 搜尋輔助:");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.support_search)
                                    .hint_text("輸入名稱、觸媒、華貴、崇高或標籤...")
                                    .desired_width(220.0),
                            );
                            if !self.support_search.is_empty() && ui.small_button("清除").clicked() {
                                self.support_search.clear();
                            }

                            if let Some(Some(gem)) = self
                                .get_skill_slot_mut(skill)
                                .and_then(|s| s.supports.get_mut(support_idx))
                            {
                                ui.separator();
                                ui.colored_label(EMBER_GOLD, &gem.name);
                                ui.label("More:");
                                if ui
                                    .add(egui::DragValue::new(&mut gem.more_pct).speed(0.5).suffix("%"))
                                    .changed()
                                {
                                    if matches!(skill, SkillSlotRef::Active(0)) {
                                        self.sandbox_bd.sync_main_skill_from_active_slot0();
                                    }
                                }
                            }

                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.button("✖ 關閉").clicked() {
                                    close = true;
                                }
                                if ui.button("🗑 清空此槽").clicked() {
                                    if let Some(slot) = self.get_skill_slot_mut(skill) {
                                        slot.supports[support_idx] = None;
                                    }
                                    if matches!(skill, SkillSlotRef::Active(0)) {
                                        self.sandbox_bd.sync_main_skill_from_active_slot0();
                                    }
                                    close = true;
                                }
                            });
                        });

                        // Category Filter Tabs (strictly enforcing Slot 1=觸媒, Slot 3=崇高, Slot 5=華貴!)
                        ui.horizontal_wrapped(|ui| {
                            ui.selectable_value(&mut self.support_cat_filter, 0, "全部可用");
                            ui.selectable_value(
                                &mut self.support_cat_filter,
                                1,
                                if is_passive_skill { "光環/被動輔助" } else { "一般輔助" },
                            );
                            if allow_medium {
                                ui.selectable_value(&mut self.support_cat_filter, 2, "◆ 觸媒 (1號位專屬)");
                            }
                            if allow_sublime {
                                ui.selectable_value(&mut self.support_cat_filter, 4, "★ 崇高 (3號位專屬)");
                            }
                            if allow_noble {
                                ui.selectable_value(&mut self.support_cat_filter, 3, "★ 華貴 (5號位專屬)");
                            }

                            if !target_skill_name.is_empty() && (allow_sublime || allow_noble) {
                                ui.separator();
                                ui.checkbox(
                                    &mut self.support_only_matching_target,
                                    format!("僅顯示「{}」專屬", target_skill_name),
                                );
                            }
                        });
                        ui.add_space(6.0);

                        let q = self.support_search.trim().to_lowercase();
                        let cur_gem_name = self
                            .get_skill_slot(skill)
                            .and_then(|s| s.supports[support_idx].as_ref())
                            .map(|g| g.name.clone())
                            .unwrap_or_default();

                        let filtered: Vec<_> = FULL_SUPPORT_SKILLS
                            .iter()
                            .filter(|p| {
                                // 1. Strict Active vs Passive separation
                                if is_passive_skill {
                                    if !p.for_passive {
                                        return false;
                                    }
                                } else if !p.for_active {
                                    return false;
                                }
                                // 2. Strict Slot Position Rule:
                                //    觸媒 -> 僅限第 1 格 (idx 0)
                                //    崇高 -> 僅限第 3 格 (idx 2)
                                //    華貴 -> 僅限第 5 格 (idx 4)
                                match p.category {
                                    SupportCategory::ActivationMedium if !allow_medium => return false,
                                    SupportCategory::Sublime if !allow_sublime => return false,
                                    SupportCategory::Noble if !allow_noble => return false,
                                    _ => {}
                                }
                                // 3. Category tab filter
                                match self.support_cat_filter {
                                    1 => matches!(
                                        p.category,
                                        SupportCategory::NormalActive | SupportCategory::PassiveOnly
                                    ),
                                    2 => p.category == SupportCategory::ActivationMedium,
                                    3 => p.category == SupportCategory::Noble,
                                    4 => p.category == SupportCategory::Sublime,
                                    _ => true,
                                }
                            })
                            .filter(|p| {
                                // 3. Noble/Sublime target skill filter
                                if self.support_only_matching_target
                                    && !target_skill_name.is_empty()
                                    && matches!(
                                        p.category,
                                        SupportCategory::Noble | SupportCategory::Sublime
                                    )
                                {
                                    if !p.target_skill.is_empty() && p.target_skill != target_skill_name {
                                        return false;
                                    }
                                }
                                // 4. Search text filter
                                q.is_empty()
                                    || p.name.to_lowercase().contains(&q)
                                    || p.tags.to_lowercase().contains(&q)
                                    || p.target_skill.to_lowercase().contains(&q)
                            })
                            .collect();

                        ui.weak(format!("共篩選出 {} 個可用輔助技能：", filtered.len()));

                        egui::ScrollArea::vertical()
                            .id_salt("support_picker_full_scroll")
                            .max_height((max_modal_h - 140.0).max(260.0))
                            .show(ui, |ui| {
                                egui::Grid::new("support_full_1click_grid")
                                    .spacing([10.0, 10.0])
                                    .show(ui, |ui| {
                                        for (i, p) in filtered.iter().enumerate() {
                                            let selected = cur_gem_name == p.name;
                                            let cat_col = match p.category {
                                                SupportCategory::Noble => RARITY_PRECIOUS,
                                                SupportCategory::Sublime => EMBER_GOLD,
                                                SupportCategory::ActivationMedium => ARCANE_CYAN,
                                                SupportCategory::PassiveOnly => ARCANE_BLUE,
                                                SupportCategory::NormalActive => BRONZE_BORDER,
                                            };
                                            let (rect, r) = ui.allocate_exact_size(
                                                egui::vec2(215.0, 68.0),
                                                egui::Sense::click(),
                                            );
                                            let hovered = r.hovered();
                                            ui.painter().rect(
                                                rect,
                                                egui::Rounding::same(6.0),
                                                if hovered {
                                                    egui::Color32::from_rgb(28, 38, 56)
                                                } else {
                                                    BG_INNER_CARD
                                                },
                                                egui::Stroke::new(
                                                    if selected || hovered { 1.8_f32 } else { 1.1_f32 },
                                                    if selected {
                                                        EMBER_ORANGE
                                                    } else if hovered {
                                                        ARCANE_CYAN
                                                    } else {
                                                        cat_col.gamma_multiply(0.75)
                                                    },
                                                ),
                                            );
                                            let icon_r = egui::Rect::from_min_size(
                                                egui::pos2(rect.left() + 7.0, rect.top() + 9.0),
                                                egui::vec2(50.0, 50.0),
                                            );
                                            if ui.is_rect_visible(icon_r) {
                                                if let Some(tex) =
                                                    self.icon_cache.get_or_request(ctx, p.icon_url)
                                                {
                                                    paint_image_cover(ui, tex, icon_r, 6.0, 0.5);
                                                }
                                            }
                                            ui.painter().text(
                                                egui::pos2(icon_r.right() + 8.0, rect.top() + 20.0),
                                                egui::Align2::LEFT_CENTER,
                                                p.name,
                                                egui::FontId::proportional(12.0),
                                                if selected { EMBER_GOLD } else { TEXT_LIGHT },
                                            );
                                            let more_txt = if p.default_more_pct.abs() < 0.05 {
                                                "功能/詞綴".to_string()
                                            } else if (p.default_more_pct - p.default_more_pct.round()).abs() < 0.05 {
                                                format!("{:+.0}%", p.default_more_pct)
                                            } else {
                                                format!("{:+.1}%", p.default_more_pct)
                                            };
                                            let badge_txt = match p.category {
                                                SupportCategory::Noble => format!("★華貴 · {}", more_txt),
                                                SupportCategory::Sublime => format!("★崇高 · {}", more_txt),
                                                SupportCategory::ActivationMedium => format!("◆觸媒 · {}", more_txt),
                                                _ => format!("{} More", more_txt),
                                            };
                                            ui.painter().text(
                                                egui::pos2(icon_r.right() + 8.0, rect.top() + 44.0),
                                                egui::Align2::LEFT_CENTER,
                                                badge_txt,
                                                egui::FontId::proportional(10.5),
                                                cat_col,
                                            );
                                            let tip = if p.desc.is_empty() {
                                                format!("{}\n標籤：{}", p.name, p.tags)
                                            } else {
                                                format!("{}\n{}\n標籤：{}", p.name, p.desc, p.tags)
                                            };
                                            if r.on_hover_text(tip).clicked() {
                                                if let Some(slot) = self.get_skill_slot_mut(skill) {
                                                    slot.supports[support_idx] = Some(SupportGem {
                                                        name: p.name.to_string(),
                                                        icon_url: p.icon_url.to_string(),
                                                        more_pct: p.default_more_pct,
                                                        category: p.category,
                                                        desc: p.desc.to_string(),
                                                    });
                                                }
                                                if matches!(skill, SkillSlotRef::Active(0)) {
                                                    self.sandbox_bd.sync_main_skill_from_active_slot0();
                                                }
                                                self.status_message = format!(
                                                    "已裝備輔助技能：{} ({})",
                                                    p.name, more_txt
                                                );
                                                close = true;
                                            }
                                            if (i + 1) % 4 == 0 {
                                                ui.end_row();
                                            }
                                        }
                                    });
                            });
                    });
            }
            ActiveModal::Equipment(slot) => {
                let win_w = 900.0_f32.min(max_modal_w);
                let existing_vorax = self.sandbox_bd.current_vorax_slot();
                let vorax_conflict_slot = existing_vorax.filter(|s| *s != slot);
                if slot.is_weapon() && self.gear_modal_tab == GearModalTab::VoraxCraft {
                    self.gear_modal_tab = GearModalTab::CraftAffixes;
                }
                let vorax_blocked =
                    self.edit_gear_kind == GearKind::Vorax && vorax_conflict_slot.is_some();

                egui::Window::new(format!(
                    "⚔ 裝備編輯：{}（傳奇 / 自製{} / OCR · 點外部關閉）",
                    slot.label_zh(),
                    if slot.is_weapon() { "" } else { " / 渴血" }
                ))
                .order(egui::Order::Foreground)
                .collapsible(false)
                .resizable(true)
                .default_width(win_w)
                .max_height(max_modal_h)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    // Header with item icon preview + name + Kind badge + Save/Unequip
                    ui.horizontal(|ui| {
                        let (i_rect, _) =
                            ui.allocate_exact_size(egui::vec2(48.0, 48.0), egui::Sense::hover());
                        let hdr_col = match self.edit_gear_kind {
                            GearKind::Vorax => egui::Color32::from_rgb(228, 48, 76),
                            GearKind::Legendary => RARITY_LEGENDARY,
                            GearKind::Crafted => RARITY_PRECIOUS,
                        };
                        ui.painter().rect(
                            i_rect,
                            egui::Rounding::same(6.0),
                            BG_INNER_CARD,
                            egui::Stroke::new(1.6_f32, hdr_col),
                        );
                        let icon_url = if self.edit_gear_icon_url.is_empty() {
                            default_gear_slot_icon_url(slot)
                        } else {
                            self.edit_gear_icon_url.as_str()
                        };
                        if let Some(tex) = self.icon_cache.get_or_request(ctx, icon_url) {
                            paint_image_contain(ui, tex, i_rect.shrink(3.0), 4.0);
                        }
                        ui.label("裝備名稱:");
                        ui.text_edit_singleline(&mut self.edit_gear_name);
                        ui.colored_label(
                            hdr_col,
                            egui::RichText::new(format!("[{}]", self.edit_gear_kind.label_zh())).strong(),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let save_btn = egui::Button::new(
                                egui::RichText::new("✔ 裝上此槽位")
                                    .color(egui::Color32::WHITE)
                                    .strong(),
                            )
                            .fill(if vorax_blocked { STEEL_DARK } else { EMBER_ORANGE });
                            if ui
                                .add_enabled(!vorax_blocked, save_btn)
                                .on_disabled_hover_text("全身僅限裝備 1 件渴血裝備，請先卸下原渴血裝備或使用替換按鈕")
                                .clicked()
                            {
                                let final_kind = if slot.is_weapon() && self.edit_gear_kind == GearKind::Vorax {
                                    GearKind::Crafted
                                } else {
                                    self.edit_gear_kind
                                };
                                let final_2h = slot == GearSlot::WeaponMain && self.edit_gear_two_handed;
                                let item = EquipmentItem {
                                    id: format!("item_{:?}", slot),
                                    name: self.edit_gear_name.clone(),
                                    slot,
                                    icon_url: self.edit_gear_icon_url.clone(),
                                    kind: final_kind,
                                    is_two_handed: final_2h,
                                    base_type: self.edit_gear_base_type.clone(),
                                    affixes: self.edit_gear_preview.clone(),
                                };
                                self.sandbox_bd.equipped.insert(slot, item);
                                if final_2h {
                                    self.sandbox_bd.equipped.remove(&GearSlot::WeaponOff);
                                    self.status_message = format!(
                                        "已裝備雙手武器 [{}]：{}（副手槽位已自動鎖定）。",
                                        slot.label_zh(),
                                        self.edit_gear_name
                                    );
                                } else {
                                    self.status_message = format!(
                                        "已裝備 [{} · {}]：{}。",
                                        slot.label_zh(),
                                        final_kind.label_zh(),
                                        self.edit_gear_name
                                    );
                                }
                                close = true;
                            }
                            if self.sandbox_bd.equipped.contains_key(&slot)
                                && ui.button("🗑 卸下").clicked()
                            {
                                self.sandbox_bd.equipped.remove(&slot);
                                close = true;
                            }
                        });
                    });

                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui
                            .selectable_value(&mut self.gear_modal_tab, GearModalTab::QuickPick, "📦 傳奇裝備")
                            .clicked()
                        {
                            self.edit_gear_kind = GearKind::Legendary;
                        }
                        if ui
                            .selectable_value(&mut self.gear_modal_tab, GearModalTab::CraftAffixes, "🛠 自製裝備")
                            .clicked()
                        {
                            self.edit_gear_kind = GearKind::Crafted;
                        }
                        if !slot.is_weapon() {
                            if ui
                                .selectable_value(&mut self.gear_modal_tab, GearModalTab::VoraxCraft, "◆ 渴血裝備（全身限1）")
                                .clicked()
                            {
                                self.edit_gear_kind = GearKind::Vorax;
                                if let Some((limb, _)) = slot.vorax_limb_info() {
                                    if self.edit_gear_name.starts_with("新") || self.edit_gear_name.is_empty() {
                                        self.edit_gear_name = limb.to_string();
                                    }
                                    self.edit_gear_base_type = limb.to_string();
                                }
                            }
                        }
                        ui.selectable_value(&mut self.gear_modal_tab, GearModalTab::OcrAndText, "📷 截圖 OCR / 文字");
                    });
                    ui.separator();

                    egui::ScrollArea::vertical()
                        .id_salt("equip_modal_scroll")
                        .max_height((max_modal_h - 150.0).max(260.0))
                        .show(ui, |ui| match self.gear_modal_tab {
                            GearModalTab::QuickPick => {
                                let all_leg = legendaries_for_slot(slot);
                                // 91TOB-style Search + Sub-category Filter Bar
                                ui.horizontal_wrapped(|ui| {
                                    ui.label("🔍 搜尋傳奇:");
                                    ui.add(
                                        egui::TextEdit::singleline(&mut self.gear_search)
                                            .hint_text("輸入裝備名稱、基底或詞綴關鍵字...")
                                            .desired_width(220.0),
                                    );
                                    if !self.gear_search.is_empty() && ui.small_button("清除").clicked() {
                                        self.gear_search.clear();
                                    }
                                    ui.separator();
                                    let filters: &[&str] = match slot {
                                        GearSlot::WeaponMain => &["全部", "單手武器", "雙手武器", "單手劍", "法杖", "爪", "匕首", "單手錘", "單手斧", "手槍", "雙手劍", "雙手斧", "弓", "弩", "火槍", "錫杖"],
                                        GearSlot::WeaponOff => &["全部", "盾牌", "單手武器雙持"],
                                        GearSlot::Helm | GearSlot::Chest | GearSlot::Gloves | GearSlot::Boots => &["全部", "力量", "敏捷", "智慧"],
                                        _ => &["全部"],
                                    };
                                    if !filters.contains(&self.gear_sub_filter.as_str()) {
                                        self.gear_sub_filter = "全部".to_string();
                                    }
                                    for f in filters {
                                        ui.selectable_value(&mut self.gear_sub_filter, (*f).to_string(), *f);
                                    }
                                });
                                ui.add_space(4.0);

                                let gq = self.gear_search.trim().to_lowercase();
                                let filtered: Vec<_> = all_leg
                                    .into_iter()
                                    .filter(|p| {
                                        let sub_ok = match self.gear_sub_filter.as_str() {
                                            "全部" => true,
                                            "單手武器" | "單手武器雙持" => p.slot == GearSlot::WeaponMain && !p.is_two_handed,
                                            "雙手武器" => p.is_two_handed,
                                            "盾牌" => p.slot == GearSlot::WeaponOff,
                                            other => p.base_type.contains(other),
                                        };
                                        let q_ok = gq.is_empty()
                                            || p.name.to_lowercase().contains(&gq)
                                            || p.base_type.to_lowercase().contains(&gq)
                                            || p.raw_affixes.to_lowercase().contains(&gq);
                                        sub_ok && q_ok
                                    })
                                    .collect();

                                ui.weak(format!(
                                    "編年史全量傳奇裝備（共 {} 件符合 · 懸停檢視完整詞綴 · 點擊立即裝備）：",
                                    filtered.len()
                                ));
                                ui.add_space(4.0);

                                egui::Grid::new("gear_quick_grid")
                                    .spacing([10.0, 10.0])
                                    .show(ui, |ui| {
                                        for (i, preset) in filtered.iter().enumerate() {
                                            let (rect, r) = ui.allocate_exact_size(
                                                egui::vec2(272.0, 94.0),
                                                egui::Sense::click(),
                                            );
                                            let hovered = r.hovered();
                                            ui.painter().rect(
                                                rect,
                                                egui::Rounding::same(6.0),
                                                BG_INNER_CARD,
                                                egui::Stroke::new(
                                                    if hovered { 2.0_f32 } else { 1.2_f32 },
                                                    if hovered { ARCANE_CYAN } else { RARITY_LEGENDARY },
                                                ),
                                            );
                                            let p_rect = egui::Rect::from_min_size(
                                                egui::pos2(rect.left() + 8.0, rect.top() + 8.0),
                                                egui::vec2(52.0, 76.0),
                                            );
                                            if ui.is_rect_visible(p_rect) {
                                                if let Some(tex) =
                                                    self.icon_cache.get_or_request(ctx, preset.icon_url)
                                                {
                                                    paint_image_contain(ui, tex, p_rect, 4.0);
                                                }
                                            }
                                            let hand_prefix = if slot == GearSlot::WeaponMain {
                                                if preset.is_two_handed { "[雙手] " } else { "[單手] " }
                                            } else {
                                                ""
                                            };
                                            ui.painter().text(
                                                egui::pos2(p_rect.right() + 8.0, rect.top() + 17.0),
                                                egui::Align2::LEFT_CENTER,
                                                format!("{}{} ({})", hand_prefix, preset.name, preset.base_type),
                                                egui::FontId::proportional(11.8),
                                                if preset.is_two_handed { EMBER_ORANGE } else { RARITY_LEGENDARY },
                                            );
                                            for (li, aff) in preset.raw_affixes.lines().take(3).enumerate() {
                                                let short_aff: String = aff.chars().take(24).collect();
                                                ui.painter().text(
                                                    egui::pos2(
                                                        p_rect.right() + 8.0,
                                                        rect.top() + 38.0 + (li as f32) * 15.0,
                                                    ),
                                                    egui::Align2::LEFT_CENTER,
                                                    short_aff,
                                                    egui::FontId::proportional(10.0),
                                                    TEXT_LIGHT,
                                                );
                                            }
                                            let tip = format!(
                                                "【{} · {}】{}\n{}\n\n（點擊立即裝備至 [{}]）",
                                                preset.base_type,
                                                if preset.is_two_handed { "雙手" } else { "單手/防具" },
                                                preset.name,
                                                preset.raw_affixes,
                                                slot.label_zh()
                                            );
                                            if r.on_hover_text(tip).clicked() {
                                                let affixes = parse_affix_block(
                                                    preset.calc_affixes,
                                                    0.95,
                                                    0.85,
                                                );
                                                let item = EquipmentItem {
                                                    id: format!("item_{:?}", slot),
                                                    name: preset.name.to_string(),
                                                    slot,
                                                    icon_url: preset.icon_url.to_string(),
                                                    kind: GearKind::Legendary,
                                                    is_two_handed: slot == GearSlot::WeaponMain && preset.is_two_handed,
                                                    base_type: preset.base_type.to_string(),
                                                    affixes,
                                                };
                                                self.sandbox_bd.equipped.insert(slot, item);
                                                if slot == GearSlot::WeaponMain && preset.is_two_handed {
                                                    self.sandbox_bd.equipped.remove(&GearSlot::WeaponOff);
                                                    self.status_message = format!(
                                                        "已裝備雙手傳奇 [{}]：{}（副手槽位已自動鎖定）",
                                                        slot.label_zh(),
                                                        preset.name
                                                    );
                                                } else {
                                                    self.status_message = format!(
                                                        "已裝備傳奇 [{}]：{}",
                                                        slot.label_zh(),
                                                        preset.name
                                                    );
                                                }
                                                close = true;
                                            }
                                            if (i + 1) % 3 == 0 {
                                                ui.end_row();
                                            }
                                        }
                                    });
                            }
                            GearModalTab::CraftAffixes => {
                                self.edit_gear_kind = GearKind::Crafted;
                                // Main-hand weapon base selector (1H vs 2H!)
                                if slot == GearSlot::WeaponMain {
                                    egui::Frame::none()
                                        .fill(BG_INNER_CARD)
                                        .stroke(egui::Stroke::new(1.0_f32, BRONZE_DARK))
                                        .rounding(egui::Rounding::same(6.0))
                                        .inner_margin(egui::Margin::same(8.0))
                                        .show(ui, |ui| {
                                            ui.horizontal_wrapped(|ui| {
                                                ui.strong("武器基底類型:");
                                                egui::ComboBox::from_id_salt("craft_weapon_base_combo")
                                                    .selected_text(format!(
                                                        "{} ({})",
                                                        if self.edit_gear_base_type.is_empty() {
                                                            "單手劍"
                                                        } else {
                                                            self.edit_gear_base_type.as_str()
                                                        },
                                                        if self.edit_gear_two_handed { "雙手" } else { "單手" }
                                                    ))
                                                    .show_ui(ui, |ui| {
                                                        for (bname, is_2h) in WEAPON_BASE_TYPES {
                                                            let lbl = format!(
                                                                "{} ({})",
                                                                bname,
                                                                if *is_2h { "雙手 · 鎖副手" } else { "單手" }
                                                            );
                                                            if ui
                                                                .selectable_label(
                                                                    self.edit_gear_base_type == *bname,
                                                                    lbl,
                                                                )
                                                                .clicked()
                                                            {
                                                                self.edit_gear_base_type = (*bname).to_string();
                                                                self.edit_gear_two_handed = *is_2h;
                                                                if self.edit_gear_name.starts_with("新") {
                                                                    self.edit_gear_name = format!("自製{}", bname);
                                                                }
                                                            }
                                                        }
                                                    });
                                                if self.edit_gear_two_handed {
                                                    ui.colored_label(
                                                        EMBER_ORANGE,
                                                        "⚠ 已選雙手武器基底：裝上後副手槽位將鎖定禁止輸入",
                                                    );
                                                } else {
                                                    ui.colored_label(GREEN_UP, "● 單手武器：可搭配副手盾牌/法器");
                                                }
                                            });
                                        });
                                    ui.add_space(6.0);
                                }

                                ui.horizontal_wrapped(|ui| {
                                    for cat in AFFIX_CATEGORIES {
                                        ui.selectable_value(
                                            &mut self.craft_category,
                                            (*cat).to_string(),
                                            *cat,
                                        );
                                    }
                                });
                                let filtered_tpls: Vec<(usize, _)> = AFFIX_TEMPLATES
                                    .iter()
                                    .enumerate()
                                    .filter(|(_, t)| {
                                        self.craft_category == "全部"
                                            || t.category == self.craft_category
                                    })
                                    .collect();
                                if !filtered_tpls.is_empty() {
                                    if !filtered_tpls.iter().any(|(i, _)| *i == self.craft_template_idx) {
                                        self.craft_template_idx = filtered_tpls[0].0;
                                        let (a, b) = extract_template_numbers(filtered_tpls[0].1.mod_text);
                                        self.craft_val1 = a;
                                        self.craft_val2 = b;
                                    }
                                    let cur = &AFFIX_TEMPLATES[self.craft_template_idx];
                                    ui.horizontal_wrapped(|ui| {
                                        egui::ComboBox::from_id_salt("gear_craft_combo")
                                            .selected_text(cur.label)
                                            .show_ui(ui, |ui| {
                                                for (idx, t) in &filtered_tpls {
                                                    if ui
                                                        .selectable_value(
                                                            &mut self.craft_template_idx,
                                                            *idx,
                                                            t.label,
                                                        )
                                                        .clicked()
                                                    {
                                                        let (a, b) = extract_template_numbers(t.mod_text);
                                                        self.craft_val1 = a;
                                                        self.craft_val2 = b;
                                                    }
                                                }
                                            });
                                        let is_range = cur.mod_text.contains('-');
                                        ui.add(egui::DragValue::new(&mut self.craft_val1).speed(1.0));
                                        if is_range {
                                            ui.label("~");
                                            ui.add(egui::DragValue::new(&mut self.craft_val2).speed(1.0));
                                        }
                                        if ui.button("➕ 加入詞綴").clicked() {
                                            let line = format_affix_template_with_values(
                                                cur,
                                                self.craft_val1,
                                                self.craft_val2,
                                            );
                                            if !self.edit_gear_text.is_empty() {
                                                self.edit_gear_text.push('\n');
                                            }
                                            self.edit_gear_text.push_str(&line);
                                            self.edit_gear_preview =
                                                parse_affix_block(&self.edit_gear_text, 0.95, 0.85);
                                        }
                                    });
                                }
                                ui.separator();
                                ui.strong(format!("目前自製裝備詞綴（{} 條）：", self.edit_gear_preview.len()));
                                let mut remove_line: Option<usize> = None;
                                for (idx, affix) in self.edit_gear_preview.iter_mut().enumerate() {
                                    ui.horizontal(|ui| {
                                        let (b, c) = match affix.verification_status {
                                            VerificationStatus::Verified => ("OK", GREEN_UP),
                                            VerificationStatus::Unverified => ("UNVERIFIED", RARITY_RARE),
                                        };
                                        ui.colored_label(c, format!("[{}]", b));
                                        ui.label(format!("{} → {}", affix.raw_text, affix.bucket.label_zh()));
                                        if ui.small_button("✖").clicked() {
                                            remove_line = Some(idx);
                                        }
                                    });
                                }
                                if let Some(idx) = remove_line {
                                    self.edit_gear_preview.remove(idx);
                                    self.edit_gear_text = self
                                        .edit_gear_preview
                                        .iter()
                                        .map(|a| a.raw_text.as_str())
                                        .collect::<Vec<_>>()
                                        .join("\n");
                                }
                            }
                            GearModalTab::VoraxCraft => {
                                self.edit_gear_kind = GearKind::Vorax;
                                let (limb_name, limb_desc) = slot
                                    .vorax_limb_info()
                                    .unwrap_or(("渴血肢體", "非武器部位渴血裝備"));
                                let vorax_red = egui::Color32::from_rgb(228, 48, 76);

                                egui::Frame::none()
                                    .fill(egui::Color32::from_rgb(36, 16, 22))
                                    .stroke(egui::Stroke::new(1.3_f32, vorax_red))
                                    .rounding(egui::Rounding::same(6.0))
                                    .inner_margin(egui::Margin::same(8.0))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.colored_label(
                                            vorax_red,
                                            egui::RichText::new(format!("◆ {}（{}）", limb_name, limb_desc))
                                                .strong(),
                                        );
                                        ui.weak("規則：除武器外之 8 部位皆可縫合渴血肢體，但全身最多同時穿戴 1 件渴血裝備。");
                                        if let Some(other) = vorax_conflict_slot {
                                            ui.add_space(4.0);
                                            ui.horizontal_wrapped(|ui| {
                                                ui.colored_label(
                                                    EMBER_GOLD,
                                                    format!(
                                                        "⚠ 全身已於 [{}] 裝備渴血裝備（上限 1 件）！",
                                                        other.label_zh()
                                                    ),
                                                );
                                                if ui
                                                    .button(format!("🔄 卸下 [{}] 渴血並改裝於此", other.label_zh()))
                                                    .clicked()
                                                {
                                                    self.sandbox_bd.equipped.remove(&other);
                                                    let item = EquipmentItem {
                                                        id: format!("item_{:?}", slot),
                                                        name: if self.edit_gear_name.is_empty() {
                                                            limb_name.to_string()
                                                        } else {
                                                            self.edit_gear_name.clone()
                                                        },
                                                        slot,
                                                        icon_url: self.edit_gear_icon_url.clone(),
                                                        kind: GearKind::Vorax,
                                                        is_two_handed: false,
                                                        base_type: limb_name.to_string(),
                                                        affixes: self.edit_gear_preview.clone(),
                                                    };
                                                    self.sandbox_bd.equipped.insert(slot, item);
                                                    self.status_message = format!(
                                                        "已卸下 [{}] 並將渴血裝備改裝至 [{}]！",
                                                        other.label_zh(),
                                                        slot.label_zh()
                                                    );
                                                    close = true;
                                                }
                                            });
                                        }
                                    });

                                ui.add_space(6.0);
                                ui.strong("快捷縫合渴血器官詞綴（點擊直接加入）：");
                                ui.add_space(4.0);
                                egui::Grid::new("vorax_affix_quick_grid")
                                    .spacing([8.0, 6.0])
                                    .show(ui, |ui| {
                                        for (i, (tier, lbl, mod_txt)) in
                                            VORAX_AFFIX_TEMPLATES.iter().enumerate()
                                        {
                                            let t_col = match *tier {
                                                "傳奇核心" => RARITY_LEGENDARY,
                                                "畸化侵蝕" => RARITY_PRECIOUS,
                                                _ => vorax_red,
                                            };
                                            let btn = egui::Button::new(
                                                egui::RichText::new(format!("[{}] {}", tier, lbl))
                                                    .size(11.0)
                                                    .color(TEXT_LIGHT),
                                            )
                                            .fill(BG_INNER_CARD)
                                            .stroke(egui::Stroke::new(1.0_f32, t_col.gamma_multiply(0.75)))
                                            .min_size(egui::vec2(260.0, 26.0));
                                            if ui.add(btn).clicked() {
                                                if !self.edit_gear_text.is_empty() {
                                                    self.edit_gear_text.push('\n');
                                                }
                                                self.edit_gear_text.push_str(mod_txt);
                                                self.edit_gear_preview =
                                                    parse_affix_block(&self.edit_gear_text, 0.95, 0.85);
                                            }
                                            if (i + 1) % 3 == 0 {
                                                ui.end_row();
                                            }
                                        }
                                    });

                                ui.separator();
                                ui.strong(format!("目前渴血縫合詞綴（{} 條）：", self.edit_gear_preview.len()));
                                let mut remove_v: Option<usize> = None;
                                for (idx, affix) in self.edit_gear_preview.iter().enumerate() {
                                    ui.horizontal(|ui| {
                                        ui.colored_label(vorax_red, "[渴血]");
                                        ui.label(format!("{} → {}", affix.raw_text, affix.bucket.label_zh()));
                                        if ui.small_button("✖").clicked() {
                                            remove_v = Some(idx);
                                        }
                                    });
                                }
                                if let Some(idx) = remove_v {
                                    self.edit_gear_preview.remove(idx);
                                    self.edit_gear_text = self
                                        .edit_gear_preview
                                        .iter()
                                        .map(|a| a.raw_text.as_str())
                                        .collect::<Vec<_>>()
                                        .join("\n");
                                }
                            }
                            GearModalTab::OcrAndText => {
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
                                if ui
                                    .add(
                                        egui::TextEdit::multiline(&mut self.edit_gear_text)
                                            .desired_rows(6)
                                            .desired_width(f32::INFINITY),
                                    )
                                    .changed()
                                {
                                    self.edit_gear_preview =
                                        parse_affix_block(&self.edit_gear_text, 0.95, 0.85);
                                }
                                for affix in &mut self.edit_gear_preview {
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
                            }
                        });
                });
            }
            ActiveModal::SlateEditor => {
                // 嚴格固定 PX 寬高（並夾限於螢幕可視範圍內，絕不超出視窗邊界）
                let win_w = SLATE_MODAL_FIXED_W.min(max_modal_w);
                let win_h = SLATE_MODAL_FIXED_H.min(max_modal_h);
                egui::Window::new("🪨 神格石板編輯器（91TOB 6×6 棋盤 · 點外部或 Esc 關閉）")
                    .order(egui::Order::Foreground)
                    .collapsible(false)
                    .resizable(false)
                    .fixed_size([win_w, win_h])
                    .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ctx, |ui| {
                        if self.slate_editor_ui.show_full_editor_sized(
                            ui,
                            &mut self.sandbox_bd.slate_board,
                            &mut self.icon_cache,
                            &mut self.status_message,
                            true,
                            win_w - 16.0,
                            win_h - 42.0,
                        ) {
                            close = true;
                        }
                    });
            }
        }

        if close {
            self.active_modal = ActiveModal::None;
        }
    }

    /// 獨立分頁 1：神格石板（滿版設計，精準填滿右側與下方空間且絕不超出版面）
    fn ui_slates_page(&mut self, ui: &mut egui::Ui) {
        let avail_w = (ui.available_width() - 4.0).max(940.0);
        let avail_h = (ui.available_height() - 4.0).max(520.0);

        egui::Frame::none()
            .fill(BG_PANEL_DARK)
            .stroke(egui::Stroke::new(1.5_f32, BRONZE_BORDER))
            .rounding(egui::Rounding::same(8.0))
            .inner_margin(egui::Margin::same(10.0))
            .show(ui, |ui| {
                let inner_w = (avail_w - 22.0).max(920.0);
                let inner_h = (avail_h - 22.0).max(500.0);
                ui.set_min_width(inner_w);
                ui.set_max_width(inner_w);
                ui.set_min_height(inner_h);
                let _ = self.slate_editor_ui.show_full_editor_sized(
                    ui,
                    &mut self.sandbox_bd.slate_board,
                    &mut self.icon_cache,
                    &mut self.status_message,
                    false,
                    inner_w,
                    inner_h,
                );
            });
    }

    /// 獨立分頁 2：契靈 & 天命（滿版三扇區星盤，與遊戲內契約介面一致）
    fn ui_pact_fate_page(&mut self, ui: &mut egui::Ui) {
        let avail_w = (ui.available_width() - 4.0).max(760.0);
        let avail_h = (ui.available_height() - 4.0).max(520.0);

        egui::Frame::none()
            .fill(BG_PANEL_DARK)
            .stroke(egui::Stroke::new(1.2_f32, STEEL_BORDER))
            .rounding(egui::Rounding::same(8.0))
            .inner_margin(egui::Margin::same(8.0))
            .show(ui, |ui| {
                let inner_w = (avail_w - 18.0).max(740.0);
                let inner_h = (avail_h - 18.0).max(500.0);
                ui.set_min_width(inner_w);
                ui.set_max_width(inner_w);
                ui.set_min_height(inner_h);
                if show_pact_board_editor(
                    ui,
                    &mut self.sandbox_bd.pact_board,
                    &mut self.pact_ui,
                    &mut self.icon_cache,
                ) {
                    self.status_message = "已更新契約天命盤（點擊「計算面板傷害」更新 DPS）".into();
                }
            });
    }

    fn ui_custom_defense_page(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            beveled_panel(ui, BRONZE_BORDER, BRONZE_DARK, |ui| {
                ui.colored_label(EMBER_GOLD, egui::RichText::new("📝 自訂詞條（一行一條，即時計算）").size(15.0).strong());
                ui.add(
                    egui::TextEdit::multiline(&mut self.sandbox_bd.custom_mods_text)
                        .desired_rows(6)
                        .desired_width(f32::INFINITY),
                );
            });
            ui.add_space(12.0);
            beveled_panel(ui, STEEL_BORDER, STEEL_DARK, |ui| {
                ui.colored_label(ARCANE_CYAN, egui::RichText::new("🛡 生存與四抗數值面板").size(15.0).strong());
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
        egui::ScrollArea::vertical().show(ui, |ui| {
            beveled_panel(ui, BRONZE_BORDER, BRONZE_DARK, |ui| {
                ui.colored_label(
                    EMBER_GOLD,
                    egui::RichText::new("🔤 介面字體大小與排版保護設定").strong(),
                );
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label("字體大小倍率:");
                    if ui
                        .add(
                            egui::Slider::new(&mut self.font_scale, 0.85..=1.40)
                                .step_by(0.05)
                                .suffix("x"),
                        )
                        .changed()
                    {
                        apply_font_scale(ui.ctx(), self.font_scale);
                        self.status_message =
                            format!("已調整介面字體倍率為 {:.0}%", self.font_scale * 100.0);
                    }
                });
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.weak("快捷預設:");
                    for (lbl, val) in [
                        ("小 (90%)", 0.90_f32),
                        ("標準 (100%)", 1.00_f32),
                        ("舒適 (115%)", 1.15_f32),
                        ("大字 (130%)", 1.30_f32),
                        ("特大 (140%)", 1.40_f32),
                    ] {
                        if ui
                            .selectable_label((self.font_scale - val).abs() < 0.02, lbl)
                            .clicked()
                        {
                            self.font_scale = val;
                            apply_font_scale(ui.ctx(), self.font_scale);
                            self.status_message =
                                format!("已切換介面字體為：{}", lbl);
                        }
                    }
                });
                ui.add_space(4.0);
                ui.add(
                    egui::Label::new(
                        egui::RichText::new("預覽換行保護：已全域啟用自動換行（TextWrapMode::Wrap），即使切換至 140% 特大字體，長詞條（如【新神·龍息絕】吞噬堅韌祝福後額外 +30% 傷害）亦會自動換行不超出版面。")
                            .small()
                            .color(TEXT_MUTED),
                    )
                    .wrap(),
                );
            });

            ui.add_space(12.0);
            beveled_panel(ui, STEEL_BORDER, STEEL_DARK, |ui| {
                ui.colored_label(
                    ARCANE_CYAN,
                    egui::RichText::new("⚙ 多模態 OCR / LLM Provider 設定").strong(),
                );
                ui.horizontal_wrapped(|ui| {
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
                ui.separator();
                if ui.button("🔄 重置整個 BD 為預設範例").clicked() {
                    let mut fresh = BuildContext::default();
                    fresh.sync_main_skill_from_active_slot0();
                    self.sandbox_bd = fresh.clone();
                    self.baseline_bd = fresh;
                    self.status_message = "已重置為預設範例 BD。".to_string();
                }
            });
        });
    }
}

pub fn apply_font_scale(ctx: &egui::Context, scale: f32) {
    let s = scale.clamp(0.85, 1.40);
    ctx.style_mut(|style| {
        style.wrap_mode = Some(egui::TextWrapMode::Wrap);
        style.text_styles.insert(
            egui::TextStyle::Small,
            egui::FontId::proportional((11.0 * s).round()),
        );
        style.text_styles.insert(
            egui::TextStyle::Body,
            egui::FontId::proportional((13.0 * s).round()),
        );
        style.text_styles.insert(
            egui::TextStyle::Button,
            egui::FontId::proportional((13.0 * s).round()),
        );
        style.text_styles.insert(
            egui::TextStyle::Monospace,
            egui::FontId::monospace((12.0 * s).round()),
        );
        style.text_styles.insert(
            egui::TextStyle::Heading,
            egui::FontId::proportional((18.0 * s).round()),
        );
    });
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
