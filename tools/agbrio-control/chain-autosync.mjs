// One-shot adapter for the original chain CLI. No daemon, model calls or direct data writes.
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import fs from 'node:fs';
import path from 'node:path';

function readChainJson(config,name) {
  const file=path.join(config.dataDir || path.dirname(config.cli),name);
  if (!fs.existsSync(file)) return {};
  if (fs.statSync(file).size>8*1024*1024) throw Error('CHAIN_STATE_LIMIT');
  return JSON.parse(fs.readFileSync(file,'utf8').replace(/^\uFEFF/,''));
}

// Read only the final write for this exact item; bounded tail, no chain mutations.
export function readRecordedItem(config,id){
 const file=path.join(config.dataDir||path.dirname(config.cli),'log.jsonl');
 if(!fs.existsSync(file))return null;
 const fd=fs.openSync(file,'r');let text;
 try{const size=fs.fstatSync(fd).size,start=Math.max(0,size-2*1024*1024),bytes=Buffer.alloc(size-start);fs.readSync(fd,bytes,0,bytes.length,start);text=bytes.toString('utf8');if(start)text=text.slice(text.indexOf('\n')+1);}finally{fs.closeSync(fd);}
 if(text&&!text.endsWith('\n'))return null;
 let rows=[];for(const line of text.split(/\r?\n/)){if(!line)continue;const row=JSON.parse(line);if(row.id===id)rows.push(row);}
 let last=rows.pop(),cleaned=false;
 const cleanup=r=>r?.by==='工具'&&Array.isArray(r.freeResult)&&String(r.n||'').startsWith('验收即清理：')&&Object.keys(r).every(k=>['d','t','id','name','n','by','freeResult'].includes(k));
 while(cleanup(last)){cleaned=true;last=rows.pop();}
 if(cleaned&&!['review','done'].includes(last?.s))return null;
 if(!last)return null;
 const ops=readChainJson(config,'ops.json'),base=readChainJson(config,'chain.json');
 const node=[...(base.nodes||[]),...(ops.added||[])].find(n=>n.id===id);
 const state=ops.state?.[id]?.s||node?.state;
 const at=/^\d{4}-\d{2}-\d{2}$/.test(last.d||'')&&/^\d{2}:\d{2}(?::\d{2})?$/.test(last.t||'')?Date.parse(`${last.d}T${last.t.length===5?last.t+':00':last.t}+08:00`):NaN;
 return {state,by:last.by,proxy:last.proxy,at};
}

