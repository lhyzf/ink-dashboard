#requires -Version 7.0
[CmdletBinding()]
param(
    [Parameter(Mandatory)]
    [ValidateSet('Windows-x64', 'Windows-ARM64', 'macOS-ARM64')]
    [string] $Platform,
    [switch] $RunTests,
    [switch] $Offline
)

$ErrorActionPreference = 'Stop'
$project = Split-Path -Parent $PSScriptRoot
$targets = @{
    'Windows-x64'   = 'x86_64-pc-windows-msvc'
    'Windows-ARM64' = 'aarch64-pc-windows-msvc'
    'macOS-ARM64'   = 'aarch64-apple-darwin'
}
$target = $targets[$Platform]
$mac = $Platform -eq 'macOS-ARM64'
if ($mac -and !$IsMacOS) { throw 'The Apple Silicon package requires macOS and Xcode.' }

$metadata = & "$PSScriptRoot/check-dependencies.ps1" -Target $target -Offline:$Offline -PassThru
$arguments = @('--manifest-path', (Join-Path $project 'Cargo.toml'), '--workspace', '--locked', '--release', '--target', $target)
if ($Offline) { $arguments += '--offline' }
if (!$mac) {
    # Link the Visual C++ runtime into the portable binaries. Keep host build tools unchanged.
    $arguments += @('--config', "target.$target.rustflags=['-C','target-feature=+crt-static']")
}
# Match GPUI's Metal shaders without changing the caller's deployment target.
$minimumMacOS = '12.0'
$oldTarget = $env:MACOSX_DEPLOYMENT_TARGET
try {
    if ($mac) { $env:MACOSX_DEPLOYMENT_TARGET = $minimumMacOS }
    if ($RunTests) {
        cargo test @arguments
        if ($LASTEXITCODE -ne 0) { throw "Tests failed for $target" }
    }
    cargo build @arguments
    if ($LASTEXITCODE -ne 0) { throw "Build failed for $target" }
} finally {
    if ($mac) { $env:MACOSX_DEPLOYMENT_TARGET = $oldTarget }
}

$output = Join-Path $metadata.target_directory $target 'release'
$dist = [IO.Directory]::CreateDirectory((Join-Path $project 'dist')).FullName
$file = Join-Path $dist "Ink-Dashboard-$Platform.zip"
# Each build owns a fresh staging directory. Never archive the user's dist directory.
$work = New-Item -ItemType Directory -Path (Join-Path $dist ([IO.Path]::GetRandomFileName()))
try {
    $stage = [IO.Directory]::CreateDirectory((Join-Path $work.FullName 'package')).FullName
    $archive = Join-Path $work.FullName 'package.zip'
    foreach ($name in 'LICENSE', 'README.md') {
        [IO.File]::Copy((Join-Path $project $name), (Join-Path $stage $name))
    }

    # Include notices and declared license identifiers, even if the crate omits the text files.
    $credits = [Text.StringBuilder]::new()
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
                $dest = [IO.Directory]::CreateDirectory((Join-Path $stage 'licenses' $id))
                [IO.File]::Copy($notice.FullName, (Join-Path $dest.FullName $notice.Name))
            }
        }
    }
    [IO.File]::WriteAllText((Join-Path $stage 'THIRD-PARTY.txt'), $credits.ToString())

    if ($mac) {
        $app = $metadata.packages | Where-Object { $_.name -eq 'ink-dashboard' -and !$_.source }
        & "$PSScriptRoot/bundle-macos.ps1" -Output $output -Stage $stage -Archive $archive -Version $app.version -MinimumOS $minimumMacOS
    } else {
        foreach ($exe in 'ink-dashboard.exe', 'ink-collector.exe') {
            [IO.File]::Copy((Join-Path $output $exe), (Join-Path $stage $exe))
        }
        [IO.Compression.ZipFile]::CreateFromDirectory($stage, $archive)
    }
    [IO.File]::Move($archive, $file, $true)
} finally {
    if ($work.Parent.FullName -eq $dist -and !$work.LinkType) {
        [IO.Directory]::Delete($work.FullName, $true)
    }
}
Get-FileHash -LiteralPath $file -Algorithm SHA256
