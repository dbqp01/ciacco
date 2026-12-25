//! Clipboard adapter for the lyrics editor.
//!
//! `CIACCO_UI_CLIPBOARD=memory` keeps QA copy/cut/paste inside this process so
//! automated runs never read or replace the user's real clipboard.

use crate::lyrics_editor::Clipboard;

pub struct UiClipboard {
    memory: Option<String>,
}

impl UiClipboard {
    pub fn from_env() -> Self {
        let memory = std::env::var("CIACCO_UI_CLIPBOARD")
            .ok()
            .filter(|value| value.eq_ignore_ascii_case("memory"))
            .map(|_| String::new());
        Self { memory }
    }

    pub fn in_memory() -> Self {
        Self {
            memory: Some(String::new()),
        }
    }
}

impl Clipboard for UiClipboard {
    fn read_text(&mut self) -> Result<String, String> {
        if let Some(memory) = &self.memory {
            return Ok(memory.clone());
        }
        system::read_text()
    }

    fn write_text(&mut self, text: &str) -> Result<(), String> {
        if let Some(memory) = &mut self.memory {
            *memory = text.to_owned();
            return Ok(());
        }
        system::write_text(text)
    }
}

#[cfg(target_os = "windows")]
mod system {
    use std::ptr;
    use std::thread;
    use std::time::Duration;

    use windows::Win32::Foundation::{HANDLE, HGLOBAL};
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable,
        OpenClipboard, SetClipboardData,
    };
    use windows::Win32::System::Memory::{
        GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE,
    };
    use windows::Win32::System::Ole::CF_UNICODETEXT;

    const MAX_CLIPBOARD_UNITS: usize = 2 * 1024 * 1024;
    const CLIPBOARD_FORMAT: u32 = CF_UNICODETEXT.0 as u32;

    struct ClipboardSession;

    impl ClipboardSession {
        fn open() -> Result<Self, String> {
            let mut last_error = None;
            for attempt in 0..8 {
                // SAFETY: no pointers cross this call; a null owner opens the
                // shared clipboard for the current thread.
                match unsafe { OpenClipboard(None) } {
                    Ok(()) => return Ok(Self),
                    Err(error) => {
                        last_error = Some(error);
                        if attempt < 7 {
                            thread::sleep(Duration::from_millis(12));
                        }
                    }
                }
            }
            Err(last_error
                .map(|error| error.to_string())
                .unwrap_or_else(|| "otro proceso mantiene el portapapeles ocupado".into()))
        }
    }

    impl Drop for ClipboardSession {
        fn drop(&mut self) {
            // SAFETY: paired with a successful OpenClipboard on this thread.
            let _ = unsafe { CloseClipboard() };
        }
    }

    pub fn read_text() -> Result<String, String> {
        // SAFETY: plain format query without pointers.
        if unsafe { IsClipboardFormatAvailable(CLIPBOARD_FORMAT) }.is_err() {
            return Ok(String::new());
        }
        let _session = ClipboardSession::open()?;
        // SAFETY: the clipboard is open on this thread and the format exists.
        let handle = match unsafe { GetClipboardData(CLIPBOARD_FORMAT) } {
            Ok(handle) => handle,
            Err(_) => return Ok(String::new()),
        };
        if handle.0.is_null() {
            return Ok(String::new());
        }
        let global = HGLOBAL(handle.0);
        // SAFETY: handle belongs to the open clipboard for this call.
        let byte_len = unsafe { GlobalSize(global) };
        if byte_len < 2 {
            return Ok(String::new());
        }
        // SAFETY: locking a clipboard HGLOBAL returns a readable buffer until
        // GlobalUnlock, which happens before the clipboard is closed.
        let pointer = unsafe { GlobalLock(global) };
        if pointer.is_null() {
            return Err("no se pudo abrir el portapapeles".into());
        }
        let units = (byte_len / 2).min(MAX_CLIPBOARD_UNITS);
        // SAFETY: Windows guarantees at least `byte_len` bytes behind `pointer`.
        let slice = unsafe { std::slice::from_raw_parts(pointer as *const u16, units) };
        let length = slice.iter().position(|unit| *unit == 0).unwrap_or(units);
        let text = String::from_utf16_lossy(&slice[..length]);
        // A successful unlock that drops the lock count to zero returns FALSE
        // with ERROR_SUCCESS, so only the pointer result above is meaningful.
        // SAFETY: paired with GlobalLock above.
        let _ = unsafe { GlobalUnlock(global) };
        Ok(text)
    }

    pub fn write_text(text: &str) -> Result<(), String> {
        let units: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        if units.len() > MAX_CLIPBOARD_UNITS {
            return Err("el texto supera el límite de 4 MiB del portapapeles".into());
        }
        let bytes = units.len() * std::mem::size_of::<u16>();
        // SAFETY: allocation request without aliasing.
        let global = unsafe { GlobalAlloc(GMEM_MOVEABLE, bytes) }
            .map_err(|error| format!("no se pudo reservar memoria: {error}"))?;
        if global.0.is_null() {
            return Err("no se pudo reservar memoria para el portapapeles".into());
        }
        // SAFETY: freshly allocated GMEM_MOVEABLE block.
        let pointer = unsafe { GlobalLock(global) };
        if pointer.is_null() {
            // SAFETY: freeing the block we own after a failed lock.
            unsafe {
                let _ = windows::Win32::Foundation::GlobalFree(Some(global));
            }
            return Err("no se pudo bloquear la memoria del portapapeles".into());
        }
        // SAFETY: destination has room for `bytes` and source is a live Vec.
        unsafe {
            ptr::copy_nonoverlapping(units.as_ptr(), pointer as *mut u16, units.len());
            let _ = GlobalUnlock(global);
        }
        let session = match ClipboardSession::open() {
            Ok(session) => session,
            Err(error) => {
                // SAFETY: the clipboard never took ownership of this block.
                unsafe {
                    let _ = windows::Win32::Foundation::GlobalFree(Some(global));
                }
                return Err(error);
            }
        };
        // SAFETY: clipboard is open on this thread.
        if let Err(error) = unsafe { EmptyClipboard() } {
            // SAFETY: the clipboard never took ownership of this block.
            unsafe {
                let _ = windows::Win32::Foundation::GlobalFree(Some(global));
            }
            return Err(format!("no se pudo vaciar el portapapeles: {error}"));
        }
        // SAFETY: on success the clipboard owns `global`; on failure it stays
        // ours and must be released.
        match unsafe { SetClipboardData(CLIPBOARD_FORMAT, Some(HANDLE(global.0))) } {
            Ok(_) => {
                drop(session);
                Ok(())
            }
            Err(error) => {
                // SAFETY: ownership was not transferred.
                unsafe {
                    let _ = windows::Win32::Foundation::GlobalFree(Some(global));
                }
                drop(session);
                Err(format!("no se pudo escribir en el portapapeles: {error}"))
            }
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod system {
    pub fn read_text() -> Result<String, String> {
        Err("portapapeles del sistema no disponible en esta plataforma".into())
    }

    pub fn write_text(_text: &str) -> Result<(), String> {
        Err("portapapeles del sistema no disponible en esta plataforma".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn in_memory_clipboard_round_trips_without_os_access() {
        let mut clipboard = UiClipboard::in_memory();
        assert_eq!(clipboard.read_text().unwrap(), "");
        clipboard.write_text("letra ñ 漢字").unwrap();
        assert_eq!(clipboard.read_text().unwrap(), "letra ñ 漢字");
    }
}
