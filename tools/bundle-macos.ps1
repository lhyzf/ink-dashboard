#requires -Version 7.0
# Called by package.ps1 with a fresh staging directory and the checked Cargo metadata.
[CmdletBinding()]
param(
    [Parameter(Mandatory)] [string] $Output,
    [Parameter(Mandatory)] [string] $Stage,
    [Parameter(Mandatory)] [string] $Archive,
    [Parameter(Mandatory)] [ValidatePattern('^\d+\.\d+\.\d+$')] [string] $Version,
    [Parameter(Mandatory)] [ValidatePattern('^\d+\.\d+$')] [string] $MinimumOS
)

$ErrorActionPreference = 'Stop'
if (!$IsMacOS) { throw 'This packaging step requires macOS.' }
function Invoke-BundleTool([string] $Tool) {
    & $Tool @args
    if ($LASTEXITCODE -ne 0) { throw "$Tool failed with exit code $LASTEXITCODE" }
}

$assets = Join-Path (Split-Path -Parent $PSScriptRoot) 'assets'
$bundle = 'Ink Dashboard.app'
$executable = "$bundle/Contents/MacOS/ink-dashboard"
$app = Join-Path $Stage $bundle
$plist = Join-Path $app 'Contents/Info.plist'
$dashboard = Join-Path $Stage $executable
$collector = Join-Path $Stage 'ink-collector'
[void] [IO.Directory]::CreateDirectory((Split-Path -Parent $dashboard))
[void] [IO.Directory]::CreateDirectory((Join-Path $app 'Contents/Resources'))
[IO.File]::Copy((Join-Path $Output 'ink-dashboard'), $dashboard)
[IO.File]::Copy((Join-Path $Output 'ink-collector'), $collector)
[IO.File]::Copy((Join-Path $assets 'icon.icns'), (Join-Path $app 'Contents/Resources/icon.icns'))
$template = [IO.File]::ReadAllText((Join-Path $assets 'Info.plist'))
[IO.File]::WriteAllText($plist, $template.Replace('@VERSION@', $Version).Replace('@MIN_MACOS@', $MinimumOS))
Invoke-BundleTool /usr/bin/plutil -lint $plist
Invoke-BundleTool /bin/chmod 755 $dashboard $collector

# Ad-hoc signatures require no private keys. No Developer ID or notarization is implied.
Invoke-BundleTool /usr/bin/codesign --force --sign - --timestamp=none $collector
Invoke-BundleTool /usr/bin/codesign --force --sign - --timestamp=none $app
Invoke-BundleTool /usr/bin/ditto -c -k --norsrc $Stage $Archive

# Check what users will actually unpack, including executable bits and the sealed resources.
$check = Join-Path (Split-Path -Parent $Archive) 'unpacked'
Invoke-BundleTool /usr/bin/ditto -x -k $Archive $check
foreach ($name in $executable, 'ink-collector') {
    $path = Join-Path $check $name
    Invoke-BundleTool /bin/test -x $path
    Invoke-BundleTool /usr/bin/lipo $path -verify_arch arm64
}
Invoke-BundleTool /usr/bin/codesign --verify --strict (Join-Path $check $bundle)
Invoke-BundleTool /usr/bin/codesign --verify --strict (Join-Path $check 'ink-collector')
