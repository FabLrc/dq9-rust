# Inventory of the open questions of the reverse-engineering notes (issue #4).
#
# Every `[unknown]` and `[hypothesis]` marker of `docs/re/*.md` is an open question or a
# claim not yet checked against the ROM. This script lists them (file, line, marker) and
# prints the per-note and total counts; the curated index `docs/re/unknowns.md` gives each
# one a row with a verbatim anchor, the note's own words and what would settle it.
#
# The row's key is its anchor, not a line number, so a shift never invalidates the index:
# the anchor is matched against the note's normalized paragraphs (`**` and backticks
# removed, whitespace collapsed, `\|` unescaped) and must locate exactly one marker of the
# row's kind. A marker edit inside the anchor, an added or removed marker, a moved row or a
# stale per-note count still fails.
#
# Usage:
#   pwsh ./scripts/unknowns.ps1
#   pwsh ./scripts/unknowns.ps1 -Check docs/re/unknowns.md
#
# `-Check` fails when the index drifts from the notes: an anchor that locates no marker or
# several, a marker missing from the index or listed twice, a per-note count or the total
# that no longer matches, a row without a settle line, or a heading for a note that has no
# marker. The notes are the source of truth: the script only reads them and never rewrites
# the index.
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

# The anchor is compared against the note with the same normalization the rows were
# written with: markdown emphasis and code ticks dropped, whitespace collapsed.
function Get-Normalized([string] $line) {
    return (($line.Replace('\|', '|').Replace('**', '').Replace('`', '') -replace '\s+', ' ').Trim())
}

# A note's paragraphs, lines joined by one space (`Text`) with the source line of every
# character (`Lines`), so a match maps to the line the marker sits on. A table row is its
# own paragraph; a prose paragraph keeps its wrapped lines joined.
function Get-Paragraphs([string[]] $lines) {
    $result = [System.Collections.Generic.List[object]]::new()
    $text = [System.Text.StringBuilder]::new()
    $ids = [System.Collections.Generic.List[int]]::new()
    for ($i = 0; $i -lt $lines.Count; $i++) {
        $line = Get-Normalized $lines[$i]
        if (-not $line) {
            if ($text.Length -gt 0) {
                $result.Add([pscustomobject]@{ Text = $text.ToString(); Lines = $ids.ToArray() })
                [void]$text.Clear()
                $ids.Clear()
            }
            continue
        }
        if ($lines[$i].TrimStart().StartsWith('|')) {
            if ($text.Length -gt 0) {
                $result.Add([pscustomobject]@{ Text = $text.ToString(); Lines = $ids.ToArray() })
                [void]$text.Clear()
                $ids.Clear()
            }
            $row = [System.Collections.Generic.List[int]]::new()
            for ($k = 0; $k -lt $line.Length; $k++) { $row.Add($i + 1) }
            $result.Add([pscustomobject]@{ Text = $line; Lines = $row.ToArray() })
            continue
        }
        if ($text.Length -gt 0) {
            [void]$text.Append(' ')
            $ids.Add($ids[$ids.Count - 1])
        }
        [void]$text.Append($line)
        for ($k = 0; $k -lt $line.Length; $k++) { $ids.Add($i + 1) }
    }
    if ($text.Length -gt 0) {
        $result.Add([pscustomobject]@{ Text = $text.ToString(); Lines = $ids.ToArray() })
    }
    return $result
}

$ParagraphCache = @{}
function Get-NoteParagraphs([string] $name) {
    if (-not $ParagraphCache.ContainsKey($name)) {
        $path = Join-Path $NotesDir $name
        if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {
            throw "note not found: docs/re/$name"
        }
        $ParagraphCache[$name] = Get-Paragraphs ([System.IO.File]::ReadAllLines($path))
    }
    return $ParagraphCache[$name]
}

