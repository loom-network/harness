param(
    [string]$Root = 'C:\MC-Regional',
    [Parameter(Mandatory)][string]$Harness,
    [Parameter(Mandatory)][string]$LoomRuntime,
    [Parameter(Mandatory)][string]$PlayerStateJar,
    [Parameter(Mandatory)][string]$Java,
    [Parameter(Mandatory)][string]$PostgresBin,
    [string]$HubImport,
    [string]$SurvivalImport,
    [string]$CheckpointImport
)
$ErrorActionPreference = 'Stop'
$Root = [IO.Path]::GetFullPath($Root)
if (Test-Path -LiteralPath $Root) { throw "Expected a new installation directory at $Root" }
$LoomRuntime = (Resolve-Path -LiteralPath $LoomRuntime).Path
$PlayerStateJar = (Resolve-Path -LiteralPath $PlayerStateJar).Path
$Harness = (Resolve-Path -LiteralPath $Harness).Path
$Java = (Resolve-Path -LiteralPath $Java).Path
$PostgresBin = (Resolve-Path -LiteralPath $PostgresBin).Path
$node = (Get-Command node.exe).Source
foreach ($file in 'initdb.exe','pg_ctl.exe') {
    [void](Resolve-Path -LiteralPath (Join-Path $PostgresBin $file))
}
$game = '.fabric/remappedJars/minecraft-1.21.1-0.16.14/server-intermediary.jar'
$runtimeFiles = @('loom-1.21.1.jar','eula.txt','server.jar','fabric-server-launch.jar','libraries',
    '.fabric/server', $game, 'mods/loom-mc1.21.1-0.1.0.jar', 'mods/fabric-api-0.116.7+1.21.1.jar')
foreach ($file in $runtimeFiles) { [void](Resolve-Path -LiteralPath (Join-Path $LoomRuntime $file)) }
if (!(Select-String -LiteralPath "$LoomRuntime/eula.txt" -Pattern '^eula=true\s*$' -Quiet)) {
    throw 'The supplied Loom runtime needs an accepted EULA.'
}
$imports = @{ hub = $HubImport; survival = $SurvivalImport }
foreach ($name in 'hub','survival') {
    if (!$imports[$name]) { continue }
    $imports[$name] = (Resolve-Path -LiteralPath $imports[$name]).Path
    $properties = ConvertFrom-StringData (Get-Content -LiteralPath "$($imports[$name])/server.properties" -Raw)
    $port = [int]$properties['server-port']
    if ([Net.NetworkInformation.IPGlobalProperties]::GetIPGlobalProperties().GetActiveTcpListeners() | Where-Object Port -EQ $port) {
        throw "Stop the source world on port $port before importing $name."
    }
    [void](Resolve-Path -LiteralPath "$($imports[$name])/world")
}
if ($CheckpointImport) { $CheckpointImport = (Resolve-Path -LiteralPath $CheckpointImport).Path }

$utf8 = [Text.UTF8Encoding]::new($false)
function New-Secret {
    [guid]::NewGuid().ToString('N') + [guid]::NewGuid().ToString('N')
}

function Save-Text([string]$Path, [string[]]$Lines) {
    [void][IO.Directory]::CreateDirectory((Split-Path -Parent $Path))
    [IO.File]::WriteAllLines($Path, $Lines, $utf8)
}

function Copy-Tree([string]$Source, [string]$Destination) {
    [void][IO.Directory]::CreateDirectory((Split-Path -Parent $Destination))
    Copy-Item -LiteralPath $Source -Destination $Destination -Recurse
}

function Protect([string]$Path) {
    $acl = Get-Acl -LiteralPath $Path
    $acl.SetAccessRuleProtection($true, $false)
    foreach ($sid in [Security.Principal.WindowsIdentity]::GetCurrent().User, [Security.Principal.SecurityIdentifier]::new('S-1-5-18')) {
        $access = [Security.AccessControl.FileSystemAccessRule]::new($sid, 'FullControl', 'Allow')
        $acl.AddAccessRule($access)
    }
    Set-Acl -LiteralPath $Path -AclObject $acl
}

