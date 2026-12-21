//! Interface: estado em `app`, telas em `views`, peças visuais em `widgets`.

mod app;
mod commands;
mod editor;
mod github;
mod terminals;
mod theme;
mod tools;
mod views;
mod widgets;
mod worker;

pub use app::App;

pub fn run() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("devvo")
            .with_maximized(true)
            // tamanho usado ao restaurar (sair do maximizado)
            .with_inner_size([1280.0, 820.0])
            .with_min_inner_size([900.0, 560.0])
            .with_drag_and_drop(true)
            .with_icon(std::sync::Arc::new(eframe::egui::IconData {
                rgba: crate::platform::icon_art::icon_rgba(64),
                width: 64,
                height: 64,
            })),
        ..Default::default()
    };
    eframe::run_native("devvo", options, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}

/// Imports comuns das views (todas são `impl App` em arquivos separados).
pub(crate) mod prelude {
    pub(crate) use std::collections::{HashMap, HashSet};
    pub(crate) use std::path::{Path, PathBuf};
    pub(crate) use std::sync::Arc;
    pub(crate) use std::sync::mpsc::{Receiver, Sender, channel};
    pub(crate) use std::time::{Duration, Instant};

    pub(crate) use eframe::egui::{
        self, Align, Align2, Color32, CornerRadius, FontId, Galley, Key, Layout, Margin, Painter, Rect, Response,
        RichText, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, text::LayoutJob, vec2,
    };

    pub(crate) use crate::domain::config::{Config, Project};
    pub(crate) use crate::domain::files::{self, Entry};
    pub(crate) use crate::domain::git::{self, Area, Branch, BranchList, CarryMode, Commit, FileChange, Op, Status};
    pub(crate) use crate::domain::time;
    pub(crate) use crate::platform::process;
    pub(crate) use crate::platform::shell::{self, Shell};

    pub(crate) use super::app::{App, Confirm, Confirmed, Tab};
    pub(crate) use super::commands::Command;
    pub(crate) use super::theme::*;
    pub(crate) use super::tools::View;
    pub(crate) use super::widgets::*;
    pub(crate) use super::worker::{DiffKey, Job, Msg, Shared};
}
