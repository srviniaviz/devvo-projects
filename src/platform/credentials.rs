//! Segredos no Gerenciador de Credenciais do Windows (protegidos pela conta do
//! usuário), em vez de texto puro no config.json.

#[cfg(windows)]
mod imp {
    use windows::Win32::Security::Credentials::{
        CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree, CredReadW, CredWriteW,
    };
    use windows::core::{HSTRING, PWSTR};

    pub fn read(target: &str) -> Option<String> {
        let mut cred: *mut CREDENTIALW = std::ptr::null_mut();
        // SAFETY: `cred` recebe um buffer do sistema, liberado com CredFree logo abaixo.
        unsafe {
            CredReadW(&HSTRING::from(target), CRED_TYPE_GENERIC, None, &mut cred).ok()?;
            let c = &*cred;
            let blob = std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize);
            let value = String::from_utf8(blob.to_vec()).ok();
            CredFree(cred as *const _);
            value.filter(|v| !v.is_empty())
        }
    }

    pub fn write(target: &str, secret: &str) -> Result<(), String> {
        let mut name: Vec<u16> = target.encode_utf16().chain([0]).collect();
        let mut user: Vec<u16> = "devvo".encode_utf16().chain([0]).collect();
        let mut blob = secret.as_bytes().to_vec();
        let cred = CREDENTIALW {
            Type: CRED_TYPE_GENERIC,
            TargetName: PWSTR(name.as_mut_ptr()),
            UserName: PWSTR(user.as_mut_ptr()),
            CredentialBlobSize: blob.len() as u32,
            CredentialBlob: blob.as_mut_ptr(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            ..Default::default()
        };
        // SAFETY: todos os ponteiros apontam para buffers vivos até o fim da chamada.
        unsafe { CredWriteW(&cred, 0) }.map_err(|e| format!("não foi possível guardar o token: {e}"))
    }

    pub fn delete(target: &str) {
        // SAFETY: só passa o nome; não existir não é erro para nós.
        let _ = unsafe { CredDeleteW(&HSTRING::from(target), CRED_TYPE_GENERIC, None) };
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn read(_: &str) -> Option<String> {
        None
    }
    pub fn write(_: &str, _: &str) -> Result<(), String> {
        Err("sem cofre de credenciais nesta plataforma".into())
    }
    pub fn delete(_: &str) {}
}

pub use imp::{delete, read, write};
