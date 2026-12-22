use serde::{Deserialize, Serialize};
use serde_json::json;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LlmProviderKind {
    OpenAI,
    DeepSeek,
    Gemini,
    Ollama,
}

impl LlmProviderKind {
    pub fn label(&self) -> &'static str {
        match self {
            LlmProviderKind::OpenAI => "OpenAI",
            LlmProviderKind::DeepSeek => "DeepSeek",
            LlmProviderKind::Gemini => "Gemini",
            LlmProviderKind::Ollama => "Ollama (Local)",
        }
    }

    pub fn default_base_url(&self) -> &'static str {
        match self {
            LlmProviderKind::OpenAI => "https://api.openai.com/v1",
            LlmProviderKind::DeepSeek => "https://api.deepseek.com/v1",
            LlmProviderKind::Gemini => "https://generativelanguage.googleapis.com/v1beta",
            LlmProviderKind::Ollama => "http://localhost:11434/v1",
        }
    }

    pub fn default_model(&self) -> &'static str {
        match self {
            LlmProviderKind::OpenAI => "gpt-4o-mini",
            LlmProviderKind::DeepSeek => "deepseek-chat",
            LlmProviderKind::Gemini => "gemini-2.5-flash",
            LlmProviderKind::Ollama => "qwen2.5vl:7b",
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
    /// 檢查是否已完成 AI 連線設定（Gemini / OpenAI / DeepSeek 需填寫 API Key；Ollama 需填寫位址與模型）
    pub fn is_connected(&self) -> bool {
        match self.provider {
            LlmProviderKind::Ollama => {
                !self.base_url.trim().is_empty() && !self.model.trim().is_empty()
            }
            LlmProviderKind::OpenAI | LlmProviderKind::DeepSeek | LlmProviderKind::Gemini => {
                !self.api_key.trim().is_empty() && !self.model.trim().is_empty()
            }
        }
    }
}

/// 呼叫已連接的 LLM 進行《火炬之光：無限》BD 瓶頸與升級建議分析
pub fn analyze_build_with_llm(config: &LlmConfig, build_summary: &str) -> Result<String, String> {
    if !config.is_connected() {
        return Err("尚未設定 AI 連線，請先至「⚙ 設定」填寫 API Key 或本地 Ollama。".to_string());
    }
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(45))
        .build()
        .map_err(|e| e.to_string())?;
    let prompt = format!(
        "你是《火炬之光：無限》專業 BD 構築分析師。請根據以下角色構築與 8 大傷害乘區數據，使用繁體中文輸出簡潔、具體、可執行的分析：\n\
        1. 當前構築核心瓶頸（指出最稀缺或過度稀釋的乘區）\n\
        2. 優先度最高的 3 個具體提升方向（裝備詞綴 / 輔助技能 / 追憶 / 石板）\n\
        3. 生存與抗性補強建議\n\n\
        --- 構築數據 ---\n{}",
        build_summary
    );

    match config.provider {
        LlmProviderKind::Gemini => {
            let url = format!(
                "{}/models/{}:generateContent?key={}",
                config.base_url.trim_end_matches('/'),
                config.model,
                config.api_key.trim()
            );
            let body = json!({
                "contents": [{ "parts": [{ "text": prompt }] }]
            });
            let resp = client.post(url).json(&body).send().map_err(|e| e.to_string())?;
            if !resp.status().is_success() {
                return Err(format!("Gemini HTTP {}: {}", resp.status(), resp.text().unwrap_or_default()));
            }
            let v: serde_json::Value = resp.json().map_err(|e| e.to_string())?;
            Ok(v["candidates"][0]["content"]["parts"][0]["text"]
                .as_str()
                .unwrap_or("（AI 未回傳文字內容）")
                .trim()
                .to_string())
        }
        LlmProviderKind::OpenAI | LlmProviderKind::DeepSeek | LlmProviderKind::Ollama => {
            let url = format!("{}/chat/completions", config.base_url.trim_end_matches('/'));
            let body = json!({
                "model": config.model,
                "temperature": 0.3,
                "messages": [{ "role": "user", "content": prompt }]
            });
            let mut req = client.post(url).json(&body);
            if !config.api_key.trim().is_empty() {
                req = req.bearer_auth(config.api_key.trim());
            }
            let resp = req.send().map_err(|e| e.to_string())?;
            if !resp.status().is_success() {
                return Err(format!("LLM HTTP {}: {}", resp.status(), resp.text().unwrap_or_default()));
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
    let client = reqwest::blocking::Client::new();
    let prompt = "請從這張《火炬之光：無限》截圖中提取裝備或石板上的所有詞綴文字。\
                  每行一條詞綴，只輸出純文字詞綴列表，不要額外解釋；若字跡模糊無法確認請加上 [模糊] 標記。";

    let raw_text = match config.provider {
        LlmProviderKind::Gemini => {
            if config.api_key.trim().is_empty() {
                return Err("請先填寫 Gemini API Key".to_string());
            }
            let url = format!(
                "{}/models/{}:generateContent?key={}",
                config.base_url.trim_end_matches('/'),
                config.model,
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
            let resp = client.post(url).json(&body).send().map_err(|e| e.to_string())?;
            if !resp.status().is_success() {
                return Err(format!("Gemini HTTP {}: {}", resp.status(), resp.text().unwrap_or_default()));
            }
            let v: serde_json::Value = resp.json().map_err(|e| e.to_string())?;
            v["candidates"][0]["content"]["parts"][0]["text"]
                .as_str()
                .unwrap_or("")
                .to_string()
        }
        LlmProviderKind::OpenAI | LlmProviderKind::DeepSeek | LlmProviderKind::Ollama => {
            let url = format!("{}/chat/completions", config.base_url.trim_end_matches('/'));
            let body = json!({
                "model": config.model,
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
            let resp = req.send().map_err(|e| e.to_string())?;
            if !resp.status().is_success() {
                return Err(format!("LLM HTTP {}: {}", resp.status(), resp.text().unwrap_or_default()));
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
