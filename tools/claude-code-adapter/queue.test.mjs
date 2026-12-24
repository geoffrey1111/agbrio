import test from 'node:test';
import assert from 'node:assert/strict';
import {webcrypto} from 'node:crypto';
import {emit,refreshCwd,textHash} from '../starling-plugin/hooks/register.mjs';
if(!globalThis.crypto)globalThis.crypto=webcrypto;
const sid='10000000-0000-4000-8000-000000000001',instance='20000000-0000-4000-8000-000000000001';
const SPARE=String.raw`C:\Users\x\.claude\spares\spare-a`,PROJECT=String.raw`D:\project`;
function fixture(ok){
 const posts=[];
 const state={identity:{sessionId:sid,cwd:SPARE,version:'2.1.299'},instanceId:instance,origin:'http://127.0.0.1:1',token:'a'.repeat(64),sequence:0,pending:[],queue:Promise.resolve(),stopped:false,delivered:0};
 const $={clock:{now:async()=>100000},http:{fetch:async(_,init)=>{posts.push(JSON.parse(init.body));if(!ok())throw new Error('offline');return{ok:true,status:200,text:'{}'};}},session:{cwd:async()=>PROJECT},ui:{log:async()=>{}}};
 return{state,$,posts};
}
test('missing registration recovers on the next heartbeat with only the same session identity',async()=>{
 const f=fixture(()=>true);
 await emit(f.$,f.state,'SESSION_START');
 f.$.http.fetch=async(_,init)=>{
  const event=JSON.parse(init.body);f.posts.push(event);
  return {ok:true,status:200,text:JSON.stringify(f.posts.length===2?{accepted:false,rejected:'CLAUDE_SESSION_NOT_REGISTERED'}:{accepted:true})};
 };
 await emit(f.$,f.state,'HEARTBEAT');
 await emit(f.$,f.state,'HEARTBEAT');
 assert.deepEqual(f.posts.map(e=>e.kind),['SESSION_START','HEARTBEAT','SESSION_START','HEARTBEAT']);
 assert(f.posts.every(e=>e.sessionId===sid&&e.instanceId===instance&&e.cwd===SPARE&&e.text===null));
 assert.equal(f.state.delivered,3);
});
test('an authorization denial never creates another registration or drops the queued event',async()=>{
 const f=fixture(()=>true);
 await emit(f.$,f.state,'SESSION_START');
 f.$.http.fetch=async(_,init)=>{f.posts.push(JSON.parse(init.body));return {ok:false,status:401};};
 for(let i=0;i<3;i++)await assert.rejects(emit(f.$,f.state,'HEARTBEAT'));
 assert.equal(f.posts.filter(e=>e.kind==='SESSION_START').length,1);
 assert.equal(new Set(f.posts.slice(1).map(e=>e.eventId)).size,1);
 assert.equal(f.state.pending[0].kind,'HEARTBEAT');
});
test('while Starling is unreachable heartbeats never fill the queue or switch the session off',async()=>{
 let online=false;const f=fixture(()=>online);
 await emit(f.$,f.state,'SESSION_START').catch(()=>{});
 for(let n=0;n<200;n++)await emit(f.$,f.state,'HEARTBEAT').catch(()=>{});
 assert.equal(f.state.stopped,false);
 assert.deepEqual(f.state.pending.map(e=>e.kind),['SESSION_START','HEARTBEAT']);
 online=true;await emit(f.$,f.state,'HEARTBEAT');
 assert.equal(f.state.pending.length,0);
 const delivered=f.posts.filter((_,i)=>i>=f.posts.length-2).map(e=>e.kind);assert.deepEqual(delivered,['SESSION_START','HEARTBEAT']);
});
test('a normal session keeps its root when its working directory changes',async()=>{
 const f=fixture(()=>true);f.state.identity={...f.state.identity,cwd:PROJECT};f.$.session.cwd=async()=>String.raw`D:\project\src-tauri`;
 await emit(f.$,f.state,'SESSION_START');await refreshCwd(f.$,f.state);await emit(f.$,f.state,'HEARTBEAT');
 assert.deepEqual(f.posts.map(e=>e.cwd),[PROJECT,PROJECT]);
});

