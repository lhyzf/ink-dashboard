#requires -Version 7.0
[CmdletBinding()]
param(
    [ValidateSet('ARM64','x64')]
    [string] $Architecture,
    [switch] $Offline
)

$ErrorActionPreference = 'Stop'
$hostTarget = (rustc -vV | Select-String '^host: (.+)').Matches.Groups[1].Value
$targets = @{ ARM64 = 'aarch64-pc-windows-msvc'; x64 = 'x86_64-pc-windows-msvc' }
if (!$Architecture) {
    $Architecture = $targets.Keys | Where-Object { $targets[$_] -eq $hostTarget }
    if (!$Architecture) { throw "Specify -Architecture ARM64 or x64 for $hostTarget" }
}
& "$PSScriptRoot/package.ps1" -Platform "Windows-$Architecture" -Offline:$Offline
