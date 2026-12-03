# Mesure indicative du résident au repos (#49) : RAM privée, working set, CPU moyen, handles, threads.
# Usage : pwsh tools/measure-idle.ps1 -Exe target/release/applinker.exe [-Seconds 60]
# Budgets : docs/perf-budget (skill perf-budget) — RAM privée < 20 Mo, CPU moyen < 0,1 %.
param(
    [Parameter(Mandatory)] [string] $Exe,
    [int] $Seconds = 60
)
$ErrorActionPreference = 'Stop'

# Profil isolé : la mesure ne lit ni n'écrit la configuration de l'utilisateur.
$env:LOCALAPPDATA = Join-Path ([IO.Path]::GetTempPath()) "applinker-measure-$PID"
New-Item -ItemType Directory -Force $env:LOCALAPPDATA | Out-Null

$proc = Start-Process -FilePath $Exe -ArgumentList '--background' -PassThru
Start-Sleep -Seconds 10   # fin de l'initialisation
$proc.Refresh()
if ($proc.HasExited) {
    "Mesure au repos : le résident s'est arrêté (code $($proc.ExitCode)), mesure impossible sur ce runner." |
        Tee-Object -Append $env:GITHUB_STEP_SUMMARY
    exit 0
}
$cpu0 = $proc.TotalProcessorTime
$t0 = Get-Date
Start-Sleep -Seconds $Seconds
$proc.Refresh()
$elapsed = ((Get-Date) - $t0).TotalSeconds
$cpuPct = 100 * ($proc.TotalProcessorTime - $cpu0).TotalSeconds / $elapsed / [Environment]::ProcessorCount
$privateMb = $proc.PrivateMemorySize64 / 1MB
$wsMb = $proc.WorkingSet64 / 1MB
$report = @(
    "### Résident au repos ($Seconds s, indicatif)",
    '',
    '| Mesure | Valeur | Budget |',
    '|---|---|---|',
    ('| RAM privée | {0:N1} Mo | < 20 Mo |' -f $privateMb),
    ('| Working set | {0:N1} Mo | — |' -f $wsMb),
    ('| CPU moyen | {0:N3} % | < 0,1 % |' -f $cpuPct),
    "| Handles | $($proc.HandleCount) | — |",
    "| Threads | $($proc.Threads.Count) | — |"
)
$report | Tee-Object -Append $env:GITHUB_STEP_SUMMARY
Stop-Process -Id $proc.Id -Force
if ($privateMb -ge 20) { "::warning::RAM privée au repos au-dessus du budget : $([math]::Round($privateMb, 1)) Mo" }
if ($cpuPct -ge 0.1) { "::warning::CPU moyen au repos au-dessus du budget : $([math]::Round($cpuPct, 3)) %" }
