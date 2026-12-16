//! Mises à jour depuis les versions publiées sur GitHub (Réglages › Général).
//!
//! - Au lancement, l'app interroge la dernière version publiée (`releases/latest`) du dépôt
//!   indiqué dans `Cargo.toml` (`repository`). Si elle est plus récente, une pastille apparaît
//!   sur le bouton Réglages.
//! - « Installer » télécharge l'archive de la plateforme produite par `dist`
//!   (`worktable-x86_64-pc-windows-msvc.zip` sous Windows, `worktable-x86_64-unknown-linux-gnu.tar.gz`
//!   sous Linux), vérifie son empreinte SHA-256 (fichier `.sha256` publié à côté), en extrait
//!   l'exécutable et remplace celui en cours. La nouvelle version démarre au prochain lancement
//!   (bouton « Redémarrer »).
//! - Les données de l'utilisateur (`%APPDATA%\WorkTable`, `~/.local/share/WorkTable`) ne sont jamais touchées.
//!
//! Le dépôt doit être **public** : sans jeton, GitHub répond « introuvable » pour un dépôt privé.

use std::io::Read;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use eframe::egui;

/// Archive publiée pour cette plateforme (Windows et Linux savent s'installer depuis l'app).
#[cfg(not(target_os = "linux"))]
const ASSET: &str = "worktable-x86_64-pc-windows-msvc.zip";
#[cfg(target_os = "linux")]
const ASSET: &str = "worktable-x86_64-unknown-linux-gnu.tar.gz";
/// Nom de l'exécutable dans l'archive.
#[cfg(not(target_os = "linux"))]
const EXE: &str = "worktable.exe";
#[cfg(target_os = "linux")]
const EXE: &str = "worktable";

/// Version publiée sur GitHub.
#[derive(Clone, Debug)]
pub struct Release {
    pub version: String,
    /// Page de la version sur GitHub (notes, téléchargements).
    pub page: String,
    archive: Option<String>,
    checksum: Option<String>,
}

#[derive(Clone, Debug)]
pub enum State {
    Idle,
    Checking,
    UpToDate,
    Available(Release),
    Downloading(Release),
    /// Nouvelle version installée : elle démarre au prochain lancement.
    Ready(String),
    Failed(String),
}

#[derive(Default)]
struct Shared {
    state: Option<State>,
    checked_at: Option<chrono::DateTime<chrono::Local>>,
}

/// État des mises à jour, partagé avec le fil de vérification / téléchargement.
#[derive(Clone, Default)]
pub struct Updater {
    shared: Arc<Mutex<Shared>>,
}

impl Updater {
    pub fn state(&self) -> State {
        self.shared.lock().map(|s| s.state.clone().unwrap_or(State::Idle)).unwrap_or(State::Idle)
    }

    pub fn checked_at(&self) -> Option<chrono::DateTime<chrono::Local>> {
        self.shared.lock().ok().and_then(|s| s.checked_at)
    }

    /// Pastille sur le bouton Réglages : une mise à jour attend d'être installée ou appliquée.
    pub fn badge(&self) -> bool {
        matches!(self.state(), State::Available(_) | State::Ready(_))
    }

    fn set(&self, ctx: &egui::Context, state: State) {
        if let Ok(mut s) = self.shared.lock() {
            if matches!(state, State::UpToDate | State::Available(_)) {
                s.checked_at = Some(chrono::Local::now());
            }
            s.state = Some(state);
        }
        ctx.request_repaint();
    }

    fn busy(&self) -> bool {
        matches!(self.state(), State::Checking | State::Downloading(_))
    }

    /// Cherche une version plus récente (en arrière-plan).
    pub fn check(&self, ctx: &egui::Context) {
        if self.busy() || matches!(self.state(), State::Ready(_)) {
            return;
        }
        self.set(ctx, State::Checking);
        let (me, ctx) = (self.clone(), ctx.clone());
        std::thread::spawn(move || {
            let state = match latest() {
                Ok(r) if is_newer(&r.version, env!("CARGO_PKG_VERSION")) => State::Available(r),
                Ok(_) => State::UpToDate,
                Err(e) => State::Failed(e),
            };
            me.set(&ctx, state);
        });
    }

