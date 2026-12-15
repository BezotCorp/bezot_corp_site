use crate::collaborators::{Task, TaskBoard};

#[test]
fn rejects_indirect_cycle() {
    let mut board = TaskBoard::default();

    board.push(Task::delegation("a", "b", "subject", "content"));
    board.push(Task::delegation("b", "c", "subject", "content"));

    assert!(board.would_cycle("c", "a"));
    assert!(!board.would_cycle("a", "c"));
}
