//! Live wallpapers shown by Lu Wallpaper: its library as the grid, played and taken away through its command line.
use super::{RUN, RUN_NAME, SCREEN, Video, grid, screen_text};
use crate::*;
use std::{path::{Path, PathBuf}, sync::{Mutex, atomic::{AtomicBool, Ordering::Relaxed}}};
use winrust_common::{live_wallpaper::{Live, displays}, lu_wallpaper::{self as app, Wallpaper}};

/// What stands before a wallpaper's id where a video has its path.
const ID: &str = "lu:";

#[derive(Default)]
struct State {
    library: Vec<Wallpaper>,
    /// (display number, wallpaper id)
    shown: Vec<(usize, String)>,
    error: Option<String>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);
static BUSY: AtomicBool = AtomicBool::new(false);
static NEWS: AtomicBool = AtomicBool::new(false);

/// lu-wallpaper.exe, looked up once.
pub(super) fn lu() -> Option<PathBuf> {
    static EXE: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    EXE.get_or_init(app::exe).clone()
}

fn state<T>(f: impl FnOnce(Option<&State>) -> T) -> T {
    f(STATE.lock().unwrap_or_else(|e| e.into_inner()).as_ref())
}

/// Reads the library and what shows, after `first`; the page is built again when the answer is there.
fn load(exe: PathBuf, first: Option<Vec<String>>) {
    std::thread::spawn(move || {
        let did = first.map_or(Ok(String::new()), |a| app::run(&exe, &a.iter().map(String::as_str).collect::<Vec<_>>()));
        let new = match app::run(&exe, &["list", "--json"]) {
            Ok(list) => State {
                library: app::library(&list),
                shown: app::shown(&app::run(&exe, &["status", "--json"]).unwrap_or_default()),
                error: did.err(),
            },
            Err(e) => State { error: Some(e), ..State::default() },
        };
        *STATE.lock().unwrap_or_else(|e| e.into_inner()) = Some(new);
        BUSY.store(false, Relaxed);
        NEWS.store(true, Relaxed);
        input::ping();
    });
}

/// True once after the state was read: the rows are to be built again.
pub(crate) fn news() -> bool {
    NEWS.swap(false, Relaxed)
}

/// The number Lu Wallpaper gives the `n`th display (from 1, as Windows lists them); None = all of them.
fn number(n: usize) -> Option<usize> {
    let at: Vec<_> = displays().iter().map(|d| (d.rect.0, d.rect.1)).collect();
    app::number(&at, n.checked_sub(1)?)
}

fn on(shown: &[(usize, String)], n: usize) -> Option<&str> {
    let number = number(n);
    shown.iter().find(|(m, _)| number.is_none_or(|n| n == *m)).map(|(_, id)| id.as_str())
}

pub(super) fn chosen(path: &str) -> bool {
    let Some(id) = path.strip_prefix(ID) else { return false };
    state(|s| s.is_some_and(|s| on(&s.shown, SCREEN.get()) == Some(id)))
}

/// The picture of what shows on the `n`th display (0 = any).
pub(super) fn picture(n: usize) -> Option<Option<PathBuf>> {
    state(|s| {
        let s = s?;
        let id = on(&s.shown, n)?;
        Some(s.library.iter().find(|w| w.id == id).and_then(|w| w.thumbnail.clone()))
    })
}

/// Has Lu Wallpaper show `what` (one of its own, or a file it takes into its library) on the chosen display, or nothing (None).
pub(super) fn play(exe: &Path, what: Option<&str>) {
    let mut live = Live::load();
    if live.active() {
        live.set_video(None, "");
        let _ = live.save(); // our own player ends once nothing is chosen
    }
    sys::set_hkcu_string(RUN, RUN_NAME, "");
    let mut args = match what {
        Some(w) => vec!["set".to_string(), w.strip_prefix(ID).unwrap_or(w).to_string()],
        None => vec!["close".to_string()],
    };
    if let Some(n) = number(SCREEN.get()) { args.extend(["-m".to_string(), n.to_string()]); }
    load(exe.to_path_buf(), Some(args));
}

