#![windows_subsystem = "windows"]

mod audio;
mod config;
mod creamy;
mod sounds;

use crate::config::{Config, Style};
use crate::creamy::CreamyEngine;
use std::cell::RefCell;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    CreateBitmap, CreateDIBSection, DeleteObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    DIB_RGB_COLORS, HBITMAP,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::ProcessStatus::K32EmptyWorkingSet;
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_SZ,
};
use windows_sys::Win32::System::Threading::{CreateMutexW, GetCurrentProcess};
use windows_sys::Win32::UI::Input::{
    GetRawInputData, RegisterRawInputDevices, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER,
    RIDEV_INPUTSINK, RID_INPUT, RIM_TYPEKEYBOARD, RIM_TYPEMOUSE,
};
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
    DestroyIcon, DestroyMenu, DestroyWindow, DispatchMessageW, GetClassNameW, GetCursorPos,
    GetForegroundWindow, GetMessageW, GetWindowTextW, PostQuitMessage, RegisterClassW,
    SetForegroundWindow, TrackPopupMenu, TranslateMessage, HICON, HMENU, ICONINFO, MF_CHECKED,
    MF_GRAYED, MF_POPUP, MF_SEPARATOR, MF_STRING, MF_UNCHECKED, MSG, RI_KEY_BREAK,
    RI_MOUSE_LEFT_BUTTON_DOWN, RI_MOUSE_LEFT_BUTTON_UP, RI_MOUSE_MIDDLE_BUTTON_DOWN,
    RI_MOUSE_MIDDLE_BUTTON_UP, RI_MOUSE_RIGHT_BUTTON_DOWN, RI_MOUSE_RIGHT_BUTTON_UP,
    RI_MOUSE_WHEEL, TPM_BOTTOMALIGN, TPM_LEFTALIGN, WM_APP, WM_COMMAND, WM_DESTROY, WM_INPUT,
    WM_LBUTTONUP, WM_RBUTTONUP, WNDCLASSW,
};

const WM_TRAY: u32 = WM_APP + 1;
const TRAY_ID: u32 = 1;

// Menu command IDs
const CMD_TOGGLE_ENABLED: usize = 1001;
const CMD_STYLE_CREAMY: usize = 1010;
const CMD_STYLE_CLACKY: usize = 1011;
const CMD_STYLE_THOCKY: usize = 1012;
const CMD_STYLE_HONEY: usize = 1013;
const CMD_TOGGLE_KEYBOARD: usize = 1020;
const CMD_TOGGLE_MOUSE: usize = 1021;
const CMD_TOGGLE_SCROLL: usize = 1022;
const CMD_VOL_100: usize = 1030;
const CMD_VOL_85: usize = 1031;
const CMD_VOL_70: usize = 1032;
const CMD_VOL_50: usize = 1033;
const CMD_VOL_30: usize = 1034;
const CMD_VOL_15: usize = 1035;
const CMD_PITCH_DEEP: usize = 1040;
const CMD_PITCH_NORMAL: usize = 1041;
const CMD_PITCH_BRIGHT: usize = 1042;
const CMD_TOGGLE_PAUSE_MC: usize = 1050;
const CMD_TOGGLE_AUTOSTART: usize = 1051;
const CMD_EXIT: usize = 1099;

struct AppState {
    engine: CreamyEngine,
    last_fg_hwnd: HWND,
    last_fg_is_mc: bool,
    raw_buf: Vec<u8>,
}

