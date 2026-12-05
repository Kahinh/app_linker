# Banc du mini-menu (#174) : le vrai résident ouvre et ferme N fois son mini-menu, comme au clic
# sur l'icône puis à Échap.
# Usage : pwsh tools/bench-flyout.ps1 -Exe target/release/applinker.exe `
#           -FakeApp target/release/examples/fakeapp.exe [-Cycles 200]
#
# Relevés :
#   - délai d'affichage (message de l'icône → fenêtre visible) et temps processeur par ouverture
#     (création, mise en page, icônes des apps, dessin, destruction) ;
#   - fuites : objets GDI, objets USER, handles et RAM privée après échauffement puis à la fin ;
#   - retour au repos : CPU du résident pendant 10 s une fois le mini-menu fermé (aucun minuteur).
param(
    [Parameter(Mandatory)] [string] $Exe,
    [Parameter(Mandatory)] [string] $FakeApp,
    [int] $Cycles = 200
)
$ErrorActionPreference = 'Stop'
$Exe = (Resolve-Path $Exe).Path
$FakeApp = (Resolve-Path $FakeApp).Path

Add-Type -Namespace Bench -Name Win32 -MemberDefinition @'
[DllImport("user32.dll", CharSet = CharSet.Unicode)]
public static extern IntPtr FindWindowW(string cls, string title);
[DllImport("user32.dll")]
public static extern bool PostMessageW(IntPtr hwnd, uint msg, UIntPtr wparam, IntPtr lparam);
[DllImport("user32.dll")]
public static extern bool IsWindowVisible(IntPtr hwnd);
[DllImport("user32.dll")]
public static extern uint GetGuiResources(IntPtr process, uint flags);
public delegate bool EnumProc(IntPtr hwnd, IntPtr param);
[DllImport("user32.dll")]
public static extern bool EnumWindows(EnumProc proc, IntPtr param);
[DllImport("user32.dll")]
public static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
[DllImport("user32.dll", CharSet = CharSet.Unicode)]
public static extern int GetClassNameW(IntPtr hwnd, System.Text.StringBuilder name, int size);
/// Classes des fenêtres de premier niveau d'un processus (diagnostic).
public static string ClassesOf(uint pid) {
    var found = new System.Collections.Generic.List<string>();
    EnumWindows((h, p) => {
        uint owner; GetWindowThreadProcessId(h, out owner);
        if (owner == pid) { var b = new System.Text.StringBuilder(256); GetClassNameW(h, b, 256); found.Add(b.ToString()); }
        return true;
    }, IntPtr.Zero);
    return string.Join(", ", found);
}
'@

# Profil isolé : rien de l'utilisateur n'est lu ni écrit.
$root = Join-Path ([IO.Path]::GetTempPath()) "applinker-flyout-$PID"
$env:LOCALAPPDATA = $root
$bin = Join-Path $root 'bin'
$configDir = Join-Path $root 'AppLinker\config'
New-Item -ItemType Directory -Force $bin, $configDir | Out-Null

# Contenu réaliste : 4 dossiers de 3 apps à icône (les exe factices), un dossier manuel.
$apps = 1..6 | ForEach-Object {
    # Pas `$exe` : PowerShell ignore la casse, ce serait `$Exe`, le résident.
    $appPath = Join-Path $bin "flyout-app-$_.exe"
    Copy-Item $FakeApp $appPath
    @{ id = "app$_"; name = "App $_"; launch = @{ exe = $appPath } }
}
$folders = 1..4 | ForEach-Object {
    @{ id = "f$_"; name = "Dossier $_"; mode = 'group'; autoLaunch = ($_ -ne 4)
       items = @("app$_", "app$($_ + 1)", "app$($_ + 2)") }
}
$config = @{
    schemaVersion = 1
    settings = @{ startWithWindows = $false; notifyErrors = $false; language = 'fr' }
    apps = @($apps)
    folders = @($folders)
}
$config | ConvertTo-Json -Depth 6 | Set-Content -Encoding utf8 (Join-Path $configDir 'config.json')

$WM_APP = 0x8000
$MSG_TRAY = $WM_APP + 1
$NIN_SELECT = 0x400
$WM_KEYDOWN = 0x100
$VK_ESCAPE = 0x1B
# Garde du résident : un clic sur l'icône juste après la fermeture ne rouvre pas le mini-menu.
$reopenGuardMs = 450

function Flyout { [Bench.Win32]::FindWindowW('AppLinker.Flyout', [NullString]::Value) }

function WaitUntil([scriptblock] $done, $timeoutMs = 3000) {
    $watch = [Diagnostics.Stopwatch]::StartNew()
    while ($watch.ElapsedMilliseconds -lt $timeoutMs) {
        if (& $done) { return $watch.Elapsed.TotalMilliseconds }
        Start-Sleep -Milliseconds 1
    }
    -1
}

function Sample($p) {
    $p.Refresh()
    @{
        gdi = [Bench.Win32]::GetGuiResources($p.Handle, 0)
        user = [Bench.Win32]::GetGuiResources($p.Handle, 1)
        handles = $p.HandleCount
        private = $p.PrivateMemorySize64
        cpu = $p.TotalProcessorTime
    }
}

