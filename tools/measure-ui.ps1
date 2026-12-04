# Cycle de vie de l'interface (#29) : temps d'ouverture, mémoire fenêtre ouverte, et restitution
# complète à la fermeture (processus terminé, aucun WebView2 résiduel).
# Usage : pwsh tools/measure-ui.ps1 -Exe ui/src-tauri/target/release/applinker-ui.exe
param([Parameter(Mandatory)] [string] $Exe)
$ErrorActionPreference = 'Stop'

# Profil isolé : la mesure ne lit ni n'écrit la configuration de l'utilisateur.
$env:LOCALAPPDATA = Join-Path ([IO.Path]::GetTempPath()) "applinker-ui-measure-$PID"
New-Item -ItemType Directory -Force $env:LOCALAPPDATA | Out-Null
$name = [IO.Path]::GetFileName($Exe)

function WebViews {
    # Processus WebView2 rattachés à l'interface (ils portent le nom de l'exe hôte).
    Get-CimInstance Win32_Process -Filter "Name = 'msedgewebview2.exe'" |
        Where-Object { $_.CommandLine -like "*--webview-exe-name=$name*" }
}

$watch = [Diagnostics.Stopwatch]::StartNew()
$proc = Start-Process -FilePath $Exe -PassThru
# Fenêtre visible = page peinte (elle est créée masquée et montrée par la page).
while ($proc.MainWindowHandle -eq 0 -and $watch.ElapsedMilliseconds -lt 15000 -and -not $proc.HasExited) {
    Start-Sleep -Milliseconds 20
    $proc.Refresh()
}
$openMs = $watch.ElapsedMilliseconds
if ($proc.MainWindowHandle -eq 0) {
    "Interface : fenêtre non affichée en 15 s (WebView2 absent du runner ?), mesure impossible." |
        Tee-Object -Append $env:GITHUB_STEP_SUMMARY
    if (-not $proc.HasExited) { Stop-Process -Id $proc.Id -Force }
    exit 0
}
Start-Sleep -Seconds 3   # chargement terminé
$views = @(WebViews)
$uiMb = $proc.PrivateMemorySize64 / 1MB
$viewMb = ($views | ForEach-Object { (Get-Process -Id $_.ProcessId -ErrorAction SilentlyContinue).PrivateMemorySize64 } |
    Measure-Object -Sum).Sum / 1MB

[void]$proc.CloseMainWindow()
$closed = $proc.WaitForExit(5000)
Start-Sleep -Seconds 2   # les processus WebView2 suivent leur hôte
$left = @(WebViews)
$report = @(
    '### Interface : ouverture et fermeture',
    '',
    '| Mesure | Valeur | Cible |',
    '|---|---|---|',
    "| Ouverture (lancement → fenêtre affichée) | $openMs ms | < 500 ms |",
    ('| RAM privée, fenêtre ouverte (hôte + {0} WebView2) | {1:N1} Mo | — |' -f $views.Count, ($uiMb + $viewMb)),
    "| Processus terminé à la fermeture | $(if ($closed) { 'oui' } else { 'NON' }) | oui |",
    "| WebView2 restants après fermeture | $($left.Count) | 0 |"
)
$report | Tee-Object -Append $env:GITHUB_STEP_SUMMARY
if (-not $closed) { Stop-Process -Id $proc.Id -Force; "::error::l'interface ne s'est pas terminée à la fermeture"; exit 1 }
if ($left.Count -gt 0) { "::error::processus WebView2 résiduels après fermeture"; exit 1 }
if ($openMs -ge 500) { "::warning::ouverture de l'interface au-delà de 500 ms : $openMs ms" }
