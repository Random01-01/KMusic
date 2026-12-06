param(
    [string]$Source = "C:\Users\viros\Downloads\Limusic\.agents\skills"
)

$ErrorActionPreference = "Stop"

if (-not (Test-Path $Source)) {
    throw "Source skills directory not found: $Source"
}

$repoRoot = Split-Path -Parent $PSScriptRoot
$targetSkills = Join-Path $repoRoot ".agents\skills"
New-Item -ItemType Directory -Force -Path $targetSkills | Out-Null

$excludeFile = Join-Path $repoRoot ".git\info\exclude"
$excludeLines = @()
if (Test-Path $excludeFile) {
    $excludeLines = Get-Content -Path $excludeFile
}

$copied = @()
Get-ChildItem -Path $Source -Directory | ForEach-Object {
    if ($_.Name -eq "kmusic-workspace" -or $_.Name -eq "kmusic-continue") {
        return
    }
    $dest = Join-Path $targetSkills $_.Name
    Copy-Item -Path $_.FullName -Destination $dest -Recurse -Force
    $copied += $_.Name

    $rule = ".agents/skills/$($_.Name)/"
    if ($excludeLines -notcontains $rule) {
        $excludeLines += $rule
    }
}

if (Test-Path (Join-Path $repoRoot ".git")) {
    New-Item -ItemType Directory -Force -Path (Split-Path -Parent $excludeFile) | Out-Null
    $excludeLines | Set-Content -Path $excludeFile -Encoding utf8
}

Write-Host "Synced $($copied.Count) skills into ${targetSkills}:"
$copied | ForEach-Object { Write-Host " - $_" }
