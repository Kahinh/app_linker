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

Add-Type -Namespace Native -Name Win -MemberDefinition @'
public delegate bool EnumProc(System.IntPtr hwnd, System.IntPtr lParam);
[System.Runtime.InteropServices.DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc cb, System.IntPtr lParam);
[System.Runtime.InteropServices.DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(System.IntPtr hwnd, out uint pid);
[System.Runtime.InteropServices.DllImport("user32.dll")] public static extern bool IsWindowVisible(System.IntPtr hwnd);
[System.Runtime.InteropServices.DllImport("user32.dll", CharSet = System.Runtime.InteropServices.CharSet.Unicode)] public static extern int GetWindowText(System.IntPtr hwnd, System.Text.StringBuilder text, int max);
[System.Runtime.InteropServices.DllImport("user32.dll", CharSet = System.Runtime.InteropServices.CharSet.Unicode)] public static extern int GetClassName(System.IntPtr hwnd, System.Text.StringBuilder text, int max);
[System.Runtime.InteropServices.DllImport("user32.dll")] public static extern bool PostMessage(System.IntPtr hwnd, uint msg, System.IntPtr w, System.IntPtr l);
'@

function Windows([int] $processId) {
    # Fenêtres de premier niveau du processus : poignée, visibilité, titre, classe.
    $found = [Collections.Generic.List[object]]::new()
    $cb = [Native.Win+EnumProc] {
        param($hwnd, $l)
        $owner = 0
        [void][Native.Win]::GetWindowThreadProcessId($hwnd, [ref]$owner)
        if ($owner -eq $processId) {
            $title = [Text.StringBuilder]::new(256); $class = [Text.StringBuilder]::new(256)
            [void][Native.Win]::GetWindowText($hwnd, $title, 256)
            [void][Native.Win]::GetClassName($hwnd, $class, 256)
            $found.Add([pscustomobject]@{ Handle = $hwnd; Visible = [Native.Win]::IsWindowVisible($hwnd); Title = "$title"; Class = "$class" })
        }
        $true
    }
    [void][Native.Win]::EnumWindows($cb, [IntPtr]::Zero)
    $found
}

function MainWindow([int] $processId) {
    # La fenêtre de l'interface, une fois affichée (créée masquée, montrée par la page peinte).
    Windows $processId | Where-Object { $_.Visible -and $_.Title -eq 'App Linker' } | Select-Object -First 1
}

$watch = [Diagnostics.Stopwatch]::StartNew()
$proc = Start-Process -FilePath $Exe -PassThru
$main = $null
while (-not $main -and $watch.ElapsedMilliseconds -lt 15000 -and -not $proc.HasExited) {
    Start-Sleep -Milliseconds 20
    $main = MainWindow $proc.Id
}
$openMs = $watch.ElapsedMilliseconds
Windows $proc.Id | Format-Table -AutoSize | Out-String | Write-Host
if (-not $main) {
    "Interface : fenêtre non affichée en 15 s (WebView2 absent du runner ?), mesure impossible." |
        Tee-Object -Append $env:GITHUB_STEP_SUMMARY
    if (-not $proc.HasExited) { Stop-Process -Id $proc.Id -Force }
    exit 0
}
Start-Sleep -Seconds 3   # chargement terminé
$views = @(WebViews)
$proc.Refresh()
$uiMb = $proc.PrivateMemorySize64 / 1MB
$viewMb = ($views | ForEach-Object { (Get-Process -Id $_.ProcessId -ErrorAction SilentlyContinue).PrivateMemorySize64 } |
    Measure-Object -Sum).Sum / 1MB

[void][Native.Win]::PostMessage($main.Handle, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero)   # WM_CLOSE, comme le bouton ×
$closed = $proc.WaitForExit(10000)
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
if (-not $closed) { Windows $proc.Id | Format-Table -AutoSize | Out-String | Write-Host; Stop-Process -Id $proc.Id -Force; "::error::l'interface ne s'est pas terminée à la fermeture"; exit 1 }
if ($left.Count -gt 0) { "::error::processus WebView2 résiduels après fermeture"; exit 1 }
if ($openMs -ge 500) { "::warning::ouverture de l'interface au-delà de 500 ms : $openMs ms" }
