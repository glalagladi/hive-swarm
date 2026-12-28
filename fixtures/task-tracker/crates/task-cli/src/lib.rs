use task_model::TaskId;
use task_store::TaskStore;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Add { title: String },
    List,
    Advance { id: TaskId },
}

pub fn parse_args<I, S>(args: I) -> Result<Command, String>
where
    I: IntoIterator<Item = S>,
    S: Into<String>,
{
    todo!()
}

pub fn execute(command: Command, store: &mut TaskStore) -> Result<String, String> {
    todo!()
}

pub fn run<I, S>(args: I, store: &mut TaskStore) -> Result<String, String>
where
    I: IntoIterator<Item = S>,
    S: Into<String>,
{
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_supported_commands() {
        assert_eq!(
            parse_args(["add", "write", "tests"]).unwrap(),
            Command::Add {
                title: "write tests".into()
            }
        );
        assert_eq!(parse_args(["list"]).unwrap(), Command::List);
        assert_eq!(
            parse_args(["advance", "2"]).unwrap(),
            Command::Advance { id: TaskId(2) }
        );
    }

    #[test]
    fn rejects_invalid_commands_and_ids() {
        assert!(parse_args(Vec::<String>::new()).is_err());
        assert!(parse_args(["unknown"]).is_err());
        assert!(parse_args(["advance", "not-a-number"]).is_err());
        assert!(parse_args(["advance", "0"]).is_err());
    }

    #[test]
    fn executes_add_list_and_advance() {
        let temp = tempfile::tempdir().unwrap();
        let mut store = TaskStore::open(temp.path().join("tasks.json")).unwrap();
        assert_eq!(execute(Command::Add { title: "first".into() }, &mut store).unwrap(), "added 1: first");
        assert_eq!(execute(Command::Advance { id: TaskId(1) }, &mut store).unwrap(), "advanced 1: doing");
        assert_eq!(execute(Command::List, &mut store).unwrap(), "1\tdoing\tfirst");
    }

    #[test]
    fn run_combines_parsing_and_execution() {
        let temp = tempfile::tempdir().unwrap();
        let mut store = TaskStore::open(temp.path().join("tasks.json")).unwrap();
        assert_eq!(run(["add", "first"], &mut store).unwrap(), "added 1: first");
        assert_eq!(run(["list"], &mut store).unwrap(), "1\ttodo\tfirst");
    }
}
