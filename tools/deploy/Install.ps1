param(
  [string]$Root = 'C:\MC-Servers',
  [string]$Java = (Join-Path $env:JAVA_HOME 'bin\java.exe')
)
$ErrorActionPreference = 'Stop'
$project = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
$loom = (Resolve-Path (Join-Path $project '../loom')).Path
$bundle = Join-Path $loom 'engine-patches/build/runtime-1.21.1'
$launcher = 'loom-1.21.1.jar'
$game = '.fabric/remappedJars/minecraft-1.21.1-0.16.14/server-intermediary.jar'
$jar = 'loom-mc1.21.1-0.1.0.jar'
$build = Join-Path $bundle "mods/$jar"
$proxy = Join-Path $Root 'proxy'
$api = 'fabric-api-0.116.7+1.21.1.jar'
$required = @($Java, $build, "$bundle/$launcher", "$bundle/$game", "$bundle/mods/$api", "$bundle/server.jar",
  "$bundle/fabric-server-launch.jar", "$bundle/libraries", "$bundle/.fabric/server",
  "$project/target/release/harness.exe", "$project/target/release/harness-host.jar")
foreach ($path in $required) {
  if (!(Test-Path -LiteralPath $path)) { throw "Missing $path" }
}
if (!(Select-String -LiteralPath "$bundle/eula.txt" -Pattern '^eula=true$' -Quiet)) {
  throw 'An accepted Minecraft EULA is required.'
}
foreach ($name in 'proxy', 'hub', 'prisons') {
  $directory = Join-Path $Root $name
  if (!(Test-Path -LiteralPath $directory -PathType Container) -or
      (Get-ChildItem -LiteralPath $directory -Force)) {
    throw "Expected an empty directory at $directory"
  }
}
foreach ($file in 'Start.ps1','Stop.ps1') {
  if (Test-Path -LiteralPath "$Root/$file") { throw "Already exists at $Root/$file" }
}

function New-Secret {
  $bytes = New-Object byte[] 32
  $rng = [Security.Cryptography.RandomNumberGenerator]::Create()
  try { $rng.GetBytes($bytes) } finally { $rng.Dispose() }
  return [BitConverter]::ToString($bytes).Replace('-', '').ToLowerInvariant()
}

$routes = @('listen = "127.0.0.1:25565"', 'lobby = "hub"', 'maintenance = "hub"',
  '', '[modes]', 'prisons = "prisons"')
$port = 25566
foreach ($name in 'hub', 'prisons') {
  $directory = Join-Path $Root $name
  foreach ($subdir in 'mods','config','.fabric') {
    New-Item -ItemType Directory -Path "$directory/$subdir" | Out-Null
  }
  foreach ($file in $launcher,'eula.txt','server.jar','fabric-server-launch.jar','libraries',
      '.fabric/server','.fabric/remappedJars') {
    Copy-Item -LiteralPath "$bundle/$file" -Destination "$directory/$file" -Recurse
  }
  Copy-Item -LiteralPath "$bundle/mods/$api" -Destination "$directory/mods/$api"
  Copy-Item -LiteralPath $build -Destination "$directory/mods/$jar"
  foreach ($file in $launcher,$game,"mods/$jar") {
    if ((Get-FileHash "$bundle/$file").Hash -ne (Get-FileHash "$directory/$file").Hash) {
      throw "Loom verification failed for $name"
    }
  }
  $control = $port + 10
  $secret = New-Secret
  $routes += '', "[servers.$name]", "address = `"127.0.0.1:$port`"",
      "control = `"127.0.0.1:$control`"", "secret = `"$secret`""
  if ($name -eq 'prisons') { $routes += 'fallback = ["hub"]' }
  Set-Content -LiteralPath "$directory/config/harness.properties" -Encoding ASCII -Value @(
      "id=$name", "port=$control", "secret=$secret")
  Set-Content -LiteralPath "$directory/config/loom.properties" -Encoding ASCII -Value @(
      'worker-threads=all', 'parallel-region-ticking=true', 'region-mob-budget-ms=32')
  Set-Content -LiteralPath "$directory/server.properties" -Encoding ASCII -Value @(
      "motd=Harness $name", 'server-ip=127.0.0.1', "server-port=$port", 'online-mode=false',
      'enforce-secure-profile=false', 'enable-rcon=false', 'enable-query=false',
      'gamemode=survival', 'view-distance=6', 'simulation-distance=4', 'max-players=20')
  $port++
}
Set-Content -LiteralPath "$proxy/harness.toml" -Encoding ASCII -Value $routes
Set-Content -LiteralPath "$proxy/java.path" -Encoding ASCII -Value $Java
New-Item -ItemType Directory -Path "$proxy/addons" | Out-Null
foreach ($file in 'harness.exe','harness-host.jar') {
  Copy-Item -LiteralPath "$project/target/release/$file" -Destination "$proxy/$file"
}
foreach ($file in 'Start.ps1','Stop.ps1') {
  Copy-Item -LiteralPath "$PSScriptRoot/$file" -Destination "$Root/$file"
}
Write-Output "Installed Harness and two Loom servers in $Root"
