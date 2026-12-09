// Оболочка приложения Threadline: окно на системном WebView и локальный сервер рядом (sidecar threadline-server).
// Оболочка выбирает порт на 127.0.0.1 и папку данных, запускает сервер, пока он стартует, показывает «Запуск…»
// (ui/index.html), а когда /api/health отвечает, открывает в окне сам интерфейс. Выход из приложения закрывает
// stdin сервера: сервер сам закрывает базу и снимает блокировку, оболочка ждёт его до 10 секунд.
// Ссылки на другие сайты открываются в браузере по умолчанию, а не в окне. Обновления — в update.rs.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::env;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use tauri::menu::{AboutMetadata, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::webview::{DownloadEvent, NewWindowResponse};
use tauri::{AppHandle, Manager, RunEvent, Theme, Url, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_opener::OpenerExt;

mod update;

const MAIN: &str = "main";
/// Сколько ждать первого ответа сервера: первый запуск распаковывает файлы и создаёт базу.
const START_LIMIT: Duration = Duration::from_secs(90);
/// Сколько ждать остановки сервера при выходе: дальше он завершается принудительно.
const STOP_LIMIT: Duration = Duration::from_secs(10);
const LOCK_FILE: &str = "local.lock";
const PORT_FILE: &str = "desktop-port";
const LOG_FILE: &str = "threadline.log";
const DATA_ENV: &str = "THREADLINE_DATA";

// ---------- Язык ----------

#[derive(Clone, Copy, PartialEq)]
enum Lang {
    Ru,
    En,
}

fn lang() -> Lang {
    match sys_locale::get_locale() {
        Some(l) if l.to_lowercase().starts_with("ru") => Lang::Ru,
        _ => Lang::En,
    }
}

fn tr(lang: Lang, ru: &'static str, en: &'static str) -> &'static str {
    if lang == Lang::Ru {
        ru
    } else {
        en
    }
}

// ---------- Папки ----------

fn home() -> PathBuf {
    env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

fn env_dir(name: &str) -> Option<PathBuf> {
    env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// Папка данных: переменная THREADLINE_DATA, иначе папка системы. Те же пути у сервера (src/places.mjs).
fn data_dir() -> PathBuf {
    if let Some(v) = env::var(DATA_ENV).ok().filter(|v| !v.trim().is_empty()) {
        let v = v.trim();
        return match v.strip_prefix("~/") {
            Some(rest) => home().join(rest),
            None => PathBuf::from(v),
        };
    }
    if cfg!(target_os = "macos") {
        home().join("Library").join("Application Support").join("Threadline")
    } else if cfg!(windows) {
        env_dir("APPDATA").unwrap_or_else(|| home().join("AppData").join("Roaming")).join("Threadline")
    } else {
        env_dir("XDG_DATA_HOME").unwrap_or_else(|| home().join(".local").join("share")).join("threadline")
    }
}

/// Папка с правами 0700: в ней токены хранилищ.
fn ensure_private_dir(dir: &Path) -> std::io::Result<()> {
    if dir.is_dir() {
        return Ok(());
    }
    let mut b = fs::DirBuilder::new();
    b.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        b.mode(0o700);
    }
    b.create(dir)
}

/// Сервер лежит рядом с исполняемым файлом окна: так его кладёт сборка Tauri (externalBin).
fn sidecar_path() -> PathBuf {
    let exe = env::current_exe().unwrap_or_default();
    let dir = exe.parent().map(Path::to_path_buf).unwrap_or_default();
    dir.join(format!("threadline-server{}", env::consts::EXE_SUFFIX))
}

// ---------- Сервер ----------

/// Отвечает ли на порту Threadline: GET /api/health с кодом 200 и status ok.
fn answers(port: u16) -> bool {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let Ok(mut s) = TcpStream::connect_timeout(&addr, Duration::from_millis(400)) else {
        return false;
    };
    let _ = s.set_read_timeout(Some(Duration::from_millis(1500)));
    let _ = s.set_write_timeout(Some(Duration::from_millis(500)));
    if s.write_all(b"GET /api/health HTTP/1.0\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n").is_err() {
        return false;
    }
    let mut buf = Vec::new();
    let _ = s.take(4096).read_to_end(&mut buf);
    let text = String::from_utf8_lossy(&buf);
    (text.starts_with("HTTP/1.1 200") || text.starts_with("HTTP/1.0 200")) && text.contains("\"status\":\"ok\"")
}

fn port_free(port: u16) -> bool {
    TcpListener::bind(("127.0.0.1", port)).is_ok()
}

/// Порт сервера: прошлый, если свободен, иначе выданный системой. Постоянный порт сохраняет настройки интерфейса
/// в окне между запусками: тема и язык хранятся по адресу страницы.
fn choose_port(data: &Path) -> std::io::Result<u16> {
    let file = data.join(PORT_FILE);
    if let Some(p) = fs::read_to_string(&file).ok().and_then(|s| s.trim().parse::<u16>().ok()) {
        if p > 1024 && port_free(p) {
            return Ok(p);
        }
    }
    let port = TcpListener::bind(("127.0.0.1", 0))?.local_addr()?.port();
    let _ = fs::write(&file, format!("{port}\n"));
    Ok(port)
}

/// Порт уже работающей копии с этой папкой данных (блокировка локального режима), если она отвечает.
fn running_port(data: &Path) -> Option<u16> {
    let text = fs::read_to_string(data.join(LOCK_FILE)).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    let port = u16::try_from(v.get("port")?.as_u64()?).ok()?;
    answers(port).then_some(port)
}

struct Shared {
    lang: Lang,
    data: PathBuf,
    log: PathBuf,
    /// Адрес интерфейса, когда сервер ответил.
    url: Mutex<Option<Url>>,
    /// Свой процесс сервера. None — сервер не запущен или это чужая копия с той же папкой.
    child: Mutex<Option<Child>>,
}

impl Shared {
    fn url(&self) -> Option<Url> {
        self.url.lock().ok().and_then(|u| u.clone())
    }
}

fn spawn_server(s: &Shared, port: u16) -> std::io::Result<Child> {
    let log = File::create(&s.log)?;
    let mut cmd = Command::new(sidecar_path());
    cmd.arg("--sidecar")
        .arg("--no-open")
        .arg("--port")
        .arg(port.to_string())
        .arg("--data")
        .arg(&s.data)
        .stdin(Stdio::piped())
        .stdout(log.try_clone()?)
        .stderr(log);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // Без окна консоли рядом с окном приложения.
        cmd.creation_flags(0x0800_0000);
    }
    cmd.spawn()
}