# Every marker of a note as `file|line|kind|position`, the position being its offset in the
# note's joined paragraphs: it identifies the occurrence, two markers sharing a line too.
function Get-OccurrenceMap([string] $name) {
    $map = @{}
    $paragraphs = Get-NoteParagraphs $name
    for ($p = 0; $p -lt $paragraphs.Count; $p++) {
        $paragraph = $paragraphs[$p]
        foreach ($match in [regex]::Matches($paragraph.Text, $MarkerPattern, 'IgnoreCase')) {
            $key = '{0}|{1}|{2}|{3}' -f $name, $paragraph.Lines[$match.Index], `
                $match.Groups[1].Value.ToLowerInvariant(), $match.Index
            $map[$key] = $true
        }
    }
    return $map
}

$Problems = [System.Collections.Generic.List[string]]::new()
$HeadingPattern = '^## \[([^\]]+)\]\(([^)]+)\) [^0-9]+ (\d+) markers?$'
$RowPattern = '^\| `\[(unknown|hypothesis)\]` \| (.*?) \| (.*?) \| (.+) \|$'
$TotalPattern = '^\*\*Total: (\d+) markers in (\d+) notes\.\*\*'

$IndexRows = [System.Collections.Generic.List[object]]::new()
$HeadingCounts = @{}
$TotalRows = $null
$TotalNotes = $null
$CurrentFile = $null
$lineNumber = 0
foreach ($line in [System.IO.File]::ReadAllLines($IndexPath)) {
    $lineNumber++
    if ($line -match $HeadingPattern) {
        $name = $matches[1]
        $target = $matches[2]
        if ($target -ne $name) {
            $Problems.Add("${IndexRel}:${lineNumber}: heading for '$name' links to '$target'")
        }
        if ($HeadingCounts.ContainsKey($name)) {
            $Problems.Add("${IndexRel}:${lineNumber}: heading for '$name' appears twice")
        }
        $HeadingCounts[$name] = [int]$matches[3]
        $CurrentFile = $name
        continue
    }
    if ($line -match $RowPattern) {
        $marker = $matches[1].ToLowerInvariant()
        $anchor = (Get-Normalized $matches[2])
        $settle = $matches[4].Trim()
        if (-not $CurrentFile) {
            $Problems.Add("${IndexRel}:${lineNumber}: row outside a note's heading")
            continue
        }
        if (-not $anchor) {
            $Problems.Add("${IndexRel}:${lineNumber}: row has no anchor")
            continue
        }
        if (-not $settle) {
            $Problems.Add("${IndexRel}:${lineNumber}: row '$anchor' has no settle line")
        }
        $IndexRows.Add([pscustomobject]@{
            File   = $CurrentFile
            Marker = $marker
            Anchor = $anchor
            Line   = $lineNumber
        })
        continue
    }
    if ($line -match $TotalPattern) {
        $TotalRows = [int]$matches[1]
        $TotalNotes = [int]$matches[2]
    }
}

$Claims = @{}
$RowCounts = @{}
foreach ($row in $IndexRows) {
    if (-not $RowCounts.ContainsKey($row.File)) { $RowCounts[$row.File] = 0 }
    $RowCounts[$row.File]++
    $paragraphs = Get-NoteParagraphs $row.File

    # The anchor must locate exactly one place in the note.
    $hitParagraph = $null
    $hitAt = -1
    $hits = 0
    for ($p = 0; $p -lt $paragraphs.Count; $p++) {
        $text = $paragraphs[$p].Text
        $from = 0
        while ($true) {
            $at = $text.IndexOf($row.Anchor, $from, [System.StringComparison]::Ordinal)
            if ($at -lt 0) { break }
            $hits++
            $hitParagraph = $paragraphs[$p]
            $hitAt = $at
            $from = $at + 1
        }
    }
    if ($hits -eq 0) {
        $Problems.Add("${IndexRel}:$($row.Line): anchor '$($row.Anchor)' is not in docs/re/$($row.File)")
        continue
    }
    if ($hits -gt 1) {
        $Problems.Add("${IndexRel}:$($row.Line): anchor '$($row.Anchor)' is ambiguous ($hits matches in docs/re/$($row.File))")
        continue
    }

    # Inside it, exactly one marker of the row's kind: that occurrence is the row's key.
    $span = $hitParagraph.Text.Substring($hitAt, $row.Anchor.Length)
    $own = [regex]::Matches($span, "\[$([regex]::Escape($row.Marker))\]", 'IgnoreCase')
    if ($own.Count -ne 1) {
        $Problems.Add("${IndexRel}:$($row.Line): anchor '$($row.Anchor)' holds $($own.Count) [$($row.Marker)] markers")
        continue
    }
    $position = $hitAt + $own[0].Index
    $sourceLine = $hitParagraph.Lines[$position]
    $key = '{0}|{1}|{2}|{3}' -f $row.File, $sourceLine, $row.Marker, $position
    if ($Claims.ContainsKey($key)) {
        $Problems.Add("${IndexRel}:$($row.Line): two rows claim docs/re/$($row.File):${sourceLine} [$($row.Marker)]")
    }
    $Claims[$key] = $row.Line
}

foreach ($name in $RowCounts.Keys) {
    if (-not $PerNote.Contains($name)) {
        $Problems.Add("${IndexRel}: rows for '$name', which has no marker in the notes")
    }
}
foreach ($name in $HeadingCounts.Keys) {
    $rows = 0
    if ($RowCounts.ContainsKey($name)) { $rows = $RowCounts[$name] }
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

# Every occurrence of the notes is claimed by exactly one row, and no claim is invented.
$claimed = [System.Collections.Generic.HashSet[string]]::new([System.StringComparer]::Ordinal)
foreach ($name in $PerNote.Keys) {
    foreach ($key in (Get-OccurrenceMap $name).Keys) {
        [void]$claimed.Add($key)
        if (-not $Claims.ContainsKey($key)) {
            $fields = $key.Split('|')
            $Problems.Add("${IndexRel}: docs/re/${name}:$($fields[1]) [$($fields[2])] has no row")
        }
    }
}
foreach ($key in $Claims.Keys) {
    if (-not $claimed.Contains($key)) {
        $Problems.Add("${IndexRel}:$($Claims[$key]): row claims '$key', which is not a marker of the notes")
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