export function synchronize(event, config, invoke = args => {
  const r = spawnSync(process.execPath, [config.cli, ...args, ...(config.dataDir ? ['--data-dir', config.dataDir] : [])],
    { encoding: 'utf8', timeout: 12000, maxBuffer: 512 * 1024, windowsHide: true });
  if (r.error || r.status !== 0) throw new Error(`CHAIN_CLI_FAILED:${r.error?.code || r.status}:${String(r.stderr || r.stdout).slice(0, 1200)}`);
  return r.stdout;
}, readRecorded = id => readRecordedItem(config,id)) {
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
  if (event.state === 'RUNNING' && items.length && !(list.doing || []).length) return { outcome: 'SKIPPED', reason: 'RUNNING_NO_DOING', writes: [] };
  const text = String(event.text || '');
  const first = text.split(/\r?\n/)[0].trim();
  // Item IDs are matched with ASCII-ID boundaries, so CJK text may touch an ID ("t-x已完成").
  // Temp dirs follow "<编号>_<8位短号>": drop that suffix so the folder name counts as its item.
  const ID_CHAR = 'A-Za-z0-9_\\-';
  const norm = str => str.replace(/(?<![A-Za-z0-9_-])([A-Za-z0-9][A-Za-z0-9_-]*)_[0-9a-f]{8}(?![A-Za-z0-9_-])/g, (full, id) => items.some(n => n.id === full) ? full : id);
  const esc = id => id.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  const mentions = (str, id) => new RegExp(`(?<![${ID_CHAR}.])${esc(id)}(?![${ID_CHAR}]|\\.[A-Za-z0-9])`).test(str);
  // Explicit IDs: any active ID, t-/a-/n-/s- tokens, or "[prefix-...]" (规范写 [编号]; prefix 不限 t-).
  const explicitIds = str => {
    const s = norm(str), out = new Set(items.filter(n => mentions(s, n.id)).map(n => n.id));
    for (const m of s.matchAll(new RegExp(`(?<![${ID_CHAR}.])(?:t|a|n|s)-[A-Za-z0-9][A-Za-z0-9_-]*`, 'g'))) out.add(m[0].replace(/[-_]+$/, ''));
    for (const m of s.matchAll(/\[([A-Za-z0-9]+-[A-Za-z0-9_-]+)\]/g)) out.add(m[1]);
    return [...out];
  };
  if(event.state==='RESULT_READY'&&Number.isFinite(event.startedAt)&&Number.isFinite(event.observedAt)&&event.startedAt<event.observedAt){
    const proofIds=str=>[...new Set([...explicitIds(str),...[...norm(str).matchAll(/(?<![A-Za-z0-9_.-])(?:t|g|c|u|a|n|s|v)-[A-Za-z0-9][A-Za-z0-9_-]*/g)].map(m=>m[0])])];
    const head=proofIds(first),body=head.length?[]:proofIds(text);
    const ids=head.length?head:body.length===1?body:[];
    if(ids.length&&ids.length<=8){try{
      const self=ids.every(id=>{const r=readRecorded(id),actor=String(r?.by||'').match(/(?:^|\s)(?:codex:|antigravity:)?([a-f0-9]{8}-[a-f0-9-]{27})$/i)?.[1];
        return r&&!r.proxy&&['review','done'].includes(r.state)&&actor?.toLowerCase()===stripPrefix(event.threadId)&&r.at>event.startedAt&&r.at<=event.observedAt;});
      if(self)return {outcome:'SKIPPED',reason:'ALREADY_RECORDED',writes:[]};
    }catch{/* Missing/partial evidence never suppresses a real warning. */}}
  }
  if (!items.length) return { outcome: 'SKIPPED', reason: 'NO_ITEM', writes: [] };
  const doing = items.filter(n => n.state === 'doing');
  const decide = (ids, multiReason) => {
    const known = ids.map(id => items.find(n => n.id === id)).filter(Boolean);
    if (known.length !== ids.length) return { reason: 'ITEM_ID_NOT_IN_ACTIVE_LIST' };
    if (known.length === 1) return { chosen: known[0] };
    if (known.length > 1) {
      const d = known.filter(n => n.state === 'doing');
      return d.length === 1 ? { chosen: d[0] } : { reason: multiReason };
    }
    return ids.length ? { reason: 'ITEM_ID_NOT_IN_ACTIVE_LIST' } : null;
  };
  let chosen = null;
  let ambiguityReason = null;
  const verdict = decide(explicitIds(first), 'AMBIGUOUS_FIRST_LINE_ITEM_IDS') || decide(explicitIds(text), 'AMBIGUOUS_ITEM_IDS');
  if (verdict) ({ chosen = null, reason: ambiguityReason = null } = verdict);
  else if (doing.length === 1) chosen = doing[0];
  // No ID at all and no doing: only a sole claimable item may be started; never a blocked/upstream/window item.
  else if (doing.length === 0 && items.length === 1 && (list.pending || []).some(n => n.id === items[0].id)) chosen = items[0];
  const by = `${isAgy ? 'Antigravity' : 'Codex'} ${String(list.who.name || event.label || '执行线').replace(/[\r\n]/g, ' ')} ${event.threadId}`;
  const actor = ['--by', by, '--proxy', 'Starling 宿主 自动同步'];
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
      // Unmatched or ambiguous assignments are silent: no notes and no state changes.
      return { outcome: ['INTERRUPTED', 'FAILED'].includes(event.state) ? 'ROOT_REQUIRED' : 'PM_REQUIRED', reason: ambiguityReason || (items.length ? 'AMBIGUOUS_ITEMS' : 'NO_ITEM'), writes };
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
      write(chosen, 'note', null, `Starling 仅记录：${note}`);
    }
    return { outcome: 'APPLIED', writes };
  } catch (error) { return { outcome: 'PM_REQUIRED', reason: String(error), writes }; }
}

