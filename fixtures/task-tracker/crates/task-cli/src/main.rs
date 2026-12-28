use std::path::PathBuf;

use task_store::TaskStore;

fn main() {
    let path = std::env::var_os("TASK_DB")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("tasks.json"));
    let mut store = match TaskStore::open(path) {
        Ok(store) => store,
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    };
    match task_cli::run(std::env::args().skip(1), &mut store) {
        Ok(output) => println!("{output}"),
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(2);
        }
    }
}
