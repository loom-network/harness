param([string]$Root = 'C:\MC-Servers', [switch]$ProxyOnly, [switch]$RuntimeOnly, [switch]$Showcase, [switch]$ModelAddons, [switch]$StageOnly, [switch]$RefreshWeb, [string]$VerifiedLoom, [string]$WebAddon, [int]$WebPort = 3100, [switch]$RestartWithPlayers)
$ErrorActionPreference = 'Stop'
$Root = (Resolve-Path -LiteralPath $Root).Path
$project = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
$bundle = Join-Path $project '../loom/engine-patches/build/runtime-1.21.1'
$proxy = Join-Path $Root 'proxy'
$java = (Get-Content -LiteralPath "$proxy/java.path" -Raw).Trim()
$game = '.fabric/remappedJars/minecraft-1.21.1-0.16.14/server-intermediary.jar'
$mod = 'mods/loom-mc1.21.1-0.1.0.jar'
$launcher = 'loom-1.21.1.jar'
$social = 'harness-social-1.0.0.jar'
$pending = "$proxy/$social.next"
$source = "$project/extensions"
$addons = 'announcements','economy','global-chat','matchmaking','network-selector','quests','ranks','waypoints'
if ($ModelAddons) {
  if (!$ProxyOnly -or $RuntimeOnly) { throw 'Model addon updates require -ProxyOnly.' }
  $addons += 'showcase'
}
if ($Showcase) {
  if (!$RuntimeOnly -or $ProxyOnly) { throw 'Showcase updates require the full runtime.' }
  $addons += 'showcase'
}
if ($WebAddon) {
  if ((!$ProxyOnly -and !$RefreshWeb) -or !$RuntimeOnly -or $WebAddon -notmatch '^[a-z][a-z0-9_-]{0,63}$') {
    throw 'Web installation requires -ProxyOnly -RuntimeOnly and an addon name.'
  }
  if ((Test-Path -LiteralPath "$proxy/addons/$WebAddon") -ne [bool]$RefreshWeb) { throw "Unexpected installed web project state." }
  $addons += $WebAddon
}
$ports = 25565,25566,25567,25576,25577
$build = "$project/../loom/engine-fabric/build/libs/loom-mc1.21.1-0.1.0.jar"
if ($VerifiedLoom) {
  $build = (Resolve-Path -LiteralPath $VerifiedLoom).Path
}
if (!$ProxyOnly -and (Get-FileHash -LiteralPath $build).Hash -ne (Get-FileHash -LiteralPath "$bundle/$mod").Hash) {
  throw 'The Loom runtime must contain the current Fabric build.'
}
if (!$StageOnly -and !$ProxyOnly -and (Get-NetTCPConnection -State Listen -ErrorAction SilentlyContinue | Where-Object { $_.LocalPort -in $ports })) {
  throw 'Cluster ports are in use.'
}
if (!(Test-Path -LiteralPath $java -PathType Leaf)) { throw 'Missing cluster Java runtime.' }
foreach ($addon in $addons) {
  if (!$RuntimeOnly -and !$ProxyOnly -and (Test-Path -LiteralPath "$proxy/addons/$addon")) {
    throw "Existing $addon project requires a separate update."
  }
}
$backup = Join-Path $Root ("backup-" + [guid]::NewGuid())
$staging = Join-Path $backup 'staged'
$files = [ordered]@{
  'proxy/harness.exe' = "$project/target/release/harness.exe"
  'proxy/harness-host.jar' = "$project/sdk/java/host/build/libs/harness-host-1.0.0.jar"
  "proxy/addons/$social" = "$source/social/build/libs/$social"
  'optional/harness-player-state-1.0.0.jar' = "$source/player-state/build/libs/harness-player-state-1.0.0.jar"
  'optional/player-state.md' = "$source/player-state/README.md"
  'sdk/NETWORK.md' = "$project/sdk/NETWORK.md"
  'sdk/WEB.md' = "$project/sdk/WEB.md"
  'sdk/STORE.md' = "$project/sdk/STORE.md"
  'sdk/js/harness.d.ts' = "$project/sdk/js/harness.d.ts"
  'sdk/js/ui.d.ts' = "$project/sdk/js/ui.d.ts"
  'sdk/js/decorators.d.ts' = "$project/sdk/js/decorators.d.ts"
  'sdk/js/models.d.ts' = "$project/sdk/js/models.d.ts"
  'sdk/js/README.md' = "$project/sdk/js/README.md"
  'sdk/js/providers/storage.js' = "$project/sdk/js/providers/storage.js"
  'sdk/js/providers/storage.d.ts' = "$project/sdk/js/providers/storage.d.ts"
  'sdk/java/harness-api-1.0.0.jar' = "$project/sdk/java/api/build/libs/harness-api-1.0.0.jar"
}
foreach ($file in Get-ChildItem -LiteralPath "$project/crates/ui/lang" -Filter '*.json' -File) {
  $relative = "proxy/lang/$($file.Name)"
  $files[$relative] = $file.FullName
}
foreach ($file in Get-ChildItem -LiteralPath "$project/sdk/js/providers" -File) {
  $files["sdk/js/providers/$($file.Name)"] = $file.FullName
}
if (!$ProxyOnly) {
  foreach ($node in 'hub','prisons') {
    foreach ($item in $launcher,$game,$mod) {
      $files["$node/$item"] = "$bundle/$item"
    }
  }
}
if ($RuntimeOnly) {
  foreach ($relative in @($files.Keys)) {
    if ($relative -like 'proxy/addons/*' -or $relative -like 'optional/*' -or (!$Showcase -and $relative -like 'proxy/lang/*')) {
      $files.Remove($relative)
    }
  }
}
if ($RefreshWeb) {
  $files["proxy/addons/$social"] = "$source/social/build/libs/$social"
  foreach ($item in 'economy/src/index.ts','economy/src/accounts.ts','economy/src/shop.ts','economy/src/transactions.ts','economy/src/ledger.ts','economy/dashboard/pages.json','economy/dashboard/transactions.tsx','quests/index.ts','quests/page.ts') {
    $files["proxy/addons/$item"] = "$source/$item"
  }
}
foreach ($addon in $addons) {
  if ($RuntimeOnly -and !($Showcase -and $addon -eq "showcase")) { continue }
  $folder = "$source/$addon"
  foreach ($item in Get-ChildItem -LiteralPath $folder -File -Recurse) {
    if ($item.Extension -notin '.ts','.tsx','.js','.json','.png','.zip' -or $item.FullName -match '[\\/](build|node_modules|target)[\\/]') { continue }
    $name = $item.FullName.Substring($folder.Length+1).Replace('\','/')
    $relative = "proxy/addons/$addon/$name"
    $files[$relative] = $item.FullName
  }
}
function Copy-Verified([string]$From,[string]$To) {
  [void][IO.Directory]::CreateDirectory((Split-Path -Parent $To))
  Copy-Item -LiteralPath $From -Destination $To -Force
  if ((Get-FileHash -LiteralPath $From).Hash -ne (Get-FileHash -LiteralPath $To).Hash) {
    throw "Verification failed for $To"
  }
}
function Merge-Language([string]$Default, [string]$Installed, [string]$Destination) {
  $values = Get-Content -LiteralPath $Default -Raw -Encoding UTF8 | ConvertFrom-Json
  $existing = Get-Content -LiteralPath $Installed -Raw -Encoding UTF8 | ConvertFrom-Json
  $previous = @{
    'form.sign' = '<gray>Edit a sign or type</gray> <aqua>cancel</aqua><gray>.</gray>'
    'form.book' = '<gray>Edit a writable book or type</gray> <aqua>cancel</aqua><gray>.</gray>'
  }
  foreach ($entry in $existing.PSObject.Properties) {
    if ($Showcase -and $previous[$entry.Name] -eq $entry.Value -and $previous.ContainsKey($entry.Name)) { continue }
    if ($entry.Name -eq 'help.title' -and $entry.Value -eq ($values.'help.title' + ' <dark_gray>·</dark_gray> <gray><page>/<pages></gray>')) {
      continue
    }
    $values | Add-Member -NotePropertyName $entry.Name -NotePropertyValue $entry.Value -Force
  }
  [IO.File]::WriteAllText($Destination, ($values | ConvertTo-Json -Depth 5) + [Environment]::NewLine, [Text.UTF8Encoding]::new($false))
}
foreach ($relative in $files.Keys) {
  Copy-Verified $files[$relative] "$staging/$relative"
  if (Test-Path -LiteralPath "$Root/$relative" -PathType Leaf) {
    Copy-Verified "$Root/$relative" "$backup/original/$relative"
    if ($relative -like '*/lang/*.json') {
      Merge-Language $files[$relative] "$Root/$relative" "$staging/$relative"
    }
  }
}
foreach ($custom in 'lang','addons/lang') {
  if (Test-Path -LiteralPath "$proxy/$custom") {
    foreach ($file in Get-ChildItem -LiteralPath "$proxy/$custom" -Recurse -File -Filter '*.json') {
      $relative = $file.FullName.Substring($proxy.Length+1)
      if (!(Test-Path -LiteralPath "$staging/proxy/$relative")) {
        Copy-Verified $file.FullName "$staging/proxy/$relative"
      }
    }
  }
}
if ($RuntimeOnly) {
  $installed = Get-ChildItem -LiteralPath "$proxy/addons" | Where-Object { !$RefreshWeb -or $_.Name -ne $WebAddon }
  foreach ($item in $installed | Get-ChildItem -Recurse -File) {
    $relative = $item.FullName.Substring($proxy.Length+1)
    if ($relative -match '[\\/]data[\\/]' -and $item.Extension -ne '.json') { continue }
    if (Test-Path -LiteralPath "$staging/proxy/$relative") { continue }
    Copy-Verified $item.FullName "$staging/proxy/$relative"
  }
}
Copy-Verified "$proxy/harness.toml" "$staging/proxy/harness.toml"
if ($WebAddon) {
  Copy-Verified "$proxy/harness.toml" "$backup/original/proxy/harness.toml"
  & "$PSScriptRoot/StageWeb.ps1" -Source $source -Destination "$staging/proxy/addons/$WebAddon" `
      -Config "$staging/proxy/harness.toml" -Owner $WebAddon -Port $WebPort -Refresh:$RefreshWeb
}
$env:HARNESS_JAVA = $java
$validation = (Get-Content -LiteralPath "$staging/proxy/harness.toml" -Raw) -replace '(?m)^listen\s*=.*$', 'listen = "127.0.0.1:0"'
if ($RefreshWeb) {
  $validation = $validation -replace '(?m)^port\s*=\s*3100\s*$', 'port = 31602'
}
if ($validation -match '(?m)^\s*\[store\]') {
  $validation = $validation -replace '(?ms)^\s*\[store\][^\r\n]*\r?\n.*?(?=^\s*\[|\z)', "`n"
}
Set-Content -LiteralPath "$staging/proxy/check.toml" -Value $validation -Encoding utf8
$OutputEncoding = [System.Text.Encoding]::ASCII
$result = 'addons','stop' | & "$staging/proxy/harness.exe" "$staging/proxy/check.toml"
if ($LASTEXITCODE -ne 0 -or !($result -match '^Loaded addons: ')) { throw 'The staged addon set failed to load.' }
Write-Output $result
$loaded = (($result -match '^Loaded addons: ') -replace '^Loaded addons: ', '') -split ', '
foreach ($name in ($addons + 'social')) {
  if ($name -notin $loaded) { throw "Missing addon $name" }
}
Write-Output "Staged at $backup"
if ($StageOnly) { return }
if ($ModelAddons -and (Get-Process harness -ErrorAction SilentlyContinue | Where-Object Path -eq "$proxy\harness.exe")) {
  throw "Stop Harness before changing addon models."
}
$restart = $ProxyOnly -and [bool](Get-NetTCPConnection -State Listen -ErrorAction SilentlyContinue |
    Where-Object { $_.LocalPort -eq 25565 })
if ($restart) {
  foreach ($server in 'hub','prisons') {
    $status = & "$proxy/harness.exe" "$proxy/harness.toml" status $server | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0 -or !$status.ready -or (!$RestartWithPlayers -and ($status.players -gt 0 -or $status.reserved -gt 0))) {
      throw "Waiting for $server to be ready and empty before restarting the proxy."
    }
  }
  & "$PSScriptRoot/Stop.ps1" -Root $Root -ProxyOnly
}
try {
  if ($WebAddon) {
    if ($RefreshWeb) {
      Move-Item -LiteralPath "$proxy/addons/$WebAddon" -Destination "$backup/original/proxy/addons/$WebAddon"
    }
    Move-Item -LiteralPath "$staging/proxy/addons/$WebAddon" -Destination "$proxy/addons/$WebAddon"
    if (!$RefreshWeb) { Copy-Verified "$staging/proxy/harness.toml" "$proxy/harness.toml" }
  }
  if (!$RuntimeOnly -and (Test-Path -LiteralPath $pending)) {
    Move-Item -LiteralPath $pending -Destination "$backup/original/$social.next"
  }
  foreach ($relative in $files.Keys) {
    Copy-Verified "$staging/$relative" "$Root/$relative"
  }
} catch {
  if ($WebAddon) {
    Copy-Verified "$backup/original/proxy/harness.toml" "$proxy/harness.toml"
    if (!(Test-Path -LiteralPath "$staging/proxy/addons/$WebAddon") -and (Test-Path -LiteralPath "$proxy/addons/$WebAddon")) {
      Move-Item -LiteralPath "$proxy/addons/$WebAddon" -Destination "$staging/proxy/addons/$WebAddon"
    }
    if (Test-Path -LiteralPath "$backup/original/proxy/addons/$WebAddon") {
      Move-Item -LiteralPath "$backup/original/proxy/addons/$WebAddon" -Destination "$proxy/addons/$WebAddon"
    }
  }
  foreach ($relative in $files.Keys) {
    if (Test-Path -LiteralPath "$backup/original/$relative") {
      Copy-Verified "$backup/original/$relative" "$Root/$relative"
    }
  }
  throw
} finally {
  if ($restart) {
    $params = '-NoLogo -NoProfile -NoExit -ExecutionPolicy RemoteSigned -File "' + $Root + '\Start.ps1" -Node proxy'
    Start-Process -FilePath powershell.exe -ArgumentList $params -WindowStyle Normal -WorkingDirectory $proxy
  }
}
if ($RuntimeOnly) {
  if ($Showcase) { Write-Output "Updated Showcase and form language entries." }
  Write-Output "Updated runtime and SDK. Backup at $backup"
} else {
  Write-Output "Installed $($addons.Count+1) addons. Backup at $backup"
}
