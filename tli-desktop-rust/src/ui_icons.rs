//! 內建多彩雙色向量圖示庫（24x24 邏輯座標，egui::Painter 即時繪製）。
//!
//! 特點：
//! - 零外部相依、零字型 fallback 風險（永遠不會出現缺字方框 □）
//! - 支援雙色（主色 + 亮點輔色）彩色渲染與平緩過渡混合（`paint_colorful`）
//! - 任意 DPI / 字體縮放皆保持銳利邊緣
//! - 對應 SVG 原始設計檔存放於 `assets/icons/`

use eframe::egui::{self, Color32, Painter, Rect, Rounding, Shape, Stroke, Vec2};

/// 統一 UI 圖示種類
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IconKind {
    // ── 主導覽列 ──
    Flame,     // 軍械庫 / 打樁
    Star,      // 天賦 / 星級 / 逆像
    Slate,     // 神格石板
    Paw,       // 契靈天命
    Shield,    // 追隨者 / 光環 / 生存
    Gear,      // 設定 / 模組詞綴

    // ── 狀態與警示 ──
    Check,     // 成功 / 已套用 / 已裝備
    Cross,     // 失敗 / 關閉 / 移除
    Warn,      // 警告 / 溢出 / 超載
    Ban,       // 未生效 / 超過上限
    Lock,      // 鎖定 / 未連接
    Hourglass, // 解析中 / 載入中

    // ── 常用操作 ──
    Search,    // 搜尋
    Save,      // 匯出 / 保存
    Folder,    // 匯入
    Trash,     // 重置 / 清空 / 卸下
    Refresh,   // 重試 / 更換 / 恢復預設
    Clipboard, // 複製 / 總覽 / 剪貼簿 OCR
    Camera,    // 截圖 OCR
    Play,      // 開始打樁 / 計算
    Pause,     // 暫停
    Timer,     // 計時

    // ── 功能與領域 ──
    Bug,       // 回報問題
    Moon,      // 人造月亮 / 復甦 / 投影
    Sword,     // 武器面板
    Sparkle,   // 滿 Roll / 賦予輔助 / 開始 AI 分析
    Gem,       // 輔助技能
    Bolt,      // 主動技能 / 增幅
    Chart,     // 統計 / 邊際收益
    AiCore,    // AI 診斷 / 模型連線
    Dice,      // 隨機詞條
    Target,    // 全面診斷 / 選擇詞條
    Eye,       // 預覽
    Doc,       // 純數據文件
    Link,      // 外部連結
    Bulb,      // 技巧提示
    BoxPkg,    // 傳奇裝備
    Wrench,    // 自製底材
}

/// 色彩線性插值（用於 TAB 切換與 hover 過渡動畫）
#[inline]
pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let inv = 1.0 - t;
    Color32::from_rgba_unmultiplied(
        (a.r() as f32 * inv + b.r() as f32 * t).round() as u8,
        (a.g() as f32 * inv + b.g() as f32 * t).round() as u8,
        (a.b() as f32 * inv + b.b() as f32 * t).round() as u8,
        (a.a() as f32 * inv + b.a() as f32 * t).round() as u8,
    )
}

