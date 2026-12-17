#!/usr/bin/node
// Synthetic stdio app-server. Requires an owned fixture; never reads real chats.
import fs from 'node:fs';
import path from 'node:path';
import readline from 'node:readline';
if (process.argv[2] === '--version') { console.log('codex-cli 0.116.0'); process.exit(0); }
const root = process.env.DECKFORGE_CODEX_FIXTURE;
if (!root || !fs.existsSync(path.join(root, 'owned-fixture')) || process.argv[2] !== 'app-server')
  throw Error('Missing private Codex fixture');
const now = Math.floor(Date.now() / 1000);
const results = {
  initialize: {userAgent: 'deckforge-fixture', codexHome: root, platformFamily: 'unix', platformOs: 'linux'},
  'thread/list': {data: [{id: '11111111-2222-4333-8444-555555555555', name: 'Fixture chat', preview: 'Fixture chat',
    modelProvider: 'openai', createdAt: now, updatedAt: now, cwd: root, source: 'vscode',
    status: {type: 'idle'}, path: path.join(root, 'fixture.jsonl')}], nextCursor: null},
  'model/list': {data: ['fixture-model', 'fixture-model-2'].map(model => ({id: model, model, displayName: model,
    description: 'Isolated test model', hidden: false, isDefault: true,
    supportedReasoningEfforts: [{reasoningEffort: 'medium', description: 'Fixture medium'},
      {reasoningEffort: 'high', description: 'Fixture high'}], defaultReasoningEffort: 'medium',
    inputModalities: ['text'], supportsPersonality: false,
    serviceTiers: [{id: 'priority', name: 'Fast'}]})), nextCursor: null},
  'permissionProfile/list': {data: [{id: 'default', allowed: true}, {id: 'full-access', allowed: true}], nextCursor: null},
  'skills/list': {data: [{cwd: root, skills: [{name: 'fixture-skill', description: 'Synthetic skill',
    path: path.join(root, 'SKILL.md'), enabled: true, scope: 'user'}], errors: []}]},
  'account/read': {account: {type: 'chatgpt', email: 'fixture@example.invalid', planType: 'plus'}, requiresOpenaiAuth: false},
  'account/rateLimits/read': {rateLimits: {limitId: 'codex', limitName: 'Codex', planType: 'plus',
    primary: {usedPercent: 25, windowDurationMins: 300, resetsAt: now + 3600},
    secondary: {usedPercent: 40, windowDurationMins: 10080, resetsAt: now + 86400}, credits: null}},
  'config/read': {config: {model: 'fixture-model', model_reasoning_effort: 'medium'}, origins: {}, layers: []},
};
for await (const line of readline.createInterface({input: process.stdin})) {
  const message = JSON.parse(line);
  fs.appendFileSync(path.join(root, 'cli.jsonl'), JSON.stringify({method: message.method, params: message.params}) + '\n');
  if (message.id === undefined) continue;
  const result = results[message.method];
  console.log(JSON.stringify(result ? {id: message.id, result} :
    {id: message.id, error: {code: -32601, message: 'Method not implemented by isolated fixture'}}));
}
