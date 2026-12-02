// Organization/work-control objects for Orca items, bot messaging and memory, plus the
// external systems bots act on. Design and evidence: Organizer Items 1477 and 1486,
// activity act-20261202T022710-026ecf63 (refused by action-must-exist-in-ontology and
// step-must-name-object-and-action), and Owner's 2026-12-02 instruction to model Orca
// item creation, bot handoff and memory writes as ontology objects/actions.
//
// Authored source (ADR 0055): this @osdk/maker 0.94.0 module is the source of truth.
// Regenerate the .mith, IR and provenance with:
//   node packages/ontology-as-code/src/cli.ts import-mts --input ontology/osdk/org-objects-v1.mts --output ontology/osdk
//
// Action facts are fixed properties: destination identifies the affected system,
// restorable says whether the action can be undone, and authOperation names the
// authority-sensitive operation. Work-control still requires org_decide.py facts for
// `send`, `merge`, `deploy`, and `delete` steps; these fields give admission the
// object-level facts it checks before an actor proceeds.
import {
  defineCreateObjectAction,
  defineModifyObjectAction,
  defineObject,
} from '@osdk/maker';

const text = (value: string) => ({ type: 'staticValue', staticValue: { type: 'string', string: value } }) as const;
const bool = (value: boolean) => ({ type: 'staticValue', staticValue: { type: 'boolean', boolean: value } }) as const;

const actionFacts = (destination: string, restorable: boolean, authOperation: string) => ({
  destination: text(destination),
  restorable: bool(restorable),
  authOperation: text(authOperation),
});

type Fixed = Record<string, ReturnType<typeof text> | ReturnType<typeof bool>>;
const only = (objectType: { properties?: Record<string, unknown> }, keep: readonly string[], fixed: Fixed = {}) => ({
  excludedProperties: Object.keys(objectType.properties ?? {}).filter((name) => !keep.includes(name) && !(name in fixed)),
  nonParameterMappings: fixed,
});

// An Organizer/Orca work item. Status includes open, done and cancelled so the same
// object and update action cover set, complete and cancel.
export const orcItem = defineObject({
  apiName: 'orcItem',
  displayName: 'Orca item',
  pluralDisplayName: 'Orca items',
  titlePropertyApiName: 'title',
  primaryKeyPropertyApiName: 'id',
  properties: {
    id: { type: 'string' }, // organizer:1486
    botSlug: { type: 'string' },
    title: { type: 'string' },
    status: { type: 'string' }, // open | done | cancelled
    doneMeans: { type: 'string' },
    destination: { type: 'string' },
    restorable: { type: 'boolean' },
    authOperation: { type: 'string' },
    createdAt: { type: 'timestamp' },
  },
});

// A bot-to-bot message. handoff, question and status are message types, alongside
// dispatch and the outcome/decision types used by Orca orchestration.
export const orcMessage = defineObject({
  apiName: 'orcMessage',
  displayName: 'Orca message',
  pluralDisplayName: 'Orca messages',
  titlePropertyApiName: 'subject',
  primaryKeyPropertyApiName: 'id',
  properties: {
    id: { type: 'string' }, // msg_xxx
    senderBot: { type: 'string' },
    recipientBot: { type: 'string' },
    type: { type: 'string' }, // status | handoff | question | dispatch | merge_ready | escalation | decision_gate | worker_done
    subject: { type: 'string' },
    destination: { type: 'string' },
    restorable: { type: 'boolean' },
    authOperation: { type: 'string' },
    sentAt: { type: 'timestamp' },
  },
});

// A durable fact a bot records in memory. Forget changes state; it does not delete
// the historical fact.
export const botMemoryFact = defineObject({
  apiName: 'botMemoryFact',
  displayName: 'Bot memory fact',
  pluralDisplayName: 'Bot memory facts',
  titlePropertyApiName: 'fact',
  primaryKeyPropertyApiName: 'id',
  properties: {
    id: { type: 'string' },
    botSlug: { type: 'string' },
    fact: { type: 'string' },
    state: { type: 'string' }, // active | forgotten
    destination: { type: 'string' },
    restorable: { type: 'boolean' },
    authOperation: { type: 'string' },
    recordedAt: { type: 'timestamp' },
  },
});