/// 每款圖示的專屬雙色盤 `(主色 primary, 亮點輔色 accent)`
pub fn palette(kind: IconKind) -> (Color32, Color32) {
    match kind {
        // 導覽列專屬主題色
        IconKind::Flame => (
            Color32::from_rgb(255, 118, 38), // 熾焰橘紅
            Color32::from_rgb(255, 220, 92), // 金亮火芯
        ),
        IconKind::Star => (
            Color32::from_rgb(245, 197, 66),  // 星耀金黃
            Color32::from_rgb(255, 242, 168), // 柔白高光
        ),
        IconKind::Slate => (
            Color32::from_rgb(168, 117, 255), // 秘法紫晶
            Color32::from_rgb(92, 225, 230),  // 冰青符文
        ),
        IconKind::Paw => (
            Color32::from_rgb(61, 214, 140),  // 翡翠靈獸
            Color32::from_rgb(255, 209, 102), // 琥珀肉墊
        ),
        IconKind::Shield => (
            Color32::from_rgb(74, 168, 255),  // 聖盾蔚藍
            Color32::from_rgb(255, 224, 130), // 榮耀金紋
        ),
        IconKind::Gear => (
            Color32::from_rgb(76, 216, 232),  // 奧術青
            Color32::from_rgb(220, 248, 255), // 銀白軸心
        ),

        // 狀態與警示
        IconKind::Check => (
            Color32::from_rgb(72, 224, 148),
            Color32::from_rgb(198, 255, 224),
        ),
        IconKind::Cross => (
            Color32::from_rgb(255, 98, 98),
            Color32::from_rgb(255, 186, 186),
        ),
        IconKind::Warn => (
            Color32::from_rgb(255, 196, 54),
            Color32::from_rgb(255, 120, 48),
        ),
        IconKind::Ban => (
            Color32::from_rgb(255, 86, 98),
            Color32::from_rgb(255, 174, 120),
        ),
        IconKind::Lock => (
            Color32::from_rgb(168, 182, 204),
            Color32::from_rgb(245, 197, 66),
        ),
        IconKind::Hourglass => (
            Color32::from_rgb(245, 197, 66),
            Color32::from_rgb(104, 218, 255),
        ),

        // 常用操作
        IconKind::Search => (
            Color32::from_rgb(92, 212, 245),
            Color32::from_rgb(224, 248, 255),
        ),
        IconKind::Save => (
            Color32::from_rgb(66, 208, 238),
            Color32::from_rgb(220, 248, 255),
        ),
        IconKind::Folder => (
            Color32::from_rgb(64, 214, 146),
            Color32::from_rgb(255, 222, 118),
        ),
        IconKind::Trash => (
            Color32::from_rgb(255, 98, 108),
            Color32::from_rgb(255, 196, 160),
        ),
        IconKind::Refresh => (
            Color32::from_rgb(82, 216, 242),
            Color32::from_rgb(176, 246, 255),
        ),
        IconKind::Clipboard => (
            Color32::from_rgb(86, 188, 255),
            Color32::from_rgb(255, 208, 96),
        ),
        IconKind::Camera => (
            Color32::from_rgb(92, 212, 245),
            Color32::from_rgb(255, 214, 102),
        ),
        IconKind::Play => (
            Color32::from_rgb(76, 224, 144),
            Color32::from_rgb(206, 255, 226),
        ),
        IconKind::Pause => (
            Color32::from_rgb(245, 197, 66),
            Color32::from_rgb(255, 238, 166),
        ),
        IconKind::Timer => (
            Color32::from_rgb(92, 212, 245),
            Color32::from_rgb(255, 200, 96),
        ),

        // 功能與領域
        IconKind::Bug => (
            Color32::from_rgb(255, 108, 92),
            Color32::from_rgb(255, 206, 86),
        ),
        IconKind::Moon => (
            Color32::from_rgb(196, 178, 255),
            Color32::from_rgb(255, 240, 170),
        ),
        IconKind::Sword => (
            Color32::from_rgb(120, 204, 255),
            Color32::from_rgb(245, 197, 66),
        ),
        IconKind::Sparkle => (
            Color32::from_rgb(255, 214, 92),
            Color32::from_rgb(255, 248, 214),
        ),
        IconKind::Gem => (
            Color32::from_rgb(86, 212, 255),
            Color32::from_rgb(214, 148, 255),
        ),
        IconKind::Bolt => (
            Color32::from_rgb(255, 216, 72),
            Color32::from_rgb(120, 224, 255),
        ),
        IconKind::Chart => (
            Color32::from_rgb(82, 212, 168),
            Color32::from_rgb(255, 208, 92),
        ),
        IconKind::AiCore => (
            Color32::from_rgb(92, 220, 255),
            Color32::from_rgb(190, 130, 255),
        ),
        IconKind::Dice => (
            Color32::from_rgb(235, 140, 255),
            Color32::from_rgb(255, 232, 130),
        ),
        IconKind::Target => (
            Color32::from_rgb(255, 108, 96),
            Color32::from_rgb(255, 226, 132),
        ),
        IconKind::Eye => (
            Color32::from_rgb(92, 212, 245),
            Color32::from_rgb(228, 248, 255),
        ),
        IconKind::Doc => (
            Color32::from_rgb(140, 198, 255),
            Color32::from_rgb(226, 242, 255),
        ),
        IconKind::Link => (
            Color32::from_rgb(92, 212, 245),
            Color32::from_rgb(176, 152, 255),
        ),
        IconKind::Bulb => (
            Color32::from_rgb(255, 214, 78),
            Color32::from_rgb(255, 246, 198),
        ),
        IconKind::BoxPkg => (
            Color32::from_rgb(255, 152, 56),
            Color32::from_rgb(255, 224, 132),
        ),
        IconKind::Wrench => (
            Color32::from_rgb(142, 196, 235),
            Color32::from_rgb(255, 192, 86),
        ),
    }
}

/// 單色繪製（保留向下相容）
pub fn paint(painter: &Painter, rect: Rect, kind: IconKind, color: Color32) {
    paint_duo(painter, rect, kind, color, color);
}

/// 依 `intensity` (0.0 = 柔和單色, 1.0 = 全彩雙色) 平滑混色繪製
pub fn paint_colorful(painter: &Painter, rect: Rect, kind: IconKind, intensity: f32, muted: Color32) {
    let (primary, accent) = palette(kind);
    let c1 = lerp_color(muted, primary, intensity);
    let c2 = lerp_color(muted, accent, intensity);
    paint_duo(painter, rect, kind, c1, c2);
}

