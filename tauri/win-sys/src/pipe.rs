use std::ffi::c_void;
use std::io;
use std::mem::size_of;
use std::ptr::null_mut;

use tokio::net::windows::named_pipe::{NamedPipeServer, ServerOptions};
use windows_sys::Win32::Foundation::{CloseHandle, ERROR_PIPE_BUSY, HANDLE, LocalFree};
use windows_sys::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows_sys::Win32::Security::{
    GetTokenInformation, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER, TokenUser,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

use crate::sddl::{is_sid, owner_only_sddl};

pub const ELO_PIPE: &str = r"\\.\pipe\kiwibridge-elo";
pub const ELO_INSTANCES: usize = 2;

#[derive(Debug)]
pub enum PipeError {
    Taken,
    NoUser(io::Error),
    Failed(io::Error),
}

struct Token(HANDLE);

impl Drop for Token {
    fn drop(&mut self) {
        // SAFETY: the handle came from OpenProcessToken and is closed only here, once.
        unsafe { CloseHandle(self.0) };
    }
}

pub(crate) struct Local(pub(crate) *mut c_void);

impl Drop for Local {
    fn drop(&mut self) {
        // SAFETY: the pointer was allocated by a Windows function that says to free it with LocalFree, and it is freed only here, once.
        unsafe { LocalFree(self.0) };
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

pub(crate) fn read_wide(text: *const u16) -> String {
    let mut units = Vec::new();
    let mut at = text;
    loop {
        // SAFETY: `at` walks a string that Windows ended with a zero, and the loop stops at that zero.
        let unit = unsafe { at.read() };
        if unit == 0 {
            break;
        }
        units.push(unit);
        // SAFETY: `unit` was not the ending zero, so the next unit is still inside the same string.
        at = unsafe { at.add(1) };
    }
    String::from_utf16_lossy(&units)
}

fn process_token() -> io::Result<Token> {
    // SAFETY: GetCurrentProcess only returns a pseudo-handle for this process, which needs no closing.
    let process = unsafe { GetCurrentProcess() };
    let mut handle: HANDLE = null_mut();
    // SAFETY: `process` is this process and `handle` is a valid place for the token.
    let ok = unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut handle) };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(Token(handle))
}

pub fn current_user_sid() -> io::Result<String> {
    let token = process_token()?;
    let mut needed = 0u32;
    // SAFETY: a null buffer with length zero only asks how many bytes the answer needs.
    unsafe { GetTokenInformation(token.0, TokenUser, null_mut(), 0, &mut needed) };
    if needed == 0 {
        return Err(io::Error::last_os_error());
    }
    let mut buffer = vec![0u64; (needed as usize).div_ceil(size_of::<u64>())];
    let length = u32::try_from(buffer.len() * size_of::<u64>()).map_err(io::Error::other)?;
    // SAFETY: `buffer` is at least `needed` bytes, aligned to 8, and `length` is its real size.
    let ok = unsafe {
        GetTokenInformation(
            token.0,
            TokenUser,
            buffer.as_mut_ptr().cast(),
            length,
            &mut needed,
        )
    };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    let user = buffer.as_ptr().cast::<TOKEN_USER>();
    // SAFETY: GetTokenInformation filled `buffer` with a TOKEN_USER, and the buffer is aligned for it.
    let sid = unsafe { (*user).User.Sid };
    let mut text: *mut u16 = null_mut();
    // SAFETY: `sid` points into `buffer`, still alive, and `text` is a valid place for the string pointer.
    let ok = unsafe { ConvertSidToStringSidW(sid, &mut text) };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    let text = Local(text.cast());
    let sid = read_wide(text.0.cast());
    if is_sid(&sid) {
        Ok(sid)
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "SID fora do formato",
        ))
    }
}