thread_local! {
    static APP: RefCell<Option<AppState>> = const { RefCell::new(None) };
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Builds a crisp 32x32 purple/violet mechanical keycap tray icon in memory (zero external files).
unsafe fn create_tray_icon() -> HICON {
    let size: i32 = 32;
    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: size,
            biHeight: -size, // top-down BGRA
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            biSizeImage: 0,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        },
        bmiColors: [zeroed()],
    };

    let mut bits: *mut core::ffi::c_void = null_mut();
    let color_bmp: HBITMAP = CreateDIBSection(
        null_mut(),
        &bmi,
        DIB_RGB_COLORS,
        &mut bits,
        null_mut(),
        0,
    );
    if color_bmp.is_null() || bits.is_null() {
        return null_mut();
    }

    let pixels = std::slice::from_raw_parts_mut(bits as *mut u32, (size * size) as usize);
    for y in 0..size {
        for x in 0..size {
            // Rounded keycap silhouette (radius 6)
            let dx = if x < 6 { 6 - x } else if x >= size - 6 { x - (size - 7) } else { 0 };
            let dy = if y < 6 { 6 - y } else if y >= size - 6 { y - (size - 7) } else { 0 };
            let corner_d2 = dx * dx + dy * dy;
            if corner_d2 > 36 {
                pixels[(y * size + x) as usize] = 0x0000_0000;
                continue;
            }
            // Outer base shadow vs top keycap face
            let on_face = x >= 4 && x <= 27 && y >= 3 && y <= 24;
            let on_border = corner_d2 > 25 || x == 0 || x == 31 || y == 0 || y == 31;
            let (r, g, b) = if on_border {
                (168u32, 92u32, 246u32) // Luditech violet border
            } else if on_face {
                // Smooth lavender-to-deep-violet gradient on keycap top
                let t = (y - 3) as f32 / 21.0;
                let r = (155.0 - t * 65.0) as u32;
                let g = (102.0 - t * 50.0) as u32;
                let b = (248.0 - t * 38.0) as u32;
                (r, g, b)
            } else {
                (38u32, 26u32, 66u32) // Keycap skirt
            };

            // Crisp white "L" legend on the keycap face
            let is_legend = (x >= 11 && x <= 14 && y >= 7 && y <= 20)
                || (x >= 11 && x <= 21 && y >= 17 && y <= 20);
            let (r, g, b) = if is_legend { (252, 248, 255) } else { (r, g, b) };
            pixels[(y * size + x) as usize] = (0xFF << 24) | (r << 16) | (g << 8) | b;
        }
    }

    let mask_bmp: HBITMAP = CreateBitmap(size, size, 1, 1, null());
    let ii = ICONINFO {
        fIcon: 1,
        xHotspot: 0,
        yHotspot: 0,
        hbmMask: mask_bmp,
        hbmColor: color_bmp,
    };
    let icon = CreateIconIndirect(&ii);
    DeleteObject(color_bmp);
    DeleteObject(mask_bmp);
    icon
}

unsafe fn is_minecraft_foreground(state: &mut AppState) -> bool {
    if !state.engine.config.pause_in_minecraft {
        return false;
    }
    let fg = GetForegroundWindow();
    if fg == state.last_fg_hwnd {
        return state.last_fg_is_mc;
    }
    state.last_fg_hwnd = fg;
    if fg.is_null() {
        state.last_fg_is_mc = false;
        return false;
    }

    let mut cls = [0u16; 64];
    let cls_len = GetClassNameW(fg, cls.as_mut_ptr(), cls.len() as i32) as usize;
    let cls_str = String::from_utf16_lossy(&cls[..cls_len]);
    if cls_str == "GLFW30" {
        let mut title = [0u16; 128];
        let t_len = GetWindowTextW(fg, title.as_mut_ptr(), title.len() as i32) as usize;
        let title_str = String::from_utf16_lossy(&title[..t_len]);
        state.last_fg_is_mc =
            title_str.contains("Minecraft") || title_str.contains("Luditech");
    } else {
        state.last_fg_is_mc = false;
    }
    state.last_fg_is_mc
}

unsafe fn autostart_enabled() -> bool {
    let subkey = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    let value = wide("LuditechCreamyKeys");
    let mut hkey: HKEY = null_mut();
    if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
        return false;
    }
    let exists =
        RegQueryValueExW(hkey, value.as_ptr(), null_mut(), null_mut(), null_mut(), null_mut()) == 0;
    RegCloseKey(hkey);
    exists
}

unsafe fn toggle_autostart() {
    let subkey = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    let value = wide("LuditechCreamyKeys");
    let enabled = autostart_enabled();
    let mut hkey: HKEY = null_mut();
    if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_SET_VALUE, &mut hkey) != 0 {
        return;
    }
    if enabled {
        let _ = RegDeleteValueW(hkey, value.as_ptr());
    } else if let Ok(exe) = std::env::current_exe() {
        let cmd = format!("\"{}\"", exe.display());
        let wcmd = wide(&cmd);
        let _ = RegSetValueExW(
            hkey,
            value.as_ptr(),
            0,
            REG_SZ,
            wcmd.as_ptr() as *const u8,
            (wcmd.len() * 2) as u32,
        );
    }
    RegCloseKey(hkey);
}

