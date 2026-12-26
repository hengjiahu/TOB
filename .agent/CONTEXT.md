# 專案精華記憶（CONTEXT.md）

> 狀態：空白框架（待本機安裝 AI CLI Worker 後，由 `node scripts/dispatch.mjs --fast` 反向提煉現有專案填入）。
> 維護規範：總長嚴格不超過 150 行；過時資訊直接覆寫刪除。

## 1. 專案架構與目錄結構
- （待 Worker 掃描填入）

## 2. 核心型別與資料結構
- （待 Worker 掃描填入）

## 3. 傷害與防禦計算公式約定
- （待 Worker 掃描填入）

## 4. 已完成模組與近期進度
- （待 Worker 掃描填入）

## 5. 已知注意事項與待辦
- **Git 分支與自動化發布規範**：
  - 分支角色：`feature/*` / `fix/*`（從 `main` 切出，合回後立即刪 worktree 與分支）、`temp/*`（禁合 `main`/`release`，用畢直接刪除）、`main`（僅整合主幹，不直接開發與提交）、`release`（合併 `main` 觸發 `.github/workflows/release.yml`）。**嚴禁無前綴裸名分支**，啟用 `.githooks/pre-commit`（`core.hooksPath .githooks`）與 `scripts/check-git-workflow.ps1` 強制檢查；刪除仍被 worktree 檢出的分支前，須先 `worktree remove` 或 `checkout --detach`。
  - Commit 採 Conventional Commits（`feat:`、`fix:`、`chore:`、`docs:`、`refactor:`），由 `scripts/release.mjs` 自動算版（SS14 → `14.x.y`；feat→minor、fix/perf→patch、BREAKING 也只 +minor）、打 Tag 與編譯 `.exe`。
  - **Agent 禁令**：嚴禁直接在 `main`/`release` 或無前綴分支開發/提交，嚴禁手動 `git tag` 或強推重設 `main`/`release`。

---

## 交接筆記：神格石板（蛾火複製）與契約天命盤（2026-12-23）
### 1. 已確認但尚未寫進程式碼的遊戲規則／公式約定
- **條件式石板詞條計算**：`tlidb_slates.rs` 中 878 筆條件／機制類詞條（如新神秩序值、混亂值等）目前 `calc_mod` 為空，尚未串接右側「條件頁」變數做動態 DPS 換算。
### 2. 本次討論踩過的關鍵坑或避雷點
- **星盤 51 節點重疊**：9 環節點與 5 格未定宿命擴充格必須分層（外拱環 `r=0.68..0.96` vs 內中弧 `r=0.67`），已由 `test_pact_constellation_geometry_zero_overlap_all_51_nodes` 鎖定防回歸。
- **彈窗頂欄擠壓破版**：目標扇區與按鈕不可同排 `horizontal_wrapped`（會擠成直排字），須拆為「第 1 排等寬 Tab Bar ＋ 第 2 排等級與固定寬度按鈕」。
- **UI 測試受本地存檔污染**：`new_for_ctx` 會載入真實 `last_session.json`，UI 測試開頭務必重置 `slate_board = SlateBoard::default()`，避免觸發「神之譜系限 1」panic。
- **環境與平行開發**：PowerShell 5.1 禁用 `&&`；Release `.exe` 產於 `scratch/.../target/release` 須覆寫到 `dist/tli-assistant.exe`；工作區有平行改動，提交務必逐檔 `git add`。
### 3. 還沒做完的待辦清單
- 執行 `tli-assistant.exe --verify-ui` 擷取真實畫面，肉眼確認「契靈圖鑑 Tab 彈窗」、「外環星盤」與「蛾火複製詞條面板／角標」零跑版。
- （可選）將天命選擇器升級為視覺彈窗，以及串接條件式石板詞條（如秩序／混亂值）的動態 DPS 計算。


