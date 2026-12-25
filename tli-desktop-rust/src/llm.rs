use serde::{Deserialize, Serialize};
use serde_json::json;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LlmProviderKind {
    Gemini,
    OpenAI,
    Anthropic,
    DeepSeek,
    OpenRouter,
    CustomOpenAI,
    Ollama,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelPreset {
    pub id: &'static str,
    pub display_name: &'static str,
    pub note: &'static str,
}

#[derive(Debug, Clone)]
pub struct ConnectionTestResult {
    pub latency_ms: u128,
    pub reply_preview: String,
}

const ANTHROPIC_API_VERSION: &str = "2023-06-01";

impl LlmProviderKind {
    pub const ALL: &'static [LlmProviderKind] = &[
        LlmProviderKind::Gemini,
        LlmProviderKind::OpenAI,
        LlmProviderKind::Anthropic,
        LlmProviderKind::DeepSeek,
        LlmProviderKind::OpenRouter,
        LlmProviderKind::CustomOpenAI,
        LlmProviderKind::Ollama,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            LlmProviderKind::Gemini => "Gemini (推薦免費)",
            LlmProviderKind::OpenAI => "OpenAI",
            LlmProviderKind::Anthropic => "Claude (Anthropic)",
            LlmProviderKind::DeepSeek => "DeepSeek",
            LlmProviderKind::OpenRouter => "OpenRouter",
            LlmProviderKind::CustomOpenAI => "自訂 OpenAI 相容",
            LlmProviderKind::Ollama => "Ollama (本機免費)",
        }
    }

    pub fn short_label(&self) -> &'static str {
        match self {
            LlmProviderKind::Gemini => "Gemini",
            LlmProviderKind::OpenAI => "OpenAI",
            LlmProviderKind::Anthropic => "Claude",
            LlmProviderKind::DeepSeek => "DeepSeek",
            LlmProviderKind::OpenRouter => "OpenRouter",
            LlmProviderKind::CustomOpenAI => "自訂相容 API",
            LlmProviderKind::Ollama => "Ollama (本機)",
        }
    }

    pub fn requires_api_key(&self) -> bool {
        !matches!(self, LlmProviderKind::Ollama)
    }

    pub fn default_base_url(&self) -> &'static str {
        match self {
            LlmProviderKind::Gemini => "https://generativelanguage.googleapis.com/v1beta",
            LlmProviderKind::OpenAI => "https://api.openai.com/v1",
            LlmProviderKind::Anthropic => "https://api.anthropic.com/v1",
            LlmProviderKind::DeepSeek => "https://api.deepseek.com/v1",
            LlmProviderKind::OpenRouter => "https://openrouter.ai/api/v1",
            LlmProviderKind::CustomOpenAI => "https://api.openai.com/v1",
            LlmProviderKind::Ollama => "http://localhost:11434/v1",
        }
    }

    pub fn default_model(&self) -> &'static str {
        self.model_presets()[0].id
    }

    pub fn model_presets(&self) -> &'static [ModelPreset] {
        match self {
            LlmProviderKind::Gemini => &[
                ModelPreset {
                    id: "gemini-3.8-flash",
                    display_name: "Gemini 3.8 Flash",
                    note: "最新 Flash 主力・快速均衡（推薦）",
                },
                ModelPreset {
                    id: "gemini-3.5-flash-lite",
                    display_name: "Gemini 3.5 Flash-Lite",
                    note: "極速超省額度",
                },
                ModelPreset {
                    id: "gemini-4-hydrogen",
                    display_name: "Gemini 4 Hydrogen",
                    note: "Gemini 4 高效能主力",
                },
                ModelPreset {
                    id: "gemini-4-neon",
                    display_name: "Gemini 4 Neon",
                    note: "Gemini 4 均衡推理・適合深度 BD 診斷",
                },
                ModelPreset {
                    id: "gemini-4-carbon",
                    display_name: "Gemini 4 Carbon",
                    note: "Gemini 4 旗艦深度分析",
                },
                ModelPreset {
                    id: "gemini-4-argon",
                    display_name: "Gemini 4 Argon",
                    note: "Gemini 4 高階推理模型",
                },
            ],
            LlmProviderKind::OpenAI => &[
                ModelPreset {
                    id: "gpt-5.6-luna",
                    display_name: "GPT-5.6 Luna",
                    note: "高性價比日常主力（推薦）",
                },
                ModelPreset {
                    id: "gpt-5.6-terra",
                    display_name: "GPT-5.6 Terra",
                    note: "均衡分析主力",
                },
                ModelPreset {
                    id: "gpt-5.6-sol",
                    display_name: "GPT-5.6 Sol",
                    note: "深度推理旗艦・複雜 BD 乘區計算強",
                },
                ModelPreset {
                    id: "gpt-6-luna",
                    display_name: "GPT-6 Luna",
                    note: "GPT-6 世代高效率主力",
                },
                ModelPreset {
                    id: "gpt-6.2-sol",
                    display_name: "GPT-6.2 Sol",
                    note: "最新旗艦推理模型",
                },
            ],
            LlmProviderKind::Anthropic => &[
                ModelPreset {
                    id: "claude-sonnet-5-6",
                    display_name: "Claude Sonnet 5.6",
                    note: "最新均衡主力・分析細緻（推薦）",
                },
                ModelPreset {
                    id: "claude-haiku-5-5",
                    display_name: "Claude Haiku 5.5",
                    note: "高速低成本",
                },
                ModelPreset {
                    id: "claude-opus-5-6",
                    display_name: "Claude Opus 5.6",
                    note: "最高階深度推理・適合極限配裝分析",
                },
                ModelPreset {
                    id: "claude-fable-5-2",
                    display_name: "Claude Fable 5.2",
                    note: "進階綜合推理與說明",
                },
            ],
            LlmProviderKind::DeepSeek => &[
                ModelPreset {
                    id: "deepseek-flash",
                    display_name: "DeepSeek V4.1 Flash (deepseek-flash)",
                    note: "最新主力・原生支援思考模式・性價比高",
                },
                ModelPreset {
                    id: "deepseek-v4-pro",
                    display_name: "DeepSeek V4 Pro (deepseek-v4-pro)",
                    note: "高階深度推理・適合複雜 BD 診斷",
                },
            ],
            LlmProviderKind::OpenRouter => &[
                ModelPreset {
                    id: "openrouter/auto",
                    display_name: "OpenRouter Auto（自動路由）",
                    note: "自動挑選當下最佳模型・永不過時（推薦）",
                },
                ModelPreset {
                    id: "google/gemini-4-hydrogen",
                    display_name: "Gemini 4 Hydrogen (via OpenRouter)",
                    note: "速度快・適合即時診斷",
                },
                ModelPreset {
                    id: "openai/gpt-6-luna",
                    display_name: "GPT-6 Luna (via OpenRouter)",
                    note: "高性價比主力",
                },
                ModelPreset {
                    id: "anthropic/claude-sonnet-5.5",
                    display_name: "Claude Sonnet 5.5 (via OpenRouter)",
                    note: "分析細緻・結構嚴謹",
                },
                ModelPreset {
                    id: "anthropic/claude-opus-5.5",
                    display_name: "Claude Opus 5.5 (via OpenRouter)",
                    note: "旗艦深度診斷",
                },
                ModelPreset {
                    id: "deepseek/deepseek-v4.1-flash",
                    display_name: "DeepSeek V4.1 Flash (via OpenRouter)",
                    note: "超高性價比文字分析",
                },
            ],
            LlmProviderKind::CustomOpenAI => &[
                ModelPreset {
                    id: "gpt-5.6-luna",
                    display_name: "自訂模型（建議直接按下方即時拉取清單）",
                    note: "適用於中轉站、Groq、SiliconFlow、LM Studio 等",
                },
            ],
            LlmProviderKind::Ollama => &[
                ModelPreset {
                    id: "qwen3:8b",
                    display_name: "Qwen 3 8B",
                    note: "新一代輕量中文 BD 分析・速度快（推薦）",
                },
                ModelPreset {
                    id: "qwen3:14b",
                    display_name: "Qwen 3 14B",
                    note: "新一代高階 BD 分析（需約 10GB 顯存）",
                },
                ModelPreset {
                    id: "gemma3:12b",
                    display_name: "Gemma 3 12B",
                    note: "均衡中文分析",
                },
                ModelPreset {
                    id: "qwen2.5vl:7b",
                    display_name: "Qwen 2.5 VL 7B",
                    note: "中文表現佳（需約 6GB 顯存）",
                },
                ModelPreset {
                    id: "llama3.2-vision:11b",
                    display_name: "Llama 3.2 Vision 11B",
                    note: "本機通用模型",
                },
            ],
        }
    }

    pub fn api_key_url(&self) -> Option<&'static str> {
        match self {
            LlmProviderKind::Gemini => Some("https://aistudio.google.com/apikey"),
            LlmProviderKind::OpenAI => Some("https://platform.openai.com/api-keys"),
            LlmProviderKind::Anthropic => Some("https://console.anthropic.com/settings/keys"),
            LlmProviderKind::DeepSeek => Some("https://platform.deepseek.com/api_keys"),
            LlmProviderKind::OpenRouter => Some("https://openrouter.ai/keys"),
            LlmProviderKind::CustomOpenAI => None,
            LlmProviderKind::Ollama => Some("https://ollama.com/download"),
        }
    }

    pub fn api_key_url_label(&self) -> &'static str {
        match self {
            LlmProviderKind::Gemini => "🔗 前往 Google AI Studio 免費領取 API Key",
            LlmProviderKind::OpenAI => "🔗 前往 OpenAI Platform 管理 API Key",
            LlmProviderKind::Anthropic => "🔗 前往 Anthropic Console 管理 API Key",
            LlmProviderKind::DeepSeek => "🔗 前往 DeepSeek 開放平台取得 API Key",
            LlmProviderKind::OpenRouter => "🔗 前往 OpenRouter 取得 API Key",
            LlmProviderKind::CustomOpenAI => "",
            LlmProviderKind::Ollama => "🔗 下載本機 Ollama（完全免費離線）",
        }
    }

    pub fn api_key_placeholder(&self) -> &'static str {
        match self {
            LlmProviderKind::Gemini => "貼上 AIza... 開頭的 Gemini API Key",
            LlmProviderKind::OpenAI => "貼上 sk-... 開頭的 OpenAI API Key",
            LlmProviderKind::Anthropic => "貼上 sk-ant-... 開頭的 Anthropic API Key",
            LlmProviderKind::DeepSeek => "貼上 sk-... 開頭的 DeepSeek API Key",
            LlmProviderKind::OpenRouter => "貼上 sk-or-... 開頭的 OpenRouter API Key",
            LlmProviderKind::CustomOpenAI => "貼上中轉站 / 服務商提供的 API Key",
            LlmProviderKind::Ollama => "本機 Ollama 通常不需填寫 API Key",
        }
    }

    pub fn provider_guide_note(&self) -> &'static str {
        match self {
            LlmProviderKind::Gemini => {
                "最推薦給一般玩家：使用 Google 帳號登入 AI Studio 即可免費建立 API Key（無需綁卡），填完後可按「即時拉取最新模型」取得當前帳號可用版本。"
            }
            LlmProviderKind::OpenAI => {
                "注意：ChatGPT Plus / Pro 網頁月費與 API 分開計費，需於 OpenAI Platform 另外儲值。支援直接點下方按鈕即時同步最新 GPT 模型清單。"
            }
            LlmProviderKind::Anthropic => {
                "注意：Claude Pro / Max 網頁月費與 API 分開計費，需於 Anthropic Console 儲值。原生支援 Claude 5.x 深度 BD 診斷。"
            }
            LlmProviderKind::DeepSeek => {
                "單價極低、中文 BD 數值分析與推理品質佳，適合搭配本軟體全量摘要進行深度診斷。"
            }
            LlmProviderKind::OpenRouter => {
                "單一金鑰即可切換 Gemini / GPT / Claude / DeepSeek 等數百種最新模型，亦可點下方按鈕即時拉取全站清單。"
            }
            LlmProviderKind::CustomOpenAI => {
                "相容任何提供 /v1/models 與 /v1/chat/completions 介面的服務（如 Groq、SiliconFlow、LM Studio、第三方中轉站）。"
            }
            LlmProviderKind::Ollama => {
                "完全免費且離線運行於自己的電腦，請先啟動本機 Ollama 並下載模型（點下方按鈕可自動偵測本機已安裝清單）。"
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmConfig {
    pub provider: LlmProviderKind,
    pub api_key: String,
    pub model: String,
    pub base_url: String,
}

impl Default for LlmConfig {
    fn default() -> Self {
        Self {
            provider: LlmProviderKind::Gemini,
            api_key: String::new(),
            model: LlmProviderKind::Gemini.default_model().to_string(),
            base_url: LlmProviderKind::Gemini.default_base_url().to_string(),
        }
    }
}

impl LlmConfig {
    /// 檢查是否已填寫基本 AI 連線設定
    pub fn is_connected(&self) -> bool {
        let has_model = !self.model.trim().is_empty();
        let has_url = !self.base_url.trim().is_empty();
        if self.provider.requires_api_key() {
            !self.api_key.trim().is_empty() && has_model && has_url
        } else {
            has_model && has_url
        }
    }
}

/// AI 構築分析的提問主題（用於一鍵複製提示詞與軟體內直連 AI 診斷）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AnalysisPromptFocus {
    /// 全面體檢：核心瓶頸 + 溢出/無效 + 邊際稀釋 + 升級順序 + 生存與續航
    #[default]
    Comprehensive,
    /// 專攻輸出瓶頸、邊際效應稀釋與詞條替換優先級
    DamageMarginal,
    /// 基準快照 vs 沙盒試裝改裝評測（自動帶入 BuildDiff 與配置差異）
    CompareDiff,
    /// 專攻屬性溢出、未驗證詞條、石板/宿命無效與續航異常稽核
    OverflowAudit,
    /// 專攻生存防禦、抗性上限、異常防禦、EHP/Max Hit 與資源續航
    SurvivalEhp,
}

impl AnalysisPromptFocus {
    pub fn all() -> &'static [Self] {
        &[
            Self::Comprehensive,
            Self::DamageMarginal,
            Self::CompareDiff,
            Self::OverflowAudit,
            Self::SurvivalEhp,
        ]
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::Comprehensive => "全面體檢",
            Self::DamageMarginal => "傷害與邊際",
            Self::CompareDiff => "基準 vs 試裝",
            Self::OverflowAudit => "溢出與無效稽核",
            Self::SurvivalEhp => "生存與續航",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Comprehensive => "嚴格審計核心瓶頸、溢出/無效詞條、邊際稀釋、Top 升級方案與生存續航",
            Self::DamageMarginal => "專攻 8 大傷害乘區稀釋、動態邊際實測排行與詞條替換最高報酬方案",
            Self::CompareDiff => "對比「基準快照 vs 沙盒試裝」DPS、8 乘區、EHP 與裝備差異，評估改裝划不划算",
            Self::OverflowAudit => "專抓屬性溢出、未驗證詞條、石板違規/失效、雙重宿命覆蓋與續航異常",
            Self::SurvivalEhp => "專攻血盾池、護甲非物理有效率、異常防禦、Max Hit 暴斃短板與魔力/生命續航",
        }
    }
}

