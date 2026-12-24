import test from 'node:test';
import assert from 'node:assert/strict';
import {webcrypto} from 'node:crypto';
import {acceptManual,registerManual,textHash,flushReceipt} from '../starling-plugin/hooks/register.mjs';
if(!globalThis.crypto)globalThis.crypto=webcrypto;
const sid='10000000-0000-4000-8000-000000000001',instance='20000000-0000-4000-8000-000000000001',rid='30000000-0000-4000-8000-000000000001',row='40000000-0000-4000-8000-000000000001';
async function fixture(){
 const store=new Map(),posts=[];let submits=0;let appended;
 const state={identity:{sessionId:sid,cwd:'D:\\fixture'},instanceId:instance,origin:'http://127.0.0.1:12345',token:'a'.repeat(64),stopped:false};
 const command={requestId:rid,sessionId:sid,instanceId:instance,cwd:state.identity.cwd,text:'Exact approved\n中文\n```code```'};command.textSha256=await textHash(command.text);
 const $={clock:{now:async()=>100000},store:{get:async key=>store.get(key),set:async(key,v)=>store.set(key,structuredClone(v))},http:{fetch:async(url,init)=>{if(url.endsWith('/receipts'))posts.push(JSON.parse(init.body));return{ok:true};}},prompt:{submit:async({text})=>{submits++;return{text};}}};
 registerManual((name,fn)=>{assert.equal(name,'session.append');appended=fn;return{catch:()=>{}};},state);
 return{$,state,command,store,posts,submits:()=>submits,append:async(extra={})=>{const e={door:'prompt',origin:{kind:'plugin',name:'starling-agents'},uuid:row,message:{type:'user',role:'user',content:[{type:'text',text:command.text}]},...extra};return appended($,e,async()=>({uuid:row,message:e.message}));}};
}
test('submission is not SENT until the exact final native row is stored; replay never resubmits',async()=>{
 const f=await fixture();await acceptManual(f.$,f.state,f.command);assert.equal(f.submits(),1);assert.equal(f.posts.at(-1).status,'SUBMITTED');assert.equal(f.posts.filter(r=>r.status==='SENT').length,0);assert(f.state.manualActive);
 await f.append();assert.equal(f.posts.at(-1).status,'SENT');assert.equal(f.posts.at(-1).messageId,row);assert.equal(f.state.manualActive,null);
 await acceptManual(f.$,f.state,f.command);assert.equal(f.submits(),1);assert.equal(f.posts.at(-1).status,'SENT');
});
test('subagent, foreign origin and changed content cannot become delivery proof',async()=>{
 const f=await fixture();await acceptManual(f.$,f.state,f.command);
 for(const extra of [{agentId:'child'},{origin:{kind:'user'}},{door:'note'},{message:{type:'user',content:[{type:'text',text:'rewritten'}]}}])await f.append(extra);
 assert.equal(f.posts.filter(r=>r.status==='SENT').length,0);assert(f.state.manualActive);await f.append();assert.equal(f.posts.at(-1).status,'SENT');
});
test('changed native instance or text hash is refused before all mutation',async()=>{
 const f=await fixture();for(const changed of [{instanceId:rid},{cwd:'D:\\elsewhere'},{sessionId:rid},{text:'changed'}])await assert.rejects(()=>acceptManual(f.$,f.state,{...f.command,...changed}));assert.equal(f.submits(),0);assert.equal(f.store.size,0);
});
test('durable store failure makes zero submissions; unknown old attempts never retry',async()=>{
 const f=await fixture();f.$.store.set=async()=>{throw Error('disk unavailable');};await assert.rejects(()=>acceptManual(f.$,f.state,f.command));assert.equal(f.submits(),0);
 const g=await fixture();g.$.prompt.submit=async()=>{throw Error('uncertain physical submission');};await assert.rejects(()=>acceptManual(g.$,g.state,g.command));g.state.manualActive=null;let retried=0;g.$.prompt.submit=async()=>{retried++;};await acceptManual(g.$,g.state,g.command);assert.equal(retried,0);assert.equal(g.posts.at(-1).status,'UNKNOWN');
});
test('lost receipt transport retries only the same receipt, never the prompt',async()=>{
 const f=await fixture();await acceptManual(f.$,f.state,f.command);const fetch=f.$.http.fetch;f.$.http.fetch=async()=>{throw Error('offline');};await f.append();assert.equal(f.state.manualReceipt.status,'SENT');assert.equal(f.submits(),1);f.$.http.fetch=fetch;await flushReceipt(f.$,f.state);assert.equal(f.state.manualReceipt,null);assert.equal(f.posts.at(-1).messageId,row);assert.equal(f.submits(),1);
});
test('a native queued delivery may be meta while still storing the exact approved user-role text',async()=>{
 const f=await fixture();await acceptManual(f.$,f.state,f.command);await f.append({door:'delivery',message:{type:'user',role:'user',isMeta:true,content:[{type:'text',text:f.command.text}]}});assert.equal(f.posts.at(-1).status,'SENT');assert.equal(f.posts.at(-1).messageId,row);assert.equal(f.submits(),1);
});
test('the framed plain-text row newer Claude Code stores proves delivery; other framed text does not',async()=>{
 const framed=t=>`The starling-agents plugin sent a message:\n${t}\n\nThis is how Claude Code surfaces a prompt a plugin submits between turns — it starts this turn in the user's place. Address the message above.`;
 const f=await fixture();await acceptManual(f.$,f.state,f.command);
 await f.append({message:{type:'user',role:'user',content:framed('something else')}});assert.equal(f.posts.filter(r=>r.status==='SENT').length,0);
 await f.append({message:{type:'user',role:'user',content:framed(f.command.text)}});assert.equal(f.posts.at(-1).status,'SENT');assert.equal(f.state.manualActive,null);
});
test('coalesced plugin prompt with task notice settles manual command and never wedges subsequent mobile PWA messages',async()=>{
 const framed=t=>`The starling-agents plugin sent a message:\n${t}\n\nThis is how Claude Code surfaces a prompt a plugin submits between turns.`;
 const f=await fixture();
 await acceptManual(f.$,f.state,f.command);
 // Claude Code 2.1.347+ stores {type:'user', message:{role:'user', content: ...}} and can coalesce prompts with '\n'.
 const notice='Starling Codex task notice (metadata only)\nnoticeId: '+'a'.repeat(64)+'\nkind: TURN_RESULT · state: completed';
 const e={door:'prompt',origin:{kind:'plugin',name:'starling-agents'},uuid:row,type:'user',message:{role:'user',content:framed(f.command.text+'\n'+notice)}};
 const appendedHandler=await new Promise(resolve=>{registerManual((name,fn)=>{if(name==='session.append')resolve(fn);return{catch:()=>{}};},f.state);});
 await appendedHandler(f.$,e,async()=>({uuid:row,type:'user',message:e.message}));
 assert.equal(f.posts.at(-1).status,'SENT');assert.equal(f.posts.at(-1).messageId,row);assert.equal(f.state.manualActive,null);
 // Even if a prior manual offer never appended, a new Host-authorized mobile message must NOT wedge on WRITER_BUSY.
 const firstId='30000000-0000-4000-8000-000000000010',secondId='30000000-0000-4000-8000-000000000011';
 const secondRow='40000000-0000-4000-8000-000000000011';
 const c1={requestId:firstId,sessionId:sid,instanceId:instance,cwd:f.state.identity.cwd,text:'Earlier delayed message',textSha256:await textHash('Earlier delayed message')};
 const c2={requestId:secondId,sessionId:sid,instanceId:instance,cwd:f.state.identity.cwd,text:'同意新建',textSha256:await textHash('同意新建')};
 await acceptManual(f.$,f.state,c1);
 await acceptManual(f.$,f.state,c2);
 assert.equal(f.submits(),3,'new mobile PWA message must submit instead of throwing AGBRIO_COMMAND_WRITER_BUSY');
 const e2={door:'prompt',origin:{kind:'plugin',name:'starling-agents'},uuid:secondRow,type:'user',message:{role:'user',content:framed('同意新建')}};
 await appendedHandler(f.$,e2,async()=>({uuid:secondRow,type:'user',message:e2.message}));
 assert.equal(f.posts.at(-1).requestId,secondId);assert.equal(f.posts.at(-1).status,'SENT');assert.equal(f.posts.at(-1).messageId,secondRow);
});

