//! 首領征伐·邪龍（金色浩劫·奧達克）血量成長與層數預估核心模組
//!
//! 實測校準模型：
//! - 戰鬥時限：180 秒（3 分鐘）
//! - 血量成長：每 100 層翻倍（H(L) = H_0 * 2^(L / 100)）
//! - 實測基準：Lv.85 基準下 25T DPS × 180 秒 ＝ 3,750 層（等價 50T ＝ 3,850 層、60T ＝ 3,876 層）
//! - 累積總血量：S(N) = K * (2^(N / 100) - 1)，單層血量嚴格定義為 S(L) - S(L - 1) 以確保零漂移可加總。

/// 首領征伐·邪龍總戰鬥時間（秒）
pub const DRAGON_DURATION_SECS: f64 = 180.0;
/// 邪龍前段急衝參考時間（秒）
pub const DRAGON_EARLY_BURST_SECS: f64 = 30.0;
/// 每隔多少層血量翻倍
pub const DRAGON_DOUBLE_STEP_LAYERS: f64 = 100.0;
/// 實測校準基準 DPS（25T，對齊 Lv.85 木樁紅字口徑）
pub const DRAGON_REF_DPS: f64 = 25e12;
/// 實測校準基準 3 分鐘層數（25T × 180s ＝ 3,750 層）
pub const DRAGON_REF_LAYERS: f64 = 3750.0;

/// 邪龍即時衝層進度快照
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DragonProgress {
    /// 含小數的連續層數（供衝層曲線繪製）
    pub exact_layers: f64,
    /// 已完全突破的層數（整數）
    pub cleared_layers: u32,
    /// 正在攻略中的下一層編號（cleared_layers + 1）
    pub current_layer: u32,
    /// 當前層總血量
    pub current_layer_hp: f64,
    /// 對當前層已造成的傷害
    pub current_layer_dealt: f64,
    /// 當前層擊破進度（0.0..=1.0）
    pub current_layer_progress: f64,
}

/// 依穩定 DPS 換算的邪龍預估摘要
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DragonEstimateSummary {
    /// 預估 3 分鐘（180s）可突破層數
    pub layers_180s: u32,
    /// 預估前 30 秒可突破層數
    pub layers_30s: u32,
    /// 再多推進 +100 層所需的 DPS（2× 當前 DPS）
    pub next_100_dps: f64,
}

/// 累積血量比例常數 K = H_0 * (100 / ln 2)
#[inline]
fn dragon_scale_factor() -> f64 {
    let ref_total = DRAGON_REF_DPS * DRAGON_DURATION_SECS;
    ref_total / (2.0_f64.powf(DRAGON_REF_LAYERS / DRAGON_DOUBLE_STEP_LAYERS) - 1.0)
}

/// 第 0 層基礎單層血量 H_0（約 161.26）
pub fn dragon_base_layer_hp() -> f64 {
    dragon_scale_factor() * (std::f64::consts::LN_2 / DRAGON_DOUBLE_STEP_LAYERS)
}

/// 突破至第 `layers` 層所需的累積總傷害 S(layers)
pub fn dragon_cumulative_hp(layers: f64) -> f64 {
    if !layers.is_finite() || layers <= 0.0 {
        return 0.0;
    }
    dragon_scale_factor() * (2.0_f64.powf(layers / DRAGON_DOUBLE_STEP_LAYERS) - 1.0)
}

/// 第 `layer` 層（1-indexed）的單層血量：嚴格定義為 S(layer) - S(layer - 1)
pub fn dragon_layer_hp(layer: u32) -> f64 {
    if layer == 0 {
        return 0.0;
    }
    (dragon_cumulative_hp(layer as f64) - dragon_cumulative_hp((layer - 1) as f64)).max(0.0)
}

/// 由累計總傷害反推連續層數（O(1) 閉式解）
pub fn dragon_exact_layers(total_damage: f64) -> f64 {
    if !total_damage.is_finite() || total_damage <= 0.0 {
        return 0.0;
    }
    let ratio = total_damage / dragon_scale_factor();
    if !ratio.is_finite() || ratio <= 0.0 {
        return 0.0;
    }
    DRAGON_DOUBLE_STEP_LAYERS * (1.0 + ratio).log2()
}

