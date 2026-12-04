# Banc de cycles (#38) : le vrai résident, des apps factices, N cycles d'ouverture et de fermeture.
# Usage : pwsh tools/bench-cycles.ps1 -Exe target/release/applinker.exe `
#           -FakeApp target/release/examples/fakeapp.exe [-Cycles 100]
#
# Deux dossiers partagent une app :
#   « Principal » (mode Principal) : bench-main lance bench-tool et bench-shared ;
#   « Groupe » (mode Groupe, fermeture à la dernière app de l'utilisateur) : bench-group, bench-shared.
# Un cycle : l'utilisateur ouvre bench-main (deux fois un cycle sur deux : multicompte), puis
# bench-group ; il ferme les principales (bench-tool doit se fermer, bench-shared rester : le
# Groupe la requiert encore), puis bench-group (bench-shared doit se fermer).
# Relevés : délai de lancement des apps liées, anomalies, RAM privée et handles du résident
# après échauffement puis à la fin (fuites).
#
# Endurance (#128) : -Rounds N -PauseSeconds S enchaîne N rondes de -Cycles cycles séparées
# chacune de S secondes de repos ; RAM privée, handles et threads sont relevés après chaque ronde.
param(
    [Parameter(Mandatory)] [string] $Exe,
    [Parameter(Mandatory)] [string] $FakeApp,
    [int] $Cycles = 100,
    [int] $Rounds = 1,
    [int] $PauseSeconds = 0
)
$ErrorActionPreference = 'Stop'
$Exe = (Resolve-Path $Exe).Path
$FakeApp = (Resolve-Path $FakeApp).Path

# Profil isolé : rien de l'utilisateur n'est lu ni écrit.
$root = Join-Path ([IO.Path]::GetTempPath()) "applinker-bench-$PID"
$env:LOCALAPPDATA = $root
# Journal détaillé du résident et chronologie du banc, gardés si le banc échoue.
$env:APPLINKER_LOG = 'debug'
$evidence = if ($env:RUNNER_TEMP) { Join-Path $env:RUNNER_TEMP 'bench-evidence' } else { Join-Path $root 'evidence' }
New-Item -ItemType Directory -Force $evidence | Out-Null
$timeline = Join-Path $evidence 'timeline.log'
function Mark($text) {
    $line = "{0} {1}" -f [DateTime]::UtcNow.ToString('yyyy-MM-ddTHH:mm:ss.fffZ'), $text
    Add-Content -Path $timeline -Value $line
}
function Anomaly($text) {
    $anomalies.Add($text)
    $state = ($names | ForEach-Object { "$_=$((Running $_).Count)" }) -join ' '
    Mark "ANOMALIE $text ($state)"
}
$bin = Join-Path $root 'bin'
$configDir = Join-Path $root 'AppLinker\config'
New-Item -ItemType Directory -Force $bin, $configDir | Out-Null

$names = 'bench-main', 'bench-tool', 'bench-shared', 'bench-group'
$path = @{}
foreach ($name in $names) {
    $path[$name] = Join-Path $bin "$name.exe"
    Copy-Item $FakeApp $path[$name]
}

function App($id) { @{ id = $id; name = $id; launch = @{ exe = $path[$id] }; forceKill = $true } }
$config = @{
    schemaVersion = 1
    settings = @{ startWithWindows = $false; notifyErrors = $false; closeDelayMs = 0; language = 'fr' }
    apps = @($names | ForEach-Object { App $_ })
    folders = @(
        @{ id = 'principal'; name = 'Principal'; mode = 'main'; mainApp = 'bench-main'
           items = @('bench-main', 'bench-tool', 'bench-shared') },
        @{ id = 'groupe'; name = 'Groupe'; mode = 'group'; closePolicy = 'lastTrigger'
           items = @('bench-group', 'bench-shared') }
    )
}
$config | ConvertTo-Json -Depth 6 | Set-Content -Encoding utf8 (Join-Path $configDir 'config.json')

function Running($name) { @(Get-Process -Name $name -ErrorAction SilentlyContinue) }