/// 雙色繪製（主體 `primary` + 亮點/內芯/符文 `accent`）
pub fn paint_duo(painter: &Painter, rect: Rect, kind: IconKind, primary: Color32, accent: Color32) {
    let s = rect.width().min(rect.height()).max(8.0);
    let ox = rect.center().x - s * 0.5;
    let oy = rect.center().y - s * 0.5;
    let p = |x: f32, y: f32| egui::pos2(ox + x / 24.0 * s, oy + y / 24.0 * s);
    let lw = (s / 24.0 * 1.85).clamp(1.1, 3.2);
    let lw_thin = (lw * 0.78).max(1.0);
    let st = Stroke::new(lw, primary);
    let st_thin = Stroke::new(lw_thin, accent);
    let fill_soft = primary.gamma_multiply(0.28);
    let fill_mid = accent.gamma_multiply(0.68);
    let fill_accent_soft = accent.gamma_multiply(0.32);

    match kind {
        IconKind::Flame => {
            let outer = vec![
                p(12.2, 2.2),
                p(15.6, 6.2),
                p(18.6, 10.6),
                p(18.8, 15.0),
                p(16.6, 19.2),
                p(12.0, 21.4),
                p(7.4, 19.2),
                p(5.2, 15.0),
                p(5.8, 10.8),
                p(8.4, 7.6),
                p(9.6, 9.8),
                p(11.0, 5.8),
            ];
            painter.add(Shape::convex_polygon(outer.clone(), fill_soft, Stroke::NONE));
            painter.add(Shape::closed_line(outer, st));
            // 明亮金色內焰
            let inner = vec![
                p(12.0, 10.2),
                p(14.8, 13.8),
                p(14.3, 17.4),
                p(12.0, 19.2),
                p(9.7, 17.4),
                p(9.2, 13.8),
            ];
            painter.add(Shape::convex_polygon(inner, fill_mid, Stroke::NONE));
        }
        IconKind::Star => {
            let cx = 12.0;
            let cy = 12.2;
            let mut pts = Vec::with_capacity(10);
            for i in 0..10 {
                let angle = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
                let r = if i % 2 == 0 { 9.2 } else { 4.1 };
                pts.push(p(cx + r * angle.cos(), cy + r * angle.sin()));
            }
            painter.add(Shape::convex_polygon(pts.clone(), fill_soft, Stroke::NONE));
            painter.add(Shape::closed_line(pts, st));
            painter.circle_filled(p(cx, cy), s / 24.0 * 2.1, accent);
        }
        IconKind::Slate => {
            let outer = vec![
                p(6.5, 3.0),
                p(17.5, 3.0),
                p(20.5, 7.0),
                p(19.0, 20.5),
                p(5.0, 20.5),
                p(3.5, 7.0),
            ];
            painter.add(Shape::convex_polygon(outer.clone(), fill_soft, Stroke::NONE));
            painter.add(Shape::closed_line(outer, st));
            // 冰青色石板符文菱形
            let diamond = vec![p(12.0, 6.2), p(15.4, 11.8), p(12.0, 17.2), p(8.6, 11.8)];
            painter.add(Shape::convex_polygon(diamond.clone(), fill_accent_soft, Stroke::NONE));
            painter.add(Shape::closed_line(diamond, st_thin));
            painter.circle_filled(p(12.0, 11.8), s / 24.0 * 1.5, accent);
        }
        IconKind::Paw => {
            let pad = vec![
                p(12.0, 12.2),
                p(15.2, 14.0),
                p(16.6, 17.2),
                p(15.0, 19.8),
                p(12.0, 19.0),
                p(9.0, 19.8),
                p(7.4, 17.2),
                p(8.8, 14.0),
            ];
            painter.add(Shape::convex_polygon(pad, fill_mid, Stroke::new(lw_thin, primary)));
            painter.circle_filled(p(6.2, 10.6), s / 24.0 * 2.0, primary);
            painter.circle_filled(p(9.8, 6.8), s / 24.0 * 2.1, primary);
            painter.circle_filled(p(14.2, 6.8), s / 24.0 * 2.1, primary);
            painter.circle_filled(p(17.8, 10.6), s / 24.0 * 2.0, primary);
        }
        IconKind::Shield => {
            let pts = vec![
                p(12.0, 2.8),
                p(19.6, 5.8),
                p(19.0, 12.8),
                p(16.2, 17.8),
                p(12.0, 21.2),
                p(7.8, 17.8),
                p(5.0, 12.8),
                p(4.4, 5.8),
            ];
            painter.add(Shape::convex_polygon(pts.clone(), fill_soft, Stroke::NONE));
            painter.add(Shape::closed_line(pts, st));
            // 金色十字徽章
            painter.line_segment([p(12.0, 6.2), p(12.0, 17.6)], Stroke::new(lw * 1.05, accent));
            painter.line_segment([p(7.8, 11.2), p(16.2, 11.2)], Stroke::new(lw * 1.05, accent));
        }
        IconKind::Gear => {
            let r_outer = s / 24.0 * 9.0;
            let r_inner = s / 24.0 * 6.5;
            let center = p(12.0, 12.0);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::FRAC_PI_4;
                let p1 = egui::pos2(center.x + a.cos() * r_inner, center.y + a.sin() * r_inner);
                let p2 = egui::pos2(center.x + a.cos() * r_outer, center.y + a.sin() * r_outer);
                painter.line_segment([p1, p2], Stroke::new(lw * 1.45, primary));
            }
            painter.circle_filled(center, r_inner, fill_soft);
            painter.circle_stroke(center, r_inner, st);
            painter.circle_filled(center, s / 24.0 * 2.4, fill_accent_soft);
            painter.circle_stroke(center, s / 24.0 * 2.8, st_thin);
        }
        IconKind::Check => {
            painter.circle_filled(p(12.0, 12.0), s / 24.0 * 8.4, fill_soft);
            painter.add(Shape::line(vec![p(5.2, 12.6), p(10.0, 17.4), p(19.0, 7.0)], Stroke::new(lw * 1.15, primary)));
            painter.circle_filled(p(19.0, 7.0), s / 24.0 * 1.1, accent);
        }
        IconKind::Cross => {
            painter.line_segment([p(6.2, 6.2), p(17.8, 17.8)], st);
            painter.line_segment([p(17.8, 6.2), p(6.2, 17.8)], Stroke::new(lw, accent));
        }
        IconKind::Warn => {
            let tri = vec![p(12.0, 3.6), p(21.0, 19.6), p(3.0, 19.6)];
            painter.add(Shape::convex_polygon(tri.clone(), fill_soft, Stroke::NONE));
            painter.add(Shape::closed_line(tri, st));
            painter.line_segment([p(12.0, 9.2), p(12.0, 14.2)], Stroke::new(lw, accent));
            painter.circle_filled(p(12.0, 17.0), s / 24.0 * 1.3, accent);
        }
        IconKind::Ban => {
            let c = p(12.0, 12.0);
            let r = s / 24.0 * 8.4;
            painter.circle_filled(c, r, fill_soft);
            painter.circle_stroke(c, r, st);
            painter.line_segment([p(6.2, 17.8), p(17.8, 6.2)], Stroke::new(lw, accent));
        }
        IconKind::Lock => {
            let body = Rect::from_min_max(p(5.5, 10.8), p(18.5, 20.5));
            painter.rect_filled(body, Rounding::same(s / 24.0 * 2.0), fill_soft);
            painter.rect_stroke(body, Rounding::same(s / 24.0 * 2.0), st);
            let shackle = vec![
                p(8.2, 10.8),
                p(8.2, 7.6),
                p(9.6, 5.2),
                p(12.0, 4.4),
                p(14.4, 5.2),
                p(15.8, 7.6),
                p(15.8, 10.8),
            ];
            painter.add(Shape::line(shackle, st));
            painter.circle_filled(p(12.0, 15.2), s / 24.0 * 1.7, accent);
        }
        IconKind::Hourglass => {
            painter.line_segment([p(6.5, 3.8), p(17.5, 3.8)], st);
            painter.line_segment([p(6.5, 20.2), p(17.5, 20.2)], st);
            painter.add(Shape::line(
                vec![p(7.5, 3.8), p(7.5, 7.8), p(12.0, 12.0), p(16.5, 7.8), p(16.5, 3.8)],
                Stroke::new(lw_thin, primary),
            ));
            painter.add(Shape::line(
                vec![p(7.5, 20.2), p(7.5, 16.2), p(12.0, 12.0), p(16.5, 16.2), p(16.5, 20.2)],
                Stroke::new(lw_thin, primary),
            ));
            painter.add(Shape::convex_polygon(
                vec![p(9.4, 19.6), p(14.6, 19.6), p(12.0, 15.2)],
                fill_mid,
                Stroke::NONE,
            ));
        }
        IconKind::Search => {
            painter.circle_filled(p(10.6, 10.6), s / 24.0 * 6.0, fill_soft);
            painter.circle_stroke(p(10.6, 10.6), s / 24.0 * 6.0, st);
            painter.line_segment([p(15.2, 15.2), p(20.0, 20.0)], Stroke::new(lw * 1.2, accent));
        }
        IconKind::Save => {
            let body = Rect::from_min_max(p(4.2, 4.2), p(19.8, 19.8));
            painter.rect_filled(body, Rounding::same(s / 24.0 * 1.8), fill_soft);
            painter.rect_stroke(body, Rounding::same(s / 24.0 * 1.8), st);
            painter.rect_filled(Rect::from_min_max(p(8.0, 4.2), p(15.6, 9.2)), Rounding::ZERO, fill_mid);
            painter.rect_stroke(Rect::from_min_max(p(8.0, 4.2), p(15.6, 9.2)), Rounding::ZERO, st_thin);
            painter.rect_filled(Rect::from_min_max(p(7.6, 13.4), p(16.4, 19.8)), Rounding::ZERO, fill_accent_soft);
            painter.rect_stroke(Rect::from_min_max(p(7.6, 13.4), p(16.4, 19.8)), Rounding::ZERO, st_thin);
        }
        IconKind::Folder => {
            let tab = vec![p(3.6, 6.2), p(9.4, 6.2), p(11.4, 8.6), p(3.6, 8.6)];
            painter.add(Shape::convex_polygon(tab, fill_mid, Stroke::NONE));
            let pts = vec![
                p(3.6, 6.2),
                p(9.4, 6.2),
                p(11.4, 8.6),
                p(20.4, 8.6),
                p(20.4, 19.0),
                p(3.6, 19.0),
            ];
            painter.add(Shape::convex_polygon(pts.clone(), fill_soft, Stroke::NONE));
            painter.add(Shape::closed_line(pts, st));
            painter.line_segment([p(6.4, 12.2), p(17.6, 12.2)], st_thin);
        }
        IconKind::Trash => {
            painter.line_segment([p(4.4, 6.8), p(19.6, 6.8)], st);
            painter.add(Shape::line(
                vec![p(9.2, 6.8), p(9.2, 4.2), p(14.8, 4.2), p(14.8, 6.8)],
                st_thin,
            ));
            let bin = vec![p(6.4, 6.8), p(17.6, 6.8), p(16.4, 20.0), p(7.6, 20.0)];
            painter.add(Shape::convex_polygon(bin.clone(), fill_soft, Stroke::NONE));
            painter.add(Shape::closed_line(bin, st));
            painter.line_segment([p(10.2, 10.2), p(10.6, 17.0)], st_thin);
            painter.line_segment([p(13.8, 10.2), p(13.4, 17.0)], st_thin);
        }
        IconKind::Refresh => {
            let c = p(12.0, 12.0);
            let r = s / 24.0 * 7.4;
            let mut pts = Vec::new();
            for i in 0..=16 {
                let a = -0.5 + i as f32 * 0.32;
                pts.push(egui::pos2(c.x + a.cos() * r, c.y + a.sin() * r));
            }
            painter.add(Shape::line(pts, st));
            painter.add(Shape::convex_polygon(
                vec![p(18.8, 4.6), p(19.4, 9.8), p(14.4, 8.2)],
                accent,
                Stroke::NONE,
            ));
        }
        IconKind::Clipboard => {
            let body = Rect::from_min_max(p(5.2, 5.4), p(18.8, 20.6));
            painter.rect_filled(body, Rounding::same(s / 24.0 * 1.6), fill_soft);
            painter.rect_stroke(body, Rounding::same(s / 24.0 * 1.6), st);
            painter.rect_filled(Rect::from_min_max(p(9.0, 3.2), p(15.0, 6.8)), Rounding::same(2.0), accent);
            painter.line_segment([p(8.4, 11.2), p(15.6, 11.2)], Stroke::new(lw_thin, primary));
            painter.line_segment([p(8.4, 14.8), p(15.6, 14.8)], Stroke::new(lw_thin, primary));
            painter.line_segment([p(8.4, 18.0), p(12.8, 18.0)], Stroke::new(lw_thin, accent));
        }
        IconKind::Camera => {
            let body = Rect::from_min_max(p(3.2, 7.6), p(20.8, 19.2));
            painter.rect_filled(body, Rounding::same(s / 24.0 * 2.0), fill_soft);
            painter.rect_stroke(body, Rounding::same(s / 24.0 * 2.0), st);
            painter.add(Shape::line(
                vec![p(8.0, 7.6), p(9.6, 4.8), p(14.4, 4.8), p(16.0, 7.6)],
                Stroke::new(lw_thin, primary),
            ));
            painter.circle_filled(p(12.0, 13.4), s / 24.0 * 2.2, fill_accent_soft);
            painter.circle_stroke(p(12.0, 13.4), s / 24.0 * 3.4, st_thin);
        }
        IconKind::Play => {
            let pts = vec![p(7.2, 4.8), p(19.6, 12.0), p(7.2, 19.2)];
            painter.add(Shape::convex_polygon(pts.clone(), fill_mid, Stroke::NONE));
            painter.add(Shape::closed_line(pts, st));
        }
        IconKind::Pause => {
            let l = Rect::from_min_max(p(6.4, 4.8), p(10.2, 19.2));
            let r = Rect::from_min_max(p(13.8, 4.8), p(17.6, 19.2));
            painter.rect_filled(l, Rounding::same(1.5), fill_mid);
            painter.rect_stroke(l, Rounding::same(1.5), st);
            painter.rect_filled(r, Rounding::same(1.5), fill_mid);
            painter.rect_stroke(r, Rounding::same(1.5), st);
        }
        IconKind::Timer => {
            painter.line_segment([p(9.2, 3.0), p(14.8, 3.0)], st_thin);
            painter.circle_filled(p(12.0, 13.2), s / 24.0 * 7.6, fill_soft);
            painter.circle_stroke(p(12.0, 13.2), s / 24.0 * 7.6, st);
            painter.line_segment([p(12.0, 13.2), p(12.0, 8.6)], st_thin);
            painter.line_segment([p(12.0, 13.2), p(15.6, 14.8)], st_thin);
        }
        IconKind::Bug => {
            painter.circle_filled(p(12.0, 13.8), s / 24.0 * 5.6, fill_soft);
            painter.circle_stroke(p(12.0, 13.8), s / 24.0 * 5.6, st);
            painter.line_segment([p(12.0, 8.2), p(12.0, 19.4)], Stroke::new(lw_thin, primary));
            painter.circle_filled(p(9.8, 12.6), s / 24.0 * 1.15, accent);
            painter.circle_filled(p(14.2, 12.6), s / 24.0 * 1.15, accent);
            painter.circle_filled(p(12.0, 7.2), s / 24.0 * 2.2, primary);
            painter.line_segment([p(10.4, 5.4), p(8.4, 3.4)], st_thin);
            painter.line_segment([p(13.6, 5.4), p(15.6, 3.4)], st_thin);
            painter.line_segment([p(6.4, 11.4), p(3.8, 10.2)], st_thin);
            painter.line_segment([p(17.6, 11.4), p(20.2, 10.2)], st_thin);
            painter.line_segment([p(6.0, 14.2), p(3.4, 14.2)], st_thin);
            painter.line_segment([p(18.0, 14.2), p(20.6, 14.2)], st_thin);
            painter.line_segment([p(6.8, 17.0), p(4.4, 18.8)], st_thin);
            painter.line_segment([p(17.2, 17.0), p(19.6, 18.8)], st_thin);
        }
        IconKind::Moon => {
            let pts = vec![
                p(15.2, 3.8),
                p(10.6, 5.4),
                p(6.8, 9.6),
                p(6.6, 14.8),
                p(10.0, 19.0),
                p(15.6, 20.4),
                p(19.4, 18.2),
                p(14.6, 17.0),
                p(11.6, 13.4),
                p(11.8, 8.2),
            ];
            painter.add(Shape::convex_polygon(pts.clone(), fill_soft, Stroke::NONE));
            painter.add(Shape::closed_line(pts, st));
            painter.circle_filled(p(17.6, 7.6), s / 24.0 * 1.4, accent);
        }
        IconKind::Sword => {
            painter.line_segment([p(18.8, 4.4), p(9.0, 14.2)], Stroke::new(lw * 1.2, primary));
            painter.line_segment([p(19.4, 4.4), p(16.6, 4.4)], Stroke::new(lw_thin, primary));
            painter.line_segment([p(19.4, 4.4), p(19.4, 7.2)], Stroke::new(lw_thin, primary));
            painter.line_segment([p(6.6, 11.8), p(12.2, 17.4)], Stroke::new(lw, accent));
            painter.line_segment([p(8.2, 15.8), p(4.4, 19.6)], Stroke::new(lw, accent));
        }
        IconKind::Sparkle => {
            let pts = vec![
                p(12.0, 2.8),
                p(14.2, 9.8),
                p(21.2, 12.0),
                p(14.2, 14.2),
                p(12.0, 21.2),
                p(9.8, 14.2),
                p(2.8, 12.0),
                p(9.8, 9.8),
            ];
            painter.add(Shape::convex_polygon(pts.clone(), fill_mid, Stroke::NONE));
            painter.add(Shape::closed_line(pts, Stroke::new(lw_thin, primary)));
        }
        IconKind::Gem => {
            let pts = vec![
                p(7.0, 5.2),
                p(17.0, 5.2),
                p(20.6, 10.0),
                p(12.0, 20.2),
                p(3.4, 10.0),
            ];
            painter.add(Shape::convex_polygon(pts.clone(), fill_soft, Stroke::NONE));
            painter.add(Shape::closed_line(pts, st));
            painter.line_segment([p(3.4, 10.0), p(20.6, 10.0)], st_thin);
            painter.line_segment([p(12.0, 5.2), p(8.8, 10.0)], st_thin);
            painter.line_segment([p(12.0, 5.2), p(15.2, 10.0)], st_thin);
            painter.line_segment([p(8.8, 10.0), p(12.0, 20.2)], st_thin);
            painter.line_segment([p(15.2, 10.0), p(12.0, 20.2)], st_thin);
        }
        IconKind::Bolt => {
            let pts = vec![
                p(13.6, 2.8),
                p(5.8, 13.0),
                p(11.6, 13.0),
                p(10.0, 21.2),
                p(18.2, 10.6),
                p(12.4, 10.6),
            ];
            painter.add(Shape::convex_polygon(pts.clone(), fill_mid, Stroke::NONE));
            painter.add(Shape::closed_line(pts, st_thin));
        }
        IconKind::Chart => {
            painter.line_segment([p(4.2, 19.6), p(20.0, 19.6)], Stroke::new(lw_thin, primary));
            painter.rect_filled(Rect::from_min_max(p(6.0, 13.0), p(9.2, 19.6)), Rounding::ZERO, fill_soft);
            painter.rect_filled(Rect::from_min_max(p(10.8, 8.8), p(14.0, 19.6)), Rounding::ZERO, primary.gamma_multiply(0.75));
            painter.rect_filled(Rect::from_min_max(p(15.6, 5.0), p(18.8, 19.6)), Rounding::ZERO, accent);
        }
        IconKind::AiCore => {
            let mut hex = Vec::with_capacity(6);
            for i in 0..6 {
                let a = i as f32 * std::f32::consts::FRAC_PI_3 - std::f32::consts::FRAC_PI_6;
                hex.push(p(12.0 + 8.6 * a.cos(), 12.0 + 8.6 * a.sin()));
            }
            painter.add(Shape::convex_polygon(hex.clone(), fill_soft, Stroke::NONE));
            painter.add(Shape::closed_line(hex, st));
            painter.circle_filled(p(12.0, 12.0), s / 24.0 * 3.0, accent);
            for i in 0..3 {
                let a = i as f32 * 2.0 * std::f32::consts::FRAC_PI_3;
                painter.line_segment(
                    [p(12.0 + 3.8 * a.cos(), 12.0 + 3.8 * a.sin()), p(12.0 + 7.2 * a.cos(), 12.0 + 7.2 * a.sin())],
                    st_thin,
                );
            }
        }
        IconKind::Dice => {
            let body = Rect::from_min_max(p(4.4, 4.4), p(19.6, 19.6));
            painter.rect_filled(body, Rounding::same(s / 24.0 * 3.0), fill_soft);
            painter.rect_stroke(body, Rounding::same(s / 24.0 * 3.0), st);
            let r = s / 24.0 * 1.4;
            painter.circle_filled(p(8.6, 8.6), r, accent);
            painter.circle_filled(p(15.4, 8.6), r, accent);
            painter.circle_filled(p(12.0, 12.0), r, primary);
            painter.circle_filled(p(8.6, 15.4), r, accent);
            painter.circle_filled(p(15.4, 15.4), r, accent);
        }
        IconKind::Target => {
            painter.circle_stroke(p(12.0, 12.0), s / 24.0 * 8.6, st);
            painter.circle_stroke(p(12.0, 12.0), s / 24.0 * 4.8, st_thin);
            painter.circle_filled(p(12.0, 12.0), s / 24.0 * 2.2, accent);
        }
        IconKind::Eye => {
            let top = vec![p(2.8, 12.0), p(7.6, 6.8), p(12.0, 5.8), p(16.4, 6.8), p(21.2, 12.0)];
            let bot = vec![p(2.8, 12.0), p(7.6, 17.2), p(12.0, 18.2), p(16.4, 17.2), p(21.2, 12.0)];
            painter.add(Shape::line(top, st));
            painter.add(Shape::line(bot, st));
            painter.circle_filled(p(12.0, 12.0), s / 24.0 * 3.0, fill_mid);
            painter.circle_stroke(p(12.0, 12.0), s / 24.0 * 3.0, st_thin);
        }
        IconKind::Doc => {
            let body = vec![p(5.8, 3.6), p(14.6, 3.6), p(18.6, 7.6), p(18.6, 20.4), p(5.8, 20.4)];
            painter.add(Shape::convex_polygon(body.clone(), fill_soft, Stroke::NONE));
            painter.add(Shape::closed_line(body, st));
            painter.line_segment([p(8.8, 11.4), p(15.6, 11.4)], st_thin);
            painter.line_segment([p(8.8, 14.8), p(15.6, 14.8)], st_thin);
            painter.line_segment([p(8.8, 17.8), p(13.0, 17.8)], st_thin);
        }
        IconKind::Link => {
            let r1 = Rect::from_min_max(p(4.0, 10.6), p(13.0, 16.4));
            let r2 = Rect::from_min_max(p(11.0, 7.6), p(20.0, 13.4));
            painter.rect_stroke(r1, Rounding::same(s / 24.0 * 3.0), st);
            painter.rect_stroke(r2, Rounding::same(s / 24.0 * 3.0), Stroke::new(lw, accent));
        }
        IconKind::Bulb => {
            painter.circle_filled(p(12.0, 9.6), s / 24.0 * 6.0, fill_mid);
            painter.circle_stroke(p(12.0, 9.6), s / 24.0 * 6.0, st);
            painter.line_segment([p(9.2, 16.8), p(14.8, 16.8)], st);
            painter.line_segment([p(9.8, 19.6), p(14.2, 19.6)], st_thin);
        }
        IconKind::BoxPkg => {
            let pts = vec![p(12.0, 3.4), p(20.2, 7.8), p(20.2, 16.4), p(12.0, 20.6), p(3.8, 16.4), p(3.8, 7.8)];
            painter.add(Shape::convex_polygon(pts.clone(), fill_soft, Stroke::NONE));
            painter.add(Shape::closed_line(pts, st));
            painter.line_segment([p(3.8, 7.8), p(12.0, 12.2)], st_thin);
            painter.line_segment([p(20.2, 7.8), p(12.0, 12.2)], st_thin);
            painter.line_segment([p(12.0, 12.2), p(12.0, 20.6)], st_thin);
        }
        IconKind::Wrench => {
            painter.line_segment([p(6.4, 17.6), p(15.2, 8.8)], Stroke::new(lw * 1.4, primary));
            painter.circle_stroke(p(16.6, 7.4), s / 24.0 * 3.6, Stroke::new(lw, accent));
            painter.circle_filled(p(5.8, 18.2), s / 24.0 * 1.6, accent);
        }
    }
}