/// TLI SS14 共用系統護欄（站內直連走 system / systemInstruction；外部複製併於頂部）
pub fn build_analysis_system_prompt() -> &'static str {
    "你是《火炬之光：無限》（SS14 賽季）資深 BD 數據審計師與構築顧問。請使用繁體中文（台灣習慣用語），嚴格遵守以下防幻覺護欄：\n\
1. 【術語與機制護欄】嚴格區分 `Inc`（增加，同區加算）與 `More`（額外，逐條疊乘）；切勿套用 PoE / D4 / 舊賽季規則或不存在的詞條。標註「限 1」的詞條僅生效一次；侵蝕詞條不可覆寫或重洗；雙重宿命若未成對或超上限不會生效。\n\
2. 【禁止重算 DPS】嚴禁自行心算或覆寫總 DPS、暴擊倍率或 EHP，必須以附帶的模擬器實算數值與計算基準（敵人抗性/護甲）為唯一依據。\n\
3. 【證據分層標記】回覆中明確區分三類資訊：\n\
   - `[實算基準]`：模擬器直接輸出的數值與生效詞條；\n\
   - `[未驗證／手動模擬]`：清單中標記的 `unverified_notes` 或 `custom_mods_text`，不可當成遊戲內必然生效；\n\
   - `[推論建議]`：你推導的調整方向；缺乏數據支撐或涉及跨賽季細節時，必須明確註明「需遊戲內驗證」。\n\
4. 【禁止憑空推薦】建議替換或補強時，必須指向下方已列出的具體裝備槽位、技能輔助、追憶、天賦盤、神格石板、契靈天命或追隨者。\n\
5. 【固定輸出結構】請依序輸出：\n\
   一、結論摘要（3～5 行重點）\n\
   二、數據核對與計算限制（點出敵人基準、未驗證／手動覆寫詞條與邊際探針限制）\n\
   三、分級診斷與具體改法（依 `P0 立刻修` / `P1 高報酬` / `P2 進階優化` 分層）\n\
   四、精簡摘要表（欄位：`問題類別｜現況數值｜建議調整｜優先級`）\n\
   五、待確認問題（結尾主動反問玩家 2～3 個影響建議排序的關鍵條件：目標內容/層數、預算區間、目前最常卡關點或手感偏好）"
}

