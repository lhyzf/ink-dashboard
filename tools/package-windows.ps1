#requires -Version 7.0
[CmdletBinding()]
param(
    [ValidateSet('ARM64','x64')]
    [string] $Architecture,
    [switch] $Offline
)

$ErrorActionPreference = 'Stop'
$project = Split-Path -Parent $PSScriptRoot
$hostTarget = (rustc -vV | Select-String '^host: (.+)').Matches.Groups[1].Value
$targets = @{ ARM64 = 'aarch64-pc-windows-msvc'; x64 = 'x86_64-pc-windows-msvc' }
if (!$Architecture) {
    $Architecture = $targets.Keys | Where-Object { $targets[$_] -eq $hostTarget }
    if (!$Architecture) { throw "Specify -Architecture ARM64 or x64 for $hostTarget" }
}
$target = $targets[$Architecture]
$metadata = & "$PSScriptRoot/check-dependencies.ps1" -Target $target -Offline:$Offline -PassThru
$arguments = @('build', '--manifest-path', (Join-Path $project 'Cargo.toml'), '--workspace', '--locked', '--release')
# Link the Visual C++ runtime into the portable binaries. Keep host build tools unchanged.
$arguments += @('--target', $target, '--config', "target.$target.rustflags=['-C','target-feature=+crt-static']")
$output = Join-Path $metadata.target_directory $target
if ($Offline) { $arguments += '--offline' }
cargo @arguments
if ($LASTEXITCODE -ne 0) { throw "Build failed for $target" }

function Add-ArchiveFile($Archive, $Path, $Name) {
    [void] [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($Archive, $Path, $Name)
}

function Add-ArchiveText($Archive, $Name, $Text) {
    $writer = [System.IO.StreamWriter]::new($Archive.CreateEntry($Name).Open())
    try { $writer.Write($Text) } finally { $writer.Dispose() }
}

$dist = [System.IO.Directory]::CreateDirectory((Join-Path $project 'dist'))
$file = Join-Path $dist.FullName "Ink-Dashboard-Windows-$Architecture.zip"
$temp = Join-Path $dist.FullName ([System.IO.Path]::GetRandomFileName())
$archive = [System.IO.Compression.ZipFile]::Open($temp, 'Create')
try {
    foreach ($exe in 'ink-dashboard.exe', 'ink-collector.exe') {
        Add-ArchiveFile $archive (Join-Path $output 'release' $exe) $exe
    }
    foreach ($name in 'LICENSE', 'README.md') {
        Add-ArchiveFile $archive (Join-Path $project $name) $name
    }

    # Include notices and declared license identifiers, even if the crate omits the text files.
    $credits = [System.Text.StringBuilder]::new()
    [void] $credits.AppendLine("Cargo dependencies for $target, including build and test dependencies.")
    foreach ($crate in $metadata.packages) {
        if (!$crate.source) { continue }
        $id = "$($crate.name)-$($crate.version)"
        [void] $credits.AppendLine().AppendLine("$id    $($crate.license)")
        [void] $credits.AppendLine("https://crates.io/crates/$($crate.name)/$($crate.version)")
        if ($crate.repository) { [void] $credits.AppendLine($crate.repository) }
        if ($crate.authors) { [void] $credits.AppendLine($crate.authors -join ', ') }
        $folder = Split-Path -Parent $crate.manifest_path
        foreach ($notice in Get-ChildItem -LiteralPath $folder -File) {
            if ($notice.Name -match '^(LICEN[CS]E|COPYING|NOTICE|UNLICENSE|COPYRIGHT)([_.-]|$)') {
                Add-ArchiveFile $archive $notice.FullName "licenses/$id/$($notice.Name)"
            }
        }
    }
    Add-ArchiveText $archive 'THIRD-PARTY.txt' $credits.ToString()
} finally {
    $archive.Dispose()
}
[System.IO.File]::Move($temp, $file, $true)
Get-FileHash -LiteralPath $file -Algorithm SHA256