test('unanswered native questions block submission even without a watch or captured owner request',async()=>{
 const f=await fixture();f.state.nativeDecisionTools=new Set(['pending-question']);
 await assert.rejects(()=>acceptManual(f.$,f.state,f.command),/NATIVE_DECISION_PENDING/);
 assert.equal(f.submits(),0);assert.equal(f.posts.at(-1).status,'NOT_SENT');assert.equal(f.posts.at(-1).nativeAttempted,false);
});

test('STEER enters the native running turn instead of using the default idle wait',async()=>{
 const f=await fixture();f.state.turnId=row;f.state.resourceBusy=true;let options;f.$.prompt.submit=async value=>{options=value;};
 await acceptManual(f.$,f.state,{...f.command,mode:'STEER',expectedTurnId:row});
 assert.equal(options.wait,false);assert.equal(options.text,f.command.text);
 const stale=await fixture();stale.state.turnId=rid;stale.state.resourceBusy=true;await assert.rejects(()=>acceptManual(stale.$,stale.state,{...stale.command,mode:'STEER',expectedTurnId:row}),/TARGET_INVALID/);assert.equal(stale.submits(),0);assert.equal(stale.store.size,0);
 const changed=await fixture();changed.state.turnId=row;changed.state.resourceBusy=true;const persist=changed.$.store.set;changed.$.store.set=async(...args)=>{await persist(...args);changed.state.turnId=rid;};await assert.rejects(()=>acceptManual(changed.$,changed.state,{...changed.command,mode:'STEER',expectedTurnId:row}),/TARGET_INVALID/);assert.equal(changed.submits(),0);assert.equal(changed.posts.at(-1).status,'NOT_SENT');
});
