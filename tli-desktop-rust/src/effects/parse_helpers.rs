//! 無正則通用詞條解析輔助（`effects/parse_helpers.rs`）
//!
//! 取代 `calculator.rs` 中剩餘的通用工具 Regex：
//! - 賦予輔助解析（行 514）：支援範圍等級 `(X–Y) 級`、雙輔助 `A和B輔助`、非核心前綴（如 `戰吼技能被...`）。
//! - `apply_scaled_effect` 數值抽取（行 3160, 3164, 3168, 3172）：支援負數上限（`最多 -50%`）、
//!   符號後空白（`- 15%`）、避開句首非效果數字，並精確回傳該數值本身是否帶 `%`。
//! - 星座門檻（行 4532）、閃避／格擋比例上限（行 8749/8871，含 `刀槍不入` 省略寫法）、靈藥層數上限（行 9887）。

use super::ElemIdx;
use std::borrow::Cow;

/// 通用繁簡詞條正規化對照表（僅含實際異體映射，不含無效替換與過度泛化的「回→恢」）
const ZH_TW_MAP: &[(&str, &str)] = &[
    ("同样作用于", "同樣作用於"),
    ("等同于", "等同於"),
    ("额外", "額外"),
    ("伤害", "傷害"),
    ("基础", "基礎"),
    ("最终", "最終"),
    ("范围", "範圍"),
    ("移动", "移動"),
    ("冷却", "冷卻"),
    ("恢复", "恢復"),
    ("回复", "回復"),
    ("护盾", "護盾"),
    ("护甲", "護甲"),
    ("攻击", "攻擊"),
    ("获得", "獲得"),
    ("拥有", "擁有"),
    ("减少", "減少"),
    ("双手", "雙手"),
    ("装备", "裝備"),
    ("闪电", "閃電"),
    ("腐蚀", "腐蝕"),
    ("法术", "法術"),
    ("击", "擊"),
    ("层", "層"),
    ("级", "級"),
    ("为", "為"),
    ("该", "該"),
    ("点", "點"),
    ("构", "構"),
    ("装", "裝"),
    ("对", "對"),
    ("术", "術"),
    ("发", "發"),
    ("额", "額"),
    ("伤", "傷"),
    ("范", "範"),
    ("围", "圍"),
    ("复", "復"),
    ("时", "時"),
    ("拥", "擁"),
    ("于", "於"),
];

/// 共用繁簡正規化：若文字不含任何需替換字詞，直接回傳 `Cow::Borrowed`（零額外配置）。
pub fn normalize_zh_tw(s: &str) -> Cow<'_, str> {
    if !ZH_TW_MAP.iter().any(|(src, _)| s.contains(*src)) {
        return Cow::Borrowed(s);
    }
    let mut out = s.to_string();
    for &(src, dst) in ZH_TW_MAP {
        if out.contains(src) {
            out = out.replace(src, dst);
        }
    }
    Cow::Owned(out)
}

/// UTF-8 安全的範圍分隔符切分（避開開頭負號與多字節首字元，絕不對索引 `1` 盲切）
pub fn split_range_dash(inner: &str) -> Option<(&str, &str)> {
    let t = inner.trim();
    for sep in ['–', '~', '—'] {
        if let Some(pos) = t.find(sep) {
            return Some((&t[..pos], &t[pos + sep.len_utf8()..]));
        }
    }
    let first_len = t.chars().next().map_or(0, char::len_utf8);
    if first_len < t.len() {
        if let Some(pos) = t[first_len..].find('-') {
            let real = first_len + pos;
            return Some((&t[..real], &t[real + 1..]));
        }
    }
    None
}

