import test from 'node:test';import assert from 'node:assert/strict';
import {tickTaskNotices,appendTaskNotice,registerTaskWait} from '../starling-plugin/hooks/codex-notices.mjs';
const sid='10000000-0000-4000-8000-000000000001',mid='20000000-0000-4000-8000-000000000001';
function fixture(){let time=100000,failAck=false;const data=new Map(),statuses=new Map(),out=[],posts=[];const state={identity:{sessionId:sid,cwd:'D:\\fixture'},instanceId:sid,origin:'http://127.0.0.1:12345',token:'a'.repeat(64)};
 const notices=['QUESTION','GOAL_STATUS'].map((kind,index)=>({id:(index?'b':'a').repeat(64),kind,text:`Starling Codex task notice (metadata only)\nnoticeId: ${(index?'b':'a').repeat(64)}\nkind: ${kind}\n`}));
 const $={clock:{now:async()=>time},store:{get:async k=>structuredClone(data.get(k)),set:async(k,v)=>data.set(k,structuredClone(v))},http:{fetch:async(_url,opts)=>{const p=JSON.parse(opts.body);posts.push(p);if(p.action==='ACK'){if(failAck)throw Error('offline');statuses.set(p.noticeId,'DELIVERED');return{ok:true,text:'{"accepted":true}'};}if(p.action==='CLAIM'){statuses.set(p.noticeId,'UNKNOWN');return{ok:true,text:'{"accepted":true}'};}if(p.action==='REGISTER')return{ok:true,text:JSON.stringify({subscription:{mode:'GOAL'}})};const n=notices.find(n=>!statuses.has(n.id));if(n&&p.action!=='OFFER')statuses.set(n.id,'UNKNOWN');return{ok:true,text:JSON.stringify({subscriptions:[{mode:'GOAL',status:'ACTIVE',threadId:'exact',generation:1}],notice:n??null})};}},prompt:{submit:async v=>{out.push(v);return{};}}};
 return{$,state,data,out,posts,statuses,time:v=>time=v,failAck:v=>failAck=v,append:()=>appendTaskNotice($,state,{door:'prompt',origin:{kind:'plugin',name:'starling-agents'}},{uuid:mid,message:{type:'user',content:out[0].text}})};
}
test('question and final notices are independently submitted and acknowledgement is not inferred',async()=>{const f=fixture();await tickTaskNotices(f.$,f.state);assert.equal(f.out.length,1);assert.equal([...f.data.values()][0][0].status,'UNKNOWN');await f.append();assert.equal(f.statuses.get('a'.repeat(64)),'DELIVERED');f.time(106000);await tickTaskNotices(f.$,f.state);assert.equal(f.out.length,2);assert.match(f.out[1].text,/GOAL_STATUS/);});
test('reload with no plugin cache still cannot replay a Host UNKNOWN attempt',async()=>{const f=fixture();f.$.prompt.submit=async v=>{f.out.push(v);throw Error('lost response');};await tickTaskNotices(f.$,f.state);f.data.clear();f.state.taskNoticeQueue=null;f.time(106000);await tickTaskNotices(f.$,f.state);assert.equal(f.out.filter(v=>v.text.includes('a'.repeat(64))).length,1);});
test('lost receipt transport retries the receipt, not the original notice',async()=>{const f=fixture();await tickTaskNotices(f.$,f.state);f.failAck(true);await f.append();assert.equal([...f.data.values()][0][0].status,'DELIVERED');f.failAck(false);f.time(106000);await tickTaskNotices(f.$,f.state);assert.equal(f.out.filter(v=>v.text.includes('a'.repeat(64))).length,1);assert.equal(f.statuses.get('a'.repeat(64)),'DELIVERED');});
test('foreign append cannot acknowledge and persistence failure submits no native prompt',async()=>{const f=fixture();await tickTaskNotices(f.$,f.state);await appendTaskNotice(f.$,f.state,{door:'prompt',origin:{kind:'user'}},{uuid:mid,message:{type:'user',content:f.out[0].text}});assert.equal(f.posts.filter(p=>p.action==='ACK').length,0);const g=fixture();g.$.store.set=async()=>{throw Error('storage unavailable');};await assert.rejects(()=>tickTaskNotices(g.$,g.state));assert.equal(g.out.length,0);});
test('goal subscription registration contains only exact target metadata',async()=>{const f=fixture();await registerTaskWait(f.$,f.state,{threadId:'exact',generation:1,turnId:'anchor',followGoal:true,ttlSeconds:86400});assert.equal(f.posts[0].followGoal,true);assert.equal(f.posts[0].action,'REGISTER');assert.equal(f.out.length,0);});