export function queryClaimable(queryInput, config, invoke = args => {
  const r = spawnSync(process.execPath, [config.cli, ...args, ...(config.dataDir ? ['--data-dir', config.dataDir] : [])],
    { encoding: 'utf8', timeout: 12000, maxBuffer: 512 * 1024, windowsHide: true });
  if (r.error || r.status !== 0) throw new Error(`CHAIN_CLI_FAILED:${r.error?.code || r.status}:${String(r.stderr || r.stdout).slice(0, 1200)}`);
  return r.stdout;
}, readOps = () => readChainJson(config,'ops.json'), readBase = () => readChainJson(config,'chain.json')) {
  const stripPrefix = id => String(id || '').toLowerCase().replace(/^(antigravity|codex):/, '');
  const threadId = String(queryInput?.threadId || '');
  const isAgy = /^antigravity:/i.test(threadId);
  if (!/^(antigravity:|codex:)?[a-f0-9]{8}-[a-f0-9-]{27}$/i.test(threadId)) throw new Error('CHAIN_EVENT_INVALID');
  const list = JSON.parse(invoke(['list', threadId, '--json']));
  const provider = String(list.who?.p || '').toLowerCase();
  const providerOk = isAgy ? (provider === 'antigravity' || provider === 'agy') : provider === 'codex';
  if (stripPrefix(list.who?.id) !== stripPrefix(threadId) || !providerOk) return { claimableIds: [] };
  if ((list.doing || []).length > 0) return { claimableIds: [] };
  const ops = readOps(), focus = new Set(ops.focus?.ids || []);
  const owned = ['pending', 'blocked', 'upstream', 'windows'].flatMap(k => list[k] || []);
  const checkpointFocus=[];let base;
  for(const id of focus){
    if(!(ops.checkpoints?.[id]||[]).some(c=>!c.done))continue;
    const override=ops.state?.[id];let owner=override?.who,stored;
    if(!owner&&owned.some(n=>n.id===id))owner=list.who;
    if(!owner){base??=readBase();stored=(ops.added||[]).find(n=>n.id===id)||(base.nodes||[]).find(n=>n.id===id);owner=stored?.who;}
    if(!['done','closed'].includes(override?.s||stored?.state)&&stripPrefix(owner?.id)===stripPrefix(threadId))checkpointFocus.push(id);
  }
  if (checkpointFocus.length) return { claimableIds: [], suppressedByProgressNodes: checkpointFocus };
  const claimableIds = (list.pending || [])
    .filter(n => n && n.state === 'sent' && !n.wait && !(n.missing || []).some(x => !x.soft) && /^[a-zA-Z0-9][a-zA-Z0-9_-]*$/.test(n.id))
    .map(n => n.id)
    .slice(0, 16);
  return { claimableIds, who: list.who || null };
}

export function queryNodesDue(config, invoke = args => {
  const r = spawnSync(process.execPath, [config.cli, ...args, ...(config.dataDir ? ['--data-dir', config.dataDir] : [])],
    { encoding: 'utf8', timeout: 12000, maxBuffer: 512 * 1024, windowsHide: true });
  if (r.error || r.status !== 0) throw Error(`CHAIN_NODES_DUE_FAILED:${r.error?.code || r.status}`);
  return r.stdout;
}) {
  const rows = JSON.parse(invoke(['nodes', 'due', '--json']));
  if (!Array.isArray(rows)) throw Error('CHAIN_NODES_DUE_RESPONSE_INVALID');
  return rows;
}

