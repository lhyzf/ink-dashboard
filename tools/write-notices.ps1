#requires -Version 7.0
[CmdletBinding()]
param(
    [Parameter(Mandatory)] [object[]] $Packages,
    [Parameter(Mandatory)] [AllowEmptyString()] [string[]] $Tree,
    [Parameter(Mandatory)] [string] $Path
)

$ErrorActionPreference = 'Stop'
$utf8 = [Text.UTF8Encoding]::new($false, $true)
$supplements = Import-PowerShellDataFile "$PSScriptRoot/notices/supplements.psd1"

# check-dependencies.ps1 restricts external packages to the crates.io registry.
# Match Cargo's "{p}" output by name AND version, ignoring paths and repeat markers.
$byName = @{}
foreach ($crate in $Packages) {
    $byName["$($crate.name) v$($crate.version)"] = $crate
}
$selected = [Collections.Generic.SortedSet[string]]::new([StringComparer]::Ordinal)
foreach ($line in $Tree) {
    if (!$line.Trim()) { continue }
    if ($line -notmatch '^(\S+ v\S+)(?:\s|$)' -or !$byName.ContainsKey($Matches[1])) {
        throw "Unrecognized cargo tree entry: $line"
    }
    if ($byName[$Matches[1]].source) { [void] $selected.Add($Matches[1]) }
}
if (!$selected.Count) { throw 'No external release dependencies found' }

# AccessKit's LICENSE-MIT contains only the shared permission and warranty text.
$mit = [IO.File]::ReadAllText("$PSScriptRoot/notices/LICENSE-MIT", $utf8).Replace("`r`n", "`n").TrimEnd()
$mitKey = $mit -creplace '\s+', ' '
$index = [Collections.Generic.List[string]]::new()
$texts = [Collections.Generic.List[string]]::new()
$numbers = [Collections.Generic.Dictionary[string,int]]::new([StringComparer]::Ordinal)

function Add-Notice([string] $Name, [string] $Text) {
    $Text = $Text.Replace("`r`n", "`n").TrimEnd()
    if (!$Text) { throw "Empty notice in $id ($Name)" }

    # Only split a standard MIT body when it matches in full. Keep every prefix
    # with its own package and preserve modified licenses as separate texts.
    $credits = @()
    $start = $Text.IndexOf('Permission is hereby granted,', [StringComparison]::Ordinal)
    if ($start -gt 0 -and ($Text.Substring($start) -creplace '\s+', ' ') -ceq $mitKey) {
        $prefix = $Text.Substring(0, $start).TrimEnd() -split '\n+'
        if (!($prefix -notmatch '^((The )?MIT License( \(MIT\))?|Copyright .+|All rights reserved\.)$')) {
            $credits = $prefix
            $Text = $mit
        }
    }

    # Compare case-sensitively, ignoring differences in indentation and wrapping.
    $key = $Text.TrimStart() -creplace '\s+', ' '
    if (!$numbers.ContainsKey($key)) {
        $texts.Add($Text)
        $numbers.Add($key, $texts.Count)
    }
    $index.Add("  $Name [$($numbers[$key])]")
    foreach ($line in $credits) { $index.Add("    $line") }
}

$index.Add('THIRD-PARTY NOTICES')
$index.Add('Ink Dashboard and Ink Collector | Release dependencies')
$index.Add('Numbers in brackets refer to the license and notice texts below.')
foreach ($id in $selected) {
    $crate = $byName[$id]
    $index.Add('')
    $index.Add("$id    $($crate.license)")
    if ($crate.authors) { $index.Add("  Authors: $($crate.authors -join ', ')") }
    if ($crate.repository) { $index.Add("  Repository: $($crate.repository)") }
    $index.Add("  Source: https://crates.io/api/v1/crates/$($crate.name)/$($crate.version)/download")

    $dir = Split-Path -Parent $crate.manifest_path
    $files = [Collections.Generic.SortedSet[string]]::new([StringComparer]::Ordinal)
    foreach ($file in [IO.Directory]::EnumerateFiles($dir, '*', [IO.SearchOption]::AllDirectories)) {
        $name = [IO.Path]::GetFileName($file)
        if ($name -notmatch '^(LICEN[CS]E|COPYING|UNLICENSE|NOTICE|COPYRIGHT|AUTHORS)([_.-]|$)' -or $name -match '\.rs$') { continue }
        $relative = [IO.Path]::GetRelativePath($dir, $file).Replace('\', '/')
        if (!$relative.Contains('/') -or $relative -match '^(src|third[-_]party|vendor|licenses|notices)/') {
            [void] $files.Add($relative)
        }
    }
    if (!($files -match '^(LICEN[CS]E|COPYING|UNLICENSE)([_.-]|$)')) {
        $mitLicenses = 'MIT', 'MIT OR Apache-2.0', 'MIT/Apache-2.0', 'Zlib OR Apache-2.0 OR MIT'
        if (!$supplements.MIT.ContainsKey($id) -or $crate.license -notin $mitLicenses) {
            throw "Missing license for $id. Review the upstream text and update tools/notices/supplements.psd1."
        }
        foreach ($line in $supplements.MIT[$id]) { $index.Add("  $line") }
        Add-Notice 'MIT' $mit
    }
    foreach ($file in $files) {
        Add-Notice $file ([IO.File]::ReadAllText((Join-Path $dir $file), $utf8))
    }
    if ($supplements.Chromium.ContainsKey($crate.name)) {
        if ($crate.version -ne $supplements.Chromium[$crate.name]) {
            throw "Review the Chromium notice for $id in tools/notices/supplements.psd1"
        }
        Add-Notice 'LICENSE.chromium' ([IO.File]::ReadAllText("$PSScriptRoot/notices/LICENSE.chromium", $utf8))
    }
}

$index.Add('')
$index.Add('LICENSE AND NOTICE TEXTS')
for ($i = 0; $i -lt $texts.Count; $i++) {
    $index.Add('')
    $index.Add("[$($i + 1)]")
    $index.Add($texts[$i])
}
[IO.File]::WriteAllText($Path, ($index -join "`n") + "`n", $utf8)
Write-Host "Included $($selected.Count) release dependencies and $($texts.Count) distinct texts in $(Split-Path -Leaf $Path)"
