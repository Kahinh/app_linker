//! Apps proposées par le sélecteur de l'interface (#68) : liste « Toutes les applications » du
//! menu Démarrer (`shell:AppsFolder`, bureau et Microsoft Store), apps à fenêtre ouverte, fichier
//! choisi par l'utilisateur, et leurs icônes. Utilisé par `applinker-ui.exe` seulement, à la
//! demande ; rien n'est gardé en mémoire.

use std::collections::BTreeSet;
use std::ffi::c_void;

use applinker_core::LaunchTarget;
use windows::Win32::Foundation::{
    E_INVALIDARG, ERROR_INSUFFICIENT_BUFFER, HWND, LPARAM, PROPERTYKEY, SIZE,
};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits,
    GetObjectW, HBITMAP, HGDIOBJ, ReleaseDC,
};
use windows::Win32::Storage::EnhancedStorage::{PKEY_Link_Arguments, PKEY_Link_TargetParsingPath};
use windows::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
};
use windows::Win32::Storage::Packaging::Appx::{
    GetPackagePathByFullName, GetPackagesByPackageFamily,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoTaskMemFree, CoUninitialize,
};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    BHID_EnumItems, FOS_FILEMUSTEXIST, FOS_NODEREFERENCELINKS, FOS_OVERWRITEPROMPT, FileOpenDialog,
    FileSaveDialog, IEnumShellItems, IFileOpenDialog, IFileSaveDialog, IShellItem, IShellItem2,
    IShellItemImageFactory, KF_FLAG_DEFAULT, SHCreateItemFromParsingName, SHGetKnownFolderPath,
    SIGDN, SIGDN_FILESYSPATH, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING,
    SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GW_OWNER, GWL_EXSTYLE, GetWindow, GetWindowLongW, GetWindowTextLengthW,
    GetWindowThreadProcessId, IsWindowVisible, WS_EX_TOOLWINDOW,
};
use windows::core::{BOOL, GUID, HSTRING, Interface, PCWSTR, PWSTR, w};

use super::Error;
use super::process::Process;
use crate::catalog::{self, Entry, Source};
use crate::{cmdline, png};

/// Processus du système ou d'App Linker, jamais proposés comme « app ouverte ».
const SHELL_PROCESSES: [&str; 9] = [
    "explorer.exe",
    "applicationframehost.exe",
    "textinputhost.exe",
    "shellexperiencehost.exe",
    "startmenuexperiencehost.exe",
    "searchhost.exe",
    "lockapp.exe",
    "applinker.exe",
    "applinker-ui.exe",
];

/// COM initialisé pour le thread courant le temps d'un appel.
struct Com(bool);

impl Com {
    fn init() -> Self {
        // SAFETY: appel sans pointeur ; un thread déjà initialisé autrement répond RPC_E_CHANGED_MODE
        // et reste utilisable tel quel (pas de désinitialisation dans ce cas).
        Self(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok())
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: équilibre l'initialisation réussie de ce thread.
            unsafe { CoUninitialize() };
        }
    }
}

/// Apps de la liste « Toutes les applications », sans désinstalleurs ni doublons, triées par nom.
///
/// # Errors
/// Dossier des applications inaccessible.
pub fn installed_apps() -> Result<Vec<Entry>, Error> {
    let _com = Com::init();
    // SAFETY: nom constant ; interface demandée par le paramètre de type.
    let folder: IShellItem = unsafe { SHCreateItemFromParsingName(w!("shell:AppsFolder"), None) }?;
    // SAFETY: gestionnaire d'énumération standard d'un dossier.
    let items: IEnumShellItems = unsafe { folder.BindToHandler(None, &BHID_EnumItems) }?;
    let mut entries = Vec::new();
    loop {
        let mut item = [None];
        let mut fetched = 0u32;
        // SAFETY: tableau d'une case et compteur valides pendant l'appel.
        if unsafe { items.Next(&mut item, Some(&raw mut fetched)) }.is_err() || fetched == 0 {
            break;
        }
        if let Some(entry) = item[0].as_ref().and_then(apps_folder_entry) {
            entries.push(entry);
        }
    }
    Ok(catalog::curate(entries))
}

