// Обновления приложения через tauri-plugin-updater. Манифест latest.json лежит в последнем релизе на GitHub, архив
// приложения подписан ключом обновлений; публичная часть ключа — plugins.updater.pubkey в tauri.conf.json, без
// верной подписи архив не устанавливается.
//
// Тихая проверка идёт через несколько секунд после того, как окно показало интерфейс, и дальше, пока приложение
// открыто, но не чаще раза в 6 часов: время последней проверки, на которую сервер ответил, лежит в файле
// update-check папки данных. Ошибки сети она не показывает, без сети просто ждёт следующего раза. Проверка из меню
// идёт всегда и говорит, чем кончилась. Есть новая версия — системное окно с вопросом; согласие — загрузка с ходом
// в окне и на значке в Dock, остановка сервера, замена приложения и перезапуск.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tauri::window::{ProgressBarState, ProgressBarStatus};
use tauri::{AppHandle, Manager, WebviewWindow};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::{js_str, show_error, show_main, start_server, stop_server, tr, Lang, Shared, MAIN};

/// Тихая проверка не чаще этого.
const CHECK_EVERY: Duration = Duration::from_secs(6 * 60 * 60);
/// Первая тихая проверка — после того, как интерфейс загрузился.
const FIRST_DELAY: Duration = Duration::from_secs(5);
/// Как часто смотреть, не пора ли проверить снова. Часы на стене, а не таймер: сон компьютера таймер не считает.
const POLL: Duration = Duration::from_secs(30 * 60);
const CHECK_FILE: &str = "update-check";
/// Сколько символов «Что нового» помещается в окно с вопросом.
const NOTES_LIMIT: usize = 1200;

const IDLE: u8 = 0;
const CHECKING: u8 = 1;
const UPDATING: u8 = 2;
static STATE: AtomicU8 = AtomicU8::new(IDLE);
/// «Проверить обновления…» нажали, пока шла тихая проверка: её итог показывается как итог проверки из меню.
static ASKED: AtomicBool = AtomicBool::new(false);

fn shared(app: &AppHandle) -> Arc<Shared> {
    app.state::<Arc<Shared>>().inner().clone()
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Пора ли тихой проверке. Время из будущего (часы перевели назад) — тоже пора.
fn due(s: &Shared) -> bool {
    let last = fs::read_to_string(s.data.join(CHECK_FILE)).ok().and_then(|t| t.trim().parse::<u64>().ok());
    match last {
        Some(t) => t > now() || now() - t >= CHECK_EVERY.as_secs(),
        None => true,
    }
}

fn mark_checked(s: &Shared) {
    let _ = fs::write(s.data.join(CHECK_FILE), format!("{}\n", now()));
}

/// Тихие проверки, пока приложение открыто. Сборка для разработки не проверяет: её нечем заменить.
pub fn watch(app: AppHandle) {
    if cfg!(debug_assertions) {
        return;
    }
    thread::spawn(move || {
        thread::sleep(FIRST_DELAY);
        loop {
            if due(&shared(&app)) {
                check(&app, false);
            }
            thread::sleep(POLL);
        }
    });
}

/// «Проверить обновления…» в меню.
pub fn check_now(app: &AppHandle) {
    let app = app.clone();
    thread::spawn(move || check(&app, true));
}

fn check(app: &AppHandle, manual: bool) {
    if STATE.compare_exchange(IDLE, CHECKING, Ordering::SeqCst, Ordering::SeqCst).is_err() {
        // Идёт тихая проверка — её итог покажется; идёт обновление — его ход виден в окне.
        if manual {
            ASKED.store(true, Ordering::SeqCst);
            show_main(app);
        }
        return;
    }
    ASKED.store(false, Ordering::SeqCst);
    let s = shared(app);
    let l = s.lang;
    let result = tauri::async_runtime::block_on(async {
        app.updater_builder()
            // Сеть пропала посреди ответа или загрузки — ошибка через минуту тишины, а не вечное ожидание.
            .configure_client(|c| c.connect_timeout(Duration::from_secs(20)).read_timeout(Duration::from_secs(60)))
            .build()?
            .check()
            .await
    });
    let manual = manual || ASKED.swap(false, Ordering::SeqCst);
    match result {
        Ok(Some(update)) => {
            mark_checked(&s);
            if let Some(place) = fixed_place() {
                say(app, MessageDialogKind::Info, &available(l, &update.version), &moved_hint(l, &place));
            } else if ask(app, l, &update) {
                STATE.store(UPDATING, Ordering::SeqCst);
                install(app, &s, update);
            }
        }
        Ok(None) => {
            mark_checked(&s);
            if manual {
                let version = app.package_info().version.to_string();
                let text = match l {
                    Lang::Ru => format!("Threadline {version} — последняя версия."),
                    Lang::En => format!("Threadline {version} is the latest version."),
                };
                say(app, MessageDialogKind::Info, tr(l, "Обновлений нет", "You’re up to date"), &text);
            }
        }
        Err(e) => {
            if manual {
                let text = format!(
                    "{}\n\n{e}",
                    tr(
                        l,
                        "Сервер обновлений не ответил или ответил ошибкой. Проверьте подключение к интернету и попробуйте позже.",
                        "The update server did not answer or answered with an error. Check your internet connection and try again later."
                    )
                );
                say(app, MessageDialogKind::Warning, tr(l, "Не удалось проверить обновления", "Could not check for updates"), &text);
            }
        }
    }
    STATE.store(IDLE, Ordering::SeqCst);
}

fn available(l: Lang, version: &str) -> String {
    match l {
        Lang::Ru => format!("Доступна версия {version}"),
        Lang::En => format!("Version {version} is available"),
    }
}

/// Окно для системного окна с вопросом: видимое главное окно, иначе вопрос сам по себе.
fn visible_window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(MAIN).filter(|w| w.is_visible().unwrap_or(false))
}

