//! Mensagens trocadas entre as threads de trabalho e a UI.

use std::path::PathBuf;
use std::sync::Arc;

use crate::domain::android::{self, DeviceProfile};
use crate::domain::docker::Snapshot;
use crate::domain::git::{Area, BranchList, Commit, Status};
use crate::domain::search::Match;

pub(crate) type Shared<T> = Result<Arc<T>, String>;

pub(crate) enum Msg {
    Status(PathBuf, Shared<Status>),
    Branches(PathBuf, Shared<BranchList>),
    Log(PathBuf, Shared<Vec<Commit>>),
    Diff(DiffKey, Result<Arc<Vec<String>>, String>),
    Op(PathBuf, String, Result<String, String>),
    CommitMessage(PathBuf, Result<String, String>),
    FileList(PathBuf, Arc<Vec<String>>),
    Grep(u64, Result<Vec<Match>, String>),
    Docker(Shared<Snapshot>),
    Android(Shared<android::State>),
    Profiles(Shared<Vec<DeviceProfile>>),
    /// Resultado de uma ação de Docker/Android (o `Job` diz qual recarregar).
    Tool(Job, Result<String, String>),
    /// (verificação pedida pelo usuário?, resultado)
    UpdateChecked(bool, Result<Option<crate::platform::update::Release>, String>),
    UpdateDownloaded(Result<PathBuf, String>),
    Prs(PathBuf, Result<(crate::domain::github::Repo, Arc<crate::domain::github::PrList>), String>),
    /// Token do GitHub conferido e salvo (login) ou o erro.
    TokenSaved(Result<String, String>),
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Job {
    Status,
    Branches,
    Log,
    Op,
    CommitMsg,
    FileList,
    Docker,
    Android,
    Profiles,
    Tool,
    Update,
    Prs,
    Token,
}

#[derive(Clone, PartialEq, Eq, Hash)]
pub(crate) struct DiffKey {
    pub repo: PathBuf,
    pub area: Area,
    pub path: String,
}