fn apps_folder_entry(item: &IShellItem) -> Option<Entry> {
    let name = display_name(item, SIGDN_NORMALDISPLAY)?;
    let parsing = display_name(item, SIGDN_PARENTRELATIVEPARSING)?;
    let shell_name = format!(r"shell:AppsFolder\{parsing}");
    if let Some(target) = link_target(item) {
        return Some(desktop_entry(name, target, shell_name));
    }
    if let Some((family, app)) = parsing.split_once('!') {
        let detect = store_executable(family, app)?;
        return Some(Entry {
            name,
            publisher: String::new(),
            source: Source::Store,
            target: LaunchTarget::Aumid {
                aumid: parsing.clone(),
            },
            detect: vec![detect],
            parsing_name: shell_name,
        });
    }
    // `{dossier connu}\chemin\app.exe` : app de bureau enregistrée sans raccourci.
    let exe = known_folder_path(&parsing)?;
    let target = LaunchTarget::Exe {
        exe,
        args: Vec::new(),
        working_dir: None,
    };
    Some(desktop_entry(name, target, shell_name))
}

fn desktop_entry(name: String, target: LaunchTarget, parsing_name: String) -> Entry {
    let publisher = match &target {
        LaunchTarget::Exe { exe, .. } => version_string(exe, "CompanyName").unwrap_or_default(),
        _ => String::new(),
    };
    Entry {
        name,
        publisher,
        source: Source::Desktop,
        target,
        detect: Vec::new(),
        parsing_name,
    }
}

/// Cible d'un raccourci : exécutable et arguments.
fn link_target(item: &IShellItem) -> Option<LaunchTarget> {
    let item: IShellItem2 = item.cast().ok()?;
    let exe = property(&item, &PKEY_Link_TargetParsingPath)?;
    let args = property(&item, &PKEY_Link_Arguments).unwrap_or_default();
    Some(LaunchTarget::Exe {
        exe,
        args: cmdline::split(&args),
        working_dir: None,
    })
}

fn property(item: &IShellItem2, key: &PROPERTYKEY) -> Option<String> {
    // SAFETY: clé constante ; la chaîne allouée par le shell est libérée par `take_string`.
    let text = unsafe { item.GetString(key) }.ok()?;
    take_string(text).filter(|s| !s.is_empty())
}

fn display_name(item: &IShellItem, kind: SIGDN) -> Option<String> {
    // SAFETY: la chaîne allouée par le shell est libérée par `take_string`.
    take_string(unsafe { item.GetDisplayName(kind) }.ok()?)
}

/// Copie puis libère une chaîne allouée par `CoTaskMemAlloc`.
fn take_string(text: PWSTR) -> Option<String> {
    // SAFETY: chaîne terminée par NUL fournie par le shell ; libérée une fois, ensuite inutilisée.
    unsafe {
        let value = text.to_string().ok();
        CoTaskMemFree(Some(text.0 as *const c_void));
        value
    }
}

fn known_folder_path(parsing: &str) -> Option<String> {
    let (folder, rest) = parsing.strip_prefix('{')?.split_once('}')?;
    let id = GUID::try_from(folder).ok()?;
    // SAFETY: GUID valide ; chemin libéré par `take_string`.
    let base = take_string(unsafe { SHGetKnownFolderPath(&id, KF_FLAG_DEFAULT, None) }.ok()?)?;
    let exe = format!("{base}{rest}");
    std::path::Path::new(&exe).is_file().then_some(exe)
}

/// Nom d'image d'une app du Store : `Executable` de son manifeste, dans le dossier du paquet.
fn store_executable(family: &str, app: &str) -> Option<String> {
    let package = first_package(family)?;
    let mut len = 0u32;
    let name = HSTRING::from(package);
    // SAFETY: première demande sans tampon pour obtenir la longueur.
    let first = unsafe { GetPackagePathByFullName(&name, &raw mut len, None) };
    if first != ERROR_INSUFFICIENT_BUFFER {
        return None;
    }
    let mut path = vec![0u16; len as usize];
    // SAFETY: tampon de `len` caractères.
    unsafe { GetPackagePathByFullName(&name, &raw mut len, Some(PWSTR(path.as_mut_ptr()))) }
        .ok()
        .ok()?;
    let dir = String::from_utf16_lossy(&path[..path.iter().position(|&c| c == 0)?]);
    let manifest = std::fs::read_to_string(format!(r"{dir}\AppxManifest.xml")).ok()?;
    catalog::manifest_executable(&manifest, app)
}

