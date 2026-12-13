//! Emuladores Android (AVDs do Android Studio): listar, iniciar, parar,
//! criar, editar e apagar, usando `emulator`, `adb` e `avdmanager` do SDK.

use std::path::{Path, PathBuf};

use crate::platform::process;

/// Pasta do Android SDK.
pub fn sdk_root() -> Option<PathBuf> {
    ["ANDROID_HOME", "ANDROID_SDK_ROOT"]
        .iter()
        .filter_map(std::env::var_os)
        .map(PathBuf::from)
        .chain(dirs::data_local_dir().map(|d| d.join("Android").join("Sdk")))
        .find(|p| p.is_dir())
}

/// Pasta onde ficam os AVDs (`~/.android/avd`).
pub fn avd_home() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("ANDROID_AVD_HOME") {
        return Some(PathBuf::from(p));
    }
    if let Some(p) = std::env::var_os("ANDROID_USER_HOME") {
        return Some(PathBuf::from(p).join("avd"));
    }
    Some(dirs::home_dir()?.join(".android").join("avd"))
}

fn tool(sdk: &Path, rel: &[&str]) -> Option<PathBuf> {
    let p = rel.iter().fold(sdk.to_path_buf(), |p, r| p.join(r));
    p.is_file().then_some(p)
}

pub fn emulator_exe(sdk: &Path) -> Option<PathBuf> {
    tool(sdk, &["emulator", "emulator.exe"])
}

pub fn adb_exe(sdk: &Path) -> Option<PathBuf> {
    tool(sdk, &["platform-tools", "adb.exe"]).or_else(|| process::resolve("adb"))
}

/// `avdmanager` de qualquer pacote de cmdline-tools (latest primeiro).
pub fn avdmanager(sdk: &Path) -> Option<PathBuf> {
    let base = sdk.join("cmdline-tools");
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(&base).ok()?.flatten().map(|e| e.path()).collect();
    dirs.sort_by_key(|d| d.file_name().is_none_or(|n| n != "latest"));
    dirs.into_iter().map(|d| d.join("bin").join("avdmanager.bat")).find(|p| p.is_file())
}

/// Arquivo `chave=valor` preservando ordem e linhas desconhecidas.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ini {
    pub entries: Vec<(String, String)>,
}

