# 《火炬之光：無限》（Torchlight: Infinite）BD 計算模擬器 & AI 配裝助手

一套專為《火炬之光：無限》打造的**本機原生桌面版 BD 模擬器（Rust `.exe`）**與 **AI 配裝 MCP Server（Node.js）**。採用完全合規的本地截圖 OCR、火炬編年史（TLIDB）公開資料與透明 8 大乘區傷害引擎，**不讀取或修改遊戲記憶體**。

---

## 專案目錄結構

```text
.
├── tli-desktop-rust/        # 原生 Windows 桌面版 BD 軍械庫模擬器 (Rust + egui)
│   ├── src/
│   │   ├── app.rs           # Style C 軍械庫 HUD + 2×2 四象限布局 + 浮動彈窗系統
│   │   ├── ui_widgets.rs    # 手繪斜角金屬框、五連六角星陣、分段抗性條、漸層長條
│   │   ├── assets.rs        # TLIDB 圖鑑（28 英雄特性 / 48 主動 / 20 被動 / 24 輔助 / 32 傳奇裝備）與非同步圖示快取
│   │   ├── calculator.rs    # 透明 8 大乘區 DPS 公式、EHP 生存估算與本機邊際收益分析
│   │   ├── models.rs        # BuildContext、5 主動 + 4 被動技能、追憶、裝備與條件資料模型
│   │   ├── ocr.rs           # 繁／簡中與英文詞綴解析器（含 Unverified 真實性保護）
│   │   ├── capture.rs       # 剪貼簿 (Win+Shift+S) 與主螢幕截圖擷取
│   │   └── llm.rs           # 可抽換多模態 LLM Provider（Gemini / OpenAI / DeepSeek / Ollama）
│   ├── tests/               # 核心計算與解析單元測試
│   └── dist/                # 本機編譯產出 tli-assistant.exe（不納入 Git 版控）
└── tli-ai-assistant/        # 零依賴 Node.js MCP Server & JSON Schema 賽季資料庫
    ├── data/                # 裝備 / 詞綴 / Build Context JSON Schema 與賽季詞庫
    ├── src/                 # OCR 解析、傷害乘區引擎、LLM Provider、MCP JSON-RPC Server
    └── tests/               # Node.js 單元測試
```

---

## 核心功能亮點（Rust 原生桌面版）

### 1. 2×2 四象限軍械庫 HUD 介面
- **頂部 HUD 橫條**：1:1 英雄頭像、**動態 1–3 個英雄特性一鍵切換**（依編年史對應各英雄實際特性數）、即時 DPS 與初版快照漲跌膠囊、BD JSON 匯入／匯出，以及一鍵 **`剪貼簿截圖 OCR`**。
- **左上象限（英雄追憶）**：支援 **本源的追憶 (Lv.45)**、**守己的追憶 (Lv.60)**、**奮進的追憶 (Lv.75)**，彈窗對齊遊戲真實結構（5 選 1 基礎屬性、強化等級 `20/30/40/50` 對應稀有度與特性 `+1~+3`、盈虧 `+30%` 修正開關、復甦詞綴、固有詞綴 `0/2` 與隨機詞綴 `0/2` 含 `T0` 數值滑桿與右側即時預覽卡）。
- **左下象限（遊戲內五連星陣）**：完整還原遊戲內 **5 個主動技能 ＋ 4 個被動／光環技能**，每個技能皆配置獨立 5 個六角輔助槽（槽內顯示真實 TLIDB 輔助圖示，一鍵點選即套用）。
- **右上象限（5×2 裝備庫）**：10 大裝備槽位依稀有度發光，點擊開啟 3 分頁大彈窗（傳奇裝備快選／8 乘區詞綴打造／截圖 OCR 解析）。
- **右下象限（4 分頁數據分析面板）**：
  - **屬性**：生命／護盾漸層條、2×2 二十格分段抗性條、EHP 估算與邊際收益 Top 4 預覽。
  - **算式**：完整公開 8 大乘區計算步驟與對比初版快照變化，並列出 `Unverified` 詞條診斷。
  - **條件**：一鍵切換戰鬥中常見條件增益（祝福層數、敵人脆弱／詛咒、暴擊狀態等）。
  - **邊際分析**：**本機毫秒級即時計算**各類詞綴的 DPS 邊際提升排行（無伺服器算力限制），並支援一鍵加入自訂詞條試算。

### 2. 透明傷害公式（8 大乘區）
$$\text{DPS} = \text{BaseFlat} \times \text{Inc} \times \text{More} \times \text{Taken} \times \text{Crit} \times \text{DoubleDmg} \times \text{Res} \times \text{Speed}$$

- 未確認或 OCR 辨識信心度不足的詞綴一律標記為 **`Unverified`**，預設不計入精確 DPS，避免捏造數值。

### 3. TLIDB 圖示非同步快取
- 啟動後在背景非同步載入《火炬之光編年史》（TLIDB）WebP 圖示並快取至 `%LOCALAPPDATA%\tli-assistant\icon_cache\`，二次開啟離線也可秒速顯示。

---

## 本機建置與執行方式

### Rust 桌面版 (`tli-desktop-rust`)
需先安裝 Rust 工具鏈（`rustup`）與 Visual Studio C++ Build Tools：

```powershell
cd tli-desktop-rust

# 執行單元測試（已下載依賴後可加 --offline）
cargo test

# 編譯 Release 最佳化執行檔
cargo build --release
```

編譯完成後可將 `target\release\tli-assistant.exe` 複製到 `tli-desktop-rust\dist\tli-assistant.exe` 雙擊執行。

### Node.js MCP Server 版 (`tli-ai-assistant`)
零外部套件依賴（需 Node.js >= 16）：

```powershell
cd tli-ai-assistant

# 執行單元測試
npm test

# 啟動 MCP Server (stdio JSON-RPC)
npm run mcp
```

---

## 合規邊界聲明
- 本工具僅使用使用者手動輸入、本地剪貼簿／螢幕截圖 OCR 與公開編年史（TLIDB）資料進行數值估算與配裝模擬。
- **絕不讀取、注入或修改遊戲記憶體**，亦不執行任何遊戲內自動化腳本操作。