/// 解析 `(a–b)` 範圍或單一數值（開頭處），回傳 `(數值, 剩餘字串)`
pub fn parse_leading_num_or_range(s: &str) -> Option<(f64, &str)> {
    let trimmed = s.trim_start();
    if let Some(after_open) = trimmed.strip_prefix('(') {
        let close = after_open.find(')')?;
        let inner = &after_open[..close];
        let rest = &after_open[close + 1..];
        let v = parse_range_inner(inner)?;
        return Some((v, rest));
    }
    let mut chars = trimmed.char_indices().peekable();
    let mut sign = 1.0_f64;
    let start_idx: usize;
    if let Some(&(i, c)) = chars.peek() {
        if c == '+' || c == '-' {
            if c == '-' {
                sign = -1.0;
            }
            chars.next();
            while let Some(&(_, ws)) = chars.peek() {
                if ws.is_whitespace() {
                    chars.next();
                } else {
                    break;
                }
            }
            if let Some(&(ni, nc)) = chars.peek() {
                if nc == '(' {
                    let sub = &trimmed[ni + 1..];
                    let close = sub.find(')')?;
                    let v = parse_range_inner(&sub[..close])?;
                    return Some((v * sign, &sub[close + 1..]));
                }
                start_idx = ni;
            } else {
                return None;
            }
        } else {
            start_idx = i;
        }
    } else {
        return None;
    }

    let mut end_idx = start_idx;
    let mut seen_digit = false;
    let mut seen_dot = false;
    for (idx, ch) in trimmed[start_idx..].char_indices() {
        if ch.is_ascii_digit() {
            seen_digit = true;
            end_idx = start_idx + idx + ch.len_utf8();
        } else if ch == '.' && !seen_dot {
            seen_dot = true;
            end_idx = start_idx + idx + ch.len_utf8();
        } else {
            break;
        }
    }
    if !seen_digit {
        return None;
    }
    let v = trimmed[start_idx..end_idx].parse::<f64>().ok()?;
    Some((v * sign, &trimmed[end_idx..]))
}

pub fn parse_range_inner(inner: &str) -> Option<f64> {
    let t = inner.trim();
    if let Some((left, right)) = split_range_dash(t) {
        let a = left.replace(' ', "").parse::<f64>().ok()?;
        let b = right.replace(' ', "").parse::<f64>().ok()?;
        return Some((a + b) * 0.5);
    }
    t.replace(' ', "").parse::<f64>().ok()
}

/// 從 `before` 結尾往回解析一個帶正負號的數值（支援符號與數字間空白、範圍括號 `(a–b)`）
pub fn parse_trailing_signed_num(before: &str) -> Option<f64> {
    let t = before.trim_end();
    if let Some(no_paren) = t.strip_suffix(')') {
        let open = no_paren.rfind('(')?;
        let inner = &no_paren[open + 1..];
        let v = parse_range_inner(inner)?;
        let prefix = no_paren[..open].trim_end();
        let sign = if prefix.ends_with('-') && !inner.trim_start().starts_with('-') {
            -1.0
        } else {
            1.0
        };
        return Some(v * sign);
    }
    let mut end = t.len();
    let mut start = end;
    let mut seen_digit = false;
    for (idx, ch) in t.char_indices().rev() {
        if ch.is_ascii_digit() || ch == '.' {
            seen_digit = true;
            start = idx;
        } else if seen_digit {
            break;
        } else {
            end = idx;
            start = idx;
        }
    }
    if !seen_digit {
        return None;
    }
    let num = t[start..end].parse::<f64>().ok()?;
    let prefix = t[..start].trim_end();
    if prefix.ends_with('-') {
        Some(-num)
    } else {
        Some(num)
    }
}

/// 從 `before` 結尾往回解析帶 `%` 的數值（支援 `+(2–3)%`、`- 15%`）
pub fn parse_trailing_pct(before: &str) -> Option<f64> {
    let no_pct = before.trim_end().strip_suffix('%')?;
    parse_trailing_signed_num(no_pct)
}

/// 從 `text` 中找出所有 `(數值, 是否緊接 %, 起始byte, 結束byte)`
pub fn find_all_signed_numbers(text: &str) -> Vec<(f64, bool, usize, usize)> {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let Some(c) = text[i..].chars().next() else {
            break;
        };
        let is_start = c.is_ascii_digit() || c == '+' || c == '-';
        if is_start {
            // 若前一個字元是英數或 `.`，則略過（避免把小數後半重切）
            if i > 0 {
                if let Some(prev) = text[..i].chars().last() {
                    if prev.is_ascii_digit() || prev == '.' {
                        i += c.len_utf8();
                        continue;
                    }
                }
            }
            if let Some((v, rest)) = parse_leading_num_or_range(&text[i..]) {
                let consumed = text[i..].len() - rest.len();
                let is_pct = rest.starts_with('%');
                let end = i + consumed + if is_pct { 1 } else { 0 };
                out.push((v, is_pct, i, end));
                i = end;
                continue;
            }
        }
        i += c.len_utf8();
    }
    out
}

