import test from 'node:test';
import assert from 'node:assert/strict';
import {handleCodexWait,tickCodexWaits,registerCodexWait,waitNotice,appendCodexWait} from '../starling-plugin/hooks/codex-wait.mjs';
const sid='10000000-0000-4000-8000-000000000001',tid='20000000-0000-4000-8000-000000000001',turn='30000000-0000-4000-8000-000000000001';
const input={action:'wait',followTask:false,threadId:tid,generation:1,turnId:turn};
function fixture(){
 let time=100000,status='RUNNING',failure=false,submits=0,calls=0;const data=new Map(),hooks={};
 const state={identity:{sessionId:sid,cwd:'D:\\fixture'},instanceId:sid,origin:'http://127.0.0.1:12345',token:'a'.repeat(64),stopped:false};
 const $={clock:{now:async()=>time},store:{get:async k=>structuredClone(data.get(k)),set:async(k,v)=>data.set(k,structuredClone(v))},http:{fetch:async()=>{calls++;if(failure)throw Error('network');return{ok:true,text:JSON.stringify({...input,state:status,subscriptions:[]})};}},prompt:{submit:async()=>{submits++;return{};}}};
 registerCodexWait((n,a,b)=>{hooks[n]=b??a;return{catch:()=>{}};},state);
 hooks['session.append']=async($,e,next)=>appendCodexWait($,state,e,await next(e));
 return{$,state,data,hooks,time:v=>time=v,status:v=>status=v,fail:v=>failure=v,submits:()=>submits,calls:()=>calls,wait:()=>handleCodexWait($,state,input),tick:()=>tickCodexWaits($,state)};
}
test('one exact terminal result wakes once; native acceptance alone stays UNKNOWN',async()=>{
 const f=fixture();await f.wait();await f.tick();assert.equal(f.submits(),0);
 f.status('RESULT_READY');f.time(106000);await f.tick();assert.equal(f.submits(),1);
 f.time(112000);await f.tick();await f.wait();assert.equal(f.submits(),1);
 assert.equal((await handleCodexWait(f.$,f.state,{action:'status'})).waits[0].status,'UNKNOWN');
});
test('durable reservation prevents resend after reload or ambiguous native failure',async()=>{
 const f=fixture();await f.wait();f.status('RESULT_READY');f.$.prompt.submit=async()=>{throw Error('uncertain');};await f.tick();
 f.state.codexWaitQueue=null;f.time(120000);await f.tick();assert.equal(f.submits(),0);
 assert.equal((await f.wait()).wait.status,'UNKNOWN');
});
test('store failure before reservation produces no prompt',async()=>{
 const f=fixture();await f.wait();f.status('RESULT_READY');f.$.store.set=async()=>{throw Error('disk');};await assert.rejects(f.tick);assert.equal(f.submits(),0);
});
test('cancel and expiry stop notices; uncertain attempts cannot be unlocked by cancel',async()=>{
 for(const mode of ['cancel','expire']){const f=fixture();await f.wait();if(mode==='cancel')await handleCodexWait(f.$,f.state,{...input,action:'cancel'});else f.time(86501000);f.status('RESULT_READY');await f.tick();assert.equal(f.submits(),0);}
 const f=fixture();await f.wait();f.status('RESULT_READY');await f.tick();assert.equal((await handleCodexWait(f.$,f.state,{...input,action:'cancel'})).wait.status,'UNKNOWN');
});
test('mismatched source and offline responses never wake; recovery resumes waiting only',async()=>{
 const f=fixture();await f.wait();f.fail(true);await f.tick();assert.equal(f.submits(),0);f.fail(false);f.status('RESULT_READY');f.time(106000);await f.tick();assert.equal(f.submits(),1);
 const g=fixture();g.$.http.fetch=async()=>({ok:true,text:JSON.stringify({...input,turnId:sid,state:'RESULT_READY'})});await assert.rejects(g.wait);assert.equal(g.data.size,0);
});
test('foreign session, stopped session, invalid target and excessive TTL fail closed',async()=>{
 const f=fixture();for(const change of [{threadId:'title'},{turnId:'x'},{generation:0},{ttlSeconds:86401}])await assert.rejects(()=>handleCodexWait(f.$,f.state,{...input,...change}));
 await f.wait();f.state.identity={sessionId:turn,cwd:'D:\\fixture'};assert.deepEqual((await handleCodexWait(f.$,f.state,{action:'status'})).waits,[]);
 f.state.stopped=true;await assert.rejects(f.tick);
});
test('only independently stored exact plugin notification is delivery proof',async()=>{
 const f=fixture();await f.wait();f.status('RESULT_READY');await f.tick();const text=waitNotice(input,'RESULT_READY');
 const e={door:'prompt',origin:{kind:'plugin',name:'starling-agents'}};
 const result={uuid:sid,message:{type:'user',content:text}};
 for(const extra of [{agentId:'child'},{origin:{kind:'user'}}])await f.hooks['session.append'](f.$,{...e,...extra},async()=>result);
 assert.equal((await f.wait()).wait.status,'UNKNOWN');
 await f.hooks['session.append'](f.$,e,async()=>({...result,message:{type:'user',content:'changed'}}));assert.equal((await f.wait()).wait.status,'UNKNOWN');
 await f.hooks['session.append'](f.$,e,async()=>result);assert.equal((await f.wait()).wait.status,'DELIVERED');
});
test('parallel wait and tick deduplicate; no body or user identity is submitted',async()=>{
 const f=fixture();await Promise.all([f.wait(),f.wait()]);f.status('ACTION_REQUIRED');let submitted;f.$.prompt.submit=async v=>{submitted=v;};await Promise.all([f.tick(),f.tick()]);
 assert.equal((await handleCodexWait(f.$,f.state,{action:'status'})).waits.length,1);assert.equal(submitted.asUser,undefined);assert.match(submitted.text,/metadata only/);
});
test('heartbeat without any registered wait performs no source request',async()=>{const f=fixture();await f.tick();assert.equal(f.calls(),0);});
test('shared plugin storage keeps simultaneous Claude sessions independent across reload',async()=>{
 const f=fixture();await f.wait();f.$.http.fetch=async(_,init)=>({ok:true,text:JSON.stringify({...JSON.parse(init.body),state:'RUNNING',subscriptions:[]})});const other={...f.state,identity:{sessionId:turn,cwd:'D:\\fixture'},codexWaitQueue:null};
 await handleCodexWait(f.$,other,{...input,threadId:sid});
 assert.equal((await handleCodexWait(f.$,f.state,{action:'status'})).waits[0].threadId,tid);
 assert.equal((await handleCodexWait(f.$,other,{action:'status'})).waits[0].threadId,sid);
 const reloaded={...f.state,instanceId:turn,codexWaitQueue:null};assert.equal((await handleCodexWait(f.$,reloaded,{action:'status'})).waits[0].status,'WAITING');
});

