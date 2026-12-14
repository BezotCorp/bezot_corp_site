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
- JSON, RON and binary persistence.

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

Linux, Windows and macOS are covered by the CI matrix.

## Entry inspection and traversal

Entry inspection distinguishes regular files, directories,
symbolic links and other filesystem entries.

Traversal rejects unsupported entries by default. Callers may
explicitly choose to skip them when copying a selected tree.

Symbolic-link validation is not a transactional guarantee against
concurrent changes to the filesystem.

Trusted file locations can be resolved into a parent directory
capability and a relative filename.
