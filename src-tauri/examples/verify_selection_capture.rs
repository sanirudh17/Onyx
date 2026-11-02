//! Read the current selected passage using production capture; never paste/rewrite.
fn main() -> Result<(), String> {
    #[cfg(windows)] unsafe {
        use windows::Win32::{System::Com::*, UI::Accessibility::*};
        CoInitializeEx(None, COINIT_MULTITHREADED).ok().map_err(|e| e.to_string())?;
        let automation: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).map_err(|e|e.to_string())?;
        if let Ok(element) = automation.GetFocusedElement() {
            println!("UIA process={:?} class={:?} enabled={:?} password={:?} type={:?}", element.CurrentProcessId(), element.CurrentClassName(), element.CurrentIsEnabled(), element.CurrentIsPassword(), element.CurrentControlType());
            println!("UIA value_readonly={:?}", element.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId).and_then(|v|v.CurrentIsReadOnly()));
            println!("UIA runtime_id_ok={}", element.GetRuntimeId().is_ok());
        }
        drop(automation);
        CoUninitialize();
    }
    let selection = typr_lib::selection::capture()?;
    println!("SELECTION_CAPTURE=PASS chars={}", selection.text.chars().count());
    if std::env::args().any(|arg| arg == "--expect-probe") {
        assert_eq!(selection.text, "Typr rewrite probe.");
        println!("PROBE_TEXT=PASS");
    }
    Ok(())
}