unsafe fn append_item(menu: HMENU, id: usize, text: &str, checked: bool) {
    let w = wide(text);
    let flags = MF_STRING | if checked { MF_CHECKED } else { MF_UNCHECKED };
    AppendMenuW(menu, flags, id, w.as_ptr());
}

unsafe fn show_tray_menu(hwnd: HWND) {
    let cfg = APP.with(|cell| {
        cell.borrow()
            .as_ref()
            .map(|s| s.engine.config.clone())
            .unwrap_or_default()
    });

    let menu = CreatePopupMenu();
    let style_menu = CreatePopupMenu();
    let vol_menu = CreatePopupMenu();
    let pitch_menu = CreatePopupMenu();

    let header = wide("Luditech Creamy Keys");
    AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, header.as_ptr());
    AppendMenuW(menu, MF_SEPARATOR, 0, null());

    append_item(menu, CMD_TOGGLE_ENABLED, "Attivo", cfg.enabled);
    AppendMenuW(menu, MF_SEPARATOR, 0, null());

    // Style submenu
    append_item(style_menu, CMD_STYLE_CREAMY, Style::Creamy.label(), cfg.style == Style::Creamy);
    append_item(style_menu, CMD_STYLE_CLACKY, Style::Clacky.label(), cfg.style == Style::Clacky);
    append_item(style_menu, CMD_STYLE_THOCKY, Style::Thocky.label(), cfg.style == Style::Thocky);
    append_item(
        style_menu,
        CMD_STYLE_HONEY,
        Style::HoneyCreamy.label(),
        cfg.style == Style::HoneyCreamy,
    );
    let style_lbl = wide("Stile Suono");
    AppendMenuW(menu, MF_POPUP, style_menu as usize, style_lbl.as_ptr());

    // Volume submenu
    for &(id, label, val) in &[
        (CMD_VOL_100, "100%", 1.00f32),
        (CMD_VOL_85, "85%", 0.85),
        (CMD_VOL_70, "70% (Default)", 0.70),
        (CMD_VOL_50, "50%", 0.50),
        (CMD_VOL_30, "30%", 0.30),
        (CMD_VOL_15, "15%", 0.15),
    ] {
        append_item(vol_menu, id, label, (cfg.volume - val).abs() < 0.04);
    }
    let vol_lbl = wide("Volume");
    AppendMenuW(menu, MF_POPUP, vol_menu as usize, vol_lbl.as_ptr());

    // Pitch submenu
    append_item(pitch_menu, CMD_PITCH_DEEP, "Profondo (0.94x)", cfg.pitch < 0.97);
    append_item(
        pitch_menu,
        CMD_PITCH_NORMAL,
        "Normale (1.00x)",
        (cfg.pitch - 1.0).abs() <= 0.03,
    );
    append_item(pitch_menu, CMD_PITCH_BRIGHT, "Brillante (1.06x)", cfg.pitch > 1.03);
    let pitch_lbl = wide("Tono (Pitch)");
    AppendMenuW(menu, MF_POPUP, pitch_menu as usize, pitch_lbl.as_ptr());

    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    append_item(menu, CMD_TOGGLE_KEYBOARD, "Suoni Tastiera", cfg.keyboard);
    append_item(menu, CMD_TOGGLE_MOUSE, "Click Mouse", cfg.mouse);
    append_item(menu, CMD_TOGGLE_SCROLL, "Rotellina Mouse", cfg.scroll);

    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    append_item(
        menu,
        CMD_TOGGLE_PAUSE_MC,
        "Pausa su Minecraft (evita doppi suoni)",
        cfg.pause_in_minecraft,
    );
    append_item(
        menu,
        CMD_TOGGLE_AUTOSTART,
        "Avvia con Windows",
        autostart_enabled(),
    );
    AppendMenuW(menu, MF_SEPARATOR, 0, null());

    let exit_lbl = wide("Esci");
    AppendMenuW(menu, MF_STRING, CMD_EXIT, exit_lbl.as_ptr());

    let mut pt: POINT = zeroed();
    GetCursorPos(&mut pt);
    SetForegroundWindow(hwnd);
    TrackPopupMenu(
        menu,
        TPM_LEFTALIGN | TPM_BOTTOMALIGN,
        pt.x,
        pt.y,
        0,
        hwnd,
        null(),
    );
    DestroyMenu(menu);
}

