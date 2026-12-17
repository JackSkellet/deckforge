#!/usr/bin/node
// Owned fixture for both xdg tools. Never launches an application.
import fs from 'node:fs';
import path from 'node:path';
const root = process.env.DECKFORGE_CODEX_FIXTURE;
if (!root || !fs.existsSync(path.join(root, 'owned-fixture'))) throw Error('Private desktop fixture required');
if (process.argv[2] === 'query') console.log('chatgpt.desktop');
else {
  const uri = process.argv[2];
  if (!uri?.startsWith('codex://')) throw Error('Unexpected desktop route');
  fs.appendFileSync(path.join(root, 'desktop.jsonl'), JSON.stringify({uri}) + '\n');
  if (fs.existsSync(path.join(root, 'fail-desktop'))) process.exitCode = 1;
}
