//! Terminal embutido: sessões de shell em ConPTY, tradução de teclado e cores.
//! Não depende da UI além dos tipos de tecla do egui.

pub mod input;
pub mod palette;
pub mod session;

pub use session::Session;
