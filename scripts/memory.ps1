<#
.SYNOPSIS
Measures the memory Islet uses: islet.exe and its WebView2 processes.

.DESCRIPTION
Finds the running islet.exe, the WebView2 processes it started and their
own children, and reports two numbers for each:

  - Private bytes: memory committed for the process alone. This is what
    the numbers in docs/memory.md compare.
  - Private working set: the part of it in RAM. Task Manager's Memory
    column shows this one.

Apps launched from the island are children of islet.exe too. They are not
Islet's memory and are left out of the total, but listed on their own, as
Task Manager may group them under Islet.

By default it takes a few samples a moment apart and reports the median,
so one busy frame does not skew the result. With -Minutes it keeps
sampling and prints the total each time, to catch memory that only grows.

.PARAMETER Label
A name for this measurement, such as "collapsed idle". Written to the CSV.

.PARAMETER Samples
How many samples to take for one measurement. The median is reported.

.PARAMETER Interval
Seconds between samples of one measurement.

.PARAMETER Minutes
Keep sampling for this many minutes, one total every -Every seconds.

.PARAMETER Every
Seconds between totals when -Minutes is given.

.PARAMETER Csv
Append the results to this CSV file.

.EXAMPLE
./scripts/memory.ps1 -Label "collapsed idle"

