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
revoked. A scheduled revocation can be brought forward; the administrative
history retains its previous and new effective dates. Dates are UTC days.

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
position assignment, for a period and with a reason. Its entire period must be covered by that
assignment, and its revocation is advanced with the assignment if necessary. Collaborators cannot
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
organization: messages, human resources requests, professional event journals,
drafts, unfinished contributions, forge accounts and attention events. Each organization also has its own task board. A session
only opens the space of its organization.

Messages and tasks can only be sent to an initialized collaborator who holds
something in the same organization. Only these collaborators are listed.

A repository clone is reserved for the first collaborator and organization
that use it. Its Git directory records both identifiers.

Identity, persona, notes, durable memory, work status and lived experience
follow the collaborator. Professional sessions recall their individual memory
and the lived events of every organization, with provenance. The global work
status is visible, but its free-text reason is not shared with colleagues.
Work-status experience is recorded in the individual directory.

Confidentiality restricts disclosure and use, not the ability to remember.
Recollection never grants access to professional documents or external actions.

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

| State                                                                                                       | Location                                                     |
| ----------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------ |
| Organizations, services, positions, responsibilities, permissions                                           | TypeDB                                                       |
| Collaborators, contracts, assignments, exclusions, suspensions, decisions                                   | TypeDB                                                       |
| Identity, persona, work status, tool requests, personal notes, memory and experience                        | `collaborators/<collaborator>/`                              |
| Messages, human resources requests, professional event journals, drafts, mission, forge accounts, attention | `collaborators/<collaborator>/organizations/<organization>/` |
| Tasks                                                                                                       | `organizations/<organization>/`                              |
| Announcements not delivered yet                                                                             | `notifications/`                                             |

A tool request grants nothing. It is a message to the administrators, closed
when a decision in the graph satisfies it or when it is declined.

Professional resources are stored in their organization from creation.
Personal notes and durable memory have one individual store, and the trusted
local notes command does not select an organization. Organizational experience
journals retain their provenance but are recalled together.

## Announcing decisions

A decision about a collaborator is written to `notifications/` before it is
taken, and removed once the collaborator has been told. After an
interruption, the next administrative decision or the running scheduler
delivers it. An interrupted announcement is recovered as a generic refresh rather than
an assertion that a particular decision succeeded. It can arrive twice;
it invites the collaborator to look at their rights,
which are always read from the graph.

Tool requests are closed at the same time, and checked again at each step of
a session against the rights then in force.

## Configuration

All variables are required by the commands that use the graph. The password
is never printed.

| Variable                    | Meaning                                      |
| --------------------------- | -------------------------------------------- |
| `WORKFORCE_TYPEDB_ADDRESS`  | `host:port` of the server                    |
| `WORKFORCE_TYPEDB_DATABASE` | Database name, created by `initialize-graph` |
| `WORKFORCE_TYPEDB_USERNAME` | User                                         |
| `WORKFORCE_TYPEDB_PASSWORD` | Password                                     |
| `WORKFORCE_TYPEDB_TLS`      | `true` or `false`                            |

## Getting started

The commands print the identifiers that the next ones need. Registration,
installation and initialization can be run again: they duplicate nothing.
`organizations --create` always creates a new organization. Initialize the graph before using the other commands.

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
`graph-administration --operation assign-position`. Human registration initializes
individual storage without generating an identity or persona. Both kinds share
the same membership, task, messaging and authority rules; only autonomous model
execution requires an artificial collaborator.

## Administration

Every decision takes `--organization-id`, `--actor` and `--reason`.

