[CmdletBinding()]
param(
    [Parameter(Mandatory)]
    [string]$Executable,
    [int]$Count = 1024
)

# Read the target process's peak working-set counter while it is alive.
# No process list, user storage or temporary inventory file is needed.
$ErrorActionPreference = 'Stop'
$binary = (Resolve-Path -LiteralPath $Executable).Path
foreach ($name in @('lunar', 'freeze-song', 'stellar-beacon')) {
    $payload = node (Join-Path $PSScriptRoot 'native-joint.mjs') --request $name $Count
    if ($LASTEXITCODE -ne 0) { throw "Could not generate $name" }
    $bytes = [Text.Encoding]::UTF8.GetBytes($payload)
    $config = [Diagnostics.ProcessStartInfo]::new()
    $config.FileName = $binary
    $config.CreateNoWindow = $true
    $config.UseShellExecute = $false
    $config.RedirectStandardInput = $true
    $config.RedirectStandardOutput = $true
    $config.RedirectStandardError = $true
    $process = [Diagnostics.Process]::Start($config)
    try {
        $output = $process.StandardOutput.ReadToEndAsync()
        $errors = $process.StandardError.ReadToEndAsync()
        $process.StandardInput.BaseStream.Write($bytes, 0, $bytes.Length)
        $process.StandardInput.Close()
        $peak = 0L
        while (-not $process.WaitForExit(2)) {
            try {
                $process.Refresh()
                $peak = [Math]::Max($peak, $process.PeakWorkingSet64)
            } catch {
                if (-not $process.HasExited) { throw }
            }
        }
        if ($process.ExitCode -ne 0) { throw $errors.GetAwaiter().GetResult() }
        $result = $output.GetAwaiter().GetResult() | ConvertFrom-Json
        if (-not $result.complete -or $result.evaluated -ne $Count) {
            throw "Incomplete batch $name"
        }
        [PSCustomObject]@{
            name = $name
            candidates = $result.evaluated
            prepare_us = $result.prepare_us
            evaluate_us = $result.evaluate_us
            teams_per_second = [Math]::Round($Count * 1000000 / $result.evaluate_us)
            observed_peak_working_set_bytes = if ($peak -gt 0) { $peak } else { $null }
        } | ConvertTo-Json -Compress
    } finally {
        $process.Dispose()
    }
}
