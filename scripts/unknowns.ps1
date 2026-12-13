# Inventory of the open questions of the reverse-engineering notes (issue #4).
#
# Every `[unknown]` and `[hypothesis]` marker of `docs/re/*.md` is an open question or a
# claim not yet checked against the ROM. This script lists them (file, line, marker) and
# prints the per-note and total counts; the curated index `docs/re/unknowns.md` gives each
# one a line of context and what would settle it.
#
# Usage:
#   pwsh ./scripts/unknowns.ps1
#   pwsh ./scripts/unknowns.ps1 -Check docs/re/unknowns.md
#
# `-Check` fails when the index drifts from the notes: a marker missing from the index or
# listed twice, a per-note count or the total that no longer matches, a row without a settle
# line, or a heading for a note that has no marker. The notes are the source of truth: the
# script only reads them and never rewrites the index.
param(
    [string] $Check = '',
    [string] $Repo = (Split-Path -Parent $PSScriptRoot)
)
$ErrorActionPreference = 'Stop'

$Repo = (Resolve-Path -LiteralPath $Repo).Path
$NotesDir = Join-Path $Repo 'docs/re'
if (-not (Test-Path -LiteralPath $NotesDir -PathType Container)) {
    throw "notes directory not found: $NotesDir"
}

# Case-insensitive: one note writes `[Hypothesis]`. The marker is the bracketed word alone;
# `[hypothesis, wiki]` or `[unknown: which function]` are prose, not markers.
$MarkerPattern = '\[(unknown|hypothesis)\]'

$Occurrences = [System.Collections.Generic.List[object]]::new()
# The index is the one file of docs/re/ that is not a note: it quotes every marker.
$Notes = Get-ChildItem -LiteralPath $NotesDir -File -Filter '*.md' |
    Where-Object { $_.Name -ne 'unknowns.md' } | Sort-Object Name
foreach ($note in $Notes) {
    $lineNumber = 0
    foreach ($line in [System.IO.File]::ReadAllLines($note.FullName)) {
        $lineNumber++
        foreach ($match in [regex]::Matches($line, $MarkerPattern, 'IgnoreCase')) {
            $Occurrences.Add([pscustomobject]@{
                File   = $note.Name
                Line   = $lineNumber
                Marker = $match.Groups[1].Value.ToLowerInvariant()
            })
        }
    }
}

$PerNote = [ordered]@{}
foreach ($group in ($Occurrences | Group-Object File)) {
    $PerNote[$group.Name] = $group.Count
}