/// 依指定主題組裝 user 任務與全量 BD 數據
pub fn build_analysis_user_prompt(build_summary: &str, focus: AnalysisPromptFocus) -> String {
    let task = match focus {
        AnalysisPromptFocus::Comprehensive => {
            "【本次任務：全面體檢】\n\
1. 【核心瓶頸診斷】對照 8 大傷害乘區（含完整 10 桶來源明細）與系統實測邊際收益排行，找出目前最稀缺、投資報酬率最高的 1～2 個乘區與原因。\n\
2. 【屬性溢出與無效投資檢查】檢查暴擊率/雙倍/四抗/格擋/避免異常/護甲減免/閃避/減傷/封印/能量，並核對 `unverified_notes`、失效/違規石板、被覆蓋天命。\n\
3. 【邊際效應遞減】指出過度堆疊稀釋的乘區（對照邊際排行墊底項），說明應停手並把詞綴轉往哪一區。\n\
4. 【最優先 3～5 個可執行升級方案】直接指定「哪個槽位／系統 → 改什麼 → 預期補哪個短板」。\n\
5. 【生存防禦、暴斃短板與資源續航】檢視五系 EHP / Max Hit、異常防禦、`sustain` 資源淨收支與可持續覆蓋率。"
        }
        AnalysisPromptFocus::DamageMarginal => {
            "【本次任務：傷害瓶頸與詞條替換】\n\
1. 【核心瓶頸診斷】找出占比最弱、再補一條詞綴增幅最大的 2 個乘區，並與動態主傷邊際收益實測排行交叉驗證。\n\
2. 【邊際效應遞減】從 10 桶來源明細找出堆疊過高的稀釋區（如大量 Inc / 暴傷 / 攻施速 / 單系點傷）。\n\
3. 【獨立乘區與輔助健檢】檢查 `More`、`Taken`、雙倍傷害、冰結/凍結、詛咒上限與主技能輔助串／模組化詞綴是否有更好選擇。\n\
4. 【高報酬替換清單】給出 3～5 項最直接的詞綴／輔助／石板／契靈替換方向並排定優先級。"
        }
        AnalysisPromptFocus::CompareDiff => {
            "【本次任務：基準快照 vs 沙盒試裝評測】\n\
1. 【改裝前後總評】依【零、基準快照 vs 沙盒試裝對比明細】評估 DPS、8 大乘區變化與生存 EHP 得失（若無差異請直接提醒玩家先固定基準快照再試裝，並轉為健檢當前構築）。\n\
2. 【變化歸因】拆解哪項裝備／技能／詞條變更造成最大提升或負面衰退（特別檢查是否引發新溢出、掉抗、斷續航或失效詞條）。\n\
3. 【決策建議】明確回答「這套試裝值不值得換？」，並指出若要保留該改動還需補哪 1～2 個配套缺口。"
        }
        AnalysisPromptFocus::OverflowAudit => {
            "【本次任務：溢出與無效詞條稽核】\n\
1. 【已溢出屬性清單】逐一核對暴擊值、雙倍傷害、四抗（相對上限）、攻法格擋與格擋比例、避免異常、護甲減免、閃避、各類減傷、魔力/生命封印與技能能量。\n\
2. 【無效與衝突風險稽核】檢查 `unverified_notes`、失效/違規石板（`invalid_slate_reasons` / `warnings`）、被覆蓋或未配對的雙重宿命、被擠掉的詛咒、未解鎖的特性節點，以及 `sustain` 資源續航是否崩潰。\n\
3. 【邊際過低＝變相浪費】點出邊際排行墊底、投入過多詞綴卻收益低落的乘區。\n\
4. 【詞綴挪用方案】指出可從哪件裝備／石板／天賦抽回浪費空間，轉補當前最缺的短板屬性。"
        }
        AnalysisPromptFocus::SurvivalEhp => {
            "【本次任務：生存 EHP 與資源續航】\n\
1. 【暴斃短板診斷】比較物理、火、冰、電、蝕五系 Max Hit 與 EHP，找出最弱 1～2 系與高難最易暴斃情境（單次重擊 vs 持續傷害 vs 穿透/減抗）。\n\
2. 【防禦層級健檢】檢查四抗與上限、護甲與非物理有效率、承受傷害轉化、格擋/閃避/受傷緩衝、異常與控制防禦（`status_defense`）。\n\
3. 【資源續航診斷】檢視 `sustain`（未封印血魔、每秒消耗 vs 回復/偷取/擊回、淨收支與覆蓋率）是否導致關鍵時刻斷技或吸不回來。\n\
4. 【低損耗補強優先序】在不大幅犧牲輸出的前提下，給出 3～5 個最划算的防禦/續航補強建議，優先挪用溢出屬性。"
        }
    };

    format!(
        "{}\n\n=== 當前角色完整 BD 屬性與計算數據 ===\n{}",
        task, build_summary
    )
}

