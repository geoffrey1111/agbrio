import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import { queryReviewOverdue, readRecordedItem, recordStallNote, synchronize } from './chain-autosync.mjs';

const THREAD = '01a26b45-9b83-7f43-8a15-ff1a0b8618f8';
const config = { cli: 'D:/fixture/chain.mjs' };

function mockInvoke(items, writesLog) {
  return args => {
    if (args[0] === 'list') {
      return JSON.stringify({
        who: { id: THREAD, p: 'codex', name: '工程线' },
        doing: items.filter(i => i.state === 'doing'),
        pending: items.filter(i => i.state === 'sent'),
        blocked: [],
        upstream: [],
        windows: [],
      });
    }
    writesLog.push(args);
    return 'ok';
  };
}

test('does not misattribute delivery of t-counter-parent-highlight to unrelated sole active item t-counter-g3-ai', () => {
  const writes = [];
  const items = [{ id: 't-counter-g3-ai', state: 'sent' }];
  const res = synchronize(
    {
      threadId: THREAD,
      turnId: '01a26bf7-a0bc-7353-a269-24a0d132fc14',
      state: 'RESULT_READY',
      text: '【交付】t-counter-parent-highlight 已完成并自测通过。',
    },
    config,
    mockInvoke(items, writes),
  );
  assert.equal(res.outcome, 'PM_REQUIRED');
  assert.equal(res.reason, 'ITEM_ID_NOT_IN_ACTIVE_LIST');
  assert.equal(writes.length, 0);
});

test('first-line item ID wins even when body mentions another active item', () => {
  const writes = [];
  const items = [
    { id: 't-counter-parent-highlight', state: 'doing' },
    { id: 't-counter-g3-ai', state: 'sent' },
  ];
  const res = synchronize(
    {
      threadId: THREAD,
      turnId: 'turn-1',
      state: 'RESULT_READY',
      text: '【交付】t-counter-parent-highlight 完成。\n下一步再处理 t-counter-g3-ai。',
    },
    config,
    mockInvoke(items, writes),
  );
  assert.equal(res.outcome, 'APPLIED');
  assert.equal(writes.length, 1);
  assert.equal(writes[0][0], 'set');
  assert.equal(writes[0][1], 't-counter-parent-highlight');
  assert.equal(writes[0][2], 'review');
});

test('first line names two active items: the doing one wins (user 12-16)', () => {
  const writes = [];
  const items = [
    { id: 't-counter-parent-highlight', state: 'doing' },
    { id: 't-counter-g3-ai', state: 'sent' },
  ];
  const res = synchronize(
    { threadId: THREAD, turnId: 'turn-2', state: 'RESULT_READY', text: '【交付】本次涉及 t-counter-parent-highlight 和 t-counter-g3-ai。' },
    config, mockInvoke(items, writes),
  );
  assert.equal(res.outcome, 'APPLIED');
  assert.deepEqual(writes[0].slice(0, 3), ['set', 't-counter-parent-highlight', 'review']);
});

// Richer list: blocked (sent + wait) and windows (queued) are separate buckets, as in chain.mjs lineList.
function listInvoke(buckets, writesLog) {
  return args => {
    if (args[0] === 'list') return JSON.stringify({ who: { id: THREAD, p: 'codex', name: '工程线' }, doing: [], pending: [], blocked: [], upstream: [], windows: [], ...buckets });
    writesLog.push(args);
    return 'ok';
  };
}
const ev = (text, state = 'RESULT_READY') => ({ threadId: THREAD, turnId: 'turn-x', state, text });
const line = {
  doing: [{ id: 'g-battle-split-impl', state: 'doing' }],
  blocked: [{ id: 't-g3-a', state: 'sent', wait: { k: '等人', x: 'PM' } }, { id: 't-g3-b', state: 'sent', wait: { k: '等人', x: 'PM' } }],
  windows: [{ id: 't-ui-178', state: 'queued' }],
};

test('no ID written, one doing among blocked/window items: delivery goes to the doing item', () => {
  const writes = [];
  const res = synchronize(ev('【交付】已送 Main **d8d0e93b**，唯一父 **576997cb**。\n详见交回单。'), config, listInvoke(line, writes));
  assert.equal(res.outcome, 'APPLIED');
  assert.deepEqual(writes[0].slice(0, 3), ['set', 'g-battle-split-impl', 'review']);
});

