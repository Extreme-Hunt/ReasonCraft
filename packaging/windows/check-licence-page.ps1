<#
.SYNOPSIS
  Check the installer's licence and finish pages in a built MSI, without installing it.

.DESCRIPTION
  Reads the MSI's tables (Windows Installer's database, read-only): the interactive install shows
  the welcome page with the licence (WelcomeEulaDlg in InstallUISequence), whose LicenseText
  control holds both licences ("MIT License" and "Apache License, Version 2.0"), and the finish
  page's Finish button runs LaunchReasonCraft (a DoAction event), which starts the app when its
  box is ticked. package.ps1 runs it on every MSI it builds, before signing.

.EXAMPLE
  pwsh packaging/windows/check-licence-page.ps1 -MsiPath dist/release/reasoncraft-0.1.0-windows-x64.msi
#>
param([Parameter(Mandatory = $true)] [string] $MsiPath)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

# The string columns of every row `Sql` selects.
function Read-Rows($Database, [string] $Sql, [int] $Columns) {
  $view = $Database.OpenView($Sql)
  try {
    [void]$view.Execute()
    while ($null -ne ($record = $view.Fetch())) {
      try {
        $values = @(for ($i = 1; $i -le $Columns; $i++) {
          $record.GetType().InvokeMember('StringData', 'GetProperty', $null, $record, @($i))
        })
        ,$values
      } finally { [void][Runtime.InteropServices.Marshal]::FinalReleaseComObject($record) }
    }
  } finally {
    [void]$view.Close()
    [void][Runtime.InteropServices.Marshal]::FinalReleaseComObject($view)
  }
}

$installer = $null; $database = $null
try {
  $installer = New-Object -ComObject WindowsInstaller.Installer
  $file = (Resolve-Path -LiteralPath $MsiPath).Path
  $database = $installer.OpenDatabase($file, 0)
  $welcome = @(Read-Rows $database 'SELECT `Action` FROM `InstallUISequence` WHERE `Action` = ''WelcomeEulaDlg''' 1)
  if ($welcome.Count -ne 1) { throw 'The interactive install does not show the licence page (no WelcomeEulaDlg in InstallUISequence).' }
  $text = @(Read-Rows $database 'SELECT `Text` FROM `Control` WHERE `Dialog_` = ''WelcomeEulaDlg'' AND `Control` = ''LicenseText''' 1)
  if ($text.Count -ne 1) { throw 'The licence page has no LicenseText control.' }
  foreach ($licence in 'MIT License', 'Apache License, Version 2.0') {
    if (-not $text[0][0].Contains($licence)) { throw "The licence page lacks '$licence'." }
  }
  $launch = @(Read-Rows $database 'SELECT `Event`, `Argument` FROM `ControlEvent` WHERE `Dialog_` = ''ExitDialog'' AND `Control_` = ''Finish''' 2 |
    Where-Object { $_[0] -eq 'DoAction' -and $_[1] -eq 'LaunchReasonCraft' })
  if ($launch.Count -ne 1) { throw 'The finish page does not start ReasonCraft (no DoAction LaunchReasonCraft on ExitDialog/Finish).' }
  Write-Output "PASS $(Split-Path -Leaf $file): the licence page shows both licences and the finish page starts ReasonCraft. No installation performed."
} finally {
  foreach ($com in @($database, $installer)) {
    if ($null -ne $com) { [void][Runtime.InteropServices.Marshal]::FinalReleaseComObject($com) }
  }
}
