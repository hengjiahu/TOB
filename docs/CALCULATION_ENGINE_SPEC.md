# 火炬之光：無限 BD 計算器 — 全局引擎與機制規格書（SS14 Spec）

> **用途**：供後續 AI 開發者與維護人員快速掌握本專案（`tli-desktop-rust`）的架構、資料管線、火炬編年史（TLIDB SS14）官方公式映射、邊界條件與擴充規範，避免重複盤點整座程式碼庫。
> **基準版本**：對齊火炬之光：無限 SS14 編年史（`tlidb.com/tw`）與 `fix/comprehensive-affix-and-formula-audit` 之後的完整引擎架構。

---

## 1. 模組地圖與職責邊界

所有核心程式碼位於 `tli-desktop-rust/src/`，測試位於 `tli-desktop-rust/tests/`：

| 檔案 | 職責 | 改動時機 |
|---|---|---|
| `models.rs` | 核心資料模型：`DamageBucket`、`SkillSetup`、`GearItem`、`BuildContext`、`ParsedAffix` | 新增詞條桶、技能設定欄位（如 `hit_count_per_cast`） |
| `ocr.rs` | 詞條正規化、多段拆行（`expand_affix_lines`）、靜態詞條解析（`parse_affix_line`）與動態縮放辨識（`is_scaling_affix_line`） | 新增靜態詞條規則、錯別字正規化、防護「同樣作用於」誤判 |
| `calculator.rs` | 主計算管線（`calculate_build_dps`）、`CharacterSheet`、`DamageBreakdown`、`SurvivalBreakdown`（**0 個 `Regex::new`**，全數由 `src/effects/` 驅動） | 新增乘區公式或調整管線結算順序 |
| `effects/` | 結構化領域模型：`status`/`catalog`、`blessing`/`fervor`、`conditions`、`buffs`/`curses`、`scaling`/`linkage`、`weapon`/`aura`/`frostbite`/`spell_burst`/`phantom`/`subengines`/`parse_helpers` | 新增或校準任何遊戲機制與詞條語意 |
| `slates.rs` | 6×6 神格石板棋盤求值（`evaluate_slate_board`）、冥王三板（審判／浸染／放逐）與 `display_text` 後備解析 | 修改石板幾何、冥王增幅/投影/激活門檻、限 1 去重 |
| `talents.rs` / `pacts.rs` | 天賦樹、英雄特性/追憶、契靈與天命盤求值 | 調整天賦節點、追憶解鎖規則、星盤上限 |
| `tlidb_*.rs` | 全量編年史靜態資料目錄（技能、裝備、石板、天賦、契靈、特性、侵蝕、高塔序列） | 更新賽季數值或修正 `calc_mod` 異常 |
| `app.rs` / `*_ui.rs` | `egui` 桌面介面、91TOB 屬性面板、石板/裝備/契靈編輯器與 `--verify-ui` 截圖模式 | 新增 UI 顯示欄位或交互控制項 |
| `tests/core_tests.rs` | 核心公式、詞條解析、冥王規則與目錄不變量單元測試 | 每次新增機制必須補齊對應斷言測試 |

---

## 2. 詞條分類與解析契約（`models.rs` & `ocr.rs`）

### 2.1 `DamageBucket` 關鍵不變量
- **Inc（加算）與 More（疊乘）嚴格分桶**：任何數值型詞條只要帶有 `額外` / `额外`，必須進入對應的 `More*` 桶（如 `MoreDamage`、`MoreSpeed`、`MoreProjectileSpeedPct`、`MoreCritRating`、`LifeMore`），嚴禁混入加算桶。
- **投射物速度雙桶**：
  - `DamageBucket::ProjectileSpeedPct`（Inc，加算，供「狂風」讀取）
  - `DamageBucket::MoreProjectileSpeedPct`（More，疊乘，僅影響有效投射物速度，**絕不**參與狂風增傷轉換）
- **轉傷與額外獲得**：
  - `DamageBucket::DamageConversion` 與 `DamageBucket::GainAsExtra` 支援 5 種基礎元素（`phys` / `light` / `cold` / `fire` / `ero`）與泛用群組 `elem`（火/冰/電）。

