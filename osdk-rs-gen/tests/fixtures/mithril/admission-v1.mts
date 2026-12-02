// Admission ontology: before a bot or worker starts an activity, its resources, disk, folder,
// permissions and tier are checked and recorded as objects, and one decision admits, defers or refuses it.
// Design: docs/design/admission.md (Organizer Item 1487; Jun 2026-12-02 「owner 承認も最小で進む様にして.
// bots, worker が活動を進める前に、resource, disk, folder, 権限, などを全て ontology sdk, mts, actions で確認制御して進めるように」).
// Authored source (ADR 0055): this @osdk/maker 0.94.0 module is the source of truth. The .mith,
// IR and provenance are generated from it for interop. Regenerate them with
//   node packages/ontology-as-code/src/cli.ts import-mts --input ontology/osdk/admission-v1.mts --output ontology/osdk
// The importer loads this module inside defineOntology('mithril.fund.'), which is the API
// namespace; apiNames below carry no namespace.
//
// Lifecycle:
//   admissionRequest  requested → released
//   checks            recorded once per request (ok | defer | refuse), never changed afterwards
//   admissionDecision admit | defer | refuse (fixed by the deciding action), valid until validUntil
//                     and only for the plan digest it was decided for
//   folderLease       claimed | reused | held-by-other | unavailable → released
// defer = try again later (e.g. capacity full); it never asks the owner. refuse = a precondition
// cannot hold for this observation. Only Tier 0 steps go to owner approval, through act approve.
import {
  defineCreateObjectAction,
  defineLink,
  defineModifyObjectAction,
  defineObject,
} from '@osdk/maker';

const text = (value: string) => ({ type: 'staticValue', staticValue: { type: 'string', string: value } }) as const;

// Who wants to start what, on which host. One per `act admit` (or `act admit-precheck`) run.
export const admissionRequest = defineObject({
  apiName: 'admissionRequest',
  displayName: 'Admission request',
  pluralDisplayName: 'Admission requests',
  titlePropertyApiName: 'label',
  primaryKeyPropertyApiName: 'id',
  properties: {
    id: { type: 'string' }, // adm-<timestamp>-<random>
    label: { type: 'string' },
    activityId: { type: 'string' }, // the work-control activity; empty for a bot precheck
    actorKind: { type: 'string' }, // bot | worker | session
    actorName: { type: 'string' }, // bot name (a worker names the bot that dispatched it)
    actorSessionId: { type: 'string' },
    host: { type: 'string' }, // local | vke
    intendedSteps: { type: 'string' }, // canonical JSON: id, kind, target type, target id, action per step
    planDigest: { type: 'string' }, // sha256 of the steps the decision covers
    paths: { type: 'string' }, // canonical JSON array of folders the steps touch
    state: { type: 'string' },
    requestedAt: { type: 'timestamp' },
    releasedAt: { type: 'timestamp' },
    releaseReason: { type: 'string' },
  },
});

// Worker slots, live agents, memory/swap, internal disk floor and (when needed) inference reachability.
export const resourceCheck = defineObject({
  apiName: 'resourceCheck',
  displayName: 'Resource check',
  pluralDisplayName: 'Resource checks',
  titlePropertyApiName: 'rule',
  primaryKeyPropertyApiName: 'id',
  properties: {
    id: { type: 'string' }, // <request id>.resource
    admissionId: { type: 'string' },
    result: { type: 'string' }, // ok | defer | refuse
    rule: { type: 'string' },
    workers: { type: 'integer' },
    liveAgents: { type: 'integer' },
    internalFreeMiB: { type: 'integer' },
    swapMiB: { type: 'integer' },
    inferenceReachable: { type: 'string' }, // yes | no | not-needed
    source: { type: 'string' }, // the command that produced the facts
    facts: { type: 'string' }, // canonical JSON, verbatim from the source
    checkedAt: { type: 'timestamp' },
  },
});

// The storage root of one path the activity touches (org_decide.py storage).
export const diskCheck = defineObject({
  apiName: 'diskCheck',
  displayName: 'Disk check',
  pluralDisplayName: 'Disk checks',
  titlePropertyApiName: 'path',
  primaryKeyPropertyApiName: 'id',
  properties: {
    id: { type: 'string' }, // <request id>.disk<n>
    admissionId: { type: 'string' },
    path: { type: 'string' },
    storageRoot: { type: 'string' },
    mounted: { type: 'boolean' },
    freeMiB: { type: 'integer' },
    floorMiB: { type: 'integer' },
    result: { type: 'string' },
    rule: { type: 'string' }, // storage.ok | storage.unregistered | storage.below-floor | storage.unmounted | ...
    source: { type: 'string' },
    facts: { type: 'string' },
    checkedAt: { type: 'timestamp' },
  },
});

