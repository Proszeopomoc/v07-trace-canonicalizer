param(
    [string]$Owner = "Proszeopomoc",
    [string]$RepoName = "v07-trace-canonicalizer",
    [ValidateSet("private", "public")][string]$Visibility = "private"
)
$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest
$Root = Split-Path -Parent $MyInvocation.MyCommand.Path
Set-Location -LiteralPath $Root

if (-not (Get-Command git -ErrorAction SilentlyContinue)) { throw "git is required" }
if (-not (Get-Command gh -ErrorAction SilentlyContinue)) { throw "GitHub CLI (gh) is required" }
& gh auth status *> $null
if ($LASTEXITCODE -ne 0) { & gh auth login --hostname github.com --git-protocol https --web }
if ($LASTEXITCODE -ne 0) { throw "GitHub authentication failed" }
$Login = (& gh api user --jq .login).Trim()
if ($Login -ne $Owner) { throw "Authenticated as '$Login', expected '$Owner'" }

if (-not (Test-Path -LiteralPath ".git" -PathType Container)) {
    & git init
    if ($LASTEXITCODE -ne 0) { throw "git init failed" }
    & git branch -M main
    if ($LASTEXITCODE -ne 0) { throw "git branch failed" }
}
if ([string]::IsNullOrWhiteSpace(((& git config user.name 2>$null) -join ""))) {
    & git config user.name $Owner
}
if ([string]::IsNullOrWhiteSpace(((& git config user.email 2>$null) -join ""))) {
    & git config user.email "$Owner@users.noreply.github.com"
}
& git add --all
if ($LASTEXITCODE -ne 0) { throw "git add failed" }
$Changes = (& git status --porcelain)
if (-not [string]::IsNullOrWhiteSpace(($Changes -join "`n"))) {
    & git commit -m "Publish V07 Python reference and Rust migration plan"
    if ($LASTEXITCODE -ne 0) { throw "git commit failed" }
}

$FullName = "$Owner/$RepoName"
& gh repo view $FullName --json nameWithOwner *> $null
if ($LASTEXITCODE -ne 0) {
    $CreateArgs = @("repo", "create", $FullName, "--source", $Root, "--remote", "origin", "--push", "--description", "Canonicalization, clustering and exact packing of partially ordered multi-span execution traces.", "--$Visibility")
    & gh @CreateArgs
    if ($LASTEXITCODE -ne 0) { throw "gh repo create failed" }
} else {
    $ExpectedRemote = "https://github.com/$FullName.git"
    $Origin = (& git remote get-url origin 2>$null)
    if ($LASTEXITCODE -ne 0 -or [string]::IsNullOrWhiteSpace(($Origin -join ""))) {
        & git remote add origin $ExpectedRemote
    } else {
        & git remote set-url origin $ExpectedRemote
    }
    if ($LASTEXITCODE -ne 0) { throw "remote configuration failed" }
    & git push -u origin main
    if ($LASTEXITCODE -ne 0) { throw "git push failed; no force push was attempted" }
}
Write-Host "REPOSITORY_URL=https://github.com/$FullName" -ForegroundColor Green
Write-Host "FINAL_MARKER=PASS_PUBLISH_$($RepoName.ToUpper().Replace('-','_'))" -ForegroundColor Green
