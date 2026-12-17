import {execFile, spawn} from 'node:child_process';
import path from 'node:path';

const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;
const HANDLERS = new Set(['chatgpt.desktop', 'com.openai.chatgpt.desktop', 'com.openai.codex.desktop']);

export function desktopUri(route, target = {}) {
  if (route === 'launch') return 'codex://launch';
  if (route === 'new-chat') return 'codex://threads/new';
  if (route !== 'thread' || typeof target.taskId !== 'string' || !UUID.test(target.taskId))
    throw new Error('A valid Codex chat ID is required');
  if (typeof target.hostId !== 'string' || !target.hostId.trim() || target.hostId.length > 256 ||
      /[\u0000-\u001f\u007f]/.test(target.hostId))
    throw new Error('A valid chat host ID is required');
  const query = new URLSearchParams({hostId: target.hostId});
  return `codex://threads/${target.taskId}?${query}`;
}

function run(command, args) {
  return new Promise((resolve, reject) => {
    const variable = command.endsWith('xdg-mime') ? 'CODEX_STREAM_DECK_XDG_MIME' : 'CODEX_STREAM_DECK_XDG_OPEN';
    const executable = process.env[variable] || command;
    if (!path.isAbsolute(executable)) return reject(new Error('Desktop tool path must be absolute'));
    if (variable === 'CODEX_STREAM_DECK_XDG_OPEN') {
      const child = spawn(executable, args, {stdio: 'ignore', detached: true});
      child.once('error', reject);
      child.once('spawn', () => { child.unref(); resolve(); });
      return;
    }
    execFile(executable, args, {timeout: 5000, killSignal: 'SIGKILL', maxBuffer: 4096},
      (error, stdout) => error ? reject(error) : resolve(stdout));
  });
}

// This reports only OS-handler dispatch. The caller must observe the selected
// app window/chat before claiming foreground success or clearing unread state.
export async function dispatchDesktopRoute(route, target, execute = run) {
  let uri;
  try { uri = desktopUri(route, target); }
  catch (error) { return {dispatched: false, reason: error.message}; }
  try {
    const handler = (await execute('/usr/bin/xdg-mime', ['query', 'default', 'x-scheme-handler/codex'])).trim();
    if (!HANDLERS.has(handler)) return {dispatched: false, reason: 'The Codex URL handler is not a recognized ChatGPT desktop entry'};
    await execute('/usr/bin/xdg-open', [uri]);
    return {dispatched: true, uri};
  } catch {
    return {dispatched: false, reason: 'Could not dispatch the ChatGPT desktop action'};
  }
}

export async function openSelectedChat(service, target, {execute = run, timeoutMs = 2500, stillSelected = () => true} = {}) {
  const owner = service.getTaskTargetIdentity(target.taskId, target.hostId);
  if (!owner || owner.hostId !== target.hostId || owner.taskId !== target.taskId)
    return {ok: false, reason: 'The selected chat is no longer available', noticeLabel: 'Not open'};
  const client = service.client, generation = client.connectionGeneration;
  let requested = false, settled = false, timer, finish;
  const confirmation = new Promise(resolve => { finish = result => {
    if (!settled) { settled = true; resolve(result); }
  }; });
  const current = () => stillSelected() && client.connectionGeneration === generation &&
    service.getTaskTargetIdentity(target.taskId, target.hostId)?.ownerClientId === owner.ownerClientId;
  const onConnection = state => { if (state !== 'connected') finish(false); };
  const onBroadcast = message => {
    if (!requested || message.method !== 'thread-stream-following-changed' || message.version !== 1 ||
        message.sourceClientId !== owner.ownerClientId || message.params?.following !== true ||
        message.params?.conversationId !== target.taskId || message.params?.hostId !== target.hostId) return;
    finish(current());
  };
  client.on('broadcast', onBroadcast);
  service.on('connection', onConnection);
  try {
    const result = await dispatchDesktopRoute('thread', target, execute);
    if (!result.dispatched) return {ok: false, reason: result.reason, noticeLabel: 'Not open'};
    if (settled || !current()) return {ok: false, reason: 'The selected chat changed while opening', noticeLabel: 'Not open'};
    requested = true;
    timer = setTimeout(() => finish(false), timeoutMs);
    client.broadcast('thread-stream-following-status-requested', 1,
      {conversationId: target.taskId, hostId: target.hostId}, [owner.ownerClientId]);
    if (!(await confirmation) || !current())
      return {ok: false, reason: 'ChatGPT did not confirm the selected chat', noticeLabel: 'Not confirmed'};
    service.clearLocalUnread(target);
    return {ok: true};
  } catch {
    return {ok: false, reason: 'Could not confirm the selected chat', noticeLabel: 'Not open'};
  } finally {
    clearTimeout(timer);
    client.off('broadcast', onBroadcast);
    service.off('connection', onConnection);
  }
}

export async function openDesktopRoute(route, execute = run) {
  const result = await dispatchDesktopRoute(route, undefined, execute);
  // New/launch routes have no thread identity yet. Preserve the evidence level
  // so the caller can display dispatch feedback without claiming chat readback.
  return result.dispatched ? {ok: true, confirmation: 'dispatched'} :
    {ok: false, reason: result.reason, noticeLabel: 'Not open'};
}