// The WorkArea lease for one folder (org_workarea.py claim / release).
export const folderLease = defineObject({
  apiName: 'folderLease',
  displayName: 'Folder lease',
  pluralDisplayName: 'Folder leases',
  titlePropertyApiName: 'path',
  primaryKeyPropertyApiName: 'id',
  properties: {
    id: { type: 'string' }, // <request id>.folder<n>
    admissionId: { type: 'string' },
    path: { type: 'string' },
    leaseKind: { type: 'string' }, // git-worktree | agent-scratch | ...
    holder: { type: 'string' }, // the bot holding the lease
    state: { type: 'string' },
    result: { type: 'string' },
    rule: { type: 'string' },
    source: { type: 'string' },
    facts: { type: 'string' },
    claimedAt: { type: 'timestamp' },
    releasedAt: { type: 'timestamp' },
  },
});

// The connector or scope one step needs, and whether the actor owns or is delegated the target.
export const permissionCheck = defineObject({
  apiName: 'permissionCheck',
  displayName: 'Permission check',
  pluralDisplayName: 'Permission checks',
  titlePropertyApiName: 'need',
  primaryKeyPropertyApiName: 'id',
  properties: {
    id: { type: 'string' }, // <request id>.perm<n>
    admissionId: { type: 'string' },
    stepId: { type: 'string' },
    need: { type: 'string' }, // github | linear | slack | google | orca | owner:<kind> | ontology:<type>
    scope: { type: 'string' }, // e.g. repo (gh token scope), the connector name, the owner target
    connected: { type: 'boolean' },
    permissionOwner: { type: 'string' }, // who can grant it (connector: the owner; target: its owning bot)
    result: { type: 'string' },
    rule: { type: 'string' },
    source: { type: 'string' },
    facts: { type: 'string' },
    checkedAt: { type: 'timestamp' },
  },
});

// The decision with every fact and the rule that decided it. Valid for its plan digest until validUntil.
export const admissionDecision = defineObject({
  apiName: 'admissionDecision',
  displayName: 'Admission decision',
  pluralDisplayName: 'Admission decisions',
  titlePropertyApiName: 'rule',
  primaryKeyPropertyApiName: 'id',
  properties: {
    id: { type: 'string' }, // <request id>.decision
    admissionId: { type: 'string' },
    activityId: { type: 'string' },
    decision: { type: 'string' }, // admit | defer | refuse
    rule: { type: 'string' }, // the rule(s) that decided
    rules: { type: 'string' }, // canonical JSON: every rule with its verdict and facts
    ownerApprovalSteps: { type: 'string' }, // canonical JSON array: the Tier 0 steps (only these need the owner)
    planDigest: { type: 'string' },
    retryAfterMinutes: { type: 'integer' }, // defer only
    deferredActivityId: { type: 'string' }, // the host queue row created for this defer
    deferredQueueResult: { type: 'string' }, // canonical JSON: enqueued/deduped, suppressed, no session, or source failure
    decidedAt: { type: 'timestamp' },
    validUntil: { type: 'timestamp' },
  },
});

// Every check, lease and decision belongs to one request (foreign key admissionId).
export const admissionResourceChecks = defineLink({
  apiName: 'admissionResourceChecks',
  one: { object: admissionRequest, metadata: { apiName: 'resourceChecks', displayName: 'Resource checks', pluralDisplayName: 'Resource checks' } },
  toMany: { object: resourceCheck, metadata: { apiName: 'admissionRequest', displayName: 'Admission request', pluralDisplayName: 'Admission requests' } },
  manyForeignKeyProperty: 'admissionId',
});
export const admissionDiskChecks = defineLink({
  apiName: 'admissionDiskChecks',
  one: { object: admissionRequest, metadata: { apiName: 'diskChecks', displayName: 'Disk checks', pluralDisplayName: 'Disk checks' } },
  toMany: { object: diskCheck, metadata: { apiName: 'admissionRequest', displayName: 'Admission request', pluralDisplayName: 'Admission requests' } },
  manyForeignKeyProperty: 'admissionId',
});
export const admissionFolderLeases = defineLink({
  apiName: 'admissionFolderLeases',
  one: { object: admissionRequest, metadata: { apiName: 'folderLeases', displayName: 'Folder leases', pluralDisplayName: 'Folder leases' } },
  toMany: { object: folderLease, metadata: { apiName: 'admissionRequest', displayName: 'Admission request', pluralDisplayName: 'Admission requests' } },
  manyForeignKeyProperty: 'admissionId',
});
export const admissionPermissionChecks = defineLink({
  apiName: 'admissionPermissionChecks',
  one: { object: admissionRequest, metadata: { apiName: 'permissionChecks', displayName: 'Permission checks', pluralDisplayName: 'Permission checks' } },
  toMany: { object: permissionCheck, metadata: { apiName: 'admissionRequest', displayName: 'Admission request', pluralDisplayName: 'Admission requests' } },
  manyForeignKeyProperty: 'admissionId',
});
export const admissionDecisions = defineLink({
  apiName: 'admissionDecisions',
  one: { object: admissionRequest, metadata: { apiName: 'decisions', displayName: 'Decisions', pluralDisplayName: 'Decisions' } },
  toMany: { object: admissionDecision, metadata: { apiName: 'admissionRequest', displayName: 'Admission request', pluralDisplayName: 'Admission requests' } },
  manyForeignKeyProperty: 'admissionId',
});

