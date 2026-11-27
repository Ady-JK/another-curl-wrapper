param([string]$Binary = 'target/release/acw.exe', [string]$Destination = 'dist/ACW-Windows')
$ErrorActionPreference = 'Stop'
if (-not $IsWindows -and $env:OS -ne 'Windows_NT') { throw 'Build the Windows package on Windows.' }
if (-not (Test-Path -LiteralPath $Binary -PathType Leaf)) { throw 'Build acw.exe first.' }
if (Test-Path -LiteralPath $Destination) { throw 'Choose a new destination; existing files are preserved.' }
New-Item -ItemType Directory -Path $Destination | Out-Null
Copy-Item -LiteralPath $Binary -Destination (Join-Path $Destination 'acw.exe')
'ACW portable Windows build. Open acw.exe. User data stays in LocalAppData/ACW.' | Set-Content -LiteralPath (Join-Path $Destination 'README.txt')
& (Join-Path $Destination 'acw.exe') --build-info
if ($LASTEXITCODE -ne 0) { throw 'Packaged executable failed verification.' }
