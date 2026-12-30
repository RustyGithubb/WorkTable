//! Linux : icône de l'app dans le dock et les menus, tenue à jour au lancement.
//!
//! La mise à jour depuis l'app ne remplace que l'exécutable : sans ce contrôle, l'icône posée par
//! `install-linux.sh` resterait celle de la première installation. Seule la version installée
//! (`~/.local/bin/worktable`) y touche, et seulement si l'icône existe déjà.

use std::path::Path;
use std::process::{Command, Stdio};

const EXE: &str = "worktable";
const ICON: &str = "icons/hicolor/256x256/apps/worktable.png";
const LAUNCHER: &str = "applications/WorkTable.desktop";

/// Au lancement, hors du fil de l'interface. Un échec est sans effet sur l'app.
pub fn refresh(logo: &'static [u8]) {
    let Some(dirs) = directories::BaseDirs::new() else { return };
    let installed = dirs.home_dir().join(".local/bin").join(EXE);
    if cfg!(debug_assertions) || std::env::current_exe().ok() != Some(installed) {
        return;
    }
    let data = dirs.data_dir().to_path_buf();
    std::thread::spawn(move || {
        if replace(&data.join(ICON), logo).unwrap_or(false) {
            notify_desktop(&data);
        }
    });
}

/// Remplace l'icône si elle diffère de `logo` ; `true` si elle a changé. Absente : rien n'est créé.
fn replace(icon: &Path, logo: &[u8]) -> std::io::Result<bool> {
    if !icon.is_file() || std::fs::read(icon)? == logo {
        return Ok(false);
    }
    // Renommée en place : jamais d'icône à moitié écrite.
    let new = icon.with_extension("png.new");
    std::fs::write(&new, logo)?;
    std::fs::rename(&new, icon)?;
    Ok(true)
}

/// Le bureau garde les icônes en mémoire : sans ces étapes, dans cet ordre, le dock montrerait l'ancienne
/// jusqu'au redémarrage de la session. Les commandes absentes (autre bureau) sont ignorées.
fn notify_desktop(data: &Path) {
    // Date du lanceur changée : KDE le relit, et son icône avec.
    if let Ok(f) = std::fs::File::options().append(true).open(data.join(LAUNCHER)) {
        let _ = f.set_modified(std::time::SystemTime::now());
    }
    let run = |program: &str, args: &[&str]| {
        let _ = Command::new(program).args(args).stdout(Stdio::null()).stderr(Stdio::null()).status();
    };
    run("gtk-update-icon-cache", &["-q", "-t", &data.join("icons/hicolor").to_string_lossy()]);
    run("dbus-send", &["--session", "--type=signal", "/KIconLoader", "org.kde.KIconLoader.iconChanged", "int32:0"]);
    run("kbuildsycoca6", &[]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_only_an_existing_different_icon() {
        let dir = std::env::temp_dir().join(format!("worktable-icon-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let icon = dir.join("app.png");
        assert!(!replace(&icon, b"nouveau").unwrap());
        assert!(!icon.exists());
        std::fs::write(&icon, b"ancien").unwrap();
        assert!(replace(&icon, b"nouveau").unwrap());
        assert_eq!(std::fs::read(&icon).unwrap(), b"nouveau");
        assert!(!replace(&icon, b"nouveau").unwrap());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Le script d'installation et ce module désignent les mêmes fichiers.
    #[test]
    fn matches_the_install_script() {
        let script = include_str!("../installer/install-linux.sh");
        assert!(script.contains("/worktable.png\"") && script.contains("/WorkTable.desktop\"") && script.contains("Icon=worktable\n"));
    }
}
