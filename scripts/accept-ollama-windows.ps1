# Dedicated, disposable Windows CI runner only.
param([Parameter(Mandatory=$true)][string]$Executable,[Parameter(Mandatory=$true)][string]$Receipt)
$ErrorActionPreference = "Stop"
if ($env:GITHUB_ACTIONS -ne "true" -or $env:RUNNER_OS -ne "Windows") { throw "Windows CI fixture only" }
$exe=(Resolve-Path -LiteralPath $Executable).Path
$receiptPath=[IO.Path]::GetFullPath($Receipt)
$work=Join-Path $env:RUNNER_TEMP ("phipsyche-ollama-"+[Guid]::NewGuid().ToString("N"))
$server=$null
$pull=$null
$app=$null
$engineHash="0114b9f103d783b96f14390cf7f11d0fa360040b3ee9941f370fdee503cca308"
$keys=@("HOME","USERPROFILE","OLLAMA_MODELS","OLLAMA_HOST","OLLAMA_NO_CLOUD","OLLAMA_NUM_PARALLEL","OLLAMA_MAX_LOADED_MODELS","CUDA_VISIBLE_DEVICES","ROCR_VISIBLE_DEVICES","HIP_VISIBLE_DEVICES","OLLAMA_VULKAN","NO_PROXY")
$prior=@{}
foreach($key in $keys){$prior[$key]=[Environment]::GetEnvironmentVariable($key,"Process")}
function Stop-Owned($p){
    if($null -ne $p -and -not $p.HasExited){
        # Only process trees created by this fixture.
        & taskkill.exe /PID $p.Id /T /F 2>$null | Out-Null
        $p.WaitForExit(10000) | Out-Null
    }
}
function Get-LocalJson([string]$route){
    $raw=& curl.exe --noproxy "*" --fail --silent --max-time 10 ("http://127.0.0.1:11434"+$route)
    if($LASTEXITCODE -ne 0){throw "Local Ollama metadata request failed: $route"}
    return ($raw | Out-String | ConvertFrom-Json)
}
try{
    if(Get-NetTCPConnection -LocalPort 11434 -State Listen -ErrorAction SilentlyContinue){throw "Fixture port already occupied"}
    New-Item -ItemType Directory -Path $work | Out-Null
    foreach($name in @("home","models","engine")){New-Item -ItemType Directory -Path (Join-Path $work $name) | Out-Null}
    $zip=Join-Path $work "ollama.zip"
    & curl.exe --fail --location --retry 2 --connect-timeout 15 --max-time 600 --output $zip "https://github.com/ollama/ollama/releases/download/v0.40.19/ollama-windows-amd64.zip"
    if($LASTEXITCODE -ne 0){throw "Ollama fixture download failed"}
    if((Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash.ToLowerInvariant() -ne $engineHash){throw "Ollama engine SHA-256 mismatch"}
    Expand-Archive -LiteralPath $zip -DestinationPath (Join-Path $work "engine")
    Remove-Item -LiteralPath $zip
    $engines=@(Get-ChildItem -LiteralPath (Join-Path $work "engine") -Recurse -File -Filter "ollama.exe")
    if($engines.Count -ne 1){throw "Expected one Ollama executable"}
    $engine=$engines[0].FullName
    $env:HOME=Join-Path $work "home"
    $env:USERPROFILE=$env:HOME
    $env:OLLAMA_MODELS=Join-Path $work "models"
    $env:OLLAMA_HOST="127.0.0.1:11434"
    $env:OLLAMA_NO_CLOUD="1"
    $env:OLLAMA_NUM_PARALLEL="1"
    $env:OLLAMA_MAX_LOADED_MODELS="1"
    $env:CUDA_VISIBLE_DEVICES="-1"
    $env:ROCR_VISIBLE_DEVICES="-1"
    $env:HIP_VISIBLE_DEVICES="-1"
    $env:OLLAMA_VULKAN="0"
    $env:NO_PROXY="127.0.0.1,localhost"
    $server=Start-Process -FilePath $engine -WorkingDirectory $engines[0].DirectoryName -ArgumentList "serve" -RedirectStandardOutput (Join-Path $work "server.stdout.log") -RedirectStandardError (Join-Path $work "server.stderr.log") -PassThru
    $deadline=[DateTime]::UtcNow.AddMinutes(3)
    $ready=$false
    while([DateTime]::UtcNow -lt $deadline){
        if($server.HasExited){throw "Ollama server exited early"}
        & curl.exe --noproxy "*" --fail --silent --max-time 2 "http://127.0.0.1:11434/api/version" | Out-Null
        if($LASTEXITCODE -eq 0){$ready=$true;break}
        Start-Sleep -Seconds 1
    }
    if(-not $ready){throw "Ollama readiness timed out"}
    $version=Get-LocalJson "/api/version"
    if($version.version -ne "0.40.19"){throw "Unexpected Ollama server version"}
    $pull=Start-Process -FilePath $engine -ArgumentList @("pull","qwen3:0.6b") -WorkingDirectory $engines[0].DirectoryName -RedirectStandardOutput (Join-Path $work "pull.stdout.log") -RedirectStandardError (Join-Path $work "pull.stderr.log") -PassThru
    if(-not $pull.WaitForExit(600000)){throw "Qwen3 pull timed out"}
    if($pull.ExitCode -ne 0){throw "Qwen3 pull failed"}
    $models=@((Get-LocalJson "/api/tags").models | Where-Object {$_.name -eq "qwen3:0.6b"})
    if($models.Count -ne 1){throw "Fixture model not found"}
    $digest=$models[0].digest -replace "^sha256:",""
    if($digest -cnotmatch "^7df6b6e09427[a-f0-9]{52}$"){throw "Fixture model digest prefix changed"}
    $copy=Join-Path $work "PhiPsyche.exe"
    Copy-Item -LiteralPath $exe -Destination $copy
    $timer=[Diagnostics.Stopwatch]::StartNew()
    $app=Start-Process -FilePath $copy -ArgumentList "--ollama-provider-smoke" -WorkingDirectory $work -PassThru
    if(-not $app.WaitForExit(900000)){throw "Ollama desktop acceptance timed out"}
    if($app.ExitCode -ne 42){throw "Ollama desktop acceptance returned $($app.ExitCode), expected 42"}
    $timer.Stop()
    if($server.HasExited){throw "Ollama server terminated unexpectedly"}
    $loaded=@((Get-LocalJson "/api/ps").models | Where-Object {$_.name -eq "qwen3:0.6b"})
    if($loaded.Count -ne 1 -or $null -eq $loaded[0].size_vram -or $loaded[0].size_vram -ne 0){throw "CPU-only residency not established"}
    [ordered]@{
        schema="phipsyche/desktop-provider-acceptance/v1"
        passed=$true
        platform="Windows x64 WebView2"
        provider="Ollama"
        model="qwen3:0.6b"
        checks=@("native_boot","nine_tabs","keyboard_navigation_and_summary","offline_handoff_preview_and_rejection","research_ancestry_and_rejection","inventory","provider_reset","chat_channel_and_render","dream_isolation","council_channel_and_render","clear")
        fixture=[ordered]@{ollama_version="0.40.19";engine_sha256=$engineHash;model_digest=$digest;expected_digest_prefix="7df6b6e09427";device="CPU";reported_size_vram=0}
        executable_sha256=(Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash.ToLowerInvariant()
        source_sha=$env:GITHUB_SHA
        elapsed_ms=$timer.ElapsedMilliseconds
        scope="synthetic structural acceptance; not model quality or GPU validation"
    } | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $receiptPath -Encoding utf8
} catch {
    foreach($name in @("server.stderr.log","pull.stderr.log")){
        $log=Join-Path $work $name
        if(Test-Path -LiteralPath $log){Get-Content -LiteralPath $log -Tail 40}
    }
    throw
} finally {
    Stop-Owned $app
    Stop-Owned $pull
    Stop-Owned $server
    foreach($key in $keys){[Environment]::SetEnvironmentVariable($key,$prior[$key],"Process")}
    if(Test-Path -LiteralPath $work){Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue}
}
