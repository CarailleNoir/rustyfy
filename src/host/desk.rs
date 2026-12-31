use std::ffi::OsString;
use std::iter;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::ptr;

use windows_sys::Win32::Foundation::{GlobalFree, HWND};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
};
use windows_sys::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use windows_sys::Win32::System::Ole::CF_UNICODETEXT;
use windows_sys::Win32::System::SystemServices::TIME_ZONE_ID_DAYLIGHT;
use windows_sys::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};
use windows_sys::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, OFN_DONTADDTORECENT, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY,
    OFN_NOCHANGEDIR, OPENFILENAMEW,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetFocus, SetFocus};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

pub const PICTURES_AVAILABLE: bool = true;

const SECONDS_PER_MINUTE: i64 = 60;
const LAST_FAILURE: usize = 32;
const LONGEST_PATH: usize = 32 * 1024;
const LONGEST_PASTE: usize = 64 * 1024;
const PICTURES: &str = "Images\0*.jpg;*.jpeg;*.png\0\0";

struct Clipboard;

impl Clipboard {
    fn open() -> Option<Self> {
        (unsafe { OpenClipboard(ptr::null_mut()) } != 0).then_some(Self)
    }
}

impl Drop for Clipboard {
    fn drop(&mut self) {
        unsafe { CloseClipboard() };
    }
}

pub fn copy(text: &str) -> bool {
    let units: Vec<u16> = text.encode_utf16().chain(iter::once(0)).collect();
    let Some(_clipboard) = Clipboard::open() else {
        return false;
    };
    unsafe {
        EmptyClipboard();
        let memory = GlobalAlloc(GMEM_MOVEABLE, size_of_val(units.as_slice()));
        let target = GlobalLock(memory).cast::<u16>();
        if target.is_null() {
            GlobalFree(memory);
            return false;
        }
        ptr::copy_nonoverlapping(units.as_ptr(), target, units.len());
        GlobalUnlock(memory);
        if SetClipboardData(CF_UNICODETEXT.into(), memory).is_null() {
            GlobalFree(memory);
            return false;
        }
    }
    true
}

pub fn pasted() -> Option<String> {
    let _clipboard = Clipboard::open()?;
    unsafe {
        let memory = GetClipboardData(CF_UNICODETEXT.into());
        let source = GlobalLock(memory).cast::<u16>();
        if source.is_null() {
            return None;
        }
        let length = (GlobalSize(memory) / size_of::<u16>()).min(LONGEST_PASTE);
        let units = std::slice::from_raw_parts(source, length);
        let text = units.split(|&unit| unit == 0).next();
        let text = text.map(String::from_utf16_lossy);
        GlobalUnlock(memory);
        text
    }
}

pub fn pick_picture(owner: isize) -> Option<PathBuf> {
    let filter: Vec<u16> = PICTURES.encode_utf16().collect();
    let mut path = vec![0_u16; LONGEST_PATH];
    let mut request = OPENFILENAMEW {
        lStructSize: u32::try_from(size_of::<OPENFILENAMEW>()).ok()?,
        hwndOwner: window(owner),
        lpstrFilter: filter.as_ptr(),
        lpstrFile: path.as_mut_ptr(),
        nMaxFile: u32::try_from(LONGEST_PATH).ok()?,
        Flags: OFN_EXPLORER
            | OFN_FILEMUSTEXIST
            | OFN_HIDEREADONLY
            | OFN_NOCHANGEDIR
            | OFN_DONTADDTORECENT,
        ..Default::default()
    };
    if unsafe { GetOpenFileNameW(&raw mut request) } == 0 {
        return None;
    }
    let chosen = path.split(|&unit| unit == 0).next()?;
    Some(PathBuf::from(OsString::from_wide(chosen)))
}

pub fn open(place: &Path) -> bool {
    let wide =
        |text: &std::ffi::OsStr| -> Vec<u16> { text.encode_wide().chain(iter::once(0)).collect() };
    let (verb, target) = (wide("open".as_ref()), wide(place.as_os_str()));
    let outcome = unsafe {
        ShellExecuteW(
            ptr::null_mut(),
            verb.as_ptr(),
            target.as_ptr(),
            ptr::null(),
            ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    outcome as usize > LAST_FAILURE
}

pub fn clock_offset() -> i64 {
    let mut zone = TIME_ZONE_INFORMATION::default();
    let season = unsafe { GetTimeZoneInformation(&raw mut zone) };
    let bias = zone.Bias
        + if season == TIME_ZONE_ID_DAYLIGHT {
            zone.DaylightBias
        } else {
            zone.StandardBias
        };
    -i64::from(bias) * SECONDS_PER_MINUTE
}

pub fn take_focus(handle: isize) {
    let window = window(handle);
    unsafe {
        if GetFocus() != window {
            SetFocus(window);
        }
    }
}

fn window(handle: isize) -> HWND {
    ptr::without_provenance_mut(handle.cast_unsigned())
}