export function queryPatrol(config,invoke=args=>{
 const r=spawnSync(process.execPath,[config.cli,...args,...(config.dataDir?['--data-dir',config.dataDir]:[])],{encoding:'utf8',timeout:40000,maxBuffer:65536,windowsHide:true});
 if(r.error||r.status!==0)throw Error(`CHAIN_PATROL_READ_FAILED:${r.error?.code||r.status}`);return r.stdout;
}){
 const args=['patrol','--json','--read-only'];if(config.zoneIds?.length)args.push('--zones',config.zoneIds.join(','));
 const value=JSON.parse(invoke(args));if(value?.schemaVersion!==1||!Array.isArray(value.findings)||!Array.isArray(value.readErrors)||!Number.isFinite(value.checkedAt))throw Error('CHAIN_PATROL_RESPONSE_INVALID');
 // Same bounded local model used by the other read-only queries. Missing data
 // must not become an empty focus roster or proof that no work exists.
 try {
  const base=readChainJson(config,'chain.json'),ops=readChainJson(config,'ops.json');
  if(!Array.isArray(base.nodes)||!Array.isArray(ops.focus?.ids))throw Error('FOCUS_MODEL_UNAVAILABLE');
  const nodes=new Map([...(base.nodes||[]),...(ops.added||[])].map(n=>[n.id,n]));
  const state=id=>ops.state?.[id]?.s||nodes.get(id)?.state;
  const items=[];
  for(const id of ops.focus.ids){const n=nodes.get(id);if(!n)throw Error('FOCUS_ITEM_UNAVAILABLE');const o=ops.state?.[id]||{},s=state(id);if(!['doing','todo','sent'].includes(s))continue;
   const wait=Object.hasOwn(o,'wait')?o.wait:n.wait,who=Object.hasOwn(o,'who')?o.who:n.who;
   if(s!=='doing'){
    if(wait)continue;
    if(!Array.isArray(n.needs||[]))throw Error('FOCUS_DEPENDENCIES_UNAVAILABLE');
    if((n.needs||[]).some(dep=>state(dep)!=='done'))continue;
   }
   items.push({itemId:id,state:s,threadId:who?.id||null});
  }
  value.focusWork={complete:true,items};
 }catch{value.focusWork={complete:false,items:[]};}
 return value;
}

export function queryReviewOverdue(config, nowMs = Date.now(), minOverdueMs = 60 * 60_000) {
  const base = readChainJson(config, 'chain.json');
  const ops = readChainJson(config, 'ops.json');
  const nodes = [...(base.nodes || []), ...(ops.added || [])];
  const stateMap = ops.state || {};
  const parseCnStamp = (d, t) => {
    if (!/^\d{4}-\d{2}-\d{2}$/.test(d || '') || !/^\d{2}:\d{2}(?::\d{2})?$/.test(t || '')) return NaN;
    return Date.parse(`${d}T${t.length === 5 ? t + ':00' : t}+08:00`);
  };
  const formatCnStamp = ms => {
    const dt = new Date(ms + 8 * 3600_000);
    const pad = v => String(v).padStart(2, '0');
    return `${dt.getUTCFullYear()}-${pad(dt.getUTCMonth() + 1)}-${pad(dt.getUTCDate())} ${pad(dt.getUTCHours())}:${pad(dt.getUTCMinutes())}`;
  };
  let logReviewTimes = null;
  const loadLogReviewTimes = () => {
    if (logReviewTimes) return logReviewTimes;
    logReviewTimes = new Map();
    const file = path.join(config.dataDir || path.dirname(config.cli), 'log.jsonl');
    if (!fs.existsSync(file)) return logReviewTimes;
    const fd = fs.openSync(file, 'r');
    let text = '';
    try {
      const size = fs.fstatSync(fd).size;
      const start = Math.max(0, size - 4 * 1024 * 1024);
      const bytes = Buffer.alloc(size - start);
      fs.readSync(fd, bytes, 0, bytes.length, start);
      text = bytes.toString('utf8');
      if (start) text = text.slice(text.indexOf('\n') + 1);
    } finally {
      fs.closeSync(fd);
    }
    for (const line of text.split(/\r?\n/)) {
      if (!line) continue;
      try {
        const row = JSON.parse(line);
        if (row?.s === 'review' && row.id) {
          const at = parseCnStamp(row.d, row.t);
          if (Number.isFinite(at)) logReviewTimes.set(row.id, Math.max(logReviewTimes.get(row.id) ?? -Infinity, at));
        }
      } catch {}
    }
    return logReviewTimes;
  };
  const items = [];
  for (const n of nodes) {
    if (!n?.id || !/^[a-zA-Z0-9][a-zA-Z0-9_-]*$/.test(n.id)) continue;
    const ov = stateMap[n.id] || {};
    const eff = ov.s || n.state;
    if (eff !== 'review') continue;
    const who = ov.who || n.who || {};
    const ownerThreadId = String(who.id || '').trim();
    if (!ownerThreadId) continue;
    let reviewSinceMs = loadLogReviewTimes().get(n.id);
    if (!Number.isFinite(reviewSinceMs)) reviewSinceMs = parseCnStamp(ov.next?.d, ov.next?.t);
    if (!Number.isFinite(reviewSinceMs)) reviewSinceMs = parseCnStamp(who.d, who.t);
    if (!Number.isFinite(reviewSinceMs) || nowMs < reviewSinceMs) continue;
    const overdueMs = nowMs - reviewSinceMs;
    if (overdueMs < minOverdueMs) continue;
    items.push({
      id: n.id,
      name: String(n.name || n.id).slice(0, 120),
      ownerThreadId,
      ownerName: String(who.name || '').slice(0, 60),
      reviewSince: formatCnStamp(reviewSinceMs),
      reviewSinceMs,
      overdueMs,
      overdueMinutes: Math.floor(overdueMs / 60_000),
    });
  }
  items.sort((a, b) => a.reviewSinceMs - b.reviewSinceMs || a.id.localeCompare(b.id));
  return { outcome: 'OK', items: items.slice(0, 64), checkedAt: nowMs };
}

