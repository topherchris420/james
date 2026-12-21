param(
    [Parameter(Mandatory = $true)]
    [string]$Path
)

# Requires a valid Authenticode signature with an RFC 3161 timestamp, so the
# signature stays valid after the signing certificate expires. Prints the
# publisher so the workflow log shows who signed each file.
$ErrorActionPreference = 'Stop'
if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) { throw "File to check is missing: $Path" }
$signature = Get-AuthenticodeSignature -LiteralPath $Path
if ($signature.Status -ne 'Valid') {
    throw "$Path is not validly signed: $($signature.Status) $($signature.StatusMessage)"
}
if (-not $signature.TimeStamperCertificate) { throw "$Path is signed without a timestamp." }
Write-Output "$Path signed by '$($signature.SignerCertificate.Subject)', timestamped by '$($signature.TimeStamperCertificate.Subject)'."