test('settled history never exhausts the active slots and archived turns never submit twice',async()=>{
 const f=fixture();f.$.http.fetch=async(_,init)=>({ok:true,text:JSON.stringify({...JSON.parse(init.body),state:'RUNNING',subscriptions:[]})});
 const items=Array.from({length:64},(_,i)=>({...input,turnId:`30000000-0000-4000-8000-${String(i+1).padStart(12,'0')}`,status:'DELIVERED',expiresAt:200000}));
 f.data.set(`agbrio-codex-waits-v1:${sid}`,{...f.state.identity,waits:items});
 await handleCodexWait(f.$,f.state,{...input,turnId:'40000000-0000-4000-8000-000000000001'});
 const status=await handleCodexWait(f.$,f.state,{action:'status'});assert.equal(status.capacity.waiting,1);assert.ok(status.waits.length<=33);
 const old=await handleCodexWait(f.$,f.state,{...input,turnId:items[0].turnId});assert.equal(old.wait.status,'DELIVERED');assert.equal(f.submits(),0);
});
test('more than eight live waits are accepted while an actual bounded active limit is explicit',async()=>{
 const f=fixture();f.$.http.fetch=async(_,init)=>({ok:true,text:JSON.stringify({...JSON.parse(init.body),state:'RUNNING',subscriptions:[]})});
 for(let i=0;i<128;i++)await handleCodexWait(f.$,f.state,{...input,turnId:`50000000-0000-4000-8000-${String(i+1).padStart(12,'0')}`});
 assert.equal((await handleCodexWait(f.$,f.state,{action:'status'})).capacity.waiting,128);
 await assert.rejects(handleCodexWait(f.$,f.state,{...input,turnId:'60000000-0000-4000-8000-000000000001'}),/AGBRIO_WAIT_ACTIVE_LIMIT/);
});

