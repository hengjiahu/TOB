# 本專案開發規則（火炬之光：無限 BD 模擬器）

本文件彙整自專案歷次對話確立的開發規範，僅適用於本專案（`火炬之光`）。

---

## 1. 專案定位與核心架構
- **原生桌面應用**：桌面版以 Rust（`egui` / `eframe`）開發，產出可直接執行的 `.exe`，非網頁版。
- **效能與暫存**：
  - 所有編輯狀態必須具備**本地自動暫存**，關閉重開不可遺失構築紀錄。
  - 避免每次改動即時重算導致卡頓，維持**手動點擊計算**（含快捷鍵）與髒標記提示。
- **核心能力**：支援「初版 BD 基準快照 vs 沙盒試裝」對比、一鍵複製給外部 LLM 的全量零截斷診斷提示詞（內嵌 SS14 防幻覺護欄與 5 大分析主題），以及可插拔站內 AI 分析（免 API Key 複製卡隨時可用；站內直連診斷卡片未連接時提示前往設定；設定頁需提供完整模型選單與 API Key 取得說明）。

---

## 2. UI / 視覺與交互規範
- **全面對標 91TOB 交互體驗**：
  - 裝備編輯：兩階段流程（左側分類樹＋右側搜尋底材選擇 → 左側分區詞綴編輯＋右側即時預覽卡片），支援下拉即時搜尋與滑桿數值微調。
  - 神格石板：獨立滿版分頁、6×6 棋盤、金屬質感視覺、下拉內建即時搜尋。
  - 契靈與天命：獨立滿版分頁、三扇區遊戲內星盤布局（嚴禁節點重疊）、契靈選擇採彈窗＋標籤快選＋圖示與等級。
  - 右側面板：固定四頁籤（91TOB 10 分區屬性 / 可展開乘區計算樹 / 條件 / AI 分析）。
- **視覺統一與防破版**：
  - 全介面維持統一古銅金／深色金屬邊框風格，不遺漏面板外框。
  - **嚴禁內容超出視窗邊界或跑版**：彈窗尺寸須精準受控（固定 PX 並夾限於可視範圍），且在「設定」調整字體縮放後不得產生裁切或換行異常；於 `egui` 的 `ui.horizontal` / `ui.horizontal_top` 內配置多欄 `Frame` 或 `ScrollArea` 時，**必須**以 `allocate_ui_with_layout(..., Layout::top_down(Align::Min), ...)` 包覆並顯式約束寬度，嚴禁直接放 `Frame::show` 導致繼承橫向排版而擠壓或撐爆版面。
  - 圖片素材一律優先抓取火炬編年史（TLIDB）或 91TOB 真實圖示（禁止簡陋佔位符或純文字）；英雄頭像採正方形 `cover`，裝備圖示採 `contain` 維持原比例。
  - 涉及大幅版面重設計時，優先產出範例預覽圖與使用者確認後再改程式碼，並以自動 UI 回歸測試（`ui_regression_tests`）驗證。

---

## 3. 遊戲資料與機制規則（對齊 TLIDB 編年史與 91TOB）
- **引擎規格書（必讀）**：所有詞條分類、傷害轉化、三大祝福、戰意、激進、自動詛咒、跨屬性連動、DoT/召喚子引擎與冥王神板 SS14 規則之完整技術規格，均詳載於 [`docs/CALCULATION_ENGINE_SPEC.md`](docs/CALCULATION_ENGINE_SPEC.md)，修改計算或解析邏輯前請先閱讀。
- **資料真實且全量**：技能、輔助、裝備、侵蝕、高塔序列、追憶與復甦詞綴、石板詞庫、契靈與天命均須從編年史（TLIDB）抓取全量真實資料與公式，不可使用少量佔位資料。
- **傷害與防禦公式**：
  - 嚴格區分 **Inc（增加，加算）** 與 **More（額外，疊乘）**、主屬性換算與傷害轉化規則。
  - 凡標註「**限 1**」的詞條（如神格石板限 1 詞綴），計算總效果時**僅可生效一次**。
