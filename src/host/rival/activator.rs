#![allow(clippy::transmute_ptr_to_ptr)]

use std::os::windows::io::{FromRawHandle, OwnedHandle};
use std::path::Path;
use std::ptr;

use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
use windows::core::{
    GUID, HRESULT, HSTRING, IUnknown, IUnknown_Vtbl, PCWSTR, Result, interface, w,
};
use windows_sys::Win32::Foundation::HANDLE;

use crate::host::com::Apartment;

const APPLICATION: PCWSTR = w!("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify");
const ACTIVATOR: GUID = GUID::from_u128(0x168e_b462_775f_42ae_9111_d714_b230_6c2e);
const OUTSIDE_PROGRAM: u32 = 0x2;
const WITH_ITS_CHILDREN: u32 = 0x4;
const WITHOUT_ALERT: u32 = 0x8;

#[interface("f158268a-d5a5-45ce-99cf-00d6c3f3fc0a")]
unsafe trait DesktopActivator: IUnknown {
    fn activate(
        &self,
        application: PCWSTR,
        program: PCWSTR,
        arguments: PCWSTR,
        process: *mut HANDLE,
    ) -> HRESULT;
    fn activate_with_options(
        &self,
        application: PCWSTR,
        program: PCWSTR,
        arguments: PCWSTR,
        options: u32,
        parent: u32,
        process: *mut HANDLE,
    ) -> HRESULT;
}

pub fn admit(program: &Path, argument: &str) -> Result<OwnedHandle> {
    let _apartment = Apartment::enter()?;
    let (program, argument) = (HSTRING::from(program), HSTRING::from(argument));
    let mut process = ptr::null_mut();
    unsafe {
        let activator: DesktopActivator =
            CoCreateInstance(&ACTIVATOR, None::<&IUnknown>, CLSCTX_ALL)?;
        activator
            .activate_with_options(
                APPLICATION,
                PCWSTR(program.as_ptr()),
                PCWSTR(argument.as_ptr()),
                OUTSIDE_PROGRAM | WITH_ITS_CHILDREN | WITHOUT_ALERT,
                std::process::id(),
                &raw mut process,
            )
            .ok()?;
        Ok(OwnedHandle::from_raw_handle(process))
    }
}
