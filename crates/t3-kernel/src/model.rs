//! What the server has told us, shaped for views. Filled from fixtures today and from the live
//! connection once `t3-wire` lands. Features read it and never write it.

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ProjectId(pub String);

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ThreadId(pub String);

#[derive(Clone, Debug, PartialEq)]
pub struct Project {
    pub id: ProjectId,
    pub name: String,
    pub path: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThreadStatus {
    Idle,
    Running,
    NeedsInput,
    Failed,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Thread {
    pub id: ThreadId,
    pub project: ProjectId,
    pub title: String,
    pub status: ThreadStatus,
    /// Unix milliseconds of the last activity, for sorting and relative times.
    pub updated_at_ms: i64,
    pub branch: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessageRole {
    User,
    Assistant,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Message {
    pub id: String,
    pub role: MessageRole,
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Model {
    pub projects: Vec<Project>,
    pub threads: Vec<Thread>,
    /// Messages of the selected thread only.
    pub messages: Vec<Message>,
    /// Wall-clock "now" in Unix ms, fixed in fixtures so snapshots are stable.
    pub now_ms: i64,
}

impl Model {
    pub fn project(&self, id: &ProjectId) -> Option<&Project> {
        self.projects.iter().find(|p| &p.id == id)
    }

    pub fn thread(&self, id: &ThreadId) -> Option<&Thread> {
        self.threads.iter().find(|t| &t.id == id)
    }

    pub fn threads_in<'a>(&'a self, project: &'a ProjectId) -> impl Iterator<Item = &'a Thread> {
        self.threads.iter().filter(move |t| &t.project == project)
    }
}
