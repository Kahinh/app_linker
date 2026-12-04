# Installe puis désinstalle réellement App Linker (#34) sur la machine courante, et vérifie :
# fichiers, raccourci, entrée « Applications installées », démarrage avec Windows, données
# conservées ou supprimées selon le choix. À lancer sur un runner jetable (CI Windows).
param([string] $Releases = 'releases')
$ErrorActionPreference = 'Stop'

$setup = Get-ChildItem $Releases -Filter '*Setup.exe' | Select-Object -First 1
if (-not $setup) { throw "aucun Setup.exe dans $Releases" }
$root = Join-Path $env:LOCALAPPDATA 'AppLinker.App'
$data = Join-Path $env:LOCALAPPDATA 'AppLinker'
$config = Join-Path $data 'config\config.json'
$runKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$shortcut = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\App Linker.lnk'
$results = [Collections.Generic.List[object]]::new()

function Check([string] $what, [bool] $ok) {
    $results.Add([pscustomobject]@{ What = $what; Ok = $ok })
}
function Wait-Until([scriptblock] $condition, [int] $ms = 15000) {
    $watch = [Diagnostics.Stopwatch]::StartNew()
    while (-not (& $condition) -and $watch.ElapsedMilliseconds -lt $ms) { Start-Sleep -Milliseconds 200 }
    [bool] (& $condition)
}
function Uninstall-Entry {
    Get-ChildItem 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall' |
        Get-ItemProperty | Where-Object { $_.DisplayName -eq 'App Linker' } | Select-Object -First 1
}
function Run-Value { (Get-ItemProperty $runKey -ErrorAction SilentlyContinue).AppLinker }
function Resident-Running { [bool] (Get-Process applinker -ErrorAction SilentlyContinue) }

function Install([string] $label) {
    $watch = [Diagnostics.Stopwatch]::StartNew()
    $p = Start-Process $setup.FullName -ArgumentList '--silent' -Wait -PassThru
    Check "$label : installateur terminé sans erreur ($($watch.ElapsedMilliseconds) ms)" ($p.ExitCode -eq 0)
    Check "$label : binaires dans AppLinker.App\current" ((Test-Path "$root\current\applinker.exe") -and (Test-Path "$root\current\applinker-ui.exe"))
    Check "$label : raccourci du menu Démarrer" (Test-Path $shortcut)
    $entry = Uninstall-Entry
    Check "$label : entrée « Applications installées » (sans droits admin, HKCU)" ([bool] $entry)
    # En mode silencieux, Velopack ne lance pas l'app : on la lance comme il le fait après une
    # installation normale (premier lancement), ce qui ouvre aussi la fenêtre de bienvenue.
    $env:VELOPACK_FIRSTRUN = 'true'
    Start-Process "$root\current\applinker.exe"
    Remove-Item Env:VELOPACK_FIRSTRUN
    Check "$label : résident démarré" (Wait-Until { Resident-Running })
    Check "$label : fenêtre de bienvenue ouverte au premier lancement" (Wait-Until { [bool] (Get-Process applinker-ui -ErrorAction SilentlyContinue) })
    $expected = "`"$root\current\applinker.exe`" --background"
    Check "$label : démarrage avec Windows vers current\applinker.exe" (Wait-Until { (Run-Value) -eq $expected })
}

function Uninstall([string] $label, [string] $choice) {
    $env:APPLINKER_UNINSTALL_DATA = $choice
    $p = Start-Process "$root\Update.exe" -ArgumentList '--uninstall', '--silent' -Wait -PassThru
    Remove-Item Env:APPLINKER_UNINSTALL_DATA
    Check "$label : désinstallation terminée sans erreur" ($p.ExitCode -eq 0)
    Check "$label : résident arrêté" (Wait-Until { -not (Resident-Running) })
    Check "$label : fenêtre de bienvenue fermée" (Wait-Until { -not (Get-Process applinker-ui -ErrorAction SilentlyContinue) })
    Check "$label : démarrage avec Windows retiré" (-not (Run-Value))
    Check "$label : entrée « Applications installées » retirée" (-not (Uninstall-Entry))
    Check "$label : binaires retirés" (Wait-Until { -not (Test-Path "$root\current\applinker.exe") })
    Check "$label : raccourci retiré" (-not (Test-Path $shortcut))
}

# Une configuration existante (préversion portable) doit être reprise puis conservée.
New-Item -ItemType Directory -Force (Split-Path $config) | Out-Null
'{ "schemaVersion": 1 }' | Set-Content $config

Install 'Installation'
Check 'Installation : configuration existante intacte' (Test-Path $config)
Uninstall 'Désinstallation (conserver)' 'keep'
Check 'Désinstallation (conserver) : configuration conservée' (Test-Path $config)

Install 'Réinstallation'
Uninstall 'Désinstallation (supprimer)' 'remove'
Check 'Désinstallation (supprimer) : données supprimées' (-not (Test-Path $data))

$size = { param($pattern) (Get-ChildItem $Releases -Filter $pattern | Measure-Object Length -Sum).Sum / 1MB }
$lines = @('### Installateur', '', '| Vérification | Résultat |', '|---|---|')
$lines += $results | ForEach-Object { "| $($_.What) | $(if ($_.Ok) { 'oui' } else { '**NON**' }) |" }
$lines += '', ('Taille : Setup.exe {0:N1} Mo · paquet complet {1:N1} Mo' -f (& $size '*Setup.exe'), (& $size '*-full.nupkg'))
$lines | Tee-Object -Append $env:GITHUB_STEP_SUMMARY
if ($results | Where-Object { -not $_.Ok }) {
    Get-ChildItem $root -Recurse -ErrorAction SilentlyContinue | Select-Object -First 40 FullName | Out-Host
    Get-ChildItem $root, $env:TEMP -Filter '*.log' -Recurse -Depth 2 -ErrorAction SilentlyContinue |
        Where-Object Name -Match 'velopack' | ForEach-Object { "== $($_.FullName)"; Get-Content $_ -Tail 60 } | Out-Host
    '::error::installation ou désinstallation incorrecte'
    exit 1
}