/// Запуск сервера и ожидание ответа. Ok — адрес интерфейса, Err — текст для экрана ошибки.
fn start_server(s: &Shared) -> Result<Url, String> {
    let l = s.lang;
    ensure_private_dir(&s.data).map_err(|e| format!("{}: {e}", tr(l, "Папка данных недоступна", "The data folder is not available")))?;
    let port = match running_port(&s.data) {
        Some(port) => port,
        None => {
            let port = choose_port(&s.data).map_err(|e| format!("{}: {e}", tr(l, "Не удалось выбрать порт", "Could not pick a port")))?;
            let child = spawn_server(s, port).map_err(|e| format!("{}: {e}", tr(l, "Сервер не запустился", "The server did not start")))?;
            *s.child.lock().unwrap() = Some(child);
            let started = Instant::now();
            loop {
                if answers(port) {
                    break;
                }
                if let Some(c) = s.child.lock().unwrap().as_mut() {
                    if let Ok(Some(status)) = c.try_wait() {
                        return Err(format!("{} ({status})", tr(l, "Сервер остановился при запуске", "The server stopped while starting")));
                    }
                }
                if started.elapsed() > START_LIMIT {
                    return Err(tr(l, "Сервер не ответил за 90 секунд", "The server did not answer within 90 seconds").to_string());
                }
                thread::sleep(Duration::from_millis(150));
            }
            port
        }
    };
    Url::parse(&format!("http://127.0.0.1:{port}/")).map_err(|e| e.to_string())
}

/// Остановка своего сервера: закрытый stdin — знак остановиться самому; не успел — принудительно.
fn stop_server(s: &Shared) {
    let Some(mut child) = s.child.lock().ok().and_then(|mut c| c.take()) else {
        return;
    };
    drop(child.stdin.take());
    let deadline = Instant::now() + STOP_LIMIT;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => return,
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(50)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return;
            }
        }
    }
}

// ---------- Окно ----------

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(MAIN) {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

fn js_str(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into())
}

fn show_error(w: &WebviewWindow, s: &Shared, message: &str) {
    let l = s.lang;
    let script = format!(
        "window.threadlineError && window.threadlineError({}, {}, {})",
        js_str(tr(l, "Threadline не запустился", "Threadline did not start")),
        js_str(message),
        js_str(&format!("{} {}", tr(l, "Журнал сервера:", "Server log:"), s.log.display())),
    );
    let _ = w.eval(script);
}

