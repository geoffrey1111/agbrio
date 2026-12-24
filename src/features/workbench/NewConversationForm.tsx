import {useEffect,useId,useState} from 'react';
import {isTauri} from '@tauri-apps/api/core';
import {t} from '../../i18n';
import {claudeSessionLink,openClaudeLink} from './claudeNewSession';
import {readModels} from './readModelCache';
import type {CodexWatch} from './CodexNotifications';
import type {ConversationCreationApi,CreationInput,CreationOptions,CreationReceipt} from './conversationCreationApi';
const key=()=>`agbrio.conversation-creation.v1:${readModels.presentationScope()}`;
const draftKey=()=>`agbrio.conversation-draft.v1:${readModels.presentationScope()}`;
function retainedDraft():Omit<CreationInput,'requestId'>|null{try{const v=JSON.parse(localStorage.getItem(draftKey())??'null');return v&&typeof v.text==='string'&&typeof v.directory==='string'&&typeof v.provider==='string'?v:null;}catch{return null;}}
type PastCreation={input:CreationInput;receipt?:CreationReceipt};
const historyKey=()=>`${key()}:history`;
function past():PastCreation[]{try{const list=JSON.parse(localStorage.getItem(historyKey())??'[]');const old=retained();return [...(Array.isArray(list)?list:[]),...(old?[{input:old}]:[])].filter((v,i,a)=>v?.input?.requestId&&a.findIndex(x=>x?.input?.requestId===v.input.requestId)===i);}catch{return [];}}
function retained():CreationInput|null{try{const v=JSON.parse(localStorage.getItem(key())??'null');return v&&typeof v.requestId==='string'&&typeof v.text==='string'&&typeof v.directory==='string'&&typeof v.provider==='string'?v:null;}catch{return null;}}
export function NewConversationForm({api,onCreated,onComputer=isTauri(),openLink=openClaudeLink}:{api:ConversationCreationApi;onCreated:(watch:CodexWatch)=>void;onComputer?:boolean;openLink?:(url:string)=>void}){
 const listId=useId();const [pending,setPending]=useState<CreationInput|null>(null);
 const [history,setHistory]=useState<PastCreation[]>(past),[expanded,setExpanded]=useState<string|null>(null);
 useEffect(()=>{try{localStorage.setItem(historyKey(),JSON.stringify(history));if(!pending)localStorage.removeItem(key());}catch{}},[history,pending]);
 useEffect(()=>{let alive=true;const candidates=history.filter(v=>!v.receipt||!['COMPLETE','REJECTED'].includes(v.receipt.status)).slice(0,16);void Promise.all(candidates.map(async item=>{try{const value=await api.receipt(item.input.requestId);if(alive)setHistory(old=>old.map(v=>v.input.requestId===item.input.requestId?{...v,receipt:value}:v));}catch{/* Original receipt remains unconfirmed; no resend. */}}));return()=>{alive=false;};},[api]);
 const [draft]=useState(()=>retainedDraft()??retained());
 const [provider,setProvider]=useState(pending?.provider??draft?.provider??'CODEX'),[directory,setDirectory]=useState(pending?.directory??draft?.directory??''),[model,setModel]=useState(pending?.model??draft?.model??''),[effort,setEffort]=useState(pending?.effort??draft?.effort??''),[text,setText]=useState(pending?.text??draft?.text??'');
 const [options,setOptions]=useState<CreationOptions|null>(null),[busy,setBusy]=useState(false),[error,setError]=useState(''),[opened,setOpened]=useState(''),[receipt,setReceipt]=useState<CreationReceipt|null>(null);
 const [optionsBusy,setOptionsBusy]=useState(true),[optionsError,setOptionsError]=useState(''),[refresh,setRefresh]=useState(0);
 useEffect(()=>{if(pending)return;try{if(text.trim())localStorage.setItem(draftKey(),JSON.stringify({provider,directory,model:model||null,effort:effort||null,text}));}catch{}},[pending,provider,directory,model,effort,text]);
 useEffect(()=>{
  let alive=true,timer:ReturnType<typeof setTimeout>|undefined,attempt=0;
  const load=async()=>{
   setOptionsBusy(true);let retry=false;
   try{const value=await api.options();if(!alive)return;setOptions(value);setOptionsError('');retry=value.providers.some(p=>!p.available&&p.reason!=='CLAUDE_DESKTOP_NATIVE_CREATION_PENDING');}
   catch{if(!alive)return;setOptionsError('平台选项暂时读取失败，正在重试；已填写的内容会保留。');retry=true;}
   finally{if(alive)setOptionsBusy(false);}
   if(alive&&retry&&attempt<5){attempt++;timer=setTimeout(()=>void load(),Math.min(8000,2000*attempt));}
  };
  void load();return()=>{alive=false;if(timer)clearTimeout(timer);};
 },[api,refresh]);
 const selected=options?.providers.find(p=>p.id===provider),models=selected?.models??(provider==='CODEX'?options?.models??[]:[]),efforts=models.find(m=>m.model===model)?.supportedReasoningEfforts??[];
 const capacity=options?.watchCapacity,used=capacity?capacity.enabled+(capacity.reserved??0):0,full=!!capacity&&used>=capacity.limit;
 const rollbackUnconfirmed=receipt?.status==='UNKNOWN'&&receipt.result?.phase==='BEFORE_FIRST_MESSAGE'&&receipt.result.nativeMessageAttempted===false;
 function park(input:CreationInput,value?:CreationReceipt){const next=[...history.filter(v=>v.input.requestId!==input.requestId),{input,receipt:value}];try{localStorage.setItem(historyKey(),JSON.stringify(next));localStorage.removeItem(key());setHistory(next);setPending(null);return true;}catch{setError('无法保存原回执记录，请先检查本设备存储。');return false;}}
 async function inspectOld(item:PastCreation){try{const value=await api.receipt(item.input.requestId);setHistory(old=>old.map(v=>v.input.requestId===item.input.requestId?{...v,receipt:value}:v));setExpanded(item.input.requestId);}catch{setError('尚未读到原回执；不会重发。');}}
 function apply(value:CreationReceipt){setReceipt(value);if(value.status==='COMPLETE'&&value.result?.watch){localStorage.removeItem(key());localStorage.removeItem(draftKey());setText('');setPending(null);onCreated(value.result.watch);}
  if(value.status==='REJECTED'&&value.result?.nativeMessageAttempted===false&&(value.result.phase==='CAPACITY_PRECHECK'||value.result.rollbackConfirmed===true)){
   localStorage.removeItem(key());setPending(null);
   if(value.result.phase==='CAPACITY_PRECHECK'){const c=value.result.watchCapacity;setError(`监听名额已满${c?` ${c.enabled+(c.reserved??0)}/${c.limit}`:''}。尚未创建对话，也未发送首条指令。请暂停不需要的旧监听，再保留原文重试。`);}
   else setError('创建未完成，首条指令未发送；尚未开始的空对话已撤回，已填写的内容会保留，可以重试。');
   setRefresh(n=>n+1);
  }
  if(value.status==='UNKNOWN'&&pending)park(pending,value);
 }
 // Only read the admitted request. A transient HTTP failure cannot create a
 // new request or resend the first instruction, including after a remount.
 useEffect(()=>{
  if(!pending)return;
  let alive=true,timer:ReturnType<typeof setTimeout>|undefined,failures=0;const started=Date.now();
  const poll=async()=>{
   try{const value=await api.receipt(pending.requestId);if(!alive)return;failures=0;apply(value);
    if(!['EXECUTING','CREATED'].includes(value.status))return;
   }catch{if(!alive)return;failures++;if(failures>=3)setError('回执读取暂时不稳定，正在重连。首条指令不会重复发送。');}
   if(alive&&Date.now()-started<90_000)timer=setTimeout(()=>void poll(),Math.min(8000,1500*2**failures));
  };
  timer=setTimeout(()=>void poll(),1500);
  return()=>{alive=false;if(timer)clearTimeout(timer);};
 },[api,pending?.requestId]);
 async function check(){if(!pending||busy)return;setBusy(true);setError('');try{apply(await api.receipt(pending.requestId));}catch{setError('尚未读到这次创建的回执，请稍后再检查。不会重新创建或重发指令。');}finally{setBusy(false);}}
 async function create(){
  if(busy||pending||full||!selected?.available||!directory.trim()||!text.trim())return;
  const input:CreationInput={requestId:crypto.randomUUID(),provider,directory:directory.trim(),model:model||null,effort:effort||null,text};
  try{localStorage.setItem(key(),JSON.stringify(input));}catch{setError('无法保存创建记录，尚未发送。请检查本设备存储。');return;}
  setPending(input);setBusy(true);setError('');
  try{const result=await api.create(input);apply(result);if(result.status==='UNKNOWN')park(input,result);}catch(e){
   if(String(e).includes('CONVERSATION_CREATION_WATCH_LIMIT_REACHED_NOT_STARTED')){localStorage.removeItem(key());setPending(null);setError('监听已满，请先在对话列表暂停不需要的旧监听，再重新读取平台和模型。尚未创建对话，也未发送首条指令。');setRefresh(n=>n+1);}
   else if(String(e).includes('_NOT_STARTED')){localStorage.removeItem(key());setPending(null);setError('创建前检查未通过，尚未开始。请核对平台、项目和首条指令。');}
   else{park(input);setError('这次创建结果尚未确认，已保留原回执入口；不会重发。可以填写另一个新对话。');}
  }finally{setBusy(false);}
 }
 const locked=busy||Boolean(pending);
 // Claude Desktop starts new sessions only from its own window: fill it in there and leave Enter to the owner.
 const viaLink=selected?.reason==='CLAUDE_DESKTOP_NATIVE_CREATION_PENDING';
 async function openInClaude(){
  if(!onComputer||!text.trim())return;setError('');setOpened('');
  const link=claudeSessionLink(directory,text);
  if(!link.prefilled)try{await navigator.clipboard.writeText(text);}catch{setError(t('开场白太长，没能自动复制。请先手动复制，再到 Claude 里粘贴。'));return;}
  openLink(link.url);setOpened(link.prefilled?t('已在 Claude 里填好。确认文件夹，按回车就开始。'):t('开场白较长，已帮你复制。在 Claude 里粘贴，再按回车。'));
 }
 const nearlyFull=capacity&&used>=capacity.limit-5;
 return <form className="v6-bridge-form v6-new-conversation-form" onSubmit={e=>{e.preventDefault();void (viaLink?openInClaude():create());}}>
  {history.length>0&&<details><summary>旧创建记录 {history.length} 条（不影响新建，不会重发）</summary>{history.map(item=><div key={item.input.requestId}><span>{item.input.requestId} · {item.receipt?.status??'待核实'}</span> <button type="button" onClick={()=>void inspectOld(item)}>查看原回执</button> <button type="button" onClick={()=>{setExpanded(expanded===item.input.requestId?null:item.input.requestId);}}>查看原文</button> <button type="button" onClick={()=>void navigator.clipboard.writeText(item.input.text).catch(()=>setExpanded(item.input.requestId))}>复制原文</button> <button type="button" onClick={()=>setHistory(old=>old.filter(v=>v.input.requestId!==item.input.requestId))}>不再提示</button>{expanded===item.input.requestId&&<pre>{item.input.text}{item.receipt&&`\n${JSON.stringify(item.receipt,null,2)}`}</pre>}</div>)}</details>}
  <div className="v6-creation-fields">
  <label>Agent 平台<select aria-label="Agent 平台" value={provider} disabled={locked||!options} onChange={e=>{setProvider(e.target.value);setModel('');setEffort('');}}>{(options?.providers??[{id:'CODEX',label:'Codex',available:false}]).map(p=><option key={p.id} value={p.id} >{p.label}{p.available||p.reason==='CLAUDE_DESKTOP_NATIVE_CREATION_PENDING'?'':'（暂不可用）'}</option>)}</select></label>
  <div className="v6-creation-readiness" aria-live="polite">
   {optionsBusy&&<p role="status">正在读取平台和模型…</p>}
   {optionsError&&<p role="alert">{optionsError}</p>}
   {viaLink&&<p role="status">{onComputer?t('会打开 Claude 并填好内容，由你按回车开始。'):t('请到电脑上的 Starling 新建 Claude 对话。')}</p>}
   {selected&&!selected.available&&!viaLink&&<p role="status">当前平台尚未就绪，可重新读取选项。{selected.reason&&<small>（{selected.reason}）</small>}</p>}
   {(full||optionsError||(selected&&!selected.available&&!viaLink))&&<button type="button" disabled={optionsBusy||Boolean(pending)} onClick={()=>setRefresh(v=>v+1)}>重新读取平台和模型</button>}
  </div>
  <label>项目目录<input list={listId} aria-label="项目目录" value={directory} disabled={locked} placeholder="选择已有项目，或输入电脑上的项目目录" onChange={e=>setDirectory(e.target.value)}/><datalist id={listId}>{options?.projects.map(p=><option key={p} value={p}/>)}</datalist></label>
  {!viaLink&&<div className="v6-creation-pair"><label>模型<select aria-label="模型" value={model} disabled={locked||!selected?.available} onChange={e=>{setModel(e.target.value);setEffort('');}}><option value="">使用平台默认模型</option>{models.map(m=><option key={m.model} value={m.model}>{m.displayName||m.model}</option>)}</select></label>
  <label>推理强度<select aria-label="推理强度" value={effort} disabled={locked||!model||!efforts.length} onChange={e=>setEffort(e.target.value)}><option value="">使用模型默认强度</option>{efforts.map(e=><option key={e.reasoningEffort} value={e.reasoningEffort}>{e.reasoningEffort}</option>)}</select></label></div>}
  <label>第一条指令<textarea aria-label="第一条指令" value={text} maxLength={100000} disabled={locked} rows={5} onChange={e=>setText(e.target.value)}/></label>
  {!viaLink&&capacity&&(nearlyFull||!!capacity.reserved)&&<p className="v6-muted">{full?`监听已满 ${used}/${capacity.limit}。请先在对话列表暂停不需要的旧监听，再重新读取平台和模型。`:`正在监听 ${capacity.enabled}/${capacity.limit} 条对话。暂停或归档的监听不占名额。`}{!!capacity.reserved&&`其中 ${capacity.reserved} 个名额正在创建中预留。`}</p>}
  {error&&<p role="alert" className="v6-error">{error}</p>}{opened&&<p role="status">{opened}</p>}
  </div>
  {pending?<><p role="status">{rollbackUnconfirmed?'创建在首条发送前中断，空对话是否撤回尚未确认。原文已保留，请只核原回执；不要重新创建，也不要给空对话补发首条。':busy?'正在核实创建结果…':receipt?.nativeId?'原对话已创建，首条指令的送达状态仍需核实。':'这次创建已提交，正在等待原回执。'}不会自动重发。</p><button type="button" className="v6-primary" disabled={busy} onClick={()=>void check()}>检查本次创建回执</button></>:viaLink?<button type="submit" className="v6-primary" disabled={!onComputer||!text.trim()}>{t('在 Claude 里打开')}</button>:<button type="submit" className="v6-primary" disabled={busy||full||!selected?.available||!directory.trim()||!text.trim()}>创建并发送</button>}
 </form>;
}
