# Essai réel de la mise à jour automatique (#35, ADR 0002) sur la machine courante (runner
# jetable) : installe la version N, publie N+1 sur un flux local signé par une clé jetable, puis
# vérifie qu'un manifeste altéré est refusé et qu'un manifeste valide est installé au démarrage
# d'App Linker, qui redémarre tout seul.
# L'interface doit être compilée avec `--features update-test-feed` et la clé publique de -Key.
# Usage : pwsh tools/test-update.ps1 -Resident bin/applinker.exe -Ui bin-test/applinker-ui.exe -Key update-test.key
param(
    [Parameter(Mandatory)] [string] $Resident,
    [Parameter(Mandatory)] [string] $Ui,
    [Parameter(Mandatory)] [string] $Key,
    [string] $Password = 'dryrun'
)
$ErrorActionPreference = 'Stop'

$run = if ($env:GITHUB_RUN_NUMBER) { $env:GITHUB_RUN_NUMBER } else { '0' }
$old = "0.1.0-update.$run"
$new = "0.1.1-update.$run"
$root = Join-Path $env:LOCALAPPDATA 'AppLinker.App'
$data = Join-Path $env:LOCALAPPDATA 'AppLinker'
$work = Join-Path ([IO.Path]::GetTempPath()) "applinker-update-$PID"
$feed = Join-Path $work 'feed'
$results = [Collections.Generic.List[object]]::new()

function Check([string] $what, [bool] $ok) {
    $results.Add([pscustomobject]@{ What = $what; Ok = $ok })
}
function Wait-Until([scriptblock] $condition, [int] $ms) {
    $watch = [Diagnostics.Stopwatch]::StartNew()
    while (-not (& $condition) -and $watch.ElapsedMilliseconds -lt $ms) { Start-Sleep -Milliseconds 500 }
    [bool] (& $condition)
}
function Installed-Version {
    $manifest = Join-Path $root 'current\sq.version'
    if (-not (Test-Path $manifest)) { return '' }
    ([xml] (Get-Content $manifest -Raw)).package.metadata.version
}
function Resident { Get-Process applinker -ErrorAction SilentlyContinue | Select-Object -First 1 }
function Updating { [bool] (Get-Process applinker-ui -ErrorAction SilentlyContinue) }
function Start-Resident {
    Start-Process (Join-Path $root 'current\applinker.exe') -ArgumentList '--background'
    Wait-Until { [bool] (Resident) } 15000 | Out-Null
}

# Deux versions des mêmes binaires : Velopack compare les versions des paquets, pas leur contenu.
New-Item -ItemType Directory -Force $feed | Out-Null
./tools/package.ps1 -Version $old -Resident $Resident -Ui $Ui -Out (Join-Path $work 'old')
./tools/package.ps1 -Version $new -Resident $Resident -Ui $Ui -Out $feed

$env:TAURI_SIGNING_PRIVATE_KEY = (Get-Content -Raw $Key).Trim()
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = $Password
Push-Location ui
npx tauri signer sign (Join-Path $feed 'releases.win.json') | Out-Host
$signed = $LASTEXITCODE -eq 0
Pop-Location
Remove-Item Env:TAURI_SIGNING_PRIVATE_KEY, Env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD
if (-not $signed) { throw 'signature du manifeste impossible' }

$manifest = Join-Path $feed 'releases.win.json'
$genuine = Get-Content $manifest -Raw
$server = Start-Process python -ArgumentList '-m', 'http.server', '8765', '--bind', '127.0.0.1', '--directory', $feed -PassThru -WindowStyle Hidden
try {
    $setup = Get-ChildItem (Join-Path $work 'old') -Filter '*Setup.exe' | Select-Object -First 1
    $p = Start-Process $setup.FullName -ArgumentList '--silent' -Wait -PassThru
    Check "Version N installée ($old)" (($p.ExitCode -eq 0) -and ((Installed-Version) -eq $old))

    # 1. Manifeste altéré après signature : refusé, rien n'est téléchargé ni installé.
    Set-Content $manifest ($genuine.TrimEnd() + ' ') -NoNewline
    Start-Resident
    Check 'Manifeste altéré : recherche lancée au démarrage' (Wait-Until { Updating } 10000)
    Check 'Manifeste altéré : recherche terminée' (Wait-Until { -not (Updating) } 90000)
    $downloaded = Get-ChildItem (Join-Path $root 'packages') -Filter "*$new*" -ErrorAction SilentlyContinue
    Check 'Manifeste altéré : rien téléchargé, version N conservée' ((-not $downloaded) -and ((Installed-Version) -eq $old))
    Check 'Manifeste altéré : résident toujours en marche' ([bool] (Resident))
    Stop-Process -Name applinker -Force -ErrorAction SilentlyContinue
    Wait-Until { -not (Resident) } 10000 | Out-Null

    # 2. Manifeste authentique : N+1 installée au démarrage, puis App Linker redémarre seul.
    Set-Content $manifest $genuine -NoNewline
    $watch = [Diagnostics.Stopwatch]::StartNew()
    Start-Resident
    $first = (Resident).Id
    Check "Manifeste signé : version N+1 installée ($new)" (Wait-Until { (Installed-Version) -eq $new } 180000)
    $restarted = Wait-Until { $r = Resident; $r -and $r.Id -ne $first -and $r.Path -eq (Join-Path $root 'current\applinker.exe') } 60000
    Check "Manifeste signé : App Linker redémarré tout seul ($($watch.ElapsedMilliseconds) ms)" $restarted
    Check 'Après redémarrage : plus rien à installer' (Wait-Until { -not (Updating) } 90000)
    Check 'Après redémarrage : version N+1 conservée' ((Installed-Version) -eq $new)
}
finally {
    Stop-Process -Id $server.Id -Force -ErrorAction SilentlyContinue
    # Journaux mis de côté : la désinstallation efface les données.
    Copy-Item (Join-Path $data 'logs') (Join-Path $work 'logs') -Recurse -ErrorAction SilentlyContinue
    $env:APPLINKER_UNINSTALL_DATA = 'remove'
    if (Test-Path "$root\Update.exe") {
        Start-Process "$root\Update.exe" -ArgumentList '--uninstall', '--silent' -Wait | Out-Null
    }
    Remove-Item Env:APPLINKER_UNINSTALL_DATA
}

$lines = @('### Mise à jour automatique', '', '| Vérification | Résultat |', '|---|---|')
$lines += $results | ForEach-Object { "| $($_.What) | $(if ($_.Ok) { 'oui' } else { '**NON**' }) |" }
$lines | Tee-Object -Append $env:GITHUB_STEP_SUMMARY
if ($results | Where-Object { -not $_.Ok }) {
    Get-ChildItem (Join-Path $work 'logs'), $env:TEMP -Filter '*.log' -Recurse -Depth 2 -ErrorAction SilentlyContinue |
        ForEach-Object { "== $($_.FullName)"; Get-Content $_ -Tail 60 } | Out-Host
    '::error::mise à jour automatique incorrecte'
    exit 1
}
Remove-Item $work -Recurse -Force -ErrorAction SilentlyContinue
