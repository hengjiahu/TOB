# 從火炬編年史 (tlidb.com/tw) 下載 SS14 追隨者、塔羅斯技能、始源塔羅斯技能圖示與原始資料
# 純 Windows PowerShell，無須額外安裝 Python 或 Node
$ErrorActionPreference = "Continue"
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

$base = "https://tlidb.com"
$root = Split-Path -Parent $PSScriptRoot
$outDir = Join-Path $root "tli-desktop-rust\assets\followers"
$iconDir = Join-Path $outDir "icons"
New-Item -ItemType Directory -Force -Path $iconDir | Out-Null

$pages = @{
    followers = "$base/tw/Follower"
    tartarus_skills = "$base/tw/Tartarus_Skill"
    origin_tartarus_skills = "$base/tw/Origin_Tartarus_Skill"
}

$allIcons = [System.Collections.Generic.HashSet[string]]::new()
$result = [ordered]@{
    source = "tlidb.com/tw"
    fetched_at = (Get-Date).ToString("s")
    followers = @()
    tartarus_skills = @()
    origin_tartarus_skills = @()
    downloaded_icons = @()
}

$headers = @{
    "User-Agent" = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) Chrome/126.0 Safari/537.36"
}

foreach ($key in $pages.Keys) {
    $url = $pages[$key]
    Write-Host "[INFO] 下載清單頁: $url" -ForegroundColor Cyan
    try {
        $html = (Invoke-WebRequest -Uri $url -Headers $headers -UseBasicParsing -TimeoutSec 25).Content
    } catch {
        Write-Warning "下載失敗: $url ($($_.Exception.Message))"
        continue
    }

    # 儲存原始 HTML 方便後續離線解析
    Set-Content -Path (Join-Path $outDir "$key.html") -Value $html -Encoding UTF8

    # 擷取所有 img src 中的圖示 URL
    $imgMatches = [regex]::Matches($html, '<img[^>]+src="([^"]+\.(?:png|webp|jpg))"', [System.Text.RegularExpressions.RegexOptions]::IgnoreCase)
    foreach ($m in $imgMatches) {
        $raw = $m.Groups[1].Value
        if ($raw -match 'icon|mercenary|follower|tartarus|letter|fuwen') {
            $full = if ($raw.StartsWith("//")) { "https:$raw" } elseif ($raw.StartsWith("/")) { "$base$raw" } else { $raw }
            [void]$allIcons.Add($full)
        }
    }

    # 擷取條目連結
    $linkMatches = [regex]::Matches($html, 'href="(/tw/(?:Recommendation_Letter|Tartarus_|Origin_Tartarus_)[^"#?]+)"')
    $seenLinks = [System.Collections.Generic.HashSet[string]]::new()
    foreach ($lm in $linkMatches) {
        $href = $lm.Groups[1].Value
        if ($seenLinks.Add($href)) {
            $result[$key] += "$base$href"
        }
    }
    Write-Host "  -> 找到 $($seenLinks.Count) 筆條目連結" -ForegroundColor Green
}

Write-Host "[INFO] 準備下載 $($allIcons.Count) 張圖示至 $iconDir ..." -ForegroundColor Cyan
$okCount = 0
foreach ($iconUrl in $allIcons) {
    $fileName = [System.IO.Path]::GetFileName(($iconUrl -split '\?')[0])
    if (-not $fileName) { continue }
    $dest = Join-Path $iconDir $fileName
    if ((Test-Path $dest) -and ((Get-Item $dest).Length -gt 0)) {
        $result.downloaded_icons += $fileName
        $okCount++
        continue
    }
    try {
        Invoke-WebRequest -Uri $iconUrl -Headers $headers -OutFile $dest -UseBasicParsing -TimeoutSec 20
        $result.downloaded_icons += $fileName
        $okCount++
    } catch {
        Write-Warning "  圖示下載失敗: $fileName"
    }
}

$jsonPath = Join-Path $outDir "tlidb_followers_index.json"
$result | ConvertTo-Json -Depth 4 | Set-Content -Path $jsonPath -Encoding UTF8
Write-Host "[DONE] 完成！已下載圖示 $okCount 張，索引存於 $jsonPath" -ForegroundColor Green
