# AliceBench v1 on Windows: scripts/alicebench.sh's, which says what it is
# and how its chapters were made; the two keep the same list.
#
#     powershell -ExecutionPolicy Bypass -File alicebench.ps1 [DIR]
#
# DIR keeps the chapters (default %LOCALAPPDATA%\alicebench-v1); PIQUITO_CLI
# names the piquito-cli to time, else the one on the PATH (the app's installer
# puts it there). The model is AliceBench's own copy of the whole .pkf, in
# DIR\models, apart from the app's models folder, which the app may change
# (alicebench.sh says why), and on Windows on Arm also this PC's NPU
# edition, the slim file and the graph for its Hexagon, which piquito-cli
# download picks as the app does. A PC with an NPU edition times the NPU's,
# as the app runs; ALICEBENCH_CPU=1 times the CPU's (a Snapdragon's two
# rows, 147.9x and 499.2x for x2elite's X2 Elite, 2026-12-16). A CLI before
# 0.9.7 (pktito-cli, its name then) has no --to, and uses the app's models
# as before.
param([string]$Dir = (Join-Path $env:LOCALAPPDATA 'alicebench-v1'))
$ErrorActionPreference = 'Stop'

$base = 'https://models.piquito.net/alicebench/v1'
$chapters = @'
wonderland_ch_01.flac ad3326f63b5371090294c38a80467dcd288bc309b9def8547c550429844b6a31
wonderland_ch_02.flac 7507934bbf636c7ef5a3089eba6f5aec3848528ac1150b987ad80840472c3f97
wonderland_ch_03.flac 919e8f75289091fce57dde9c0e1947132ad42e88095b8921696d0a3fccd0e50d
wonderland_ch_04.flac f575db797db9a0db3af94f1a560b191fcd485e9cc212c19da4ebdf9f2af8e20e
wonderland_ch_05.flac 57d3ec5801fd93782f8d5e6f193a45f11f06ffb5e8358c88b9aecf5bbb2780b5
wonderland_ch_06.flac cffb9569b7e875e2588bcd92c0fcc38bdb15be232595d54a57c25ca5fcc6133f
wonderland_ch_07.flac 59fbba17032e80ae188837a4f77b399fa97817597bf57925952f28e3cd7c731a
wonderland_ch_08.flac e47086d07d2f7e73488550531b2eb4c7e20c7761e806a68f0f544a5dc8d51d5a
wonderland_ch_09.flac a0ec98e0bcb2cc84502faaffdcede67d309f27cc846d8ec18b00160c4c322f0e
wonderland_ch_10.flac 463975d3aaedb928618ef1b16bb4ede8640c4a75d0d92b209fcc9c8bd6832aa5
wonderland_ch_11.flac 6ef258f362737f4976e06713624dde9aff46a8a72728a5ecf2c70ef907384f59
wonderland_ch_12.flac 922986f0c8f45fe6465daf990b832d664f24b8fdc159c45082ea449abac64ff9
'@ -split "`r?`n" | Where-Object { $_ } | ForEach-Object {
    $name, $file = $_ -split ' '
    [pscustomobject]@{ Name = $name; File = $file }
}

$cli = $env:PIQUITO_CLI
if (-not $cli) { $cli = (Get-Command piquito-cli -ErrorAction SilentlyContinue).Source }
if (-not $cli) { Write-Error 'alicebench: no piquito-cli; set PIQUITO_CLI to one' }

New-Item -ItemType Directory -Force $Dir | Out-Null
foreach ($c in $chapters) {
    $f = Join-Path $Dir $c.Name
    if ((Test-Path $f) -and (Get-FileHash $f -Algorithm SHA256).Hash -eq $c.File) { continue }
    Write-Host "alicebench: downloading $($c.Name)"
    $ProgressPreference = 'SilentlyContinue'    # Invoke-WebRequest's bar slows it many times over
    Invoke-WebRequest -UseBasicParsing -Uri "$base/$($c.Name)" -OutFile "$f.part"
    if ((Get-FileHash "$f.part" -Algorithm SHA256).Hash -ne $c.File) { Write-Error "alicebench: $($c.Name) isn't AliceBench v1's" }
    Move-Item -Force "$f.part" $f
}

$name = 'cohere-transcribe-2.0-nano'
$models = Join-Path $Dir 'models'
$model = Join-Path $models "$name.pkf"
# an older piquito-cli refuses --to on stderr, which Windows PowerShell 5.1
# makes a stopping error under 'Stop'
$cpu = $env:ALICEBENCH_CPU -eq '1'
$ErrorActionPreference = 'Continue'
& $cli download --cpu --to $models $name 2>$null | Out-Null
# this PC's NPU edition, where it has one: download says where its slim
# file is, and says the whole .pkf's where it has none
$npu = if (-not $cpu) { & $cli download --to $models $name 2>$null | Select-Object -Last 1 }
$ErrorActionPreference = 'Stop'
if (-not (Test-Path $model)) {
    & $cli download $name | Out-Null
    if ($LASTEXITCODE) { exit 1 }
    $model = $name
} elseif ($npu -and (Test-Path "$npu")) {
    $model = "$npu".Trim()
}
# an array whatever the answer: an if statement unrolls a one-element
# array, and @on would then splat '--cpu' a character at a time
$on = @(if ($cpu) { '--cpu' })
$files = $chapters | ForEach-Object { Join-Path $Dir $_.Name }
# each transcript scored against the reference beside this script (alicebench.sh says how)
$ref = Join-Path $PSScriptRoot 'alicebench\ref'
$json = & $cli bench -m $model @on --json --ref $ref @files
$json | Set-Content (Join-Path $Dir 'result.json')
$r = $json | Out-String | ConvertFrom-Json

$missing = 0
foreach ($f in $r.files) {
    $s = $f.reference
    $said = if (-not $s) { $missing++; 'no reference' }
            elseif ($s.identical) { 'identical' }
            else { 'WER {0:F3}%, {1} character edit{2}' -f $s.wer, $s.char_edits, $(if ($s.char_edits -eq 1) { '' } else { 's' }) }
    '{0,7:F1}x  {1}  {2}' -f $f.x_real_time, $f.file, $said
}
$compiler = if ($r.compiler) { ", $($r.compiler)" } else { '' }
$encoder = if ($r.encoder) { "$($r.encoder), " } else { '' }
'AliceBench v1: {0:F1}x real time (piquito-cli {1}, {2}, {3}{4}, {5} threads{6})' -f $r.x_real_time, $r.piquito_cli, $r.model, $encoder, $r.backend, $r.threads, $compiler
if (@($r.files).Count -ne 12) { "  only $(@($r.files).Count) of the 12 chapters were timed"; exit 1 }
if ($missing) { "  $missing of the 12 chapters had no reference in alicebench\ref"; exit 1 }
$t = $r.reference
if ($t.identical -eq 12) { '  all 12 transcripts identical to the reference' }
else { '  {0} of 12 transcripts identical to the reference; WER {1:F3}% ({2} of {3} words), {4} character edit{5}' -f $t.identical, $t.wer, $t.word_errors, $t.words, $t.char_edits, $(if ($t.char_edits -eq 1) { '' } else { 's' }) }
