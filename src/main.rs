//! The Windows half of Ledge Pets: one see-through window per pet, plus a tray icon.

#![windows_subsystem = "windows"]

#[cfg(not(windows))]
compile_error!("Ledge Pets only runs on Windows for now.");

use ledge_pets::{
    brain::{Body, Platform, Rect, World},
    pet::{Anim, Pet},
    render, BUILTIN,
};
use std::{
    cell::RefCell,
    fs,
    mem::{size_of, zeroed},
    path::PathBuf,
    ptr::{null, null_mut},
    time::{Instant, SystemTime, UNIX_EPOCH},
};
use windows_sys::{
    w,
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        System::{LibraryLoader::GetModuleHandleW, Threading::CreateMutexW},
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
};

const WM_TRAY: u32 = WM_APP + 1;
const TIMER: usize = 1;

const MENU_FIRST_PET: usize = 1;
const MENU_LAST_PET: usize = 999;
const MENU_SIZE: usize = 1000; // plus the size itself
const MENU_FOLDER: usize = 1100;
const MENU_RELOAD: usize = 1101;
const MENU_QUIT: usize = 1102;
const SIZES: [(usize, &str); 4] = [(2, "Small"), (3, "Medium"), (4, "Large"), (6, "Huge")];

/// Milliseconds between updates when something moves, and when every pet is still.
const FAST: u32 = 33;
const SLOW: u32 = 125;

struct Drag {
    /// From the cursor to the pet's feet.
    offset: (f32, f32),
    start: (f32, f32),
    last: (f32, f32),
    last_time: Instant,
    velocity: (f32, f32),
    moved: bool,
}

/// What a pet window currently shows, so it is only redrawn when that changes.
#[derive(PartialEq, Clone, Copy)]
struct Look {
    anim: Anim,
    frame: usize,
    flip: bool,
    scale: usize,
}

struct ActivePet {
    hwnd: HWND,
    pet: usize,
    body: Body,
    look: Option<Look>,
    position: (i32, i32),
    drag: Option<Drag>,
    ride: Option<(isize, Rect)>,
}