| Need                                                        | Command                                                                           |
| ----------------------------------------------------------- | --------------------------------------------------------------------------------- |
| See the structure                                           | `graph-administration --operation catalog`                                        |
| See the rights of a collaborator, their sources and history | `graph-administration --operation access`                                         |
| See all decisions                                           | `graph-administration --operation decisions`                                      |
| Create a structure                                          | `create-service`, `create-position`, `create-responsibility`, `create-permission` |
| Link or unlink structures                                   | `attach-…`, `detach-…`                                                            |
| Give a position, responsibility or permission               | `assign-position`, `assign-responsibility`, `assign-permission`                   |
| End an assignment                                           | `revoke`                                                                          |
| Exempt from a mandatory responsibility, and undo it         | `exclude-responsibility`, `revoke-exclusion`                                      |
| Suspend and reactivate                                      | `suspend`, `restore`                                                              |
| Change position                                             | `assign`                                                                          |
| Grant, withdraw or decline one tool                         | `tools --grant`, `--revoke`, `--decline`                                          |
| Manage contracts                                            | `contracts`                                                                       |

Running `bezotcorp_workforce` without a command prints the full syntax.

`forges`, `hr`, `inbox` and `tasks` always need `--organization-id`. `notes`
reads individual notes. `reflect --collaborator … --model …` consolidates
individual memory independently of any professional session or permissions.

Individual self-management (notes, requests for tools, HR requests and work
status) is not an assignable professional permission. It remains available to
members even when their job permissions have been suspended. Professional
communication and task actions still require effective graph permissions.
The trusted local CLI offers both kinds note editing, HR submission and cancellation,
work-status changes, message sending/reply and task delegation/updates. It is not
an authenticated employee-facing interface and does not establish a founder-only
confidential channel.

Sessions name their organization: `work --organization-id …` and
`editorial-session --organization-id … --collaborator …`. They only run for
an initialized artificial collaborator.

## Autonomous editorial teams

The scheduler lock and wake-up address belong to the organization. Each
collaborator still holds an individual session lock.

Use the existing explicit editorial options with a single collaborator, or
provide a JSON file with `--editorial-targets` for a mixed team:

```json
{
  "editor": {
    "project_root": "/srv/editor/site",
    "repository": "/srv/editor/site",
    "upstream": "organization/site",
    "fork": "editor/site",
    "forge": "github"
  }
}
```

```sh
bezotcorp_workforce work --organization-id <organization> \
    --team editor,assistant --model <model> --interval 300 \
    --editorial-targets /srv/workforce/editorial-targets.json
```

Every configured key must belong to the team. Other team members retain
ordinary sessions. Paths are resolved relative to the process working
directory unless absolute. The forge name refers to the collaborator's
existing professional forge registry, not a credential in the JSON file.
The identity is resolved again for every editorial visit. Removing a forge
identity prevents subsequent editorial visits from using it. Graph
permissions continue to authorize individual actions.

Use separate standalone clones for collaborators. The configuration is
read at startup; restart the scheduler to change its target mapping.

Contract reads with both `--id` and `--organization-id` reject contracts
belonging to another organization. Unscoped reads remain available to the
trusted local operator; the CLI is not an authentication boundary.

## Effective position changes

`assign --starts-at YYYY-MM-DD` selects the positions held on that date
and ends the replaced assignments on the first day of the new assignment.
Without the option, the effective date is today. The administrative decision
is recorded when made, independently of its effective date. Existing
independent assignments are not copied or removed. Recruitment never resumes
an assignment that has a recorded revocation.

A position with an already recorded future revocation can be replaced
earlier, provided it is still effective on the new replacement date.
The previous revocation date remains in the administrative history.

## Administrative commit receipts

Graph-backed decisions that require a collaborator notification write a
receipt in the same TypeDB transaction as the operation. The local journal
names that receipt. Recovery can therefore repeat the original notification
when the commit is confirmed, using the same event identifier. If no receipt
is visible, recovery sends only a generic refresh, never a success assertion.
Local filesystem decisions retain generic recovery.
Receipts are retained in the graph.
A repeated task delegation also retries its attention notification without
creating a second task.