$resident = Start-Process -FilePath $Exe -ArgumentList '--background' -PassThru
# `[NullString]` : un `$null` deviendrait "" et ne trouverait que les fenêtres sans titre.
function Resident { [Bench.Win32]::FindWindowW('AppLinker.Resident', [NullString]::Value) }
$ready = WaitUntil { (Resident) -ne [IntPtr]::Zero } 15000
$window = Resident
if ($ready -lt 0) {
    $resident.Refresh()
    "::error::banc du mini-menu : fenêtre du résident introuvable (résident arrêté : $($resident.HasExited))"
    "Fenêtres du résident : $([Bench.Win32]::ClassesOf([uint32] $resident.Id))"
    Get-Content (Join-Path $root 'AppLinker\logs\applinker.log') -ErrorAction SilentlyContinue | Select-Object -Last 30
    Stop-Process -Id $resident.Id -Force -ErrorAction SilentlyContinue
    exit 1
}
Start-Sleep -Seconds 2   # fin de l'initialisation

$warmup = [math]::Min(10, $Cycles)
$latencies = [Collections.Generic.List[double]]::new()
$anomalies = [Collections.Generic.List[string]]::new()
$before = $null
for ($i = 1; $i -le $Cycles; $i++) {
    if ($i -eq $warmup + 1) { $before = Sample $resident }
    [void] [Bench.Win32]::PostMessageW($window, $MSG_TRAY, [UIntPtr]::Zero, [IntPtr] $NIN_SELECT)
    $shown = WaitUntil { $f = Flyout; $f -ne [IntPtr]::Zero -and [Bench.Win32]::IsWindowVisible($f) }
    if ($shown -lt 0) { $anomalies.Add("cycle $i : mini-menu jamais affiché"); continue }
    if ($i -gt $warmup) { $latencies.Add($shown) }
    [void] [Bench.Win32]::PostMessageW((Flyout), $WM_KEYDOWN, [UIntPtr] $VK_ESCAPE, [IntPtr]::Zero)
    if ((WaitUntil { (Flyout) -eq [IntPtr]::Zero }) -lt 0) { $anomalies.Add("cycle $i : mini-menu pas fermé") }
    Start-Sleep -Milliseconds $reopenGuardMs
}
Start-Sleep -Seconds 1
$after = Sample $resident
# Retour au repos : plus rien ne doit tourner une fois le mini-menu fermé.
Start-Sleep -Seconds 10
$rest = Sample $resident
$resident.Refresh()
$alive = -not $resident.HasExited
if ($alive) { Stop-Process -Id $resident.Id -Force }
Remove-Item -Recurse -Force $root -ErrorAction SilentlyContinue

$measured = $Cycles - $warmup
$sorted = @($latencies | Sort-Object)
$median = if ($sorted.Count) { $sorted[[int][math]::Floor(($sorted.Count - 1) / 2)] } else { 0 }
$p95 = if ($sorted.Count) { $sorted[[int][math]::Floor(($sorted.Count - 1) * 0.95)] } else { 0 }
# Le résident ne fait rien d'autre pendant le banc : son temps processeur est celui du mini-menu.
$cpuPerOpen = ($after.cpu - $before.cpu).TotalMilliseconds / [math]::Max(1, $measured)
$restCpuMs = ($rest.cpu - $after.cpu).TotalMilliseconds
$delta = @{
    gdi = [int] $after.gdi - [int] $before.gdi
    user = [int] $after.user - [int] $before.user
    handles = $after.handles - $before.handles
    kb = ($after.private - $before.private) / 1KB
}
@(
    "### Mini-menu ($Cycles ouvertures et fermetures, $warmup d'échauffement)",
    '',
    '| Mesure | Valeur |',
    '|---|---|',
    "| Résident vivant à la fin | $(if ($alive) { 'oui' } else { 'NON' }) |",
    "| Anomalies | $($anomalies.Count) |",
    ('| Affichage après le clic (médiane / p95) | {0:N1} ms / {1:N1} ms |' -f $median, $p95),
    ('| Temps processeur par ouverture (dessin compris) | {0:N2} ms |' -f $cpuPerOpen),
    ('| Objets GDI après échauffement → fin | {0} → {1} ({2:+0;-0}) |' -f $before.gdi, $after.gdi, $delta.gdi),
    ('| Objets USER après échauffement → fin | {0} → {1} ({2:+0;-0}) |' -f $before.user, $after.user, $delta.user),
    ('| Handles après échauffement → fin | {0} → {1} ({2:+0;-0}) |' -f $before.handles, $after.handles, $delta.handles),
    ('| RAM privée après échauffement → fin | {0:N2} Mo → {1:N2} Mo ({2:+0;-0} Ko) |' -f ($before.private / 1MB), ($after.private / 1MB), $delta.kb),
    ('| CPU du résident pendant 10 s de repos ensuite | {0:N0} ms |' -f $restCpuMs)
) | Tee-Object -Append $env:GITHUB_STEP_SUMMARY
$anomalies | Select-Object -First 20 | ForEach-Object { "- $_" } | Tee-Object -Append $env:GITHUB_STEP_SUMMARY

$leak = $delta.gdi -gt 2 -or $delta.user -gt 2 -or $delta.handles -gt 20 -or $delta.kb -gt 512
$failed = (-not $alive) -or $anomalies.Count -gt 0 -or $leak -or $restCpuMs -gt 50
if ($failed) { "::error::banc du mini-menu : anomalie, fuite ou activité au repos (voir le résumé)"; exit 1 }
