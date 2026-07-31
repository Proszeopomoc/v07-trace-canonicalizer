param([string]$Owner = "Proszeopomoc")
$ErrorActionPreference = "Stop"
$RepoName = Split-Path -Leaf (Split-Path -Parent $MyInvocation.MyCommand.Path)
$FullRepo = "$Owner/$RepoName"
if (-not (Get-Command gh -ErrorAction SilentlyContinue)) { throw "GitHub CLI (gh) is required." }
& gh auth status *> $null
if ($LASTEXITCODE -ne 0) { throw "Run: gh auth login --web --git-protocol https" }
$Labels = @(
    @{ Name = "rust-port"; Color = "7A1FA2"; Description = "Rust production migration" }
    @{ Name = "specification"; Color = "1D76DB"; Description = "Format or semantic specification" }
    @{ Name = "compatibility"; Color = "0E8A16"; Description = "Python and Rust compatibility" }
    @{ Name = "benchmark"; Color = "FBCA04"; Description = "Reproducible benchmark work" }
    @{ Name = "priority:high"; Color = "B60205"; Description = "High priority" }
    @{ Name = "safety"; Color = "D93F0B"; Description = "Correctness or safety boundary" }
)
foreach ($label in $Labels) {
    & gh label create $label.Name --repo $FullRepo --color $label.Color --description $label.Description --force
    if ($LASTEXITCODE -ne 0) { throw "Label creation failed: $($label.Name)" }
}
$ExistingJson = & gh issue list --repo $FullRepo --state all --limit 200 --json title
if ($LASTEXITCODE -ne 0) { throw "Could not list issues for $FullRepo" }
$Existing = @($ExistingJson | ConvertFrom-Json | ForEach-Object { $_.title })
$Issues = @(
    @{
        Title = "[EPIC] Rust production port of V07 Trace Canonicalizer"
        Labels = "rust-port,priority:high,compatibility"
        Body = @'
Goal: deliver native `v07trace.exe` / `v07trace` while preserving the Python semantic reference.

Acceptance:
- Edge sets and canonical fingerprints match published vectors.
- Python<->Rust `.v07t` roundtrips pass.
- Native Windows and Ubuntu selftests pass.
'@
    }
    @{
        Title = "[SPEC] Freeze fingerprint v1 and canonical tie-break rules"
        Labels = "specification,priority:high,safety"
        Body = @'
Document every label refinement step, topological tie-break, parent-position rule, selected structural column rule, and fingerprint byte encoding.

No Rust implementation begins before ambiguous tie-breaks are eliminated.
'@
    }
    @{
        Title = "[COMPAT] Publish positive and negative trace vectors"
        Labels = "compatibility,priority:high,safety"
        Body = @'
Add vectors for legal swaps, dependency chains, different parent graphs, duplicate span IDs, missing parents, cycles, temporal boundaries, and strict resource constraints.

Each vector records expected edges, canonical order, fingerprint, and error where applicable.
'@
    }
    @{
        Title = "[RUST] Implement trace model, importer, and DAG validation"
        Labels = "rust-port,safety,compatibility"
        Body = @'
Implement lossless IDs, deterministic grouping, duplicate detection, parent validation, cycle detection, and explicit resource limits.

Acceptance: edge sets match Python on every reference vector.
'@
    }
    @{
        Title = "[RUST] Implement canonical fingerprint parity"
        Labels = "rust-port,compatibility,priority:high"
        Body = @'
Port recursive structural labels and deterministic topological ordering.

Acceptance: exact fingerprint v1 equality for all positive vectors and separation for negative structural cases.
'@
    }
    @{
        Title = "[RUST] Implement V07 sidecar and exact container"
        Labels = "rust-port,compatibility"
        Body = @'
Implement source-order permutation, V07 generator representation, inversion, and `.v07t` framing.

Acceptance: Python pack -> Rust unpack and Rust pack -> Python unpack are byte-exact.
'@
    }
    @{
        Title = "[DATA] Validate on a real multi-span corpus"
        Labels = "benchmark,safety"
        Body = @'
Select or generate a corpus with repeated `trace_id`, non-empty parent relations, independent branches, and documented semantics.

Do not reuse the known singleton-span TraceZip corpus as evidence for causal normalization.
'@
    }
    @{
        Title = "[RELEASE] Build native Windows and Linux binaries"
        Labels = "rust-port,priority:high"
        Body = @'
Publish preview `v07trace.exe` and Linux binary with README, license, and SHA256SUMS through GitHub Releases. Keep Python semantic tests active.
'@
    }
)
foreach ($issue in $Issues) {
    if ($Existing -contains $issue.Title) { Write-Host "ISSUE_EXISTS=$($issue.Title)"; continue }
    & gh issue create --repo $FullRepo --title $issue.Title --body $issue.Body --label $issue.Labels
    if ($LASTEXITCODE -ne 0) { throw "Issue creation failed: $($issue.Title)" }
}
Write-Host "FINAL_MARKER=PASS_CREATE_INITIAL_ISSUES_$($RepoName.ToUpper().Replace('-','_'))" -ForegroundColor Green
