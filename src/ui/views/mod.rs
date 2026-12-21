//! Cada arquivo implementa uma parte da tela como métodos de `App`.

mod android;
mod branch_switch;
mod branches;
mod changes;
mod chrome;
mod docker;
mod files;
mod history;
mod palettes;
mod picker;
mod pulls;
mod sidebar;
mod switcher;
mod terminal;
mod update;
mod workspace;

pub(crate) use branch_switch::SwitchRequest;
pub(crate) use picker::PickerState;
