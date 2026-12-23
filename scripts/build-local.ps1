param(
    [switch]$SkipBuild,
    [switch]$VerifyUi,
    [string]$VerifyDir = ""
)

$ErrorActionPreference = "Stop"

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$crateDir = Join-Path $repoRoot "tli-desktop-rust"
$distDir = Join-Path $crateDir "dist"
$distExe = Join-Path $distDir "tli-assistant.exe"

Push-Location $crateDir
try {
    Write-Host "==> [1/3] 執行 Rust 自動化測試 (cargo test)"
    cargo test
    if ($LASTEXITCODE -ne 0) {
        throw "cargo test 執行失敗，已中止後續編譯流程（結束碼：$LASTEXITCODE）"
    }

    if ($SkipBuild) {
        Write-Host "==> 測試全數通過（已指定 -SkipBuild，略過 Release 編譯）"
        return
    }

    Write-Host "==> [2/3] 測試通過，執行 Rust Release 編譯 (cargo build --release)"
    cargo build --release
    if ($LASTEXITCODE -ne 0) {
        throw "cargo build --release 執行失敗（結束碼：$LASTEXITCODE）"
    }

    # 透過 cargo metadata 動態取得實際 target-dir（支援 .cargo/config.toml 與 CARGO_TARGET_DIR）
    $metadataRaw = cargo metadata --format-version 1 --no-deps
    if ($LASTEXITCODE -ne 0) {
        throw "無法讀取 cargo metadata 取得 target-dir（結束碼：$LASTEXITCODE）"
    }
    $targetDir = ($metadataRaw | ConvertFrom-Json).target_directory
}
finally {
    Pop-Location
}

$builtExe = Join-Path $targetDir "release\tli-assistant.exe"
if (-not (Test-Path $builtExe)) {
    throw "找不到編譯產物：$builtExe"
}

Write-Host "==> [3/3] 複製最新執行檔至統一產物位置：$distExe"
New-Item -ItemType Directory -Path $distDir -Force | Out-Null
Copy-Item -Path $builtExe -Destination $distExe -Force

if ($VerifyUi) {
    if ([string]::IsNullOrWhiteSpace($VerifyDir)) {
        $VerifyDir = Join-Path $env:TEMP "tli-verify-ui"
    }
    New-Item -ItemType Directory -Path $VerifyDir -Force | Out-Null
    Write-Host "==> 執行真實畫面視覺驗證 (--verify-ui $VerifyDir)"
    $proc = Start-Process -FilePath $distExe -ArgumentList "--verify-ui", $VerifyDir -Wait -PassThru
    if ($proc.ExitCode -ne 0) {
        throw "--verify-ui 執行失敗（結束碼：$($proc.ExitCode)）"
    }
    Write-Host "==> 視覺驗證截圖已輸出至：$VerifyDir"
}

Write-Host "==> 本機驗證與建置流程完成：$distExe"
