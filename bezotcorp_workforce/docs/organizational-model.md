# Organizational model

## Purpose

Workforce provides a common organizational model for human and artificial
intelligence collaborators.

Organizational rules must not depend on the nature of a collaborator unless
a distinction is required by legal obligations, technical capabilities,
resource consumption or interaction mechanisms.

## Collaborator

A collaborator is an independent entity identified by a stable identity.

The nature of a collaborator is distinct from its organizational status:

- Human.
- Artificial intelligence.

Identity, personality, personal memory and experience must not be replaced
when a collaborator changes position or organization.

Organizational access does not follow a collaborator outside the organization
that granted it.

## Contract

A contract defines the relationship between a collaborator and an
organization.

Human and artificial intelligence collaborators share the same
organizational contract model.

The legal effect of a contract depends on the nature of the parties and
applicable law. An artificial intelligence contract represents an internal
organizational agreement, not a legally recognized employment contract.

A contract may define:

- The parties.
- The effective start date.
- An optional end date.
- The conditions of collaboration.
- Activity conditions and availability.
- Mutual organizational commitments.
- Compensation or resource allocation conditions.
- Suspension and termination conditions.
- Acceptance and amendments.

Contract validity is independent of position assignments.

A collaborator may occupy different positions during the same contract.

A contract may be accepted before its effective start date.

Ending a contract must terminate the organizational access derived from
that contract without destroying the collaborator's identity.

## Responsibility

A responsibility represents an organizational duty.

Each responsibility defines the technical permissions required to exercise
that duty.

A responsibility may require multiple permissions.

A permission may be required by multiple responsibilities.

Responsibilities must be defined independently of the positions that use
them.

## Position

A position is a reusable group of responsibilities.

Positions do not maintain independent copies of technical permissions.

A change to the responsibilities associated with a position changes the
permissions derived from that position.

## Assignment

An assignment associates a collaborator with a position or an individual
responsibility.

A collaborator may hold multiple positions and individual responsibilities
simultaneously.

Each assignment has an effective start date and may have an end date.

Assignments must belong to a valid organizational relationship.

An individual responsibility does not require the creation of a dedicated
position.

Temporary assignments must cease to justify permissions when their
validity ends.

## Organizational mobility

Changing a position must remove the responsibilities derived exclusively
from the previous position.

Individual responsibilities associated with a replaced assignment must
not silently survive that replacement.

Responsibilities that must continue after a replacement require an
explicit organizational attribution.

Every attribution derived from the replaced position must be revoked.
No permission from the previous position is carried forward implicitly.
The new position establishes its own mandatory permissions.
Other independently valid assignments must not be removed implicitly.

The collaborator's identity, personality, memory and experience must be
preserved.

## Permission resolution

Effective permissions are derived from organizational state.

They must not be maintained as an independent accumulated collection of
individual grants.

The resolution process must consider:

1. The collaborator's organizational relationship.
2. Contract validity.
3. The collaborator's current organizational state.
4. Currently valid position assignments.
5. Currently valid individual responsibility assignments.
6. The permissions associated with the resulting responsibilities.

The resulting permissions form a deduplicated union within the selected
organization. A permission has one effective identity even when multiple
valid sources justify it. Its sources must remain distinguishable.
Mandatory permissions derived from a valid position cannot be individually
revoked. Independently authorized additional permissions are permitted
without requiring a corresponding position. Such grants must have explicit
organizational authorization and validity, and must not silently survive
replacement of the assignment that authorized them.

Removing a responsibility must not remove a permission that remains
justified by another valid responsibility.

An expired assignment must not justify access, even if no cleanup
operation has been executed.

Permissions must be checked when a protected operation is performed.

## Personal capabilities

Personal capabilities must be distinguished from professional
responsibilities.

Suspending professional activity must not implicitly destroy personal
identity, memory or independently authorized personal capabilities.

Suspension must not introduce permissions that were not otherwise
authorized.

Resuming professional activity must resolve permissions from the current
organizational state rather than restoring an obsolete permission
snapshot.

Personal capabilities must not provide unauthorized access to
organizational resources.

## Organizational administration

Collaborators may request changes to their organizational situation.

They may request positions, responsibilities or changes to their
conditions of collaboration.

A collaborator must not be able to authorize its own access merely by
submitting a request.

Organizational decisions must be made through authorized administrative
operations.

Administrative authority may be exercised by a human or an artificial
intelligence collaborator, subject to the same authorization rules.

## Persistence and recovery

Organizational state must remain consistent across interrupted
operations and concurrent administrative actions.

