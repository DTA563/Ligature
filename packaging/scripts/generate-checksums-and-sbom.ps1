[CmdletBinding()]
param(
    [string]$OutDir = "target/release-artifacts",
    [string[]]$ArtifactPaths = @()
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

New-Item -ItemType Directory -Path $OutDir -Force | Out-Null
$resolvedOutDir = (Resolve-Path $OutDir).Path

# Collect release artifacts if explicit paths were not supplied
$filesToHash = @()
if ($ArtifactPaths.Count -gt 0) {
    $seenPaths = @{}
    foreach ($p in $ArtifactPaths) {
        if (Test-Path $p) {
            $resolved = (Resolve-Path $p).Path
            if (-not $seenPaths.ContainsKey($resolved)) {
                $seenPaths[$resolved] = $true
                $filesToHash += $resolved
            }
        }
    }
    $filesToHash = $filesToHash | Sort-Object { [System.IO.Path]::GetFileName($_) }
} else {
    $byName = @{}
    $existingInOut = Get-ChildItem -Path $resolvedOutDir -File -ErrorAction SilentlyContinue |
        Where-Object { $_.Name -notin @("SHA256SUMS.txt", "ligature-sbom.cdx.json") }
    foreach ($item in $existingInOut) {
        if (-not $byName.ContainsKey($item.Name)) {
            $byName[$item.Name] = $item.FullName
        }
    }

    $candidates = @(
        "target/release/ke-app.exe",
        "target/release/bundle/nsis/*.exe",
        "target/release/bundle/msi/*.msi"
    )
    foreach ($pattern in $candidates) {
        $matched = Get-Item -Path $pattern -ErrorAction SilentlyContinue
        foreach ($item in $matched) {
            if (-not $byName.ContainsKey($item.Name)) {
                $byName[$item.Name] = $item.FullName
            }
        }
    }

    $filesToHash = $byName.Keys | Sort-Object | ForEach-Object { $byName[$_] }
}
$checksumLines = @()
foreach ($file in $filesToHash) {
    $hash = (Get-FileHash -Path $file -Algorithm SHA256).Hash.ToLowerInvariant()
    $name = [System.IO.Path]::GetFileName($file)
    $checksumLines += "$hash  $name"
}

$sumsPath = Join-Path $resolvedOutDir "SHA256SUMS.txt"
[System.IO.File]::WriteAllLines($sumsPath, $checksumLines, [System.Text.UTF8Encoding]::new($false))
Write-Host "Wrote $($checksumLines.Count) checksum(s) to $sumsPath"

# Generate CycloneDX 1.5 JSON SBOM from cargo metadata
$metadataJson = cargo metadata --format-version 1 | Out-String
$metadata = $metadataJson | ConvertFrom-Json

$components = @()
$workspaceIds = @($metadata.workspace_members)
foreach ($pkg in ($metadata.packages | Sort-Object name, version)) {
    $isWorkspace = $workspaceIds -contains $pkg.id
    $compType = if ($pkg.name -eq "ke-app") { "application" } else { "library" }
    $entry = [ordered]@{
        type    = $compType
        name    = $pkg.name
        version = $pkg.version
        purl    = "pkg:cargo/$($pkg.name)@$($pkg.version)"
    }
    if (-not [string]::IsNullOrWhiteSpace($pkg.license)) {
        $entry["licenses"] = @(
            @{ expression = $pkg.license }
        )
    }
    if (-not $isWorkspace -and -not [string]::IsNullOrWhiteSpace($pkg.repository)) {
        $entry["externalReferences"] = @(
            @{ type = "vcs"; url = $pkg.repository }
        )
    }
    $components += $entry
}

$rootPkg = $metadata.packages | Where-Object { $_.name -eq "ke-app" } | Select-Object -First 1
$rootVersion = if ($null -ne $rootPkg) { $rootPkg.version } else { "0.1.0" }

$sbom = [ordered]@{
    bomFormat    = "CycloneDX"
    specVersion  = "1.5"
    serialNumber = "urn:uuid:$([guid]::NewGuid().ToString())"
    version      = 1
    metadata     = [ordered]@{
        timestamp = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
        tools     = @(
            [ordered]@{
                vendor = "Ligature"
                name   = "generate-checksums-and-sbom.ps1"
                version = $rootVersion
            }
        )
        component = [ordered]@{
            type        = "application"
            name        = "Ligature"
            version     = $rootVersion
            description = "Offline typing assistant (keyboard hook)"
            licenses    = @(
                @{ expression = "MIT OR Apache-2.0" }
            )
        }
    }
    components   = $components
}

$sbomPath = Join-Path $resolvedOutDir "ligature-sbom.cdx.json"
$sbomJson = $sbom | ConvertTo-Json -Depth 10
[System.IO.File]::WriteAllText($sbomPath, $sbomJson, [System.Text.UTF8Encoding]::new($false))
Write-Host "Wrote CycloneDX 1.5 SBOM ($($components.Count) components) to $sbomPath"