- **各系統硬性規則**：
  - **技能與輔助**：技能預設 Lv.20 自動計算並支援 1–30 級拖動條；主動與被動輔助池嚴格分離；輔助格由上方起逆時鐘編號——**1 格觸媒專屬、3 格華貴專屬、5 格崇高專屬**。
  - **英雄特性與追憶**：Lv.45 / Lv.60 / Lv.75 特性天賦須裝備對應追憶才解鎖；前置追憶未安裝時，後方槽位禁止安裝。
  - **裝備系統**：裝備雙手武器時自動清空並鎖定副手；非武器部位支援渴血裝備且**全身限 1 件**；傳奇／自製／渴血皆須支援詞條數值微調與**侵蝕**（包含侵蝕基礎詞與已侵蝕詞條提升變化）；自製武器與盾牌支援**高塔序列**。
  - **神格石板與契靈**：切換六神時必須重置當前已選詞條；契靈天命盤小天命上限 9、中天命上限 4，額外槽位由未定宿命擴充。

---

## 4. 編譯、產物統一位置、版本顯示與 Git 工作流
凡是在本專案完成程式碼修改後，必須依序執行以下流程：

1. **先自動化測試，通過後再編譯與視覺驗證（凡修改介面必做）**：
   - **嚴禁先編譯後測試**：所有變更皆必須先在本地通過 `cargo test`（含 `core_tests` 與 `ui_regression_tests`），確認無誤後才允許執行 `cargo build --release`（Node 專案執行 `npm test`）。建議直接使用統一腳本 `powershell -NoProfile -ExecutionPolicy Bypass -File scripts/build-local.ps1`（自動依序執行 `cargo test` → `cargo build --release` → 覆寫至 `tli-desktop-rust/dist/tli-assistant.exe`；加 `-VerifyUi -VerifyDir <目錄>` 可接續擷取截圖）。CI 發布腳本 `scripts/ci-build-release.ps1` 亦強制先執行 `cargo test` 再編譯。
   - **強制真實畫面視覺驗證**：凡本次修改有動到任何 UI / 介面程式碼（`app.rs`、`gear_ui.rs`、`slate_ui.rs`、`pact_ui.rs`、`ui_widgets.rs` 等），**必須**先複製最新 `.exe` 後執行 `tli-desktop-rust\dist\tli-assistant.exe --verify-ui <暫存截圖目錄>` 自動擷取各核心畫面與彈窗的真實渲染 PNG（軍械庫、武器／腰帶選擇器、腰帶／手套詞條編輯器、神格石板、契靈天命等），並使用 `read_file` **逐張肉眼檢視真實截圖**確認零跑版、零裁切、零重疊後，才可視為完成並交付給使用者。
2. **統一編譯產物位置與版本顯示**：
   - 依 `.cargo/config.toml`，Cargo 的 `target-dir` 位於 `C:/Users/JC/.gemini/antigravity/scratch/tli-desktop-rust/target`；每次 `cargo build --release` 後，**一律從該 `target/release/tli-assistant.exe` 複製覆寫至 `tli-desktop-rust/dist/tli-assistant.exe`**，**禁止**放在 `tli-desktop-rust/` 根目錄或其他 `dist/` 以外位置；若發現 `dist/` 外殘留舊 `.exe` 應一併清理。
   - 視窗標題與右下角狀態列由 `Cargo.toml` 的 `version` 動態顯示版本號；開發階段**禁止手動修改版本號或手動打 Tag**，版本號遞增一律由 `release` 分支的 GitHub Actions 自動化發布流程處理。