pub(crate) fn descriptor(sddl: &str) -> io::Result<Local> {
    let text = wide(sddl);
    let mut descriptor: *mut c_void = null_mut();
    // SAFETY: `text` ends with a zero and lives through the call, and `descriptor` is a valid place for the result.
    let ok = unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            text.as_ptr(),
            SDDL_REVISION_1,
            &mut descriptor,
            null_mut(),
        )
    };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(Local(descriptor))
}

fn is_busy(error: &io::Error) -> bool {
    error
        .raw_os_error()
        .and_then(|code| u32::try_from(code).ok())
        == Some(ERROR_PIPE_BUSY)
}

pub fn create_owner_only_pipe(name: &str) -> Result<NamedPipeServer, PipeError> {
    create_instance(name, true)
}

pub fn add_owner_only_instance(name: &str) -> Result<NamedPipeServer, PipeError> {
    create_instance(name, false)
}

fn create_instance(name: &str, first: bool) -> Result<NamedPipeServer, PipeError> {
    let sid = current_user_sid().map_err(PipeError::NoUser)?;
    let sddl = owner_only_sddl(&sid)
        .ok_or_else(|| PipeError::NoUser(io::Error::from(io::ErrorKind::InvalidData)))?;
    let descriptor = descriptor(&sddl).map_err(PipeError::Failed)?;
    let mut attributes = SECURITY_ATTRIBUTES {
        nLength: u32::try_from(size_of::<SECURITY_ATTRIBUTES>())
            .map_err(|e| PipeError::Failed(io::Error::other(e)))?,
        lpSecurityDescriptor: descriptor.0,
        bInheritHandle: 0,
    };
    let mut options = ServerOptions::new();
    options
        .first_pipe_instance(first)
        .reject_remote_clients(true)
        .max_instances(ELO_INSTANCES);
    // SAFETY: `attributes` is a valid SECURITY_ATTRIBUTES whose descriptor stays alive until the call returns.
    let created =
        unsafe { options.create_with_security_attributes_raw(name, (&raw mut attributes).cast()) };
    created.map_err(|error| {
        if error.kind() == io::ErrorKind::PermissionDenied || is_busy(&error) {
            PipeError::Taken
        } else {
            PipeError::Failed(error)
        }
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use std::os::windows::io::AsRawHandle;

    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeClient};
    use windows_sys::Win32::Security::Authorization::{
        ConvertSecurityDescriptorToStringSecurityDescriptorW, GetSecurityInfo, SE_KERNEL_OBJECT,
    };
    use windows_sys::Win32::Security::{DACL_SECURITY_INFORMATION, OWNER_SECURITY_INFORMATION};

    use super::*;

    fn test_pipe(tag: &str) -> String {
        format!(r"\\.\pipe\kiwibridge-elo-test-{tag}-{}", std::process::id())
    }

    fn sddl_of(server: &NamedPipeServer) -> String {
        let mut descriptor: *mut c_void = null_mut();
        let info = OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION;
        // SAFETY: the handle belongs to `server`, alive here, and only `descriptor` is asked for.
        let error = unsafe {
            GetSecurityInfo(
                server.as_raw_handle(),
                SE_KERNEL_OBJECT,
                info,
                null_mut(),
                null_mut(),
                null_mut(),
                null_mut(),
                &mut descriptor,
            )
        };
        assert_eq!(error, 0);
        let descriptor = Local(descriptor);
        let mut text: *mut u16 = null_mut();
        // SAFETY: `descriptor` came from GetSecurityInfo and `text` is a valid place for the string pointer.
        let ok = unsafe {
            ConvertSecurityDescriptorToStringSecurityDescriptorW(
                descriptor.0,
                SDDL_REVISION_1,
                info,
                &mut text,
                null_mut(),
            )
        };
        assert_ne!(ok, 0);
        let text = Local(text.cast());
        read_wide(text.0.cast())
    }

    pub(crate) fn shown_sid(sid: &str) -> String {
        let descriptor = descriptor(&format!("O:{sid}")).unwrap();
        let mut text: *mut u16 = null_mut();
        // SAFETY: `descriptor` came from ConvertStringSecurityDescriptorToSecurityDescriptorW and `text` is a valid place for the string pointer.
        let ok = unsafe {
            ConvertSecurityDescriptorToStringSecurityDescriptorW(
                descriptor.0,
                SDDL_REVISION_1,
                OWNER_SECURITY_INFORMATION,
                &mut text,
                null_mut(),
            )
        };
        assert_ne!(ok, 0);
        let text = Local(text.cast());
        read_wide(text.0.cast()).trim_start_matches("O:").to_owned()
    }

    #[test]
    fn the_user_sid_is_read_from_the_process() {
        let sid = current_user_sid().unwrap();
        assert!(is_sid(&sid), "{sid}");
    }

    #[tokio::test]
    async fn the_pipe_belongs_to_the_user_and_lets_only_the_user_in() {
        let sid = current_user_sid().unwrap();
        let shown = shown_sid(&sid);
        let server = create_owner_only_pipe(&test_pipe("acl")).unwrap();
        assert_eq!(sddl_of(&server), format!("O:{shown}D:P(A;;FA;;;{shown})"));
    }

    #[tokio::test]
    async fn a_second_server_on_the_same_name_is_refused() {
        let name = test_pipe("taken");
        let _first = create_owner_only_pipe(&name).unwrap();
        assert!(matches!(
            create_owner_only_pipe(&name),
            Err(PipeError::Taken)
        ));
    }

    #[tokio::test]
    async fn the_user_connects_and_lines_go_both_ways_on_one_instance() {
        let name = test_pipe("lines");
        let mut server = create_owner_only_pipe(&name).unwrap();
        for round in 0..3 {
            let (connected, client) = tokio::join!(server.connect(), open_when_listening(&name));
            connected.unwrap();
            let mut client = client;
            client
                .write_all(format!("mac {round}\n").as_bytes())
                .await
                .unwrap();
            let mut line = String::new();
            BufReader::new(&mut server)
                .read_line(&mut line)
                .await
                .unwrap();
            assert_eq!(line, format!("mac {round}\n"));
            server.write_all(b"windows\n").await.unwrap();
            let mut answer = String::new();
            BufReader::new(&mut client)
                .read_line(&mut answer)
                .await
                .unwrap();
            assert_eq!(answer, "windows\n");
            drop(client);
            server.disconnect().unwrap();
        }
    }

    async fn open_when_listening(name: &str) -> NamedPipeClient {
        for _ in 0..100 {
            match ClientOptions::new().open(name) {
                Ok(client) => return client,
                Err(error) if is_busy(&error) => {
                    tokio::time::sleep(std::time::Duration::from_millis(10)).await;
                }
                Err(error) => panic!("{error}"),
            }
        }
        panic!("the pipe never listened again")
    }

    #[tokio::test]
    async fn the_bridge_adds_one_more_instance_with_the_same_lock_and_no_third() {
        let name = test_pipe("two");
        let first = create_owner_only_pipe(&name).unwrap();
        let second = add_owner_only_instance(&name).unwrap();
        assert_eq!(sddl_of(&second), sddl_of(&first));
        assert!(matches!(
            add_owner_only_instance(&name),
            Err(PipeError::Taken)
        ));
        let _one = ClientOptions::new().open(&name).unwrap();
        let _two = ClientOptions::new().open(&name).unwrap();
        first.connect().await.unwrap();
        second.connect().await.unwrap();
        assert!(ClientOptions::new().open(&name).is_err());
    }

    #[tokio::test]
    async fn while_a_client_is_on_the_pipe_a_second_one_waits() {
        let name = test_pipe("busy");
        let server = create_owner_only_pipe(&name).unwrap();
        let _first = ClientOptions::new().open(&name).unwrap();
        server.connect().await.unwrap();
        assert!(ClientOptions::new().open(&name).is_err());
    }
}
