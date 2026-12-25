# Publishes the version in Cargo.toml: tests, tag, push, GitHub run, dist.
# Commit the version number and its changelog section before you start this script.
# If the script stops too early, start it again. It continues with the same version.
#   -Check  examines the version, but does not publish it
param([switch]$Check)

$ErrorActionPreference = 'Stop'
Set-Location -LiteralPath $PSScriptRoot

# Runs a program and stops the script if the program fails.
function Invoke-Tool([string]$name, [string[]]$arguments) {
    & $name @arguments
    if ($LASTEXITCODE -ne 0) { throw "'$name $($arguments -join ' ')' failed." }
}

function Get-Version([string]$file, [string]$pattern) {
    [regex]::Match([IO.File]::ReadAllText((Join-Path $PSScriptRoot $file)), $pattern).Groups[1].Value
}

try {
    foreach ($tool in 'git', 'gh', 'cargo') {
        if (-not (Get-Command $tool -ErrorAction SilentlyContinue)) { throw "$tool is not installed." }
    }

    $version = Get-Version 'Cargo.toml' '(?m)^version = "([^"]+)"'
    if ($version -notmatch '^\d+\.\d+\.\d+$') { throw 'Cargo.toml has no version such as 1.2.3.' }
    $tag = "v$version"
    if ((Get-Version 'Cargo.lock' 'name = "vinyl-slicer"\r?\nversion = "([^"]+)"') -ne $version) {
        throw "Cargo.lock does not have version $version. Run 'cargo build' and commit Cargo.lock."
    }
    $section = Get-Version 'CHANGELOG.md' "(?ms)^## \[$([regex]::Escape($version))\][^\n]*\n(.*?)(?=^## \[|\z)"
    if (-not $section.Trim()) { throw "CHANGELOG.md has no text for version $version." }

    if ((Invoke-Tool git 'branch', '--show-current') -ne 'main') { throw 'The branch is not main.' }
    if (Invoke-Tool git 'status', '--porcelain') { throw 'Some changes are not committed.' }
    Invoke-Tool git 'fetch', '--quiet', '--tags', 'origin'
    if ([int](Invoke-Tool git 'rev-list', '--count', 'HEAD..origin/main')) {
        throw 'GitHub has commits that are not here. Run git pull first.'
    }

    $head = Invoke-Tool git 'rev-parse', 'HEAD'
    $tagged = [bool](Invoke-Tool git 'tag', '--list', $tag)
    if ($tagged -and (Invoke-Tool git 'rev-parse', "$tag^{commit}") -ne $head) {
        throw "$tag already exists for a different commit. Set a new version number in Cargo.toml."
    }
    $pushed = [bool](Invoke-Tool git 'ls-remote', '--tags', 'origin', "refs/tags/$tag")

    if ($Check) {
        if ($pushed) { Write-Host "$tag is already on GitHub. The script only waits for the run and updates dist." }
        else { Write-Host "$tag is ready. It is public after this step." }
        exit 0
    }

    if (-not $pushed) {
        Write-Host "Testing $tag ..."
        Invoke-Tool cargo 'test', '--locked', '--quiet'
        # A test can change a file. The tag must have the tested files.
        if (Invoke-Tool git 'status', '--porcelain') { throw 'The tests changed some files.' }
        if (-not $tagged) { Invoke-Tool git 'tag', '-a', $tag, '-m', "Vinyl Slicer $tag" }
        # GitHub accepts the branch and the tag together, or it accepts nothing.
        Invoke-Tool git 'push', '--quiet', '--atomic', 'origin', 'main', "refs/tags/$tag"
        Write-Host "Pushed $tag."
    }

    Write-Host 'Waiting for the GitHub run. This can take 10 minutes ...'
    $run = $null
    $failures = 0
    $end = (Get-Date).AddMinutes(30)
    while (-not $run -or $run.status -ne 'completed') {
        if ((Get-Date) -gt $end) { throw 'The GitHub run is not finished after 30 minutes. Start this script again later.' }
        if ($run) { Start-Sleep -Seconds 15 }
        # A short network problem must not stop the script.
        $json = & gh run list --workflow release.yml --branch $tag --limit 1 --json 'status,conclusion,headSha,url'
        if ($LASTEXITCODE -eq 0) {
            $failures = 0
            $run = ($json | Out-String | ConvertFrom-Json) | Where-Object headSha -EQ $head
        } elseif (++$failures -ge 10) {
            throw 'gh cannot read the GitHub run. Start this script again later.'
        }
        if (-not $run) { Start-Sleep -Seconds 5 }
    }
    if ($run.conclusion -ne 'success') { throw "The GitHub run ended with '$($run.conclusion)'. $tag is not published. See $($run.url)" }

    $assets = Invoke-Tool gh 'release', 'view', $tag, '--json', 'assets', '--jq', '.assets[].name'
    if ($assets -notcontains 'vinyl-slicer.exe') { throw "The release $tag has no vinyl-slicer.exe." }
    Write-Host "$tag is published."
} catch {
    Write-Host "Failed: $($_.Exception.Message)"
    exit 1
}

& (Join-Path $PSScriptRoot 'get-release.ps1')
exit $LASTEXITCODE
