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

function Cycle {
    # Une ouverture puis une fermeture ; $null si la fenêtre n'apparaît pas.
    $watch = [Diagnostics.Stopwatch]::StartNew()
    $proc = Start-Process -FilePath $Exe -PassThru
    $main = $null
    while (-not $main -and $watch.ElapsedMilliseconds -lt 30000 -and -not $proc.HasExited) {
        Start-Sleep -Milliseconds 20
        $main = MainWindow $proc.Id
    }
    $openMs = $watch.ElapsedMilliseconds
    if (-not $main) {
        Windows $proc.Id | Format-Table -AutoSize | Out-String | Write-Host
        if (-not $proc.HasExited) { Stop-Process -Id $proc.Id -Force }
        return $null
    }
    Start-Sleep -Seconds 3   # chargement terminé
    $views = @(WebViews)
    $proc.Refresh()
    $viewBytes = ($views | ForEach-Object { (Get-Process -Id $_.ProcessId -ErrorAction SilentlyContinue).PrivateMemorySize64 } |
        Measure-Object -Sum).Sum
    [void][Native.Win]::PostMessage($main.Handle, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero)   # WM_CLOSE, comme le bouton ×
    $closed = $proc.WaitForExit(10000)
    if (-not $closed) { Stop-Process -Id $proc.Id -Force }
    # Les processus WebView2 suivent leur hôte, plus ou moins vite selon la charge de la machine.
    $left = [Diagnostics.Stopwatch]::StartNew()
    while (@(WebViews).Count -gt 0 -and $left.ElapsedMilliseconds -lt 10000) { Start-Sleep -Milliseconds 200 }
    [pscustomobject]@{
        OpenMs = $openMs
        Views  = $views.Count
        RamMb  = ($proc.PrivateMemorySize64 + $viewBytes) / 1MB
        Closed = $closed
        Left   = @(WebViews).Count
    }
}

# Premier lancement à froid (WebView2 jamais démarré sur la machine), puis à chaud : l'usage courant.
$cold = Cycle
$warm = if ($cold) { Cycle }
if (-not $warm) {
    "Interface : fenêtre non affichée en 30 s." | Tee-Object -Append $env:GITHUB_STEP_SUMMARY
    Get-Content (Join-Path $env:LOCALAPPDATA 'AppLinker\logs\ui\applinker.log') -ErrorAction SilentlyContinue
    "::error::la fenêtre de l'interface ne s'est pas affichée"
    exit 1
}
$yes = { param($ok) if ($ok) { 'oui' } else { 'NON' } }
@(
    '### Interface : ouverture et fermeture',
    '',
    '| Mesure | À froid | À chaud | Cible |',
    '|---|---|---|---|',
    "| Ouverture (lancement → fenêtre affichée) | $($cold.OpenMs) ms | $($warm.OpenMs) ms | < 500 ms à chaud |",
    ('| RAM privée, fenêtre ouverte (hôte + WebView2) | {0:N1} Mo ({1}) | {2:N1} Mo ({3}) | — |' -f $cold.RamMb, $cold.Views, $warm.RamMb, $warm.Views),
    "| Processus terminé à la fermeture | $(& $yes $cold.Closed) | $(& $yes $warm.Closed) | oui |",
    "| WebView2 restants après fermeture | $($cold.Left) | $($warm.Left) | 0 |"
) | Tee-Object -Append $env:GITHUB_STEP_SUMMARY
# État de la page vu de l'intérieur (protocole de débogage de WebView2), sur un lancement à part
# pour ne pas fausser les mesures ci-dessus : la page a-t-elle joint le backend et affiché son contenu ?
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--remote-debugging-port=9223'
$diag = Start-Process -FilePath $Exe -PassThru
Start-Sleep -Seconds 6
try {
    $page = Invoke-RestMethod 'http://127.0.0.1:9223/json/list' | Where-Object type -eq 'page' | Select-Object -First 1
    $ws = [Net.WebSockets.ClientWebSocket]::new()
    $ws.ConnectAsync([Uri] $page.webSocketDebuggerUrl, [Threading.CancellationToken]::None).Wait()
    $expr = "JSON.stringify({ tauri: '__TAURI_INTERNALS__' in globalThis, text: (document.getElementById('app')?.innerText ?? '').slice(0, 200) })"
    $msg = @{ id = 1; method = 'Runtime.evaluate'; params = @{ expression = $expr } } | ConvertTo-Json -Compress
    $ws.SendAsync([ArraySegment[byte]] [Text.Encoding]::UTF8.GetBytes($msg), 'Text', $true, [Threading.CancellationToken]::None).Wait()
    $buffer = [byte[]]::new(65536)
    $got = $ws.ReceiveAsync([ArraySegment[byte]] $buffer, [Threading.CancellationToken]::None).Result
    $state = [Text.Encoding]::UTF8.GetString($buffer, 0, $got.Count)
    (@('', "Page : $($page.url)", '```', $state, '```')) | Tee-Object -Append $env:GITHUB_STEP_SUMMARY
}
catch { "Page non inspectée : $_" | Tee-Object -Append $env:GITHUB_STEP_SUMMARY }
Stop-Process -Id $diag.Id -Force -ErrorAction SilentlyContinue
Remove-Item Env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS

# Décomposition de la dernière ouverture (à chaud), d'après le journal de l'interface.
$log = Join-Path $env:LOCALAPPDATA 'AppLinker\logs\ui\applinker.log'
$lines = @(Get-Content $log -ErrorAction SilentlyContinue)
$from = [Array]::FindLastIndex([string[]] $lines, [Predicate[string]] { param($l) $l -match "ouverture de l'interface" })
$steps = if ($from -ge 0) { $lines[$from..($lines.Count - 1)] }
if ($steps) { (@('', '```') + $steps + '```') | Tee-Object -Append $env:GITHUB_STEP_SUMMARY }
if (-not ($cold.Closed -and $warm.Closed)) { "::error::l'interface ne s'est pas terminée à la fermeture"; exit 1 }
if ($cold.Left + $warm.Left -gt 0) { "::error::processus WebView2 résiduels après fermeture"; exit 1 }
if ($warm.OpenMs -ge 500) { "::warning::ouverture de l'interface à chaud au-delà de 500 ms : $($warm.OpenMs) ms" }
