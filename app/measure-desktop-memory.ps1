param(
    [Parameter(Mandatory)][string]$Repository,
    [switch]$Graph,
    [string]$Executable = (Join-Path $PSScriptRoot '..\Branchlight.exe')
)

$ErrorActionPreference = 'Stop'
$repoPath = (Resolve-Path -LiteralPath $Repository).Path
$binaryPath = (Resolve-Path -LiteralPath $Executable).Path
$settings = Join-Path ([IO.Path]::GetTempPath()) ("branchlight-memory-" + [guid]::NewGuid() + ".txt")
$peak = 0L
$privatePeak = 0L
$samples = 0
try {
    $arguments = '--smoke-test --repo "{0}" --settings "{1}"' -f $repoPath, $settings
    if ($Graph) { $arguments += " --show-graph" }
    $process = Start-Process -FilePath $binaryPath -ArgumentList $arguments -PassThru -WindowStyle Hidden
    while (!$process.HasExited) {
        $process.Refresh()
        $peak = [Math]::Max($peak, $process.PeakWorkingSet64)
        $privatePeak = [Math]::Max($privatePeak, $process.PrivateMemorySize64)
        $samples++
        Start-Sleep -Milliseconds 250
    }
    if ($process.ExitCode -ne 0 -or $samples -eq 0) { throw "Smoke run failed (exit $($process.ExitCode), $samples samples)." }
    [ordered]@{
        scope = 'Windows x64, release GUI, repository open, 20-second smoke test, no screenshot'
        binary_sha256 = (Get-FileHash -LiteralPath $binaryPath).Hash
        view = if ($Graph) { "Commit graph" } else { "Changes" }
        samples = $samples
        peak_working_set_bytes = $peak
        sampled_peak_private_bytes = $privatePeak
        below_50_decimal_MB = ($peak -lt 50000000 -and $privatePeak -lt 50000000)
    } | ConvertTo-Json
} finally {
    if (Test-Path -LiteralPath $settings) { Remove-Item -LiteralPath $settings }
}
