# Windows PowerShell 5.1. Observe one running process. No driver changes or automatic workloads.
param(
    [Parameter(Mandatory=$true)][int]$ProcessId,
    [ValidateRange(5,60)][int]$Seconds = 15,
    [string]$PresentCsv
)
$ErrorActionPreference = 'Stop'
$process = Get-Process -Id $ProcessId
$start = $process.TotalProcessorTime.TotalSeconds
$clock = [Diagnostics.Stopwatch]::StartNew()
$rows = while ($clock.Elapsed.TotalSeconds -lt $Seconds) {
    Start-Sleep -Milliseconds 950
    $process.Refresh()
    if ($process.HasExited) { break }
    $engines = Get-CimInstance -ClassName Win32_PerfFormattedData_GPUPerformanceCounters_GPUEngine -ErrorAction SilentlyContinue |
        Where-Object { $_.Name -like "pid_${ProcessId}_*" -and $_.UtilizationPercentage -gt 0 }
    $memory = Get-CimInstance -ClassName Win32_PerfFormattedData_GPUPerformanceCounters_GPUProcessMemory -ErrorAction SilentlyContinue |
        Where-Object { $_.Name -like "pid_${ProcessId}_*" }
    [PSCustomObject]@{
        TimeMs = $clock.ElapsedMilliseconds
        CpuPercentOfMachine = [Math]::Round(100 * ($process.TotalProcessorTime.TotalSeconds - $start) / ($clock.Elapsed.TotalSeconds * [Environment]::ProcessorCount), 2)
        WorkingMiB = [Math]::Round($process.WorkingSet64 / 1MB, 1)
        DedicatedMiB = if ($memory) { [Math]::Round(($memory | Measure-Object DedicatedUsage -Sum).Sum / 1MB, 1) }
        Engines = ($engines | ForEach-Object { "$($_.Name)=$($_.UtilizationPercentage)%" }) -join '|'
    }
}
$dest = Join-Path $env:TEMP "OpenPlayer-counters-$ProcessId-$([guid]::NewGuid()).csv"
$rows | Export-Csv -LiteralPath $dest -NoTypeInformation -NoClobber
Write-Output $dest
if ($PresentCsv) {
    # PresentMon 1.x export. Use one swap chain, in the same steady playback interval.
    $frames = @(Import-Csv -LiteralPath $PresentCsv | Where-Object { $_.ProcessID -eq $ProcessId })
    if (!$frames -or (@($frames.SwapChainAddress | Sort-Object -Unique)).Count -ne 1 -or !$frames[0].MsBetweenPresents) {
        throw 'Select one video swap chain in a PresentMon CSV with ProcessID, SwapChainAddress and MsBetweenPresents.'
    }
    $intervals = @($frames | Select-Object -Skip 1 | ForEach-Object {
        [double]::Parse($_.MsBetweenPresents, [Globalization.CultureInfo]::InvariantCulture)
    } | Where-Object { $_ -gt 0 } | Sort-Object)
    if ($intervals.Count -lt 2) { throw 'Insufficient valid frame intervals.' }
    [PSCustomObject]@{
        PresentFPS = 1000 / ($intervals | Measure-Object -Average).Average
        P50ms = $intervals[[Math]::Ceiling($intervals.Count * 0.50) - 1]
        P95ms = $intervals[[Math]::Ceiling($intervals.Count * 0.95) - 1]
        P99ms = $intervals[[Math]::Ceiling($intervals.Count * 0.99) - 1]
        Dropped = if ($null -ne $frames[0].Dropped) { @($frames | Where-Object { $_.Dropped -in '1','true' }).Count }
    }
}
