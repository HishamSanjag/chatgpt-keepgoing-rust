//! Fast Win32 discovery and foreground focus control for the ChatGPT desktop window.

use std::collections::HashSet;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::thread;
use std::time::Duration;

use crate::constants::{PROCESS_NAME, WINDOW_CLASS};

static CACHED_HWND: AtomicIsize = AtomicIsize::new(0);

#[cfg(windows)]
mod win {
    use super::*;
    use windows::Win32::Foundation::{BOOL, CloseHandle, HWND, LPARAM, RECT};
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        KEYEVENTF_KEYUP, VK_MENU, keybd_event,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetClassNameW, GetForegroundWindow, GetWindowRect, GetWindowTextLengthW,
        GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible, SW_RESTORE,
        SetForegroundWindow, ShowWindow,
    };

    pub fn chatgpt_pids() -> HashSet<u32> {
        let mut pids = HashSet::new();
        let target = PROCESS_NAME.to_lowercase();
        unsafe {
            let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
                return pids;
            };
            let mut entry = PROCESSENTRY32W {
                dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
                ..Default::default()
            };
            if Process32FirstW(snap, &mut entry).is_ok() {
                loop {
                    let len = entry
                        .szExeFile
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(entry.szExeFile.len());
                    let name = String::from_utf16_lossy(&entry.szExeFile[..len]).to_lowercase();
                    if name == target {
                        pids.insert(entry.th32ProcessID);
                    }
                    if Process32NextW(snap, &mut entry).is_err() {
                        break;
                    }
                }
            }
            let _ = CloseHandle(snap);
        }
        pids
    }

    fn class_name(hwnd: HWND) -> String {
        let mut buf = [0u16; 256];
        let len = unsafe { GetClassNameW(hwnd, &mut buf) };
        if len <= 0 {
            return String::new();
        }
        String::from_utf16_lossy(&buf[..len as usize])
    }

    fn window_title(hwnd: HWND) -> String {
        let len = unsafe { GetWindowTextLengthW(hwnd) };
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; (len + 1) as usize];
        let copied = unsafe { GetWindowTextW(hwnd, &mut buf) };
        if copied <= 0 {
            return String::new();
        }
        String::from_utf16_lossy(&buf[..copied as usize])
    }

    fn rect_area(hwnd: HWND) -> i64 {
        let mut rect = RECT::default();
        if unsafe { GetWindowRect(hwnd, &mut rect) }.is_err() {
            return 0;
        }
        let w = (rect.right - rect.left).max(0) as i64;
        let h = (rect.bottom - rect.top).max(0) as i64;
        w * h
    }

    struct EnumState {
        pids: HashSet<u32>,
        found: Vec<(i64, isize)>,
    }

    unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let state = &mut *(lparam.0 as *mut EnumState);
        if !IsWindowVisible(hwnd).as_bool() {
            return BOOL(1);
        }
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if !state.pids.contains(&pid) {
            return BOOL(1);
        }
        if class_name(hwnd) != WINDOW_CLASS {
            return BOOL(1);
        }
        if window_title(hwnd).is_empty() {
            return BOOL(1);
        }
        state.found.push((rect_area(hwnd), hwnd.0 as isize));
        BOOL(1)
    }

    pub fn find_hwnd() -> isize {
        let pids = chatgpt_pids();
        if pids.is_empty() {
            CACHED_HWND.store(0, Ordering::Relaxed);
            return 0;
        }
        let cached = CACHED_HWND.load(Ordering::Relaxed);
        if cached != 0 {
            let hwnd = HWND(cached as *mut core::ffi::c_void);
            unsafe {
                if IsWindow(hwnd).as_bool() {
                    let mut pid: u32 = 0;
                    GetWindowThreadProcessId(hwnd, Some(&mut pid));
                    if pids.contains(&pid) {
                        return cached;
                    }
                }
            }
        }

        let mut state = EnumState {
            pids,
            found: Vec::new(),
        };
        unsafe {
            let _ = EnumWindows(Some(enum_cb), LPARAM(&mut state as *mut EnumState as isize));
        }

        let best = state
            .found
            .into_iter()
            .max_by_key(|(area, _)| *area)
            .map(|(_, h)| h)
            .unwrap_or(0);
        CACHED_HWND.store(best, Ordering::Relaxed);
        best
    }

    pub fn window_pid(hwnd_raw: isize) -> u32 {
        if hwnd_raw == 0 {
            return 0;
        }
        let hwnd = HWND(hwnd_raw as *mut core::ffi::c_void);
        let mut pid: u32 = 0;
        unsafe {
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
        }
        pid
    }

    pub fn is_foreground(hwnd_raw: isize) -> bool {
        if hwnd_raw == 0 {
            return false;
        }
        unsafe { GetForegroundWindow().0 as isize == hwnd_raw }
    }

    pub fn force_foreground(hwnd_raw: isize) -> bool {
        if hwnd_raw == 0 {
            return false;
        }
        let hwnd = HWND(hwnd_raw as *mut core::ffi::c_void);
        unsafe {
            if IsIconic(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
                thread::sleep(Duration::from_millis(300));
            }
            let _ = SetForegroundWindow(hwnd);
            thread::sleep(Duration::from_millis(350));
            if is_foreground(hwnd_raw) {
                return true;
            }
            // Bypass Windows ForegroundLockTimeout by tapping Alt briefly
            keybd_event(VK_MENU.0 as u8, 0, Default::default(), 0);
            keybd_event(VK_MENU.0 as u8, 0, KEYEVENTF_KEYUP, 0);
            thread::sleep(Duration::from_millis(100));
            let _ = SetForegroundWindow(hwnd);
            thread::sleep(Duration::from_millis(350));
            is_foreground(hwnd_raw)
        }
    }
}

#[cfg(windows)]
pub use win::{chatgpt_pids, find_hwnd, force_foreground, is_foreground, window_pid};

#[cfg(not(windows))]
pub fn chatgpt_pids() -> HashSet<u32> {
    HashSet::new()
}
#[cfg(not(windows))]
pub fn find_hwnd() -> isize {
    0
}
#[cfg(not(windows))]
pub fn window_pid(_hwnd: isize) -> u32 {
    0
}
#[cfg(not(windows))]
pub fn is_foreground(_hwnd: isize) -> bool {
    false
}
#[cfg(not(windows))]
pub fn force_foreground(_hwnd: isize) -> bool {
    false
}
