$ErrorActionPreference = 'Stop'
$root = $PSScriptRoot
$config = Get-Content -LiteralPath "$root/cluster.json" -Raw | ConvertFrom-Json
$secret = Get-Content -LiteralPath "$root/state/credentials.json" -Raw | ConvertFrom-Json
$running = "$root/state/running.json"

$pgctl = Join-Path $config.postgresBin 'pg_ctl.exe'
$initdb = Join-Path $config.postgresBin 'initdb.exe'
$data = "$root/postgres/data"
$oldAdmin = $env:HARNESS_ADMIN_TOKEN
$oldCluster = $env:HARNESS_CLUSTER_TOKEN
$oldDatabase = $env:HARNESS_COORDINATOR_DATABASE_URL
$pwfile = "$root/state/postgres-initial-password"
$owner = $null
$started = $false

try {
    $owner = [IO.File]::Open("$root/state/launcher.lock", 'OpenOrCreate', 'ReadWrite', 'None')
    if (Test-Path -LiteralPath $running -PathType Leaf) {
        $run = Get-Content -LiteralPath $running -Raw | ConvertFrom-Json
        $recorded = Get-Process -Id ([int]$run.pid) -ErrorAction SilentlyContinue
        $ports = @($config.sites | ForEach-Object { $_.entry.port; $_.gateway.port; $_.game; $_.admin; $_.coordinator }) +
            @($config.worlds | ForEach-Object { $_.port; $_.control })
        $listeners = [Net.NetworkInformation.IPGlobalProperties]::GetIPGlobalProperties().GetActiveTcpListeners()
        if ($recorded -or ($listeners | Where-Object Port -In $ports)) {
            throw 'A cluster process is still running. Use Stop.ps1 before starting a second instance.'
        }
        Remove-Item -LiteralPath $running
    }
    $Host.UI.RawUI.WindowTitle = 'Harness | MC-Regional'
    if (!(Test-Path -LiteralPath "$data/PG_VERSION" -PathType Leaf)) {
        [IO.File]::WriteAllText($pwfile, $secret.postgres + [Environment]::NewLine)
        & $initdb -D $data -U harness_region --auth=scram-sha-256 --encoding=UTF8 --no-locale `
            "--pwfile=$pwfile" *> "$root/postgres/initdb.log"
        if ($LASTEXITCODE -ne 0) { throw 'PostgreSQL did not initialize. See postgres/initdb.log.' }
        Remove-Item -LiteralPath $pwfile
    }

    & $pgctl -D $data status | Out-Null
    if ($LASTEXITCODE -ne 0) {
        & $pgctl -D $data -l "$root/postgres/server.log" -o "-h 127.0.0.1 -p $($config.postgresPort)" -w start
        if ($LASTEXITCODE -ne 0) { throw 'PostgreSQL did not start. See postgres/server.log.' }
    }
    $started = $true
    $env:HARNESS_CLUSTER_TOKEN = $secret.cluster
    $env:HARNESS_ADMIN_TOKEN = $secret.admin
    $env:HARNESS_COORDINATOR_DATABASE_URL = "postgresql://harness_region:$($secret.postgres)@127.0.0.1:$($config.postgresPort)/postgres?sslmode=disable"
    & $config.node (Join-Path $root 'runtime\cluster.cjs')
    if ($LASTEXITCODE -ne 0) { throw 'The cluster supervisor exited with an error.' }
} finally {
    $env:HARNESS_ADMIN_TOKEN = $oldAdmin
    $env:HARNESS_CLUSTER_TOKEN = $oldCluster
    $env:HARNESS_COORDINATOR_DATABASE_URL = $oldDatabase
    if ($owner) {
        if (Test-Path -LiteralPath $pwfile -PathType Leaf) { Remove-Item -LiteralPath $pwfile }
        if ($started) { & $pgctl -D $data -m fast -w stop }
        $owner.Dispose()
    }
}