fn first_package(family: &str) -> Option<String> {
    let family = HSTRING::from(family);
    let (mut count, mut len) = (0u32, 0u32);
    // SAFETY: première demande sans tampons pour obtenir les tailles.
    let first =
        unsafe { GetPackagesByPackageFamily(&family, &raw mut count, None, &raw mut len, None) };
    if first != ERROR_INSUFFICIENT_BUFFER || count == 0 {
        return None;
    }
    let mut names = vec![PWSTR::null(); count as usize];
    let mut buffer = vec![0u16; len as usize];
    // SAFETY: tableaux aux tailles demandées ; les noms pointent dans `buffer`, encore vivant.
    unsafe {
        GetPackagesByPackageFamily(
            &family,
            &raw mut count,
            Some(names.as_mut_ptr()),
            &raw mut len,
            Some(PWSTR(buffer.as_mut_ptr())),
        )
        .ok()
        .ok()?;
        names.first()?.to_string().ok()
    }
}

/// Chaîne d'information de version (`CompanyName`, `FileDescription`…) d'un exécutable.
fn version_string(exe: &str, field: &str) -> Option<String> {
    let path = HSTRING::from(exe);
    // SAFETY: chemin valide pendant l'appel.
    let size = unsafe { GetFileVersionInfoSizeW(&path, None) };
    if size == 0 {
        return None;
    }
    let mut data = vec![0u8; size as usize];
    // SAFETY: tampon de `size` octets.
    unsafe { GetFileVersionInfoW(&path, None, size, data.as_mut_ptr().cast()) }.ok()?;
    let translation = query(&data, r"\VarFileInfo\Translation")?;
    let [a, b, c, d, ..] = translation[..] else {
        return None;
    };
    let (lang, page) = (u16::from_le_bytes([a, b]), u16::from_le_bytes([c, d]));
    let value = query(
        &data,
        &format!(r"\StringFileInfo\{lang:04x}{page:04x}\{field}"),
    )?;
    let units: Vec<u16> = value
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&pair| u16::from_le_bytes(pair))
        .take_while(|&u| u != 0)
        .collect();
    let text = String::from_utf16_lossy(&units).trim().to_owned();
    (!text.is_empty()).then_some(text)
}

fn query<'a>(data: &'a [u8], path: &str) -> Option<&'a [u8]> {
    let mut ptr: *mut c_void = std::ptr::null_mut();
    let mut len = 0u32;
    let sub = HSTRING::from(path);
    // SAFETY: bloc lu par GetFileVersionInfoW ; le pointeur renvoyé pointe dans `data`.
    let found = unsafe { VerQueryValueW(data.as_ptr().cast(), &sub, &raw mut ptr, &raw mut len) };
    if !found.as_bool() || ptr.is_null() {
        return None;
    }
    let start = (ptr as usize).checked_sub(data.as_ptr() as usize)?;
    // Longueur en caractères pour les chaînes, en octets sinon : on borne au bloc.
    let end = data.len().min(start + (len as usize) * 2);
    data.get(start..end)
}

/// Décrit un exécutable ou un raccourci choisi par l'utilisateur.
///
/// # Errors
/// Fichier inaccessible.
pub fn describe_file(path: &str) -> Result<Entry, Error> {
    let _com = Com::init();
    // SAFETY: chemin valide pendant l'appel.
    let item: IShellItem = unsafe { SHCreateItemFromParsingName(&HSTRING::from(path), None) }?;
    if path.to_lowercase().ends_with(".url") {
        return describe_internet_shortcut(path, &item);
    }
    let target = link_target(&item).unwrap_or(LaunchTarget::Exe {
        exe: path.to_owned(),
        args: Vec::new(),
        working_dir: None,
    });
    let name = match &target {
        LaunchTarget::Exe { exe, .. } if !path.to_lowercase().ends_with(".lnk") => {
            version_string(exe, "FileDescription")
        }
        _ => None,
    }
    .or_else(|| display_name(&item, SIGDN_NORMALDISPLAY))
    .unwrap_or_else(|| path.to_owned());
    Ok(desktop_entry(name, target, path.to_owned()))
}

