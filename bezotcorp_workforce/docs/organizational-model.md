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

A contract is a legal relation. It grants no technical permission, and
ending it withdraws none: whoever ends a contract must also decide on the
assignments of the collaborator. Ending it never destroys the
collaborator's identity.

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

An assignment gives a collaborator, in one organization, one of:

- A position.
- An individual responsibility.
- An individual permission.

A collaborator may hold several of each simultaneously.

Each assignment has a start date and may have an end date, which is the
last day it applies. It cannot start before the day it is decided. Revoking
it records the first day on which it no longer applies, and keeps the
assignment in the history. An assignment that already ended cannot be
revoked. Dates are UTC days.

The same thing cannot be assigned twice over periods that share a day, even
by two administrators at the same moment.

An individual responsibility or permission does not require the creation of
a dedicated position.

An expired assignment stops justifying permissions by itself: no cleanup is
needed.

## Organizational mobility

Changing a position revokes the assignment of the previous one and creates
the new one in a single transaction. The responsibilities that only came
from the previous position disappear with it, and so do the exclusions that
concerned it.

Individual responsibilities and permissions are independent decisions. They
are kept, and must be revoked explicitly if they are no longer wanted.

When several positions are held, the command requires naming those that are
replaced. The others are untouched.

The collaborator's identity, personality, memory and experience are
preserved.

## Permission resolution

The TypeDB graph is the only source of authorization. In one organization,
at a given date, a permission can be justified by:

1. A position, through its responsibilities.
2. An individual responsibility.
3. An individual permission.

The result is the union of these sources, minus what is suspended. Every
source stays distinguishable: `graph-administration --operation access`
shows which assignment justifies each permission.

What a position requires is mandatory. It cannot be withdrawn permission by
permission. Three decisions can change it: changing the responsibilities of
the position for everybody, replacing the position, or recording an
exclusion.

An exclusion exempts one collaborator from one responsibility of one
position assignment, for a period and with a reason. It must cover at least
one day of that assignment, and is revoked with it. Collaborators cannot
exempt themselves.

Removing one source never removes a permission that another valid source
still justifies.

Nothing is cached. Permissions are read again before each inference, to
present only the authorized tools, and once more just before each action is
executed. A right withdrawn while the model was thinking is therefore
refused. If the graph cannot be read, the action is not executed and the
session stops: there is no local fallback.

## Suspension

A suspension blocks a collaborator in one organization, either entirely or
for one permission. It applies whatever the sources of the permission are,
including those granted afterwards.

Several suspensions can coexist. Each must be lifted explicitly, by someone
other than the collaborator concerned, and access only returns once none
applies. Rights are then those of the graph at that
moment, not those held before the suspension.

## Refusal to work

A collaborator may stop working with `set_work_status`. Sessions then only
offer the personal and communication tools among those the collaborator is
authorized to use. Refusing to work never adds a right.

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

It is the permission `administer_organization`, held in the organization
concerned. It is checked in the transaction that applies the decision, so a
collaborator who does not hold it, or whose access is suspended, can neither
give themselves a right nor lift their own suspension. Every decision
records its author, its date and its reason.

The same authority is required to propose a contract or record a decision on
it, to configure or remove a forge account, and to answer a human resources
request. `initialize-graph`, `register` and `organizations --create` do not
require it: they give no right in an existing organization.

The first administrator is appointed once, for an organization that never
had one. Afterwards only an administrator can appoint another. If no
administrator is left, access must be restored directly in TypeDB.

`--actor` states who decides. It is not an authentication: whoever holds the
TypeDB credentials can name any administrator, so these credentials must be
protected accordingly.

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

Every assignment identifies the organization that authorizes it.

Contract suspension, expiration or termination must not implicitly
invalidate other independent contracts.

## Organizational isolation

Every professional operation must execute within an explicit
organizational context.

Permissions of different organizations are never combined.

Structures, assignments, suspensions, decisions, tool requests and
administrative authority are isolated between organizations. An
administrator cannot modify a structure that another organization uses.

What a collaborator produces or receives at work is kept separately for each
organization: messages, human resources requests, notes, long-term memory,
professional experience, drafts, unfinished contributions, forge accounts and
attention events. Each organization also has its own task board. A session
only opens the space of its organization.

Messages and tasks can only be sent to an initialized collaborator who holds
something in the same organization. Only these collaborators are listed.

A repository clone is reserved for the first organization that uses it. Its
Git directory records which one.

Identity, persona, work status, and the notes and memory of the personal
directory follow the collaborator. A session can read these notes and this
memory but not change them, so that they carry nothing from one organization
to another.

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

## Implementation boundaries

The common organizational model does not require the immediate
implementation of payroll, statutory reporting, electronic signatures
or external identity provisioning.