3. **Git 分支開發、Worktree 與提交規範（Conventional Commits＋繁體中文）**：
   - **五大分支角色嚴格劃分（禁止任何無前綴裸名分支）**：
     - **`feature/<kebab-name>`**：新功能分支（小寫英數與 `-`/`_`/`.`）。由 `main` 切出，測試通過並合回 `main` 後必須立即刪除。
     - **`fix/<kebab-name>`**：Bug 修復分支。生命週期與清理規則同 `feature/*`。
     - **`temp/<kebab-name>`**：臨時實驗分支。**嚴禁**合入 `main` 或 `release`，用畢直接刪除。
     - **`main`**：唯一整合主幹（永遠保持可編譯、可通過測試）。**嚴禁直接在 `main` 開發或手動提交**，僅接收來自 `feature/*`／`fix/*` 的合併；推送至 `main` 不會觸發對外發布。
     - **`release`**：正式對外發布分支。僅在準備發布玩家版時接收來自 `main` 的合併，由 GitHub Actions 自動計算版號、建立 Tag 與打包 `.exe`。
   - **開工與防裸名分支鐵律（含 IDE Worktree）**：
     - 啟用本地 Git Hook 護欄：倉庫已附 `.githooks/pre-commit`，設定 `git config core.hooksPath .githooks` 後會自動攔截在 `main`、`release`、`detached HEAD` 或任何未帶 `feature/`／`fix/`／`temp/` 前綴的分支執行 `git commit`。
     - 若工作區（含 Antigravity worktree）建立於裸名分支，開工前第一步必須先執行 `git branch -m <原名> feature/<標準名>` 更名後再動工。
   - **Worktree 安全合併與防「無法合併／無法刪除」標準流程**：
     1. 合併前先於該 worktree 提交完整乾淨的 commit；若 `main` 已領先，先 `git rebase main` 確認無衝突。
     2. 於主工作目錄（`main`）執行 `git merge --ff-only <branch>` 合回 `main`。
     3. **先釋放 worktree 鎖定再刪分支**：Git 禁止刪除仍被 worktree 檢出的分支。合回後須先於主目錄執行 `git worktree remove <路徑>`（若當前視窗正佔用該目錄，改先於該目錄執行 `git checkout --detach HEAD` 解除鎖定），確認釋放後再執行 `git branch -d <branch>`。
     4. 收工時執行 `powershell -NoProfile -ExecutionPolicy Bypass -File scripts/check-git-workflow.ps1` 確認零違規分支與零未清理分支。
   - Commit message 一律採用 **Conventional Commits** 格式並搭配**繁體中文**摘要（例如 `feat: ...`、`fix: ...`、`docs: ...`、`refactor: ...`、`chore: ...`），以便發布流程自動計算語義化版本號與更新日誌。
   - 僅暫存（`git add`）本次修改的相關原始碼、測試與文件（排除建置產物、`.exe` 與無關的本地未追蹤檔）。
4. **嚴禁手動建立 Git Tag 與自動發布機制**：
   - 無論位於 `feature/*`、`temp/*` 或 `main`，**嚴禁手動執行 `git tag`**（包含本地與遠端標籤）。
   - 版本號計算、Git Tag 建立、Changelog 生成與正式 Windows `.exe` 打包發布，**一律只在「`main` 合併至 `release`」時交由 GitHub Actions（`scripts/release.mjs`）自動處理**。
   - **賽季版號規則**：版號格式為 `<賽季>.<minor>.<patch>`，**主版號只跟隨火炬之光賽季**（`tli-desktop-rust/src/season.rs` 的 `CURRENT_SEASON`，SS14 → `14.x.y`）；`feat` 遞增 minor、`fix`／`perf` 遞增 patch，`BREAKING CHANGE` 亦只遞增 minor；換賽季後首版自動從 `<新賽季>.0.0` 起算。提交內文寫 `MIN_VERSION: x.y.z` 會寫入 Release Notes，作為程式內強制更新門檻。本地可執行 `node scripts/release.mjs`（dry-run）預覽下一版號，`--publish` 僅限 GitHub Actions。
   - 推送至 `main` 不會觸發對外發布；若使用者未要求推送遠端，預設僅在本地完成分支提交與合併，不主動 `git push`。
