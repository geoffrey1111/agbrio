import {acpAgent} from './acpAgents';
import type {CodexWatch} from './CodexNotifications';
import type {WorkbenchItem} from './models';
import type {BridgeActivity} from './bridgeActivity';
import {focusedBridgeActivity,bridgeReviewAttention} from './bridgePresentation';
import {claimsExecution,observationExpired} from './observationFreshness';
import {claudeTaskSummary} from './claudeTaskSummary';
import {failedAttentionKey} from './attentionIdentity';
import {buildChildTree,type ChildTreeModel} from './childTree';
import {piDelegations} from './piDelegations';
import {messagePreview} from './messagePreview';
import {threadProviderLabel} from './watchPresentation';
import {providerOwnerAttention} from './providerAttention';
import {t as uiText,tc} from '../../i18n';
type Tone='wait'|'run'|'done';
const isClaude=(id:string)=>id.startsWith('claude_code:');
const folder=(path:string)=>path.split(/[\\/]/).filter(Boolean).at(-1)??'';
const messageTime=(value:number|null|undefined)=>typeof value==='number'&&Number.isFinite(value)&&value>0?value:0;
export type Row={tree?:ChildTreeModel;key:string;kind:"BRIDGE"|"WATCH";title:string;meta:string;source:string;preview:string;at:number;tone:Tone;state:string;unread:boolean;newResult?:boolean;bridge?:WorkbenchItem;watch?:CodexWatch};
export function watchTone(w:CodexWatch,now=Date.now()):[Tone,string]{
 if(acpAgent(w.threadId)&&w.progress?.transportConnected&&w.progress.promptPending){
  if(w.pending?.some(p=>p.canRespond)||w.snapshot.state==='ACTION_REQUIRED')return['wait',uiText(w.enabled?'等你确认':'等你确认 · 监听已暂停')];
  return['run',uiText(w.enabled?'执行中':'执行中 · 监听已暂停')];
 }
 if(!w.enabled&&!w.threadId.startsWith("pi:"))return["done",uiText("监听已暂停")];
 if(acpAgent(w.threadId)&&w.progress&&!w.progress.promptPending&&w.snapshot.state==='RUNNING')return['done',uiText('本轮状态待确认')];
 // A classified upstream account problem (balance, quota, auth) is the owner's to fix, not a read failure.
 if(w.threadId.startsWith("pi:")&&providerOwnerAttention(w.errorCode))return["wait",uiText("需要你处理")];
 if(w.threadId.startsWith("pi:")&&w.snapshot.state==="FAILED")return["wait",uiText("执行失败")];
 if(w.errorCode)return["done",uiText("暂时无法读取")];
 if(claimsExecution(w.snapshot.state)&&observationExpired(w.checkedAt,now))return["done",uiText("执行状态待确认，正在重试")];
 if(w.snapshot.state==="ACTION_REQUIRED")return ["wait",uiText("等你确认")];
 if(w.snapshot.state==="FAILED")return ["wait",uiText("执行失败")];
 if(w.taskTree?.attention)return ["wait",claudeTaskSummary(w.taskTree)!];
 if(w.taskTree?.running)return ["run",claudeTaskSummary(w.taskTree)!];
 if(w.taskTree&&(w.taskTree.unknown||w.taskTree.limited)&&w.snapshot.state!=="RUNNING")return ["done",claudeTaskSummary(w.taskTree)!];
 switch(w.snapshot.state){
  case"THINKING":
  case"RUNNING":return["run",uiText("执行中")];
  case"ACTION_REQUIRED":return["wait",uiText("等你确认")];
  case"FAILED":return["wait",uiText("执行失败")];
  case"RESULT_READY":return["done",uiText(isClaude(w.threadId)?"本轮已结束":"结果已到达")];
  case"INTERRUPTED":return["done",uiText("已停止")];
  default:return["done",""];
 }
}
/** A parent's own state, then the merged delegated-conversation tree. */
function parentTone(w:CodexWatch,tree:ChildTreeModel|undefined,failureDismissed:boolean,now:number):[Tone,string]{
 const [tone,own]=failureDismissed?["done",""] as const:watchTone({...w,taskTree:undefined},now);
 if(tone==="wait"||!tree?.total)return[tone,own];
 const needs=tree.wait+tree.fail;
 if(needs)return["wait",tc("子对话等你 {0}",needs)];
 if(tone==="run")return[tone,own];
 if(tree.run)return["run",tc("子对话执行中 {0}",tree.run)];
 if(tree.unknown||tree.limited)return["done",uiText("子对话状态尚未全部确认")];
 return[tone,own];
}
export function bridgeTone(row:BridgeActivity|undefined,age:number,item:WorkbenchItem):[Tone,string]{
 // Before the first activity read, the directory attention count still tells the truth.
 if(!row)return (item.attentionCount??0)>0?["wait",uiText("有新回复")]:["done",""];
 const focus=focusedBridgeActivity(row,age),unread=bridgeReviewAttention(row,age);
 if(focus&&["RUNNING","THINKING","GOAL_ACTIVE"].includes(focus.side.phase))return["run",focus.side.role==="DECISION"?uiText("控制端执行中"):uiText("执行端执行中")];
 if(focus?.side.phase==="ACTION_REQUIRED")return["wait",uiText("等你确认")];
 if(unread>0)return["wait",uiText("有新回复")];
 return["done",""];
}

