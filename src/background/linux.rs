//! Linux (X11) : raccourcis globaux « ouvrir / cacher » et « quitter » (via `global-hotkey`),
//! fenêtre cachée en arrière-plan et réaffichée. Sous Wayland (`WORKTABLE_WAYLAND=1`), pas de
//! raccourci global ni d'arrière-plan.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering};
use std::time::Duration;

use eframe::egui;
use global_hotkey::hotkey::HotKey;
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};

use crate::prefs::Hotkey;

static CTX: Mutex<Option<egui::Context>> = Mutex::new(None);
/// Raccourcis voulus (ouvrir / cacher, quitter) ; `None` : aucun (désactivé ou en cours de saisie).
static WANTED: Mutex<[Option<Hotkey>; 2]> = Mutex::new([None, None]);
/// À réenregistrer (raccourci changé dans les Réglages).
static RELOAD: AtomicBool = AtomicBool::new(false);
/// État de chaque raccourci : 0 sans objet, 1 actif, 2 refusé (déjà pris ou pas d'X11).
static STATUS: [AtomicU8; 2] = [AtomicU8::new(0), AtomicU8::new(0)];

fn ctx() -> Option<egui::Context> {
    CTX.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// [`Hotkey`] → raccourci `global-hotkey` (« ctrl+shift+Space »).
fn to_hotkey(h: &Hotkey) -> Option<HotKey> {
    let mut s = String::new();
    for (on, name) in [(h.ctrl, "ctrl+"), (h.shift, "shift+"), (h.alt, "alt+")] {
        if on {
            s.push_str(name);
        }
    }
    s.push_str(&h.key);
    s.parse().ok()
}

pub fn start(ctx: egui::Context, show_key: Option<Hotkey>, quit_key: Option<Hotkey>) {
    *CTX.lock().unwrap_or_else(|e| e.into_inner()) = Some(ctx);
    *WANTED.lock().unwrap_or_else(|e| e.into_inner()) = [show_key, quit_key];
    let _ = std::thread::Builder::new().name("wt-hotkey".into()).spawn(|| {
        let manager = GlobalHotKeyManager::new().ok();
        let mut active: [Option<HotKey>; 2] = [None, None];
        register(manager.as_ref(), &mut active);
        loop {
            if RELOAD.swap(false, Ordering::Relaxed) {
                register(manager.as_ref(), &mut active);
            }
            let Ok(ev) = GlobalHotKeyEvent::receiver().recv_timeout(Duration::from_millis(200)) else { continue };
            let pressed = ev.state() == HotKeyState::Pressed;
            if pressed && active[1].is_some_and(|h| h.id() == ev.id()) {
                quit_now();
            } else if active[0].is_some_and(|h| h.id() == ev.id()) {
                toggle(pressed);
            }
        }
    });
}

/// (Ré)enregistre les raccourcis voulus.
fn register(manager: Option<&GlobalHotKeyManager>, active: &mut [Option<HotKey>; 2]) {
    let wanted = WANTED.lock().unwrap_or_else(|e| e.into_inner()).clone();
    for (i, w) in wanted.iter().enumerate() {
        if let (Some(m), Some(old)) = (manager, active[i].take()) {
            let _ = m.unregister(old);
        }
        let status = match (manager, w.as_ref().map(to_hotkey)) {
            (_, None) => 0,
            (Some(m), Some(Some(h))) if m.register(h).is_ok() => {
                active[i] = Some(h);
                1
            }
            _ => 2,
        };
        STATUS[i].store(status, Ordering::Relaxed);
    }
    if let Some(c) = ctx() {
        c.request_repaint();
    }
}

/// Nouveaux raccourcis (`None` : désactivé, par exemple pendant qu'on en tape un autre).
pub fn set_hotkeys(show: Option<Hotkey>, quit: Option<Hotkey>) {
    *WANTED.lock().unwrap_or_else(|e| e.into_inner()) = [show, quit];
    RELOAD.store(true, Ordering::Relaxed);
}

pub fn hotkey_ok(i: usize) -> Option<bool> {
    match STATUS.get(i)?.load(Ordering::Relaxed) {
        1 => Some(true),
        2 => Some(false),
        _ => None,
    }
}

/// Raccourci « quitter » : l'app s'arrête pour de bon.
fn quit_now() {
    if let Some(c) = ctx() {
        super::quit(&c);
        c.request_repaint();
    }
}

/// Identifiant X11 de la fenêtre principale (0 : inconnu).
static WINDOW: AtomicU32 = AtomicU32::new(0);

pub fn set_window(id: u32) {
    WINDOW.store(id, Ordering::Relaxed);
}

/// Fenêtre cachée (arrière-plan) par l'app.
static HIDDEN: AtomicBool = AtomicBool::new(false);
/// Fenêtre réaffichée par l'appui en cours : son relâchement ne la recache pas.
static SHOWN_ON_PRESS: AtomicBool = AtomicBool::new(false);
/// Raccourci enfoncé : les appuis répétés (touche maintenue) sont ignorés jusqu'au relâchement.
static DOWN: AtomicBool = AtomicBool::new(false);

/// Raccourci : affiche l'app au premier plan dès l'appui, ou la cache au relâchement si elle y
/// est déjà. Cachée pendant l'appui, elle perdait le clavier touches enfoncées : X11 n'apprenait
/// le relâchement qu'avec 1 à 2 s de retard et ignorait l'appui suivant.
fn toggle(pressed: bool) {
    if DOWN.swap(pressed, Ordering::Relaxed) == pressed {
        return;
    }
    let front = !HIDDEN.load(Ordering::Relaxed) && !super::closing() && x11_front().unwrap_or(false);
    if pressed {
        SHOWN_ON_PRESS.store(!front, Ordering::Relaxed);
        if !front {
            show();
        }
    } else if !SHOWN_ON_PRESS.swap(false, Ordering::Relaxed) && front {
        // Animation de fermeture (fil de l'interface), qui cache ensuite la fenêtre.
        super::request_close();
    }
    if let Some(c) = ctx() {
        c.request_repaint();
    }
}

pub fn can_hide() -> bool {
    WINDOW.load(Ordering::Relaxed) != 0
}

pub fn is_hidden() -> bool {
    HIDDEN.load(Ordering::Relaxed)
}

/// Cache la fenêtre (sans bouton dans la barre des tâches) : l'app la retire elle-même de
/// l'écran, KDE ne peut pas refuser (la réduction demandée, si).
pub fn hide() -> bool {
    let win = WINDOW.load(Ordering::Relaxed);
    if win == 0 {
        return false;
    }
    if HIDDEN.swap(true, Ordering::Relaxed) {
        return true;
    }
    let ok = x11_conn().is_some_and(|(conn, _)| {
        use x11rb::protocol::xproto::ConnectionExt as _;
        conn.unmap_window(win).is_ok() && sync(&conn).is_some()
    });
    if !ok {
        HIDDEN.store(false, Ordering::Relaxed);
    }
    ok
}

/// Rouvre la fenêtre au premier plan (cachée ou réduite). Directement par X11 : les commandes
/// d'egui attendent la prochaine image, et KDE refuse qu'une app se mette d'elle-même au premier
/// plan (la demande est faite comme par la barre des tâches).
pub fn show() -> bool {
    let win = WINDOW.load(Ordering::Relaxed);
    if win == 0 {
        return false;
    }
    let was_hidden = HIDDEN.swap(false, Ordering::Relaxed);
    if was_hidden || super::closing() {
        super::opened();
    }
    let ok = x11_show(win).is_some();
    if let Some(c) = ctx() {
        c.request_repaint();
    }
    ok
}

fn x11_conn() -> Option<(x11rb::rust_connection::RustConnection, usize)> {
    x11rb::connect(None).ok()
}

fn atom(conn: &impl x11rb::connection::Connection, name: &str) -> Option<u32> {
    use x11rb::protocol::xproto::ConnectionExt as _;
    conn.intern_atom(false, name.as_bytes()).ok()?.reply().ok().map(|r| r.atom)
}

/// WorkTable au premier plan (affichée, pas réduite, fenêtre active) ?
fn x11_front() -> Option<bool> {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _, MapState};
    let win = WINDOW.load(Ordering::Relaxed);
    let (conn, n) = x11_conn()?;
    let root = conn.setup().roots.get(n)?.root;
    let active = conn.get_property(false, root, atom(&conn, "_NET_ACTIVE_WINDOW")?, AtomEnum::WINDOW, 0, 1).ok()?.reply().ok()?.value32().and_then(|mut v| v.next());
    let hidden_atom = atom(&conn, "_NET_WM_STATE_HIDDEN")?;
    let minimized =
        conn.get_property(false, win, atom(&conn, "_NET_WM_STATE")?, AtomEnum::ATOM, 0, 64).ok()?.reply().ok()?.value32().is_some_and(|mut v| v.any(|a| a == hidden_atom));
    let mapped = conn.get_window_attributes(win).ok()?.reply().ok()?.map_state == MapState::VIEWABLE;
    Some(mapped && !minimized && active == Some(win))
}

