//! devvo — gerenciador de projetos de programação para Windows.
//!
//! Camadas (as de cima dependem das de baixo, nunca o contrário):
//! - `ui`: janela egui, views e widgets;
//! - `terminal`: shells embutidos (ConPTY + vt100);
//! - `domain`: git, arquivos, configuração — sem UI, testável isoladamente;
//! - `platform`: integração com o Windows (processos, shells, barra de título).

pub mod domain;
pub mod platform;
pub mod terminal;
pub mod ui;