/// 在 UI layout 中配置固定大小的圖示並繪製
#[allow(dead_code)]
pub fn draw(ui: &mut egui::Ui, kind: IconKind, size: f32, color: Color32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    paint(ui.painter(), rect, kind, color);
    resp
}

/// 在 UI layout 中配置固定大小的圖示並以專屬雙色盤繪製（零 Emoji 缺字風險）
#[allow(dead_code)]
pub fn draw_duo(ui: &mut egui::Ui, kind: IconKind, size: f32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    let (p_col, a_col) = palette(kind);
    paint_duo(ui.painter(), rect, kind, p_col, a_col);
    resp
}

/// 繪製「圖示 + 文字」水平標籤
#[allow(dead_code)]
pub fn label(ui: &mut egui::Ui, kind: IconKind, size: f32, icon_color: Color32, text: impl Into<egui::WidgetText>) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        draw(ui, kind, size, icon_color);
        ui.label(text);
    });
}

/// 繪製帶有雙色向量圖示的按鈕（零 Emoji 缺字風險，任意 DPI 銳利對齊）
#[allow(clippy::too_many_arguments)]
pub fn button(
    ui: &mut egui::Ui,
    kind: IconKind,
    text: &str,
    icon_size: f32,
    text_size: f32,
    fg: Color32,
    fill: Color32,
    stroke: Stroke,
    rounding: Rounding,
    padding: Vec2,
    enabled: bool,
) -> egui::Response {
    button_min_width(
        ui, kind, text, icon_size, text_size, fg, fill, stroke, rounding, padding, 0.0, enabled,
    )
}

