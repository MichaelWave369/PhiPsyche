# Isolated Windows CI fixture, not a general model installer.
param([Parameter(Mandatory=$true)][string]$Executable, [Parameter(Mandatory=$true)][string]$Receipt)
$ErrorActionPreference = "Stop"
if ($env:GITHUB_ACTIONS -ne "true" -or $env:RUNNER_OS -ne "Windows") { throw "Windows CI fixture only" }
$exe = (Resolve-Path -LiteralPath $Executable).Path
$receiptPath = [IO.Path]::GetFullPath($Receipt)
$work = Join-Path $env:RUNNER_TEMP ("phipsyche-provider-" + [Guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $work | Out-Null
$server = $null
$app = $null
$engineHash = "4bd5eef83548aa73f712c74406640df294bcb98d916c4eef21f7bd41c2232a6e"
$modelHash = "6eb923e7d26e9cea28811e1a8e852009b21242fb157b26149d3b188f3a8c8653"
function Fetch-Verified([string]$url,[string]$path,[string]$expected) {
    & curl.exe --fail --location --retry 2 --connect-timeout 15 --max-time 300 --output $path $url
    if ($LASTEXITCODE -ne 0) { throw "Fixture download failed" }
    $actual = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($actual -ne $expected) { throw "Fixture SHA-256 mismatch" }
}
try {
    if (Get-NetTCPConnection -LocalPort 8080 -State Listen -ErrorAction SilentlyContinue) { throw "Fixture port already occupied" }
    $zip = Join-Path $work "llama.zip"
    $model = Join-Path $work "model.gguf"
    Fetch-Verified "https://github.com/ggml-org/llama.cpp/releases/download/b10786/llama-b10786-bin-win-cpu-x64.zip" $zip $engineHash
    Fetch-Verified "https://huggingface.co/bartowski/Qwen2.5-0.5B-Instruct-GGUF/resolve/03cf8f936993d74442d3fae691621dc5f16c9e9f/Qwen2.5-0.5B-Instruct-Q4_K_M.gguf" $model $modelHash
    Expand-Archive -LiteralPath $zip -DestinationPath (Join-Path $work "engine")
    $servers = @(Get-ChildItem -LiteralPath (Join-Path $work "engine") -Recurse -File -Filter "llama-server.exe")
    if ($servers.Count -ne 1) { throw "Expected one llama-server executable" }
    $out = Join-Path $work "server.stdout.log"
    $err = Join-Path $work "server.stderr.log"
    $server = Start-Process -FilePath $servers[0].FullName -WorkingDirectory $servers[0].DirectoryName -ArgumentList @("-m",('"' + $model + '"'),"--host","127.0.0.1","--port","8080","--alias","phipsyche-fixture","-c","8192","-ngl","0","-t","4","--parallel","1") -RedirectStandardOutput $out -RedirectStandardError $err -PassThru
    $deadline = [DateTime]::UtcNow.AddMinutes(3)
    $ready = $false
    while ([DateTime]::UtcNow -lt $deadline) {
        if ($server.HasExited) { throw "Fixture server exited early: $($server.ExitCode)" }
        & curl.exe --noproxy "*" --fail --silent --max-time 2 "http://127.0.0.1:8080/health" | Out-Null
        if ($LASTEXITCODE -eq 0) { $ready = $true; break }
        Start-Sleep -Seconds 1
    }
    if (-not $ready) { throw "Fixture server readiness timed out" }
    $copy = Join-Path $work "PhiPsyche.exe"
    Copy-Item -LiteralPath $exe -Destination $copy
    $timer = [Diagnostics.Stopwatch]::StartNew()
    $app = Start-Process -FilePath $copy -ArgumentList "--real-provider-smoke" -WorkingDirectory $work -PassThru
    if (-not $app.WaitForExit(900000)) { throw "Real-provider desktop acceptance timed out" }
    if ($app.ExitCode -ne 42) { throw "Real-provider desktop acceptance returned $($app.ExitCode), expected 42" }
    $timer.Stop()
    if ($server.HasExited) { throw "Fixture server terminated unexpectedly" }
    $receiptData = [ordered]@{
        schema = "phipsyche/desktop-provider-acceptance/v1"
        passed = $true
        platform = "Windows x64 WebView2"
        provider = "llama.cpp"
        model = "phipsyche-fixture"
        checks = @("native_boot","nine_tabs","keyboard_navigation_and_summary","offline_handoff_preview_and_rejection","research_ancestry_and_rejection","inventory","provider_reset","chat_channel_and_render","dream_isolation","council_channel_and_render","clear")
        fixture = [ordered]@{ llama_release = "b10786"; llama_sha256 = $engineHash; model_revision = "03cf8f936993d74442d3fae691621dc5f16c9e9f"; model_sha256 = $modelHash; device = "CPU"; threads = 4; context = 8192 }
        executable_sha256 = (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash.ToLowerInvariant()
        source_sha = $env:GITHUB_SHA
        elapsed_ms = $timer.ElapsedMilliseconds
        scope = "synthetic structural acceptance; not model quality or GPU validation"
    }
    $receiptData | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $receiptPath -Encoding utf8
} catch {
    if (Test-Path -LiteralPath (Join-Path $work "server.stderr.log")) { Get-Content -LiteralPath (Join-Path $work "server.stderr.log") -Tail 60 }
    throw
} finally {
    if ($null -ne $app -and -not $app.HasExited) { Stop-Process -Id $app.Id -Force -ErrorAction SilentlyContinue; $app.WaitForExit(10000) | Out-Null }
    if ($null -ne $server -and -not $server.HasExited) { Stop-Process -Id $server.Id -Force -ErrorAction SilentlyContinue; $server.WaitForExit(10000) | Out-Null }
    Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue
}