struct App {
    controller: HWND,
    pets: Vec<Pet>,
    out: Vec<ActivePet>,
    size: usize,
    platforms: Vec<Platform>,
    last_tick: Instant,
    since_scan: f32,
    hidden: bool,
    interval: u32,
    icon: HICON,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

/// Runs `f` on the app, unless the app is already busy further up the call stack.
fn with_app<T>(f: impl FnOnce(&mut App) -> T) -> Option<T> {
    APP.with(|app| app.try_borrow_mut().ok()?.as_mut().map(f))
}

fn main() {
    unsafe {
        let _mutex = CreateMutexW(null(), 0, w!("LedgePetsIsRunning"));
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

        let instance = GetModuleHandleW(null());
        for (name, proc) in [
            (w!("LedgePetsController"), controller_proc as WndProc),
            (w!("LedgePetsPet"), pet_proc as WndProc),
        ] {
            let class = WNDCLASSW {
                lpfnWndProc: Some(proc),
                hInstance: instance,
                hCursor: LoadCursorW(null_mut(), IDC_HAND),
                lpszClassName: name,
                ..zeroed()
            };
            RegisterClassW(&class);
        }
        let controller = CreateWindowExW(
            0,
            w!("LedgePetsController"),
            w!("Ledge Pets"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );

        move_old_data();
        let (pets, problems) = load_pets();
        let (names, size) = load_settings();
        let mut app = App {
            controller,
            pets,
            out: Vec::new(),
            size,
            platforms: Vec::new(),
            last_tick: Instant::now(),
            since_scan: f32::MAX,
            hidden: false,
            interval: FAST,
            icon: null_mut(),
        };
        app.bring_out(&names);
        if names.is_empty() || app.out.is_empty() {
            app.toggle(0);
        }
        app.update_tray(NIM_ADD);
        APP.with(|slot| *slot.borrow_mut() = Some(app));
        SetTimer(controller, TIMER, FAST, None);
        show_problems(&problems);

        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

type WndProc = unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT;

// ---------------------------------------------------------------- pets and settings on disk

fn app_data() -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default())
}

fn data_folder() -> PathBuf {
    app_data().join("Ledge Pets")
}

/// Version 0.1.0 was called Ledgelings. Its settings and pets move to the new folder once.
fn move_old_data() {
    let old = app_data().join("Ledgelings");
    if old.is_dir() && !data_folder().exists() {
        let _ = fs::rename(old, data_folder());
    }
}

/// Built-in pets first, then the user's own from `%APPDATA%\Ledge Pets\pets`.
fn load_pets() -> (Vec<Pet>, Vec<String>) {
    let mut pets: Vec<Pet> = BUILTIN
        .iter()
        .map(|(id, text)| Pet::parse(id, text).expect("built-in pets are checked by the tests"))
        .collect();
    let mut problems = Vec::new();

    let mut files: Vec<PathBuf> = fs::read_dir(data_folder().join("pets"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "pet"))
        .collect();
    files.sort();
    for path in files {
        let id = path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let pet = fs::read_to_string(&path)
            .map_err(|e| e.to_string())
            .and_then(|text| Pet::parse(&id, &text));
        match pet {
            // A pet with the same file name replaces the built-in one.
            Ok(pet) => match pets.iter_mut().find(|p| p.id == id) {
                Some(old) => *old = pet,
                None => pets.push(pet),
            },
            Err(e) => problems.push(format!("{id}.pet: {e}")),
        }
    }
    pets.truncate(MENU_LAST_PET);
    (pets, problems)
}

fn load_settings() -> (Vec<String>, usize) {
    let text = fs::read_to_string(data_folder().join("settings.txt")).unwrap_or_default();
    let value = |key: &str| text.lines().find_map(|line| line.strip_prefix(key));
    let names = value("pets=")
        .map(|v| {
            v.split('|')
                .filter(|s| !s.is_empty())
                .map(String::from)
                .collect()
        })
        .unwrap_or_default();
    let size = value("size=")
        .and_then(|v| v.parse().ok())
        .filter(|size| SIZES.iter().any(|(s, _)| s == size))
        .unwrap_or(3);
    (names, size)
}

fn show_problems(problems: &[String]) {
    if problems.is_empty() {
        return;
    }
    let text = wide(&format!(
        "Some pets could not be loaded:\n\n{}",
        problems.join("\n")
    ));
    unsafe { MessageBoxW(null_mut(), text.as_ptr(), w!("Ledge Pets"), MB_ICONWARNING) };
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

// ---------------------------------------------------------------- the app

impl App {
    fn save(&self) {
        let ids: Vec<&str> = self
            .out
            .iter()
            .map(|d| self.pets[d.pet].id.as_str())
            .collect();
        let text = format!("pets={}\nsize={}\n", ids.join("|"), self.size);
        // Losing a setting is not worth interrupting anyone for.
        let _ = fs::create_dir_all(data_folder());
        let _ = fs::write(data_folder().join("settings.txt"), text);
    }

    fn bring_out(&mut self, ids: &[String]) {
        for id in ids {
            if let Some(index) = self.pets.iter().position(|p| &p.id == id) {
                if !self.out.iter().any(|d| d.pet == index) {
                    self.toggle(index);
                }
            }
        }
    }

    /// Brings a pet out, or puts it away.
    fn toggle(&mut self, pet: usize) {
        if let Some(index) = self.out.iter().position(|d| d.pet == pet) {
            unsafe { DestroyWindow(self.out.remove(index).hwnd) };
            return;
        }
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(1, |t| t.subsec_nanos() ^ (pet as u32 * 7919));
        let area = work_area(0.0, 0.0);
        let x = area.left + (area.right - area.left) * (0.2 + 0.6 * (seed % 1000) as f32 / 1000.0);
        unsafe {
            let hwnd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                w!("LedgePetsPet"),
                w!("Ledge Pets pet"),
                WS_POPUP,
                0,
                0,
                1,
                1,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            self.out.push(ActivePet {
                hwnd,
                pet,
                body: Body::new(x, area.top + 100.0, seed),
                look: None,
                position: (0, 0),
                drag: None,
                ride: None,
            });
            if !self.hidden {
                ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            }
        }
    }

    fn reload(&mut self) -> Vec<String> {
        let ids: Vec<String> = self
            .out
            .iter()
            .map(|d| self.pets[d.pet].id.clone())
            .collect();
        for active in self.out.drain(..) {
            unsafe { DestroyWindow(active.hwnd) };
        }
        let (pets, problems) = load_pets();
        self.pets = pets;
        self.bring_out(&ids);
        problems
    }

    fn tick(&mut self) {
        let now = Instant::now();
        let dt = (now - self.last_tick).as_secs_f32().min(0.15);
        self.last_tick = now;

        self.since_scan += dt;
        if self.since_scan > 0.2 {
            self.since_scan = 0.0;
            let hide = fullscreen_app_running();
            if hide != self.hidden {
                self.hidden = hide;
                for active in &self.out {
                    let how = if hide { SW_HIDE } else { SW_SHOWNOACTIVATE };
                    unsafe { ShowWindow(active.hwnd, how) };
                }
            }
            if !hide {
                self.platforms = open_windows();
            }
        }

        let mut busy = false;
        if !self.hidden {
            for active in &mut self.out {
                active.update(dt, &self.pets[active.pet], self.size, &mut self.platforms);
                let still = matches!(active.body.anim, Anim::Idle | Anim::Sleep);
                busy |= !still || active.body.standing_on != 0;
            }
        }
        let interval = if busy { FAST } else { SLOW };
        if interval != self.interval {
            self.interval = interval;
            unsafe { SetTimer(self.controller, TIMER, interval, None) };
        }
    }

    fn update_tray(&mut self, action: NOTIFY_ICON_MESSAGE) {
        unsafe {
            if self.icon.is_null() {
                self.icon = make_icon(&self.pets[0]);
            }
            let mut data: NOTIFYICONDATAW = zeroed();
            data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
            data.hWnd = self.controller;
            data.uID = 1;
            data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
            data.uCallbackMessage = WM_TRAY;
            data.hIcon = self.icon;
            for (to, from) in data.szTip.iter_mut().zip(wide("Ledge Pets")) {
                *to = from;
            }
            Shell_NotifyIconW(action, &data);
        }
    }
}

impl ActivePet {
    fn update(&mut self, dt: f32, pet: &Pet, size: usize, platforms: &mut [Platform]) {
        let dpi = unsafe { GetDpiForWindow(self.hwnd) }.max(96) as usize;
        let scale = (size * dpi + 48) / 96;
        self.body.size = ((pet.width * scale) as f32, (pet.height * scale) as f32);
        self.body.speed = pet.speed * 4.0 * scale as f32;

        self.ride_window(platforms);
        let area = work_area(self.body.x, self.body.y - 1.0);
        self.body.step(dt, &World { area, platforms });

        let anim = self.body.anim;
        let look = Look {
            anim,
            frame: pet.frame_index(anim, self.body.clock),
            flip: self.body.facing_left,
            scale,
        };
        let height = (pet.height + render::HEADROOM) * scale;
        let position = (
            (self.body.x - self.body.size.0 / 2.0).round() as i32,
            self.body.y.round() as i32 - height as i32,
        );
        if self.look != Some(look) {
            let frame = &pet.frames(anim)[look.frame];
            let image = render::draw(pet, frame, look.flip, anim == Anim::Happy, scale);
            show_image(self.hwnd, &image, position);
        } else if self.position != position {
            let flags = SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
            unsafe { SetWindowPos(self.hwnd, null_mut(), position.0, position.1, 0, 0, flags) };
        }
        self.look = Some(look);
        self.position = position;
    }

    /// If the window under the pet moved since the last update, move along with it.
    fn ride_window(&mut self, platforms: &mut [Platform]) {
        let id = self.body.standing_on;
        if id == 0 {
            self.ride = None;
            return;
        }
        let Some(rect) = window_rect(id as HWND) else {
            self.ride = None;
            return;
        };
        if let Some((old_id, old)) = self.ride {
            if old_id == id {
                self.body.x += rect.left - old.left;
                self.body.y += rect.top - old.top;
            }
        }
        if let Some(platform) = platforms.iter_mut().find(|p| p.id == id) {
            platform.rect = rect;
        }
        self.ride = Some((id, rect));
    }

    fn mouse_down(&mut self, cursor: (f32, f32)) {
        self.drag = Some(Drag {
            offset: (self.body.x - cursor.0, self.body.y - cursor.1),
            start: cursor,
            last: cursor,
            last_time: Instant::now(),
            velocity: (0.0, 0.0),
            moved: false,
        });
    }

    fn mouse_move(&mut self, cursor: (f32, f32)) {
        let Some(drag) = &mut self.drag else { return };
        if !drag.moved {
            let distance = (cursor.0 - drag.start.0).abs() + (cursor.1 - drag.start.1).abs();
            if distance < 5.0 {
                return;
            }
            drag.moved = true;
            self.body.grab();
        }
        let seconds = drag.last_time.elapsed().as_secs_f32();
        if seconds > 0.008 {
            let blend = |old: f32, new: f32| old * 0.5 + new * 0.5;
            drag.velocity = (
                blend(drag.velocity.0, (cursor.0 - drag.last.0) / seconds),
                blend(drag.velocity.1, (cursor.1 - drag.last.1) / seconds),
            );
            drag.last = cursor;
            drag.last_time = Instant::now();
        }
        self.body.x = cursor.0 + drag.offset.0;
        self.body.y = cursor.1 + drag.offset.1;
    }

    fn mouse_up(&mut self) {
        let Some(drag) = self.drag.take() else { return };
        if !drag.moved {
            if self.body.anim != Anim::Fall {
                self.body.cuddle();
            }
        } else if drag.last_time.elapsed().as_secs_f32() < 0.1 {
            self.body.let_go(drag.velocity.0, drag.velocity.1);
        } else {
            self.body.let_go(0.0, 0.0);
        }
    }
}

// ---------------------------------------------------------------- window messages

unsafe extern "system" fn controller_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_TIMER => {
            with_app(App::tick);
            0
        }
        WM_TRAY => {
            if matches!(lparam as u32, WM_LBUTTONUP | WM_RBUTTONUP) {
                show_menu();
            }
            0
        }
        WM_DESTROY => {
            with_app(|app| app.update_tray(NIM_DELETE));
            PostQuitMessage(0);
            0
        }
        // Explorer restarted, so the tray icon has to be added again.
        _ if msg == RegisterWindowMessageW(w!("TaskbarCreated")) => {
            with_app(|app| app.update_tray(NIM_ADD));
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe extern "system" fn pet_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let on_pet = |action: &dyn Fn(&mut ActivePet)| {
        with_app(|app| {
            if let Some(active) = app.out.iter_mut().find(|d| d.hwnd == hwnd) {
                action(active);
            }
        });
    };
    match msg {
        WM_LBUTTONDOWN => {
            on_pet(&|d| d.mouse_down(cursor()));
            SetCapture(hwnd);
        }
        WM_MOUSEMOVE => on_pet(&|d| d.mouse_move(cursor())),
        WM_LBUTTONUP => {
            on_pet(&|d| d.mouse_up());
            ReleaseCapture();
        }
        // Something else took the mouse away mid-drag.
        WM_CAPTURECHANGED => on_pet(&|d| d.mouse_up()),
        WM_RBUTTONUP => show_menu(),
        _ => return DefWindowProcW(hwnd, msg, wparam, lparam),
    }
    0
}

fn cursor() -> (f32, f32) {
    let mut point = POINT { x: 0, y: 0 };
    unsafe { GetCursorPos(&mut point) };
    (point.x as f32, point.y as f32)
}

/// The app must not stay borrowed while the menu is open, or the pets would freeze.
fn show_menu() {
    let Some((controller, choice)) = with_app(|app| (app.controller, build_menu(app))) else {
        return;
    };
    let (x, y) = cursor();
    let choice = unsafe {
        let menu = choice;
        SetForegroundWindow(controller); // so that clicking elsewhere closes the menu
        let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON;
        let picked = TrackPopupMenu(menu, flags, x as i32, y as i32, 0, controller, null());
        DestroyMenu(menu);
        picked as usize
    };

    match choice {
        MENU_FIRST_PET..=MENU_LAST_PET => {
            with_app(|app| {
                app.toggle(choice - MENU_FIRST_PET);
                app.save();
            });
        }
        MENU_FOLDER => {
            let folder = data_folder().join("pets");
            let _ = fs::create_dir_all(&folder);
            let path = wide(&folder.to_string_lossy());
            unsafe {
                ShellExecuteW(
                    null_mut(),
                    w!("open"),
                    path.as_ptr(),
                    null(),
                    null(),
                    SW_SHOWNORMAL,
                )
            };
        }
        MENU_RELOAD => show_problems(&with_app(App::reload).unwrap_or_default()),
        MENU_QUIT => unsafe {
            DestroyWindow(controller);
        },
        _ => {
            if SIZES.iter().any(|(size, _)| MENU_SIZE + size == choice) {
                with_app(|app| {
                    app.size = choice - MENU_SIZE;
                    app.save();
                });
            }
        }
    }
}

fn build_menu(app: &App) -> HMENU {
    unsafe {
        let add = |menu: HMENU, id: usize, text: &str, checked: bool| {
            let flags = MF_STRING | if checked { MF_CHECKED } else { 0 };
            AppendMenuW(menu, flags, id, wide(text).as_ptr());
        };
        let menu = CreatePopupMenu();
        for (index, pet) in app.pets.iter().enumerate() {
            let is_out = app.out.iter().any(|d| d.pet == index);
            // `&` would otherwise underline the next letter.
            add(
                menu,
                MENU_FIRST_PET + index,
                &pet.name.replace('&', "&&"),
                is_out,
            );
        }
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        let sizes = CreatePopupMenu();
        for (size, name) in SIZES {
            add(sizes, MENU_SIZE + size, name, size == app.size);
        }
        AppendMenuW(menu, MF_POPUP, sizes as usize, w!("Size"));
        add(menu, MENU_FOLDER, "Open my pets folder", false);
        add(menu, MENU_RELOAD, "Reload pets", false);
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        add(menu, MENU_QUIT, "Quit", false);
        menu
    }
}

// ---------------------------------------------------------------- asking Windows about the desktop

fn to_rect(r: RECT) -> Rect {
    Rect {
        left: r.left as f32,
        top: r.top as f32,
        right: r.right as f32,
        bottom: r.bottom as f32,
    }
}

fn work_area(x: f32, y: f32) -> Rect {
    unsafe {
        let point = POINT {
            x: x as i32,
            y: y as i32,
        };
        let mut info: MONITORINFO = zeroed();
        info.cbSize = size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST), &mut info);
        to_rect(info.rcWork)
    }
}

/// The visible edges of a window, or `None` if it isn't on screen.
fn window_rect(hwnd: HWND) -> Option<Rect> {
    unsafe {
        if IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 {
            return None;
        }
        let mut rect: RECT = zeroed();
        let result = DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS as u32,
            (&raw mut rect).cast(),
            size_of::<RECT>() as u32,
        );
        (result == 0).then(|| to_rect(rect))
    }
}