fn x11_show(win: u32) -> Option<()> {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{AtomEnum, ClientMessageEvent, ConnectionExt as _, EventMask, MapState};
    let (conn, n) = x11_conn()?;
    let root = conn.setup().roots.get(n)?.root;
    let hidden_atom = atom(&conn, "_NET_WM_STATE_HIDDEN")?;
    let minimized =
        conn.get_property(false, win, atom(&conn, "_NET_WM_STATE")?, AtomEnum::ATOM, 0, 64).ok()?.reply().ok()?.value32().is_some_and(|mut v| v.any(|a| a == hidden_atom));
    let mapped = conn.get_window_attributes(win).ok()?.reply().ok()?.map_state == MapState::VIEWABLE;
    // Cachée ou réduite : l'app la réaffiche elle-même (ICCCM), puis la passe au premier plan.
    if !mapped || minimized {
        conn.map_window(win).ok()?;
        conn.flush().ok()?;
        std::thread::sleep(Duration::from_millis(20));
    }
    // Source 2 : demande de la barre des tâches, acceptée par KDE.
    let ev = ClientMessageEvent::new(32, win, atom(&conn, "_NET_ACTIVE_WINDOW")?, [2, 0, 0, 0, 0]);
    conn.send_event(false, root, EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY, ev).ok()?;
    sync(&conn)
}