fn say(app: &AppHandle, kind: MessageDialogKind, title: &str, text: &str) {
    let mut d = app.dialog().message(text).title(title).kind(kind).buttons(MessageDialogButtons::Ok);
    if let Some(w) = visible_window(app) {
        d = d.parent(&w);
    }
    d.blocking_show();
}

/// «Что нового» на языке системы: notes_ru из манифеста для русского, иначе notes. Длинный текст обрезается.
fn notes(update: &Update, l: Lang) -> Option<String> {
    let ru = if l == Lang::Ru { update.raw_json.get("notes_ru").and_then(|v| v.as_str()) } else { None };
    let text = ru.or(update.body.as_deref())?.trim();
    if text.is_empty() {
        return None;
    }
    if text.chars().count() <= NOTES_LIMIT {
        return Some(text.to_string());
    }
    let cut: String = text.chars().take(NOTES_LIMIT).collect();
    Some(format!("{}…", cut.trim_end()))
}

/// Вопрос «Обновить и перезапустить» или «Позже». true — обновлять.
fn ask(app: &AppHandle, l: Lang, update: &Update) -> bool {
    let mut text = match l {
        Lang::Ru => format!("Сейчас установлена версия {}.", update.current_version),
        Lang::En => format!("You have version {}.", update.current_version),
    };
    if let Some(n) = notes(update, l) {
        text.push_str(tr(l, "\n\nЧто нового:\n", "\n\nWhat’s new:\n"));
        text.push_str(&n);
    }
    let mut d = app
        .dialog()
        .message(text)
        .title(available(l, &update.version))
        .kind(MessageDialogKind::Info)
        .buttons(MessageDialogButtons::OkCancelCustom(
            tr(l, "Обновить и перезапустить", "Update and Relaunch").into(),
            tr(l, "Позже", "Later").into(),
        ));
    if let Some(w) = visible_window(app) {
        d = d.parent(&w);
    }
    d.blocking_show()
}

// ---------- Место приложения ----------

/// Папка .app, из которой запущено приложение.
fn bundle_path() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    exe.ancestors().find(|p| p.extension().is_some_and(|e| e == "app")).map(PathBuf::from)
}

/// Место, где приложение не заменить: образ диска (том только для чтения) или временная копия, в которой macOS
/// запускает приложение из «Загрузок» (App Translocation). Возвращает путь для подсказки.
fn fixed_place() -> Option<PathBuf> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    let app = bundle_path()?;
    if app.to_string_lossy().contains("/AppTranslocation/") {
        return Some(app);
    }
    let probe = app.parent()?.join(format!(".threadline-update-{}", std::process::id()));
    match fs::File::create(&probe) {
        Ok(_) => {
            let _ = fs::remove_file(&probe);
            None
        }
        // 30 — EROFS, файловая система только для чтения. Нет прав на запись — не помеха: замену разрешит пароль.
        Err(e) if e.raw_os_error() == Some(30) => Some(app),
        Err(_) => None,
    }
}

fn moved_hint(l: Lang, place: &std::path::Path) -> String {
    match l {
        Lang::Ru => format!(
            "Threadline запущен оттуда, где его не заменить: {}.\n\nПеренесите Threadline в папку «Программы», откройте его оттуда и проверьте обновления снова.",
            place.display()
        ),
        Lang::En => format!(
            "Threadline is running from a place where it cannot be replaced: {}.\n\nMove Threadline to the Applications folder, open it from there and check for updates again.",
            place.display()
        ),
    }
}

// ---------- Установка ----------