test('RUNNING with empty text and one doing: recognised, no write, not PM_REQUIRED', () => {
  const writes = [];
  const res = synchronize(ev('', 'RUNNING'), config, listInvoke(line, writes));
  assert.equal(res.outcome, 'APPLIED');
  assert.equal(writes.length, 0);
});

test('[编号] without t- prefix and CJK-adjacent IDs are recognised; doing preferred over a queued mention', () => {
  const writes = [];
  const buckets = { doing: [{ id: 'a-unit-variety-models', state: 'doing' }], pending: [{ id: 'n-ai-v2-headless', state: 'sent' }] };
  const res = synchronize(ev('【交付】[a-unit-variety-models] 完成，下一件n-ai-v2-headless待领'), config, listInvoke(buckets, writes));
  assert.equal(res.outcome, 'APPLIED');
  assert.deepEqual(writes[0].slice(0, 3), ['set', 'a-unit-variety-models', 'review']);
  const w2 = [];
  const r2 = synchronize(ev('【卡住】n-ai-v2-headless缺上游'), config, listInvoke(buckets, w2));
  assert.equal(r2.outcome, 'APPLIED');
  assert.equal(w2[0][1], 'n-ai-v2-headless');
});

test('temp folder "<编号>_<短号>" counts as its item, not as an unknown ID', () => {
  const writes = [];
  const buckets = { doing: [{ id: 't-ui-147-shield-badge-overflow', state: 'doing' }], blocked: [{ id: 't-ui-150', state: 'sent', wait: { k: '等人', x: 'PM' } }] };
  const res = synchronize(ev('【交付】离线补丁完成。[差分](D:/desktop/临时处理/t-ui-147-shield-badge-overflow_01a26dec/交回.md)'), config, listInvoke(buckets, writes));
  assert.equal(res.outcome, 'APPLIED');
  assert.equal(writes[0][1], 't-ui-147-shield-badge-overflow');
});

test('no ID, no doing, sole item is blocked: never written (old fallback would set it to review)', () => {
  const writes = [];
  const res = synchronize(ev('【交付】完成'), config, listInvoke({ blocked: [line.blocked[0]] }, writes));
  assert.equal(res.outcome, 'PM_REQUIRED');
  assert.equal(writes.length, 0);
});

test('two mentioned items, neither doing: still ambiguous, no write', () => {
  const writes = [];
  const res = synchronize(ev('【交付】t-g3-a 和 t-g3-b 都已交'), config, listInvoke(line, writes));
  assert.equal(res.outcome, 'PM_REQUIRED');
  assert.equal(res.reason, 'AMBIGUOUS_FIRST_LINE_ITEM_IDS');
  assert.equal(writes.length, 0);
});

test('explicit ID of an item not on this line still refuses to fall back to the doing item', () => {
  const writes = [];
  const res = synchronize(ev('【交付】t-other-line-item 已完成'), config, listInvoke(line, writes));
  assert.equal(res.outcome, 'PM_REQUIRED');
  assert.equal(res.reason, 'ITEM_ID_NOT_IN_ACTIVE_LIST');
  assert.equal(writes.length, 0);
});

for (const state of ['RUNNING', 'RESULT_READY']) test(`${state}: no assignment is SKIPPED, never a write`, () => {
  const writes = [];
  const res = synchronize(ev('', state), config, listInvoke({}, writes));
  assert.equal(res.outcome, 'SKIPPED'); assert.equal(res.reason, 'NO_ITEM'); assert.equal(writes.length, 0);
});
test('RUNNING without doing is SKIPPED even when pending item is explicitly named', () => {
  const writes = [];
  const res = synchronize(ev('t-pending', 'RUNNING'), config, listInvoke({pending:[{id:'t-pending',state:'sent'}]}, writes));
  assert.equal(res.outcome, 'SKIPPED'); assert.equal(res.reason, 'RUNNING_NO_DOING'); assert.equal(writes.length, 0);
});
test('two doing items remain ambiguous', () => {
  const writes = [];
  const res = synchronize(ev('【交付】t-one 和 t-two'), config, listInvoke({doing:[{id:'t-one',state:'doing'},{id:'t-two',state:'doing'}]},writes));
  assert.equal(res.outcome, 'PM_REQUIRED'); assert.equal(writes.length,0);
});
test('explicit unknown bracketed item does not fall back to another doing item', () => {
  const writes = [];
  const res = synchronize(ev('【交付】[s-other]'),config,listInvoke(line,writes));
  assert.equal(res.reason,'ITEM_ID_NOT_IN_ACTIVE_LIST'); assert.equal(writes.length,0);
});