function Write-Inventory {
    foreach ($occurrence in $Occurrences) {
        Write-Output ("docs/re/{0}:{1} [{2}]" -f $occurrence.File, $occurrence.Line, $occurrence.Marker)
    }
    Write-Output ''
    foreach ($name in $PerNote.Keys) {
        Write-Output ("{0} {1}" -f $name, $PerNote[$name])
    }
    $unknown = @($Occurrences | Where-Object { $_.Marker -eq 'unknown' }).Count
    $hypothesis = $Occurrences.Count - $unknown
    Write-Output ''
    Write-Output ("total {0} markers in {1} notes ({2} [unknown], {3} [hypothesis])" -f `
        $Occurrences.Count, $PerNote.Count, $unknown, $hypothesis)
}

if (-not $Check) {
    Write-Inventory
    exit 0
}

# ---- Index check ----------------------------------------------------------------------
$IndexPath = $Check
if (-not [System.IO.Path]::IsPathRooted($IndexPath)) {
    $IndexPath = Join-Path $Repo $IndexPath
}
if (-not (Test-Path -LiteralPath $IndexPath -PathType Leaf)) {
    throw "index not found: $IndexPath"
}
$IndexRel = $IndexPath.Substring($Repo.Length).TrimStart('\', '/').Replace('\', '/')

$Problems = [System.Collections.Generic.List[string]]::new()
$HeadingPattern = '^## \[([^\]]+)\]\(([^)]+)\) [^0-9]+ (\d+) markers?$'
$RowPattern = '^\| \[([A-Za-z0-9._-]+\.md):(\d+)\]\(([^)]+)\) \| `\[(unknown|hypothesis)\]` \| (.*?) \| (.+) \|$'
$TotalPattern = '^\*\*Total: (\d+) markers in (\d+) notes\.\*\*'

$IndexRows = [System.Collections.Generic.List[object]]::new()
$HeadingCounts = @{}
$TotalRows = $null
$TotalNotes = $null
$lineNumber = 0
foreach ($line in [System.IO.File]::ReadAllLines($IndexPath)) {
    $lineNumber++
    if ($line -match $HeadingPattern) {
        $name = $matches[1]
        $target = $matches[2]
        if ($HeadingCounts.ContainsKey($name)) {
            $Problems.Add("${IndexRel}:${lineNumber}: heading for '$name' appears twice")
        }
        $HeadingCounts[$name] = [int]$matches[3]
        continue
    }
    if ($line -match $RowPattern) {
        $file = $matches[1]
        $target = $matches[3]
        $marker = $matches[4].ToLowerInvariant()
        $settle = $matches[6].Trim()
        if ($target -ne $file) {
            $Problems.Add("${IndexRel}:${lineNumber}: row for '$file' links to '$target'")
        }
        if (-not $settle) {
            $Problems.Add("${IndexRel}:${lineNumber}: row '${file}:$($matches[2])' has no settle line")
        }
        $IndexRows.Add([pscustomobject]@{
            File   = $file
            Line   = [int]$matches[2]
            Marker = $marker
        })
        continue
    }
    if ($line -match $TotalPattern) {
        $TotalRows = [int]$matches[1]
        $TotalNotes = [int]$matches[2]
    }
}

function Get-Key([object] $row) { '{0}:{1}:{2}' -f $row.File, $row.Line, $row.Marker }
$noteKeys = [System.Collections.Generic.Dictionary[string, int]]::new()
foreach ($occurrence in $Occurrences) {
    $key = Get-Key $occurrence
    if (-not $noteKeys.ContainsKey($key)) { $noteKeys[$key] = 0 }
    $noteKeys[$key]++
}
$indexKeys = [System.Collections.Generic.Dictionary[string, int]]::new()
foreach ($row in $IndexRows) {
    $key = Get-Key $row
    if (-not $indexKeys.ContainsKey($key)) { $indexKeys[$key] = 0 }
    $indexKeys[$key]++
}
foreach ($key in $noteKeys.Keys) {
    $indexed = if ($indexKeys.ContainsKey($key)) { $indexKeys[$key] } else { 0 }
    if ($indexed -ne $noteKeys[$key]) {
        $Problems.Add("${IndexRel}: '${key}' appears $($noteKeys[$key]) time(s) in the notes, $indexed in the index")
    }
}
foreach ($key in $indexKeys.Keys) {
    if (-not $noteKeys.ContainsKey($key)) {
        $Problems.Add("${IndexRel}: '${key}' is in the index but not in the notes")
    }
}
foreach ($name in $HeadingCounts.Keys) {
    $rows = @($IndexRows | Where-Object { $_.File -eq $name }).Count
    if ($rows -ne $HeadingCounts[$name]) {
        $Problems.Add("${IndexRel}: heading '$name' says $($HeadingCounts[$name]) markers, $rows rows")
    }
    if (-not $PerNote.Contains($name)) {
        $Problems.Add("${IndexRel}: heading '$name' has no marker in the notes")
    }
}
foreach ($name in $PerNote.Keys) {
    if (-not $HeadingCounts.ContainsKey($name)) {
        $Problems.Add("${IndexRel}: no heading for '$name' ($($PerNote[$name]) markers)")
    }
}
if ($null -eq $TotalRows) {
    $Problems.Add("${IndexRel}: no '**Total: N markers in M notes.**' line")
} else {
    if ($TotalRows -ne $IndexRows.Count -or $TotalRows -ne $Occurrences.Count) {
        $Problems.Add("${IndexRel}: total says $TotalRows markers, the index has $($IndexRows.Count), the notes $($Occurrences.Count)")
    }
    if ($TotalNotes -ne $HeadingCounts.Count -or $TotalNotes -ne $PerNote.Count) {
        $Problems.Add("${IndexRel}: total says $TotalNotes notes, the index has $($HeadingCounts.Count), the notes $($PerNote.Count)")
    }
}

if ($Problems.Count -gt 0) {
    foreach ($problem in $Problems) { Write-Output $problem }
    Write-Output ("unknowns: the index drifted from the notes ({0} problem(s)); run the script to list them" -f $Problems.Count)
    exit 1
}
Write-Output ("unknowns: index OK ({0} markers in {1} notes)" -f $IndexRows.Count, $HeadingCounts.Count)
exit 0
