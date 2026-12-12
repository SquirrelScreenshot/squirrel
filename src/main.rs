#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")] // no console window in release builds

mod logo;
mod overlay;
mod settings;
mod settings_ui;

use std::{
    error::Error,
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState, hotkey::HotKey};
use image::{
    ImageEncoder, RgbImage, RgbaImage,
    buffer::ConvertBuffer,
    codecs::png::{CompressionType, FilterType, PngEncoder},
};
use overlay::{Action, Overlay};
use serde::{Deserialize, Serialize};
use settings::{APP, Settings, check_server};
use tray_icon::{
    Icon, TrayIcon, TrayIconBuilder,
    menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem},
};
use winit::{
    application::ApplicationHandler,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy},
    window::WindowId,
};

/// One of your uploads, kept so it can be deleted later. The delete token is the only proof you own it.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Upload {
    server: String,
    id: String,
    url: String,
    delete_token: String,
}

enum UserEvent {
    Menu(MenuEvent),
    Hotkey(GlobalHotKeyEvent),
    Status(String),
    SettingsClosed,
}

struct Items {
    capture: MenuItem,
    delete_last: MenuItem,
    folder: MenuItem,
    settings: MenuItem,
    quit: MenuItem,
}

struct App {
    settings: Settings,
    dir: PathBuf, // %APPDATA%\Squirrel: settings.json and history.json
    proxy: EventLoopProxy<UserEvent>,
    hotkeys: GlobalHotKeyManager,
    hotkey: Option<HotKey>,
    items: Items,
    tray: Option<TrayIcon>, // kept alive here, the icon disappears when dropped
    overlays: Vec<Overlay>, // one per screen while capturing
    settings_open: bool,
}

impl App {
    fn load_settings(&mut self) {
        let file = settings::file();
        if !file.exists() {
            let _ = Settings::default().save(&file);
        }
        self.settings = Settings::load(&file);
        self.register_hotkey();
    }

    fn register_hotkey(&mut self) {
        if let Some(old) = self.hotkey.take() {
            let _ = self.hotkeys.unregister(old);
        }
        match self.settings.hotkey.parse::<HotKey>() {
            Ok(hk) => match self.hotkeys.register(hk) {
                Ok(()) => self.hotkey = Some(hk),
                Err(e) => eprintln!("Failed to register hotkey {}: {e}", self.settings.hotkey),
            },
            Err(e) => eprintln!("Invalid hotkey {}: {e}", self.settings.hotkey),
        }
    }

    /// Opens the settings window as its own process. The hotkey is paused meanwhile, so pressing
    /// the current shortcut while recording a new one doesn't start a capture.
    fn open_settings(&mut self) {
        if self.settings_open {
            return;
        }
        let child =
            std::env::current_exe().and_then(|exe| Command::new(exe).arg("--settings").spawn());
        match child {
            Ok(mut child) => {
                self.settings_open = true;
                if let Some(hk) = self.hotkey.take() {
                    let _ = self.hotkeys.unregister(hk);
                }
                let proxy = self.proxy.clone();
                std::thread::spawn(move || {
                    let _ = child.wait();
                    let _ = proxy.send_event(UserEvent::SettingsClosed);
                });
            }
            Err(e) => eprintln!("Couldn't open settings: {e}"),
        }
    }

    fn capture(&mut self, el: &ActiveEventLoop) {
        if !self.overlays.is_empty() {
            return;
        }
        match overlay::open_all(el) {
            Ok(o) => self.overlays = o,
            Err(e) => eprintln!("Capture failed: {e}"),
        }
    }

    /// Runs `job` off the UI thread and shows its outcome in the tray tooltip.
    fn background(&self, job: impl FnOnce() -> Result<String, Box<dyn Error>> + Send + 'static) {
        let proxy = self.proxy.clone();
        std::thread::spawn(move || {
            let status = job().unwrap_or_else(|e| {
                eprintln!("{e}");
                format!("Failed: {e}")
            });
            let _ = proxy.send_event(UserEvent::Status(status));
        });
    }
}

