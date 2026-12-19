# Windows / PowerShell 7 benchmark for a command that writes JSON to stdout.
# Observe the child's peak working set while it is alive. The final poll may
# miss a late allocation. No editor or background service is measured.
param([string]$Theo,[string]$Log,[string[]]$Arguments)
$ErrorActionPreference='Stop'
$start=[Diagnostics.ProcessStartInfo]::new()
$start.FileName=(Resolve-Path -LiteralPath $Theo).Path
$start.WorkingDirectory=$PWD.Path
$start.CreateNoWindow=$true
$start.UseShellExecute=$false
$start.RedirectStandardOutput=$true
foreach ($item in $Arguments){$start.ArgumentList.Add($item)}
$process=[Diagnostics.Process]::Start($start)
try {
    $stream=$process.StandardOutput.ReadToEndAsync()
    $peak=0L
    $samples=0
    while(!$process.HasExited){
        $process.Refresh()
        try {
            $peak=[Math]::Max($peak,$process.PeakWorkingSet64)
            $samples++
        } catch [InvalidOperationException] {break}
        if($process.WaitForExit(2)){break}
    }
    $process.WaitForExit()
    $code=$process.ExitCode
    $data=$stream.GetAwaiter().GetResult()
    if($code -ne 0){throw "theo exited with $code"}
    if($peak -le 0){throw "command ended before first sample"}
    $report=$data|ConvertFrom-Json
    $row=[ordered]@{peak_working_set_bytes=$peak;samples=$samples;time_us=$report.time_us}
    $row|ConvertTo-Json -Depth 4|Set-Content -LiteralPath $Log -Encoding utf8
    $row
} finally {
    $process.Dispose()
}