/// 繪製可指定最小寬度並將圖文置中的雙色向量圖示按鈕
#[allow(clippy::too_many_arguments)]
pub fn button_min_width(
    ui: &mut egui::Ui,
    kind: IconKind,
    text: &str,
    icon_size: f32,
    text_size: f32,
    fg: Color32,
    fill: Color32,
    stroke: Stroke,
    rounding: Rounding,
    padding: Vec2,
    min_width: f32,
    enabled: bool,
) -> egui::Response {
    let font_id = egui::FontId::proportional(text_size);
    let galley = ui.fonts(|f| f.layout_no_wrap(text.to_owned(), font_id, fg));
    let gap = 5.5;
    let content_w = icon_size + gap + galley.size().x;
    let content_h = icon_size.max(galley.size().y);
    let desired = Vec2::new(
        (content_w + padding.x * 2.0).max(min_width),
        content_h + padding.y * 2.0,
    );
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(desired, sense);

    if ui.is_rect_visible(rect) {
        let hover_t = ui
            .ctx()
            .animate_bool_with_time(resp.id.with("icon_btn_hover"), enabled && resp.hovered(), 0.12);
        let active = enabled && resp.is_pointer_button_down_on();
        let brighten = if active { 14.0 } else { 26.0 * hover_t } as u8;
        let bg = Color32::from_rgba_unmultiplied(
            fill.r().saturating_add(brighten),
            fill.g().saturating_add(brighten),
            fill.b().saturating_add(brighten),
            fill.a(),
        );
        let border = Stroke::new(stroke.width, stroke.color.gamma_multiply(1.0 + 0.25 * hover_t));

        ui.painter().rect_filled(rect, rounding, bg);
        ui.painter().rect_stroke(rect, rounding, border);

        let start_x = rect.center().x - content_w * 0.5;
        let icon_rect = Rect::from_center_size(
            egui::pos2(start_x + icon_size * 0.5, rect.center().y),
            Vec2::splat(icon_size),
        );
        if enabled {
            let (p_col, a_col) = palette(kind);
            // 啟用時以專屬雙色盤呈現，並柔和融合按鈕文字色
            paint_duo(
                ui.painter(),
                icon_rect,
                kind,
                lerp_color(fg, p_col, 0.72),
                a_col,
            );
        } else {
            paint(ui.painter(), icon_rect, kind, fg);
        }
        ui.painter().galley(
            egui::pos2(start_x + icon_size + gap, rect.center().y - galley.size().y * 0.5),
            galley,
            fg,
        );
    }

    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// 繪製固定高度的雙色向量圖示按鈕（確保橫列所有按鈕與膠囊像素級齊高）
#[allow(clippy::too_many_arguments)]
pub fn button_fixed_height(
    ui: &mut egui::Ui,
    kind: IconKind,
    text: &str,
    icon_size: f32,
    text_size: f32,
    fg: Color32,
    fill: Color32,
    stroke: Stroke,
    rounding: Rounding,
    pad_x: f32,
    fixed_height: f32,
    enabled: bool,
) -> egui::Response {
    let font_id = egui::FontId::proportional(text_size);
    let galley = ui.fonts(|f| f.layout_no_wrap(text.to_owned(), font_id, fg));
    let gap = 5.0;
    let content_w = icon_size + gap + galley.size().x;
    let desired = Vec2::new(content_w + pad_x * 2.0, fixed_height);
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(desired, sense);

    if ui.is_rect_visible(rect) {
        let hover_t = ui
            .ctx()
            .animate_bool_with_time(resp.id.with("icon_btn_fh_hover"), enabled && resp.hovered(), 0.12);
        let active = enabled && resp.is_pointer_button_down_on();
        let brighten = if active { 14.0 } else { 26.0 * hover_t } as u8;
        let bg = Color32::from_rgba_unmultiplied(
            fill.r().saturating_add(brighten),
            fill.g().saturating_add(brighten),
            fill.b().saturating_add(brighten),
            fill.a(),
        );
        let border = Stroke::new(stroke.width, stroke.color.gamma_multiply(1.0 + 0.25 * hover_t));

        ui.painter().rect_filled(rect, rounding, bg);
        ui.painter().rect_stroke(rect, rounding, border);

        let start_x = rect.center().x - content_w * 0.5;
        let icon_rect = Rect::from_center_size(
            egui::pos2(start_x + icon_size * 0.5, rect.center().y),
            Vec2::splat(icon_size),
        );
        if enabled {
            let (p_col, a_col) = palette(kind);
            paint_duo(
                ui.painter(),
                icon_rect,
                kind,
                lerp_color(fg, p_col, 0.72),
                a_col,
            );
        } else {
            paint(ui.painter(), icon_rect, kind, fg);
        }
        ui.painter().galley(
            egui::pos2(start_x + icon_size + gap, rect.center().y - galley.size().y * 0.5),
            galley,
            fg,
        );
    }

    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// 繪製固定正方形尺寸的深色金屬圖示按鈕（支援懸停變色平滑過渡，供標頭關閉鈕等使用）
#[allow(clippy::too_many_arguments)]
pub fn icon_square_button(
    ui: &mut egui::Ui,
    kind: IconKind,
    icon_size: f32,
    size: f32,
    fg: Color32,
    fill: Color32,
    stroke: Stroke,
    hover_fg: Color32,
    hover_fill: Color32,
    hover_stroke: Stroke,
    rounding: Rounding,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let hover_t = ui
            .ctx()
            .animate_bool_with_time(resp.id.with("icon_sq_btn_hover"), resp.hovered(), 0.12);
        let bg = lerp_color(fill, hover_fill, hover_t);
        let br_col = lerp_color(stroke.color, hover_stroke.color, hover_t);
        let br_w = stroke.width + (hover_stroke.width - stroke.width) * hover_t;
        let icon_col = lerp_color(fg, hover_fg, hover_t);

        ui.painter().rect_filled(rect, rounding, bg);
        ui.painter().rect_stroke(rect, rounding, Stroke::new(br_w, br_col));
        let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(icon_size));
        paint(ui.painter(), icon_rect, kind, icon_col);
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}
