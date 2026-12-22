# 《火炬之光：無限》原生桌面版配裝沙盒 (Rust `.exe`)

使用 **Rust + egui (`eframe`)** 建置的原生 Windows 桌面應用程式（編譯後為單一 `.exe` 執行檔，非網頁）。

## 核心功能
1. **合規的即時角色/裝備擷取**：
   - 支援 **剪貼簿截圖 (`Win + Shift + S`)** 與 **主螢幕擷取**，透過可抽換的多模態 LLM（Gemini / OpenAI / DeepSeek / Ollama）與正則引擎解析詞綴。
   - **絕不讀取或修改遊戲記憶體**，完全符合遊戲安全邊界。
2. **初版 BD 快照鎖定與即時沙盒對比**：
   - 擷取或匯入角色當前狀態後，點擊 **「鎖定目前為初版 BD 快照」**。
   - 隨時增減裝備、開關神格石板、調整輔助技能 More% 與面板參數，頂部即時顯示 **初版 DPS vs 調整後 DPS** 與六大乘區增減百分比。
3. **`Unverified` 資料真實性保護**：
   - 辨識信心度不足或未匹配已知格式的詞綴會標記為 `Unverified`，預設不計入精確 DPS，避免捏造數值。

## 如何編譯成 `.exe`

本機需先安裝 Rust 工具鏈與 Windows C++ 建置工具（目前環境尚未安裝 `rustc`/`cargo`）：

```powershell
# 1. 安裝 Rustup
winget install Rustlang.Rustup

# 2. 若未安裝 MSVC Build Tools，請安裝 Visual Studio Build Tools（勾選「使用 C++ 的桌面開發」）
winget install Microsoft.VisualStudio.2022.BuildTools

# 3. 進入專案目錄執行測試與編譯 Release .exe
cd C:\Users\JC\.gemini\antigravity\scratch\tli-desktop-rust
cargo test
cargo build --release
```

編譯完成後的執行檔位於：
`target\release\tli-assistant.exe`
