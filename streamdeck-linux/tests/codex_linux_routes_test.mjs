import assert from 'node:assert/strict';
import {EventEmitter} from 'node:events';
import {desktopUri, dispatchDesktopRoute, openSelectedChat, openDesktopRoute} from '../plugins/codex-linux/desktop-routes.mjs';

const target = {taskId: '11111111-2222-4333-8444-555555555555', hostId: 'remote-ssh:fixture & another=value'};
const uri = desktopUri('thread', target);
assert.equal(new URL(uri).searchParams.get('hostId'), target.hostId);
assert.equal(new URL(uri).searchParams.size, 1);
assert.equal(desktopUri('new-chat'), 'codex://threads/new');
assert.equal(desktopUri('launch'), 'codex://launch');
for (const bad of [{...target, taskId: '../new'}, {...target, taskId: target.taskId + '?prompt=x'},
  {...target, hostId: ''}, {...target, hostId: 'host\ncommand'}, {taskId: target.taskId}])
  assert.throws(() => desktopUri('thread', bad));
assert.throws(() => desktopUri('dictate'));
const calls = [];
const execute = async (command, args) => {
  calls.push({command, args});
  return command.endsWith('xdg-mime') ? 'chatgpt.desktop\n' : '';
};
assert.deepEqual(await dispatchDesktopRoute('thread', target, execute), {dispatched: true, uri});
assert.deepEqual(calls, [
  {command: '/usr/bin/xdg-mime', args: ['query', 'default', 'x-scheme-handler/codex']},
  {command: '/usr/bin/xdg-open', args: [uri]},
]);
let opens = 0;
const wrongHandler = async command => { if (command.endsWith('xdg-open')) opens++; return 'unrelated.desktop'; };
assert.equal((await dispatchDesktopRoute('launch', undefined, wrongHandler)).dispatched, false);
assert.equal(opens, 0);
assert.equal((await dispatchDesktopRoute('launch', undefined, async () => { throw Error('failed'); })).dispatched, false);
assert.equal((await dispatchDesktopRoute('launch', undefined, async command => {
  if (command.endsWith('xdg-mime')) return 'chatgpt.desktop';
  throw Error('opener failed');
})).dispatched, false);
assert.equal((await dispatchDesktopRoute('thread', {}, execute)).dispatched, false);
assert.deepEqual(await openDesktopRoute('new-chat', execute), {ok: true, confirmation: 'dispatched'});
function fixture(reply) {
  const service = new EventEmitter(), client = new EventEmitter();
  service.client = client; client.connectionGeneration = 1;
  service.owner = 'owner-1'; service.cleared = 0;
  service.getTaskTargetIdentity = () => ({...target, ownerClientId: service.owner});
  service.clearLocalUnread = got => { assert.deepEqual(got, target); service.cleared++; };
  client.broadcast = (method, version, params, clients) => {
    assert.equal(method, 'thread-stream-following-status-requested');
    assert.equal(version, 1);
    assert.deepEqual(params, {conversationId: target.taskId, hostId: target.hostId});
    assert.deepEqual(clients, ['owner-1']);
    queueMicrotask(() => reply(service, {
      method: 'thread-stream-following-changed', version: 1, sourceClientId: 'owner-1',
      params: {conversationId: target.taskId, hostId: target.hostId, following: true},
    }));
  };
  return service;
}
const good = fixture((s, message) => s.client.emit('broadcast', message));
assert.equal((await openSelectedChat(good, target, {execute, timeoutMs: 40})).ok, true);
assert.equal(good.cleared, 1);
for (const reply of [() => {},
  (s, m) => s.client.emit('broadcast', {...m, sourceClientId: 'other-owner'}),
  (s, m) => s.client.emit('broadcast', {...m, params: {...m.params, hostId: 'wrong-host'}}),
  (s, m) => s.client.emit('broadcast', {...m, params: {...m.params, conversationId: 'wrong-chat'}}),
  (s, m) => { s.owner = 'replacement-owner'; s.client.emit('broadcast', m); },
  (s, m) => { s.client.connectionGeneration++; s.client.emit('broadcast', m); },
  s => s.emit('connection', 'appUnavailable')]) {
  const service = fixture(reply);
  assert.equal((await openSelectedChat(service, target, {execute, timeoutMs: 30})).ok, false);
  assert.equal(service.cleared, 0);
  assert.equal(service.client.listenerCount('broadcast'), 0);
  assert.equal(service.listenerCount('connection'), 0);
}
let selected = true;
const superseded = fixture((s, message) => { selected = false; s.client.emit('broadcast', message); });
assert.equal((await openSelectedChat(superseded, target, {execute, timeoutMs: 30, stillSelected: () => selected})).ok, false);
assert.equal(superseded.cleared, 0);
const failed = fixture(() => { throw Error('Must not request confirmation after failed dispatch'); });
assert.equal((await openSelectedChat(failed, target, {execute: async () => { throw Error('failure'); }})).ok, false);
assert.equal(failed.cleared, 0);
console.log('PASS: routes, host encoding, failed dispatch, exact-owner/chat/host confirmation, timeout, superseded selection, reconnect and listener cleanup. No desktop command executed.');
