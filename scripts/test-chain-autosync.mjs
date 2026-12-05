import { synchronize } from '../tools/agbrio-control/chain-autosync.mjs';
import { fixture } from 'file:///D:/desktop/%E6%B8%B8%E6%88%8F%E5%BC%80%E5%8F%91%E8%AF%8A%E6%96%AD/%E5%BC%80%E5%8F%91%E8%AF%8A%E6%96%AD/%E7%94%9F%E4%BA%A7%E9%93%BE%E8%B7%AF/workbench.test.mjs';
import fs from 'node:fs/promises';
import path from 'node:path';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
const root = process.argv[2];
assert(root && path.isAbsolute(root) && root.replaceAll('\\','/').startsWith('D:/desktop/临时处理/c-chain-autosync_01a22f5c/'));
const cli = 'D:/desktop/游戏开发诊断/开发诊断/生产链路/chain.mjs';
const originals = ['chain.mjs','chain.json','ops.json'].map(n => path.join(path.dirname(cli),n));
const digest = async () => Promise.all(originals.map(async p => [p,createHash('sha256').update(await fs.readFile(p)).digest('hex')]));
const before = await digest(), receipts = [];
async function setup(name, states=['doing']) {
 const dir=path.join(root,name);const f=await fixture(dir);const doc=path.join(dir,'brief.md');await fs.writeFile(doc,'isolated autosync exercise');
 f.base.nodes=states.map((state,i)=>({id:`autosync-${i}`,name:`隔离件${i}`,state,stage:'S1',lane:'支撑',p:1,needs:[],who:{p:'Codex',name:'隔离执行线',id:f.ids[0]},doc,pos:i+1,next:{x:'执行线：隔离演练'}}));
 await fs.writeFile(path.join(dir,'chain.json'),JSON.stringify(f.base));await fs.writeFile(path.join(dir,'ops.json'),JSON.stringify({state:{},added:[],links:[],wins:[],decisions:{}}));
 const config={cli,dataDir:dir};const event={threadId:f.ids[0],generation:1,label:'隔离执行线',turnId:`isolated-${name}`,state:'RESULT_READY',text:'【交付】 autosync-0 完成'};
 const read=async()=>JSON.parse(await fs.readFile(path.join(dir,'ops.json'),'utf8'));
 return {config,event,read,dir};
}
async function check(name, states, eventDelta, expectedState, outcome='APPLIED') {
 const f=await setup(name,states);Object.assign(f.event,eventDelta);const result=synchronize(f.event,f.config);assert.equal(result.outcome,outcome,JSON.stringify(result));const ops=await f.read();if(expectedState)assert.equal(ops.state['autosync-0'].s,expectedState,JSON.stringify(ops));
 if(expectedState==='doing'){assert.equal(ops.state['autosync-0'].who.id,f.event.threadId);assert.equal(ops.state['autosync-0'].who.proxy,'Agbrio 宿主 自动同步');}
 if(expectedState==='sent'){assert.equal(ops.state['autosync-0'].wait.k,'等人');assert(ops.state['autosync-0'].wait.x.startsWith('PM：【卡住】'));}
 if(expectedState)assert(JSON.stringify(ops.state['autosync-0']).includes(f.event.turnId),'write must retain native turnId');
 assert(result.writes.every(w=>w.newState!=='done'));receipts.push({name,event:f.event,result,ops});return f;
}
await check('start',['sent'],{state:'RUNNING',text:''},'doing');
await check('delivery',['doing'],{},'review');
await check('review',['doing'],{text:'【待审】 autosync-0 计划已交'},'review');
await check('blocked',['doing'],{text:'【卡住】 autosync-0 请 PM 确认'},'sent');
for(const [name,text]of [['stop','【停】 autosync-0 结束'],['untagged','autosync-0 原文没有标签'],['leading-blank','\n【交付】 autosync-0 不能把第二行当首行']]) {
 const f=await check(name,['doing'],{text},null);assert.notEqual((await f.read()).state['autosync-0']?.s,'review');
}
await check('INTERRUPTED',['doing'],{state:'INTERRUPTED',text:'partial'},null,'SKIPPED');
await check('FAILED',['doing'],{state:'FAILED',text:'partial'},null,'ROOT_REQUIRED');
const multi=await check('ambiguous',['doing','sent'],{text:'【交付】 一批结果'},null,'PM_REQUIRED');assert.equal(receipts.at(-1).result.writes.length,0);
await check('explicit-item',['doing','sent'],{text:'【待审】 autosync-0 的结果'},'review');
await check('ambiguous-two-ids',['doing','sent'],{text:'【交付】 autosync-0 autosync-1'},null,'PM_REQUIRED');
await check('no-item',[],{text:'【交付】 无法对应'},null,'PM_REQUIRED');
const f=await setup('owner-mismatch');const wrong=synchronize(f.event,f.config,()=>JSON.stringify({who:{id:'wrong'},doing:[]}));assert.equal(wrong.outcome,'PM_REQUIRED');assert.equal(wrong.writes.length,0);receipts.push({name:'owner-mismatch',result:wrong});
const failed=synchronize(f.event,f.config,()=>{throw new Error('lock denied')});assert.equal(failed.outcome,'PM_REQUIRED');assert.equal(failed.writes.length,0);receipts.push({name:'cli-failure',result:failed});
const runner=spawnSync(process.execPath,['tools/agbrio-control/chain-autosync.mjs'],{input:JSON.stringify({event:{...f.event,text:'【停】 runner note'},config:f.config}),encoding:'utf8',timeout:45000});assert.equal(runner.status,0,runner.stderr);assert.equal(JSON.parse(runner.stdout).outcome,'APPLIED');receipts.push({name:'one-shot-runner',result:JSON.parse(runner.stdout)});
assert.deepEqual(await digest(),before,'production CLI/data unchanged');
await fs.writeFile(path.join(root,'receipt.json'),JSON.stringify({cases:receipts,productionUnchanged:true,sourceHashes:before},null,2));
console.log(`PASS ${receipts.length} isolated cases; original chain CLI/data hashes unchanged`);
