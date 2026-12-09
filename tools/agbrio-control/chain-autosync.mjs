// One-shot adapter for the original chain CLI. No daemon, model calls or direct data writes.
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

export function synchronize(event, config, invoke = args => {
  const r = spawnSync(process.execPath, [config.cli, ...args, ...(config.dataDir ? ['--data-dir', config.dataDir] : [])],
    { encoding: 'utf8', timeout: 12000, maxBuffer: 512 * 1024, windowsHide: true });
  if (r.error || r.status !== 0) throw new Error(`CHAIN_CLI_FAILED:${r.error?.code || r.status}:${String(r.stderr || r.stdout).slice(0, 1200)}`);
  return r.stdout;
}) {
  const stripPrefix = id => String(id || '').toLowerCase().replace(/^(antigravity|codex):/, '');
  const isAgy = typeof event.threadId === 'string' && /^antigravity:/i.test(event.threadId);
  if (!/^(antigravity:|codex:)?[a-f0-9]{8}-[a-f0-9-]{27}$/i.test(event.threadId) || !event.turnId || !['RUNNING', 'RESULT_READY', 'INTERRUPTED', 'FAILED'].includes(event.state)) throw new Error('CHAIN_EVENT_INVALID');
  if(event.state==='INTERRUPTED')return {outcome:'SKIPPED',reason:'INTERRUPTED_NO_ACTION',writes:[]};
  const query = () => {
    const list = JSON.parse(invoke(['list', event.threadId, '--json']));
    const provider = String(list.who?.p || '').toLowerCase();
    const providerOk = isAgy ? (provider === 'antigravity' || provider === 'agy') : provider === 'codex';
    if (stripPrefix(list.who?.id) !== stripPrefix(event.threadId) || !providerOk) throw new Error('CHAIN_OWNER_MISMATCH');
    const items = ['doing', 'pending', 'blocked', 'upstream', 'windows'].flatMap(k => list[k] || []);
    if (items.length > 32 || items.some(n => !/^[a-zA-Z0-9][a-zA-Z0-9_-]*$/.test(n.id))) throw new Error('CHAIN_ITEMS_INVALID');
    return { list, items };
  };
  let data;
  try { data = query(); } catch (error) { return { outcome: 'PM_REQUIRED', reason: String(error), writes: [] }; }
  const { list, items } = data;
  const first = String(event.text || '').split(/\r?\n/)[0].trim();
  // IDs must be whole tokens in the public answer, never substrings of another ID.
  const mentions = items.filter(n => String(event.text || '').split(/[^\p{L}\p{N}_-]+/u).includes(n.id));
  const chosen = mentions.length === 1 ? mentions[0] : mentions.length === 0 && items.length === 1 ? items[0] : null;
  const by = `${isAgy ? 'Antigravity' : 'Codex'} ${String(list.who.name || event.label || '执行线').replace(/[\r\n]/g, ' ')} ${event.threadId}`;
  const actor = ['--by', by, '--proxy', 'Agbrio 宿主 自动同步'];
  const writes = [];
  const write = (n, command, next, note, flags = []) => {
    // Refresh original assignment/status immediately before each CLI write.
    const current = query().items.find(item => item.id === n.id);
    if (!current || current.state !== n.state) throw new Error('CHAIN_ITEM_CHANGED_REFRESH');
    const args = command === 'set' ? ['set', n.id, next, note, ...flags, ...actor] : ['note', n.id, note, ...actor];
    invoke(args);
    writes.push({ itemId: n.id, oldState: n.state, newState: command === 'set' ? next : n.state, command });
  };
  try {
    if (!chosen) {
      // Unmatched assignments are silent: no notes and no messages.
      return { outcome: ['INTERRUPTED', 'FAILED'].includes(event.state) ? 'ROOT_REQUIRED' : 'PM_REQUIRED', reason: items.length ? 'AMBIGUOUS_ITEMS' : 'NO_ITEM', writes };
    }
    const note = `${first || '（无首行标签）'} [turnId: ${event.turnId}]`;
    if (event.state === 'RUNNING') {
      if (chosen.state === 'sent' && !chosen.wait && !(chosen.missing || []).some(x => !x.soft)) write(chosen, 'set', 'doing', `原生新回合开始 [turnId: ${event.turnId}]`);
      else if (chosen.state !== 'doing') return { outcome: 'PM_REQUIRED', reason: 'START_NOT_ELIGIBLE', writes };
    } else if (event.state === 'INTERRUPTED' || event.state === 'FAILED') {
      write(chosen, 'note', null, `被打断/失败 ${event.state} turn ${event.turnId}；${first}`);
      return { outcome: 'ROOT_REQUIRED', reason: event.state, writes };
    } else if (first.startsWith('【交付】') || first.startsWith('【待审】')) {
      write(chosen, 'set', 'review', note);
    } else if (first.startsWith('【卡住】')) {
      write(chosen, 'set', 'sent', `PM：${note}`, ['--wait', '等人']);
    } else {
      write(chosen, 'note', null, `Agbrio 仅记录：${note}`);
    }
    return { outcome: 'APPLIED', writes };
  } catch (error) { return { outcome: 'PM_REQUIRED', reason: String(error), writes }; }
}

export function queryClaimable(queryInput, config, invoke = args => {
  const r = spawnSync(process.execPath, [config.cli, ...args, ...(config.dataDir ? ['--data-dir', config.dataDir] : [])],
    { encoding: 'utf8', timeout: 12000, maxBuffer: 512 * 1024, windowsHide: true });
  if (r.error || r.status !== 0) throw new Error(`CHAIN_CLI_FAILED:${r.error?.code || r.status}:${String(r.stderr || r.stdout).slice(0, 1200)}`);
  return r.stdout;
}) {
  const stripPrefix = id => String(id || '').toLowerCase().replace(/^(antigravity|codex):/, '');
  const threadId = String(queryInput?.threadId || '');
  const isAgy = /^antigravity:/i.test(threadId);
  if (!/^(antigravity:|codex:)?[a-f0-9]{8}-[a-f0-9-]{27}$/i.test(threadId)) throw new Error('CHAIN_EVENT_INVALID');
  const list = JSON.parse(invoke(['list', threadId, '--json']));
  const provider = String(list.who?.p || '').toLowerCase();
  const providerOk = isAgy ? (provider === 'antigravity' || provider === 'agy') : provider === 'codex';
  if (stripPrefix(list.who?.id) !== stripPrefix(threadId) || !providerOk) return { claimableIds: [] };
  if ((list.doing || []).length > 0) return { claimableIds: [] };
  const claimableIds = (list.pending || [])
    .filter(n => n && n.state === 'sent' && !n.wait && !(n.missing || []).some(x => !x.soft) && /^[a-zA-Z0-9][a-zA-Z0-9_-]*$/.test(n.id))
    .map(n => n.id)
    .slice(0, 16);
  return { claimableIds, who: list.who || null };
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  let input = ''; for await (const chunk of process.stdin) { input += chunk; if (input.length > 262144) throw new Error('CHAIN_INPUT_LIMIT'); }
  try {
    const parsed = JSON.parse(input);
    if (parsed.queryClaimable) console.log(JSON.stringify(queryClaimable(parsed.queryClaimable, parsed.config)));
    else console.log(JSON.stringify(synchronize(parsed.event, parsed.config)));
  } catch (error) { console.log(JSON.stringify({ outcome: 'PM_REQUIRED', reason: String(error), writes: [], claimableIds: [] })); }
}
