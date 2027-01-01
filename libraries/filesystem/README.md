# Filesystem

Portable filesystem operations based on directory capabilities.

## Features

- Directory-relative filesystem access.
- Validated relative paths.
- Atomic file replacement.
- Conditional replacement.
- Exclusive file creation and streaming copies.
- Recursive traversal and directory cleanup.
- Streaming SHA-256 fingerprints.
- JSON, RON and binary persistence, with configurable JSON indentation.
- Directory tree copies that keep empty directories.
- Temporary directories whose owner is told apart from an abandoned one.

## Guarantees and limitations

The caller explicitly selects a trusted root directory.
Subsequent filesystem operations use directory capabilities.

Confinement does not imply a prohibition of all internal symbolic links,
hard links or filesystem mount points.

Atomic replacement synchronizes file contents before publication.
It does not guarantee directory-entry durability after power loss.

Conditional replacement is not a compare-and-swap operation.

Exclusive copies publish synchronized contents without overwriting
an existing destination. Publication requires hard-link support.
Unsupported filesystems return an error instead of using a weaker
publication mechanism.

Recursive operations are not multi-file transactions.

Traversal rejects symbolic links and special files encountered during
enumeration. It does not provide a snapshot of a concurrently modified
directory tree.

Binary persistence uses the standard bincode-next configuration.
Application-level schema versioning belongs to the consumer.

## Validation

The production API is exercised by integration tests that use real
directories and, where a second process is needed, run the test binary
again. The tests run on the platform of the developer or of the project
workflow; no CI matrix of this library exists, and platform behavior other
than Linux is not verified by this repository.

## Entry inspection and traversal

Entry inspection distinguishes regular files, directories,
symbolic links and other filesystem entries.

Traversal rejects unsupported entries by default. Callers may
explicitly choose to skip them when copying a selected tree.

Symbolic-link validation is not a transactional guarantee against
concurrent changes to the filesystem.

Trusted file locations can be resolved into a parent directory
capability and a relative filename.

## Tree copies

A tree copy recreates directories, including empty ones, and copies regular
files without overwriting an existing destination file. An excluded directory
is neither created nor entered. A failure leaves the entries already copied in
place.

## Temporary directories

A temporary directory is created in the system temporary directory under a
caller-chosen prefix and is removed when its value is dropped. Dropping is
best-effort: errors are ignored.

Its owner is the holder of an exclusive advisory lock on a marker file inside
it. The operating system releases the lock when its holder terminates, however
it terminates, which is what lets cleanup tell an abandoned directory from the
directory of a running instance. Cleanup never removes a directory whose owner
is running, and never claims an ordinary directory without a marker, because
its creator may not have finished creating it.

Creation, destruction and abandoned-directory cleanup are coordinated
by a persistent advisory lock file in the system temporary directory.
The coordination lock is released when the operation completes.
Individual ownership locks remain held throughout the lifetime of their
temporary directories.

Before removing an abandoned or released directory, the library atomically
publishes a cleanup journal containing its name. The journal remains until
removal completes. Interrupted removal can therefore be resumed even if the
ownership marker has already been removed. Creation, destruction and cleanup
resume any pending removal while holding the coordination lock.

The lock is advisory: it protects against other users of this library, not
against a process that ignores it. File locking semantics on network
filesystems are those of the platform.
