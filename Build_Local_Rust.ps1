[CmdletBinding()]
param([string]$RepoPath = '', [switch]$CompileOnly)
$ErrorActionPreference = 'Stop'
$exitCode = 1
$transcribing = $false
function Check-Native([string]$Step) {
    if ($LASTEXITCODE -ne 0) { throw "$Step failed (exit $LASTEXITCODE)." }
}
function Get-GitText([string[]]$GitArgs) {
    $out = & git @GitArgs
    Check-Native ('git ' + ($GitArgs -join ' '))
    return (($out -join "`n").Trim())
}
try {
    $logRoot = Join-Path $env:LOCALAPPDATA 'WIPI-LocalBuild'
    New-Item -ItemType Directory -Path $logRoot -Force | Out-Null
    $log = Join-Path $logRoot ('Build_' + (Get-Date -Format 'yyyyMMdd_HHmmss') + '.log')
    Start-Transcript -Path $log | Out-Null
    $transcribing = $true
    Write-Host '=== WIPI local Rust / macos-26-intel test ==='
    Write-Host "Log: $log"
    foreach ($cmd in @('git','rustup','rustc','cargo')) {
        if (-not (Get-Command $cmd -ErrorAction SilentlyContinue)) { throw "Required existing command not found: $cmd" }
    }
    if (-not $RepoPath) {
        if (Test-Path (Join-Path $PSScriptRoot 'WIPI-Emulator-main\rust\Cargo.toml')) { $RepoPath = $PSScriptRoot }
        elseif (Test-Path '.\WIPI-Emulator-main\rust\Cargo.toml') { $RepoPath = (Get-Location).Path }
        else { $RepoPath = (Read-Host 'Enter local WIPI-iOS Git repository folder').Trim('"') }
    }
    Set-Location -LiteralPath $RepoPath
    $root = Get-GitText @('rev-parse','--show-toplevel')
    Set-Location -LiteralPath $root
    $rust = Join-Path $root 'WIPI-Emulator-main\rust'
    foreach ($required in @('WIPI-Emulator-main/rust/Cargo.toml','WIPI-Emulator-main/rust/Cargo.lock','wie/wie-wipi-c/Cargo.toml','.github/workflows/build-ipa.yml')) {
        if (-not (Test-Path (Join-Path $root $required))) { throw "Missing project file: $required" }
    }
    $commit = Get-GitText @('rev-parse','HEAD')
    $branch = Get-GitText @('rev-parse','--abbrev-ref','HEAD')
    if ($branch -notin @('main','master')) { throw 'Use the existing main or master branch for this test.' }
    $dirty = Get-GitText @('status','--porcelain','--untracked-files=no')
    $extra = Get-GitText @('ls-files','--others','--exclude-standard','--','WIPI-Emulator-main/rust','wie')
    if ($dirty -or $extra) { throw "Source is not clean. Commit/push intended SOURCE changes first (never games/logs/secrets).`n$dirty`n$extra" }
    $origin = Get-GitText @('remote','get-url','origin')
    if ($origin -notmatch '(?i)(github\.com[/:])cstotal-yale15/WIPI-iOS(?:\.git)?/?$') { throw 'origin is not the expected cstotal-yale15/WIPI-iOS repository.' }
    $remote = Get-GitText @('ls-remote','origin',"refs/heads/$branch")
    if (-not $remote -or ($remote -split '\s+')[0] -ne $commit) { throw 'Local HEAD differs from origin. Push the intended source and workflow first.' }
    $workflow = Get-Content -Raw (Join-Path $root '.github/workflows/build-ipa.yml')
    if ($workflow -notmatch 'LOCAL_RUST_MANIFEST_OK' -or $workflow -notmatch 'macos-26-intel') { throw 'Install the supplied build-ipa.yml, commit and push it first.' }
    $tag = "rust-local-$commit"
    $outDir = Join-Path $logRoot $commit
    New-Item -ItemType Directory -Path $outDir -Force | Out-Null
    $archive = Join-Path $outDir 'libwipi_ios.a'
    $manifest = Join-Path $outDir 'wipi-rust-manifest.json'
    Remove-Item -LiteralPath $archive,$manifest -Force -ErrorAction SilentlyContinue
    Set-Location -LiteralPath $rust
    Write-Host "Commit: $commit / branch: $branch"
    $version = (& rustc -vV | Out-String).Trim(); Check-Native 'rustc -vV'
    Write-Host $version
    & cargo -V; Check-Native 'cargo -V'
    $targets = & rustup target list --installed; Check-Native 'rustup target list'
    if ($targets -notcontains 'aarch64-apple-ios') { throw 'Existing Rust toolchain lacks aarch64-apple-ios. Run rustup target add aarch64-apple-ios, then retry.' }
    $env:IPHONEOS_DEPLOYMENT_TARGET = '16.0'
    $env:CARGO_TARGET_DIR = Join-Path $rust 'target'
    # Preserve Cargo's incremental caches and the original release-ios/Fat LTO profile.
    $cargoLog = Join-Path $logRoot ('Cargo_' + (Get-Date -Format 'yyyyMMdd_HHmmss') + '.log')
    $timer = [Diagnostics.Stopwatch]::StartNew()
    Write-Host 'Compiling iOS ARM64 static library...'
    $oldPreference = $ErrorActionPreference
    try {
        $ErrorActionPreference = 'Continue'
        & cargo build --locked --profile release-ios --target aarch64-apple-ios -p wipi_ios --timings 2>&1 | ForEach-Object { $_.ToString() | Tee-Object -FilePath $cargoLog -Append }
        $cargoExit = $LASTEXITCODE
    } finally { $ErrorActionPreference = $oldPreference }
    $timer.Stop()
    if ($cargoExit -ne 0) { throw "Cargo failed ($cargoExit). See $cargoLog" }
    $built = Join-Path $env:CARGO_TARGET_DIR 'aarch64-apple-ios\release-ios\libwipi_ios.a'
    if (-not (Test-Path -LiteralPath $built)) { throw "Cargo output missing: $built" }
    Set-Location -LiteralPath $root
    if ((Get-GitText @('rev-parse','HEAD')) -ne $commit -or (Get-GitText @('status','--porcelain','--untracked-files=no')) -or (Get-GitText @('ls-files','--others','--exclude-standard','--','WIPI-Emulator-main/rust','wie'))) { throw 'Source changed during build; refusing to publish.' }
    Copy-Item -LiteralPath $built -Destination $archive -Force
    $hash = (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant()
    $size = (Get-Item -LiteralPath $archive).Length
    $stream = [IO.File]::OpenRead($archive)
    try { $header = New-Object byte[] 8; $n = $stream.Read($header,0,8) } finally { $stream.Dispose() }
    if ($n -ne 8 -or [Text.Encoding]::ASCII.GetString($header) -ne "!<arch>`n") { throw 'Output is not a standard static archive.' }
    $meta = [ordered]@{ schema=1; source_commit=$commit; archive_sha256=$hash; archive_bytes=$size; rustc_version=$version; target='aarch64-apple-ios'; profile='release-ios'; deployment_target='16.0'; lto='fat'; opt_level=3; build_host='Windows'; build_seconds=[math]::Round($timer.Elapsed.TotalSeconds,2) }
    [IO.File]::WriteAllText($manifest, ($meta | ConvertTo-Json -Depth 4), (New-Object Text.UTF8Encoding($false)))
    Write-Host "LOCAL_BUILD_OK: $($timer.Elapsed) / $size bytes / SHA256 $hash" -ForegroundColor Green
    Write-Host "Files: $outDir"
    Write-Host "Release tag: $tag"
    $repo = 'cstotal-yale15/WIPI-iOS'
    Write-Host 'Browser fallback / CompileOnly:'
    Write-Host "  Create prerelease at https://github.com/$repo/releases/new"
    Write-Host "  Tag: $tag  Target: $branch (commit $commit)"
    Write-Host "  Attach ONLY $archive and $manifest"
    Write-Host "  Actions: https://github.com/$repo/actions/workflows/build-ipa.yml"
    Write-Host '  Run workflow: mode=local, runner=macos-26-intel'
    Write-Host "  Do not rerun the ordinary push build to test local mode."
    if (-not $CompileOnly -and (Get-Command gh -ErrorAction SilentlyContinue)) {
        & gh auth status --hostname github.com
        if ($LASTEXITCODE -eq 0) {
            $oldPreference = $ErrorActionPreference
            try {
                $ErrorActionPreference = 'Continue'
                $ok = & gh release view $tag --repo $repo --json tagName --jq '.tagName' 2>$null
                $releaseExists = ($LASTEXITCODE -eq 0)
            } finally { $ErrorActionPreference = $oldPreference }
            if ($releaseExists) {
                & gh release upload $tag $archive $manifest --repo $repo --clobber; Check-Native 'gh release upload'
            } else {
                & gh release create $tag $archive $manifest --repo $repo --target $commit --title "Local Rust $commit" --notes 'Local iOS ARM64 static archive for exact source commit; not an IPA.' --prerelease --latest=false; Check-Native 'gh release create'
            }
            Write-Host 'LOCAL_RELEASE_UPLOAD_OK' -ForegroundColor Green
            & gh workflow run build-ipa.yml --repo $repo --ref $branch -f mode=local -f runner=macos-26-intel; Check-Native 'gh workflow run'
            Write-Host 'ACTION_REQUEST_OK (runner allocation and IPA build not yet verified)' -ForegroundColor Green
        } else { Write-Host 'GitHub CLI not authenticated. Use browser steps below.' -ForegroundColor Yellow }
    }
    $exitCode = 0
} catch {
    Write-Host "FAILED: $($_.Exception.Message)" -ForegroundColor Red
} finally {
    if ($transcribing) { Stop-Transcript | Out-Null }
}
exit $exitCode
