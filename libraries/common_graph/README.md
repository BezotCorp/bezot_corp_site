# common_graph

The organizational graph shared by BezotCorp executables, kept in TypeDB. This
library holds its schema and the operations that read and change it. It knows
nothing about the tools, sessions or files of the programs that use it.

## Model

- An organization has services, services have positions, positions require
  responsibilities, and responsibilities require permissions.
- A collaborator, human or artificial, is assigned positions, responsibilities
  or permissions in an organization, for a period.
- An exclusion exempts a collaborator from one responsibility of one position
  assignment. A suspension blocks everything, or one permission.
- A contract links an organization and a collaborator. It gives no permission.
- An administrative decision records the author, date and reason of a change.

Links and assignments are closed, never deleted, so that the history stays
readable. End dates are inclusive; a revocation date is the first day on which
the assignment no longer applies. Revoking a position assignment closes its
exclusions as well.

Dated writes expose two explicit methods: `*_no_retroactive_date` rejects
effective dates before the current UTC day (and, for assignments and
exclusions, periods starting before their supplied attribution date);
`*_with_retroactive_date` permits historical effective dates. Both preserve
the same scope, overlap, contract chronology and relationship lifetime checks.
Structural links cannot be detached before creation. Their creation and
security suspensions remain immediate operations.

A recorded revocation may be brought forward. Administrative decisions retain
the author, reason and, where applicable, previous and current effective dates,
separately from their recording timestamp. Historical authorization queries
reflect the currently recorded effective history, not what a consumer knew
at the time. The consumer chooses the dated write method and records its
actual authorization decisions separately.

The schema also declares tasks and sessions. No operation uses them yet.

## Use

`Connection::define` creates the database if needed and applies `SCHEMA`; it can
be run again, and by several processes at once. `Connection::read` and `Connection::write` run a closure in one
TypeDB transaction, and the `…Operations` types work inside it.

```rust
connection
    .write("workforce", async |transaction| {
        AssignmentOperations::new(transaction)
            .assign_no_retroactive_date(&act, AssignmentKind::Position, person, position, &period, &today)
            .await
    })
    .await?;
```

TypeDB rejects a commit when a concurrent one interferes with it, even if the two
changes are unrelated. `Connection::write` then runs the whole closure again, up
to eight times, checks included. The closure must therefore have no effect
outside the transaction. Concurrent assignments of the same target share an
exclusive key, so that two overlapping ones cannot both be committed.

`AuthorizationOperations::resolve` derives the permissions. Give it the
organization and the collaborator when they are known: it then reads nothing
about the others.

Operations check that a change is valid, not that its author is entitled to make
it. The caller does so in the same transaction, with
`AuthorizationOperations::require`.

Values only enter a query through `TypeqlLiteral`, which escapes them.

## Version

The library uses the TypeDB driver 3.15. Use it with a 3.15 server.
