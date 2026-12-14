param(
    [Parameter(Mandatory = $true)][string]$WavePath,
    [Parameter(Mandatory = $true)][int]$Timeout
)
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
$ProgressPreference = 'SilentlyContinue'

Add-Type -AssemblyName System.Speech
$engine = [Speech.Recognition.SpeechRecognitionEngine]::new(
    [Globalization.CultureInfo]::GetCultureInfo('en-US'))
try {
    $engine.LoadGrammar([Speech.Recognition.DictationGrammar]::new())
    $engine.SetInputToWaveFile($WavePath)
    $engine.InitialSilenceTimeout = [TimeSpan]::FromSeconds($Timeout)
    $engine.BabbleTimeout = [TimeSpan]::FromSeconds($Timeout)
    # Match James's one-shot recognition policy; only the input source changes.
    $result = $engine.Recognize([TimeSpan]::FromSeconds($Timeout))
    $text = if ($null -eq $result) { '' } else { $result.Text }
    [Console]::Write((ConvertTo-Json -InputObject @{
        text = $text
        peak_working_set_bytes = [Diagnostics.Process]::GetCurrentProcess().PeakWorkingSet64
        recognizer = $engine.RecognizerInfo.Id
    } -Compress))
} finally {
    $engine.Dispose()
}
