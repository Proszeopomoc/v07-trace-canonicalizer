$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest
$Root = Split-Path -Parent $MyInvocation.MyCommand.Path
Set-Location -LiteralPath $Root

function Find-BasePython {
    $fixed = @(
        "$env:LOCALAPPDATA\Programs\Python\Python312\python.exe",
        "$env:LOCALAPPDATA\Programs\Python\Python313\python.exe",
        "$env:LOCALAPPDATA\Programs\Python\Python311\python.exe"
    )
    foreach ($path in $fixed) {
        if (Test-Path -LiteralPath $path -PathType Leaf) { return $path }
    }

    $python = Get-Command python.exe -ErrorAction SilentlyContinue
    if ($null -ne $python) { return $python.Source }

    $py = Get-Command py.exe -ErrorAction SilentlyContinue
    if ($null -ne $py) {
        foreach ($version in @("3.12", "3.13", "3.11")) {
            $candidate = & $py.Source "-$version" -c "import sys; print(sys.executable)" 2>$null
            if ($LASTEXITCODE -eq 0 -and $candidate -and (Test-Path -LiteralPath $candidate -PathType Leaf)) {
                return $candidate.Trim()
            }
        }
    }
    throw "Python 3.11+ was not found. Install 64-bit Python with the py launcher."
}

$BasePython = Find-BasePython
Write-Host "BASE_PYTHON=$BasePython"
& $BasePython --version
if ($LASTEXITCODE -ne 0) { throw "Base Python failed." }

$VenvPython = Join-Path $Root ".venv\Scripts\python.exe"
if (-not (Test-Path -LiteralPath $VenvPython -PathType Leaf)) {
    & $BasePython -m venv (Join-Path $Root ".venv")
    if ($LASTEXITCODE -ne 0) { throw "venv creation failed." }
}

& $VenvPython -m pip install --upgrade pip setuptools wheel
if ($LASTEXITCODE -ne 0) { throw "Build dependency installation failed." }
& $VenvPython -m pip install -e . -r requirements-dev.txt
if ($LASTEXITCODE -ne 0) { throw "Project installation failed." }
& $VenvPython -m pytest
if ($LASTEXITCODE -ne 0) { throw "Tests failed." }
& $VenvPython -m v07trace.cli selftest
if ($LASTEXITCODE -ne 0) { throw "Selftest failed." }

Write-Host "STATUS=PASS" -ForegroundColor Green
Write-Host "FINAL_MARKER=PASS_V07TRACE_WINDOWS_SETUP" -ForegroundColor Green
