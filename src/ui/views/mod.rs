//! Cada arquivo implementa uma parte da tela como métodos de `App`.

mod branch_switch;
mod branches;
mod changes;
mod chrome;
mod files;
mod history;
mod picker;
mod sidebar;
mod switcher;
mod terminal;
mod workspace;

pub(crate) use branch_switch::SwitchRequest;
pub(crate) use picker::PickerState;
