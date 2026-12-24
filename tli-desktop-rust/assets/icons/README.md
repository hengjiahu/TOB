# TOB 內建 UI 向量圖示集

本目錄存放 24×24 統一風格（線寬 `1.85`、半透明填色層）的向量圖示原始檔（SVG），並於 `src/ui_icons.rs` 提供零外部相依的 `egui::Painter` 即時繪製版本。

- **主導覽列（已接入 `src/app.rs`）**：`Flame`（軍械庫）、`Star`（天賦）、`Slate`（神格石板）、`Paw`（契靈天命）、`Shield`（追隨者）、`Gear`（設定）、`Trash`（重置）
- **狀態與警示**：`Check`、`Cross`、`Warn`、`Ban`、`Lock`、`Hourglass`
- **常用操作**：`Search`、`Save`、`Folder`、`Refresh`、`Clipboard`、`Camera`、`Play`、`Pause`、`Timer`
- **功能與領域**：`Bug`、`Moon`、`Sword`、`Sparkle`、`Gem`、`Bolt`、`Chart`、`AiCore`、`Dice`、`Target`、`Eye`、`Doc`、`Link`、`Bulb`、`BoxPkg`、`Wrench`

### 使用方式
```rust
// 在指定 rect 繪製
crate::ui_icons::paint(ui.painter(), rect, crate::ui_icons::IconKind::Flame, EMBER_ORANGE);

// 在 layout 中直接配置圖示或「圖示 + 文字」
crate::ui_icons::draw(ui, crate::ui_icons::IconKind::AiCore, 16.0, ARCANE_CYAN);
crate::ui_icons::label(ui, crate::ui_icons::IconKind::Warn, 14.0, EMBER_GOLD, "警告內容");
```

此設計不依賴系統 Emoji 字型或 `resvg`，可確保在任何 Windows 機器與 DPI 縮放下皆銳利顯示且絕不出現方框（□）。
