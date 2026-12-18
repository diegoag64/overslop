//! The pinned Vulkan backend supports offscreen Windows targets. Present
//! their RGBA readbacks on this thread only, without touching the XR device.
use super::{Result, SIZE};
use std::ptr::{null, null_mut};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::{HWND, RECT},
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{HiDpi::*, WindowsAndMessaging::*},
    },
};

pub(super) struct Window {
    handle: HWND,
    last: Vec<u8>,
}
const CLASS: *const u16 = w!("OverslopSpectator");

impl Window {
    pub fn new() -> Result<Self> {
        // SAFETY: the window, message queue and class live entirely on this
        // worker. Class names are static and the OS provides the window proc.
        unsafe {
            SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let instance = GetModuleHandleW(null());
            let class = WNDCLASSW {
                lpfnWndProc: Some(DefWindowProcW),
                hInstance: instance,
                lpszClassName: CLASS,
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                ..Default::default()
            };
            if RegisterClassW(&class) == 0 {
                return Err(std::io::Error::last_os_error().into());
            }
            let width = (GetSystemMetrics(SM_CXSCREEN) - 80)
                .min((GetSystemMetrics(SM_CYSCREEN) - 160) * 16 / 9)
                .clamp(640, SIZE[0] as i32);
            let mut rect = RECT {
                left: 0,
                top: 0,
                right: width,
                bottom: width * 9 / 16,
            };
            AdjustWindowRect(&mut rect, WS_OVERLAPPEDWINDOW, 0);
            let handle = CreateWindowExW(
                0,
                CLASS,
                w!("OVERSLOP VR - Spectator"),
                WS_OVERLAPPEDWINDOW,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                rect.right - rect.left,
                rect.bottom - rect.top,
                null_mut(),
                null_mut(),
                instance,
                null(),
            );
            if handle.is_null() {
                let err = std::io::Error::last_os_error();
                UnregisterClassW(CLASS, instance);
                return Err(err.into());
            }
            Ok(Self {
                handle,
                last: Vec::new(),
            })
        }
    }
    pub fn minimized(&self) -> bool {
        // SAFETY: checked by pump on this thread.
        unsafe { IsIconic(self.handle) != 0 }
    }
    pub fn pump(&self) -> bool {
        // SAFETY: only process messages on the owning thread. The default
        // WM_CLOSE action destroys this window without quitting the game.
        unsafe {
            let mut msg = MSG::default();
            let mut repaint = false;
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                if msg.message == WM_QUIT {
                    return false;
                }
                repaint |= msg.message == WM_PAINT || msg.message == WM_SIZE;
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            if IsWindow(self.handle) == 0 {
                return false;
            }
            if repaint && !self.last.is_empty() && !self.minimized() {
                self.blit(true);
            }
            true
        }
    }
    pub fn show(&mut self, pixels: &[u8]) -> Result<bool> {
        if pixels.len() != (SIZE[0] * SIZE[1] * 4) as usize {
            return Err("wrong spectator buffer size; fix: supply a full BGRA frame".into());
        }
        let first = self.last.is_empty();
        self.last.clear();
        self.last.extend_from_slice(pixels);
        if first {
            // SAFETY: show the owned window without taking focus from SteamVR.
            unsafe {
                ShowWindow(self.handle, SW_SHOWNOACTIVATE);
            }
        }
        Ok(self.blit(first))
    }
    fn blit(&self, clear: bool) -> bool {
        // SAFETY: the checked pixel allocation covers all rows of a 32-bit
        // top-down DIB. The DC is released on the same thread before return.
        unsafe {
            let mut rect = RECT::default();
            if GetClientRect(self.handle, &mut rect) == 0 || rect.right <= 0 || rect.bottom <= 0 {
                return false;
            }
            let dc = GetDC(self.handle);
            if dc.is_null() {
                return false;
            }
            let w = rect.right.min(rect.bottom * 16 / 9);
            let h = rect.bottom.min(rect.right * 9 / 16);
            let x = (rect.right - w) / 2;
            let y = (rect.bottom - h) / 2;
            if clear && (x != 0 || y != 0) {
                PatBlt(dc, 0, 0, rect.right, rect.bottom, BLACKNESS);
            }
            let mut info = BITMAPINFO::default();
            let [width, height] = SIZE.map(|n| n as i32);
            info.bmiHeader = BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            };
            let rows = StretchDIBits(
                dc,
                x,
                y,
                w,
                h,
                0,
                0,
                width,
                height,
                self.last.as_ptr().cast(),
                &info,
                DIB_RGB_COLORS,
                SRCCOPY,
            );
            ReleaseDC(self.handle, dc);
            rows != 0 && rows != -1
        }
    }
}
impl Drop for Window {
    fn drop(&mut self) {
        // SAFETY: same thread and class instance as new, after message dispatch.
        unsafe {
            if IsWindow(self.handle) != 0 {
                DestroyWindow(self.handle);
            }
            UnregisterClassW(CLASS, GetModuleHandleW(null()));
        }
    }
}