/// 從單段文字抽取「最多/上限/最高 N 層/次」，並回傳 `(上限值, 移除該片段後的文字)`
pub fn strip_stack_cap(text: &str) -> (Option<f64>, String) {
    let norm = text.replace("层", "層");
    for marker in ["最多疊加", "最多叠加", "上限", "最多", "最高", "至多"] {
        if let Some(pos) = norm.find(marker) {
            let after = &norm[pos + marker.len()..];
            if let Some((v, rest)) = parse_leading_num_or_range(after) {
                let rest_t = rest.trim_start();
                if let Some(unit) = rest_t
                    .strip_prefix('層')
                    .or_else(|| rest_t.strip_prefix('次'))
                {
                    let mut cleaned = String::with_capacity(norm.len());
                    cleaned.push_str(&norm[..pos]);
                    cleaned.push_str(unit);
                    return (Some(v), cleaned);
                }
            }
        }
    }
    (None, norm)
}

/// 解析「上限/最多/最高/至多 (+/-)N(%)」，支援負數上限（如 `最多 -50%`）
pub fn parse_value_cap(text: &str) -> Option<f64> {
    for marker in ["上限為", "上限为", "上限額外", "上限额外", "上限", "最多額外", "最多额外", "最多", "最高", "至多為", "至多为", "至多"] {
        if let Some(pos) = text.find(marker) {
            let after = &text[pos + marker.len()..];
            if let Some((v, _)) = parse_leading_num_or_range(after) {
                return Some(v);
            }
        }
    }
    None
}

/// 解析「附加 min - max (點)…」點傷區間
pub fn parse_flat_damage_range(text: &str) -> Option<(f64, f64)> {
    let pos = text.find("附加")?;
    let after = &text[pos + "附加".len()..];
    let (mn, rest1) = parse_leading_num_or_range(after)?;
    let r1 = rest1.trim_start();
    let rest2 = r1
        .strip_prefix('-')
        .or_else(|| r1.strip_prefix('–'))
        .or_else(|| r1.strip_prefix('~'))
        .or_else(|| r1.strip_prefix('—'))
        .or_else(|| r1.strip_prefix('到'))
        .or_else(|| r1.strip_prefix('至'))?;
    let (mx, _) = parse_leading_num_or_range(rest2)?;
    Some((mn, mx.max(mn)))
}

/// 從 `apply_scaled_effect` 單子句精準抽出效果數值與是否帶 `%`（避開「持續 4 秒」「10 米內」等前導雜訊）
pub fn extract_effect_number_and_pct(text: &str) -> Option<(f64, bool)> {
    let nums = find_all_signed_numbers(text);
    if nums.is_empty() {
        return None;
    }
    // 優先選取帶 `%` 或前方有 `+`/`-` 且不在「持續/米/秒/公尺/層」前的數值
    for &(v, is_pct, start, end) in &nums {
        let after = text[end..].trim_start();
        if after.starts_with('秒') || after.starts_with('米') || after.starts_with("公尺") {
            continue;
        }
        let has_sign = text[start..].starts_with('+') || text[start..].starts_with('-');
        if is_pct || has_sign {
            return Some((v, is_pct));
        }
    }
    // 回退第一個非時間/距離數字
    for &(v, is_pct, _, end) in &nums {
        let after = text[end..].trim_start();
        if after.starts_with('秒') || after.starts_with('米') || after.starts_with("公尺") {
            continue;
        }
        return Some((v, is_pct));
    }
    None
}

