param(
    [string]$PostgresBin,
    [ValidateRange(1024, 65535)][int]$PostgresPort = 55442,
    [switch]$Verify
)
$ErrorActionPreference = 'Stop'
$project = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
if (!$PostgresBin) {
    $installed = Get-Command initdb.exe -ErrorAction SilentlyContinue
    if ($installed) {
        $PostgresBin = Split-Path -Parent $installed.Source
    } else {
        $installs = Join-Path $env:ProgramFiles 'PostgreSQL'
        $version = Get-ChildItem -LiteralPath $installs -Directory -ErrorAction SilentlyContinue |
            Where-Object Name -Match '^\d+$' | Sort-Object { [int]$_.Name } -Descending |
            Where-Object { Test-Path (Join-Path $_.FullName 'bin/initdb.exe') } | Select-Object -First 1
        if (!$version) { throw 'Pass the local PostgreSQL bin directory as -PostgresBin.' }
        $PostgresBin = Join-Path $version.FullName 'bin'
    }
}
$initdb = (Resolve-Path (Join-Path $PostgresBin 'initdb.exe')).Path
$pgctl = (Resolve-Path (Join-Path $PostgresBin 'pg_ctl.exe')).Path
$build = Join-Path $project 'build'
[void][IO.Directory]::CreateDirectory($build)
$root = Join-Path $build ('regional-cluster-' + [guid]::NewGuid())
[void][IO.Directory]::CreateDirectory($root)
$data = Join-Path $root 'postgres'
$pwfile = Join-Path $root 'postgres-initial-password'
$password = [guid]::NewGuid().ToString('N') + [guid]::NewGuid().ToString('N')
$started = $false
$previousDatabase = $env:HARNESS_COORDINATOR_DATABASE_URL

Push-Location $project
try {
    $Host.UI.RawUI.WindowTitle = 'Harness | EU and US demo'
    Write-Output "Regional demo run directory: $root"
    Set-Content -LiteralPath (Join-Path $build 'regional-cluster-current.txt') -Value $root -Encoding utf8
    [IO.File]::WriteAllText($pwfile, $password + [Environment]::NewLine)
    & $initdb -D $data -U regional_demo --auth=scram-sha-256 --encoding=UTF8 --no-locale `
        "--pwfile=$pwfile" *> (Join-Path $root 'initdb.log')
    if ($LASTEXITCODE -ne 0) { throw 'PostgreSQL initialization failed. See initdb.log.' }
    Remove-Item -LiteralPath $pwfile
    & $pgctl -D $data -l (Join-Path $root 'postgres.log') `
        -o "-h 127.0.0.1 -p $PostgresPort" -w start
    if ($LASTEXITCODE -ne 0) { throw 'PostgreSQL startup failed. See postgres.log.' }
    $started = $true
    $env:HARNESS_COORDINATOR_DATABASE_URL = "postgresql://regional_demo:${password}@127.0.0.1:$PostgresPort/postgres?sslmode=disable"
    $arguments = @((Join-Path $PSScriptRoot 'run.cjs'), $root)
    if ($Verify) { $arguments += '--verify' }
    & node @arguments
    if ($LASTEXITCODE -ne 0) { throw 'The regional demo did not complete successfully.' }
} finally {
    $env:HARNESS_COORDINATOR_DATABASE_URL = $previousDatabase
    if (Test-Path -LiteralPath $pwfile -PathType Leaf) { Remove-Item -LiteralPath $pwfile }
    if ($started) { & $pgctl -D $data -m fast -w stop }
    Pop-Location
}