/// 依指定主題產生完整單塊提示詞（供外部 LLM 一鍵複製貼上使用）
pub fn build_analysis_prompt_with_focus(
    build_summary: &str,
    focus: AnalysisPromptFocus,
) -> String {
    format!(
        "{}\n\n---\n\n{}",
        build_analysis_system_prompt(),
        build_analysis_user_prompt(build_summary, focus)
    )
}

/// 統一產生《火炬之光：無限》BD 全面體檢提示詞（預設全面體檢模式）
pub fn build_analysis_prompt(build_summary: &str) -> String {
    build_analysis_prompt_with_focus(build_summary, AnalysisPromptFocus::Comprehensive)
}

fn friendly_http_error(provider: LlmProviderKind, status: reqwest::StatusCode, body: &str) -> String {
    let snippet: String = body.chars().take(240).collect();
    let hint = match status.as_u16() {
        400 => "請求格式錯誤或模型名稱不正確（建議點「🔄 即時拉取最新模型」挑選該帳號可用型號）",
        401 | 403 => "API Key 無效、權限不足或已過期（提醒：ChatGPT Plus / Claude Pro 網頁月費無法直接當 API Key 使用）",
        404 => "找不到指定的 API 端點或模型已停用（請點「🔄 即時拉取最新模型」更新為最新可用型號）",
        429 => "API 額度不足或觸發每分鐘頻率限制（Rate Limit），請稍後再試或檢查帳戶餘額",
        500..=599 => "AI 服務商伺服器暫時忙碌或異常，請稍後重試",
        _ => "API 回傳非預期狀態碼",
    };
    format!(
        "{} HTTP {}：{}\n原始回應：{}",
        provider.short_label(),
        status.as_u16(),
        hint,
        snippet
    )
}

