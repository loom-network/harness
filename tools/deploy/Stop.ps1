param([switch]$ProxyOnly, [string]$Root = $PSScriptRoot)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath $Root).Path
$proxy = Join-Path $root 'proxy'
$running = Get-CimInstance Win32_Process | Where-Object {
    ($_.Name -eq 'harness.exe' -and $_.ExecutablePath -eq "$proxy\harness.exe") -or
    (!$ProxyOnly -and $_.Name -eq 'java.exe' -and $_.CommandLine -match '-jar loom-1\.21\.1\.jar nogui' -and
      (Get-CimInstance Win32_Process -Filter "ProcessId=$($_.ParentProcessId)").CommandLine -like "*$root\Start.ps1*")
}
if (!$running) { return }
# Each server has a dedicated console. Send an interrupt only to the matching console.
Add-Type -TypeDefinition @'
using System.Runtime.InteropServices;
public static class HarnessConsole {
  [DllImport("kernel32.dll")] public static extern bool FreeConsole();
  [DllImport("kernel32.dll")] public static extern bool AttachConsole(uint pid);
  [DllImport("kernel32.dll")] public static extern bool SetConsoleCtrlHandler(System.IntPtr handler, bool add);
  [DllImport("kernel32.dll")] public static extern bool GenerateConsoleCtrlEvent(uint type, uint group);
}
'@
foreach ($node in $running | Sort-Object Name) {
  $process = Get-Process -Id $node.ProcessId -ErrorAction SilentlyContinue
  if (!$process) { continue }
  [void][HarnessConsole]::FreeConsole()
  try {
    if (![HarnessConsole]::AttachConsole($node.ProcessId)) { throw 'Cannot attach to the server console' }
    [void][HarnessConsole]::SetConsoleCtrlHandler([IntPtr]::Zero, $true)
    if (![HarnessConsole]::GenerateConsoleCtrlEvent(0, 0)) { throw 'Cannot interrupt the server' }
    if (!$process.WaitForExit(45000)) { throw 'Wait for the server to save before restarting' }
  } finally {
    [void][HarnessConsole]::FreeConsole()
    [void][HarnessConsole]::AttachConsole([uint32]::MaxValue)
  }
}
