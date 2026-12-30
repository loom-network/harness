$ErrorActionPreference = 'Stop'
$running = Join-Path $PSScriptRoot 'state/running.json'
if (!(Test-Path -LiteralPath $running -PathType Leaf)) {
    Write-Output 'The cluster supervisor is not running.'
    return
}
$run = Get-Content -LiteralPath $running -Raw | ConvertFrom-Json
$processId = [int]$run.pid
$supervisor = Get-CimInstance Win32_Process -Filter "ProcessId=$processId"
$script = (Join-Path $PSScriptRoot 'runtime\cluster.cjs').Replace('\', '/')
if (!$supervisor -or $supervisor.CommandLine.Replace('\', '/') -notlike "*$script*") {
    throw 'The saved supervisor does not match a running cluster. Check the node logs.'
}
[IO.File]::WriteAllText((Join-Path $PSScriptRoot 'state/stop.request'), $run.id)
$process = Get-Process -Id $processId -ErrorAction SilentlyContinue
if ($process -and !$process.WaitForExit(90000)) { throw 'The cluster is still saving or shutting down.' }
if (Test-Path -LiteralPath $running -PathType Leaf) { throw 'A process did not exit cleanly. Check its node log.' }
Write-Output 'Harness and Loom stopped.'
