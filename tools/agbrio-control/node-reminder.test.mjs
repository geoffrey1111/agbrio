import test from 'node:test';
import assert from 'node:assert/strict';
import {queryNodesDue,queryClaimable} from './chain-autosync.mjs';
const executor='01a26b45-9b83-7f43-8a15-ff1a0b8618f8',pm='01a26b25-d4c4-78e1-869c-0e440d86ca09';
const config={cli:'D:/fixture/chain.mjs'};
test('reads the exact due command without changing task state',()=>{
 const row={id:'t-fixture',name:'fixture',seq:1,at:'2026-12-15 12:00',expect:'可验证进度',pm,pmWho:'PM',executor,executorWho:'执行线',state:'doing',budget:null};
 const calls=[];assert.deepEqual(queryNodesDue(config,args=>{calls.push(args);return JSON.stringify([row]);}),[row]);
 assert.deepEqual(calls,[['nodes','due','--json']]);
});
test('future pending nodes suppress idle claimable reminders only for owned focus work',()=>{
 const list={who:{id:executor,p:'codex'},doing:[],pending:[{id:'t-focus',state:'sent',missing:[]}],blocked:[],upstream:[],windows:[]};
 const ops={focus:{ids:['t-focus']},checkpoints:{'t-focus':[{seq:1,at:'2099-12-31 23:59'}]}};
 assert.deepEqual(queryClaimable({threadId:executor},config,()=>JSON.stringify(list),()=>ops).claimableIds,[]);
 const completed=structuredClone(ops);completed.checkpoints['t-focus'][0].done={kind:'hit'};
 assert.deepEqual(queryClaimable({threadId:executor},config,()=>JSON.stringify(list),()=>completed).claimableIds,['t-focus']);
 const unrelated=structuredClone(ops);unrelated.focus.ids=['another-task'];
 assert.deepEqual(queryClaimable({threadId:executor},config,()=>JSON.stringify(list),()=>unrelated).claimableIds,['t-focus']);
 const reviewList={...list,pending:[{id:'another-ready',state:'sent',missing:[]}]};
 const reviewOps={...ops,state:{'t-focus':{s:'review',who:{id:executor}}}};
 assert.deepEqual(queryClaimable({threadId:executor},config,()=>JSON.stringify(reviewList),()=>reviewOps).claimableIds,[]);
 const folded={...ops,state:{}};
 assert.deepEqual(queryClaimable({threadId:executor},config,()=>JSON.stringify(reviewList),()=>folded,()=>({nodes:[{id:'t-focus',state:'review',who:{id:executor}}]})).claimableIds,[]);
});