fn friendly_network_error(provider: LlmProviderKind, err: &reqwest::Error) -> String {
    if err.is_timeout() {
        return format!("{} 連線逾時，請檢查網路狀況或切換較快的模型。", provider.short_label());
    }
    if matches!(provider, LlmProviderKind::Ollama) && err.is_connect() {
        return "無法連線到本機 Ollama，請確認已開啟 Ollama 服務且 Base URL 正確（預設 http://localhost:11434/v1）。".to_string();
    }
    format!("{} 網路連線失敗：{}", provider.short_label(), err)
}

/// 推導本機 Ollama 的 `/api/tags` 位址（兼容結尾有無 `/v1`）
pub fn ollama_tags_url(base_url: &str) -> String {
    let trimmed = base_url.trim().trim_end_matches('/');
    let root = trimmed.strip_suffix("/v1").unwrap_or(trimmed);
    format!("{}/api/tags", root)
}

/// 推導各服務商的「查詢可用模型清單」端點 URL（方便測試與除錯）
pub fn models_list_endpoint(config: &LlmConfig) -> String {
    let base = config.base_url.trim().trim_end_matches('/');
    match config.provider {
        LlmProviderKind::Gemini => {
            format!("{}/models?key={}&pageSize=100", base, config.api_key.trim())
        }
        LlmProviderKind::Ollama => ollama_tags_url(base),
        LlmProviderKind::OpenAI
        | LlmProviderKind::Anthropic
        | LlmProviderKind::DeepSeek
        | LlmProviderKind::OpenRouter
        | LlmProviderKind::CustomOpenAI => format!("{}/models", base),
    }
}

