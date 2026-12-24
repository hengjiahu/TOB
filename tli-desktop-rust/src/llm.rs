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
    pub supports_vision: bool,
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
                    supports_vision: true,
                    note: "最新 Flash 主力・快速均衡・支援截圖 OCR（推薦）",
                },
                ModelPreset {
                    id: "gemini-3.5-flash-lite",
                    display_name: "Gemini 3.5 Flash-Lite",
                    supports_vision: true,
                    note: "極速超省額度・支援截圖 OCR",
                },
                ModelPreset {
                    id: "gemini-4-hydrogen",
                    display_name: "Gemini 4 Hydrogen",
                    supports_vision: true,
                    note: "Gemini 4 高效能多模態主力",
                },
                ModelPreset {
                    id: "gemini-4-neon",
                    display_name: "Gemini 4 Neon",
                    supports_vision: true,
                    note: "Gemini 4 均衡推理・適合深度 BD 診斷",
                },
                ModelPreset {
                    id: "gemini-4-carbon",
                    display_name: "Gemini 4 Carbon",
                    supports_vision: true,
                    note: "Gemini 4 旗艦深度分析",
                },
                ModelPreset {
                    id: "gemini-4-argon",
                    display_name: "Gemini 4 Argon",
                    supports_vision: true,
                    note: "Gemini 4 高階推理模型",
                },
            ],
            LlmProviderKind::OpenAI => &[
                ModelPreset {
                    id: "gpt-5.6-luna",
                    display_name: "GPT-5.6 Luna",
                    supports_vision: true,
                    note: "高性價比日常主力・支援截圖 OCR（推薦）",
                },
                ModelPreset {
                    id: "gpt-5.6-terra",
                    display_name: "GPT-5.6 Terra",
                    supports_vision: true,
                    note: "均衡多模態分析・支援截圖",
                },
                ModelPreset {
                    id: "gpt-5.6-sol",
                    display_name: "GPT-5.6 Sol",
                    supports_vision: true,
                    note: "深度推理旗艦・複雜 BD 乘區計算強",
                },
                ModelPreset {
                    id: "gpt-6-luna",
                    display_name: "GPT-6 Luna",
                    supports_vision: true,
                    note: "GPT-6 世代高效率主力",
                },
                ModelPreset {
                    id: "gpt-6.2-sol",
                    display_name: "GPT-6.2 Sol",
                    supports_vision: true,
                    note: "最新旗艦推理模型",
                },
            ],
            LlmProviderKind::Anthropic => &[
                ModelPreset {
                    id: "claude-sonnet-5-6",
                    display_name: "Claude Sonnet 5.6",
                    supports_vision: true,
                    note: "最新均衡主力・分析細緻・支援截圖 OCR（推薦）",
                },
                ModelPreset {
                    id: "claude-haiku-5-5",
                    display_name: "Claude Haiku 5.5",
                    supports_vision: true,
                    note: "高速低成本・支援截圖 OCR",
                },
                ModelPreset {
                    id: "claude-opus-5-6",
                    display_name: "Claude Opus 5.6",
                    supports_vision: true,
                    note: "最高階深度推理・適合極限配裝分析",
                },
                ModelPreset {
                    id: "claude-fable-5-2",
                    display_name: "Claude Fable 5.2",
                    supports_vision: true,
                    note: "進階綜合推理與說明",
                },
            ],
            LlmProviderKind::DeepSeek => &[
                ModelPreset {
                    id: "deepseek-flash",
                    display_name: "DeepSeek V4.1 Flash (deepseek-flash)",
                    supports_vision: false,
                    note: "最新主力・原生支援思考模式・僅文字（不支援截圖）",
                },
                ModelPreset {
                    id: "deepseek-v4-pro",
                    display_name: "DeepSeek V4 Pro (deepseek-v4-pro)",
                    supports_vision: false,
                    note: "高階深度推理・僅文字（不支援截圖 OCR）",
                },
            ],
            LlmProviderKind::OpenRouter => &[
                ModelPreset {
                    id: "openrouter/auto",
                    display_name: "OpenRouter Auto（自動路由）",
                    supports_vision: true,
                    note: "自動挑選當下最佳模型・永不過時（推薦）",
                },
                ModelPreset {
                    id: "google/gemini-4-hydrogen",
                    display_name: "Gemini 4 Hydrogen (via OpenRouter)",
                    supports_vision: true,
                    note: "速度快・支援截圖 OCR",
                },
                ModelPreset {
                    id: "openai/gpt-6-luna",
                    display_name: "GPT-6 Luna (via OpenRouter)",
                    supports_vision: true,
                    note: "高性價比・支援截圖 OCR",
                },
                ModelPreset {
                    id: "anthropic/claude-sonnet-5.5",
                    display_name: "Claude Sonnet 5.5 (via OpenRouter)",
                    supports_vision: true,
                    note: "分析細緻・支援截圖 OCR",
                },
                ModelPreset {
                    id: "anthropic/claude-opus-5.5",
                    display_name: "Claude Opus 5.5 (via OpenRouter)",
                    supports_vision: true,
                    note: "旗艦深度診斷・支援截圖 OCR",
                },
                ModelPreset {
                    id: "deepseek/deepseek-v4.1-flash",
                    display_name: "DeepSeek V4.1 Flash (via OpenRouter)",
                    supports_vision: false,
                    note: "超高性價比純文字分析",
                },
            ],
            LlmProviderKind::CustomOpenAI => &[
                ModelPreset {
                    id: "gpt-5.6-luna",
                    display_name: "自訂模型（建議直接按下方即時拉取清單）",
                    supports_vision: true,
                    note: "適用於中轉站、Groq、SiliconFlow、LM Studio 等",
                },
            ],
            LlmProviderKind::Ollama => &[
                ModelPreset {
                    id: "qwen2.5vl:7b",
                    display_name: "Qwen 2.5 VL 7B",
                    supports_vision: true,
                    note: "中文強・支援截圖 OCR（需約 6GB 顯存）",
                },
                ModelPreset {
                    id: "gemma3:12b",
                    display_name: "Gemma 3 12B",
                    supports_vision: true,
                    note: "多模態均衡・支援截圖 OCR",
                },
                ModelPreset {
                    id: "qwen3:8b",
                    display_name: "Qwen 3 8B",
                    supports_vision: false,
                    note: "新一代輕量純文字分析・速度快",
                },
                ModelPreset {
                    id: "qwen3:14b",
                    display_name: "Qwen 3 14B",
                    supports_vision: false,
                    note: "新一代高階純文字 BD 分析（需約 10GB 顯存）",
                },
                ModelPreset {
                    id: "llama3.2-vision:11b",
                    display_name: "Llama 3.2 Vision 11B",
                    supports_vision: true,
                    note: "支援截圖 OCR",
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
                "注意：Claude Pro / Max 網頁月費與 API 分開計費，需於 Anthropic Console 儲值。原生支援 Claude 5.x 與裝備截圖 OCR。"
            }
            LlmProviderKind::DeepSeek => {
                "單價極低、中文 BD 分析品質佳；但官方模型目前僅支援純文字，無法用於裝備截圖 OCR。"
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

    /// 判斷目前選用的模型是否支援多模態影像（裝備截圖 OCR）
    pub fn supports_vision(&self) -> bool {
        let model_id = self.model.trim();
        if let Some(preset) = self
            .provider
            .model_presets()
            .iter()
            .find(|p| p.id.eq_ignore_ascii_case(model_id))
        {
            return preset.supports_vision;
        }
        let lower = model_id.to_ascii_lowercase();
        if matches!(self.provider, LlmProviderKind::DeepSeek)
            || lower.contains("deepseek-flash")
            || lower.contains("deepseek-v4")
            || lower.contains("deepseek-chat")
            || lower.contains("deepseek-reasoner")
            || lower.contains("deepseek-r1")
        {
            return false;
        }
        if matches!(
            self.provider,
            LlmProviderKind::Gemini | LlmProviderKind::Anthropic
        ) {
            return true;
        }
        if matches!(self.provider, LlmProviderKind::Ollama) {
            return lower.contains("vl")
                || lower.contains("vision")
                || lower.contains("llava")
                || lower.contains("gemma3")
                || lower.contains("gemma4")
                || lower.contains("minicpm-v")
                || lower.contains("moondream");
        }
        true
    }
}

/// AI 構築分析的提問主題（用於一鍵複製提示詞與軟體內直連 AI 診斷）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AnalysisPromptFocus {
    /// 全面深度診斷：最缺短板 + 溢出檢查 + 邊際遞減 + 升級順序 + 生存短板
    #[default]
    Comprehensive,
    /// 專攻輸出瓶頸與邊際效應稀釋
    DamageMarginal,
    /// 專攻屬性溢出、達上限浪費與詞綴挪用
    OverflowAudit,
    /// 專攻生存防禦、抗性上限、EHP 與 Max Hit 暴斃風險
    SurvivalEhp,
}

