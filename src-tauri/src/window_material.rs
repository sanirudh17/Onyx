//! Glint's compositor-owned system acrylic path. No accent-policy layer,
//! custom composition target, focus repaint hook, or delayed backdrop reset.

#[cfg(windows)]
pub fn apply(hwnd: *mut std::ffi::c_void, dark: bool, wanted: bool) -> Option<&'static str> {
    use std::ffi::c_void;
    #[repr(C)]
    struct Margins { left: i32, right: i32, top: i32, bottom: i32 }
    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmSetWindowAttribute(hwnd: *mut c_void, attribute: u32, value: *const c_void, size: u32) -> i32;
        fn DwmExtendFrameIntoClientArea(hwnd: *mut c_void, margins: *const Margins) -> i32;
    }
    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegGetValueW(key: *mut c_void, subkey: *const u16, value: *const u16, flags: u32,
            kind: *mut u32, data: *mut c_void, size: *mut u32) -> i32;
    }
    unsafe {
        let subkey: Vec<u16> = "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize\0".encode_utf16().collect();
        let value: Vec<u16> = "EnableTransparency\0".encode_utf16().collect();
        let mut enabled = 1u32;
        let mut size = 4u32;
        let _ = RegGetValueW((-2147483647isize) as *mut c_void, subkey.as_ptr(), value.as_ptr(), 0x10,
            std::ptr::null_mut(), (&mut enabled as *mut u32).cast(), &mut size);
        let set = |attribute, value: u32| DwmSetWindowAttribute(hwnd, attribute, (&value as *const u32).cast(), 4);
        let _ = set(20, dark as u32);
        let _ = set(33, 2);
        // The user's Acrylic setting and Windows' own transparency switch
        // must both allow it; otherwise the window uses its opaque surface.
        let enabled = if wanted { enabled } else { 0 };
        let accepted = set(38, if enabled != 0 { 3 } else { 1 }) >= 0 && enabled != 0;
        let inset = if accepted { -1 } else { 1 };
        let margins = Margins { left: inset, right: inset, top: inset, bottom: inset };
        let extended = DwmExtendFrameIntoClientArea(hwnd, &margins) >= 0;
        if accepted && !extended { let _ = set(38, 1); }
        if accepted && extended {
            println!("[Onyx] Desktop material: Glint system-acrylic");
            Some("system-acrylic")
        } else { None }
    }
}