export type ConversationRowsInput={bridges:WorkbenchItem[];activity:Record<string,{row:BridgeActivity;receivedAt:number}>;activityClock:number;watches:CodexWatch[];isDismissed:(id:string)=>boolean;seen:(id:string,at:number|null|undefined)=>boolean;now:number};
export function conversationRows({bridges,activity,activityClock,watches,isDismissed,seen,now}:ConversationRowsInput):Row[]{
  const b=bridges.map<Row>(item=>{const entry=activity[item.id];const [tone,state]=bridgeTone(entry?.row,entry?Math.max(0,activityClock-entry.receivedAt):Infinity,item);
   const meta=`Bridge · ${item.sourceLabel||item.projectName||uiText("待绑定")}`;
   return{key:`b:${item.id}`,kind:"BRIDGE",title:item.name,meta,source:meta,preview:"",at:messageTime(entry?.row.lastMessageAt??item.lastMessageAt),tone,state,unread:tone==="wait",bridge:item};});
  const delegation=piDelegations(watches);
  const w=watches.filter(watch=>!delegation.nested.has(watch.threadId)).map<Row>(watch=>{
   const pi=delegation.children.get(watch.threadId)??[];
   const tree=watch.taskTree?.nodes.length||watch.taskTree?.limited||pi.length?buildChildTree({parentThreadId:watch.threadId,tree:watch.taskTree,pi,now,isDismissed,seen}):undefined;
   const failureDismissed=watch.snapshot.state==="FAILED"&&isDismissed(failedAttentionKey(watch));
   const [tone,state]=parentTone(watch,tree,failureDismissed,now);
   const at=Math.max(messageTime(watch.lastMessageAt),...pi.map(c=>messageTime(c.lastMessageAt)));
   return{key:`w:${watch.threadId}`,kind:"WATCH",title:watch.label,meta:`${threadProviderLabel(watch.threadId)}${watch.cwd?` · ${folder(watch.cwd)}`:""}`,source:threadProviderLabel(watch.threadId),preview:failureDismissed?"":messagePreview(watch.snapshot.text),at,tone,state,unread:false,newResult:watch.unreadResult===true&&!seen(watch.threadId,watch.lastMessageAt),tree,watch};});
  const rank={run:0,wait:1,done:2};
  return [...b,...w].sort((x,y)=>rank[x.tone]-rank[y.tone]||y.at-x.at||(x.key<y.key?-1:x.key>y.key?1:0));
}
