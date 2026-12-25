# Removes old build output and old temporary folders of the tests.
# The newest build of each kind stays, so the next build is still fast.
# This script does not touch dist.
#   -WhatIf  shows what the script removes, but removes nothing
[CmdletBinding(SupportsShouldProcess)]
param(
    # Above this size, the script removes all build output. The next build then compiles all libraries again.
    [double]$MaxGB = 8
)

$target = Join-Path $PSScriptRoot 'target'
$script:freed = 0

function Get-FolderSize([string]$path) {
    [long](Get-ChildItem -LiteralPath $path -Recurse -File -Force -ErrorAction SilentlyContinue |
        Measure-Object Length -Sum).Sum
}

function Remove-Folder($folder) {
    if (-not $PSCmdlet.ShouldProcess($folder.FullName, 'Remove')) { return }
    $size = Get-FolderSize $folder.FullName
    try {
        Remove-Item -LiteralPath $folder.FullName -Recurse -Force -Confirm:$false -ErrorAction Stop
        $script:freed += $size
    } catch {
        Write-Warning "Not removed: $($folder.FullName). $($_.Exception.Message)"
    }
}

# Cargo keeps its lock file open during a build.
function Test-BuildRuns([string]$profileDir) {
    $lock = Join-Path $profileDir '.cargo-build-lock'
    if (-not (Test-Path -LiteralPath $lock)) { return $false }
    try {
        [IO.File]::Open($lock, 'Open', 'ReadWrite', 'None').Close()
        return $false
    } catch { return $true }
}

$busy = $false
foreach ($name in 'debug', 'release') {
    $profileDir = Join-Path $target $name
    if (-not (Test-Path -LiteralPath $profileDir)) { continue }
    if (Test-BuildRuns $profileDir) {
        Write-Warning "A build runs in $profileDir. Its old builds stay."
        $busy = $true
        continue
    }

    # Each version number makes a new folder with a full program and a full test program.
    # The fingerprint file gives the kind: bin-vinyl-slicer or test-bin-vinyl-slicer.
    $builds = Join-Path $profileDir 'build\vinyl-slicer'
    if (Test-Path -LiteralPath $builds) {
        Get-ChildItem -LiteralPath $builds -Directory | ForEach-Object {
            $mark = Get-ChildItem -LiteralPath (Join-Path $_.FullName 'fingerprint') -File -ErrorAction SilentlyContinue |
                Where-Object Name -Match '^(test-)?bin-[^.]+$' | Select-Object -First 1
            if ($mark) { [pscustomobject]@{ Kind = $mark.Name; Time = $mark.LastWriteTime; Folder = $_ } }
        } | Group-Object Kind | ForEach-Object {
            $_.Group | Sort-Object Time -Descending | Select-Object -Skip 1 | ForEach-Object { Remove-Folder $_.Folder }
        }
    }

    # The two newest folders are for the program and for the test program.
    $incremental = Join-Path $profileDir 'incremental'
    if (Test-Path -LiteralPath $incremental) {
        Get-ChildItem -LiteralPath $incremental -Directory | Sort-Object LastWriteTime -Descending |
            Select-Object -Skip 2 | ForEach-Object { Remove-Folder $_ }
    }
}

# Old libraries stay after an update of Rust or of a library. The size limit removes them.
if ((Test-Path -LiteralPath $target) -and -not $busy) {
    $size = Get-FolderSize $target
    if ($size -gt $MaxGB * 1GB -and -not $WhatIfPreference) {
        Write-Host ('target is larger than {0} GB. The next build compiles all libraries again.' -f $MaxGB)
        Remove-Folder (Get-Item -LiteralPath $target)
    }
}

# A test run that was stopped leaves its folders. Newer folders can belong to a run that is active.
Get-ChildItem -LiteralPath ([IO.Path]::GetTempPath()) -Directory -Filter 'vinyl-slicer-*' |
    Where-Object LastWriteTime -LT (Get-Date).AddDays(-1) | ForEach-Object { Remove-Folder $_ }

if ($WhatIfPreference) { return }
Write-Host ('Cleaned up {0:N1} GB of old builds and temporary files.' -f ($script:freed / 1GB))