impl AnalysisPromptFocus {
    pub fn all() -> &'static [Self] {
        &[
            Self::Comprehensive,
            Self::DamageMarginal,
            Self::OverflowAudit,
            Self::SurvivalEhp,
        ]
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::Comprehensive => "🎯 全面診斷",
            Self::DamageMarginal => "📈 傷害與邊際",
            Self::OverflowAudit => "⚠️ 溢出檢查",
            Self::SurvivalEhp => "🛡 生存 EHP",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Comprehensive => "一次問完：最缺哪塊提升最大、溢出浪費、邊際稀釋、Top 升級方案與生存短板",
            Self::DamageMarginal => "專攻 8 大傷害乘區稀釋、邊際遞減嚴重區，以及單位詞綴 DPS 提升最高的補法",
            Self::OverflowAudit => "專抓暴擊率/雙倍/抗性/格擋/封印/能量溢出，建議如何挪出詞綴格換有效屬性",
            Self::SurvivalEhp => "專攻血盾池、護甲非物理有效率、抗性上限與各屬性 Max Hit 暴斃短板",
        }
    }
}

/// 依指定主題產生《火炬之光：無限》BD 深度分析提示詞（供免 Key 一鍵複製給外部 AI 與軟體內直連共用）
pub fn build_analysis_prompt_with_focus(
    build_summary: &str,
    focus: AnalysisPromptFocus,
) -> String {
    let instructions = match focus {
        AnalysisPromptFocus::Comprehensive => {
            "你是《火炬之光：無限》資深 BD 構築與數值分析師。請嚴格依據下方提供的完整角色屬性、8 大傷害乘區計算、系統實測邊際收益與溢出檢測數據（不要憑空猜測未提供的數值），使用繁體中文輸出結構化、具體可執行的深度診斷：\n\
1. 【核心瓶頸診斷：目前最缺哪一塊、提升最大】\n\
   - 對照 8 大傷害乘區（基礎點傷 / Inc 加算 / More 疊乘 / 敵人承受 Taken / 暴擊率與暴傷 / 雙倍傷害 / 攻施速 / 穿透降抗）與系統實測邊際收益排行，點出目前最稀缺、投資報酬率最高的 1～2 個乘區，並說明原因與預估提升幅度。\n\
2. 【屬性溢出與無效投資檢查】\n\
   - 逐項檢查暴擊率（是否超過 100%）、雙倍傷害機率（是否超過 100%）、元素/腐蝕抗性（是否超出上限過多或未達標）、攻擊/法術格擋、魔力/生命封印是否超載、能量點數與限 1 詞條衝突風險；明確列出「已經溢出浪費的數值」與可騰出的詞綴空間。\n\
3. 【邊際效應遞減（過度稀釋區）診斷】\n\
   - 指出目前堆疊過高、再堆單位詞條收益已經很低的乘區（對照邊際收益排行墊底項與當前總加成），說明為何應該停止繼續堆該區，並建議將資源轉移到哪一區。\n\
4. 【最優先 3～5 個可執行升級方案（按性價比排序）】\n\
   - 結合目前裝備詞綴、主/輔助技能、英雄追憶、天賦盤、神格石板與契靈天命，給出具體的「替換哪件/哪條詞綴 → 換成什麼」建議。\n\
5. 【生存防禦與暴斃短板（EHP / Max Hit）】\n\
   - 檢視生命/護盾池、護甲與非物理護甲有效率、抗性上限、格擋/閃避/減傷/承受傷害轉化，指出物理/火/冰/電/蝕五種傷害中 Max Hit 最低、最容易被秒殺的弱點與補救方式。"
        }
        AnalysisPromptFocus::DamageMarginal => {
            "你是《火炬之光：無限》傷害數值與乘區優化專家。請嚴格依據下方 8 大傷害乘區計算與邊際收益實測數據，使用繁體中文進行深度輸出診斷：\n\
1. 【核心瓶頸診斷（最缺哪一塊）】找出目前占比最弱、再補一條詞綴 DPS 增幅最大的 2 個乘區，並對照系統實測邊際收益 Top 排序驗證。\n\
2. 【邊際效應遞減（稀釋最嚴重區）】指出 Inc 加算、暴傷、點傷、攻施速或穿透中已嚴重稀釋的區塊，量化說明繼續堆疊的報酬率衰退。\n\
3. 【More 疊乘與獨立乘區健檢】檢查目前 More 來源清單與輔助技能搭配，是否漏掉高性價比的獨立 More、敵人承受傷害（Taken）或雙倍傷害來源。\n\
4. 【輸出最大化改裝清單】給出 3～5 個最直接的詞綴/輔助/石板/契靈調整方案，並標註預期提升優先順序。"
        }
        AnalysisPromptFocus::OverflowAudit => {
            "你是《火炬之光：無限》BD 資源配置審計師。請嚴格依據下方「溢出與上限自動檢測」與完整屬性/配裝數據，使用繁體中文找出所有浪費掉的屬性與詞綴格：\n\
1. 【已溢出屬性清單】逐一核對暴擊值（超過 100% 暴擊率的部分）、雙倍傷害機率（超過 100%）、火/冰/電/蝕抗性（超出各自上限的冗餘值）、攻/法格擋率、避免異常（超過 100%）、魔力/生命封印超載與能量點數浪費。\n\
2. 【邊際過低＝變相浪費】點出邊際收益排行墊底、投入多條詞綴卻換不到顯著 DPS/EHP 的區塊。\n\
3. 【詞綴挪用與替換建議】針對上述每一項溢出或低效詞條，直接指出可以從哪件裝備、石板或天賦挪出空間，並改換成當前最缺的短板屬性（參考邊際收益 Top 項）。"
        }
        AnalysisPromptFocus::SurvivalEhp => {
            "你是《火炬之光：無限》高難生存與防禦架構分析師。請嚴格依據下方角色生存屬性、EHP 與 Max Hit 數據，使用繁體中文輸出防禦診斷：\n\
1. 【暴斃短板診斷】對比物理、火焰、冰冷、閃電、腐蝕五種傷害的 Max Hit 與 EHP，找出最低的 1～2 項並說明高難深空/幽邃最容易暴斃的情境（單次重擊 vs 持續傷害 vs 穿透/減抗）。\n\
2. 【抗性與減傷層級健檢】檢查四抗是否達標、抗性上限、護甲物理/非物理減傷與非物理護甲有效率、承受傷害轉化、格擋/閃避、受傷緩衝與避免異常狀態的缺口。\n\
3. 【生存升級優先序】在不大幅犧牲核心輸出的前提下，給出 3～5 個性價比最高的防禦補強方案（裝備詞綴、光環、石板、天賦或契靈），並標註是否可挪用溢出屬性來換生存。"
        }
    };

    format!(
        "{}\n\n請最後附上一張精簡摘要表（欄位：問題類別｜現況數值｜建議調整｜優先級）。\n\n=== 當前角色完整 BD 屬性與計算數據 ===\n{}",
        instructions, build_summary
    )
}