/// A still picture took the place of what showed.
pub(crate) fn stopped() {
    if let Some(s) = STATE.lock().unwrap_or_else(|e| e.into_inner()).as_mut() { s.shown.clear(); }
}

pub(super) fn filter() -> String {
    format!("{}\0*.mp4;*.m4v;*.mov;*.wmv;*.mkv;*.webm;*.avi;*.gif;*.html;*.htm;*.jpg;*.jpeg;*.png;*.webp;*.zip",
        t!("Живые обои", "Live wallpapers", ar: "الخلفيات الحية", ja: "ライブ壁紙", pt: "Planos de fundo animados", zh: "动态壁纸", es: "Fondos animados", de: "Live-Hintergründe", fr: "Fonds animés", tr: "Canlı duvar kâğıtları", tw: "動態桌布", ko: "라이브 배경 화면", uk: "Живі шпалери", pl: "Żywe tapety"))
}

pub(super) fn open() {
    if let Some(exe) = lu() { app::open(&exe); }
}

pub(super) fn rows(mut rows: Vec<Row>, exe: &Path) -> Vec<Row> {
    let known = state(|s| s.map(|s| (s.library.clone(), s.error.clone())));
    if known.is_none() && !BUSY.swap(true, Relaxed) { load(exe.to_path_buf(), None); }
    if displays().len() > 1 {
        rows.push(Row::Cycle(t!("Экран", "Display", ar: "العرض", ja: "ディスプレイ", pt: "Tela", zh: "显示器", es: "Pantalla", de: "Bildschirm", fr: "Écran", tr: "Ekran", tw: "顯示器", ko: "디스플레이", uk: "Екран", pl: "Ekran").into(), screen_text, Op::LiveScreen));
    }
    rows.push(Row::Item(t!("Открыть Lu Wallpaper", "Open Lu Wallpaper", ar: "فتح Lu Wallpaper", ja: "Lu Wallpaper を開く", pt: "Abrir o Lu Wallpaper", zh: "打开 Lu Wallpaper", es: "Abrir Lu Wallpaper", de: "Lu Wallpaper öffnen", fr: "Ouvrir Lu Wallpaper", tr: "Lu Wallpaper'ı aç", tw: "開啟 Lu Wallpaper", ko: "Lu Wallpaper 열기", uk: "Відкрити Lu Wallpaper", pl: "Otwórz Lu Wallpaper").into(), String::new(), Cmd::Engine));
    rows.push(Row::Item(t!("Выключить живые обои", "Turn live wallpaper off", ar: "إيقاف تشغيل الخلفية الحية", ja: "ライブ壁紙をオフにする", pt: "Desativar o plano de fundo animado", zh: "关闭动态壁纸", es: "Desactivar el fondo animado", de: "Live-Hintergrund ausschalten", fr: "Désactiver le fond animé", tr: "Canlı duvar kâğıdını kapat", tw: "關閉動態桌布", ko: "라이브 배경 화면 끄기", uk: "Вимкнути живі шпалери", pl: "Wyłącz żywą tapetę").into(), String::new(), Cmd::LiveOff));
    let (library, error) = known.clone().unwrap_or_default();
    if known.is_none() {
        rows.push(Row::Info("Lu Wallpaper".into(), t!("Загрузка…", "Loading…", ar: "جارٍ التحميل…", ja: "読み込み中…", pt: "Carregando…", zh: "正在加载…", es: "Cargando…", de: "Wird geladen …", fr: "Chargement…", tr: "Yükleniyor…", tw: "正在載入…", ko: "불러오는 중…", uk: "Завантаження…", pl: "Wczytywanie…").into()));
    }
    if let Some(e) = error { rows.push(Row::Info("Lu Wallpaper".into(), e)); }
    grid(&mut rows, library.into_iter().map(|w| Video { path: format!("{ID}{}", w.id), title: w.title, preview: w.thumbnail }).collect());
    rows
}
