# SS14 賽季最終基準快照（SS14 Final Snapshot）

> 本文件紀錄 `hengjiahu/TOB`（`tli-desktop-rust`）於 **SS14 賽季最終階段** 的資料基準、驗證狀態與跨賽季（SS14 → SS15）遷移比對流程。

## 1. 基準資訊

| 欄位 | 數值 |
| --- | --- |
| 賽季代號 (`CURRENT_SEASON`) | `SS14` |
| 資料狀態 (`SEASON_DATA_STATUS`) | `Final` |
| 編年史篩選基準 (`TLIDB_SEASON_FILTER`) | `SS14賽季`（來源：`tlidb.com/tw`） |
| 應用程式版本 (`Cargo.toml`) | `v1.7.3` |
| 快照日期 | `2026-12-24` |
| 建立前基準分支 / Commit | `feat/weapon-panel-effective-stats`（基底 `c040080`：`Merge branch 'fix/weapon-damage-tower-seq' into main`） |
| 賽季封存分支建議 | `season/ss14-final`（**尚未建立**；待 SS14 修改提交並合併回 `main` 後再由維護者建立） |

## 2. 賽季標記接入點

- `tli-desktop-rust/src/season.rs`：集中定義 `CURRENT_SEASON`、`SEASON_DATA_STATUS`、`TLIDB_SEASON_FILTER`、`SEASON_BADGE`、`version_with_season()`、`window_title()`。
- `tli-desktop-rust/src/main.rs`：主視窗標題顯示 `v<version> · SS14 Final`。
- `tli-desktop-rust/src/app.rs`：
  - 底部狀態列版本徽章顯示 `v<version> (SS14 Final)`，滑鼠懸停提示 `SS14賽季 · Final`。
  - 「`🐞 回報問題`」表單與複製／送出 Google Form 的 `env_summary` 欄位自動帶入 `v<version> (SS14 Final) | 資料基準: SS14賽季 | ...`。

## 3. SS14 雙生天命與解析器最終調整摘要

- **`src/ocr.rs` & `src/calculator.rs`**：
  - `classify_element_tag()` 新增 `non_erosion`、`non_phys`、`non_fire`、`non_cold`、`non_lightning`、`non_elem` 反向屬性分類，修復「雙生天命：倀鬼」。
  - `gain_as_extra` 正則擴充支援可選 `非` 前綴與 `腐蝕`；`GainAsExtra` 展開對應來源屬性（`non_erosion` → 物理 / 閃電 / 冰冷 / 火焰）。
- **`src/tlidb_pacts.rs`**：
  - 移除已淘汰的舊賽季條目 `dual_kismet_destiny_27s_betrayal`（雙生天命：命運的背叛）。
  - 對齊 SS14 繁體中文現行版本：`倀鬼`、`指針`、`倒吊鳥`、`報喪女妖`。
- **`src/calculator.rs`（SS14 核心連動與條件開關）**：
  - 新增 `火羽 / 冰花 / 雷枝 / 岩心 / 暗月`（Lv.20 魔靈之源，吃魔靈之源效果%）、`針鼴 / 蝮蛇`（Lv.20 精密銳利／侵蝕貫注，吃貫注效果%）、`大圖書館`（依盤上不同名天命數）、`三眼貓`（同時受光環/貫注/魔靈之源影響）。
  - 在 `discover_conditional_debuffs()` 加入條件式雙生天命勾選開關：`山洪`、`女巫之釜`、`倒吊鳥`、`指針`、`石中火`、`破殼`、`絕影`、`破空之箭`、`萬鈞之箭`、`報喪女妖`、`蟻後`。
- **`src/pact_ui.rs`**：
  - 新增 `destiny_tag_filter`、`DUAL_KISMET_FILTER_TAGS`（12 個標籤）與 `dual_kismet_tags()` 多標籤分類晶片。
- **`tests/core_tests.rs`**：
  - 新增 `test_dual_kismet_wraith_and_audit` 驗證 `倀鬼` 解析、DPS 提升，並列印全部雙生天命 `FULL / PARTIAL / UNCLASSIFIED` 盤點結果。

## 4. SS14 → SS15 賽季遷移與差異比對流程

當火炬編年史 (`tlidb.com/tw`) 開放 `SS15賽季` 資料時，依下列步驟執行：

1. **封存 SS14 基準**
   - 確認 SS14 所有修正已合併進 `main` 且 `cargo test --test core_tests` 通過。
   - 建立封存分支（不要手動打 Git tag，避免干擾自動發版 CI）：
     ```powershell
     git checkout main
     git pull origin main
     git checkout -b season/ss14-final
     git push -u origin season/ss14-final
     ```
2. **切出 SS15 開發分支**
   - 從 `main` 切出 `feat/ss15-season-sync`。
3. **更新編年史資料與差異比對**
   - 以 `tlidb.com/tw` 的 `SS15賽季` 頁為唯一準繩，比對並更新：
     - `src/tlidb_pacts.rs`（移除淘汰天命、更新改版詞條、補齊新雙生天命）
     - `src/tlidb_skills.rs` / `src/tlidb_talents.rs` / `src/tlidb_traits.rs`
     - `src/tlidb_gear.rs` / `src/tlidb_crafted.rs` / `src/tlidb_legendary_randoms.rs` / `src/tlidb_slates.rs`
   - 若 SS14 的天命／詞條在 SS15 改版或移除，直接以 `SS15賽季` 覆蓋現行資料，勿混入舊賽季淘汰詞條（歷史查詢一律透過 `season/ss14-final` 分支追溯）。
4. **更新賽季常數與快照文件**
   - 更新 `src/season.rs`：
     - `CURRENT_SEASON = "SS15"`
     - `SEASON_DATA_STATUS = "Active"`（季末再改為 `"Final"`）
     - `TLIDB_SEASON_FILTER = "SS15賽季"`
     - `SEASON_BADGE = "SS15 Active"`
   - 新增 `docs/seasons/ss15_snapshot.md`，紀錄 SS14 → SS15 新增／移除／改版項目清單。
5. **回歸驗證與盤點**
   - 執行雙生天命與核心測試：
     ```powershell
     cargo test --test core_tests test_dual_kismet_wraith_and_audit -- --nocapture
     cargo test --test core_tests
     ```
   - 確認無新增 `UNCLASSIFIED` 關鍵條目且編譯通過。
6. **提交與發版**
   - 使用繁體中文 Conventional Commits 提交（例如 `feat(season): 切換至 SS15 賽季資料基準`）。
   - 合併回 `main`，發版時由 `main` 合併至 `release` 觸發 GitHub Actions 自動打包。
