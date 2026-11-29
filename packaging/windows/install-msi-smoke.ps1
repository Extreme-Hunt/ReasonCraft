<#
.SYNOPSIS
  Install an MSI for the current user, run the installed exe and uninstall it again.

.DESCRIPTION
  Installs the MSI silently (/qn) in its default scope, for the current user, and checks that
  reasoncraft.exe landed in %LOCALAPPDATA%\Programs\ReasonCraft. Runs it with --version as
  run-from-zip.ps1 does (output redirected to a file, on a throw-away profile through
  REASONCRAFT_PROFILE_DIR, killed after a minute), uninstalls the MSI (/x) and checks that the
  folder is gone. A failure anywhere still uninstalls.

  It changes the machine it runs on (the user's registry, Start menu and Programs folder), so it
  runs only in GitHub Actions (the release workflow's windows-run job, on each MSI, arm64 on a
  windows-11-arm runner) or with -AllowInstall, and never over an existing per-user copy. The
  runners are administrators without UAC prompts, so a pass does not show that a per-user install
  asks for no administrator; that stays a manual check (docs/release.md, checklist).

.EXAMPLE
  pwsh packaging/windows/install-msi-smoke.ps1 -Msi dist/release/reasoncraft-0.1.0-windows-x64.msi -Version 0.1.0
#>
param(
  [Parameter(Mandatory = $true)] [string] $Msi,
  [Parameter(Mandatory = $true)] [string] $Version,
  # Run outside GitHub Actions too, on a machine meant for it (a test VM).
  [switch] $AllowInstall
)
$ErrorActionPreference = 'Stop'

if ($env:GITHUB_ACTIONS -ne 'true' -and -not $AllowInstall) {
  throw 'This check installs and uninstalls ReasonCraft for the current user: it runs in GitHub Actions, or with -AllowInstall on a machine meant for it.'
}
$Msi = (Resolve-Path -LiteralPath $Msi).Path
$name = Split-Path -Leaf $Msi
$folder = Join-Path $env:LOCALAPPDATA 'Programs\ReasonCraft'
$exe = Join-Path $folder 'reasoncraft.exe'
if (Test-Path -LiteralPath $folder) {
  throw "$folder exists already: this check must not install over (or then remove) a copy of ReasonCraft."
}

$work = Join-Path ([IO.Path]::GetTempPath()) "reasoncraft-msi-$([Guid]::NewGuid().ToString('N'))"
New-Item -ItemType Directory -Path $work | Out-Null

# Runs msiexec with a verbose log and a time limit; 3010 and 1641 (a restart wanted) count as done.
function Invoke-Msiexec([string] $What, [string] $Arguments) {
  $log = Join-Path $work "$What.log"
  $process = Start-Process -FilePath 'msiexec.exe' -ArgumentList "$Arguments /qn /norestart /l*v `"$log`"" -PassThru
  $null = $process.Handle
  if (-not $process.WaitForExit(300000)) {
    $process.Kill()
    throw "msiexec ($What) did not finish within five minutes."
  }
  if ($process.ExitCode -notin 0, 1641, 3010) {
    if (Test-Path -LiteralPath $log) { Get-Content -LiteralPath $log -Tail 60 | Write-Output }
    throw "msiexec ($What) exited $($process.ExitCode)."
  }
}

$installed = $false
$savedProfile = $env:REASONCRAFT_PROFILE_DIR
try {
  # The MSI's own default scope is per user (ALLUSERS=2 with MSIINSTALLPERUSER=1); said again here.
  # Set first: an install stopped half-way is uninstalled too.
  $installed = $true
  Invoke-Msiexec 'install' "/i `"$Msi`" ALLUSERS=2 MSIINSTALLPERUSER=1"
  if (-not (Test-Path -LiteralPath $exe)) { throw "The per-user install did not put reasoncraft.exe in $folder." }

  $env:REASONCRAFT_PROFILE_DIR = Join-Path $work 'profile'
  $out = Join-Path $work 'stdout.txt'
  $err = Join-Path $work 'stderr.txt'
  $process = Start-Process -FilePath $exe -ArgumentList '--version' -PassThru -NoNewWindow `
    -RedirectStandardOutput $out -RedirectStandardError $err
  # Holding the handle keeps the exit code readable after WaitForExit with a time limit.
  $null = $process.Handle
  if (-not $process.WaitForExit(60000)) {
    $process.Kill()
    throw 'The installed reasoncraft.exe --version did not exit within a minute (it opened the window?).'
  }
  $line = "$(Get-Content -Raw -LiteralPath $out)".Trim()
  if ($process.ExitCode -ne 0) { throw "The installed reasoncraft.exe --version exited $($process.ExitCode): $line $(Get-Content -Raw -LiteralPath $err)" }
  if ($line -ne "ReasonCraft $Version") { throw "The installed reasoncraft.exe --version printed '$line', expected 'ReasonCraft $Version'." }
  $env:REASONCRAFT_PROFILE_DIR = $savedProfile

  Invoke-Msiexec 'uninstall' "/x `"$Msi`""
  $installed = $false
  if (Test-Path -LiteralPath $folder) { throw "Uninstalling left $folder behind." }
  Write-Output "PASS ${name}: $line (installed, ran, uninstalled)"
} finally {
  $env:REASONCRAFT_PROFILE_DIR = $savedProfile
  if ($installed) {
    try { Invoke-Msiexec 'uninstall-after-failure' "/x `"$Msi`"" }
    catch { Write-Warning "Uninstalling after the failure failed too: $($_.Exception.Message)" }
  }
  Remove-Item -Recurse -Force -LiteralPath $work -ErrorAction SilentlyContinue
}
