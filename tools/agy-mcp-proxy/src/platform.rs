use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
};
use windows::{
    core::{PCWSTR, PWSTR},
    Win32::{
        Foundation::{CloseHandle, LocalFree, HANDLE, HLOCAL},
        Security::{
            Authorization::{
                ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
            },
            Cryptography::{
                CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
            },
            GetTokenInformation, TokenUser, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_QUERY,
            TOKEN_USER,
        },
        System::Threading::{GetCurrentProcess, OpenProcessToken},
    },
};
pub fn sid() -> Result<String, String> {
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token)
            .map_err(|_| "IDENTITY_UNAVAILABLE")?;
        let result = (|| {
            let mut needed = 0;
            let _ = GetTokenInformation(token, TokenUser, None, 0, &mut needed);
            if needed == 0 || needed > 65536 {
                return Err("IDENTITY_UNAVAILABLE".into());
            }
            let mut buffer = vec![0usize; (needed as usize + 7) / 8];
            GetTokenInformation(
                token,
                TokenUser,
                Some(buffer.as_mut_ptr().cast()),
                needed,
                &mut needed,
            )
            .map_err(|_| "IDENTITY_UNAVAILABLE")?;
            let user = &*buffer.as_ptr().cast::<TOKEN_USER>();
            let mut text = PWSTR::null();
            ConvertSidToStringSidW(user.User.Sid, &mut text).map_err(|_| "IDENTITY_UNAVAILABLE")?;
            let result = text.to_string().map_err(|_| "IDENTITY_UNAVAILABLE".into());
            let _ = LocalFree(Some(HLOCAL(text.0.cast())));
            result
        })();
        let _ = CloseHandle(token);
        result
    }
}
pub fn root() -> Result<PathBuf, String> {
    Ok(PathBuf::from("D:/apps/AgbrioData")
        .join(sid()?)
        .join("mcp-proxy"))
}
pub fn pipe() -> Result<String, String> {
    Ok(format!(
        r"\\.\pipe\agbrio-agy-oauth-v1-{:x}",
        Sha256::digest(sid()?.as_bytes())
    ))
}
pub fn protect(bytes: &[u8], decrypt: bool) -> Result<Vec<u8>, String> {
    unsafe {
        let input = CRYPT_INTEGER_BLOB {
            cbData: bytes.len().try_into().map_err(|_| "SECRET_TOO_LARGE")?,
            pbData: bytes.as_ptr() as *mut u8,
        };
        let mut output = CRYPT_INTEGER_BLOB::default();
        if decrypt {
            CryptUnprotectData(
                &input,
                None,
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        } else {
            CryptProtectData(
                &input,
                PCWSTR::null(),
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        }
        .map_err(|_| "SECRET_STORE_UNAVAILABLE")?;
        let result = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(output.pbData.cast())));
        Ok(result)
    }
}
pub fn read(path: &Path) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let mut bytes = Vec::new();
    fs::File::open(path)
        .map_err(|_| "STORE_UNAVAILABLE")?
        .take(1048577)
        .read_to_end(&mut bytes)
        .map_err(|_| "STORE_UNAVAILABLE")?;
    if bytes.len() > 1048576 {
        return Err("STORE_TOO_LARGE".into());
    }
    Ok(bytes)
}
pub fn save(path: &Path, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    let pending = path.with_extension("pending");
    let mut file = fs::File::create(&pending).map_err(|_| "STORE_UNAVAILABLE")?;
    file.write_all(bytes)
        .and_then(|_| file.sync_all())
        .map_err(|_| "STORE_UNAVAILABLE")?;
    drop(file);
    fs::rename(pending, path).map_err(|_| "STORE_UNAVAILABLE".into())
}
pub fn listener(first: bool) -> Result<tokio::net::windows::named_pipe::NamedPipeServer, String> {
    unsafe {
        let descriptor_text: Vec<u16> = format!("D:P(A;;GA;;;{})", sid()?)
            .encode_utf16()
            .chain(Some(0))
            .collect();
        let mut descriptor = PSECURITY_DESCRIPTOR::default();
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            PCWSTR(descriptor_text.as_ptr()),
            1,
            &mut descriptor,
            None,
        )
        .map_err(|_| "PIPE_SECURITY_UNAVAILABLE")?;
        let mut attributes = SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: descriptor.0,
            bInheritHandle: false.into(),
        };
        let result = tokio::net::windows::named_pipe::ServerOptions::new()
            .first_pipe_instance(first)
            .reject_remote_clients(true)
            .max_instances(32)
            .create_with_security_attributes_raw(
                pipe()?,
                (&mut attributes as *mut SECURITY_ATTRIBUTES).cast(),
            );
        let _ = LocalFree(Some(HLOCAL(descriptor.0)));
        result.map_err(|_| "PROXY_ALREADY_RUNNING_OR_PIPE_UNAVAILABLE".into())
    }
}
