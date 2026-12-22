# Installs the Rsesh installer just built in a temporary folder, checks what
# it installs, starts the application, and uninstalls it.
# Run from anywhere: .github/scripts/check-windows-installer.ps1 -Version 0.1.7
param([Parameter(Mandatory)][string]$Version)
$ErrorActionPreference = 'Stop'

$root = Resolve-Path "$PSScriptRoot/../.."
$bundle = "$root/jsesh-rust/src-tauri/target/release/bundle/nsis"
$setup = Get-Item "$bundle/Rsesh_${Version}_x64-setup.exe"
"Installer: $($setup.Name), $([math]::Round($setup.Length / 1MB, 1)) MB"

$tmp = if ($env:RUNNER_TEMP) { $env:RUNNER_TEMP } else { $env:TEMP }
$dir = Join-Path $tmp 'rsesh-check'
# /D= must come last, without quotes.
$p = Start-Process $setup.FullName -ArgumentList '/S', "/D=$dir" -Wait -PassThru
if ($p.ExitCode -ne 0) { throw "The installer failed: $($p.ExitCode)" }

try {
    foreach ($file in 'glyphs-data/glyph-index.json', 'jsesh-texts') {
        if (-not (Test-Path "$dir/$file")) { throw "$file is not installed" }
    }
    $source = @(Get-ChildItem "$root/jsesh-rust/assets/jsesh-texts" -Recurse -File).Count
    $texts = @(Get-ChildItem "$dir/jsesh-texts" -Recurse -File).Count
    if ($texts -ne $source) { throw "$texts texts installed out of $source" }

    $exe = @(Get-ChildItem $dir -Filter *.exe | Where-Object Name -ne 'uninstall.exe')
    if ($exe.Count -ne 1) { throw "Expected one application, found: $($exe.Name)" }
    $shown = $exe[0].VersionInfo.ProductVersion
    "Application: $($exe[0].Name), version $shown"
    if ($shown -ne $Version) { throw "The version is $shown, not $Version" }

    $app = Start-Process $exe[0].FullName -PassThru
    Start-Sleep 10
    if ($app.HasExited) { throw "The application stopped at once: $($app.ExitCode)" }
    "The application starts"
    Stop-Process $app
    $app.WaitForExit()
} finally {
    Start-Process "$dir/uninstall.exe" -ArgumentList '/S' -Wait
}

if ($env:GITHUB_OUTPUT) { "path=$($setup.FullName)" >> $env:GITHUB_OUTPUT }