/// Адрес своего интерфейса или служебные страницы окна. Всё остальное уходит в браузер.
fn inside(url: &Url, own: Option<&Url>) -> bool {
    match url.scheme() {
        "tauri" | "about" | "data" | "blob" => return true,
        _ => {}
    }
    if url.host_str() == Some("tauri.localhost") {
        return true;
    }
    own.is_some_and(|o| url.scheme() == o.scheme() && url.host_str() == o.host_str() && url.port_or_known_default() == o.port_or_known_default())
}

fn open_outside(app: &AppHandle, url: &Url) {
    if matches!(url.scheme(), "http" | "https" | "mailto") {
        let _ = app.opener().open_url(url.as_str(), None::<&str>);
    }
}

/// Скачанный файл (CSV сводной страницы и другие) — в папку «Загрузки», без замены уже лежащего там.
fn download_target(app: &AppHandle, suggested: &Path) -> Option<PathBuf> {
    let dir = app.path().download_dir().ok()?;
    let name = suggested.file_name()?.to_string_lossy().to_string();
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s.to_string(), format!(".{e}")),
        _ => (name.clone(), String::new()),
    };
    let mut path = dir.join(&name);
    let mut n = 1;
    while path.exists() {
        path = dir.join(format!("{stem} ({n}){ext}"));
        n += 1;
    }
    Some(path)
}

fn build_window(app: &AppHandle, s: Arc<Shared>) -> tauri::Result<WebviewWindow> {
    let nav = s.clone();
    let nav_app = app.clone();
    let new_app = app.clone();
    WebviewWindowBuilder::new(app, MAIN, WebviewUrl::App("index.html".into()))
        .title("Threadline")
        .inner_size(1360.0, 880.0)
        .min_inner_size(900.0, 600.0)
        .center()
        .on_navigation(move |url| {
            if inside(url, nav.url().as_ref()) {
                return true;
            }
            open_outside(&nav_app, url);
            false
        })
        .on_new_window(move |url, _features| {
            open_outside(&new_app, &url);
            NewWindowResponse::Deny
        })
        .on_download(|webview, event| {
            if let DownloadEvent::Requested { destination, .. } = event {
                if let Some(path) = download_target(webview.app_handle(), destination) {
                    *destination = path;
                }
            }
            true
        })
        .build()
}

// ---------- Тема заголовка окна ----------

/// Заголовок окна в теме интерфейса, а не системы. Выбор темы интерфейс пишет в cookie threadline.theme
/// (light, dark или system); окно читает её раз в секунду. Нет cookie или system — заголовок как в системе.
/// Читать cookie в главном потоке нельзя (на Windows это блокирует окно), поэтому отдельный поток.
fn follow_theme(window: WebviewWindow, url: Url) {
    let mut last: Option<Option<Theme>> = None;
    loop {
        let Ok(cookies) = window.cookies_for_url(url.clone()) else { return };
        let theme = match cookies.iter().find(|c| c.name() == "threadline.theme").map(|c| c.value().to_string()).as_deref() {
            Some("dark") => Some(Theme::Dark),
            Some("light") => Some(Theme::Light),
            _ => None,
        };
        if last != Some(theme) {
            if window.set_theme(theme).is_err() {
                return;
            }
            last = Some(theme);
        }
        thread::sleep(Duration::from_secs(1));
    }
}

// ---------- Меню ----------

