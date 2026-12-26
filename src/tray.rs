//! Minimal zero-dependency Windows system tray icon (`Shell_NotifyIconW`).
//!
//! Runs a tiny hidden message-only window on a background thread so Orbit8D can
//! hide cleanly to the notification area without adding any extra crates or
//! changing `Cargo.toml` features.

use std::sync::mpsc::{self, Receiver};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayEvent {
    Restore,
    ToggleEngine,
    Quit,
}

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};
    use std::sync::mpsc::{self, Receiver, Sender};
    use std::sync::OnceLock;
    use std::thread;

    use super::TrayEvent;

    type HWND = *mut c_void;
    type HINSTANCE = *mut c_void;
    type HICON = *mut c_void;
    type HCURSOR = *mut c_void;
    type HBRUSH = *mut c_void;
    type HMENU = *mut c_void;
    type WPARAM = usize;
    type LPARAM = isize;
    type LRESULT = isize;
    type UINT = u32;
    type DWORD = u32;
    type BOOL = i32;

    const WM_DESTROY: UINT = 0x0002;
    const WM_COMMAND: UINT = 0x0111;
    const WM_LBUTTONUP: UINT = 0x0202;
    const WM_LBUTTONDBLCLK: UINT = 0x0203;
    const WM_RBUTTONUP: UINT = 0x0205;
    const WM_APP: UINT = 0x8000;
    const WM_TRAYICON: UINT = WM_APP + 1;

    const NIM_ADD: DWORD = 0x0000_0000;
    const NIM_DELETE: DWORD = 0x0000_0002;
    const NIF_MESSAGE: UINT = 0x0000_0001;
    const NIF_ICON: UINT = 0x0000_0002;
    const NIF_TIP: UINT = 0x0000_0004;

    const MF_STRING: UINT = 0x0000_0000;
    const MF_SEPARATOR: UINT = 0x0000_0800;
    const TPM_RIGHTBUTTON: UINT = 0x0002;
    const TPM_BOTTOMALIGN: UINT = 0x0020;

    const IDI_APPLICATION: *const u16 = 32512 as *const u16;
    const HWND_MESSAGE: HWND = (-3isize) as HWND;

    const ID_RESTORE: usize = 1001;
    const ID_TOGGLE: usize = 1002;
    const ID_QUIT: usize = 1003;

    #[repr(C)]
    struct POINT {
        x: i32,
        y: i32,
    }

    #[repr(C)]
    struct MSG {
        hwnd: HWND,
        message: UINT,
        w_param: WPARAM,
        l_param: LPARAM,
        time: DWORD,
        pt: POINT,
    }

    #[repr(C)]
    struct WNDCLASSW {
        style: UINT,
        lpfn_wnd_proc: extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT,
        cb_cls_extra: i32,
        cb_wnd_extra: i32,
        h_instance: HINSTANCE,
        h_icon: HICON,
        h_cursor: HCURSOR,
        hbr_background: HBRUSH,
        lpsz_menu_name: *const u16,
        lpsz_class_name: *const u16,
    }

    #[repr(C)]
    struct GUID {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    #[repr(C)]
    struct NOTIFYICONDATAW {
        cb_size: DWORD,
        hwnd: HWND,
        u_id: UINT,
        u_flags: UINT,
        u_callback_message: UINT,
        h_icon: HICON,
        sz_tip: [u16; 128],
        dw_state: DWORD,
        dw_state_mask: DWORD,
        sz_info: [u16; 256],
        u_timeout_or_version: UINT,
        sz_info_title: [u16; 64],
        dw_info_flags: DWORD,
        guid_item: GUID,
        h_balloon_icon: HICON,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetModuleHandleW(lp_module_name: *const u16) -> HINSTANCE;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn RegisterClassW(lp_wnd_class: *const WNDCLASSW) -> u16;
        fn CreateWindowExW(
            dw_ex_style: DWORD,
            lp_class_name: *const u16,
            lp_window_name: *const u16,
            dw_style: DWORD,
            x: i32,
            y: i32,
            n_width: i32,
            n_height: i32,
            h_wnd_parent: HWND,
            h_menu: HMENU,
            h_instance: HINSTANCE,
            lp_param: *mut c_void,
        ) -> HWND;
        fn DefWindowProcW(hwnd: HWND, msg: UINT, w_param: WPARAM, l_param: LPARAM) -> LRESULT;
        fn GetMessageW(lp_msg: *mut MSG, hwnd: HWND, min: UINT, max: UINT) -> BOOL;
        fn TranslateMessage(lp_msg: *const MSG) -> BOOL;
        fn DispatchMessageW(lp_msg: *const MSG) -> LRESULT;
        fn PostQuitMessage(n_exit_code: i32);
        fn LoadIconW(h_instance: HINSTANCE, lp_icon_name: *const u16) -> HICON;
        fn CreatePopupMenu() -> HMENU;
        fn AppendMenuW(
            h_menu: HMENU,
            u_flags: UINT,
            u_id_new_item: usize,
            lp_new_item: *const u16,
        ) -> BOOL;
        fn DestroyMenu(h_menu: HMENU) -> BOOL;
        fn GetCursorPos(lp_point: *mut POINT) -> BOOL;
        fn SetForegroundWindow(hwnd: HWND) -> BOOL;
        fn TrackPopupMenu(
            h_menu: HMENU,
            u_flags: UINT,
            x: i32,
            y: i32,
            n_reserved: i32,
            hwnd: HWND,
            prc_rect: *const c_void,
        ) -> BOOL;
    }

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn Shell_NotifyIconW(dw_message: DWORD, lp_data: *mut NOTIFYICONDATAW) -> BOOL;
    }

    static TRAY_TX: OnceLock<Sender<TrayEvent>> = OnceLock::new();

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    unsafe fn show_context_menu(hwnd: HWND) {
        unsafe {
            let menu = CreatePopupMenu();
            if menu.is_null() {
                return;
            }
            let open_lbl = to_wide("Show Orbit8D");
            let toggle_lbl = to_wide("Start / Stop 8D");
            let quit_lbl = to_wide("Quit Orbit8D");
            AppendMenuW(menu, MF_STRING, ID_RESTORE, open_lbl.as_ptr());
            AppendMenuW(menu, MF_STRING, ID_TOGGLE, toggle_lbl.as_ptr());
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            AppendMenuW(menu, MF_STRING, ID_QUIT, quit_lbl.as_ptr());

            let mut pt = POINT { x: 0, y: 0 };
            GetCursorPos(&mut pt);
            SetForegroundWindow(hwnd);
            TrackPopupMenu(
                menu,
                TPM_RIGHTBUTTON | TPM_BOTTOMALIGN,
                pt.x,
                pt.y,
                0,
                hwnd,
                null(),
            );
            DestroyMenu(menu);
        }
    }

    extern "system" fn wnd_proc(hwnd: HWND, msg: UINT, w_param: WPARAM, l_param: LPARAM) -> LRESULT {
        match msg {
            WM_TRAYICON => {
                let mouse_msg = (l_param & 0xFFFF) as UINT;
                match mouse_msg {
                    WM_LBUTTONUP | WM_LBUTTONDBLCLK => {
                        if let Some(tx) = TRAY_TX.get() {
                            let _ = tx.send(TrayEvent::Restore);
                        }
                    }
                    WM_RBUTTONUP => unsafe {
                        show_context_menu(hwnd);
                    },
                    _ => {}
                }
                0
            }
            WM_COMMAND => {
                let id = w_param & 0xFFFF;
                if let Some(tx) = TRAY_TX.get() {
                    match id {
                        ID_RESTORE => {
                            let _ = tx.send(TrayEvent::Restore);
                        }
                        ID_TOGGLE => {
                            let _ = tx.send(TrayEvent::ToggleEngine);
                        }
                        ID_QUIT => {
                            let _ = tx.send(TrayEvent::Quit);
                        }
                        _ => {}
                    }
                }
                0
            }
            WM_DESTROY => {
                unsafe { PostQuitMessage(0) };
                0
            }
            _ => unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) },
        }
    }

    pub fn spawn_tray() -> Receiver<TrayEvent> {
        let (tx, rx) = mpsc::channel();
        let _ = TRAY_TX.set(tx);

        thread::spawn(move || unsafe {
            let h_instance = GetModuleHandleW(null());
            let class_name = to_wide("Orbit8DTrayWindowClass");
            let wc = WNDCLASSW {
                style: 0,
                lpfn_wnd_proc: wnd_proc,
                cb_cls_extra: 0,
                cb_wnd_extra: 0,
                h_instance,
                h_icon: null_mut(),
                h_cursor: null_mut(),
                hbr_background: null_mut(),
                lpsz_menu_name: null(),
                lpsz_class_name: class_name.as_ptr(),
            };
            RegisterClassW(&wc);

            let win_name = to_wide("Orbit8DTray");
            let hwnd = CreateWindowExW(
                0,
                class_name.as_ptr(),
                win_name.as_ptr(),
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                null_mut(),
                h_instance,
                null_mut(),
            );
            if hwnd.is_null() {
                return;
            }

            let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
            nid.cb_size = std::mem::size_of::<NOTIFYICONDATAW>() as DWORD;
            nid.hwnd = hwnd;
            nid.u_id = 1;
            nid.u_flags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
            nid.u_callback_message = WM_TRAYICON;
            nid.h_icon = LoadIconW(null_mut(), IDI_APPLICATION);
            let tip = to_wide("Orbit8D — Real-Time 8D Audio");
            for (dst, src) in nid.sz_tip.iter_mut().zip(tip.iter()) {
                *dst = *src;
            }
            Shell_NotifyIconW(NIM_ADD, &mut nid);

            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            Shell_NotifyIconW(NIM_DELETE, &mut nid);
        });

        rx
    }
}

pub struct TrayController {
    rx: Receiver<TrayEvent>,
}

impl TrayController {
    pub fn start() -> Self {
        #[cfg(windows)]
        let rx = imp::spawn_tray();

        #[cfg(not(windows))]
        let rx = {
            let (_tx, rx) = mpsc::channel();
            rx
        };

        Self { rx }
    }

    pub fn poll(&self) -> Vec<TrayEvent> {
        let mut events = Vec::new();
        while let Ok(ev) = self.rx.try_recv() {
            events.push(ev);
        }
        events
    }
}
