# Tests and builds the Blood ports (blood\) and compares each with the Rust program it is meant to replace.
# Needs Blood (see blood\README.md), LLVM and the MSVC build tools. Only dry runs: nothing is removed.
# -Languages also compares every language; it rewrites %ProgramData%\MoonShell\lang.txt, so it is for the CI runner only.
param([switch]$Languages)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$out = Join-Path $root 'target\blood'
New-Item -ItemType Directory -Force $out | Out-Null

Push-Location (Join-Path $root 'blood\purge')
try {
    foreach ($step in @(@('check'), @('test'), @('build', 'purge.main', '-o', "$out\purge.exe"))) {
        & blood @step
        if ($LASTEXITCODE -ne 0) { throw "blood $step failed ($LASTEXITCODE)" }
    }
} finally { Pop-Location }

Push-Location $root
try { cargo build --locked -p purge; if ($LASTEXITCODE -ne 0) { throw 'cargo build failed' } } finally { Pop-Location }

function Get-Run([string]$exe, [string]$arguments) {
    # cmd keeps the bytes as they are; the answer "no" is only read by --ask
    $file = Join-Path $out 'run.txt'
    cmd /c "echo no| `"$exe`" $arguments > `"$file`" 2>&1"
    [pscustomobject]@{ Code = $LASTEXITCODE; Text = [IO.File]::ReadAllText($file, [Text.Encoding]::UTF8) }
}

function Compare-Runs([string]$arguments, [string]$what) {
    $rust = Get-Run (Join-Path $root 'target\debug\purge.exe') $arguments
    $blood = Get-Run (Join-Path $out 'purge.exe') $arguments
    if ($rust.Text -cne $blood.Text -or $rust.Code -ne $blood.Code) {
        Write-Host "--- Rust ($($rust.Code))`n$($rust.Text)`n--- Blood ($($blood.Code))`n$($blood.Text)"
        throw "purge $arguments ($what): the two programs differ"
    }
    if ($rust.Text.Length -lt 100) { throw "purge $arguments ($what): suspiciously short output: $($rust.Text)" }
    Write-Host "same: purge $arguments ($what), $($rust.Text.Length) characters"
    $rust.Text
}

Compare-Runs '--onedrive --edge' 'language of this PC' | Write-Host
if ($Languages) {
    $lang = Join-Path $env:ProgramData 'MoonShell\lang.txt'
    New-Item -ItemType Directory -Force (Split-Path $lang) | Out-Null
    foreach ($l in 'ru', 'de', 'ja', 'zh-TW', 'ko') {
        Set-Content $lang $l
        Compare-Runs '--ask --all --onedrive --edge' $l | Out-Null
    }
    Remove-Item $lang
}