    /// Télécharge et installe la version disponible (en arrière-plan).
    pub fn install(&self, ctx: &egui::Context) {
        let State::Available(release) = self.state() else { return };
        self.set(ctx, State::Downloading(release.clone()));
        let (me, ctx) = (self.clone(), ctx.clone());
        std::thread::spawn(move || {
            let state = match download_and_replace(&release) {
                Ok(()) => State::Ready(release.version.clone()),
                Err(e) => State::Failed(e),
            };
            me.set(&ctx, state);
        });
    }
}

/// L'installation depuis l'app est-elle possible ici ? Sinon, la raison.
pub fn install_blocker() -> Option<&'static str> {
    if !cfg!(all(any(windows, target_os = "linux"), target_arch = "x86_64")) {
        return Some(t!("Installation automatique disponible sous Windows et Linux uniquement.", "Automatic install is only available on Windows and Linux."));
    }
    if crate::paths::mode() == crate::paths::Mode::Development {
        return Some(t!("En développement (cargo run), l'exécutable n'est pas remplacé.", "In development (cargo run), the executable is not replaced."));
    }
    None
}

/// Mise à jour installée : relance sans repasser par l'écran de connexion (l'utilisateur est déjà
/// connecté dans l'instance qui redémarre).
pub fn restart_after_update(ctx: &egui::Context) {
    crate::sync::mark_unlocked();
    restart(ctx);
}

/// Relance l'application (nouvel exécutable) puis ferme celle-ci.
pub fn restart(ctx: &egui::Context) {
    if let Ok(exe) = std::env::current_exe() {
        // Linux : une fois l'exécutable remplacé, le chemin de l'ancien finit par « (deleted) ».
        #[cfg(target_os = "linux")]
        let exe = std::path::PathBuf::from(exe.to_string_lossy().trim_end_matches(" (deleted)"));
        // La nouvelle instance attend que celle-ci soit fermée (instance unique).
        let _ = std::process::Command::new(exe).arg(crate::background::AFTER_UPDATE).spawn();
    }
    crate::background::quit(ctx);
}

// --- Réseau -----------------------------------------------------------------------

/// `propriétaire/dépôt`, tiré de `repository` dans Cargo.toml.
fn repo() -> &'static str {
    env!("CARGO_PKG_REPOSITORY").trim_end_matches('/').trim_end_matches(".git").trim_start_matches("https://github.com/")
}

fn agent(timeout: u64) -> ureq::Agent {
    ureq::AgentBuilder::new().timeout(Duration::from_secs(timeout)).try_proxy_from_env(true).user_agent(concat!("WorkTable/", env!("CARGO_PKG_VERSION"))).build()
}

fn net_err(e: ureq::Error) -> String {
    match e {
        ureq::Error::Status(404, _) => t!(
            "Aucune version publiée trouvée. Le dépôt GitHub doit être public pour les mises à jour.",
            "No published release found. The GitHub repository must be public for updates."
        )
        .into(),
        ureq::Error::Status(403 | 429, _) => t!("GitHub limite les vérifications : réessayez dans une heure.", "GitHub is rate-limiting checks: try again in an hour.").into(),
        ureq::Error::Status(code, _) => tf!("GitHub a répondu {code}.", "GitHub answered {code}."),
        ureq::Error::Transport(t) => tf!("Réseau : {t}", "Network: {t}"),
    }
}

/// Dernière version publiée (hors préversions).
fn latest() -> Result<Release, String> {
    let url = format!("https://api.github.com/repos/{}/releases/latest", repo());
    let json: serde_json::Value = agent(20).get(&url).set("Accept", "application/vnd.github+json").call().map_err(net_err)?.into_json().map_err(|e| e.to_string())?;
    parse_release(&json).ok_or_else(|| t!("Réponse de GitHub illisible.", "Unreadable answer from GitHub.").into())
}