test('an invalid SDK HTTP result retains the exact event and cannot show an old HTTP 200',async()=>{
 const f=fixture(()=>true);await emit(f.$,f.state,'SESSION_START');
 assert.equal(f.state.httpStatus,200);
 f.$.http.fetch=async()=>undefined;
 await assert.rejects(()=>emit(f.$,f.state,'HEARTBEAT'),/AGBRIO_HTTP_RESPONSE_INVALID/);
 assert.equal(f.state.httpStatus,null);const event=f.state.pending[0];
 f.$.http.fetch=async(_,init)=>{f.posts.push(JSON.parse(init.body));return{ok:true,status:200,text:'{}'};};
 await emit(f.$,f.state,'HEARTBEAT');
 assert.equal(f.posts.at(-1).eventId,event.eventId);assert.equal(f.state.pending.length,0);
});
test('a spare session follows its current folder for later events',async()=>{
 const f=fixture(()=>true);await emit(f.$,f.state,'SESSION_START');
 await refreshCwd(f.$,f.state);await emit(f.$,f.state,'HEARTBEAT');
 assert.deepEqual(f.posts.map(e=>e.cwd),[SPARE,PROJECT]);
});


test('a native queued prompt cannot block observation heartbeats or completion events',async()=>{
 const f=fixture(()=>true),store=new Map();let release,started,submits=0,offers=0;
 const submitStarted=new Promise(resolve=>started=resolve);
 const gate=new Promise(resolve=>release=resolve);
 const command={requestId:'30000000-0000-4000-8000-000000000001',sessionId:sid,instanceId:instance,cwd:SPARE,text:'approved queued message',textSha256:await textHash('approved queued message')};
 f.$.store={get:async k=>store.get(k),set:async(k,v)=>store.set(k,v)};
 f.$.prompt={submit:async()=>{submits++;started(true);await gate;return{};}};
 f.$.http.fetch=async(_,init)=>{f.posts.push(JSON.parse(init.body));return{ok:true,status:200,text:JSON.stringify(offers++===0?{command}:{})};};
 try{
  const drained=await Promise.race([emit(f.$,f.state,'SESSION_START').then(()=>true),new Promise(r=>setTimeout(()=>r(false),100))]);
  assert.equal(drained,true);assert.equal(await Promise.race([submitStarted,new Promise(r=>setTimeout(()=>r(false),100))]),true);await emit(f.$,f.state,'HEARTBEAT');await emit(f.$,f.state,'COMPLETE');
  assert.equal(submits,1);assert.equal(f.state.pending.length,0);assert.equal(f.posts.at(-1).kind,'COMPLETE');
 }finally{release();}
});

test('bounded observation overflow is reported but never permanently stops liveness',async()=>{
 let online=false;const f=fixture(()=>online);
 for(let n=0;n<64;n++)await emit(f.$,f.state,'RUNNING').catch(()=>{});
 await assert.rejects(()=>emit(f.$,f.state,'COMPLETE'),/AGBRIO_ADAPTER_QUEUE_FULL/);
 assert.equal(f.state.stopped,false);assert.equal(f.state.pending.length,64);assert.equal(f.state.droppedEvents,1);
 online=true;await emit(f.$,f.state,'HEARTBEAT').catch(()=>{});await f.state.queue;
 assert.equal(f.state.pending.length,0);await emit(f.$,f.state,'HEARTBEAT');assert.equal(f.state.stopped,false);
});

test('a repeatedly missing registration has a finite budget and never runs commands from a rejected response',async()=>{
 const f=fixture(()=>true);
 await emit(f.$,f.state,'SESSION_START');
 f.$.http.fetch=async(_,init)=>{
  f.posts.push(JSON.parse(init.body));
  return {ok:true,status:200,text:JSON.stringify({accepted:false,rejected:'CLAUDE_SESSION_NOT_REGISTERED',command:{}})};
 };
 for(let i=0;i<8;i++)await emit(f.$,f.state,'HEARTBEAT');
 assert.equal(f.posts.filter(e=>e.kind==='SESSION_START').length,3);
 assert.equal(f.state.delivered,1);assert.equal(f.state.phase,'REJECTED');assert.equal(f.state.manualError,undefined);
});
