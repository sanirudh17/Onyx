pub fn paste_text(text: &str) -> Result<(), String> {
    // Set clipboard with retry loop in case another application temporarily locked the clipboard
    let mut last_err = None;
    for _ in 0..5 {
        match arboard::Clipboard::new().and_then(|mut cb| cb.set_text(text)) {
            Ok(_) => {
                last_err = None;
                break;
            }
            Err(e) => {
                last_err = Some(e.to_string());
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
        }
    }
    if let Some(err) = last_err {
        return Err(format!("Failed to set clipboard: {}", err));
    }

    #[cfg(not(target_os = "windows"))]
    std::thread::sleep(std::time::Duration::from_millis(50));

    // Simulate Cmd+V via osascript (works from any thread, unlike enigo which
    // calls TSMGetInputSourceProperty requiring the main thread)
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("osascript")
            .args(["-e", r#"tell application "System Events" to keystroke "v" using command down"#])
            .output()
            .map_err(|e| format!("Failed to simulate paste: {}", e))?;
    }

    #[cfg(target_os = "windows")]
    {
        use windows::Win32::UI::Input::KeyboardAndMouse::*;
        let start=std::time::Instant::now();
        while unsafe { [VK_SHIFT,VK_MENU,VK_LWIN,VK_RWIN].iter().any(|key|GetAsyncKeyState(key.0 as i32)<0) } {
            if start.elapsed()>std::time::Duration::from_millis(300) {
                return Err("Release the shortcut modifiers. Your text is saved in History.".into());
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let owns_control=unsafe {GetAsyncKeyState(VK_CONTROL.0 as i32)>=0};
        let key=|virtual_key,up| INPUT {r#type:INPUT_KEYBOARD,Anonymous:INPUT_0 {ki:KEYBDINPUT {
            wVk:virtual_key,dwFlags:if up {KEYEVENTF_KEYUP} else {KEYBD_EVENT_FLAGS(0)},..Default::default()
        }}};
        let mut inputs=Vec::with_capacity(4);
        if owns_control { inputs.push(key(VK_CONTROL,false)); }
        inputs.push(key(VIRTUAL_KEY(0x56),false)); inputs.push(key(VIRTUAL_KEY(0x56),true));
        if owns_control { inputs.push(key(VK_CONTROL,true)); }
        let sent=unsafe {SendInput(&inputs,std::mem::size_of::<INPUT>() as i32)};
        if sent as usize!=inputs.len() {
            if owns_control { unsafe { let _=SendInput(&[key(VK_CONTROL,true)],std::mem::size_of::<INPUT>() as i32); } }
            return Err("Windows blocked paste into this app. Copy the saved transcript from History.".into());
        }
    }

    Ok(())
}
