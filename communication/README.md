# Communication

Portable communication primitives for HTTP, process execution and
structured inter-process communication.

The library is independent of application-specific protocols and other
BezotCorp libraries.

## HTTP

- Reusable asynchronous HTTP clients.
- Explicit connection and request deadlines.
- Bounded response bodies, including chunked responses.
- Typed JSON serialization and deserialization.
- Explicit HTTP status handling.
- Automatic redirects disabled.

## Processes

- Native executable arguments and environment variables.
- Explicit executable discovery.
- Inherited terminal execution.
- Concurrent input and output handling.
- Independent stdout and stderr size limits.
- Process deadlines and direct child termination.

Commands are executed without an implicit shell. Applications remain
responsible for validating executable names, arguments and environment
variables before execution.

## Inter-process communication

JSON sessions implement sequential newline-delimited request/reply
communication over standard input and standard output.

A single deadline covers both writing the request and receiving its reply.
Incoming messages are bounded during framing.

A failed or cancelled exchange invalidates the session. A new session
must be established before further communication.

Standard error is reserved for diagnostics.

## Runtime

Asynchronous operations require a Tokio runtime with I/O and time enabled.

Applications may use an existing runtime or establish one at their
execution boundary. The library does not create a runtime for every
operation.

## Scope and guarantees

The library manages direct child processes. It does not provide
operating-system-level process-tree containment.

Output limits bound accumulated response data, not total process or
transport memory consumption.

Outgoing JSON is serialized before its size is checked.

The caller is responsible for application-level message schemas,
authentication, authorization and protocol semantics.

## Validation

Native Linux, Windows and macOS CI validates the production API.
HTTP integration tests use a local server and require no external service.

## Persistent services

Ordinary commands inherit their existing process group.

Managed services explicitly create an isolated process group
on Unix or a Job Object on Windows. The service handle owns
the corresponding process lifecycle.

Explicit shutdown terminates the group and waits for completion.
Dropping the handle requests termination without waiting.

Processes that deliberately escape their operating-system group
are outside this guarantee.

Synchronous applications can reuse the library runtime through
`block_on`. Asynchronous applications should use the asynchronous
API directly.