fn is_likely_chat_model(provider: LlmProviderKind, id: &str) -> bool {
    let lower = id.to_ascii_lowercase();
    let skip_keywords = [
        "embedding",
        "text-embedding",
        "whisper",
        "tts-",
        "dall-e",
        "moderation",
        "transcribe",
        "realtime",
        "audio-preview",
        "babbage",
        "davinci",
        "omni-moderation",
        "sora",
        "imagen",
        "veo",
        "aqa",
    ];
    if skip_keywords.iter().any(|k| lower.contains(k)) {
        return false;
    }
    if provider == LlmProviderKind::OpenAI {
        return lower.starts_with("gpt-")
            || lower.starts_with("o1")
            || lower.starts_with("o3")
            || lower.starts_with("o4")
            || lower.starts_with("chatgpt-");
    }
    true
}

/// 全服務商通用：向官方 API / 本機 Ollama 即時拉取當前帳號最新可用模型清單
pub fn fetch_available_models(config: &LlmConfig) -> Result<Vec<String>, String> {
    if config.base_url.trim().is_empty() {
        return Err("請先填寫 Base URL。".to_string());
    }
    if config.provider.requires_api_key() && config.api_key.trim().is_empty() {
        return Err(format!(
            "請先填入 {} API Key，再點擊即時拉取最新可用模型清單。",
            config.provider.short_label()
        ));
    }

    let url = models_list_endpoint(config);
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(12))
        .build()
        .map_err(|e| e.to_string())?;

    let mut req = client.get(&url);
    match config.provider {
        LlmProviderKind::Anthropic => {
            req = req
                .header("x-api-key", config.api_key.trim())
                .header("anthropic-version", ANTHROPIC_API_VERSION);
        }
        LlmProviderKind::OpenAI
        | LlmProviderKind::DeepSeek
        | LlmProviderKind::OpenRouter
        | LlmProviderKind::CustomOpenAI => {
            if !config.api_key.trim().is_empty() {
                req = req.bearer_auth(config.api_key.trim());
            }
        }
        LlmProviderKind::Gemini | LlmProviderKind::Ollama => {}
    }

    let resp = req
        .send()
        .map_err(|e| friendly_network_error(config.provider, &e))?;
    if !resp.status().is_success() {
        let st = resp.status();
        let txt = resp.text().unwrap_or_default();
        return Err(friendly_http_error(config.provider, st, &txt));
    }
    let v: serde_json::Value = resp.json().map_err(|e| e.to_string())?;

    let mut models: Vec<String> = Vec::new();
    match config.provider {
        LlmProviderKind::Gemini => {
            if let Some(arr) = v["models"].as_array() {
                for item in arr {
                    let supports_gen = item["supportedGenerationMethods"]
                        .as_array()
                        .map(|m| m.iter().any(|x| x.as_str() == Some("generateContent")))
                        .unwrap_or(true);
                    if !supports_gen {
                        continue;
                    }
                    if let Some(raw) = item["name"].as_str() {
                        let id = raw.strip_prefix("models/").unwrap_or(raw);
                        if is_likely_chat_model(config.provider, id) {
                            models.push(id.to_string());
                        }
                    }
                }
            }
            // Reverse sort so newer versions (gemini-4 > gemini-3.8 > ...) appear first
            models.sort_by(|a, b| b.cmp(a));
        }
        LlmProviderKind::Ollama => {
            if let Some(arr) = v["models"].as_array() {
                for item in arr {
                    if let Some(name) = item["name"].as_str() {
                        models.push(name.to_string());
                    }
                }
            }
        }
        LlmProviderKind::OpenAI
        | LlmProviderKind::Anthropic
        | LlmProviderKind::DeepSeek
        | LlmProviderKind::OpenRouter
        | LlmProviderKind::CustomOpenAI => {
            if let Some(arr) = v["data"].as_array() {
                for item in arr {
                    if let Some(id) = item["id"].as_str() {
                        if is_likely_chat_model(config.provider, id) {
                            models.push(id.to_string());
                        }
                    }
                }
            }
            if config.provider == LlmProviderKind::OpenAI
                || config.provider == LlmProviderKind::Anthropic
            {
                models.sort_by(|a, b| b.cmp(a));
            }
        }
    }

    models.dedup();
    if models.is_empty() {
        return Err(if config.provider == LlmProviderKind::Ollama {
            "已連線到 Ollama，但尚未下載任何模型。請先執行例如 `ollama pull qwen2.5vl:7b`。".to_string()
        } else {
            format!(
                "已連線到 {}，但未回傳可用的對話模型清單，請手動輸入 Model ID。",
                config.provider.short_label()
            )
        });
    }
    Ok(models)
}