## 交接紀要：v1.4.2 編年史公式校準與 91TOB 10 分區屬性面板
### 1. 已確認但尚未寫進程式碼的遊戲規則／公式約定
- **技能 Lv.21–30 精準縮放**：編年史規定 21–30 級每級「額外 +10% 傷害（疊乘）」、31+ 級每級「額外 +8% 傷害（疊乘）」且基礎點傷不變；現行 `SkillSetup::apply_skill_level_scaling` 為相容舊單元測試仍沿用 `1.105^n` / `1.06^n`。
- **攻擊雙持輪流機制**：雙持時基礎點傷／暴擊值取當前攻擊武器、攻速取兩把武器平均；現行尚未接入真實武器基底數值與雙持輪流計算。
- **詞綴內部疊加 vs 疊乘**：未標「疊乘」的單條詞綴內部多層為加算，標「疊乘」才逐層相乘；冰焰吉瑪「冰火融合」的傷害加成轉化在轉化鏈中至多生效一次。
- **抗性上限基準**：編年史 `Help` 基礎上限 60%（最高 90%），舊版養成頁為 75%（最高 95%）；目前固定 75% 起跳、上限 90%，未做成可切換選項。

### 2. 本次討論踩過的關鍵坑或避雷點
- **效能卡頓根因**：切勿每幀重編譯 `Regex::new()`、重複呼叫 `apply_font_scale`、即時重算 DPS 或每張圖示開獨立 thread（已改 `OnceLock` + 6-worker 執行緒池 + 手動 F5 計算）。
- **Rust `regex` 不支援前瞻斷言**：嚴禁使用 `(?!%)`，百分比規則放於定值規則之前即可自然避開衝突。
- **詞條誤判防護**：`IncreasedDamage` 規則必須置底並顯式排除含「額外／受到／承受／減免／反射／轉化」的詞條，且須支援負數 `[+-]?`。
- **Windows 字型缺字 & 單檔交付**：`msyh.ttc` 缺少 `🧮`（改用 `⚡`/`▶`）；編譯產物一律覆蓋 `tli-desktop-rust/dist/tli-assistant.exe`，禁止堆疊多個 EXE。

### 3. 還沒做完的待辦清單
- **真實畫面視覺驗證**：依規範執行 `dist/tli-assistant.exe --verify-ui` 擷取並肉眼確認新版 91TOB 10 分區右側屬性面板無裁切／溢位。
- **升級裝備編輯器對齊 91TOB**：補齊自製裝（基礎詞綴 0/2＋未侵蝕、夢語 0/1、高塔序列 0/1、前後綴 1–3）、傳奇裝（侵蝕基底＋滑桿微調）、渴血裝與右側即時預覽卡。
- **清理編譯警告**：清除 `assets.rs` / `ui_widgets.rs` / `tlidb_revival.rs` 等 31 條未使用／`f32` 型別警告。

## 交接紀錄：91TOB 追憶外觀、全特性圖示與編年史全量詞庫（2026-12-23）
- **已完成編年史全量對齊**：
  - 追憶固有詞綴（77 筆，T1–T3）與隨機詞綴（144 筆，T0–T3）已收錄於 `tlidb_memory_affixes.rs`（來源：`tlidb.com/tw/Hero_Memories`），本源／守己／奮進共用；支援即時搜尋、階級徽章著色、定值/範圍/負數/雙數值格式化與 Lv.1 額外槽位懲罰縮放。
  - 追憶復甦詞綴 83 條已收錄於 `tlidb_revival.rs`；角色限裝 1 枚已復甦追憶、可解鎖 Lv.1 額外追憶槽（基礎與隨機詞綴 `-33%/-58%/-60%`，固有詞綴不扣）。
- **待補公式／細節**：
  - 「曜升」（提升固有詞綴階級）、復甦詞數值滑桿、人造月亮滿級額外詞綴與英雄專屬月相的完整 DPS 公式串接。

## AI 客戶端接入、模型清單與權限鎖定交接（2026-12-23）

### 1. 已確認規則與產品約定
- 採 BYOK（用戶自帶 API Key）＋本機 Ollama 直連；網頁月費訂閱（ChatGPT Plus / Claude Pro / Gemini 進階版）與 API Key 分開計費不可通用，設定頁已明文說明。
- 「截圖 OCR」與右側「分析」頁皆須連接 AI 才可使用（未連線時截圖按鈕鎖定停用、分析頁遮罩鎖定）；截圖 OCR 另須多模態模型（`supports_vision`）。
- 預設清單已更新至 2026 年底最新世代（Gemini 3.8/4、OpenAI GPT-5.6/6、Anthropic Claude 5.5/5.6 原生直連、DeepSeek V4.1 Flash/V4 Pro、OpenRouter、Ollama），並支援全服務商即時拉取 `/models`（或 `/api/tags`）與篩選。

