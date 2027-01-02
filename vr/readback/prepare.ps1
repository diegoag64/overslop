# From the game root, with a clean production engine. Only writes below vr/target.
param([ValidateSet('measure','cached')][string]$Variant = 'measure')
$ErrorActionPreference = 'Stop'
$game = 'cf0486181c1d9b76b2bd904a56e88e03da783a8e'
$production = '0c76390c64aa561f51d0dba0ddfca777a05f0c57'
$upstream = '23af2f25e953615cd00b27aacacdd36a6fa76a34'
function Invoke-TrialGit {
    & git @args
    if ($LASTEXITCODE) { throw 'Git failed; fix: check the preceding diagnostic' }
}
if ((Invoke-TrialGit -C engine rev-parse HEAD) -ne $production -or
    (Invoke-TrialGit -C engine status --porcelain)) {
    throw "Unexpected engine; fix: use a clean production checkout at $production"
}
$relative = "vr/target/readback-$Variant"
$dir = Join-Path $PWD $relative
if (Test-Path -LiteralPath $dir) {
    throw "Trial already exists; fix: use a fresh task workspace"
}
New-Item -ItemType Directory -Path $dir | Out-Null
"OVERSLOP $game readback $Variant $dir" | Set-Content "$dir/owner.txt"
Invoke-TrialGit archive --format=tar "--output=$dir/game.tar" $game
tar -xf "$dir/game.tar" -C $dir
if ($LASTEXITCODE) { throw 'Extraction failed; fix: check tar and free disk space' }
Invoke-TrialGit clone -c core.longpaths=true --no-checkout --filter=blob:none https://github.com/expo/exact.git "$dir/engine"
Invoke-TrialGit -C "$dir/engine" checkout --detach $upstream
Copy-Item -LiteralPath engine/game/net -Recurse -Destination "$dir/net"
function Edit-TrialManifest($path, $from, $to) {
    $source = [IO.File]::ReadAllText($path)
    if (!$source.Contains($from)) { throw "Unexpected manifest; fix: check $path" }
    [IO.File]::WriteAllText($path, $source.Replace($from, $to))
}
Edit-TrialManifest "$dir/net/Cargo.toml" 'exact-game-core.workspace = true' 'exact-game-core = { path = "../engine/game/core" }'
Edit-TrialManifest "$dir/Cargo.toml" 'engine/game/net' 'net'
Edit-TrialManifest "$dir/Cargo.toml" $production $upstream
Invoke-TrialGit apply "--directory=$relative" "vr/readback/$Variant.patch"
if ($Variant -eq 'measure') {
    New-Item -ItemType Directory -Path "$dir/vr/examples" | Out-Null
    Copy-Item vr/readback/clear.rs "$dir/vr/examples/clear.rs"
}
Write-Output "Prepared $dir"
