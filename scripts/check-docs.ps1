# Documentation gate (issue #41): relative links and anchors in the documentation tree, then
# spelling with `typos` and the committed `typos.toml`.
#
# Checked files: docs/**/*.md, README.md, CONTRIBUTING.md and AGENTS.md. A link destination is
# resolved relative to the file that holds it; a `#fragment` must match a GitHub heading slug
# of the target note. Absolute URLs (http, https, mailto...) are ignored: the checker runs
# without network access.
#
# Existence is checked against the tracked tree (`git ls-files`), case-sensitively, so a link
# that works on Windows and breaks on Linux CI fails here. Paths ignored by git (the `tools/`
# checkouts) are listed in `$LinkBaseline` with their reason.
#
# Usage:
#   pwsh ./scripts/check-docs.ps1
#   pwsh ./scripts/check-docs.ps1 -Repo C:\path\to\checkout
#
# Exits 1 on a broken link or anchor, printing `path:line: message`; an installed `typos` then
# reports its own `path:line:col`. Without `typos` the spelling step is skipped with a warning
# (CI installs the pinned version, so the gate is enforced there).
param(
    [string] $Repo = (Split-Path -Parent $PSScriptRoot)
)
$ErrorActionPreference = 'Stop'

$Repo = (Resolve-Path -LiteralPath $Repo).Path
$DocRoot = Join-Path $Repo 'docs'
if (-not (Test-Path -LiteralPath $DocRoot -PathType Container)) {
    throw "documentation directory not found: $DocRoot"
}

# A link target missing from a checkout on purpose: ignored tool checkouts live outside
# `git ls-files`, so the link cannot resolve in CI and must not fail the gate. Key: path
# relative to the repository root, `/` separators. Value: the reason, printed in the report.
$LinkBaseline = [ordered]@{
    'tools/dq9recompiled/.recomp.json'                = 'git-ignored DQ9Recompiled checkout (docs/re/dq9recompiled.md)'
    'tools/dqix-decomp/include/Graphics/TextureArena.h' = 'git-ignored dqix-decomp checkout (docs/re/stb-natives.md)'
    'tools/dqix-decomp/src/World/Object3D.cpp'        = 'git-ignored dqix-decomp checkout (docs/re/stb-natives.md)'
}

$Problems = [System.Collections.Generic.List[string]]::new()