### 2. 關鍵避雷點
- 勿硬寫死過時模型 ID（`gpt-4.1`、`o4-mini`、`gemini-2.5-flash`、`deepseek-chat` 已陸續棄用），應以即時拉取 `/models` 為準。
- DeepSeek 官方模型不支援圖片 OCR，須於發請求前以 `supports_vision()` 擋下；OCR 與連線測試須走背景執行緒防 UI 凍結。
- `tli-assistant.exe` 為 Windows GUI 程式，跑 `--verify-ui` 須以 `Start-Process ... -Wait` 等待截圖完成；產物統一放 `tli-desktop-rust/dist/tli-assistant.exe`。

### 3. 待辦清單
- 尚未以真實 API Key（Gemini / OpenAI / Anthropic / DeepSeek / Ollama）進行端對端實機連線與截圖 OCR 驗證。

---
### 交接紀錄：91TOB 裝備編輯器、腰帶調香、傳奇隨機詞綴與視覺驗證（v1.5.0 → v1.7.0）
1. **已確認但尚未寫入程式碼的規則／約定**：
   - 自製裝備的「夢語（Dream，0/1 正負詞條成對）」分區尚未實作（91TOB 有此分區，待需求提出時再補）。
   - 生存與抗性一律由裝備／技能／石板／契靈詞條自動計算，不可讓使用者手動填寫（已移除左側「詞條生存」分頁）。
2. **關鍵踩坑與避雷點**：
   - **Cargo `target-dir`**：實際建置輸出在 `C:/Users/JC/.gemini/antigravity/scratch/tli-desktop-rust/target/release/tli-assistant.exe`，不可誤複製專案根目錄的舊 `target/`，且最終一律覆寫到 `tli-desktop-rust/dist/tli-assistant.exe`。
   - **`egui` 多欄排版雷區**：在 `ui.horizontal` / `ui.horizontal_top` 內直接放 `Frame::show` 或 `ScrollArea` 會繼承橫向排版導致擠壓或撐爆；多欄一律須包 `allocate_ui_with_layout(..., Layout::top_down(Align::Min), ...)`。
   - **TLIDB 爬蟲兩大坑**：`/tw/Belt` 第一個分頁是「調香秘儀」而非腰帶底材；Node v16 抓取網頁須用 `Buffer.concat(chunks).toString('utf8')`，禁止直接 `data += chunk` 避免 UTF-8 跨封包斷字亂碼（`\uFFFD`）。
   - **傳奇侵蝕詞條對齊**：編年史「已侵蝕」列表會略過 `<隨機...>` 佔位行，配對時不可用原始索引直接對齊；24 件含 `<...>` 傳奇的隨機詞池已收錄於 `tlidb_legendary_randoms.rs`。
   - **UI 強制視覺驗證**：凡修改介面除跑 `cargo test` 外，須跑 `dist\tli-assistant.exe --verify-ui <dir>` 並逐張肉眼檢視真實 PNG 截圖（詳見 `GEMINI.md`）。
3. **尚未完成／可選待辦**：
   - `tlidb_crafted.rs` 中腰帶以外的其他部位詞綴池仍殘留少量先前 `data += chunk` 產生的 `\uFFFD` 亂碼，後續可用 `Buffer.concat` 重抓清理。
   - 視需求決定是否補上自製裝備「夢語」分區。

---
### 交接紀錄：91TOB 風格天賦頁、異度稜鏡與逆像系統（2026-12-23）
- **資料與模組**：新增 `tlidb_talents.rs`（結合 91TOB 7×5 座標與 TLIDB `/tw/` 100% 繁體中文：30 棵天賦盤、881 節點、132 核心天賦、24 種異度稜鏡與 211 條詞綴）、`talents.rs`（加點／退點前置校驗、115 點上限、異度稜鏡範圍加成／額外加點、逆像外圈對稱映射與無前置加點、DPS 匯總）與 `talent_ui.rs`（91TOB 4 列總覽＋7×5 畫布＋核心天賦／稜鏡逆像工作台彈窗），已串接至 `BuildContext`、`calculator.rs`、`NavPage::Talents` 與 `ui_regression_tests`。
- **避雷點**：`ui_widgets::scaled_size` 專供字體（上限 36px），切勿用於面板寬度計算；多 worktree 平行建置時若共用 `.cargo/config.toml` 的 `target-dir` 可能互覆寫 `.exe`，必要時改用 `--target-dir` 隔離再複製至 `dist/tli-assistant.exe`。
- **暴擊值與暴擊率公式（2026-12-23）**：對齊 TLIDB 官方規則——法術技能初始暴擊值統一為 `500`（`5.0%`）；攻擊技能基礎暴擊值取主手武器面板暴擊值（含武器底材與「該裝備攻擊暴擊值」本地詞條）；特例【盛氣凌人】（異度稜鏡／神格石板）會將主手武器暴擊值的 75% 附加至法術基礎暴擊值；最終暴擊率(%) = `(基礎暴擊值合計 / 100) × (1 + 暴擊值%加算) × Π(1 + 額外暴擊值%)`。