# Attend que `$name` compte `$count` processus ; renvoie le délai en ms, ou -1 au-delà du délai.
function WaitFor($name, $count, $timeoutMs = 15000) {
    $watch = [Diagnostics.Stopwatch]::StartNew()
    while ($watch.ElapsedMilliseconds -lt $timeoutMs) {
        if ((Running $name).Count -eq $count) { return $watch.ElapsedMilliseconds }
        Start-Sleep -Milliseconds 25
    }
    -1
}

# App Linker détecte une app quand sa fenêtre apparaît (shell hook, étude #3) : attendre la fenêtre,
# plus une marge pour la livraison du message, comme le ferait un utilisateur qui la voit s'ouvrir.
function WaitWindow($name, $timeoutMs = 15000) {
    $watch = [Diagnostics.Stopwatch]::StartNew()
    while ($watch.ElapsedMilliseconds -lt $timeoutMs) {
        $shown = @(Running $name | Where-Object { $_.Refresh(); $_.MainWindowHandle -ne 0 })
        if ($shown.Count -gt 0) { Start-Sleep -Milliseconds 300; return $true }
        Start-Sleep -Milliseconds 25
    }
    $false
}

function CloseWindows($name) {
    foreach ($p in Running $name) { [void] $p.CloseMainWindow() }
}

$resident = Start-Process -FilePath $Exe -ArgumentList '--background' -PassThru
Start-Sleep -Seconds 5
$warmup = [math]::Min(5, $Cycles)
$anomalies = [Collections.Generic.List[string]]::new()
$latencies = [Collections.Generic.List[double]]::new()
$before = $null
$watch = [Diagnostics.Stopwatch]::StartNew()

$total = $Cycles * $Rounds
$samples = [Collections.Generic.List[object]]::new()
for ($i = 1; $i -le $total; $i++) {
    Mark "cycle $i"
    if ($i -eq $warmup + 1) {
        $resident.Refresh()
        $before = @{ private = $resident.PrivateMemorySize64; handles = $resident.HandleCount }
    }
    $mains = if ($i % 2) { 1 } else { 2 }
    Mark "ouvre $mains principale(s)"
    for ($m = 0; $m -lt $mains; $m++) { Start-Process $path['bench-main'] | Out-Null }
    $tool = WaitFor 'bench-tool' 1
    $shared = WaitFor 'bench-shared' 1
    if ($tool -lt 0 -or $shared -lt 0) { Anomaly("cycle $i : apps liées non lancées") }
    else { $latencies.Add([math]::Max($tool, $shared)) }
    if ((WaitFor 'bench-main' $mains 2000) -lt 0) { Anomaly("cycle $i : $mains principale(s) attendue(s)") }

    Mark 'ouvre bench-group'
    Start-Process $path['bench-group'] | Out-Null
    if (-not (WaitWindow 'bench-group')) { Anomaly("cycle $i : fenêtre de bench-group jamais affichée") }
    if ((Running 'bench-shared').Count -ne 1) { Anomaly("cycle $i : app partagée relancée") }

    Mark 'ferme les principales'
    CloseWindows 'bench-main'
    if ((WaitFor 'bench-tool' 0) -lt 0) { Anomaly("cycle $i : bench-tool pas fermée avec la principale") }
    Start-Sleep -Milliseconds 500
    if ((Running 'bench-shared').Count -ne 1) { Anomaly("cycle $i : app partagée fermée alors que le Groupe la requiert") }

    Mark 'ferme bench-group'
    CloseWindows 'bench-group'
    if ((WaitFor 'bench-shared' 0) -lt 0) { Anomaly("cycle $i : app partagée pas fermée avec le Groupe") }

    # Un état incohérent ne doit pas fausser les cycles suivants.
    foreach ($name in $names) { Running $name | Stop-Process -Force -ErrorAction SilentlyContinue }

    if ($Rounds -gt 1 -and $i % $Cycles -eq 0) {
        Start-Sleep -Seconds 2
        $resident.Refresh()
        if ($resident.HasExited) { Anomaly("cycle $i : résident arrêté"); break }
        $samples.Add([pscustomobject]@{
            round = $i / $Cycles; minutes = [math]::Round($watch.Elapsed.TotalMinutes)
            private = $resident.PrivateMemorySize64; handles = $resident.HandleCount
            threads = $resident.Threads.Count })
        Mark ("ronde {0} : {1:N2} Mo, {2} handles" -f ($i / $Cycles), ($resident.PrivateMemorySize64 / 1MB), $resident.HandleCount)
        if ($i -lt $total) { Start-Sleep -Seconds $PauseSeconds }
    }
}
$seconds = $watch.Elapsed.TotalSeconds
Start-Sleep -Seconds 2
$resident.Refresh()
$alive = -not $resident.HasExited
$after = @{ private = $resident.PrivateMemorySize64; handles = $resident.HandleCount }
if ($alive) { Stop-Process -Id $resident.Id -Force }