test('failed offer/claim transport retries only the persisted pre-submit phase',async()=>{const f=fixture();const fetch=f.$.http.fetch;let failures=1;f.$.http.fetch=async(u,o)=>{if(JSON.parse(o.body).action==='CLAIM'&&failures-->0)throw Error('offline before native call');return fetch(u,o);};await assert.rejects(()=>tickTaskNotices(f.$,f.state));assert.equal(f.out.length,0);assert.equal([...f.data.values()][0][0].status,'PREPARED');f.time(106000);await tickTaskNotices(f.$,f.state);assert.equal(f.out.filter(v=>v.text.includes('a'.repeat(64))).length,1);f.time(112000);await tickTaskNotices(f.$,f.state);assert.equal(f.out.filter(v=>v.text.includes('a'.repeat(64))).length,1);});

test('Antigravity fixed metadata passes the same native claim and receipt fences',async()=>{
 const f=fixture();const fetch=f.$.http.fetch;f.$.http.fetch=async(u,o)=>{const r=await fetch(u,o);if(JSON.parse(o.body).action==='OFFER'){const v=JSON.parse(r.text);if(v.notice)v.notice.text=v.notice.text.replace('Starling Codex','Starling Antigravity');return{...r,text:JSON.stringify(v)};}return r;};
 await tickTaskNotices(f.$,f.state);assert.equal(f.out.length,1);assert.match(f.out[0].text,/^Starling Antigravity task notice/);assert.equal(f.statuses.get('a'.repeat(64)),'UNKNOWN');await f.append();assert.equal(f.statuses.get('a'.repeat(64)),'DELIVERED');
 f.time(106000);await tickTaskNotices(f.$,f.state);assert.equal(f.out.filter(v=>v.text.includes('a'.repeat(64))).length,1);
});
test('unrecognized provider metadata cannot be submitted or claim a notice',async()=>{
 const f=fixture();const fetch=f.$.http.fetch;f.$.http.fetch=async(u,o)=>{const r=await fetch(u,o);const v=JSON.parse(r.text);if(v.notice)v.notice.text=v.notice.text.replace('Starling Codex','Starling untrusted');return{...r,text:JSON.stringify(v)};};await assert.rejects(()=>tickTaskNotices(f.$,f.state),/AGBRIO_NOTICE_INVALID/);assert.equal(f.out.length,0);assert.equal(f.posts.filter(p=>p.action==='CLAIM').length,0);
});
test('prompt pacing prevents 1-second bursts and coalesced native user rows settle all matching notices',async()=>{
 const f=fixture();
 await tickTaskNotices(f.$,f.state);
 assert.equal(f.out.length,1);
 // 2 seconds later while first PROMPT is still awaiting session.append: second notice is buffered, not burst-submitted.
 f.time(102000);
 await tickTaskNotices(f.$,f.state);
 assert.equal(f.out.length,1,'second notice should wait while prior PROMPT is still in-flight');
 // After 16 seconds the gate releases and submits the second notice; then Claude Code coalesces both into one user row.
 f.time(116000);
 await tickTaskNotices(f.$,f.state);
 assert.equal(f.out.length,2);
 const framed=`The starling-agents plugin sent a message:\n${f.out[0].text.trimEnd()}\n${f.out[1].text.trimEnd()}\n\nThis is how Claude Code surfaces a prompt a plugin submits between turns.`;
 // Wait: exact texts in fixture end with '\n', simulate Claude joining them verbatim.
 const verbatim=`The starling-agents plugin sent a message:\n${f.out[0].text}\n${f.out[1].text}\n\nThis is how Claude Code surfaces a prompt a plugin submits between turns.`;
 await appendTaskNotice(f.$,f.state,{door:'prompt',origin:{kind:'plugin',name:'starling-agents'}},{uuid:mid,type:'user',message:{role:'user',content:verbatim}});
 await new Promise(r=>setTimeout(r,20));
 assert.equal(f.statuses.get('a'.repeat(64)),'DELIVERED');
 assert.equal(f.statuses.get('b'.repeat(64)),'DELIVERED');
});

test('large merged metadata is one original claim and prompt, restart never replays it',async()=>{const f=fixture();const id='c'.repeat(64);const text=`Starling Codex task notice (metadata only)\nnoticeId: ${id}\nbatch: true\n`+Array.from({length:100},(_,i)=>`noticeId: ${String(i).padStart(64,'0')} · threadId: exact-${i} · turnId: turn-${i} · state: completed\n`).join('');assert.ok(text.length>8192);f.$.http.fetch=async(_url,opts)=>{const p=JSON.parse(opts.body);f.posts.push(p);if(p.action==='CLAIM'){f.statuses.set(id,'UNKNOWN');return{ok:true,text:'{"accepted":true}'}};return{ok:true,text:JSON.stringify({subscriptions:[],notice:f.statuses.has(id)?null:{id,kind:'TURN_RESULT',text}})}};await tickTaskNotices(f.$,f.state);assert.equal(f.out.length,1);assert.equal(f.out[0].text,text);f.state.taskNoticeQueue=null;f.data.clear();f.time(106000);await tickTaskNotices(f.$,f.state);assert.equal(f.out.length,1);});