fn parse_release(json: &serde_json::Value) -> Option<Release> {
    let tag = json["tag_name"].as_str()?;
    let asset = |name: &str| json["assets"].as_array()?.iter().find(|a| a["name"].as_str() == Some(name)).and_then(|a| a["browser_download_url"].as_str()).map(str::to_string);
    Some(Release {
        version: tag.trim_start_matches('v').to_string(),
        page: json["html_url"].as_str().unwrap_or_default().to_string(),
        archive: asset(ASSET),
        checksum: asset(&format!("{ASSET}.sha256")),
    })
}

fn download(url: &str) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    agent(300).get(url).call().map_err(net_err)?.into_reader().read_to_end(&mut bytes).map_err(|e| tf!("Téléchargement interrompu : {e}", "Download interrupted: {e}"))?;
    Ok(bytes)
}

fn download_and_replace(r: &Release) -> Result<(), String> {
    if let Some(why) = install_blocker() {
        return Err(why.into());
    }
    let url = r.archive.as_deref().ok_or_else(|| tf!("La version {} ne contient pas d'archive pour ce système.", "Release {} has no archive for this system.", r.version))?;
    // Empreinte obligatoire : sans elle, impossible de vérifier l'archive, on n'installe pas.
    let sum_url = r.checksum.as_deref().ok_or_else(|| {
        tf!(
            "La version {} ne publie pas d'empreinte SHA-256 : installation annulée par sécurité.",
            "Release {} publishes no SHA-256 checksum: installation cancelled for safety.",
            r.version
        )
    })?;
    let archive = download(url)?;
    let expected = String::from_utf8_lossy(&download(sum_url)?).split_whitespace().next().unwrap_or_default().to_ascii_lowercase();
    if expected.len() != 64 || sha256_hex(&archive) != expected {
        return Err(t!("Archive corrompue (empreinte SHA-256 différente) : rien n'a été modifié.", "Corrupted archive (SHA-256 mismatch): nothing was changed.").into());
    }
    let exe = extract_exe(&archive)?;
    // Dossier temporaire neuf et propre à ce processus : `create_dir` échoue s'il existe déjà
    // (lien ou fichier posé par un autre utilisateur dans le /tmp partagé), rien n'est suivi.
    let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or_default();
    let dir = std::env::temp_dir().join(format!("worktable-update-{}-{nonce}", std::process::id()));
    std::fs::create_dir(&dir).map_err(|e| e.to_string())?;
    let tmp = dir.join(format!("worktable-{}{}", r.version, if cfg!(windows) { ".exe" } else { "" }));
    std::fs::write(&tmp, &exe).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
    }
    let result = self_replace::self_replace(&tmp).map_err(|e| {
        if e.kind() == std::io::ErrorKind::PermissionDenied {
            if cfg!(windows) {
                t!(
                    "Accès refusé : l'app est installée pour tous les utilisateurs. Relancez l'installeur de la nouvelle version.",
                    "Access denied: the app is installed for all users. Run the new version's installer instead."
                )
            } else {
                t!(
                    "Accès refusé : dossier de l'app non modifiable. Lancez install-linux.sh de la nouvelle version.",
                    "Access denied: the app's folder is read-only. Run the new version's install-linux.sh instead."
                )
            }
            .to_string()
        } else {
            tf!("Remplacement impossible : {e}", "Could not replace the app: {e}")
        }
    });
    let _ = std::fs::remove_dir_all(&dir);
    result
}

/// `worktable.exe`, à la racine de l'archive ou dans un sous-dossier.
#[cfg(not(target_os = "linux"))]
fn extract_exe(zip: &[u8]) -> Result<Vec<u8>, String> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(zip)).map_err(|e| e.to_string())?;
    for i in 0..archive.len() {
        let mut f = archive.by_index(i).map_err(|e| e.to_string())?;
        let full = f.name().map(|n| n.to_string()).unwrap_or_default();
        let name = full.rsplit(['/', '\\']).next().unwrap_or_default().to_ascii_lowercase();
        if f.is_file() && name == EXE {
            let mut bytes = Vec::with_capacity(f.size() as usize);
            f.read_to_end(&mut bytes).map_err(|e| e.to_string())?;
            return Ok(bytes);
        }
    }
    Err(tf!("{EXE} absent de l'archive.", "{EXE} missing from the archive."))
}

