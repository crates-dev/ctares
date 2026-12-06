use super::*;

#[test]
fn test_task() {
    let mut task: Task<'_> = Task::default();
    let mut text: Text<'_> = Text::default();
    text.set_text("1");
    task.add(Text::default()).add(text);
    task.run_all();
    println!("{task:?}");
    let long_payload: String = "x".repeat(9000);
    let mut long_text: Text<'_> = Text::default();
    long_text.set_text(&long_payload);
    task.add(long_text);
    task.run_all();
}
