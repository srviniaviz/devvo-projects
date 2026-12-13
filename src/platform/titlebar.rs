//! Barra de título nativa do Windows 11 nas cores do tema (DWM).

/// Pinta a barra de título nativa (Windows 11) com as cores do tema.
/// Em versões que não suportam, a chamada simplesmente falha em silêncio.
pub fn style(handle: &impl raw_window_handle::HasWindowHandle, caption: [u8; 3], text: [u8; 3]) {
    #[cfg(windows)]
    {
        use raw_window_handle::RawWindowHandle;
        #[link(name = "dwmapi")]
        unsafe extern "system" {
            fn DwmSetWindowAttribute(hwnd: isize, attr: u32, value: *const core::ffi::c_void, size: u32) -> i32;
        }
        const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
        const DWMWA_BORDER_COLOR: u32 = 34;
        const DWMWA_CAPTION_COLOR: u32 = 35;
        const DWMWA_TEXT_COLOR: u32 = 36;
        let Ok(h) = handle.window_handle() else { return };
        let RawWindowHandle::Win32(w) = h.as_raw() else { return };
        let hwnd = w.hwnd.get();
        // COLORREF = 0x00BBGGRR
        let colorref = |c: [u8; 3]| c[0] as u32 | (c[1] as u32) << 8 | (c[2] as u32) << 16;
        let set = |attr: u32, v: u32| unsafe {
            DwmSetWindowAttribute(hwnd, attr, &v as *const u32 as *const _, 4);
        };
        set(DWMWA_USE_IMMERSIVE_DARK_MODE, 1);
        set(DWMWA_CAPTION_COLOR, colorref(caption));
        set(DWMWA_BORDER_COLOR, colorref(caption));
        set(DWMWA_TEXT_COLOR, colorref(text));
    }
    #[cfg(not(windows))]
    let _ = (handle, caption, text);
}
