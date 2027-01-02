# Run from the prepared measurement directory after building with vr/run.mjs.
$ErrorActionPreference = 'Stop'
$exe = Join-Path $PWD 'vr/target/debug/overslop-vr.exe'
$results = Join-Path $PWD 'vr/target/passes'
if ($env:EXACT_VK_VALIDATE -or $env:VK_INSTANCE_LAYERS -or $env:CARGO_TARGET_DIR) {
    throw 'Unexpected environment; fix: clear validation flags and CARGO_TARGET_DIR in this shell'
}
New-Item -ItemType Directory -Path $results | Out-Null
foreach ($i in 1,2,3) {
    foreach ($q in 'high','ultra') {
        foreach ($mode in @('ABC','BCA','CAB')[$i-1].ToCharArray()) {
            if (Get-Process vrserver,vrcompositor,*overslop* -ErrorAction SilentlyContinue) {
                throw 'GPU in use; fix: wait until playtests finish'
            }
            $env:CAPTURE = "$mode"
            $env:PAIRS = if ($mode -eq 'B') { '1080' } else { '540' }
            $key = "$results/$q$mode$i"
            $proc = Start-Process -FilePath $exe -ArgumentList '--bench',$q,'--spectator' -WindowStyle Normal -RedirectStandardOutput "$key.txt" -RedirectStandardError "$key.err" -PassThru
            $busy = $false
            while (!$proc.WaitForExit(950)) {
                if (Get-Process vrserver,vrcompositor,*overslop* -ErrorAction SilentlyContinue | Where-Object Id -ne $proc.Id) {
                    $busy = $true
                }
                nvidia-smi --query-gpu=utilization.gpu,memory.used,temperature.gpu,clocks.gr --format=csv,noheader,nounits | Add-Content "$key.gpu"
            }
            $proc.WaitForExit()
            if ($busy -or !(Select-String -Path "$key.txt" -Pattern '^D ' -Quiet) -or (Get-Item "$key.err").Length) {
                throw "Invalid pass $key; fix: check stderr and repeat on an idle desktop"
            }
            Get-Content "$key.txt" | Select-String '^Spectator on'
        }
    }
}