# Tracked and new-unignored files, plus their parent directories: a link to `app/` resolves.
$Index = [System.Collections.Generic.HashSet[string]]::new([System.StringComparer]::Ordinal)
$Tracked = @(& git -C $Repo -c core.quotepath=false ls-files --cached --others --exclude-standard)
if ($LASTEXITCODE -ne 0) { throw 'git ls-files failed' }
foreach ($rel in $Tracked) {
    $rel = "$rel".Trim()
    if (-not $rel) { continue }
    [void]$Index.Add($rel.Replace('\', '/'))
    $dir = Split-Path -Parent $rel
    while ($dir -and $dir -ne '.' -and $dir -ne '/') {
        [void]$Index.Add($dir.Replace('\', '/'))
        $dir = Split-Path -Parent $dir
    }
}

$DocFiles = [System.Collections.Generic.List[string]]::new()
Get-ChildItem -LiteralPath $DocRoot -Recurse -File -Filter '*.md' |
    Sort-Object FullName | ForEach-Object { [void]$DocFiles.Add($_.FullName) }
foreach ($rootFile in @('README.md', 'CONTRIBUTING.md', 'AGENTS.md')) {
    [void]$DocFiles.Add((Join-Path $Repo $rootFile))
}

# GitHub heading slug: inline markup is removed, other punctuation dropped, spaces to hyphens.
function Get-HeadingSlug([string] $text) {
    $t = $text
    $t = [regex]::Replace($t, '!\[[^\]]*\]\([^)]*\)', '')
    $t = [regex]::Replace($t, '\[([^\]]*)\]\([^)]*\)', '$1')
    $t = [regex]::Replace($t, '`([^`]*)`', '$1')
    $t = [regex]::Replace($t, '<[^>]+>', '')
    $t = $t.ToLowerInvariant()
    $t = [regex]::Replace($t, '[^\p{L}\p{N}\s_-]', '')
    return (($t -replace '\s', '-').Trim())
}

# Anchors a note defines: its ATX headings, with GitHub's `-1`, `-2` suffix on duplicates.
function Get-Anchors([string] $path) {
    $anchors = [System.Collections.Generic.HashSet[string]]::new([System.StringComparer]::Ordinal)
    $counts = @{}
    $fence = $null
    foreach ($line in [System.IO.File]::ReadAllLines($path)) {
        if ($line -match '^\s{0,3}(`{3,}|~{3,})') {
            if ($null -eq $fence) { $fence = $matches[1][0] }
            elseif ($matches[1][0] -eq $fence) { $fence = $null }
            continue
        }
        if ($null -ne $fence) { continue }
        if ($line -match '^\s{0,3}#{1,6}\s+(.*?)\s*#*\s*$') {
            $slug = Get-HeadingSlug $matches[1]
            if (-not $slug) { continue }
            $seen = if ($counts.ContainsKey($slug)) { $counts[$slug] } else { 0 }
            $counts[$slug] = $seen + 1
            if ($seen -gt 0) { $slug = "$slug-$seen" }
            [void]$anchors.Add($slug)
        }
    }
    return $anchors
}

$AnchorCache = @{}

# Destination after `](`: `<...>` or a run with balanced parentheses, ended by whitespace
# (a title follows) or the closing `)`.
function Read-LinkDestination([string] $line, [int] $start) {
    $i = $start
    while ($i -lt $line.Length -and $line[$i] -eq ' ') { $i++ }
    if ($i -ge $line.Length) { return $null }
    $dest = [System.Text.StringBuilder]::new()
    if ($line[$i] -eq '<') {
        $i++
        while ($i -lt $line.Length -and $line[$i] -ne '>') {
            [void]$dest.Append($line[$i])
            $i++
        }
        if ($i -ge $line.Length) { return $null }
        return $dest.ToString()
    }
    $depth = 0
    while ($i -lt $line.Length) {
        $c = $line[$i]
        if ([char]::IsWhiteSpace($c) -and $depth -eq 0) { break }
        if ($c -eq '(') { $depth++ }
        elseif ($c -eq ')') {
            if ($depth -eq 0) { break }
            $depth--
        }
        [void]$dest.Append($c)
        $i++
    }
    return $dest.ToString()
}

function Test-Link([string] $file, [int] $lineNumber, [string] $destination, [string] $seen) {
    if (-not $destination) { return }
    $destination = $destination.Trim()
    if (-not $destination) { return }
    # External targets: not checked (no network in CI); `//host` is protocol-relative too.
    if ($destination -match '^[A-Za-z][A-Za-z0-9+.-]*:' -or $destination.StartsWith('//')) { return }

    $target = $destination
    $fragment = ''
    $hash = $target.IndexOf('#')
    if ($hash -ge 0) {
        $fragment = $target.Substring($hash + 1)
        $target = $target.Substring(0, $hash)
    }
    $query = $target.IndexOf('?')
    if ($query -ge 0) { $target = $target.Substring(0, $query) }
    try { $target = [System.Uri]::UnescapeDataString($target) } catch { }
    try { $fragment = [System.Uri]::UnescapeDataString($fragment) } catch { }

    $rel = $null
    if (-not $target) {
        $rel = $file.Substring($Repo.Length).TrimStart('\', '/').Replace('\', '/')
    } else {
        if ($target.StartsWith('/')) {
            $absolute = [System.IO.Path]::GetFullPath((Join-Path $Repo $target.TrimStart('/')))
        } else {
            $absolute = [System.IO.Path]::GetFullPath((Join-Path (Split-Path -Parent $file) $target))
        }
        if ($absolute.Length -le $Repo.Length -or -not $absolute.StartsWith($Repo, [System.StringComparison]::OrdinalIgnoreCase)) {
            $Problems.Add("${seen}: link target is outside the repository: $destination")
            return
        }
        $rel = $absolute.Substring($Repo.Length).TrimStart('\', '/').Replace('\', '/').TrimEnd('/')
        if (-not $Index.Contains($rel)) {
            if ($LinkBaseline.Contains($rel)) {
                $BaselineHits.Add($rel) | Out-Null
            } else {
                $Problems.Add("${seen}: missing link target '$rel'")
            }
            return
        }
    }
    if (-not $fragment) { return }
    if ($fragment -and $rel.ToLowerInvariant().EndsWith('.md')) {
        $relFile = Join-Path $Repo ($rel.Replace('/', [System.IO.Path]::DirectorySeparatorChar))
        if (-not $AnchorCache.ContainsKey($relFile)) { $AnchorCache[$relFile] = Get-Anchors $relFile }
        if (-not $AnchorCache[$relFile].Contains($fragment)) {
            $Problems.Add("${seen}: missing anchor '#$fragment' in $rel")
        }
    }
}

$BaselineHits = [System.Collections.Generic.HashSet[string]]::new([System.StringComparer]::Ordinal)

foreach ($file in $DocFiles) {
    if (-not (Test-Path -LiteralPath $file -PathType Leaf)) {
        $Problems.Add("${file}: checked file is missing")
        continue
    }
    $seenBase = $file.Substring($Repo.Length).TrimStart('\', '/').Replace('\', '/')
    $fence = $null
    $inComment = $false
    $lineNumber = 0
    foreach ($rawLine in [System.IO.File]::ReadAllLines($file)) {
        $lineNumber++
        $line = $rawLine

        # Fenced code blocks and HTML comments are not rendered as links.
        if ($line -match '^\s{0,3}(`{3,}|~{3,})') {
            if ($null -eq $fence) { $fence = $matches[1][0] }
            elseif ($matches[1][0] -eq $fence) { $fence = $null }
            continue
        }
        if ($null -ne $fence) { continue }
        while ($true) {
            if ($inComment) {
                $end = $line.IndexOf('-->')
                if ($end -lt 0) { $line = ''; break }
                $line = $line.Substring($end + 3)
                $inComment = $false
            } else {
                $start = $line.IndexOf('<!--')
                if ($start -lt 0) { break }
                $end = $line.IndexOf('-->', $start + 4)
                if ($end -lt 0) { $line = $line.Substring(0, $start); $inComment = $true; break }
                $line = $line.Substring(0, $start) + $line.Substring($end + 3)
            }
        }

        # Inline code spans hold literal text, never links.
        $line = [regex]::Replace($line, '(`+)([^`]*?)\1', '')
        $seen = "${seenBase}:$lineNumber"

        # Inline links and images: [text](destination), ![alt](destination).
        foreach ($match in [regex]::Matches($line, '!?\[(?:\\.|[^\[\]])*\]\(')) {
            $dest = Read-LinkDestination $line ($match.Index + $match.Length)
            Test-Link $file $lineNumber $dest $seen
        }
        # Reference definitions at the start of a line: [label]: destination.
        if ($line -match '^\s{0,3}\[[^\]]+\]:\s*(\S+)') {
            Test-Link $file $lineNumber $matches[1] $seen
        }
        # HTML attributes used by the docs: <img src="...">, <a href="...">.
        foreach ($match in [regex]::Matches($line, '\b(?:href|src)\s*=\s*"([^"]*)"')) {
            Test-Link $file $lineNumber $match.Groups[1].Value $seen
        }
    }
}

$relativeFiles = [System.Collections.Generic.List[string]]::new()
foreach ($file in $DocFiles) {
    [void]$relativeFiles.Add($file.Substring($Repo.Length).TrimStart('\', '/').Replace('\', '/'))
}

$failed = $false
if ($Problems.Count -gt 0) {
    foreach ($problem in $Problems) { Write-Output $problem }
    Write-Output "docs: $($Problems.Count) broken link(s) or anchor(s)"
    $failed = $true
} else {
    Write-Output "docs: links and anchors OK in $($relativeFiles.Count) files"
}
if ($BaselineHits.Count -gt 0) {
    foreach ($entry in $LinkBaseline.Keys) {
        if ($BaselineHits.Contains($entry)) { Write-Output "docs: baseline: $entry -- $($LinkBaseline[$entry])" }
    }
}

# Spelling: `typos` with the committed configuration. Pinned and installed by the CI `docs`
# job; a developer machine may lack it, in which case only the link check runs.
$typos = Get-Command typos -ErrorAction SilentlyContinue
if ($null -eq $typos) {
    Write-Warning 'typos not found: spelling check skipped (install typos-cli to run it locally)'
    if ($failed) { exit 1 }
    exit 0
}
Push-Location -LiteralPath $Repo
try {
    & $typos.Source --config (Join-Path $Repo 'typos.toml') @relativeFiles
    $typosExit = $LASTEXITCODE
} finally {
    Pop-Location
}
if ($typosExit -ne 0) {
    Write-Output "docs: typos failed (exit $typosExit)"
    exit 1
}
if ($failed) { exit 1 }
Write-Output 'docs: spelling OK'
exit 0