/// Плашка хода обновления поверх страницы в окне. null вместо текста — убрать. Процент null — полоса без конца.
const PROGRESS_JS: &str = r#"(function (text, pct) {
  var id = 'threadline-update', box = document.getElementById(id);
  if (text === null) { if (box) box.remove(); return; }
  if (!box) {
    box = document.createElement('div');
    box.id = id;
    box.setAttribute('role', 'status');
    Object.assign(box.style, { position: 'fixed', right: '16px', bottom: '16px', zIndex: '2147483647', width: '300px',
      padding: '12px 14px', borderRadius: '10px', background: 'rgba(27, 29, 34, 0.94)', color: '#fff',
      font: '13px/1.4 -apple-system, BlinkMacSystemFont, "Segoe UI", system-ui, sans-serif',
      boxShadow: '0 6px 24px rgba(0, 0, 0, 0.28)', pointerEvents: 'none' });
    var label = document.createElement('div');
    var track = document.createElement('div');
    Object.assign(track.style, { marginTop: '8px', height: '4px', borderRadius: '2px', overflow: 'hidden',
      background: 'rgba(255, 255, 255, 0.2)' });
    var bar = document.createElement('div');
    Object.assign(bar.style, { height: '100%', width: '0', background: '#4f8fff', transition: 'width 0.2s' });
    track.appendChild(bar);
    box.appendChild(label);
    box.appendChild(track);
    document.body.appendChild(box);
  }
  box.firstChild.textContent = text;
  var b = box.lastChild.firstChild;
  b.style.width = pct === null ? '100%' : pct + '%';
  b.style.opacity = pct === null ? '0.5' : '1';
})"#;

fn progress(w: Option<&WebviewWindow>, text: Option<&str>, pct: Option<u64>) {
    let Some(w) = w else { return };
    let js_text = text.map(js_str).unwrap_or_else(|| "null".into());
    let js_pct = pct.map_or_else(|| "null".into(), |p| p.to_string());
    let _ = w.eval(format!("{PROGRESS_JS}({js_text}, {js_pct})"));
    // Значок в Dock (на Windows — на панели задач): ход загрузки, полоса без конца или ничего.
    let status = match (text, pct) {
        (None, _) => ProgressBarStatus::None,
        (Some(_), None) => ProgressBarStatus::Indeterminate,
        (Some(_), Some(_)) => ProgressBarStatus::Normal,
    };
    let _ = w.set_progress_bar(ProgressBarState { status: Some(status), progress: pct });
}

/// Загрузка с проверкой подписи, остановка сервера, замена приложения и перезапуск. Если что-то не вышло,
/// приложение остаётся прежним и работает дальше, а ошибка показывается.
fn install(app: &AppHandle, s: &Arc<Shared>, update: Update) {
    let l = s.lang;
    let v = update.version.clone();
    show_main(app);
    let window = app.get_webview_window(MAIN);
    let w = window.as_ref();
    let downloading = |tail: String| match l {
        Lang::Ru => format!("Загрузка Threadline {v}… {tail}"),
        Lang::En => format!("Downloading Threadline {v}… {tail}"),
    };
    progress(w, Some(&downloading(String::new())), Some(0));

    let mut got: u64 = 0;
    let mut shown: Option<u64> = None;
    let bytes = tauri::async_runtime::block_on(update.download(
        |chunk, total| {
            got += chunk as u64;
            // Плашка меняется, только когда меняется число: процент, а без размера — мегабайты.
            let (key, tail, pct) = match total.filter(|t| *t > 0) {
                Some(t) => {
                    let p = (got * 100 / t).min(100);
                    (p, format!("{p}{}%", tr(l, "\u{a0}", "")), Some(p))
                }
                None => {
                    let mb = got / (1024 * 1024);
                    (mb, format!("{mb}\u{a0}{}", tr(l, "МБ", "MB")), None)
                }
            };
            if shown != Some(key) {
                shown = Some(key);
                progress(w, Some(&downloading(tail)), pct);
            }
        },
        || {},
    ));
    let bytes = match bytes {
        Ok(b) => b,
        Err(e) => {
            progress(w, None, None);
            failed(app, l, tr(l, "Не удалось загрузить обновление", "Could not download the update"), &e.to_string());
            return;
        }
    };

    let installing = match l {
        Lang::Ru => format!("Установка Threadline {v}. Приложение перезапустится."),
        Lang::En => format!("Installing Threadline {v}. The app will relaunch."),
    };
    progress(w, Some(&installing), None);
    // Сервер закрывает базу и снимает блокировку до замены файлов: новая версия начнёт с чистой папки данных.
    stop_server(s);
    if let Err(e) = update.install(&bytes) {
        progress(w, None, None);
        // Сервер прежней версии запускается снова, окно возвращается к интерфейсу.
        match start_server(s) {
            Ok(url) => {
                *s.url.lock().unwrap() = Some(url.clone());
                if let Some(w) = w {
                    let _ = w.navigate(url);
                }
            }
            Err(message) => {
                if let Some(w) = w {
                    show_error(w, s, &message);
                }
            }
        }
        failed(app, l, tr(l, "Не удалось установить обновление", "Could not install the update"), &e.to_string());
        return;
    }
    // Перезапуск через выход: сначала обработчики выхода, потом новая копия с теми же аргументами и переменными.
    app.restart();
}

fn failed(app: &AppHandle, l: Lang, title: &str, detail: &str) {
    let text = format!(
        "{}\n\n{detail}",
        tr(
            l,
            "Threadline работает дальше в прежней версии. Попробуйте позже: «Проверить обновления…» в меню.",
            "Threadline keeps running the current version. Try again later with “Check for Updates…” in the menu."
        )
    );
    say(app, MessageDialogKind::Warning, title, &text);
}