/// 真實發送極簡請求測試 AI 連線是否可用，回傳延遲毫秒數與回應預覽
pub fn test_llm_connection(config: &LlmConfig) -> Result<ConnectionTestResult, String> {
    if !config.is_connected() {
        return Err(if config.provider.requires_api_key() {
            "請先填寫 API Key、Model 與 Base URL。".to_string()
        } else {
            "請先填寫本機 Ollama 的 Base URL 與 Model 名稱。".to_string()
        });
    }

    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|e| e.to_string())?;
    let started = Instant::now();

    let reply = match config.provider {
        LlmProviderKind::Gemini => {
            let url = format!(
                "{}/models/{}:generateContent?key={}",
                config.base_url.trim().trim_end_matches('/'),
                config.model.trim(),
                config.api_key.trim()
            );
            let body = json!({
                "contents": [{ "parts": [{ "text": "請只回覆 OK" }] }],
                "generationConfig": { "maxOutputTokens": 16 }
            });
            let resp = client
                .post(url)
                .json(&body)
                .send()
                .map_err(|e| friendly_network_error(config.provider, &e))?;
            if !resp.status().is_success() {
                let st = resp.status();
                let txt = resp.text().unwrap_or_default();
                return Err(friendly_http_error(config.provider, st, &txt));
            }
            let v: serde_json::Value = resp.json().map_err(|e| e.to_string())?;
            v["candidates"][0]["content"]["parts"][0]["text"]
                .as_str()
                .unwrap_or("OK")
                .trim()
                .to_string()
        }
        LlmProviderKind::Anthropic => {
            let url = format!(
                "{}/messages",
                config.base_url.trim().trim_end_matches('/')
            );
            let body = json!({
                "model": config.model.trim(),
                "max_tokens": 16,
                "messages": [{ "role": "user", "content": "Reply OK" }]
            });
            let resp = client
                .post(url)
                .header("x-api-key", config.api_key.trim())
                .header("anthropic-version", ANTHROPIC_API_VERSION)
                .json(&body)
                .send()
                .map_err(|e| friendly_network_error(config.provider, &e))?;
            if !resp.status().is_success() {
                let st = resp.status();
                let txt = resp.text().unwrap_or_default();
                return Err(friendly_http_error(config.provider, st, &txt));
            }
            let v: serde_json::Value = resp.json().map_err(|e| e.to_string())?;
            v["content"][0]["text"]
                .as_str()
                .unwrap_or("OK")
                .trim()
                .to_string()
        }
        LlmProviderKind::OpenAI
        | LlmProviderKind::DeepSeek
        | LlmProviderKind::OpenRouter
        | LlmProviderKind::CustomOpenAI
        | LlmProviderKind::Ollama => {
            let url = format!(
                "{}/chat/completions",
                config.base_url.trim().trim_end_matches('/')
            );
            let model_trim = config.model.trim();
            let mut body = json!({
                "model": model_trim,
                "messages": [{ "role": "user", "content": "Reply OK" }],
                "max_tokens": 16
            });
            if model_trim.starts_with("o1")
                || model_trim.starts_with("o3")
                || model_trim.starts_with("o4")
                || model_trim.starts_with("gpt-5")
                || model_trim.starts_with("gpt-6")
            {
                if let Some(obj) = body.as_object_mut() {
                    obj.remove("max_tokens");
                    obj.insert("max_completion_tokens".to_string(), json!(64));
                }
            }
            let mut req = client.post(url).json(&body);
            if !config.api_key.trim().is_empty() {
                req = req.bearer_auth(config.api_key.trim());
            }
            let resp = req
                .send()
                .map_err(|e| friendly_network_error(config.provider, &e))?;
            if !resp.status().is_success() {
                let st = resp.status();
                let txt = resp.text().unwrap_or_default();
                return Err(friendly_http_error(config.provider, st, &txt));
            }
            let v: serde_json::Value = resp.json().map_err(|e| e.to_string())?;
            v["choices"][0]["message"]["content"]
                .as_str()
                .unwrap_or("OK")
                .trim()
                .to_string()
        }
    };

    Ok(ConnectionTestResult {
        latency_ms: started.elapsed().as_millis(),
        reply_preview: reply.chars().take(40).collect(),
    })
}

