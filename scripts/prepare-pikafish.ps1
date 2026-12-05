param(
    [string]$EngineRepository
)

$ErrorActionPreference = "Stop"
$projectRoot = Split-Path -Parent $PSScriptRoot
if (-not $EngineRepository) {
    $EngineRepository = Join-Path (Split-Path -Parent $projectRoot) "Pikafish"
}
if (-not (Test-Path -LiteralPath $EngineRepository -PathType Container)) {
    throw "Pikafish repository not found. Restore it using third_party/pikafish/README.md, or pass -EngineRepository."
}
$engineRoot = (Resolve-Path -LiteralPath $EngineRepository).Path
$manifestPath = Join-Path $projectRoot "third_party/pikafish/engine.json"
$manifest = Get-Content -LiteralPath $manifestPath -Raw -Encoding UTF8 | ConvertFrom-Json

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
$sha256 = [System.Security.Cryptography.SHA256]::Create()
$stream = [System.IO.File]::OpenRead($executable)
try {
    $digest = [BitConverter]::ToString($sha256.ComputeHash($stream)).Replace("-", "").ToLowerInvariant()
} finally {
    $stream.Dispose()
    $sha256.Dispose()
}
if ($digest -ne $manifest.binarySha256) {
    throw "Pikafish executable checksum does not match engine.json. Review the engine build before updating the recorded checksum."
}

$resourceRoot = Join-Path $projectRoot "src-tauri/resources/pikafish"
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
