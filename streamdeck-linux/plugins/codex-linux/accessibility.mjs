import {execFile} from 'node:child_process';
import {fileURLToPath} from 'node:url';
import path from 'node:path';
import {openDesktopRoute} from './desktop-routes.mjs';

const script = fileURLToPath(new URL('./accessibility.py', import.meta.url));
let mutation = false, statusRead = null;
let observed = {valid: false, at: 0};
const states = new Set(['idle', 'starting', 'preparing', 'recording', 'transcribing', 'retry']);

function execute(request) {
  return new Promise(resolve => {
    const python = process.env.CODEX_STREAM_DECK_PYTHON || '/usr/bin/python3';
    if (!path.isAbsolute(python)) return resolve({ok: false, reason: 'Python executable path must be absolute'});
    const child = execFile(python, [script], {timeout: 9000, killSignal: 'SIGKILL', maxBuffer: 8192},
      (error, stdout) => {
        if (error) return resolve({ok: false, reason: 'Linux desktop accessibility did not respond', uncertain: true});
        try {
          const result = JSON.parse(stdout);
          if (!result || typeof result.ok !== 'boolean' ||
              (result.ok && (typeof result.state !== 'string' || typeof result.invoked !== 'boolean')))
            throw Error('Invalid response');
          if (result.ok && request.operation === 'status' && (!states.has(result.state) || typeof result.enabled !== 'boolean'))
            throw Error('Invalid status');
          if (result.ok && request.operation === 'panel' && (!result.invoked || result.action !== request.target ||
              !['open', 'closed', 'selected', 'dispatched'].includes(result.state))) throw Error('Invalid panel result');
          resolve(result);
        } catch { resolve({ok: false, reason: 'Invalid desktop accessibility response', uncertain: true}); }
      });
    child.stdin.on('error', () => {});
    child.stdin.end(JSON.stringify(request));
  });
}

function remember(result) {
  observed = {at: Date.now(), valid: result.ok && states.has(result.state) &&
    (result.state === 'recording' || result.state === 'transcribing' || result.state === 'idle' && result.enabled === true)};
}

export function dictationKnown() {
  return observed.valid && Date.now() - observed.at < 6500;
}

export function dictationAvailability() {
  return dictationKnown() ? 'satisfied' : observed.at ? 'unsatisfied' : 'checking';
}

export async function readCaptureState() {
  if (mutation) return 'unknown';
  if (!statusRead) {
    statusRead = execute({operation: 'status'}).finally(() => { statusRead = null; });
  }
  const result = await statusRead;
  if (mutation) return 'unknown';
  remember(result);
  if (!observed.valid) return 'unknown';
  return result.state === 'recording' ? 'capturing' : result.state;
}

async function invoke(request) {
  if (mutation) return {ok: false, reason: 'A ChatGPT desktop control is already running', noticeLabel: 'Busy'};
  mutation = true;
  try {
    // A poll may be finishing; never build a queue of polls behind a mutation.
    if (statusRead) await statusRead;
    const launch = await openDesktopRoute('launch');
    if (!launch.ok) return launch;
    const result = await execute(request);
    if (!result.ok) {
      observed = {valid: false, at: Date.now()};
      return {...result, noticeLabel: result.invoked || result.uncertain ? 'Check app' : 'Unavailable'};
    }
    return result;
  } catch {
    observed = {valid: false, at: Date.now()};
    return {ok: false, reason: 'Could not use the ChatGPT desktop control', noticeLabel: 'Check app'};
  } finally { mutation = false; }
}

export async function toggleDictation() {
  const result = await invoke({operation: 'dictate'});
  if (!result.ok) return result;
  if (result.invoked && result.action === 'start' && result.state === 'recording') {
    remember(result);
    return {ok: true, action: 'started'};
  }
  if (result.invoked && result.action === 'stop' && ['transcribing', 'idle'].includes(result.state)) {
    remember({...result, enabled: result.state === 'idle'});
    return {ok: true, action: 'stopped'};
  }
  observed = {valid: false, at: Date.now()};
  return {ok: false, reason: 'Dictation state was not confirmed', noticeLabel: 'Check app'};
}

export function panelSupported(target) {
  return Boolean(target && ['bottom', 'side'].includes(target.surface) &&
    (target.destination === undefined || ['terminal', 'files', 'browser'].includes(target.destination)));
}

export async function togglePanel(target) {
  if (!panelSupported(target)) return {ok: false, reason: 'This panel target is unavailable on Linux', noticeLabel: 'No route'};
  const destination = target.destination || (target.surface === 'side' ? 'review' : 'bottom');
  return invoke({operation: 'panel', target: destination});
}
