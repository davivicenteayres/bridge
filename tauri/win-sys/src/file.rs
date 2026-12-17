use std::io;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::ptr::null_mut;

use windows_sys::Win32::Security::Authorization::{SE_FILE_OBJECT, SetNamedSecurityInfoW};
use windows_sys::Win32::Security::{
    ACL, DACL_SECURITY_INFORMATION, GetSecurityDescriptorDacl, PROTECTED_DACL_SECURITY_INFORMATION,
};

use crate::pipe::{Local, current_user_sid, descriptor};
use crate::sddl::owner_only_sddl;

pub fn restrict_file_to_owner(path: &Path) -> io::Result<()> {
    let sid = current_user_sid()?;
    let sddl = owner_only_sddl(&sid).ok_or_else(|| io::Error::from(io::ErrorKind::InvalidData))?;
    let descriptor: Local = descriptor(&sddl)?;
    let mut present = 0;
    let mut defaulted = 0;
    let mut dacl: *mut ACL = null_mut();
    // SAFETY: `descriptor` came from ConvertStringSecurityDescriptorToSecurityDescriptorW and stays alive, and the three outputs are valid places.
    let ok =
        unsafe { GetSecurityDescriptorDacl(descriptor.0, &mut present, &mut dacl, &mut defaulted) };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    if present == 0 || dacl.is_null() {
        return Err(io::Error::from(io::ErrorKind::InvalidData));
    }
    let name: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let info = DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION;
    // SAFETY: `name` ends with a zero, and `dacl` points into `descriptor`, both alive through the call.
    let error = unsafe {
        SetNamedSecurityInfoW(
            name.as_ptr(),
            SE_FILE_OBJECT,
            info,
            null_mut(),
            null_mut(),
            dacl,
            null_mut(),
        )
    };
    if error != 0 {
        return Err(io::Error::from_raw_os_error(
            i32::try_from(error).map_err(io::Error::other)?,
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::ffi::c_void;
    use std::fs;

    use windows_sys::Win32::Security::Authorization::{
        ConvertSecurityDescriptorToStringSecurityDescriptorW, GetNamedSecurityInfoW,
        SDDL_REVISION_1,
    };

    use super::*;
    use crate::pipe::read_wide;

    fn dacl_of(path: &Path) -> String {
        let name: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        let mut found: *mut c_void = null_mut();
        // SAFETY: `name` ends with a zero and only the descriptor is asked for.
        let error = unsafe {
            GetNamedSecurityInfoW(
                name.as_ptr(),
                SE_FILE_OBJECT,
                DACL_SECURITY_INFORMATION,
                null_mut(),
                null_mut(),
                null_mut(),
                null_mut(),
                &mut found,
            )
        };
        assert_eq!(error, 0);
        let found = Local(found);
        let mut text: *mut u16 = null_mut();
        // SAFETY: `found` came from GetNamedSecurityInfoW and `text` is a valid place for the string pointer.
        let ok = unsafe {
            ConvertSecurityDescriptorToStringSecurityDescriptorW(
                found.0,
                SDDL_REVISION_1,
                DACL_SECURITY_INFORMATION,
                &mut text,
                null_mut(),
            )
        };
        assert_ne!(ok, 0);
        let text = Local(text.cast());
        read_wide(text.0.cast())
    }

    #[test]
    fn the_file_is_left_to_the_user_alone_with_nothing_inherited() {
        let folder = std::env::temp_dir().join(format!("kiwibridge-acl-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let file = folder.join("windows-parked.json");
        fs::write(&file, "{}").unwrap();
        restrict_file_to_owner(&file).unwrap();
        let dacl = dacl_of(&file);
        assert!(dacl.starts_with("D:P("), "{dacl}");
        assert_eq!(dacl.matches('(').count(), 1, "{dacl}");
        assert!(dacl.contains(";;;S-1-"), "{dacl}");
        assert_eq!(fs::read_to_string(&file).unwrap(), "{}");
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_missing_file_is_an_error() {
        let missing = std::env::temp_dir().join("kiwibridge-acl-missing-file.json");
        assert!(restrict_file_to_owner(&missing).is_err());
    }
}