/// 解析「核心技能／戰吼技能 被 (X–Y) 級 A(和B) 輔助」（取代 `GRANTED_SUP_RE`）
/// 回傳 `(輔助名稱, 等級, 條件描述)`
pub fn extract_granted_supports(text: &str) -> Vec<(String, u32, Option<String>)> {
    let mut out = Vec::new();
    let norm = text
        .replace("辅助", "輔助")
        .replace("级", "級")
        .replace("核心技能被", "\x01核心\x02")
        .replace("戰吼技能被", "\x01戰吼\x02")
        .replace("战吼技能被", "\x01戰吼\x02");

    let cond = if norm.contains("如果只裝備了一個戒指") {
        Some("如果只裝備了一個戒指".to_string())
    } else if norm.contains("輪流獲得") {
        Some("間隔 10 秒輪流獲得".to_string())
    } else {
        None
    };

    for chunk in norm.split('\x01').skip(1) {
        let Some(after_tag) = chunk.split('\x02').nth(1) else {
            continue;
        };
        let rest = after_tag.trim_start();
        let Some((lv_f, after_lv)) = parse_leading_num_or_range(rest) else {
            continue;
        };
        let lv = lv_f.round().clamp(1.0, 60.0) as u32;
        let mut after_unit = after_lv.trim_start();
        for p in ["等級的", "等級", "級的", "級", "的"] {
            if let Some(s) = after_unit.strip_prefix(p) {
                after_unit = s.trim_start();
                break;
            }
        }
        // 取到最近的「輔助」為止
        let Some(sup_pos) = after_unit.find("輔助") else {
            continue;
        };
        let names_raw = after_unit[..sup_pos].trim();
        if names_raw.is_empty()
            || names_raw.contains('；')
            || names_raw.contains(';')
            || names_raw.contains('，')
            || names_raw.contains(',')
            || names_raw.contains('。')
        {
            continue;
        }
        // 支援雙輔助合寫：`致盲和疾風投射`、`範圍擴大和慢速投射`
        for name in names_raw.split('和') {
            let clean = name.trim();
            if !clean.is_empty() {
                out.push((clean.to_string(), lv, cond.clone()));
            }
        }
    }
    out
}

/// 解析「至少擁有 (6–8) 層 寶瓶座/武仙座/盾牌座 時」（取代 `CONSTELLATION_RE`）
pub fn parse_constellation_requirement(text: &str) -> Option<(u32, &'static str)> {
    let norm = text
        .replace("拥有", "擁有")
        .replace("层", "層")
        .replace("时", "時")
        .replace("宝瓶座", "寶瓶座");
    let pos = norm.find("至少擁有")?;
    let after = &norm[pos + "至少擁有".len()..];
    let (v, rest) = parse_leading_num_or_range(after)?;
    let r = rest.trim_start();
    if !r.starts_with('層') {
        return None;
    }
    let after_layer = r['層'.len_utf8()..].trim_start();
    for star in ["寶瓶座", "武仙座", "盾牌座"] {
        if after_layer.starts_with(star) {
            // 範圍 (6–8) 取上限保守驗證門檻（對齊原 regex 取第二群組 `(6–8) → 8`）
            let req = if after.trim_start().starts_with('(') {
                parse_range_upper(after).unwrap_or(v).round().max(1.0) as u32
            } else {
                v.round().max(1.0) as u32
            };
            return Some((req, star));
        }
    }
    None
}

fn parse_range_upper(s: &str) -> Option<f64> {
    let inner_start = s.trim_start().strip_prefix('(')?;
    let close = inner_start.find(')')?;
    let inner = &inner_start[..close];
    for sep in ['–', '~', '—', '-'] {
        if let Some(pos) = inner.rfind(sep) {
            if pos > 0 {
                if let Ok(b) = inner[pos + sep.len_utf8()..].trim().parse::<f64>() {
                    return Some(b);
                }
            }
        }
    }
    None
}

/// 掃描閃避上限加成（%），取代 `DODGE_CAP_RE`，支援 `(2–3)%` 範圍
pub fn scan_dodge_cap_bonus_pct(text: &str) -> f64 {
    let norm = text
        .replace("闪", "閃")
        .replace("机", "機");
    let mut sum = 0.0;
    for kw in ["閃避率上限", "閃避機率上限", "閃避上限"] {
        for (pos, _) in norm.match_indices(kw) {
            if let Some(v) = parse_trailing_pct(&norm[..pos]) {
                sum += v;
            }
        }
    }
    sum
}

