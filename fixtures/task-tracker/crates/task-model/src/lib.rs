use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct TaskId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TaskStatus {
    Todo,
    Doing,
    Done,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Task {
    pub id: TaskId,
    pub title: String,
    pub status: TaskStatus,
}

impl Task {
    pub fn new(id: TaskId, title: impl Into<String>) -> Result<Self, String> {
        todo!()
    }

    pub fn advance(&mut self) -> TaskStatus {
        todo!()
    }
}

impl TaskStatus {
    pub fn as_str(&self) -> &'static str {
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_trims_title_and_starts_todo() {
        let task = Task::new(TaskId(1), "  write tests  ").unwrap();
        assert_eq!(task.title, "write tests");
        assert_eq!(task.status, TaskStatus::Todo);
    }

    #[test]
    fn new_rejects_blank_title_and_zero_id() {
        assert!(Task::new(TaskId(1), "   ").is_err());
        assert!(Task::new(TaskId(0), "valid").is_err());
    }

    #[test]
    fn advance_moves_through_statuses_and_stays_done() {
        let mut task = Task::new(TaskId(1), "task").unwrap();
        assert_eq!(task.advance(), TaskStatus::Doing);
        assert_eq!(task.advance(), TaskStatus::Done);
        assert_eq!(task.advance(), TaskStatus::Done);
    }

    #[test]
    fn status_strings_are_stable() {
        assert_eq!(TaskStatus::Todo.as_str(), "todo");
        assert_eq!(TaskStatus::Doing.as_str(), "doing");
        assert_eq!(TaskStatus::Done.as_str(), "done");
    }

    #[test]
    fn task_json_round_trip() {
        let task = Task::new(TaskId(7), "serialized").unwrap();
        let json = serde_json::to_string(&task).unwrap();
        let decoded: Task = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, task);
    }
}
