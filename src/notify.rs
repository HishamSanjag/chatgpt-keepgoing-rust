//! Native Windows tray balloon notifications via `Shell_NotifyIconW` with `FlashWindow` fallback.

use std::sync::atomic::{AtomicBool, Ordering};

pub struct Notifier {
    hwnd: isize,
    added: AtomicBool,
}

impl Notifier {
    pub fn new(hwnd: isize) -> Self {
        Self {
            hwnd,
            added: AtomicBool::new(false),
        }
    }

    #[cfg(windows)]
    pub fn notify(&self, title: &str, text: &str, level: &str) -> bool {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::Shell::{
            NIF_ICON, NIF_INFO, NIF_TIP, NIIF_ERROR, NIIF_INFO, NIIF_WARNING, NIM_ADD, NIM_MODIFY,
            NOTIFYICONDATAW, Shell_NotifyIconW,
        };
        use windows::Win32::UI::WindowsAndMessaging::{
            FlashWindow, IDI_APPLICATION, LoadIconW,
        };

        if self.hwnd == 0 {
            return false;
        }
        let hwnd = HWND(self.hwnd as *mut core::ffi::c_void);

        fn fill_wide<const N: usize>(dst: &mut [u16; N], s: &str) {
            let mut i = 0;
            for ch in s.encode_utf16() {
                if i + 1 >= N {
                    break;
                }
                dst[i] = ch;
                i += 1;
            }
            dst[i] = 0;
        }

        unsafe {
            if !self.added.load(Ordering::Relaxed) {
                let mut data = NOTIFYICONDATAW {
                    cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                    hWnd: hwnd,
                    uID: 4041,
                    uFlags: NIF_ICON | NIF_TIP,
                    hIcon: LoadIconW(None, IDI_APPLICATION).unwrap_or_default(),
                    ..Default::default()
                };
                fill_wide(&mut data.szTip, "GPT KeepGoing");
                if Shell_NotifyIconW(NIM_ADD, &data).as_bool() {
                    self.added.store(true, Ordering::Relaxed);
                } else {
                    let _ = FlashWindow(hwnd, true);
                    return false;
                }
            }

            let mut data = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: hwnd,
                uID: 4041,
                uFlags: NIF_INFO,
                dwInfoFlags: match level {
                    "warn" => NIIF_WARNING,
                    "error" => NIIF_ERROR,
                    _ => NIIF_INFO,
                },
                ..Default::default()
            };
            fill_wide(&mut data.szInfoTitle, title);
            fill_wide(&mut data.szInfo, text);

            if Shell_NotifyIconW(NIM_MODIFY, &data).as_bool() {
                true
            } else {
                let _ = FlashWindow(hwnd, true);
                false
            }
        }
    }

    #[cfg(not(windows))]
    pub fn notify(&self, _title: &str, _text: &str, _level: &str) -> bool {
        false
    }
}