### 2.2 詞條前處理與防護規則（`ocr.rs`）
1. **錯別字正規化**：解析前統一將 `爆擊`→`暴擊`、`爆击`→`暴击`。
2. **「同樣作用於」靜態防護（Anti-Misparse Guard）**：
   - 凡詞條包含 `同樣作用於` / `同样作用于`，`parse_affix_line` **必須回傳 `DamageBucket::Unclassified`**，禁止被靜態 Regex 誤拆成固定 Inc/More 數值；該類跨屬性連動一律留給 `calculator.rs` 的後段動態引擎統一計算。
3. **動態縮放辨識（`is_scaling_affix_line`）**：
   - 包含 `每 X 點護甲/閃避/生命/護盾/魔力/封印/戰意/技能等級/角色等級`、`每擁有 1 層...` 等條件縮放句型不走靜態解析，交由 `calculator.rs` 在對應屬性結算後動態計算並套用上限裁切。

---

## 3. 全局計算管線（`calculator.rs` — Phase A ~ E）

`calculate_build_dps(ctx, include_unverified)` 嚴格依下列先後順序結算，確保前置屬性（屬性值、抗性、法術迸發、防禦值、投射物速度、祝福、戰意）在所有依賴它們的動態連動之前就緒：

### Phase A：全來源資料匯集
1. **裝備**（主/副手本地武器點傷、暴擊、攻速；雙手武器鎖定副手；全域詞綴、侵蝕、高塔序列）。
2. **主技能與輔助技能**：
   - 自動查表 `FULL_SUPPORT_SKILLS` 並解析 `ctx.main_skill.support_names` 的機制性詞條（轉傷、額外獲得、投射物速度、範圍、穿透、雙倍傷害等）。
   - **防雙重計數規則**：輔助技能的純數值額外傷害由 `support_more_multipliers_pct` 統一輸入，解析 `FULL_SUPPORT_SKILLS.desc` 時會排除重複的純傷害 More%，避免同一顆輔助被算兩次。
3. **神格石板**：呼叫 `evaluate_slate_board(&ctx.slate_board)` 取得 `active_entries`（含審判倍率、浸染投影、放逐激活閘門與動態至高烙印）。
4. **天賦、英雄特性/追憶、契靈/天命、光環與魔力封印、自訂詞條**。
5. 所有生效的原始文字段落統一彙整至 `all_active_texts`，供後續動態連動與子引擎統一掃描。

### Phase B：基礎點傷、傷害類型轉化與額外獲得
- **官方單向轉化鏈（TLIDB）**：`物理 (Phys) → 閃電 (Lightning) → 冰冷 (Cold) → 火焰 (Fire) → 腐蝕 (Erosion)`（不可逆向轉化）。
- **超額轉化縮放**：單一來源元素的總轉化率若超過 `100%`，所有目標依權重等比例縮放至總和 `100%`（總基礎點傷不膨脹）。
- **雙標籤 Inc 加算**：每個轉化後的傷害切片保留 `(final_elem, elem_mask, amount)`，`elem_mask` 記錄該切片歷經的所有來源與目標元素位元，因此同時吃來源與目標元素的 Inc 加算。
- **泛用「元素 (`elem`)」處理**：
  - 來源為 `elem` 時，同時套用於火、冰、電切片。
  - 目標為 `elem` 時（如「額外獲得 30% 物理傷害的元素傷害」），**均分至火/冰/電各 1/3（共 +30%）**，嚴禁三元素各算一次造成 3 倍高估。

### Phase C1：三大祝福、戰意值、激進、自動詛咒與特殊傳奇連動
此階段執行於 Taken / Crit / Speed / MaxRes 結算之前，確保其產出的暴擊值、攻施速、承受傷害與抗性上限完整流入主公式：

1. **三大祝福（SS14 TLIDB 官方數值，基礎上限皆為 4 層）**：
   - **聚能祝福**：每層額外 `+5%` 傷害（`1.0 + 0.05 * N`）。
   - **靈動祝福**：每層 `+4%` 攻擊和施法速度（Inc）與額外 `+2%` 傷害（`1.0 + 0.02 * N`）。
   - **堅韌祝福**：每層額外 `-4%` 所受到的傷害，採疊乘 `tenacity_dr_factor = 0.96^N`，於 Phase E 乘入 `global_factor`。
   - **跨祝福上限連動**：支援 `對堅韌祝福的層數上限加成同樣作用於聚能祝福`（焚燒不完的世界）與 `對靈動祝福或堅韌祝福層數上限加成的最大值同樣作用於對聚能祝福層數上限的加成`（公正預言）。
   - **動態縮放**：支援 `每擁有 1 層 X 祝福`、`至少擁有 N 層 X 祝福時`、`X 祝福達到上限時` 搭配 `上限/最多疊加 M 層` 裁切。