function Install-World($World) {
    $folder = "$Root/loom/$($World.name)"
    [void][IO.Directory]::CreateDirectory("$folder/logs")
    foreach ($item in $runtimeFiles) { Copy-Tree "$LoomRuntime/$item" "$folder/$item" }
    Copy-Tree $PlayerStateJar "$folder/mods/harness-player-state-1.0.0.jar"
    $import = $imports[$World.name]
    if ($import) {
        Copy-Tree "$import/world" "$folder/world"
        $lock = "$folder/world/session.lock"
        if (Test-Path -LiteralPath $lock -PathType Leaf) { Remove-Item -LiteralPath $lock }
        foreach ($list in 'ops.json','whitelist.json','banned-players.json','banned-ips.json') {
            if (Test-Path -LiteralPath "$import/$list") { Copy-Tree "$import/$list" "$folder/$list" }
        }
    }
    $properties = [ordered]@{
        'motd' = "Harness $($World.name)"
        'server-ip' = '127.0.0.1'
        'server-port' = $World.port
        'online-mode' = 'false'
        'enforce-secure-profile' = 'false'
        'enable-rcon' = 'false'
        'enable-query' = 'false'
        'gamemode' = 'survival'
        'view-distance' = 6
        'simulation-distance' = 4
        'max-players' = 20
    }
    if ($import) {
        $old = ConvertFrom-StringData (Get-Content -LiteralPath "$import/server.properties" -Raw)
        foreach ($key in 'level-seed','level-type','generator-settings','generate-structures','difficulty','white-list') {
            if ($old.ContainsKey($key)) { $properties[$key] = $old[$key] }
        }
    }
    Save-Text "$folder/server.properties" @($properties.GetEnumerator() | ForEach-Object { "$($_.Key)=$($_.Value)" })
    Save-Text "$folder/config/loom.properties" @('worker-threads=all','parallel-region-ticking=true')
    Save-Text "$folder/config/harness.properties" @("id=$($World.name)", "port=$($World.control)", "secret=$($World.secret)")
    Protect "$folder/config/harness.properties"
    $statePath = "$Root/state/checkpoints".Replace('\','/')
    Save-Text "$folder/config/harness-state.properties" @('group=survival','fields=inventory,equipment,experience,position',"directory=$statePath")
}

function Address($Port) { "127.0.0.1:$Port" }

function Install-Site($Site, $Worlds, [string]$Namespace) {
    $folder = "$Root/proxies/$($Site.name)"
    $addon = "$folder/addons/region"
    [void][IO.Directory]::CreateDirectory("$folder/logs")
    Copy-Tree "$PSScriptRoot/../../examples/regional-cluster/region.ts" "$addon/index.ts"
    $label = $Site.name.ToUpperInvariant()
    $lang = @{
        'region.active' = "<gold>$label proxy</gold> <dark_gray>·</dark_gray> <gray>World</gray> <aqua><server></aqua>"
        'region.help' = 'Show your proxy region and Loom world'
    }
    Save-Text "$addon/lang/en_us.json" @($lang | ConvertTo-Json)
    $lines = @(
        ('listen = "{0}"' -f (Address $Site.game)),
        ('admin_listen = "{0}"' -f (Address $Site.admin)),
        'experimental_protocols = [768, 769, 770, 771, 772, 773, 774, 775, 776, 777, 778, 779]',
        'lobby = "hub"',
        'offline_fixture = false'
    )
    foreach ($world in $Worlds) {
        $lines += '', "[servers.$($world.name)]", ('address = "{0}"' -f (Address $world.port)),
            ('control = "{0}"' -f (Address $world.control)), ('secret = "{0}"' -f $world.secret)
    }
    $lines += '', '[cluster]', ('id = "{0}"' -f [guid]::NewGuid()),
        ('address = "{0}"' -f (Address $Site.coordinator)), ('postgres_namespace = "{0}"' -f $Namespace),
        ('replacement = "{0}"' -f (Address $Site.entry.port)), '', '[cluster.gateway]',
        ('listen = "{0}"' -f (Address $Site.gateway.port)),
        ('proxies = [{{game = "{0}", admin = "{1}"}}]' -f (Address $Site.game), (Address $Site.admin))
    Save-Text "$folder/harness.toml" $lines
    Protect "$folder/harness.toml"
}

$sites = @(
    @{name='eu'; entry=@{host='127.0.0.1';port=25800}; gateway=@{host='127.0.0.1';port=25822}; game=25820; coordinator=25821; admin=25825},
    @{name='us'; entry=@{host='127.0.0.1';port=25801}; gateway=@{host='127.0.0.1';port=25827}; game=25823; coordinator=25824; admin=25826}
)
$worlds = @(
    @{name='hub';port=25831;control=25841;secret=(New-Secret)},
    @{name='survival';port=25832;control=25842;secret=(New-Secret)}
)
$namespace = 'mc-regional-' + [guid]::NewGuid().ToString('N')
Copy-Tree $Harness "$Root/bin/harness.exe"
if ((Get-FileHash -LiteralPath $Harness).Hash -ne (Get-FileHash -LiteralPath "$Root/bin/harness.exe").Hash) {
    throw 'Installed Harness hash mismatch'
}
foreach ($file in 'edge.cjs','runtime.cjs','cluster.cjs') { Copy-Tree "$PSScriptRoot/regional/$file" "$Root/runtime/$file" }
foreach ($file in 'Start.ps1','Start.cmd','Stop.ps1','README.md') { Copy-Tree "$PSScriptRoot/regional/$file" "$Root/$file" }
foreach ($world in $worlds) { Install-World $world }
foreach ($site in $sites) { Install-Site $site $worlds $namespace }
$config = @{ java=$Java; node=$node; postgresBin=$PostgresBin; postgresPort=55442; sites=$sites; worlds=$worlds }
$secrets = @{ admin=(New-Secret); cluster=(New-Secret); postgres=(New-Secret) }
Save-Text "$Root/cluster.json" @($config | ConvertTo-Json -Depth 5)
Save-Text "$Root/state/credentials.json" @($secrets | ConvertTo-Json)
Protect "$Root/cluster.json"
Protect "$Root/state/credentials.json"
[void][IO.Directory]::CreateDirectory("$Root/postgres")
if ($CheckpointImport) { Copy-Tree $CheckpointImport "$Root/state/checkpoints" }
Write-Output "Installed Harness and Loom at $Root"