impl ApplicationHandler<UserEvent> for App {
    fn resumed(&mut self, _el: &ActiveEventLoop) {
        if self.tray.is_some() {
            return;
        }
        let menu = Menu::new();
        let i = &self.items;
        let sep = PredefinedMenuItem::separator();
        let sep2 = PredefinedMenuItem::separator();
        menu.append_items(&[
            &i.capture,
            &i.delete_last,
            &sep,
            &i.folder,
            &i.settings,
            &sep2,
            &i.quit,
        ])
        .expect("tray menu");
        self.tray = Some(
            TrayIconBuilder::new()
                .with_tooltip(APP)
                .with_icon(Icon::from_rgba(logo::render(32), 32, 32).expect("tray icon")) // Windows scales it to the tray size
                .with_menu(Box::new(menu))
                .build()
                .expect("tray"),
        );
    }

    fn user_event(&mut self, el: &ActiveEventLoop, event: UserEvent) {
        match event {
            UserEvent::Hotkey(e)
                if e.state == HotKeyState::Pressed && Some(e.id) == self.hotkey.map(|h| h.id()) =>
            {
                self.capture(el)
            }
            UserEvent::Hotkey(_) => {}
            UserEvent::SettingsClosed => {
                self.settings_open = false;
                self.load_settings(); // picks up whatever was saved, and turns the hotkey back on
            }
            UserEvent::Status(text) => {
                println!("{text}");
                if let Some(tray) = &self.tray {
                    let _ = tray.set_tooltip(Some(format!("{APP}: {text}")));
                }
            }
            UserEvent::Menu(e) => {
                let id = e.id();
                if id == self.items.capture.id() {
                    self.capture(el)
                } else if id == self.items.delete_last.id() {
                    let history = self.dir.join("history.json");
                    self.background(move || delete_last(&history));
                } else if id == self.items.folder.id() {
                    open(&self.settings.save_dir)
                } else if id == self.items.settings.id() {
                    self.open_settings()
                } else if id == self.items.quit.id() {
                    el.exit()
                }
            }
        }
    }

    fn window_event(&mut self, _el: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(o) = self.overlays.iter_mut().find(|o| o.window.id() == id) else {
            return;
        };
        match o.handle(event) {
            Action::None => {}
            Action::Cancel => self.overlays.clear(), // dropping them closes the windows on every screen
            Action::Select(img) => {
                self.overlays.clear();
                let (settings, history) = (self.settings.clone(), self.dir.join("history.json"));
                // Encode/upload off the UI thread so the overlay vanishes instantly.
                self.background(move || save_and_share(&settings, &history, &img));
            }
        }
    }
}

fn save_and_share(s: &Settings, history: &Path, img: &RgbaImage) -> Result<String, Box<dyn Error>> {
    let rgb: RgbImage = img.convert(); // screens are opaque; dropping alpha shrinks the PNG
    let mut png = Vec::new();
    PngEncoder::new_with_quality(&mut png, CompressionType::Default, FilterType::Adaptive)
        .write_image(
            rgb.as_raw(),
            rgb.width(),
            rgb.height(),
            image::ExtendedColorType::Rgb8,
        )?;

    fs::create_dir_all(&s.save_dir)?;
    let ms = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis();
    fs::write(s.save_dir.join(format!("shot-{ms}.png")), &png)?;

    let mut clip = arboard::Clipboard::new()?;
    if s.upload {
        match upload(s, &png) {
            Ok(up) => {
                clip.set_text(&up.url)?;
                edit_history(history, |h| h.push(up))?;
                return Ok("link copied".into());
            }
            Err(e) => eprintln!("Upload failed, copying the image instead: {e}"),
        }
    }
    clip.set_image(arboard::ImageData {
        width: img.width() as usize,
        height: img.height() as usize,
        bytes: img.as_raw().into(),
    })?;
    Ok(if !s.upload {
        "image copied"
    } else {
        "upload failed, image copied instead"
    }
    .into())
}

fn upload(s: &Settings, png: &[u8]) -> Result<Upload, Box<dyn Error>> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Reply {
        id: String,
        url: String,
        delete_token: String,
    }

    let server = check_server(&s.server)?;
    let mut req = ureq::post(format!("{server}/api/upload")).content_type("image/png");
    if !s.upload_key.is_empty() {
        req = req.header("Authorization", format!("Bearer {}", s.upload_key));
    }
    let body = req.send(png)?.body_mut().read_to_string()?; // non-2xx comes back as Err
    let r: Reply = serde_json::from_str(&body)?;
    Ok(Upload {
        server: server.into(),
        id: r.id,
        url: r.url,
        delete_token: r.delete_token,
    })
}

