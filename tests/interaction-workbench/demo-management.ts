import {tour,tourSnapshot} from './demo-tour';
import type {ManagedConversation,ManagementSnapshot,ManagementApi} from '../../src/features/workbench/managementZoneApi';
const row=(id:string,label:string,provider:ManagedConversation['provider'],state='RUNNING'):ManagedConversation=>({threadId:id,label,provider,cwd:'D:/项目/示例应用',generation:1,state,checkedAt:Date.now(),available:true,watchEnabled:true});
const manager=row('claude_code:manager-a','产品总管理（刚交接）','CLAUDE_CODE'),backup=row('manager-b','工程管理','CODEX'),mac=row('claude_code:mac','Mac 适配方案','CLAUDE_CODE','RESULT_READY');
const work:[string,string,ManagedConversation['provider'],string][]=[['art','接续产品模型制作','CODEX','RESULT_READY'],['design','接手品牌插画','CODEX','ACTION_REQUIRED'],['card','制作商品插画小样','CODEX','RESULT_READY'],['ui','UI 主题手绘小样（v1.1）','CODEX','RUNNING'],['scene','首页场景插画试点','CODEX','RESULT_READY'],['tcg','整理同类产品界面','CODEX','IDLE'],['board','素材看板维护','CODEX','FAILED'],['eng','工程执行（结算模块）','CODEX','RUNNING'],['mixamo','动画素材检索试验','CODEX','RUNNING'],['batch','批量制作商品模型','CODEX','RUNNING'],['pi:ui','界面设计与验收','PI','RESULT_READY']];
const big=work.map(([id,label,p,state])=>row(id,label,p,state));
const inactivityFixture=new URLSearchParams(location.search).has('inactivity');
if(inactivityFixture)for(const conversation of big.filter(row=>['art','card','design','ui'].includes(row.threadId)))conversation.lastActivityAt=Date.now()-4*24*60*60*1000;
const count=Number(new URLSearchParams(location.search).get('members')??10);
const spare=[row('spare-1','活动海报插画','CODEX','RESULT_READY'),row('spare-2','制作正式 UI 资源关键样张','CODEX','IDLE')];
const snapshot:ManagementSnapshot=new URLSearchParams(location.search).get('empty')?{zones:[],candidates:[manager,backup,mac,...big],legacyAssignments:[{managerId:manager.threadId,threadId:'art'},{managerId:manager.threadId,threadId:'card'}]}:{zones:[{id:'game',name:'产品总管理',managerId:manager.threadId,manager,revision:1,updatedAt:Date.now(),members:big.slice(0,count).map(conversation=>({threadId:conversation.threadId,generation:1,conversation}))},{id:'mac',name:'Mac 适配方案',managerId:mac.threadId,manager:mac,revision:1,updatedAt:Date.now(),members:big.slice(count).map(conversation=>({threadId:conversation.threadId,generation:1,conversation}))},{id:'release',name:'发布维护',managerId:backup.threadId,manager:backup,revision:1,updatedAt:Date.now(),members:[]}],candidates:[manager,backup,mac,...big,...spare],legacyAssignments:[]};
if(new URLSearchParams(location.search).has('legacy'))snapshot.legacyAssignments=spare.map(c=>({managerId:manager.threadId,threadId:c.threadId}));
// ?org : a whole organisation with reporting lines, long handover names, a vacant seat and real delivery problems.
if(new URLSearchParams(location.search).has('org')){
 const states=['RUNNING','IDLE','RESULT_READY','IDLE','ACTION_REQUIRED','IDLE','IDLE','FAILED','IDLE','RUNNING','IDLE','IDLE','IDLE','IDLE','IDLE','IDLE'];
 const names=['搜索结果排序','首页插画','产品模型制作','价格规则回归','UI 主题手绘小样','订单状态接线','两端同步验证','打包与真机回传'];
 const zone=(id:string,name:string,provider:ManagedConversation['provider'],size:number,target?:string,extra?:Partial<ManagementSnapshot['zones'][number]>,shift=0):ManagementSnapshot['zones'][number]=>{const native=(value:string,p:string)=>p==='CLAUDE_CODE'?`claude_code:${value}`:p==='ANTIGRAVITY'?`antigravity:${value}`:value;const boss=row(native(`${id}-pm`,provider),`${name} · 管理`,provider,'IDLE');return {id,name,managerId:boss.threadId,manager:boss,revision:1,updatedAt:Date.now(),members:Array.from({length:size},(_,i)=>({threadId:native(`${id}-${i}`,i%3===2?'ANTIGRAVITY':'CODEX'),generation:1,conversation:row(native(`${id}-${i}`,i%3===2?'ANTIGRAVITY':'CODEX'),names[(i+shift)%names.length],i%3===2?'ANTIGRAVITY':'CODEX',states[(i+shift)%states.length])})),reporting:target?{mode:'IMPORTANT',state:'ON',targetZoneId:target,sourceId:boss.threadId,receiverId:`${target}-pm`}:{mode:'OFF',state:'OFF',targetZoneId:null,sourceId:null,receiverId:null},...extra};};
 snapshot.zones=[zone('game','产品总管理（Claude，刚接手的那位）','CLAUDE_CODE',2),zone('eng','工程区（Codex 负责，接替上一任）','CODEX',16,'game',{notificationDelivery:{receiverOnline:false,checkedAt:Date.now(),pending:3,unconfirmed:1,oldestPendingAt:Date.now()-9e5}}),zone('agy1','执行区','ANTIGRAVITY',6,'game',undefined,1),zone('agy2','美术区','ANTIGRAVITY',4,'game',{failedNoticesCount:2},4),zone('agy3','动效区','ANTIGRAVITY',1,'game',undefined,3),zone('design','体验设计','CLAUDE_CODE',2,undefined,undefined,1),zone('empty','每日收尾','CODEX',0,undefined,{managerId:null,manager:null} as never)];
 snapshot.candidates=[...snapshot.zones.flatMap(z=>[...(z.manager?[z.manager]:[]),...z.members.flatMap(m=>m.conversation?[m.conversation]:[])]),...spare];snapshot.legacyAssignments=[];
}
if(tour)Object.assign(snapshot,tourSnapshot);
let first=true;
const lag=()=>new Promise(resolve=>setTimeout(resolve,320));
const receipts=new Map<string,unknown>();
export const demoManagement:ManagementApi={read:async()=>{await lag();return structuredClone(snapshot);},change:async input=>{
 await lag();
 if(receipts.has(input.requestId))return receipts.get(input.requestId);
 if(input.action==='CREATE'){const id=crypto.randomUUID();snapshot.zones.push({id,name:input.name!,managerId:input.managerId!,manager:snapshot.candidates.find(c=>c.threadId===input.managerId)!,revision:1,updatedAt:Date.now(),members:[]});}
 if(input.action==='ADOPT'){
  let area=snapshot.zones.find(z=>z.id===input.zoneId);
  if(!area){area={id:crypto.randomUUID(),name:input.name!,managerId:input.managerId!,manager:snapshot.candidates.find(c=>c.threadId===input.managerId)!,revision:1,updatedAt:Date.now(),members:[]};snapshot.zones.push(area);}
  for(const id of input.threadIds??[]){const conversation=snapshot.candidates.find(c=>c.threadId===id)!;area.members.push({threadId:id,generation:conversation.generation,conversation});}
  snapshot.legacyAssignments=snapshot.legacyAssignments.filter(l=>!input.threadIds?.includes(l.threadId));
 }
 const target=snapshot.zones.find(z=>z.id===input.zoneId);
 if(target){
  if(input.action==='APPOINT'){target.managerId=input.managerId!;target.manager=snapshot.candidates.find(c=>c.threadId===input.managerId)!;}
  if(input.action==='RENAME')target.name=input.name!;
  if(input.action==='MOVE'){const old=snapshot.zones.find(z=>z.id===input.fromZoneId)!;const member=old.members.find(m=>m.threadId===input.threadId)!;old.members=old.members.filter(m=>m!==member);old.revision++;target.members.push(member);}
  if(input.action==='REMOVE')target.members=target.members.filter(m=>m.threadId!==input.threadId);
  if(input.action==='ADD'){const conversation=snapshot.candidates.find(c=>c.threadId===input.threadId)!;target.members.push({threadId:conversation.threadId,generation:conversation.generation,conversation});}
  if(input.action==='DELETE')snapshot.zones=snapshot.zones.filter(z=>z!==target);else target.revision++;
 }
 const receipt={requestId:input.requestId,zoneId:target?.id??snapshot.zones.at(-1)?.id};receipts.set(input.requestId,receipt);
 if(first&&new URLSearchParams(location.search).has('uncertain')){first=false;throw Error('NETWORK');}
 return receipt;
}};

if(new URLSearchParams(location.search).has('empty'))snapshot.zones=[];
export const demoConversation=(id:string)=>snapshot.candidates.find(c=>c.threadId===id);
