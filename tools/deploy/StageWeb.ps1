param([string]$Source, [string]$Destination, [string]$Config, [string]$Owner, [int]$Port, [switch]$Refresh)
$ErrorActionPreference = 'Stop'
if ($Owner -notmatch '^[a-z][a-z0-9_-]{0,63}$' -or $Port -lt 1 -or $Port -gt 65535) {
  throw 'Invalid web addon name or port.'
}
$project = Join-Path $Source $Owner
$web = Join-Path $Destination 'web'
if (!(Test-Path -LiteralPath "$project/web/bun.lock" -PathType Leaf)) { throw 'Expected a locked web project.' }
[void][IO.Directory]::CreateDirectory($web)
foreach ($folder in 'src','lang','web/src','web/public','web/tests') {
  if (Test-Path -LiteralPath "$project/$folder") {
    Copy-Item -LiteralPath "$project/$folder" -Destination "$Destination/$folder" -Recurse
  }
}
foreach ($folder in '.', 'web') {
  foreach ($file in Get-ChildItem -LiteralPath "$project/$folder" -File) {
    if ($file.Extension -in '.ts','.js','.mjs','.html','.json','.lock','.md') {
      Copy-Item -LiteralPath $file.FullName -Destination "$Destination/$folder/$($file.Name)"
    }
  }
}
Push-Location -LiteralPath $web
try {
  & bun install --frozen-lockfile
  if ($LASTEXITCODE -ne 0) { throw 'Web dependency installation failed.' }
  & bun run check
  if ($LASTEXITCODE -ne 0) { throw 'Web stack checks failed.' }
} finally {
  Pop-Location
}
$text = [IO.File]::ReadAllText($Config)
if ($Refresh) {
  if ($text -notmatch "(?m)^\s*\[web\.apps\.$Owner\]") { throw "Missing configuration for $Owner." }
  return
}
if ($text -match "(?m)^\s*\[web\.apps\.$Owner\]") { throw 'Web addon already configured.' }
$text += "`n[web.apps.$Owner]`nport = $Port`ndevelopment = false`nnetwork = true`npreview = true`n"
[IO.File]::WriteAllText($Config, $text, [Text.UTF8Encoding]::new($false))