### 自動更新（feature/auto-updater，2026-12-24）
- `src/updater.rs`：查詢 `hengjiahu/TOB` releases/latest（可用編譯期 `TOB_UPDATE_API_URL`／`TOB_RELEASES_PAGE_URL` 覆寫），以 `(major,minor,patch)` 數字比較版號；Release Notes 寫 `MIN_VERSION: x.y.z` 即可觸發強制更新；下載後比對 `.sha256` 再用 `self_replace` 替換並重啟（debug 版停用覆蓋）。
- `app.rs`：`ActiveModal::UpdateDialog` 更新彈窗＋「回報問題」旁的更新提示按鈕；在 `update()` 首幀背景檢查（`--verify-ui` 時跳過），檢查失敗不跳窗；強制更新時停用 Esc 與點背景關閉。

### 領域模型重構 Phase 1–4（`refactor_status_effect_parser`，2026-12-25）
- **計算引擎本體達成 0 Regex**（`calculator.rs` 內 `Regex::new` 由 **81 → 0**），全數領域化至 `tli-desktop-rust/src/effects/`（17 模組）：
  - Phase 1–3：`status`/`catalog`、`blessing`/`fervor`、`conditions`、`buffs`/`curses`（7 種詛咒 TLIDB `20+(Lv-1)×1%`）、`scaling`/`linkage`。
  - Phase 4：`weapon`/`aura`/`frostbite`/`spell_burst`/`phantom`/`subengines`/`parse_helpers`；校準 `精密 律己`（+35% 補償/-19% 效）、`精密 多則能成`（+6% 效）、`mainhand_more_pct` 僅乘主手武器基礎傷害、雙持攻速/暴擊平均、根除 DoT/召喚雙算與假 DPS 輸出、冰結獨立乘區疊乘、補齊 `雙手武器基礎傷害`/`主手攻速`/`刀槍不入`/`第一片畸雪飄落時`/`收割 X 秒持續傷害`/`惡化傷害`/`魔靈最大數量上限`、`scale_aura_stat_numbers` 防過度縮放、凝河吃總充能速度（含 More）並修 `else if` 遮蔽。
- 驗證：`cargo test`（`lib` 21/21、`core_tests` 60/60、`ui_regression_tests` 3/3）0 warnings；Phase 5 候選：`ocr.rs`（63 個 Regex）靜態詞條解析結構化。

### 停靠式無敵二號打樁面板與動態監控（`combat_dummy_panel_layout` → `fix/combat-dummy-interaction-lag`，2026-12-25）
- 移除置中遮蔽彈窗 `ActiveModal::DummySim`，改由 `DummySimState::dock_open` 停靠覆蓋左＋中欄（~61%），右側 `數值與計算面板` 全程可見可操作；`calculator.rs` 新增 `TriggerEffectSnapshot`、`DynamicStackSnapshot` 等結構化快照（零改動公式），`DummySimState` 維護近 4 秒滑動消耗視窗做零卡頓爬坡／斷藍衰減縮放與「無上限／上限層數」進度條。
- **切換流暢度與關閉直覺性優化**：頂部按鈕開啟後改為紅色 `✕ 關閉打樁` 並取消左側導覽高亮避免誤導；所有關閉路徑統一清空重置（`close_dummy_dock`），重開一律從 0s 自動開打；無變更秒開零重算、有變更（`calc_pending`）或切等級改背景非同步計算（`BgCalcMsg` 先回傳 `compare_builds` 再補算 `calculate_marginal_gains`），`cached_diff` 改 `Arc<BuildDiff>` 並快取「分析」頁摘要，消除每幀深拷貝與長字串重建。
- 驗證：`cargo test`（`lib` 22/22、`core_tests` 64/64、`ui_regression_tests` 5/5）與 `--verify-ui` 真實截圖 `01_armory.png` / `18_analysis_panel.png` / `19_dummy_docked.png` / `20_dummy_docked_140.png` 確認紅色關閉鈕、零溢位與三卡對齊；`dist/tli-assistant.exe` 已更新。

