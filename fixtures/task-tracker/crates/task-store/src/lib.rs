use std::path::{Path, PathBuf};

use task_model::{Task, TaskId};

#[derive(Debug)]
pub struct TaskStore {
    path: PathBuf,
    tasks: Vec<Task>,
}

impl TaskStore {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, String> {
        todo!()
    }

    pub fn add(&mut self, title: &str) -> Result<Task, String> {
        todo!()
    }

    pub fn advance(&mut self, id: TaskId) -> Result<Task, String> {
        todo!()
    }

    pub fn list(&self) -> &[Task] {
        todo!()
    }

    pub fn save(&self) -> Result<(), String> {
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use task_model::TaskStatus;

    #[test]
    fn missing_file_starts_empty() {
        let temp = tempfile::tempdir().unwrap();
        let store = TaskStore::open(temp.path().join("tasks.json")).unwrap();
        assert!(store.list().is_empty());
    }

    #[test]
    fn add_assigns_ids_and_persists() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("tasks.json");
        let mut store = TaskStore::open(&path).unwrap();
        let first = store.add("first").unwrap();
        let second = store.add("second").unwrap();
        assert_eq!(first.id, TaskId(1));
        assert_eq!(second.id, TaskId(2));
        let reopened = TaskStore::open(&path).unwrap();
        assert_eq!(reopened.list(), &[first, second]);
    }

    #[test]
    fn advance_persists_and_rejects_unknown_id() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("tasks.json");
        let mut store = TaskStore::open(&path).unwrap();
        let task = store.add("first").unwrap();
        let advanced = store.advance(task.id).unwrap();
        assert_eq!(advanced.status, TaskStatus::Doing);
        assert!(store.advance(TaskId(99)).is_err());
        let reopened = TaskStore::open(&path).unwrap();
        assert_eq!(reopened.list()[0].status, TaskStatus::Doing);
    }

    #[test]
    fn invalid_json_is_an_error() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("tasks.json");
        std::fs::write(&path, "not json").unwrap();
        assert!(TaskStore::open(&path).is_err());
    }
}
