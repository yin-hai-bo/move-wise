param(
    [string]$EngineRepository
)

$ErrorActionPreference = "Stop"
$projectRoot = Split-Path -Parent $PSScriptRoot

function Get-Sha256([string]$Path) {
    $sha256 = [System.Security.Cryptography.SHA256]::Create()
    $stream = [System.IO.File]::OpenRead($Path)
    try {
        return [BitConverter]::ToString($sha256.ComputeHash($stream)).Replace("-", "").ToLowerInvariant()
    } finally {
        $stream.Dispose()
        $sha256.Dispose()
    }
}

$manifestPath = Join-Path $projectRoot "third_party/pikafish/engine.json"
$manifest = Get-Content -LiteralPath $manifestPath -Raw -Encoding UTF8 | ConvertFrom-Json
$resourceRoot = Join-Path $projectRoot "src-tauri/resources/pikafish"

function Prepare-Downloads([array]$assets) {
    foreach ($asset in $assets) {
        if ($asset.Hash -notmatch '^[a-fA-F0-9]{64}$') {
            throw "Missing or invalid SHA-256 for $($asset.Name) in engine.json."
        }
    }
    $missing = @($assets | Where-Object {
        $path = Join-Path $resourceRoot $_.Name
        -not (Test-Path -LiteralPath $path -PathType Leaf) -or (Get-Sha256 $path) -ne $_.Hash
    })
    if ($missing.Count -eq 0) {
        Write-Host "Pikafish resources already match engine.json; no download needed."
        return
    }

    # Stage and verify all downloads before replacing any existing resource.
    $downloadRoot = Join-Path ([System.IO.Path]::GetTempPath()) ("movewise-pikafish-" + [guid]::NewGuid())
    New-Item -ItemType Directory -Path $downloadRoot | Out-Null
    try {
        $ProgressPreference = "SilentlyContinue"
        [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
        foreach ($asset in $missing) {
            $path = Join-Path $downloadRoot $asset.Name
            $url = $asset.Url
            Write-Host "Downloading $url"
            $downloadOptions = @{}
            # Windows PowerShell 5.1 does not automatically honor HTTPS_PROXY.
            if ($env:HTTPS_PROXY -and -not ([uri]$url).IsLoopback) {
                $downloadOptions.Proxy = $env:HTTPS_PROXY
            }
            Invoke-WebRequest -Uri $url -OutFile $path -UseBasicParsing -TimeoutSec 120 @downloadOptions
            if ((Get-Sha256 $path) -ne $asset.Hash) {
                throw "SHA-256 mismatch for $($asset.Name). Existing resources have not been replaced."
            }
        }
        New-Item -ItemType Directory -Path $resourceRoot -Force | Out-Null
        foreach ($asset in $missing) {
            Copy-Item -LiteralPath (Join-Path $downloadRoot $asset.Name) -Destination (Join-Path $resourceRoot $asset.Name) -Force
        }
    } finally {
        foreach ($asset in $missing) {
            $path = Join-Path $downloadRoot $asset.Name
            if (Test-Path -LiteralPath $path) { Remove-Item -LiteralPath $path -Force }
        }
        Remove-Item -LiteralPath $downloadRoot -Force
    }
    Write-Host "Prepared and verified Pikafish release resources."
}

$networkAsset = @{ Name = "pikafish.nnue"; Hash = $manifest.networkSha256; Url = $manifest.networkUrl }
if (-not $EngineRepository) {
    Prepare-Downloads @(
        @{ Name = "pikafish.exe"; Hash = $manifest.binarySha256; Url = "$($manifest.releaseUrl)/pikafish.exe" },
        @{ Name = "Pikafish-source.zip"; Hash = $manifest.sourceSha256; Url = "$($manifest.releaseUrl)/Pikafish-source.zip" },
        $networkAsset
    )
    return
}
if (-not (Test-Path -LiteralPath $EngineRepository -PathType Container)) {
    throw "Pikafish repository not found. Restore it using third_party/pikafish/README.md, or pass -EngineRepository."
}
$engineRoot = (Resolve-Path -LiteralPath $EngineRepository).Path

$sourceTree = & git -C $engineRoot rev-parse 'HEAD^{tree}'
if ($LASTEXITCODE -ne 0) { throw "Cannot read the Pikafish source version." }
if ($sourceTree.Trim() -ne $manifest.sourceTree) {
    throw "Pikafish source does not match engine.json. Restore the pinned upstream version and apply the recorded patch."
}
$changes = & git -C $engineRoot status --porcelain --untracked-files=no
if ($LASTEXITCODE -ne 0) { throw "Cannot inspect the Pikafish working tree." }
if ($changes) { throw "Pikafish has uncommitted source changes; prepare requires a clean source version." }

$executable = Join-Path $engineRoot "src/pikafish.exe"
if (-not (Test-Path -LiteralPath $executable -PathType Leaf)) {
    throw "Pikafish executable not found. Build it using the restored repository's scripts/build-movewise.ps1."
}
$digest = Get-Sha256 $executable
if ($digest -ne $manifest.binarySha256) {
    throw "Pikafish executable checksum does not match engine.json. Review the engine build before updating the recorded checksum."
}

$archivePath = [System.IO.Path]::GetTempFileName()
try {
    & git -C $engineRoot archive --format=zip --prefix=Pikafish/ -o $archivePath HEAD
    if ($LASTEXITCODE -ne 0) { throw "Could not create the corresponding Pikafish source archive." }
    New-Item -ItemType Directory -Path $resourceRoot -Force | Out-Null
    Copy-Item -LiteralPath $executable -Destination (Join-Path $resourceRoot "pikafish.exe") -Force
    Copy-Item -LiteralPath $archivePath -Destination (Join-Path $resourceRoot "Pikafish-source.zip") -Force
} finally {
    Remove-Item -LiteralPath $archivePath -Force -ErrorAction SilentlyContinue
}

Write-Host "Prepared Pikafish executable and corresponding source archive."
Write-Host "SHA-256: $digest"
Prepare-Downloads @($networkAsset)
