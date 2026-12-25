# Packages a built rustpainter.exe for a GitHub release, into dist\:
#   rustpainter.exe                        the program on its own (it offers to install itself
#                                          the first time it runs; it carries its license)
#   rustpainter-<version>-windows-x64.zip  the program with its license and how-to
#   SHA256SUMS.txt                         checksums, in `sha256sum -c` format
#
# Run scripts\build-release.ps1 first (it strips this machine's paths from the exe).
# Usage: pwsh scripts\package-release.ps1 [-Tag v1.2.3] [-Exe <path>] [-OutDir <path>]
# With -Tag, refuses to package unless the tag and Cargo.toml agree on the version.
param([string]$Tag, [string]$Exe, [string]$OutDir)
$ErrorActionPreference = 'Stop'

$repo = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
if (-not $Exe) { $Exe = Join-Path $repo 'target\dist\release\rustpainter.exe' }
if (-not $OutDir) { $OutDir = Join-Path $repo 'dist' }

$manifest = Get-Content (Join-Path $repo 'Cargo.toml') -Raw
if ($manifest -notmatch '(?m)^version = "([0-9]+\.[0-9]+\.[0-9]+)"') { throw 'No package version in Cargo.toml' }
$version = $Matches[1]
if ($Tag -and $Tag -ne "v$version") { throw "Tag $Tag doesn't match version $version" }
$built = (& $Exe --version) -replace '^rustpainter\s+', ''
if ($built -ne $version) { throw "rustpainter.exe reports version $built, Cargo.toml says $version" }

if (Test-Path $OutDir) { Remove-Item $OutDir -Recurse -Force }
$name = "rustpainter-$version-windows-x64"
$staging = Join-Path $OutDir $name
New-Item -ItemType Directory $staging | Out-Null
Copy-Item $Exe (Join-Path $staging 'rustpainter.exe')
Copy-Item (Join-Path $repo 'LICENSE.md') $staging
Copy-Item (Join-Path $repo 'README.md') $staging
Compress-Archive -Path (Join-Path $staging '*') -DestinationPath (Join-Path $OutDir "$name.zip")
Remove-Item $staging -Recurse
Copy-Item $Exe (Join-Path $OutDir 'rustpainter.exe')

# LF line endings, so `sha256sum -c SHA256SUMS.txt` works as well as Get-FileHash.
$sums = Get-ChildItem $OutDir -File | Sort-Object Name | ForEach-Object {
    '{0}  {1}' -f (Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant(), $_.Name
}
[IO.File]::WriteAllText((Join-Path $OutDir 'SHA256SUMS.txt'), (($sums -join "`n") + "`n"))

"Packaged RustPainter $version into ${OutDir}:"
Get-ChildItem $OutDir | ForEach-Object { '  {0,-38} {1,8:N1} MB' -f $_.Name, ($_.Length / 1MB) }
