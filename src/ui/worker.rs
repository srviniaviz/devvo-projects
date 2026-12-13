//! Mensagens trocadas entre as threads de trabalho e a UI.

use std::path::PathBuf;
use std::sync::Arc;

use crate::domain::git::{Area, BranchList, Commit, Status};

pub(crate) type Shared<T> = Result<Arc<T>, String>;

pub(crate) enum Msg {
    Status(PathBuf, Shared<Status>),
    Branches(PathBuf, Shared<BranchList>),
    Log(PathBuf, Shared<Vec<Commit>>),
    Diff(DiffKey, Result<Arc<Vec<String>>, String>),
    Op(PathBuf, String, Result<String, String>),
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Job {
    Status,
    Branches,
    Log,
    Op,
}

#[derive(Clone, PartialEq, Eq, Hash)]
pub(crate) struct DiffKey {
    pub repo: PathBuf,
    pub area: Area,
    pub path: String,
}