/// `worktable`, à la racine de l'archive .tar.gz ou dans un sous-dossier.
#[cfg(target_os = "linux")]
fn extract_exe(tar_gz: &[u8]) -> Result<Vec<u8>, String> {
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(tar_gz));
    for entry in archive.entries().map_err(|e| e.to_string())? {
        let mut f = entry.map_err(|e| e.to_string())?;
        let is_exe = f.header().entry_type().is_file() && f.path().ok().and_then(|p| p.file_name().map(|n| n == EXE)).unwrap_or(false);
        if is_exe {
            let mut bytes = Vec::with_capacity(f.size() as usize);
            f.read_to_end(&mut bytes).map_err(|e| e.to_string())?;
            return Ok(bytes);
        }
    }
    Err(tf!("{EXE} absent de l'archive.", "{EXE} missing from the archive."))
}

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// `a` est-elle plus récente que `b` ? (versions `x.y.z`, préfixe `v` toléré)
fn is_newer(a: &str, b: &str) -> bool {
    fn parts(v: &str) -> Vec<u64> {
        v.trim_start_matches('v').split(['-', '+']).next().unwrap_or_default().split('.').map(|p| p.parse().unwrap_or(0)).collect()
    }
    let (a, b) = (parts(a), parts(b));
    let n = a.len().max(b.len());
    let get = |v: &[u64], i: usize| v.get(i).copied().unwrap_or(0);
    (0..n).map(|i| get(&a, i).cmp(&get(&b, i))).find(|o| o.is_ne()) == Some(std::cmp::Ordering::Greater)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions() {
        assert!(is_newer("0.2.1", "0.2.0"));
        assert!(is_newer("v0.10.0", "0.9.9"));
        assert!(is_newer("1.0", "0.99.99"));
        assert!(!is_newer("0.2.0", "0.2.0"));
        assert!(!is_newer("0.1.9", "0.2.0"));
    }

    #[test]
    fn repo_from_cargo_toml() {
        assert_eq!(repo().split('/').count(), 2);
    }

    #[test]
    fn reads_release_json() {
        let json = serde_json::json!({
            "tag_name": "v0.3.0",
            "html_url": "https://github.com/o/r/releases/tag/v0.3.0",
            "assets": [
                { "name": ASSET, "browser_download_url": "https://x/a.zip" },
                { "name": format!("{ASSET}.sha256"), "browser_download_url": "https://x/a.zip.sha256" }
            ]
        });
        let r = parse_release(&json).unwrap();
        assert_eq!(r.version, "0.3.0");
        assert_eq!(r.archive.as_deref(), Some("https://x/a.zip"));
        assert_eq!(r.checksum.as_deref(), Some("https://x/a.zip.sha256"));
    }

    #[cfg(not(target_os = "linux"))]
    #[test]
    fn extracts_exe_from_zip() {
        use std::io::Write;
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut w = zip::ZipWriter::new(&mut buf);
            let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
            w.start_file("README.md", opts).unwrap();
            w.write_all(b"doc").unwrap();
            w.start_file("worktable-x86_64-pc-windows-msvc/worktable.exe", opts).unwrap();
            w.write_all(b"MZ binaire").unwrap();
            w.finish().unwrap();
        }
        assert_eq!(extract_exe(buf.get_ref()).unwrap(), b"MZ binaire");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn extracts_exe_from_tar_gz() {
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        {
            let mut w = tar::Builder::new(&mut gz);
            let mut add = |path: &str, data: &[u8]| {
                let mut h = tar::Header::new_gnu();
                h.set_size(data.len() as u64);
                h.set_mode(0o755);
                h.set_cksum();
                w.append_data(&mut h, path, data).unwrap();
            };
            add("worktable-x86_64-unknown-linux-gnu/README.md", b"doc");
            add("worktable-x86_64-unknown-linux-gnu/worktable", b"\x7fELF binaire");
            w.finish().unwrap();
        }
        let bytes = gz.finish().unwrap();
        assert_eq!(extract_exe(&bytes).unwrap(), b"\x7fELF binaire");
    }

    #[test]
    fn hashes_sha256() {
        assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
}
