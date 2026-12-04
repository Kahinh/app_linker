# Empaquette App Linker avec Velopack (#34) : installateur per-user (Setup.exe), paquet complet
# (.nupkg) et manifeste des versions, dans -Out.
# Usage : pwsh tools/package.ps1 -Version 0.5.0 [-Resident …] [-Ui …] [-Out releases]
param(
    [Parameter(Mandatory)] [string] $Version,
    [string] $Resident = 'target/release/applinker.exe',
    [string] $Ui = 'ui/src-tauri/target/release/applinker-ui.exe',
    [string] $Out = 'releases'
)
$ErrorActionPreference = 'Stop'

# Outil épinglé (NuGet `vpk`) : même version que le format attendu par l'Updater (#35).
$VpkVersion = '1.3.39-g8d2844f'
# Binaires dans %LOCALAPPDATA%\AppLinker.App, séparés des données (%LOCALAPPDATA%\AppLinker\) :
# la désinstallation efface tout le dossier de l'app, la configuration doit pouvoir rester.
$PackId = 'AppLinker.App'

$tools = Join-Path $HOME '.dotnet/tools'
if (-not ($env:PATH -split [IO.Path]::PathSeparator -contains $tools)) {
    $env:PATH = "$tools$([IO.Path]::PathSeparator)$env:PATH"
}
$installed = (Get-Command vpk -ErrorAction SilentlyContinue) -and ((vpk --version) -match [regex]::Escape($VpkVersion))
if (-not $installed) {
    dotnet tool update --global vpk --version $VpkVersion | Out-Host
    if ($LASTEXITCODE) { throw "installation de vpk $VpkVersion impossible" }
}

$stage = Join-Path ([IO.Path]::GetTempPath()) "applinker-pack-$PID"
Remove-Item $stage -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory $stage | Out-Null
Copy-Item $Resident, $Ui $stage

# --skipVeloAppCheck : les étapes d'installation sont traitées par le résident lui-même
# (`crates/daemon/src/lifecycle.rs`), sans le SDK Velopack (taille, dépendances réseau).
vpk pack `
    --packId $PackId `
    --packVersion $Version `
    --packDir $stage `
    --mainExe applinker.exe `
    --runtime win-x64 `
    --packTitle 'App Linker' `
    --packAuthors 'App Linker' `
    --icon ui/src-tauri/icons/icon.ico `
    --shortcuts StartMenuRoot `
    --skipVeloAppCheck `
    --noPortable `
    --outputDir $Out | Out-Host
if ($LASTEXITCODE) { throw "vpk pack a échoué ($LASTEXITCODE)" }
Remove-Item $stage -Recurse -Force
Get-ChildItem $Out | Format-Table Name, Length -AutoSize | Out-Host
