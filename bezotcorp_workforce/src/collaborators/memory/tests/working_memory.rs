use crate::collaborators::memory::WorkingMemory;

#[test]
fn creates_updates_and_removes_notes() {
    let mut memory = WorkingMemory::default();

    let created = memory
        .create("Article", "Complete the translation")
        .unwrap();

    let id = created["id"].as_str().unwrap();

    memory
        .update(id, "Article", "Translation completed")
        .unwrap();

    assert_eq!(memory.read(id).unwrap()["content"], "Translation completed",);

    memory.remove(id).unwrap();

    assert!(memory.read(id).is_err());
}

#[test]
fn context_is_bounded() {
    let mut memory = WorkingMemory::default();

    for index in 0..100 {
        memory
            .create(&format!("Note {index}"), &"a".repeat(4000))
            .unwrap();
    }

    let context = memory.context().unwrap();

    assert!(serde_json::to_vec(&context).unwrap().len() <= 4096);

    assert_eq!(context["count"], 100);
}

#[test]
fn rejects_empty_notes() {
    let mut memory = WorkingMemory::default();

    assert!(memory.create("", "content").is_err());
    assert!(memory.create("title", "").is_err());
}