2. **戰意值（Fervor）**：
   - 預設上限 `100` 點；支援固定覆寫（如 `[萬夫之勇]` 固定 `130` 點、`破曉` `60–70`、`幻造奇美拉` `80–90`）。
   - 每 `1` 點戰意提供 `+2%` 攻擊和法術暴擊值，乘以 `(1 + fervor_effect_pct / 100)`。
   - 支援 `每擁有 X 點戰意值，...` 動態縮放詞條。
3. **攻擊激進 / 法術激進 / 迅捷（均為額外 More 疊乘，依編年史官方原文）**：
   - **攻擊激進**（`Attack_Aggression`）：攻擊速度和攻擊傷害**額外提高 5%**（More），移動速度提高 `10%`（Inc），乘以 `(1 + 攻擊激進效果%)`（含冥王至臻烙印 `pluto_brand_sup_1188` `+30%`）。
   - **法術激進**（`Spell_Aggression`）：施法速度和法術傷害**額外提高 7%**（More），位移技能冷卻恢復速度提高 `7%`，乘以 `(1 + 法術激進效果%)`（含冥王至臻烙印 `pluto_brand_sup_1189` `+30%`）。
   - **迅捷**（`Quickness`）：**額外提高 8%** 攻擊、施法和移動速度、位移技能冷卻恢復時間（皆為 More，乘以 `1 + 迅捷效果%`）。
4. **自動與光環詛咒（`effects/curses.rs` — 含冥王至臻烙印 `1184` / `1185`、五元素詛咒與詛咒上限）**：
   - 支援 TLIDB 全部 7 種基礎詛咒：**膽怯**（擊中）、**苦痛糾纏**（持續）、**易傷**（物理）、**熾熱**（火焰）、**蝕骨之寒**（冰冷）、**感電**（閃電）、**邪惡侵蝕**（腐蝕）。
   - 官方基礎承受傷害公式：`20.0 + (Lv - 1) × 1.0`（Lv.1 = `+20%`、Lv.20 = `+39%`）。
   - 實施官方詛咒上限（預設 `1`，可由 `你可以施加 N 個額外詛咒` / `+N 詛咒上限` 擴充）；超上限時依對主技能收益優先序保留前 N 種，其餘記錄於 `dropped_curses`。
   - 觸發類吃符合標籤（全部/主動/法術）的技能等級加成；光環型（`周圍 X 公尺/米`）不吃觸發等級加成；隔離召喚物專屬觸發並註記 `且免疫詛咒`（如猛襲者的悼言）。
5. **特殊連動**：
   - **督軍的悼言**：火焰抗性上限加減 `100%` 同步至冰冷與閃電抗性上限。
   - **過激進化論**：魔靈之源效果最終加成的 `40%` 同步至 `aura_effect_pct`。
   - **三相 / 三聖真言 (+36%) / 三聖神諭 (+39%)**：提前結算有效元素抗性，支援最低抗性轉穿透、隨機單元素強制轉化與每級疊乘上限 9 次。
   - **盛氣凌人**：主手武器暴擊值的 `75%` 附加至法術基礎暴擊值。
   - **法術迸發（穩紮穩打 / 慾求無厭 / 凝河 / 彩墨朵朵）**：支援施速/攻速轉充能速度、每層迸發上限縮放與每 X% 充能速度縮放。

### Phase C3 & C4：次階段防禦縮放、跨屬性連動與加劇
1. **最大生命% 轉基礎護盾**：在護盾總值結算前將 `pre_life * pct` 加入 `agg.es_flat`。
2. **後置防禦/資源動態縮放（`apply_post_stat_scaling_lines` & `apply_scaled_effect`）**：
   - 涵蓋護甲、閃避、最大生命、最大護盾、最大魔力、封印魔力、技能等級、角色等級，所有詞條均支援 `上限/最多` 數值裁切。