Editorial submission recovery runs only during an authorized submission.
Draft inventory requires the list_drafts permission. A collaborator without
editorial rights retains ordinary session tools. A worker attention failure
is retried without terminating the entire scheduler. The scheduler also
rescans effective organizational access every 30 seconds between visits.
It wakes workers whose positions, responsibilities or permission sources
changed, including changes resulting from scheduled starts and expiry.
This comparison is only a wake-up signal; it is not an authorization cache.

An editorial mission freezes its source draft until submission completes.
Repeated submissions return the recorded pull request. Interrupted content
preparation accepts only changes to the mission document and blog index;
other changes are refused. Commit recovery verifies the recorded message,
identity and ancestry. A failed pull request creation is checked against
the forge before reporting failure.

Pull request lookup uses the forge API for every authentication method,
including GitHub CLI tokens. Recovery verifies the exact fork, branch, base
branch and commit. Pagination is checked for repeated records. Push verifies
the remote branch tip before creating a pull request; creation is followed
by the same pull request verification used during recovery.

Organizational ownership is established by the creation decision and is
not released by detaching a service, position or responsibility. Permissions
remain global technical capabilities. Effective assignment dates, rather than
decision dates, determine historical assignment validity. A position must
remain attached to the organization to appear among held positions.

Task notifications are persisted in the same board update as the task itself.
The scheduler retries undelivered notifications in its organization. Delivery
is at least once; attention deduplicates retained event identifiers. Repeating
an identical HR resolution retries attention without recording another experience.

Contract creation accepts only a proposal. Restored histories must obey the
same transition and chronology rules as new decisions, with unique event
identifiers. Proposals and transitions also use the administrative commit
receipt mechanism when notifying the concerned collaborator. Repeating an identical task transition by its authorized actor
is safe after an interrupted response.

New assignments and exclusions are rejected if their effective start predates
the decision. A new position assignment requires an organizational attachment
on its effective start date. A position reached through several services is
reported once per assignment. Historical structural links are considered only
from the UTC day of their creation; conflicting ownership cannot authorize
structural changes.

Editorial sessions first verify current permissions, then resolve the forge
identity and repository only if professional editorial tools are available.
The push targets the captured commit and checks the configured push endpoint.
Pull request recovery also verifies the base repository and rejects unbounded
pagination. Task boards, attention checkpoints, forge identities, drafts and
missions are validated when restored. Repeating an identical task transition
preserves its stored date and order. Identical HR requests and resolutions
retry recording their original experience and resolution notifications.

Memory consolidation processes the oldest observations within the prompt budget
and keeps observations not yet processed. Memories, notes and lived experience
are not filtered by current professional permissions. Authorization controls
access to resources and actions, not recollection. Durable memories omitted
from the prompt are preserved, and a failed observation save does not alter
the in-memory state. Organizational storage boundaries apply to resources,
not cognitive state. Reflection can also run without an active position.
HR request contents and raw failed-action diagnostics are not retained as
durable observations. Restored notes, messages, observations and memory entries
are validated before use; tool request resolutions cannot predate submission.

Mailbox and HR records persist pending delivery markers alongside the source
record. The scheduler retries these operations for its workers. Delivery is
at least once; an interruption after delivery but before confirmation can
repeat an event. Catalog reads use the same effective structural dates as
permission resolution. Session result history preserves acquired information when effective
permissions or work status change; new actions still require current authorization.
Oversized tool results can be read using `read_session_result` with the returned
result identifier and byte offset. The cache is local to the current session,
bounded to six oversized results and 2 MiB in total, and explicitly reports
whether the entire result was retained. Reading a cached page does not repeat
an external operation or grant new resource access.

The graph administration CLI accepts an optional `--date YYYY-MM-DD` on
structural detachments and assignment or exclusion revocations. Without it
the decision takes effect today. The graph refuses retroactive revocations,
and a future revocation can be advanced but not postponed by another
revocation. Immediate security suspensions and restorations do not accept a
calendar date. The access view accepts `--offset` for tool request history.

## Retention and external operations