impl Ini {
    pub fn parse(s: &str) -> Self {
        let entries = s
            .lines()
            .filter_map(|l| l.split_once('='))
            .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
            .collect();
        Self { entries }
    }
    pub fn get(&self, k: &str) -> Option<&str> {
        self.entries.iter().find(|(x, _)| x == k).map(|(_, v)| v.as_str())
    }
    pub fn set(&mut self, k: &str, v: &str) {
        match self.entries.iter_mut().find(|(x, _)| x == k) {
            Some(e) => e.1 = v.to_string(),
            None => self.entries.push((k.to_string(), v.to_string())),
        }
    }
    pub fn render(&self) -> String {
        self.entries.iter().map(|(k, v)| format!("{k}={v}\n")).collect()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Avd {
    pub name: String,
    pub dir: PathBuf,
    pub config: Ini,
    /// Serial do adb quando está rodando (`emulator-5554`).
    pub serial: Option<String>,
}

impl Avd {
    pub fn get(&self, k: &str) -> &str {
        self.config.get(k).unwrap_or("")
    }
    pub fn running(&self) -> bool {
        self.serial.is_some()
    }
    /// "Android 16 (API 36.1)" a partir de image.sysdir / target.
    pub fn api(&self) -> String {
        let sys = self.get("image.sysdir.1").replace('/', "\\");
        let api = sys.split('\\').find_map(|p| p.strip_prefix("android-")).unwrap_or("?");
        format!("API {api}")
    }
    pub fn device(&self) -> String {
        let n = self.get("hw.device.name");
        if n.is_empty() { "personalizado".into() } else { n.replace('_', " ") }
    }
    pub fn resolution(&self) -> String {
        format!("{}×{}", self.get("hw.lcd.width"), self.get("hw.lcd.height"))
    }
    pub fn settings(&self) -> AvdSettings {
        AvdSettings {
            ram_mb: mb(self.get("hw.ramSize")).unwrap_or(2048),
            cores: self.get("hw.cpu.ncore").parse().unwrap_or(2),
            storage_mb: mb(self.get("disk.dataPartition.size")).unwrap_or(6144),
            keyboard: self.get("hw.keyboard") == "yes",
            frame: self.get("showDeviceFrame") != "no",
            gpu: if self.get("hw.gpu.mode").is_empty() { "auto".into() } else { self.get("hw.gpu.mode").into() },
            landscape: self.get("hw.initialOrientation") == "landscape",
        }
    }
}

/// O que dá para editar num AVD pelo app.
#[derive(Clone, Debug, PartialEq)]
pub struct AvdSettings {
    pub ram_mb: u32,
    pub cores: u32,
    pub storage_mb: u32,
    pub keyboard: bool,
    pub frame: bool,
    pub gpu: String,
    pub landscape: bool,
}

impl AvdSettings {
    pub fn apply(&self, ini: &mut Ini) {
        let yn = |b: bool| if b { "yes" } else { "no" };
        ini.set("hw.ramSize", &format!("{}M", self.ram_mb));
        ini.set("hw.cpu.ncore", &self.cores.to_string());
        ini.set("disk.dataPartition.size", &format!("{}M", self.storage_mb));
        ini.set("hw.keyboard", yn(self.keyboard));
        ini.set("showDeviceFrame", yn(self.frame));
        ini.set("hw.gpu.mode", &self.gpu);
        ini.set("hw.gpu.enabled", yn(self.gpu != "off"));
        ini.set("hw.initialOrientation", if self.landscape { "landscape" } else { "portrait" });
    }
}

/// "2G", "2048M", "1536", "512MB" → MB.
pub fn mb(s: &str) -> Option<u32> {
    let s = s.trim().to_uppercase();
    let s = s.trim_end_matches('B');
    let (n, mult) = match s.chars().last()? {
        'G' => (&s[..s.len() - 1], 1024.0),
        'M' => (&s[..s.len() - 1], 1.0),
        'K' => (&s[..s.len() - 1], 1.0 / 1024.0),
        _ => (s, 1.0),
    };
    n.trim().parse::<f64>().ok().map(|v| (v * mult) as u32)
}

pub fn list_avds(home: &Path) -> Vec<Avd> {
    let mut v: Vec<Avd> = std::fs::read_dir(home)
        .map(|rd| rd.flatten().map(|e| e.path()).collect::<Vec<_>>())
        .unwrap_or_default()
        .into_iter()
        .filter(|p| p.extension().is_some_and(|e| e == "ini"))
        .filter_map(|ini| {
            let name = ini.file_stem()?.to_string_lossy().into_owned();
            let meta = Ini::parse(&std::fs::read_to_string(&ini).ok()?);
            let dir = meta
                .get("path")
                .map(PathBuf::from)
                .filter(|d| d.is_dir())
                .unwrap_or_else(|| home.join(format!("{name}.avd")));
            let config = Ini::parse(&std::fs::read_to_string(dir.join("config.ini")).unwrap_or_default());
            Some(Avd { name, dir, config, serial: None })
        })
        .collect();
    v.sort_by_key(|a| a.name.to_lowercase());
    v
}

/// Seriais de emuladores conectados no adb.
pub fn parse_adb_devices(out: &str) -> Vec<String> {
    out.lines()
        .skip_while(|l| !l.starts_with("List of devices"))
        .skip(1)
        .filter_map(|l| {
            let mut it = l.split_whitespace();
            let serial = it.next()?;
            (serial.starts_with("emulator-") && it.next() == Some("device")).then(|| serial.to_string())
        })
        .collect()
}

#[derive(Clone, Debug, Default)]
pub struct State {
    pub sdk: Option<PathBuf>,
    pub avds: Vec<Avd>,
    pub images: Vec<SystemImage>,
}

/// Lê AVDs e marca os que estão rodando (perguntando o nome a cada emulador).
pub fn state() -> Result<State, String> {
    let sdk = sdk_root().ok_or("Android SDK não encontrado (defina ANDROID_HOME)")?;
    let home = avd_home().ok_or("pasta de AVDs não encontrada")?;
    let mut avds = list_avds(&home);
    if let Some(adb) = adb_exe(&sdk) {
        let out = process::run_capture(&adb, &["devices".into()], None, &sdk).unwrap_or_default();
        for serial in parse_adb_devices(&out) {
            let args: Vec<String> = ["-s", &serial, "emu", "avd", "name"].iter().map(|s| s.to_string()).collect();
            if let Ok(name) = process::run_capture(&adb, &args, None, &sdk) {
                let name = name.lines().next().unwrap_or("").trim().to_string();
                if let Some(a) = avds.iter_mut().find(|a| a.name == name) {
                    a.serial = Some(serial);
                }
            }
        }
    }
    Ok(State { images: system_images(&sdk), sdk: Some(sdk), avds })
}

#[derive(Clone, Debug, PartialEq)]
pub struct SystemImage {
    /// `system-images;android-36;google_apis;x86_64`
    pub package: String,
    pub api: String,
    pub tag: String,
    pub abi: String,
}

impl SystemImage {
    pub fn label(&self) -> String {
        let tag = match self.tag.as_str() {
            "google_apis_playstore" => "Google Play",
            "google_apis" => "Google APIs",
            "default" => "AOSP",
            t => t,
        };
        format!("API {} · {tag} · {}", self.api, self.abi)
    }
}

pub fn system_images(sdk: &Path) -> Vec<SystemImage> {
    let mut v = vec![];
    let ls = |p: &Path| -> Vec<PathBuf> {
        std::fs::read_dir(p).map(|r| r.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect()).unwrap_or_default()
    };
    let name = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    for api in ls(&sdk.join("system-images")) {
        for tag in ls(&api) {
            for abi in ls(&tag) {
                let (a, t, b) = (name(&api), name(&tag), name(&abi));
                v.push(SystemImage {
                    package: format!("system-images;{a};{t};{b}"),
                    api: a.trim_start_matches("android-").to_string(),
                    tag: t,
                    abi: b,
                });
            }
        }
    }
    // mais novos primeiro
    v.sort_by(|a, b| version_key(&b.api).partial_cmp(&version_key(&a.api)).unwrap().then(a.tag.cmp(&b.tag)));
    v
}

fn version_key(api: &str) -> f64 {
    api.parse().unwrap_or(0.0)
}

#[derive(Clone, Debug, PartialEq)]
pub struct DeviceProfile {
    pub id: String,
    pub name: String,
    pub oem: String,
}

/// Saída de `avdmanager list device`.
pub fn parse_devices(out: &str) -> Vec<DeviceProfile> {
    let mut v = vec![];
    let mut cur: Option<DeviceProfile> = None;
    for l in out.lines() {
        let t = l.trim();
        if let Some(rest) = t.strip_prefix("id:") {
            if let Some(d) = cur.take() {
                v.push(d);
            }
            let id = rest.split('"').nth(1).unwrap_or("").to_string();
            cur = Some(DeviceProfile { id, name: String::new(), oem: String::new() });
        } else if let (Some(d), Some(n)) = (cur.as_mut(), t.strip_prefix("Name:")) {
            d.name = n.trim().to_string();
        } else if let (Some(d), Some(n)) = (cur.as_mut(), t.strip_prefix("OEM :")) {
            d.oem = n.trim().to_string();
        }
    }
    v.extend(cur);
    v.retain(|d| !d.id.is_empty());
    v
}

pub fn device_profiles() -> Result<Vec<DeviceProfile>, String> {
    let sdk = sdk_root().ok_or("Android SDK não encontrado")?;
    let am = avdmanager(&sdk).ok_or("avdmanager não encontrado (instale o Android SDK Command-line Tools)")?;
    let out = process::run_capture(&am, &["list".into(), "device".into()], None, &sdk)?;
    Ok(parse_devices(&out))
}

/// Nome válido de AVD: letras, números, `_`, `.`, `-`.
pub fn valid_name(n: &str) -> bool {
    !n.is_empty() && n.chars().all(|c| c.is_ascii_alphanumeric() || "_.-".contains(c))
}

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Start { name: String, cold: bool, wipe: bool },
    Stop { serial: String },
    Create { name: String, package: String, device: String, settings: AvdSettings },
    Save { dir: PathBuf, settings: AvdSettings },
    Delete { name: String },
}

impl Action {
    pub fn label(&self) -> String {
        match self {
            Action::Start { name, .. } => format!("iniciando {name}"),
            Action::Stop { .. } => "desligando emulador".into(),
            Action::Create { name, .. } => format!("criando {name}"),
            Action::Save { .. } => "salvando configuração".into(),
            Action::Delete { name } => format!("apagando {name}"),
        }
    }