3. **跨屬性「同樣作用於」連動**：
   - **狂風（`core_hunting_255` 或詞條）**：僅限具「投射物」標籤之技能生效；取 `proj_speed_inc_pct * 0.60` 轉為 `MoreDamage`（**絕不吃 `proj_speed_more_pct`**）；透過 `group_key` 確保**全域限生效一次**。
   - **技能範圍 → 範圍傷害**：同時支援 `對技能範圍加成的 X%` 與 `技能範圍的增加和減少的 X%`，具「範圍」標籤時生效，支援 `最多/上限 +Y%` 裁切，並區分 Inc 或 More。
   - **移動速度 → 冷卻回復速度 / 攻施速**。
   - **攻擊格擋率 → 法術格擋率**（於 Phase E 同步 `spl_block = spl_block.max(atk_block)`）。
4. **加劇（Affliction）與 `[真實之焰]`**：
   - `affliction_max_pct = (100 + aff_cap_bonus) * (1 + aff_eff_pct / 100)`。
   - 具 `[真實之焰]` 時，將 `affliction_max_pct * 0.65` 加入 `ElemIdx::Fire` 的 `more_mods`（限一次去重）。

### Phase D：逐切片乘區結算與主 DPS 公式
- **Inc**：依切片 `elem_mask` 加總所有相符的 `inc_mods`。
- **More**：同 `group_key` 先加總再成 `(1 + sum%)`，不同詞條彼此疊乘（對齊 TLIDB 同名額外詞綴規則）。
- **敵人抗性、護甲與穿透**：
  - 物理擊中：`1 - (enemy_armor_mit - eff_phys_pen) / 100`
  - 非物理擊中：`(1 - (enemy_res - eff_elem_pen) / 100) * (1 - (enemy_armor_mit * 0.6 - pen_armor) / 100)`
- **主擊中 DPS**：
  ```text
  avg_hit = pre_global_hit_sum * taken_factor * crit_factor * double_damage_factor * lucky_damage_factor
  sb_casts_per_sec = (spell_burst_max + 1) / (2.0 / sb_charge_mult)   // 觸發本體 1 發 + 消耗 N 層 = N+1 發
  dps_effective_speed = if auto_spell_burst_active { sb_casts_per_sec } else { effective_speed }
  estimated_dps = avg_hit * dps_effective_speed * hit_count_per_cast.max(1)
  ```
  - 當裝備「凝河」（達充能恢復速度門檻 `>= 230–250%`）或具「法術迸發充能達到上限時觸發核心技能」（如放逐：迸發／效果：迸發）時，`auto_spell_burst_active = true`，總 DPS 直接以 `sb_casts_per_sec` 取代手動施法速度。
  - 暴擊值公式：法術基礎 `500`、攻擊取主手武器（含本地詞綴）；`final_crit_rating = (base + flat) * (1 + crit_rating_pct%) * Π(1 + more_crit_rating%)`；`crit_chance = (final_crit_rating / 100).clamp(0, 100)`（幸運暴擊：`1 - (1 - c)^2`）。

### Phase D2：獨立子引擎（DoT 與 召喚物/哨衛）
1. **持續傷害 / 異常 / 加劇 / 收割子引擎（`sheet.estimated_dot_dps`）**：
   - 不吃暴擊（`pre_global_hit_sum` 基底），乘以 DoT Inc/More、獨立疊乘 `(1 + affliction_max_pct / 100) × (1 + dot_curse_taken_pct / 100)`（Q4 校準決策：加劇與苦痛糾纏各自為獨立乘區，與 `effects/subengines.rs` 及 `core_tests` 一致）與收割倍率（含 `收割 X 秒的持續傷害` 與 `reap_recovery_pct`）。
2. **召喚物 / 哨衛子引擎（`sheet.estimated_minion_dps`）**：
   - 解析召喚物/哨衛/魔靈/智械的 Inc/More 傷害、攻施速與數量上限加成。
   - 支援 **`[同頻共振]`**：哨衛頻率完整繼承角色的 `total_speed_inc_pct` 與 `speed_more_factor`。

### Phase E：生存、護甲與 EHP
- **主屬性換算**：力量 `×0.2` 生命、敏捷 `×0.02%` 閃避加成、智慧 `×0.05%` 護盾加成與 `×0.5` 魔力。
- **官方護甲公式（90 級敵人）**：`armor_phys_mit = (armor / (0.9 * armor + 30000)).clamp(0.0, 0.80)`；非物理護甲減傷 `= armor_phys_mit * (0.60 + non_phys_armor_eff_pct / 100).clamp(0.0, 1.0)`。
- **全域減傷**：`global_factor = ((1 - total_global_dr / 100) * tenacity_dr_factor).max(0.10)`。
- **承傷轉化與 EHP**：依 `incoming_conv` 5×5 矩陣混合各元素承傷係數求 `max_hit_*`，再除以 `(1 - dodge) * (1 - avg_block_mit)` 得 `ehp_*`。