### 全系統詞綴與面板顯示深度稽核（`audit_affix_effects`，2026-12-25）
- **生效缺口與詞庫校正**：`ocr.rs` 補齊 `攻擊和法術`（flat/inc/more/expand）、`額外 -X% 受到的(元素/物理)傷害`、`淘汰生命[值]?低於`、`EsRechargeSpeedPct`/`CullThresholdPct`、`ReapRecoveryPct`（恢/復）、`taken_dot` 隔離與 `生命[值]?低於...時` 條件偵測；防具＋副手盾牌改採逐件局部護甲/閃避/護盾計算（屏蔽盾牌副手攻速平均）；純哨衛納 `has_minion`、子引擎隔離主池同桶防雙算；石板/天賦/追憶/契靈統一經過 `should_expose_as_condition` 閘門；補齊 `能量壁壘`/`元素抵抗`/`領域擴張`、`致命掠影` Lv.1/`嬉戲` Lv.45/`顧此失彼`、`all_attr_t1~t3`/`int_spell_crit_t1~t3`、`甘草前調` 2 號槽位檢查＋`萬靈藥的副作用`、`MODULAR_AFFIX_POOL` 召喚模組與追隨者可疊加滑桿翻譯（`follower_stackable_calc_and_preview`）。
- **面板透明度與誠實標示**：`SlateEvalStatus` 改為 4 種誠實狀態（直傷/子系統/待條件/純觸發未計入）；右側 10 分區拆出穿透/暴擊/點傷/防禦細分桶並修補 `lookup_sources` 與 `魔靈之源:冰花` 實血回、`多則能成`/`律己` 一致化；計算樹補齊雙生天命 More 與 `inc_weights`/`more_weights`/`pen_weights` 切片權重（0% 灰字標註）。
- **驗證**：`cargo test`（`lib` 21/21、`core_tests` 64/64、`ui_regression_tests` 5/5）全數通過，Release `.exe` 已寫入 `dist/tli-assistant.exe`，20 張 `--verify-ui` 真實截圖均已目檢確認零溢位。

### 英雄特性 Lv.1–Lv.5 真實數據與追憶連動對照（`feature/hero-trait-memory-levels`，2026-12-25）
- **TLIDB 全量 5 級詞庫與計算串接**：`tlidb_traits.rs` 全 28 英雄特性、195 節點全面補齊 `level_descs: [&'static str; 5]`、`moon_desc`、`level_calc_mods: [&'static str; 5]` 與 `moon_calc_mod`；`calculator.rs` 提前計算 `trait_levels` 並縮放 `calc_mod_at(lv)`、`顧此失彼`、`不凋花蜜露` 及條件／輔助文本（`創想鬼才` Lv.5 與人造月亮 `+1 非基礎英雄特性等級` 亦併入 `compute_hero_trait_level_details`）；人造月亮依決策維持有裝即生效不卡 Lv.5。
- **上下級對照、彈窗預覽與同步**：特性懸停（Lv.1/45/60/75）顯示動態 `Lv.N` 文案＋上下級／Lv.1–5 全級數值對照（`Lv.0` 未解鎖不顯示）；`MemoryEditor` 右側卡片即時預覽 `Lv.A → Lv.B` 強化幅度（含溢位提示）且底欄按鈕固定於捲動區外防裁切；計算來源與 `analysis_prompt.rs` 同步標註 `(Lv.N)` 與動態文案。
- **驗證**：`cargo test`（`lib` 23/23、`core_tests` 65/65、`ui_regression_tests` 5/5）0 警告全過；`dist/tli-assistant.exe` 已更新並以 `--verify-ui` 肉眼確認 `13_memory_editor.png` / `18_analysis_panel.png` 等零裁切。

