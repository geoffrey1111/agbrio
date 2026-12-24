import test from 'node:test';import assert from 'node:assert/strict';
import {acceptManual,registerManual,textHash} from '../starling-plugin/hooks/register.mjs';
test('confirmed append releases a submit Promise that never returns; next command submits once',async()=>{
 const sid='10000000-0000-4000-8000-000000000001',instance='20000000-0000-4000-8000-000000000001';let append,entered;const started=new Promise(r=>entered=r),store=new Map(),calls=[];
 const state={identity:{sessionId:sid,cwd:'D:/fixture'},instanceId:instance,origin:'http://127.0.0.1:12345',token:'a'.repeat(64),stopped:false};
 const $={store:{get:async k=>store.get(k),set:async(k,v)=>store.set(k,structuredClone(v))},clock:{now:async()=>100000},http:{fetch:async()=>({ok:true})},prompt:{submit:async v=>{calls.push(v.text);if(calls.length===1){entered();return new Promise(()=>{});}return {};}}};
 registerManual((_,handler)=>{append=handler;return{catch(){}};},state);
 const command=async(id,text)=>({requestId:id,sessionId:sid,instanceId:instance,cwd:state.identity.cwd,text,textSha256:await textHash(text)});
 const first=await command('30000000-0000-4000-8000-000000000001','first fixture');void acceptManual($,state,first);await started;
 const event={door:'prompt',origin:{kind:'plugin',name:'starling-agents'},message:{type:'user',content:first.text}};await append($,event,async()=>({uuid:'40000000-0000-4000-8000-000000000001',message:event.message}));
 assert.equal(state.manualSubmitting,false,'native stored-row proof must release the writer without awaiting submit');
 const second=await command('30000000-0000-4000-8000-000000000002','second fixture');await acceptManual($,state,second);await acceptManual($,state,first);assert.deepEqual(calls,['first fixture','second fixture']);
});