export function recordStallNote(stallLog, config, invoke = args => {
  const r = spawnSync(process.execPath, [config.cli, ...args, ...(config.dataDir ? ['--data-dir', config.dataDir] : [])],
    { encoding: 'utf8', timeout: 12000, maxBuffer: 512 * 1024, windowsHide: true });
  if (r.error || r.status !== 0) throw new Error(`CHAIN_CLI_FAILED:${r.error?.code || r.status}:${String(r.stderr || r.stdout).slice(0, 1200)}`);
  return r.stdout;
}) {
  const stripPrefix = id => String(id || '').toLowerCase().replace(/^(antigravity|codex):/, '');
  const threadId = String(stallLog?.threadId || '');
  const text = String(stallLog?.text || '').replace(/[\r\n]+/g, ' ').trim().slice(0, 600);
  const isAgy = /^antigravity:/i.test(threadId);
  if (!/^(antigravity:|codex:)?[a-f0-9]{8}-[a-f0-9-]{27}$/i.test(threadId) || !text) throw new Error('CHAIN_STALL_LOG_INVALID');
  const list = JSON.parse(invoke(['list', threadId, '--json']));
  const provider = String(list.who?.p || '').toLowerCase();
  const providerOk = isAgy ? (provider === 'antigravity' || provider === 'agy') : provider === 'codex';
  if (stripPrefix(list.who?.id) !== stripPrefix(threadId) || !providerOk) return { outcome: 'SKIPPED', reason: 'CHAIN_OWNER_MISMATCH', writes: [] };
  const doing = (list.doing || []).filter(n => n && /^[a-zA-Z0-9][a-zA-Z0-9_-]*$/.test(n.id));
  if (!doing.length) return { outcome: 'SKIPPED', reason: 'NO_DOING_ITEM', writes: [] };
  const target = doing[0];
  const by = `${isAgy ? 'Antigravity' : 'Codex'} ${String(list.who?.name || '执行线').replace(/[\r\n]/g, ' ')} ${threadId}`;
  invoke(['note', target.id, text, '--by', by, '--proxy', 'Starling 宿主 自动停滞恢复']);
  return { outcome: 'APPLIED', itemId: target.id, writes: [{ itemId: target.id, command: 'note' }] };
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  let input = ''; for await (const chunk of process.stdin) { input += chunk; if (input.length > 262144) throw new Error('CHAIN_INPUT_LIMIT'); }
  try {
    const parsed = JSON.parse(input);
    if (parsed.queryPatrol) console.log(JSON.stringify(queryPatrol(parsed.config)));
    else if (parsed.queryNodesDue) console.log(JSON.stringify(queryNodesDue(parsed.config)));
    else if (parsed.queryClaimable) console.log(JSON.stringify(queryClaimable(parsed.queryClaimable, parsed.config)));
    else if (parsed.queryReviewOverdue) console.log(JSON.stringify(queryReviewOverdue(parsed.config, parsed.queryReviewOverdue.nowMs || Date.now(), parsed.queryReviewOverdue.minOverdueMs || 60 * 60_000)));
    else if (parsed.stallLog) console.log(JSON.stringify(recordStallNote(parsed.stallLog, parsed.config)));
    else console.log(JSON.stringify(synchronize(parsed.event, parsed.config)));
  } catch (error) { console.log(JSON.stringify({ outcome: 'PM_REQUIRED', reason: String(error), writes: [], claimableIds: [] })); }
}
