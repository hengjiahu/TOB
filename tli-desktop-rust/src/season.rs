//! 當前賽季版本標記與封存基準常數。
//!
//! 賽季切換時（例如 SS14 → SS15），請先依 `docs/seasons/` 的跨賽季比對流程
//! 建立上一賽季的封存快照與分支，再統一更新此處常數。

/// 當前資料基準賽季代號（對齊火炬編年史）
pub const CURRENT_SEASON: &str = "SS14";

/// 當前賽季資料狀態（例如 `"Active"` / `"Final"` / `"Beta"`）
pub const SEASON_DATA_STATUS: &str = "Final";

/// 火炬編年史 (`tlidb.com/tw`) 對應的賽季篩選標籤
pub const TLIDB_SEASON_FILTER: &str = "SS14賽季";

/// 組合後的賽季短標籤，例如 `"SS14 Final"`
pub const SEASON_BADGE: &str = "SS14 Final";

/// 應用程式版本加上賽季標記，例如 `"v14.0.0 (SS14 Final)"`
pub fn version_with_season() -> String {
    format!("v{} ({})", env!("CARGO_PKG_VERSION"), SEASON_BADGE)
}

/// 產生視窗標題文字
pub fn window_title() -> String {
    format!(
        "火炬之光：無限 BD 軍械庫模擬器 (TLI Assistant v{} · {})",
        env!("CARGO_PKG_VERSION"),
        SEASON_BADGE
    )
}
