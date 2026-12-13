//! Uma sessão de shell rodando num pseudo-console (ConPTY), com o estado da
//! tela mantido pelo `vt100`. Uma thread lê a saída e acorda a UI.

use std::io::{Read, Write};
use std::num::NonZeroU16;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};

const SCROLLBACK: usize = 5000;
/// "Device Status Report": o ConPTY pergunta a posição do cursor ao iniciar
/// e fica esperando a resposta. Sem responder, o shell nunca aparece.
const DSR: &[u8] = b"\x1b[6n";

#[derive(Default)]
pub struct Events {
    title: Option<String>,
}

impl vt100::Callbacks for Events {
    fn set_window_title(&mut self, _: &mut vt100::Screen, title: &[u8]) {
        let t = String::from_utf8_lossy(title).trim().to_string();
        self.title = (!t.is_empty()).then_some(t);
    }
}

type Parser = vt100::Parser<Events>;

pub struct Session {
    pub id: u64,
    pub cwd: PathBuf,
    pub label: String,
    /// Comando digitado ao abrir (para reabrir a aba depois).
    pub run: Option<String>,
    /// Shell escolhido pelo app (para reabrir a aba depois).
    pub shell: crate::platform::shell::Shell,
    parser: Arc<Mutex<Parser>>,
    writer: Arc<Mutex<Box<dyn Write + Send>>>,
    master: Box<dyn MasterPty + Send>,
    child: Box<dyn Child + Send + Sync>,
    reader_done: Arc<AtomicBool>,
    size: (u16, u16),
}

fn nz(v: u16) -> NonZeroU16 {
    NonZeroU16::new(v.max(1)).unwrap()
}

impl Session {
    /// Inicia `program` em `cwd`. `wake` é chamado a cada saída nova (repaint da UI).
    pub fn spawn(
        id: u64,
        cwd: &Path,
        program: &Path,
        args: &[String],
        label: String,
        wake: impl Fn() + Send + 'static,
    ) -> Result<Self, String> {
        let size = (24u16, 100u16);
        let pair = native_pty_system()
            .openpty(PtySize { rows: size.0, cols: size.1, pixel_width: 0, pixel_height: 0 })
            .map_err(|e| format!("não foi possível criar o pseudo-console: {e}"))?;

        let mut cmd = CommandBuilder::new(program);
        cmd.args(args);
        cmd.cwd(cwd);
        cmd.env("TERM", "xterm-256color");
        cmd.env("COLORTERM", "truecolor");
        let child =
            pair.slave.spawn_command(cmd).map_err(|e| format!("falha ao iniciar {}: {e}", program.display()))?;
        drop(pair.slave);

        let mut reader = pair.master.try_clone_reader().map_err(|e| e.to_string())?;
        let writer = Arc::new(Mutex::new(pair.master.take_writer().map_err(|e| e.to_string())?));
        let parser = Arc::new(Mutex::new(vt100::Parser::new_with_callbacks(
            nz(size.0),
            nz(size.1),
            SCROLLBACK,
            Events::default(),
        )));
        let reader_done = Arc::new(AtomicBool::new(false));

        {
            let parser = parser.clone();
            let writer = writer.clone();
            let done = reader_done.clone();
            std::thread::Builder::new()
                .name(format!("pty-{id}"))
                .spawn(move || {
                    let mut buf = [0u8; 16 * 1024];
                    loop {
                        let n = match reader.read(&mut buf) {
                            Ok(0) | Err(_) => break,
                            Ok(n) => n,
                        };
                        let chunk = &buf[..n];
                        let reply = {
                            let mut p = parser.lock().unwrap();
                            p.process(chunk);
                            contains(chunk, DSR).then(|| {
                                let (r, c) = p.screen().cursor_position();
                                format!("\x1b[{};{}R", r + 1, c + 1)
                            })
                        };
                        if let Some(reply) = reply {
                            let mut w = writer.lock().unwrap();
                            let _ = w.write_all(reply.as_bytes());
                            let _ = w.flush();
                        }
                        wake();
                    }
                    done.store(true, Ordering::SeqCst);
                    wake();
                })
                .map_err(|e| e.to_string())?;
        }

        Ok(Self {
            id,
            cwd: cwd.to_path_buf(),
            label,
            run: None,
            shell: Default::default(),
            parser,
            writer,
            master: pair.master,
            child,
            reader_done,
            size,
        })
    }

    pub fn write(&self, bytes: &[u8]) {
        let mut w = self.writer.lock().unwrap();
        let _ = w.write_all(bytes);
        let _ = w.flush();
    }

    pub fn resize(&mut self, rows: u16, cols: u16) {
        let (rows, cols) = (rows.max(2), cols.max(10));
        if (rows, cols) == self.size {
            return;
        }
        self.size = (rows, cols);
        let _ = self.master.resize(PtySize { rows, cols, pixel_width: 0, pixel_height: 0 });
        self.parser.lock().unwrap().screen_mut().set_size(nz(rows), nz(cols));
    }

    pub fn size(&self) -> (u16, u16) {
        self.size
    }

    /// Acesso de leitura à tela (já considerando o deslocamento do scrollback).
    pub fn with_screen<R>(&self, f: impl FnOnce(&vt100::Screen) -> R) -> R {
        f(self.parser.lock().unwrap().screen())
    }

    /// Rola o histórico: `delta > 0` volta no tempo. Retorna a posição atual.
    pub fn scroll(&self, delta: i32) -> usize {
        let mut p = self.parser.lock().unwrap();
        let s = p.screen_mut();
        let pos = (s.scrollback() as i64 + delta as i64).max(0) as usize;
        s.set_scrollback(pos);
        s.scrollback()
    }

    pub fn scroll_to_bottom(&self) {
        self.parser.lock().unwrap().screen_mut().set_scrollback(0);
    }

    /// Título definido pelo programa (OSC 0/2), quando houver.
    pub fn title(&self) -> Option<String> {
        self.parser.lock().unwrap().callbacks().title.clone()
    }

    /// PID do shell (raiz da árvore de processos deste terminal).
    pub fn pid(&self) -> Option<u32> {
        self.child.process_id()
    }

    pub fn is_alive(&mut self) -> bool {
        !self.reader_done.load(Ordering::SeqCst) && matches!(self.child.try_wait(), Ok(None))
    }

    /// Texto da tela visível, linha a linha (útil para testes e para copiar).
    pub fn text(&self) -> String {
        self.with_screen(|s| s.contents())
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.child.kill();
    }
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

#[cfg(test)]
mod tests {
    use super::contains;

    #[test]
    fn finds_dsr_query() {
        assert!(contains(b"abc\x1b[6nxyz", b"\x1b[6n"));
        assert!(!contains(b"\x1b[6", b"\x1b[6n"));
    }
}