fn build_menu(app: &AppHandle, l: Lang) -> tauri::Result<Menu<tauri::Wry>> {
    let about = PredefinedMenuItem::about(
        app,
        Some(tr(l, "О Threadline", "About Threadline")),
        Some(AboutMetadata {
            name: Some("Threadline".into()),
            version: Some(app.package_info().version.to_string()),
            copyright: Some("© 2026 Igor Bogdanov, Aleksandr Ivanov".into()),
            comments: Some(tr(l, "Маски и роли выключены. Для пробы и для разработчиков.", "Masks and roles are off. For a trial and for developers.").into()),
            website: Some("https://github.com/bogdanov-igor/threadline-desktop".into()),
            ..Default::default()
        }),
    )?;
    let updates = MenuItem::with_id(app, "updates", tr(l, "Проверить обновления…", "Check for Updates…"), true, None::<&str>)?;
    let browser = MenuItem::with_id(app, "browser", tr(l, "Открыть в браузере", "Open in Browser"), true, Some("CmdOrCtrl+Shift+B"))?;
    let data = MenuItem::with_id(app, "data", tr(l, "Папка данных", "Data Folder"), true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", tr(l, "Выйти", "Quit Threadline"), true, Some("CmdOrCtrl+Q"))?;
    let sep = || PredefinedMenuItem::separator(app);

    let app_menu = if cfg!(target_os = "macos") {
        Submenu::with_items(
            app,
            "Threadline",
            true,
            &[
                &about,
                &updates,
                &sep()?,
                &browser,
                &data,
                &sep()?,
                &PredefinedMenuItem::hide(app, Some(tr(l, "Скрыть Threadline", "Hide Threadline")))?,
                &PredefinedMenuItem::hide_others(app, Some(tr(l, "Скрыть остальные", "Hide Others")))?,
                &PredefinedMenuItem::show_all(app, Some(tr(l, "Показать все", "Show All")))?,
                &sep()?,
                &quit,
            ],
        )?
    } else {
        Submenu::with_items(app, tr(l, "Файл", "File"), true, &[&browser, &data, &sep()?, &about, &updates, &sep()?, &quit])?
    };
    // Правка нужна macOS: без неё в окне не работают Cmd+C, Cmd+V и Cmd+A.
    let edit = Submenu::with_items(
        app,
        tr(l, "Правка", "Edit"),
        true,
        &[
            &PredefinedMenuItem::undo(app, Some(tr(l, "Отменить", "Undo")))?,
            &PredefinedMenuItem::redo(app, Some(tr(l, "Повторить", "Redo")))?,
            &sep()?,
            &PredefinedMenuItem::cut(app, Some(tr(l, "Вырезать", "Cut")))?,
            &PredefinedMenuItem::copy(app, Some(tr(l, "Копировать", "Copy")))?,
            &PredefinedMenuItem::paste(app, Some(tr(l, "Вставить", "Paste")))?,
            &PredefinedMenuItem::select_all(app, Some(tr(l, "Выбрать всё", "Select All")))?,
        ],
    )?;
    let window = Submenu::with_items(
        app,
        tr(l, "Окно", "Window"),
        true,
        &[
            &PredefinedMenuItem::minimize(app, Some(tr(l, "Свернуть", "Minimize")))?,
            &PredefinedMenuItem::close_window(app, Some(tr(l, "Закрыть окно", "Close Window")))?,
        ],
    )?;
    Menu::with_items(app, &[&app_menu, &edit, &window])
}

fn on_menu(app: &AppHandle, id: &str) {
    let s = app.state::<Arc<Shared>>().inner().clone();
    match id {
        "browser" => {
            if let Some(url) = s.url() {
                let _ = app.opener().open_url(url.as_str(), None::<&str>);
            }
        }
        "data" => {
            let _ = ensure_private_dir(&s.data);
            let _ = app.opener().open_path(s.data.to_string_lossy(), None::<&str>);
        }
        "updates" => update::check_now(app),
        "quit" => app.exit(0),
        _ => {}
    }
}

fn main() {
    let l = lang();
    let data = data_dir();
    let shared = Arc::new(Shared { lang: l, log: data.join(LOG_FILE), data, url: Mutex::new(None), child: Mutex::new(None) });

    let app = tauri::Builder::default()
        // Второй запуск не открывает второе окно, а показывает первое.
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| show_main(app)))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(shared.clone())
        .setup(move |app| {
            let handle = app.handle().clone();
            app.set_menu(build_menu(&handle, l)?)?;
            app.on_menu_event(|app, event| on_menu(app, event.id().as_ref()));
            let window = build_window(&handle, shared.clone())?;
            let s = shared.clone();
            thread::spawn(move || match start_server(&s) {
                Ok(url) => {
                    *s.url.lock().unwrap() = Some(url.clone());
                    let _ = window.navigate(url.clone());
                    update::watch(window.app_handle().clone());
                    follow_theme(window, url);
                }
                Err(message) => {
                    // Экран «Запуск…» мог ещё не загрузиться: ошибка показывается, когда в нём есть обработчик.
                    thread::sleep(Duration::from_millis(400));
                    show_error(&window, &s, &message);
                }
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            // macOS: закрытое окно прячется, приложение остаётся в Dock; значок в Dock показывает окно снова.
            if cfg!(target_os = "macos") {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("окно Threadline не создалось");

    app.run(|app, event| match event {
        #[cfg(target_os = "macos")]
        RunEvent::Reopen { .. } => show_main(app),
        RunEvent::Exit => stop_server(app.state::<Arc<Shared>>().inner()),
        _ => {}
    });
}