fn delete_last(history: &Path) -> Result<String, Box<dyn Error>> {
    let mut last = None;
    edit_history(history, |h| last = h.pop())?;
    let Some(up) = last else {
        return Ok("nothing to delete".into());
    };
    let result = ureq::delete(format!(
        "{}/api/upload/{}",
        check_server(&up.server)?,
        up.id
    ))
    .header("Authorization", format!("Bearer {}", up.delete_token))
    .call();
    match result {
        Ok(_) | Err(ureq::Error::StatusCode(404)) => Ok(format!("deleted {}", up.url)), // 404: already gone
        Err(e) => {
            edit_history(history, |h| h.push(up))?;
            Err(e.into())
        } // keep it so it can be retried
    }
}

/// Load-modify-save of history.json. The lock stops an upload and a delete racing on the file.
fn edit_history(path: &Path, f: impl FnOnce(&mut Vec<Upload>)) -> Result<(), Box<dyn Error>> {
    static LOCK: Mutex<()> = Mutex::new(());
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut list: Vec<Upload> = fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    f(&mut list);
    let keep = list.len().saturating_sub(200); // the newest 200 are plenty for "delete last"
    fs::write(path, serde_json::to_string_pretty(&list[keep..])?)?;
    Ok(())
}

fn open(path: &Path) {
    #[cfg(windows)]
    let cmd = "explorer";
    #[cfg(target_os = "macos")]
    let cmd = "open";
    #[cfg(all(unix, not(target_os = "macos")))]
    let cmd = "xdg-open";
    if let Err(e) = Command::new(cmd).arg(path).spawn() {
        eprintln!("Couldn't open {}: {e}", path.display());
    }
}

fn main() {
    if std::env::args().any(|a| a == "--settings") {
        if let Err(e) = settings_ui::run() {
            eprintln!("Settings window failed: {e}");
        }
        return;
    }
    let event_loop = EventLoop::<UserEvent>::with_user_event()
        .build()
        .expect("event loop");
    let proxy = event_loop.create_proxy();
    MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e| {
        let _ = proxy.send_event(UserEvent::Menu(e));
    })));
    let proxy = event_loop.create_proxy();
    GlobalHotKeyEvent::set_event_handler(Some(move |e| {
        let _ = proxy.send_event(UserEvent::Hotkey(e));
    }));

    let mut app = App {
        settings: Settings::default(),
        dir: settings::dir(),
        proxy: event_loop.create_proxy(),
        hotkeys: GlobalHotKeyManager::new().expect("hotkey manager"),
        hotkey: None,
        items: Items {
            capture: MenuItem::new("Capture", true, None),
            delete_last: MenuItem::new("Delete last upload", true, None),
            folder: MenuItem::new("Open screenshots folder", true, None),
            settings: MenuItem::new("Settings…", true, None),
            quit: MenuItem::new("Quit", true, None),
        },
        tray: None,
        overlays: Vec::new(),
        settings_open: false,
    };
    app.load_settings();
    event_loop.run_app(&mut app).expect("event loop");
}

#[cfg(test)]
mod tests {
    // Needs a running server: SQUIRREL_TEST_SERVER=http://localhost:3000 cargo test -- --ignored
    #[test]
    #[ignore]
    fn upload_then_delete() {
        let s = super::Settings {
            upload: true,
            server: std::env::var("SQUIRREL_TEST_SERVER").unwrap(),
            ..Default::default()
        };
        let mut png = Vec::new();
        image::RgbImage::new(4, 3)
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();

        let up = super::upload(&s, &png).unwrap();
        let page = ureq::get(&up.url)
            .call()
            .unwrap()
            .body_mut()
            .read_to_string()
            .unwrap();
        let image_url = format!("{}.png", up.url);
        assert!(page.contains(&format!("content=\"{image_url}\"")), "{page}");
        assert_eq!(
            ureq::get(&image_url)
                .call()
                .unwrap()
                .body_mut()
                .read_to_vec()
                .unwrap(),
            png
        );

        let history = std::env::temp_dir().join(format!("squirrel-test-{}.json", up.id));
        super::edit_history(&history, |h| h.push(up)).unwrap();
        assert!(super::delete_last(&history).unwrap().starts_with("deleted"));
        assert!(ureq::get(&image_url).call().is_err()); // gone
        let _ = std::fs::remove_file(history);
    }
}