Operations affecting multiple persistent records must support recovery.

Recovery must preserve the identity of the collaborator and must not
silently overwrite conflicting state.

Replaying a completed operation must not duplicate professional history.

Derived permissions must be resolved from authoritative organizational
state after recovery.

Invalid persistent state must be rejected explicitly rather than
silently replaced.

## Workforce reporting

Workforce may report organizational headcount by:

- Collaborator nature.
- Organization.
- Contract state.
- Position.
- Responsibility.
- Activity state.
- Effective date.

Organizational headcount must remain distinct from legally defined
employee headcount.

Artificial intelligence collaborators must not be represented as legal
employees in statutory reporting.

## Multiple organizational relationships

A collaborator may maintain multiple simultaneous contracts with
one or several organizations.

A collaborator's permanent identity must not depend on the existence
of an active contract.

Organizations and contracts must have stable identifiers independent
of their display names.

Every professional assignment must identify the contract and
organization that authorize it.

A contract may authorize multiple simultaneous position assignments
and individual responsibility assignments.

An assignment must never extend the effective authorization period
of its associated contract.

Contract suspension, expiration or termination must not implicitly
invalidate other independent contracts.

## Organizational isolation

Every professional operation must execute within an explicit
organizational context.

Permissions derived from contracts with different organizations
must never be combined to authorize a professional operation.

Multiple valid contracts within the same organization may contribute
permissions when those permissions apply to the requested operation.

Organizational resources, credentials, professional memories,
documents, communications and administrative authority must remain
isolated between organizations.

Personal memory must not provide a mechanism for bypassing
organizational confidentiality or access restrictions.

An autonomous session must identify its organizational context before
accessing professional resources.

## Organizational catalogs

Organizations may define their own positions and responsibilities.

Position and responsibility identifiers must be independent of their
display names.

Responsibilities associate organizational duties with technical
permissions.

Positions associate organizational roles with responsibilities.

Changes to these definitions must be authorized and auditable.

Historical organizational decisions must remain understandable after
catalog definitions have changed.

## Contract lifecycle

Contract lifecycle decisions must be recorded explicitly.

A contract may be proposed, accepted, refused, suspended, resumed
or terminated.

An accepted contract becomes effective only within its validity period.

Expiration must be determined from the validity period without
requiring a scheduled state mutation.

Professional access requires an effective contract that is neither
suspended nor terminated.

Contract amendments must preserve the history of previous conditions.

Ending a contract must not delete the contract, the collaborator's
identity or historical organizational decisions.

## Reporting semantics

Registered collaborators, active collaborators, active contracts
and active assignments represent distinct reporting metrics.

A collaborator holding multiple contracts must not be counted
multiple times in a distinct collaborator headcount.

Organizational headcount must support filtering by collaborator
nature and effective date.

## Contract assignment administration

Contract assignments are persisted within their authorizing contract.
Contract and assignment mutations use the same administrative lock
and atomic storage replacement.

An accepted contract may receive position or individual responsibility
assignments. A proposed, refused or terminated contract cannot receive
new assignments.

An assignment with no explicit end date inherits the contract end
date when the contract has a finite validity period.

Revocation preserves the assignment and its historical validity.
The revocation date is the first day on which the assignment no
longer authorizes access.

The administrative command `contract-assignments` supports
inspection, attribution and revocation.

The `contracts` command can report effective contract-derived
permissions for an organization and date.

Contract-derived permissions are distinct from the existing session
authorization until the organizational execution context is integrated.
They must not be interpreted as proof of resource isolation.

## Implementation boundaries

The common organizational model does not require the immediate
implementation of payroll, statutory reporting, electronic signatures
or external identity provisioning.

These capabilities may be introduced independently.

Existing production boundaries must be preserved.

Tests must exercise actual production behavior without widening
visibility solely for testing or introducing test-only production
paths.


## Graph integration boundary

TypeDB connectivity and transaction execution are independent of the
Workforce schema and organizational model. The `initialize-graph` command
applies the Workforce schema to the configured database.

The graph contains a single Rust organization model and the existing
contract lifecycle and assignment types. Their current file-backed
registries remain authoritative until their persistence is replaced.
Personal state and organizational records are not deleted by graph
initialization.

The former `sync-graph` command is removed: it was an incomplete copy
operation, not an authoritative or recoverable migration. In particular,
it could ignore updated contracts and tasks, miss their dependencies, and
discard original creation dates. No automatic import or dual-write
mechanism is enabled. A future migration must explicitly preserve
identifiers, dates, decisions, revocations and organizational isolation.
