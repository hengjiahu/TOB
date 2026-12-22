# 《火炬之光：無限》（Torchlight: Infinite）AI 配裝助手

一套模組化、可落地的《火炬之光：無限》AI 配裝分析與換裝評估助手，採用 **結構化當季資料庫 (JSON) + 截圖/OCR 輸入層 + 乘區計算與推理層 (MCP Server)** 架構。

## 核心特性
- **無單一廠商綁定**：透過 `src/llm/provider.js` 支援可抽換的 LLM Provider（OpenAI、DeepSeek、Google Gemini、本地 Ollama）。
- **資料真實性與 `unverified` 機制**：OCR 低信心度或未匹配當季詞綴池的詞條會自動標記為 `unverified`，計算引擎預設排除未驗證詞條並於輸出中明確警告，絕不捏造數值。
- **火炬六大乘區計算引擎**：拆解 `基礎點傷 (Flat)`、`% 傷害 (Increased)`、`額外傷害 (More)`、`暴擊期望 (Crit)`、`攻施速 (Speed)` 與 `抗性穿透 (Penetration)`。
- **標準 MCP Server (stdio JSON-RPC 2.0)**：零外部套件依賴，可直接掛載至支援 MCP 的 AI Agent / IDE。
- **合規邊界**：僅處理本地截圖 OCR、公開資料與使用者輸入，不讀取/修改遊戲記憶體，不執行任何違規自動化。

## 專案結構
```text
tli-ai-assistant/
├── data/
│   ├── schema/              # 裝備、詞綴、角色流派 (Build Context) 的 JSON Schema
│   └── seasons/             # 按賽季版本存放的結構化資料（含 season 與 updated_at）
├── src/
│   ├── ocr/                 # 截圖 / OCR 解析器（支援本地 Tesseract CLI 與多模態 LLM 介面）
│   ├── calculator/          # 火炬乘區估算引擎
│   ├── mcp_server/          # 封裝給 Agent 呼叫的 MCP Server 與 Tools
│   ├── llm/                 # 可抽換的 LLM Provider Adapter (OpenAI/DeepSeek/Gemini/Ollama)
│   └── prompts/             # 配裝分析與裝備對比的 System Prompt 模板
├── tests/                   # 乘區計算、詞綴解析與 MCP Server 單元測試
└── package.json
```

## 快速開始

### 1. 執行單元測試
```bash
npm test
```

### 2. 啟動 MCP Server (stdio)
```bash
npm run mcp
```

提供以下 MCP Tools：
- `parse_item_tooltip`：解析裝備文字、OCR 行資料或本地截圖路徑。
- `estimate_build_dps`：計算 BuildContext 的 DPS 與各乘區倍率。
- `compare_gear_swap`：對比指定槽位的現有裝備與候選裝備，輸出各乘區增減幅度與 `unverified` 警告。
- `get_season_info`：取得當季資料庫版本與更新時間。

### 3. 設定 LLM Provider（選用，用於多模態截圖辨識）
透過環境變數切換供應商：
```bash
# 支援: openai | deepseek | gemini | ollama
set TLI_LLM_PROVIDER=deepseek
set TLI_LLM_API_KEY=your_api_key
set TLI_LLM_MODEL=deepseek-chat
```
