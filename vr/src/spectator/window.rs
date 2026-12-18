//! The pinned Vulkan backend supports offscreen Windows targets. Present
//! their BGRA readbacks on this thread only, without touching the XR device.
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
    last_size: [u32; 2],
}
const CLASS: *const u16 = w!("OverslopSpectator");

fn fit(rect: RECT) -> [u32; 2] {
    let width = rect.right.max(1) as u32;
    let height = rect.bottom.max(1) as u32;
    if width * 9 <= height * 16 {
        [width, (width * 9 / 16).max(1)]
    } else {
        [(height * 16 / 9).max(1), height]
    }
}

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
            let units = ((GetSystemMetrics(SM_CXSCREEN) - 80) / 16)
                .min((GetSystemMetrics(SM_CYSCREEN) - 160) / 9)
                .clamp(40, SIZE[0] as i32 / 16);
            let mut rect = RECT {
                left: 0,
                top: 0,
                right: units * 16,
                bottom: units * 9,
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
                last_size: SIZE,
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
    pub fn output_size(&self) -> [u32; 2] {
        let mut rect = RECT::default();
        // SAFETY: window is owned by this worker. Bound the readback even
        // when the user stretches the window across multiple monitors.
        if unsafe { GetClientRect(self.handle, &mut rect) } == 0 {
            return self.last_size;
        }
        let [w, h] = fit(rect);
        [w.min(3840), h.min(2160)]
    }
    pub fn show(&mut self, pixels: &[u8], size: [u32; 2]) -> Result<bool> {
        if pixels.len() != (size[0] * size[1] * 4) as usize {
            return Err("wrong spectator buffer size; fix: supply a full BGRA frame".into());
        }
        let first = self.last.is_empty();
        self.last.clear();
        self.last.extend_from_slice(pixels);
        self.last_size = size;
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
            let shown = draw(dc, rect, clear, &self.last, self.last_size);
            ReleaseDC(self.handle, dc);
            shown
        }
    }
}
// SAFETY: dc is valid, the client area is nonempty and pixels contains a full BGRA frame.
unsafe fn draw(dc: HDC, rect: RECT, clear: bool, pixels: &[u8], size: [u32; 2]) -> bool {
    let [w, h] = fit(rect).map(|n| n as i32);
    let x = (rect.right - w) / 2;
    let y = (rect.bottom - h) / 2;
    if clear && (w != rect.right || h != rect.bottom) {
        PatBlt(dc, 0, 0, rect.right, rect.bottom, BLACKNESS);
    }
    let mut info = BITMAPINFO::default();
    let [width, height] = size.map(|n| n as i32);
    // A repaint can precede the first frame at the new client size.
    // Avoid dropping whole rows and columns in that fallback, too.
    if (w, h) != (width, height) {
        SetStretchBltMode(dc, HALFTONE);
        SetBrushOrgEx(dc, 0, 0, null_mut());
    }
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
        pixels.as_ptr().cast(),
        &info,
        DIB_RGB_COLORS,
        SRCCOPY,
    );
    rows != 0 && rows != -1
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repaint_filters_cached_frame_during_resize() {
        // A one-pixel check should lose contrast when the preview is shrunk.
        // Dropping rows and columns instead creates a second, much coarser grid.
        let mut frame = Vec::new();
        let [width, height] = SIZE;
        for y in 0..height {
            for x in 0..width {
                frame.extend_from_slice(&[(((x ^ y) & 1) * 255) as u8; 4]);
            }
        }
        let rect = RECT {
            right: 2275,
            bottom: 1279,
            ..Default::default()
        };
        // SAFETY: a private memory DC clips the real window draw to its center.
        // Restore the previous bitmap before freeing the selected one.
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            assert!(!dc.is_null());
            let bitmap = CreateBitmap(64, 64, 1, 32, null());
            assert!(!bitmap.is_null());
            let old = SelectObject(dc, bitmap);
            let x = rect.right / 2 - 32;
            let y = rect.bottom / 2 - 32;
            SetViewportOrgEx(dc, -x, -y, null_mut());
            let shown = draw(dc, rect, true, &frame, SIZE);
            let mut contrast = 0;
            for j in y..y + 64 {
                for i in x..x + 64 {
                    contrast += (GetPixel(dc, i, j) & 255).abs_diff(128);
                }
            }
            SelectObject(dc, old);
            DeleteObject(bitmap);
            DeleteDC(dc);
            assert!(shown);
            let mean = contrast / (64 * 64);
            assert!(
                mean < 65,
                "preview contrast {mean}; fix: filter the spectator resize"
            );
        }
    }
}
