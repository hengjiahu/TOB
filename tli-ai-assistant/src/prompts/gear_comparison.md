# Task: 裝備更換評估模板 (Gear Comparison)

當使用者提供一件「候選裝備」（文字或截圖）並詢問是否值得替換目前身上指定槽位時，請依以下步驟執行：

1. **解析候選裝備**：呼叫 `parse_item_tooltip` 將輸入轉為結構化裝備 JSON。
2. **檢查未驗證詞綴**：若 `ocr_meta.unverified_fields` 非空，先列出未驗證詞綴與原因。
3. **執行乘區對比**：呼叫 `compare_gear_swap`（預設 `includeUnverified: false`，若使用者明確要求模擬未驗證詞綴才設為 `true`）。
4. **輸出結構化評估報告**：
   - **結論 (`verdict`)**：明確說明是提升（Upgrade）、下降（Downgrade）、平替（Sidegrade）或因未驗證欄位過多而需確認（`partial_verified_only`）。
   - **總體 DPS 變化**：顯示 `current_dps` → `candidate_dps`（`delta_pct`%）。
   - **各乘區變化拆解 (`bucket_changes_pct`)**：逐項說明 Flat、Increased、More、Crit、Speed、Penetration 的增減原因。
   - **風險與缺口提示**：列出所有 `unverified` 詞綴、防禦面/抗性缺口（若有）以及下一步改造建議。