/// Attend que le serveur ait traité les demandes : fermée aussitôt après un simple envoi, la
/// connexion perdait parfois ses demandes.
fn sync(conn: &impl x11rb::connection::Connection) -> Option<()> {
    use x11rb::protocol::xproto::ConnectionExt as _;
    conn.get_input_focus().ok()?.reply().ok().map(|_| ())
}

// --- Instance unique ---------------------------------------------------------------------------

/// Verrou d'instance gardé ouvert jusqu'à la fin du processus.
static LISTENER: Mutex<Option<std::os::unix::net::UnixListener>> = Mutex::new(None);

/// Adresse (socket abstrait, propre à l'utilisateur et au mode) de l'instance qui tourne.
fn instance_addr(mode: &str) -> Option<std::os::unix::net::SocketAddr> {
    use std::os::linux::net::SocketAddrExt;
    use std::os::unix::fs::MetadataExt;
    let uid = std::fs::metadata("/proc/self").map(|m| m.uid()).unwrap_or(0);
    std::os::unix::net::SocketAddr::from_abstract_name(format!("WorkTable.Instance.{mode}.{uid}")).ok()
}

/// Envoie une demande (« show » ou « quit ») à l'instance qui tourne.
fn signal(addr: &std::os::unix::net::SocketAddr, cmd: &str) {
    use std::io::Write;
    if let Ok(mut s) = std::os::unix::net::UnixStream::connect_addr(addr) {
        let _ = s.write_all(cmd.as_bytes());
    }
}

/// `true` si aucune autre instance ne tourne (celle-ci garde le verrou et écoute les demandes) ;
/// sinon l'autre est rouverte. `replace` : on lui demande plutôt de quitter et on prend sa place
/// (nouvelle compilation en développement) ; après une mise à jour, l'ancienne version se ferme
/// d'elle-même. On attend alors sa fermeture (10 s au plus).
pub fn single_instance(mode: &str, after_update: bool, replace: bool) -> bool {
    let Some(addr) = instance_addr(mode) else { return true };
    let wait = after_update || replace;
    for k in 0..100 {
        match std::os::unix::net::UnixListener::bind_addr(&addr) {
            Ok(l) => {
                listen(l);
                return true;
            }
            Err(e) if e.kind() != std::io::ErrorKind::AddrInUse => return true,
            Err(_) => {}
        }
        if !wait {
            break;
        }
        if k == 0 && replace && !after_update {
            signal(&addr, "quit");
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    signal(&addr, "show");
    false
}

/// Fil d'écoute des demandes des autres instances.
fn listen(l: std::os::unix::net::UnixListener) {
    let Ok(l2) = l.try_clone() else { return };
    *LISTENER.lock().unwrap_or_else(|e| e.into_inner()) = Some(l);
    let _ = std::thread::Builder::new().name("wt-instance".into()).spawn(move || {
        use std::io::Read;
        for mut s in l2.incoming().flatten() {
            let mut cmd = String::new();
            let _ = s.read_to_string(&mut cmd);
            match cmd.trim() {
                // Avant l'écran de connexion passé, rien n'est encore chargé : arrêt immédiat.
                "quit" if ctx().is_none() => std::process::exit(0),
                "quit" => quit_now(),
                _ => {
                    show();
                }
            }
        }
    });
}