/// 由累計總傷害計算即時突破層數與當前層血條進度
pub fn dragon_progress_from_total_damage(total_damage: f64) -> DragonProgress {
    if !total_damage.is_finite() || total_damage <= 0.0 {
        let hp1 = dragon_layer_hp(1).max(1.0);
        return DragonProgress {
            exact_layers: 0.0,
            cleared_layers: 0,
            current_layer: 1,
            current_layer_hp: hp1,
            current_layer_dealt: 0.0,
            current_layer_progress: 0.0,
        };
    }

    let exact_layers = dragon_exact_layers(total_damage);
    // 加 1e-9 容差防止 25T * 180s 因浮點精度成為 3749.9999999999995 而誤捨去為 3749
    let cleared_layers = (exact_layers + 1e-9).floor().max(0.0).min(u32::MAX as f64) as u32;
    let current_layer = cleared_layers.saturating_add(1);
    let base_hp = dragon_cumulative_hp(cleared_layers as f64);
    let current_layer_hp = dragon_layer_hp(current_layer).max(1e-6);
    let current_layer_dealt = (total_damage - base_hp).clamp(0.0, current_layer_hp);
    let current_layer_progress = (current_layer_dealt / current_layer_hp).clamp(0.0, 1.0);

    DragonProgress {
        exact_layers,
        cleared_layers,
        current_layer,
        current_layer_hp,
        current_layer_dealt,
        current_layer_progress,
    }
}

/// 依給定 DPS 與持續秒數預估可突破的邪龍整數層數
pub fn estimate_dragon_layers(dps: f64, duration_secs: f64) -> u32 {
    if !dps.is_finite() || !duration_secs.is_finite() || dps <= 0.0 || duration_secs <= 0.0 {
        return 0;
    }
    let exact = dragon_exact_layers(dps * duration_secs);
    (exact + 1e-9).floor().max(0.0).min(u32::MAX as f64) as u32
}

/// 依給定 DPS 產出完整的邪龍預估摘要（180s / 30s / +100 層門檻）
pub fn estimate_dragon_summary(dps: f64) -> DragonEstimateSummary {
    if !dps.is_finite() || dps <= 0.0 {
        return DragonEstimateSummary {
            layers_180s: 0,
            layers_30s: 0,
            next_100_dps: 0.0,
        };
    }
    DragonEstimateSummary {
        layers_180s: estimate_dragon_layers(dps, DRAGON_DURATION_SECS),
        layers_30s: estimate_dragon_layers(dps, DRAGON_EARLY_BURST_SECS),
        next_100_dps: dps * 2.0,
    }
}

/// 千分位格式化層數（例如 3750 -> "3,750"）
pub fn format_layer_count(n: u32) -> String {
    let s = n.to_string();
    let bytes = s.as_bytes();
    let len = bytes.len();
    if len <= 3 {
        return s;
    }
    let mut out = String::with_capacity(len + (len - 1) / 3);
    for (i, &b) in bytes.iter().enumerate() {
        if i > 0 && (len - i) % 3 == 0 {
            out.push(',');
        }
        out.push(b as char);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_calibration_anchors_exact() {
        assert_eq!(estimate_dragon_layers(25e12, DRAGON_DURATION_SECS), 3750);
        assert_eq!(estimate_dragon_layers(50e12, DRAGON_DURATION_SECS), 3850);
        assert_eq!(estimate_dragon_layers(60e12, DRAGON_DURATION_SECS), 3876);
        // 前 30 秒為 1/6 總傷，約少 258.5 層
        assert_eq!(estimate_dragon_layers(25e12, DRAGON_EARLY_BURST_SECS), 3491);
    }

    #[test]
    fn test_edge_cases_zero_negative_nan() {
        assert_eq!(estimate_dragon_layers(0.0, 180.0), 0);
        assert_eq!(estimate_dragon_layers(-1e12, 180.0), 0);
        assert_eq!(estimate_dragon_layers(f64::NAN, 180.0), 0);
        assert_eq!(estimate_dragon_layers(25e12, 0.0), 0);
        let p0 = dragon_progress_from_total_damage(0.0);
        assert_eq!(p0.cleared_layers, 0);
        assert_eq!(p0.current_layer, 1);
        assert_eq!(p0.current_layer_progress, 0.0);
    }

    #[test]
    fn test_layer_hp_additivity_and_progress_bounds() {
        let mut sum = 0.0;
        for lv in 1..=200 {
            sum += dragon_layer_hp(lv);
        }
        let cum = dragon_cumulative_hp(200.0);
        assert!((sum - cum).abs() / cum < 1e-12);

        let mid_dmg = dragon_cumulative_hp(3750.0) + dragon_layer_hp(3751) * 0.5;
        let prog = dragon_progress_from_total_damage(mid_dmg);
        assert_eq!(prog.cleared_layers, 3750);
        assert_eq!(prog.current_layer, 3751);
        assert!((prog.current_layer_progress - 0.5).abs() < 1e-6);
    }

    #[test]
    fn test_format_layer_count() {
        assert_eq!(format_layer_count(0), "0");
        assert_eq!(format_layer_count(999), "999");
        assert_eq!(format_layer_count(3750), "3,750");
        assert_eq!(format_layer_count(12345), "12,345");
    }
}