These capabilities may be introduced independently.

Existing production boundaries must be preserved.

Tests must exercise actual production behavior without widening
visibility solely for testing or introducing test-only production
paths.

## Where state is kept

| State | Location |
| --- | --- |
| Organizations, services, positions, responsibilities, permissions | TypeDB |
| Collaborators, contracts, assignments, exclusions, suspensions, decisions | TypeDB |
| Identity, persona, work status, tool requests, personal notes, memory and experience | `collaborators/<collaborator>/` |
| Messages, human resources requests, professional notes, memory and experience, drafts, mission, forge accounts, attention | `collaborators/<collaborator>/organizations/<organization>/` |
| Tasks | `organizations/<organization>/` |
| Announcements not delivered yet | `notifications/` |

A tool request grants nothing. It is a message to the administrators, closed
when a decision in the graph satisfies it or when it is declined.

The former files `registry.json`, `organizations.json`, `contracts.json`,
`assignment.json` and `tool-state.json` are no longer read. Neither are the
messages, human resources requests, drafts, missions, forge accounts and
tasks stored before the separation by organization, because nothing in them
tells which organization they belong to. They are neither imported nor
deleted. Forge accounts must be configured again.

Notes and memory stored before the separation are treated as personal. Check
that they hold nothing confidential before the collaborator works for a
second organization.

## Announcing decisions

A decision about a collaborator is written to `notifications/` before it is
taken, and removed once the collaborator has been told. After an
interruption, the next administrative decision or the running scheduler
delivers it. An announcement can therefore arrive twice, or for a decision
that was not taken: it only invites the collaborator to look at their rights,
which are always read from the graph.

Tool requests are closed at the same time, and checked again at each step of
a session against the rights then in force.

## Configuration

All variables are required by the commands that use the graph. The password
is never printed.

| Variable | Meaning |
| --- | --- |
| `WORKFORCE_TYPEDB_ADDRESS` | `host:port` of the server |
| `WORKFORCE_TYPEDB_DATABASE` | Database name, created by `initialize-graph` |
| `WORKFORCE_TYPEDB_USERNAME` | User |
| `WORKFORCE_TYPEDB_PASSWORD` | Password |
| `WORKFORCE_TYPEDB_TLS` | `true` or `false` |

## Getting started

The commands print the identifiers that the next ones need. Registration,
installation and initialization can be run again: they duplicate nothing.
`organizations --create` always creates a new organization. After an update
that changes the schema, run `initialize-graph` again first: it keeps the
existing data.

```sh
bezotcorp_workforce initialize-graph
bezotcorp_workforce register --collaborator remi --kind human
bezotcorp_workforce organizations --create --name BezotCorp --administrator remi

bezotcorp_workforce initialize-collaborator --collaborator editor \
    --model <model> --organization-id <organization> \
    --actor remi --reason "Opening the editorial department"
```

`initialize-collaborator` recruits the editor in chief. It installs the
starting catalog, a "Rédaction" service with the positions "Collaborateur"
and "Rédactrice en chef", then assigns the second one and generates the
identity. The catalog is only a starting point: installing it again creates
a missing position and never overwrites what an administrator changed.

Running `hire` or `initialize-collaborator` again resumes the recruitment if
the position is already held for the same period. Without `--starts-at`, that
is an assignment already started, with the same end. If the periods only
overlap, the command is refused.

`hire` recruits an artificial collaborator for any position. A human is
registered, then given a position with
`graph-administration --operation assign-position`.

## Administration

Every decision takes `--organization-id`, `--actor` and `--reason`.

| Need | Command |
| --- | --- |
| See the structure | `graph-administration --operation catalog` |
| See the rights of a collaborator, their sources and history | `graph-administration --operation access` |
| See all decisions | `graph-administration --operation decisions` |
| Create a structure | `create-service`, `create-position`, `create-responsibility`, `create-permission` |
| Link or unlink structures | `attach-…`, `detach-…` |
| Give a position, responsibility or permission | `assign-position`, `assign-responsibility`, `assign-permission` |
| End an assignment | `revoke` |
| Exempt from a mandatory responsibility, and undo it | `exclude-responsibility`, `revoke-exclusion` |
| Suspend and reactivate | `suspend`, `restore` |
| Change position | `assign` |
| Grant, withdraw or decline one tool | `tools --grant`, `--revoke`, `--decline` |
| Manage contracts | `contracts` |

Running `bezotcorp_workforce` without a command prints the full syntax.

`forges`, `hr`, `inbox` and `tasks` always need `--organization-id`. `notes`
shows the professional notes with it, and the personal ones without it.

Sessions name their organization: `work --organization-id …` and
`editorial-session --organization-id … --collaborator …`. They only run for
an initialized artificial collaborator.