test('explicit expired exact turn renewal revalidates without unlocking uncertain sends',async()=>{const f=fixture();await handleCodexWait(f.$,f.state,{...input,ttlSeconds:30});f.time(140000);let r=await handleCodexWait(f.$,f.state,{...input,ttlSeconds:86400});assert.equal(r.wait.status,'WAITING');assert.equal(r.wait.expiresAt,140000+86400000);f.status('RESULT_READY');await f.tick();r=await handleCodexWait(f.$,f.state,{...input,ttlSeconds:86400});assert.equal(r.wait.status,'UNKNOWN');assert.equal(f.submits(),1);});

test('legacy UNKNOWN with an independent native receipt settles without a second submission',async()=>{const f=fixture();await f.wait();f.status('RESULT_READY');await f.tick();assert.equal(f.submits(),1);const fetch=f.$.http.fetch;f.$.http.fetch=async(u,o)=>JSON.parse(o.body).action==='RECONCILE_LEGACY'?{ok:true,text:JSON.stringify({receipts:[{...input,messageId:sid}]})}:fetch(u,o);f.time(140000);await f.tick();assert.equal((await handleCodexWait(f.$,f.state,{action:'status'})).waits[0].status,'DELIVERED');assert.equal(f.submits(),1);});

test('native stored user envelope also acknowledges only the exact plugin notice',async()=>{const f=fixture();await f.wait();f.status('RESULT_READY');await f.tick();const r={type:'user',uuid:sid,message:{role:'user',content:waitNotice(input,'RESULT_READY')}};await appendCodexWait(f.$,f.state,{door:'delivery',origin:{kind:'plugin',name:'starling-agents'}},r);assert.equal((await handleCodexWait(f.$,f.state,{action:'status'})).waits[0].status,'DELIVERED');assert.equal(f.submits(),1);});

test('status reads durable Host subscriptions even when local plugin storage is empty',async()=>{const f=fixture();f.$.http.fetch=async()=>({ok:true,text:JSON.stringify({subscriptions:[{id:'durable',mode:'TASK',status:'ACTIVE',threadId:tid,generation:1}]})});const v=await handleCodexWait(f.$,f.state,{action:'status'});assert.equal(v.persistentSubscriptions[0].id,'durable');assert.equal(v.capacity.waiting,1);assert.equal(v.capacity.persistentActive,1);assert.equal(v.capacity.legacyWaiting,0);assert.equal(f.submits(),0);});
test('registration failures preserve safe Host reason and HTTP status without raw secrets',async()=>{const f=fixture();f.$.http.fetch=async()=>({ok:false,status:400,text:JSON.stringify({error:'CLAUDE_ROOT_CHANGED',token:'PRIVATE_DO_NOT_FORWARD'})});const result=JSON.parse((await f.hooks['tool.call'](f.$,{action:'wait',threadId:tid,generation:1,followTask:true})).result);assert.equal(result.error,'CLAUDE_ROOT_CHANGED');assert.equal(result.httpStatus,400);assert.ok(!JSON.stringify(result).includes('PRIVATE_DO_NOT_FORWARD'));});

test('expired Claude authorization asks to reconnect without changing executor assignment',async()=>{
 const f=fixture();
 f.$.http.fetch=async()=>({ok:false,status:401,text:JSON.stringify({error:'CLAUDE_CONNECTION_UNAUTHORIZED'})});
 const result=JSON.parse((await f.hooks['tool.call'](f.$,input)).result);
 assert.equal(result.error,'CLAUDE_CONNECTION_UNAUTHORIZED');
 assert.match(result.instruction,/reconnect the Claude Code plugin/);
 assert.match(result.instruction,/Adding the executor again cannot restore/);
 assert.equal(f.submits(),0);
});