/// 統一產生《火炬之光：無限》BD 全面深度分析提示詞（預設全面診斷模式）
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
    let prompt = build_analysis_prompt_with_focus(build_summary, focus);

    match config.provider {
        LlmProviderKind::Gemini => {
            let url = format!(
                "{}/models/{}:generateContent?key={}",
                config.base_url.trim().trim_end_matches('/'),
                config.model.trim(),
                config.api_key.trim()
            );
            let body = json!({
                "contents": [{ "parts": [{ "text": prompt }] }]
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
                "max_tokens": 2048,
                "messages": [{ "role": "user", "content": prompt }]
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
                "temperature": 0.3,
                "messages": [{ "role": "user", "content": prompt }]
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

/// 呼叫可抽換的多模態 LLM 解析遊戲截圖中的裝備詞綴或角色面板
pub fn extract_tooltip_lines_from_image(
    config: &LlmConfig,
    image_base64: &str,
) -> Result<Vec<String>, String> {
    if !config.is_connected() {
        return Err("尚未設定 AI 連線，請先至「⚙ 設定」填寫 API Key 或本地 Ollama。".to_string());
    }
    if !config.supports_vision() {
        return Err(format!(
            "目前模型「{}」僅支援純文字，無法進行截圖 OCR。請至「⚙ 設定」切換支援圖片的模型（例如 Gemini 3.8 Flash、GPT-5.6 Luna、Claude Sonnet 5.6 或 Ollama qwen2.5vl:7b）。",
            config.model
        ));
    }

    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(45))
        .build()
        .map_err(|e| e.to_string())?;
    let prompt = "請從這張《火炬之光：無限》截圖中提取裝備或石板上的所有詞綴文字。\
                  每行一條詞綴，只輸出純文字詞綴列表，不要額外解釋；若字跡模糊無法確認請加上 [模糊] 標記。";

    let raw_text = match config.provider {
        LlmProviderKind::Gemini => {
            let url = format!(
                "{}/models/{}:generateContent?key={}",
                config.base_url.trim().trim_end_matches('/'),
                config.model.trim(),
                config.api_key.trim()
            );
            let body = json!({
                "contents": [{
                    "parts": [
                        { "text": prompt },
                        { "inline_data": { "mime_type": "image/png", "data": image_base64 } }
                    ]
                }]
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
                .unwrap_or("")
                .to_string()
        }
        LlmProviderKind::Anthropic => {
            let url = format!(
                "{}/messages",
                config.base_url.trim().trim_end_matches('/')
            );
            let body = json!({
                "model": config.model.trim(),
                "max_tokens": 1024,
                "messages": [{
                    "role": "user",
                    "content": [
                        {
                            "type": "image",
                            "source": {
                                "type": "base64",
                                "media_type": "image/png",
                                "data": image_base64
                            }
                        },
                        { "type": "text", "text": prompt }
                    ]
                }]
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
                .unwrap_or("")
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
            let body = json!({
                "model": config.model.trim(),
                "messages": [{
                    "role": "user",
                    "content": [
                        { "type": "text", "text": prompt },
                        { "type": "image_url", "image_url": { "url": format!("data:image/png;base64,{}", image_base64) } }
                    ]
                }]
            });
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
                .unwrap_or("")
                .to_string()
        }
    };

    Ok(raw_text
        .lines()
        .map(|l| l.trim().trim_start_matches('-').trim().to_string())
        .filter(|l| !l.is_empty())
        .collect())
}
