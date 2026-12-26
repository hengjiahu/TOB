//! 結構化視覺回歸與數值探針模組（供 `--verify-ui <dir>` 輸出 `audit_report.json`）。

use std::path::Path;

use serde::Serialize;

use crate::models::BuildContext;

#[derive(Debug, Clone, Serialize)]
pub struct VisualAuditEntry {
    pub step: usize,
    pub filename: String,
    pub category: String,
    pub description: String,
    pub viewport_requested: [f32; 2],
    pub viewport_actual: [f32; 2],
    pub font_scale: f32,
    pub used_rect: [f32; 4],
    pub horizontal_overflow_px: f32,
    pub vertical_overflow_px: f32,
    pub dps_sandbox: f64,
    pub dps_baseline: f64,
    pub ehp_sandbox: f64,
    pub dps_delta_from_prev: f64,
    pub has_nan_or_inf: bool,
    pub garbled_text_hits: Vec<String>,
    pub anomalies: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct VisualAuditReport {
    pub version: String,
    pub total_steps: usize,
    pub anomaly_count: usize,
    pub entries: Vec<VisualAuditEntry>,
}

impl VisualAuditReport {
    pub fn from_entries(version: impl Into<String>, entries: Vec<VisualAuditEntry>) -> Self {
        let anomaly_count = entries.iter().filter(|e| !e.anomalies.is_empty()).count();
        Self {
            version: version.into(),
            total_steps: entries.len(),
            anomaly_count,
            entries,
        }
    }
}

/// 掃描構築資料與狀態訊息是否殘留 UTF-8 斷字亂碼（`\u{FFFD}`）。
pub fn scan_build_for_garbled_text(bd: &BuildContext, status_message: &str) -> Vec<String> {
    let mut hits = Vec::new();
    let mut check = |label: &str, text: &str| {
        if text.contains('\u{FFFD}') {
            let preview: String = text.chars().take(60).collect();
            hits.push(format!("{}: {}", label, preview));
        }
    };

    check("status_message", status_message);
    check("hero.hero_name", &bd.hero.hero_name);
    check("hero.trait_name", &bd.hero.trait_name);
    check("hero.trait_raw_text", &bd.hero.trait_raw_text);
    for (idx, mem) in bd.hero.memories.iter().enumerate() {
        check(&format!("memory[{}].name", idx), &mem.name);
        check(&format!("memory[{}].raw_text", idx), &mem.raw_text);
    }
    if let Some(extra) = &bd.hero.lv1_extra_memory {
        check("lv1_extra_memory.name", &extra.name);
        check("lv1_extra_memory.raw_text", &extra.raw_text);
    }
    check("main_skill.name", &bd.main_skill.name);
    for (idx, sk) in bd.active_skills.iter().enumerate() {
        check(&format!("active_skill[{}].name", idx), &sk.name);
        for (si, sup) in sk.supports.iter().enumerate() {
            if let Some(s) = sup {
                check(&format!("active_skill[{}].support[{}].name", idx, si), &s.name);
                check(&format!("active_skill[{}].support[{}].desc", idx, si), &s.desc);
            }
        }
    }
    for (idx, sk) in bd.passive_skills.iter().enumerate() {
        check(&format!("passive_skill[{}].name", idx), &sk.name);
        check(
            &format!("passive_skill[{}].raw_text", idx),
            &sk.passive_raw_text,
        );
    }
    for (slot, item) in &bd.equipped {
        check(&format!("equipped[{:?}].name", slot), &item.name);
        check(&format!("equipped[{:?}].base_stats", slot), &item.base_stats);
        for (ei, entry) in item.structured_affixes.iter().enumerate() {
            check(
                &format!("equipped[{:?}].entry[{}]", slot, ei),
                &entry.rendered_text(),
            );
        }
        for (ai, af) in item.affixes.iter().enumerate() {
            check(&format!("equipped[{:?}].affix[{}]", slot, ai), &af.raw_text);
        }
    }
    for (idx, slate) in bd.slate_board.slates.iter().enumerate() {
        check(
            &format!("slate[{}].custom_raw_text", idx),
            &slate.custom_raw_text,
        );
    }
    check("follower.custom_affix_text", &bd.follower.custom_affix_text);
    check("follower.exclusive_skill", &bd.follower.exclusive_skill);

    hits
}

/// 依幾何溢位、數值合法性、亂碼與預期 DPS 連動狀態標記異常。
pub fn evaluate_entry_anomalies(
    entry: &mut VisualAuditEntry,
    expect_dps_positive: bool,
    expect_dps_increased: bool,
) {
    entry.anomalies.clear();

    if entry.horizontal_overflow_px > 2.0 {
        entry.anomalies.push(format!(
            "水平溢位 {:.1}px（used_right={:.1} > actual_w={:.1}）",
            entry.horizontal_overflow_px, entry.used_rect[2], entry.viewport_actual[0]
        ));
    }
    if entry.vertical_overflow_px > 2.0 {
        entry.anomalies.push(format!(
            "垂直溢位 {:.1}px（used_bottom={:.1} > actual_h={:.1}）",
            entry.vertical_overflow_px, entry.used_rect[3], entry.viewport_actual[1]
        ));
    }

    let req_w = entry.viewport_requested[0];
    let req_h = entry.viewport_requested[1];
    let act_w = entry.viewport_actual[0];
    let act_h = entry.viewport_actual[1];
    if (act_w - req_w).abs() > 24.0 || (act_h - req_h).abs() > 64.0 {
        entry.anomalies.push(format!(
            "視窗尺寸偏差過大（請求 {:.0}x{:.0}，實際 {:.0}x{:.0}）",
            req_w, req_h, act_w, act_h
        ));
    }

    if entry.has_nan_or_inf {
        entry.anomalies.push("偵測到 NaN 或 Inf 數值或版面座標".to_string());
    }
    if !entry.garbled_text_hits.is_empty() {
        entry.anomalies.push(format!(
            "偵測到 {} 處 UTF-8 亂碼（U+FFFD）",
            entry.garbled_text_hits.len()
        ));
    }
    if expect_dps_positive && (!entry.dps_sandbox.is_finite() || entry.dps_sandbox <= 0.0) {
        entry.anomalies.push(format!(
            "預期沙盒 DPS > 0，但實際為 {:.2}",
            entry.dps_sandbox
        ));
    }
    if expect_dps_increased && entry.dps_delta_from_prev <= 0.0 {
        entry.anomalies.push(format!(
            "預期此步驟應提升 DPS，但變化量為 {:.2}",
            entry.dps_delta_from_prev
        ));
    }
}

pub fn write_report(out_dir: &Path, report: &VisualAuditReport) -> std::io::Result<()> {
    let path = out_dir.join("audit_report.json");
    let json = serde_json::to_string_pretty(report)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
    std::fs::write(path, json)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_evaluate_entry_anomalies_flags_overflow_and_dps_drop() {
        let mut entry = VisualAuditEntry {
            step: 1,
            filename: "01_test.png".to_string(),
            category: "e2e_flow".to_string(),
            description: "test".to_string(),
            viewport_requested: [1440.0, 800.0],
            viewport_actual: [1440.0, 800.0],
            font_scale: 1.0,
            used_rect: [0.0, 0.0, 1450.0, 800.0],
            horizontal_overflow_px: 10.0,
            vertical_overflow_px: 0.0,
            dps_sandbox: 0.0,
            dps_baseline: 0.0,
            ehp_sandbox: 1000.0,
            dps_delta_from_prev: 0.0,
            has_nan_or_inf: false,
            garbled_text_hits: vec!["status: bad\u{FFFD}".to_string()],
            anomalies: Vec::new(),
        };
        evaluate_entry_anomalies(&mut entry, true, true);
        assert_eq!(entry.anomalies.len(), 4);
    }
}
