param([ValidateSet('hub', 'prisons', 'proxy')][string]$Node)
$ErrorActionPreference = 'Stop'
$root = $PSScriptRoot
$proxy = Join-Path $root 'proxy'
$java = (Get-Content -LiteralPath (Join-Path $proxy 'java.path') -Raw).Trim()

if (!$Node) {
  $ports = 25565,25566,25567,25576,25577
  if (Get-NetTCPConnection -State Listen -ErrorAction SilentlyContinue |
      Where-Object { $_.LocalPort -in $ports }) {
    throw 'A network port is already occupied. Check the running instances.'
  }
  foreach ($name in 'hub', 'prisons', 'proxy') {
    $params = '-NoLogo -NoProfile -NoExit -ExecutionPolicy RemoteSigned -File "' +
        $PSCommandPath + '" -Node ' + $name
    Start-Process -FilePath powershell.exe -ArgumentList $params -WindowStyle Normal `
        -WorkingDirectory (Join-Path $root $name)
  }
  return
}

Set-Location -LiteralPath (Join-Path $root $Node)
$Host.UI.RawUI.WindowTitle = "Harness | $Node"
$env:HARNESS_JAVA = $java
if ($Node -eq 'proxy') {
  $addon = Join-Path $proxy 'addons/harness-social-1.0.0.jar'
  $pending = Join-Path $proxy 'harness-social-1.0.0.jar.next'
  if ((Test-Path -LiteralPath $pending) -and (Test-Path -LiteralPath $addon)) {
    $backup = "$pending.$([guid]::NewGuid()).previous"
    [IO.File]::Replace($pending, $addon, $backup)
    Write-Host 'Updated the installed social addon.'
  }
  Write-Host 'Harness proxy on 127.0.0.1:25565. Press Ctrl+C to stop.'
  & ./harness.exe harness.toml
} else {
  Write-Host "Loom $Node. Enter stop to save and shut down."
  & $java -Xms512M -Xmx2G -jar loom-1.21.1.jar nogui
}
Write-Host "$Node exited with code $LASTEXITCODE"
