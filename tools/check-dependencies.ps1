#requires -Version 7.0
# Check Cargo's resolved graph, not just direct dependencies.
[CmdletBinding()]
param(
    [string] $Target,
    [switch] $Offline,
    [switch] $PassThru
)

$ErrorActionPreference = 'Stop'
$project = Split-Path -Parent $PSScriptRoot
$arguments = @('metadata', '--manifest-path', (Join-Path $project 'Cargo.toml'), '--format-version', '1', '--locked')
if ($Offline) { $arguments += '--offline' }
if ($Target) {
    $arguments += @('--filter-platform', $Target)
} else {
    $arguments += '--all-features'
}

$metadata = cargo @arguments | ConvertFrom-Json -AsHashtable
if ($LASTEXITCODE -ne 0 -or !$metadata.packages) { throw 'cargo metadata failed' }

$external = 0
$gpui = 0
foreach ($package in $metadata.packages) {
    $label = "$($package.name) $($package.version)"
    if ($package.id -in $metadata.workspace_members) { continue }
    $external++
    if (!$package.license -or $package.license -match 'AGPL|Affero') {
        throw "Missing or disallowed license declaration on $label ($($package.license))"
    }
    if ($package.source -ne 'registry+https://github.com/rust-lang/crates.io-index') {
        throw "Review dependency outside crates.io: $label"
    }
    if ($package.name -match '^gpui($|[-_])') {
        if ($package.repository -ne 'https://github.com/zed-industries/gpui' -or $package.license -ne 'Apache-2.0') {
            throw "Review non-upstream GPUI dependency: $label"
        }
        $gpui++
    }
}

Write-Host "Checked $external external packages, including $gpui upstream GPUI packages. No AGPL declarations."
if ($PassThru) { $metadata }
