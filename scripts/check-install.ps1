# Installs a built rustpainter.exe for the current user, checks the program folder, Start menu
# shortcut and Settings → Apps entry, runs the installed copy, then uninstalls it quietly and
# checks everything is gone. Throws on any difference. Meant for a throwaway machine (CI); on
# your own PC it leaves things as they were, apart from your data folder if it didn't exist.
#
# Usage: pwsh scripts\check-install.ps1 dist\rustpainter.exe
param([Parameter(Mandatory)][string]$Exe)
$ErrorActionPreference = 'Stop'

$exe = (Resolve-Path $Exe).Path
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\RustPainter'
$prog = Join-Path $env:LOCALAPPDATA 'Programs\RustPainter'
$lnk = Join-Path ([Environment]::GetFolderPath('Programs')) 'RustPainter.lnk'
if (Test-Path $key) { throw 'RustPainter is already installed here; uninstall it first' }

# From an empty folder, as a downloaded copy would be.
$work = Join-Path ([IO.Path]::GetTempPath()) "rustpainter-check-$PID"
New-Item -ItemType Directory $work | Out-Null
Copy-Item $exe (Join-Path $work 'rustpainter.exe')
Push-Location $work
try {
    & .\rustpainter.exe install
    if ($LASTEXITCODE -ne 0) { throw "install failed ($LASTEXITCODE)" }
} finally { Pop-Location }

$entry = Get-ItemProperty $key
foreach ($f in 'rustpainter.exe', 'LICENSE.md', 'README.md') {
    if (-not (Test-Path (Join-Path $prog $f))) { throw "$f is missing from $prog" }
}
if (-not (Test-Path $lnk)) { throw 'no Start menu shortcut' }
if ($entry.DisplayName -ne 'RustPainter' -or $entry.UninstallString -notmatch 'rustpainter\.exe" uninstall$') { throw "odd Apps entry: $($entry | Out-String)" }
$version = & (Join-Path $prog 'rustpainter.exe') --version
if ($version -notmatch "^rustpainter $([regex]::Escape($entry.DisplayVersion))$") { throw "installed copy says '$version', the Apps entry says $($entry.DisplayVersion)" }
"installed: $version, $($entry.Publisher), $($entry.InstallLocation)"

$p = Start-Process -FilePath (Join-Path $prog 'rustpainter.exe') -ArgumentList 'uninstall', '--quiet' -Wait -PassThru -WindowStyle Hidden
if ($p.ExitCode -ne 0) { throw "uninstall failed ($($p.ExitCode))" }
if (Test-Path $key) { throw 'the Apps entry is still there' }
if (Test-Path $prog) { throw "$prog is still there" }
if (Test-Path $lnk) { throw 'the shortcut is still there' }
Remove-Item -Recurse -Force $work
Get-ChildItem ([IO.Path]::GetTempPath()) -Filter 'rustpainter.exe-*.old' -ErrorAction SilentlyContinue | Remove-Item -ErrorAction SilentlyContinue
'installed, checked and removed'