### 雙生天命成對狀態與 AI 診斷誤報修正（`fix/pact-dual-kismet-status`，2026-12-25）
- `pacts.rs` 新增 `PactEffectInactiveReason`（`None`/`DualPairedSecond`/`DualUnpaired`/`DualOverLimit`/`SlotOverLimit`）；`analysis_prompt.rs` 移除誤用 `is_overridden` 造成的假 `(被覆蓋)`，將成對第 2 顆移出 `⚠ 未生效天命` 並於生效項標註 `[雙生成對 2/2]`；`pact_ui.rs` 右側總覽將第 2 顆改顯示綠色 `🔗 [已配對·效果合併計入]`。
- **驗證**：`cargo test`（`lib` 23/23、`core_tests` 66/66、`ui_regression_tests` 5/5）全過，`dist/tli-assistant.exe` 與 `--verify-ui` 截圖（`07_pacts.png`/`12_pact_modal_140.png`/`18_analysis_panel.png`）已目檢確認零溢位。

### 首領征伐·邪龍（金色浩劫·奧達克）預估層數與 3 分鐘衝層模擬（`feature/combat-dummy-dragon-estimation`，2026-12-25）
- 新增 `src/dragon.rs` 閉式血量模型（每 100 層翻倍、`Lv.85` 基準 `25T×180s = 3,750 層`／`50T = 3,850 層`／`60T = 3,876 層`，單層血量 `S(L)-S(L-1)` 零漂移）與內嵌真實遊戲金龍圖像 `assets/ordrak_dragon.png`（`DRAGON_SPRITE_ICON`）。
- `app.rs` 打樁面板支援雙模式切換（`無敵二號` 附預估邪龍摘要列與一鍵切換 ↔ `首領征伐·邪龍` 3 分鐘倒數自動結算、當前層血條、`0–180s` 衝層曲線含 30s 標記線、`1x/5x/10x/30x` 子步防卡藍快轉）；`cargo test`（`lib` 27/27、`core_tests` 67/67、`ui_regression_tests` 6/6）0 警告全過，`dist/tli-assistant.exe` 與 `--verify-ui` 截圖（`19~22`）已目檢確認零溢位。

### 主面板 Lv.85 終局基準鎖定、獨立木樁解耦與標頭 UI 統一（`fix/dragon-health-desync`，2026-12-26）
- `models.rs`／`app.rs` 全面將主面板（頂部大字 DPS、右側屬性／計算／AI 診斷、載入與匯入舊檔）鎖定 Lv.85 終局基準（抗 60% · 甲 80% · 非物理有效率 0.6）；無敵二號切換 Lv.40/60/75 改以獨立副本背景計算（`BgCalcMsg::DummyTarget`）絕不汙染主構築，邪龍摘要列固定以 Lv.85 × 即時資源折減比例換算；開啟預設 Lv.85、開著時切邪龍保留原木樁等級、關閉重設回 Lv.85。
- `ui_widgets.rs` 新增固定高度 `pill_badge`、`ui_icons.rs` 新增 `button_fixed_height`／`icon_square_button`，根除橫排 `Frame::show` 縱向撐爆，並統一頂部 HUD 與打樁標頭全列高度、深鐵藍／古銅金風格與左右貼齊；`cargo test`（`lib` 27/27、`core_tests` 68/68、`ui_regression_tests` 7/7）0 警告全過，`dist/tli-assistant.exe` 與新版 `--verify-ui` 截圖（`01`、`19~22`）已目檢確認。

### AI 視覺回歸測試系統升級與全站健檢修復（`feature/ai-visual-regression-testing`，2026-12-26）
- 新增 `src/visual_verify.rs`（輸出結構化 `audit_report.json` 含溢位／視窗尺寸／DPS 連動／NaN／`\uFFFD` 亂碼探針），並將 `app.rs` 的 `--verify-ui` 升級為 46 步端對端全覆蓋劇本（6 大頁＋右欄 4 頁籤＋全彈窗＋`140%` 大字體＋`1180×720` 實機縮窗）；`ui_regression_tests.rs` 補入 `NavPage::Follower`、全彈窗與模擬點擊／DPS 連動測試。
- 透過 Pass 1 全站 46 圖審查並修復 8 項 P0～P2 缺陷：`follower_ui.rs` `1180×720` 水平溢位與 `render_toggle_group` 夾限、軍械庫五連星陣自適應高度防裁切、`talent_ui.rs` 逆像置中膠囊與底列留白、打樁曲線 Y 軸 `140%` 防左裁與高倍速飄字上限/夾限、`SkillPicker` 動態技能總數（232 項）與裝備／追隨者孤立 `)` 換行；Pass 2 `cargo test`（`lib` 28/28、`core_tests` 68/68、`ui_regression_tests` 9/9）0 警告、`audit_report.json` 46/46 零異常且已肉眼複驗。
