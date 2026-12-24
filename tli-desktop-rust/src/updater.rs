//! GitHub Releases 自動更新模組。
//!
//! 流程：背景檢查最新 Release → SemVer 數字比對 → 解析 `MIN_VERSION` 強更門檻 →
//! 串流下載 `.exe` 至暫存目錄並以 `.sha256` 驗證 → `self_replace` 自我替換後重啟。

use eframe::egui;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

/// 目前執行檔版本（由 `Cargo.toml` 的 `version` 帶入）。
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

const DEFAULT_UPDATE_API_URL: &str = "https://api.github.com/repos/hengjiahu/TOB/releases/latest";
const DEFAULT_RELEASES_PAGE_URL: &str = "https://github.com/hengjiahu/TOB/releases/latest";

const ASSET_PREFIX: &str = "tli-assistant-v";
const ASSET_SUFFIX: &str = "-windows-x64.exe";

/// 更新檢查 API 端點（可於編譯期以 `TOB_UPDATE_API_URL` 覆寫）。
pub fn update_api_url() -> &'static str {
    option_env!("TOB_UPDATE_API_URL").unwrap_or(DEFAULT_UPDATE_API_URL)
}

/// Release 下載頁（可於編譯期以 `TOB_RELEASES_PAGE_URL` 覆寫）。
pub fn releases_page_url() -> &'static str {
    option_env!("TOB_RELEASES_PAGE_URL").unwrap_or(DEFAULT_RELEASES_PAGE_URL)
}

fn user_agent() -> String {
    format!("tli-assistant/{}", CURRENT_VERSION)
}

/// 最新 Release 的整理後資訊。
#[derive(Debug, Clone, PartialEq)]
pub struct ReleaseInfo {
    /// 正規化後版號（不含 `v`），例如 `1.8.0`。
    pub version: String,
    pub tag_name: String,
    pub notes: String,
    pub html_url: String,
    pub exe_name: String,
    pub exe_url: String,
    pub exe_size: Option<u64>,
    pub sha256_url: Option<String>,
    pub min_version: Option<String>,
    pub force_update: bool,
}

/// 背景執行緒回傳給 UI 的訊息。
#[derive(Debug)]
pub enum UpdateMessage {
    /// `Ok(None)` 表示已是最新版。
    CheckResult(Result<Option<ReleaseInfo>, String>),
    Progress { downloaded: u64, total: Option<u64> },
    /// 下載並驗證完成的暫存檔路徑。
    Downloaded(Result<PathBuf, String>),
}

#[derive(Debug, Clone, PartialEq)]
pub enum UpdatePhase {
    Idle,
    Checking,
    UpToDate,
    /// 檢查失敗（靜默，不打擾玩家）。
    CheckFailed(String),
    Available,
    Downloading { downloaded: u64, total: Option<u64> },
    ReadyToApply(PathBuf),
    /// 下載、驗證或替換失敗。
    Failed(String),
}

#[derive(Debug, Clone)]
pub struct UpdateState {
    pub phase: UpdatePhase,
    pub release: Option<ReleaseInfo>,
}

impl Default for UpdateState {
    fn default() -> Self {
        Self {
            phase: UpdatePhase::Idle,
            release: None,
        }
    }
}

impl UpdateState {
    /// 是否有可提示給玩家的新版（含下載中／可重啟／下載失敗）。
    pub fn has_update(&self) -> bool {
        self.release.is_some()
            && matches!(
                self.phase,
                UpdatePhase::Available
                    | UpdatePhase::Downloading { .. }
                    | UpdatePhase::ReadyToApply(_)
                    | UpdatePhase::Failed(_)
            )
    }

    pub fn is_forced(&self) -> bool {
        self.release.as_ref().map(|r| r.force_update).unwrap_or(false)
    }

    /// 強制更新且尚未失敗時，禁止關閉更新彈窗。
    pub fn blocks_dismiss(&self) -> bool {
        self.is_forced() && self.has_update() && !matches!(self.phase, UpdatePhase::Failed(_))
    }

