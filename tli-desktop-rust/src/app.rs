use crate::assets::{
    default_gear_slot_icon_url, format_memory_base_stat_scaled, memory_base_options,
    memory_enhance_meta, memory_icon_for_level, skill_tags_match_all, traits_for_hero, IconCache,
    DRAGON_SPRITE_ICON, DUMMY_SPRITE_ICON, HERO_PRESETS, MEMORY_FIXED_AFFIXES,
    MEMORY_RANDOM_AFFIXES, PASSIVE_SKILL_FILTER_TAGS, SKILL_FILTER_TAGS,
};
use crate::dragon::{
    dragon_exact_layers, dragon_progress_from_total_damage, estimate_dragon_summary,
    format_layer_count, DRAGON_DURATION_SECS, DRAGON_EARLY_BURST_SECS,
};
use crate::gear_ui::{show_gear_editor_modal, GearEditorState, GearModalAction};
use crate::analysis_prompt::{
    build_diff_section, build_full_analysis_summary as build_prompt_summary, estimate_tokens,
};
use crate::calculator::{
    calculate_build_dps, calculate_marginal_gains, compare_builds,
    support_level_seal_and_aura_summary, BucketSourceItem, BuildDiff, DpsResult,
    MarginalGainEntry,
};
use crate::llm::{
    analyze_build_with_llm_focus, build_analysis_prompt_with_focus, fetch_available_models,
    test_llm_connection, AnalysisPromptFocus, ConnectionTestResult, LlmConfig, LlmProviderKind,
};
use crate::models::{
    default_conditions, BuildContext, DamageBucket, EquipmentItem, GearKind, GearSlot,
    HeroMemorySlot, SkillLinkSlot, SupportCategory, SupportGem,
};
use serde::{Deserialize, Serialize};
use std::collections::hash_map::DefaultHasher;
use std::collections::VecDeque;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::Instant;
use crate::pact_ui::{show_pact_board_editor, PactUiState};
use crate::slate_ui::{SlateEditorUiState, SLATE_MODAL_FIXED_H, SLATE_MODAL_FIXED_W};
use crate::talent_ui::{show_talent_page, TalentUiState};
use crate::tlidb_skills::{
    find_modular_affix, modular_support_meta, resolve_skill_icon_url, ActiveSkillEntry,
    FULL_ACTIVE_SKILLS, FULL_PASSIVE_SKILLS, FULL_SUPPORT_SKILLS, MODULAR_AFFIX_POOL,
};
use crate::tlidb_revival::{available_revival_indices, get_revival_affix, TLIDB_REVIVAL_AFFIXES};
use crate::tlidb_traits::find_hero_trait_spec;
use crate::ui_widgets::{
    beveled_panel, memory_quality_colors, paint_91tob_memory_slot, paint_91tob_trait_icon,
    paint_beveled_frame, paint_constellation_web, paint_image_contain,
    paint_licorice_elixir_capsule,
    paint_image_cover, paint_skill_hex_slot, paint_support_hex_slot, pill_badge,
    revival_tier_color,
    scaled_font, scaled_size, set_ctx_font_scale, titled_bronze_panel, ui_font_scale, ARCANE_BLUE,
    ARCANE_CYAN, BG_CANVAS, BG_INNER_CARD, BG_PANEL_DARK, BG_RAIL, BRONZE_BORDER, BRONZE_DARK,
    EMBER_GOLD, EMBER_ORANGE, GREEN_UP, RARITY_LEGENDARY, RARITY_PRECIOUS, RARITY_RARE, RED_DOWN,
    STEEL_BORDER, STEEL_DARK, TEXT_LIGHT, TEXT_MUTED,
};
use eframe::egui;

/// 統一格式化具備上限的百分比數值：溢出時顯示 `(總 X%)`。
fn format_capped_pct(eff: f64, uncapped: f64, cap: f64, decimals: usize) -> String {
    if uncapped > cap + 0.05 {
        format!("{:.*}% (總 {:.*}%)", decimals, eff, decimals, uncapped)
    } else {
        format!("{:.*}%", decimals, eff)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavPage {
    Armory,
    Talents,
    Slates,
    PactAndFate,
    Follower,
    Settings,
}

impl NavPage {
    fn all() -> &'static [(NavPage, crate::ui_icons::IconKind, &'static str)] {
        use crate::ui_icons::IconKind;
        &[
            (NavPage::Armory, IconKind::Flame, "軍械庫"),
            (NavPage::Talents, IconKind::Star, "天賦"),
            (NavPage::Slates, IconKind::Slate, "神格石板"),
            (NavPage::PactAndFate, IconKind::Paw, "契靈天命"),
            (NavPage::Follower, IconKind::Shield, "追隨者"),
            (NavPage::Settings, IconKind::Gear, "設定"),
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
    ModularAffixPicker(usize),
    SupportPicker {
        skill: SkillSlotRef,
        support_idx: usize,
    },
    Equipment(GearSlot),
    #[allow(dead_code)]
    SlateEditor,
    ConfirmReset,
    FeedbackReport,
    UpdateDialog,
}

const FEEDBACK_FORM_PREFILL_URL: &str =
    "https://docs.google.com/forms/d/e/1FAIpQLSf1WKYWpq7X-4iqm2D9pFKiX-1DGAAr9GLRNPedVdf9FGB8yw/viewform?usp=pp_url&entry.1801018203=%E6%95%B8%E5%80%BC%E8%A8%88%E7%AE%97%E9%8C%AF%E8%AA%A4&entry.863961979=1&entry.1275583490=2&entry.1428342062=3&entry.1067720618=4&entry.2065699633=5";
const FEEDBACK_ENTRY_CATEGORY: &str = "entry.1801018203";
const FEEDBACK_ENTRY_DESC: &str = "entry.863961979";
const FEEDBACK_ENTRY_EXPECTED: &str = "entry.1275583490";
const FEEDBACK_ENTRY_ENV: &str = "entry.1428342062";
const FEEDBACK_ENTRY_SNAPSHOT: &str = "entry.1067720618";
const FEEDBACK_ENTRY_CONTACT: &str = "entry.2065699633";

const FEEDBACK_CATEGORIES: &[&str] = &[
    "數值計算錯誤",
    "功能邏輯 Bug",
    "UI 顯示與操作體驗",
    "其他待確認項目",
];

#[derive(Debug, Clone)]
struct FeedbackReportState {
    category_idx: usize,
    description: String,
    expected_vs_actual: String,
    contact: String,
    include_bd_snapshot: bool,
    submitting: bool,
    submit_status: Option<Result<String, String>>,
}

impl Default for FeedbackReportState {
    fn default() -> Self {
        Self {
            category_idx: 0,
            description: String::new(),
            expected_vs_actual: String::new(),
            contact: String::new(),
            include_bd_snapshot: true,
            submitting: false,
            submit_status: None,
        }
    }
}

fn feedback_form_view_url() -> &'static str {
    FEEDBACK_FORM_PREFILL_URL
        .split('?')
        .next()
        .unwrap_or(FEEDBACK_FORM_PREFILL_URL)
}

fn feedback_form_submit_url() -> String {
    feedback_form_view_url().replace("/viewform", "/formResponse")
}

fn encode_form_component(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char);
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

fn encode_form_urlencoded(pairs: &[(&str, &str)]) -> String {
    pairs
        .iter()
        .map(|(k, v)| format!("{}={}", encode_form_component(k), encode_form_component(v)))
        .collect::<Vec<_>>()
        .join("&")
}

fn truncate_chars_safe(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max_chars).collect();
    out.push_str("\n...（快照過長已截斷）");
    out
}

fn submit_feedback_google_form(pairs: Vec<(&'static str, String)>) -> Result<(), String> {
    let borrowed: Vec<(&str, &str)> = pairs.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let body = encode_form_urlencoded(&borrowed);
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|e| format!("建立 HTTP 用戶端失敗：{}", e))?;
    let resp = client
        .post(feedback_form_submit_url())
        .header("Content-Type", "application/x-www-form-urlencoded; charset=utf-8")
        .body(body)
        .send()
        .map_err(|e| format!("無法連線至 Google 表單：{}", e))?;
    if resp.status().is_success() {
        Ok(())
    } else {
        Err(format!("表單回傳異常狀態碼：HTTP {}", resp.status().as_u16()))
    }
}

/// 火炬之光：無限 訓練木樁「無敵二號」4 檔等級（抗性% / 護甲減傷%，非物理護甲有效率預設 60%）
const DUMMY_LEVEL_PRESETS: &[(u8, &str, f64, f64)] = &[
    (40, "Lv.40 木樁（抗性 0% · 護甲 20%）", 0.0, 20.0),
    (60, "Lv.60 木樁（抗性 20% · 護甲 40%）", 20.0, 40.0),
    (75, "Lv.75 木樁（抗性 40% · 護甲 60%）", 40.0, 60.0),
    (85, "Lv.85 木樁（抗性 60% · 護甲 80%）", 60.0, 80.0),
];

fn dummy_preset_for_level(level: u8) -> (u8, &'static str, f64, f64) {
    DUMMY_LEVEL_PRESETS
        .iter()
        .copied()
        .find(|&(lv, _, _, _)| lv == level)
        .unwrap_or((85, "Lv.85 木樁（抗性 60% · 護甲 80%）", 60.0, 80.0))
}

#[derive(Debug, Clone)]
struct FloatingDmgText {
    x_norm: f32,
    y_offset: f32,
    age: f32,
    max_age: f32,
    text: String,
    color: egui::Color32,
    font_size: f32,
}

/// 停靠式打樁面板模式：無敵二號木樁 vs 首領征伐·邪龍（金色浩劫·奧達克）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DummySimMode {
    Dummy,
    Dragon,
}

#[derive(Debug, Clone)]
struct DummySimState {
    /// 是否停靠顯示於左側＋中間欄（保留右側「數值與計算面板」全程可見且可操作）
    dock_open: bool,
    mode: DummySimMode,
    dragon_finished: bool,
    running: bool,
    speed_mult: f32,
    dummy_level: u8,
    elapsed_sec: f64,
    total_damage: f64,
    hit_count: u64,
    crit_count: u64,
    double_count: u64,
    hit_accumulator: f64,
    sample_accumulator: f64,
    peak_sample_accumulator: f64,
    /// 上次觸發「近 5 秒內 1 秒累積總傷新高（無上限／邪龍基準）」紅字的模擬時間
    last_red_peak_time: f64,
    hit_flash: f32,
    rng_state: u64,
    recent_hits: VecDeque<(f64, f64)>,
    recent_1s_samples: VecDeque<(f64, f64)>,
    /// 近 4 秒（或更大視窗）真實消耗紀錄：`(sim_time, mana_spent, life_spent)`
    recent_spends: VecDeque<(f64, f64, f64)>,
    /// 目前動態疊加相對於計算引擎穩態 DPS 的即時倍率（無消耗類疊加時固定 1.0）
    last_ramp_mult: f64,
    dps_history: VecDeque<(f64, f64)>,
    /// 邪龍衝層曲線歷史：`(sim_time, exact_layers)`，完整保留 0–180s
    layer_history: VecDeque<(f64, f64)>,
    floating_nums: Vec<FloatingDmgText>,
    last_frame_time: Option<Instant>,
    // 資源消耗流派（耗血 / 萬藍）即時血條與魔條狀態
    enable_resource_sim: bool,
    resource_initialized: bool,
    current_life: f64,
    current_mana: f64,
    max_unsealed_life: f64,
    max_unsealed_mana: f64,
    stalled_sec: f64,
    stall_reason: Option<String>,
}

impl Default for DummySimState {
    fn default() -> Self {
        let mut layer_history = VecDeque::new();
        layer_history.push_back((0.0, 0.0));
        Self {
            dock_open: false,
            mode: DummySimMode::Dummy,
            dragon_finished: false,
            running: false,
            speed_mult: 1.0,
            dummy_level: 85,
            elapsed_sec: 0.0,
            total_damage: 0.0,
            hit_count: 0,
            crit_count: 0,
            double_count: 0,
            hit_accumulator: 0.0,
            sample_accumulator: 0.0,
            peak_sample_accumulator: 0.0,
            last_red_peak_time: -1.0,
            hit_flash: 0.0,
            rng_state: 0x9E37_79B9_7F4A_7C15,
            recent_hits: VecDeque::new(),
            recent_1s_samples: VecDeque::new(),
            recent_spends: VecDeque::new(),
            last_ramp_mult: 1.0,
            dps_history: VecDeque::new(),
            layer_history,
            floating_nums: Vec::new(),
            last_frame_time: None,
            enable_resource_sim: true,
            resource_initialized: false,
            current_life: 0.0,
            current_mana: 0.0,
            max_unsealed_life: 0.0,
            max_unsealed_mana: 0.0,
            stalled_sec: 0.0,
            stall_reason: None,
        }
    }
}

impl DummySimState {
    fn reset(&mut self) {
        self.dragon_finished = false;
        self.elapsed_sec = 0.0;
        self.total_damage = 0.0;
        self.hit_count = 0;
        self.crit_count = 0;
        self.double_count = 0;
        self.hit_accumulator = 0.0;
        self.sample_accumulator = 0.0;
        self.peak_sample_accumulator = 0.0;
        self.last_red_peak_time = -1.0;
        self.hit_flash = 0.0;
        self.recent_hits.clear();
        self.recent_1s_samples.clear();
        self.recent_spends.clear();
        self.last_ramp_mult = 1.0;
        self.dps_history.clear();
        self.layer_history.clear();
        self.layer_history.push_back((0.0, 0.0));
        self.floating_nums.clear();
        self.last_frame_time = if self.running { Some(Instant::now()) } else { None };
        self.resource_initialized = false;
        self.stalled_sec = 0.0;
        self.stall_reason = None;
    }

    fn recent_spend_in_window(&self, window_secs: f64) -> (f64, f64) {
        let cutoff = self.elapsed_sec - window_secs.max(0.5);
        let mut mana = 0.0_f64;
        let mut life = 0.0_f64;
        for &(t, m, l) in self.recent_spends.iter().rev() {
            if t < cutoff {
                break;
            }
            mana += m;
            life += l;
        }
        (mana, life)
    }

    /// 計算單條「最近消耗類動態疊加」的 `(目前層數, 相對穩態比例)`
    fn eval_dynamic_stack(
        &self,
        ds: &crate::calculator::DynamicStackSnapshot,
    ) -> (f64, f64, f64) {
        let (mana_w, life_w) = self.recent_spend_in_window(ds.window_secs);
        let actual_spent = if ds.resource == "life" { life_w } else { mana_w };
        let metric = if ds.unit_is_pct {
            if ds.pool_max > 0.0 {
                (actual_spent / ds.pool_max) * 100.0
            } else {
                0.0
            }
        } else {
            actual_spent
        };
        let raw_cur = (metric / ds.step.max(1e-6)).floor().max(0.0);
        let cur_stacks = if let Some(cap) = ds.stack_cap {
            raw_cur.min(cap)
        } else {
            raw_cur
        };
        let ratio = if !self.enable_resource_sim {
            1.0
        } else if ds.steady_stacks > 0.0 {
            let r = (cur_stacks / ds.steady_stacks).max(0.0);
            if ds.stack_cap.is_none() {
                r.min(2.5)
            } else {
                r.min(1.0)
            }
        } else if ds.steady_spent_abs > 1e-6 {
            (actual_spent / ds.steady_spent_abs).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (actual_spent, cur_stacks, ratio)
    }

    /// 依近 4 秒真實消耗計算動態疊加相對於穩態面板 DPS 的即時倍率（零卡頓，無消耗類詞條固定 1.0）
    fn compute_ramp_multiplier(
        &self,
        stacks: &[crate::calculator::DynamicStackSnapshot],
        base_flat_avg: f64,
        total_inc_pct: f64,
    ) -> f64 {
        if !self.enable_resource_sim || stacks.is_empty() {
            return 1.0;
        }
        let mut flat_delta = 0.0_f64;
        let mut inc_delta = 0.0_f64;
        let mut more_mult = 1.0_f64;
        for ds in stacks {
            let (_, _, ratio) = self.eval_dynamic_stack(ds);
            if (ratio - 1.0).abs() < 1e-4 {
                continue;
            }
            if ds.delta_flat_avg.abs() > 1e-6 {
                flat_delta += ds.delta_flat_avg * (ratio - 1.0);
            }
            if ds.delta_inc_pct.abs() > 1e-6 {
                inc_delta += ds.delta_inc_pct * (ratio - 1.0);
            }
            if ds.delta_more_pct.abs() > 1e-6 {
                let steady_m = (1.0 + ds.delta_more_pct / 100.0).max(0.05);
                let cur_m = (1.0 + ds.delta_more_pct * ratio / 100.0).max(0.05);
                more_mult *= cur_m / steady_m;
            }
        }
        let flat_mult = if base_flat_avg > 1e-6 {
            ((base_flat_avg + flat_delta) / base_flat_avg).clamp(0.05, 4.0)
        } else {
            1.0
        };
        let inc_denom = (100.0 + total_inc_pct).max(1.0);
        let inc_mult = ((inc_denom + inc_delta) / inc_denom).clamp(0.05, 4.0);
        (flat_mult * inc_mult * more_mult).clamp(0.10, 4.0)
    }

    fn next_rand_f64(&mut self) -> f64 {
        let mut x = if self.rng_state == 0 { 0x9E37_79B9_7F4A_7C15 } else { self.rng_state };
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng_state = x;
        ((x >> 11) as f64) * (1.0 / ((1u64 << 53) as f64))
    }

    fn cycle_avg_dps(&self) -> f64 {
        if self.elapsed_sec > 0.05 {
            let v = self.total_damage / self.elapsed_sec;
            if v > 1e-6 { v } else { 0.0 }
        } else {
            0.0
        }
    }

    fn avg_5s_dps(&self) -> f64 {
        if self.elapsed_sec <= 0.05 {
            return 0.0;
        }
        let sum: f64 = self.recent_hits.iter().map(|(_, d)| *d).sum();
        let v = sum / self.elapsed_sec.min(5.0).max(0.1);
        if v > 1e-6 { v } else { 0.0 }
    }

    fn peak_5s_dps(&self) -> f64 {
        let v = self
            .recent_1s_samples
            .iter()
            .map(|(_, v)| *v)
            .fold(0.0_f64, f64::max)
            .max(self.avg_5s_dps());
        if v > 1e-6 { v } else { 0.0 }
    }

    fn current_1s_dps(&self) -> f64 {
        if self.elapsed_sec <= 0.05 {
            return 0.0;
        }
        let cutoff = self.elapsed_sec - 1.0;
        let sum: f64 = self
            .recent_hits
            .iter()
            .rev()
            .take_while(|(t, _)| *t >= cutoff)
            .map(|(_, d)| *d)
            .sum();
        let v = sum / self.elapsed_sec.min(1.0).max(0.1);
        if v > 1e-6 { v } else { 0.0 }
    }

    #[allow(clippy::too_many_arguments)]
    fn step(
        &mut self,
        avg_hit: f64,
        effective_speed: f64,
        crit_factor: f64,
        crit_chance_pct: f64,
        crit_dmg_pct: f64,
        double_factor: f64,
        double_chance_pct: f64,
        lucky_damage_mult: f64,
        lucky_rolls: i8,
        hit_min_ratio: f64,
        hit_max_ratio: f64,
        sustain: &crate::calculator::ResourceSustainSummary,
        dynamic_stacks: &[crate::calculator::DynamicStackSnapshot],
        base_flat_avg: f64,
        total_inc_pct: f64,
    ) {
        let now = Instant::now();
        let real_dt = match self.last_frame_time {
            Some(prev) => now.duration_since(prev).as_secs_f64().min(0.1),
            None => 0.016,
        };
        self.last_frame_time = Some(now);

        // 同步可用未封印血／藍上限（重置或配裝變動時自動補滿）
        if !self.resource_initialized
            || (self.max_unsealed_life - sustain.unsealed_life).abs() > 1.0
            || (self.max_unsealed_mana - sustain.unsealed_mana).abs() > 1.0
        {
            self.max_unsealed_life = sustain.unsealed_life.max(1.0);
            self.max_unsealed_mana = sustain.unsealed_mana.max(0.0);
            if !self.resource_initialized {
                self.current_life = self.max_unsealed_life;
                self.current_mana = self.max_unsealed_mana;
                self.resource_initialized = true;
            } else {
                self.current_life = self.current_life.min(self.max_unsealed_life);
                self.current_mana = self.current_mana.min(self.max_unsealed_mana);
            }
        }

        // Update floating text animations even on small dt
        for f in &mut self.floating_nums {
            f.age += real_dt as f32;
            f.y_offset += (real_dt as f32) * 58.0;
        }
        self.floating_nums.retain(|f| f.age < f.max_age);
        self.hit_flash = (self.hit_flash - (real_dt as f32) * 5.0).max(0.0);

        if !self.running
            || avg_hit <= 0.0
            || effective_speed <= 0.0
            || (self.mode == DummySimMode::Dragon && self.dragon_finished)
        {
            return;
        }

        let raw_sim_dt = real_dt * (self.speed_mult as f64);
        let total_sim_dt = if self.mode == DummySimMode::Dragon {
            raw_sim_dt.min((DRAGON_DURATION_SECS - self.elapsed_sec).max(0.0))
        } else {
            raw_sim_dt
        };
        if total_sim_dt <= 1e-9 {
            return;
        }

        // 高倍速（10x / 30x）以 <= 0.08s 子步推進，防止單步 hit_weight 過大誤判卡藍並確保 0–30s 衝層曲線平滑
        let sub_steps = (total_sim_dt / 0.08).ceil().clamp(1.0, 24.0) as u32;
        let sim_dt = total_sim_dt / (sub_steps as f64);
        for _ in 0..sub_steps {
            self.step_sim_slice(
                sim_dt,
                avg_hit,
                effective_speed,
                crit_factor,
                crit_chance_pct,
                crit_dmg_pct,
                double_factor,
                double_chance_pct,
                lucky_damage_mult,
                lucky_rolls,
                hit_min_ratio,
                hit_max_ratio,
                sustain,
                dynamic_stacks,
                base_flat_avg,
                total_inc_pct,
            );
        }

        if self.mode == DummySimMode::Dragon && self.elapsed_sec >= DRAGON_DURATION_SECS - 1e-6 {
            self.elapsed_sec = DRAGON_DURATION_SECS;
            self.running = false;
            self.dragon_finished = true;
            self.layer_history
                .push_back((DRAGON_DURATION_SECS, dragon_exact_layers(self.total_damage)));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_sim_slice(
        &mut self,
        sim_dt: f64,
        avg_hit: f64,
        effective_speed: f64,
        crit_factor: f64,
        crit_chance_pct: f64,
        crit_dmg_pct: f64,
        double_factor: f64,
        double_chance_pct: f64,
        lucky_damage_mult: f64,
        lucky_rolls: i8,
        hit_min_ratio: f64,
        hit_max_ratio: f64,
        sustain: &crate::calculator::ResourceSustainSummary,
        dynamic_stacks: &[crate::calculator::DynamicStackSnapshot],
        base_flat_avg: f64,
        total_inc_pct: f64,
    ) {
        let start_t = self.elapsed_sec;
        self.elapsed_sec += sim_dt;
        self.hit_accumulator += sim_dt * effective_speed;

        let sustained_mana_drain_only = sustain.mana_drain_per_sec.max(0.0);
        let sustained_life_drain_only =
            (sustain.life_cost_per_sec - sustain.life_cost_per_cast * sustain.casts_per_sec).max(0.0);
        let net_continuous_mana_sec = sustain.mana_regen_per_sec - sustained_mana_drain_only;
        let net_continuous_life_sec = sustain.life_regen_per_sec - sustained_life_drain_only;

        let raw_hits = self.hit_accumulator.floor() as u64;
        self.hit_accumulator -= raw_hits as f64;
        let sim_iters = raw_hits.min(250) as u32;
        let hit_weight = if sim_iters > 0 && raw_hits > 250 {
            (raw_hits as f64) / (sim_iters as f64)
        } else {
            1.0
        };
        if sim_iters == 0 {
            let prev_m = self.current_mana;
            let prev_l = self.current_life;
            self.current_mana = (self.current_mana + net_continuous_mana_sec * sim_dt)
                .clamp(0.0, self.max_unsealed_mana);
            self.current_life = (self.current_life + net_continuous_life_sec * sim_dt)
                .clamp(1.0, self.max_unsealed_life);
            if sustained_mana_drain_only > 0.0 || sustained_life_drain_only > 0.0 {
                let m_burn = if self.enable_resource_sim {
                    (sustained_mana_drain_only * sim_dt).min(prev_m)
                } else {
                    sustained_mana_drain_only * sim_dt
                };
                let l_burn = if self.enable_resource_sim {
                    (sustained_life_drain_only * sim_dt).min((prev_l - 1.0).max(0.0))
                } else {
                    sustained_life_drain_only * sim_dt
                };
                if m_burn > 1e-4 || l_burn > 1e-4 {
                    self.recent_spends.push_back((start_t + sim_dt, m_burn, l_burn));
                }
            }
        }

        // 均攤至單次模擬命中的消耗與擊中回復（迸發技能依觸發頻率均攤，不重複扣費）
        let mana_cost_per_hit = (sustain.mana_cost_per_cast * sustain.casts_per_sec) / effective_speed.max(1e-6);
        let life_cost_per_hit = (sustain.life_cost_per_cast * sustain.casts_per_sec) / effective_speed.max(1e-6);
        let mana_gain_per_hit = sustain.mana_on_hit_per_sec / effective_speed.max(1e-6);
        let life_gain_per_hit = sustain.life_leech_per_sec / effective_speed.max(1e-6);
        let dt_per_iter = if sim_iters > 0 {
            sim_dt / (sim_iters as f64)
        } else {
            0.0
        };

        let ramp_mult = self.compute_ramp_multiplier(dynamic_stacks, base_flat_avg, total_inc_pct);
        self.last_ramp_mult = ramp_mult;
        let non_crit_base = avg_hit
            / (crit_factor.max(1e-6) * double_factor.max(1e-6) * lucky_damage_mult.max(1e-6))
            * ramp_mult;
        let crit_p = (crit_chance_pct / 100.0).clamp(0.0, 1.0);
        let crit_mult = (crit_dmg_pct / 100.0).max(1.0);
        let dd_p = (double_chance_pct / 100.0).clamp(0.0, 1.0);
        let span = (hit_max_ratio - hit_min_ratio).max(0.0);

        let mut stalled_iters: u32 = 0;
        let mut frame_stall_reason: Option<&'static str> = None;

        for i in 0..sim_iters {
            let frac = if sim_iters > 1 {
                (i as f64 + 1.0) / (sim_iters as f64)
            } else {
                1.0
            };
            let hit_t = start_t + sim_dt * frac;
            let pre_m = self.current_mana;
            let pre_l = self.current_life;
            // 將自然回復與持續扣費細分到每次時間片，避免魔力封印剩餘很少但回藍大於消耗時在 5x 倍速被誤判卡藍
            self.current_mana = (self.current_mana + net_continuous_mana_sec * dt_per_iter)
                .clamp(0.0, self.max_unsealed_mana);
            self.current_life = (self.current_life + net_continuous_life_sec * dt_per_iter)
                .clamp(1.0, self.max_unsealed_life);

            let cont_m_burn = if self.enable_resource_sim {
                (sustained_mana_drain_only * dt_per_iter).min(pre_m)
            } else {
                sustained_mana_drain_only * dt_per_iter
            };
            let cont_l_burn = if self.enable_resource_sim {
                (sustained_life_drain_only * dt_per_iter).min((pre_l - 1.0).max(0.0))
            } else {
                sustained_life_drain_only * dt_per_iter
            };

            let mut spent_mana_iter = cont_m_burn;
            let mut spent_life_iter = cont_l_burn;
            if self.enable_resource_sim {
                let need_mana = mana_cost_per_hit * hit_weight;
                let need_life = life_cost_per_hit * hit_weight;
                // 觸發類技能無視魔力限制（0 藍也能照常觸發，藍條仍會扣減再隨回藍補上）
                let mana_ok = if sustain.is_auto_triggered {
                    true
                } else if sustain.mana_cost_per_cast > self.max_unsealed_mana + 1e-6
                    && sustain.mana_cost_per_cast > 0.0
                {
                    false
                } else {
                    need_mana <= 1e-6 || self.current_mana + 1e-6 >= need_mana
                };
                let life_ok = if sustain.life_cost_per_cast >= self.max_unsealed_life
                    && sustain.life_cost_per_cast > 0.0
                {
                    false
                } else {
                    need_life <= 1e-6 || self.current_life > need_life + 1.0
                };
                if !mana_ok || !life_ok {
                    if spent_mana_iter > 1e-4 || spent_life_iter > 1e-4 {
                        self.recent_spends.push_back((hit_t, spent_mana_iter, spent_life_iter));
                    }
                    stalled_iters += 1;
                    frame_stall_reason = Some(if !life_ok { "缺血停火" } else { "卡藍停火" });
                    continue;
                }
                let actual_need_m = need_mana.min(self.current_mana);
                let actual_need_l = need_life.min((self.current_life - 1.0).max(0.0));
                spent_mana_iter += actual_need_m;
                spent_life_iter += actual_need_l;
                self.current_mana = (self.current_mana - need_mana).max(0.0);
                if !sustain.cur_mana_cost_entries.is_empty() && self.current_mana > 1e-6 {
                    let hit_dt = 1.0 / effective_speed.max(1e-6);
                    let cast_ratio = (sustain.casts_per_sec / effective_speed.max(1e-6)).clamp(0.0, 1.0);
                    let mut rem_ratio = 1.0_f64;
                    for &(pct, icd) in &sustain.cur_mana_cost_entries {
                        if pct <= 1e-6 {
                            continue;
                        }
                        let trig_frac = icd
                            .filter(|&s| s > 1e-6)
                            .map(|s| (hit_dt / s).min(1.0))
                            .unwrap_or(1.0);
                        let p = ((pct / 100.0) * trig_frac * cast_ratio).clamp(0.0, 0.9999);
                        rem_ratio *= 1.0 - p;
                    }
                    let total_keep = rem_ratio.clamp(0.0, 1.0).powf(hit_weight.max(0.0));
                    let cur_burn = (self.current_mana * (1.0 - total_keep)).clamp(0.0, self.current_mana);
                    self.current_mana -= cur_burn;
                    spent_mana_iter += cur_burn;
                }
                self.current_mana = (self.current_mana + mana_gain_per_hit * hit_weight)
                    .clamp(0.0, self.max_unsealed_mana);
                self.current_life = (self.current_life - need_life + life_gain_per_hit * hit_weight)
                    .clamp(1.0, self.max_unsealed_life);
            } else {
                let extra_cur_sec =
                    (sustain.mana_cost_per_sec - sustain.mana_drain_per_sec - sustain.mana_cost_per_cast * sustain.casts_per_sec).max(0.0);
                spent_mana_iter +=
                    (mana_cost_per_hit + extra_cur_sec / effective_speed.max(1e-6)) * hit_weight;
                spent_life_iter += life_cost_per_hit * hit_weight;
            }
            if spent_mana_iter > 1e-4 || spent_life_iter > 1e-4 {
                self.recent_spends.push_back((hit_t, spent_mana_iter, spent_life_iter));
            }

            let r1 = hit_min_ratio + self.next_rand_f64() * span;
            let roll = if lucky_rolls >= 3 {
                let r2 = hit_min_ratio + self.next_rand_f64() * span;
                let r3 = hit_min_ratio + self.next_rand_f64() * span;
                r1.max(r2).max(r3)
            } else if lucky_rolls == 2 {
                let r2 = hit_min_ratio + self.next_rand_f64() * span;
                r1.max(r2)
            } else if lucky_rolls <= -2 {
                let r2 = hit_min_ratio + self.next_rand_f64() * span;
                r1.min(r2)
            } else {
                r1
            };

            let is_crit = self.next_rand_f64() < crit_p;
            let is_double = self.next_rand_f64() < dd_p;

            let mut dmg = non_crit_base * roll;
            if is_crit {
                dmg *= crit_mult;
                self.crit_count += 1;
            }
            if is_double {
                dmg *= 2.0;
                self.double_count += 1;
            }

            let weighted_dmg = dmg * hit_weight;
            self.hit_count += 1;
            self.total_damage += weighted_dmg;
            self.recent_hits.push_back((hit_t, weighted_dmg));
            self.hit_flash = 1.0;

            // Spawn floating combat damage number (cap at 6 & maximize spacing so single hits stay legible)
            if self.floating_nums.len() < 6 && (sim_iters <= 2 || i == sim_iters - 1 || is_double) {
                let mut best_x = 0.5_f32;
                let mut best_y = 0.0_f32;
                let mut best_min_dist = -1.0_f32;
                for _ in 0..8 {
                    let cx = 0.12 + (self.next_rand_f64() as f32) * 0.76;
                    let cy = -36.0 + (self.next_rand_f64() as f32) * 70.0;
                    let min_d = if self.floating_nums.is_empty() {
                        999.0
                    } else {
                        self.floating_nums
                            .iter()
                            .map(|f| {
                                let dx = (cx - f.x_norm) * 240.0;
                                let dy = (cy - f.y_offset) * 1.4;
                                dx.hypot(dy)
                            })
                            .fold(f32::INFINITY, f32::min)
                    };
                    if min_d > best_min_dist {
                        best_min_dist = min_d;
                        best_x = cx;
                        best_y = cy;
                    }
                }
                let (label, color, font_size) = if is_double && is_crit {
                    (format!("{} 雙倍暴擊!!", format_dps_human(dmg)), egui::Color32::from_rgb(255, 118, 66), 17.0)
                } else if is_double {
                    (format!("{} 雙倍!!", format_dps_human(dmg)), EMBER_ORANGE, 15.5)
                } else if is_crit {
                    (format!("{} 暴擊!", format_dps_human(dmg)), EMBER_GOLD, 15.0)
                } else {
                    (format_dps_human(dmg), TEXT_LIGHT, 13.0)
                };
                self.floating_nums.push(FloatingDmgText {
                    x_norm: best_x,
                    y_offset: best_y,
                    age: 0.0,
                    max_age: 0.95,
                    text: label,
                    color,
                    font_size,
                });
            }
        }

        if sim_iters > 0 {
            if stalled_iters > 0 {
                self.stalled_sec += sim_dt * (stalled_iters as f64) / (sim_iters as f64);
                self.stall_reason = frame_stall_reason.map(|s| s.to_string());
            } else {
                self.stall_reason = None;
            }
        }

        // Trim rolling 5s hit window & dynamic spend window
        let cutoff_5s = self.elapsed_sec - 5.0;
        while let Some(&(t, _)) = self.recent_hits.front() {
            if t < cutoff_5s {
                self.recent_hits.pop_front();
            } else {
                break;
            }
        }
        let max_spend_win = dynamic_stacks
            .iter()
            .map(|d| d.window_secs)
            .fold(4.0_f64, f64::max)
            .max(4.0);
        let cutoff_spend = self.elapsed_sec - max_spend_win;
        while let Some(&(t, _, _)) = self.recent_spends.front() {
            if t < cutoff_spend {
                self.recent_spends.pop_front();
            } else {
                break;
            }
        }

        // Sample 1s DPS for 5s peak tracking (every 0.1s sim time)
        self.peak_sample_accumulator += sim_dt;
        if self.peak_sample_accumulator >= 0.1 {
            self.peak_sample_accumulator = 0.0;
            let prev_peak_1s = self
                .recent_1s_samples
                .iter()
                .map(|(_, v)| *v)
                .fold(0.0_f64, f64::max);
            let cur_1s = self.current_1s_dps();
            // 遊戲內紅字模擬（無上限／邪龍基準）：刷新近 5 秒內的 1 秒累積總傷新高時跳出亮紅大字
            if cur_1s > 0.0
                && cur_1s > prev_peak_1s
                && (self.last_red_peak_time < 0.0 || self.elapsed_sec - self.last_red_peak_time >= 0.45)
            {
                self.last_red_peak_time = self.elapsed_sec;
                if self.floating_nums.len() >= 6 {
                    self.floating_nums.remove(0);
                }
                let rx = 0.28 + (self.next_rand_f64() as f32) * 0.44;
                let ry = 18.0 + (self.next_rand_f64() as f32) * 24.0;
                self.floating_nums.push(FloatingDmgText {
                    x_norm: rx,
                    y_offset: ry,
                    age: 0.0,
                    max_age: 1.15,
                    text: format!("{} 1s總傷!", format_dps_human(cur_1s)),
                    color: egui::Color32::from_rgb(255, 68, 78),
                    font_size: 18.5,
                });
            }
            self.recent_1s_samples.push_back((self.elapsed_sec, cur_1s));
            while let Some(&(t, _)) = self.recent_1s_samples.front() {
                if t < cutoff_5s {
                    self.recent_1s_samples.pop_front();
                } else {
                    break;
                }
            }
        }

        // Sample live DPS chart point & dragon layer history every 0.25s sim time
        self.sample_accumulator += sim_dt;
        if self.sample_accumulator >= 0.25 {
            self.sample_accumulator = 0.0;
            let cur_plot_dps = self.avg_5s_dps().max(self.current_1s_dps() * 0.35 + self.avg_5s_dps() * 0.65);
            self.dps_history.push_back((self.elapsed_sec, cur_plot_dps));
            while self.dps_history.len() > 240 {
                self.dps_history.pop_front();
            }
            self.layer_history
                .push_back((self.elapsed_sec, dragon_exact_layers(self.total_damage)));
            while self.layer_history.len() > 800 {
                self.layer_history.pop_front();
            }
        }
    }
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
    BuildContext::blank()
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

pub enum BgCalcMsg {
    Diff {
        seq: u64,
        calc_hash: u64,
        diff: BuildDiff,
        reset_dummy: bool,
    },
    Gains {
        seq: u64,
        gains: Vec<MarginalGainEntry>,
    },
    DummyTarget {
        seq: u64,
        level: u8,
        calc_hash: u64,
        result: DpsResult,
    },
}

pub struct TliDesktopApp {
    baseline_bd: BuildContext,
    sandbox_bd: BuildContext,
    include_unverified: bool,
    nav_page: NavPage,
    right_tab: RightTab,
    active_modal: ActiveModal,
    selected_skill: SkillSlotRef,
    follower_ui_state: crate::follower_ui::FollowerUiState,
    icon_cache: IconCache,

    // Cached DPS & Marginal Gains (ONLY recomputed when user clicks「計算面板傷害」or presses F5!)
    last_calc_hash: u64,
    calc_pending: bool,
    cached_diff: Arc<BuildDiff>,
    cached_gains: Vec<MarginalGainEntry>,
    last_applied_font_scale: f32,

    // Background async DPS recalculation (prevents UI freeze when toggling dummy / changing dummy level)
    bg_calc_seq: u64,
    bg_calc_running: bool,
    bg_calc_tx: Sender<BgCalcMsg>,
    bg_calc_rx: Receiver<BgCalcMsg>,
    // 獨立打樁木樁目標快取（Lv.40/60/75 獨立計算，絕不改寫主構築 Lv.85 基準）
    dummy_target_seq: u64,
    dummy_target_pending_key: Option<(u8, u64)>,
    dummy_target_result: Option<(u8, u64, Arc<DpsResult>)>,
    // Cached prompt summary so Analysis tab does not rebuild long text every frame
    cached_prompt_summary: Option<(u64, AnalysisPromptFocus, String)>,

    // Debounced auto-save state
    has_user_session: bool,
    last_seen_hash: u64,
    last_saved_hash: u64,
    dirty_since: Option<Instant>,

    // Async AI Analysis & One-Click Copy Prompt state
    ai_analysis_running: bool,
    ai_analysis_result: String,
    ai_analysis_tx: Sender<Result<String, String>>,
    ai_analysis_rx: Receiver<Result<String, String>>,
    analysis_prompt_focus: AnalysisPromptFocus,
    analysis_copy_preview_open: bool,
    analysis_last_copied_feedback: String,

    // Async AI Connection Test & Universal Live Model Discovery
    show_api_key: bool,
    llm_test_running: bool,
    llm_test_status: Option<Result<String, String>>,
    llm_test_tx: Sender<Result<ConnectionTestResult, String>>,
    llm_test_rx: Receiver<Result<ConnectionTestResult, String>>,
    live_models_loading: bool,
    live_detected_models: Vec<String>,
    live_models_status: String,
    live_models_search: String,
    live_models_tx: Sender<Result<Vec<String>, String>>,
    live_models_rx: Receiver<Result<Vec<String>, String>>,

    // In-app Feedback Report (direct POST to Google Forms)
    feedback_state: FeedbackReportState,
    feedback_tx: Sender<Result<(), String>>,
    feedback_rx: Receiver<Result<(), String>>,

    // GitHub Releases 自動更新
    update_state: crate::updater::UpdateState,
    update_tx: Sender<crate::updater::UpdateMessage>,
    update_rx: Receiver<crate::updater::UpdateMessage>,
    update_auto_check_started: bool,

    // Modal search & filter state
    hero_search: String,
    memory_revival_search: String,
    memory_fixed_search: String,
    memory_random_search: String,
    memory_editor_base_levels: Option<[u8; 4]>,
    skill_search: String,
    skill_tag_filters: Vec<String>,
    support_search: String,
    support_cat_filter: usize, // 0=全部, 1=一般輔助, 2=觸媒, 3=華貴, 4=崇高
    support_only_matching_target: bool,
    // 91TOB-style Equipment Editor state
    gear_editor: GearEditorState,

    // Slate editor state (91TOB 6×6 Divinity Slate Editor)
    slate_editor_ui: SlateEditorUiState,
    // Pactspirit constellation board state (91TOB / in-game 3-sector Destiny Board)
    pact_ui: PactUiState,
    // 91TOB-style Talent Trees, Prisms & Inverse Image state
    talent_ui: TalentUiState,

    // Pluggable LLM config & UI font scale
    llm_config: LlmConfig,
    pub font_scale: f32,
    status_message: String,

    // Interactive Training Dummy Simulator (無敵二號 · 模擬打樁)
    dummy_sim: DummySimState,

    // Automated visual verification runner (--verify-ui <dir>)
    visual_verify: Option<VisualVerifyState>,
}

struct VisualVerifyState {
    out_dir: PathBuf,
    step: usize,
    settle_frames: u32,
    min_settle_frames: u32,
    waiting_screenshot: bool,
    just_captured_frame: bool,
    current_filename: String,
    current_category: String,
    current_desc: String,
    requested_viewport: [f32; 2],
    current_font_scale: f32,
    expect_dps_positive: bool,
    expect_dps_increased: bool,
    prev_dps: f64,
    entries: Vec<crate::visual_verify::VisualAuditEntry>,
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
                for bd in [&mut s.baseline_bd, &mut s.sandbox_bd] {
                    for slot in &mut bd.active_skills {
                        if slot.icon_url.is_empty() && !slot.name.is_empty() {
                            if let Some(entry) = FULL_ACTIVE_SKILLS.iter().find(|e| e.name == slot.name) {
                                slot.icon_url = resolve_skill_icon_url(entry.icon_url);
                            }
                        } else if !slot.icon_url.is_empty() && !slot.icon_url.starts_with("http") && !slot.icon_url.starts_with("asset://") {
                            slot.icon_url = resolve_skill_icon_url(&slot.icon_url);
                        }
                    }
                }
                s.baseline_bd.sync_main_skill_from_active_slot0();
                s.sandbox_bd.sync_main_skill_from_active_slot0();
                let _ = s.baseline_bd.sanitize_and_validate();
                let _ = s.sandbox_bd.sanitize_and_validate();
                s.baseline_bd.enforce_endgame_lv85_target();
                s.sandbox_bd.enforce_endgame_lv85_target();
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
        let cached_diff = Arc::new(compare_builds(&baseline_bd, &sandbox_bd, include_unverified));
        let cached_gains = calculate_marginal_gains(&sandbox_bd, include_unverified);
        let (bg_calc_tx, bg_calc_rx) = mpsc::channel();
        let (ai_analysis_tx, ai_analysis_rx) = mpsc::channel();
        let (llm_test_tx, llm_test_rx) = mpsc::channel();
        let (live_models_tx, live_models_rx) = mpsc::channel();
        let (feedback_tx, feedback_rx) = mpsc::channel();
        let (update_tx, update_rx) = mpsc::channel();

        Self {
            baseline_bd,
            sandbox_bd,
            include_unverified,
            nav_page: NavPage::Armory,
            right_tab: RightTab::Stats,
            active_modal: ActiveModal::None,
            selected_skill,
            follower_ui_state: Default::default(),
            icon_cache: IconCache::new(),
            last_calc_hash: calc_hash,
            calc_pending: false,
            cached_diff,
            cached_gains,
            last_applied_font_scale: font_scale,
            bg_calc_seq: 0,
            bg_calc_running: false,
            bg_calc_tx,
            bg_calc_rx,
            dummy_target_seq: 0,
            dummy_target_pending_key: None,
            dummy_target_result: None,
            cached_prompt_summary: None,
            has_user_session: restored,
            last_seen_hash: calc_hash,
            last_saved_hash: calc_hash,
            dirty_since: None,
            ai_analysis_running: false,
            ai_analysis_result: String::new(),
            ai_analysis_tx,
            ai_analysis_rx,
            analysis_prompt_focus: AnalysisPromptFocus::Comprehensive,
            analysis_copy_preview_open: false,
            analysis_last_copied_feedback: String::new(),
            show_api_key: false,
            llm_test_running: false,
            llm_test_status: None,
            llm_test_tx,
            llm_test_rx,
            live_models_loading: false,
            live_detected_models: Vec::new(),
            live_models_status: String::new(),
            live_models_search: String::new(),
            live_models_tx,
            live_models_rx,
            feedback_state: FeedbackReportState::default(),
            feedback_tx,
            feedback_rx,
            update_state: crate::updater::UpdateState::default(),
            update_tx,
            update_rx,
            update_auto_check_started: false,
            hero_search: String::new(),
            memory_revival_search: String::new(),
            memory_fixed_search: String::new(),
            memory_random_search: String::new(),
            memory_editor_base_levels: None,
            skill_search: String::new(),
            skill_tag_filters: Vec::new(),
            support_search: String::new(),
            support_cat_filter: 0,
            support_only_matching_target: true,
            gear_editor: GearEditorState::default(),
            slate_editor_ui: SlateEditorUiState::default(),
            pact_ui: PactUiState::default(),
            talent_ui: TalentUiState::default(),
            llm_config,
            font_scale,
            status_message: if restored {
                "已自動還原上次關閉前的構築紀錄（編輯將自動本地暫存）。".to_string()
            } else {
                "全新空白構築：請先選擇英雄、技能與裝備（操作後將自動本地暫存）。".to_string()
            },
            dummy_sim: DummySimState::default(),
            visual_verify: None,
        }
    }

    pub fn enable_visual_verify(&mut self, out_dir: PathBuf) {
        let _ = std::fs::create_dir_all(&out_dir);
        let init = default_initial_build();
        self.baseline_bd = init.clone();
        self.sandbox_bd = init;
        let h = compute_build_hash(&self.baseline_bd, &self.sandbox_bd, self.include_unverified);
        self.cached_diff = Arc::new(compare_builds(
            &self.baseline_bd,
            &self.sandbox_bd,
            self.include_unverified,
        ));
        self.cached_gains =
            calculate_marginal_gains(&self.sandbox_bd, self.include_unverified);
        self.cached_prompt_summary = None;
        self.last_calc_hash = h;
        self.last_seen_hash = h;
        self.last_saved_hash = h;
        self.calc_pending = false;
        self.dirty_since = None;
        self.has_user_session = false;
        self.status_message =
            "全新空白構築：請先選擇英雄、技能與裝備（操作後將自動本地暫存）。".to_string();
        self.visual_verify = Some(VisualVerifyState {
            out_dir,
            step: 0,
            settle_frames: 0,
            min_settle_frames: 8,
            waiting_screenshot: false,
            just_captured_frame: false,
            current_filename: String::new(),
            current_category: String::new(),
            current_desc: String::new(),
            requested_viewport: [1440.0, 800.0],
            current_font_scale: 1.0,
            expect_dps_positive: false,
            expect_dps_increased: false,
            prev_dps: 0.0,
            entries: Vec::new(),
        });
    }

    fn tick_visual_verify_prepare(&mut self, ctx: &egui::Context) {
        let Some(ref mut vv) = self.visual_verify else {
            return;
        };

        // 1. Check if a requested screenshot arrived
        let captured = ctx.input(|i| {
            i.events.iter().find_map(|ev| {
                if let egui::Event::Screenshot { image, .. } = ev {
                    Some(image.clone())
                } else {
                    None
                }
            })
        });

        if let Some(color_img) = captured {
            let w = color_img.width() as u32;
            let h = color_img.height() as u32;
            let mut rgba = Vec::with_capacity((w * h * 4) as usize);
            for px in &color_img.pixels {
                rgba.extend_from_slice(&px.to_array());
            }
            if let Some(buf) = image::RgbaImage::from_raw(w, h, rgba) {
                let path = vv.out_dir.join(&vv.current_filename);
                let _ = buf.save(path);
            }
            vv.step += 1;
            vv.settle_frames = 0;
            vv.waiting_screenshot = false;
            vv.just_captured_frame = true;
            ctx.request_repaint();
            return;
        }

        if vv.waiting_screenshot {
            ctx.request_repaint();
            return;
        }

        // 2. Setup scene on frame 0 of each step
        let step = vv.step;
        let settle = vv.settle_frames;
        let mut need_recalc = false;
        let mut finish_now = false;
        if settle == 0 {
            vv.min_settle_frames = 8;
            vv.expect_dps_positive = false;
            vv.expect_dps_increased = false;
            match step {
                // ===== Phase A: 1440x800 (100%) 端對端 BD 構築動線 =====
                0 => {
                    vv.current_filename = "01_armory_blank.png".to_string();
                    vv.current_category = "e2e_flow".to_string();
                    vv.current_desc = "初始空白軍械庫 (1440x800 100%)".to_string();
                    vv.requested_viewport = [1440.0, 800.0];
                    vv.current_font_scale = 1.0;
                    self.set_font_scale(ctx, 1.0);
                    self.nav_page = NavPage::Armory;
                    self.right_tab = RightTab::Stats;
                    self.active_modal = ActiveModal::None;
                }
                1 => {
                    vv.current_filename = "02_hero_picker.png".to_string();
                    vv.current_category = "modal".to_string();
                    vv.current_desc = "英雄與特性選擇器彈窗".to_string();
                    self.nav_page = NavPage::Armory;
                    self.active_modal = ActiveModal::HeroPicker;
                }
                2 => {
                    vv.current_filename = "03_armory_hero_selected.png".to_string();
                    vv.current_category = "e2e_flow".to_string();
                    vv.current_desc = "選定聖槍卡里諾·榮光遊俠與特性節點".to_string();
                    self.active_modal = ActiveModal::None;
                    self.nav_page = NavPage::Armory;
                    self.sandbox_bd.hero.hero_name = "聖槍 卡里諾".to_string();
                    self.sandbox_bd.hero.trait_name = "榮光遊俠".to_string();
                    if let Some(h) = HERO_PRESETS
                        .iter()
                        .find(|h| h.hero_name == "聖槍 卡里諾" && h.trait_name == "榮光遊俠")
                    {
                        self.sandbox_bd.hero.icon_url = h.icon_url.to_string();
                    }
                    self.sandbox_bd.hero.selected_trait_nodes[0] = Some(0);
                    need_recalc = true;
                }
                3 => {
                    vv.current_filename = "04_memory_editor.png".to_string();
                    vv.current_category = "modal".to_string();
                    vv.current_desc = "英雄追憶編輯器（固有+隨機詞綴與特性等級預覽）".to_string();
                    self.nav_page = NavPage::Armory;
                    self.memory_revival_search.clear();
                    self.memory_fixed_search.clear();
                    self.memory_random_search.clear();
                    if let Some(m) = self.sandbox_bd.hero.memories.get_mut(0) {
                        m.name = "至臻·+132% 傷害".to_string();
                        m.enabled = true;
                        m.enhance_level = 50;
                        m.fixed_affixes = [(0, 0.0); 2];
                        m.random_affixes = [(0, 0.0); 2];
                        m.raw_text = "+132% 傷害".to_string();
                    }
                    self.memory_editor_base_levels =
                        Some(crate::calculator::compute_hero_trait_levels(&self.sandbox_bd));
                    if let Some(m) = self.sandbox_bd.hero.memories.get_mut(0) {
                        m.fixed_affixes = [(1, 2.0), (10, 42.0)];
                        m.random_affixes = [(81, 68.0), (137, 12.0)];
                        m.raw_text.clear();
                    }
                    self.active_modal = ActiveModal::MemoryEditor(0);
                    need_recalc = true;
                }
                4 => {
                    vv.current_filename = "05_skill_picker.png".to_string();
                    vv.current_category = "modal".to_string();
                    vv.current_desc = "主動技能選擇器並裝備寒冰射擊".to_string();
                    self.nav_page = NavPage::Armory;
                    if let Some(sk) = crate::tlidb_skills::FULL_ACTIVE_SKILLS
                        .iter()
                        .find(|s| s.name == "寒冰射擊")
                    {
                        self.equip_active_skill_entry(0, sk);
                    }
                    self.active_modal = ActiveModal::SkillPicker(SkillSlotRef::Active(0));
                    need_recalc = true;
                }
                5 => {
                    vv.current_filename = "06_support_picker_catalyst.png".to_string();
                    vv.current_category = "modal".to_string();
                    vv.current_desc = "輔助技能選擇器（1格觸媒）並裝入實效輔助".to_string();
                    self.nav_page = NavPage::Armory;
                    if let Some(sup) = crate::tlidb_skills::FULL_SUPPORT_SKILLS
                        .iter()
                        .find(|s| s.default_more_pct >= 20.0 && s.for_active)
                    {
                        if let Some(slot) = self.sandbox_bd.active_skills.get_mut(0) {
                            slot.supports[1] = Some(SupportGem {
                                name: sup.name.to_string(),
                                icon_url: resolve_skill_icon_url(sup.icon_url),
                                level: 20,
                                more_pct: sup.default_more_pct,
                                category: sup.category,
                                desc: sup.desc.to_string(),
                            });
                        }
                    }
                    self.active_modal = ActiveModal::SupportPicker {
                        skill: SkillSlotRef::Active(0),
                        support_idx: 0,
                    };
                    need_recalc = true;
                }
                6 => {
                    vv.current_filename = "07_modular_affix_picker.png".to_string();
                    vv.current_category = "modal".to_string();
                    vv.current_desc = "模組化技能詞綴選擇器彈窗".to_string();
                    self.nav_page = NavPage::Armory;
                    self.active_modal = ActiveModal::ModularAffixPicker(0);
                }
                7 => {
                    vv.current_filename = "08_weapon_picker.png".to_string();
                    vv.current_category = "modal".to_string();
                    vv.current_desc = "主手武器底材選擇器（自製分類）".to_string();
                    self.nav_page = NavPage::Armory;
                    self.active_modal = ActiveModal::Equipment(GearSlot::WeaponMain);
                    self.gear_editor.open_for_slot(GearSlot::WeaponMain, None);
                    self.gear_editor.view = crate::gear_ui::GearEditorView::BasePicker;
                    self.gear_editor.picker_kind = crate::gear_ui::PickerKindFilter::Crafted;
                }
                8 => {
                    vv.current_filename = "09_weapon_editor_tower.png".to_string();
                    vv.current_category = "e2e_flow".to_string();
                    vv.current_desc = "主手自製武器編輯（高塔序列+前後綴）並裝備驗算 DPS".to_string();
                    vv.expect_dps_positive = true;
                    vv.expect_dps_increased = true;
                    self.nav_page = NavPage::Armory;
                    self.active_modal = ActiveModal::Equipment(GearSlot::WeaponMain);
                    if let Some(base) =
                        crate::tlidb_crafted::craft_bases_for_slot(GearSlot::WeaponMain, false)
                            .first()
                    {
                        self.gear_editor.load_craft_base(GearSlot::WeaponMain, base);
                    }
                    self.gear_editor.entries.push(
                        crate::models::GearAffixEntry::from_template(
                            crate::models::GearAffixSection::TowerSequence,
                            "高階序列",
                            "高塔序列",
                            "該裝備附加 (45–55) - (70–85) 點冰冷傷害",
                            "",
                            false,
                            None,
                        ),
                    );
                    self.gear_editor.entries.push(
                        crate::models::GearAffixEntry::from_template(
                            crate::models::GearAffixSection::Prefix,
                            "T0",
                            "進階詞綴",
                            "該裝備物理傷害提高 +(80–95)%",
                            "",
                            false,
                            None,
                        ),
                    );
                    self.gear_editor.entries.push(
                        crate::models::GearAffixEntry::from_template(
                            crate::models::GearAffixSection::Suffix,
                            "T0",
                            "初階詞綴",
                            "+(22–28)% 該裝備攻擊速度",
                            "",
                            false,
                            None,
                        ),
                    );
                    let item = self.gear_editor.build_equipment_item(GearSlot::WeaponMain);
                    self.sandbox_bd.equipped.insert(GearSlot::WeaponMain, item);
                    need_recalc = true;
                }
                9 => {
                    vv.current_filename = "10_belt_picker.png".to_string();
                    vv.current_category = "modal".to_string();
                    vv.current_desc = "腰帶底材選擇器（全部）".to_string();
                    self.nav_page = NavPage::Armory;
                    self.active_modal = ActiveModal::Equipment(GearSlot::Belt);
                    self.gear_editor.open_for_slot(GearSlot::Belt, None);
                    self.gear_editor.view = crate::gear_ui::GearEditorView::BasePicker;
                    self.gear_editor.picker_kind = crate::gear_ui::PickerKindFilter::All;
                }
                10 => {
                    vv.current_filename = "11_belt_editor_blending.png".to_string();
                    vv.current_category = "e2e_flow".to_string();
                    vv.current_desc = "腰帶編輯器（調香秘儀+前後綴）並裝備".to_string();
                    vv.expect_dps_positive = true;
                    self.nav_page = NavPage::Armory;
                    self.active_modal = ActiveModal::Equipment(GearSlot::Belt);
                    if let Some(base) =
                        crate::tlidb_crafted::craft_bases_for_slot(GearSlot::Belt, false).first()
                    {
                        self.gear_editor.load_craft_base(GearSlot::Belt, base);
                    }
                    if let Some(blend) = crate::tlidb_crafted::TLIDB_BELT_BLENDING.first() {
                        self.gear_editor.entries.push(
                            crate::models::GearAffixEntry::from_template(
                                crate::models::GearAffixSection::BeltBlending,
                                blend.tier,
                                format!("調香 · {}", blend.recipe),
                                blend.text,
                                "",
                                false,
                                None,
                            ),
                        );
                    }
                    self.gear_editor.entries.push(
                        crate::models::GearAffixEntry::from_template(
                            crate::models::GearAffixSection::Prefix,
                            "T0",
                            "進階詞綴",
                            "+(60–70)% 最大生命",
                            "",
                            false,
                            None,
                        ),
                    );
                    self.gear_editor.entries.push(
                        crate::models::GearAffixEntry::from_template(
                            crate::models::GearAffixSection::Suffix,
                            "T0",
                            "初階詞綴",
                            "+(18–22)% 全元素抗性",
                            "",
                            false,
                            None,
                        ),
                    );
                    let item = self.gear_editor.build_equipment_item(GearSlot::Belt);
                    self.sandbox_bd.equipped.insert(GearSlot::Belt, item);
                    need_recalc = true;
                }
                11 => {
                    vv.current_filename = "12_gloves_vorax_editor.png".to_string();
                    vv.current_category = "e2e_flow".to_string();
                    vv.current_desc = "渴血手套編輯器並裝備".to_string();
                    vv.expect_dps_positive = true;
                    vv.expect_dps_increased = true;
                    self.nav_page = NavPage::Armory;
                    self.active_modal = ActiveModal::Equipment(GearSlot::Gloves);
                    if let Some(vbase) =
                        crate::tlidb_crafted::vorax_bases_for_slot(GearSlot::Gloves).first()
                    {
                        self.gear_editor.load_craft_base(GearSlot::Gloves, vbase);
                    }
                    self.gear_editor.entries.push(
                        crate::models::GearAffixEntry::from_template(
                            crate::models::GearAffixSection::Prefix,
                            "T1",
                            "進階詞綴",
                            "攻擊和法術附加 (40–48) - (54–62) 點冰冷傷害",
                            "",
                            false,
                            None,
                        ),
                    );
                    self.gear_editor.entries.push(
                        crate::models::GearAffixEntry::from_template(
                            crate::models::GearAffixSection::Suffix,
                            "T0",
                            "初階詞綴",
                            "+(55–65)% 加劇效果",
                            "",
                            false,
                            None,
                        ),
                    );
                    let item = self.gear_editor.build_equipment_item(GearSlot::Gloves);
                    self.sandbox_bd.equipped.insert(GearSlot::Gloves, item);
                    need_recalc = true;
                }
                12 => {
                    vv.current_filename = "13_boots_legendary_corroded.png".to_string();
                    vv.current_category = "e2e_flow".to_string();
                    vv.current_desc = "傳奇獨行者之靴（隨機精密光環+侵蝕詞條）並裝備".to_string();
                    vv.expect_dps_positive = true;
                    self.nav_page = NavPage::Armory;
                    self.active_modal = ActiveModal::Equipment(GearSlot::Boots);
                    if let Some(leg) = crate::tlidb_gear::TLIDB_LEGENDARY_GEAR
                        .iter()
                        .find(|g| g.name == "獨行者之靴")
                    {
                        self.gear_editor.load_legendary(GearSlot::Boots, leg);
                        if let Some(pool) = crate::tlidb_legendary_randoms::legendary_random_pool(
                            "獨行者之靴",
                            "<你擁有隨機 20 級精密增傷光環>",
                        ) {
                            if let Some(opt) = pool.options.first() {
                                if let Some(e0) = self.gear_editor.entries.get_mut(0) {
                                    e0.normal_template = opt.normal.to_string();
                                    e0.corroded_template = opt.corroded.to_string();
                                    e0.is_corroded = true;
                                    e0.sync_values_to_active_template();
                                }
                            }
                        }
                        if let Some(e1) = self.gear_editor.entries.get_mut(1) {
                            e1.is_corroded = true;
                            e1.sync_values_to_active_template();
                        }
                        self.gear_editor.corroded = true;
                        let item = self.gear_editor.build_equipment_item(GearSlot::Boots);
                        self.sandbox_bd.equipped.insert(GearSlot::Boots, item);
                        need_recalc = true;
                    }
                }
                13 => {
                    vv.current_filename = "14_armory_geared.png".to_string();
                    vv.current_category = "e2e_flow".to_string();
                    vv.current_desc = "完成裝備與技能構築後的軍械庫總覽".to_string();
                    vv.expect_dps_positive = true;
                    self.active_modal = ActiveModal::None;
                    self.nav_page = NavPage::Armory;
                    self.right_tab = RightTab::Stats;
                }
                // ===== Phase B: 1440x800 (100%) 進階系統全頁 =====
                14 => {
                    vv.current_filename = "15_talents_tree.png".to_string();
                    vv.current_category = "e2e_flow".to_string();
                    vv.current_desc = "天賦樹（巨力之神 12 點+核心天賦+勇者副職盤）".to_string();
                    vv.expect_dps_positive = true;
                    vv.expect_dps_increased = true;
                    self.active_modal = ActiveModal::None;
                    self.nav_page = NavPage::Talents;
                    self.talent_ui.prism_modal_open = false;
                    self.talent_ui.core_picker = None;
                    self.talent_ui.active_slot = 0;
                    let tb = &mut self.sandbox_bd.talent_board;
                    *tb = crate::talents::TalentBoard::default();
                    tb.select_tree(0, "God_of_Might");
                    tb.select_tree(1, "The_Brave");
                    for _ in 0..12 {
                        let nodes = tb.resolved_nodes_for_slot(0);
                        if let Some(n) = nodes.iter().find(|n| tb.can_allocate_node(0, n).is_ok()) {
                            tb.allocate_node(0, n.x, n.y, false);
                        }
                    }
                    if let Some(c12) =
                        crate::tlidb_talents::core_talents_for("God_of_Might", 12).next()
                    {
                        tb.slots[0].core_12_id = Some(c12.data_id.to_string());
                    }
                    need_recalc = true;
                }
                15 => {
                    vv.current_filename = "16_talents_inverse.png".to_string();
                    vv.current_category = "page".to_string();
                    vv.current_desc = "天賦逆像外圈對稱映射與節點標籤顯示".to_string();
                    vv.expect_dps_positive = true;
                    self.nav_page = NavPage::Talents;
                    self.talent_ui.prism_modal_open = false;
                    self.talent_ui.core_picker = None;
                    self.talent_ui.show_node_labels = true;
                    self.talent_ui.active_slot = 1;
                    let tb = &mut self.sandbox_bd.talent_board;
                    let mut inv =
                        crate::talents::InverseImageConfig::default_new(tb.alloc_id("inv"));
                    inv.micro_effect_pct = 100;
                    inv.medium_effect_pct = 50;
                    inv.legendary_effect_pct = 25;
                    let inv_id = inv.id.clone();
                    tb.inverse_inventory.push(inv);
                    if let Some(outer) = tb.slots[1].tree_def().and_then(|t| {
                        t.nodes
                            .iter()
                            .find(|n| crate::talents::is_outer_ring(n.x, n.y))
                    }) {
                        let _ = tb.place_inverse(1, inv_id, outer.x, outer.y);
                        let nodes = tb.resolved_nodes_for_slot(1);
                        if let Some(rn) = nodes.iter().find(|n| n.is_reflected) {
                            tb.allocate_node(1, rn.x, rn.y, true);
                        }
                    }
                    need_recalc = true;
                }
                16 => {
                    vv.current_filename = "17_talents_prism_modal.png".to_string();
                    vv.current_category = "modal".to_string();
                    vv.current_desc = "異度稜鏡工作台彈窗".to_string();
                    self.nav_page = NavPage::Talents;
                    self.talent_ui.show_node_labels = false;
                    self.talent_ui.core_picker = None;
                    self.talent_ui.active_slot = 1;
                    self.talent_ui.prism_modal_open = true;
                    self.talent_ui.prism_tab = crate::talent_ui::PrismWorkbenchTab::Creator;
                    self.talent_ui.create_kind = crate::talent_ui::PrismCreateKind::EtherealPrism;
                }
                17 => {
                    vv.current_filename = "18_talents_core_modal.png".to_string();
                    vv.current_category = "modal".to_string();
                    vv.current_desc = "核心天賦選擇彈窗".to_string();
                    self.nav_page = NavPage::Talents;
                    self.talent_ui.prism_modal_open = false;
                    self.talent_ui.active_slot = 0;
                    self.talent_ui.core_picker = Some((0, 12));
                }
                18 => {
                    vv.current_filename = "19_slates_populated.png".to_string();
                    vv.current_category = "e2e_flow".to_string();
                    vv.current_desc = "神格石板 6x6（六神方板+神之譜系+詞條編輯區）".to_string();
                    vv.expect_dps_positive = true;
                    vv.expect_dps_increased = true;
                    self.talent_ui.core_picker = None;
                    self.talent_ui.prism_modal_open = false;
                    self.active_modal = ActiveModal::None;
                    self.nav_page = NavPage::Slates;
                    self.sandbox_bd.slate_board = crate::slates::SlateBoard::default();
                    if let Ok(sq_uid) = self
                        .sandbox_bd
                        .slate_board
                        .try_add_slate(crate::slates::SlateKind::SixGodSquare)
                    {
                        if let Some(s) = self.sandbox_bd.slate_board.get_mut(sq_uid) {
                            s.god = crate::slates::GodKind::Might;
                            s.custom_raw_text = "額外 +18% 冰冷傷害 （神格生效上限：1）".to_string();
                        }
                        self.slate_editor_ui.selected_uid = Some(sq_uid);
                    }
                    let _ = self
                        .sandbox_bd
                        .slate_board
                        .try_add_slate(crate::slates::SlateKind::PedigreeOfGods);
                    need_recalc = true;
                }
                19 => {
                    vv.current_filename = "20_pacts_populated.png".to_string();
                    vv.current_category = "e2e_flow".to_string();
                    vv.current_desc = "契靈天命星盤（安裝契靈+小中雙生天命+未定宿命）".to_string();
                    vv.expect_dps_positive = true;
                    self.active_modal = ActiveModal::None;
                    self.nav_page = NavPage::PactAndFate;
                    self.pact_ui.pact_modal_open = false;
                    if let Some(p0) = crate::tlidb_pacts::PACTSPIRIT_DEFS.first() {
                        self.sandbox_bd.pact_board.sectors[0].set_pact(Some(p0.slug.to_string()));
                        self.sandbox_bd.pact_board.sectors[0].level = 6;
                    }
                    if let Some(p1) = crate::tlidb_pacts::PACTSPIRIT_DEFS.get(1) {
                        self.sandbox_bd.pact_board.sectors[1].set_pact(Some(p1.slug.to_string()));
                        self.sandbox_bd.pact_board.sectors[1].level = 4;
                    }
                    self.sandbox_bd.pact_board.sectors[0].apply_undetermined_layout(&[
                        crate::pacts::UndeterminedChildKind::Micro,
                        crate::pacts::UndeterminedChildKind::Medium,
                    ]);
                    if let Some(micro) = crate::tlidb_pacts::DESTINY_DEFS
                        .iter()
                        .find(|d| d.destiny_type == crate::tlidb_pacts::DestinyType::MicroFate)
                    {
                        let _ = self.sandbox_bd.pact_board.try_set_ring_destiny(
                            0,
                            0,
                            Some(micro.id.to_string()),
                        );
                    }
                    need_recalc = true;
                }
                20 => {
                    vv.current_filename = "21_pact_modal.png".to_string();
                    vv.current_category = "modal".to_string();
                    vv.current_desc = "契靈圖鑑選擇彈窗 (100%)".to_string();
                    self.nav_page = NavPage::PactAndFate;
                    self.pact_ui.pact_modal_open = true;
                }
                21 => {
                    vv.current_filename = "22_follower_page.png".to_string();
                    vv.current_category = "e2e_flow".to_string();
                    vv.current_desc = "追隨者系統頁面（啟用引薦信+稀有度+詞條）".to_string();
                    vv.expect_dps_positive = true;
                    self.pact_ui.pact_modal_open = false;
                    self.active_modal = ActiveModal::None;
                    self.nav_page = NavPage::Follower;
                    self.sandbox_bd.follower.enabled = true;
                    if let Some(letter) = crate::tlidb_followers::FOLLOWER_LETTERS.first() {
                        self.sandbox_bd.follower.apply_letter(letter);
                    }
                    self.sandbox_bd.follower.rarity = crate::tlidb_followers::FollowerRarity::Rare;
                    self.sandbox_bd.follower.custom_affix_text = "+15% 額外傷害".to_string();
                    need_recalc = true;
                }
                22 => {
                    vv.current_filename = "23_settings_page.png".to_string();
                    vv.current_category = "page".to_string();
                    vv.current_desc = "設定頁面（字體縮放、AI 服務商、模型與更新設定）".to_string();
                    self.active_modal = ActiveModal::None;
                    self.nav_page = NavPage::Settings;
                }
                // ===== Phase C: 1440x800 (100%) 右側四頁籤與系統彈窗 =====
                23 => {
                    vv.current_filename = "24_right_tab_formula.png".to_string();
                    vv.current_category = "right_tab".to_string();
                    vv.current_desc = "右側乘區計算樹頁籤".to_string();
                    vv.expect_dps_positive = true;
                    self.nav_page = NavPage::Armory;
                    self.right_tab = RightTab::Formula;
                }
                24 => {
                    vv.current_filename = "25_right_tab_conditions.png".to_string();
                    vv.current_category = "right_tab".to_string();
                    vv.current_desc = "右側動態條件頁籤".to_string();
                    vv.expect_dps_positive = true;
                    self.nav_page = NavPage::Armory;
                    self.right_tab = RightTab::Conditions;
                }
                25 => {
                    vv.current_filename = "26_right_tab_analysis.png".to_string();
                    vv.current_category = "right_tab".to_string();
                    vv.current_desc = "右側 AI 分析頁籤（免 Key 複製卡+直連卡）".to_string();
                    vv.expect_dps_positive = true;
                    self.nav_page = NavPage::Armory;
                    self.right_tab = RightTab::Analysis;
                    self.analysis_prompt_focus = AnalysisPromptFocus::Comprehensive;
                    self.analysis_copy_preview_open = false;
                }
                26 => {
                    vv.current_filename = "27_modal_feedback.png".to_string();
                    vv.current_category = "modal".to_string();
                    vv.current_desc = "回報問題彈窗".to_string();
                    self.nav_page = NavPage::Armory;
                    self.right_tab = RightTab::Stats;
                    self.active_modal = ActiveModal::FeedbackReport;
                }
                27 => {
                    vv.current_filename = "28_modal_confirm_reset.png".to_string();
                    vv.current_category = "modal".to_string();
                    vv.current_desc = "清空重置確認彈窗".to_string();
                    self.active_modal = ActiveModal::ConfirmReset;
                }
                28 => {
                    vv.current_filename = "29_modal_update_dialog.png".to_string();
                    vv.current_category = "modal".to_string();
                    vv.current_desc = "自動更新提示彈窗（模擬新版資訊）".to_string();
                    self.update_state.phase = crate::updater::UpdatePhase::Available;
                    self.update_state.release = Some(crate::updater::ReleaseInfo {
                        version: "14.9.0".to_string(),
                        tag_name: "v14.9.0".to_string(),
                        notes: "### 更新重點\n- AI 視覺回歸自動化驗證測試彈窗預覽\n- 修復多項介面排版細節".to_string(),
                        html_url: "https://github.com/hengjiahu/TOB/releases".to_string(),
                        exe_name: "tli-assistant.exe".to_string(),
                        exe_url: "https://github.com/hengjiahu/TOB/releases".to_string(),
                        exe_size: Some(12_500_000),
                        sha256_url: None,
                        min_version: None,
                        force_update: false,
                    });
                    self.active_modal = ActiveModal::UpdateDialog;
                }
                // ===== Phase D: 1440x800 (100%) 停靠式無敵二號與邪龍 =====
                29 => {
                    vv.current_filename = "30_dummy_docked.png".to_string();
                    vv.current_category = "e2e_flow".to_string();
                    vv.current_desc = "停靠式無敵二號打樁 Lv.85 (1440x800 100%)".to_string();
                    vv.expect_dps_positive = true;
                    self.update_state = crate::updater::UpdateState::default();
                    self.active_modal = ActiveModal::None;
                    self.nav_page = NavPage::Armory;
                    self.right_tab = RightTab::Stats;
                    self.dummy_sim.dummy_level = 85;
                    self.dummy_target_result = None;
                    self.dummy_target_pending_key = None;
                    self.dummy_sim.mode = DummySimMode::Dummy;
                    self.dummy_sim.dock_open = true;
                    self.dummy_sim.reset();
                    self.dummy_sim.running = true;
                    self.dummy_sim.speed_mult = 5.0;
                    self.dummy_sim.last_frame_time = Some(Instant::now());
                }
                30 => {
                    vv.current_filename = "31_dragon_mode_docked.png".to_string();
                    vv.current_category = "e2e_flow".to_string();
                    vv.current_desc = "停靠式首領征伐·邪龍衝層曲線 (48s)".to_string();
                    vv.expect_dps_positive = true;
                    self.active_modal = ActiveModal::None;
                    self.nav_page = NavPage::Armory;
                    self.right_tab = RightTab::Stats;
                    self.dummy_sim.dock_open = true;
                    self.switch_dummy_mode(ctx, DummySimMode::Dragon);
                    self.dummy_sim.speed_mult = 30.0;
                    self.advance_dummy_sim_for_preview(48.0);
                }
                // ===== Phase E: 1440x800 (140%) 大字體壓力測試 =====
                31 => {
                    vv.current_filename = "32_armory_140.png".to_string();
                    vv.current_category = "stress_140".to_string();
                    vv.current_desc = "軍械庫 140% 大字體壓力測試".to_string();
                    vv.current_font_scale = 1.40;
                    self.set_font_scale(ctx, 1.40);
                    self.dummy_sim.dock_open = false;
                    self.dummy_sim.running = false;
                    self.active_modal = ActiveModal::None;
                    self.nav_page = NavPage::Armory;
                    self.right_tab = RightTab::Stats;
                }
                32 => {
                    vv.current_filename = "33_skill_picker_140.png".to_string();
                    vv.current_category = "stress_140".to_string();
                    vv.current_desc = "技能選擇器 140% 大字體".to_string();
                    vv.current_font_scale = 1.40;
                    self.set_font_scale(ctx, 1.40);
                    self.nav_page = NavPage::Armory;
                    self.active_modal = ActiveModal::SkillPicker(SkillSlotRef::Active(0));
                }
                33 => {
                    vv.current_filename = "34_support_picker_140.png".to_string();
                    vv.current_category = "stress_140".to_string();
                    vv.current_desc = "輔助選擇器 140% 大字體".to_string();
                    vv.current_font_scale = 1.40;
                    self.set_font_scale(ctx, 1.40);
                    self.nav_page = NavPage::Armory;
                    self.active_modal = ActiveModal::SupportPicker {
                        skill: SkillSlotRef::Active(0),
                        support_idx: 0,
                    };
                }
                34 => {
                    vv.current_filename = "35_gear_editor_140.png".to_string();
                    vv.current_category = "stress_140".to_string();
                    vv.current_desc = "腰帶編輯器 140% 大字體".to_string();
                    vv.current_font_scale = 1.40;
                    self.set_font_scale(ctx, 1.40);
                    self.nav_page = NavPage::Armory;
                    self.open_gear_modal(GearSlot::Belt);
                }
                35 => {
                    vv.current_filename = "36_pact_modal_140.png".to_string();
                    vv.current_category = "stress_140".to_string();
                    vv.current_desc = "契靈圖鑑彈窗 140% 大字體".to_string();
                    vv.current_font_scale = 1.40;
                    self.set_font_scale(ctx, 1.40);
                    self.active_modal = ActiveModal::None;
                    self.nav_page = NavPage::PactAndFate;
                    self.pact_ui.pact_modal_open = true;
                }
                36 => {
                    vv.current_filename = "37_follower_140.png".to_string();
                    vv.current_category = "stress_140".to_string();
                    vv.current_desc = "追隨者頁面 140% 大字體".to_string();
                    vv.current_font_scale = 1.40;
                    self.set_font_scale(ctx, 1.40);
                    self.pact_ui.pact_modal_open = false;
                    self.active_modal = ActiveModal::None;
                    self.nav_page = NavPage::Follower;
                }
                37 => {
                    vv.current_filename = "38_dummy_docked_140.png".to_string();
                    vv.current_category = "stress_140".to_string();
                    vv.current_desc = "無敵二號打樁 140% 大字體".to_string();
                    vv.current_font_scale = 1.40;
                    self.set_font_scale(ctx, 1.40);
                    self.active_modal = ActiveModal::None;
                    self.nav_page = NavPage::Armory;
                    self.right_tab = RightTab::Stats;
                    self.dummy_sim.mode = DummySimMode::Dummy;
                    self.dummy_sim.dock_open = true;
                }
                38 => {
                    vv.current_filename = "39_dragon_mode_docked_140.png".to_string();
                    vv.current_category = "stress_140".to_string();
                    vv.current_desc = "首領征伐·邪龍 140% 大字體".to_string();
                    vv.current_font_scale = 1.40;
                    self.set_font_scale(ctx, 1.40);
                    self.active_modal = ActiveModal::None;
                    self.nav_page = NavPage::Armory;
                    self.right_tab = RightTab::Stats;
                    self.dummy_sim.mode = DummySimMode::Dragon;
                    self.dummy_sim.dock_open = true;
                }
                // ===== Phase F: 1180x720 最小視窗壓力測試 (100% 字體) =====
                39 => {
                    vv.current_filename = "40_armory_1180x720.png".to_string();
                    vv.current_category = "stress_1180".to_string();
                    vv.current_desc = "軍械庫 1180x720 最小視窗".to_string();
                    vv.requested_viewport = [1180.0, 720.0];
                    vv.current_font_scale = 1.0;
                    vv.min_settle_frames = 16;
                    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(1180.0, 720.0)));
                    self.set_font_scale(ctx, 1.0);
                    self.dummy_sim.dock_open = false;
                    self.dummy_sim.running = false;
                    self.active_modal = ActiveModal::None;
                    self.nav_page = NavPage::Armory;
                    self.right_tab = RightTab::Stats;
                }
                40 => {
                    vv.current_filename = "41_talents_1180x720.png".to_string();
                    vv.current_category = "stress_1180".to_string();
                    vv.current_desc = "天賦頁 1180x720 最小視窗".to_string();
                    vv.requested_viewport = [1180.0, 720.0];
                    self.nav_page = NavPage::Talents;
                    self.talent_ui.active_slot = 0;
                }
                41 => {
                    vv.current_filename = "42_slates_1180x720.png".to_string();
                    vv.current_category = "stress_1180".to_string();
                    vv.current_desc = "神格石板 1180x720 最小視窗".to_string();
                    vv.requested_viewport = [1180.0, 720.0];
                    self.nav_page = NavPage::Slates;
                }
                42 => {
                    vv.current_filename = "43_pacts_1180x720.png".to_string();
                    vv.current_category = "stress_1180".to_string();
                    vv.current_desc = "契靈天命 1180x720 最小視窗".to_string();
                    vv.requested_viewport = [1180.0, 720.0];
                    self.nav_page = NavPage::PactAndFate;
                }
                43 => {
                    vv.current_filename = "44_follower_1180x720.png".to_string();
                    vv.current_category = "stress_1180".to_string();
                    vv.current_desc = "追隨者頁 1180x720 最小視窗".to_string();
                    vv.requested_viewport = [1180.0, 720.0];
                    self.nav_page = NavPage::Follower;
                }
                44 => {
                    vv.current_filename = "45_gear_editor_1180x720.png".to_string();
                    vv.current_category = "stress_1180".to_string();
                    vv.current_desc = "裝備編輯器 1180x720 最小視窗".to_string();
                    vv.requested_viewport = [1180.0, 720.0];
                    self.nav_page = NavPage::Armory;
                    self.open_gear_modal(GearSlot::Belt);
                }
                45 => {
                    vv.current_filename = "46_dummy_docked_1180x720.png".to_string();
                    vv.current_category = "stress_1180".to_string();
                    vv.current_desc = "停靠式無敵二號 1180x720 最小視窗".to_string();
                    vv.requested_viewport = [1180.0, 720.0];
                    self.active_modal = ActiveModal::None;
                    self.nav_page = NavPage::Armory;
                    self.right_tab = RightTab::Stats;
                    self.dummy_sim.mode = DummySimMode::Dummy;
                    self.dummy_sim.dock_open = true;
                }
                _ => {
                    finish_now = true;
                }
            }
        }

        if need_recalc {
            self.trigger_recalculate_now();
        }

        if finish_now {
            let report_payload = self.visual_verify.as_ref().map(|vv| {
                (
                    vv.out_dir.clone(),
                    crate::visual_verify::VisualAuditReport::from_entries(
                        env!("CARGO_PKG_VERSION"),
                        vv.entries.clone(),
                    ),
                )
            });
            if let Some((out_dir, report)) = report_payload {
                let _ = crate::visual_verify::write_report(&out_dir, &report);
            }
            self.set_font_scale(ctx, 1.0);
            self.dummy_sim.dock_open = false;
            self.dummy_sim.running = false;
            self.pact_ui.pact_modal_open = false;
            self.talent_ui.prism_modal_open = false;
            self.talent_ui.core_picker = None;
            self.active_modal = ActiveModal::None;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
    }

    fn tick_visual_verify_finalize(&mut self, ctx: &egui::Context) {
        let Some(ref mut vv) = self.visual_verify else {
            return;
        };
        if vv.just_captured_frame {
            vv.just_captured_frame = false;
            ctx.request_repaint();
            return;
        }
        if vv.waiting_screenshot {
            ctx.request_repaint();
            return;
        }

        vv.settle_frames += 1;
        let should_snap = vv.settle_frames >= vv.min_settle_frames;
        if should_snap {
            let screen = ctx.screen_rect();
            let used = ctx.used_rect();
            let dps_sandbox = self.cached_diff.sandbox_dps;
            let dps_baseline = self.cached_diff.baseline_dps;
            let ehp_sandbox = self.cached_diff.sandbox_result.survival.ehp_phys;
            let garbled_hits = crate::visual_verify::scan_build_for_garbled_text(
                &self.sandbox_bd,
                &self.status_message,
            );
            let has_nan = !used.left().is_finite()
                || !used.top().is_finite()
                || !used.right().is_finite()
                || !used.bottom().is_finite()
                || !dps_sandbox.is_finite()
                || !dps_baseline.is_finite()
                || !ehp_sandbox.is_finite();

            if let Some(ref mut vv) = self.visual_verify {
                let horiz_ov = (used.right() - screen.right()).max(0.0);
                let vert_ov = (used.bottom() - screen.bottom()).max(0.0);
                let mut entry = crate::visual_verify::VisualAuditEntry {
                    step: vv.step,
                    filename: vv.current_filename.clone(),
                    category: vv.current_category.clone(),
                    description: vv.current_desc.clone(),
                    viewport_requested: vv.requested_viewport,
                    viewport_actual: [screen.width(), screen.height()],
                    font_scale: vv.current_font_scale,
                    used_rect: [used.left(), used.top(), used.right(), used.bottom()],
                    horizontal_overflow_px: horiz_ov,
                    vertical_overflow_px: vert_ov,
                    dps_sandbox,
                    dps_baseline,
                    ehp_sandbox,
                    dps_delta_from_prev: dps_sandbox - vv.prev_dps,
                    has_nan_or_inf: has_nan,
                    garbled_text_hits: garbled_hits,
                    anomalies: Vec::new(),
                };
                crate::visual_verify::evaluate_entry_anomalies(
                    &mut entry,
                    vv.expect_dps_positive,
                    vv.expect_dps_increased,
                );
                vv.prev_dps = dps_sandbox;
                vv.entries.push(entry);
                vv.waiting_screenshot = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot);
            }
        }
        ctx.request_repaint();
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
            self.has_user_session = true;
            self.last_saved_hash = self.last_calc_hash;
            self.dirty_since = None;
        }
    }

    fn trigger_recalculate_now(&mut self) {
        self.baseline_bd.enforce_endgame_lv85_target();
        self.sandbox_bd.enforce_endgame_lv85_target();
        self.sandbox_bd.sync_main_skill_from_active_slot0();
        let h = compute_build_hash(&self.baseline_bd, &self.sandbox_bd, self.include_unverified);
        self.bg_calc_seq = self.bg_calc_seq.wrapping_add(1);
        self.bg_calc_running = false;
        self.cached_diff = Arc::new(compare_builds(
            &self.baseline_bd,
            &self.sandbox_bd,
            self.include_unverified,
        ));
        self.cached_gains =
            calculate_marginal_gains(&self.sandbox_bd, self.include_unverified);
        self.cached_prompt_summary = None;
        self.last_calc_hash = h;
        self.last_seen_hash = h;
        self.calc_pending = false;
        self.dummy_target_pending_key = None;
        if self.dummy_sim.dock_open && self.dummy_sim.dummy_level != 85 {
            let lv = self.dummy_sim.dummy_level;
            let res = self.compute_dummy_target_result_sync(lv);
            self.dummy_target_result = Some((lv, h, Arc::new(res)));
        } else {
            self.dummy_target_result = None;
        }
        self.save_session_now();
        self.status_message = format!(
            "計算完成！當前估算 DPS（Lv.85）：{}（已自動暫存）",
            format_dps_human(self.cached_diff.sandbox_dps)
        );
    }

    /// 於背景執行緒非同步重算（不阻塞 UI 主執行緒，先快速回傳主 DPS 結果，再補算邊際收益）
    fn trigger_recalculate_async(&mut self, ctx: &egui::Context, reset_dummy: bool) {
        self.baseline_bd.enforce_endgame_lv85_target();
        self.sandbox_bd.enforce_endgame_lv85_target();
        self.sandbox_bd.sync_main_skill_from_active_slot0();
        let baseline = self.baseline_bd.clone();
        let sandbox = self.sandbox_bd.clone();
        let include_unverified = self.include_unverified;
        let calc_hash = compute_build_hash(&baseline, &sandbox, include_unverified);
        self.bg_calc_seq = self.bg_calc_seq.wrapping_add(1);
        let seq = self.bg_calc_seq;
        self.bg_calc_running = true;
        self.status_message = "正在背景同步最新 DPS...".to_string();
        let tx = self.bg_calc_tx.clone();
        let ctx_clone = ctx.clone();
        std::thread::spawn(move || {
            let diff = compare_builds(&baseline, &sandbox, include_unverified);
            if tx
                .send(BgCalcMsg::Diff {
                    seq,
                    calc_hash,
                    diff,
                    reset_dummy,
                })
                .is_err()
            {
                return;
            }
            ctx_clone.request_repaint();

            let gains = calculate_marginal_gains(&sandbox, include_unverified);
            if tx.send(BgCalcMsg::Gains { seq, gains }).is_ok() {
                ctx_clone.request_repaint();
            }
        });
    }

    /// 針對指定木樁等級建立獨立副本並同步計算（完全不改寫 sandbox_bd 的 Lv.85 終局基準）
    fn compute_dummy_target_result_sync(&self, level: u8) -> DpsResult {
        let (_, _, res_pct, armor_pct) = dummy_preset_for_level(level);
        let mut probe = self.sandbox_bd.clone();
        probe.baseline.enemy_resistance_pct = res_pct;
        probe.baseline.enemy_armor_mit_pct = armor_pct;
        probe.baseline.enemy_non_phys_armor_eff = 0.6;
        calculate_build_dps(&probe, self.include_unverified)
    }

    /// 於背景執行緒計算獨立木樁目標（Lv.40/60/75），不影響主面板 Lv.85 DPS
    fn request_dummy_target_recalc(&mut self, ctx: &egui::Context) {
        let level = self.dummy_sim.dummy_level;
        if level == 85 {
            self.dummy_target_seq = self.dummy_target_seq.wrapping_add(1);
            self.dummy_target_pending_key = None;
            self.dummy_target_result = None;
            return;
        }
        let calc_hash = self.last_calc_hash;
        if self.dummy_target_pending_key == Some((level, calc_hash)) {
            return;
        }
        let (_, _, res_pct, armor_pct) = dummy_preset_for_level(level);
        let mut probe = self.sandbox_bd.clone();
        probe.baseline.enemy_resistance_pct = res_pct;
        probe.baseline.enemy_armor_mit_pct = armor_pct;
        probe.baseline.enemy_non_phys_armor_eff = 0.6;
        let include_unverified = self.include_unverified;
        self.dummy_target_seq = self.dummy_target_seq.wrapping_add(1);
        let seq = self.dummy_target_seq;
        self.dummy_target_pending_key = Some((level, calc_hash));
        let tx = self.bg_calc_tx.clone();
        let ctx_clone = ctx.clone();
        std::thread::spawn(move || {
            let result = calculate_build_dps(&probe, include_unverified);
            if tx
                .send(BgCalcMsg::DummyTarget {
                    seq,
                    level,
                    calc_hash,
                    result,
                })
                .is_ok()
            {
                ctx_clone.request_repaint();
            }
        });
    }

    fn open_dummy_dock(&mut self, ctx: &egui::Context) {
        self.active_modal = ActiveModal::None;
        self.dummy_sim.mode = DummySimMode::Dummy;
        self.dummy_sim.dummy_level = 85;
        self.dummy_target_seq = self.dummy_target_seq.wrapping_add(1);
        self.dummy_target_pending_key = None;
        self.dummy_target_result = None;
        self.dummy_sim.dock_open = true;
        self.dummy_sim.running = true;
        self.dummy_sim.reset();
        if self.calc_pending {
            self.trigger_recalculate_async(ctx, true);
        }
    }

    fn close_dummy_dock(&mut self) {
        self.dummy_sim.dock_open = false;
        self.dummy_sim.running = false;
        self.dummy_sim.mode = DummySimMode::Dummy;
        self.dummy_sim.dummy_level = 85;
        self.dummy_target_seq = self.dummy_target_seq.wrapping_add(1);
        self.dummy_target_pending_key = None;
        self.dummy_target_result = None;
        self.dummy_sim.reset();
    }

    fn switch_dummy_mode(&mut self, ctx: &egui::Context, mode: DummySimMode) {
        self.dummy_sim.mode = mode;
        match mode {
            DummySimMode::Dragon => {
                // 保留無敵二號先前選過的 dummy_level，邪龍本身固定直用主構築 Lv.85 基準（零重算）
                self.status_message =
                    "已切換至首領征伐·邪龍（金色浩劫·奧達克 · Lv.85 基準 · 3 分鐘衝層模擬）".to_string();
            }
            DummySimMode::Dummy => {
                if self.dummy_sim.speed_mult > 5.0 {
                    self.dummy_sim.speed_mult = 5.0;
                }
                if self.dummy_sim.dummy_level != 85 {
                    let cache_hit = matches!(
                        &self.dummy_target_result,
                        Some((lv, h, _)) if *lv == self.dummy_sim.dummy_level && *h == self.last_calc_hash
                    );
                    if !cache_hit {
                        self.request_dummy_target_recalc(ctx);
                    }
                }
            }
        }
        self.dummy_sim.running = true;
        self.dummy_sim.reset();
        self.dummy_sim.last_frame_time = Some(Instant::now());
    }

    /// 供視覺驗證截圖穩定推進指定模擬秒數
    fn advance_dummy_sim_for_preview(&mut self, sim_secs: f64) {
        let diff_arc = Arc::clone(&self.cached_diff);
        let dummy_override_arc = if self.dummy_sim.mode == DummySimMode::Dummy
            && self.dummy_sim.dummy_level != 85
        {
            self.dummy_target_result
                .as_ref()
                .filter(|(lv, h, _)| *lv == self.dummy_sim.dummy_level && *h == self.last_calc_hash)
                .map(|(_, _, r)| Arc::clone(r))
        } else {
            None
        };
        let res = dummy_override_arc
            .as_deref()
            .unwrap_or(&diff_arc.sandbox_result);
        let b = &res.buckets;
        let panel_dps = res.estimated_dps;
        let effective_hits_per_sec = if res.avg_hit > 1e-9 && panel_dps > 0.0 {
            panel_dps / res.avg_hit
        } else {
            b.effective_speed
        };
        if res.avg_hit <= 0.0 || effective_hits_per_sec <= 0.0 {
            return;
        }
        let lucky_rolls: i8 = if res.sheet.very_lucky_damage {
            3
        } else if res.sheet.lucky_damage {
            2
        } else if res.sheet.lucky_damage_mult < 0.999 {
            -2
        } else {
            1
        };
        let target = if self.dummy_sim.mode == DummySimMode::Dragon {
            sim_secs.min(DRAGON_DURATION_SECS)
        } else {
            sim_secs
        };
        let step_dt = 0.25_f64;
        let steps = (target / step_dt).ceil() as u32;
        for _ in 0..steps {
            let rem = if self.dummy_sim.mode == DummySimMode::Dragon {
                (DRAGON_DURATION_SECS - self.dummy_sim.elapsed_sec).max(0.0)
            } else {
                step_dt
            };
            let dt = step_dt.min(rem);
            if dt <= 1e-6 {
                break;
            }
            self.dummy_sim.step_sim_slice(
                dt,
                res.avg_hit,
                effective_hits_per_sec,
                b.crit_factor,
                b.effective_crit_chance_pct,
                b.effective_crit_damage_pct,
                b.double_damage_factor,
                b.double_damage_chance_pct,
                res.sheet.lucky_damage_mult,
                lucky_rolls,
                res.sheet.hit_min_ratio,
                res.sheet.hit_max_ratio,
                &res.sheet.sustain,
                &res.sheet.dynamic_stacks,
                b.base_flat_avg,
                b.total_inc_pct,
            );
        }
        self.dummy_sim.last_frame_time = Some(Instant::now());
    }

    fn refresh_cache_and_autosave(&mut self) {
        // 0. Poll background non-blocking DPS recalculation
        while let Ok(msg) = self.bg_calc_rx.try_recv() {
            match msg {
                BgCalcMsg::Diff {
                    seq,
                    calc_hash,
                    diff,
                    reset_dummy,
                } => {
                    if seq != self.bg_calc_seq {
                        continue;
                    }
                    self.cached_diff = Arc::new(diff);
                    self.last_calc_hash = calc_hash;
                    self.last_seen_hash = calc_hash;
                    self.cached_prompt_summary = None;
                    self.dummy_target_pending_key = None;
                    if let Some((_, h, _)) = &self.dummy_target_result {
                        if *h != calc_hash {
                            self.dummy_target_result = None;
                        }
                    }
                    let cur_hash = compute_build_hash(
                        &self.baseline_bd,
                        &self.sandbox_bd,
                        self.include_unverified,
                    );
                    self.calc_pending = cur_hash != self.last_calc_hash;
                    if reset_dummy && self.dummy_sim.dock_open {
                        self.dummy_sim.reset();
                    }
                    if self.last_saved_hash != calc_hash {
                        self.dirty_since.get_or_insert_with(Instant::now);
                    }
                    self.status_message = format!(
                        "計算完成！當前估算 DPS（Lv.85）：{}（已自動暫存）",
                        format_dps_human(self.cached_diff.sandbox_dps)
                    );
                }
                BgCalcMsg::Gains { seq, gains } => {
                    if seq != self.bg_calc_seq {
                        continue;
                    }
                    self.cached_gains = gains;
                    self.cached_prompt_summary = None;
                    self.bg_calc_running = false;
                }
                BgCalcMsg::DummyTarget {
                    seq,
                    level,
                    calc_hash,
                    result,
                } => {
                    if seq != self.dummy_target_seq {
                        continue;
                    }
                    self.dummy_target_pending_key = None;
                    if level == self.dummy_sim.dummy_level && calc_hash == self.last_calc_hash {
                        self.dummy_target_result = Some((level, calc_hash, Arc::new(result)));
                    }
                }
            }
        }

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

        // 1b. Poll async AI connection test response
        while let Ok(res) = self.llm_test_rx.try_recv() {
            self.llm_test_running = false;
            match res {
                Ok(ok) => {
                    let msg = format!(
                        "✅ 連線成功！（延遲 {} ms，回應：「{}」）",
                        ok.latency_ms,
                        if ok.reply_preview.is_empty() {
                            "OK"
                        } else {
                            &ok.reply_preview
                        }
                    );
                    self.llm_test_status = Some(Ok(msg.clone()));
                    self.status_message = msg;
                }
                Err(err) => {
                    self.llm_test_status = Some(Err(err.clone()));
                    self.status_message = "AI 連線測試失敗，請查看設定頁錯誤提示。".to_string();
                }
            }
        }

        // 1c. Poll async live model list discovery (all providers)
        while let Ok(res) = self.live_models_rx.try_recv() {
            self.live_models_loading = false;
            match res {
                Ok(models) => {
                    let count = models.len();
                    self.live_detected_models = models;
                    self.live_models_status =
                        format!("✅ 已即時同步 {} 個可用模型（點選即可套用）", count);
                    self.status_message = self.live_models_status.clone();
                }
                Err(err) => {
                    self.live_detected_models.clear();
                    self.live_models_status = format!("❌ {}", err);
                    self.status_message = format!("拉取模型清單失敗：{}", err);
                }
            }
        }

        // 1d. Poll async Google Form feedback submission
        while let Ok(res) = self.feedback_rx.try_recv() {
            self.feedback_state.submitting = false;
            match res {
                Ok(()) => {
                    self.feedback_state.description.clear();
                    self.feedback_state.expected_vs_actual.clear();
                    let msg = "✅ 已成功送出回報！感謝你的回饋，問題已自動記錄至追蹤表單。".to_string();
                    self.feedback_state.submit_status = Some(Ok(msg.clone()));
                    self.status_message = msg;
                }
                Err(err) => {
                    let msg = format!("送出失敗（{}），可改按「複製回報內容」或「網頁開啟」手動回報。", err);
                    self.feedback_state.submit_status = Some(Err(msg.clone()));
                    self.status_message = msg;
                }
            }
        }

        // 1f. Poll GitHub Releases 自動更新（檢查失敗一律靜默，不跳窗打擾玩家）
        while let Ok(msg) = self.update_rx.try_recv() {
            if let crate::updater::UpdateMessage::CheckResult(Err(ref err)) = msg {
                eprintln!("[updater] 檢查更新失敗（已靜默略過）：{}", err);
            }
            if self.update_state.apply_message(msg) {
                self.active_modal = ActiveModal::UpdateDialog;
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

    /// 供自動化測試切換停靠式打樁面板
    pub fn set_dummy_dock_open(&mut self, open: bool) {
        if open {
            self.dummy_sim.mode = DummySimMode::Dummy;
            self.dummy_sim.dummy_level = 85;
            self.dummy_target_pending_key = None;
            self.dummy_target_result = None;
            self.dummy_sim.dock_open = true;
            self.dummy_sim.running = true;
            self.dummy_sim.reset();
        } else {
            self.close_dummy_dock();
        }
    }

    /// 供自動化 UI 回歸測試切換打樁模式（無敵二號 / 首領征伐·邪龍）
    pub fn set_dummy_mode_for_test(&mut self, ctx: &egui::Context, mode: DummySimMode) {
        self.dummy_sim.dock_open = true;
        self.switch_dummy_mode(ctx, mode);
    }

    /// 供自動化測試同步切換無敵二號獨立木樁等級（不改寫主構築 Lv.85）
    pub fn set_dummy_level_for_test(&mut self, level: u8) {
        let (lv, _, _, _) = dummy_preset_for_level(level);
        self.dummy_sim.dummy_level = lv;
        self.dummy_target_pending_key = None;
        if lv == 85 {
            self.dummy_target_result = None;
        } else {
            let res = self.compute_dummy_target_result_sync(lv);
            self.dummy_target_result = Some((lv, self.last_calc_hash, Arc::new(res)));
        }
        self.dummy_sim.reset();
    }

    pub fn dummy_level_for_test(&self) -> u8 {
        self.dummy_sim.dummy_level
    }

    pub fn sandbox_dps_for_test(&self) -> f64 {
        self.cached_diff.sandbox_dps
    }

    pub fn dummy_target_dps_for_test(&self) -> f64 {
        if self.dummy_sim.mode == DummySimMode::Dummy && self.dummy_sim.dummy_level != 85 {
            if let Some((lv, h, r)) = &self.dummy_target_result {
                if *lv == self.dummy_sim.dummy_level && *h == self.last_calc_hash {
                    return r.estimated_dps;
                }
            }
        }
        self.cached_diff.sandbox_result.estimated_dps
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

    #[allow(dead_code)]
    pub fn open_equipment_modal_for_test(&mut self, slot: GearSlot) {
        self.open_gear_modal(slot);
    }

    #[allow(dead_code)]
    pub fn gear_editor_mut(&mut self) -> &mut GearEditorState {
        &mut self.gear_editor
    }

    #[allow(dead_code)]
    pub fn set_right_tab_formula_for_test(&mut self) {
        self.right_tab = RightTab::Formula;
    }

    #[allow(dead_code)]
    pub fn set_right_tab_stats_for_test(&mut self) {
        self.right_tab = RightTab::Stats;
    }

    #[allow(dead_code)]
    pub fn set_right_tab_index_for_test(&mut self, idx: usize) {
        self.right_tab = match idx {
            0 => RightTab::Stats,
            1 => RightTab::Formula,
            2 => RightTab::Conditions,
            _ => RightTab::Analysis,
        };
    }

    #[allow(dead_code)]
    pub fn open_hero_picker_for_test(&mut self) {
        self.active_modal = ActiveModal::HeroPicker;
    }

    #[allow(dead_code)]
    pub fn open_active_skill_picker_for_test(&mut self, slot_idx: usize) {
        self.active_modal = ActiveModal::SkillPicker(SkillSlotRef::Active(slot_idx));
    }

    #[allow(dead_code)]
    pub fn open_modular_affix_picker_for_test(&mut self, slot_idx: usize) {
        self.active_modal = ActiveModal::ModularAffixPicker(slot_idx);
    }

    #[allow(dead_code)]
    pub fn open_feedback_modal_for_test(&mut self) {
        self.active_modal = ActiveModal::FeedbackReport;
    }

    #[allow(dead_code)]
    pub fn open_confirm_reset_modal_for_test(&mut self) {
        self.active_modal = ActiveModal::ConfirmReset;
    }

    #[allow(dead_code)]
    pub fn open_update_dialog_for_test(&mut self) {
        self.update_state.phase = crate::updater::UpdatePhase::Available;
        self.update_state.release = Some(crate::updater::ReleaseInfo {
            version: "14.9.0".to_string(),
            tag_name: "v14.9.0".to_string(),
            notes: "### 測試更新\n- 視覺回歸測試彈窗".to_string(),
            html_url: "https://github.com/hengjiahu/TOB/releases".to_string(),
            exe_name: "tli-assistant.exe".to_string(),
            exe_url: "https://github.com/hengjiahu/TOB/releases".to_string(),
            exe_size: Some(12_000_000),
            sha256_url: None,
            min_version: None,
            force_update: false,
        });
        self.active_modal = ActiveModal::UpdateDialog;
    }

    #[allow(dead_code)]
    pub fn close_modal_for_test(&mut self) {
        self.active_modal = ActiveModal::None;
    }

    #[allow(dead_code)]
    pub fn equip_active_skill_by_name_for_test(&mut self, slot_idx: usize, name: &str) {
        if let Some(sk) = crate::tlidb_skills::FULL_ACTIVE_SKILLS
            .iter()
            .find(|s| s.name == name)
        {
            self.equip_active_skill_entry(slot_idx, sk);
        }
    }

    #[allow(dead_code)]
    pub fn status_message_for_test(&self) -> &str {
        &self.status_message
    }

    #[allow(dead_code)]
    pub fn recalculate_for_test(&mut self) {
        self.trigger_recalculate_now();
    }

    /// 供自動化無頭測試直接驅動完整 UI 繪製
    pub fn render_ui_frame(&mut self, ctx: &egui::Context) {
        self.icon_cache.poll(ctx);
        if (self.font_scale - self.last_applied_font_scale).abs() > 0.001 {
            apply_font_scale(ctx, self.font_scale);
            self.last_applied_font_scale = self.font_scale;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::F5)) {
            if self.dummy_sim.dock_open {
                self.trigger_recalculate_async(ctx, true);
            } else {
                self.trigger_recalculate_now();
            }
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
            slot.icon_url = resolve_skill_icon_url(entry.icon_url);
            slot.level = lv;
            if !slot.is_modular_skill() {
                slot.modular_affixes.clear();
            }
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
        let existing = self.sandbox_bd.equipped.get(&slot).cloned();
        self.gear_editor.open_for_slot(slot, existing.as_ref());
        self.active_modal = ActiveModal::Equipment(slot);
    }

    fn build_full_analysis_summary(&self, diff: &BuildDiff) -> String {
        build_prompt_summary(&self.baseline_bd, &self.sandbox_bd, diff, &self.cached_gains)
    }

    fn build_full_analysis_summary_for_focus(
        &self,
        diff: &BuildDiff,
        focus: AnalysisPromptFocus,
    ) -> String {
        let base_summary = self.build_full_analysis_summary(diff);
        if focus == AnalysisPromptFocus::CompareDiff {
            format!(
                "{}\n{}",
                build_diff_section(&self.baseline_bd, &self.sandbox_bd, diff),
                base_summary
            )
        } else {
            base_summary
        }
    }

    fn get_or_build_analysis_summary(&mut self, diff: &BuildDiff) -> String {
        let key = (self.last_calc_hash, self.analysis_prompt_focus);
        if let Some((h, f, ref cached)) = self.cached_prompt_summary {
            if h == key.0 && f == key.1 {
                return cached.clone();
            }
        }
        let s = self.build_full_analysis_summary_for_focus(diff, self.analysis_prompt_focus);
        self.cached_prompt_summary = Some((key.0, key.1, s.clone()));
        s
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
    let abs = dps.abs();
    if abs >= 1_000_000_000_000.0 {
        format!("{:.2}T", dps / 1_000_000_000_000.0)
    } else if abs >= 1_000_000_000.0 {
        format!("{:.2}B", dps / 1_000_000_000.0)
    } else if abs >= 1_000_000.0 {
        format!("{:.2}M", dps / 1_000_000.0)
    } else if abs >= 10_000.0 {
        format!("{:.1}K", dps / 1_000.0)
    } else {
        format!("{:.2}", dps)
    }
}

impl eframe::App for TliDesktopApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.tick_visual_verify_prepare(ctx);
        // 啟動後背景檢查一次更新；--verify-ui 自動截圖模式下跳過，避免影響畫面
        if !self.update_auto_check_started && self.visual_verify.is_none() {
            self.update_auto_check_started = true;
            self.update_state.phase = crate::updater::UpdatePhase::Checking;
            crate::updater::spawn_check(self.update_tx.clone(), ctx.clone());
        }
        self.render_ui_frame(ctx);
        self.tick_visual_verify_finalize(ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if self.visual_verify.is_none() && (self.has_user_session || self.dirty_since.is_some()) {
            self.save_session_now();
        }
    }
}

impl TliDesktopApp {
    fn render_all_panels(&mut self, ctx: &egui::Context) {
        let diff = Arc::clone(&self.cached_diff);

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
                            if !self.sandbox_bd.hero.icon_url.is_empty() {
                                if let Some(tex) =
                                    self.icon_cache.get_or_request(ctx, &self.sandbox_bd.hero.icon_url)
                                {
                                    paint_image_cover(ui, tex, h_rect.shrink(2.5), 4.0, 0.25);
                                }
                            } else {
                                ui.painter().text(
                                    h_rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    "+",
                                    scaled_font(ui, 22.0),
                                    TEXT_MUTED,
                                );
                            }
                            if h_resp.on_hover_text("點擊開啟英雄與特性選擇彈窗").clicked() {
                                self.hero_search.clear();
                                self.active_modal = ActiveModal::HeroPicker;
                            }

                            // Hero Name + Up to 3 Clickable Hero Traits (dynamically matched from TLIDB!)
                            ui.vertical(|ui| {
                                let has_hero = !self.sandbox_bd.hero.hero_name.is_empty();
                                ui.horizontal(|ui| {
                                    ui.colored_label(
                                        if has_hero { EMBER_GOLD } else { TEXT_MUTED },
                                        egui::RichText::new(if has_hero {
                                            self.sandbox_bd.hero.hero_name.as_str()
                                        } else {
                                            "尚未選擇英雄"
                                        })
                                        .size(scaled_size(ui, 14.0))
                                        .strong(),
                                    );
                                    if ui
                                        .small_button(if has_hero { "切換英雄" } else { "選擇英雄" })
                                        .on_hover_text("開啟全部 28 個英雄特性彈窗")
                                        .clicked()
                                    {
                                        self.hero_search.clear();
                                        self.active_modal = ActiveModal::HeroPicker;
                                    }
                                    ui.add_space(4.0);
                                    if self.sandbox_bd.hero.character_level == 0 {
                                        self.sandbox_bd.hero.character_level = 95;
                                    }
                                    let lv_tip = format!(
                                        "角色等級（1–100，預設 95）\n基礎生命：50 + 13×(等級-1) = {:.0} 點\n基礎魔力：40 + 5×(等級-1) = {:.0} 點\n角色能量：{} 點（滿級 100 含劇情與裝備總上限 531）",
                                        self.sandbox_bd.hero.base_max_life(),
                                        self.sandbox_bd.hero.base_max_mana(),
                                        self.sandbox_bd.hero.effective_character_level() + 1
                                    );
                                    if ui.small_button("−").on_hover_text(&lv_tip).clicked() {
                                        self.sandbox_bd.hero.character_level =
                                            self.sandbox_bd.hero.character_level.saturating_sub(1).max(1);
                                    }
                                    ui.add(
                                        egui::DragValue::new(&mut self.sandbox_bd.hero.character_level)
                                            .range(1..=100)
                                            .speed(0.2)
                                            .prefix("Lv."),
                                    )
                                    .on_hover_text(&lv_tip);
                                    if ui.small_button("+").on_hover_text(&lv_tip).clicked() {
                                        self.sandbox_bd.hero.character_level =
                                            (self.sandbox_bd.hero.character_level + 1).min(100);
                                    }
                                });
                                let hero_traits = traits_for_hero(&self.sandbox_bd.hero.hero_name);
                                ui.horizontal(|ui| {
                                    if hero_traits.is_empty() {
                                        ui.colored_label(
                                            TEXT_MUTED,
                                            egui::RichText::new("請先點擊選擇英雄與特性")
                                                .size(scaled_size(ui, 11.5)),
                                        );
                                    }
                                    for tr in hero_traits {
                                        let active = self.sandbox_bd.hero.trait_name == tr.trait_name;
                                        let btn = egui::Button::new(
                                            egui::RichText::new(tr.trait_name)
                                                .size(scaled_size(ui, 11.5))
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

                            // Live Estimated DPS + Lv.85 Benchmark Tag + Training Dummy Button
                            ui.colored_label(
                                EMBER_ORANGE,
                                egui::RichText::new(format_dps_human(diff.sandbox_dps))
                                    .size(scaled_size(ui, 25.0))
                                    .strong(),
                            );
                            ui.colored_label(TEXT_LIGHT, egui::RichText::new("DPS").size(scaled_size(ui, 15.0)).strong());
                            let hud_badge_h = (24.0 * self.font_scale.max(1.0)).clamp(24.0, 30.0);
                            pill_badge(
                                ui,
                                "Lv.85",
                                scaled_size(ui, 11.0),
                                EMBER_GOLD,
                                egui::Color32::from_rgb(33, 27, 18),
                                egui::Stroke::new(1.1_f32, BRONZE_BORDER),
                                egui::Rounding::same(5.0),
                                7.5,
                                hud_badge_h,
                                None,
                            )
                            .on_hover_text("終局目標基準：Lv.85（敵人抗性 60% · 護甲減傷 80% · 非物理護甲 48%，對齊幽邃／首領征伐·邪龍）；模擬打樁內切換低等木樁不會影響此數值");

                            let custom_active_lines: Vec<&str> = self
                                .sandbox_bd
                                .custom_mods_text
                                .lines()
                                .map(|l| l.trim())
                                .filter(|l| !l.is_empty() && !l.starts_with("//") && !l.starts_with('#'))
                                .collect();
                            if !custom_active_lines.is_empty() {
                                ui.add_space(6.0);
                                let badge_resp = pill_badge(
                                    ui,
                                    &format!("⚠ 含自訂詞條 ({})", custom_active_lines.len()),
                                    scaled_size(ui, 11.0),
                                    egui::Color32::from_rgb(255, 196, 61),
                                    egui::Color32::from_rgb(68, 42, 16),
                                    egui::Stroke::new(1.1_f32, egui::Color32::from_rgb(217, 119, 6)),
                                    egui::Rounding::same(5.0),
                                    7.5,
                                    hud_badge_h,
                                    None,
                                );
                                let preview = custom_active_lines
                                    .iter()
                                    .take(8)
                                    .map(|l| format!("• {}", l))
                                    .collect::<Vec<_>>()
                                    .join("\n");
                                let more = if custom_active_lines.len() > 8 {
                                    format!("\n…及其他 {} 條", custom_active_lines.len() - 8)
                                } else {
                                    String::new()
                                };
                                badge_resp.on_hover_text(format!(
                                    "目前 DPS 包含 {} 條手動自訂詞條（custom_mods_text），非純裝備與天賦結果：\n{}{}",
                                    custom_active_lines.len(),
                                    preview,
                                    more
                                ));
                            }

                            ui.add_space(8.0);
                            let (dummy_icon, dummy_text, dummy_fill, dummy_stroke, dummy_tip) =
                                if self.dummy_sim.dock_open {
                                    (
                                        crate::ui_icons::IconKind::Cross,
                                        "關閉打樁",
                                        egui::Color32::from_rgb(172, 34, 44),
                                        egui::Color32::from_rgb(255, 118, 124),
                                        "點擊關閉「無敵二號 · 模擬打樁」並清空紀錄，返回目前分頁 (Esc 亦可)",
                                    )
                                } else {
                                    (
                                        crate::ui_icons::IconKind::Flame,
                                        if self.calc_pending { "打樁 ●" } else { "打樁" },
                                        egui::Color32::from_rgb(164, 62, 20),
                                        EMBER_GOLD,
                                        "於左側＋中間欄開啟「無敵二號 · 模擬打樁」（0 秒自動開打），右側全程保留數值與計算面板（F5 亦可快速重算）",
                                    )
                                };
                            let hud_btn_h = (28.0 * self.font_scale.max(1.0)).clamp(28.0, 36.0);
                            if crate::ui_icons::button_fixed_height(
                                ui,
                                dummy_icon,
                                dummy_text,
                                14.0,
                                scaled_size(ui, 12.5),
                                egui::Color32::from_rgb(255, 248, 248),
                                dummy_fill,
                                egui::Stroke::new(1.3_f32, dummy_stroke),
                                egui::Rounding::same(5.0),
                                10.0,
                                hud_btn_h,
                                true,
                            )
                            .on_hover_text(dummy_tip)
                            .clicked()
                            {
                                if self.dummy_sim.dock_open {
                                    self.close_dummy_dock();
                                } else {
                                    self.open_dummy_dock(ctx);
                                }
                            }

                            // Right side: Import/Export
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if crate::ui_icons::button(
                                    ui,
                                    crate::ui_icons::IconKind::Save,
                                    "匯出",
                                    13.5,
                                    scaled_size(ui, 12.5),
                                    ARCANE_CYAN,
                                    egui::Color32::from_rgb(20, 42, 54),
                                    egui::Stroke::new(1.2_f32, ARCANE_CYAN),
                                    egui::Rounding::same(5.0),
                                    egui::vec2(9.0, 4.5),
                                    true,
                                )
                                .clicked() {
                                    let export_dir = default_export_dir();
                                    if let Some(path) = rfd::FileDialog::new()
                                        .set_directory(&export_dir)
                                        .add_filter("JSON", &["json"])
                                        .set_file_name("tli_build.json")
                                        .save_file()
                                    {
                                        if let Ok(json) = serde_json::to_string_pretty(&self.sandbox_bd) {
                                            let _ = std::fs::write(&path, json);
                                            self.status_message = format!("已匯出至 {}", path.display());
                                        }
                                    }
                                }
                                if crate::ui_icons::button(
                                    ui,
                                    crate::ui_icons::IconKind::Folder,
                                    "匯入",
                                    13.5,
                                    scaled_size(ui, 12.5),
                                    GREEN_UP,
                                    egui::Color32::from_rgb(20, 44, 34),
                                    egui::Stroke::new(1.2_f32, GREEN_UP),
                                    egui::Rounding::same(5.0),
                                    egui::vec2(9.0, 4.5),
                                    true,
                                )
                                .clicked() {
                                    let export_dir = default_export_dir();
                                    if let Some(path) = rfd::FileDialog::new()
                                        .set_directory(&export_dir)
                                        .add_filter("JSON", &["json"])
                                        .pick_file()
                                    {
                                        match std::fs::read_to_string(&path) {
                                            Ok(content) => match serde_json::from_str::<BuildContext>(&content) {
                                                Ok(mut loaded) => {
                                                    loaded.sync_main_skill_from_active_slot0();
                                                    let rule_warnings = loaded.sanitize_and_validate();
                                                    let calibrated_lv85 = loaded.enforce_endgame_lv85_target();
                                                    self.sandbox_bd = loaded.clone();
                                                    self.baseline_bd = loaded;
                                                    self.trigger_recalculate_now();
                                                    let lv85_note = if calibrated_lv85 {
                                                        "（舊檔敵人防禦已自動校準為 Lv.85 終局基準：抗 60% · 甲 80%）"
                                                    } else {
                                                        ""
                                                    };
                                                    if rule_warnings.is_empty() {
                                                        self.status_message =
                                                            format!("已匯入 BD：{}{}", path.display(), lv85_note);
                                                    } else {
                                                        self.status_message = format!(
                                                            "已匯入 BD（偵測並修正/停用 {} 項違規：{}）{}",
                                                            rule_warnings.len(),
                                                            rule_warnings[0],
                                                            lv85_note
                                                        );
                                                    }
                                                }
                                                Err(e) => {
                                                    self.status_message = format!("匯入 JSON 失敗（格式不符）：{}", e);
                                                }
                                            },
                                            Err(e) => {
                                                self.status_message = format!("讀取 JSON 檔案失敗：{}", e);
                                            }
                                        }
                                    }
                                }
                                if crate::ui_icons::button(
                                    ui,
                                    crate::ui_icons::IconKind::Bug,
                                    "回報問題",
                                    13.5,
                                    scaled_size(ui, 12.5),
                                    EMBER_GOLD,
                                    egui::Color32::from_rgb(38, 30, 22),
                                    egui::Stroke::new(1.2_f32, BRONZE_BORDER),
                                    egui::Rounding::same(5.0),
                                    egui::vec2(9.0, 4.5),
                                    true,
                                )
                                .on_hover_text("快速回報計算誤差、Bug 或建議（免登入，程式內直接送出）")
                                .clicked()
                                {
                                    if matches!(self.feedback_state.submit_status, Some(Ok(_))) {
                                        self.feedback_state.submit_status = None;
                                    }
                                    self.active_modal = ActiveModal::FeedbackReport;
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
                    let right_reserve = (450.0 * self.font_scale).ceil();
                    let msg_w = (ui.available_width() - right_reserve).max(120.0);
                    ui.add_sized(
                        [msg_w, 18.0 * self.font_scale],
                        egui::Label::new(egui::RichText::new(&self.status_message).color(TEXT_MUTED))
                            .truncate(),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if self.update_state.has_update() {
                            self.ui_update_toolbar_button(ui);
                        } else {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(crate::season::version_with_season())
                                        .color(EMBER_GOLD)
                                        .strong()
                                        .size(scaled_size(ui, 11.5)),
                                )
                                .wrap_mode(egui::TextWrapMode::Extend),
                            )
                            .on_hover_text(format!(
                                "目前執行檔版本號與賽季資料基準（{} · {}）",
                                crate::season::TLIDB_SEASON_FILTER,
                                crate::season::SEASON_DATA_STATUS
                            ));
                        }
                        ui.separator();
                        ui.checkbox(&mut self.include_unverified, "模擬包含 Unverified");
                        ui.separator();
                        if crate::ui_icons::button(
                            ui,
                            crate::ui_icons::IconKind::Refresh,
                            "重試圖示",
                            12.5,
                            scaled_size(ui, 11.5),
                            TEXT_LIGHT,
                            egui::Color32::from_rgb(30, 36, 48),
                            egui::Stroke::new(1.0_f32, STEEL_BORDER),
                            egui::Rounding::same(4.0),
                            egui::vec2(7.0, 2.5),
                            true,
                        )
                        .clicked() {
                            self.icon_cache.retry_failed();
                        }
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(format!(
                                    "TLIDB 圖示: {} (佇列 {})",
                                    self.icon_cache.loaded_count(),
                                    self.icon_cache.pending_count()
                                ))
                                .color(TEXT_MUTED),
                            )
                            .wrap_mode(egui::TextWrapMode::Extend),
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
                    let mut target_ind_y: Option<f32> = None;
                    let mut active_accent = EMBER_ORANGE;
                    for (idx, (page, icon, label)) in NavPage::all().iter().enumerate() {
                        let active = !self.dummy_sim.dock_open && self.nav_page == *page;
                        let (rect, resp) = ui.allocate_exact_size(
                            egui::vec2(62.0, 56.0),
                            egui::Sense::click(),
                        );
                        let active_t = ctx.animate_bool_with_time(
                            egui::Id::new(("nav_active_anim", idx)),
                            active,
                            0.18,
                        );
                        let hover_t = ctx.animate_bool_with_time(
                            egui::Id::new(("nav_hover_anim", idx)),
                            resp.hovered(),
                            0.12,
                        );
                        let (primary, _accent) = crate::ui_icons::palette(*icon);
                        let color_intensity = active_t.max(hover_t * 0.45);

                        if active {
                            target_ind_y = Some(rect.center().y);
                            active_accent = primary;
                        }

                        // 背景隨切換與 hover 平滑染上該分頁主題色
                        let bg_alpha = (active_t * 0.22 + hover_t * (1.0 - active_t) * 0.12).clamp(0.0, 0.30);
                        if bg_alpha > 0.005 {
                            let bg = primary.gamma_multiply(bg_alpha);
                            ui.painter().rect_filled(rect, egui::Rounding::same(8.0), bg);
                        }
                        if active_t > 0.02 {
                            ui.painter().rect_stroke(
                                rect,
                                egui::Rounding::same(8.0),
                                egui::Stroke::new(1.0_f32, primary.gamma_multiply(active_t * 0.45)),
                            );
                        }

                        // 選中時圖示後方柔和彩色光暈
                        let icon_center = egui::pos2(rect.center().x, rect.center().y - 9.0);
                        if active_t > 0.02 {
                            ui.painter().circle_filled(
                                icon_center,
                                13.0 + active_t * 2.5,
                                primary.gamma_multiply(active_t * 0.18),
                            );
                        }

                        // 雙色向量圖示：未選中灰階，選中時平滑過渡為全彩雙色
                        let icon_size = 21.0 + active_t * 1.5;
                        let icon_rect = egui::Rect::from_center_size(
                            icon_center,
                            egui::vec2(icon_size, icon_size),
                        );
                        crate::ui_icons::paint_colorful(
                            ui.painter(),
                            icon_rect,
                            *icon,
                            color_intensity,
                            TEXT_MUTED,
                        );

                        let label_color = crate::ui_icons::lerp_color(
                            TEXT_MUTED,
                            if active_t > 0.05 { primary } else { TEXT_LIGHT },
                            active_t.max(hover_t * 0.6),
                        );
                        ui.painter().text(
                            egui::pos2(rect.center().x, rect.center().y + 14.0),
                            egui::Align2::CENTER_CENTER,
                            *label,
                            scaled_font(ui, 11.0),
                            label_color,
                        );
                        if resp.hovered() {
                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if resp.clicked() {
                            if self.dummy_sim.dock_open {
                                self.close_dummy_dock();
                            }
                            self.nav_page = *page;
                        }
                        ui.add_space(6.0);
                    }

                    // 左側滑動亮條（切換 TAB 時平滑移動並隨分頁主題色變色）
                    if let Some(ty) = target_ind_y {
                        let anim_y = ctx.animate_value_with_time(
                            egui::Id::new("nav_sliding_ind_y"),
                            ty,
                            0.18,
                        );
                        let ind = egui::Rect::from_center_size(
                            egui::pos2(ui.min_rect().left() + 1.5, anim_y),
                            egui::vec2(3.5, 38.0),
                        );
                        ui.painter().rect_filled(
                            ind,
                            egui::Rounding::same(2.0),
                            active_accent,
                        );
                    }
                });

                // Bottom-left Reset button (far from 🔥 打樁 to prevent accidental clicks) + confirmation modal
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
                    ui.add_space(4.0);
                    let (rect, resp) =
                        ui.allocate_exact_size(egui::vec2(62.0, 50.0), egui::Sense::click());
                    let resp = resp.on_hover_text(
                        "清空目前構築並清除本地暫存紀錄（點擊後將跳出確認視窗）",
                    );
                    let reset_h = ctx.animate_bool_with_time(
                        egui::Id::new("nav_reset_hover_anim"),
                        resp.hovered(),
                        0.14,
                    );
                    let bg = crate::ui_icons::lerp_color(
                        egui::Color32::from_rgb(24, 18, 22),
                        egui::Color32::from_rgb(76, 24, 30),
                        reset_h,
                    );
                    let stroke_col = crate::ui_icons::lerp_color(
                        RED_DOWN.gamma_multiply(0.35),
                        RED_DOWN,
                        reset_h,
                    );
                    ui.painter().rect_filled(rect, egui::Rounding::same(8.0), bg);
                    ui.painter()
                        .rect_stroke(rect, egui::Rounding::same(8.0), egui::Stroke::new(1.0_f32, stroke_col));
                    let fg = crate::ui_icons::lerp_color(TEXT_MUTED, RED_DOWN, reset_h);
                    let reset_icon_rect = egui::Rect::from_center_size(
                        egui::pos2(rect.center().x, rect.center().y - 8.0),
                        egui::vec2(18.0 + reset_h * 1.5, 18.0 + reset_h * 1.5),
                    );
                    crate::ui_icons::paint_colorful(
                        ui.painter(),
                        reset_icon_rect,
                        crate::ui_icons::IconKind::Trash,
                        reset_h,
                        TEXT_MUTED,
                    );
                    ui.painter().text(
                        egui::pos2(rect.center().x, rect.center().y + 12.0),
                        egui::Align2::CENTER_CENTER,
                        "重置",
                        scaled_font(ui, 11.0),
                        fg,
                    );
                    if resp.hovered() {
                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        self.active_modal = ActiveModal::ConfirmReset;
                    }
                });
            });

        // 4. Center Content Area (2×2 Quadrant Layout on Armory page; Docked Dummy overrides left+mid while keeping right panel!)
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(BG_CANVAS).inner_margin(egui::Margin::same(12.0)))
            .show(ctx, |ui| {
                if self.dummy_sim.dock_open {
                    self.ui_docked_dummy_split_layout(ctx, ui, &diff);
                } else {
                    match self.nav_page {
                        NavPage::Armory => self.ui_armory_quadrant_layout(ui, &diff),
                        NavPage::Talents => self.ui_talents_page(ui),
                        NavPage::Slates => self.ui_slates_page(ui),
                        NavPage::PactAndFate => self.ui_pact_fate_page(ui),
                        NavPage::Follower => crate::follower_ui::render_follower_page(
                            ui,
                            &mut self.sandbox_bd.follower,
                            &mut self.follower_ui_state,
                        ),
                        NavPage::Settings => self.ui_settings_page(ui),
                    }
                }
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
                                self.ui_memories_quadrant(ui, diff);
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
    fn ui_memories_quadrant(&mut self, ui: &mut egui::Ui, diff: &BuildDiff) {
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
        let sh = &diff.sandbox_result.sheet;
        // 即時計算追憶強化等級與特性等級加成，裝上或調整追憶時不必等按「計算面板傷害」就能立即更新 Lv1~Lv5
        let trait_levels = crate::calculator::compute_hero_trait_levels(&self.sandbox_bd);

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
                                    scaled_font(ui, 11.0),
                                    TEXT_LIGHT,
                                );
                                ui.add_space(6.0);

                                // Lv.1 Core Trait circular TLIDB icon
                                let lv1_lv = trait_levels[0];
                                let lv1_name = trait_spec
                                    .map(|s| s.lv1.name)
                                    .unwrap_or(self.sandbox_bd.hero.trait_name.as_str());
                                let lv1_icon = trait_spec.map(|s| s.lv1.icon_url).unwrap_or("");
                                let moon_active = lv1_extra_grant
                                    .map(|g| g.is_artificial_moon)
                                    .unwrap_or(false);
                                let lv1_desc = trait_spec
                                    .map(|s| s.lv1.format_desc_with_moon(lv1_lv, moon_active))
                                    .unwrap_or_else(|| "核心英雄特性".to_string());
                                let lv1_cmp = trait_spec
                                    .map(|s| s.lv1.format_level_comparison(lv1_lv))
                                    .unwrap_or_default();
                                let lv1_resp = paint_91tob_trait_icon(
                                    ui,
                                    &mut self.icon_cache,
                                    lv1_icon,
                                    lv1_name,
                                    trait_icon_d,
                                    true,
                                    true,
                                    false,
                                    Some(lv1_lv),
                                );
                                let moon_fallback_note = if moon_active
                                    && trait_spec.is_none_or(|s| s.lv1.moon_desc.is_empty())
                                {
                                    "\n\n🌙 人造月亮已啟用"
                                } else {
                                    ""
                                };
                                let cmp_block = if lv1_cmp.is_empty() {
                                    String::new()
                                } else {
                                    format!("\n\n{}", lv1_cmp)
                                };
                                lv1_resp.on_hover_text(format!(
                                    "【Lv.1 核心特性】{}（當前特性等級：Lv.{}）\n{}{}{}",
                                    lv1_name, lv1_lv, lv1_desc, moon_fallback_note, cmp_block
                                ));
                                ui.add_space(2.0);
                                ui.colored_label(
                                    if moon_active { EMBER_GOLD } else { TEXT_MUTED },
                                    egui::RichText::new(lv1_name).size(scaled_size(ui, 9.5)),
                                );

                                // 甘草前調：在名稱與底部追憶槽之間嵌入緊湊膠囊槽（連動技能 #2 + 三個扇形點 + 點擊彈窗），完全不撐高欄位！
                                if self.sandbox_bd.hero.trait_name == "甘草前調" {
                                    let slot2 = self.sandbox_bd.active_skills.get(1);
                                    let slot2_name = slot2
                                        .map(|s| s.name.trim())
                                        .filter(|n| !n.is_empty())
                                        .unwrap_or("")
                                        .to_string();
                                    let slot2_icon = slot2
                                        .map(|s| s.icon_url.trim())
                                        .unwrap_or("")
                                        .to_string();
                                    let slot2_label = if slot2_name.is_empty() {
                                        "未裝備靈藥".to_string()
                                    } else {
                                        slot2_name.clone()
                                    };
                                    let licorice_lv = trait_levels[0];
                                    let elixir_inc_pct = sh.elixir_effect_inc_pct;
                                    let elixir_more_mult = 1.0 + sh.elixir_effect_more_pct / 100.0;
                                    let has_pharmacology = sh.elixir_has_pharmacology;
                                    let bottle_moon_mult = if sh.elixir_bottle_moon_active { 1.12 } else { 1.0 };
                                    let elixir_mult = sh.elixir_effect_mult * bottle_moon_mult;
                                    let pharma_mult = if has_pharmacology { 1.80 } else { 1.0 };
                                    let lv45_unlocked = self.sandbox_bd.hero.is_trait_tier_unlocked(0);

                                    let herb_active = [
                                        self.sandbox_bd.hero.herb_choices[0].is_some(),
                                        self.sandbox_bd.hero.herb_choices[1].is_some(),
                                        lv45_unlocked && self.sandbox_bd.hero.herb_choices[2].is_some(),
                                    ];
                                    let herb_summary: Vec<String> = [
                                        ("傷害藥材", 0usize),
                                        ("防禦藥材", 1usize),
                                        ("功能藥材", 2usize),
                                    ]
                                    .iter()
                                    .map(|(cat_lbl, idx)| {
                                        if *idx == 2 && !lv45_unlocked {
                                            format!("• {}：🔒 需裝備 Lv.45 追憶", cat_lbl)
                                        } else if let Some(ref sel) = self.sandbox_bd.hero.herb_choices[*idx] {
                                            if let Some(def) = crate::models::find_herb_def(&sel.herb_id) {
                                                let is_u = def.category == crate::models::HerbCategory::Utility;
                                                let bv = def.value_at(licorice_lv);
                                                let fv = if is_u { bv } else { bv * elixir_mult * pharma_mult };
                                                if is_u {
                                                    format!("• {}：{} Lv.{}（{}）", cat_lbl, def.name, licorice_lv, def.format_desc(licorice_lv))
                                                } else {
                                                    format!("• {}：{} Lv.{}（基礎 {:.0}% → 最終 {:.1}%）", cat_lbl, def.name, licorice_lv, bv, fv)
                                                }
                                            } else {
                                                format!("• {}：未選擇", cat_lbl)
                                            }
                                        } else {
                                            format!("• {}：未選擇", cat_lbl)
                                        }
                                    })
                                    .collect();

                                    ui.add_space(4.0);
                                    let cap_resp = paint_licorice_elixir_capsule(
                                        ui,
                                        &mut self.icon_cache,
                                        col_w - 14.0,
                                        lv1_icon,
                                        &slot2_icon,
                                        &slot2_name,
                                        herb_active,
                                        lv45_unlocked,
                                    )
                                    .on_hover_text(format!(
                                        "【藥香瓶 · 連動主動技能 #2：{}】{}\n特性等級：Lv.{}（自動同步甘草前調）\n藥香瓶靈藥倍率：×{:.2}（Inc {:+.0}% × More ×{:.2}{}）{}\n{}\n\n（點擊開啟藥材選擇彈窗）",
                                        slot2_label,
                                        if sh.licorice_slot2_valid {
                                            ""
                                        } else {
                                            "\n⚠ 主動技能 #2 未裝備靈藥技能（藥香瓶詞綴尚未計入計算）"
                                        },
                                        licorice_lv,
                                        elixir_mult,
                                        elixir_inc_pct,
                                        elixir_more_mult,
                                        if sh.elixir_bottle_moon_active {
                                            " × 人造月亮 ×1.12"
                                        } else {
                                            ""
                                        },
                                        if has_pharmacology {
                                            "\n[基礎藥理學抄本] 基礎藥香瓶藥材效果 ×1.80"
                                        } else {
                                            ""
                                        },
                                        herb_summary.join("\n")
                                    ));
                                    ui.add_space(4.0);

                                    let popup_id = ui.make_persistent_id("licorice_elixir_capsule_popup");
                                    if cap_resp.clicked() {
                                        ui.memory_mut(|m| m.toggle_popup(popup_id));
                                    }
                                    egui::popup_below_widget(
                                        ui,
                                        popup_id,
                                        &cap_resp,
                                        egui::PopupCloseBehavior::CloseOnClickOutside,
                                        |ui| {
                                            ui.set_min_width(196.0);
                                            ui.label(
                                                egui::RichText::new(format!(
                                                    "連動技能 #2 · {} (Lv.{})",
                                                    slot2_label, licorice_lv
                                                ))
                                                .size(scaled_size(ui, 10.5))
                                                .color(TEXT_MUTED),
                                            );
                                            ui.separator();

                                            let cat_rows = [
                                                (
                                                    0usize,
                                                    crate::models::HerbCategory::Damage,
                                                    egui::Color32::from_rgb(0xF8, 0x71, 0x71),
                                                    "傷害藥材",
                                                    true,
                                                ),
                                                (
                                                    1usize,
                                                    crate::models::HerbCategory::Defense,
                                                    egui::Color32::from_rgb(0x60, 0xA5, 0xFA),
                                                    "防禦藥材",
                                                    true,
                                                ),
                                                (
                                                    2usize,
                                                    crate::models::HerbCategory::Utility,
                                                    egui::Color32::from_rgb(0x4A, 0xDE, 0x80),
                                                    "功能藥材",
                                                    lv45_unlocked,
                                                ),
                                            ];

                                            for (slot_i, cat, col, cat_label, unlocked_row) in cat_rows {
                                                if !unlocked_row {
                                                    ui.colored_label(
                                                        TEXT_MUTED,
                                                        egui::RichText::new(format!("🔒 {}（需 Lv.45 追憶）", cat_label))
                                                            .size(scaled_size(ui, 10.5)),
                                                    );
                                                    continue;
                                                }
                                                let cur_sel = self.sandbox_bd.hero.herb_choices[slot_i].clone();
                                                let cur_name = cur_sel
                                                    .as_ref()
                                                    .and_then(|s| crate::models::find_herb_def(&s.herb_id))
                                                    .map(|d| d.name)
                                                    .unwrap_or("未選擇");
                                                ui.menu_button(
                                                    egui::RichText::new(format!(
                                                        "{}    ● {}   ›",
                                                        cat_label, cur_name
                                                    ))
                                                    .color(if cur_sel.is_some() { col } else { TEXT_LIGHT })
                                                    .size(scaled_size(ui, 11.0)),
                                                    |ui| {
                                                        ui.set_min_width(250.0);
                                                        for h in crate::models::LICORICE_HERB_DEFS
                                                            .iter()
                                                            .filter(|h| h.category == cat)
                                                        {
                                                            let is_sel = cur_sel
                                                                .as_ref()
                                                                .is_some_and(|s| s.herb_id == h.id);
                                                            if ui
                                                                .selectable_label(
                                                                    is_sel,
                                                                    format!(
                                                                        "{}{} (Lv.{})  {}",
                                                                        if is_sel { "✓ " } else { "" },
                                                                        h.name,
                                                                        licorice_lv,
                                                                        h.format_desc(licorice_lv)
                                                                    ),
                                                                )
                                                                .clicked()
                                                            {
                                                                self.sandbox_bd.hero.herb_choices[slot_i] =
                                                                    Some(crate::models::HerbSelection {
                                                                        herb_id: h.id.to_string(),
                                                                        level: licorice_lv,
                                                                    });
                                                                self.refresh_cache_and_autosave();
                                                                ui.close_menu();
                                                                ui.memory_mut(|m| m.close_popup());
                                                            }
                                                        }
                                                        if cur_sel.is_some() {
                                                            ui.separator();
                                                            if ui
                                                                .button(
                                                                    egui::RichText::new("✕ 卸下此格藥材")
                                                                        .color(egui::Color32::from_rgb(0xEF, 0x44, 0x44)),
                                                                )
                                                                .clicked()
                                                            {
                                                                self.sandbox_bd.hero.herb_choices[slot_i] = None;
                                                                self.refresh_cache_and_autosave();
                                                                ui.close_menu();
                                                                ui.memory_mut(|m| m.close_popup());
                                                            }
                                                        }
                                                    },
                                                );
                                            }
                                            ui.separator();
                                            if ui
                                                .button(
                                                    egui::RichText::new("🗑 清除全部藥材")
                                                        .color(egui::Color32::from_rgb(0xEF, 0x44, 0x44)),
                                                )
                                                .clicked()
                                            {
                                                self.sandbox_bd.hero.herb_choices = [None, None, None];
                                                self.refresh_cache_and_autosave();
                                                ui.memory_mut(|m| m.close_popup());
                                            }
                                        },
                                    );
                                } else {
                                    // Spacer to align bottom memory slot with Lv.45/60/75 columns
                                    ui.add_space(44.0);
                                }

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
                                        egui::RichText::new(sub_lbl).size(scaled_size(ui, 9.0)),
                                    );
                                } else {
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
                                        scaled_font(ui, 11.0),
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
                                                    egui::RichText::new("無節點").size(scaled_size(ui, 9.5)),
                                                );
                                            } else if tier_nodes.len() <= 2 {
                                                for (n_idx, node) in tier_nodes.iter().enumerate() {
                                                    let is_sel = trait_unlocked && selected_node == n_idx;
                                                    let tier_trait_lv = trait_levels[idx + 1];
                                                    let resp = paint_91tob_trait_icon(
                                                        ui,
                                                        &mut self.icon_cache,
                                                        node.icon_url,
                                                        node.name,
                                                        trait_icon_d,
                                                        trait_unlocked,
                                                        is_sel,
                                                        true,
                                                        if is_sel || !trait_unlocked {
                                                            Some(tier_trait_lv)
                                                        } else {
                                                            None
                                                        },
                                                    );
                                                    let tip = if trait_unlocked {
                                                        let eff_lv = tier_trait_lv.max(1);
                                                        let cur_desc = node.desc_at(eff_lv);
                                                        let cmp_txt = node.format_level_comparison(eff_lv);
                                                        let cmp_block = if cmp_txt.is_empty() {
                                                            String::new()
                                                        } else {
                                                            format!("\n\n{}", cmp_txt)
                                                        };
                                                        format!(
                                                            "【{} {}特性天賦】{}（當前特性等級：Lv.{}）\n{}{}\n\n（點擊切換此天賦）",
                                                            tier_lv_labels[idx], tier_names[idx], node.name, tier_trait_lv, cur_desc, cmp_block
                                                        )
                                                    } else {
                                                        format!(
                                                            "🔒 需先裝備「{} {}追憶」才能啟用此特性天賦（當前特性等級：Lv.0）\n\n【{}】\n{}",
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
                                                            egui::RichText::new(node.name).size(scaled_size(ui, 9.5)),
                                                        );
                                                    } else if n_idx == 0 {
                                                        ui.add_space(8.0);
                                                    }
                                                }
                                            } else {
                                                // 3+ branches (e.g. 賓2 / 希雅1 / 尤加3 / 賽琳娜2): show active icon + next icon + cycle pill
                                                let cur_n = &tier_nodes[selected_node];
                                                let tier_trait_lv = trait_levels[idx + 1];
                                                let resp = paint_91tob_trait_icon(
                                                    ui,
                                                    &mut self.icon_cache,
                                                    cur_n.icon_url,
                                                    cur_n.name,
                                                    trait_icon_d,
                                                    trait_unlocked,
                                                    trait_unlocked,
                                                    true,
                                                    Some(tier_trait_lv),
                                                );
                                                let tip = if trait_unlocked {
                                                    let eff_lv = tier_trait_lv.max(1);
                                                    let cur_desc = cur_n.desc_at(eff_lv);
                                                    let cmp_txt = cur_n.format_level_comparison(eff_lv);
                                                    let cmp_block = if cmp_txt.is_empty() {
                                                        String::new()
                                                    } else {
                                                        format!("\n\n{}", cmp_txt)
                                                    };
                                                    format!(
                                                        "【{} 特性 ({}/{})】{}（當前特性等級：Lv.{}）\n{}{}\n\n（點擊輪換下一個分支天賦）",
                                                        tier_lv_labels[idx],
                                                        selected_node + 1,
                                                        tier_nodes.len(),
                                                        cur_n.name,
                                                        tier_trait_lv,
                                                        cur_desc,
                                                        cmp_block
                                                    )
                                                } else {
                                                    format!(
                                                        "🔒 需先裝備「{} {}追憶」才能啟用（當前特性等級：Lv.0）\n\n【{}】\n{}",
                                                        tier_lv_labels[idx], tier_names[idx], cur_n.name, cur_n.desc
                                                    )
                                                };
                                                if resp.on_hover_text(tip).clicked() && trait_unlocked {
                                                    picked_trait_node = Some((idx, (selected_node + 1) % tier_nodes.len()));
                                                }
                                                ui.add_space(2.0);
                                                ui.colored_label(
                                                    if trait_unlocked { EMBER_GOLD } else { TEXT_MUTED },
                                                    egui::RichText::new(cur_n.name).size(scaled_size(ui, 9.0)),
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
                                        egui::RichText::new(pill_txt).size(scaled_size(ui, 9.0)),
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
            self.memory_fixed_search.clear();
            self.memory_random_search.clear();
            self.memory_editor_base_levels = Some(crate::calculator::compute_hero_trait_levels(&self.sandbox_bd));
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
        let eff_lv_badge: Option<(String, String)> = match self.selected_skill {
            SkillSlotRef::Active(0) => {
                let sh = &self.cached_diff.sandbox_result.sheet;
                let bonus = sh.skill_level_bonus;
                let label = if bonus != 0 {
                    format!("→ 實際 Lv.{} ({:+})", sh.main_skill_effective_level, bonus)
                } else {
                    format!("→ 實際 Lv.{}", sh.main_skill_effective_level)
                };
                let tip = if sh.three_saints_blocked_elem_levels != 0 {
                    format!(
                        "基礎 Lv.{} + 有效詞綴 {:+} 等\n（三聖已將 {:+} 等冰/雷/火元素技能等級轉化為元素法術額外傷害，法術/核心/全部等其餘等級仍正常生效）",
                        sh.main_skill_base_level, bonus, sh.three_saints_blocked_elem_levels
                    )
                } else {
                    format!(
                        "基礎 Lv.{} + 詞綴 {:+} 等（含法術/核心/全部/主動/元素等符合標籤的等級詞綴）",
                        sh.main_skill_base_level, bonus
                    )
                };
                Some((label, tip))
            }
            SkillSlotRef::Passive(i) => self
                .sandbox_bd
                .passive_skills
                .get(i)
                .and_then(|slot| {
                    self.cached_diff
                        .sandbox_result
                        .sheet
                        .aura_statuses
                        .iter()
                        .find(|a| a.name == slot.name)
                })
                .map(|a| {
                    let label = if a.level_bonus != 0 {
                        format!("→ 實際 Lv.{} ({:+})", a.effective_level, a.level_bonus)
                    } else {
                        format!("→ 實際 Lv.{}", a.effective_level)
                    };
                    let tip = format!(
                        "基礎 Lv.{} + 詞綴 {:+} 等（全部/被動及符合此光環標籤的技能等級詞綴）",
                        a.base_level, a.level_bonus
                    );
                    (label, tip)
                }),
            _ => None,
        };
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            ui.weak("技能等級:");
            ui.spacing_mut().slider_width = 84.0;
            ui.add(egui::Slider::new(&mut new_lv, 1..=30).text("級"));
            for preset_lv in [20u32, 25, 30] {
                if ui
                    .selectable_label(new_lv == preset_lv, format!("Lv.{}", preset_lv))
                    .clicked()
                {
                    new_lv = preset_lv;
                }
            }
            if let Some((badge, tip)) = eff_lv_badge {
                ui.colored_label(GREEN_UP, badge).on_hover_text(tip);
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
            let avail_h = ui.available_height().max(210.0);
            let canvas_h = (avail_h - 6.0).clamp(200.0, 376.0);
            let scale_y = (canvas_h / 376.0).clamp(0.56, 1.0);
            let active_hex_r = (18.0 * scale_y.sqrt()).clamp(11.0, 18.0);
            let passive_hex_r = (17.0 * scale_y.sqrt()).clamp(10.5, 17.0);

            ui.allocate_ui_with_layout(
                egui::vec2(bar_w, canvas_h),
                egui::Layout::top_down(egui::Align::Center),
                |ui| {
                    ui.set_max_width(bar_w);
                    ui.spacing_mut().item_spacing.y = if scale_y < 0.80 { 1.5 } else { 3.0 };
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
                            active_hex_r,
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
                            passive_hex_r,
                            RARITY_PRECIOUS,
                            selected,
                            Some(passive_badges[i]),
                        );
                        let tip = if let Some(s) = slot.filter(|s| !s.name.is_empty()) {
                            let st_line = self
                                .cached_diff
                                .sandbox_result
                                .sheet
                                .aura_statuses
                                .iter()
                                .find(|a| a.name == s.name)
                                .map(|a| {
                                    let kind = if a.is_life_seal { "生命封印" } else { "魔力封印" };
                                    let state = if !a.enabled {
                                        "已停用"
                                    } else if a.over_budget {
                                        "⚠ 封印超限（無法開啟）"
                                    } else {
                                        "開啟中"
                                    };
                                    let lv_str = if a.level_bonus != 0 {
                                        format!("Lv.{} ({:+})", a.effective_level, a.level_bonus)
                                    } else {
                                        format!("Lv.{}", a.effective_level)
                                    };
                                    if a.base_seal_pct > 0.0 {
                                        format!(
                                            "\n等級：{}｜狀態：{}｜{}: {:.1}%（基礎 {:.0}%）｜光環效果 ×{:.2}",
                                            lv_str, state, kind, a.actual_seal_pct, a.base_seal_pct, a.aura_effect_mult
                                        )
                                    } else {
                                        format!("\n等級：{}｜狀態：{}｜光環效果 ×{:.2}", lv_str, state, a.aura_effect_mult)
                                    }
                                })
                                .unwrap_or_default();
                            format!("被動/光環 [{}]：{}{}\n點擊檢視/編輯五連輔助", passive_badges[i], s.name, st_line)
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

            egui::Frame::none()
                .fill(BG_INNER_CARD)
                .stroke(egui::Stroke::new(1.0_f32, STEEL_DARK))
                .rounding(egui::Rounding::same(8.0))
                .show(ui, |ui| {
                    let (canvas_rect, _) =
                        ui.allocate_exact_size(egui::vec2(avail_w, canvas_h), egui::Sense::hover());

                    let center = egui::pos2(canvas_rect.center().x, canvas_rect.center().y + 4.0 * scale_y);
                    let ring_rx = (avail_w * 0.31).clamp(84.0, 142.0);
                    let ring_ry = (118.0 * scale_y).clamp(58.0, 118.0);

                    // 5 pentagon slots starting from Top and counting COUNTER-CLOCKWISE:
                    // 0 (① 上): -90°  -> 觸媒專屬位 (+一般輔助)
                    // 1 (② 左上): -162° -> 一般輔助
                    // 2 (③ 左下): +126° -> 華貴專屬位 (+一般輔助)
                    // 3 (④ 右下): +54°  -> 一般輔助
                    // 4 (⑤ 右上): -18°  -> 崇高專屬位 (+一般輔助)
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
                    let center_r = (34.0 * scale_y.sqrt()).clamp(22.0, 34.0);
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
                        scaled_font(ui, 12.5),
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
                        scaled_font(ui, 10.5),
                        if is_passive { RARITY_PRECIOUS } else { ARCANE_CYAN },
                    );
                    if let SkillSlotRef::Passive(pi) = self.selected_skill {
                        if let Some(p_name) = current_slot
                            .as_ref()
                            .filter(|s| !s.name.is_empty())
                            .map(|s| s.name.clone())
                        {
                            let is_en = current_slot.as_ref().map(|s| s.enabled).unwrap_or(true);
                            let st_opt = self
                                .cached_diff
                                .sandbox_result
                                .sheet
                                .aura_statuses
                                .iter()
                                .find(|a| a.name == p_name);
                            let (btn_text, btn_col) = if !is_en {
                                ("○ 已停用（點擊開啟）".to_string(), TEXT_MUTED)
                            } else if let Some(st) = st_opt {
                                if st.over_budget {
                                    (
                                        format!("⚠ 封印超限 {:.1}%", st.actual_seal_pct),
                                        RED_DOWN,
                                    )
                                } else if st.base_seal_pct > 0.0 {
                                    let kind = if st.is_life_seal { "血" } else { "魔" };
                                    (
                                        format!("● 開啟 · 封{:.1}%{}", st.actual_seal_pct, kind),
                                        GREEN_UP,
                                    )
                                } else {
                                    ("● 開啟中（點擊停用）".to_string(), GREEN_UP)
                                }
                            } else {
                                ("● 開啟中（點擊停用）".to_string(), GREEN_UP)
                            };
                            let toggle_rect = egui::Rect::from_center_size(
                                egui::pos2(center.x, center.y + center_r + 52.0),
                                egui::vec2(128.0, 20.0),
                            );
                            let toggle_resp = ui.interact(
                                toggle_rect,
                                ui.id().with(("passive_aura_toggle", pi)),
                                egui::Sense::click(),
                            );
                            ui.painter().rect(
                                toggle_rect,
                                egui::Rounding::same(10.0),
                                egui::Color32::from_rgb(20, 26, 38),
                                egui::Stroke::new(1.0_f32, btn_col),
                            );
                            ui.painter().text(
                                toggle_rect.center(),
                                egui::Align2::CENTER_CENTER,
                                btn_text,
                                scaled_font(ui, 10.0),
                                btn_col,
                            );
                            if toggle_resp
                                .on_hover_text("點擊切換此光環／被動技能的開啟或停用狀態")
                                .clicked()
                            {
                                if let Some(slot) = self.sandbox_bd.passive_skills.get_mut(pi) {
                                    slot.enabled = !slot.enabled;
                                    self.refresh_cache_and_autosave();
                                }
                            }
                        }
                    } else if let SkillSlotRef::Active(ai) = self.selected_skill {
                        if let Some(slot) = current_slot.as_ref().filter(|s| s.is_modular_skill()) {
                            let cnt = slot.modular_affixes.len();
                            let btn_col = if cnt > 0 { EMBER_GOLD } else { ARCANE_CYAN };
                            let btn_text = format!("⚙ 模組詞綴 ({}/3)", cnt);
                            let mod_rect = egui::Rect::from_center_size(
                                egui::pos2(center.x, center.y + center_r + 52.0),
                                egui::vec2(128.0, 20.0),
                            );
                            let mod_resp = ui.interact(
                                mod_rect,
                                ui.id().with(("modular_affix_btn", ai)),
                                egui::Sense::click(),
                            );
                            ui.painter().rect(
                                mod_rect,
                                egui::Rounding::same(10.0),
                                egui::Color32::from_rgb(20, 26, 38),
                                egui::Stroke::new(1.0_f32, btn_col),
                            );
                            ui.painter().text(
                                mod_rect.center(),
                                egui::Align2::CENTER_CENTER,
                                btn_text,
                                scaled_font(ui, 10.0),
                                btn_col,
                            );
                            let tip = if slot.modular_affixes.is_empty() {
                                "點擊選擇此模組化技能的隨機詞綴（程式／協定，最多 3 條）".to_string()
                            } else {
                                let lines: Vec<String> = slot
                                    .modular_affixes
                                    .iter()
                                    .map(|n| {
                                        if let Some(d) = find_modular_affix(n) {
                                            format!("• {}：{}", d.name, d.desc)
                                        } else {
                                            format!("• {}", n)
                                        }
                                    })
                                    .collect();
                                format!("已選模組詞綴（點擊編輯）：\n{}", lines.join("\n"))
                            };
                            if mod_resp.on_hover_text(tip).clicked() {
                                self.active_modal = ActiveModal::ModularAffixPicker(ai);
                            }
                        }
                    }

                    // 3. Draw 5 Surrounding Support Gem Hexagons (with real TLIDB icons!)
                    let sup_r = 25.0_f32;
                    let sup_lv_bonuses = self.cached_diff.sandbox_result.sheet.support_lv_bonuses.clone();
                    for (idx, pos) in support_centers.iter().enumerate() {
                        let gem = current_slot.as_ref().and_then(|s| s.supports[idx].as_ref());
                        let (lv_bonus, lv_parts) = match gem {
                            Some(g) if !g.is_star_tier() => sup_lv_bonuses.bonus_for_support_name(&g.name),
                            _ => (0, Vec::new()),
                        };
                        let box_w = (sup_r * 2.5).max(82.0);
                        let box_h = sup_r * 2.15 + 30.0;
                        // Position box so hex_center aligns with `pos`
                        let top_left = egui::pos2(pos.x - box_w * 0.5, pos.y - sup_r * 1.08);
                        let sup_rect = egui::Rect::from_min_size(top_left, egui::vec2(box_w, box_h));
                        let mut sup_ui = ui.new_child(egui::UiBuilder::new().max_rect(sup_rect));
                        let (s_resp, _) = paint_support_hex_slot(
                            &mut sup_ui,
                            &mut self.icon_cache,
                            gem,
                            sup_r,
                            idx,
                            lv_bonus,
                        );
                        let slot_rule_hint = match idx {
                            0 => "第 1 格（上方）：可裝一般輔助 / ◆觸媒",
                            2 => "第 3 格（左下）：可裝一般輔助 / ★華貴",
                            4 => "第 5 格（右上）：可裝一般輔助 / ★崇高",
                            _ => "一般輔助槽位（僅可裝一般輔助）",
                        };
                        let tip = if let Some(g) = gem {
                            let more_txt = if g.more_pct.abs() < 0.05 {
                                "功能/詞綴".to_string()
                            } else {
                                format!("{:+.1}%", g.more_pct)
                            };
                            let eff_lv = if !g.is_star_tier() && lv_bonus != 0 {
                                ((g.level as i32) + lv_bonus).clamp(1, 60) as u32
                            } else {
                                g.level
                            };
                            let seal_line = support_level_seal_and_aura_summary(&g.name, eff_lv, &g.desc)
                                .map(|s| format!("\n{}", s))
                                .unwrap_or_default();
                            let tier_str = if !g.is_star_tier() && lv_bonus != 0 {
                                format!("Lv.{} → Lv.{} ({:+})", g.level, eff_lv, lv_bonus)
                            } else {
                                g.tier_label()
                            };
                            let bonus_detail_line = if !g.is_star_tier() && !lv_parts.is_empty() {
                                format!("\n等級加成來源：{}", lv_parts.join("、"))
                            } else {
                                String::new()
                            };
                            let action_hint = if g.is_star_tier() {
                                "點擊調整星級 (1–5★)、更換或清空"
                            } else {
                                "點擊調整等級、更換或清空"
                            };
                            if g.desc.is_empty() {
                                format!("{} {} ({}){}{}\n{}\n{}", g.name, tier_str, more_txt, bonus_detail_line, seal_line, slot_rule_hint, action_hint)
                            } else {
                                format!("{} {} ({}){}{}\n{}\n\n{}\n{}", g.name, tier_str, more_txt, bonus_detail_line, seal_line, g.desc, slot_rule_hint, action_hint)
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

        // 主技能面板下方顯示生效的賦予輔助技能（固定深色 hex 色碼，含圖示、名稱與有效等級）
        let granted_list = self.cached_diff.sandbox_result.granted_supports.clone();
        if !granted_list.is_empty() {
            ui.add_space(6.0);
            egui::Frame::none()
                .fill(BG_INNER_CARD)
                .stroke(egui::Stroke::new(1.0_f32, STEEL_BORDER))
                .rounding(egui::Rounding::same(6.0))
                .inner_margin(egui::Margin::symmetric(8.0, 6.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        let (sp_rect, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
                        crate::ui_icons::paint_colorful(
                            ui.painter(),
                            sp_rect,
                            crate::ui_icons::IconKind::Sparkle,
                            1.0,
                            ARCANE_CYAN,
                        );
                        ui.colored_label(
                            ARCANE_CYAN,
                            egui::RichText::new("生效的賦予輔助技能（核心技能）")
                                .strong()
                                .size(scaled_size(ui, 11.2)),
                        );
                    });
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(6.0, 5.0);
                        for gs in &granted_list {
                            let lv_text = if gs.effective_level != gs.base_level {
                                format!("Lv.{} → Lv.{}", gs.base_level, gs.effective_level)
                            } else {
                                format!("Lv.{}", gs.effective_level)
                            };
                            let lv_color = if gs.effective_level > gs.base_level {
                                GREEN_UP
                            } else {
                                EMBER_GOLD
                            };
                            let (_, gs_parts) = self
                                .cached_diff
                                .sandbox_result
                                .sheet
                                .support_lv_bonuses
                                .bonus_for_support_name(&gs.name);
                            let gs_breakdown = if !gs_parts.is_empty() {
                                format!("\n加成明細：{}", gs_parts.join("、"))
                            } else {
                                String::new()
                            };
                            let tip = format!(
                                "{}\n來源：{}\n基礎 Lv.{}，技能等級加成 {:+} → 有效 Lv.{}{}",
                                gs.name, gs.source, gs.base_level, gs.level_bonus, gs.effective_level, gs_breakdown
                            );
                            let resp = egui::Frame::none()
                                .fill(STEEL_DARK)
                                .stroke(egui::Stroke::new(1.0_f32, STEEL_BORDER))
                                .rounding(egui::Rounding::same(5.0))
                                .inner_margin(egui::Margin::symmetric(6.0, 3.0))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 5.0;
                                        let (icon_rect, _) = ui.allocate_exact_size(
                                            egui::vec2(20.0, 20.0),
                                            egui::Sense::hover(),
                                        );
                                        if let Some(tex) = self
                                            .icon_cache
                                            .get_or_request(ui.ctx(), &gs.icon_url)
                                        {
                                            paint_image_contain(ui, tex, icon_rect, 3.0);
                                        } else {
                                            ui.painter().rect_filled(
                                                icon_rect,
                                                egui::Rounding::same(3.0),
                                                BG_INNER_CARD,
                                            );
                                        }
                                        ui.colored_label(
                                            TEXT_LIGHT,
                                            egui::RichText::new(&gs.name)
                                                .strong()
                                                .size(scaled_size(ui, 11.2)),
                                        );
                                        ui.colored_label(
                                            lv_color,
                                            egui::RichText::new(&lv_text)
                                                .strong()
                                                .size(scaled_size(ui, 10.8)),
                                        );
                                    });
                                })
                                .response;
                            resp.on_hover_text(tip);
                        }
                    });
                });
        }

        if let Some(sref) = clicked_select {
            self.selected_skill = sref;
        }
        if clicked_center_skill {
            self.skill_search.clear();
            self.skill_tag_filters.clear();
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
                            scaled_font(ui, 11.0),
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
                            scaled_font(ui, 9.5),
                            EMBER_GOLD,
                        );
                        if it.kind == GearKind::Vorax {
                            ui.painter().text(
                                egui::pos2(rect.left() + 5.0, rect.top() + 5.0),
                                egui::Align2::LEFT_TOP,
                                "渴血",
                                scaled_font(ui, 9.5),
                                egui::Color32::from_rgb(255, 92, 118),
                            );
                        } else if it.is_two_handed {
                            ui.painter().text(
                                egui::pos2(rect.left() + 5.0, rect.top() + 5.0),
                                egui::Align2::LEFT_TOP,
                                "雙手",
                                scaled_font(ui, 9.5),
                                EMBER_ORANGE,
                            );
                        } else if it.kind == GearKind::Legendary {
                            ui.painter().text(
                                egui::pos2(rect.left() + 5.0, rect.top() + 5.0),
                                egui::Align2::LEFT_TOP,
                                if it.corroded { "傳奇·侵蝕" } else { "傳奇" },
                                scaled_font(ui, 9.0),
                                if it.corroded {
                                    egui::Color32::from_rgb(248, 76, 98)
                                } else {
                                    RARITY_LEGENDARY
                                },
                            );
                        } else if it.corroded {
                            ui.painter().text(
                                egui::pos2(rect.left() + 5.0, rect.top() + 5.0),
                                egui::Align2::LEFT_TOP,
                                "侵蝕",
                                scaled_font(ui, 9.0),
                                egui::Color32::from_rgb(248, 76, 98),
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
                        scaled_font(ui, 11.5),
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
                            "【{} · {}】{}\n{}\n\n(點擊編輯或替換)",
                            slot.label_zh(),
                            it.kind.label_zh(),
                            it.name,
                            lines.join("\n")
                        )
                    } else {
                        format!("【{}】空槽位\n點擊開啟傳奇／自製／渴血／純文字詞條彈窗", slot.label_zh())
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
        let mut target_tab_x: Option<f32> = None;
        let mut bar_bottom_y = 0.0_f32;
        ui.horizontal(|ui| {
            for (idx, (tab, label)) in [
                (RightTab::Stats, "屬性"),
                (RightTab::Formula, "計算"),
                (RightTab::Conditions, "條件"),
                (RightTab::Analysis, "分析"),
            ]
            .iter()
            .enumerate()
            {
                let selected = self.right_tab == *tab;
                let (rect, resp) =
                    ui.allocate_exact_size(egui::vec2(tab_w, 30.0), egui::Sense::click());
                let t = ui.ctx().animate_bool_with_time(
                    egui::Id::new(("right_tab_anim", idx)),
                    selected,
                    0.15,
                );
                let h = ui.ctx().animate_bool_with_time(
                    egui::Id::new(("right_tab_hover", idx)),
                    resp.hovered(),
                    0.10,
                );
                if selected {
                    target_tab_x = Some(rect.center().x);
                    bar_bottom_y = rect.bottom();
                }
                let bg = crate::ui_icons::lerp_color(
                    BG_INNER_CARD,
                    egui::Color32::from_rgb(44, 32, 28),
                    t.max(h * 0.45),
                );
                let border = crate::ui_icons::lerp_color(
                    STEEL_BORDER,
                    EMBER_ORANGE,
                    t.max(h * 0.5),
                );
                paint_beveled_frame(
                    ui.painter(),
                    rect,
                    bg,
                    border,
                    STEEL_DARK,
                    5.0,
                    false,
                );
                let txt_col = crate::ui_icons::lerp_color(
                    TEXT_LIGHT,
                    EMBER_GOLD,
                    t.max(h * 0.35),
                );
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    *label,
                    scaled_font(ui, 12.5),
                    txt_col,
                );
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if resp.clicked() {
                    self.right_tab = *tab;
                }
            }
        });
        if let Some(tx) = target_tab_x {
            let anim_x = ui.ctx().animate_value_with_time(
                egui::Id::new("right_tab_sliding_x"),
                tx,
                0.15,
            );
            let ind = egui::Rect::from_center_size(
                egui::pos2(anim_x, bar_bottom_y - 1.5),
                egui::vec2((tab_w * 0.55).max(26.0), 2.5),
            );
            ui.painter()
                .rect_filled(ind, egui::Rounding::same(1.5), EMBER_GOLD);
        }

        ui.add_space(6.0);
        // 91TOB-style persistent top「計算面板傷害」action button across all 4 tabs
        let calc_text = if self.calc_pending {
            "計算面板傷害（偵測到新變更 · 點擊計算 / F5）"
        } else {
            "計算面板傷害（已是最新結果 · F5）"
        };
        let btn_w = ui.available_width();
        let (btn_rect, btn_resp) =
            ui.allocate_exact_size(egui::vec2(btn_w, 31.0), egui::Sense::click());
        let btn_hover = ui.ctx().animate_bool_with_time(
            egui::Id::new("calc_panel_btn_hover"),
            btn_resp.hovered(),
            0.12,
        );
        let base_fill = if self.calc_pending {
            egui::Color32::from_rgb(122, 50, 18)
        } else {
            egui::Color32::from_rgb(18, 58, 52)
        };
        let add_b = (btn_hover * 20.0) as u8;
        let fill = egui::Color32::from_rgb(
            base_fill.r().saturating_add(add_b),
            base_fill.g().saturating_add(add_b),
            base_fill.b().saturating_add(add_b),
        );
        let stroke_col = if self.calc_pending {
            EMBER_ORANGE
        } else {
            GREEN_UP.gamma_multiply(0.85 + 0.15 * btn_hover)
        };
        ui.painter()
            .rect_filled(btn_rect, egui::Rounding::same(6.0), fill);
        ui.painter().rect_stroke(
            btn_rect,
            egui::Rounding::same(6.0),
            egui::Stroke::new(1.4_f32, stroke_col),
        );
        let calc_font = scaled_font(ui, 12.5);
        let galley = ui.fonts(|f| f.layout_no_wrap(calc_text.to_owned(), calc_font, TEXT_LIGHT));
        let icon_sz = 13.5;
        let gap = 6.0;
        let total_w = icon_sz + gap + galley.size().x;
        let sx = btn_rect.center().x - total_w * 0.5;
        let play_rect = egui::Rect::from_center_size(
            egui::pos2(sx + icon_sz * 0.5, btn_rect.center().y),
            egui::vec2(icon_sz, icon_sz),
        );
        let (p_col, a_col) = if self.calc_pending {
            (EMBER_ORANGE, EMBER_GOLD)
        } else {
            crate::ui_icons::palette(crate::ui_icons::IconKind::Play)
        };
        crate::ui_icons::paint_duo(
            ui.painter(),
            play_rect,
            crate::ui_icons::IconKind::Play,
            p_col,
            a_col,
        );
        ui.painter().galley(
            egui::pos2(sx + icon_sz + gap, btn_rect.center().y - galley.size().y * 0.5),
            galley,
            TEXT_LIGHT,
        );
        if btn_resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if btn_resp.clicked() {
            if self.dummy_sim.dock_open {
                self.trigger_recalculate_async(ui.ctx(), true);
            } else {
                self.trigger_recalculate_now();
            }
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

        let lookup_sources = |label: &str| -> &[crate::calculator::BucketSourceItem] {
            if let Some(items) = res.stat_sources.get(label) {
                return items.as_slice();
            }
            match label {
                "傷害加成 (Inc 加算)" => res.sources.inc.as_slice(),
                "額外傷害總倍率 (More 疊乘)" => res.sources.more.as_slice(),
                "暴擊率" | "法術暴擊率" | "主手攻擊暴擊率" | "最終暴擊值" => {
                    res.sources.crit.as_slice()
                }
                "基礎暴擊值" => res.sources.crit_rating_flat.as_slice(),
                "暴擊值加成" => res.sources.crit_rating_pct.as_slice(),
                "法術暴擊傷害" | "攻擊暴擊傷害" => res.sources.crit_damage.as_slice(),
                "雙倍傷害機率" => res.sources.double_dmg.as_slice(),
                "施法速度" | "攻擊速度" | "主手攻擊速度" | "雙持平均攻速" | "主手單把攻速" | "副手單把攻速"
                | "施法速度加成 (Inc)" | "攻擊速度加成 (Inc)" | "施法速度額外加成 (More)" | "攻擊速度額外加成 (More)" => {
                    res.sources.speed.as_slice()
                }
                "法術迸發充能時間" | "法術迸發觸發頻率" => {
                    res.stat_sources.get("法術迸發充能恢復速度").map(|v| v.as_slice()).unwrap_or(&[])
                }
                "火焰穿透" => res.sources.pen_by_elem[crate::calculator::ElemIdx::Fire as usize].as_slice(),
                "冰冷穿透" => res.sources.pen_by_elem[crate::calculator::ElemIdx::Cold as usize].as_slice(),
                "閃電穿透" => res.sources.pen_by_elem[crate::calculator::ElemIdx::Lightning as usize].as_slice(),
                "腐蝕穿透" => res.sources.pen_by_elem[crate::calculator::ElemIdx::Erosion as usize].as_slice(),
                "護甲減傷穿透" => res.sources.pen_armor.as_slice(),
                "護甲值加成" | "護甲值額外加成" | "護甲物理傷害減免" => {
                    res.stat_sources.get("護甲值").map(|v| v.as_slice()).unwrap_or(&[])
                }
                "閃避值加成" | "閃避值額外加成" | "攻擊閃避率" | "法術閃避率" => {
                    res.stat_sources.get("閃避值").map(|v| v.as_slice()).unwrap_or(&[])
                }
                "最大生命加成 (Inc)" | "最大生命額外加成" => {
                    res.stat_sources.get("生命").map(|v| v.as_slice()).unwrap_or(&[])
                }
                "每秒恢復生命" => {
                    res.stat_sources.get("每秒生命回復").map(|v| v.as_slice()).unwrap_or(&[])
                }
                "生命自然恢復速度" => {
                    res.stat_sources.get("生命自然恢復速度").map(|v| v.as_slice()).unwrap_or(&[])
                }
                "最大護盾" | "最大護盾加成 (Inc)" | "最大護盾額外加成" => {
                    res.stat_sources.get("護盾").map(|v| v.as_slice()).unwrap_or(&[])
                }
                "最大魔力加成 (Inc)" | "最大魔力額外加成" => {
                    res.stat_sources.get("魔力").map(|v| v.as_slice()).unwrap_or(&[])
                }
                "每秒恢復魔力" => {
                    res.stat_sources.get("每秒魔力回復").map(|v| v.as_slice()).unwrap_or(&[])
                }
                "魔力自然恢復速度" => {
                    res.stat_sources.get("魔力自然恢復速度").map(|v| v.as_slice()).unwrap_or(&[])
                }
                "移動速度 (米/秒)" => {
                    res.stat_sources.get("移動速度加成").map(|v| v.as_slice()).unwrap_or(&[])
                }
                "移動速度 (額外)" => {
                    res.stat_sources.get("移動速度額外加成").map(|v| v.as_slice()).unwrap_or(&[])
                }
                l if l.contains("附加物理") => res.sources.flat_by_elem[crate::calculator::ElemIdx::Phys as usize].as_slice(),
                l if l.contains("附加火焰") => res.sources.flat_by_elem[crate::calculator::ElemIdx::Fire as usize].as_slice(),
                l if l.contains("附加冰冷") => res.sources.flat_by_elem[crate::calculator::ElemIdx::Cold as usize].as_slice(),
                l if l.contains("附加閃電") => res.sources.flat_by_elem[crate::calculator::ElemIdx::Lightning as usize].as_slice(),
                l if l.contains("附加腐蝕") => res.sources.flat_by_elem[crate::calculator::ElemIdx::Erosion as usize].as_slice(),
                l if l.contains("附加") => res.sources.flat.as_slice(),
                _ => &[],
            }
        };

        let render_attr_row = |ui: &mut egui::Ui,
                               label: &str,
                               value: &str,
                               val_col: egui::Color32,
                               tip: &str| {
            let sources = lookup_sources(label);
            let expand_id = ui.make_persistent_id(("stat_row_expand", label));
            let is_expanded = ui.data_mut(|d| d.get_temp::<bool>(expand_id).unwrap_or(false));
            let row_h = 19.0;
            let avail_w = ui.available_width();
            let (rect, resp) =
                ui.allocate_exact_size(egui::vec2(avail_w, row_h), egui::Sense::click());
            let painter = ui.painter();

            if resp.hovered() || is_expanded {
                painter.rect_filled(
                    rect,
                    egui::Rounding::same(3.0),
                    egui::Color32::from_rgba_unmultiplied(
                        255,
                        190,
                        90,
                        if is_expanded { 28 } else { 18 },
                    ),
                );
            }
            if resp.clicked() {
                ui.data_mut(|d| d.insert_temp(expand_id, !is_expanded));
            }

            let arrow = if is_expanded { "v " } else if !sources.is_empty() { "> " } else { "" };
            let display_lbl = if arrow.is_empty() {
                label.to_string()
            } else {
                format!("{}{}", arrow, label)
            };

            let font_lbl = scaled_font(ui, 11.5);
            let font_val = scaled_font(ui, 11.5);

            let lbl_galley = painter.layout_no_wrap(display_lbl, font_lbl, if is_expanded { EMBER_GOLD } else { TEXT_MUTED });
            let val_galley = painter.layout_no_wrap(value.to_string(), font_val, val_col);

            let lbl_w = lbl_galley.size().x;
            let val_w = val_galley.size().x;
            let cy = rect.center().y;

            painter.galley(
                egui::pos2(rect.left() + 2.0, cy - lbl_galley.size().y * 0.5),
                lbl_galley,
                if is_expanded { EMBER_GOLD } else { TEXT_MUTED },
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

            let hover_msg = if !tip.is_empty() {
                format!("{}\n（點擊展開/收合屬性來源）", tip)
            } else {
                format!("{}: {}\n（點擊展開/收合屬性來源）", label, value)
            };
            resp.on_hover_text(hover_msg);

            if is_expanded {
                egui::Frame::none()
                    .fill(egui::Color32::from_rgb(0x11, 0x13, 0x18))
                    .stroke(egui::Stroke::new(0.8_f32, STEEL_DARK))
                    .rounding(egui::Rounding::same(4.0))
                    .inner_margin(egui::Margin::symmetric(8.0, 5.0))
                    .show(ui, |ui| {
                        ui.set_width((avail_w - 16.0).max(120.0));
                        if sources.is_empty() {
                            ui.label(
                                egui::RichText::new("無額外詞綴來源（僅基礎值或尚無對應詞綴）")
                                    .size(scaled_size(ui, 10.0))
                                    .color(TEXT_MUTED),
                            );
                        } else {
                            for item in sources {
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(
                                        egui::RichText::new(format!("[{}]", item.source))
                                            .size(scaled_size(ui, 10.0))
                                            .color(ARCANE_CYAN),
                                    );
                                    ui.label(
                                        egui::RichText::new(&item.value_text)
                                            .size(scaled_size(ui, 10.0))
                                            .strong()
                                            .color(EMBER_GOLD),
                                    );
                                    if !item.detail.is_empty() {
                                        ui.label(
                                            egui::RichText::new(&item.detail)
                                                .size(scaled_size(ui, 9.5))
                                                .color(TEXT_MUTED),
                                        );
                                    }
                                });
                            }
                        }
                    });
                ui.add_space(2.0);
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
                            egui::RichText::new(title).size(scaled_size(ui, 12.0)).strong(),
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
                &format!(
                    "{:.2} /s ({:+.0}% × {:.2})",
                    b.effective_speed, b.total_speed_inc_pct, b.speed_more_factor
                ),
                ARCANE_CYAN,
                &format!(
                    "{}: {:.2}/s（加成 {:+.1}% Inc × 額外 ×{:.2} More）",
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
            let lv_val_str = if sh.skill_level_bonus != 0 {
                format!(
                    "Lv.{} (基礎 {} {:+})",
                    sh.main_skill_effective_level, sh.main_skill_base_level, sh.skill_level_bonus
                )
            } else {
                format!("Lv.{}", sh.main_skill_effective_level)
            };
            let lv_tip = if sh.three_saints_blocked_elem_levels != 0 {
                format!(
                    "主技能有效等級：Lv.{}（基礎 Lv.{} + 詞綴 {:+} 等）\n三聖例外：冰/雷/火元素技能等級 ({:+}) 已轉為元素法術額外傷害，不計入技能等級；法術/核心/全部/主動等其餘等級詞綴照常生效（點擊展開來源）",
                    sh.main_skill_effective_level, sh.main_skill_base_level, sh.skill_level_bonus, sh.three_saints_blocked_elem_levels
                )
            } else {
                format!(
                    "主技能有效等級：Lv.{}（基礎 Lv.{} + 詞綴 {:+} 等；點擊展開各來源明細）",
                    sh.main_skill_effective_level, sh.main_skill_base_level, sh.skill_level_bonus
                )
            };
            render_attr_row(
                ui,
                "技能等級",
                &lv_val_str,
                if sh.skill_level_bonus > 0 { GREEN_UP } else { TEXT_LIGHT },
                &lv_tip,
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
                "已封印魔力",
                &format!("{:.1}%（剩餘 {:.1}%）", sh.sealed_mana_pct, (100.0 - sh.sealed_mana_pct).max(0.0)),
                if sh.sealed_mana_pct > 100.0 { RED_DOWN } else if sh.sealed_mana_pct > 0.0 { ARCANE_BLUE } else { TEXT_LIGHT },
                "",
            );
            if sh.sealed_life_pct > 0.0 || sh.aura_statuses.iter().any(|a| a.is_life_seal) {
                render_attr_row(
                    ui,
                    "已封印生命",
                    &format!("{:.1}%（剩餘 {:.1}%）", sh.sealed_life_pct, (100.0 - sh.sealed_life_pct).max(0.0)),
                    if sh.sealed_life_pct >= 100.0 { RED_DOWN } else { GREEN_UP },
                    "",
                );
            }
            render_attr_row(
                ui,
                "光環效果",
                &format!("{:.1}%", sh.aura_effect_pct),
                TEXT_LIGHT,
                "",
            );
            render_attr_row(
                ui,
                "靈藥效果",
                &format!(
                    "×{:.2} ({:+.0}% / 額外 {:+.0}%)",
                    sh.elixir_effect_mult, sh.elixir_effect_inc_pct, sh.elixir_effect_more_pct
                ),
                if sh.elixir_effect_mult > 1.001 { GREEN_UP } else { TEXT_LIGHT },
                &format!(
                    "靈藥效果最終倍率：×{:.2}\n靈藥效果加成 (Inc)：{:+.1}%\n額外靈藥效果 (More)：{:+.1}%（×{:.2}）\n影響藥香師特性（甘草前調藥香瓶）與所有主動靈藥技能",
                    sh.elixir_effect_mult,
                    sh.elixir_effect_inc_pct,
                    sh.elixir_effect_more_pct,
                    1.0 + sh.elixir_effect_more_pct / 100.0
                ),
            );
            render_attr_row(
                ui,
                "護盾",
                &format!("{:.0}/{:.0}", sh.max_energy_shield, sh.max_energy_shield),
                ARCANE_CYAN,
                "",
            );
            let char_lv = self.sandbox_bd.hero.effective_character_level();
            let quest_en = if char_lv >= 60 { 3 } else { 0 };
            render_attr_row(
                ui,
                "能量",
                &format!("{}/{}", sh.energy_used, sh.energy_max),
                if sh.energy_used > sh.energy_max { RED_DOWN } else { TEXT_LIGHT },
                &format!(
                    "輔助欄位消耗總計（技能本體 0，第 1–5 輔助格 0/10/15/50/100） / 上限 {}（角色 Lv.{} 提供 {} + 劇情 {} + 裝備滿賦能 427）",
                    sh.energy_max, char_lv, char_lv + 1, quest_en
                ),
            );
        });

        // 3. 抗性
        render_section(ui, "抗性", &|ui| {
            let fmt_res = |eff: f64, uncapped: f64, cap: f64| -> String {
                if uncapped.round() > eff.round() {
                    format!("{:.0}%({:.0}%)", eff, uncapped)
                } else {
                    format!("{:.0}% (上限 {:.0}%)", eff, cap)
                }
            };
            let fmt_res_tip = |label: &str, eff: f64, uncapped: f64, cap: f64, extra: &str| -> String {
                if uncapped.round() > eff.round() {
                    if extra.is_empty() {
                        format!(
                            "{}: 有效 {:.0}% / 實際 {:.0}%（上限 {:.0}%，超出 {:.0}%）",
                            label, eff, uncapped, cap, uncapped - eff
                        )
                    } else {
                        format!(
                            "{}: 有效 {:.0}% / 實際 {:.0}%（上限 {:.0}%，超出 {:.0}%）\n{}",
                            label, eff, uncapped, cap, uncapped - eff, extra
                        )
                    }
                } else {
                    extra.to_string()
                }
            };
            render_attr_row(
                ui,
                "火焰抗性",
                &fmt_res(sh.fire_res_pct, sh.fire_res_uncapped_pct, sh.fire_res_cap),
                EMBER_ORANGE,
                &fmt_res_tip("火焰抗性", sh.fire_res_pct, sh.fire_res_uncapped_pct, sh.fire_res_cap, ""),
            );
            render_attr_row(
                ui,
                "冰冷抗性",
                &fmt_res(sh.cold_res_pct, sh.cold_res_uncapped_pct, sh.cold_res_cap),
                ARCANE_CYAN,
                &fmt_res_tip("冰冷抗性", sh.cold_res_pct, sh.cold_res_uncapped_pct, sh.cold_res_cap, ""),
            );
            render_attr_row(
                ui,
                "閃電抗性",
                &fmt_res(sh.lightning_res_pct, sh.lightning_res_uncapped_pct, sh.lightning_res_cap),
                EMBER_GOLD,
                &fmt_res_tip("閃電抗性", sh.lightning_res_pct, sh.lightning_res_uncapped_pct, sh.lightning_res_cap, ""),
            );
            render_attr_row(
                ui,
                "腐蝕抗性",
                &fmt_res(sh.erosion_res_pct, sh.erosion_res_uncapped_pct, sh.erosion_res_cap),
                RARITY_PRECIOUS,
                &fmt_res_tip(
                    "腐蝕抗性",
                    sh.erosion_res_pct,
                    sh.erosion_res_uncapped_pct,
                    sh.erosion_res_cap,
                    &format!(
                        "腐蝕抗性: {:.0}%（腐蝕抗性本身不提供元素異常避免；需裝備核心天賦 [抵抗] 才會依 1:1 轉換）",
                        sh.erosion_res_pct
                    ),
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
            if sh.is_spell {
                render_attr_row(
                    ui,
                    "施法速度",
                    &format!("{:.2}", sh.main_hand_speed),
                    TEXT_LIGHT,
                    "",
                );
            } else if sh.is_dual_wield {
                render_attr_row(
                    ui,
                    "雙持平均攻速",
                    &format!("{:.2}", sh.main_hand_speed),
                    ARCANE_CYAN,
                    "編年史官方規則：雙持時採主手與副手武器攻速平均值計算",
                );
                render_attr_row(
                    ui,
                    "主手單把攻速",
                    &format!("{:.2}", sh.main_hand_single_speed),
                    TEXT_MUTED,
                    "",
                );
                render_attr_row(
                    ui,
                    "副手單把攻速",
                    &format!("{:.2}", sh.off_hand_single_speed),
                    TEXT_MUTED,
                    "",
                );
            } else {
                render_attr_row(
                    ui,
                    "主手攻擊速度",
                    &format!("{:.2}", sh.main_hand_speed),
                    TEXT_LIGHT,
                    if sh.off_hand_is_shield {
                        "副手為盾牌（不具武器攻速，不均攤主手攻擊速度）"
                    } else {
                        ""
                    },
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
            if sh.is_spell || sh.spell_burst_max > 0 || sh.has_play_safe || sh.has_insatiable_greed {
                render_attr_row(
                    ui,
                    "法術迸發上限",
                    &format!("{} 層", sh.spell_burst_max),
                    if sh.spell_burst_max > 0 { ARCANE_CYAN } else { TEXT_MUTED },
                    "編年史官方規則：法術迸發上限初始為 0，至少需 1 層上限才會啟動法術迸發充能與釋放",
                );
                render_attr_row(
                    ui,
                    "法術迸發充能速度 (Inc)",
                    &format!("{:+.1}%", sh.spell_burst_charge_inc_pct),
                    TEXT_LIGHT,
                    "含直接充能速度詞綴；裝備【穩紮穩打】會將 100% 施法速度加成納入；裝備【慾求無厭】會將 150% 攻擊速度加成納入",
                );
                render_attr_row(
                    ui,
                    "法術迸發充能速度 (More)",
                    &format!("{:+.1}%", sh.spell_burst_charge_more_pct),
                    TEXT_LIGHT,
                    "所有「額外法術迸發充能速度」詞綴疊乘（含【穩紮穩打】100% 額外施法速度與 額外 -33%）",
                );
                render_attr_row(
                    ui,
                    "法術迸發充能恢復速度",
                    &format!("{:.1}%", sh.spell_burst_charge_speed_pct),
                    if sh.spell_burst_charge_speed_pct >= 230.0 { EMBER_GOLD } else { ARCANE_CYAN },
                    "編年史官方公式：充能恢復速度 = (1 + 充能速度 Inc%) × Π(1 + 充能速度 More%) × 100%（基礎 100%）",
                );
                render_attr_row(
                    ui,
                    "法術迸發充能時間",
                    &format!("{:.2} 秒", sh.spell_burst_charge_time_sec),
                    TEXT_LIGHT,
                    "編年史官方公式：充能時間 = 2.0 秒 ÷ 充能恢復速度倍率（從 0 充能至上限所需時間）",
                );
                if sh.spell_burst_max > 0 {
                    render_attr_row(
                        ui,
                        "法術迸發觸發頻率",
                        &format!("{:.2} 次/秒", sh.spell_burst_casts_per_sec),
                        EMBER_GOLD,
                        "（法術迸發上限 + 1）÷ 充能時間（啟動本體 1 發 + 消耗 N 層充能，如迸發 5 = 單輪 6 發；凝河達門檻或放逐：迸發等自動滿充能觸發時，總 DPS 直接以此頻率取代手動施速計算）",
                    );
                }
            }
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
                "編年史官方公式：暴擊率(%) = (基礎暴擊值 / 100) × (1 + 暴擊值%) × Π(1 + 額外暴擊值%) = 最終暴擊值 / 100（法術初始 500；攻擊依主手武器暴擊值；10,000 暴擊值 = 100%）",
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
                &format_capped_pct(b.double_damage_chance_pct, b.double_damage_chance_uncapped_pct, 100.0, 1),
                if b.double_damage_chance_pct > 0.0 { EMBER_ORANGE } else { TEXT_LIGHT },
                "上限 100%（超過部分顯示總值與溢出量）",
            );
            render_attr_row(ui, "技能範圍加成", &format!("{:+.1}%", sh.skill_area_pct), TEXT_LIGHT, "");
            render_attr_row(
                ui,
                "投射物數量",
                &format!("{:+}", sh.projectile_count),
                TEXT_LIGHT,
                "僅顯示面板投射物數量增量（不自動乘入直傷 DPS；若技能可霰彈重疊命中，請於計算樹頂部手動調整「單次命中次數」）",
            );
            render_attr_row(
                ui,
                "投射物速度",
                &format!("{:+.1}%", sh.effective_proj_speed_pct),
                if sh.effective_proj_speed_pct.abs() > 0.1 { ARCANE_CYAN } else { TEXT_LIGHT },
                &format!("增加 {:+.1}% × 額外 {:+.1}%（狂風僅取增加%之 60%）", sh.proj_speed_inc_pct, sh.proj_speed_more_pct),
            );
            render_attr_row(
                ui,
                "單次命中次數",
                &format!("×{}", sh.hit_count_per_cast.max(1)),
                if sh.hit_count_per_cast > 1 { EMBER_GOLD } else { TEXT_MUTED },
                "多投射物散彈重疊或分段命中次數",
            );
            render_attr_row(ui, "收割回復速度", &format!("{:+.1}%", sh.reap_recovery_pct), TEXT_LIGHT, "");
            if sh.focus_blessing_stacks > 0 || sh.agility_blessing_stacks > 0 || sh.tenacity_blessing_stacks > 0 {
                render_attr_row(
                    ui,
                    "聚能 / 靈動 / 堅韌祝福",
                    &format!(
                        "{}/{} · {}/{} · {}/{}",
                        sh.focus_blessing_stacks,
                        sh.focus_blessing_max,
                        sh.agility_blessing_stacks,
                        sh.agility_blessing_max,
                        sh.tenacity_blessing_stacks,
                        sh.tenacity_blessing_max
                    ),
                    EMBER_GOLD,
                    "聚能：每層額外+5%傷害；靈動：每層+4%攻施速與額外+2%傷害；堅韌：每層額外-4%承受傷害",
                );
            }
            if sh.fervor_rating > 0.0 {
                render_attr_row(
                    ui,
                    "戰意值",
                    &format!("{:.0} 點（效果 {:+.0}%）", sh.fervor_rating, sh.fervor_effect_pct),
                    EMBER_ORANGE,
                    "每點戰意值 +2% 攻擊與法術暴擊值（受戰意效果加成）",
                );
            }
            if sh.affliction_max_pct > 0.0 {
                render_attr_row(
                    ui,
                    "加劇滿層持續承傷",
                    &format!("+{:.1}%", sh.affliction_max_pct),
                    RARITY_PRECIOUS,
                    "滿層加劇對敵人造成的額外持續承受傷害（真實之焰取其 65% 轉為擊中火焰額外傷害）",
                );
            }
            if sh.cull_threshold_pct > 0.0 {
                render_attr_row(
                    ui,
                    "生命淘汰門檻",
                    &format!("低於 {:.1}% 淘汰", sh.cull_threshold_pct),
                    EMBER_ORANGE,
                    "實戰擊敗低於門檻血量的敵人（不自動換算至木樁直傷 DPS）",
                );
            }
            if sh.estimated_dot_dps > 0.0 {
                render_attr_row(
                    ui,
                    "持續 / 異常 DPS 估算",
                    &format_dps_human(sh.estimated_dot_dps),
                    EMBER_ORANGE,
                    "已排除重複計算的持續傷害主池詞綴；含 DoT Inc/More、加劇、苦痛糾纏詛咒與收割回復速度加成",
                );
            }
            if sh.estimated_minion_dps > 0.0 {
                render_attr_row(
                    ui,
                    "召喚物 / 哨衛 DPS 估算",
                    &format_dps_human(sh.estimated_minion_dps),
                    ARCANE_CYAN,
                    "已排除重複計算的召喚詞綴；含召喚物/哨衛傷害、攻施速、預設基礎數量(哨衛2/召喚3)+上限加成與 [同頻共振]",
                );
            }
        });

        // 5. 生存
        render_section(ui, "生存", &|ui| {
            render_attr_row(ui, "護甲值", &format!("{:.0}", sh.armor), TEXT_LIGHT, "");
            render_attr_row(ui, "護甲值加成", &format!("{:+.1}%", sh.armor_inc_pct), TEXT_MUTED, "");
            render_attr_row(ui, "護甲值額外加成", &format!("{:+.1}%", sh.armor_more_pct), TEXT_MUTED, "");
            render_attr_row(
                ui,
                "護甲物理傷害減免",
                &format_capped_pct(sh.armor_phys_mit_pct, sh.armor_phys_mit_raw_pct, 80.0, 1),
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
            render_attr_row(ui, "攻擊閃避率", &format_capped_pct(sh.attack_dodge_pct, sh.dodge_raw_pct, sh.dodge_cap_pct, 1), TEXT_LIGHT, &format!("預設上限 75%（目前上限 {:.0}%）", sh.dodge_cap_pct));
            render_attr_row(ui, "法術閃避率", &format_capped_pct(sh.spell_dodge_pct, sh.dodge_raw_pct, sh.dodge_cap_pct, 1), TEXT_LIGHT, &format!("預設上限 75%（目前上限 {:.0}%）", sh.dodge_cap_pct));
            render_attr_row(ui, "格擋率上限", &format!("{:.0}%", sh.block_cap_pct), TEXT_MUTED, "");
            render_attr_row(ui, "攻擊格擋率", &format_capped_pct(sh.attack_block_pct, sh.attack_block_uncapped_pct, sh.block_cap_pct, 1), TEXT_LIGHT, "");
            render_attr_row(ui, "法術格擋率", &format_capped_pct(sh.spell_block_pct, sh.spell_block_uncapped_pct, sh.block_cap_pct, 1), TEXT_LIGHT, "");
            render_attr_row(ui, "格擋比例上限", &format!("{:.0}%", sh.block_ratio_cap_pct), TEXT_MUTED, "預設 60%，最高 80%");
            render_attr_row(ui, "格擋比例", &format_capped_pct(sh.block_ratio_pct, sh.block_ratio_uncapped_pct, sh.block_ratio_cap_pct, 1), TEXT_LIGHT, "基礎 30%");
            render_attr_row(ui, "擊中傷害減免", &format_capped_pct(sh.hit_dr_pct, sh.hit_dr_uncapped_pct, 90.0, 1), TEXT_LIGHT, "上限 90%");
            render_attr_row(ui, "全域傷害減免", &format_capped_pct(sh.global_dr_pct, sh.global_dr_uncapped_pct, 90.0, 1), TEXT_LIGHT, "上限 90%");
            render_attr_row(ui, "物理傷害減免", &format_capped_pct(sh.phys_dr_pct, sh.phys_dr_uncapped_pct, 90.0, 1), TEXT_LIGHT, "上限 90%");
            render_attr_row(ui, "元素傷害減免", &format_capped_pct(sh.elem_dr_pct, sh.elem_dr_uncapped_pct, 90.0, 1), TEXT_LIGHT, "上限 90%");
            let avoid_tip = if sh.status_defense.elemental_all_immune {
                "玩家已透過裝備／天賦／石板等完全免疫全部 4 種元素異常（點燃／冰結／冰封／麻痺）。\n溢出避免元素異常機率另行計算（不含免疫補滿）。"
            } else if sh.status_defense.resistance_core_active {
                "已啟動核心天賦 [抵抗]：每 1% 有效腐蝕抗性提供 +1% 元素異常避免機率，上限 100%（溢出量可供 [反作用力之虹] 等詞綴讀取）。"
            } else {
                "未啟動核心天賦 [抵抗]，腐蝕抗性不會自動轉換；僅採計裝備／天賦／石板／光環提供的避免元素異常機率（上限 100%）。"
            };
            render_attr_row(
                ui,
                "元素異常避免機率",
                &format_capped_pct(sh.ailment_avoid_pct, sh.ailment_avoid_uncapped_pct, 100.0, 0),
                RARITY_PRECIOUS,
                avoid_tip,
            );
            // 可收合「異常與控制防禦」明細區（沿用 render_attr_row 的 ui.data_mut 暫存展開狀態）
            {
                let sd = &sh.status_defense;
                let panel_id = ui.make_persistent_id("status_defense_detail_open");
                let mut open = ui.data_mut(|d| d.get_temp::<bool>(panel_id).unwrap_or(false));
                let elem_imm = sd.elemental_immune_count();
                let ctrl_imm = sd.control_immune_count();
                let summary_txt = format!(
                    "元素 {}/4 · 避免 {:.0}%｜控制 {}/4",
                    elem_imm,
                    sd.elemental_avoid_capped_pct(),
                    ctrl_imm
                );
                let arrow = if open { "v" } else { ">" };
                let header_resp = ui
                    .horizontal(|ui| {
                        let lbl = ui.add(
                            egui::Label::new(
                                egui::RichText::new(format!("{} 異常與控制防禦", arrow))
                                    .size(scaled_size(ui, 11.5))
                                    .color(EMBER_GOLD),
                            )
                            .sense(egui::Sense::click()),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                egui::RichText::new(&summary_txt)
                                    .size(scaled_size(ui, 10.5))
                                    .color(TEXT_MUTED),
                            );
                        });
                        lbl
                    })
                    .inner;
                if header_resp.clicked() {
                    open = !open;
                    ui.data_mut(|d| d.insert_temp(panel_id, open));
                }
                if open && sd.player.len() >= crate::effects::StatusKind::COUNT {
                    egui::Frame::none()
                        .fill(egui::Color32::from_rgb(0x11, 0x13, 0x18))
                        .stroke(egui::Stroke::new(0.8_f32, STEEL_DARK))
                        .rounding(4.0)
                        .inner_margin(egui::Margin::symmetric(8.0, 6.0))
                        .show(ui, |ui| {
                            let groups: [(&str, &[crate::effects::StatusKind]); 4] = [
                                ("元素異常", &crate::effects::StatusKind::ELEMENTAL_AILMENTS),
                                ("非元素持續異常", &crate::effects::StatusKind::DOT_AILMENTS),
                                ("控制類狀態", &crate::effects::StatusKind::CONTROL_EFFECTS),
                                ("詛咒", &[crate::effects::StatusKind::Curse]),
                            ];
                            for (g_idx, (g_name, kinds)) in groups.iter().enumerate() {
                                if g_idx > 0 {
                                    ui.add_space(3.0);
                                }
                                ui.label(
                                    egui::RichText::new(*g_name)
                                        .size(scaled_size(ui, 10.5))
                                        .color(BRONZE_BORDER)
                                        .strong(),
                                );
                                for &kind in *kinds {
                                    let st = sd.player_state(kind);
                                    let mut badges: Vec<String> = Vec::new();
                                    let (primary, color) = if st.immune {
                                        ("免疫".to_string(), GREEN_UP)
                                    } else {
                                        let recv = st.effective_receive_chance_pct();
                                        let c = if recv <= 0.01 {
                                            GREEN_UP
                                        } else if recv < 99.9 {
                                            RARITY_PRECIOUS
                                        } else {
                                            TEXT_MUTED
                                        };
                                        (format!("受擊 {:.0}%", recv), c)
                                    };
                                    badges.push(primary);
                                    if st.effect_inc_pct.abs() > 0.05 {
                                        badges.push(format!("效×{:.2}", st.effect_mult()));
                                    }
                                    if st.damage_immune {
                                        badges.push("傷免".to_string());
                                    } else if kind.has_dot_damage()
                                        && (st.damage_taken_mult() - 1.0).abs() > 0.005
                                    {
                                        badges.push(format!("傷×{:.2}", st.damage_taken_mult()));
                                    }
                                    let tip = if st.sources.is_empty() {
                                        format!("{}：目前無相關詞條", kind.label_zh())
                                    } else {
                                        format!("{} 來源：\n{}", kind.label_zh(), st.sources.join("\n"))
                                    };
                                    let row = ui.horizontal(|ui| {
                                        ui.label(
                                            egui::RichText::new(kind.label_zh())
                                                .size(scaled_size(ui, 10.5))
                                                .color(TEXT_LIGHT),
                                        );
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                ui.label(
                                                    egui::RichText::new(badges.join(" · "))
                                                        .size(scaled_size(ui, 10.5))
                                                        .color(color),
                                                );
                                            },
                                        );
                                    });
                                    row.response.on_hover_text(tip);
                                }
                            }
                            if !sd.inactive_notes.is_empty() {
                                ui.add_space(4.0);
                                ui.separator();
                                ui.label(
                                    egui::RichText::new(format!(
                                        "未觸發／尚未串接條件（{}）",
                                        sd.inactive_notes.len()
                                    ))
                                    .size(scaled_size(ui, 10.0))
                                    .color(RARITY_PRECIOUS),
                                );
                                for note in sd.inactive_notes.iter().take(6) {
                                    let line = format!(
                                        "• {}（{}）— {}",
                                        note.summary, note.source, note.reason
                                    );
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(line)
                                                .size(scaled_size(ui, 9.5))
                                                .color(TEXT_MUTED),
                                        )
                                        .wrap(),
                                    );
                                }
                                if sd.inactive_notes.len() > 6 {
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "…另有 {} 條條件式防禦詞條",
                                            sd.inactive_notes.len() - 6
                                        ))
                                        .size(scaled_size(ui, 9.5))
                                        .color(TEXT_MUTED),
                                    );
                                }
                            }
                        });
                }
            }
            render_attr_row(
                ui,
                "持續傷害減免",
                &format!("{:.1}%", sh.dot_dr_pct),
                TEXT_LIGHT,
                "僅減免持續傷害（不計入上方擊中 EHP 與單次最大承受傷害）",
            );
            render_attr_row(
                ui,
                "受傷緩衝",
                &format!("{:.1}%", sh.damage_buffer_pct),
                if sh.damage_buffer_pct > 0.0 { ARCANE_CYAN } else { TEXT_MUTED },
                "將部分承受傷害延遲至後續分段結算（僅機制參考，不計入單次最大承受 Max Hit）",
            );
            if sh.es_recharge_speed_pct.abs() > 0.05 || sh.max_energy_shield > 0.0 {
                render_attr_row(
                    ui,
                    "護盾充能速度",
                    &format!("{:+.1}%", sh.es_recharge_speed_pct),
                    if sh.es_recharge_speed_pct.abs() > 0.05 { ARCANE_CYAN } else { TEXT_MUTED },
                    "加快能量護盾充能恢復速度（僅機制參考，不計入擊中 EHP）",
                );
            }
        });

        // 6. 生命 / 護盾 / 魔力
        render_section(ui, "生命 / 護盾 / 魔力", &|ui| {
            let sus = &sh.sustain;
            render_attr_row(ui, "生命", &format!("{:.0}", sh.max_life), GREEN_UP, "");
            render_attr_row(ui, "最大生命加成 (Inc)", &format!("{:+.1}%", sh.life_inc_pct), TEXT_MUTED, "");
            render_attr_row(ui, "最大生命額外加成", &format!("{:+.1}%", sh.life_more_pct), TEXT_MUTED, "");
            let life_regen_pct_of_max = if sh.max_life > 0.0 {
                sus.life_regen_per_sec / sh.max_life * 100.0
            } else {
                0.0
            };
            render_attr_row(
                ui,
                "每秒恢復生命",
                &format!("{:.1} /s ({:.2}%)", sus.life_regen_per_sec, life_regen_pct_of_max),
                GREEN_UP,
                &format!(
                    "編年史官方公式：(最大生命 × 每秒%自然恢復 + 每秒固定自然恢復) × (1 + 生命自然恢復速度 {:+.1}%)；角色初始基礎為 0",
                    sus.life_regen_speed_inc_pct
                ),
            );
            render_attr_row(
                ui,
                "生命自然恢復速度",
                &format!("{:+.1}%", sus.life_regen_speed_inc_pct),
                TEXT_MUTED,
                "",
            );
            render_attr_row(ui, "最大護盾", &format!("{:.0}", sh.max_energy_shield), ARCANE_CYAN, "");
            render_attr_row(ui, "最大護盾加成 (Inc)", &format!("{:+.1}%", sh.es_inc_pct), TEXT_MUTED, "");
            render_attr_row(ui, "最大護盾額外加成", &format!("{:+.1}%", sh.es_more_pct), TEXT_MUTED, "");
            render_attr_row(ui, "魔力", &format!("{:.0}", sh.max_mana), ARCANE_BLUE, "");
            render_attr_row(ui, "最大魔力加成 (Inc)", &format!("{:+.1}%", sh.mana_inc_pct), TEXT_MUTED, "");
            render_attr_row(ui, "最大魔力額外加成", &format!("{:+.1}%", sh.mana_more_pct), TEXT_MUTED, "");
            let mana_regen_pct_of_max = if sh.max_mana > 0.0 {
                sus.mana_regen_per_sec / sh.max_mana * 100.0
            } else {
                0.0
            };
            render_attr_row(
                ui,
                "每秒恢復魔力",
                &format!("{:.1} /s ({:.2}%)", sus.mana_regen_per_sec, mana_regen_pct_of_max),
                ARCANE_BLUE,
                &format!(
                    "編年史官方公式：(基礎 7 + 最大魔力 × (基礎 1.75% + 每秒%自然恢復) + 每秒固定自然恢復) × (1 + 魔力自然恢復速度 {:+.1}%)",
                    sus.mana_regen_speed_inc_pct
                ),
            );
            render_attr_row(
                ui,
                "魔力自然恢復速度",
                &format!("{:+.1}%", sus.mana_regen_speed_inc_pct),
                TEXT_MUTED,
                "",
            );
        });

        // 7. 等效生命池 EHP
        render_section(ui, "等效生命池 EHP", &|ui| {
            render_attr_row(ui, "物理 EHP", &format!("{:.0}", s.ehp_phys), TEXT_LIGHT, "");
            render_attr_row(ui, "火焰 EHP", &format!("{:.0}", s.ehp_fire), EMBER_ORANGE, "");
            render_attr_row(ui, "冰冷 EHP", &format!("{:.0}", s.ehp_cold), ARCANE_CYAN, "");
            render_attr_row(ui, "閃電 EHP", &format!("{:.0}", s.ehp_lightning), EMBER_GOLD, "");
            render_attr_row(ui, "腐蝕 EHP", &format!("{:.0}", s.ehp_erosion), RARITY_PRECIOUS, "");
            if !sh.incoming_conv_summary.is_empty() {
                ui.add_space(3.0);
                for line in &sh.incoming_conv_summary {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        ui.colored_label(
                            TEXT_MUTED,
                            egui::RichText::new("承傷轉化").size(scaled_size(ui, 11.5)),
                        );
                        ui.colored_label(
                            GREEN_UP,
                            egui::RichText::new(line).size(scaled_size(ui, 11.5)),
                        );
                    });
                }
            }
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
            render_attr_row(
                ui,
                "冷卻恢復速度",
                &format!("{:+.1}%", sh.skill_cooldown_pct),
                if sh.skill_cooldown_pct.abs() > 0.05 { ARCANE_CYAN } else { TEXT_MUTED },
                "縮短位移／冷卻技能恢復時間（不直接取代主技能攻/施速）",
            );
            render_attr_row(
                ui,
                "技能持續時間",
                &format!("{:+.1}%", sh.skill_duration_pct),
                if sh.skill_duration_pct.abs() > 0.05 { ARCANE_CYAN } else { TEXT_MUTED },
                "影響持續類地面/增益/召喚技能持續時間（部分星座用於估算覆蓋率）",
            );
        });

        // 10. 敵人 Debuff（含冰結 / 冰封）
        render_section(ui, "敵人 Debuff", &|ui| {
            if sh.frostbite_active || sh.frostbite_rating > 10.0 {
                let fb_val = if sh.frostbite_active {
                    format!(
                        "{:.0} / {:.0}（冰冷額外承傷 {:+.1}%）",
                        sh.frostbite_rating, sh.frostbite_hard_cap, sh.frostbite_cold_taken_pct
                    )
                } else {
                    format!("{:.0} / {:.0}（未觸發）", sh.frostbite_rating, sh.frostbite_hard_cap)
                };
                render_attr_row(
                    ui,
                    "冰結值",
                    &fb_val,
                    if sh.frostbite_active { ARCANE_CYAN } else { TEXT_MUTED },
                    "",
                );
                if sh.frostbite_effect_pct.abs() > 0.05 {
                    render_attr_row(
                        ui,
                        "冰結效果",
                        &format!("{:+.1}%", sh.frostbite_effect_pct),
                        ARCANE_CYAN,
                        "",
                    );
                }
                render_attr_row(
                    ui,
                    "冰封狀態",
                    if sh.freeze_active {
                        "已觸發（冰結值 ≥ 100）"
                    } else {
                        "未觸發（需達 100 冰結值）"
                    },
                    if sh.freeze_active { ARCANE_CYAN } else { TEXT_MUTED },
                    "",
                );
            }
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
                    ui.add_space(10.0);
                    ui.weak("單次命中:");
                    ui.add(
                        egui::DragValue::new(&mut self.sandbox_bd.main_skill.hit_count_per_cast)
                            .speed(0.1)
                            .range(1..=20)
                            .suffix(" 次"),
                    )
                    .on_hover_text("多投射物重疊命中（散彈效應）/ 單次施放或攻擊命中的次數，直接乘算至總 DPS");
                });
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.weak("終局基準:");
                    let badge_h = (22.0 * self.font_scale.max(1.0)).clamp(22.0, 28.0);
                    pill_badge(
                        ui,
                        "Lv.85 · 抗性 60% · 護甲 80%（非物理 48%）",
                        scaled_size(ui, 10.8),
                        EMBER_GOLD,
                        egui::Color32::from_rgb(30, 26, 18),
                        egui::Stroke::new(1.0_f32, BRONZE_BORDER),
                        egui::Rounding::same(5.0),
                        7.5,
                        badge_h,
                        Some((ui.available_width() - 4.0).max(120.0)),
                    )
                    .on_hover_text("主面板與 AI 診斷統一鎖定 Lv.85 幽邃／首領征伐·邪龍基準；若要測試 Lv.40–75 木樁請至上方「模擬打樁」內獨立切換，絕不影響此基準");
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
                ui.vertical(|ui| {
                    ui.weak("估算面板 DPS");
                    ui.colored_label(
                        EMBER_GOLD,
                        egui::RichText::new(format_dps_human(res.estimated_dps))
                            .size(scaled_size(ui, 24.0))
                            .strong(),
                    );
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
        let render_source_row = |ui: &mut egui::Ui,
                                 item: &BucketSourceItem,
                                 item_val_col: egui::Color32,
                                 weight_pct: Option<f64>| {
            let zero_weight = weight_pct.is_some_and(|w| w < 0.05);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.colored_label(
                    if zero_weight { TEXT_MUTED } else { ARCANE_CYAN },
                    egui::RichText::new(format!("[{}]", item.source))
                        .size(scaled_size(ui, 11.0)),
                );
                ui.colored_label(
                    if zero_weight { TEXT_MUTED } else { item_val_col },
                    egui::RichText::new(&item.value_text)
                        .size(scaled_size(ui, 11.0))
                        .strong(),
                );
                if let Some(w) = weight_pct {
                    if w < 0.05 {
                        ui.colored_label(
                            TEXT_MUTED,
                            egui::RichText::new("(權重 0% · 無對應元素切片)")
                                .size(scaled_size(ui, 10.2)),
                        );
                    } else if w < 99.95 {
                        ui.colored_label(
                            ARCANE_CYAN,
                            egui::RichText::new(format!("(切片權重 {:.0}%)", w))
                                .size(scaled_size(ui, 10.2)),
                        );
                    }
                }
                if !item.detail.trim().is_empty() {
                    ui.colored_label(
                        TEXT_MUTED,
                        egui::RichText::new(&item.detail)
                            .size(scaled_size(ui, 11.0)),
                    );
                }
            });
        };

        let render_bucket_node = |ui: &mut egui::Ui,
                                  id: &str,
                                  title: &str,
                                  val_str: String,
                                  val_col: egui::Color32,
                                  _delta_pct: f64,
                                  base_lines: &[(&str, String)],
                                  sources: &[BucketSourceItem],
                                  weights: Option<&[f64]>| {
            egui::Frame::none()
                .fill(BG_INNER_CARD)
                .stroke(egui::Stroke::new(1.0_f32, STEEL_DARK))
                .rounding(egui::Rounding::same(5.0))
                .inner_margin(egui::Margin::symmetric(8.0, 4.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let header = egui::RichText::new(format!(
                        "{}   {}",
                        title, val_str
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
                                let item_val_col = if val_col == ARCANE_CYAN || val_col == ARCANE_BLUE {
                                    EMBER_GOLD
                                } else {
                                    val_col
                                };
                                for (idx, item) in sources.iter().enumerate() {
                                    let w = weights.and_then(|ws| ws.get(idx).copied());
                                    render_source_row(ui, item, item_val_col, w);
                                }
                            }
                        });
                });
            ui.add_space(4.0);
        };

        let raw_base_min = self.sandbox_bd.main_skill.base_flat_min;
        let raw_base_max = self.sandbox_bd.main_skill.base_flat_max;
        let eff_lv = res.sheet.main_skill_effective_level;
        let base_lv = res.sheet.main_skill_base_level;
        let lv_bonus = res.sheet.skill_level_bonus;
        let flat_lv_note = if eff_lv > 20 {
            format!(
                "{:.1}（Lv.20 基礎封頂 {:.0}–{:.0}；超 20 級已轉計入 More）",
                b.skill_flat_avg, raw_base_min, raw_base_max
            )
        } else {
            format!(
                "{:.1}（Lv.{}，{:.0}–{:.0}）",
                b.skill_flat_avg, eff_lv, raw_base_min, raw_base_max
            )
        };
        render_bucket_node(
            ui,
            "calc_node_flat",
            "1. 點傷 (Flat)",
            format!("{:.1}", b.base_flat_avg),
            EMBER_ORANGE,
            diff.flat_delta_pct,
            &[
                ("技能基礎均傷", flat_lv_note),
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
            None,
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
            Some(&res.sources.inc_weights),
        );

        egui::Frame::none()
            .fill(BG_INNER_CARD)
            .stroke(egui::Stroke::new(1.0_f32, STEEL_DARK))
            .rounding(egui::Rounding::same(5.0))
            .inner_margin(egui::Margin::symmetric(8.0, 4.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let header = egui::RichText::new(format!(
                    "3. 額外傷害 (More)   ×{:.3}",
                    b.more_factor
                ))
                .color(ARCANE_CYAN)
                .strong();
                egui::CollapsingHeader::new(header)
                    .id_salt("calc_node_more")
                    .default_open(false)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.colored_label(TEXT_MUTED, "├ 疊乘總倍率");
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.colored_label(TEXT_LIGHT, format!("×{:.3}", b.more_factor));
                            });
                        });

                        // 將超 20 級技能等級倍率與所有技能等級來源集中在同一區塊展示
                        if eff_lv > 20 {
                            let t1 = eff_lv.min(30).saturating_sub(20);
                            let t2 = eff_lv.saturating_sub(30);
                            let lv_m = 1.10_f64.powi(t1 as i32) * 1.08_f64.powi(t2 as i32);
                            let lv_hdr = egui::RichText::new(format!(
                                "技能等級 Lv.{}（基礎 {} {:+}）  ×{:.3} (+{:.1}%)",
                                eff_lv,
                                base_lv,
                                lv_bonus,
                                lv_m,
                                (lv_m - 1.0) * 100.0
                            ))
                            .color(EMBER_GOLD)
                            .strong();
                            egui::CollapsingHeader::new(lv_hdr)
                                .id_salt("calc_node_more_skill_lv")
                                .default_open(true)
                                .show(ui, |ui| {
                                    let formula_txt = if t2 > 0 {
                                        format!("21–30 級 {} 級×10% × 31 級+ {} 級×8%（疊乘）", t1, t2)
                                    } else {
                                        format!("21–30 級 {} 級×10%（疊乘）", t1)
                                    };
                                    ui.colored_label(
                                        TEXT_MUTED,
                                        egui::RichText::new(formula_txt).size(scaled_size(ui, 11.0)),
                                    );
                                    let lv_srcs = res.stat_sources.get("技能等級");
                                    if let Some(items) = lv_srcs.filter(|v| !v.is_empty()) {
                                        for item in items {
                                            ui.horizontal_wrapped(|ui| {
                                                ui.spacing_mut().item_spacing.x = 4.0;
                                                ui.colored_label(
                                                    ARCANE_CYAN,
                                                    egui::RichText::new(format!("[{}]", item.source))
                                                        .size(scaled_size(ui, 11.0)),
                                                );
                                                ui.colored_label(
                                                    EMBER_GOLD,
                                                    egui::RichText::new(&item.value_text)
                                                        .size(scaled_size(ui, 11.0))
                                                        .strong(),
                                                );
                                                if !item.detail.trim().is_empty() {
                                                    ui.colored_label(
                                                        TEXT_MUTED,
                                                        egui::RichText::new(&item.detail)
                                                            .size(scaled_size(ui, 11.0)),
                                                    );
                                                }
                                            });
                                        }
                                    } else {
                                        ui.weak("└ （僅基礎等級超過 20，無額外裝備/石板/天賦來源）");
                                    }
                                });
                        }

                        // 其餘額外傷害來源（排除已集中於上方區塊的「技能等級 (...)」條目，並標註切片權重）
                        let other_more: Vec<(usize, &BucketSourceItem)> = res
                            .sources
                            .more
                            .iter()
                            .enumerate()
                            .filter(|(_, item)| !item.source.starts_with("技能等級 ("))
                            .collect();
                        if other_more.is_empty() && eff_lv <= 20 {
                            ui.weak("└ （目前無額外裝備/輔助/詞綴來源）");
                        } else {
                            for (orig_idx, item) in other_more {
                                let w = res.sources.more_weights.get(orig_idx).copied();
                                render_source_row(ui, item, EMBER_GOLD, w);
                            }
                        }
                    });
            });
        ui.add_space(4.0);

        render_bucket_node(
            ui,
            "calc_node_taken",
            "4. 敵人承受 (Taken)",
            format!("×{:.3} (+{:.0}%)", b.taken_factor, b.total_taken_pct),
            RARITY_PRECIOUS,
            diff.taken_delta_pct,
            &[("基礎承傷", format!("+{:.0}%", self.sandbox_bd.baseline.taken_damage_pct))],
            &res.sources.taken,
            None,
        );

        egui::Frame::none()
            .fill(BG_INNER_CARD)
            .stroke(egui::Stroke::new(1.0_f32, STEEL_DARK))
            .rounding(egui::Rounding::same(5.0))
            .inner_margin(egui::Margin::symmetric(8.0, 4.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let delta_txt = if diff.crit_delta_pct.abs() > 0.05 {
                    format!(" ({:+.1}%)", diff.crit_delta_pct)
                } else {
                    String::new()
                };
                let header = egui::RichText::new(format!(
                    "5. 暴擊期望 (Crit)   ×{:.3}   {}",
                    b.crit_factor, delta_txt
                ))
                .color(EMBER_GOLD)
                .strong();
                egui::CollapsingHeader::new(header)
                    .id_salt("calc_node_crit")
                    .default_open(false)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.colored_label(TEXT_MUTED, "├ 有效暴擊率");
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let uncapped_crit_pct = (res.sheet.effective_crit_rating / 100.0).max(0.0);
                                let crit_label = if uncapped_crit_pct > 100.005 {
                                    format!(
                                        "{:.2}% (總 {:.2}%)",
                                        b.effective_crit_chance_pct, uncapped_crit_pct
                                    )
                                } else {
                                    format!("{:.2}%", b.effective_crit_chance_pct)
                                };
                                ui.colored_label(EMBER_GOLD, crit_label);
                            });
                        });
                        ui.horizontal(|ui| {
                            ui.colored_label(TEXT_MUTED, "├ 有效暴擊傷害");
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.colored_label(EMBER_GOLD, format!("{:.0}%", b.effective_crit_damage_pct));
                            });
                        });

                        // 可展開：暴擊值加總（基礎 + 各來源固定暴擊值）
                        let flat_hdr = egui::RichText::new(format!(
                            "暴擊值加總   {:.0}",
                            b.base_crit_rating_sum
                        ))
                        .color(TEXT_LIGHT);
                        egui::CollapsingHeader::new(flat_hdr)
                            .id_salt("calc_node_crit_rating_flat")
                            .default_open(false)
                            .show(ui, |ui| {
                                if res.sources.crit_rating_flat.is_empty() {
                                    ui.weak("└ （目前無額外暴擊值來源）");
                                } else {
                                    for item in &res.sources.crit_rating_flat {
                                        ui.horizontal_wrapped(|ui| {
                                            ui.spacing_mut().item_spacing.x = 4.0;
                                            ui.colored_label(
                                                ARCANE_CYAN,
                                                egui::RichText::new(format!("[{}]", item.source))
                                                    .size(scaled_size(ui, 11.0)),
                                            );
                                            ui.colored_label(
                                                EMBER_GOLD,
                                                egui::RichText::new(&item.value_text)
                                                    .size(scaled_size(ui, 11.0))
                                                    .strong(),
                                            );
                                            if !item.detail.trim().is_empty() {
                                                ui.colored_label(
                                                    TEXT_MUTED,
                                                    egui::RichText::new(&item.detail)
                                                        .size(scaled_size(ui, 11.0)),
                                                );
                                            }
                                        });
                                    }
                                }
                            });

                        // 可展開：暴擊值%加總（+% 暴擊值加算與額外 % 疊乘）
                        let pct_hdr = if (b.crit_rating_more_factor - 1.0).abs() > 0.001 {
                            egui::RichText::new(format!(
                                "暴擊值%加總   {:+.1}%  (額外 ×{:.2})",
                                b.crit_rating_inc_pct, b.crit_rating_more_factor
                            ))
                            .color(TEXT_LIGHT)
                        } else {
                            egui::RichText::new(format!(
                                "暴擊值%加總   {:+.1}%",
                                b.crit_rating_inc_pct
                            ))
                            .color(TEXT_LIGHT)
                        };
                        egui::CollapsingHeader::new(pct_hdr)
                            .id_salt("calc_node_crit_rating_pct")
                            .default_open(false)
                            .show(ui, |ui| {
                                if res.sources.crit_rating_pct.is_empty() {
                                    ui.weak("└ （目前無額外暴擊值%來源）");
                                } else {
                                    for item in &res.sources.crit_rating_pct {
                                        ui.horizontal_wrapped(|ui| {
                                            ui.spacing_mut().item_spacing.x = 4.0;
                                            ui.colored_label(
                                                ARCANE_CYAN,
                                                egui::RichText::new(format!("[{}]", item.source))
                                                    .size(scaled_size(ui, 11.0)),
                                            );
                                            ui.colored_label(
                                                EMBER_GOLD,
                                                egui::RichText::new(&item.value_text)
                                                    .size(scaled_size(ui, 11.0))
                                                    .strong(),
                                            );
                                            if !item.detail.trim().is_empty() {
                                                ui.colored_label(
                                                    TEXT_MUTED,
                                                    egui::RichText::new(&item.detail)
                                                        .size(scaled_size(ui, 11.0)),
                                                );
                                            }
                                        });
                                    }
                                }
                            });
                    });
            });
        ui.add_space(4.0);

        render_bucket_node(
            ui,
            "calc_node_dbl",
            "6. 雙倍傷害 (Double)",
            format!("×{:.3} ({})", b.double_damage_factor, format_capped_pct(b.double_damage_chance_pct, b.double_damage_chance_uncapped_pct, 100.0, 0)),
            EMBER_GOLD,
            diff.double_dmg_delta_pct,
            &[("雙倍傷害機率", format_capped_pct(b.double_damage_chance_pct, b.double_damage_chance_uncapped_pct, 100.0, 1))],
            &res.sources.double_dmg,
            None,
        );

        let non_phys_arm_mit =
            self.sandbox_bd.baseline.enemy_armor_mit_pct * self.sandbox_bd.baseline.enemy_non_phys_armor_eff;
        render_bucket_node(
            ui,
            "calc_node_res",
            "7. 抗性、護甲與穿透 (Res/Armor)",
            format!("×{:.3}", b.resistance_factor),
            ARCANE_BLUE,
            diff.res_delta_pct,
            &[
                ("敵人基礎抗性", format!("{:.0}%", self.sandbox_bd.baseline.enemy_resistance_pct)),
                ("總抗性穿透", format!("-{:.1}%", b.total_penetration_pct)),
                ("敵人有效抗性", format!("{:.1}%", b.effective_enemy_res_pct)),
                ("敵人物理護甲減傷", format!("{:.0}%（遊戲上限 90%）", self.sandbox_bd.baseline.enemy_armor_mit_pct)),
                (
                    "非物理護甲減傷 (有效率 60%)",
                    format!("{:.1}% ({:.0}% × 0.6)", non_phys_arm_mit, self.sandbox_bd.baseline.enemy_armor_mit_pct),
                ),
            ],
            &res.sources.penetration,
            Some(&res.sources.pen_weights),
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
            None,
        );

        if let Some(ref dot) = res.sheet.dot_subengine {
            egui::Frame::none()
                .fill(BG_INNER_CARD)
                .stroke(egui::Stroke::new(1.0_f32, STEEL_DARK))
                .rounding(egui::Rounding::same(5.0))
                .inner_margin(egui::Margin::symmetric(8.0, 4.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let header = egui::RichText::new(format!(
                        "子引擎 A. 持續 / 異常 DPS   {}",
                        format_dps_human(dot.estimated_dps)
                    ))
                    .color(EMBER_ORANGE)
                    .strong();
                    egui::CollapsingHeader::new(header)
                        .id_salt("calc_node_dot_subengine")
                        .default_open(false)
                        .show(ui, |ui| {
                            let more_m = dot.more_list.iter().fold(1.0, |a, m| a * (1.0 + m / 100.0).max(0.0));
                            ui.colored_label(TEXT_MUTED, format!("├ 非 DoT 基準均傷（已防雙算）：{:.1}", dot.base_hit_sum));
                            ui.colored_label(TEXT_MUTED, format!("├ 持續傷害加成 (Inc)：{:+.1}%", dot.inc_pct));
                            ui.colored_label(TEXT_MUTED, format!("├ 持續傷害額外 (More)：×{:.3} ({:?})", more_m, dot.more_list));
                            ui.colored_label(TEXT_MUTED, format!("├ 加劇滿層 / 持續承傷：+{:.1}% / +{:.1}%", dot.affliction_max_pct, dot.dot_curse_taken_pct));
                            ui.colored_label(TEXT_MUTED, format!("└ 收割：{:.2} 秒 · 收割回復 {:+.1}%", dot.reap_sec, dot.reap_recovery_pct));
                        });
                });
            ui.add_space(4.0);
        }

        if let Some(ref mn) = res.sheet.minion_subengine {
            egui::Frame::none()
                .fill(BG_INNER_CARD)
                .stroke(egui::Stroke::new(1.0_f32, STEEL_DARK))
                .rounding(egui::Rounding::same(5.0))
                .inner_margin(egui::Margin::symmetric(8.0, 4.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let kind_lbl = if mn.is_sentry { "哨衛" } else { "召喚物" };
                    let header = egui::RichText::new(format!(
                        "子引擎 B. {} DPS   {}",
                        kind_lbl,
                        format_dps_human(mn.estimated_dps)
                    ))
                    .color(ARCANE_CYAN)
                    .strong();
                    egui::CollapsingHeader::new(header)
                        .id_salt("calc_node_minion_subengine")
                        .default_open(false)
                        .show(ui, |ui| {
                            let more_m = mn.more_list.iter().fold(1.0, |a, m| a * (1.0 + m / 100.0).max(0.0));
                            ui.colored_label(TEXT_MUTED, format!("├ 基準均傷（已防雙算）：{:.1}", mn.base_avg_hit));
                            ui.colored_label(TEXT_MUTED, format!("├ {} 傷害 Inc / More：{:+.1}% / ×{:.3}", kind_lbl, mn.inc_pct, more_m));
                            ui.colored_label(TEXT_MUTED, format!("├ 釋放頻率：{:.2} /s（Inc {:+.1}%{}）", mn.effective_freq, mn.speed_inc_pct, if mn.has_same_freq_resonance { " · 含同頻共振" } else { "" }));
                            ui.colored_label(TEXT_MUTED, format!("└ 預設基礎數量：{} + 加成 {} = {} 隻", mn.base_count, mn.count_bonus, mn.total_count));
                        });
                });
            ui.add_space(4.0);
        }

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

    }

    fn ui_right_conditions_view(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.colored_label(TEXT_MUTED, "即時切換戰鬥條件狀態（點擊計算 / F5 套用）");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("↩ 恢復全部預設").clicked() {
                    self.sandbox_bd.conditions = default_conditions();
                    self.sandbox_bd.resource_overrides = crate::models::ConditionResourceOverrides::default();
                    self.sandbox_bd.situational_toggles = crate::effects::SituationalToggles::default();
                    self.status_message = "已將所有條件與祝福／戰意滑桿恢復為預設狀態。".to_string();
                }
            });
        });
        ui.add_space(4.0);

        // 三大祝福與戰意狀態滑桿（無產出手段時停用鎖定為 0；固定戰意時鎖定於固定值）
        {
            let diff_arc = Arc::clone(&self.cached_diff);
            let bs = &diff_arc.sandbox_result.sheet.blessing_system;
            let fs = &diff_arc.sandbox_result.sheet.fervor_system;
            egui::Frame::none()
                .fill(BG_INNER_CARD)
                .stroke(egui::Stroke::new(1.0_f32, BRONZE_BORDER))
                .rounding(egui::Rounding::same(6.0))
                .inner_margin(egui::Margin::same(8.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        egui::RichText::new("三大祝福與戰意狀態")
                            .size(scaled_size(ui, 11.5))
                            .color(EMBER_GOLD)
                            .strong(),
                    );
                    ui.add_space(3.0);

                    let bless_rows = [
                        (
                            "聚能祝福",
                            &bs.focus,
                            &mut self.sandbox_bd.resource_overrides.focus_blessing_stacks,
                        ),
                        (
                            "靈動祝福",
                            &bs.agility,
                            &mut self.sandbox_bd.resource_overrides.agility_blessing_stacks,
                        ),
                        (
                            "堅韌祝福",
                            &bs.tenacity,
                            &mut self.sandbox_bd.resource_overrides.tenacity_blessing_stacks,
                        ),
                    ];
                    for (name, st, ov) in bless_rows {
                        let max_s = st.max_stacks.max(0);
                        let enabled = st.has_source && max_s > 0;
                        let mut cur = if enabled {
                            ov.unwrap_or(max_s).clamp(0, max_s)
                        } else {
                            0
                        };
                        let resp = ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(name)
                                    .size(scaled_size(ui, 11.0))
                                    .color(if enabled { TEXT_LIGHT } else { TEXT_MUTED }),
                            );
                            if enabled {
                                let slider = ui.add(
                                    egui::Slider::new(&mut cur, 0..=max_s).show_value(true),
                                );
                                if slider.changed() {
                                    *ov = if cur >= max_s { None } else { Some(cur) };
                                }
                                ui.label(
                                    egui::RichText::new(format!("/ {}", max_s))
                                        .size(scaled_size(ui, 10.5))
                                        .color(TEXT_MUTED),
                                );
                                if ov.is_some() && ui.small_button("滿").clicked() {
                                    *ov = None;
                                }
                            } else {
                                let mut locked = 0_i32;
                                let upper = max_s.max(4);
                                ui.add_enabled(
                                    false,
                                    egui::Slider::new(&mut locked, 0..=upper).show_value(false),
                                );
                                ui.label(
                                    egui::RichText::new(format!("0 / {}（無來源）", max_s))
                                        .size(scaled_size(ui, 10.0))
                                        .color(TEXT_MUTED),
                                );
                            }
                        });
                        if !enabled {
                            resp.response.on_hover_text(
                                "目前 BD 未偵測到該祝福產出手段，無法操作滑桿。",
                            );
                        } else if !st.source_notes.is_empty() {
                            resp.response
                                .on_hover_text(format!("來源：\n{}", st.source_notes.join("\n")));
                        }
                    }

                    // 戰意值列
                    let fervor_fixed = fs.fixed_rating;
                    let fervor_enabled = fs.has_source && fervor_fixed.is_none();
                    let resp = ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("戰意值")
                                .size(scaled_size(ui, 11.0))
                                .color(if fs.has_source { TEXT_LIGHT } else { TEXT_MUTED }),
                        );
                        if let Some(fixed) = fervor_fixed {
                            let mut locked = fixed;
                            ui.add_enabled(
                                false,
                                egui::Slider::new(&mut locked, 0.0..=fixed.max(100.0))
                                    .max_decimals(0)
                                    .show_value(false),
                            );
                            ui.label(
                                egui::RichText::new(format!("固定 {:.0} 點", fixed))
                                    .size(scaled_size(ui, 10.5))
                                    .color(RARITY_PRECIOUS),
                            );
                        } else if fervor_enabled {
                            let mut cur = self
                                .sandbox_bd
                                .resource_overrides
                                .fervor_rating
                                .unwrap_or(100.0)
                                .clamp(0.0, 100.0);
                            let slider = ui.add(
                                egui::Slider::new(&mut cur, 0.0..=100.0)
                                    .max_decimals(0)
                                    .show_value(true),
                            );
                            if slider.changed() {
                                self.sandbox_bd.resource_overrides.fervor_rating =
                                    if cur >= 99.9 { None } else { Some(cur.round()) };
                            }
                            ui.label(
                                egui::RichText::new("/ 100")
                                    .size(scaled_size(ui, 10.5))
                                    .color(TEXT_MUTED),
                            );
                            if self.sandbox_bd.resource_overrides.fervor_rating.is_some()
                                && ui.small_button("滿").clicked()
                            {
                                self.sandbox_bd.resource_overrides.fervor_rating = None;
                            }
                        } else {
                            let mut locked = 0.0_f64;
                            ui.add_enabled(
                                false,
                                egui::Slider::new(&mut locked, 0.0..=100.0).show_value(false),
                            );
                            ui.label(
                                egui::RichText::new("0 / 100（無來源）")
                                    .size(scaled_size(ui, 10.0))
                                    .color(TEXT_MUTED),
                            );
                        }
                    });
                    if !fs.has_source {
                        resp.response
                            .on_hover_text("目前 BD 未偵測到戰意產出手段，無法操作滑桿。");
                    } else if fervor_fixed.is_some() {
                        resp.response.on_hover_text("已由固定戰意詞綴鎖定數值（不可手動調整）。");
                    } else if !fs.source_notes.is_empty() {
                        resp.response
                            .on_hover_text(format!("來源：\n{}", fs.source_notes.join("\n")));
                    }
                });
            ui.add_space(6.0);
        }

        // 情境狀態開關（統一控管 ConditionEvalState 情境條件）
        {
            let st = &mut self.sandbox_bd.situational_toggles;
            egui::Frame::none()
                .fill(BG_INNER_CARD)
                .stroke(egui::Stroke::new(1.0_f32, STEEL_DARK))
                .rounding(egui::Rounding::same(6.0))
                .inner_margin(egui::Margin::same(8.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        egui::RichText::new("情境條件開關")
                            .size(scaled_size(ui, 11.5))
                            .color(EMBER_GOLD)
                            .strong(),
                    );
                    ui.add_space(2.0);
                    ui.checkbox(&mut st.in_divine_realm, "處於神域內（邁過神域之檻）");
                    ui.checkbox(&mut st.magus_elem_origins_active, "同時受寒冰／火焰／雷霆之源影響");
                    ui.checkbox(&mut st.magus_dot_origins_active, "同時受磐石／腐化之源影響");
                    ui.checkbox(&mut st.temporary_recovery_buff_active, "恢復技能釋放後 4 秒內（精密 調合／淨化）");
                    ui.checkbox(&mut st.recent_consumed_agility_blessing, "最近消耗過靈動祝福（刀鋒行者 +100% 攻擊激進效果）");
                    ui.checkbox(&mut st.on_kill_attack_aggression, "擊敗時 25% 機率獲得攻擊激進");
                    ui.checkbox(&mut st.cat_stimulant_at_cap, "貓用興奮劑層數達上限（酷貓宅急便攻擊激進）");
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("引導層數下限溢出")
                                .size(scaled_size(ui, 11.0))
                                .color(TEXT_LIGHT),
                        );
                        ui.add(egui::Slider::new(&mut st.channelling_min_overflow, 0..=6));
                    });
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("炙手可熱層數")
                                .size(scaled_size(ui, 11.0))
                                .color(TEXT_LIGHT),
                        );
                        ui.add(egui::Slider::new(&mut st.scorching_hot_stacks, 0..=10));
                    });
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("三思而行移動層數")
                                .size(scaled_size(ui, 11.0))
                                .color(TEXT_LIGHT),
                        );
                        ui.add(egui::Slider::new(&mut st.think_thrice_stacks, 0..=3));
                    });
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("啟動糾纏數量")
                                .size(scaled_size(ui, 11.0))
                                .color(TEXT_LIGHT),
                        );
                        ui.add(egui::Slider::new(&mut st.active_entanglement_count, 0..=6));
                    });
                });
            ui.add_space(6.0);
        }

        // 自動偵測全來源條件式詞條並以穩定 ConditionKey (`cond_*`) 同步（消滅 auto_cond_{len} 撞號與改字即消失）
        self.sandbox_bd
            .conditions
            .retain(|c| c.id != "focus_blessing" && c.id != "agility_blessing");
        let detected = crate::effects::discover_all_conditions(&self.sandbox_bd);
        let detected_keys: std::collections::HashSet<String> =
            detected.iter().map(|d| d.key.clone()).collect();
        let detected_texts: std::collections::HashSet<String> =
            detected.iter().map(|d| d.raw_text.clone()).collect();
        self.sandbox_bd.conditions.retain(|c| {
            if c.id.starts_with("cond_") {
                detected_keys.contains(&c.id)
            } else if c.id.starts_with("auto_cond_") {
                detected_texts.contains(c.raw_text.trim())
            } else {
                true
            }
        });
        for det in detected {
            let exists = self
                .sandbox_bd
                .conditions
                .iter()
                .any(|c| c.id == det.key || c.raw_text.trim() == det.raw_text.trim());
            if !exists {
                self.sandbox_bd.conditions.push(crate::models::ConditionBuff {
                    id: det.key,
                    name: det.label,
                    description: format!("自動偵測來源：{}", det.source_label),
                    enabled: false,
                    raw_text: det.raw_text,
                });
            }
        }

        for cond in &mut self.sandbox_bd.conditions {
            let is_auto = cond.id.starts_with("cond_") || cond.id.starts_with("auto_cond_");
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
                            ui.colored_label(pill_col, egui::RichText::new(pill_txt).size(scaled_size(ui, 10.5)));
                        });
                    });
                    ui.horizontal(|ui| {
                        ui.weak("詞條:");
                        if is_auto {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(&cond.raw_text)
                                        .size(scaled_size(ui, 10.5))
                                        .color(TEXT_MUTED),
                                )
                                .wrap(),
                            );
                        } else {
                            ui.text_edit_singleline(&mut cond.raw_text);
                        }
                    });
                });
            ui.add_space(4.0);
        }
    }

    /// 右側「分析」頁籤：
    /// 1. 免 API Key「一鍵複製完整 BD 屬性與計算＋AI 提問提示詞」（隨時可用）
    /// 2. 軟體內直連 AI 深度診斷（未連接時僅鎖定此卡片，不阻擋上方複製提示詞）
    fn ui_right_analysis_full(&mut self, ui: &mut egui::Ui, diff: &BuildDiff) {
        let ai_connected = self.llm_config.is_connected();

        // ── 1. 免 Key 一鍵複製提示詞給外部 AI（Gemini / ChatGPT 等網頁版直接貼上） ──
        egui::Frame::none()
            .fill(BG_INNER_CARD)
            .stroke(egui::Stroke::new(1.4_f32, EMBER_GOLD))
            .rounding(egui::Rounding::same(6.0))
            .inner_margin(egui::Margin::same(8.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    crate::ui_icons::draw_duo(ui, crate::ui_icons::IconKind::Clipboard, 15.0);
                    ui.colored_label(
                        EMBER_GOLD,
                        egui::RichText::new("一鍵複製 BD 數據與診斷提示詞（貼給 AI 問）").strong(),
                    );
                    ui.colored_label(
                        GREEN_UP,
                        egui::RichText::new("免 API Key").small().strong(),
                    );
                });
                ui.add_space(3.0);
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(
                            "全量零截斷打包計算基準、10 桶乘區來源、未驗證詞條、續航與完整配裝，內嵌 SS14 防幻覺護欄，直接貼給網頁版 AI 即可診斷。",
                        )
                        .small()
                        .color(TEXT_MUTED),
                    )
                    .wrap(),
                );
                ui.add_space(6.0);

                // 提問主題選擇膠囊（雙色向量圖示，零缺字 fallback）
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
                    for &focus in AnalysisPromptFocus::all() {
                        let selected = self.analysis_prompt_focus == focus;
                        let icon = match focus {
                            AnalysisPromptFocus::Comprehensive => crate::ui_icons::IconKind::Target,
                            AnalysisPromptFocus::DamageMarginal => crate::ui_icons::IconKind::Chart,
                            AnalysisPromptFocus::CompareDiff => crate::ui_icons::IconKind::Refresh,
                            AnalysisPromptFocus::OverflowAudit => crate::ui_icons::IconKind::Warn,
                            AnalysisPromptFocus::SurvivalEhp => crate::ui_icons::IconKind::Shield,
                        };
                        let pill = crate::ui_icons::button(
                            ui,
                            icon,
                            focus.short_label(),
                            12.5,
                            scaled_size(ui, 11.5),
                            if selected { EMBER_GOLD } else { TEXT_LIGHT },
                            if selected {
                                egui::Color32::from_rgb(56, 42, 22)
                            } else {
                                egui::Color32::from_rgb(24, 30, 42)
                            },
                            egui::Stroke::new(
                                if selected { 1.3_f32 } else { 0.9_f32 },
                                if selected { EMBER_GOLD } else { STEEL_BORDER },
                            ),
                            egui::Rounding::same(4.0),
                            egui::vec2(6.5, 4.0),
                            true,
                        );
                        if pill.clicked() {
                            self.analysis_prompt_focus = focus;
                        }
                    }
                });
                ui.add_space(4.0);
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(format!(
                            "提問重點：{}",
                            self.analysis_prompt_focus.description()
                        ))
                        .small()
                        .color(ARCANE_CYAN),
                    )
                    .wrap(),
                );
                ui.add_space(6.0);

                // 主按鈕：一鍵複製完整提示詞＋數據
                let copy_main_btn = crate::ui_icons::button_min_width(
                    ui,
                    crate::ui_icons::IconKind::Clipboard,
                    "一鍵複製完整 BD 數據 ＋ AI 分析提示詞",
                    14.5,
                    scaled_size(ui, 12.5),
                    TEXT_LIGHT,
                    egui::Color32::from_rgb(82, 52, 18),
                    egui::Stroke::new(1.4_f32, EMBER_GOLD),
                    egui::Rounding::same(5.0),
                    egui::vec2(10.0, 6.5),
                    ui.available_width(),
                    true,
                );
                if copy_main_btn.clicked() {
                    let summary = self.get_or_build_analysis_summary(diff);
                    let prompt =
                        build_analysis_prompt_with_focus(&summary, self.analysis_prompt_focus);
                    let char_cnt = prompt.chars().count();
                    let tok_cnt = estimate_tokens(&prompt);
                    match copy_text_to_clipboard(&prompt) {
                        Ok(()) => {
                            let msg = format!(
                                "已複製「{}」提示詞與全量數據（{} 字／預估 ~{} tokens），可直接 Ctrl+V 貼給 AI！",
                                self.analysis_prompt_focus.short_label(),
                                char_cnt,
                                tok_cnt
                            );
                            self.analysis_last_copied_feedback = msg.clone();
                            self.status_message = msg;
                        }
                        Err(err) => {
                            let msg = format!("複製失敗：{}", err);
                            self.analysis_last_copied_feedback = msg.clone();
                            self.status_message = msg;
                        }
                    }
                }

                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    let raw_btn = crate::ui_icons::button(
                        ui,
                        crate::ui_icons::IconKind::Doc,
                        "僅複製純 BD 數據",
                        12.5,
                        scaled_size(ui, 11.5),
                        TEXT_LIGHT,
                        egui::Color32::from_rgb(26, 34, 48),
                        egui::Stroke::new(1.0_f32, STEEL_BORDER),
                        egui::Rounding::same(4.0),
                        egui::vec2(8.0, 4.0),
                        true,
                    );
                    if raw_btn.clicked() {
                        let summary = self.get_or_build_analysis_summary(diff);
                        let char_cnt = summary.chars().count();
                        let tok_cnt = estimate_tokens(&summary);
                        match copy_text_to_clipboard(&summary) {
                            Ok(()) => {
                                let msg = format!(
                                    "已複製純 BD 全量數據（{} 字／預估 ~{} tokens）。",
                                    char_cnt, tok_cnt
                                );
                                self.analysis_last_copied_feedback = msg.clone();
                                self.status_message = msg;
                            }
                            Err(err) => {
                                let msg = format!("複製失敗：{}", err);
                                self.analysis_last_copied_feedback = msg.clone();
                                self.status_message = msg;
                            }
                        }
                    }

                    let preview_label = if self.analysis_copy_preview_open {
                        "收起預覽"
                    } else {
                        "預覽複製內容"
                    };
                    let prev_btn = crate::ui_icons::button(
                        ui,
                        crate::ui_icons::IconKind::Eye,
                        preview_label,
                        12.5,
                        scaled_size(ui, 11.5),
                        TEXT_LIGHT,
                        egui::Color32::from_rgb(26, 34, 48),
                        egui::Stroke::new(1.0_f32, STEEL_BORDER),
                        egui::Rounding::same(4.0),
                        egui::vec2(8.0, 4.0),
                        true,
                    );
                    if prev_btn.clicked() {
                        self.analysis_copy_preview_open = !self.analysis_copy_preview_open;
                    }
                });

                if !self.analysis_last_copied_feedback.is_empty() {
                    ui.add_space(4.0);
                    let ok = self.analysis_last_copied_feedback.starts_with("已複製");
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        crate::ui_icons::draw(
                            ui,
                            if ok {
                                crate::ui_icons::IconKind::Check
                            } else {
                                crate::ui_icons::IconKind::Cross
                            },
                            12.5,
                            if ok { GREEN_UP } else { EMBER_ORANGE },
                        );
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(&self.analysis_last_copied_feedback)
                                    .small()
                                    .color(if ok { GREEN_UP } else { EMBER_ORANGE }),
                            )
                            .wrap(),
                        );
                    });
                }

                if self.analysis_copy_preview_open {
                    ui.add_space(6.0);
                    let summary = self.get_or_build_analysis_summary(diff);
                    let preview_text =
                        build_analysis_prompt_with_focus(&summary, self.analysis_prompt_focus);
                    let preview_chars = preview_text.chars().count();
                    let preview_tokens = estimate_tokens(&preview_text);
                    egui::Frame::none()
                        .fill(BG_CANVAS)
                        .stroke(egui::Stroke::new(1.0_f32, STEEL_DARK))
                        .rounding(egui::Rounding::same(4.0))
                        .inner_margin(egui::Margin::same(6.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.colored_label(
                                ARCANE_CYAN,
                                egui::RichText::new(format!(
                                    "約 {} 字 · 預估 ~{} tokens（零截斷全量）",
                                    preview_chars, preview_tokens
                                ))
                                .small(),
                            );
                            ui.add_space(3.0);
                            egui::ScrollArea::vertical()
                                .id_salt("analysis_prompt_preview_scroll")
                                .max_height(210.0)
                                .show(ui, |ui| {
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(preview_text)
                                                .small()
                                                .color(TEXT_LIGHT),
                                        )
                                        .wrap(),
                                    );
                                });
                        });
                }
            });

        ui.add_space(8.0);

        // ── 2. 軟體內直連 AI 診斷卡片（僅此區塊需要 API Key / Ollama） ──
        egui::Frame::none()
            .fill(BG_INNER_CARD)
            .stroke(egui::Stroke::new(
                1.2_f32,
                if ai_connected {
                    ARCANE_CYAN
                } else {
                    BRONZE_BORDER.gamma_multiply(0.8)
                },
            ))
            .rounding(egui::Rounding::same(6.0))
            .inner_margin(egui::Margin::same(8.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    crate::ui_icons::draw_duo(ui, crate::ui_icons::IconKind::AiCore, 15.0);
                    ui.colored_label(
                        if ai_connected { ARCANE_CYAN } else { EMBER_GOLD },
                        egui::RichText::new("軟體內直連 AI 診斷").strong(),
                    );
                    if ai_connected {
                        ui.colored_label(
                            GREEN_UP,
                            egui::RichText::new(format!(
                                "({} · {})",
                                self.llm_config.provider.short_label(),
                                self.llm_config.model
                            ))
                            .small(),
                        );
                    } else {
                        crate::ui_icons::draw(
                            ui,
                            crate::ui_icons::IconKind::Lock,
                            12.0,
                            TEXT_MUTED,
                        );
                        ui.colored_label(
                            TEXT_MUTED,
                            egui::RichText::new("未連接 API").small(),
                        );
                    }
                });
                ui.add_space(4.0);

                if !ai_connected {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(
                                "尚未填入 API Key 或本機 Ollama，軟體內直連 AI 診斷暫時鎖定（不影響上方免 Key 一鍵複製提示詞）。",
                            )
                            .small()
                            .color(TEXT_MUTED),
                        )
                        .wrap(),
                    );
                    ui.add_space(6.0);
                    let go_btn = crate::ui_icons::button(
                        ui,
                        crate::ui_icons::IconKind::Gear,
                        "前往設定連接 AI（推薦免費 Gemini）",
                        13.0,
                        scaled_size(ui, 12.0),
                        TEXT_LIGHT,
                        egui::Color32::from_rgb(24, 58, 82),
                        egui::Stroke::new(1.2_f32, ARCANE_CYAN),
                        egui::Rounding::same(5.0),
                        egui::vec2(9.0, 5.0),
                        true,
                    );
                    if go_btn.clicked() {
                        if self.dummy_sim.dock_open {
                            self.close_dummy_dock();
                        }
                        self.nav_page = NavPage::Settings;
                    }
                } else {
                    ui.horizontal_wrapped(|ui| {
                        let (btn_icon, btn_label) = if self.ai_analysis_running {
                            (crate::ui_icons::IconKind::Hourglass, "AI 分析中，請稍候...")
                        } else {
                            (crate::ui_icons::IconKind::Sparkle, "開始 AI 分析當前構築")
                        };
                        let run_btn = crate::ui_icons::button(
                            ui,
                            btn_icon,
                            btn_label,
                            13.5,
                            scaled_size(ui, 12.5),
                            TEXT_LIGHT,
                            egui::Color32::from_rgb(20, 62, 86),
                            egui::Stroke::new(1.2_f32, ARCANE_CYAN),
                            egui::Rounding::same(5.0),
                            egui::vec2(9.0, 5.0),
                            !self.ai_analysis_running,
                        );
                        if run_btn.clicked() {
                            let summary_owned = self.get_or_build_analysis_summary(diff);
                            self.ai_analysis_running = true;
                            self.ai_analysis_result =
                                "正在向 AI 傳送當前構築數據並等待分析結果...".to_string();
                            let cfg = self.llm_config.clone();
                            let tx = self.ai_analysis_tx.clone();
                            let ctx_clone = ui.ctx().clone();
                            let focus = self.analysis_prompt_focus;
                            std::thread::spawn(move || {
                                let res = analyze_build_with_llm_focus(&cfg, &summary_owned, focus);
                                let _ = tx.send(res);
                                ctx_clone.request_repaint();
                            });
                        }

                        if crate::ui_icons::button(
                            ui,
                            crate::ui_icons::IconKind::Gear,
                            "切換模型",
                            12.0,
                            scaled_size(ui, 11.0),
                            TEXT_LIGHT,
                            egui::Color32::from_rgb(26, 34, 48),
                            egui::Stroke::new(1.0_f32, STEEL_BORDER),
                            egui::Rounding::same(4.0),
                            egui::vec2(7.0, 4.0),
                            true,
                        )
                        .clicked()
                        {
                            if self.dummy_sim.dock_open {
                                self.close_dummy_dock();
                            }
                            self.nav_page = NavPage::Settings;
                        }

                        if !self.ai_analysis_result.is_empty() && !self.ai_analysis_running {
                            if crate::ui_icons::button(
                                ui,
                                crate::ui_icons::IconKind::Clipboard,
                                "複製結果",
                                12.0,
                                scaled_size(ui, 11.0),
                                TEXT_LIGHT,
                                egui::Color32::from_rgb(26, 34, 48),
                                egui::Stroke::new(1.0_f32, STEEL_BORDER),
                                egui::Rounding::same(4.0),
                                egui::vec2(7.0, 4.0),
                                true,
                            )
                            .clicked()
                            {
                                match copy_text_to_clipboard(&self.ai_analysis_result) {
                                    Ok(()) => {
                                        self.status_message =
                                            "已複製 AI 分析結果到剪貼簿。".to_string();
                                    }
                                    Err(err) => {
                                        self.status_message = format!("複製失敗：{}", err);
                                    }
                                }
                            }
                        }
                    });

                    if !self.ai_analysis_result.is_empty() {
                        ui.add_space(6.0);
                        egui::Frame::none()
                            .fill(BG_CANVAS)
                            .stroke(egui::Stroke::new(1.0_f32, STEEL_DARK))
                            .rounding(egui::Rounding::same(4.0))
                            .inner_margin(egui::Margin::same(6.0))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(&self.ai_analysis_result)
                                            .color(TEXT_LIGHT),
                                    )
                                    .wrap(),
                                );
                            });
                    }
                }
            });
    }
    /// 放大 50% 的浮動彈窗系統 ＋ 點擊彈窗外部或按 Esc 立即關閉！
    fn render_active_modal(&mut self, ctx: &egui::Context) {
        if self.active_modal == ActiveModal::None {
            return;
        }

        // Esc key closes modal immediately（強制更新彈窗除外）
        let update_locked = self.update_modal_locked();
        if !update_locked && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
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
                egui::Window::new("★ 英雄與特性選擇（點擊英雄頭像立即切換 · 點擊外部關閉）")
                    .order(egui::Order::Foreground)
                    .collapsible(false)
                    .resizable(true)
                    .default_width(win_w)
                    .max_height(max_modal_h)
                    .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ctx, |ui| {
                        let fs = ui_font_scale(ui);
                        ui.horizontal(|ui| {
                            ui.label("🔍 搜尋英雄或特性:");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.hero_search)
                                    .hint_text("例如：雷恩、吉瑪、賽琪、冰火...")
                                    .desired_width((240.0 * fs).clamp(180.0, 300.0)),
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
                                            let hero_card_h = (132.0 + (fs - 1.0) * 28.0).clamp(128.0, 156.0);
                                            let (rect, r) = ui.allocate_exact_size(
                                                egui::vec2(106.0, hero_card_h),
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
                                                egui::pos2(rect.center().x, rect.bottom() - (22.0 * fs).clamp(20.0, 32.0)),
                                                egui::Align2::CENTER_CENTER,
                                                preset.hero_name,
                                                scaled_font(ui, 10.5),
                                                if selected { EMBER_GOLD } else { TEXT_LIGHT },
                                            );
                                            ui.painter().text(
                                                egui::pos2(rect.center().x, rect.bottom() - (9.0 * fs).clamp(8.0, 14.0)),
                                                egui::Align2::CENTER_CENTER,
                                                preset.trait_name,
                                                scaled_font(ui, 10.0),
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
                        let draft_opt = if is_lv1_extra {
                            self.sandbox_bd.hero.lv1_extra_memory.clone()
                        } else {
                            self.sandbox_bd.hero.memories.get(mem_idx).cloned()
                        };
                        if let Some(mut mem) = draft_opt {
                            let before_levels = self
                                .memory_editor_base_levels
                                .unwrap_or_else(|| crate::calculator::compute_hero_trait_levels(&self.sandbox_bd));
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

                            let (mut rarity_name, mut trait_bonus, _) = memory_enhance_meta(mem.enhance_level);
                            let (_, _, mut rarity_col) = memory_quality_colors(mem.enhance_level);
                            let icon_key = memory_icon_for_level(level);

                            let mut changed = false;
                            let mem_fs = ui_font_scale(ui);
                            let ms = |b: f32| (b * mem_fs).clamp(8.0, 36.0);
                            let mut do_save = false;
                            let mut do_clear = false;
                            let mut footer_base_line = String::new();
                            let mut footer_rarity_name = rarity_name;
                            let mut footer_rev_calc = "";
                            let mut footer_fixed_lines: Vec<String> = Vec::new();
                            let mut footer_rand_lines: Vec<String> = Vec::new();
                            let mut mem_saved_copy: Option<HeroMemorySlot> = None;

                            egui::ScrollArea::vertical()
                                .max_height((max_modal_h - 110.0).max(240.0))
                                .show(ui, |ui| {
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
                                        .size(ms(10.5)),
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

                                // 2. 品質／等級快選（20/30/40/50，或 Lv.1 額外槽 10～上限）
                                cols[0].horizontal_wrapped(|ui| {
                                    ui.strong("品質／等級:");
                                    let presets: &[(u32, &str)] = if is_lv1_extra {
                                        &[
                                            (10, "普通 Lv.10"),
                                            (20, "魔法 Lv.20"),
                                            (30, "稀有 Lv.30"),
                                            (40, "卓越 Lv.40"),
                                            (50, "至臻 Lv.50"),
                                        ]
                                    } else {
                                        &[
                                            (20, "魔法 Lv.20"),
                                            (30, "稀有 Lv.30"),
                                            (40, "卓越 Lv.40"),
                                            (50, "至臻 Lv.50"),
                                        ]
                                    };
                                    for &(lv, lbl) in presets {
                                        if lv <= max_enh {
                                            let (_, _, q_col) = memory_quality_colors(lv);
                                            let selected = match lv {
                                                10 => mem.enhance_level < 20,
                                                20 => (20..=29).contains(&mem.enhance_level),
                                                30 => (30..=39).contains(&mem.enhance_level),
                                                40 => (40..=49).contains(&mem.enhance_level),
                                                _ => mem.enhance_level >= 50,
                                            };
                                            if ui
                                                .selectable_label(
                                                    selected,
                                                    egui::RichText::new(lbl).color(if selected {
                                                        q_col
                                                    } else {
                                                        TEXT_LIGHT
                                                    }),
                                                )
                                                .clicked()
                                            {
                                                mem.enhance_level = lv;
                                                changed = true;
                                            }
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
                                            .stroke(egui::Stroke::new(1.0_f32, EMBER_ORANGE.gamma_multiply(0.7)))
                                            .rounding(egui::Rounding::same(4.0))
                                            .inner_margin(egui::Margin::same(6.0))
                                            .show(&mut cols[0], |ui| {
                                                ui.colored_label(
                                                    EMBER_GOLD,
                                                    egui::RichText::new(format!(
                                                        "🌙 「{}」已選擇復甦詞綴（角色最多僅能安裝 1 枚已復甦追憶）",
                                                        other_lbl
                                                    ))
                                                    .size(ms(10.5)),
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
                                                egui::RichText::new(cur_rev.description).size(ms(10.5)),
                                            );
                                        }
                                    }
                                }

                                cols[0].add_space(4.0);
                                let tier_color = |tier: u8| -> egui::Color32 {
                                    match tier {
                                        0 => EMBER_ORANGE,
                                        1 => EMBER_GOLD,
                                        2 => ARCANE_CYAN,
                                        _ => TEXT_LIGHT,
                                    }
                                };

                                // 5. 固有詞綴 (0/2) — 編年史全量 77 筆 (T1–T3)
                                let fixed_count = mem.fixed_affixes.iter().filter(|(i, _)| *i > 0).count();
                                cols[0].horizontal(|ui| {
                                    ui.strong(format!("固有詞綴 ({}/2):", fixed_count));
                                    ui.add(
                                        egui::TextEdit::singleline(&mut self.memory_fixed_search)
                                            .hint_text("搜尋固有詞 (英雄特性/暴擊/抗性)...")
                                            .desired_width(215.0),
                                    );
                                    if !self.memory_fixed_search.is_empty() && ui.small_button("×").clicked() {
                                        self.memory_fixed_search.clear();
                                    }
                                });
                                let fixed_q = self.memory_fixed_search.trim().to_lowercase();
                                for slot_i in 0..2 {
                                    let (mut idx, mut val) = mem.fixed_affixes[slot_i];
                                    if idx >= MEMORY_FIXED_AFFIXES.len() {
                                        idx = 0;
                                    }
                                    let opt = &MEMORY_FIXED_AFFIXES[idx];
                                    cols[0].horizontal(|ui| {
                                        egui::ComboBox::from_id_salt(format!("mem_fixed_{}", slot_i))
                                            .selected_text(opt.label)
                                            .width(225.0)
                                            .truncate()
                                            .show_ui(ui, |ui| {
                                                for (i, o) in MEMORY_FIXED_AFFIXES.iter().enumerate() {
                                                    if i > 0
                                                        && !fixed_q.is_empty()
                                                        && !o.label.to_lowercase().contains(&fixed_q)
                                                    {
                                                        continue;
                                                    }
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
                                            ui.colored_label(tier_color(o.tier), format!("T{}", o.tier));
                                            if o.has_slider() {
                                                if ui
                                                    .add(
                                                        egui::Slider::new(&mut val, o.min_val..=o.max_val)
                                                            .max_decimals(0),
                                                    )
                                                    .changed()
                                                {
                                                    changed = true;
                                                }
                                            } else {
                                                ui.colored_label(TEXT_MUTED, "定值");
                                            }
                                        }
                                    });
                                    mem.fixed_affixes[slot_i] = (idx, val);
                                }

                                cols[0].add_space(4.0);
                                // 6. 隨機詞綴 (0/2) — 編年史全量 144 筆 (T0–T3)
                                let rand_count = mem.random_affixes.iter().filter(|(i, _)| *i > 0).count();
                                cols[0].horizontal(|ui| {
                                    ui.strong(format!("隨機詞綴 ({}/2):", rand_count));
                                    ui.add(
                                        egui::TextEdit::singleline(&mut self.memory_random_search)
                                            .hint_text("搜尋隨機詞 (T0/攻擊/暴擊/貫注)...")
                                            .desired_width(215.0),
                                    );
                                    if !self.memory_random_search.is_empty() && ui.small_button("×").clicked() {
                                        self.memory_random_search.clear();
                                    }
                                });
                                let rand_q = self.memory_random_search.trim().to_lowercase();
                                for slot_i in 0..2 {
                                    let (mut idx, mut val) = mem.random_affixes[slot_i];
                                    if idx >= MEMORY_RANDOM_AFFIXES.len() {
                                        idx = 0;
                                    }
                                    let opt = &MEMORY_RANDOM_AFFIXES[idx];
                                    cols[0].horizontal(|ui| {
                                        egui::ComboBox::from_id_salt(format!("mem_rand_{}", slot_i))
                                            .selected_text(opt.label)
                                            .width(225.0)
                                            .truncate()
                                            .show_ui(ui, |ui| {
                                                for (i, o) in MEMORY_RANDOM_AFFIXES.iter().enumerate() {
                                                    if i > 0
                                                        && !rand_q.is_empty()
                                                        && !o.label.to_lowercase().contains(&rand_q)
                                                    {
                                                        continue;
                                                    }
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
                                            ui.colored_label(tier_color(o.tier), format!("T{}", o.tier));
                                            if o.has_slider() {
                                                if ui
                                                    .add(
                                                        egui::Slider::new(&mut val, o.min_val..=o.max_val)
                                                            .max_decimals(0),
                                                    )
                                                    .changed()
                                                {
                                                    changed = true;
                                                }
                                            } else {
                                                ui.colored_label(TEXT_MUTED, "定值");
                                            }
                                        }
                                    });
                                    mem.random_affixes[slot_i] = (idx, val);
                                }

                                (rarity_name, trait_bonus, _) = memory_enhance_meta(mem.enhance_level);
                                (_, _, rarity_col) = memory_quality_colors(mem.enhance_level);

                                // Rebuild live lines & sync raw_text when changed (or when prefilled affixes have empty raw_text)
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
                                let mut fixed_lines: Vec<(u8, String)> = Vec::new();
                                for &(i, v) in &mem.fixed_affixes {
                                    if i > 0 && i < MEMORY_FIXED_AFFIXES.len() {
                                        let o = &MEMORY_FIXED_AFFIXES[i];
                                        fixed_lines.push((o.tier, o.format_with_scale(v, 1.0)));
                                    }
                                }
                                let rand_scale = (1.0 + penalty_pct / 100.0).max(0.0);
                                let mut rand_lines: Vec<(u8, String)> = Vec::new();
                                for &(i, v) in &mem.random_affixes {
                                    if i > 0 && i < MEMORY_RANDOM_AFFIXES.len() {
                                        let o = &MEMORY_RANDOM_AFFIXES[i];
                                        rand_lines.push((o.tier, o.format_with_scale(v, rand_scale)));
                                    }
                                }

                                let has_any_affix =
                                    !fixed_lines.is_empty() || !rand_lines.is_empty() || cur_rev.id != "none";
                                if changed || (has_any_affix && mem.raw_text.trim().is_empty()) {
                                    mem.name = format!("{}·{}", rarity_name, base_line);
                                    let mut all_lines = vec![base_line.clone()];
                                    if !cur_rev.calc_mod_text.is_empty() {
                                        all_lines.push(cur_rev.calc_mod_text.to_string());
                                    }
                                    all_lines.extend(fixed_lines.iter().map(|(_, s)| s.clone()));
                                    all_lines.extend(rand_lines.iter().map(|(_, s)| s.clone()));
                                    mem.raw_text = all_lines.join("\n");
                                }

                                // 先將最新草稿寫回沙盒構築，再計算即時特性等級（含本追憶＋全域加成）
                                if is_lv1_extra {
                                    self.sandbox_bd.hero.lv1_extra_memory = Some(mem.clone());
                                } else if let Some(slot_mut) = self.sandbox_bd.hero.memories.get_mut(mem_idx) {
                                    *slot_mut = mem.clone();
                                }
                                let (after_levels, after_uncapped) =
                                    crate::calculator::compute_hero_trait_level_details(&self.sandbox_bd);
                                let target_tier_idx = if is_lv1_extra { 0 } else { (mem_idx + 1).min(3) };
                                let before_lv = before_levels[target_tier_idx];
                                let after_lv = after_levels[target_tier_idx];
                                let after_sum = after_uncapped[target_tier_idx];
                                let tier_lbl_zh = ["Lv.1 核心特性", "Lv.45 本源特性", "Lv.60 守己特性", "Lv.75 奮進特性"][target_tier_idx];
                                let trait_spec_cur = find_hero_trait_spec(&hero_name_cur, &trait_name_cur);
                                let active_node_preview = trait_spec_cur.and_then(|spec| {
                                    if target_tier_idx == 0 {
                                        Some(&spec.lv1)
                                    } else {
                                        let nodes = spec.tier_nodes(target_tier_idx - 1);
                                        if nodes.is_empty() {
                                            None
                                        } else {
                                            let picked = self.sandbox_bd.hero.selected_trait_nodes[target_tier_idx - 1]
                                                .unwrap_or(0)
                                                .min(nodes.len() - 1);
                                            Some(&nodes[picked])
                                        }
                                    }
                                });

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
                                                    egui::RichText::new(&slot_label).size(ms(14.5)).strong(),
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
                                                                    .size(ms(11.0)),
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
                                                                    .size(ms(11.0))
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
                                                .size(ms(13.5))
                                                .strong(),
                                        );

                                        if cur_rev.id != "none" {
                                            ui.add_space(8.0);
                                            let t_col = revival_tier_color(cur_rev.tier);
                                            egui::Frame::none()
                                                .fill(egui::Color32::from_rgba_unmultiplied(255, 255, 255, 10))
                                                .stroke(egui::Stroke::new(1.0_f32, t_col.gamma_multiply(0.55)))
                                                .rounding(egui::Rounding::same(5.0))
                                                .inner_margin(egui::Margin::same(7.0))
                                                .show(ui, |ui| {
                                                    ui.set_width(ui.available_width());
                                                    ui.horizontal(|ui| {
                                                        ui.colored_label(
                                                            t_col,
                                                            egui::RichText::new(format!("🌙 [{}] 復甦詞綴", cur_rev.tier))
                                                                .size(ms(11.0))
                                                                .strong(),
                                                        );
                                                    });
                                                    ui.colored_label(
                                                        TEXT_LIGHT,
                                                        egui::RichText::new(cur_rev.description).size(ms(11.0)),
                                                    );
                                                });
                                        }

                                        ui.add_space(6.0);
                                        ui.weak(format!("固有詞綴 ({}/2)", fixed_lines.len()));
                                        if fixed_lines.is_empty() {
                                            ui.colored_label(TEXT_MUTED, "（尚未選擇固有詞綴）");
                                        } else {
                                            for (tier, l) in &fixed_lines {
                                                ui.colored_label(
                                                    tier_color(*tier),
                                                    format!("◆ [T{}] {}", tier, l),
                                                );
                                            }
                                        }

                                        ui.add_space(6.0);
                                        ui.weak(format!("隨機詞綴 ({}/2)", rand_lines.len()));
                                        if rand_lines.is_empty() {
                                            ui.colored_label(TEXT_MUTED, "（尚未選擇隨機詞綴）");
                                        } else {
                                            for (tier, l) in &rand_lines {
                                                ui.colored_label(
                                                    tier_color(*tier),
                                                    format!("◆ [T{}] {}", tier, l),
                                                );
                                            }
                                        }

                                        // 特性等級即時預覽（含全域加成、上下限與調整前後對照）
                                        {
                                            ui.add_space(6.0);
                                            let lv_changed = before_lv != after_lv;
                                            let overflow = after_sum > 5;
                                            let box_stroke = if lv_changed {
                                                EMBER_GOLD.gamma_multiply(0.85)
                                            } else {
                                                BRONZE_BORDER.gamma_multiply(0.75)
                                            };
                                            egui::Frame::none()
                                                .fill(egui::Color32::from_rgb(0x1E, 0x1A, 0x14))
                                                .stroke(egui::Stroke::new(1.0_f32, box_stroke))
                                                .rounding(egui::Rounding::same(5.0))
                                                .inner_margin(egui::Margin::same(6.0))
                                                .show(ui, |ui| {
                                                    ui.set_width(ui.available_width());
                                                    let title_str = if let Some(node) = active_node_preview {
                                                        format!("🎯 {}「{}」：", tier_lbl_zh, node.name)
                                                    } else {
                                                        format!("🎯 {}：", tier_lbl_zh)
                                                    };
                                                    ui.horizontal_wrapped(|ui| {
                                                        ui.colored_label(
                                                            EMBER_GOLD,
                                                            egui::RichText::new(title_str)
                                                                .size(ms(11.0))
                                                                .strong(),
                                                        );
                                                        let lv_text = if lv_changed {
                                                            format!("Lv.{} → Lv.{}", before_lv, after_lv)
                                                        } else {
                                                            format!("Lv.{}（維持不變）", after_lv)
                                                        };
                                                        let lv_col = if after_lv > before_lv {
                                                            GREEN_UP
                                                        } else if after_lv < before_lv {
                                                            RED_DOWN
                                                        } else {
                                                            TEXT_LIGHT
                                                        };
                                                        ui.colored_label(
                                                            lv_col,
                                                            egui::RichText::new(lv_text)
                                                                .size(ms(11.0))
                                                                .strong(),
                                                        );
                                                        if overflow {
                                                            ui.colored_label(
                                                                EMBER_ORANGE,
                                                                egui::RichText::new(format!(
                                                                    "（總和 +{}，已達上限 Lv.5）",
                                                                    after_sum
                                                                ))
                                                                .size(ms(10.0)),
                                                            );
                                                        }
                                                    });
                                                    ui.add_space(2.0);
                                                    let diff_str = if let Some(node) = active_node_preview {
                                                        node.format_transition_diff(before_lv, after_lv)
                                                    } else {
                                                        "（尚未選擇英雄，選擇英雄後將顯示該階特性動態文案與上下級對照）".to_string()
                                                    };
                                                    ui.colored_label(
                                                        TEXT_LIGHT,
                                                        egui::RichText::new(diff_str).size(ms(10.0)),
                                                    );
                                                });
                                        }
                                    });
                                    footer_base_line = base_line;
                                    footer_rarity_name = rarity_name;
                                    footer_rev_calc = cur_rev.calc_mod_text;
                                    footer_fixed_lines = fixed_lines.into_iter().map(|(_, s)| s).collect();
                                    footer_rand_lines = rand_lines.into_iter().map(|(_, s)| s).collect();
                                    mem_saved_copy = Some(mem.clone());
                                    });
                                });

                            ui.add_space(6.0);
                            ui.separator();
                            ui.horizontal(|ui| {
                                let save_btn = egui::Button::new(
                                    egui::RichText::new("✔ 保存並套用追憶")
                                        .color(egui::Color32::WHITE)
                                        .strong(),
                                )
                                .fill(EMBER_ORANGE);
                                if ui.add(save_btn).clicked() {
                                    do_save = true;
                                }
                                if ui.button("🗑 清空追憶").clicked() {
                                    do_clear = true;
                                }
                            });
                            if do_save {
                                if let Some(mut saved) = mem_saved_copy {
                                    saved.name = format!("{}·{}", footer_rarity_name, footer_base_line);
                                    let mut all_lines = vec![footer_base_line];
                                    if !footer_rev_calc.is_empty() {
                                        all_lines.push(footer_rev_calc.to_string());
                                    }
                                    all_lines.extend(footer_fixed_lines);
                                    all_lines.extend(footer_rand_lines);
                                    saved.raw_text = all_lines.join("\n");
                                    saved.enabled = true;
                                    if is_lv1_extra {
                                        self.sandbox_bd.hero.lv1_extra_memory = Some(saved);
                                    } else if let Some(slot_mut) =
                                        self.sandbox_bd.hero.memories.get_mut(mem_idx)
                                    {
                                        *slot_mut = saved;
                                    }
                                }
                                close = true;
                            }
                            if do_clear {
                                if is_lv1_extra {
                                    clear_lv1_extra = true;
                                } else if let Some(slot_mut) =
                                    self.sandbox_bd.hero.memories.get_mut(mem_idx)
                                {
                                    slot_mut.name.clear();
                                    slot_mut.raw_text.clear();
                                    slot_mut.revival_idx = 0;
                                    slot_mut.fixed_affixes = [(0, 0.0), (0, 0.0)];
                                    slot_mut.random_affixes = [(0, 0.0), (0, 0.0)];
                                    slot_mut.profit_loss_active = false;
                                }
                            }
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
                                lines.push(MEMORY_FIXED_AFFIXES[i].format_with_scale(v, 1.0));
                            }
                        }
                        for &(i, v) in &other.random_affixes {
                            if i > 0 && i < MEMORY_RANDOM_AFFIXES.len() {
                                lines.push(MEMORY_RANDOM_AFFIXES[i].format_with_scale(v, 1.0));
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
                    format!(
                        "🛡 選擇被動 / 光環技能（編年史全 {} 項 · 點擊立即套用）",
                        crate::tlidb_skills::FULL_PASSIVE_SKILLS.len()
                    )
                } else {
                    format!(
                        "⚡ 選擇主動技能（編年史全 {} 項 · 預設 Lv.20 自動計算）",
                        crate::tlidb_skills::FULL_ACTIVE_SKILLS.len()
                    )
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

                        let fs = ui_font_scale(ui);
                        // Row 1: 搜尋欄 + 右側操作按鈕（獨立一行，確保「🗑 清空此槽」與「✖ 關閉」絕不被壓縮）
                        ui.horizontal(|ui| {
                            ui.label("🔍 搜尋技能:");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.skill_search)
                                    .hint_text("輸入技能名稱或標籤...")
                                    .desired_width((220.0 * fs).clamp(180.0, 300.0)),
                            );
                            if !self.skill_search.is_empty() && ui.small_button("清除").clicked() {
                                self.skill_search.clear();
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
                                        slot.modular_affixes.clear();
                                    }
                                    if matches!(sref, SkillSlotRef::Active(0)) {
                                        self.sandbox_bd.sync_main_skill_from_active_slot0();
                                    }
                                    close = true;
                                }
                            });
                        });

                        // Row 2: 技能等級滑桿與快捷鈕（獨立換行不與操作按鈕爭奪寬度）
                        ui.horizontal_wrapped(|ui| {
                            ui.strong("技能等級:");
                            ui.spacing_mut().slider_width = (135.0 * fs).clamp(120.0, 180.0);
                            ui.add(egui::Slider::new(&mut next_lv, 1..=30).text("級"));
                            for lv in [1u32, 20, 25, 30] {
                                if ui.selectable_label(next_lv == lv, format!("Lv.{}", lv)).clicked() {
                                    next_lv = lv;
                                }
                            }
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

                        let q = self.skill_search.trim().to_lowercase();
                        let filter_tags = if is_passive {
                            PASSIVE_SKILL_FILTER_TAGS
                        } else {
                            SKILL_FILTER_TAGS
                        };
                        let (matched_count, total_count) = if is_passive {
                            let m = FULL_PASSIVE_SKILLS
                                .iter()
                                .filter(|p| {
                                    skill_tags_match_all(p.tags, &self.skill_tag_filters)
                                        && (q.is_empty()
                                            || p.name.to_lowercase().contains(&q)
                                            || p.tags.to_lowercase().contains(&q))
                                })
                                .count();
                            (m, FULL_PASSIVE_SKILLS.len())
                        } else {
                            let m = FULL_ACTIVE_SKILLS
                                .iter()
                                .filter(|s| {
                                    skill_tags_match_all(s.tags, &self.skill_tag_filters)
                                        && (q.is_empty()
                                            || s.name.to_lowercase().contains(&q)
                                            || s.tags.to_lowercase().contains(&q))
                                })
                                .count();
                            (m, FULL_ACTIVE_SKILLS.len())
                        };

                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = egui::vec2(5.0, 4.0);
                            for tag in filter_tags {
                                if *tag == "全部" {
                                    let is_all = self.skill_tag_filters.is_empty();
                                    if ui.selectable_label(is_all, "全部").clicked() {
                                        self.skill_tag_filters.clear();
                                    }
                                } else {
                                    let is_selected =
                                        self.skill_tag_filters.iter().any(|t| t == *tag);
                                    if ui.selectable_label(is_selected, *tag).clicked() {
                                        if is_selected {
                                            self.skill_tag_filters.retain(|t| t != *tag);
                                        } else {
                                            self.skill_tag_filters.push((*tag).to_string());
                                        }
                                    }
                                }
                            }
                            ui.weak(format!("({}/{})", matched_count, total_count));
                        });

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

                        let cur_name = self
                            .get_skill_slot(sref)
                            .map(|s| s.name.clone())
                            .unwrap_or_default();

                        let scroll_max_h = ui
                            .available_height()
                            .min((max_modal_h - 210.0).max(200.0))
                            .max(180.0);
                        egui::ScrollArea::vertical()
                            .id_salt("skill_picker_full_scroll")
                            .max_height(scroll_max_h)
                            .show(ui, |ui| {
                                if is_passive {
                                    let filtered: Vec<_> = FULL_PASSIVE_SKILLS
                                        .iter()
                                        .filter(|p| {
                                            skill_tags_match_all(p.tags, &self.skill_tag_filters)
                                                && (q.is_empty()
                                                    || p.name.to_lowercase().contains(&q)
                                                    || p.tags.to_lowercase().contains(&q))
                                        })
                                        .collect();
                                    let avail_w = (ui.available_width() - 12.0).max(210.0);
                                    let spacing = 10.0_f32;
                                    let cols = ((avail_w + spacing) / 235.0).floor().clamp(1.0, 4.0) as usize;
                                    let card_w = ((avail_w - spacing * (cols.saturating_sub(1) as f32)) / (cols as f32)).max(190.0);
                                    let card_h = 74.0_f32;
                                    egui::Grid::new("passive_skill_full_grid")
                                        .spacing([spacing, spacing])
                                        .show(ui, |ui| {
                                            for (i, p) in filtered.iter().enumerate() {
                                                let selected = cur_name == p.name;
                                                let (rect, r) = ui.allocate_exact_size(
                                                    egui::vec2(card_w, card_h),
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
                                                    egui::pos2(rect.left() + 8.0, rect.center().y - 24.0),
                                                    egui::vec2(48.0, 48.0),
                                                );
                                                if ui.is_rect_visible(icon_r) {
                                                    if let Some(tex) =
                                                        self.icon_cache.get_or_request(ctx, p.icon_url)
                                                    {
                                                        paint_image_cover(ui, tex, icon_r, 6.0, 0.5);
                                                    }
                                                }
                                                let text_x = icon_r.right() + 8.0;
                                                let text_max_w = (rect.right() - text_x - 8.0).max(60.0);
                                                let text_clip = egui::Rect::from_min_max(
                                                    egui::pos2(text_x, rect.top() + 5.0),
                                                    egui::pos2(rect.right() - 6.0, rect.bottom() - 5.0),
                                                );
                                                let clipped = ui.painter().with_clip_rect(text_clip);
                                                let name_galley = clipped.layout(
                                                    p.name.to_string(),
                                                    scaled_font(ui, 12.5),
                                                    if selected { EMBER_GOLD } else { TEXT_LIGHT },
                                                    text_max_w,
                                                );
                                                let name_h = name_galley.size().y;
                                                clipped.galley(
                                                    egui::pos2(text_x, rect.top() + 8.0),
                                                    name_galley,
                                                    TEXT_LIGHT,
                                                );
                                                let sub = if p.default_mod_text.is_empty() {
                                                    p.tags
                                                } else {
                                                    p.default_mod_text
                                                };
                                                let sub_galley = clipped.layout(
                                                    sub.to_string(),
                                                    scaled_font(ui, 10.2),
                                                    ARCANE_CYAN,
                                                    text_max_w,
                                                );
                                                clipped.galley(
                                                    egui::pos2(text_x, rect.top() + 8.0 + name_h + 3.0),
                                                    sub_galley,
                                                    ARCANE_CYAN,
                                                );
                                                if r.on_hover_text(format!("{}\n標籤：{}\n{}", p.name, p.tags, sub)).clicked() {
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
                                                if (i + 1) % cols == 0 {
                                                    ui.end_row();
                                                }
                                            }
                                        });
                                } else {
                                    let filtered: Vec<_> = FULL_ACTIVE_SKILLS
                                        .iter()
                                        .filter(|s| {
                                            skill_tags_match_all(s.tags, &self.skill_tag_filters)
                                                && (q.is_empty()
                                                    || s.name.to_lowercase().contains(&q)
                                                    || s.tags.to_lowercase().contains(&q))
                                        })
                                        .collect();
                                    let mut picked: Option<&ActiveSkillEntry> = None;
                                    let avail_w = (ui.available_width() - 12.0).max(200.0);
                                    let spacing = 8.0_f32;
                                    let cols = ((avail_w + spacing) / 112.0).floor().clamp(3.0, 8.0) as usize;
                                    let card_w = ((avail_w - spacing * (cols.saturating_sub(1) as f32)) / (cols as f32)).max(92.0);
                                    egui::Grid::new("active_skill_full_grid")
                                        .spacing([spacing, spacing])
                                        .show(ui, |ui| {
                                            for (i, s) in filtered.iter().enumerate() {
                                                let selected = cur_name == s.name;
                                                let (rect, r) = ui.allocate_exact_size(
                                                    egui::vec2(card_w, 96.0),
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
                                                    let resolved_url = resolve_skill_icon_url(s.icon_url);
                                                    if let Some(tex) =
                                                        self.icon_cache.get_or_request(ctx, &resolved_url)
                                                    {
                                                        paint_image_cover(ui, tex, icon_r, 6.0, 0.5);
                                                    }
                                                }
                                                ui.painter().with_clip_rect(rect.shrink(4.0)).text(
                                                    egui::pos2(rect.center().x, rect.bottom() - 14.0),
                                                    egui::Align2::CENTER_CENTER,
                                                    s.name,
                                                    scaled_font(ui, 11.0),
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
                                                if (i + 1) % cols == 0 {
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
                let allow_noble = support_idx == 2;
                let allow_sublime = support_idx == 4;
                let slot_special_tag = match support_idx {
                    0 => if is_passive_skill { "第 1 格 · 上方" } else { "第 1 格 · 上方（觸媒專屬位）" },
                    1 => "第 2 格 · 左上（一般輔助位）",
                    2 => "第 3 格 · 左下（華貴專屬位）",
                    3 => "第 4 格 · 右下（一般輔助位）",
                    4 => "第 5 格 · 右上（崇高專屬位）",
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
                        let fs = ui_font_scale(ui);
                        // Row 1: 搜尋輔助 + 右側操作按鈕（獨立一行，確保「🗑 清空此槽」絕不被擠壓成一條）
                        ui.horizontal(|ui| {
                            ui.label("🔍 搜尋輔助:");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.support_search)
                                    .hint_text("輸入名稱、觸媒、華貴、崇高或標籤...")
                                    .desired_width((220.0 * fs).clamp(180.0, 300.0)),
                            );
                            if !self.support_search.is_empty() && ui.small_button("清除").clicked() {
                                self.support_search.clear();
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

                        // Row 2: 當前已裝備輔助、輔助等級調整（1..=30）與 More 微調（若有裝備才顯示）
                        let support_lv_bonuses = self
                            .cached_diff
                            .sandbox_result
                            .sheet
                            .support_lv_bonuses
                            .clone();
                        let mut sync_main_after_more = false;
                        if let Some(Some(gem)) = self
                            .get_skill_slot_mut(skill)
                            .and_then(|s| s.supports.get_mut(support_idx))
                        {
                            let base_lv20_more = FULL_SUPPORT_SKILLS
                                .iter()
                                .find(|e| e.name == gem.name)
                                .map(|e| e.default_more_pct)
                                .unwrap_or(0.0);
                            let is_star_tier = gem.is_star_tier();
                            let mod_meta = modular_support_meta(&gem.name);
                            if let Some(meta) = mod_meta {
                                // 自動修正舊暫存檔殘留的異常數值（例如舊版解耦 -98.8% 或分擔 20%）
                                if gem.more_pct < meta.min_val - 0.01 || gem.more_pct > meta.max_val + 0.01 {
                                    gem.more_pct = meta.t1_val;
                                    sync_main_after_more = true;
                                }
                            }
                            if is_star_tier && (gem.level == 0 || gem.level > 5) {
                                gem.level = gem.effective_stars();
                            }
                            let prev_lv = gem.level;
                            ui.horizontal_wrapped(|ui| {
                                ui.weak("已裝備輔助:");
                                ui.colored_label(EMBER_GOLD, &gem.name);
                                ui.separator();
                                if is_star_tier {
                                    ui.label("星級:");
                                    for star in 1u32..=5 {
                                        if ui
                                            .selectable_label(gem.level == star, format!("{}★", star))
                                            .clicked()
                                        {
                                            gem.level = star;
                                        }
                                    }
                                    let star_hint = if mod_meta.is_some() {
                                        format!("（每星召喚物額外 +4% 傷害，目前 +{}%）", gem.level.clamp(1, 5) * 4)
                                    } else {
                                        format!("（每星額外 +4% 傷害，目前額外 +{}%）", gem.level.clamp(1, 5) * 4)
                                    };
                                    ui.colored_label(EMBER_GOLD, star_hint);
                                } else {
                                    ui.label("等級:");
                                    ui.spacing_mut().slider_width = 96.0;
                                    ui.add(egui::Slider::new(&mut gem.level, 1..=30).text("級"));
                                    for preset_lv in [1u32, 20, 21, 25, 30] {
                                        if ui
                                            .selectable_label(gem.level == preset_lv, format!("Lv.{}", preset_lv))
                                            .clicked()
                                        {
                                            gem.level = preset_lv;
                                        }
                                    }
                                }
                                ui.separator();
                                if let Some(meta) = mod_meta {
                                    ui.label(format!("{}:", meta.value_label));
                                    for (tier_lbl, tier_val) in [
                                        ("T2", meta.t2_val),
                                        ("T1", meta.t1_val),
                                        ("T0", meta.t0_val),
                                    ] {
                                        let active_t = (gem.more_pct - tier_val).abs() < 0.05;
                                        if ui
                                            .selectable_label(active_t, format!("{} {:+.1}%", tier_lbl, tier_val))
                                            .clicked()
                                        {
                                            gem.more_pct = tier_val;
                                            sync_main_after_more = true;
                                        }
                                    }
                                    if ui
                                        .add(
                                            egui::DragValue::new(&mut gem.more_pct)
                                                .speed(0.1)
                                                .range(meta.min_val..=meta.max_val)
                                                .suffix("%"),
                                        )
                                        .changed()
                                    {
                                        sync_main_after_more = true;
                                    }
                                } else {
                                    ui.label("More:");
                                    if ui
                                        .add(egui::DragValue::new(&mut gem.more_pct).speed(0.5).suffix("%"))
                                        .changed()
                                    {
                                        sync_main_after_more = true;
                                    }
                                }
                            });
                            if gem.level != prev_lv {
                                if is_star_tier {
                                    // 模組化華貴/崇高的星級僅影響召喚物基礎 +4%/星，不可覆蓋獨立的 T2/T1/T0 詞綴數值
                                    if mod_meta.is_none() {
                                        gem.more_pct = SupportGem::scale_star_more_pct(base_lv20_more, gem.level);
                                    }
                                } else if base_lv20_more.abs() > 0.05 {
                                    gem.more_pct = SupportGem::scale_more_pct_for_level(base_lv20_more, gem.level);
                                }
                                sync_main_after_more = true;
                            }
                            if let Some(meta) = mod_meta {
                                ui.horizontal_wrapped(|ui| {
                                    ui.colored_label(ARCANE_CYAN, format!("⚡ {}", meta.effect_summary));
                                });
                            } else if !is_star_tier {
                                let (lv_bonus, lv_parts) = support_lv_bonuses
                                    .bonus_for_support_name(&gem.name);
                                let eff_lv = ((gem.level as i32) + lv_bonus).clamp(1, 60) as u32;
                                if lv_bonus != 0 {
                                    let lv_col = if lv_bonus > 0 { GREEN_UP } else { RED_DOWN };
                                    ui.horizontal_wrapped(|ui| {
                                        ui.colored_label(
                                            lv_col,
                                            format!(
                                                "✦ 實際生效 Lv.{} ({:+}：{})",
                                                eff_lv,
                                                lv_bonus,
                                                lv_parts.join("、")
                                            ),
                                        );
                                    });
                                }
                                if let Some(summary) = support_level_seal_and_aura_summary(&gem.name, eff_lv, &gem.desc) {
                                    ui.horizontal_wrapped(|ui| {
                                        ui.colored_label(ARCANE_CYAN, format!("⚡ {}", summary));
                                    });
                                }
                            }
                        }
                        if sync_main_after_more && matches!(skill, SkillSlotRef::Active(0)) {
                            self.sandbox_bd.sync_main_skill_from_active_slot0();
                        }

                        // Category Filter Tabs (strictly enforcing Slot 1=觸媒, Slot 3=華貴, Slot 5=崇高!)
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
                            if allow_noble {
                                ui.selectable_value(&mut self.support_cat_filter, 3, "★ 華貴 (3號位專屬)");
                            }
                            if allow_sublime {
                                ui.selectable_value(&mut self.support_cat_filter, 4, "★ 崇高 (5號位專屬)");
                            }

                            if !target_skill_name.is_empty() && (allow_sublime || allow_noble) {
                                ui.separator();
                                let target_lbl = if target_skill_name.starts_with("模組：") {
                                    "僅顯示「模組化」專屬".to_string()
                                } else {
                                    format!("僅顯示「{}」專屬", target_skill_name)
                                };
                                ui.checkbox(
                                    &mut self.support_only_matching_target,
                                    target_lbl,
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
                                //    華貴 -> 僅限第 3 格 (idx 2)
                                //    崇高 -> 僅限第 5 格 (idx 4)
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
                                    let is_modular_target = target_skill_name.starts_with("模組：");
                                    let matches_target = p.target_skill.is_empty()
                                        || p.target_skill == target_skill_name
                                        || (is_modular_target && p.target_skill == "模組化");
                                    if !matches_target {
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
                                let avail_w = (ui.available_width() - 12.0).max(210.0);
                                let spacing = 10.0_f32;
                                let cols = ((avail_w + spacing) / 230.0).floor().clamp(1.0, 4.0) as usize;
                                let card_w = ((avail_w - spacing * (cols.saturating_sub(1) as f32)) / (cols as f32)).max(190.0);
                                egui::Grid::new("support_full_1click_grid")
                                    .spacing([spacing, spacing])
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
                                                egui::vec2(card_w, 68.0),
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
                                            let text_x = icon_r.right() + 8.0;
                                            let text_max_w = (rect.right() - text_x - 8.0).max(60.0);
                                            let text_clip = egui::Rect::from_min_max(
                                                egui::pos2(text_x, rect.top() + 4.0),
                                                egui::pos2(rect.right() - 6.0, rect.bottom() - 4.0),
                                            );
                                            let clipped = ui.painter().with_clip_rect(text_clip);
                                            let name_galley = clipped.layout(
                                                p.name.to_string(),
                                                scaled_font(ui, 12.0),
                                                if selected { EMBER_GOLD } else { TEXT_LIGHT },
                                                text_max_w,
                                            );
                                            let name_h = name_galley.size().y;
                                            clipped.galley(
                                                egui::pos2(text_x, rect.top() + 10.0),
                                                name_galley,
                                                TEXT_LIGHT,
                                            );
                                            let more_txt = if p.default_more_pct.abs() < 0.05 {
                                                "功能/詞綴".to_string()
                                            } else if (p.default_more_pct - p.default_more_pct.round()).abs() < 0.05 {
                                                format!("{:+.0}%", p.default_more_pct)
                                            } else {
                                                format!("{:+.1}%", p.default_more_pct)
                                            };
                                            let badge_txt = if let Some(meta) = modular_support_meta(p.name) {
                                                meta.card_badge.to_string()
                                            } else {
                                                match p.category {
                                                    SupportCategory::Noble => format!("★華貴 · {}", more_txt),
                                                    SupportCategory::Sublime => format!("★崇高 · {}", more_txt),
                                                    SupportCategory::ActivationMedium => format!("◆觸媒 · {}", more_txt),
                                                    _ => format!("{} More", more_txt),
                                                }
                                            };
                                            let badge_galley = clipped.layout(
                                                badge_txt,
                                                scaled_font(ui, 10.5),
                                                cat_col,
                                                text_max_w,
                                            );
                                            clipped.galley(
                                                egui::pos2(text_x, rect.top() + 10.0 + name_h + 4.0),
                                                badge_galley,
                                                cat_col,
                                            );
                                            let tip = if p.desc.is_empty() {
                                                format!("{}\n標籤：{}", p.name, p.tags)
                                            } else {
                                                format!("{}\n{}\n標籤：{}", p.name, p.desc, p.tags)
                                            };
                                            if r.on_hover_text(tip).clicked() {
                                                if let Some(slot) = self.get_skill_slot_mut(skill) {
                                                    let init_lv = if matches!(p.category, SupportCategory::Noble | SupportCategory::Sublime) {
                                                        5
                                                    } else {
                                                        20
                                                    };
                                                    slot.supports[support_idx] = Some(SupportGem {
                                                        name: p.name.to_string(),
                                                        icon_url: p.icon_url.to_string(),
                                                        more_pct: p.default_more_pct,
                                                        level: init_lv,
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
                                            if (i + 1) % cols == 0 {
                                                ui.end_row();
                                            }
                                        }
                                    });
                            });
                    });
            }
            ActiveModal::Equipment(slot) => {
                let win_w = 1020.0_f32.min(max_modal_w);
                let win_h = 680.0_f32.min(max_modal_h);
                let existing_vorax = self.sandbox_bd.current_vorax_slot();
                let vorax_conflict_slot = existing_vorax.filter(|s| *s != slot);
                let is_equipped = self.sandbox_bd.equipped.contains_key(&slot);
                let mut modal_action = GearModalAction::None;

                egui::Window::new(format!(
                    "⚔ 裝備編輯：{}（91TOB 風格 · 傳奇 / 自製{} / 侵蝕）",
                    slot.label_zh(),
                    if slot.is_weapon() { "" } else { " / 渴血" }
                ))
                .order(egui::Order::Foreground)
                .collapsible(false)
                .resizable(false)
                .fixed_size([win_w, win_h])
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    modal_action = show_gear_editor_modal(
                        ui,
                        ctx,
                        slot,
                        &mut self.gear_editor,
                        &self.sandbox_bd,
                        &mut self.icon_cache,
                        is_equipped,
                        vorax_conflict_slot,
                        (win_w - 20.0).max(520.0),
                        (win_h - 42.0).max(320.0),
                    );
                });

                match modal_action {
                    GearModalAction::None => {}
                    GearModalAction::Close => close = true,
                    GearModalAction::Unequip => {
                        self.sandbox_bd.equipped.remove(&slot);
                        self.status_message = format!("已卸下 [{}] 裝備。", slot.label_zh());
                        close = true;
                    }
                    GearModalAction::SaveItem { item, remove_vorax_slot } => {
                        if let Some(other) = remove_vorax_slot {
                            self.sandbox_bd.equipped.remove(&other);
                        }
                        let is_2h = item.is_two_handed && slot == GearSlot::WeaponMain;
                        let item_name = item.name.clone();
                        let kind_lbl = item.kind.label_zh();
                        let corr_lbl = if item.corroded { " · 已侵蝕" } else { "" };
                        self.sandbox_bd.equipped.insert(slot, item);
                        if is_2h {
                            self.sandbox_bd.equipped.remove(&GearSlot::WeaponOff);
                            self.status_message = format!(
                                "已裝備雙手武器 [{} · {}{}]：{}（副手槽位已自動鎖定）。",
                                slot.label_zh(), kind_lbl, corr_lbl, item_name
                            );
                        } else {
                            self.status_message = format!(
                                "已裝備 [{} · {}{}]：{}。",
                                slot.label_zh(), kind_lbl, corr_lbl, item_name
                            );
                        }
                        close = true;
                    }
                }
            }
            ActiveModal::SlateEditor => {
                // 嚴格固定 PX 寬高（並夾限於螢幕可視範圍內，絕不超出視窗邊界）
                let win_w = SLATE_MODAL_FIXED_W.min(max_modal_w);
                let win_h = SLATE_MODAL_FIXED_H.min(max_modal_h);
                egui::Window::new("◆ 神格石板編輯器（91TOB 6×6 棋盤 · 點外部或 Esc 關閉）")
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
            ActiveModal::ModularAffixPicker(slot_idx) => {
                let skill_name = self
                    .sandbox_bd
                    .active_skills
                    .get(slot_idx)
                    .map(|s| s.name.clone())
                    .unwrap_or_else(|| "模組化技能".to_string());
                let win_w = 820.0_f32.min(max_modal_w);
                egui::Window::new(format!("⚙ {} · 選擇隨機模組詞綴（最多 3 條）", skill_name))
                    .order(egui::Order::Foreground)
                    .collapsible(false)
                    .resizable(true)
                    .default_width(win_w)
                    .max_height(max_modal_h)
                    .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ctx, |ui| {
                        let mut changed = false;
                        let selected_list = self
                            .sandbox_bd
                            .active_skills
                            .get(slot_idx)
                            .map(|s| s.modular_affixes.clone())
                            .unwrap_or_default();

                        ui.horizontal(|ui| {
                            ui.colored_label(
                                EMBER_GOLD,
                                format!("已選擇 {}/3 條模組詞綴", selected_list.len()),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.button("✖ 關閉").clicked() {
                                    close = true;
                                }
                                if !selected_list.is_empty() && ui.button("🗑 清空詞綴").clicked() {
                                    if let Some(slot) = self.sandbox_bd.active_skills.get_mut(slot_idx) {
                                        slot.modular_affixes.clear();
                                        changed = true;
                                    }
                                }
                            });
                        });

                        if !selected_list.is_empty() {
                            ui.horizontal_wrapped(|ui| {
                                let mut to_remove: Option<String> = None;
                                for name in &selected_list {
                                    let has_player = find_modular_affix(name)
                                        .map(|d| !d.player_calc_mod.is_empty())
                                        .unwrap_or(false);
                                    let chip_text = if has_player {
                                        format!("★ {} ×", name)
                                    } else {
                                        format!("{} ×", name)
                                    };
                                    if ui.small_button(chip_text).clicked() {
                                        to_remove = Some(name.clone());
                                    }
                                }
                                if let Some(rem) = to_remove {
                                    if let Some(slot) = self.sandbox_bd.active_skills.get_mut(slot_idx) {
                                        slot.modular_affixes.retain(|x| x != &rem);
                                        changed = true;
                                    }
                                }
                            });
                        }
                        ui.separator();

                        let scroll_h = (max_modal_h - 150.0).max(240.0);
                        let mut toggle_name: Option<String> = None;
                        egui::ScrollArea::vertical()
                            .id_salt("modular_affix_picker_scroll")
                            .max_height(scroll_h)
                            .show(ui, |ui| {
                                for (is_proto, header) in [
                                    (true, "📡 協定（17 項 · 標註「★ 自身生效」者直接計入玩家面板與 DPS）"),
                                    (false, "⚙ 程式（10 項 · 召喚物專屬強化）"),
                                ] {
                                    ui.colored_label(
                                        if is_proto { ARCANE_CYAN } else { EMBER_GOLD },
                                        egui::RichText::new(header).strong(),
                                    );
                                    ui.add_space(4.0);
                                    let items: Vec<_> = MODULAR_AFFIX_POOL
                                        .iter()
                                        .filter(|d| d.is_protocol == is_proto)
                                        .collect();
                                    let avail_w = (ui.available_width() - 10.0).max(240.0);
                                    let spacing = 8.0_f32;
                                    let cols = if avail_w >= 640.0 { 3 } else if avail_w >= 420.0 { 2 } else { 1 };
                                    let card_w = ((avail_w - spacing * ((cols - 1) as f32)) / (cols as f32)).max(190.0);
                                    egui::Grid::new(if is_proto { "mod_proto_grid" } else { "mod_prog_grid" })
                                        .spacing([spacing, spacing])
                                        .show(ui, |ui| {
                                            for (idx, def) in items.iter().enumerate() {
                                                let is_sel = selected_list.iter().any(|x| x == def.name);
                                                let at_limit = selected_list.len() >= 3 && !is_sel;
                                                let border_col = if is_sel {
                                                    EMBER_ORANGE
                                                } else if !def.player_calc_mod.is_empty() {
                                                    ARCANE_CYAN.gamma_multiply(0.55)
                                                } else {
                                                    STEEL_DARK
                                                };
                                                let frame_resp = egui::Frame::none()
                                                    .fill(if is_sel {
                                                        egui::Color32::from_rgb(38, 30, 22)
                                                    } else {
                                                        BG_INNER_CARD
                                                    })
                                                    .stroke(egui::Stroke::new(if is_sel { 1.8_f32 } else { 1.0_f32 }, border_col))
                                                    .rounding(egui::Rounding::same(6.0))
                                                    .inner_margin(egui::Margin::symmetric(8.0, 6.0))
                                                    .show(ui, |ui| {
                                                        ui.set_min_width(card_w - 18.0);
                                                        ui.set_max_width(card_w - 18.0);
                                                        ui.vertical(|ui| {
                                                            ui.horizontal_wrapped(|ui| {
                                                                ui.colored_label(
                                                                    if is_sel { EMBER_GOLD } else { TEXT_LIGHT },
                                                                    egui::RichText::new(def.name).strong().size(scaled_size(ui, 12.0)),
                                                                );
                                                                if !def.player_calc_mod.is_empty() {
                                                                    ui.colored_label(
                                                                        GREEN_UP,
                                                                        egui::RichText::new("★ 自身生效").size(scaled_size(ui, 10.0)),
                                                                    );
                                                                }
                                                            });
                                                            ui.colored_label(
                                                                if at_limit { TEXT_MUTED.gamma_multiply(0.7) } else { TEXT_MUTED },
                                                                egui::RichText::new(def.desc).size(scaled_size(ui, 10.5)),
                                                            );
                                                        });
                                                    })
                                                    .response
                                                    .interact(egui::Sense::click());
                                                if frame_resp.clicked() && !at_limit {
                                                    toggle_name = Some(def.name.to_string());
                                                }
                                                if (idx + 1) % cols == 0 {
                                                    ui.end_row();
                                                }
                                            }
                                        });
                                    ui.add_space(10.0);
                                }
                            });

                        if let Some(name) = toggle_name {
                            if let Some(slot) = self.sandbox_bd.active_skills.get_mut(slot_idx) {
                                if let Some(pos) = slot.modular_affixes.iter().position(|x| x == &name) {
                                    slot.modular_affixes.remove(pos);
                                    changed = true;
                                } else if slot.modular_affixes.len() < 3 {
                                    slot.modular_affixes.push(name);
                                    changed = true;
                                }
                            }
                        }
                        if changed {
                            self.refresh_cache_and_autosave();
                        }
                    });
            }
            ActiveModal::ConfirmReset => {
                egui::Window::new("⚠ 確認重置構築")
                    .title_bar(false)
                    .order(egui::Order::Foreground)
                    .collapsible(false)
                    .resizable(false)
                    .fixed_size([380.0, 168.0])
                    .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                    .frame(
                        egui::Frame::none()
                            .fill(egui::Color32::from_rgb(16, 18, 26))
                            .stroke(egui::Stroke::new(1.6_f32, RED_DOWN.gamma_multiply(0.85)))
                            .rounding(egui::Rounding::same(10.0))
                            .inner_margin(egui::Margin::same(16.0)),
                    )
                    .show(ctx, |ui| {
                        ui.colored_label(
                            RED_DOWN,
                            egui::RichText::new("⚠ 確認清空並重置構築？")
                                .size(scaled_size(ui, 16.0))
                                .strong(),
                        );
                        ui.add_space(8.0);
                        ui.colored_label(
                            TEXT_LIGHT,
                            egui::RichText::new(
                                "確定要清空目前的英雄、技能、裝備、天賦、神格石板與契靈設定，並清除本地暫存嗎？\n此操作無法復原。",
                            )
                            .size(scaled_size(ui, 12.5)),
                        );
                        ui.add_space(16.0);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let confirm_btn = egui::Button::new(
                                egui::RichText::new("🗑 確認重置")
                                    .size(scaled_size(ui, 13.0))
                                    .color(egui::Color32::WHITE)
                                    .strong(),
                            )
                            .fill(egui::Color32::from_rgb(156, 36, 42))
                            .stroke(egui::Stroke::new(1.2_f32, RED_DOWN))
                            .rounding(egui::Rounding::same(6.0));
                            if ui.add(confirm_btn).clicked() {
                                let init = default_initial_build();
                                self.sandbox_bd = init.clone();
                                self.baseline_bd = init;
                                self.selected_skill = SkillSlotRef::Active(0);
                                let h = compute_build_hash(
                                    &self.baseline_bd,
                                    &self.sandbox_bd,
                                    self.include_unverified,
                                );
                                self.bg_calc_seq = self.bg_calc_seq.wrapping_add(1);
                                self.bg_calc_running = false;
                                self.cached_diff = Arc::new(compare_builds(
                                    &self.baseline_bd,
                                    &self.sandbox_bd,
                                    self.include_unverified,
                                ));
                                self.cached_gains =
                                    calculate_marginal_gains(&self.sandbox_bd, self.include_unverified);
                                self.cached_prompt_summary = None;
                                self.last_calc_hash = h;
                                self.last_seen_hash = h;
                                self.last_saved_hash = h;
                                self.calc_pending = false;
                                self.dirty_since = None;
                                self.has_user_session = false;
                                self.close_dummy_dock();
                                let _ = std::fs::remove_file(session_file_path());
                                self.status_message =
                                    "已清空為全新空白構築，並清除本地暫存。".to_string();
                                close = true;
                            }
                            ui.add_space(8.0);
                            if ui.button("取消").clicked() {
                                close = true;
                            }
                        });
                    });
            }
            ActiveModal::FeedbackReport => {
                let env_summary = {
                    let sh = &self.cached_diff.sandbox_result.sheet;
                    let hero = if self.sandbox_bd.hero.hero_name.trim().is_empty() {
                        "未選英雄"
                    } else {
                        self.sandbox_bd.hero.hero_name.trim()
                    };
                    let skill_name = if self.sandbox_bd.main_skill.name.trim().is_empty() {
                        "未選主技能"
                    } else {
                        self.sandbox_bd.main_skill.name.trim()
                    };
                    format!(
                        "{} | 資料基準: {} | {} | 英雄: {} | 主技能: {} Lv.{} | 面板 DPS: {}",
                        crate::season::version_with_season(),
                        crate::season::TLIDB_SEASON_FILTER,
                        std::env::consts::OS,
                        hero,
                        skill_name,
                        sh.main_skill_effective_level,
                        format_dps_human(self.cached_diff.sandbox_result.estimated_dps)
                    )
                };
                let mut trigger_submit = false;
                let mut trigger_copy = false;
                let mut trigger_open_web = false;

                egui::Window::new("🐞 快速回報問題")
                    .title_bar(false)
                    .order(egui::Order::Foreground)
                    .collapsible(false)
                    .resizable(false)
                    .fixed_size([560.0, 490.0])
                    .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                    .frame(
                        egui::Frame::none()
                            .fill(egui::Color32::from_rgb(16, 18, 26))
                            .stroke(egui::Stroke::new(1.6_f32, BRONZE_BORDER))
                            .rounding(egui::Rounding::same(10.0))
                            .inner_margin(egui::Margin::same(16.0)),
                    )
                    .show(ctx, |ui| {
                        ui.horizontal(|ui| {
                            ui.colored_label(
                                EMBER_GOLD,
                                egui::RichText::new("🐞 火炬模擬器 · 問題回報")
                                    .size(scaled_size(ui, 16.0))
                                    .strong(),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.button("✖ 關閉").clicked() {
                                    close = true;
                                }
                            });
                        });
                        ui.colored_label(
                            TEXT_MUTED,
                            egui::RichText::new("程式內直接送出（免登入、免跳轉瀏覽器），自動彙整至開發追蹤表單。")
                                .size(scaled_size(ui, 11.5)),
                        );
                        ui.add_space(10.0);

                        // 1. 問題類型
                        ui.colored_label(
                            TEXT_LIGHT,
                            egui::RichText::new("問題類型").size(scaled_size(ui, 12.5)).strong(),
                        );
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            for (idx, cat) in FEEDBACK_CATEGORIES.iter().enumerate() {
                                let sel = self.feedback_state.category_idx == idx;
                                let btn = egui::Button::new(
                                    egui::RichText::new(*cat)
                                        .size(scaled_size(ui, 12.0))
                                        .color(if sel { egui::Color32::WHITE } else { TEXT_LIGHT }),
                                )
                                .fill(if sel {
                                    egui::Color32::from_rgb(28, 78, 102)
                                } else {
                                    BG_INNER_CARD
                                })
                                .stroke(egui::Stroke::new(
                                    1.2_f32,
                                    if sel { ARCANE_CYAN } else { STEEL_DARK },
                                ))
                                .rounding(egui::Rounding::same(5.0));
                                if ui.add(btn).clicked() {
                                    self.feedback_state.category_idx = idx;
                                }
                            }
                        });
                        ui.add_space(10.0);

                        // 2. 問題描述
                        ui.colored_label(
                            TEXT_LIGHT,
                            egui::RichText::new("問題描述（必填）").size(scaled_size(ui, 12.5)).strong(),
                        );
                        ui.add_space(3.0);
                        ui.add(
                            egui::TextEdit::multiline(&mut self.feedback_state.description)
                                .desired_width(f32::INFINITY)
                                .desired_rows(4)
                                .hint_text("請簡述遇到的問題、操作步驟，或哪一條詞綴／技能／天賦計算有誤..."),
                        );
                        ui.add_space(8.0);

                        // 3. 遊戲內實際 / 預期數值
                        ui.colored_label(
                            TEXT_LIGHT,
                            egui::RichText::new("遊戲內實際 / 預期數值（選填）")
                                .size(scaled_size(ui, 12.0)),
                        );
                        ui.add_space(3.0);
                        ui.add(
                            egui::TextEdit::singleline(&mut self.feedback_state.expected_vs_actual)
                                .desired_width(f32::INFINITY)
                                .hint_text("例如：遊戲內面板 1.2B，模擬器顯示 950M；或某技能實際應為 Lv.38"),
                        );
                        ui.add_space(8.0);

                        // 4. 聯絡方式
                        ui.colored_label(
                            TEXT_LIGHT,
                            egui::RichText::new("聯絡方式 / 遊戲 ID（選填）")
                                .size(scaled_size(ui, 12.0)),
                        );
                        ui.add_space(3.0);
                        ui.add(
                            egui::TextEdit::singleline(&mut self.feedback_state.contact)
                                .desired_width(f32::INFINITY)
                                .hint_text("Discord / 遊戲名稱（方便需要核對細節時聯絡，可留空）"),
                        );
                        ui.add_space(8.0);

                        // 5. 自動附帶 BD 快照
                        ui.checkbox(
                            &mut self.feedback_state.include_bd_snapshot,
                            "自動附上當前 BD 診斷快照與版本資訊（協助快速重現，不含 API Key）",
                        );
                        ui.colored_label(
                            TEXT_MUTED,
                            egui::RichText::new(format!("自動帶入：{}", env_summary))
                                .size(scaled_size(ui, 11.0)),
                        );
                        ui.add_space(8.0);

                        // 6. 送出狀態提示
                        if self.feedback_state.submitting {
                            ui.colored_label(
                                ARCANE_CYAN,
                                egui::RichText::new("⏳ 正在背景送出回報，請稍候...")
                                    .size(scaled_size(ui, 12.0)),
                            );
                        } else if let Some(ref st) = self.feedback_state.submit_status {
                            match st {
                                Ok(msg) => {
                                    ui.colored_label(
                                        GREEN_UP,
                                        egui::RichText::new(msg).size(scaled_size(ui, 12.0)),
                                    );
                                }
                                Err(err) => {
                                    ui.colored_label(
                                        RED_DOWN,
                                        egui::RichText::new(err).size(scaled_size(ui, 12.0)),
                                    );
                                }
                            }
                        }
                        ui.add_space(10.0);

                        // 7. 底部操作列
                        ui.horizontal(|ui| {
                            let can_submit = !self.feedback_state.submitting
                                && !self.feedback_state.description.trim().is_empty();
                            let send_btn = egui::Button::new(
                                egui::RichText::new(if self.feedback_state.submitting {
                                    "⏳ 送出中..."
                                } else {
                                    "📤 直接送出回報"
                                })
                                .size(scaled_size(ui, 13.0))
                                .color(if can_submit { egui::Color32::WHITE } else { TEXT_MUTED })
                                .strong(),
                            )
                            .fill(if can_submit {
                                egui::Color32::from_rgb(24, 118, 86)
                            } else {
                                egui::Color32::from_rgb(32, 36, 44)
                            })
                            .stroke(egui::Stroke::new(
                                1.3_f32,
                                if can_submit { GREEN_UP } else { STEEL_DARK },
                            ))
                            .rounding(egui::Rounding::same(6.0))
                            .min_size(egui::vec2(148.0, 32.0));
                            if ui
                                .add_enabled(can_submit, send_btn)
                                .on_disabled_hover_text("請先填寫「問題描述」再送出")
                                .clicked()
                            {
                                trigger_submit = true;
                            }

                            if ui
                                .button("📋 複製回報內容")
                                .on_hover_text("複製完整文字與 BD 快照，方便貼到 Discord / LINE 群組並附截圖")
                                .clicked()
                            {
                                trigger_copy = true;
                            }

                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui
                                    .small_button("🌐 網頁開啟")
                                    .on_hover_text("在瀏覽器開啟 Google 表單原頁")
                                    .clicked()
                                {
                                    trigger_open_web = true;
                                }
                            });
                        });
                    });

                if trigger_open_web {
                    ctx.open_url(egui::OpenUrl::new_tab(feedback_form_view_url()));
                }
                if trigger_copy {
                    let cat = FEEDBACK_CATEGORIES
                        .get(self.feedback_state.category_idx)
                        .copied()
                        .unwrap_or(FEEDBACK_CATEGORIES[0]);
                    let mut text = format!(
                        "【問題類型】{}\n【版本與環境】{}\n【問題描述】\n{}\n",
                        cat,
                        env_summary,
                        self.feedback_state.description.trim()
                    );
                    if !self.feedback_state.expected_vs_actual.trim().is_empty() {
                        text.push_str(&format!(
                            "【遊戲內實際/預期數值】{}\n",
                            self.feedback_state.expected_vs_actual.trim()
                        ));
                    }
                    if !self.feedback_state.contact.trim().is_empty() {
                        text.push_str(&format!(
                            "【聯絡方式】{}\n",
                            self.feedback_state.contact.trim()
                        ));
                    }
                    if self.feedback_state.include_bd_snapshot {
                        text.push_str("\n【BD 診斷快照】\n");
                        text.push_str(&self.build_full_analysis_summary(&self.cached_diff));
                    }
                    if let Ok(mut cb) = arboard::Clipboard::new() {
                        if cb.set_text(text).is_ok() {
                            let msg = "📋 已複製問題回報內容與 BD 快照，可直接貼到群組或表單！".to_string();
                            self.feedback_state.submit_status = Some(Ok(msg.clone()));
                            self.status_message = msg;
                        }
                    }
                }
                if trigger_submit {
                    let cat = FEEDBACK_CATEGORIES
                        .get(self.feedback_state.category_idx)
                        .copied()
                        .unwrap_or(FEEDBACK_CATEGORIES[0])
                        .to_string();
                    let desc = self.feedback_state.description.trim().to_string();
                    let expected = self.feedback_state.expected_vs_actual.trim().to_string();
                    let contact = self.feedback_state.contact.trim().to_string();
                    let snapshot = if self.feedback_state.include_bd_snapshot {
                        truncate_chars_safe(&self.build_full_analysis_summary(&self.cached_diff), 14000)
                    } else {
                        String::new()
                    };
                    let pairs = vec![
                        (FEEDBACK_ENTRY_CATEGORY, cat),
                        (FEEDBACK_ENTRY_DESC, desc),
                        (FEEDBACK_ENTRY_EXPECTED, expected),
                        (FEEDBACK_ENTRY_ENV, env_summary),
                        (FEEDBACK_ENTRY_SNAPSHOT, snapshot),
                        (FEEDBACK_ENTRY_CONTACT, contact),
                    ];
                    self.feedback_state.submitting = true;
                    self.feedback_state.submit_status = None;
                    let tx = self.feedback_tx.clone();
                    let ctx_clone = ctx.clone();
                    std::thread::spawn(move || {
                        let res = submit_feedback_google_form(pairs);
                        let _ = tx.send(res);
                        ctx_clone.request_repaint();
                    });
                }
            }
            ActiveModal::UpdateDialog => {
                if self.ui_update_dialog(ctx, max_modal_w, max_modal_h) {
                    close = true;
                }
            }
        }

        if close && self.update_modal_locked() {
            close = false;
        }
        if close {
            self.active_modal = ActiveModal::None;
        }
    }

    /// 強制更新彈窗開啟中且尚未失敗時，禁止 Esc／點擊背景關閉。
    fn update_modal_locked(&self) -> bool {
        self.active_modal == ActiveModal::UpdateDialog && self.update_state.blocks_dismiss()
    }

    /// 頂部工具列「回報問題」旁的精簡更新提示按鈕。
    fn ui_update_toolbar_button(&mut self, ui: &mut egui::Ui) {
        use crate::updater::UpdatePhase;
        let Some(rel) = self.update_state.release.as_ref() else {
            return;
        };
        let forced = rel.force_update;
        let (label, hover) = match &self.update_state.phase {
            UpdatePhase::Downloading { downloaded, total } => {
                let pct = total
                    .filter(|t| *t > 0)
                    .map(|t| format!("{:.0}%", *downloaded as f64 / t as f64 * 100.0))
                    .unwrap_or_else(|| format!("{:.1} MB", *downloaded as f64 / 1_048_576.0));
                (format!("⬇ 下載中 {}", pct), "新版下載中，點擊查看進度".to_string())
            }
            UpdatePhase::ReadyToApply(_) => (
                format!("↻ 重啟更新 v{}", rel.version),
                "新版已下載並驗證完成，點擊套用並重啟".to_string(),
            ),
            UpdatePhase::Failed(_) => (
                format!("⚠ 更新失敗 v{}", rel.version),
                "更新失敗，點擊重試或開啟下載頁".to_string(),
            ),
            _ if forced => (
                format!("強制更新 v{}", rel.version),
                "目前版本低於最低支援版本，請立即更新".to_string(),
            ),
            _ => (
                format!("⬆ 更新 v{}", rel.version),
                format!("發現新版本 v{}（目前 v{}）", rel.version, crate::updater::CURRENT_VERSION),
            ),
        };
        let (fg, bg, border) = if forced {
            (
                egui::Color32::from_rgb(255, 236, 228),
                egui::Color32::from_rgb(110, 34, 26),
                egui::Color32::from_rgb(214, 92, 64),
            )
        } else {
            (
                egui::Color32::from_rgb(222, 255, 236),
                egui::Color32::from_rgb(22, 70, 48),
                egui::Color32::from_rgb(86, 186, 128),
            )
        };
        let btn = egui::Button::new(
            egui::RichText::new(label)
                .size(scaled_size(ui, 11.5))
                .color(fg)
                .strong(),
        )
        .fill(bg)
        .stroke(egui::Stroke::new(1.0_f32, border))
        .rounding(egui::Rounding::same(4.0));
        if ui.add(btn).on_hover_text(hover).clicked() {
            self.active_modal = ActiveModal::UpdateDialog;
        }
    }

    /// 儲存工作階段後以新版替換並重啟。
    fn apply_downloaded_update(&mut self, ctx: &egui::Context, path: PathBuf) {
        if self.has_user_session || self.dirty_since.is_some() {
            self.save_session_now();
        }
        match crate::updater::apply_update_and_restart(&path) {
            Ok(()) => {
                self.status_message = "已套用新版，正在重新啟動…".to_string();
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Err(err) => {
                self.update_state.phase = crate::updater::UpdatePhase::Failed(err);
            }
        }
    }

    /// GitHub Releases 更新彈窗（固定深色配色，不跟隨系統主題）；回傳 `true` 代表關閉。
    fn ui_update_dialog(&mut self, ctx: &egui::Context, max_modal_w: f32, max_modal_h: f32) -> bool {
        use crate::updater::UpdatePhase;
        let Some(rel) = self.update_state.release.clone() else {
            return true;
        };
        let phase = self.update_state.phase.clone();
        let locked = self.update_state.blocks_dismiss();
        let win_w = 560.0_f32.min(max_modal_w);
        let win_h = 470.0_f32.min(max_modal_h);

        let mut close = false;
        let mut trigger_download = false;
        let mut trigger_apply: Option<PathBuf> = None;
        let mut trigger_open_page = false;

        const CARD_BG: egui::Color32 = egui::Color32::from_rgb(22, 25, 35);
        const DANGER: egui::Color32 = egui::Color32::from_rgb(236, 110, 90);

        egui::Window::new("⬆ 軟體更新")
            .title_bar(false)
            .order(egui::Order::Foreground)
            .collapsible(false)
            .resizable(false)
            .fixed_size([win_w, win_h])
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .frame(
                egui::Frame::none()
                    .fill(egui::Color32::from_rgb(16, 18, 26))
                    .stroke(egui::Stroke::new(1.6_f32, BRONZE_BORDER))
                    .rounding(egui::Rounding::same(10.0))
                    .inner_margin(egui::Margin::same(16.0)),
            )
            .show(ctx, |ui| {
                ui.set_width(win_w - 32.0);
                ui.horizontal(|ui| {
                    let title = if rel.force_update { "⚠ 必須更新才能繼續使用" } else { "⬆ 發現新版本" };
                    ui.colored_label(
                        if rel.force_update { DANGER } else { EMBER_GOLD },
                        egui::RichText::new(title).size(scaled_size(ui, 16.0)).strong(),
                    );
                    if !locked {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("✖ 關閉").clicked() {
                                close = true;
                            }
                        });
                    }
                });
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(
                        TEXT_MUTED,
                        egui::RichText::new(format!("目前版本 v{}", crate::updater::CURRENT_VERSION))
                            .size(scaled_size(ui, 13.0)),
                    );
                    ui.colored_label(TEXT_MUTED, egui::RichText::new("→").size(scaled_size(ui, 13.0)));
                    ui.colored_label(
                        GREEN_UP,
                        egui::RichText::new(format!("最新版本 v{}", rel.version))
                            .size(scaled_size(ui, 13.0))
                            .strong(),
                    );
                });
                if rel.force_update {
                    if let Some(min) = rel.min_version.as_deref() {
                        ui.colored_label(
                            DANGER,
                            egui::RichText::new(format!(
                                "目前版本低於最低支援版本 v{}，請下載更新後再繼續使用。",
                                min
                            ))
                            .size(scaled_size(ui, 12.0)),
                        );
                    }
                }
                ui.add_space(8.0);

                ui.colored_label(
                    TEXT_LIGHT,
                    egui::RichText::new("更新內容").size(scaled_size(ui, 12.5)).strong(),
                );
                ui.add_space(4.0);
                egui::Frame::none()
                    .fill(CARD_BG)
                    .stroke(egui::Stroke::new(1.0_f32, STEEL_DARK))
                    .rounding(egui::Rounding::same(6.0))
                    .inner_margin(egui::Margin::same(10.0))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        egui::ScrollArea::vertical()
                            .id_salt("update_release_notes_scroll")
                            .max_height((win_h - 250.0).max(90.0))
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                let notes = if rel.notes.trim().is_empty() {
                                    "（此版本未提供更新說明）"
                                } else {
                                    rel.notes.trim()
                                };
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(notes)
                                            .size(scaled_size(ui, 12.0))
                                            .color(TEXT_LIGHT),
                                    )
                                    .wrap(),
                                );
                            });
                    });
                ui.add_space(10.0);

                match &phase {
                    UpdatePhase::Downloading { downloaded, total } => {
                        let mb = |b: u64| b as f64 / 1_048_576.0;
                        let (frac, text) = match total.filter(|t| *t > 0) {
                            Some(t) => (
                                (*downloaded as f32 / t as f32).clamp(0.0, 1.0),
                                format!("{:.1} / {:.1} MB", mb(*downloaded), mb(t)),
                            ),
                            None => (0.0, format!("{:.1} MB", mb(*downloaded))),
                        };
                        ui.add(
                            egui::ProgressBar::new(frac)
                                .desired_width(ui.available_width())
                                .fill(egui::Color32::from_rgb(46, 140, 96))
                                .text(format!("下載中 {:.0}%（{}）", frac * 100.0, text)),
                        );
                    }
                    UpdatePhase::ReadyToApply(_) => {
                        ui.colored_label(
                            GREEN_UP,
                            egui::RichText::new(if rel.sha256_url.is_some() {
                                "✅ 下載完成，SHA-256 校驗通過。"
                            } else {
                                "✅ 下載完成（此版本未提供校驗檔）。"
                            })
                            .size(scaled_size(ui, 12.0)),
                        );
                        if cfg!(debug_assertions) {
                            ui.colored_label(
                                TEXT_MUTED,
                                egui::RichText::new("開發版已停用自我覆蓋，套用將回報錯誤。")
                                    .size(scaled_size(ui, 11.0)),
                            );
                        }
                    }
                    UpdatePhase::Failed(err) => {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(format!("❌ 更新失敗：{}", err))
                                    .size(scaled_size(ui, 12.0))
                                    .color(DANGER),
                            )
                            .wrap(),
                        );
                    }
                    _ => {}
                }
                ui.add_space(8.0);

                ui.horizontal(|ui| {
                    let primary = |text: &str, size: f32| {
                        egui::Button::new(
                            egui::RichText::new(text)
                                .size(size)
                                .color(egui::Color32::WHITE)
                                .strong(),
                        )
                        .fill(egui::Color32::from_rgb(28, 78, 102))
                        .stroke(egui::Stroke::new(1.2_f32, ARCANE_CYAN))
                        .rounding(egui::Rounding::same(5.0))
                    };
                    let btn_size = scaled_size(ui, 13.0);
                    match &phase {
                        UpdatePhase::Available => {
                            if ui.add(primary("⬇ 立即下載更新", btn_size)).clicked() {
                                trigger_download = true;
                            }
                        }
                        UpdatePhase::Downloading { .. } => {
                            ui.add_enabled(false, primary("下載中…", btn_size));
                        }
                        UpdatePhase::ReadyToApply(path) => {
                            if ui.add(primary("↻ 立即套用並重啟", btn_size)).clicked() {
                                trigger_apply = Some(path.clone());
                            }
                        }
                        UpdatePhase::Failed(_) => {
                            if ui.add(primary("🔄 重試下載", btn_size)).clicked() {
                                trigger_download = true;
                            }
                            if ui.button("🌐 開啟下載頁").clicked() {
                                trigger_open_page = true;
                            }
                        }
                        _ => {}
                    }
                    if !locked && !matches!(phase, UpdatePhase::Failed(_)) {
                        ui.add_space(6.0);
                        if ui.button("稍後再說").clicked() {
                            close = true;
                        }
                    }
                });
            });

        if trigger_download {
            self.update_state.phase = UpdatePhase::Downloading {
                downloaded: 0,
                total: rel.exe_size,
            };
            crate::updater::spawn_download(rel.clone(), self.update_tx.clone(), ctx.clone());
        }
        if let Some(path) = trigger_apply {
            self.apply_downloaded_update(ctx, path);
        }
        if trigger_open_page {
            let url = if rel.html_url.is_empty() {
                crate::updater::releases_page_url().to_string()
            } else {
                rel.html_url.clone()
            };
            ctx.open_url(egui::OpenUrl::new_tab(url));
        }
        close && !self.update_state.blocks_dismiss()
    }

    /// 停靠式「打樁＋數值面板」雙欄布局：左側＋中間欄（~61%）為無敵二號模擬打樁，右側（~39%）全程保留數值與計算面板
    fn ui_docked_dummy_split_layout(
        &mut self,
        ctx: &egui::Context,
        ui: &mut egui::Ui,
        diff: &BuildDiff,
    ) {
        if self.active_modal == ActiveModal::None && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.close_dummy_dock();
            return;
        }

        let total_w = ui.available_width();
        let total_h = ui.available_height();
        let gap = 8.0_f32;
        let usable_w = (total_w - gap * 2.0 - 16.0).max(660.0);
        let armory_left_w = (usable_w * 0.39).floor();
        let armory_mid_w = (usable_w * 0.22).floor().clamp(190.0, 290.0);
        let dummy_w = (armory_left_w + gap + armory_mid_w)
            .floor()
            .min((total_w * 0.62).floor())
            .max(360.0);
        let right_w = (total_w - dummy_w - gap - 8.0).floor().max(260.0);

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;

            // LEFT (~61%): 停靠式「無敵二號 · 模擬打樁」（完全對齊原軍械庫左＋中欄紅框位置）
            ui.allocate_ui_with_layout(
                egui::vec2(dummy_w, total_h),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_min_width(dummy_w);
                    ui.set_max_width(dummy_w);
                    self.ui_dummy_sim_panel(ctx, ui, dummy_w, total_h);
                },
            );

            ui.add_space(gap);

            // RIGHT (~39%): 全程可見且可互動的「數值與計算面板」（屬性 / 計算 / 條件 / 分析）
            ui.allocate_ui_with_layout(
                egui::vec2(right_w, total_h),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_min_width(right_w);
                    ui.set_max_width(right_w);
                    egui::ScrollArea::both()
                        .id_salt("dummy_right_col_scroll")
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

    /// 停靠式「無敵二號 · 模擬打樁」主面板（含三張官方 DPS 卡、血／魔收支、木樁舞台與即時曲線、三區實戰狀態與疊加監控）
    fn ui_dummy_sim_panel(
        &mut self,
        ctx: &egui::Context,
        ui: &mut egui::Ui,
        panel_w: f32,
        panel_h: f32,
    ) {
        let mut close = false;
        let is_dragon = self.dummy_sim.mode == DummySimMode::Dragon;

        // 無敵二號選用非 Lv.85 時，於背景確保獨立木樁目標快取與最新構築同步（絕不改動主構築）
        if !is_dragon && self.dummy_sim.dummy_level != 85 {
            let cache_hit = matches!(
                &self.dummy_target_result,
                Some((lv, h, _)) if *lv == self.dummy_sim.dummy_level && *h == self.last_calc_hash
            );
            if !cache_hit {
                self.request_dummy_target_recalc(ctx);
            }
        }

        // Pull current calculated DPS stats via Arc (zero deep-clone per frame) & advance simulation
        let diff_arc = Arc::clone(&self.cached_diff);
        let lv85_res = &diff_arc.sandbox_result;
        let lv85_panel_dps = lv85_res.estimated_dps;
        let dummy_override_arc = if !is_dragon && self.dummy_sim.dummy_level != 85 {
            self.dummy_target_result
                .as_ref()
                .filter(|(lv, h, _)| *lv == self.dummy_sim.dummy_level && *h == self.last_calc_hash)
                .map(|(_, _, r)| Arc::clone(r))
        } else {
            None
        };
        let res = dummy_override_arc.as_deref().unwrap_or(lv85_res);
        let b = &res.buckets;
        let panel_dps = res.estimated_dps;

        let lucky_rolls: i8 = if res.sheet.very_lucky_damage {
            3
        } else if res.sheet.lucky_damage {
            2
        } else if res.sheet.lucky_damage_mult < 0.999 {
            -2
        } else {
            1
        };
        // 與主計算機 estimated_dps = avg_hit * dps_effective_speed * hit_count_per_cast 完全對齊
        let effective_hits_per_sec = if res.avg_hit > 1e-9 && panel_dps > 0.0 {
            panel_dps / res.avg_hit
        } else {
            b.effective_speed
        };
        self.dummy_sim.step(
            res.avg_hit,
            effective_hits_per_sec,
            b.crit_factor,
            b.effective_crit_chance_pct,
            b.effective_crit_damage_pct,
            b.double_damage_factor,
            b.double_damage_chance_pct,
            res.sheet.lucky_damage_mult,
            lucky_rolls,
            res.sheet.hit_min_ratio,
            res.sheet.hit_max_ratio,
            &res.sheet.sustain,
            &res.sheet.dynamic_stacks,
            b.base_flat_avg,
            b.total_inc_pct,
        );

        if self.dummy_sim.running || !self.dummy_sim.floating_nums.is_empty() {
            ctx.request_repaint();
        }

        let cycle_avg = self.dummy_sim.cycle_avg_dps();
        let peak_5s = self.dummy_sim.peak_5s_dps();
        let avg_5s = self.dummy_sim.avg_5s_dps();
        // 邪龍預估永遠以 Lv.85 終局基準 DPS 換算（無敵二號低等木樁僅套用即時爬坡／斷藍折減比例，絕不虛胖）
        let est_input_dps = if is_dragon {
            if self.dummy_sim.elapsed_sec >= 1.0 && cycle_avg > 0.0 {
                cycle_avg
            } else {
                lv85_panel_dps
            }
        } else {
            let ramp_sustain_ratio =
                if self.dummy_sim.elapsed_sec >= 1.0 && panel_dps > 1e-9 && cycle_avg > 0.0 {
                    (cycle_avg / panel_dps).clamp(0.0, 5.0)
                } else {
                    1.0
                };
            lv85_panel_dps * ramp_sustain_ratio
        };
        let dragon_est = estimate_dragon_summary(est_input_dps);
        let dragon_prog = dragon_progress_from_total_damage(self.dummy_sim.total_damage);
        let mut switch_to_mode: Option<DummySimMode> = None;

        let outer_frame = egui::Frame::none()
            .fill(egui::Color32::from_rgb(13, 17, 25))
            .stroke(egui::Stroke::new(1.6_f32, BRONZE_BORDER))
            .rounding(egui::Rounding::same(8.0))
            .inner_margin(egui::Margin::same(10.0));

        outer_frame.show(ui, |ui| {
            let inner_w = (panel_w - 28.0).max(320.0);
            let inner_h = (panel_h - 28.0).max(360.0);
            ui.set_min_width(inner_w);
            ui.set_max_width(inner_w);
            ui.set_min_height(inner_h);
            ui.set_max_height(inner_h);

            // 1. Header（全列統一高度 hdr_h、深鐵藍／古銅金風格，左側雙模式切換＋防禦膠囊，右側貼齊面板右緣）
            let hdr_h = (28.0 * self.font_scale.max(1.0)).clamp(28.0, 36.0);
            let right_ctrl_w = (inner_w * 0.34).clamp(160.0, 240.0);
            let left_w = (inner_w - right_ctrl_w - 8.0).max(160.0);
            let (hdr_rect, _) = ui.allocate_exact_size(
                egui::vec2(inner_w, hdr_h),
                egui::Sense::hover(),
            );

            // 左側區：無敵二號 / 首領征伐·邪龍 / 防禦資訊膠囊
            let left_rect = egui::Rect::from_min_size(hdr_rect.min, egui::vec2(left_w, hdr_h));
            {
                let mut left_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(left_rect)
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                );
                left_ui.spacing_mut().item_spacing.x = 6.0;

                let draw_mode_btn = |ui: &mut egui::Ui,
                                     icon: crate::ui_icons::IconKind,
                                     label: &str,
                                     active: bool| {
                    crate::ui_icons::button_fixed_height(
                        ui,
                        icon,
                        label,
                        13.0,
                        scaled_size(ui, 11.8),
                        if active { EMBER_GOLD } else { TEXT_MUTED },
                        if active {
                            egui::Color32::from_rgb(48, 34, 16)
                        } else {
                            egui::Color32::from_rgb(20, 26, 38)
                        },
                        egui::Stroke::new(
                            1.1_f32,
                            if active { EMBER_GOLD } else { STEEL_BORDER },
                        ),
                        egui::Rounding::same(5.0),
                        9.0,
                        hdr_h,
                        true,
                    )
                };
                if draw_mode_btn(&mut left_ui, crate::ui_icons::IconKind::Flame, "無敵二號", !is_dragon)
                    .clicked()
                    && is_dragon
                {
                    switch_to_mode = Some(DummySimMode::Dummy);
                }
                if draw_mode_btn(&mut left_ui, crate::ui_icons::IconKind::Star, "首領征伐·邪龍", is_dragon)
                    .clicked()
                    && !is_dragon
                {
                    switch_to_mode = Some(DummySimMode::Dragon);
                }

                let (cap_lv, _, cap_res, cap_arm) = if is_dragon {
                    dummy_preset_for_level(85)
                } else {
                    dummy_preset_for_level(self.dummy_sim.dummy_level)
                };
                let is_independent_low_lv = !is_dragon && cap_lv != 85;
                let rem_w = left_ui.available_width().max(48.0);
                let cap_font_sz = scaled_size(&left_ui, 10.6);
                pill_badge(
                    &mut left_ui,
                    &format!("Lv.{}·抗{:.0}%·甲{:.0}%", cap_lv, cap_res, cap_arm),
                    cap_font_sz,
                    if is_independent_low_lv { ARCANE_CYAN } else { TEXT_MUTED },
                    egui::Color32::from_rgb(20, 26, 38),
                    egui::Stroke::new(
                        1.1_f32,
                        if is_independent_low_lv { ARCANE_CYAN } else { STEEL_BORDER },
                    ),
                    egui::Rounding::same(5.0),
                    8.0,
                    hdr_h,
                    Some(rem_w),
                )
                .on_hover_text(if is_independent_low_lv {
                    "獨立木樁目標：僅影響本面板打樁傷害，不會改變上方與右側的 Lv.85 終局預估 DPS"
                } else {
                    "已對齊 Lv.85 終局基準（抗性 60% · 護甲減傷 80% · 非物理護甲 48%）"
                });
            }

            // 右側區：精準貼齊面板右緣（關閉鈕＋木樁等級下拉／邪龍首領膠囊）
            let right_rect = egui::Rect::from_min_size(
                egui::pos2(hdr_rect.right() - right_ctrl_w, hdr_rect.top()),
                egui::vec2(right_ctrl_w, hdr_h),
            );
            {
                let mut right_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(right_rect)
                        .layout(egui::Layout::right_to_left(egui::Align::Center)),
                );
                right_ui.spacing_mut().item_spacing.x = 6.0;

                if crate::ui_icons::icon_square_button(
                    &mut right_ui,
                    crate::ui_icons::IconKind::Cross,
                    11.5,
                    hdr_h,
                    TEXT_MUTED,
                    egui::Color32::from_rgb(20, 26, 38),
                    egui::Stroke::new(1.1_f32, STEEL_BORDER),
                    egui::Color32::WHITE,
                    egui::Color32::from_rgb(172, 34, 44),
                    egui::Stroke::new(1.1_f32, egui::Color32::from_rgb(255, 118, 124)),
                    egui::Rounding::same(5.0),
                )
                .on_hover_text("關閉打樁面板 (Esc)")
                .clicked()
                {
                    close = true;
                }

                if is_dragon {
                    let boss_max_w = (right_ctrl_w - hdr_h - 8.0).max(80.0);
                    let boss_font_sz = scaled_size(&right_ui, 11.0);
                    pill_badge(
                        &mut right_ui,
                        "金色浩劫·奧達克",
                        boss_font_sz,
                        EMBER_GOLD,
                        egui::Color32::from_rgb(33, 27, 18),
                        egui::Stroke::new(1.1_f32, BRONZE_BORDER),
                        egui::Rounding::same(5.0),
                        9.0,
                        hdr_h,
                        Some(boss_max_w),
                    );
                } else {
                    let cur_label = format!("Lv.{} 木樁", self.dummy_sim.dummy_level);
                    let combo_w = (right_ctrl_w - hdr_h - 10.0).clamp(96.0, 156.0);
                    let mut selected_preset: Option<(u8, f64, f64)> = None;
                    right_ui.scope(|ui| {
                        let st = ui.style_mut();
                        st.spacing.interact_size.y = hdr_h;
                        st.spacing.button_padding = egui::vec2(8.0, 0.0);
                        st.visuals.widgets.inactive.weak_bg_fill =
                            egui::Color32::from_rgb(20, 26, 38);
                        st.visuals.widgets.inactive.bg_fill =
                            egui::Color32::from_rgb(20, 26, 38);
                        st.visuals.widgets.inactive.bg_stroke =
                            egui::Stroke::new(1.1_f32, STEEL_BORDER);
                        st.visuals.widgets.inactive.rounding = egui::Rounding::same(5.0);
                        st.visuals.widgets.inactive.fg_stroke =
                            egui::Stroke::new(1.0_f32, TEXT_LIGHT);
                        st.visuals.widgets.hovered.weak_bg_fill =
                            egui::Color32::from_rgb(28, 36, 52);
                        st.visuals.widgets.hovered.bg_fill =
                            egui::Color32::from_rgb(28, 36, 52);
                        st.visuals.widgets.hovered.bg_stroke =
                            egui::Stroke::new(1.1_f32, EMBER_GOLD);
                        st.visuals.widgets.hovered.rounding = egui::Rounding::same(5.0);
                        st.visuals.widgets.open.weak_bg_fill =
                            egui::Color32::from_rgb(32, 42, 60);
                        st.visuals.widgets.open.bg_fill =
                            egui::Color32::from_rgb(32, 42, 60);
                        st.visuals.widgets.open.bg_stroke =
                            egui::Stroke::new(1.1_f32, EMBER_GOLD);
                        st.visuals.widgets.open.rounding = egui::Rounding::same(5.0);

                        egui::ComboBox::from_id_salt("dummy_level_selector")
                            .width(combo_w)
                            .selected_text(
                                egui::RichText::new(cur_label)
                                    .size(scaled_size(ui, 11.4))
                                    .color(TEXT_LIGHT),
                            )
                            .show_ui(ui, |ui| {
                                for &(lv, lbl, res_pct, armor_pct) in DUMMY_LEVEL_PRESETS {
                                    let is_sel = self.dummy_sim.dummy_level == lv;
                                    if ui.selectable_label(is_sel, lbl).clicked() {
                                        selected_preset = Some((lv, res_pct, armor_pct));
                                    }
                                }
                            });
                    });
                    if let Some((lv, res_pct, armor_pct)) = selected_preset {
                        self.dummy_sim.dummy_level = lv;
                        self.dummy_target_pending_key = None;
                        self.request_dummy_target_recalc(ctx);
                        self.dummy_sim.reset();
                        self.status_message = if lv == 85 {
                            "已切換無敵二號至 Lv.85 木樁（抗性 60% · 護甲 80%，對齊終局基準）".to_string()
                        } else {
                            format!(
                                "已切換無敵二號至 Lv.{} 木樁（抗性 {:.0}% · 護甲 {:.0}%，獨立計算，不影響上方 Lv.85 預估 DPS）",
                                lv, res_pct, armor_pct
                            )
                        };
                    }
                }
            }

            // 1b. 若右側條件或構築有變更，顯示提示條與一鍵同步按鈕（維持手動 F5 規範）
            if self.calc_pending {
                ui.add_space(4.0);
                egui::Frame::none()
                    .fill(egui::Color32::from_rgba_unmultiplied(185, 118, 24, 38))
                    .stroke(egui::Stroke::new(1.1_f32, EMBER_GOLD))
                    .rounding(egui::Rounding::same(5.0))
                    .inner_margin(egui::Margin::symmetric(8.0, 4.0))
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.colored_label(
                                EMBER_GOLD,
                                egui::RichText::new("● 構築或「條件」已變更，目前打樁仍使用舊快照")
                                    .size(scaled_size(ui, 11.0))
                                    .strong(),
                            );
                            ui.add_space(6.0);
                            if ui
                                .add(
                                    egui::Button::new(
                                        egui::RichText::new("立即同步並重置 (F5)")
                                            .size(scaled_size(ui, 10.8))
                                            .color(egui::Color32::from_rgb(20, 14, 6))
                                            .strong(),
                                    )
                                    .fill(EMBER_GOLD)
                                    .rounding(egui::Rounding::same(4.0)),
                                )
                                .clicked()
                            {
                                self.trigger_recalculate_async(ctx, true);
                                self.dummy_sim.reset();
                            }
                        });
                    });
            }

            ui.add_space(6.0);

            // 2. Top 3 Cards（無敵二號：官方三卡 / 邪龍模式：突破層數＋預估 3 分鐘層數＋實測平均 DPS）
            let card_gap = 8.0_f32;
            let card_w = ((inner_w - card_gap * 2.0) / 3.0).floor().max(110.0);
            let card_h = (66.0 * self.font_scale.max(1.0)).clamp(66.0, 88.0);
            let (cards_row_rect, _) = ui.allocate_exact_size(
                egui::vec2(inner_w, card_h),
                egui::Sense::hover(),
            );
            let cards_spec: [(String, String, egui::Color32, egui::Color32, String); 3] = if is_dragon {
                let final_est_layers = if self.dummy_sim.dragon_finished {
                    dragon_prog.cleared_layers
                } else {
                    dragon_est.layers_180s
                };
                [
                    (
                        "當前突破層數".to_string(),
                        format!("{} 層", format_layer_count(dragon_prog.cleared_layers)),
                        EMBER_ORANGE,
                        EMBER_ORANGE,
                        format!(
                            "總傷 {} · 第{}層 {:.0}%",
                            format_dps_human(self.dummy_sim.total_damage),
                            format_layer_count(dragon_prog.current_layer),
                            dragon_prog.current_layer_progress * 100.0
                        ),
                    ),
                    (
                        if self.dummy_sim.dragon_finished {
                            "3 分鐘最終結算層數".to_string()
                        } else {
                            "預估 3 分鐘最終層數".to_string()
                        },
                        format!("{} 層", format_layer_count(final_est_layers)),
                        EMBER_GOLD,
                        EMBER_GOLD,
                        format!(
                            "30s 約{}層 · +100層需 {}",
                            format_layer_count(dragon_est.layers_30s),
                            format_dps_human(dragon_est.next_100_dps)
                        ),
                    ),
                    (
                        "實測平均 DPS".to_string(),
                        format_dps_human(cycle_avg),
                        ARCANE_CYAN,
                        ARCANE_CYAN,
                        format!("紅字 1s 峰值 {}", format_dps_human(peak_5s)),
                    ),
                ]
            } else {
                [
                    (
                        "週期內平均 DPS".to_string(),
                        format_dps_human(cycle_avg),
                        STEEL_BORDER,
                        TEXT_LIGHT,
                        "總傷害 ÷ 累計時間".to_string(),
                    ),
                    (
                        "5 秒內最高 DPS".to_string(),
                        format_dps_human(peak_5s),
                        EMBER_GOLD,
                        EMBER_GOLD,
                        "近 5 秒單秒峰值".to_string(),
                    ),
                    (
                        "5 秒內平均 DPS".to_string(),
                        format_dps_human(avg_5s),
                        ARCANE_CYAN,
                        ARCANE_CYAN,
                        "近 5 秒滾動平均".to_string(),
                    ),
                ]
            };
            for (idx, (title, val_txt, border_col, val_col, sub)) in cards_spec.iter().enumerate() {
                let x = cards_row_rect.left() + (idx as f32) * (card_w + card_gap);
                let rect = egui::Rect::from_min_size(
                    egui::pos2(x, cards_row_rect.top()),
                    egui::vec2(card_w, card_h),
                );
                let p = ui.painter();
                p.rect_filled(rect, egui::Rounding::same(6.0), egui::Color32::from_rgb(19, 25, 36));
                p.rect_stroke(
                    rect,
                    egui::Rounding::same(6.0),
                    egui::Stroke::new(1.3_f32, *border_col),
                );
                let mut child = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(rect.shrink2(egui::vec2(9.0, 5.5)))
                        .layout(egui::Layout::top_down(egui::Align::Min)),
                );
                child.spacing_mut().item_spacing.y = 1.0;
                child.add(
                    egui::Label::new(
                        egui::RichText::new(title)
                            .size(scaled_size(&child, 11.0))
                            .color(TEXT_MUTED),
                    )
                    .truncate(),
                );
                child.add(
                    egui::Label::new(
                        egui::RichText::new(val_txt)
                            .size(scaled_size(&child, 19.5))
                            .color(*val_col)
                            .strong(),
                    )
                    .truncate(),
                );
                child.add(
                    egui::Label::new(
                        egui::RichText::new(sub)
                            .size(scaled_size(&child, 9.8))
                            .color(TEXT_MUTED),
                    )
                    .truncate(),
                );
            }

            // 2a. 無敵二號專屬：精簡預估邪龍層數摘要列（含一鍵切換邪龍模式）
            if !is_dragon {
                ui.add_space(5.0);
                let strip_resp = egui::Frame::none()
                    .fill(egui::Color32::from_rgb(21, 26, 36))
                    .stroke(egui::Stroke::new(1.0_f32, EMBER_GOLD.gamma_multiply(0.58)))
                    .rounding(egui::Rounding::same(5.0))
                    .inner_margin(egui::Margin::symmetric(8.0, 4.0))
                    .show(ui, |ui| {
                        let strip_w = (inner_w - 18.0).max(300.0);
                        let btn_w = (88.0 * self.font_scale.max(1.0)).clamp(88.0, 128.0);
                        let txt_w = (strip_w - btn_w - 8.0).max(160.0);
                        let row_h = (22.0 * self.font_scale.max(1.0)).clamp(22.0, 30.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            ui.allocate_ui_with_layout(
                                egui::vec2(txt_w, row_h),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.set_max_width(txt_w);
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(format!(
                                                "★ 預估邪龍 3 分鐘：{} 層",
                                                format_layer_count(dragon_est.layers_180s)
                                            ))
                                            .size(scaled_size(ui, 11.4))
                                            .color(EMBER_GOLD)
                                            .strong(),
                                        )
                                        .truncate(),
                                    );
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(format!(
                                                "前 30s 約 {} 層 · +100層需 {}",
                                                format_layer_count(dragon_est.layers_30s),
                                                format_dps_human(dragon_est.next_100_dps)
                                            ))
                                            .size(scaled_size(ui, 10.0))
                                            .color(TEXT_MUTED),
                                        )
                                        .truncate(),
                                    )
                                    .on_hover_text("固定以 Lv.85 終局基準 DPS（含即時資源爬坡／斷藍折減）換算，不受無敵二號低等木樁影響");
                                },
                            );
                            ui.allocate_ui_with_layout(
                                egui::vec2(btn_w, row_h),
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.set_max_width(btn_w);
                                    let sw_btn = egui::Button::new(
                                        egui::RichText::new("邪龍模擬 →")
                                            .size(scaled_size(ui, 10.6))
                                            .color(EMBER_GOLD)
                                            .strong(),
                                    )
                                    .fill(egui::Color32::from_rgb(43, 33, 18))
                                    .stroke(egui::Stroke::new(1.0_f32, EMBER_GOLD.gamma_multiply(0.85)))
                                    .rounding(egui::Rounding::same(4.0));
                                    if ui.add(sw_btn).clicked() {
                                        switch_to_mode = Some(DummySimMode::Dragon);
                                    }
                                },
                            );
                        });
                    })
                    .response;
                strip_resp.on_hover_text(
                    "依每 100 層血量翻倍模型（實測基準：Lv.85 下 25T·180s = 3,750 層）換算；打樁超過 1 秒後自動採實測平均 DPS（含耗藍／疊傷動態）。",
                );
            }

            ui.add_space(6.0);

            // 2b. 耗血 / 萬藍 即時血條與魔條收支監控列
            let sus = &res.sheet.sustain;
            egui::Frame::none()
                .fill(egui::Color32::from_rgb(17, 22, 33))
                .stroke(egui::Stroke::new(
                    1.0_f32,
                    if self.dummy_sim.stall_reason.is_some() && self.dummy_sim.enable_resource_sim {
                        egui::Color32::from_rgb(220, 76, 76)
                    } else {
                        STEEL_DARK
                    },
                ))
                .rounding(egui::Rounding::same(6.0))
                .inner_margin(egui::Margin::symmetric(8.0, 5.0))
                .show(ui, |ui| {
                    let res_inner_w = (inner_w - 18.0).max(320.0);
                    let status_col_w = (res_inner_w * 0.31).clamp(135.0, 210.0);
                    let bar_w = ((res_inner_w - status_col_w - 14.0) * 0.5).floor().max(90.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 7.0;
                        let draw_res_bar = |ui: &mut egui::Ui,
                                            label: &str,
                                            cur: f64,
                                            max_v: f64,
                                            cost_s: f64,
                                            rec_s: f64,
                                            fill_col: egui::Color32| {
                            ui.allocate_ui_with_layout(
                                egui::vec2(bar_w, 30.0),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    ui.set_min_width(bar_w);
                                    ui.set_max_width(bar_w);
                                    let frac = if max_v > 1e-6 {
                                        (cur / max_v).clamp(0.0, 1.0) as f32
                                    } else {
                                        0.0
                                    };
                                    let (rect, _) = ui.allocate_exact_size(
                                        egui::vec2(bar_w, 15.0),
                                        egui::Sense::hover(),
                                    );
                                    let p = ui.painter_at(rect);
                                    p.rect_filled(rect, 3.0, egui::Color32::from_rgb(28, 34, 46));
                                    let fill_rect = egui::Rect::from_min_size(
                                        rect.min,
                                        egui::vec2(rect.width() * frac, rect.height()),
                                    );
                                    p.rect_filled(fill_rect, 3.0, fill_col);
                                    p.text(
                                        rect.center(),
                                        egui::Align2::CENTER_CENTER,
                                        format!("{} {:.0}/{:.0}", label, cur, max_v),
                                        scaled_font(ui, 10.0),
                                        egui::Color32::WHITE,
                                    );
                                    let net = rec_s - cost_s;
                                    let net_col = if net < -0.5 {
                                        egui::Color32::from_rgb(248, 113, 113)
                                    } else {
                                        TEXT_MUTED
                                    };
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(format!(
                                                "耗{:.0} 回{:.0} 淨{:+.0}/s",
                                                cost_s, rec_s, net
                                            ))
                                            .size(scaled_size(ui, 9.6))
                                            .color(net_col),
                                        )
                                        .truncate(),
                                    );
                                },
                            );
                        };

                        draw_res_bar(
                            ui,
                            "生命",
                            self.dummy_sim.current_life,
                            self.dummy_sim.max_unsealed_life,
                            sus.life_cost_per_sec,
                            sus.life_recovery_per_sec,
                            egui::Color32::from_rgb(185, 45, 55),
                        );
                        draw_res_bar(
                            ui,
                            "魔力",
                            self.dummy_sim.current_mana,
                            self.dummy_sim.max_unsealed_mana,
                            sus.mana_cost_per_sec,
                            sus.mana_recovery_per_sec,
                            egui::Color32::from_rgb(42, 110, 205),
                        );
                        ui.allocate_ui_with_layout(
                            egui::vec2(status_col_w, 30.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.set_min_width(status_col_w);
                                ui.set_max_width(status_col_w);
                                let (st_txt, st_col) = if !self.dummy_sim.enable_resource_sim {
                                    ("純理論模式".to_string(), TEXT_MUTED)
                                } else if let Some(ref reason) = self.dummy_sim.stall_reason {
                                    (
                                        format!("⛔ {}中！", reason),
                                        egui::Color32::from_rgb(248, 113, 113),
                                    )
                                } else if sus.sustainable_uptime_pct < 99.0 {
                                    (
                                        sus.status_label.clone(),
                                        egui::Color32::from_rgb(255, 196, 61),
                                    )
                                } else {
                                    (sus.status_label.clone(), GREEN_UP)
                                };
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(st_txt)
                                            .size(scaled_size(ui, 10.5))
                                            .color(st_col)
                                            .strong(),
                                    )
                                    .truncate(),
                                );
                                let uptime_actual = if self.dummy_sim.elapsed_sec > 0.1 {
                                    (1.0 - self.dummy_sim.stalled_sec / self.dummy_sim.elapsed_sec)
                                        .clamp(0.0, 1.0)
                                        * 100.0
                                } else {
                                    100.0
                                };
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(format!(
                                            "輸出率 {:.0}% · 停火 {:.1}s",
                                            uptime_actual, self.dummy_sim.stalled_sec,
                                        ))
                                        .size(scaled_size(ui, 9.6))
                                        .color(TEXT_MUTED),
                                    )
                                    .truncate(),
                                );
                            },
                        );
                    });
                });

            ui.add_space(6.0);

            // 3. Middle Split: Left Live Training Dummy Arena | Right Live DPS Curve
            let mid_h = (inner_h * 0.27).clamp(158.0, 224.0);
            let arena_w = (inner_w * 0.41).floor().max(165.0);
            let chart_w = (inner_w - arena_w - 8.0).floor().max(185.0);

            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;

                // Left: Live Dummy Arena
                ui.allocate_ui_with_layout(
                    egui::vec2(arena_w, mid_h),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.set_min_size(egui::vec2(arena_w, mid_h));
                        ui.set_max_size(egui::vec2(arena_w, mid_h));
                        egui::Frame::none()
                            .fill(egui::Color32::from_rgb(15, 20, 30))
                            .stroke(egui::Stroke::new(1.1_f32, STEEL_DARK))
                            .rounding(egui::Rounding::same(6.0))
                            .inner_margin(egui::Margin::same(8.0))
                            .show(ui, |ui| {
                                let aw = (arena_w - 18.0).max(140.0);
                                let ah = (mid_h - 18.0).max(140.0);
                                ui.set_min_size(egui::vec2(aw, ah));
                                ui.set_max_size(egui::vec2(aw, ah));

                                ui.horizontal(|ui| {
                                    if is_dragon {
                                        let (st_lbl, st_col) = if self.dummy_sim.dragon_finished {
                                            ("★ 3 分鐘結算", EMBER_GOLD)
                                        } else if self.dummy_sim.running {
                                            ("● 征伐中", GREEN_UP)
                                        } else {
                                            ("⏸ 已暫停", TEXT_MUTED)
                                        };
                                        ui.colored_label(
                                            st_col,
                                            egui::RichText::new(st_lbl)
                                                .size(scaled_size(ui, 10.8))
                                                .strong(),
                                        );
                                        let rem = (DRAGON_DURATION_SECS - self.dummy_sim.elapsed_sec).max(0.0);
                                        let r_mins = (rem / 60.0).floor() as u32;
                                        let r_secs = rem % 60.0;
                                        let t_col = if self.dummy_sim.dragon_finished {
                                            EMBER_GOLD
                                        } else if rem <= 10.0 {
                                            egui::Color32::from_rgb(248, 113, 113)
                                        } else {
                                            TEXT_LIGHT
                                        };
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            ui.colored_label(
                                                t_col,
                                                egui::RichText::new(format!("⏱ 剩餘 {:02}:{:04.1}", r_mins, r_secs))
                                                    .size(scaled_size(ui, 11.0))
                                                    .monospace()
                                                    .strong(),
                                            );
                                        });
                                    } else {
                                        let mins = (self.dummy_sim.elapsed_sec / 60.0).floor() as u32;
                                        let secs = self.dummy_sim.elapsed_sec % 60.0;
                                        ui.colored_label(
                                            if self.dummy_sim.running { GREEN_UP } else { TEXT_MUTED },
                                            egui::RichText::new(if self.dummy_sim.running {
                                                "● 打樁中"
                                            } else {
                                                "⏸ 已暫停"
                                            })
                                            .size(scaled_size(ui, 10.8))
                                            .strong(),
                                        );
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            ui.colored_label(
                                                TEXT_LIGHT,
                                                egui::RichText::new(format!("⏱ {:02}:{:04.1}", mins, secs))
                                                    .size(scaled_size(ui, 11.2))
                                                    .monospace()
                                                    .strong(),
                                            );
                                        });
                                    }
                                });

                                let canvas_h = (ah - if is_dragon { 60.0 } else { 42.0 }).max(74.0);
                                let (arena_rect, _) = ui.allocate_exact_size(
                                    egui::vec2(aw, canvas_h),
                                    egui::Sense::hover(),
                                );
                                let p = ui.painter_at(arena_rect);
                                let cx = arena_rect.center().x;
                                let cy = arena_rect.center().y + 2.0;
                                let flash = self.dummy_sim.hit_flash;

                                p.circle_filled(
                                    egui::pos2(cx, cy + 2.0),
                                    (canvas_h * 0.46).min(72.0),
                                    egui::Color32::from_rgba_unmultiplied(
                                        if is_dragon { 242 } else { 235 },
                                        if is_dragon { 158 } else { 125 },
                                        38,
                                        (22.0 + flash * 42.0) as u8,
                                    ),
                                );
                                p.circle_filled(
                                    egui::pos2(cx, cy + 2.0),
                                    (canvas_h * 0.27).min(42.0),
                                    egui::Color32::from_rgba_unmultiplied(
                                        255,
                                        184,
                                        72,
                                        (24.0 + flash * 58.0) as u8,
                                    ),
                                );
                                p.circle_stroke(
                                    egui::pos2(cx, arena_rect.bottom() - 10.0),
                                    (canvas_h * 0.34).min(52.0),
                                    egui::Stroke::new(1.1_f32, BRONZE_BORDER.gamma_multiply(0.32)),
                                );

                                let shake_x = if flash > 0.25 {
                                    let dir = if self.dummy_sim.hit_count % 2 == 0 { 1.0 } else { -1.0 };
                                    dir * 2.8 * flash
                                } else {
                                    0.0
                                };
                                let tint = if flash > 0.4 {
                                    egui::Color32::from_rgb(255, 240, 215)
                                } else {
                                    egui::Color32::WHITE
                                };
                                if is_dragon {
                                    // 動態依內嵌立繪原生寬高比 contain 顯示，完整呈現雙翼且零變形
                                    if let Some(tex) = self.icon_cache.get_or_request(ctx, DRAGON_SPRITE_ICON) {
                                        let ts = tex.size_vec2();
                                        let dragon_aspect = (ts.x / ts.y.max(1.0)).max(0.2);
                                        let max_w = (aw * 0.96).max(80.0);
                                        let max_h = (canvas_h * 0.98).max(60.0);
                                        let (dw, dh) = if max_w / max_h > dragon_aspect {
                                            (max_h * dragon_aspect, max_h)
                                        } else {
                                            (max_w, max_w / dragon_aspect)
                                        };
                                        let sprite_rect = egui::Rect::from_center_size(
                                            egui::pos2(cx + shake_x, cy),
                                            egui::vec2(dw, dh),
                                        );
                                        p.image(
                                            tex.id(),
                                            sprite_rect,
                                            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                                            tint,
                                        );
                                    }
                                } else {
                                    let sprite_side = (canvas_h * 0.90).min(aw * 0.72).max(72.0);
                                    let sprite_rect = egui::Rect::from_center_size(
                                        egui::pos2(cx + shake_x, cy + 2.0),
                                        egui::vec2(sprite_side, sprite_side),
                                    );
                                    if let Some(tex) = self.icon_cache.get_or_request(ctx, DUMMY_SPRITE_ICON) {
                                        p.image(
                                            tex.id(),
                                            sprite_rect,
                                            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                                            tint,
                                        );
                                    }
                                }

                                for f in &self.dummy_sim.floating_nums {
                                    let alpha = (1.0 - (f.age / f.max_age)).clamp(0.0, 1.0);
                                    let scaled_fs = (f.font_size * 0.88).max(11.0);
                                    let half_w = (f.text.chars().count() as f32 * scaled_fs * 0.42)
                                        .clamp(44.0, (arena_rect.width() * 0.46).max(44.0));
                                    let fx = (arena_rect.left() + arena_rect.width() * f.x_norm)
                                        .clamp(arena_rect.left() + half_w, arena_rect.right() - half_w);
                                    let fy = ((cy - 2.0) - f.y_offset * 0.72)
                                        .clamp(arena_rect.top() + 14.0, arena_rect.bottom() - 28.0);
                                    let shadow_col = egui::Color32::from_rgba_unmultiplied(
                                        0,
                                        0,
                                        0,
                                        (210.0 * alpha) as u8,
                                    );
                                    let col = f.color.gamma_multiply(alpha);
                                    let fid = egui::FontId::proportional(scaled_fs);
                                    p.text(
                                        egui::pos2(fx + 1.0, fy + 1.0),
                                        egui::Align2::CENTER_CENTER,
                                        &f.text,
                                        fid.clone(),
                                        shadow_col,
                                    );
                                    p.text(
                                        egui::pos2(fx, fy),
                                        egui::Align2::CENTER_CENTER,
                                        &f.text,
                                        fid,
                                        col,
                                    );
                                }

                                if is_dragon && self.dummy_sim.dragon_finished {
                                    let ban_h = 24.0_f32;
                                    let ban_rect = egui::Rect::from_min_max(
                                        egui::pos2(arena_rect.left() + 6.0, arena_rect.bottom() - ban_h - 4.0),
                                        egui::pos2(arena_rect.right() - 6.0, arena_rect.bottom() - 4.0),
                                    );
                                    p.rect_filled(
                                        ban_rect,
                                        4.0,
                                        egui::Color32::from_rgba_unmultiplied(28, 20, 8, 232),
                                    );
                                    p.rect_stroke(
                                        ban_rect,
                                        4.0,
                                        egui::Stroke::new(1.2_f32, EMBER_GOLD),
                                    );
                                    p.text(
                                        ban_rect.center(),
                                        egui::Align2::CENTER_CENTER,
                                        format!(
                                            "★ 3 分鐘結算 · 最終達成 {} 層",
                                            format_layer_count(dragon_prog.cleared_layers)
                                        ),
                                        scaled_font(ui, 10.8),
                                        EMBER_GOLD,
                                    );
                                }

                                if is_dragon {
                                    let rem_frac = (1.0 - dragon_prog.current_layer_progress).clamp(0.0, 1.0) as f32;
                                    let (hp_rect, _) = ui.allocate_exact_size(
                                        egui::vec2(aw, 15.0),
                                        egui::Sense::hover(),
                                    );
                                    let hp_p = ui.painter_at(hp_rect);
                                    hp_p.rect_filled(hp_rect, 3.0, egui::Color32::from_rgb(28, 34, 46));
                                    let fill_rect = egui::Rect::from_min_size(
                                        hp_rect.min,
                                        egui::vec2(hp_rect.width() * rem_frac, hp_rect.height()),
                                    );
                                    hp_p.rect_filled(
                                        fill_rect,
                                        3.0,
                                        egui::Color32::from_rgb(208, 106, 36),
                                    );
                                    hp_p.rect_stroke(
                                        hp_rect,
                                        3.0,
                                        egui::Stroke::new(0.8_f32, BRONZE_BORDER.gamma_multiply(0.75)),
                                    );
                                    hp_p.text(
                                        hp_rect.center(),
                                        egui::Align2::CENTER_CENTER,
                                        format!(
                                            "第 {} 層血量 · 剩餘 {:.0}%",
                                            format_layer_count(dragon_prog.current_layer),
                                            rem_frac * 100.0
                                        ),
                                        scaled_font(ui, 9.6),
                                        egui::Color32::WHITE,
                                    );
                                }

                                let actual_crit = if self.dummy_sim.hit_count > 0 {
                                    (self.dummy_sim.crit_count as f64 / self.dummy_sim.hit_count as f64) * 100.0
                                } else {
                                    0.0
                                };
                                let actual_dd = if self.dummy_sim.hit_count > 0 {
                                    (self.dummy_sim.double_count as f64 / self.dummy_sim.hit_count as f64) * 100.0
                                } else {
                                    0.0
                                };
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(format!(
                                            "暴擊 {:.1}% · 雙倍 {:.1}% · {} 擊",
                                            actual_crit, actual_dd, self.dummy_sim.hit_count
                                        ))
                                        .size(scaled_size(ui, 10.0))
                                        .color(TEXT_MUTED),
                                    )
                                    .truncate(),
                                );
                            });
                    },
                );

                // Right: Live DPS Line Chart
                ui.allocate_ui_with_layout(
                    egui::vec2(chart_w, mid_h),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.set_min_size(egui::vec2(chart_w, mid_h));
                        ui.set_max_size(egui::vec2(chart_w, mid_h));
                        egui::Frame::none()
                            .fill(egui::Color32::from_rgb(15, 20, 30))
                            .stroke(egui::Stroke::new(1.1_f32, STEEL_DARK))
                            .rounding(egui::Rounding::same(6.0))
                            .inner_margin(egui::Margin::same(8.0))
                            .show(ui, |ui| {
                                let cw = (chart_w - 18.0).max(160.0);
                                let ch = (mid_h - 18.0).max(140.0);
                                ui.set_min_size(egui::vec2(cw, ch));
                                ui.set_max_size(egui::vec2(cw, ch));

                                ui.horizontal(|ui| {
                                    ui.colored_label(
                                        TEXT_LIGHT,
                                        egui::RichText::new(if is_dragon {
                                            "📈 邪龍衝層曲線 (0–180s)"
                                        } else {
                                            "📈 即時 DPS 曲線"
                                        })
                                        .size(scaled_size(ui, 11.2))
                                        .strong(),
                                    );
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        let ref_txt = if is_dragon {
                                            format!("--- 預估 {} 層", format_layer_count(dragon_est.layers_180s))
                                        } else {
                                            format!("--- 穩態 {}", format_dps_human(panel_dps))
                                        };
                                        ui.colored_label(
                                            ARCANE_CYAN,
                                            egui::RichText::new(ref_txt).size(scaled_size(ui, 10.5)),
                                        );
                                    });
                                });

                                let chart_h = (ch - 22.0).max(100.0);
                                let (chart_rect, _) = ui.allocate_exact_size(
                                    egui::vec2(cw, chart_h),
                                    egui::Sense::hover(),
                                );
                                let cp = ui.painter_at(chart_rect);
                                let pad_l = (54.0 * self.font_scale).clamp(54.0, 78.0);
                                let pad_r = 10.0_f32;
                                let pad_t = 10.0_f32;
                                let pad_b = 18.0_f32;
                                let plot = egui::Rect::from_min_max(
                                    egui::pos2(chart_rect.left() + pad_l, chart_rect.top() + pad_t),
                                    egui::pos2(chart_rect.right() - pad_r, chart_rect.bottom() - pad_b),
                                );
                                cp.rect_filled(
                                    plot,
                                    4.0,
                                    egui::Color32::from_rgba_unmultiplied(10, 14, 22, 160),
                                );

                                if is_dragon {
                                    let max_hist_l = self
                                        .dummy_sim
                                        .layer_history
                                        .iter()
                                        .map(|(_, l)| *l)
                                        .fold(0.0_f64, f64::max);
                                    let y_max = (max_hist_l.max(dragon_est.layers_180s as f64) * 1.12)
                                        .max(100.0);

                                    for step in 0..=4 {
                                        let frac = step as f32 / 4.0;
                                        let y = plot.bottom() - frac * plot.height();
                                        cp.line_segment(
                                            [egui::pos2(plot.left(), y), egui::pos2(plot.right(), y)],
                                            egui::Stroke::new(
                                                1.0_f32,
                                                egui::Color32::from_rgba_unmultiplied(120, 140, 170, 38),
                                            ),
                                        );
                                        cp.text(
                                            egui::pos2(plot.left() - 5.0, y),
                                            egui::Align2::RIGHT_CENTER,
                                            format_layer_count((y_max * (frac as f64)).round() as u32),
                                            scaled_font(ui, 9.6),
                                            TEXT_MUTED,
                                        );
                                    }

                                    // 30s 急衝點垂直虛線與 X 軸時間刻度
                                    let x30 = plot.left()
                                        + ((DRAGON_EARLY_BURST_SECS / DRAGON_DURATION_SECS) as f32) * plot.width();
                                    let mut dy = plot.top();
                                    while dy < plot.bottom() {
                                        let seg_end = (dy + 5.0).min(plot.bottom());
                                        cp.line_segment(
                                            [egui::pos2(x30, dy), egui::pos2(x30, seg_end)],
                                            egui::Stroke::new(1.2_f32, EMBER_GOLD.gamma_multiply(0.75)),
                                        );
                                        dy += 9.0;
                                    }
                                    cp.text(
                                        egui::pos2(x30 + 3.0, plot.top() + 2.0),
                                        egui::Align2::LEFT_TOP,
                                        "30s",
                                        scaled_font(ui, 9.2),
                                        EMBER_GOLD,
                                    );
                                    for &sec in &[0.0_f64, 30.0, 60.0, 120.0, 180.0] {
                                        let tx = plot.left() + ((sec / DRAGON_DURATION_SECS) as f32) * plot.width();
                                        let align = if sec < 1.0 {
                                            egui::Align2::LEFT_BOTTOM
                                        } else if sec > 179.0 {
                                            egui::Align2::RIGHT_BOTTOM
                                        } else {
                                            egui::Align2::CENTER_BOTTOM
                                        };
                                        cp.text(
                                            egui::pos2(tx, chart_rect.bottom() - 2.0),
                                            align,
                                            format!("{}s", sec as u32),
                                            scaled_font(ui, 9.2),
                                            if (sec - 30.0).abs() < 0.5 { EMBER_GOLD } else { TEXT_MUTED },
                                        );
                                    }

                                    // 最終預估層數水平虛線
                                    if dragon_est.layers_180s > 0 {
                                        let ref_y = plot.bottom()
                                            - (((dragon_est.layers_180s as f64) / y_max).clamp(0.0, 1.0) as f32)
                                                * plot.height();
                                        let mut dx = plot.left();
                                        while dx < plot.right() {
                                            let seg_end = (dx + 6.0).min(plot.right());
                                            cp.line_segment(
                                                [egui::pos2(dx, ref_y), egui::pos2(seg_end, ref_y)],
                                                egui::Stroke::new(1.3_f32, ARCANE_CYAN.gamma_multiply(0.88)),
                                            );
                                            dx += 11.0;
                                        }
                                    }

                                    if self.dummy_sim.layer_history.len() >= 2 {
                                        let pts: Vec<egui::Pos2> = self
                                            .dummy_sim
                                            .layer_history
                                            .iter()
                                            .map(|(t, l)| {
                                                let x = plot.left()
                                                    + ((t / DRAGON_DURATION_SECS).clamp(0.0, 1.0) as f32)
                                                        * plot.width();
                                                let y = plot.bottom()
                                                    - ((l / y_max).clamp(0.0, 1.0) as f32) * plot.height();
                                                egui::pos2(x, y)
                                            })
                                            .collect();
                                        let fill_col = egui::Color32::from_rgba_unmultiplied(245, 130, 42, 36);
                                        for seg in pts.windows(2) {
                                            cp.add(egui::Shape::convex_polygon(
                                                vec![
                                                    seg[0],
                                                    seg[1],
                                                    egui::pos2(seg[1].x, plot.bottom()),
                                                    egui::pos2(seg[0].x, plot.bottom()),
                                                ],
                                                fill_col,
                                                egui::Stroke::NONE,
                                            ));
                                        }
                                        if let Some(&last_pt) = pts.last() {
                                            cp.add(egui::Shape::line(pts, egui::Stroke::new(2.2_f32, EMBER_ORANGE)));
                                            cp.circle_filled(last_pt, 3.6, EMBER_GOLD);
                                        }
                                    } else {
                                        cp.text(
                                            plot.center(),
                                            egui::Align2::CENTER_CENTER,
                                            "開始征伐以繪製 3 分鐘衝層曲線",
                                            scaled_font(ui, 11.0),
                                            TEXT_MUTED,
                                        );
                                    }
                                } else {
                                    let max_hist = self
                                        .dummy_sim
                                        .dps_history
                                        .iter()
                                        .map(|(_, v)| *v)
                                        .fold(0.0_f64, f64::max);
                                    let y_max = (max_hist.max(panel_dps) * 1.28).max(100.0);

                                    for step in 0..=4 {
                                        let frac = step as f32 / 4.0;
                                        let y = plot.bottom() - frac * plot.height();
                                        cp.line_segment(
                                            [egui::pos2(plot.left(), y), egui::pos2(plot.right(), y)],
                                            egui::Stroke::new(
                                                1.0_f32,
                                                egui::Color32::from_rgba_unmultiplied(120, 140, 170, 38),
                                            ),
                                        );
                                        let tick_val = y_max * (frac as f64);
                                        let tick_str = if tick_val >= 1000.0 && tick_val < 10_000.0 {
                                            format!("{:.1}K", tick_val / 1000.0)
                                        } else {
                                            format_dps_human(tick_val)
                                        };
                                        cp.text(
                                            egui::pos2(plot.left() - 5.0, y),
                                            egui::Align2::RIGHT_CENTER,
                                            tick_str,
                                            scaled_font(ui, 9.8),
                                            TEXT_MUTED,
                                        );
                                    }

                                    if panel_dps > 0.0 {
                                        let ref_y = plot.bottom()
                                            - ((panel_dps / y_max).clamp(0.0, 1.0) as f32) * plot.height();
                                        let mut dx = plot.left();
                                        while dx < plot.right() {
                                            let seg_end = (dx + 6.0).min(plot.right());
                                            cp.line_segment(
                                                [egui::pos2(dx, ref_y), egui::pos2(seg_end, ref_y)],
                                                egui::Stroke::new(1.4_f32, ARCANE_CYAN.gamma_multiply(0.9)),
                                            );
                                            dx += 11.0;
                                        }
                                    }

                                    if self.dummy_sim.dps_history.len() >= 2 {
                                        let t_min = self
                                            .dummy_sim
                                            .dps_history
                                            .front()
                                            .map(|(t, _)| *t)
                                            .unwrap_or(0.0);
                                        let t_max = self
                                            .dummy_sim
                                            .dps_history
                                            .back()
                                            .map(|(t, _)| *t)
                                            .unwrap_or(1.0)
                                            .max(t_min + 5.0);
                                        let span = (t_max - t_min).max(1.0);
                                        let pts: Vec<egui::Pos2> = self
                                            .dummy_sim
                                            .dps_history
                                            .iter()
                                            .map(|(t, v)| {
                                                let x = plot.left()
                                                    + (((t - t_min) / span) as f32) * plot.width();
                                                let y = plot.bottom()
                                                    - ((v / y_max).clamp(0.0, 1.0) as f32) * plot.height();
                                                egui::pos2(x, y)
                                            })
                                            .collect();
                                        let fill_col = egui::Color32::from_rgba_unmultiplied(245, 130, 42, 34);
                                        for seg in pts.windows(2) {
                                            cp.add(egui::Shape::convex_polygon(
                                                vec![
                                                    seg[0],
                                                    seg[1],
                                                    egui::pos2(seg[1].x, plot.bottom()),
                                                    egui::pos2(seg[0].x, plot.bottom()),
                                                ],
                                                fill_col,
                                                egui::Stroke::NONE,
                                            ));
                                        }
                                        if let Some(&last_pt) = pts.last() {
                                            cp.add(egui::Shape::line(pts, egui::Stroke::new(2.2_f32, EMBER_ORANGE)));
                                            cp.circle_filled(last_pt, 3.6, EMBER_GOLD);
                                        }
                                    } else {
                                        cp.text(
                                            plot.center(),
                                            egui::Align2::CENTER_CENTER,
                                            "點擊「開始打樁」即時繪製 DPS 曲線",
                                            scaled_font(ui, 11.2),
                                            TEXT_MUTED,
                                        );
                                    }

                                    cp.text(
                                        egui::pos2(plot.right(), chart_rect.bottom() - 2.0),
                                        egui::Align2::RIGHT_BOTTOM,
                                        format!(
                                            "累計 {:.1}s · 疊傷倍率 ×{:.2}",
                                            self.dummy_sim.elapsed_sec, self.dummy_sim.last_ramp_mult
                                        ),
                                        scaled_font(ui, 9.8),
                                        TEXT_MUTED,
                                    );
                                }
                            });
                    },
                );
            });

            ui.add_space(6.0);

            // 4. ⭐ 新增核心區塊：實戰狀態與疊加監控（可捲動防 1180×720 溢位）
            let monitor_h = (ui.available_height() - 40.0).max(96.0);
            egui::Frame::none()
                .fill(egui::Color32::from_rgb(15, 20, 30))
                .stroke(egui::Stroke::new(1.1_f32, STEEL_BORDER.gamma_multiply(0.85)))
                .rounding(egui::Rounding::same(6.0))
                .inner_margin(egui::Margin::symmetric(9.0, 6.0))
                .show(ui, |ui| {
                    let mw = (inner_w - 20.0).max(320.0);
                    ui.set_min_size(egui::vec2(mw, (monitor_h - 14.0).max(76.0)));
                    ui.set_max_size(egui::vec2(mw, (monitor_h - 14.0).max(76.0)));

                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        ui.colored_label(
                            EMBER_GOLD,
                            egui::RichText::new("◆ 實戰狀態與疊加監控")
                                .size(scaled_size(ui, 11.5))
                                .strong(),
                        );
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new("亮色＝生效中 · 虛線＝未生效／達上限")
                                    .size(scaled_size(ui, 9.8))
                                    .color(TEXT_MUTED),
                            )
                            .truncate(),
                        );
                    });
                    ui.add_space(3.0);

                    egui::ScrollArea::vertical()
                        .id_salt("dummy_status_monitor_scroll")
                        .auto_shrink([false, false])
                        .max_height((monitor_h - 36.0).max(56.0))
                        .show(ui, |ui| {
                            ui.set_max_width((mw - 10.0).max(280.0));
                            self.ui_dummy_status_monitor_body(ui, &res, (mw - 14.0).max(260.0));
                        });
                });

            ui.add_space(6.0);

            // 5. Bottom Control Bar（wrapped 防最小視窗/大字體溢位）
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(6.0, 4.0);
                let toggle_txt = if is_dragon && self.dummy_sim.dragon_finished {
                    "↺ 重新征伐"
                } else if self.dummy_sim.running {
                    "⏸ 暫停"
                } else if is_dragon {
                    "▶ 開始征伐"
                } else {
                    "▶ 開始打樁"
                };
                let toggle_btn = egui::Button::new(
                    egui::RichText::new(toggle_txt)
                        .size(scaled_size(ui, 12.0))
                        .color(TEXT_LIGHT)
                        .strong(),
                )
                .fill(if self.dummy_sim.running {
                    egui::Color32::from_rgb(76, 52, 24)
                } else {
                    egui::Color32::from_rgb(24, 96, 62)
                })
                .stroke(egui::Stroke::new(
                    1.3_f32,
                    if self.dummy_sim.running { EMBER_GOLD } else { GREEN_UP },
                ))
                .rounding(egui::Rounding::same(5.0));
                if ui.add(toggle_btn).clicked() {
                    if is_dragon && self.dummy_sim.dragon_finished {
                        self.dummy_sim.running = true;
                        self.dummy_sim.reset();
                        self.dummy_sim.last_frame_time = Some(Instant::now());
                    } else {
                        self.dummy_sim.running = !self.dummy_sim.running;
                        self.dummy_sim.last_frame_time = if self.dummy_sim.running {
                            Some(Instant::now())
                        } else {
                            None
                        };
                    }
                }
                ui.checkbox(&mut self.dummy_sim.enable_resource_sim, "耗血/耗藍實戰模擬");
                if ui
                    .button(if is_dragon { "↺ 重置邪龍" } else { "↺ 重置木樁" })
                    .clicked()
                {
                    self.dummy_sim.reset();
                }
                ui.separator();
                ui.colored_label(TEXT_MUTED, "倍速:");
                let speed_choices: &[(f32, &str)] = if is_dragon {
                    &[(1.0, "1x"), (5.0, "5x"), (10.0, "10x"), (30.0, "30x")]
                } else {
                    &[(1.0, "1x"), (5.0, "5x")]
                };
                for &(mult, lbl) in speed_choices {
                    let selected = (self.dummy_sim.speed_mult - mult).abs() < 0.01;
                    if ui.selectable_label(selected, lbl).clicked() {
                        self.dummy_sim.speed_mult = mult;
                    }
                }
            });
        });

        if let Some(target_mode) = switch_to_mode {
            self.switch_dummy_mode(ctx, target_mode);
        }
        if close {
            self.close_dummy_dock();
        }
    }

    /// 繪製實戰狀態徽章（亮色 vs 低飽和灰底虛線；直接以 galley + painter 配置，避免 horizontal_wrapped 內 Frame 繼承橫向排版破版）
    fn draw_dummy_status_badge(
        ui: &mut egui::Ui,
        text: &str,
        active: bool,
        accent: egui::Color32,
        tooltip: &str,
    ) {
        let fill = if active {
            accent.gamma_multiply(0.18)
        } else {
            egui::Color32::from_rgb(21, 25, 34)
        };
        let text_col = if active { TEXT_LIGHT } else { TEXT_MUTED };
        let stroke_col = if active {
            accent
        } else {
            STEEL_BORDER.gamma_multiply(0.65)
        };
        let font_id = scaled_font(ui, 10.3);
        let galley = ui.painter().layout_no_wrap(text.to_string(), font_id, text_col);
        let pad = egui::vec2(6.0, 2.5);
        let desired = galley.size() + pad * 2.0;
        let (rect, resp) = ui.allocate_exact_size(desired, egui::Sense::hover());
        let p = ui.painter();
        p.rect_filled(rect, egui::Rounding::same(4.0), fill);
        if active {
            p.rect_stroke(
                rect,
                egui::Rounding::same(4.0),
                egui::Stroke::new(1.0_f32, stroke_col),
            );
        } else {
            let stroke = egui::Stroke::new(1.0_f32, stroke_col);
            let mut x = rect.left() + 2.0;
            while x < rect.right() - 2.0 {
                let x2 = (x + 4.0).min(rect.right() - 2.0);
                p.line_segment([egui::pos2(x, rect.top()), egui::pos2(x2, rect.top())], stroke);
                p.line_segment([egui::pos2(x, rect.bottom()), egui::pos2(x2, rect.bottom())], stroke);
                x += 7.0;
            }
            let mut y = rect.top() + 2.0;
            while y < rect.bottom() - 2.0 {
                let y2 = (y + 4.0).min(rect.bottom() - 2.0);
                p.line_segment([egui::pos2(rect.left(), y), egui::pos2(rect.left(), y2)], stroke);
                p.line_segment([egui::pos2(rect.right(), y), egui::pos2(rect.right(), y2)], stroke);
                y += 7.0;
            }
        }
        p.galley(rect.min + pad, galley, text_col);
        if !tooltip.is_empty() {
            resp.on_hover_text(tooltip);
        }
    }

    /// 實戰狀態與疊加監控三區內容：① 狀態與詛咒徽章 / ② 激發與防護觸發覆蓋率 / ③ 近 4 秒動態疊加進度條
    fn ui_dummy_status_monitor_body(
        &self,
        ui: &mut egui::Ui,
        res: &crate::calculator::DpsResult,
        content_w: f32,
    ) {
        let sh = &res.sheet;

        // ① 生效狀態與詛咒
        ui.colored_label(
            TEXT_MUTED,
            egui::RichText::new("① 生效狀態與詛咒").size(scaled_size(ui, 10.5)).strong(),
        );
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(5.0, 4.0);

            // 詛咒清單 + 上限／被擠掉提示
            let curse_sys = &sh.curse_system;
            let curse_active_cnt = curse_sys.active_curses.len();
            if curse_active_cnt == 0 {
                Self::draw_dummy_status_badge(
                    ui,
                    &format!("未生效詛咒 0/{}", curse_sys.max_curses.max(1)),
                    false,
                    egui::Color32::from_rgb(176, 118, 255),
                    "目前構築未檢測到自動／光環／主動詛咒來源。",
                );
            } else {
                for c in &curse_sys.active_curses {
                    let tip = format!(
                        "{}（Lv.{} · {}）\n來源：{}\n敵人額外承受傷害：+{:.1}%",
                        c.kind.label_zh(),
                        c.effective_level,
                        if c.is_aura { "光環" } else { "觸發/主動" },
                        c.source_note,
                        c.taken_pct
                    );
                    Self::draw_dummy_status_badge(
                        ui,
                        &format!("詛咒：{} +{:.0}%", c.kind.label_zh(), c.taken_pct),
                        true,
                        egui::Color32::from_rgb(176, 118, 255),
                        &tip,
                    );
                }
                if curse_active_cnt >= curse_sys.max_curses.max(1) {
                    Self::draw_dummy_status_badge(
                        ui,
                        &format!("詛咒上限 {}/{}", curse_active_cnt, curse_sys.max_curses.max(1)),
                        false,
                        STEEL_BORDER,
                        "已達目前構築的敵人詛咒數量上限，額外詛咒將無法同時生效。",
                    );
                }
            }
            for dc in &curse_sys.dropped_curses {
                Self::draw_dummy_status_badge(
                    ui,
                    &format!("被截斷：{}", dc.kind.label_zh()),
                    false,
                    egui::Color32::from_rgb(220, 120, 80),
                    &format!(
                        "{}（Lv.{}）\n原因：{}\n來源：{}",
                        dc.kind.label_zh(),
                        dc.effective_level,
                        dc.dropped_reason.as_deref().unwrap_or("超出詛咒上限"),
                        dc.source_note
                    ),
                );
            }

            // 三大祝福
            let bless = &sh.blessing_system;
            for (name, st, col) in [
                ("聚能祝福", &bless.focus, egui::Color32::from_rgb(90, 168, 255)),
                ("靈動祝福", &bless.agility, egui::Color32::from_rgb(74, 210, 148)),
                ("堅韌祝福", &bless.tenacity, egui::Color32::from_rgb(235, 168, 72)),
            ] {
                let active = st.has_source && st.active_stacks > 0;
                let tip = if !st.has_source {
                    format!("目前構築未檢測到「{}」來源。", name)
                } else {
                    format!("{}：目前 {}/{} 層", name, st.active_stacks, st.max_stacks)
                };
                Self::draw_dummy_status_badge(
                    ui,
                    &format!("{} {}/{}", name, st.active_stacks, st.max_stacks),
                    active,
                    col,
                    &tip,
                );
            }

            // 戰意
            let fv = &sh.fervor_system;
            let fv_active = fv.active();
            let fv_tip = if !fv.has_source {
                "目前構築未檢測到戰意值產出手段。".to_string()
            } else {
                format!("戰意值 {:.0} · 戰意效果 {:+.0}%", fv.rating, fv.effect_pct)
            };
            Self::draw_dummy_status_badge(
                ui,
                &format!("戰意 {:.0}", fv.rating),
                fv_active,
                egui::Color32::from_rgb(255, 128, 86),
                &fv_tip,
            );

            // 攻擊激進 / 法術激進 / 迅捷
            let bf = &sh.buffs_system;
            for (name, st, col) in [
                ("攻擊激進", &bf.attack_aggression, EMBER_ORANGE),
                ("法術激進", &bf.spell_aggression, egui::Color32::from_rgb(138, 178, 255)),
                ("迅捷", &bf.quickness, ARCANE_CYAN),
            ] {
                let tip = if st.active {
                    format!("{} 已生效（效果 {:+.0}%）\n{}", name, st.effect_pct, st.source_notes.join(" / "))
                } else if !st.pending_conditional_notes.is_empty() {
                    format!("{} 有條件來源但未滿足：\n{}", name, st.pending_conditional_notes.join("\n"))
                } else {
                    format!("目前構築未檢測到「{}」來源。", name)
                };
                let label = if st.active && st.effect_pct.abs() > 0.1 {
                    format!("{} {:+.0}%", name, st.effect_pct)
                } else {
                    name.to_string()
                };
                Self::draw_dummy_status_badge(ui, &label, st.active, col, &tip);
            }

            // 冰結 / 冰封
            Self::draw_dummy_status_badge(
                ui,
                &format!("冰結 +{:.0}% 冰承", sh.frostbite_cold_taken_pct),
                sh.frostbite_active,
                egui::Color32::from_rgb(104, 210, 255),
                &format!(
                    "冰結值 {:.0} / 上限 {:.0}（效果 {:+.0}%）",
                    sh.frostbite_rating, sh.frostbite_hard_cap, sh.frostbite_effect_pct
                ),
            );
            if sh.freeze_active {
                Self::draw_dummy_status_badge(
                    ui,
                    "冰封 · 生效",
                    true,
                    egui::Color32::from_rgb(160, 232, 255),
                    "目標目前處於冰封狀態。",
                );
            }
        });

        ui.add_space(6.0);

        // ② 激發／防護技能觸發與覆蓋率
        ui.colored_label(
            TEXT_MUTED,
            egui::RichText::new(format!(
                "② 激發／防護觸發與覆蓋率（主動激發 {} · 防護 {} · 詛咒 {}）",
                sh.active_empower_skill_count,
                sh.active_defensive_skill_count,
                sh.active_curse_skill_count
            ))
            .size(scaled_size(ui, 10.5))
            .strong(),
        );
        ui.add_space(2.0);
        if sh.empower_triggers.is_empty() {
            Self::draw_dummy_status_badge(
                ui,
                "未檢測到激發／防護觸發來源（主動激發 ×0）",
                false,
                STEEL_BORDER,
                "裝備「前人未抵之境」（武仙座星耀／盾牌座星耀）或啟用主動激發／防護技能後，將於此顯示觸發等級與覆蓋率。",
            );
        } else {
            let gap = 6.0_f32;
            let card_w = ((content_w - gap - 6.0) * 0.5).floor().max(120.0);
            for chunk in sh.empower_triggers.chunks(2) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for trig in chunk {
                        let up_col = if !trig.active {
                            TEXT_MUTED
                        } else if trig.uptime_pct >= 99.5 {
                            GREEN_UP
                        } else {
                            EMBER_GOLD
                        };
                        let border_col = if trig.active {
                            up_col.gamma_multiply(0.65)
                        } else {
                            STEEL_DARK
                        };
                        ui.allocate_ui_with_layout(
                            egui::vec2(card_w, 36.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.set_min_width(card_w);
                                ui.set_max_width(card_w);
                                let resp = egui::Frame::none()
                                    .fill(up_col.gamma_multiply(0.08))
                                    .stroke(egui::Stroke::new(1.0_f32, border_col))
                                    .rounding(egui::Rounding::same(4.0))
                                    .inner_margin(egui::Margin::symmetric(6.0, 3.0))
                                    .show(ui, |ui| {
                                        let ciw = (card_w - 16.0).max(96.0);
                                        ui.set_min_width(ciw);
                                        ui.set_max_width(ciw);
                                        let badge_w = 56.0_f32.min(ciw * 0.36);
                                        let name_w = (ciw - badge_w - 4.0).max(48.0);
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 4.0;
                                            ui.allocate_ui_with_layout(
                                                egui::vec2(name_w, 15.0),
                                                egui::Layout::left_to_right(egui::Align::Center),
                                                |ui| {
                                                    ui.set_max_width(name_w);
                                                    ui.add(
                                                        egui::Label::new(
                                                            egui::RichText::new(format!(
                                                                "{}：{} Lv.{}",
                                                                trig.source, trig.name, trig.level
                                                            ))
                                                            .size(scaled_size(ui, 10.0))
                                                            .color(TEXT_LIGHT)
                                                            .strong(),
                                                        )
                                                        .truncate(),
                                                    );
                                                },
                                            );
                                            ui.allocate_ui_with_layout(
                                                egui::vec2(badge_w, 15.0),
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    ui.set_max_width(badge_w);
                                                    let lbl = if trig.uptime_pct >= 99.5 {
                                                        "100%".to_string()
                                                    } else {
                                                        format!("{:.0}%", trig.uptime_pct)
                                                    };
                                                    ui.colored_label(
                                                        up_col,
                                                        egui::RichText::new(lbl)
                                                            .size(scaled_size(ui, 9.8))
                                                            .monospace()
                                                            .strong(),
                                                    );
                                                },
                                            );
                                        });
                                        ui.add(
                                            egui::Label::new(
                                                egui::RichText::new(&trig.effect_summary)
                                                    .size(scaled_size(ui, 9.5))
                                                    .color(TEXT_MUTED),
                                            )
                                            .truncate(),
                                        );
                                    })
                                    .response;
                                let tip = if let Some(ref reason) = trig.inactive_reason {
                                    format!("{}：{}（未生效：{reason}）", trig.source, trig.name)
                                } else {
                                    format!(
                                        "{}：{} Lv.{}\n覆蓋率：{:.0}%\n效果：{}",
                                        trig.source, trig.name, trig.level, trig.uptime_pct, trig.effect_summary
                                    )
                                };
                                resp.on_hover_text(tip);
                            },
                        );
                    }
                });
                ui.add_space(3.0);
            }
        }

        ui.add_space(6.0);

        // ③ 動態疊加進度條（近 4 秒真實消耗視窗）
        let (actual_4s_m, actual_4s_l) = self.dummy_sim.recent_spend_in_window(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(8.0, 2.0);
            ui.colored_label(
                TEXT_MUTED,
                egui::RichText::new("③ 動態疊加進度（近 4 秒真實消耗視窗）")
                    .size(scaled_size(ui, 10.5))
                    .strong(),
            );
            ui.colored_label(
                ARCANE_CYAN,
                egui::RichText::new(format!(
                    "耗藍 {:.0}/{:.0} · 耗血 {:.0}/{:.0}",
                    actual_4s_m, sh.recent_4s_mana_spent, actual_4s_l, sh.recent_4s_life_spent
                ))
                .size(scaled_size(ui, 9.8))
                .monospace(),
            );
        });
        ui.add_space(2.0);

        if sh.dynamic_stacks.is_empty() {
            Self::draw_dummy_status_badge(
                ui,
                "目前未檢測到「最近 X 秒耗藍／耗血」疊傷詞條",
                false,
                STEEL_BORDER,
                "裝備冰川魔盾、暴君的鐵腕、生息代償等消耗疊傷詞條後，將於此即時顯示近 4 秒實耗進度與是否達上限。",
            );
        } else {
            let row_outer_w = (content_w - 6.0).max(200.0);
            for ds in &sh.dynamic_stacks {
                let (actual_spent, cur_stacks, ratio) = self.dummy_sim.eval_dynamic_stack(ds);
                let is_uncapped = ds.stack_cap.is_none() && ds.value_cap.is_none();
                let bar_col = if ds.resource == "life" {
                    egui::Color32::from_rgb(218, 76, 84)
                } else if cur_stacks <= 0.0 {
                    STEEL_BORDER
                } else if ratio >= 0.99 {
                    if is_uncapped { ARCANE_CYAN } else { EMBER_GOLD }
                } else {
                    egui::Color32::from_rgb(76, 178, 255)
                };

                let tag = if let Some(cap) = ds.stack_cap {
                    format!("上限 {:.0} 層", cap)
                } else if let Some(vcap) = ds.value_cap {
                    format!("數值上限 {:.0}%", vcap.abs())
                } else {
                    "無上限".to_string()
                };
                let status_rhs = if ds.steady_stacks <= 0.0 && cur_stacks <= 0.0 {
                    "0 層".to_string()
                } else if is_uncapped {
                    format!("{:.0}/{:.0}層({:.0}%)", cur_stacks, ds.steady_stacks, ratio * 100.0)
                } else {
                    format!(
                        "{:.0}/{:.0}層({:.0}%)",
                        cur_stacks,
                        ds.stack_cap.unwrap_or(ds.steady_stacks).max(1.0),
                        (ratio * 100.0).min(100.0)
                    )
                };

                let row_resp = egui::Frame::none()
                    .fill(egui::Color32::from_rgb(20, 26, 38))
                    .stroke(egui::Stroke::new(0.8_f32, STEEL_DARK))
                    .rounding(egui::Rounding::same(4.0))
                    .inner_margin(egui::Margin::symmetric(6.0, 4.0))
                    .show(ui, |ui| {
                        let riw = (row_outer_w - 14.0).max(180.0);
                        ui.set_min_width(riw);
                        ui.set_max_width(riw);
                        let rhs_w = 112.0_f32.min(riw * 0.42);
                        let lhs_w = (riw - rhs_w - 6.0).max(60.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            ui.allocate_ui_with_layout(
                                egui::vec2(lhs_w, 15.0),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.set_max_width(lhs_w);
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(format!("{} [{}]", ds.source, tag))
                                                .size(scaled_size(ui, 10.0))
                                                .color(if is_uncapped { ARCANE_CYAN } else { EMBER_GOLD })
                                                .strong(),
                                        )
                                        .truncate(),
                                    );
                                },
                            );
                            ui.allocate_ui_with_layout(
                                egui::vec2(rhs_w, 15.0),
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.set_max_width(rhs_w);
                                    ui.colored_label(
                                        TEXT_LIGHT,
                                        egui::RichText::new(status_rhs)
                                            .size(scaled_size(ui, 9.6))
                                            .monospace(),
                                    );
                                },
                            );
                        });
                        let (bar_rect, _) = ui.allocate_exact_size(
                            egui::vec2(riw, 8.0),
                            egui::Sense::hover(),
                        );
                        let p = ui.painter_at(bar_rect);
                        p.rect_filled(bar_rect, 3.0, egui::Color32::from_rgb(28, 34, 46));
                        let fill_frac = ratio.clamp(0.0, 1.0) as f32;
                        p.rect_filled(
                            egui::Rect::from_min_size(
                                bar_rect.min,
                                egui::vec2(bar_rect.width() * fill_frac, bar_rect.height()),
                            ),
                            3.0,
                            bar_col,
                        );
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(format!(
                                    "穩態：{} · 實耗 {:.0}/{:.0}（近 {:.0}s）",
                                    ds.steady_value_summary,
                                    actual_spent,
                                    ds.steady_spent_abs,
                                    ds.window_secs
                                ))
                                .size(scaled_size(ui, 9.4))
                                .color(TEXT_MUTED),
                            )
                            .truncate(),
                        );
                    })
                    .response;

                let tip = format!(
                    "來源：{}\n原詞條：{}\n近 {:.0}s 實耗：{:.0} / 回魔穩態估算：{:.0}\n目前層數：{:.0}（穩態 {:.0} 層）\n穩態總增益：{}\n上限說明：{}",
                    ds.source,
                    ds.rule_text,
                    ds.window_secs,
                    actual_spent,
                    ds.steady_spent_abs,
                    cur_stacks,
                    ds.steady_stacks,
                    ds.steady_value_summary,
                    if is_uncapped {
                        "無層數上限（分母取目前配裝回魔穩態上限，爆發期可短暫超過 100%）"
                    } else if ds.has_value_cap_hit {
                        "已達該詞條的數值／層數上限"
                    } else {
                        "有上限（受目前消耗速率或層數上限限制）"
                    }
                );
                row_resp.on_hover_text(tip);
                ui.add_space(3.0);
            }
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

    /// 獨立分頁：91TOB 風格天賦系統（六神＋24 進階職業＋核心天賦＋異度稜鏡＋逆像）
    fn ui_talents_page(&mut self, ui: &mut egui::Ui) {
        if show_talent_page(
            ui,
            &mut self.sandbox_bd.talent_board,
            &mut self.talent_ui,
            &mut self.icon_cache,
        ) {
            self.status_message = "已更新天賦配置（點擊「計算面板傷害」或按 F5 更新 DPS）".into();
        }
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
                let mut llm_dirty = false;
                let provider = self.llm_config.provider;
                let is_ready = self.llm_config.is_connected();

                // Header + Live Connection Status Badge
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(
                        ARCANE_CYAN,
                        egui::RichText::new("◈ AI 模型連線與 API Key 設定").strong(),
                    );
                    let (badge_text, badge_color) = match &self.llm_test_status {
                        Some(Ok(_)) => ("● 已驗證可用", GREEN_UP),
                        Some(Err(_)) => ("● 連線驗證失敗", RED_DOWN),
                        None if is_ready => ("● 已填寫（建議點測試連線）", EMBER_GOLD),
                        None => ("● 尚未設定 API Key", TEXT_MUTED),
                    };
                    ui.colored_label(badge_color, egui::RichText::new(badge_text).small().strong());
                });

                ui.add_space(6.0);

                // Clear User Explanation Box (Web Subscription vs API Key & Dual Mode!)
                egui::Frame::none()
                    .fill(egui::Color32::from_rgb(18, 28, 42))
                    .stroke(egui::Stroke::new(1.0_f32, BRONZE_BORDER.gamma_multiply(0.85)))
                    .rounding(egui::Rounding::same(6.0))
                    .inner_margin(egui::Margin::same(8.0))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.colored_label(
                            EMBER_GOLD,
                            egui::RichText::new("💡 使用前必看：API Key 與網頁版訂閱差異").small().strong(),
                        );
                        ui.add_space(2.0);
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(
                                    "• 網頁月費訂閱（ChatGPT Plus / Claude Pro / Gemini 進階版）與開發者 API Key 是分開計費的，無法直接把月費帳號當 API Key 使用。\n\
                                     • 【解鎖範圍】此連線設定僅影響右側「分析」頁的軟體內直連 AI 診斷（上方「免 API Key 一鍵複製提示詞」隨時可用）。\n\
                                     • 【免費直連推薦】選下方「Gemini」，用一般 Google 帳號到 AI Studio 即可免費領取 API Key（免綁卡），或安裝本機「Ollama」完全免費離線跑。\n\
                                     • 【隱私安全】你的 API Key 僅儲存在本機電腦，不會上傳到任何第三方伺服器；匯出 BD 檔案時也不會包含金鑰。",
                                )
                                .small()
                                .color(TEXT_LIGHT),
                            )
                            .wrap(),
                        );
                    });

                ui.add_space(10.0);

                // Step 1: Provider Selection
                ui.colored_label(
                    TEXT_LIGHT,
                    egui::RichText::new("1. 選擇 AI 服務商").strong(),
                );
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    for &kind in LlmProviderKind::ALL {
                        let selected = self.llm_config.provider == kind;
                        if ui.selectable_label(selected, kind.label()).clicked() && !selected {
                            self.llm_config.provider = kind;
                            self.llm_config.base_url = kind.default_base_url().to_string();
                            self.llm_config.model = kind.default_model().to_string();
                            self.llm_test_status = None;
                            self.live_detected_models.clear();
                            self.live_models_status.clear();
                            self.live_models_search.clear();
                            llm_dirty = true;
                        }
                    }
                });
                ui.add_space(4.0);
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(self.llm_config.provider.provider_guide_note())
                            .small()
                            .color(TEXT_MUTED),
                    )
                    .wrap(),
                );

                ui.add_space(10.0);

                // Step 2: Model Selection (Preset Dropdown + Custom Model ID + Ollama Auto-Detect)
                let cur_provider = self.llm_config.provider;
                ui.colored_label(
                    TEXT_LIGHT,
                    egui::RichText::new("2. 選擇 AI 模型").strong(),
                );
                ui.add_space(4.0);

                let presets = cur_provider.model_presets();
                let current_preset_label = presets
                    .iter()
                    .find(|p| p.id.eq_ignore_ascii_case(self.llm_config.model.trim()))
                    .map(|p| format!("{} ({})", p.display_name, p.id))
                    .unwrap_or_else(|| format!("✏ 自訂模型: {}", self.llm_config.model));

                let combo_w = (ui.available_width() - 16.0).clamp(180.0, 520.0);
                egui::ComboBox::from_id_salt("llm_model_preset_combo")
                    .width(combo_w)
                    .selected_text(current_preset_label)
                    .show_ui(ui, |ui| {
                        for preset in presets {
                            let label = format!("{}  —  {}", preset.display_name, preset.note);
                            let is_cur = self.llm_config.model.eq_ignore_ascii_case(preset.id);
                            if ui.selectable_label(is_cur, label).clicked() {
                                self.llm_config.model = preset.id.to_string();
                                self.llm_test_status = None;
                                llm_dirty = true;
                            }
                        }
                    });

                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label("自訂 Model ID:");
                    let edit_w = (ui.available_width() - 120.0).clamp(150.0, 380.0);
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut self.llm_config.model)
                                .desired_width(edit_w)
                                .hint_text("可手動輸入任意新模型代號"),
                        )
                        .changed()
                    {
                        self.llm_test_status = None;
                        llm_dirty = true;
                    }
                });

                // Universal live model discovery (Gemini / OpenAI / Anthropic / DeepSeek / OpenRouter / Custom / Ollama)
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    let btn_text = if self.live_models_loading {
                        "⏳ 正在即時查詢官方模型清單..."
                    } else if cur_provider == LlmProviderKind::Ollama {
                        "🔍 偵測本機已安裝模型"
                    } else {
                        "🔄 從官方 API 即時拉取最新可用模型"
                    };
                    if ui
                        .add_enabled(!self.live_models_loading, egui::Button::new(btn_text))
                        .clicked()
                    {
                        self.live_models_loading = true;
                        self.live_models_status = format!(
                            "正在向 {} 查詢最新可用模型清單...",
                            cur_provider.short_label()
                        );
                        let cfg = self.llm_config.clone();
                        let tx = self.live_models_tx.clone();
                        let ctx_clone = ui.ctx().clone();
                        std::thread::spawn(move || {
                            let res = fetch_available_models(&cfg);
                            let _ = tx.send(res);
                            ctx_clone.request_repaint();
                        });
                    }
                    if !self.live_models_status.is_empty() {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(&self.live_models_status)
                                    .small()
                                    .color(TEXT_MUTED),
                            )
                            .wrap(),
                        );
                    }
                });

                if !self.live_detected_models.is_empty() {
                    ui.add_space(4.0);
                    egui::Frame::none()
                        .fill(BG_INNER_CARD)
                        .stroke(egui::Stroke::new(1.0_f32, STEEL_DARK))
                        .rounding(egui::Rounding::same(5.0))
                        .inner_margin(egui::Margin::same(6.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            if self.live_detected_models.len() > 8 {
                                ui.horizontal_wrapped(|ui| {
                                    ui.weak("篩選模型:");
                                    let sw = (ui.available_width() - 90.0).clamp(120.0, 260.0);
                                    ui.add(
                                        egui::TextEdit::singleline(&mut self.live_models_search)
                                            .desired_width(sw)
                                            .hint_text("輸入關鍵字如 flash / gpt-6 / claude / deepseek"),
                                    );
                                });
                                ui.add_space(4.0);
                            }
                            let q = self.live_models_search.trim().to_ascii_lowercase();
                            let filtered: Vec<String> = self
                                .live_detected_models
                                .iter()
                                .filter(|m| q.is_empty() || m.to_ascii_lowercase().contains(&q))
                                .cloned()
                                .collect();
                            let total_matched = filtered.len();
                            let limit = 24usize;
                            ui.horizontal_wrapped(|ui| {
                                for m in filtered.iter().take(limit) {
                                    let active = self.llm_config.model == *m;
                                    if ui.selectable_label(active, m).clicked() {
                                        self.llm_config.model = m.clone();
                                        self.llm_test_status = None;
                                        llm_dirty = true;
                                    }
                                }
                            });
                            if total_matched > limit {
                                ui.colored_label(
                                    TEXT_MUTED,
                                    egui::RichText::new(format!(
                                        "僅顯示前 {} / {} 個模型，請輸入關鍵字縮小範圍。",
                                        limit, total_matched
                                    ))
                                    .small(),
                                );
                            }
                        });
                }

                ui.add_space(10.0);

                // Step 3: API Key Input (with Show/Hide, Paste, Clear, Official Link)
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(
                        TEXT_LIGHT,
                        egui::RichText::new(if cur_provider.requires_api_key() {
                            "3. 填入 API Key"
                        } else {
                            "3. API Key（本機 Ollama 免填）"
                        })
                        .strong(),
                    );
                    if let Some(url) = cur_provider.api_key_url() {
                        if ui
                            .link(egui::RichText::new(cur_provider.api_key_url_label()).small())
                            .clicked()
                        {
                            ui.ctx().open_url(egui::OpenUrl::new_tab(url));
                        }
                    }
                });
                ui.add_space(4.0);

                let key_w = (ui.available_width() - 16.0).clamp(180.0, 560.0);
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut self.llm_config.api_key)
                            .password(!self.show_api_key)
                            .desired_width(key_w)
                            .hint_text(cur_provider.api_key_placeholder()),
                    )
                    .changed()
                {
                    self.llm_test_status = None;
                    llm_dirty = true;
                }
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    let eye_lbl = if self.show_api_key {
                        "🙈 隱藏 Key"
                    } else {
                        "👁 顯示 Key"
                    };
                    if ui.small_button(eye_lbl).clicked() {
                        self.show_api_key = !self.show_api_key;
                    }
                    if ui.small_button("📋 從剪貼簿貼上").clicked() {
                        match read_text_from_clipboard() {
                            Ok(text) => {
                                let cleaned = text.trim().to_string();
                                if cleaned.is_empty() {
                                    self.status_message = "剪貼簿中沒有文字內容。".to_string();
                                } else {
                                    self.llm_config.api_key = cleaned;
                                    self.llm_test_status = None;
                                    llm_dirty = true;
                                    self.status_message = "已從剪貼簿貼上 API Key 並自動儲存。".to_string();
                                }
                            }
                            Err(err) => {
                                self.status_message = format!("讀取剪貼簿失敗：{}", err);
                            }
                        }
                    }
                    if !self.llm_config.api_key.is_empty() {
                        if ui.small_button("🗑 清除 Key").clicked() {
                            self.llm_config.api_key.clear();
                            self.llm_test_status = None;
                            llm_dirty = true;
                            self.status_message = "已清除 API Key。".to_string();
                        }
                    }
                });

                ui.add_space(10.0);

                // Step 4: Advanced Endpoint (Base URL)
                ui.colored_label(
                    TEXT_LIGHT,
                    egui::RichText::new("4. API 端點位址（Base URL，一般使用預設即可）").strong(),
                );
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    let url_w = (ui.available_width() - 120.0).clamp(160.0, 440.0);
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut self.llm_config.base_url)
                                .desired_width(url_w),
                        )
                        .changed()
                    {
                        self.llm_test_status = None;
                        llm_dirty = true;
                    }
                    if ui.small_button("↺ 恢復預設").clicked() {
                        self.llm_config.base_url = cur_provider.default_base_url().to_string();
                        self.llm_test_status = None;
                        llm_dirty = true;
                    }
                });

                ui.add_space(10.0);

                // Step 5: Test Connection & Auto-Save Bar
                ui.horizontal_wrapped(|ui| {
                    let test_lbl = if self.llm_test_running {
                        "⏳ 正在測試連線..."
                    } else {
                        "🔌 測試連線"
                    };
                    let test_btn = egui::Button::new(
                        egui::RichText::new(test_lbl).color(TEXT_LIGHT).strong(),
                    )
                    .fill(egui::Color32::from_rgb(20, 62, 86))
                    .stroke(egui::Stroke::new(1.2_f32, ARCANE_CYAN))
                    .rounding(egui::Rounding::same(5.0));
                    if ui
                        .add_enabled(!self.llm_test_running, test_btn)
                        .clicked()
                    {
                        self.save_session_now();
                        self.llm_test_running = true;
                        self.llm_test_status = None;
                        let cfg = self.llm_config.clone();
                        let tx = self.llm_test_tx.clone();
                        let ctx_clone = ui.ctx().clone();
                        std::thread::spawn(move || {
                            let res = test_llm_connection(&cfg);
                            let _ = tx.send(res);
                            ctx_clone.request_repaint();
                        });
                    }
                    ui.colored_label(
                        TEXT_MUTED,
                        egui::RichText::new("💾 修改會自動即時儲存至本機").small(),
                    );
                });

                if let Some(status) = &self.llm_test_status {
                    ui.add_space(6.0);
                    let (bg, border, color, msg) = match status {
                        Ok(s) => (
                            egui::Color32::from_rgb(16, 40, 28),
                            GREEN_UP,
                            GREEN_UP,
                            s.as_str(),
                        ),
                        Err(e) => (
                            egui::Color32::from_rgb(46, 20, 22),
                            RED_DOWN,
                            RED_DOWN,
                            e.as_str(),
                        ),
                    };
                    egui::Frame::none()
                        .fill(bg)
                        .stroke(egui::Stroke::new(1.0_f32, border))
                        .rounding(egui::Rounding::same(5.0))
                        .inner_margin(egui::Margin::same(8.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.add(egui::Label::new(egui::RichText::new(msg).color(color)).wrap());
                        });
                }

                if llm_dirty {
                    self.save_session_now();
                }

                ui.add_space(8.0);
                ui.separator();
                if ui.button("🔄 重置整個 BD 為預設範例").clicked() {
                    let mut fresh = BuildContext::default();
                    fresh.sync_main_skill_from_active_slot0();
                    fresh.enforce_endgame_lv85_target();
                    self.sandbox_bd = fresh.clone();
                    self.baseline_bd = fresh;
                    self.dummy_target_pending_key = None;
                    self.dummy_target_result = None;
                    self.status_message = "已重置為預設範例 BD（Lv.85 終局基準）。".to_string();
                }
                let _ = provider;
            });
        });
    }
}

fn copy_text_to_clipboard(text: &str) -> Result<(), String> {
    let mut cb = arboard::Clipboard::new().map_err(|e| e.to_string())?;
    cb.set_text(text.to_string()).map_err(|e| e.to_string())
}

fn read_text_from_clipboard() -> Result<String, String> {
    let mut cb = arboard::Clipboard::new().map_err(|e| e.to_string())?;
    cb.get_text().map_err(|e| e.to_string())
}

pub fn apply_font_scale(ctx: &egui::Context, scale: f32) {
    let s = scale.clamp(0.85, 1.40);
    set_ctx_font_scale(ctx, s);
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
    let mut fonts = egui::FontDefinitions::default();
    let mut changed = false;

    let candidates = [
        r"C:\Windows\Fonts\msjh.ttc",
        r"C:\Windows\Fonts\msyh.ttc",
        r"C:\Windows\Fonts\simhei.ttf",
    ];
    for path in candidates {
        if let Ok(font_bytes) = std::fs::read(path) {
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
            changed = true;
            break;
        }
    }

    // 加入 Windows 內建符號字型作為 fallback，避免箭頭與單色符號缺字出現方框
    if let Ok(sym_bytes) = std::fs::read(r"C:\Windows\Fonts\seguisym.ttf") {
        fonts.font_data.insert(
            "symbol_fallback".to_owned(),
            egui::FontData::from_owned(sym_bytes),
        );
        fonts
            .families
            .entry(egui::FontFamily::Proportional)
            .or_default()
            .push("symbol_fallback".to_owned());
        fonts
            .families
            .entry(egui::FontFamily::Monospace)
            .or_default()
            .push("symbol_fallback".to_owned());
        changed = true;
    }

    if changed {
        ctx.set_fonts(fonts);
    }
}

/// 取得預設 BD 匯出／匯入資料夾（位於執行檔同層的 `exports/`，自動建立）
fn default_export_dir() -> std::path::PathBuf {
    let base = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    let dir = base.join("exports");
    let _ = std::fs::create_dir_all(&dir);
    dir
}