type Fixed = Record<string, ReturnType<typeof text>>;
const only = (objectType: { properties?: Record<string, unknown> }, keep: readonly string[], fixed: Fixed = {}) => ({
  excludedProperties: Object.keys(objectType.properties ?? {}).filter((name) => !keep.includes(name) && !(name in fixed)),
  nonParameterMappings: fixed,
});
const all = (objectType: { properties?: Record<string, unknown> }, fixed: Fixed = {}) =>
  only(objectType, Object.keys(objectType.properties ?? {}).filter((name) => !(name in fixed)), fixed);

export const requestAdmission = defineCreateObjectAction({
  objectType: admissionRequest, apiName: 'request-admission', displayName: 'Request admission',
  ...only(admissionRequest, ['id', 'label', 'activityId', 'actorKind', 'actorName', 'actorSessionId', 'host', 'intendedSteps', 'planDigest', 'paths', 'requestedAt'],
    { state: text('requested') }),
});
export const releaseAdmission = defineModifyObjectAction({
  objectType: admissionRequest, apiName: 'release-admission', displayName: 'Release admission',
  ...only(admissionRequest, ['releasedAt', 'releaseReason'], { state: text('released') }),
});

// Checks: recorded once by the controller, from the named source's output.
export const recordResourceCheck = defineCreateObjectAction({ objectType: resourceCheck, apiName: 'record-resource-check', displayName: 'Record resource check', ...all(resourceCheck) });
export const recordDiskCheck = defineCreateObjectAction({ objectType: diskCheck, apiName: 'record-disk-check', displayName: 'Record disk check', ...all(diskCheck) });
export const recordPermissionCheck = defineCreateObjectAction({ objectType: permissionCheck, apiName: 'record-permission-check', displayName: 'Record permission check', ...all(permissionCheck) });
export const recordFolderLease = defineCreateObjectAction({
  objectType: folderLease, apiName: 'record-folder-lease', displayName: 'Record folder lease',
  ...only(folderLease, ['id', 'admissionId', 'path', 'leaseKind', 'holder', 'state', 'result', 'rule', 'source', 'facts', 'claimedAt']),
});
export const releaseFolderLease = defineModifyObjectAction({
  objectType: folderLease, apiName: 'release-folder-lease', displayName: 'Release folder lease',
  ...only(folderLease, ['releasedAt'], { state: text('released') }),
});

// The decision. Its verdict is fixed by the action the controller picks, never chosen by a parameter.
const decisionKeep = ['id', 'admissionId', 'activityId', 'rule', 'rules', 'ownerApprovalSteps', 'planDigest', 'retryAfterMinutes', 'deferredActivityId', 'deferredQueueResult', 'decidedAt', 'validUntil'] as const;
export const decideAdmission = defineCreateObjectAction({
  objectType: admissionDecision, apiName: 'decide-admission', displayName: 'Decide admission (admit)',
  ...only(admissionDecision, decisionKeep, { decision: text('admit') }),
});
export const deferAdmission = defineCreateObjectAction({
  objectType: admissionDecision, apiName: 'defer-admission', displayName: 'Defer admission',
  ...only(admissionDecision, decisionKeep, { decision: text('defer') }),
});
export const refuseAdmission = defineCreateObjectAction({
  objectType: admissionDecision, apiName: 'refuse-admission', displayName: 'Refuse admission',
  ...only(admissionDecision, decisionKeep, { decision: text('refuse') }),
});
// The queue runner returns after the defer decision exists. This action only updates the queue facts.
export const recordDeferredActivity = defineModifyObjectAction({
  objectType: admissionDecision, apiName: 'record-deferred-activity', displayName: 'Record deferred activity',
  ...only(admissionDecision, ['deferredActivityId', 'deferredQueueResult']),
});
