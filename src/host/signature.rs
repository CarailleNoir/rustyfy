use std::iter;
use std::mem;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::ptr;

use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
use windows_sys::Win32::Security::Cryptography::{
    CERT_NAME_SIMPLE_DISPLAY_TYPE, CertGetNameStringW,
};
use windows_sys::Win32::Security::WinTrust::{
    WINTRUST_ACTION_GENERIC_VERIFY_V2, WINTRUST_DATA, WINTRUST_FILE_INFO, WTD_CHOICE_FILE,
    WTD_REVOKE_NONE, WTD_STATEACTION_CLOSE, WTD_STATEACTION_VERIFY, WTD_UI_NONE,
    WTHelperGetProvCertFromChain, WTHelperGetProvSignerFromChain, WTHelperProvDataFromStateData,
    WinVerifyTrust,
};

use super::HostError;

const PUBLISHER: &str = "Spotify AB";

pub fn verify(file: &Path) -> Result<(), HostError> {
    if publisher(file).as_deref() == Some(PUBLISHER) {
        Ok(())
    } else {
        Err(HostError::Untrusted)
    }
}

fn publisher(file: &Path) -> Option<String> {
    let path: Vec<u16> = file
        .as_os_str()
        .encode_wide()
        .chain(iter::once(0))
        .collect();
    let mut subject = WINTRUST_FILE_INFO {
        cbStruct: size_of_u32::<WINTRUST_FILE_INFO>(),
        pcwszFilePath: path.as_ptr(),
        hFile: ptr::null_mut(),
        pgKnownSubject: ptr::null_mut(),
    };
    let mut request: WINTRUST_DATA = unsafe { mem::zeroed() };
    request.cbStruct = size_of_u32::<WINTRUST_DATA>();
    request.dwUIChoice = WTD_UI_NONE;
    request.fdwRevocationChecks = WTD_REVOKE_NONE;
    request.dwUnionChoice = WTD_CHOICE_FILE;
    request.Anonymous.pFile = &raw mut subject;
    request.dwStateAction = WTD_STATEACTION_VERIFY;
    let trusted = submit(&mut request);
    let name = trusted.then(|| signer(&request)).flatten();
    request.dwStateAction = WTD_STATEACTION_CLOSE;
    submit(&mut request);
    name
}

fn submit(request: &mut WINTRUST_DATA) -> bool {
    let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    unsafe {
        WinVerifyTrust(
            INVALID_HANDLE_VALUE,
            &raw mut action,
            ptr::from_mut(request).cast(),
        ) == 0
    }
}

fn signer(request: &WINTRUST_DATA) -> Option<String> {
    let certificate = unsafe {
        let provider = WTHelperProvDataFromStateData(request.hWVTStateData);
        if provider.is_null() {
            return None;
        }
        let signer = WTHelperGetProvSignerFromChain(provider, 0, 0, 0);
        if signer.is_null() {
            return None;
        }
        WTHelperGetProvCertFromChain(signer, 0).as_ref()?.pCert
    };
    let mut name = [0_u16; 256];
    let length = unsafe {
        CertGetNameStringW(
            certificate,
            CERT_NAME_SIMPLE_DISPLAY_TYPE,
            0,
            ptr::null(),
            name.as_mut_ptr(),
            256,
        )
    };
    let end = usize::try_from(length).ok()?.checked_sub(1)?;
    Some(String::from_utf16_lossy(name.get(..end)?))
}

fn size_of_u32<T>() -> u32 {
    u32::try_from(size_of::<T>()).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_from_someone_else_is_refused() -> Result<(), std::io::Error> {
        let own = std::env::current_exe()?;
        assert!(matches!(verify(&own), Err(HostError::Untrusted)));
        Ok(())
    }
}