/// 掃描格擋比例上限加成（%），取代 `BLOCK_RATIO_CAP_RE`
/// - 補齊 `刀槍不入` 省略寫法：`+15% 格擋比例與上限`
/// - 保留 `[勇者]` 堅韌祝福 10 層門檻判定（呼叫端傳入 `tenacity_stacks`）
pub fn scan_block_ratio_cap_bonus_pct(text: &str, tenacity_stacks: i32) -> f64 {
    let norm = text
        .replace("挡", "擋")
        .replace("与", "與")
        .replace("坚", "堅")
        .replace("层", "層");
    let mut sum = 0.0;
    for seg in norm.split(|c| c == '；' || c == ';' || c == '\n') {
        let s = seg.trim();
        if s.is_empty() {
            continue;
        }
        // `[勇者]`：至少擁有 10 層堅韌祝福時，+5% 格擋比例上限
        if s.contains("至少擁有 10 層堅韌祝福") && tenacity_stacks < 10 {
            continue;
        }
        let mut matched = false;
        for kw in [
            "格擋比例與格擋比例上限",
            "格擋比例和格擋比例上限",
            "格擋比例與上限",
            "格擋比例和上限",
            "格擋比例上限",
        ] {
            if let Some(pos) = s.find(kw) {
                if let Some(v) = parse_trailing_pct(&s[..pos]) {
                    sum += v;
                    matched = true;
                    break;
                }
            }
        }
        let _ = matched;
    }
    sum
}

/// 解析靈藥層數上限（取代 `ELIXIR_CAP_RE`，補齊 `最高/至多` 與繁簡）
pub fn parse_elixir_cap(text: &str) -> Option<f64> {
    let norm = text.replace("层", "層");
    for marker in ["上限", "最多", "最高", "至多"] {
        if let Some(pos) = norm.find(marker) {
            let after = &norm[pos + marker.len()..];
            if let Some((v, rest)) = parse_leading_num_or_range(after) {
                let r = rest.trim_start();
                if r.starts_with('次') || r.starts_with('層') {
                    return Some(v);
                }
            }
        }
    }
    None
}

/// 解析「-20% 目標冰冷、閃電、腐蝕抗性」等條件減抗詞條
pub(crate) fn parse_target_res_reduction(text: &str) -> Option<(f64, Vec<ElemIdx>)> {
    if !text.contains("目標") && !text.contains("敵人") {
        return None;
    }
    if !text.contains("抗性") {
        return None;
    }
    let mut amount = 0.0_f64;
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '-' || chars[i] == '－' {
            let mut j = i + 1;
            let mut num = String::new();
            while j < chars.len() && (chars[j].is_ascii_digit() || chars[j] == '.') {
                num.push(chars[j]);
                j += 1;
            }
            if j < chars.len() && chars[j] == '%' {
                if let Ok(v) = num.parse::<f64>() {
                    if v > 0.0 {
                        amount = v;
                        break;
                    }
                }
            }
        }
        i += 1;
    }
    if amount <= 0.0 {
        return None;
    }
    let mut elems = Vec::new();
    let after_target = text
        .split("目標")
        .nth(1)
        .or_else(|| text.split("敵人").nth(1))
        .unwrap_or(text);
    if after_target.contains("元素") {
        elems.extend([ElemIdx::Fire, ElemIdx::Cold, ElemIdx::Lightning]);
    } else {
        if after_target.contains("火") {
            elems.push(ElemIdx::Fire);
        }
        if after_target.contains("冰") {
            elems.push(ElemIdx::Cold);
        }
        if after_target.contains("電") || after_target.contains("閃電") {
            elems.push(ElemIdx::Lightning);
        }
        if after_target.contains("腐蝕") || after_target.contains("侵蝕") {
            elems.push(ElemIdx::Erosion);
        }
    }
    if elems.is_empty() {
        None
    } else {
        Some((amount, elems))
    }
}