.EXAMPLE
./scripts/memory.ps1 -Label "an hour" -Minutes 60 -Csv memory.csv
#>
[CmdletBinding()]
param(
    [string]$Label = '',
    [ValidateRange(1, 100)][int]$Samples = 5,
    [ValidateRange(0, 60)][double]$Interval = 2,
    [ValidateRange(0, 1440)][int]$Minutes = 0,
    [ValidateRange(1, 3600)][int]$Every = 60,
    [string]$Csv = ''
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$MB = 1MB

# The order roles are listed in.
$Roles = @('islet', 'browser', 'gpu', 'renderer', 'network', 'storage', 'audio', 'utility', 'crashpad', 'other')

function Get-Role([string]$name, [string]$commandLine) {
    if ($name -eq 'islet.exe') { return 'islet' }
    if (-not $commandLine) { return 'other' }
    if ($commandLine -notmatch '--type=([\w-]+)') { return 'browser' }
    switch ($Matches[1]) {
        'gpu-process' { return 'gpu' }
        'renderer' { return 'renderer' }
        'crashpad-handler' { return 'crashpad' }
        'utility' {
            if ($commandLine -match '--utility-sub-type=network\.') { return 'network' }
            if ($commandLine -match '--utility-sub-type=storage\.') { return 'storage' }
            if ($commandLine -match '--utility-sub-type=audio\.') { return 'audio' }
            return 'utility'
        }
        default { return 'other' }
    }
}

# Returns Islet's processes, and the other children of islet.exe apart.
function Get-IsletProcesses {
    $all = @(Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId, Name, CommandLine, CreationDate)
    $islets = @($all | Where-Object { $_.Name -eq 'islet.exe' })
    if ($islets.Count -eq 0) {
        throw 'islet.exe is not running.'
    }
    if ($islets.Count -gt 1) {
        throw "More than one islet.exe is running (pids $($islets.ProcessId -join ', ')). Close all but one."
    }
    $islet = $islets[0]

    $children = @{}
    foreach ($process in $all) {
        $parent = [int]$process.ParentProcessId
        if (-not $children.ContainsKey($parent)) { $children[$parent] = New-Object System.Collections.ArrayList }
        [void]$children[$parent].Add($process)
    }
    # A child must start after its parent: a parent id can belong to a
    # process that has exited, and been given to a new one.
    function Get-Children($process) {
        $own = $children[[int]$process.ProcessId]
        if (-not $own) { return @() }
        return @($own | Where-Object { $_.CreationDate -ge $process.CreationDate })
    }
    function Get-Descendants($process) {
        foreach ($child in (Get-Children $process)) {
            $child
            Get-Descendants $child
        }
    }

    $mine = New-Object System.Collections.ArrayList
    $launched = New-Object System.Collections.ArrayList
    [void]$mine.Add($islet)
    foreach ($child in (Get-Children $islet)) {
        if ($child.Name -eq 'msedgewebview2.exe') {
            [void]$mine.Add($child)
            foreach ($descendant in (Get-Descendants $child)) { [void]$mine.Add($descendant) }
        } else {
            [void]$launched.Add($child)
        }
    }
    return [pscustomobject]@{ Islet = $islet; Mine = $mine; Launched = $launched }
}

# Private working set for each process id, as Task Manager shows it.
function Get-PrivateWorkingSets {
    $sets = @{}
    foreach ($row in (Get-CimInstance Win32_PerfFormattedData_PerfProc_Process -Property IDProcess, WorkingSetPrivate)) {
        $sets[[int]$row.IDProcess] = [double]$row.WorkingSetPrivate
    }
    return $sets
}

# One sample: memory by role, summed over that role's processes.
function Measure-Once {
    $found = Get-IsletProcesses
    $sets = Get-PrivateWorkingSets
    $byRole = @{}
    foreach ($process in $found.Mine) {
        $id = [int]$process.ProcessId
        $live = Get-Process -Id $id -ErrorAction SilentlyContinue
        if (-not $live) { continue }
        $role = Get-Role $process.Name $process.CommandLine
        if (-not $byRole.ContainsKey($role)) {
            $byRole[$role] = [pscustomobject]@{ Count = 0; Private = 0.0; WorkingSet = 0.0 }
        }
        $entry = $byRole[$role]
        $entry.Count++
        $entry.Private += $live.PrivateMemorySize64
        if ($sets.ContainsKey($id)) { $entry.WorkingSet += $sets[$id] }
    }
    $launched = 0.0
    foreach ($process in $found.Launched) {
        $live = Get-Process -Id ([int]$process.ProcessId) -ErrorAction SilentlyContinue
        if ($live) { $launched += $live.PrivateMemorySize64 }
    }
    return [pscustomobject]@{
        Islet = $found.Islet
        ByRole = $byRole
        Launched = $found.Launched
        LaunchedPrivate = $launched
    }
}

function Get-Median([double[]]$values) {
    if ($values.Count -eq 0) { return 0.0 }
    $sorted = @($values | Sort-Object)
    $middle = [math]::Floor($sorted.Count / 2)
    if ($sorted.Count % 2 -eq 1) { return $sorted[$middle] }
    return ($sorted[$middle - 1] + $sorted[$middle]) / 2
}

function Get-Total($sample, [string]$field) {
    $sum = 0.0
    foreach ($entry in $sample.ByRole.Values) { $sum += $entry.$field }
    return $sum
}

function Write-CsvRows($rows) {
    if (-not $Csv) { return }
    $rows | Export-Csv -Path $Csv -Append -NoTypeInformation -Encoding UTF8
}

$stamp = { (Get-Date).ToString('yyyy-MM-dd HH:mm:ss') }

if ($Minutes -gt 0) {
    $end = (Get-Date).AddMinutes($Minutes)
    $first = $null
    Write-Host ('{0,-19}  {1,12}  {2,12}  {3,8}' -f 'time', 'private MB', 'private WS', 'change')
    while ($true) {
        $sample = Measure-Once
        $private = (Get-Total $sample 'Private') / $MB
        $workingSet = (Get-Total $sample 'WorkingSet') / $MB
        if ($null -eq $first) { $first = $private }
        $now = & $stamp
        Write-Host ('{0,-19}  {1,12:N1}  {2,12:N1}  {3,8:+0.0;-0.0;0.0}' -f $now, $private, $workingSet, ($private - $first))
        Write-CsvRows @([pscustomobject]@{
                Time = $now; Label = $Label; Role = 'total'; Processes = ($sample.ByRole.Values | Measure-Object Count -Sum).Sum
                PrivateMB = [math]::Round($private, 1); PrivateWorkingSetMB = [math]::Round($workingSet, 1)
            })
        if ((Get-Date).AddSeconds($Every) -gt $end) { break }
        Start-Sleep -Seconds $Every
    }
    return
}

$taken = @()
for ($i = 0; $i -lt $Samples; $i++) {
    if ($i -gt 0) { Start-Sleep -Milliseconds ([int]($Interval * 1000)) }
    $taken += Measure-Once
}

$now = & $stamp
$last = $taken[-1]
$rows = @()
foreach ($role in $Roles) {
    $present = @($taken | Where-Object { $_.ByRole.ContainsKey($role) })
    if ($present.Count -eq 0) { continue }
    $rows += [pscustomobject]@{
        Time = $now
        Label = $Label
        Role = $role
        Processes = ($present | ForEach-Object { $_.ByRole[$role].Count } | Measure-Object -Maximum).Maximum
        PrivateMB = [math]::Round((Get-Median @($taken | ForEach-Object { if ($_.ByRole.ContainsKey($role)) { $_.ByRole[$role].Private } else { 0 } })) / $MB, 1)
        PrivateWorkingSetMB = [math]::Round((Get-Median @($taken | ForEach-Object { if ($_.ByRole.ContainsKey($role)) { $_.ByRole[$role].WorkingSet } else { 0 } })) / $MB, 1)
    }
}
$rows += [pscustomobject]@{
    Time = $now
    Label = $Label
    Role = 'total'
    Processes = ($rows | Measure-Object Processes -Sum).Sum
    PrivateMB = [math]::Round((Get-Median @($taken | ForEach-Object { Get-Total $_ 'Private' })) / $MB, 1)
    PrivateWorkingSetMB = [math]::Round((Get-Median @($taken | ForEach-Object { Get-Total $_ 'WorkingSet' })) / $MB, 1)
}

$title = "Islet memory, pid $($last.Islet.ProcessId), median of $Samples"
if ($Label) { $title += ": $Label" }
Write-Host $title
$rows | Format-Table Role, Processes, @{ n = 'Private MB'; e = { '{0:N1}' -f $_.PrivateMB }; a = 'right' }, @{ n = 'Private WS MB'; e = { '{0:N1}' -f $_.PrivateWorkingSetMB }; a = 'right' } -AutoSize | Out-String | Write-Host

if ($last.Launched.Count -gt 0) {
    $names = ($last.Launched | ForEach-Object { $_.Name } | Sort-Object -Unique) -join ', '
    Write-Host ('Not counted: {0} app process(es) launched from Islet ({1}), {2:N1} MB private.' -f $last.Launched.Count, $names, ($last.LaunchedPrivate / $MB))
}

Write-CsvRows $rows