for(const id of ['a-unassigned','n-unassigned','s-unassigned']) test(`unknown explicit ${id} cannot complete the doing item`,()=>{
 const writes=[];const r=synchronize(ev('【交付】'+id+' 已交'),config,listInvoke(line,writes));
 assert.equal(r.reason,'ITEM_ID_NOT_IN_ACTIVE_LIST');assert.equal(writes.length,0);
});
test('a real item ID ending in underscore and eight hex digits is not rewritten as a temp folder',()=>{
 const writes=[];const r=synchronize(ev('【交付】[t-real_deadbeef]'),config,listInvoke({doing:[{id:'t-real_deadbeef',state:'doing'}]},writes));
 assert.equal(r.outcome,'APPLIED');assert.equal(writes[0][1],'t-real_deadbeef');
});

test('an explicit unowned item mixed with an owned mention cannot complete the owned item',()=>{
 const writes=[];const r=synchronize(ev('【交付】[t-other-line]，参考 g-battle-split-impl'),config,listInvoke(line,writes));
 assert.equal(r.reason,'ITEM_ID_NOT_IN_ACTIVE_LIST');assert.equal(writes.length,0);
});

const startedAt=Date.parse('2026-12-16T05:50:30Z'),observedAt=Date.parse('2026-12-16T05:53:00Z');
const recorded={state:'review',by:`Codex 工程线 ${THREAD}`,at:Date.parse('2026-12-16T05:52:00Z')};
for(const state of ['review','done']) test(`self-recorded ${state} skips with zero writes`,()=>{
 const writes=[];const r=synchronize({...ev('【交付】[t-finished]'),startedAt,observedAt},config,listInvoke(line,writes),()=>({...recorded,state}));
 assert.equal(r.outcome,'SKIPPED');assert.equal(r.reason,'ALREADY_RECORDED');assert.equal(writes.length,0);
});
for(const change of [{by:'Codex other 00000000-0000-4000-8000-000000000001'},{at:startedAt-1},{at:observedAt+1},{state:'doing'},{proxy:'Starling 宿主 自动同步'}])test(`insufficient proof stays visible ${JSON.stringify(change)}`,()=>{
 const r=synchronize({...ev('【交付】[t-finished]'),startedAt,observedAt},config,listInvoke(line,[]),()=>({...recorded,...change}));assert.equal(r.outcome,'PM_REQUIRED');
});
test('missing turn start keeps the unowned-ID warning',()=>{
 const r=synchronize({...ev('【交付】[t-finished]'),observedAt},config,listInvoke(line,[]),()=>recorded);assert.equal(r.outcome,'PM_REQUIRED');
});

test('real chain data uses latest writer, current effective state and +08:00 minute precision',()=>{
 const dir=fs.mkdtempSync('D:/desktop/临时处理/t-agbrio-self-review-fixture-');
 const cfg={cli:dir+'/chain.mjs',dataDir:dir};
 fs.writeFileSync(dir+'/chain.json',JSON.stringify({nodes:[]}));fs.writeFileSync(dir+'/ops.json',JSON.stringify({added:[{id:'t-finished',state:'doing'}],state:{'t-finished':{s:'review'}}}));
 const row={id:'t-finished',s:'review',by:`Codex 工程线 ${THREAD}`,d:'2026-12-16',t:'13:52'};
 fs.writeFileSync(dir+'/log.jsonl',JSON.stringify(row)+'\n');
 assert.deepEqual(readRecordedItem(cfg,'t-finished'),{state:'review',by:row.by,proxy:undefined,at:recorded.at});
 fs.appendFileSync(dir+'/log.jsonl',JSON.stringify({id:row.id,d:row.d,t:row.t,by:'工具',n:'验收即清理：Move',freeResult:[]})+'\n');assert.equal(readRecordedItem(cfg,'t-finished').by,row.by);
 fs.appendFileSync(dir+'/log.jsonl',JSON.stringify({...row,by:'总管理',s:undefined,t:'13:53'})+'\n');assert.equal(readRecordedItem(cfg,'t-finished').by,'总管理');
 fs.appendFileSync(dir+'/log.jsonl','{"partial":');assert.equal(readRecordedItem(cfg,'t-finished'),null);
});