export const orcAutomation = defineObject({
  apiName: 'orcAutomation',
  displayName: 'Orca automation',
  pluralDisplayName: 'Orca automations',
  titlePropertyApiName: 'name',
  primaryKeyPropertyApiName: 'id',
  properties: {
    id: { type: 'string' },
    botSlug: { type: 'string' },
    name: { type: 'string' },
    kind: { type: 'string' },
    schedule: { type: 'string' },
    status: { type: 'string' }, // active | paused | disabled
    destination: { type: 'string' },
    restorable: { type: 'boolean' },
    authOperation: { type: 'string' },
    createdAt: { type: 'timestamp' },
    updatedAt: { type: 'timestamp' },
  },
});

export const linearIssue = defineObject({
  apiName: 'linearIssue',
  displayName: 'Linear issue',
  pluralDisplayName: 'Linear issues',
  titlePropertyApiName: 'title',
  primaryKeyPropertyApiName: 'id',
  properties: {
    id: { type: 'string' }, // issue UUID or MITHRIL-N
    identifier: { type: 'string' },
    title: { type: 'string' },
    state: { type: 'string' },
    label: { type: 'string' },
    assignee: { type: 'string' },
    comment: { type: 'string' },
    destination: { type: 'string' },
    restorable: { type: 'boolean' },
    authOperation: { type: 'string' },
  },
});

export const githubPullRequest = defineObject({
  apiName: 'githubPullRequest',
  displayName: 'GitHub pull request',
  pluralDisplayName: 'GitHub pull requests',
  titlePropertyApiName: 'title',
  primaryKeyPropertyApiName: 'id',
  properties: {
    id: { type: 'string' }, // owner/repo#number
    number: { type: 'integer' },
    title: { type: 'string' },
    headSha: { type: 'string' },
    state: { type: 'string' }, // open | merged | closed
    comment: { type: 'string' },
    reviewComment: { type: 'string' },
    verdict: { type: 'string' }, // approved | changesRequested | commented
    destination: { type: 'string' },
    restorable: { type: 'boolean' },
    authOperation: { type: 'string' },
  },
});

export const slackPost = defineObject({
  apiName: 'slackPost',
  displayName: 'Slack post',
  pluralDisplayName: 'Slack posts',
  titlePropertyApiName: 'channel',
  primaryKeyPropertyApiName: 'id',
  properties: {
    id: { type: 'string' },
    channel: { type: 'string' },
    text: { type: 'string' },
    threadTs: { type: 'string' },
    destination: { type: 'string' },
    restorable: { type: 'boolean' },
    authOperation: { type: 'string' },
    postedAt: { type: 'timestamp' },
  },
});

export const createOrcItem = defineCreateObjectAction({
  objectType: orcItem, apiName: 'create-orc-item', displayName: 'Create Orca item',
  ...only(orcItem, ['id', 'botSlug', 'title', 'status', 'doneMeans', 'createdAt'], actionFacts('organizer', true, 'none')),
});
export const updateOrcItem = defineModifyObjectAction({
  objectType: orcItem, apiName: 'update-orc-item', displayName: 'Update Orca item',
  ...only(orcItem, ['status', 'title', 'doneMeans'], actionFacts('organizer', true, 'none')),
});
export const sendOrcMessage = defineCreateObjectAction({
  objectType: orcMessage, apiName: 'send-orc-message', displayName: 'Send Orca message',
  ...only(orcMessage, ['id', 'senderBot', 'recipientBot', 'type', 'subject', 'sentAt'], actionFacts('organizer', false, 'send')),
});
export const appendBotMemoryFact = defineCreateObjectAction({
  objectType: botMemoryFact, apiName: 'append-bot-memory-fact', displayName: 'Append bot memory fact',
  ...only(botMemoryFact, ['id', 'botSlug', 'fact', 'recordedAt'],
    { ...actionFacts('bot-memory', true, 'none'), state: text('active') }),
});
export const forgetBotMemoryFact = defineModifyObjectAction({
  objectType: botMemoryFact, apiName: 'forget-bot-memory-fact', displayName: 'Forget bot memory fact',
  ...only(botMemoryFact, [], { ...actionFacts('bot-memory', true, 'none'), state: text('forgotten') }),
});

