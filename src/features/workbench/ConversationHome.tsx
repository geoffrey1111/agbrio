import {NewConversationForm} from './NewConversationForm';
import {useObservationClock} from './observationFreshness';
import {useDismissedAttention} from './attentionDismissals';
import {usePiAvailable} from './HostPiAvailability';
import {piDelegations} from './piDelegations';
import {PullToRefresh} from './PullToRefresh';
import {isQuietWatch,watchStartError,threadProviderLabel,threadAvatarKind} from './watchPresentation';
import {t as uiText,tc,useLanguage,getLanguage} from "../../i18n";
import {useEffect,useMemo,useRef,useState,type ReactNode} from "react";
import * as Dialog from "@radix-ui/react-dialog";
import {GitBranch,ChevronDown,ChevronLeft,ChevronRight,Link2,MessageSquare,Search,X} from "lucide-react";
import {SwipeDeleteRow} from "./SwipeDeleteRow";
import {AnimatePresence,LayoutGroup,motion,useReducedMotion} from "motion/react";
import {avatarFor} from "./avatarPool";
import {ModelBadge} from "./ModelBadge";
import {watchRuntime} from "./modelLabel";
import {type BridgeActivity} from "./bridgeActivity";
import {useWatches} from "./sharedWatches";
import {childTreeSummary,type ChildEntry} from "./childTree";
import {ChildTreeList} from "./ChildTreeList";
import {markResultSeen,useSeenResults} from "./seenResults";
import type {ArchivedWatch,CodexWatch,NotificationApi} from "./CodexNotifications";
import type {ExistingCodexThreadCandidate} from "../codex/types";
import type {WorkbenchItem} from "./models";

/** One list for everything the owner follows: Bridges and watched
 * conversations. Hosts stay the only routing and mutation authority; this
 * component reads their existing projections and calls their existing actions. */

type Filter="ALL"|"RUN"|"BRIDGE"|"ARCHIVED";
type ActivityRows=Record<string,{row:BridgeActivity;receivedAt:number}>;
/** Where to land when opening a watched conversation from a tree row. */
export type WatchOpenTarget={childId?:string;parentLabel?:string};

const isClaude=(id:string)=>id.startsWith("claude_code:");
const spring={type:"spring",stiffness:520,damping:39,mass:.7} as const;
/** Persistent DiceBear avatar plus a small provider badge. */
export function ConversationAvatar({id,kind}:{id:string;kind:"bridge"|"codex"|"claude"|"pi"|"antigravity"}){
 const reduced=useReducedMotion();
 return <motion.span className="v6-avatar" aria-hidden initial={reduced?false:{opacity:.35}} animate={{opacity:1}} transition={{duration:reduced?0:.14}}><img src={avatarFor(id)} alt="" draggable={false}/><i className={`v6-badge v6-${kind}`}>{kind==="bridge"?<Link2 size={10} strokeWidth={2.6}/>:kind==="claude"?"✳":kind==="pi"?"π":kind==="antigravity"?"A":"C"}</i></motion.span>;
}
const folder=(path:string)=>path.split(/[\\/]/).filter(Boolean).at(-1)??"";
export const when=(value:number)=>{if(!value)return"";const minutes=(Date.now()-value)/60000;if(minutes<1)return uiText("刚刚");if(minutes<60)return tc("{0} 分钟",Math.floor(minutes));const date=new Date(value);return minutes<1440?new Intl.DateTimeFormat(getLanguage(),{hour:"2-digit",minute:"2-digit"}).format(date):new Intl.DateTimeFormat(getLanguage(),{month:"numeric",day:"numeric"}).format(date);};

import {conversationRows,type Row} from './conversationRows';
export {watchTone,bridgeTone} from './conversationRows';
// Device-local presentation memory of which parents show their tree.
const expandedKey="agbrio.child-tree-expanded.v1";
function readExpanded(){try{const v=JSON.parse(localStorage.getItem(expandedKey)??"[]");return new Set<string>(Array.isArray(v)?v.filter((x):x is string=>typeof x==="string").slice(-200):[]);}catch{return new Set<string>();}}