/// Normal app windows, front to back.
fn open_windows() -> Vec<Platform> {
    unsafe extern "system" fn visit(hwnd: HWND, list: LPARAM) -> i32 {
        let list = &mut *(list as *mut Vec<Platform>);
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        if style & (WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE) != 0
            || GetWindowTextLengthW(hwnd) == 0
        {
            return 1;
        }
        let Some(rect) = window_rect(hwnd) else {
            return 1;
        };
        // Suspended apps and windows on other virtual desktops are "cloaked".
        let mut cloaked = 0u32;
        DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED as u32, (&raw mut cloaked).cast(), 4);
        if cloaked == 0 && rect.right > rect.left && rect.bottom > rect.top {
            list.push(Platform {
                id: hwnd as isize,
                rect,
            });
        }
        1
    }
    let mut list: Vec<Platform> = Vec::new();
    unsafe { EnumWindows(Some(visit), &raw mut list as LPARAM) };
    list
}

fn fullscreen_app_running() -> bool {
    let mut state = 0;
    let result = unsafe { SHQueryUserNotificationState(&mut state) };
    result == 0
        && matches!(
            state,
            QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE
        )
}

// ---------------------------------------------------------------- drawing

/// A 32-bit bitmap holding `pixels`. The caller deletes it.
unsafe fn make_bitmap(width: usize, height: usize, pixels: &[u32]) -> HBITMAP {
    let mut info: BITMAPINFO = zeroed();
    info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = width as i32;
    info.bmiHeader.biHeight = -(height as i32); // negative means top row first
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    let mut bits = null_mut();
    let bitmap = CreateDIBSection(null_mut(), &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    if !bits.is_null() {
        assert_eq!(pixels.len(), width * height);
        std::ptr::copy_nonoverlapping(pixels.as_ptr(), bits.cast(), pixels.len());
    }
    bitmap
}

fn show_image(hwnd: HWND, image: &render::Image, position: (i32, i32)) {
    unsafe {
        let bitmap = make_bitmap(image.width, image.height, &image.pixels);
        let dc = CreateCompatibleDC(null_mut());
        let old = SelectObject(dc, bitmap);
        let to = POINT {
            x: position.0,
            y: position.1,
        };
        let size = SIZE {
            cx: image.width as i32,
            cy: image.height as i32,
        };
        let from = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        UpdateLayeredWindow(
            hwnd,
            null_mut(),
            &to,
            &size,
            dc,
            &from,
            0,
            &blend,
            ULW_ALPHA,
        );
        SelectObject(dc, old);
        DeleteDC(dc);
        DeleteObject(bitmap);
    }
}

fn make_icon(pet: &Pet) -> HICON {
    const SIZE: usize = 32;
    let frame = &pet.frames(Anim::Idle)[0];
    let longest = pet.width.max(pet.height);
    let mut pixels = vec![0u32; SIZE * SIZE];
    for y in 0..SIZE {
        for x in 0..SIZE {
            let (px, py) = (x * longest / SIZE, y * longest / SIZE);
            if px < pet.width && py < pet.height {
                pixels[y * SIZE + x] = frame[py * pet.width + px];
            }
        }
    }
    unsafe {
        let color = make_bitmap(SIZE, SIZE, &pixels);
        let mask = CreateBitmap(
            SIZE as i32,
            SIZE as i32,
            1,
            1,
            [0u8; SIZE * SIZE / 8].as_ptr().cast(),
        );
        let info = ICONINFO {
            fIcon: 1,
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask,
            hbmColor: color,
        };
        let icon = CreateIconIndirect(&info);
        DeleteObject(color);
        DeleteObject(mask);
        icon
    }
}
