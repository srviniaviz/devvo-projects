//! Notificações nativas do Windows (central de notificações). Clicar abre o
//! endereço no navegador, mesmo com o devvo fechado.

pub const APP_ID: &str = "devvo.app";

/// Escapa texto para XML.
pub fn escape(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '&' => "&amp;".into(),
            '<' => "&lt;".into(),
            '>' => "&gt;".into(),
            '"' => "&quot;".into(),
            '\'' => "&apos;".into(),
            c if c.is_control() => " ".into(),
            c => c.to_string(),
        })
        .collect()
}

pub fn toast_xml(title: &str, body: &str, url: &str) -> String {
    format!(
        r#"<toast activationType="protocol" launch="{u}"><visual><binding template="ToastGeneric"><text>{t}</text><text>{b}</text></binding></visual><actions><action content="Abrir" activationType="protocol" arguments="{u}"/></actions></toast>"#,
        u = escape(url),
        t = escape(title),
        b = escape(body),
    )
}

#[cfg(windows)]
mod imp {
    use std::sync::Once;

    use windows::Data::Xml::Dom::XmlDocument;
    use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RegSetKeyValueW};
    use windows::core::HSTRING;

    use super::{APP_ID, toast_xml};

    fn set(key: &str, name: &str, value: &str) {
        let data: Vec<u16> = value.encode_utf16().chain([0]).collect();
        // SAFETY: buffers vivos durante a chamada; tamanho em bytes inclui o zero final.
        let r = unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                &HSTRING::from(key),
                &HSTRING::from(name),
                REG_SZ.0,
                Some(data.as_ptr() as *const _),
                (data.len() * 2) as u32,
            )
        };
        debug_assert!(r == ERROR_SUCCESS, "registro: {r:?}");
    }

    /// Apps fora da Store precisam registrar nome e ícone do remetente
    /// (HKCU\Software\Classes\AppUserModelId\<id>), senão o Windows ignora o toast.
    fn register() {
        static ONCE: Once = Once::new();
        ONCE.call_once(|| {
            let key = format!(r"Software\Classes\AppUserModelId\{APP_ID}");
            set(&key, "DisplayName", "devvo");
            if let Some(dir) = dirs::data_local_dir().map(|d| d.join("devvo")) {
                let ico = dir.join("devvo.ico");
                let _ = std::fs::create_dir_all(&dir);
                let bytes = crate::platform::icon_art::ico_bytes(&[16, 32, 48, 64, 256]);
                if std::fs::write(&ico, bytes).is_ok() {
                    set(&key, "IconUri", &ico.to_string_lossy());
                }
            }
            set(&key, "IconBackgroundColor", "FF101010");
        });
    }

    pub fn show(title: &str, body: &str, url: &str) -> Result<(), String> {
        register();
        let go = || -> windows::core::Result<()> {
            let xml = XmlDocument::new()?;
            xml.LoadXml(&HSTRING::from(toast_xml(title, body, url)))?;
            let toast = ToastNotification::CreateToastNotification(&xml)?;
            ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(APP_ID))?.Show(&toast)
        };
        go().map_err(|e| format!("notificação do Windows falhou: {e}"))
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn show(_: &str, _: &str, _: &str) -> Result<(), String> {
        Ok(())
    }
}

pub use imp::show;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xml_is_escaped() {
        let x = toast_xml("o/r · <PR>", "Corrige \"login\" & senha", "https://github.com/o/r/pull/1?a=1&b=2");
        assert!(x.contains("&lt;PR&gt;"));
        assert!(x.contains("&quot;login&quot; &amp; senha"));
        assert!(x.contains(r#"launch="https://github.com/o/r/pull/1?a=1&amp;b=2""#));
        assert!(!x.contains("& "));
    }
}