export function ConversationHome({onOpenManagement,selectedKey,bridges,activity,activityClock,watchApi,quotaPanel,addRequest,onOpenBridge,onOpenWatch,onCreateBridge,onDeleteBridge,onRefreshList,scrollContainer}:{
 onOpenManagement?:()=>void;onRefreshList?:()=>Promise<unknown>;scrollContainer?:import("react").RefObject<HTMLElement|null>;
 /** Row key (`w:<threadId>` / `b:<bridgeId>`) open beside the list on wide desktops. */
 selectedKey?:string;
 bridges:WorkbenchItem[];activity:ActivityRows;activityClock:number;watchApi?:NotificationApi;quotaPanel?:ReactNode;addRequest:number;
 onOpenBridge:(id:string)=>void;onOpenWatch:(watch:CodexWatch,target?:WatchOpenTarget)=>void;onCreateBridge?:(name:string)=>Promise<void>;onDeleteBridge?:(item:WorkbenchItem)=>void;
}){
 useLanguage();
 const reduced=useReducedMotion();
 const isDismissed=useDismissedAttention();
 const seen=useSeenResults();
 const [hiddenWatches,setHiddenWatches]=useState<string[]>([]);
 const [watched,refreshWatches,watchReadFailed]=useWatches(watchApi);
 const piAvailable=usePiAvailable();
 const locallyHiddenChildren=piDelegations(watched).children;
 const hiddenIds=new Set(hiddenWatches.flatMap(id=>[id,...(locallyHiddenChildren.get(id)??[]).map(w=>w.threadId)]));
 const watches=watched.filter(w=>!hiddenIds.has(w.threadId)&&(piAvailable||!w.threadId.startsWith('pi:')));
 const [undo,setUndo]=useState<CodexWatch|null>(null);
 useEffect(()=>{if(!undo)return;const timer=setTimeout(()=>setUndo(null),6000);return()=>clearTimeout(timer);},[undo]);
 // Swiping a watched conversation only stops Agbrio's tracking; the chat itself is untouched and can be restored.
 async function stopWatching(w:CodexWatch){if(!watchApi?.remove)return;setHiddenWatches(old=>[...old,w.threadId]);try{await watchApi.remove("WATCH",w.threadId,true);setUndo(w);}catch{setHiddenWatches(old=>old.filter(id=>id!==w.threadId));}}
 async function restoreWatch(w:CodexWatch){setUndo(null);try{await watchApi?.remove?.("WATCH",w.threadId,false);}finally{setHiddenWatches(old=>old.filter(id=>id!==w.threadId));}}
 const [query,setQuery]=useState(""),[filter,setFilter]=useState<Filter>("ALL");
 const [archivedList,setArchivedList]=useState<ArchivedWatch[]|null>(null);
 const [unloadStatus,setUnloadStatus]=useState<string|null>(null);
 useEffect(()=>{
  if(filter!=="ARCHIVED"||!watchApi?.archived)return;
  let alive=true;
  void watchApi.archived().then(rows=>{if(alive)setArchivedList(rows);}).catch(()=>{if(alive)setArchivedList([]);});
  return()=>{alive=false;};
 },[filter,watchApi]);
 async function unarchiveById(threadId:string){
  if(!watchApi?.remove)return;
  await watchApi.remove("WATCH",threadId,false);
  setArchivedList(old=>old?old.filter(item=>item.threadId!==threadId):old);
  void refreshWatches();
 }
 async function unloadIdleAgy(){
  if(!watchApi?.unloadIdleAgy)return;
  setUnloadStatus(uiText("正在释放空闲 AGY 会话…"));
  try{
   const res=await watchApi.unloadIdleAgy(0);
   setUnloadStatus(tc("已释放 {0} 个空闲 AGY 进程，当前保留 {1} 个活跃会话",res.unloadedCount,res.remainingLoadedCount));
  }catch{
   setUnloadStatus(uiText("释放失败，请确认本机服务正常运行。"));
  }
 }
 const [expanded,setExpanded]=useState<Set<string>>(readExpanded);
 const toggleTree=(key:string)=>setExpanded(old=>{const next=new Set(old);if(next.has(key))next.delete(key);else next.add(key);try{localStorage.setItem(expandedKey,JSON.stringify([...next].slice(-200)));}catch{/* presentation only */}return next;});
 const [sheet,setSheet]=useState<"CHOOSE"|"WATCH"|"BRIDGE"|"NEW"|null>(null);
 const seenAdd=useRef(addRequest);
 useEffect(()=>{if(addRequest!==seenAdd.current){seenAdd.current=addRequest;setSheet("CHOOSE");}},[addRequest]);
 const now=useObservationClock();

 const rows=useMemo<Row[]>(()=>{
  return conversationRows({bridges,activity,activityClock,watches,isDismissed,seen,now});
 },[bridges,activity,activityClock,watches,isDismissed,seen,now]);
 const counts={run:rows.filter(r=>r.tone==="run").length};
 const q=query.trim().toLocaleLowerCase().replace(/^codex:\/\/threads\//,'');
 const childHit=(r:Row)=>Boolean(q&&r.tree&&[...r.tree.active,...r.tree.ended].some(e=>e.title.toLocaleLowerCase().includes(q)));
 const visible=rows.filter(r=>(filter==="ALL"||filter==="RUN"&&r.tone==="run"||filter===r.kind)&&(!q||`${r.title} ${r.meta} ${r.watch?.threadId??''} ${r.watch?.cwd??''}`.toLocaleLowerCase().includes(q)||childHit(r)));
 const quietIds=new Set(watches.filter(w=>isQuietWatch(w,now)).map(w=>w.threadId));
 const quiet=!q?visible.filter(r=>r.tone==="done"&&r.watch&&quietIds.has(r.watch.threadId)):[];
 const collapsed=new Set(quiet.map(r=>r.key));
 const active=visible.filter(r=>r.tone!=="done"),rest=visible.filter(r=>r.tone==="done"&&!collapsed.has(r.key));
 const [quietError,setQuietError]=useState<string|null>(null);
 async function showQuiet(w:CodexWatch){if(!watchApi?.show)return;setQuietError(null);try{await watchApi.show(w.threadId);}catch(e){setQuietError(watchStartError(e));}}
 const openWatch=(w:CodexWatch,target?:WatchOpenTarget)=>{if(!target?.childId){markResultSeen(w.threadId,w.lastMessageAt);
  // T5: clear this conversation's captured result notices; an older Host lacks it and the local seen mark stands.
  if(w.unreadResult!==undefined)void watchApi?.markThreadRead?.(w.threadId).catch(()=>undefined);}if(target)onOpenWatch(w,target);else onOpenWatch(w);};
 const open=(r:Row)=>r.bridge?onOpenBridge(r.bridge.id):r.watch&&openWatch(r.watch);
 const openChild=(r:Row,e:ChildEntry)=>{if(!r.watch)return;markResultSeen(e.key,e.at);if(e.kind==="pi"&&e.watch)openWatch(e.watch,{parentLabel:r.title});else if(e.node)openWatch(r.watch,{childId:e.node.sessionId});};
 // data-bridge-id lets useBridgeActivity read status only for rows on screen.
 const item=(r:Row):ReactNode=>{const body=<motion.button type="button" whileTap={reduced?undefined:{scale:.97}} transition={spring} className="v6-row" data-tone={r.tone} data-bridge-id={r.bridge?.id} aria-current={selectedKey===r.key?"true":undefined} onClick={()=>open(r)}>
   <ConversationAvatar id={r.key} kind={r.kind==="BRIDGE"?"bridge":threadAvatarKind(r.watch!.threadId)}/>
   <span className="v6-row-body"><span className="v6-row-top"><strong>{r.title}</strong>{r.newResult&&<i className="v7-result-dot" role="img" aria-label={uiText("有新结果")}/>}{r.at?<time title={uiText("最近一条消息：{0}",new Intl.DateTimeFormat(getLanguage(),{dateStyle:"short",timeStyle:"short"}).format(r.at))}>{when(r.at)}</time>:null}</span><span className="v6-row-meta"><span className="v7-meta-text" title={r.meta}>{r.source}</span>{r.watch&&<ModelBadge runtime={watchRuntime(r.watch)}/>}</span>{r.preview&&<span className="v6-row-preview">{r.preview}</span>}{r.state&&<motion.span key={r.state} className="v6-state" data-tone={r.tone} initial={reduced?false:{opacity:.5}} animate={{opacity:1}} transition={{duration:reduced?0:.12}}>{r.tone==="run"&&<i aria-hidden/>}{r.state}</motion.span>}</span>
   <AnimatePresence>{r.unread&&<motion.i className="v6-unread" aria-label={uiText("需要你处理")} initial={{scale:0}} animate={{scale:1}} exit={{scale:0}} transition={{type:"spring",stiffness:600,damping:14}}/>}</AnimatePresence>
  </motion.button>;
  const inner=r.bridge&&onDeleteBridge?<SwipeDeleteRow label={r.title} onDelete={()=>onDeleteBridge(r.bridge!)}>{body}</SwipeDeleteRow>:r.watch&&watchApi?.remove?<SwipeDeleteRow label={r.title} onDelete={()=>void stopWatching(r.watch!)}>{body}</SwipeDeleteRow>:body;
  const showTree=Boolean(r.tree&&(expanded.has(r.key)||childHit(r)));
  const selectedChild=selectedKey?.startsWith("w:")?selectedKey.slice(2):undefined;
  const grouped=r.tree?.total?<div className="v7-tree-parent">{inner}<button type="button" className="v7-tree-toggle" aria-expanded={showTree} onClick={()=>toggleTree(r.key)}>{showTree?<ChevronDown size={14} aria-hidden/>:<ChevronRight size={14} aria-hidden/>}<span>{childTreeSummary(r.tree)}</span></button>{showTree&&<div className="v7-tree-list"><ChildTreeList model={r.tree} selectedKey={selectedChild} label={uiText("{0} 的子对话",r.title)} onOpen={e=>openChild(r,e)}/></div>}</div>:inner;
 return <motion.div key={r.key} layout="position" initial={reduced?false:{opacity:.35}} animate={{opacity:1}} exit={{opacity:0,transition:{duration:reduced?0:.12}}} transition={reduced?{duration:0}:spring}>{grouped}</motion.div>;};
 // One row that fits a 375px phone: all, running, Bridge and archived.
 const chips:[Filter,string,number?][]=[["ALL",uiText("全部")],["RUN",uiText("执行中"),counts.run],["BRIDGE","Bridge"],...(watchApi?.archived?[["ARCHIVED",uiText("已归档")] as [Filter,string]]:[])];
 async function refreshList(){const results=await Promise.allSettled([refreshWatches(),onRefreshList?.()]);if(results.some(r=>r.status==="rejected"))throw Error("LIST_REFRESH_INCOMPLETE");}
 return <PullToRefresh enabled={Boolean(onRefreshList)} onRefresh={refreshList} scrollContainer={scrollContainer}><section className="v6-home" data-mode="ALL" aria-label={uiText("对话")}>
  {onOpenManagement&&<button type="button" className="v6-management-entry" onClick={onOpenManagement}><GitBranch size={17} aria-hidden/>{uiText("管理区")}<ChevronRight size={16} aria-hidden/></button>}
 {watchReadFailed&&<p role="status" className="v4-meta">{uiText("对话状态未更新，正在自动重试。")}</p>}
  <label className="v6-search"><Search size={16} aria-hidden/><input type="search" aria-label={uiText("搜索对话、子对话或项目")} placeholder={uiText("搜索对话、子对话或项目")} value={query} onChange={e=>setQuery(e.target.value)}/>{query&&<button type="button" aria-label={uiText("清除搜索")} onClick={()=>setQuery("")}><X size={16}/></button>}</label>
  <LayoutGroup id="v6-chips"><div className="v6-chips" role="group" aria-label={uiText("筛选")}>{chips.map(([id,label,n])=><motion.button key={id} type="button" whileTap={{scale:.92}} aria-pressed={filter===id} onClick={()=>setFilter(id)}>{filter===id&&<motion.span className="v6-chip-fill" layoutId="v6-chip-fill" transition={spring}/>}<span>{label}{n?<b>{n}</b>:null}</span></motion.button>)}</div></LayoutGroup>
  {filter==="ARCHIVED"?<div className="v6-list">
   {watchApi?.unloadIdleAgy&&<div className="v6-quiet-item"><span className="v4-meta">{unloadStatus??uiText("归档或空闲超过 15 分钟的 AGY 对话会自动释放内存进程。")}</span><button type="button" className="v6-quiet-restore" onClick={()=>void unloadIdleAgy()}>{uiText("立即释放空闲 AGY 内存")}</button></div>}
   {archivedList===null?<p className="v4-meta">{uiText("正在读取已归档对话…")}</p>:archivedList.length===0?<div className="v6-empty"><p>{uiText("暂无已归档对话")}</p></div>:archivedList.filter(a=>!q||`${a.label} ${a.threadId} ${a.cwd}`.toLocaleLowerCase().includes(q)).map(a=><div className="v6-quiet-item" key={a.threadId}><div className="v6-row" style={{cursor:"default"}}><ConversationAvatar id={`w:${a.threadId}`} kind={threadAvatarKind(a.threadId)}/><span className="v6-row-body"><span className="v6-row-top"><strong>{a.label||a.threadId}</strong>{a.archivedAt?<time>{when(a.archivedAt)}</time>:null}</span><span className="v6-row-meta"><span className="v7-meta-text">{threadProviderLabel(a.threadId)} · {folder(a.cwd)}</span></span></span></div><button type="button" className="v6-quiet-restore" onClick={()=>void unarchiveById(a.threadId)}>{uiText("恢复")}</button></div>)}
  </div>:<>
  {visible.length>0&&<div className="v6-list"><AnimatePresence>{[...active.map(item),...(rest.length?[<motion.small layout="position" key="section" className="v6-section">{active.length?uiText("其他"):uiText("最近")}</motion.small>]:[]),...rest.map(item)]}</AnimatePresence></div>}
  {quiet.length>0&&<details className="v6-quiet-watches"><summary>{uiText("较早的对话")} <span>{quiet.length}</span></summary><p>{uiText("三天未更新的对话收在这里，仍会继续监听。有新进展或手动移回最近后重新显示。")}</p><div className="v6-list">{quiet.map(r=><div className="v6-quiet-item" key={r.key}>{item(r)}{watchApi?.show&&<button type="button" className="v6-quiet-restore" aria-label={uiText("移回最近：{0}",r.title)} onClick={()=>void showQuiet(r.watch!)}>{uiText("移回最近")}</button>}</div>)}</div>{quietError&&<p role="alert">{quietError}</p>}</details>}
  {!visible.length&&<div className="v6-empty">{rows.length?<p>{uiText("没有符合条件的对话")}</p>:<><MessageSquare size={30} aria-hidden/>{!watchReadFailed&&<h2>{uiText("还没有关注的对话")}</h2>}<p>{uiText("监听电脑上的 Codex 或 Claude Code 对话，或者把两个对话连成 Bridge。")}</p><button type="button" className="v6-primary" onClick={()=>setSheet("CHOOSE")}>{uiText("开始")}</button></>}</div>}
  </>}
  <AnimatePresence>{undo&&<motion.div className="v6-toast" role="status" initial={{y:24,opacity:0}} animate={{y:0,opacity:1}} exit={{y:24,opacity:0}} transition={spring}>{uiText("已归档对话")}<button type="button" onClick={()=>void restoreWatch(undo)}>{uiText("撤销")}</button></motion.div>}</AnimatePresence>
  <AddSheet mode={sheet} setMode={setSheet} watchApi={watchApi} watched={watches} quietIds={quietIds} onCreateBridge={onCreateBridge} onWatched={w=>{setSheet(null);onOpenWatch(w);}}/>
 </section></PullToRefresh>;
}

function AddSheet({mode,setMode,watchApi,watched,quietIds,onCreateBridge,onWatched}:{mode:"CHOOSE"|"WATCH"|"BRIDGE"|"NEW"|null;setMode:(m:"CHOOSE"|"WATCH"|"BRIDGE"|"NEW"|null)=>void;watchApi?:NotificationApi;watched:CodexWatch[];quietIds:Set<string>;onCreateBridge?:(name:string)=>Promise<void>;onWatched:(w:CodexWatch)=>void}){
 useLanguage();const piAvailable=usePiAvailable();
 const [threads,setThreads]=useState<ExistingCodexThreadCandidate[]|null>(null),[query,setQuery]=useState(""),[kind,setKind]=useState<"ALL"|"CODEX"|"CLAUDE"|"ANTIGRAVITY">("ALL");
 const [name,setName]=useState(""),[busy,setBusy]=useState(false),[error,setError]=useState<string|null>(null);
 const [reload,setReload]=useState(0);
 useEffect(()=>{if(!mode){setQuery("");setKind("ALL");setError(null);setName("");}},[mode]);
 useEffect(()=>{
  if(mode!=="WATCH"||!watchApi)return;let alive=true;setThreads(null);setError(null);
  void (async()=>{try{if(reload>0){try{await watchApi.refreshWatches?.();}catch{/* retain cached acknowledgements */}}try{await watchApi.connect();}catch{/* Claude catalog remains usable without a Codex transport. */}const next=await watchApi.threads();if(alive){setThreads(next.threads);if(!next.complete)setError(uiText("部分对话暂时无法核实，请刷新列表。"));}}catch(e){if(alive){setThreads([]);setError(String(e).includes("ROUTER_READ_TIMEOUT")?uiText("读取超时，请稍后重试。"):uiText("暂时读不到电脑上的对话。请确认电脑上的 Router 正在运行。"));}}})();
  return()=>{alive=false;};
 },[mode,watchApi,reload]);
 const enabled=new Set(watched.filter(w=>w.enabled&&!(watchApi?.show&&quietIds.has(w.threadId))).map(w=>w.threadId));
 const q=query.trim().toLocaleLowerCase();
 const list=(threads??[]).filter(t=>!enabled.has(t.id)&&(kind==="ALL"||kind==="CLAUDE"&&isClaude(t.id)||kind==="ANTIGRAVITY"&&t.id.startsWith("antigravity:")||kind==="CODEX"&&!isClaude(t.id)&&!t.id.startsWith("antigravity:"))&&(!q||`${t.id} ${t.label} ${t.projectProvenance??""} ${t.projectLabel??""}`.toLocaleLowerCase().includes(q.replace(/^codex:\/\/threads\//,''))))
  .sort((a,b)=>(b.recencyAt??0)-(a.recencyAt??0));
 async function watch(t:ExistingCodexThreadCandidate){
  if(!watchApi||busy)return;setBusy(true);setError(null);
  let fallback:CodexWatch|undefined;
  try{
   const current=watched.find(w=>w.threadId===t.id&&w.enabled);
   if(current&&quietIds.has(t.id)&&watchApi.show){const result=await watchApi.show(t.id);fallback={...current,shownAt:result.shownAt};}
   else await watchApi.enable(t.id);
  }catch(e){setError(watchStartError(e));setBusy(false);return;}
  // The write was acknowledged. A later failed read must not turn it into a
  // fake failure or invite another enable operation.
  try{const next=await (watchApi.refreshWatches?.()??watchApi.watches());fallback=next.find(x=>x.threadId===t.id)??fallback;}catch{/* normal observation refresh continues */}
  if(fallback)onWatched(fallback);else setMode(null);
  setBusy(false);
 }
 async function create(){
  if(!onCreateBridge||busy)return;setBusy(true);setError(null);
  try{await onCreateBridge(name.trim()||uiText("新 Bridge"));setMode(null);}catch{setError(uiText("没有创建成功，请重试。"));}finally{setBusy(false);}
 }
 const title=mode==="NEW"?uiText("新建对话"):mode==="WATCH"?uiText("监听对话"):mode==="BRIDGE"?uiText("新建 Bridge"):uiText("新建");
 return <Dialog.Root open={Boolean(mode)} onOpenChange={open=>{if(!open&&!busy)setMode(null);}}><Dialog.Portal><Dialog.Overlay asChild><motion.div className="v6-scrim" initial={{opacity:0}} animate={{opacity:1}}/></Dialog.Overlay><Dialog.Content asChild aria-describedby={undefined}><motion.div className="v6-sheet" initial={{y:"100%"}} animate={{y:0}} transition={{type:"spring",stiffness:380,damping:34,mass:.9}}>
  <span className="v6-grab" aria-hidden/>
  <header className="v6-sheet-head">{mode!=="CHOOSE"&&<button type="button" className="v6-icon" aria-label={uiText("返回")} disabled={busy} onClick={()=>setMode("CHOOSE")}><ChevronLeft size={22}/></button>}<Dialog.Title>{title}</Dialog.Title><Dialog.Close asChild><button type="button" className="v6-icon" aria-label={uiText("关闭")} disabled={busy}><X size={20}/></button></Dialog.Close></header>
  <AnimatePresence mode="wait" initial={false}><motion.div key={mode??"none"} className="v6-step" initial={{opacity:0,x:mode==="CHOOSE"?-24:24}} animate={{opacity:1,x:0}} exit={{opacity:0,x:mode==="CHOOSE"?24:-24}} transition={{type:"spring",stiffness:500,damping:38}}>
  {mode==="CHOOSE"&&<div className="v6-choices">
   <button type="button" className="v6-choice" disabled={!watchApi?.creation} onClick={()=>setMode("NEW")}><span className="v6-glyph"><MessageSquare size={22}/></span><span><strong>{uiText("新建对话")}</strong><small>{uiText("选择平台、项目和模型，发送第一条指令。")}</small></span></button>
   <motion.button type="button" initial={{opacity:0,y:12}} animate={{opacity:1,y:0}} transition={{...spring,delay:.04}} whileTap={{scale:.97}} className="v6-choice" disabled={!watchApi} onClick={()=>setMode("WATCH")}><span className="v6-glyph"><MessageSquare size={22}/></span><span><strong>{uiText("监听一个对话")}</strong><small>{uiText("选电脑上的 Codex 或 Claude Code 对话。回复到达时通知你，可以直接回复。")}</small></span></motion.button>
   <motion.button type="button" initial={{opacity:0,y:12}} animate={{opacity:1,y:0}} transition={{...spring,delay:.1}} whileTap={{scale:.97}} className="v6-choice" disabled={!onCreateBridge} onClick={()=>setMode("BRIDGE")}><span className="v6-glyph"><Link2 size={22}/></span><span><strong>{uiText("新建 Bridge")}</strong><small>{uiText("把两个对话连起来，一个做决策，一个做执行。每次转发都由你审阅和批准。")}</small></span></motion.button>
  </div>}
  {mode==="WATCH"&&piAvailable&&<p className="v7-sheet-note">{uiText("Pi 子任务会出现在派单的主对话下面，可以用搜索找到。")}</p>}{mode==="WATCH"&&<>
   <label className="v6-search"><Search size={16} aria-hidden/><input type="search" aria-label={uiText("搜索标题或项目")} placeholder={uiText("搜索标题或项目")} value={query} onChange={e=>setQuery(e.target.value)}/></label>
   <div className="v6-chips">{([["ALL",uiText("全部")],["CODEX","Codex"],["CLAUDE","Claude Code"],["ANTIGRAVITY","Antigravity"]] as const).map(([id,label])=><button key={id} type="button" aria-pressed={kind===id} onClick={()=>setKind(id)}>{label}</button>)}</div>
   {error&&<div className="v6-watch-error"><p role="alert" className="v6-error">{error}</p><button type="button" disabled={busy||threads===null} onClick={()=>setReload(n=>n+1)}>{uiText("刷新列表")}</button></div>}
   <div className="v6-sheet-scroll">{threads===null?<p className="v6-muted" role="status">{uiText("正在读取电脑上的对话…")}</p>:list.length?<><small className="v6-section">{uiText("电脑上最近活跃")}</small><div className="v6-list">{list.map((t,i)=><motion.button key={t.id} type="button" className="v6-row" disabled={busy} onClick={()=>void watch(t)} whileTap={{scale:.97}} initial={{opacity:0,y:10}} animate={{opacity:1,y:0}} transition={{...spring,delay:Math.min(i,12)*.025}}><ConversationAvatar id={`w:${t.id}`} kind={threadAvatarKind(t.id)}/><span className="v6-row-body"><span className="v6-row-top"><strong>{t.label}</strong>{t.recencyAt?<time>{when(t.recencyAt*1000)}</time>:null}</span><span className="v6-row-meta">{threadProviderLabel(t.id)}{t.projectLabel||t.projectProvenance?` · ${t.projectLabel||folder(t.projectProvenance!)}`:""}</span></span></motion.button>)}</div></>:<p className="v6-muted">{uiText("没有找到。这里只列出电脑上还没监听的 Codex 和 Claude Code 对话。")}</p>}</div>
  </>}
  {mode==="NEW"&&watchApi?.creation&&<NewConversationForm api={watchApi.creation} onCreated={onWatched}/>}
  {mode==="BRIDGE"&&<form className="v6-bridge-form" onSubmit={e=>{e.preventDefault();void create();}}>
   <label>{uiText("名称")}<input autoFocus value={name} maxLength={100} disabled={busy} placeholder={uiText("例如：工具开发")} onChange={e=>setName(e.target.value)}/></label>
   <p className="v6-muted">{uiText("下一步选择控制端和执行端。创建后不会自动转发，转发前由你审阅和批准。")}</p>
   {error&&<p role="alert" className="v6-error">{error}</p>}
   <button type="submit" className="v6-primary" disabled={busy}>{busy?uiText("正在创建…"):uiText("下一步：选择两端")}</button>
  </form>}
  </motion.div></AnimatePresence>
 </motion.div></Dialog.Content></Dialog.Portal></Dialog.Root>;
}
