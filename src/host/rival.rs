use std::ptr;

use windows::Management::Deployment::PackageManager;
use windows_core::{HSTRING, w};
use windows_sys::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, ERROR_SUCCESS};
use windows_sys::Win32::Storage::Packaging::Appx::GetPackagesByPackageFamily;

use super::HostError;

const FAMILY: windows_core::PCWSTR = w!("SpotifyAB.SpotifyMusic_zpdnekdrzrea0");

pub fn is_installed() -> bool {
    !packages().is_empty()
}

pub fn remove() -> Result<(), HostError> {
    let manager = PackageManager::new().map_err(refused)?;
    for package in packages() {
        manager
            .RemovePackageAsync(&package)
            .and_then(|removal| removal.join())
            .map_err(refused)?;
    }
    if is_installed() {
        Err(HostError::Rival)
    } else {
        Ok(())
    }
}

fn packages() -> Vec<HSTRING> {
    let (mut count, mut length) = (0, 0);
    let outcome = unsafe {
        GetPackagesByPackageFamily(
            FAMILY.0,
            &raw mut count,
            ptr::null_mut(),
            &raw mut length,
            ptr::null_mut(),
        )
    };
    if outcome != ERROR_INSUFFICIENT_BUFFER {
        return Vec::new();
    }
    let mut names = vec![ptr::null_mut(); count as usize];
    let mut text = vec![0_u16; length as usize];
    let outcome = unsafe {
        GetPackagesByPackageFamily(
            FAMILY.0,
            &raw mut count,
            names.as_mut_ptr(),
            &raw mut length,
            text.as_mut_ptr(),
        )
    };
    if outcome != ERROR_SUCCESS {
        return Vec::new();
    }
    text.split(|&unit| unit == 0)
        .filter(|name| !name.is_empty())
        .map(HSTRING::from_wide)
        .collect()
}

fn refused(_: windows_core::Error) -> HostError {
    HostError::Rival
}