    pub fn run(&self) -> Result<String, String> {
        let sdk = sdk_root().ok_or("Android SDK não encontrado")?;
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        match self {
            Action::Start { name, cold, wipe } => {
                let exe = emulator_exe(&sdk).ok_or("emulador não instalado no SDK")?;
                let mut c = std::process::Command::new(exe);
                c.args(["-avd", name]);
                if *cold {
                    c.arg("-no-snapshot-load");
                }
                if *wipe {
                    c.arg("-wipe-data");
                }
                c.current_dir(&sdk);
                process::no_window(&mut c);
                process::spawn(c)?;
                Ok(format!("{name} iniciando"))
            }
            Action::Stop { serial } => {
                let adb = adb_exe(&sdk).ok_or("adb não encontrado")?;
                process::run_capture(&adb, &s(&["-s", serial, "emu", "kill"]), None, &sdk)
            }
            Action::Create { name, package, device, settings } => {
                if !valid_name(name) {
                    return Err("nome inválido: use letras, números, _ . -".into());
                }
                let am = avdmanager(&sdk).ok_or("avdmanager não encontrado")?;
                let mut args = s(&["create", "avd", "-n", name, "-k", package]);
                if !device.is_empty() {
                    args.extend(s(&["-d", device]));
                }
                // "Do you wish to create a custom hardware profile?" → no
                process::run_capture(&am, &args, Some("no\n"), &sdk)?;
                // aplica RAM, núcleos etc. escolhidos no formulário
                let dir = avd_home().map(|h| h.join(format!("{name}.avd"))).filter(|d| d.is_dir());
                if let Some(dir) = dir {
                    Action::Save { dir, settings: settings.clone() }.run()?;
                }
                Ok(format!("{name} criado"))
            }
            Action::Save { dir, settings } => {
                let f = dir.join("config.ini");
                let mut ini = Ini::parse(&std::fs::read_to_string(&f).map_err(|e| e.to_string())?);
                settings.apply(&mut ini);
                std::fs::write(&f, ini.render()).map_err(|e| e.to_string())?;
                Ok("configuração salva (vale na próxima inicialização)".into())
            }
            Action::Delete { name } => {
                let am = avdmanager(&sdk).ok_or("avdmanager não encontrado")?;
                process::run_capture(&am, &s(&["delete", "avd", "-n", name]), None, &sdk)
                    .map(|_| format!("{name} apagado"))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ini_roundtrip_keeps_order_and_unknown_keys() {
        let mut ini = Ini::parse("a=1\nhw.ramSize=2G\nz = 3\n");
        assert_eq!(ini.get("z"), Some("3"));
        ini.set("hw.ramSize", "4096M");
        ini.set("novo", "x");
        assert_eq!(ini.render(), "a=1\nhw.ramSize=4096M\nz=3\nnovo=x\n");
    }

    #[test]
    fn sizes_in_mb() {
        assert_eq!(mb("2G"), Some(2048));
        assert_eq!(mb("1536M"), Some(1536));
        assert_eq!(mb("10G"), Some(10240));
        assert_eq!(mb("512MB"), Some(512));
        assert_eq!(mb(""), None);
    }

    #[test]
    fn settings_apply_back_to_config() {
        let mut ini = Ini::parse("hw.ramSize=2G\nhw.cpu.ncore=4\nhw.keyboard=no\n");
        let avd = Avd { name: "x".into(), dir: ".".into(), config: ini.clone(), serial: None };
        let mut st = avd.settings();
        assert_eq!((st.ram_mb, st.cores, st.keyboard), (2048, 4, false));
        st.ram_mb = 4096;
        st.keyboard = true;
        st.gpu = "host".into();
        st.apply(&mut ini);
        assert_eq!(ini.get("hw.ramSize"), Some("4096M"));
        assert_eq!(ini.get("hw.keyboard"), Some("yes"));
        assert_eq!(ini.get("hw.gpu.enabled"), Some("yes"));
    }

    #[test]
    fn lists_avds_from_folder() {
        let t = tempfile::tempdir().unwrap();
        let d = t.path().join("Pixel.avd");
        std::fs::create_dir(&d).unwrap();
        std::fs::write(t.path().join("Pixel.ini"), format!("path={}\ntarget=android-36\n", d.display())).unwrap();
        std::fs::write(d.join("config.ini"), "image.sysdir.1=system-images\\android-36.1\\google_apis\\x86_64\\\nhw.device.name=pixel_5\nhw.lcd.width=1080\nhw.lcd.height=2340\n").unwrap();
        let v = list_avds(t.path());
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].name, "Pixel");
        assert_eq!(v[0].api(), "API 36.1");
        assert_eq!(v[0].device(), "pixel 5");
        assert_eq!(v[0].resolution(), "1080×2340");
    }

    #[test]
    fn adb_devices_only_ready_emulators() {
        let out = "* daemon started\nList of devices attached\nemulator-5554\tdevice\nemulator-5556\toffline\nR58M\tdevice\n\n";
        assert_eq!(parse_adb_devices(out), ["emulator-5554"]);
    }

    #[test]
    fn parses_device_profiles() {
        let out = "Available devices definitions:\nid: 0 or \"pixel_5\"\n    Name: Pixel 5\n    OEM : Google\n---------\nid: 1 or \"tv\"\n    Name: TV\n    OEM : Google\n";
        let d = parse_devices(out);
        assert_eq!(d.len(), 2);
        assert_eq!(d[0], DeviceProfile { id: "pixel_5".into(), name: "Pixel 5".into(), oem: "Google".into() });
    }

    #[test]
    fn names() {
        assert!(valid_name("Meu_Android-2.0"));
        assert!(!valid_name("com espaço"));
        assert!(!valid_name(""));
    }
}
