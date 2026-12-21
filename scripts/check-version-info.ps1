param(
    [Parameter(Mandatory = $true)]
    [string]$Path
)

# Checks that a Windows build of james.exe embeds the product name and the
# Cargo package version (crates/james-desktop/build.rs). SignPath and File
# Explorer read these fields; a missing or stale value stops the build.
$ErrorActionPreference = 'Stop'
$metadataText = & cargo metadata --no-deps --format-version 1 --locked --offline
if ($LASTEXITCODE -ne 0) { throw 'Unable to read Cargo workspace metadata.' }
$package = @((($metadataText -join "`n") | ConvertFrom-Json).packages | Where-Object { $_.name -eq 'james-desktop' })
if ($package.Count -ne 1) { throw 'Expected exactly one james-desktop workspace package.' }
$version = $package[0].version
$info = (Get-Item -LiteralPath $Path).VersionInfo
$expected = [ordered]@{
    ProductName      = 'James'
    ProductVersion   = $version
    FileVersion      = $version
    OriginalFilename = 'james.exe'
    CompanyName      = 'James contributors'
}
foreach ($field in $expected.Keys) {
    if ($info.$field -ne $expected[$field]) {
        throw "$Path ${field}: expected '$($expected[$field])', found '$($info.$field)'."
    }
}
Write-Output "$Path carries ProductName 'James' and version $version."
