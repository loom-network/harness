param([string]$Root = 'C:\MC-Servers')
$ErrorActionPreference = 'Stop'
$Root = (Resolve-Path -LiteralPath $Root).Path
$project = (Resolve-Path -LiteralPath "$PSScriptRoot/../..").Path
$proxy = Join-Path $Root 'proxy'
$exe = "$project/target/release/harness.exe"
$env:HARNESS_LOCAL_MONGO = 'mongodb://127.0.0.1:27017/harness'
$native = 'node'
function Run-Checked([string]$File, [string[]]$Arguments) {
  & $File @Arguments
  if ($LASTEXITCODE -ne 0) { throw "Migration check failed for $File" }
}

function Require-Offline {
  $listeners = Get-NetTCPConnection -State Listen -ErrorAction SilentlyContinue |
    Where-Object { $_.LocalPort -eq 25565 }
  if ($listeners -or (Get-Process harness -ErrorAction SilentlyContinue | Where-Object Path -eq "$proxy\harness.exe")) {
    throw 'Stop the local proxy before migrating the store.'
  }
}

Require-Offline
$source = "$proxy/addons/data/harness.sqlite"
$config = Get-Content -LiteralPath "$proxy/harness.toml" -Raw
if ($config -match '(?m)^\s*\[store\]') { throw 'Expected the original local SQLite configuration.' }
$backup = Join-Path $Root ("migration-" + [guid]::NewGuid())
[void][IO.Directory]::CreateDirectory($backup)
Copy-Item -LiteralPath "$proxy/harness.toml" -Destination "$backup/harness.toml"
Copy-Item -LiteralPath "$Root/Start.ps1" -Destination "$backup/Start.ps1"
Copy-Item -LiteralPath $source -Destination "$backup/source.sqlite"
$mongo = $config + "`n[store]`nprovider = 'mongodb'`nurl_env = 'HARNESS_LOCAL_MONGO'`n"
[IO.File]::WriteAllText("$backup/mongo.toml", $mongo)
[IO.File]::WriteAllText("$backup/converted.toml", $config + "`n[store]`npath = 'converted.sqlite'`n")
[IO.File]::WriteAllText("$backup/verified.toml", $config + "`n[store]`npath = 'verified.sqlite'`n")
$launch = Get-Content -LiteralPath "$Root/Start.ps1" -Raw
$anchor = '$env:HARNESS_JAVA = $java'
if (!$launch.Contains($anchor)) { throw 'Missing proxy launch settings.' }
$launch = $launch.Replace($anchor, $anchor + "`n" + '$env:HARNESS_LOCAL_MONGO = "mongodb://127.0.0.1:27017/harness"')
[IO.File]::WriteAllText("$backup/launch.ps1", $launch)
$existing = & $exe "$backup/mongo.toml" store status
if ($LASTEXITCODE -ne 0 -or $existing) { throw 'The MongoDB destination must be reachable and empty.' }
Run-Checked $native @("$project/tools/migration/odm.cjs", "$backup/source.sqlite", "$backup/converted.sqlite")
Run-Checked $native @("$project/tools/migration/verify.cjs", "$backup/source.sqlite", "$backup/converted.sqlite")
Run-Checked $exe @("$backup/converted.toml", 'store', 'migrate', "$backup/mongo.toml")
Run-Checked $exe @("$backup/mongo.toml", 'store', 'migrate', "$backup/verified.toml")
Run-Checked $native @("$project/tools/migration/verify.cjs", "$backup/converted.sqlite", "$backup/verified.sqlite")
Require-Offline
if ((Get-FileHash $source).Hash -ne (Get-FileHash "$backup/source.sqlite").Hash) {
  throw 'The source changed during migration.'
}
& "$PSScriptRoot/Update.ps1" -Root $Root -ProxyOnly -ModelAddons
Copy-Item -LiteralPath "$backup/launch.ps1" -Destination "$Root/Start.ps1" -Force
Copy-Item -LiteralPath "$backup/mongo.toml" -Destination "$proxy/harness.toml" -Force
Run-Checked "$proxy/harness.exe" @("$proxy/harness.toml", 'store', 'status')
Write-Output "Migrated local addon storage. Backup at $backup"
