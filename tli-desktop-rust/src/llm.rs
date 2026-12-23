use serde::{Deserialize, Serialize};
use serde_json::json;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LlmProviderKind {
    Gemini,
    OpenAI,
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

impl LlmProviderKind {
    pub const ALL: &'static [LlmProviderKind] = &[
        LlmProviderKind::Gemini,
        LlmProviderKind::OpenAI,
        LlmProviderKind::DeepSeek,
        LlmProviderKind::OpenRouter,
        LlmProviderKind::CustomOpenAI,
        LlmProviderKind::Ollama,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            LlmProviderKind::Gemini => "Gemini (推薦免費)",
            LlmProviderKind::OpenAI => "OpenAI",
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
                    id: "gemini-2.5-flash",
                    display_name: "Gemini 2.5 Flash",
                    supports_vision: true,
                    note: "免費額度佳・快速均衡・支援截圖 OCR（推薦）",
                },
                ModelPreset {
                    id: "gemini-2.5-flash-lite",
                    display_name: "Gemini 2.5 Flash-Lite",
                    supports_vision: true,
                    note: "極速超省額度・支援截圖 OCR",
                },
                ModelPreset {
                    id: "gemini-2.5-pro",
                    display_name: "Gemini 2.5 Pro",
                    supports_vision: true,
                    note: "深度推理・適合複雜 BD 乘區診斷",
                },
                ModelPreset {
                    id: "gemini-2.0-flash",
                    display_name: "Gemini 2.0 Flash",
                    supports_vision: true,
                    note: "舊版穩定模型・支援截圖",
                },
            ],
            LlmProviderKind::OpenAI => &[
                ModelPreset {
                    id: "gpt-4o-mini",
                    display_name: "GPT-4o mini",
                    supports_vision: true,
                    note: "性價比高・支援截圖 OCR（推薦）",
                },
                ModelPreset {
                    id: "gpt-4.1-mini",
                    display_name: "GPT-4.1 mini",
                    supports_vision: true,
                    note: "指令遵循強・支援截圖",
                },
                ModelPreset {
                    id: "gpt-4.1",
                    display_name: "GPT-4.1",
                    supports_vision: true,
                    note: "高精度分析・支援截圖",
                },
                ModelPreset {
                    id: "gpt-4o",
                    display_name: "GPT-4o",
                    supports_vision: true,
                    note: "全能多模態模型",
                },
                ModelPreset {
                    id: "o4-mini",
                    display_name: "o4-mini",
                    supports_vision: true,
                    note: "數學推理強・分析較慢",
                },
            ],
            LlmProviderKind::DeepSeek => &[
                ModelPreset {
                    id: "deepseek-chat",
                    display_name: "DeepSeek-V3 (deepseek-chat)",
                    supports_vision: false,
                    note: "超便宜・中文強・僅文字（不支援截圖 OCR）",
                },
                ModelPreset {
                    id: "deepseek-reasoner",
                    display_name: "DeepSeek-R1 (deepseek-reasoner)",
                    supports_vision: false,
                    note: "深度思考推理・僅文字（不支援截圖 OCR）",
                },
            ],
            LlmProviderKind::OpenRouter => &[
                ModelPreset {
                    id: "google/gemini-2.5-flash",
                    display_name: "Gemini 2.5 Flash (via OpenRouter)",
                    supports_vision: true,
                    note: "速度快・支援截圖",
                },
                ModelPreset {
                    id: "openai/gpt-4o-mini",
                    display_name: "GPT-4o mini (via OpenRouter)",
                    supports_vision: true,
                    note: "性價比高・支援截圖",
                },
                ModelPreset {
                    id: "anthropic/claude-sonnet-4",
                    display_name: "Claude Sonnet 4 (via OpenRouter)",
                    supports_vision: true,
                    note: "分析細緻・支援截圖",
                },
                ModelPreset {
                    id: "deepseek/deepseek-chat-v3-0324",
                    display_name: "DeepSeek V3 (via OpenRouter)",
                    supports_vision: false,
                    note: "高性價比純文字分析",
                },
                ModelPreset {
                    id: "meta-llama/llama-4-maverick:free",
                    display_name: "Llama 4 Maverick (Free)",
                    supports_vision: true,
                    note: "OpenRouter 免費層模型",
                },
            ],
            LlmProviderKind::CustomOpenAI => &[
                ModelPreset {
                    id: "gpt-4o-mini",
                    display_name: "自訂模型（請於下方輸入 Model ID）",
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
                    note: "多模態均衡・支援截圖",
                },
                ModelPreset {
                    id: "qwen2.5:7b",
                    display_name: "Qwen 2.5 7B",
                    supports_vision: false,
                    note: "輕量純文字分析・速度快",
                },
                ModelPreset {
                    id: "qwen2.5:14b",
                    display_name: "Qwen 2.5 14B",
                    supports_vision: false,
                    note: "較強純文字 BD 分析（需約 10GB 顯存）",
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
            LlmProviderKind::DeepSeek => "貼上 sk-... 開頭的 DeepSeek API Key",
            LlmProviderKind::OpenRouter => "貼上 sk-or-... 開頭的 OpenRouter API Key",
            LlmProviderKind::CustomOpenAI => "貼上中轉站 / 服務商提供的 API Key",
            LlmProviderKind::Ollama => "本機 Ollama 通常不需填寫 API Key",
        }
    }

    pub fn provider_guide_note(&self) -> &'static str {
        match self {
            LlmProviderKind::Gemini => {
                "最推薦給一般玩家：使用 Google 帳號登入 AI Studio 即可免費建立 API Key（無需綁卡），支援 BD 分析與裝備截圖辨識。"
            }
            LlmProviderKind::OpenAI => {
                "注意：ChatGPT Plus / Pro 網頁月費與 API 分開計費，需於 OpenAI Platform 另外儲值才能使用 API Key。"
            }
            LlmProviderKind::DeepSeek => {
                "單價極低、中文 BD 分析品質佳；但官方模型目前僅支援純文字，無法用於裝備截圖 OCR。"
            }
            LlmProviderKind::OpenRouter => {
                "單一金鑰即可切換 Gemini / GPT / Claude / DeepSeek 等數百種模型，亦提供多款 :free 免費模型。"
            }
            LlmProviderKind::CustomOpenAI => {
                "相容任何提供 /chat/completions 介面的服務（如 Groq、SiliconFlow、LM Studio、第三方中轉站）。"
            }
            LlmProviderKind::Ollama => {
                "完全免費且離線運行於自己的電腦，請先啟動本機 Ollama 並下載模型（可點下方「偵測本機模型」自動帶入）。"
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
    /// 檢查是否已填寫基本 AI 連線設定（Gemini / OpenAI / DeepSeek / OpenRouter / 自訂需填 API Key；Ollama 需填位址與模型）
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
            || lower.contains("deepseek-chat")
            || lower.contains("deepseek-reasoner")
            || lower.contains("deepseek-r1")
        {
            return false;
        }
        if matches!(self.provider, LlmProviderKind::Gemini) {
            return true;
        }
        if matches!(self.provider, LlmProviderKind::Ollama) {
            return lower.contains("vl")
                || lower.contains("vision")
                || lower.contains("llava")
                || lower.contains("gemma3")
                || lower.contains("minicpm-v")
                || lower.contains("moondream");
        }
        true
    }
}

