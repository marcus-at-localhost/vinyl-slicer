# Downloads the program of the newest GitHub release to dist.
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

$dist = Join-Path $PSScriptRoot 'dist'
$exe = Join-Path $dist 'vinyl-slicer.exe'
$new = "$exe.new"

# Get-FileHash is not available if PowerShell 7 starts the .cmd file.
function Get-Sha256([string]$path) {
    $stream = [IO.File]::OpenRead($path)
    try { [BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash($stream)).Replace('-', '') }
    finally { $stream.Close() }
}

try {
    $release = Invoke-RestMethod 'https://api.github.com/repos/marcus-at-localhost/vinyl-slicer/releases/latest'
    $asset = $release.assets | Where-Object name -EQ 'vinyl-slicer.exe'
    if (-not $asset) { throw "Release $($release.tag_name) has no vinyl-slicer.exe." }
    if ($asset.digest -notlike 'sha256:*') { throw 'GitHub gives no SHA-256 checksum for the file.' }
    $expected = $asset.digest.Substring(7)

    if ((Test-Path -LiteralPath $exe) -and (Get-Sha256 $exe) -eq $expected) {
        Write-Host "dist already has $($release.tag_name)."
    } else {
        New-Item -ItemType Directory -Force $dist | Out-Null
        Invoke-WebRequest $asset.browser_download_url -OutFile $new -UseBasicParsing
        if ((Get-Sha256 $new) -ne $expected) { throw 'The checksum of the download is wrong.' }
        try {
            Move-Item -LiteralPath $new -Destination $exe -Force
        } catch {
            throw "Could not write $exe. If Vinyl Slicer is open, close it and run this again."
        }
        Write-Host "dist now has $($release.tag_name)."
    }
} catch {
    Write-Host "Failed: $($_.Exception.Message)"
    exit 1
} finally {
    Remove-Item -LiteralPath $new -Force -ErrorAction SilentlyContinue
}

# The release of a new version is not there until the GitHub run is finished.
$source = [regex]::Match((Get-Content (Join-Path $PSScriptRoot 'Cargo.toml') -Raw), '(?m)^version = "([^"]+)"').Groups[1].Value
if ($release.tag_name -ne "v$source") {
    Write-Host "Note: the source is version $source, but the newest release is $($release.tag_name)."
}
