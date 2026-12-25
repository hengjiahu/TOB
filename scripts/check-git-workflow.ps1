[CmdletBinding()]
param()

$ErrorActionPreference = "Stop"
$issues = [System.Collections.Generic.List[string]]::new()

Write-Host "==> 檢查 Git 分支、Worktree 與 Hook 規範"

$hooksPath = (git config --get core.hooksPath 2>$null)
if ($hooksPath -ne ".githooks") {
    $issues.Add("core.hooksPath 尚未設為 '.githooks'（目前：'$hooksPath'）。請執行：git config core.hooksPath .githooks")
}

$branches = @(git for-each-ref --format="%(refname:short)" refs/heads)
$allowedPattern = '^(main|release|(feature|fix|temp)/[a-z0-9][a-z0-9._-]*)$'
foreach ($b in $branches) {
    if ($b -notmatch $allowedPattern) {
        $issues.Add("違規分支名稱：'$b'（僅允許 main、release 或 feature/*、fix/*、temp/* 小寫英文命名）")
    }
}

$currentBranch = (git symbolic-ref --quiet --short HEAD 2>$null)
$hasDirty = -not [string]::IsNullOrWhiteSpace((git status --porcelain 2>$null | Out-String))
$mergedToMain = @(git branch --merged main --format="%(refname:short)" 2>$null)
foreach ($b in $mergedToMain) {
    if ($b -match '^(feature|fix)/') {
        if ($b -eq $currentBranch -and $hasDirty) {
            continue
        }
        $issues.Add("已合併進 main 但尚未清理的分支：'$b'（請先解除 worktree 鎖定後執行 git branch -d $b）")
    }
}

$wtLines = @(git worktree list --porcelain)
$currentWt = $null
foreach ($line in $wtLines) {
    if ($line -match '^worktree (.+)$') {
        $currentWt = $Matches[1]
    } elseif ($line -match '^branch refs/heads/(.+)$') {
        $wtBranch = $Matches[1]
        if ($wtBranch -notmatch '^(main|release|(feature|fix|temp)/[a-z0-9][a-z0-9._-]*)$') {
            $issues.Add("Worktree '$currentWt' 檢出了不合規分支 '$wtBranch'")
        }
    } elseif ($line -match '^prunable ') {
        $issues.Add("發現無效的孤兒 Worktree '$currentWt'（請執行 git worktree prune）")
    }
}

if ($issues.Count -gt 0) {
    Write-Host "`n[FAIL] 偵測到以下 Git 工作流違規：" -ForegroundColor Red
    foreach ($i in $issues) {
        Write-Host "  - $i" -ForegroundColor Red
    }
    exit 1
}

Write-Host "[OK] 所有分支命名、合併狀態、Worktree 與 Hook 設定皆符合規範。" -ForegroundColor Green
git worktree list
git branch -a
exit 0
