param(
    [Parameter(Mandatory = $true)]
    [string]$Version
)

$ErrorActionPreference = "Stop"

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$crateDir = Join-Path $repoRoot "tli-desktop-rust"
$cargoTomlPath = Join-Path $crateDir "Cargo.toml"

Write-Host "==> 同步 Cargo.toml 版本號為 $Version"
$cargoContent = Get-Content -Path $cargoTomlPath -Raw -Encoding UTF8
$updatedContent = [regex]::Replace(
    $cargoContent,
    '(?m)^version\s*=\s*"[^"]+"',
    "version = `"$Version`"",
    1
)
Set-Content -Path $cargoTomlPath -Value $updatedContent -Encoding UTF8 -NoNewline

# 覆蓋 tli-desktop-rust/.cargo/config.toml 中寫死的本機 target-dir 路徑，確保 CI 建置輸出於專案目錄內
$targetDir = Join-Path $crateDir "target"
$env:CARGO_TARGET_DIR = $targetDir

Write-Host "==> 執行 Rust 自動化測試 (cargo test)"
Push-Location $crateDir
try {
    cargo test
    if ($LASTEXITCODE -ne 0) {
        throw "cargo test 執行失敗，已中止 Release 編譯，結束碼：$LASTEXITCODE"
    }

    Write-Host "==> 測試通過，執行 Rust Release 編譯 (cargo build --release)"
    cargo build --release
    if ($LASTEXITCODE -ne 0) {
        throw "cargo build --release 執行失敗，結束碼：$LASTEXITCODE"
    }
}
finally {
    Pop-Location
}

$builtExe = Join-Path $targetDir "release\tli-assistant.exe"
if (-not (Test-Path $builtExe)) {
    throw "找不到編譯產物：$builtExe"
}

$assetsDir = Join-Path $repoRoot "release-assets"
New-Item -ItemType Directory -Path $assetsDir -Force | Out-Null

$releaseExeName = "tli-assistant-v$Version-windows-x64.exe"
$releaseExePath = Join-Path $assetsDir $releaseExeName
Copy-Item -Path $builtExe -Destination $releaseExePath -Force

$sha256Hash = (Get-FileHash -Path $releaseExePath -Algorithm SHA256).Hash.ToLowerInvariant()
$sha256Path = "$releaseExePath.sha256"
Set-Content -Path $sha256Path -Value "$sha256Hash  $releaseExeName" -Encoding ASCII -NoNewline

Write-Host "==> 已產出發布檔案：$releaseExePath"
Write-Host "==> 已產出校驗檔案：$sha256Path"