---

## 4. 神格石板與冥王神格 SS14 規則（`slates.rs` & `tlidb_slates.rs`）

### 4.1 目錄不變量
- `tlidb_slates.rs` 中所有 `FULL_SLATE_TALENTS` 的 `calc_mod` **嚴禁雙重計數**（不可同時出現 `額外 +X% Y` 與 `+X% Y`），由 `test_full_slate_catalog_zero_double_counted_calc_mod` 強制守護。
- 若石板詞條 `calc_mod` 為空但 `display_text` 含有效數值詞綴，`slates.rs` 透過 `parse_slate_entry_affixes` 安全後備解析（自動跳過條件描述與 `同樣作用於`）。

### 4.2 冥王三板完整機制（SS14 TLIDB）
| 類型 | 基礎規則 | 至高烙印與特殊規則 |
|---|---|---|
| **冥王：審判 (`PlutoTrial`)** | 兩端點正交連線中間石板增幅 **基底 `+40%`**；審判**自身烙印 `-30%`**（`scale_factor = 0.70`） | `1197`（連線增幅 `+5%`）；`1232..1236`（依連線石板數動態產生額外傷害/屬性/防禦詞條 `pluto_dyn_*`） |
| **冥王：浸染 (`PlutoTaint`)** | 將自身一般烙印以 **基底 `12%`** 投影至相鄰石板 | `1198..1204`（含增幅投影比例、8 鄰域對角線擴展、`<24` 格空位獨裁 `+30%`）；meta 烙印（`1198..1204`）**絕不遞迴投影** |
| **冥王：放逐 (`PlutoExile`)** | 激活條件：**相鄰石板數 `>= 4` 且 不相鄰石板數 `>= 4`**；未達標時放逐權柄強制放入 `inactive_entries` | 完整收錄 10 條 `pluto_exile_*` 權柄；`1226..1231` 依不相鄰石板數採 **`1.03^non_adj - 1` 疊乘**產生動態詞條 |

- `slate_ui.rs` 必須動態顯示 `eval.trial_boost_pct_by_uid`、`eval.taint_ratio_by_uid` 與 `eval.exile_activated`，不可硬編寫死舊賽季數值。

---

## 5. AI 維護與擴充檢查清單（Playbook）

### 新增一項遊戲機制或詞條時的標準 5 步
1. **`models.rs`**：如需新詞條桶，加進 `DamageBucket` 並補齊 `DamageBucket::label()`；如需新使用者輸入，加進 `SkillSetup` / `BuildContext`（加 `#[serde(default = ...)]` 保持舊存檔相容）。
2. **`ocr.rs`**：新增靜態解析規則（若屬動態縮放或「同樣作用於」，改在防護名單排除，不可靜態硬解）。
3. **`calculator.rs`**：
   - 確認在 `collect_affix`、裝備/輔助/石板收集迴圈中都已接入。
   - 依相依順序放入正確 Phase（C1 祝福/戰意/抗性前 → C3/C4 連動與縮放 → D 切片乘區 → D2 子引擎 → E 生存）。
   - 將輸出欄位填入 `CharacterSheet`。
4. **`app.rs`**：在 91TOB 屬性面板或主技能條顯示該欄位（附帶 hover tooltip 說明公式來源）。
5. **`tests/core_tests.rs`**：補寫至少 1 組涵蓋正反案例與邊界條件的單元測試。

### 高頻踩雷紅線（嚴禁違反）
- 嚴禁把 `額外` (More) 塞進加算桶，或把 `狂風` 吃到 `MoreProjectileSpeedPct`。
- 嚴禁讓「限 1」詞條（如狂風、真實之焰、特定石板限 1 詞綴）被疊乘兩次。
- 嚴禁忘記更新 `DamageBucket` 的所有 `match` / `matches!`（`models.rs::label`、`calculator.rs::collect_affix` 與輔助技能篩選）。
- 嚴禁在未通過 `scripts/build-local.ps1 -VerifyUi`（含 `cargo test`、Release 建置與逐張檢視 `--verify-ui` 截圖）前合併回 `main`。