test('only one explicit body ID can prove prior recording; multiple body IDs stay visible',()=>{
 const base={...ev('【交付】已记review\n见 [t-finished]'),startedAt,observedAt};
 assert.equal(synchronize(base,config,listInvoke(line,[]),()=>recorded).reason,'ALREADY_RECORDED');
 assert.equal(synchronize({...base,text:base.text+' 和 [t-other]'},config,listInvoke(line,[]),()=>recorded).outcome,'PM_REQUIRED');
});

test('another inactive g-prefix ID prevents unique-body self-record proof',()=>{
 const r=synchronize({...ev('【交付】已记review\n[t-finished] 另提 g-other-inactive'),startedAt,observedAt},config,listInvoke(line,[]),()=>recorded);
 assert.notEqual(r.reason,'ALREADY_RECORDED');
});

test('many explicit IDs cannot trigger unbounded proof reads',()=>{
 let reads=0;const text='【交付】'+Array.from({length:9},(_,i)=>`[t-many-${i}]`).join(' ');
 const r=synchronize({...ev(text),startedAt,observedAt},config,listInvoke(line,[]),()=>{reads++;return recorded});
 assert.notEqual(r.reason,'ALREADY_RECORDED');assert.equal(reads,0);
});

test('recordStallNote logs note only to doing item and skips when no doing item exists',()=>{
 const writes=[];
 const res=recordStallNote({threadId:THREAD,text:'Starling 自动恢复：回合 t-1 已停掉并续做'},config,mockInvoke([{id:'t-doing-1',state:'doing'}],writes));
 assert.equal(res.outcome,'APPLIED');
 assert.equal(res.itemId,'t-doing-1');
 assert.equal(writes.length,1);
 assert.equal(writes[0][0],'note');
 assert.equal(writes[0][1],'t-doing-1');
 const skipped=recordStallNote({threadId:THREAD,text:'Starling 自动恢复'},config,mockInvoke([{id:'t-sent-1',state:'sent'}],writes));
 assert.equal(skipped.outcome,'SKIPPED');
 assert.equal(skipped.reason,'NO_DOING_ITEM');
 assert.equal(writes.length,1);
});

test('queryReviewOverdue returns only review items >= 60m with who.d/t or log fallback',()=>{
 const dir=fs.mkdtempSync('D:/desktop/临时处理/t-agbrio-review-overdue-fixture-');
 const cfg={cli:dir+'/chain.mjs',dataDir:dir};
 const nowMs=Date.parse('2026-12-18T23:55:00+08:00');
 fs.writeFileSync(dir+'/chain.json',JSON.stringify({nodes:[
  {id:'t-old-review',name:'旧待审件',state:'doing',who:{id:THREAD,name:'Main'}},
  {id:'t-fresh-review',name:'刚交审件',state:'doing',who:{id:THREAD,name:'Main'}},
  {id:'t-log-fallback',name:'缺时间戳靠日志',state:'doing',who:{id:THREAD,name:'Main'}},
  {id:'t-done-old',name:'已完成',state:'done',who:{id:THREAD,name:'Main'}}
 ]}));
 fs.writeFileSync(dir+'/ops.json',JSON.stringify({state:{
  't-old-review':{s:'review',who:{id:THREAD,name:'Main',d:'2026-12-18',t:'22:00'}},
  't-fresh-review':{s:'review',who:{id:THREAD,name:'Main',d:'2026-12-18',t:'23:30'}},
  't-log-fallback':{s:'review',who:{id:THREAD,name:'Main'}}
 }}));
 fs.writeFileSync(dir+'/log.jsonl',JSON.stringify({id:'t-log-fallback',s:'review',d:'2026-12-18',t:'21:15'})+'\n');
 const res=queryReviewOverdue(cfg,nowMs,60*60_000);
 assert.equal(res.outcome,'OK');
 assert.equal(res.items.length,2);
 assert.equal(res.items[0].id,'t-log-fallback');
 assert.equal(res.items[0].reviewSince,'2026-12-18 21:15');
 assert.equal(res.items[0].reviewSinceMs,Date.parse('2026-12-18T21:15:00+08:00'));
 assert.equal(res.items[0].overdueMs,160*60_000);
 assert.equal(res.items[0].overdueMinutes,160);
 assert.equal(res.items[1].id,'t-old-review');
 assert.equal(res.items[1].reviewSince,'2026-12-18 22:00');
 assert.equal(res.items[1].overdueMs,115*60_000);
 assert.equal(res.items[1].overdueMinutes,115);
});
