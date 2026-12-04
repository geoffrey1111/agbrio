export * from '../../src/features/workbench/chatTimeline';
import {conversationRows,type ConversationRowsInput} from '../../src/features/workbench/conversationRows';
import {deriveTodoCards} from '../../src/features/workbench/todoCards';
import {isQuietWatch,threadAvatarKind} from '../../src/features/workbench/watchPresentation';
import {modelBadgeView,chatRuntime} from '../../src/features/workbench/modelLabel';
import {childTreeSummary} from '../../src/features/workbench/childTree';
import {avatarFor,restoreAvatarAssignments} from '../../src/features/workbench/avatarPool';
import {getLanguage} from '../../src/i18n';
import {messagePreview} from '../../src/features/workbench/messagePreview';
export function nativeDirectory(input:any){
 const seenMap=new Map<string,number>(input.seen??[]),dismissed=new Set(input.dismissed??[]);
 const isDismissed=(id:string)=>dismissed.has(id),seen=(id:string,at:number|null|undefined)=>(seenMap.get(id)??-1)>=(at??0);
 restoreAvatarAssignments(input.avatars??{});
 const ctx:ConversationRowsInput={...input,bridges:input.bridges??[],activity:input.activity??{},activityClock:input.now,now:input.now,watches:input.watches??[],isDismissed,seen};
 const all=conversationRows(ctx);
 const raw=(input.query??'').trim().toLocaleLowerCase();const q=raw.startsWith('codex://threads/')?raw.slice('codex://threads/'.length):raw;
 const childHit=(r:any)=>q&&r.tree&&[...r.tree.active,...r.tree.ended].some((e:any)=>e.title.toLocaleLowerCase().includes(q));
 const visible=all.filter(r=>(input.filter!==1||r.tone==='run')&&(input.filter!==2||r.kind==='BRIDGE')&&(!q||`${r.title} ${r.meta} ${r.watch?.threadId??''} ${r.watch?.cwd??''}`.toLocaleLowerCase().includes(q)||childHit(r)));
 const decorate=(r:any)=>({...r,avatar:avatarFor(r.key).split('/').at(-1)?.replace('.svg',''),avatarKind:r.watch?threadAvatarKind(r.watch.threadId):'bridge',model:r.watch?modelBadgeView(r.watch.runtime,getLanguage()).text:'',treeSummary:r.tree?childTreeSummary(r.tree):'',children:r.tree?[...r.tree.active,...r.tree.ended]:[],childHit:Boolean(childHit(r))});
 const quiet=visible.filter(r=>!q&&r.tone==='done'&&r.watch&&isQuietWatch(r.watch,input.now));
 const collapsed=new Set(quiet.map(r=>r.key));
 const todos=deriveTodoCards(ctx).map(c=>({...c,avatarName:avatarFor(c.avatar.id).split('/').at(-1)?.replace('.svg','')}));
 return [{active:visible.filter(r=>r.tone!=='done').map(decorate),rest:visible.filter(r=>r.tone==='done'&&!collapsed.has(r.key)).map(decorate),quiet:quiet.map(decorate),runCount:all.filter(r=>r.tone==='run').length,todos}];
}
export function nativeChatIdentity(state:any){return [{model:modelBadgeView(chatRuntime(state),getLanguage()).text,provider:threadAvatarKind(state.watch.threadId),avatar:avatarFor('w:'+state.watch.threadId).split('/').at(-1)?.replace('.svg','')}];}
export function nativePreview(text:string){return [messagePreview(text)];}

export {avatarAssignments} from '../../src/features/workbench/avatarPool';

import {chatTimeline,ownerMessageText,ownerAttachmentText} from '../../src/features/workbench/chatTimeline';
export function nativeTimeline(state:any,history:any[],attempts:string[]){
 const s=state.watch.snapshot;
 const source={id:s.itemId??'notification',turnId:s.turnId??'notification',role:'assistant' as const,text:s.text??'',seenAt:state.watch.checkedAt??Date.now()};
 const observed=(state.publicMessages??[]).map((m:any)=>({...m,seenAt:m.seenAt??state.watch.checkedAt??Date.now()}));
 return chatTimeline(history,observed,state.replies??[],source,history.length>0,source,false,new Set(attempts))
  .filter(m=>m.text&&!(m.id==='notification'&&history.length))
  .map(m=>({...m,displayText:m.role==='user'?ownerMessageText(m.receipt?.text??m.text):m.text,attachmentText:m.role==='user'?ownerAttachmentText(m.text):''}));
}

import {tierOf,constellation} from '../../src/features/workbench/managementPresentation';
export function nativeManaged(row:any){return [{avatar:avatarFor(row.threadId).split('/').at(-1)?.replace('.svg',''),avatarKind:threadAvatarKind(row.threadId),tone:!row.available?'done':tierOf(row)==='ATTENTION'?'wait':tierOf(row)==='RUNNING'?'run':'done'}];}
export function nativeConstellation(members:any[]){return constellation(members,true).placed;}

import {fromMarkdown} from 'mdast-util-from-markdown';
import {gfm} from 'micromark-extension-gfm';
import {gfmFromMarkdown} from 'mdast-util-gfm';
const blockCache=new Map<string,any[]>();let blockBytes=0;
/** Same CommonMark/GFM AST family as react-markdown/remark-gfm; no HTML execution. */
export function nativeMessageBlocks(text:string){
 const prior=blockCache.get(text);if(prior)return prior;
 const tree=fromMarkdown(text,{extensions:[gfm()],mdastExtensions:[gfmFromMarkdown()]});
 const special:any[]=[];
 const walk=(node:any)=>{
   if(node.type==='table'){special.push({type:'table',start:node.position.start.offset,end:node.position.end.offset,cells:node.children.map((row:any)=>row.children.map((cell:any)=>text.slice(cell.position.start.offset,cell.position.end.offset).trim().replace(/^\||\|$/g,'')))});return;}
   if(node.type==='image'){special.push({type:'image',start:node.position.start.offset,end:node.position.end.offset,source:node.url,alt:node.alt??''});return;}
   if(node.type!=='code'&&node.type!=='inlineCode')for(const child of node.children??[])walk(child);
 };
 walk(tree);const blocks:any[]=[];let offset=0;
 for(const part of special.sort((a,b)=>a.start-b.start)){
  if(part.start>offset&&text.slice(offset,part.start).trim())blocks.push({type:'text',text:text.slice(offset,part.start)});
  blocks.push(part);offset=part.end;
 }
 if(text.slice(offset).trim())blocks.push({type:'text',text:text.slice(offset)});
 while(blockCache.size>=32||blockBytes+text.length>1_000_000){const key=blockCache.keys().next().value;if(key===undefined)break;blockBytes-=key.length;blockCache.delete(key);}
 if(text.length<=1_000_000){blockCache.set(text,blocks);blockBytes+=text.length;}
 return blocks;
}