/// Raccourci Internet d'app (`steam://…`) : cible URI, nom du raccourci ; la détection reste
/// à renseigner (le processus du jeu n'est pas connu d'avance).
fn describe_internet_shortcut(path: &str, item: &IShellItem) -> Result<Entry, Error> {
    let text = std::fs::read(path).map_err(|e| Error::new(E_INVALIDARG, e.to_string()))?;
    let uri = catalog::internet_shortcut(&String::from_utf8_lossy(&text))
        .ok_or_else(|| Error::new(E_INVALIDARG, "raccourci sans adresse d'app"))?;
    let name = display_name(item, SIGDN_NORMALDISPLAY).unwrap_or_else(|| path.to_owned());
    Ok(desktop_entry(
        name,
        LaunchTarget::Uri { uri },
        path.to_owned(),
    ))
}

/// Apps qui ont une fenêtre ouverte en ce moment (chemins d'exécutables, sans doublon).
#[must_use]
pub fn running_apps() -> Vec<Entry> {
    let mut pids = BTreeSet::new();
    extern "system" fn visit(hwnd: HWND, lparam: LPARAM) -> BOOL {
        // SAFETY: `lparam` pointe l'ensemble de l'appelant, vivant pendant EnumWindows.
        let pids = unsafe { &mut *(lparam.0 as *mut BTreeSet<u32>) };
        // SAFETY: lectures sur une fenêtre fournie par EnumWindows.
        let app_window = unsafe {
            IsWindowVisible(hwnd).as_bool()
                && GetWindow(hwnd, GW_OWNER).is_err()
                && GetWindowTextLengthW(hwnd) > 0
                && GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 == 0
        };
        if app_window {
            let mut pid = 0u32;
            // SAFETY: fenêtre fournie par EnumWindows ; `pid` est un tampon valide.
            unsafe { GetWindowThreadProcessId(hwnd, Some(&raw mut pid)) };
            pids.insert(pid);
        }
        BOOL(1)
    }
    // SAFETY: rappel synchrone ; `pids` survit à l'appel.
    if let Err(e) = unsafe { EnumWindows(Some(visit), LPARAM((&raw mut pids) as isize)) } {
        log::debug!("énumération des fenêtres : {e}");
    }
    let mut seen = BTreeSet::new();
    pids.into_iter()
        .filter_map(|pid| Process::open(pid, Default::default()).ok()?.image().ok())
        .filter(|exe| {
            let file = exe.rsplit('\\').next().unwrap_or(exe).to_lowercase();
            !SHELL_PROCESSES.contains(&file.as_str()) && seen.insert(exe.to_lowercase())
        })
        .filter_map(|exe| describe_file(&exe).ok())
        .collect()
}

/// Icône d'une app (désignation shell : chemin, ou `shell:AppsFolder\…`) en PNG, au moins `size` px.
///
/// # Errors
/// Élément introuvable ou icône illisible.
pub fn icon_png(parsing_name: &str, size: u32) -> Result<Vec<u8>, Error> {
    let _com = Com::init();
    // SAFETY: désignation valide pendant l'appel.
    let factory: IShellItemImageFactory =
        unsafe { SHCreateItemFromParsingName(&HSTRING::from(parsing_name), None) }?;
    let side = i32::try_from(size).unwrap_or(32);
    // SAFETY: taille valide ; le bitmap renvoyé est détruit ci-dessous.
    let bitmap = unsafe {
        factory.GetImage(
            SIZE { cx: side, cy: side },
            SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK,
        )
    }?;
    let image = bitmap_rgba(bitmap);
    // SAFETY: bitmap créé par le shell pour nous, détruit une fois.
    let _ = unsafe { DeleteObject(HGDIOBJ(bitmap.0)) };
    let (width, height, rgba) = image.ok_or_else(Error::from_thread)?;
    Ok(png::encode_rgba(width, height, &rgba))
}

/// Pixels RGBA (alpha non prémultiplié), de haut en bas.
fn bitmap_rgba(bitmap: HBITMAP) -> Option<(u32, u32, Vec<u8>)> {
    let mut info = BITMAP::default();
    let size = i32::try_from(size_of::<BITMAP>()).ok()?;
    // SAFETY: structure de la taille annoncée.
    if unsafe { GetObjectW(HGDIOBJ(bitmap.0), size, Some((&raw mut info).cast())) } == 0 {
        return None;
    }
    let (width, height) = (
        u32::try_from(info.bmWidth).ok()?,
        u32::try_from(info.bmHeight).ok()?,
    );
    let mut header = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: u32::try_from(size_of::<BITMAPINFOHEADER>()).ok()?,
            biWidth: info.bmWidth,
            biHeight: -info.bmHeight, // de haut en bas
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut pixels = vec![0u8; (width * height * 4) as usize];
    // SAFETY: contexte de l'écran rendu ci-dessous ; tampon de la taille du bitmap en 32 bits.
    let lines = unsafe {
        let dc = GetDC(None);
        let lines = GetDIBits(
            dc,
            bitmap,
            0,
            height,
            Some(pixels.as_mut_ptr().cast()),
            &raw mut header,
            DIB_RGB_COLORS,
        );
        ReleaseDC(None, dc);
        lines
    };
    if lines == 0 {
        return None;
    }
    Some((width, height, straight_rgba(pixels)))
}