Read mailbox messages and terminal tasks are copied into an immutable archive
after their pending notifications have been delivered. The active copy is
removed only after the archive copy is persisted. Listing and reading both
stores deduplicate identifiers, so interruption between those writes does not
lose the record. Archived messages can still be replied to; archived tasks
remain visible to their participants and accept identical terminal retries,
but cannot be changed. Task lists prioritize active-board items, followed by
archived tasks. Active unread messages and outstanding tasks remain bounded:
the system does not silently discard them. Archives are not subject to
automatic expiry.

Resolved HR requests are archived only after their pending experience and
notification records have been persisted. Resolved tool requests retain their
individual identifiers and are archived in the originating organization's
professional directory. Active and archived requests share paginated lists;
archived HR records remain readable and accept identical terminal retries.
Neither request store silently evicts resolved records to make space. Tool
request storage uses identifiers on every record; no historical format
conversion is provided.

Editorial submission pushes the recorded mission commit, checks the remote
branch again before creating a pull request, and verifies the returned
submission against the mission. Session checkpoints prevent starting new
side effects when authority or budget has changed; they cannot retract a
request already in flight.

Web access denies additional reserved and non-public address ranges,
including IPv4-mapped IPv6 addresses. Explicit administrator-configured host
exceptions remain possible. Authenticated subprocess diagnostics do not
forward raw standard error into the session.

## Direct contact with direction

An individual may contact the designated direction recipient without a
professional assignment, contract or permission, regardless of collaborator
kind. A request is not a finding of misconduct and cannot trigger discipline.
The direction contact is designated by the trusted service operator, not by
the sender or a line manager. Existing records bind both identities; changing
the configured direction does not make old records visible to the successor.

Direct contact is separate from the trusted legacy operator CLI and
organizational HR storage. It is not exposed as an unauthenticated operator
action or a normal mailbox. Model tools use the optional authenticated client. The Unix service accepts exactly
one bounded JSON request per local socket connection. Its identity comes
from a signed EdDSA JWT issued by the configured external identity provider.
Issuer, deployment-specific audience, signature, expiration, not-before,
issued-at and maximum five-minute lifetime are checked. The subject is the
immutable registered collaborator graph UUID. There is no actor override
or role asserted by the client. The service rechecks registration in the
graph and only the owner and designated recipient can read the relevant
record. Only the owner can cancel; only the designated recipient can respond.
No record is automatically erased when a position ends or capacity is reached.
No sensitive fields are copied into organizational logs or attention. The
authenticated individual may remember information they actually acquire.

### Deployment trust boundary

The feature is off until the operator explicitly starts the service. In
production it must run under a dedicated Unix service account, not the
employee accounts or the general Workforce operator account. The private
storage must be a pre-created canonical absolute directory owned by that
account, mode 0700, outside the Workforce registry. Startup rejects a root-owned
private store or one owned by the registry owner. Records are mode 0600.
All storage and socket ancestors must be owned by the service account or
root and must not be group/world writable. The separate socket directory
must be owned by the service account; its group and traversal permissions
must be set by the operator to allow only intended client accounts. The socket
is mode 0660. Clients must use the configured absolute socket path and expected
service UID. The verification key is a trusted Ed25519 public PEM file
whose directory and permissions are checked. Keep the signing key with the
external issuer; Workforce never generates or holds it.

Start the trusted service using `direct-contact-service --private-root
<path> --socket <path> --verification-key <pem> --issuer <issuer>
--audience <deployment-specific-audience> --direction <registered-key>`.
Registry and graph configuration are supplied by the operator. Supply a
request JSON object over stdin to `direct-contact-request --socket <path>
--service-uid <uid>`; never put credentials in CLI arguments, logs, prompts,
or saved scripts. Its envelope has `token` and `operation`. Operations
are `list`, `list_updates`, `list_active`, `list_archived` (offset),
`read` (id), `submit` (subject, message), `cancel` (id, reason),
`respond` (id, accepted, response), and `acknowledge` (id, current status). The client must
obtain a current short-lived token from the trusted issuer.

