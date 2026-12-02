// Deferred work ontology (Ontology as Code, @osdk/maker). Organizer Item 1499, 2026-12-02.
// Repository copy of the Organizer queue in reports/ontology/oac/.ontology/deferred-work.mts.
// Admission defer creates a DeferredActivity. One host dispatcher resumes queued activities in
// priority order, only as many as the host has free agent slots, re-admitting each before it starts.
// Policy rows stay in the Organizer-owned deferred-work.records.mts. The append-only ledger lives at
// reports/deferred-work/queue.jsonl, and scripts/deferred_queue.mts is the argv-array runner.
// Authored source (ADR 0055). Regenerate the .mith, IR and provenance with
//   node packages/ontology-as-code/src/cli.ts import-mts --input ontology/osdk/deferred-work-v1.mts --output ontology/osdk
// The importer loads this module inside defineOntology('mithril.fund.').
import { defineCreateObjectAction, defineModifyObjectAction, defineObject } from '@osdk/maker';

export const deferredActivity = defineObject({
  apiName: 'DeferredActivity',
  displayName: 'Deferred activity',
  pluralDisplayName: 'Deferred activities',
  primaryKeyPropertyApiName: 'activityId',
  titlePropertyApiName: 'title',
  properties: {
    activityId: { type: 'string' },
    key: { type: 'string' }, // dedupe: one queued/dispatched activity per key
    title: { type: 'string' },
    kind: { type: 'string' }, // ResumeKind.kind
    bot: { type: 'string' }, // bot whose work this is (admission subject)
    hostId: { type: 'string' }, // local-mac | vke-orca-0
    item: { type: 'integer' },
    priority: { type: 'integer' }, // lower first; default from ResumeKind
    payload: { type: 'string' }, // JSON: kind-specific arguments
    admitArgs: { type: 'string' }, // JSON array: extra admission args (paths, needs, spawns)
    status: { type: 'string' }, // queued | dispatched | done | failed | cancelled
    attempts: { type: 'integer' },
    createdAt: { type: 'timestamp' },
    updatedAt: { type: 'timestamp' },
    lastResult: { type: 'string' },
  },
});

export const resumeKind = defineObject({
  apiName: 'ResumeKind',
  displayName: 'Resume kind',
  pluralDisplayName: 'Resume kinds',
  primaryKeyPropertyApiName: 'kind',
  titlePropertyApiName: 'kind',
  properties: {
    kind: { type: 'string' }, // resume-chat | send | run-automation | worker-start | reopen-dispatch
    defaultPriority: { type: 'integer' },
    spawnsWorkers: { type: 'boolean' }, // admission checks disk/swap/worker limits too
    doneWhen: { type: 'string' }, // sent | automation-gone | worker-started
    description: { type: 'string' },
  },
});

export const dispatchPolicy = defineObject({
  apiName: 'DeferredDispatchPolicy',
  displayName: 'Deferred dispatch policy',
  pluralDisplayName: 'Deferred dispatch policies',
  primaryKeyPropertyApiName: 'hostId',
  titlePropertyApiName: 'hostId',
  properties: {
    hostId: { type: 'string' },
    maxPerTick: { type: 'integer' }, // never resume more than this per tick, even with more free slots
    reserveSlots: { type: 'integer' }, // keep this many live-agent slots free for interactive owner chats
    maxAttempts: { type: 'integer' },
    redispatchAfterMinutes: { type: 'integer' }, // run-automation not gone after this -> requeue
  },
});

export const enqueueDeferred = defineCreateObjectAction({
  objectType: deferredActivity, apiName: 'enqueue-deferred', displayName: 'Enqueue deferred activity',
});
export const dispatchDeferred = defineModifyObjectAction({
  objectType: deferredActivity, apiName: 'dispatch-deferred', displayName: 'Dispatch deferred activity',
});
export const completeDeferred = defineModifyObjectAction({
  objectType: deferredActivity, apiName: 'complete-deferred', displayName: 'Complete deferred activity',
});
export const failDeferred = defineModifyObjectAction({
  objectType: deferredActivity, apiName: 'fail-deferred', displayName: 'Fail deferred activity',
});
export const cancelDeferred = defineModifyObjectAction({
  objectType: deferredActivity, apiName: 'cancel-deferred', displayName: 'Cancel deferred activity',
});