$sorted = @($latencies | Sort-Object)
$median = if ($sorted.Count) { $sorted[[int][math]::Floor(($sorted.Count - 1) / 2)] } else { 0 }
$p95 = if ($sorted.Count) { $sorted[[int][math]::Floor(($sorted.Count - 1) * 0.95)] } else { 0 }
$deltaKb = ($after.private - $before.private) / 1KB
$deltaHandles = $after.handles - $before.handles
$report = @(
    "### Cycles d'ouverture et de fermeture ($total cycles, $([math]::Round($seconds)) s)",
    '',
    '| Mesure | Valeur |',
    '|---|---|',
    "| Résident vivant à la fin | $(if ($alive) { 'oui' } else { 'NON' }) |",
    "| Anomalies | $($anomalies.Count) |",
    "| Lancement des apps liées (médiane / p95) | $median ms / $p95 ms |",
    ('| RAM privée après {0} cycles d''échauffement → fin | {1:N2} Mo → {2:N2} Mo ({3:+0;-0} Ko) |' -f $warmup, ($before.private / 1MB), ($after.private / 1MB), $deltaKb),
    ('| Handles après échauffement → fin | {0} → {1} ({2:+0;-0}) |' -f $before.handles, $after.handles, $deltaHandles)
)
if ($samples.Count) {
    $report += @('', "#### Endurance : $Rounds rondes de $Cycles cycles, $PauseSeconds s de repos entre deux", '',
        '| Ronde | Minutes | RAM privée | Handles | Threads |', '|---|---|---|---|---|')
    $report += $samples | ForEach-Object { '| {0} | {1} | {2:N2} Mo | {3} | {4} |' -f $_.round, $_.minutes, ($_.private / 1MB), $_.handles, $_.threads }
}
$report | Tee-Object -Append $env:GITHUB_STEP_SUMMARY
$anomalies | Select-Object -First 20 | ForEach-Object { "- $_" } | Tee-Object -Append $env:GITHUB_STEP_SUMMARY
Copy-Item (Join-Path $root 'AppLinker\logs\applinker*.log') $evidence -ErrorAction SilentlyContinue
# Traces des cycles en anomalie, dans la sortie du job (lisibles sans télécharger l'artefact).
$marks = @(Get-Content $timeline -ErrorAction SilentlyContinue)
$logLines = @(Get-Content (Join-Path $evidence 'applinker.log') -ErrorAction SilentlyContinue)
foreach ($cycle in ($anomalies | ForEach-Object { [int](($_ -split ' ')[1]) } | Select-Object -Unique -First 3)) {
    $from = ($marks | Where-Object { $_ -like "* cycle $cycle" } | Select-Object -First 1) -split ' ' | Select-Object -First 1
    $to = ($marks | Where-Object { $_ -like "* cycle $($cycle + 1)" } | Select-Object -First 1) -split ' ' | Select-Object -First 1
    if (-not $to) { $to = 'z' }
    "::group::Traces du cycle $cycle"
    $marks + $logLines | Where-Object { $_ -ge $from -and $_ -lt $to } | Sort-Object
    '::endgroup::'
}
Remove-Item -Recurse -Force $root -ErrorAction SilentlyContinue

$failed = (-not $alive) -or $anomalies.Count -gt 0 -or $deltaHandles -gt 20 -or $deltaKb -gt 512
if ($failed) { "::error::banc de cycles : anomalies, arrêt du résident ou fuite (voir le résumé)"; exit 1 }
