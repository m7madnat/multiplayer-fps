<#
  run.ps1
  - Windows helper for Maze Wars workspace.
  - Installs (optional) vcpkg SDL deps, sets PATH, copies runtime DLLs,
    and runs client (and optionally the server) with one command.

  Usage:
    .\run.ps1                      # first time (installs deps if missing)
    .\run.ps1 -SkipInstall         # faster runs later
    .\run.ps1 -WithServer          # also launches the server in a new window
    .\run.ps1 -Name "Love"         # pass a default player name to client
#>

param(
  [string]$VcpkgRoot = "C:\Tools\vcpkg",
  [string]$Triplet   = "x64-windows",
  [switch]$SkipInstall,
  [switch]$WithServer,
  [string]$Name = ""   # optional player name passed to client argv
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

function Info($m){ Write-Host "[i] $m" -ForegroundColor Cyan }
function Ok($m){ Write-Host "[✓] $m" -ForegroundColor Green }
function Warn($m){ Write-Host "[!] $m" -ForegroundColor Yellow }
function Die($m){ Write-Host "[x] $m" -ForegroundColor Red; exit 1 }

# ---- Paths (relative to this script) ----
$RepoRoot  = Split-Path -Parent $MyInvocation.MyCommand.Path
$Workspace = Join-Path $RepoRoot "maze_wars"
$ClientDir = Join-Path $Workspace "client"
$ServerDir = Join-Path $Workspace "server"

if (!(Test-Path $Workspace)) { Die "Could not find workspace at $Workspace" }

# ---- vcpkg checks ----
$VcpkgExe = Join-Path $VcpkgRoot "vcpkg.exe"
$BinDir   = Join-Path $VcpkgRoot "installed\$Triplet\bin"
$LibDir   = Join-Path $VcpkgRoot "installed\$Triplet\lib"

if (!(Test-Path $VcpkgExe)) {
  Die "vcpkg not found at $VcpkgExe. Install vcpkg or change -VcpkgRoot."
}

if (-not $SkipInstall) {
  Info "Installing/confirming vcpkg packages (sdl2, sdl2-image, sdl2-ttf) for $Triplet …"
  & $VcpkgExe install "sdl2:$Triplet" "sdl2-image:$Triplet" "sdl2-ttf:$Triplet"
  & $VcpkgExe integrate install | Out-Null
  Ok "vcpkg libs are ready."
} else {
  Warn "Skipping vcpkg install as requested (-SkipInstall)."
}

if (!(Test-Path $BinDir)) { Die "vcpkg bin folder missing: $BinDir" }

# Optional sanity check for link lib (good indicator of proper install)
if (!(Test-Path (Join-Path $LibDir "SDL2_ttf.lib"))) {
  Warn "SDL2_ttf.lib not found in $LibDir. If linking fails, run without -SkipInstall."
}

# ---- kill stale processes (server/client) ----
Get-Process -Name client -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Get-Process -Name server -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 300

# ---- PATH for current session ----
if ($env:Path -notlike "*$BinDir*") { $env:Path = "$BinDir;$env:Path" }

# ---- copy DLLs next to the build outputs ----
$TargetRel = Join-Path $Workspace "target\release"
$TargetDbg = Join-Path $Workspace "target\debug"
New-Item -ItemType Directory -Force -Path $TargetRel | Out-Null
New-Item -ItemType Directory -Force -Path $TargetDbg | Out-Null
Copy-Item "$BinDir\*.dll" $TargetRel -Force -ErrorAction SilentlyContinue
Copy-Item "$BinDir\*.dll" $TargetDbg -Force -ErrorAction SilentlyContinue
Ok "Copied runtime DLLs to target\release and target\debug."

# ---- (optional) launch server in a new window ----
if ($WithServer) {
  $ps = "$env:WINDIR\System32\WindowsPowerShell\v1.0\powershell.exe"
  $serverCmd = "cd `"$ServerDir`"; cargo run --release --bin server"
  Start-Process -FilePath $ps -ArgumentList "-NoExit","-Command",$serverCmd -WorkingDirectory $ServerDir
  Info "Server window launched."
  Start-Sleep -Seconds 1
}

# ---- run client ----
Set-Location $Workspace
$clientArgs = @("-p","client","--release")
if ($Name -ne "") { $clientArgs += @("--", $Name) }
Info ("running: cargo run " + ($clientArgs -join ' '))
cargo run @clientArgs