/// 統一產生《火炬之光：無限》BD 分析提示詞（供「軟體內 AI 直連」與「免 Key 一鍵複製給網頁版 AI」共用）
pub fn build_analysis_prompt(build_summary: &str) -> String {
    format!(
        "你是《火炬之光：無限》專業 BD 構築分析師。請根據以下角色構築與 8 大傷害乘區數據，使用繁體中文輸出簡潔、具體、可執行的分析：\n\
        1. 【核心瓶頸診斷】指出目前最稀缺或過度稀釋的乘區（例如點傷、Inc、More、暴擊、雙倍、降抗、攻速/施速）\n\
        2. 【最優先 3 個升級方向】給出具體可執行的調整建議（裝備詞綴 / 輔助技能 / 英雄追憶 / 神格石板 / 契靈命運）\n\
        3. 【生存與抗性補強】針對當前生命、護盾、護甲、抗性與 EHP 指出短板與補救方式\n\n\
        --- 當前角色構築數據 ---\n{}",
        build_summary
    )
}

fn friendly_http_error(provider: LlmProviderKind, status: reqwest::StatusCode, body: &str) -> String {
    let snippet: String = body.chars().take(240).collect();
    let hint = match status.as_u16() {
        400 => "請求格式錯誤或模型名稱不正確（請檢查 Model 名稱與該模型是否支援目前功能）",
        401 | 403 => "API Key 無效、權限不足或已過期（提醒：ChatGPT Plus / Claude Pro 網頁月費無法直接當 API Key 使用）",
        404 => "找不到指定的 API 端點或模型（請檢查 Base URL 與 Model 名稱）",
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
        LlmProviderKind::OpenAI
        | LlmProviderKind::DeepSeek
        | LlmProviderKind::OpenRouter
        | LlmProviderKind::CustomOpenAI
        | LlmProviderKind::Ollama => {
            let url = format!(
                "{}/chat/completions",
                config.base_url.trim().trim_end_matches('/')
            );
            let mut body = json!({
                "model": config.model.trim(),
                "messages": [{ "role": "user", "content": "Reply OK" }],
                "max_tokens": 16
            });
            // o-series reasoning models reject max_tokens in favor of max_completion_tokens
            if config.model.trim().starts_with("o1")
                || config.model.trim().starts_with("o3")
                || config.model.trim().starts_with("o4")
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

/// 推導本機 Ollama 的 `/api/tags` 位址（兼容結尾有無 `/v1`）
pub fn ollama_tags_url(base_url: &str) -> String {
    let trimmed = base_url.trim().trim_end_matches('/');
    let root = trimmed.strip_suffix("/v1").unwrap_or(trimmed);
    format!("{}/api/tags", root)
}

/// 向本機 Ollama 查詢已安裝的模型清單
pub fn fetch_ollama_models(base_url: &str) -> Result<Vec<String>, String> {
    let url = ollama_tags_url(base_url);
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(5))
        .build()
        .map_err(|e| e.to_string())?;
    let resp = client
        .get(url)
        .send()
        .map_err(|e| friendly_network_error(LlmProviderKind::Ollama, &e))?;
    if !resp.status().is_success() {
        let st = resp.status();
        let txt = resp.text().unwrap_or_default();
        return Err(friendly_http_error(LlmProviderKind::Ollama, st, &txt));
    }
    let v: serde_json::Value = resp.json().map_err(|e| e.to_string())?;
    let mut models = Vec::new();
    if let Some(arr) = v["models"].as_array() {
        for item in arr {
            if let Some(name) = item["name"].as_str() {
                models.push(name.to_string());
            }
        }
    }
    if models.is_empty() {
        return Err("已連線到 Ollama，但尚未下載任何模型。請先執行例如 `ollama pull qwen2.5vl:7b`。".to_string());
    }
    Ok(models)
}

/// 呼叫已連接的 LLM 進行《火炬之光：無限》BD 瓶頸與升級建議分析
pub fn analyze_build_with_llm(config: &LlmConfig, build_summary: &str) -> Result<String, String> {
    if !config.is_connected() {
        return Err("尚未設定 AI 連線，請先至「⚙ 設定」填寫 API Key 或本地 Ollama。".to_string());
    }
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(60))
        .build()
        .map_err(|e| e.to_string())?;
    let prompt = build_analysis_prompt(build_summary);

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
        LlmProviderKind::OpenAI
        | LlmProviderKind::DeepSeek
        | LlmProviderKind::OpenRouter
        | LlmProviderKind::CustomOpenAI
        | LlmProviderKind::Ollama => {
            let url = format!(
                "{}/chat/completions",
                config.base_url.trim().trim_end_matches('/')
            );
            let mut body = json!({
                "model": config.model.trim(),
                "temperature": 0.3,
                "messages": [{ "role": "user", "content": prompt }]
            });
            if config.model.trim().starts_with("o1")
                || config.model.trim().starts_with("o3")
                || config.model.trim().starts_with("o4")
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
            "目前模型「{}」僅支援純文字，無法進行截圖 OCR。請至「⚙ 設定」切換支援圖片的模型（例如 Gemini 2.5 Flash、GPT-4o mini 或 Ollama qwen2.5vl:7b）。",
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
                "temperature": 0.1,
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