unsafe fn handle_raw_input(lparam: LPARAM) {
    APP.with(|cell| {
        let mut borrow = cell.borrow_mut();
        let Some(state) = borrow.as_mut() else {
            return;
        };

        let hraw = lparam as HRAWINPUT;
        let mut size: u32 = 0;
        let header_size = size_of::<RAWINPUTHEADER>() as u32;
        if GetRawInputData(hraw, RID_INPUT, null_mut(), &mut size, header_size) != 0 || size == 0 {
            return;
        }
        if state.raw_buf.len() < size as usize {
            state.raw_buf.resize(size as usize, 0);
        }
        let read = GetRawInputData(
            hraw,
            RID_INPUT,
            state.raw_buf.as_mut_ptr() as *mut _,
            &mut size,
            header_size,
        );
        if read == u32::MAX || (read as usize) < size_of::<RAWINPUTHEADER>() {
            return;
        }

        let raw = &*(state.raw_buf.as_ptr() as *const RAWINPUT);
        let paused = is_minecraft_foreground(state);

        if raw.header.dwType == RIM_TYPEKEYBOARD {
            let kb = raw.data.keyboard;
            // Ignore synthetic/overflow packets (VK == 0xFF)
            if kb.VKey == 0xFF {
                return;
            }
            let is_up = (kb.Flags as u32 & RI_KEY_BREAK) != 0;
            state.engine.on_key(kb.VKey, is_up, paused);
        } else if raw.header.dwType == RIM_TYPEMOUSE {
            let m = raw.data.mouse;
            let flags = m.Anonymous.Anonymous.usButtonFlags as u32;
            if flags == 0 {
                return;
            }
            if (flags & RI_MOUSE_LEFT_BUTTON_DOWN) != 0 {
                state.engine.on_mouse_button(0, false, paused);
            }
            if (flags & RI_MOUSE_LEFT_BUTTON_UP) != 0 {
                state.engine.on_mouse_button(0, true, paused);
            }
            if (flags & RI_MOUSE_RIGHT_BUTTON_DOWN) != 0 {
                state.engine.on_mouse_button(1, false, paused);
            }
            if (flags & RI_MOUSE_RIGHT_BUTTON_UP) != 0 {
                state.engine.on_mouse_button(1, true, paused);
            }
            if (flags & RI_MOUSE_MIDDLE_BUTTON_DOWN) != 0 {
                state.engine.on_mouse_button(2, false, paused);
            }
            if (flags & RI_MOUSE_MIDDLE_BUTTON_UP) != 0 {
                state.engine.on_mouse_button(2, true, paused);
            }
            if (flags & RI_MOUSE_WHEEL) != 0 {
                let delta = m.Anonymous.Anonymous.usButtonData as i16;
                state.engine.on_scroll(delta, paused);
            }
        }
    });
}