    /// 套用一則背景訊息；回傳 `true` 代表需要自動開啟（強制）更新彈窗。
    pub fn apply_message(&mut self, msg: UpdateMessage) -> bool {
        match msg {
            UpdateMessage::CheckResult(Ok(Some(rel))) => {
                let force = rel.force_update;
                self.release = Some(rel);
                self.phase = UpdatePhase::Available;
                force
            }
            UpdateMessage::CheckResult(Ok(None)) => {
                self.phase = UpdatePhase::UpToDate;
                false
            }
            UpdateMessage::CheckResult(Err(err)) => {
                self.phase = UpdatePhase::CheckFailed(err);
                false
            }
            UpdateMessage::Progress { downloaded, total } => {
                if matches!(self.phase, UpdatePhase::Downloading { .. }) {
                    self.phase = UpdatePhase::Downloading { downloaded, total };
                }
                false
            }
            UpdateMessage::Downloaded(Ok(path)) => {
                self.phase = UpdatePhase::ReadyToApply(path);
                false
            }
            UpdateMessage::Downloaded(Err(err)) => {
                self.phase = UpdatePhase::Failed(err);
                false
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 版號與 Release Notes 解析
// ---------------------------------------------------------------------------

/// 解析 SemVer 為 `(major, minor, patch)`；容許 `v` 前綴、缺省的 minor/patch 與預發布後綴。
pub fn parse_semver(s: &str) -> Option<(u64, u64, u64)> {
    let t = s.trim();
    let t = t.strip_prefix('v').or_else(|| t.strip_prefix('V')).unwrap_or(t);
    let core = t.split(|c| c == '-' || c == '+').next()?.trim();
    if core.is_empty() {
        return None;
    }
    let mut parts = core.split('.');
    let major = parts.next()?.trim().parse::<u64>().ok()?;
    let minor = match parts.next() {
        Some(p) => p.trim().parse::<u64>().ok()?,
        None => 0,
    };
    let patch = match parts.next() {
        Some(p) => p.trim().parse::<u64>().ok()?,
        None => 0,
    };
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

/// `latest` 是否比 `current` 新（數字比對，非字串比較）。
pub fn is_newer_version(current: &str, latest: &str) -> bool {
    match (parse_semver(current), parse_semver(latest)) {
        (Some(c), Some(l)) => l > c,
        _ => false,
    }
}

/// `current` 是否低於強更門檻 `min`。
pub fn is_below_min_version(current: &str, min: &str) -> bool {
    match (parse_semver(current), parse_semver(min)) {
        (Some(c), Some(m)) => c < m,
        _ => false,
    }
}

/// 從 Release Notes 解析 `MIN_VERSION: x.y.z`（不分大小寫，支援全形冒號與 `v` 前綴）。
pub fn parse_min_version_from_notes(notes: &str) -> Option<String> {
    let re = regex::Regex::new(r"(?i)MIN_VERSION\s*[:：=]\s*[vV]?(\d+(?:\.\d+){0,2})").ok()?;
    let caps = re.captures(notes)?;
    let v = caps.get(1)?.as_str().to_string();
    parse_semver(&v).map(|_| v)
}

/// 從 `.sha256` 檔內文抽出 64 位十六進位雜湊（小寫）。
pub fn extract_sha256_hex(text: &str) -> Option<String> {
    text.split(|c: char| c.is_whitespace() || c == '*' || c == '=' || c == ':')
        .map(|tok| tok.trim())
        .find(|tok| tok.len() == 64 && tok.chars().all(|c| c.is_ascii_hexdigit()))
        .map(|tok| tok.to_ascii_lowercase())
}

/// 將 GitHub `releases/latest` JSON 轉為 [`ReleaseInfo`]；已是最新版時回傳 `Ok(None)`。
pub fn release_from_json(
    json: &serde_json::Value,
    current: &str,
) -> Result<Option<ReleaseInfo>, String> {
    let tag_name = json
        .get("tag_name")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "Release 缺少 tag_name".to_string())?
        .to_string();
    let (ma, mi, pa) =
        parse_semver(&tag_name).ok_or_else(|| format!("無法解析版號：{}", tag_name))?;
    let version = format!("{}.{}.{}", ma, mi, pa);
    if !is_newer_version(current, &version) {
        return Ok(None);
    }

    let notes = json
        .get("body")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let html_url = json
        .get("html_url")
        .and_then(|v| v.as_str())
        .unwrap_or(releases_page_url())
        .to_string();

    let assets = json
        .get("assets")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let asset_name = |a: &serde_json::Value| -> String {
        a.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string()
    };
    let exe = assets
        .iter()
        .find(|a| {
            let n = asset_name(a);
            n.starts_with(ASSET_PREFIX) && n.ends_with(ASSET_SUFFIX)
        })
        .ok_or_else(|| "Release 中找不到 Windows x64 執行檔資產".to_string())?;
    let exe_name = asset_name(exe);
    let exe_url = exe
        .get("browser_download_url")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "執行檔資產缺少下載網址".to_string())?
        .to_string();
    let exe_size = exe.get("size").and_then(|v| v.as_u64());
    let sha_name = format!("{}.sha256", exe_name);
    let sha256_url = assets
        .iter()
        .find(|a| asset_name(a) == sha_name)
        .and_then(|a| a.get("browser_download_url").and_then(|v| v.as_str()))
        .map(|s| s.to_string());

    let min_version = parse_min_version_from_notes(&notes);
    let force_update = min_version
        .as_deref()
        .map(|m| is_below_min_version(current, m))
        .unwrap_or(false);

    Ok(Some(ReleaseInfo {
        version,
        tag_name,
        notes,
        html_url,
        exe_name,
        exe_url,
        exe_size,
        sha256_url,
        min_version,
        force_update,
    }))
}

// ---------------------------------------------------------------------------
// 網路：檢查與下載
// ---------------------------------------------------------------------------

fn build_client(timeout: Option<Duration>) -> Result<reqwest::blocking::Client, String> {
    let mut builder = reqwest::blocking::Client::builder()
        .user_agent(user_agent())
        .connect_timeout(Duration::from_secs(15));
    builder = builder.timeout(timeout);
    builder.build().map_err(|e| format!("建立 HTTP 客戶端失敗：{}", e))
}

fn describe_http_error(status: reqwest::StatusCode) -> String {
    match status.as_u16() {
        403 | 429 => format!("GitHub API 速率限制或拒絕存取（HTTP {}）", status.as_u16()),
        404 => "找不到 Release（HTTP 404）".to_string(),
        code => format!("HTTP {}", code),
    }
}

/// 同步檢查最新 Release。
pub fn check_latest_release() -> Result<Option<ReleaseInfo>, String> {
    let client = build_client(Some(Duration::from_secs(20)))?;
    let resp = client
        .get(update_api_url())
        .header(reqwest::header::ACCEPT, "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .send()
        .map_err(|e| format!("連線失敗：{}", e))?;
    let status = resp.status();
    if !status.is_success() {
        return Err(describe_http_error(status));
    }
    let json: serde_json::Value = resp.json().map_err(|e| format!("解析回應失敗：{}", e))?;
    release_from_json(&json, CURRENT_VERSION)
}

/// 於背景執行緒檢查更新，結果透過 `tx` 回傳。
pub fn spawn_check(tx: Sender<UpdateMessage>, ctx: egui::Context) {
    std::thread::spawn(move || {
        let res = check_latest_release();
        let _ = tx.send(UpdateMessage::CheckResult(res));
        ctx.request_repaint();
    });
}

fn download_expected_sha256(
    client: &reqwest::blocking::Client,
    url: &str,
) -> Result<String, String> {
    let resp = client
        .get(url)
        .send()
        .map_err(|e| format!("下載校驗檔失敗：{}", e))?;
    if !resp.status().is_success() {
        return Err(format!("下載校驗檔失敗：{}", describe_http_error(resp.status())));
    }
    let text = resp.text().map_err(|e| format!("讀取校驗檔失敗：{}", e))?;
    extract_sha256_hex(&text).ok_or_else(|| "校驗檔格式不正確".to_string())
}

fn temp_download_path(release: &ReleaseInfo) -> PathBuf {
    std::env::temp_dir().join(format!("tli-assistant-update-v{}.exe", release.version))
}

fn download_release_blocking(
    release: &ReleaseInfo,
    tx: &Sender<UpdateMessage>,
    ctx: &egui::Context,
) -> Result<PathBuf, String> {
    let client = build_client(None)?;
    let expected = match release.sha256_url.as_deref() {
        Some(url) => Some(download_expected_sha256(&client, url)?),
        None => None,
    };

    let mut resp = client
        .get(&release.exe_url)
        .send()
        .map_err(|e| format!("下載失敗：{}", e))?;
    if !resp.status().is_success() {
        return Err(format!("下載失敗：{}", describe_http_error(resp.status())));
    }
    let total = resp.content_length().or(release.exe_size);

    let tmp_path = temp_download_path(release);
    let result = (|| -> Result<String, String> {
        let mut file = std::fs::File::create(&tmp_path)
            .map_err(|e| format!("無法建立暫存檔：{}", e))?;
        let mut hasher = Sha256::new();
        let mut buf = vec![0u8; 64 * 1024];
        let mut downloaded: u64 = 0;
        let mut last_report = Instant::now();
        loop {
            let n = resp.read(&mut buf).map_err(|e| format!("下載中斷：{}", e))?;
            if n == 0 {
                break;
            }
            file.write_all(&buf[..n])
                .map_err(|e| format!("寫入暫存檔失敗：{}", e))?;
            hasher.update(&buf[..n]);
            downloaded += n as u64;
            if last_report.elapsed() >= Duration::from_millis(120) {
                last_report = Instant::now();
                let _ = tx.send(UpdateMessage::Progress { downloaded, total });
                ctx.request_repaint();
            }
        }
        file.flush().map_err(|e| format!("寫入暫存檔失敗：{}", e))?;
        let _ = tx.send(UpdateMessage::Progress { downloaded, total });
        ctx.request_repaint();
        if let Some(t) = total {
            if downloaded != t {
                return Err(format!("下載不完整（{} / {} bytes）", downloaded, t));
            }
        }
        Ok(format!("{:x}", hasher.finalize()))
    })();

    let actual = match result {
        Ok(h) => h,
        Err(e) => {
            let _ = std::fs::remove_file(&tmp_path);
            return Err(e);
        }
    };
    if let Some(exp) = expected {
        if exp != actual {
            let _ = std::fs::remove_file(&tmp_path);
            return Err(format!(
                "SHA-256 校驗不符（預期 {}…，實際 {}…），已刪除下載檔",
                &exp[..12],
                &actual[..12]
            ));
        }
    }
    Ok(tmp_path)
}

/// 於背景執行緒串流下載並驗證新版執行檔。
pub fn spawn_download(release: ReleaseInfo, tx: Sender<UpdateMessage>, ctx: egui::Context) {
    std::thread::spawn(move || {
        let res = download_release_blocking(&release, &tx, &ctx);
        let _ = tx.send(UpdateMessage::Downloaded(res));
        ctx.request_repaint();
    });
}

// ---------------------------------------------------------------------------
// 自我替換與重啟
// ---------------------------------------------------------------------------

/// 以下載好的執行檔替換目前程式並啟動新程序；成功後呼叫端應關閉目前視窗。
pub fn apply_update_and_restart(tmp_path: &Path) -> Result<(), String> {
    if cfg!(debug_assertions) {
        return Err("開發版（debug build）已停用自我覆蓋，避免誤蓋測試執行檔；請改用 Release 版測試。".to_string());
    }
    if !tmp_path.exists() {
        return Err("找不到已下載的更新檔，請重新下載。".to_string());
    }
    let current_exe =
        std::env::current_exe().map_err(|e| format!("無法取得目前執行檔路徑：{}", e))?;
    self_replace::self_replace(tmp_path).map_err(|e| format!("替換執行檔失敗：{}", e))?;
    let _ = std::fs::remove_file(tmp_path);
    std::process::Command::new(&current_exe)
        .spawn()
        .map_err(|e| format!("已完成替換，但重新啟動失敗（請手動開啟程式）：{}", e))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_semver() {
        assert_eq!(parse_semver("1.7.3"), Some((1, 7, 3)));
        assert_eq!(parse_semver("v1.7.3"), Some((1, 7, 3)));
        assert_eq!(parse_semver("V15.0.2-beta.1"), Some((15, 0, 2)));
        assert_eq!(parse_semver("v14.2"), Some((14, 2, 0)));
        assert_eq!(parse_semver("2"), Some((2, 0, 0)));
        assert_eq!(parse_semver("1.2.3+build.5"), Some((1, 2, 3)));
        assert_eq!(parse_semver(""), None);
        assert_eq!(parse_semver("abc"), None);
        assert_eq!(parse_semver("1.2.3.4"), None);
    }

    #[test]
    fn test_is_newer_version_numeric_not_lexical() {
        assert!(is_newer_version("1.7.3", "1.10.0"));
        assert!(is_newer_version("1.9.9", "1.10.0"));
        assert!(is_newer_version("v14.9.0", "v15.0.0"));
        assert!(is_newer_version("1.7.3", "v1.7.4"));
        assert!(!is_newer_version("1.10.0", "1.9.9"));
        assert!(!is_newer_version("1.7.3", "1.7.3"));
        assert!(!is_newer_version("1.7.3", "1.7.3-rc.1"));
        assert!(!is_newer_version("1.7.3", "garbage"));
    }

    #[test]
    fn test_is_below_min_version() {
        assert!(is_below_min_version("1.7.3", "1.8.0"));
        assert!(is_below_min_version("14.9.9", "v15.0.0"));
        assert!(!is_below_min_version("1.8.0", "1.8.0"));
        assert!(!is_below_min_version("1.10.0", "1.9.0"));
        assert!(!is_below_min_version("1.7.3", "invalid"));
    }

    #[test]
    fn test_parse_min_version_from_notes() {
        assert_eq!(
            parse_min_version_from_notes("## 更新\n- 修正\n\nMIN_VERSION: 1.8.0\n"),
            Some("1.8.0".to_string())
        );
        assert_eq!(
            parse_min_version_from_notes("min_version:v15.1"),
            Some("15.1".to_string())
        );
        assert_eq!(
            parse_min_version_from_notes("Min_Version ： 2.0.1"),
            Some("2.0.1".to_string())
        );
        assert_eq!(parse_min_version_from_notes("沒有門檻"), None);
        assert_eq!(parse_min_version_from_notes("MIN_VERSION: abc"), None);
    }

    #[test]
    fn test_extract_sha256_hex() {
        let h = "A1B2C3D4E5F60718293a4b5c6d7e8f90a1b2c3d4e5f60718293a4b5c6d7e8f90";
        assert_eq!(
            extract_sha256_hex(&format!("{}  tli-assistant-v1.8.0-windows-x64.exe", h)),
            Some(h.to_ascii_lowercase())
        );
        assert_eq!(
            extract_sha256_hex(&format!("{} *file.exe\n", h)),
            Some(h.to_ascii_lowercase())
        );
        assert_eq!(
            extract_sha256_hex(&format!("SHA256 (file.exe) = {}", h)),
            Some(h.to_ascii_lowercase())
        );
        assert_eq!(extract_sha256_hex("not-a-hash file.exe"), None);
        assert_eq!(extract_sha256_hex(&h[..63]), None);
    }

    #[test]
    fn test_release_from_json_selects_assets_and_force_flag() {
        let json = serde_json::json!({
            "tag_name": "v1.9.0",
            "html_url": "https://github.com/hengjiahu/TOB/releases/tag/v1.9.0",
            "body": "新功能\nMIN_VERSION: 1.8.0",
            "assets": [
                { "name": "source.zip", "browser_download_url": "https://x/source.zip" },
                { "name": "tli-assistant-v1.9.0-windows-x64.exe", "browser_download_url": "https://x/a.exe", "size": 1234 },
                { "name": "tli-assistant-v1.9.0-windows-x64.exe.sha256", "browser_download_url": "https://x/a.exe.sha256" }
            ]
        });
        let rel = release_from_json(&json, "1.7.3").unwrap().unwrap();
        assert_eq!(rel.version, "1.9.0");
        assert_eq!(rel.exe_url, "https://x/a.exe");
        assert_eq!(rel.exe_size, Some(1234));
        assert_eq!(rel.sha256_url.as_deref(), Some("https://x/a.exe.sha256"));
        assert_eq!(rel.min_version.as_deref(), Some("1.8.0"));
        assert!(rel.force_update);

        let not_forced = release_from_json(&json, "1.8.5").unwrap().unwrap();
        assert!(!not_forced.force_update);
        assert_eq!(release_from_json(&json, "1.9.0").unwrap(), None);
    }

    #[test]
    fn test_update_state_force_blocks_dismiss_until_failure() {
        let mut st = UpdateState::default();
        let rel = ReleaseInfo {
            version: "2.0.0".into(),
            tag_name: "v2.0.0".into(),
            notes: String::new(),
            html_url: String::new(),
            exe_name: String::new(),
            exe_url: String::new(),
            exe_size: None,
            sha256_url: None,
            min_version: Some("2.0.0".into()),
            force_update: true,
        };
        assert!(st.apply_message(UpdateMessage::CheckResult(Ok(Some(rel)))));
        assert!(st.blocks_dismiss());
        st.apply_message(UpdateMessage::Downloaded(Err("x".into())));
        assert!(!st.blocks_dismiss());
        assert!(st.has_update());
    }
}