The service does not provision credentials; configured model schedulers
can wake individual sessions for private updates. It does not protect against a compromised issuer,
service account, root administrator, or client account. Records are protected
by OS isolation rather than encrypted at rest; configure encrypted storage
and restricted backups where appropriate. Unix-only, no external listener;
a network-facing client would need a separate authenticated TLS gateway.
The socket has its own service-owned lifetime lock and device/inode marker.
A matching stale socket is recovered under that lock; an unrecognized entry
is refused and must be inspected by the operator after confirming the service
is stopped. Per-record limits and disk
exhaustion reject writes rather than deleting existing reports.

## Individual autonomous sessions

`individual-session --collaborator <key> --model <name>` runs an artificial
collaborator's individual session independently of any organization, job or
contract. It uses the same individual session lock, persona, notes, acquired
memory, lived experience and resource budget as professional sessions. Only
individual operations (including the authenticated private client when
configured), voluntary work status and session completion are available.
There is no professional resource environment or implicit access to a former
employer's resources; recollection is not a resource permission. Individual
sessions and professional sessions use the same persistent note and work-status
operations. The trusted operator schedules or launches the session; a separate
identity provider and trusted session client are required for direct-contact
tools (see the optional integration below).

## Position reporting hierarchy

A reporting relationship belongs to one organization and connects two
positions, superior and subordinate. It is not a classification of humans
or artificial collaborators. The same rules apply to both kinds.

An authorized administrative decision creates or revokes the relationship.
The two positions must be owned by and currently attached to that organization.
The graph rejects self-reporting, duplicate effective links and cycles. All
hierarchy changes replace a shared organization revision in their write
transaction to conflict with concurrent hierarchy edits. Revoked links are
retained with their decision date and reason. A detached position makes its
reporting links ineffective while detached; a later reattachment can make an
unrevoked link effective again. Cycles are checked even through detached posts.
The initial editorial catalog creates its editor-in-chief reporting link
only when both default posts are newly created, and never reinstates a link
that an administrator has removed.

Current position assignments determine the participants of the reporting link.
A vacant or expired position has no current holder; a collaborator never
reports to themselves. A person holding several posts may have different
reporting relationships depending on the role. The direct relationships,
including position identifiers, are shown in professional contexts and
colleague discovery and participate in scheduler change detection. They do
not create or inherit permissions, grant access to confidential records or
turn a task delegation into an automatic disciplinary act.

The trusted administration CLI offers `hierarchy` (optionally at a date
and for a collaborator), `attach-reporting` with superior and subordinate
position IDs, and `detach-reporting` with the reporting link ID. Mutations
use the usual organization administration permission and decision audit.

The fresh graph schema includes the reporting relation and an organization
hierarchy revision. No existing database migration is provided.

## Internal regulations and disciplinary records

The authenticated direct-contact service also supports internal governance.
These are independent private records in the service-owned directory,
locked and written through the same per-record storage mechanism. Direct reports are
not copied into these records automatically. Human and artificial
collaborators use the same operations, identity checks and case transitions.

The envelope operation is `{"type":"governance","operation": ...}`.
The inner operation uses the following types and fields:

- `publish_regulation`: organization, effective_from, policy. The policy
  contains title, rules (code, text, sanctions), and sanctions (code,
  description), ordered from lowest to highest severity. Rules refer to the
  declared sanction codes; no default misconduct or sanction is invented.
- `list_regulations`: organization, offset; `read_regulation`: id.
- `open_case`: organization, subject, occurred_on, rule, allegation,
  evidence. The allegation and evidence are visible to the subject.
- `list_cases`, `list_active_cases`, `list_archived_cases`: offset;
  `read_case`: id.