/// BGRA prémultiplié → RGBA. Une image sans canal alpha (tout à 0) devient opaque.
fn straight_rgba(mut pixels: Vec<u8>) -> Vec<u8> {
    let opaque = pixels.as_chunks::<4>().0.iter().all(|p| p[3] == 0);
    for p in pixels.as_chunks_mut::<4>().0 {
        p.swap(0, 2);
        if opaque {
            p[3] = 255;
        } else if p[3] > 0 && p[3] < 255 {
            let a = u32::from(p[3]);
            for c in &mut p[..3] {
                *c = u8::try_from((u32::from(*c) * 255 / a).min(255)).unwrap_or(255);
            }
        }
    }
    pixels
}

/// Boîte de dialogue « Ouvrir » pour un exécutable ou un raccourci ; `None` si annulée.
///
/// # Errors
/// Boîte de dialogue indisponible.
pub fn pick_file(owner: isize, title: &str, filter_name: &str) -> Result<Option<String>, Error> {
    let _com = Com::init();
    // SAFETY: classe système standard.
    let dialog: IFileOpenDialog =
        unsafe { CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER) }?;
    let name = HSTRING::from(filter_name);
    let filter = [COMDLG_FILTERSPEC {
        pszName: PCWSTR(name.as_ptr()),
        pszSpec: w!("*.exe;*.lnk;*.url"),
    }];
    let title = HSTRING::from(title);
    // SAFETY: chaînes vivantes pendant les appels ; fenêtre propriétaire fournie par l'interface.
    unsafe {
        dialog.SetFileTypes(&filter)?;
        dialog.SetTitle(&title)?;
        // Raccourcis rendus tels quels : un `.lnk` garde ses arguments, un `.url` son adresse.
        dialog.SetOptions(dialog.GetOptions()? | FOS_FILEMUSTEXIST | FOS_NODEREFERENCELINKS)?;
        if dialog.Show(Some(HWND(owner as *mut c_void))).is_err() {
            return Ok(None); // annulée
        }
        let item = dialog.GetResult()?;
        Ok(display_name(&item, SIGDN_FILESYSPATH))
    }
}

/// « Enregistrer sous » : chemin choisi pour un fichier `extension` (sans point), `None` si annulé.
///
/// # Errors
/// Boîte de dialogue indisponible.
pub fn pick_save_path(
    owner: isize,
    title: &str,
    filter_name: &str,
    file_name: &str,
    extension: &str,
) -> Result<Option<String>, Error> {
    let _com = Com::init();
    // SAFETY: classe système standard.
    let dialog: IFileSaveDialog =
        unsafe { CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER) }?;
    let name = HSTRING::from(filter_name);
    let spec = HSTRING::from(format!("*.{extension}"));
    let filter = [COMDLG_FILTERSPEC {
        pszName: PCWSTR(name.as_ptr()),
        pszSpec: PCWSTR(spec.as_ptr()),
    }];
    // SAFETY: chaînes vivantes pendant les appels ; fenêtre propriétaire fournie par l'interface.
    unsafe {
        dialog.SetFileTypes(&filter)?;
        dialog.SetTitle(&HSTRING::from(title))?;
        dialog.SetFileName(&HSTRING::from(file_name))?;
        dialog.SetDefaultExtension(&HSTRING::from(extension))?;
        dialog.SetOptions(dialog.GetOptions()? | FOS_OVERWRITEPROMPT)?;
        if dialog.Show(Some(HWND(owner as *mut c_void))).is_err() {
            return Ok(None); // annulée
        }
        let item = dialog.GetResult()?;
        Ok(display_name(&item, SIGDN_FILESYSPATH))
    }
}