export const createOrcAutomation = defineCreateObjectAction({
  objectType: orcAutomation, apiName: 'create-orc-automation', displayName: 'Create Orca automation',
  ...only(orcAutomation, ['id', 'botSlug', 'name', 'kind', 'schedule', 'status', 'createdAt'],
    actionFacts('organizer', true, 'automation-create')),
});
export const updateOrcAutomation = defineModifyObjectAction({
  objectType: orcAutomation, apiName: 'update-orc-automation', displayName: 'Update Orca automation',
  ...only(orcAutomation, ['botSlug', 'name', 'kind', 'schedule', 'updatedAt'],
    actionFacts('organizer', true, 'automation-update')),
});
export const enableOrcAutomation = defineModifyObjectAction({
  objectType: orcAutomation, apiName: 'enable-orc-automation', displayName: 'Enable Orca automation',
  ...only(orcAutomation, ['updatedAt'], { ...actionFacts('organizer', true, 'automation-enable'), status: text('active') }),
});
export const disableOrcAutomation = defineModifyObjectAction({
  objectType: orcAutomation, apiName: 'disable-orc-automation', displayName: 'Disable Orca automation',
  ...only(orcAutomation, ['updatedAt'], { ...actionFacts('organizer', true, 'automation-disable'), status: text('disabled') }),
});

export const commentLinearIssue = defineModifyObjectAction({
  objectType: linearIssue, apiName: 'comment-linear-issue', displayName: 'Comment on Linear issue',
  ...only(linearIssue, ['comment'], actionFacts('linear', false, 'comment')),
});
export const setLinearIssueState = defineModifyObjectAction({
  objectType: linearIssue, apiName: 'set-linear-issue-state', displayName: 'Set Linear issue state',
  ...only(linearIssue, ['state'], actionFacts('linear', true, 'state-update')),
});
export const addLinearIssueLabel = defineModifyObjectAction({
  objectType: linearIssue, apiName: 'add-linear-issue-label', displayName: 'Add Linear issue label',
  ...only(linearIssue, ['label'], actionFacts('linear', true, 'label-add')),
});
export const assignLinearIssue = defineModifyObjectAction({
  objectType: linearIssue, apiName: 'assign-linear-issue', displayName: 'Assign Linear issue',
  ...only(linearIssue, ['assignee'], actionFacts('linear', true, 'assign')),
});

export const commentGithubPullRequest = defineModifyObjectAction({
  objectType: githubPullRequest, apiName: 'comment-github-pull-request', displayName: 'Comment on GitHub pull request',
  ...only(githubPullRequest, ['comment'], actionFacts('github', false, 'comment')),
});
export const reviewCommentGithubPullRequest = defineModifyObjectAction({
  objectType: githubPullRequest, apiName: 'review-comment-github-pull-request', displayName: 'Review-comment GitHub pull request',
  ...only(githubPullRequest, ['reviewComment', 'verdict'], actionFacts('github', false, 'review-comment')),
});
export const mergeGithubPullRequest = defineModifyObjectAction({
  objectType: githubPullRequest, apiName: 'merge-github-pull-request', displayName: 'Merge GitHub pull request',
  ...only(githubPullRequest, ['headSha'], { ...actionFacts('github', false, 'merge-safe-merge'), state: text('merged') }),
});

export const postSlackMessage = defineCreateObjectAction({
  objectType: slackPost, apiName: 'post-slack-message', displayName: 'Post Slack message',
  ...only(slackPost, ['id', 'channel', 'text', 'threadTs', 'postedAt'], actionFacts('slack', false, 'send')),
});