- `case_action`: id, expected_revision, action. The action is an object tagged with type:
  response (text), proposal (sanction or null, reason), subject_review
  (contest, text), assign_reviewer (reviewer), independent_review (sanction
  or null, reason), finalized (reason), dismissed (reason), replace_reviewer
  (reviewer, reason), appeal (text), assign_appeal_reviewer (reviewer, reason),
  replace_appeal_reviewer (reviewer, reason), or appeal_review (sanction or null, reason).
- `list_updates`: offset, returning unread case summaries only;
  `acknowledge_case`: id, revision, explicitly acknowledging a read revision.

A regulation is immutable and takes effect at the earliest on the next
calendar day; versions are published in increasing effective-date order per
organization. Each case refers to the version applicable on the alleged
occurrence date. Publication does not validate the legality or enforceability
of a regulation or its sanctions.

The configured direction must have current organizational administration
permission to open and conduct a case. A subject can read and respond to
their own case even after their organizational assignment ends, as long as
their identity remains provisioned. Neither the subject nor the author can
act as the independent reviewer. A reviewer must hold current administration
permission in the organization. Reviewer independence beyond these identity
and permission checks must be verified by the operator.

The subject's response precedes any proposal. The subject can contest the
proposal, in which case a distinct reviewer must review it and cannot increase
the proposed sanction. A case may be dismissed without an adverse outcome.
Finalization records the reviewed proposal and reason only; it performs no
employment, assignment, suspension, permission or memory operation. No
timeout, unattended process or model makes a disciplinary decision.

The service records authenticated actors and event dates, validates the
entire persisted event sequence, rejects backward event dates and refuses
invalid transitions. The graph permission check and private file write are
not a distributed transaction. Subject access does not imply access to other
cases or the original private reports.

Each case exposes its revision, the caller's unread status and whether a
procedural action is expected from the caller. Acknowledgements are private,
monotonic and explicit. Reading does not acknowledge the case; a concurrent
new revision remains unread. Lists return summaries without allegations or
evidence. The private service is the source of updates, not the general
organizational mailbox. Case actions require the current revision, rejecting
stale decisions rather than applying them to newly changed records.

A reviewer may be replaced before their review with an explicit reason.
The replacement must be authorized and cannot be a previous reviewer, the
subject or the author. A replaced reviewer loses access to subsequent case
reads. A subject may appeal a finalized proposal; a newly appointed reviewer
who has not participated in the earlier review can uphold or reduce it.
The appeal review records its recommendation without execution. Technical
bounds limit each review stage to four replacements and the case history
to 24 events; storage exhaustion refuses changes instead of erasing history.
Notification polling is available through the authenticated endpoint and
scheduled individual sessions; external human notification delivery,
credential provisioning, and retention policy remain separate integrations.
This is an internal record workflow, not a
substitute for the applicable legal process.

## Authenticated everyday operations

The same authenticated local endpoint also carries individual and professional
operations. The caller never supplies their own collaborator key, directory,
kind, or CLI command: the service resolves the immutable subject of the
verified token to the registered identity. For professional actions the
envelope is `{"type":"professional","organization":...,"operation":...}`.
The inner operation accepts list_collaborators, list_messages, read_message,
send_message, reply_message, list_tasks, read_task, delegate_task and
update_task, with the same fields as the corresponding professional tools.
List operations take an explicit offset. Every action, including reads,
checks the corresponding effective permission in the selected organization.
The model-session and trusted CLI communication paths share the same checks.
A recipient must still belong to that organization; a messaging relationship
does not automatically confer a task or reporting relationship.

The same professional envelope also supports `list_tool_requests` (offset),
`request_tool` (name, reason), `list_hr_requests` (offset), `read_hr_request`
(id), `request_hr_interview` (subject, message) and `cancel_hr_request`
(id, reason). These are requests on the authenticated collaborator's own
behalf, not decisions over other collaborators. Current membership is required,
but no particular position or tool permission is required. Model sessions and
human clients use the same implementation. Tool request listings are paginated
and reconcile decisions against current graph permissions.

