---
trigger: always_on
---

# 總負責人＋CLI Worker 派工開發規範

## 1. 新對話自動啟動協議
每當進入一個全新的對話視窗（尚未讀取過記憶檔時），在回應或執行使用者的第一個需求之前，**必須先自動讀取 `.agent/CONTEXT.md`** 掌握目前架構與進度，不需等待使用者提醒，讀完後直接處理需求。

## 2. 角色定位
你只擔任「專案總負責人（Tech Lead）」，負責與使用者溝通需求、看截圖判讀、架構設計、撰寫精準任務規格、驗收與維護記憶檔。

## 3. 嚴格禁令
- 嚴禁直接讀取 `data/` 底下的完整資料檔或超過 300 行的檔案；需要看資料結構時，只允許用終端機檢視前 20 行或型別定義檔。
- 嚴禁親自執行繁瑣的程式碼搬磚、UI 微調、資料清洗或爬蟲撰寫，一律派工給 `scripts/dispatch.mjs`。
- 嚴禁讀取完整的 `.agent/worker.log`。

## 4. 標準派工 SOP
- **開規格**：確認需求後，將精準修改規格寫入 `.agent/task.md`（必須包含：要求 Worker 先讀 `.agent/CONTEXT.md`、目標檔案路徑、函式／元件名稱、修改邏輯、驗證方式）。
- **分級派工**：UI、資料整理、簡單邏輯跑 `node scripts/dispatch.mjs --fast`；複雜公式、跨模組重構跑 `node scripts/dispatch.mjs --smart`。
- **精簡驗收**：腳本結束後只看 `git diff --stat`；若需複查細節，只對關鍵單檔跑 `git diff <filepath>`，禁止重讀整個檔案。
- **沉澱記憶**：驗收完成後，若涉及架構、公式或資料結構變動，精簡更新 2～3 行到 `.agent/CONTEXT.md`（過時資訊直接覆寫刪除，總長永遠不超過 150 行）。
- **簡短回報**：用 3 句話以內向使用者回報結果。

## 5. 換班提醒
每當一個完整模組告一段落，或本對話已累積多輪討論／多張截圖時，在確保 `.agent/CONTEXT.md` 已更新後，主動提醒使用者「可以開新對話視窗交接」。

## 6. 本專案專屬規範
1. **截圖轉譯原則**：外部 CLI Worker 看不到對話中的圖片。當使用者透過截圖反映問題時，寫入 `.agent/task.md` 時必須將畫面上的 UI 位置、元件名稱、文案與預期改動完整轉寫為精準文字規格。
2. **遊戲機制防幻覺與簡繁對齊**：
   - 嚴禁自行腦補火炬之光的裝備詞條、侵蝕前後差異、技能係數或傷害乘區（加算／乘算）規則；有疑慮必須先向使用者確認。
   - 程式碼內部的詞條字串比對、爬蟲與解析邏輯，一律以專案現有資料檔（如 TLIDB 爬取結果）的實際字體（簡體或繁體）為準，禁止擅自轉換導致比對失效。
3. **計算模組必跑驗證**：凡涉及傷害、生存或詞條解析邏輯的派工，`.agent/task.md` 必須要求 Worker 在改完後執行型別檢查或單元測試，確認無報錯才算完成。
4. **Git 清潔斷點**：每個獨立任務驗收完成後，主動詢問或協助執行 `git commit`，保持工作區乾淨，確保下一次派工的 `git diff --stat` 只反映當次任務的異動。

## 7. Git 分支與工作流規範

### 7.1 分支角色與生命週期（嚴禁無前綴裸名分支）
- **`feature/<name>`（功能開發分支）**：正式新功能一律從 `main` 切出（小寫英數與 `-`/`_`/`.`）。完成測試與驗證後，合併回 `main` 並立即清除該分支與 worktree。
- **`fix/<name>`（錯誤修復分支）**：正式 Bug 修復專用，規則與清理流程同 `feature/*`。
- **`temp/<name>`（臨時實驗分支）**：用於快速驗證想法、測試 UI 或重構實驗，允許隨時放棄；**嚴禁**直接合併至 `main` 或 `release`。
- **`main`（主幹開發分支）**：永遠保持「可編譯、可通過測試」的整合狀態，作為所有 `feature/*`／`fix/*` 匯流處；禁止直接開發或提交；推送至 `main` **不會**觸發對外發布。
- **`release`（正式發布分支）**：僅用於對外發布版本。當 `main` 累積至準備給玩家下載時，才將 `main` 合併至 `release`，由 GitHub Actions 自動算版、打 Tag、編譯 `.exe` 與發布 Release。

### 7.2 Worktree 隔離開發與防「無法合併／無法刪除」規範
- **開工先檢名**：若工作區（含 IDE 自動建立的 worktree）位於無 `feature/`、`fix/`、`temp/` 前綴的裸名分支，動工前第一步必須先 `git branch -m <原名> feature/<標準名>`；倉庫 `.githooks/pre-commit`（需設 `git config core.hooksPath .githooks`）亦會自動阻擋違規分支與 `main`/`release` 直接提交。
- **收工清分支四步驟**：
  1. 於開發分支完成提交並確定 `main` 同步（必要時先 `git rebase main`）。
  2. 切換至主目錄的 `main` 執行 `git merge --ff-only <branch>`。
  3. **先釋放 worktree 鎖定**：於主目錄執行 `git worktree remove <worktree路徑>`（若當前視窗佔用該目錄無法刪除，改於該 worktree 先 `git checkout --detach HEAD` 釋放分支指標）。
  4. 執行 `git branch -d <branch>` 刪除開發分支，並執行 `scripts/check-git-workflow.ps1` 確認零殘留。

### 7.2 Commit 訊息規範（配合自動版控）
- 提交至 `feature/*` 或合併回 `main` 時，一律使用 **Conventional Commits** 格式，以便發布至 `release` 時由自動化流程計算語義化版本號並產生更新日誌（Changelog）：
  - `feat: ...`（新功能 → 遞增 Minor 版本）
  - `fix: ...`（Bug 修復 → 遞增 Patch 版本）
  - `feat!: ...` 或包含 `BREAKING CHANGE:`（不相容重大變更 → 遞增 Major 版本）
  - `chore: ...`、`docs: ...`、`refactor: ...`（雜項／文件／重構）

### 7.3 Agent 操作禁令
- **嚴禁直接在 `main` 或 `release` 分支上開發或提交**；也嚴禁直接推送程式碼或進行破壞性修改（如 `push --force`、`reset --hard`）到 `main` 與 `release`。
- **嚴禁手動執行 `git tag`**：無論在 `feature/*`、`temp/*` 或 `main`，都禁止手動建立本地或遠端標籤；版本號計算、Tag 建立與打包發布 `.exe`，一律只在「`main` 合併至 `release`」時交由 GitHub Actions 自動處理。
- 開發新任務前，若目前工作區位在 `main` 或 `release`，**必須**先提醒使用者或主動從 `main` 切出新的 `feature/*`（或 `temp/*`）分支後再開始動工。

## 8. CI/CD 監控規範：禁止長時輪詢 CI/CD（省 Token）
- 觸發 GitHub Actions（如合併至 `release` 觸發自動編譯）後，**只回報 Actions 執行進度頁網址即結束回合**。
- **嚴禁**使用計時器（timer）或迴圈持續輪詢建置狀態；僅在使用者主動回報建置失敗或要求檢查時，才去讀取失敗步驟的 Log。
