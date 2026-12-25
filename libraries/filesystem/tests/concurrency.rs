use std::{
    sync::{Arc, Barrier},
    thread,
};

use bezotcorp_site_filesystem::{Directory, RelativePath, File};

#[test]
fn concurrent_copies_publish_only_one_complete_file() {
    let temporary = tempfile::tempdir().unwrap();
    let root = Arc::new(Directory::open(temporary.path()).unwrap());
    let barrier = Arc::new(Barrier::new(8));

    let target = RelativePath::new("target").unwrap();
    let mut workers = Vec::new();

    for index in 0..8 {
        let source = RelativePath::new(format!("source-{index}")).unwrap();
        let contents = vec![index as u8; 1024 * 1024];

        File::replace(&root, &source, &contents).unwrap();

        let root = Arc::clone(&root);
        let barrier = Arc::clone(&barrier);
        let target = target.clone();

        workers.push(thread::spawn(move || {
            barrier.wait();
            (index, File::copy_new(&root, &source, &root, &target))
        }));
    }

    let winners: Vec<_> = workers
        .into_iter()
        .map(|worker| worker.join().unwrap())
        .filter_map(|(index, result)| result.ok().map(|_| index))
        .collect();

    assert_eq!(winners.len(), 1);
    assert_eq!(
        File::read(&root, &target).unwrap(),
        vec![winners[0] as u8; 1024 * 1024],
    );
}

#[test]
fn concurrent_replacements_never_publish_partial_contents() {
    let temporary = tempfile::tempdir().unwrap();
    let root = Arc::new(Directory::open(temporary.path()).unwrap());
    let target = RelativePath::new("target").unwrap();
    let barrier = Arc::new(Barrier::new(5));

    File::replace(&root, &target, &vec![0; 65536]).unwrap();

    let mut workers = Vec::new();

    for index in 1..=4 {
        let root = Arc::clone(&root);
        let target = target.clone();
        let barrier = Arc::clone(&barrier);

        workers.push(thread::spawn(move || {
            barrier.wait();

            for _ in 0..16 {
                File::replace(&root, &target, &vec![index; 65536]).unwrap();
            }
        }));
    }

    barrier.wait();

    for _ in 0..128 {
        let contents = File::read(&root, &target).unwrap();

        assert_eq!(contents.len(), 65536);
        assert!(contents.iter().all(|byte| *byte == contents[0]));
    }

    for worker in workers {
        worker.join().unwrap();
    }
}