The individual envelope is `{"type":"individual","operation":...}`.
It accepts list_notes (offset), read_note (id), create_note (title, content),
update_note (id, title, content), delete_note (id), work_status, and
set_work_status (status, reason). Only the authenticated individual's own
directory is opened and the existing individual session lock is held, so
concurrent sessions cannot overwrite their notes or work status. No
organizational authorization, including direction, can select another
individual's memory through this interface. Long-term memory and personal
experience are not exposed by this endpoint.

The service account needs the minimum OS permissions necessary for the
enabled operations, while ordinary clients must not have direct write access
to other collaborators' directories, the registry, graph credentials or
private service files. The trusted operator remains responsible for this
deployment isolation, issuing identity-bound short-lived tokens and
protecting the issuer. The graph permission check and filesystem write are
not a distributed transaction. Model sessions retain their trusted operator execution path; they are not
given bearer tokens in prompts or model-visible storage. Their optional
private-contact client is described below. No automatic credential broker
is introduced.

## Private contact from model sessions

The trusted session runtime can optionally use the authenticated service
without exposing tokens to inference. Configure
`BEZOTCORP_WORKFORCE_CONTACT_SOCKET`, `BEZOTCORP_WORKFORCE_CONTACT_SERVICE_UID`,
`BEZOTCORP_WORKFORCE_CONTACT_CREDENTIAL_ROOT` and
`BEZOTCORP_WORKFORCE_CONTACT_CREDENTIAL_UID`. The external issuer or trusted
credential provisioner must publish a current token for each enabled
individual in `<credential-root>/<graph-id>.jwt`. Use a canonical absolute
credential directory outside the registry and any model-accessible workspace,
owned by the configured UID (or a trusted root ancestor), with private
credential files. The operator must arrange refresh before expiration;
Workforce neither issues nor refreshes JWTs. Tokens are read at the point
of use and requests bind the expected session identity to the authenticated
token subject. A mismatched token is refused before any operation.

When configured and accessible, the personal direct-contact tools become
available in individual and professional sessions without a job permission.
They can submit, read, list and cancel direct requests; respond when they
are the designated direction recipient; read or acknowledge authorized case
records and regulation versions; respond, contest or appeal as the subject;
and record a review when assigned as the independent or appeal reviewer. They do not expose administrative case opening,
direction's sanction proposals, reviewer assignment or disposition to unattended model
sessions. The service still applies the identical authorization rules to each
operation. If configuration is absent or invalid the optional integration
does not disable unrelated work. Responses are available to the authenticated
individual and may be remembered as lived experience, but credentials are
never included in context, memory or tool errors.

This does not provision an issuer or guarantee credential refresh or
deployment isolation. Keep issuer credentials, token files and service
storage outside model-accessible paths. The user-facing CLI remains
available for authenticated operations that are not model tools.

### Private notification wake-ups

The scheduler polls the authenticated private endpoint at startup and every
30 seconds after the previous scan completes. It receives only two opaque
change signals, derived from visible direct contact requests or responses
and unread case revisions. Neither signal is a reading receipt or a source
of authority. No case content, identifiers or credentials enter professional
attention records. A changed signal starts an individual session using the
personal session lock, even without an active organizational assignment.
Unchanged signals do not cause repeated sessions; a failed session is retried
on a later scan. Delivery checkpoints are kept in the service-owned private root, not in an
organizational directory. Only the individual can acknowledge a case.

When a scheduled professional session has no verified membership or no
usable tools, it runs an individual session instead, without opening the
professional environment or editorial clone. Model scheduling remains a
technical execution facility for artificial collaborators, not an additional
organizational right; the same private endpoint operations are available
to authenticated human collaborators.

### Bounded private document reads