/// 呼叫已連接的 LLM 進行《火炬之光：無限》BD 瓶頸與升級建議分析（預設全面診斷）
pub fn analyze_build_with_llm(config: &LlmConfig, build_summary: &str) -> Result<String, String> {
    analyze_build_with_llm_focus(config, build_summary, AnalysisPromptFocus::Comprehensive)
}

/// 呼叫已連接的 LLM 並套用指定分析主題
pub fn analyze_build_with_llm_focus(
    config: &LlmConfig,
    build_summary: &str,
    focus: AnalysisPromptFocus,
) -> Result<String, String> {
    if !config.is_connected() {
        return Err("尚未設定 AI 連線，請先至「⚙ 設定」填寫 API Key 或本地 Ollama。".to_string());
    }
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(60))
        .build()
        .map_err(|e| e.to_string())?;
    let system_prompt = build_analysis_system_prompt();
    let user_prompt = build_analysis_user_prompt(build_summary, focus);

    match config.provider {
        LlmProviderKind::Gemini => {
            let url = format!(
                "{}/models/{}:generateContent?key={}",
                config.base_url.trim().trim_end_matches('/'),
                config.model.trim(),
                config.api_key.trim()
            );
            let body = json!({
                "systemInstruction": { "parts": [{ "text": system_prompt }] },
                "contents": [{ "parts": [{ "text": user_prompt }] }],
                "generationConfig": {
                    "temperature": 0.2,
                    "maxOutputTokens": 4096
                }
            });
            let resp = client
                .post(url)
                .json(&body)
                .send()
                .map_err(|e| friendly_network_error(config.provider, &e))?;
            if !resp.status().is_success() {
                let st = resp.status();
                let txt = resp.text().unwrap_or_default();
                return Err(friendly_http_error(config.provider, st, &txt));
            }
            let v: serde_json::Value = resp.json().map_err(|e| e.to_string())?;
            Ok(v["candidates"][0]["content"]["parts"][0]["text"]
                .as_str()
                .unwrap_or("（AI 未回傳文字內容）")
                .trim()
                .to_string())
        }
        LlmProviderKind::Anthropic => {
            let url = format!(
                "{}/messages",
                config.base_url.trim().trim_end_matches('/')
            );
            let body = json!({
                "model": config.model.trim(),
                "system": system_prompt,
                "max_tokens": 4096,
                "temperature": 0.2,
                "messages": [{ "role": "user", "content": user_prompt }]
            });
            let resp = client
                .post(url)
                .header("x-api-key", config.api_key.trim())
                .header("anthropic-version", ANTHROPIC_API_VERSION)
                .json(&body)
                .send()
                .map_err(|e| friendly_network_error(config.provider, &e))?;
            if !resp.status().is_success() {
                let st = resp.status();
                let txt = resp.text().unwrap_or_default();
                return Err(friendly_http_error(config.provider, st, &txt));
            }
            let v: serde_json::Value = resp.json().map_err(|e| e.to_string())?;
            Ok(v["content"][0]["text"]
                .as_str()
                .unwrap_or("（AI 未回傳文字內容）")
                .trim()
                .to_string())
        }
        LlmProviderKind::OpenAI
        | LlmProviderKind::DeepSeek
        | LlmProviderKind::OpenRouter
        | LlmProviderKind::CustomOpenAI
        | LlmProviderKind::Ollama => {
            let url = format!(
                "{}/chat/completions",
                config.base_url.trim().trim_end_matches('/')
            );
            let model_trim = config.model.trim();
            let mut body = json!({
                "model": model_trim,
                "temperature": 0.2,
                "messages": [
                    { "role": "system", "content": system_prompt },
                    { "role": "user", "content": user_prompt }
                ]
            });
            if model_trim.starts_with("o1")
                || model_trim.starts_with("o3")
                || model_trim.starts_with("o4")
                || model_trim.starts_with("gpt-5")
                || model_trim.starts_with("gpt-6")
            {
                if let Some(obj) = body.as_object_mut() {
                    obj.remove("temperature");
                }
            }
            let mut req = client.post(url).json(&body);
            if !config.api_key.trim().is_empty() {
                req = req.bearer_auth(config.api_key.trim());
            }
            let resp = req
                .send()
                .map_err(|e| friendly_network_error(config.provider, &e))?;
            if !resp.status().is_success() {
                let st = resp.status();
                let txt = resp.text().unwrap_or_default();
                return Err(friendly_http_error(config.provider, st, &txt));
            }
            let v: serde_json::Value = resp.json().map_err(|e| e.to_string())?;
            Ok(v["choices"][0]["message"]["content"]
                .as_str()
                .unwrap_or("（AI 未回傳文字內容）")
                .trim()
                .to_string())
        }
    }
}
