use windows::Win32::System::Console::FreeConsole;

pub fn detach_console() {
    unsafe {
        let _ = FreeConsole();
    }
}