The authenticated `read_document_page` operation accepts a document selector
(`direct_contact`, `case` or `regulation`, with its identifier), a UTF-8 byte
`offset` and an optional `stamp`. Start at offset zero without a stamp;
continue with exactly the returned next_offset and stamp until next_offset
is null. Each page contains at most 2048 bytes of the readable JSON document.
A changed document requires restarting from zero. Each page is independently
authorized; a previous page or stamp never grants access. The three model
read tools use this operation so a large allegation, regulation or history
cannot be replaced entirely by a truncation marker. Full document reads remain
available through the authenticated service. Mutations return compact summaries;
read explicitly to retrieve their documents. Direct contact listings contain
at most three entries per page and report the total count.

Designated direction recipients and assigned independent or appeal reviewers
may use their corresponding model tools under the same service-side actor,
revision and authorization checks as authenticated human callers. These tools
record a response or recommendation; they never execute sanctions or change
contracts or graph permissions.

### Structural revocation dates

An effective structural attachment or reporting link may have a future
revocation advanced to today or another earlier future date. The graph
retains the same relationship identifier and records the former and new
revocation dates in the administrative decision history. An already effective
revocation cannot be postponed or reversed by this operation. Reattachment is
a distinct relationship. Assignment, exclusion, structural and reporting
revocations cannot be backdated before the current UTC decision day.

### Independent private records and logical archives

The private root contains service-owned 0700 directories for contacts,
regulations and cases, each holding one 0600 JSON file per identifier.
There is no aggregate record-count or aggregate JSON-size limit; individual
records retain their existing content and size limits. Startup validates
records and reconstructs lightweight listing and notification indexes. A
normal write changes only one record: a private temporary file is fully
written and synchronized before an atomic rename, followed by directory
synchronization. An interrupted unpublished temporary file may be discarded
under the service lifetime lock. The in-memory index changes immediately
after publication, even if directory synchronization reports an uncertain
outcome. Existing aggregate private documents are explicitly refused; this
layout requires a fresh private root and performs no conversion or deletion.

Active and archived listings are logical views, not separate copies or
permissions. Resolved direct contacts and finalized, dismissed or appeal-
resolved cases are archived. A finalized case remains appealable by its
subject; a valid appeal returns the same record to the active view. All
private records remain accessible according to the same current authorization
checks, including unread archived records. No automatic expiry is imposed.

Direct contact updates have explicit per-participant acknowledgements. Each
resolution marks the other participant's update unread; the actor's own
receipt is independent. Acknowledging requires the exact current status and
never marks another participant's update read. Reading, listing, archiving
and scheduler delivery do not imply acknowledgement. The model tools expose
active, archived and unread views for both contacts and cases. Case summaries
also indicate whether the authenticated subject can appeal.

### Coordinated private delivery

A scheduler acquires the individual's shared session lock before requesting
an opaque notification delivery ticket. It retains the lock through inference
and completion of the ticket, independently of any organization's scheduler
lock. Other schedulers using the same registry cannot deliver the same update
concurrently. The service persists the exact offered change signals in a
separate per-identity delivery checkpoint after a successful session. A
change arriving during inference is not included in that checkpoint and can
wake a later session. Failed or interrupted sessions have no completed
checkpoint; a later holder of the personal lock replaces an abandoned offer.
Technical ticket and delivery operations are not model tools and do not mark
any contact or case as read. They never select another identity. Delivery
checkpoints survive a normal service restart; a crash before durable
completion may cause at-least-once delivery. This is coordination for
schedulers sharing one registry and local private service, not a distributed
lease protocol across independent deployments.

### Filesystem and transport recovery

On Unix the professional archive directory and its parent are synchronized
before the active mailbox or task copy is removed. Retrying an existing
archive copy synchronizes publication again. Active mailbox and task-board
replacements also synchronize the containing directory on Unix. Other
platforms retain atomic replacement and duplicate recovery but have no added
directory-entry durability guarantee. Reads of active and archived records
are bounded before allocation and refuse visible non-regular entries.

The local private endpoint refuses oversized response frames with a generic
error rather than silently dropping the response. Its socket marker is
written under a separate lifetime lock and a normal shutdown removes only
the socket it created. If interruption precedes durable marker publication,
the unknown socket is intentionally not removed automatically.