unsafe fn handle_command(hwnd: HWND, cmd: usize) {
    match cmd {
        CMD_EXIT => {
            DestroyWindow(hwnd);
        }
        CMD_TOGGLE_AUTOSTART => {
            toggle_autostart();
        }
        _ => APP.with(|cell| {
            let mut borrow = cell.borrow_mut();
            let Some(state) = borrow.as_mut() else {
                return;
            };
            match cmd {
                CMD_TOGGLE_ENABLED => {
                    state.engine.config.enabled = !state.engine.config.enabled;
                    if !state.engine.config.enabled {
                        state.engine.clear_held();
                    }
                    state.engine.config.save();
                }
                CMD_STYLE_CREAMY => state.engine.set_style(Style::Creamy),
                CMD_STYLE_CLACKY => state.engine.set_style(Style::Clacky),
                CMD_STYLE_THOCKY => state.engine.set_style(Style::Thocky),
                CMD_STYLE_HONEY => state.engine.set_style(Style::HoneyCreamy),
                CMD_TOGGLE_KEYBOARD => {
                    state.engine.config.keyboard = !state.engine.config.keyboard;
                    state.engine.config.save();
                }
                CMD_TOGGLE_MOUSE => {
                    state.engine.config.mouse = !state.engine.config.mouse;
                    state.engine.config.save();
                }
                CMD_TOGGLE_SCROLL => {
                    state.engine.config.scroll = !state.engine.config.scroll;
                    state.engine.config.save();
                }
                CMD_VOL_100 => {
                    state.engine.config.volume = 1.00;
                    state.engine.config.save();
                }
                CMD_VOL_85 => {
                    state.engine.config.volume = 0.85;
                    state.engine.config.save();
                }
                CMD_VOL_70 => {
                    state.engine.config.volume = 0.70;
                    state.engine.config.save();
                }
                CMD_VOL_50 => {
                    state.engine.config.volume = 0.50;
                    state.engine.config.save();
                }
                CMD_VOL_30 => {
                    state.engine.config.volume = 0.30;
                    state.engine.config.save();
                }
                CMD_VOL_15 => {
                    state.engine.config.volume = 0.15;
                    state.engine.config.save();
                }
                CMD_PITCH_DEEP => {
                    state.engine.config.pitch = 0.94;
                    state.engine.config.save();
                }
                CMD_PITCH_NORMAL => {
                    state.engine.config.pitch = 1.00;
                    state.engine.config.save();
                }
                CMD_PITCH_BRIGHT => {
                    state.engine.config.pitch = 1.06;
                    state.engine.config.save();
                }
                CMD_TOGGLE_PAUSE_MC => {
                    state.engine.config.pause_in_minecraft = !state.engine.config.pause_in_minecraft;
                    state.last_fg_hwnd = null_mut();
                    state.engine.config.save();
                }
                _ => {}
            }
        }),
    }
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_INPUT => {
            handle_raw_input(lparam);
            0
        }
        WM_TRAY => {
            let ev = (lparam & 0xFFFF) as u32;
            if ev == WM_RBUTTONUP || ev == WM_LBUTTONUP {
                show_tray_menu(hwnd);
            }
            0
        }
        WM_COMMAND => {
            handle_command(hwnd, wparam & 0xFFFF);
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn main() {
    unsafe {
        // Single-instance mutex
        let mutex_name = wide("Local\\LuditechCreamyKeysMutex");
        let mutex = CreateMutexW(null(), 1, mutex_name.as_ptr());
        if mutex.is_null() || GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }

        let cfg = Config::load();
        let engine = CreamyEngine::new(cfg);
        APP.with(|cell| {
            *cell.borrow_mut() = Some(AppState {
                engine,
                last_fg_hwnd: null_mut(),
                last_fg_is_mc: false,
                raw_buf: Vec::with_capacity(64),
            });
        });

        let hinstance = GetModuleHandleW(null());
        let class_name = wide("LuditechCreamyKeysWindow");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinstance,
            lpszClassName: class_name.as_ptr(),
            ..zeroed()
        };
        RegisterClassW(&wc);

        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            wide("Luditech Creamy Keys").as_ptr(),
            0,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            hinstance,
            null(),
        );
        if hwnd.is_null() {
            return;
        }

        // Register Raw Input for global Keyboard + Mouse (zero lag, zero hooks)
        let devices = [
            RAWINPUTDEVICE {
                usUsagePage: 0x01,
                usUsage: 0x06, // Keyboard
                dwFlags: RIDEV_INPUTSINK,
                hwndTarget: hwnd,
            },
            RAWINPUTDEVICE {
                usUsagePage: 0x01,
                usUsage: 0x02, // Mouse
                dwFlags: RIDEV_INPUTSINK,
                hwndTarget: hwnd,
            },
        ];
        RegisterRawInputDevices(
            devices.as_ptr(),
            devices.len() as u32,
            size_of::<RAWINPUTDEVICE>() as u32,
        );

        // Add System Tray icon
        let icon = create_tray_icon();
        let mut nid: NOTIFYICONDATAW = zeroed();
        nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = TRAY_ID;
        nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        nid.uCallbackMessage = WM_TRAY;
        nid.hIcon = icon;
        let tip = wide("Luditech Creamy Keys (Click per opzioni)");
        let tip_len = tip.len().min(nid.szTip.len());
        nid.szTip[..tip_len].copy_from_slice(&tip[..tip_len]);
        Shell_NotifyIconW(NIM_ADD, &nid);

        // Trim temporary startup OGG decoding buffers back to Windows immediately
        K32EmptyWorkingSet(GetCurrentProcess());

        // Win32 message loop (0% CPU while waiting for input/tray events)
        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        Shell_NotifyIconW(NIM_DELETE, &nid);
        if !icon.is_null() {
            DestroyIcon(icon);
        }
        APP.with(|cell| {
            *cell.borrow_mut() = None;
        });
    }
}
