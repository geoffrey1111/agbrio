import {isTauri} from '@tauri-apps/api/core';
import {SetupTeamMap} from '../onboarding/SetupTeamMap';
import {OPEN_SETUP_EVENT} from '../onboarding/firstRunModel';
import {PatrolSettings} from './PatrolSettings';
import {claimsExecution,observationExpired,useObservationClock} from './observationFreshness';
import {useCallback,useEffect,useMemo,useRef,useState,type CSSProperties,type FormEvent} from 'react';
import * as Dialog from '@radix-ui/react-dialog';
import {ArrowRightLeft,ArrowUpRight,Check,ChevronLeft,ExternalLink,GitBranch,LayoutList,Orbit,Plus,RefreshCw,Search,UserRoundCog,X} from 'lucide-react';
import {Avatar,Menu,Status,provider,stateLabel} from './managementParts';
import {ManagementOverview} from './ManagementOverview';
import {managerName,shortLabel,shortZoneName,zoneIssues} from './managementOverviewModel';
import {IssuePill,useIssueReadings} from './managementIssues';
import type {CodexWatch,NotificationApi} from './CodexNotifications';
import {managementZoneApi,type ManagementApi,type ManagementChange,type ManagementSnapshot,type ManagementZone,type ManagedConversation} from './managementZoneApi';
import {t} from '../../i18n';
import {usePiAvailable} from './HostPiAvailability';
import {canBeWoken} from './acpAgents';
import {useBackLayer} from './navigationHistory';
import {ManagementZoneTabs} from './ManagementZoneTabs';
import {readModels} from './readModelCache';
import '../../styles/management-zones.css';

type Editor={kind:ManagementChange['action'];zone?:ManagementZone;source?:ManagedConversation;target?:string;adopt?:{managerId:string;threadIds:string[]}};
type Focus={zoneId:string;threadId:string;role:'MANAGER'|'MEMBER'};
export type ZoneView='NORMAL'|'MAP';
const VIEW_KEY='agbrio.management.view';
/** A per-device display preference only. */
function initialView():ZoneView{try{const saved=localStorage.getItem(VIEW_KEY);if(saved==='NORMAL'||saved==='MAP')return saved;}catch{/* Presentation default below. */}return typeof window!=='undefined'&&typeof window.matchMedia==='function'&&window.matchMedia('(max-width: 650px)').matches?'NORMAL':'MAP';}
/** Which level this device last looked at: every area, or one area. */
const SCOPE_KEY='agbrio.management.scope';
type Scope='ALL'|'ZONE';
function initialScope():Scope{try{return localStorage.getItem(SCOPE_KEY)==='ZONE'?'ZONE':'ALL';}catch{return 'ALL';}}
const pendingKey=()=>`agbrio.management.pending:${readModels.presentationScope()??location.origin}`;
const doneText:Record<ManagementChange['action'],string>={CREATE:'管理区建好了',ADOPT:'已并入这个管理区',APPOINT:'管理对话换好了',ADD:'已加入',MOVE:'已转过去',REMOVE:'已移出，对话还在',RENAME:'名字改好了',DELETE:'管理区已删除，对话都还在',REPORTING:'报告设置已保存。'};
function savedPending():ManagementChange|null{try{const value=JSON.parse(sessionStorage.getItem(pendingKey())??'null');return value&&typeof value.requestId==='string'&&/^[0-9a-f-]{36}$/.test(value.requestId)&&['CREATE','ADOPT','APPOINT','ADD','MOVE','REMOVE','RENAME','DELETE','REPORTING'].includes(value.action)?value:null;}catch{return null;}}
function savePending(input:ManagementChange|null){try{if(input)sessionStorage.setItem(pendingKey(),JSON.stringify(input));else sessionStorage.removeItem(pendingKey());}catch{/* Memory intent and server idempotency remain available. */}}
const rejected=new Set(['MANAGEMENT_CHANGED_REFRESH','MANAGEMENT_SOURCE_CHANGED_REFRESH','MANAGEMENT_ALREADY_ASSIGNED_USE_TRANSFER','MANAGEMENT_ALREADY_ASSIGNED','MANAGEMENT_MANAGER_IS_EXECUTOR','MANAGEMENT_EXECUTOR_IS_MANAGER','MANAGEMENT_ENABLE_WATCH_FIRST','MANAGEMENT_ZONE_NOT_EMPTY','MANAGEMENT_CONVERSATION_UNAVAILABLE','MANAGEMENT_ADOPTION_CHANGED_REFRESH','MANAGEMENT_REQUEST_INVALID','MANAGEMENT_REQUEST_CONFLICT','MANAGEMENT_NAME_INVALID','MANAGEMENT_MANAGER_UNSUPPORTED','MANAGEMENT_ZONE_NOT_FOUND','MANAGEMENT_ACTION_INVALID','MANAGEMENT_MEMBERSHIP_NOT_FOUND','MANAGEMENT_ZONE_LIMIT','MANAGEMENT_MANAGER_CAPACITY','MANAGEMENT_ADOPTION_INVALID','MANAGEMENT_REPORT_INVALID','MANAGEMENT_REPORT_CYCLE','MANAGEMENT_REPORT_SOURCE_UNSUPPORTED','MANAGEMENT_CONVERSATION_INVALID','MANAGEMENT_CONVERSATION_AMBIGUOUS','MANAGEMENT_GENERATION_REQUIRED','MANAGEMENT_ZONE_CHANGED_REFRESH','MANAGEMENT_SOURCE_NOT_WATCHED']);
const folder=(path:string)=>path.split(/[\\/]/).filter(Boolean).at(-1)??'';
/** Presentation emphasis only; never routing or permission authority. */
import {tierOf,constellation} from './managementPresentation';
export {tierOf,constellation} from './managementPresentation';
const awaitingObservation=(row:ManagedConversation|null,now:number)=>Boolean(row?.available&&claimsExecution(row.state)&&observationExpired(row.checkedAt,now));
const runningMembers=(zone:ManagementZone,now:number)=>zone.managerId?zone.members.filter(({conversation})=>conversation&&tierOf(conversation)==='RUNNING'&&!awaitingObservation(conversation,now)):[];
const relativeCheckedAt=(at:number,now:number)=>{if(!at)return '';const sec=Math.max(0,Math.floor((now-at)/1000));if(sec<15)return t('刚刚');if(sec<60)return t('{0} 秒前',sec);const min=Math.floor(sec/60);if(min<60)return t('{0} 分钟前',min);const hr=Math.floor(min/60);if(hr<24)return t('{0} 小时前',hr);return t('{0} 天前',Math.floor(hr/24));};
const errorLabel=(error:unknown,uncertain=true)=>{
 const code=String(error).match(/\bMANAGEMENT_[A-Z_]+\b/)?.[0]??'';
 const messages:Record<string,string>={
  MANAGEMENT_CHANGED_REFRESH:'分工已发生变化，已为你重新读取，请核对后再操作。',
  MANAGEMENT_SOURCE_CHANGED_REFRESH:'这条对话的状态已变化，请重新选择。',
  MANAGEMENT_ALREADY_ASSIGNED_USE_TRANSFER:'这条执行对话已有管理区，请使用“转移”。',
  MANAGEMENT_MANAGER_IS_EXECUTOR:'这条对话目前是执行对话，请先从原管理区移出，再任命为管理。',
  MANAGEMENT_EXECUTOR_IS_MANAGER:'这条对话已经是管理对话，不能同时作为执行对话。',
  MANAGEMENT_ENABLE_WATCH_FIRST:'请先在对话列表监听这条对话，再加入管理区。',
  MANAGEMENT_ZONE_NOT_EMPTY:'请先转移或移出执行对话，再删除这个管理区。',
  MANAGEMENT_CONVERSATION_UNAVAILABLE:'暂时找不到这条原对话，请打开原对话后重试。',
  MANAGEMENT_ADOPTION_CHANGED_REFRESH:'已有订阅发生变化，请刷新后重新接管。',
 };
 return t(messages[code]??(uncertain?'上一次操作还没确认结果，正在核对，不会重复执行。':'操作未完成，请再试一次。'));
};
function useNarrow(){
 const query='(max-width: 650px)';
 const read=()=>typeof window!=='undefined'&&typeof window.matchMedia==='function'&&window.matchMedia(query).matches;
 const [narrow,setNarrow]=useState(read);
 useEffect(()=>{if(typeof window.matchMedia!=='function')return;const media=window.matchMedia(query);const update=()=>setNarrow(media.matches);update();media.addEventListener?.('change',update);return()=>media.removeEventListener?.('change',update);},[]);
 return narrow;
}
/** Members ordered by emphasis, then placed on concentric ellipses (positions in %). */
function Graph({zone,view,narrow,focus,onFocus,onAdd,disabled,checking,showAll,totalMembers,onToggleAll}:{checking:boolean;zone:ManagementZone;view:ZoneView;narrow:boolean;focus:Focus|null;onFocus:(f:Focus)=>void;onAdd:()=>void;disabled:boolean;showAll:boolean;totalMembers:number;onToggleAll:()=>void}){
 const members=zone.members.map(m=>m.conversation).filter((row):row is ManagedConversation=>Boolean(row));
 const managerButton=(compact=false)=>zone.manager?<button type="button" className="mz-manager" data-compact={compact||undefined} aria-pressed={focus?.threadId===zone.manager.threadId} title={zone.manager.label} onClick={()=>onFocus({zoneId:zone.id,threadId:zone.manager!.threadId,role:'MANAGER'})}><Avatar row={zone.manager}/><span><small>{t('管理对话')}</small><strong>{managerName(zone.manager.label)}</strong>{(tierOf(zone.manager)!=='QUIET'||!zone.manager.available)&&<Status row={zone.manager}/>}</span></button>:<div className="mz-manager mz-manager-empty"><p>{t('还没有管理对话')}</p></div>;
 const memberButton=(row:ManagedConversation,style?:CSSProperties)=><button key={row.threadId} type="button" className="mz-member" data-tier={tierOf(row)} style={style} aria-pressed={focus?.threadId===row.threadId} title={`${row.label} · ${provider(row)}`} aria-label={`${t('执行对话')} · ${provider(row)} · ${row.label} · ${stateLabel(row)}`} onClick={()=>onFocus({zoneId:zone.id,threadId:row.threadId,role:'MEMBER'})}><Avatar row={row}/><strong>{shortLabel(row.label)}</strong><Status row={row}/></button>;
 if(members.length===0||view==='NORMAL'&&(narrow||members.length>4)){
  return <div className="mz-list">{managerButton(true)}
   {members.length>0?<section className="mz-group" data-tier={showAll?'ALL':'RUNNING'}><h3>{showAll?t('全部成员'):t('执行中')}<span>{members.length}</span></h3><ul>{members.map(row=><li key={row.threadId}>{memberButton(row)}</li>)}</ul></section>:zone.managerId&&!checking&&<div className="mz-empty-running"><p className="mz-no-running">{t(totalMembers>0?'当前没有正在执行的对话':'还没有执行对话')}</p>{totalMembers>0?!showAll&&<button type="button" className="mz-show-all-btn" onClick={onToggleAll}>{t('查看全部 {0} 条成员',totalMembers)}</button>:<button type="button" className="mz-show-all-btn" disabled={disabled} onClick={onAdd}><Plus size={16} aria-hidden/>{t('添加执行对话')}</button>}</div>}
  </div>;
 }
 if(view==='NORMAL')return <div className="mz-tree" style={{'--mz-cols':Math.max(1,members.length)} as CSSProperties}>
  <div className="mz-tree-root">{managerButton()}</div>
  <ol className="mz-tree-children">{members.map(row=><li key={row.threadId}>{memberButton(row)}</li>)}</ol>
 </div>;
 const {placed,rings,orbits}=constellation(members,narrow);
 return <div className="mz-map" data-rings={rings}>
  <svg className="mz-map-lines" viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden>{orbits.map(([rx,ry])=><ellipse key={rx} cx="50" cy="50" rx={rx} ry={ry} className="mz-orbit"/>)}{placed.map(p=><line key={p.row.threadId} x1="50" y1="50" x2={p.x} y2={p.y} data-tier={tierOf(p.row)}/>)}</svg>
  <div className="mz-map-center">{managerButton(true)}</div>
  <ol className="mz-map-nodes">{placed.map(p=><li key={p.row.threadId} style={{left:`${p.x}%`,top:`${p.y}%`}}>{memberButton(p.row)}</li>)}</ol>
 </div>;
}

export function ManagementZones({api=managementZoneApi,watchApi,onOpenWatch}:{api?:ManagementApi;watchApi?:NotificationApi;onOpenWatch:(watch:CodexWatch)=>void}){
 const piAvailable=usePiAvailable();
 const [data,setData]=useState<ManagementSnapshot|null>(null),[selected,setSelected]=useState(''),[error,setError]=useState(''),[busy,setBusy]=useState(false),[loading,setLoading]=useState(true);
 const [editor,setEditor]=useState<Editor|null>(null),[name,setName]=useState(''),[nameTouched,setNameTouched]=useState(false),[choice,setChoice]=useState(''),[query,setQuery]=useState('');
 const [patrolOpen,setPatrolOpen]=useState(false);
 const [showAllMembers,setShowAllMembers]=useState(false);
 const [reportMode,setReportMode]=useState<'OFF'|'IMPORTANT'|'ALL'>('IMPORTANT');
 const [pending,setPending]=useState<ManagementChange|null>(savedPending),[notice,setNotice]=useState(''),[changed,setChanged]=useState(''),[focus,setFocus]=useState<Focus|null>(null);
 const [refreshing,setRefreshing]=useState(false),[readFailures,setReadFailures]=useState(0),[opening,setOpening]=useState(''),[openError,setOpenError]=useState('');
 const openLock=useRef(false),changeLock=useRef(false),refreshLock=useRef(false);
 const epoch=useRef(0),alive=useRef(true),narrow=useNarrow(),[view,setViewState]=useState<ZoneView>(initialView);
 const setView=(next:ZoneView)=>{setViewState(next);try{localStorage.setItem(VIEW_KEY,next);}catch{/* Keeps working for this page. */}};
 const [scope,setScopeState]=useState<Scope>(initialScope),overview=scope==='ALL';
 const setScope=(next:Scope)=>{setScopeState(next);setFocus(null);setOpenError('');try{localStorage.setItem(SCOPE_KEY,next);}catch{/* Keeps working for this page. */}};
 const read=useCallback(async(preferred?:string,refreshTitles=false)=>{const version=++epoch.current;try{const view=await api.read(refreshTitles);if(alive.current&&version===epoch.current){setReadFailures(0);setData(piAvailable?view:{...view,candidates:view.candidates.filter(r=>r.provider!=='PI'),zones:view.zones.map(z=>({...z,members:z.members.filter(m=>!m.threadId.startsWith('pi:'))})),legacyAssignments:view.legacyAssignments.filter(l=>!l.threadId.startsWith('pi:'))});setSelected(old=>view.zones.some(z=>z.id===preferred)?preferred!:view.zones.some(z=>z.id===old)?old:view.zones[0]?.id??'');}}catch(error){if(alive.current&&version===epoch.current)setReadFailures(n=>n+1);throw error;}finally{if(alive.current&&version===epoch.current)setLoading(false);}},[api,piAvailable]);
 useEffect(()=>{
  alive.current=true;if(savedPending())setError(errorLabel('UNCONFIRMED'));
  let disposed=false,reading=false,refreshOnSettle=false;
  const refresh=(wake=false)=>{
   if(disposed||document.hidden||refreshLock.current||changeLock.current)return;
   if(reading){refreshOnSettle ||= wake;return;}
   reading=true;
   void read().catch(()=>{}).finally(()=>{
    reading=false;
    if(refreshOnSettle){refreshOnSettle=false;refresh();}
   });
  };
  const wake=()=>refresh(true);
  refresh();const timer=setInterval(refresh,5000);
  window.addEventListener('focus',wake);window.addEventListener('online',wake);window.addEventListener('pageshow',wake);document.addEventListener('visibilitychange',wake);
  return()=>{disposed=true;alive.current=false;epoch.current++;clearInterval(timer);window.removeEventListener('focus',wake);window.removeEventListener('online',wake);window.removeEventListener('pageshow',wake);document.removeEventListener('visibilitychange',wake);};
 },[read]);
 useEffect(()=>{if(!changed)return;const timer=setTimeout(()=>setChanged(''),1600);return()=>clearTimeout(timer);},[changed]);
 useEffect(()=>{if(!notice)return;const timer=setTimeout(()=>setNotice(''),4000);return()=>clearTimeout(timer);},[notice]);
 // A single missed read changes nothing on screen; what was read stays, and running claims expire on their own clock.
 const offline=readFailures>1||readFailures>0&&!data;
 useEffect(()=>{if(!error||pending||editor)return;const timer=setTimeout(()=>setError(''),8000);return()=>clearTimeout(timer);},[error,pending,editor]);
 // An unconfirmed change is checked again by itself with the same request ID; the button stays as a fallback.
 const rechecks=useRef(0);
 useEffect(()=>{if(!pending){rechecks.current=0;return;}if(busy||rechecks.current>=3)return;const timer=setTimeout(()=>{rechecks.current+=1;void apply(pending);},2000*2**rechecks.current);return()=>clearTimeout(timer);},[pending,busy]);
 const now=useObservationClock();
 const zone=data?.zones.find(z=>z.id===selected);
 const runningByZone=new Map(data?.zones.map(z=>[z.id,runningMembers(z,now)] as const));
 const staleCount=zone?.members.filter(({conversation})=>awaitingObservation(conversation,now)).length??0;
 const allResolvedMembers=zone?.members.filter(m=>Boolean(m.conversation))??[];
 const visibleMembers=showAllMembers?allResolvedMembers:(zone?runningByZone.get(zone.id)??[]:[]);
 const graphZone=zone?{...zone,manager:zone.manager&&awaitingObservation(zone.manager,now)?{...zone.manager,state:'UNKNOWN'}:zone.manager,members:visibleMembers}:undefined;
 const membership=useMemo(()=>new Map(data?.zones.flatMap(z=>z.members.map(m=>[m.threadId,z] as const))??[]),[data]);
 const managers=useMemo(()=>new Set(data?.zones.flatMap(z=>z.managerId?[z.managerId]:[])??[]),[data]);
 const focusZone=focus?data?.zones.find(z=>z.id===focus.zoneId):undefined;
 const focused=focus&&focusZone?(focus.role==='MANAGER'?(overview?focusZone.manager:graphZone?.manager):(overview||showAllMembers?focusZone.members:runningByZone.get(focusZone.id)??[]).find(m=>m.threadId===focus.threadId)?.conversation)??null:null;
 const zonesBar=useRef<HTMLDivElement>(null);
 const inspectorOpener=useRef<HTMLElement|null>(null),editorOpener=useRef<HTMLElement|null>(null),inspectorClose=useRef<HTMLButtonElement>(null);
 const closeInspector=()=>{setFocus(null);setOpenError('');inspectorOpener.current?.focus({preventScroll:true});};
 const focusedId=focused?.threadId;
 useEffect(()=>{if(narrow&&focusedId)inspectorClose.current?.focus({preventScroll:true});},[narrow,focusedId]);
 useEffect(()=>{if(focus&&(!focused||!overview&&focus.zoneId!==selected)){setFocus(null);if(!inspectorOpener.current?.isConnected)zonesBar.current?.querySelector<HTMLElement>('[aria-pressed=true]')?.focus({preventScroll:true});}},[focus,focused,selected,overview]);
 const locked=busy||Boolean(pending);
 useBackLayer(Boolean(focused&&narrow),closeInspector);
 useBackLayer(Boolean(editor),()=>{if(!locked)setEditor(null);});
 function edit(next:Editor){editorOpener.current=document.activeElement instanceof HTMLElement?document.activeElement:null;setEditor(next);setName(next.zone?.name??'');setNameTouched(Boolean(next.zone));setChoice(next.kind==='REPORTING'?(next.zone?.reporting?.targetZoneId??''):(next.target??next.adopt?.managerId??''));setReportMode(next.zone?.reporting?.mode==='OFF'||!next.zone?.reporting?'IMPORTANT':next.zone.reporting.mode);setQuery('');setError('');setNotice('');if(!refreshLock.current&&(next.kind==='APPOINT'||next.kind==='CREATE'))void read(undefined,true).catch(()=>{});}
 async function apply(input:ManagementChange){
  if(changeLock.current)return;
  changeLock.current=true;setBusy(true);setError('');setPending(input);savePending(input);
  try{
   const receipt=await api.change(input);
   const target=typeof receipt==='object'&&receipt&&'zoneId' in receipt&&typeof receipt.zoneId==='string'?receipt.zoneId:input.zoneId;
   setPending(null);savePending(null);setEditor(null);setFocus(null);setNotice(t(doneText[input.action]));setChanged(target??'');
   await read(['CREATE','ADOPT','MOVE'].includes(input.action)?target:undefined,true).catch(()=>setError(t('分工已保存，暂时无法刷新列表，请重试。')));
  }
  catch(e){
   const denied=rejected.has(String(e).match(/\bMANAGEMENT_[A-Z_]+\b/)?.[0]??'');
   setError(errorLabel(e,!denied));
   if(denied){setPending(null);savePending(null);setEditor(null);await read().catch(()=>{});}
  }
  finally{changeLock.current=false;setBusy(false);}
 }
 async function submit(event:FormEvent){
  event.preventDefault();if(!editor||locked)return;
  const input:ManagementChange={requestId:crypto.randomUUID(),action:editor.kind};
  if(editor.zone){input.zoneId=editor.zone.id;input.revision=editor.zone.revision;}
  if(['CREATE','RENAME','ADOPT'].includes(editor.kind))input.name=name.trim();
  if(['CREATE','APPOINT'].includes(editor.kind))input.managerId=choice;
  if(editor.kind==='REPORTING'){input.reportMode=reportMode;if(reportMode!=='OFF')input.reportTargetZoneId=choice;}
  if(editor.kind==='ADOPT'){input.managerId=editor.adopt!.managerId;input.threadIds=editor.adopt!.threadIds;}
  if(editor.kind==='ADD'){
   const row=data?.candidates.find(c=>c.threadId===choice);if(!row)return;
   if(!row.watchEnabled&&watchApi){setBusy(true);try{await watchApi.enable(row.threadId);await read();const watches=await watchApi.watches();const actual=watches.find(w=>w.threadId===row.threadId);if(!actual)throw Error('MANAGEMENT_ENABLE_WATCH_FIRST');input.generation=actual.generation;}catch(e){setBusy(false);setError(errorLabel(e,false));return;}}
   input.threadId=row.threadId;input.generation??=row.generation;
  }
  if(editor.source){input.threadId=editor.source.threadId;input.generation=editor.source.generation;}
  if(editor.kind==='MOVE'){
   const target=data?.zones.find(z=>z.id===choice);if(!target||!editor.zone)return;
   input.zoneId=target.id;input.revision=target.revision;input.fromZoneId=editor.zone.id;input.fromRevision=editor.zone.revision;
  }
  await apply(input);
 }
 async function open(row:ManagedConversation){
  if(!watchApi||openLock.current)return;openLock.current=true;setOpening(row.threadId);setOpenError('');
  try{let watches=await watchApi.watches();let watch=watches.find(w=>w.threadId===row.threadId);if(!watch){await watchApi.enable(row.threadId);watches=await watchApi.watches();watch=watches.find(w=>w.threadId===row.threadId);}if(watch)onOpenWatch(watch);else throw Error('MANAGEMENT_CONVERSATION_UNAVAILABLE');}
  catch(e){setOpenError(errorLabel(e,false));}
  finally{openLock.current=false;setOpening('');}
 }
 const pickingManager=editor?.kind==='CREATE'||editor?.kind==='APPOINT';
 const candidates=data?.candidates.filter(row=>(pickingManager?row.provider!=='PI'&&!membership.has(row.threadId)&&row.threadId!==editor?.zone?.managerId:!membership.has(row.threadId)&&!managers.has(row.threadId))&&`${row.label} ${provider(row)} ${row.cwd} ${row.threadId} ${row.localSessionId??""}`.toLocaleLowerCase().includes(query.trim().toLocaleLowerCase()))??[];
 const title=editor?.kind==='REPORTING'?t('向上报告设置'):editor?.kind==='CREATE'?t('新建管理区'):editor?.kind==='APPOINT'?t('更换管理对话'):editor?.kind==='MOVE'?t('转移执行对话'):editor?.kind==='ADD'?t('添加执行对话'):editor?.kind==='ADOPT'?t('接管现有分工'):editor?.kind==='REMOVE'?t('移出管理区'):editor?.kind==='DELETE'?t('删除管理区'):t('重命名管理区');
 const valid=editor&&(editor.kind!=='REPORTING'||reportMode==='OFF'||Boolean(choice)&&canBeWoken(editor.zone?.manager?.provider))&&(['CREATE','APPOINT','ADD','MOVE'].includes(editor.kind)?Boolean(choice):true)&&(!['CREATE','ADOPT','RENAME'].includes(editor.kind)||Boolean(name.trim()));
 const canReport=(z:ManagementZone)=>Boolean(z.reporting?.state==='PAUSED'||(z.reporting?.mode&&z.reporting.mode!=='OFF')||canBeWoken(z.manager?.provider));
 const focusRow=(f:Focus)=>{if(focus?.threadId===f.threadId&&focus.zoneId===f.zoneId){closeInspector();return;}inspectorOpener.current=document.activeElement instanceof HTMLElement?document.activeElement:null;setOpenError('');setFocus(f);};
 const openZone=(z:ManagementZone)=>{setSelected(z.id);setScope('ZONE');};
 const zoneMenu=(z:ManagementZone,inOverview=false)=><Menu label={inOverview?t('{0} 的操作',shortZoneName(z.name)):t('管理区操作')}>{close=><>
    <button type="button" role="menuitem" disabled={locked} onClick={()=>{close();edit({kind:'APPOINT',zone:z});}}><UserRoundCog size={16} aria-hidden/>{z.manager?t('更换管理对话'):t('选择管理对话')}</button>
    {canReport(z)&&<button type="button" role="menuitem" disabled={locked} onClick={()=>{close();edit({kind:'REPORTING',zone:z});}}><ArrowUpRight size={16} aria-hidden/>{t('向上报告')} · {z.reporting?.state==='PAUSED'?t('已暂停'):z.reporting?.mode==='IMPORTANT'?t('只推要事'):z.reporting?.mode==='ALL'?t('全部回合'):t('未开启')}</button>}
    <button type="button" role="menuitem" disabled={locked} onClick={()=>{close();edit({kind:'RENAME',zone:z});}}>{t('重命名')}</button>
    <button type="button" role="menuitem" disabled={busy||refreshing} onClick={()=>{close();void refresh();}}><RefreshCw size={16} aria-hidden/>{t('刷新管理区')}</button>
    {!inOverview&&<button type="button" role="menuitem" disabled={locked} onClick={()=>{close();edit({kind:'CREATE'});}}><Plus size={16} aria-hidden/>{t('新建管理区')}</button>}
    {!inOverview&&zoneFolded.length>0&&<button type="button" role="menuitem" onClick={()=>{close();readings.unfold(...zoneFolded);}}>{t('显示收起的提醒（{0}）',zoneFolded.length)}</button>}
    <hr/>
    <button type="button" role="menuitem" className="mz-danger" disabled={locked} onClick={()=>{close();edit({kind:'DELETE',zone:z});}}>{t('删除管理区')}</button>
   </>}</Menu>;
 const refresh=async()=>{if(refreshLock.current)return;refreshLock.current=true;setRefreshing(true);if(!pending)setError('');setNotice('');try{await read(undefined,true);setNotice(t('已重新读取管理区和对话名称。'));}catch{setError(t('暂时连不上电脑，正在自动重试。'));}finally{refreshLock.current=false;setRefreshing(false);}};
 const pick=(row:ManagedConversation)=>{setChoice(row.threadId);if(editor?.kind==='CREATE'&&!nameTouched)setName(row.label);};

 const readings=useIssueReadings(data?zoneIssues(data.zones,now):[],Boolean(data));
 const zoneOpen=readings.open.filter(issue=>issue.zone.id===zone?.id),zoneFolded=readings.folded.filter(issue=>issue.zone.id===zone?.id);
 const pageMenu=<Menu label={t('更多操作')}>{close=><>
    <button type="button" role="menuitem" onClick={()=>{close();setPatrolOpen(true);}}>{t('自动巡检')}</button>
    <button type="button" role="menuitem" disabled={busy||refreshing} onClick={()=>{close();void refresh();}}><RefreshCw size={16} aria-hidden/>{t('刷新管理区')}</button>
    {readings.folded.length>0&&<button type="button" role="menuitem" onClick={()=>{close();readings.unfold(...readings.folded);}}>{t('显示收起的提醒（{0}）',readings.folded.length)}</button>}
   </>}</Menu>;
 return <section className="management-page" aria-label={t('管理区拓扑')} data-narrow={narrow||undefined}>
  {!overview&&data&&data.zones.length>0&&<>
   <div className="mz-bar">
    <button type="button" className="mz-all" onClick={()=>setScope('ALL')}><ChevronLeft size={17} aria-hidden/>{t('全部管理区')}</button>
    <ManagementZoneTabs containerRef={zonesBar} selected={selected??''} contentKey={data.zones.map(z=>`${z.id}:${z.name}`).join('|')}>{data.zones.map(z=>{const running=runningByZone.get(z.id)?.length??0;return <button type="button" key={z.id} aria-pressed={z.id===selected} disabled={Boolean(pending)&&z.id!==selected} onClick={()=>{if(z.id===selected)return;setSelected(z.id);setFocus(null);setOpenError('');}}>{z.manager&&<Avatar row={z.manager}/>}<span className="mz-zone-name" title={z.name}>{shortZoneName(z.name)}</span>{running>0&&<span className="mz-zone-count" aria-label={t('{0} 条正在执行',running)}>{running}</span>}</button>;})}</ManagementZoneTabs>
    {zone&&zoneMenu(zone)}
   </div>
   {zone&&<div className="mo-tools mz-tools">
    {zone.members.length>0?<div className="mo-chips" role="group" aria-label={t('筛选执行对话')}><button type="button" aria-pressed={!showAllMembers} onClick={()=>setShowAllMembers(false)}>{t('执行中')}<b>{runningByZone.get(zone.id)?.length??0}</b></button><button type="button" aria-pressed={showAllMembers} onClick={()=>setShowAllMembers(true)}>{t('全部')}<b>{zone.members.length}</b></button></div>:<span/>}
    {zoneOpen.length>0?<IssuePill key={zone.id} issues={zoneOpen} onFold={readings.fold} onAppoint={()=>edit({kind:'APPOINT',zone})}/>:staleCount>0?<p className="mz-quiet-note" role="status">{t('{0} 条状态待确认',staleCount)}</p>:<span/>}
    <div className="mo-actions"><div className="mz-view" role="group" aria-label={t('显示方式')}><button type="button" aria-pressed={view==='MAP'} aria-label={t('星图视图')} title={t('星图视图')} onClick={()=>setView('MAP')}><Orbit size={17} aria-hidden/><span>{t('星图')}</span></button><button type="button" aria-pressed={view==='NORMAL'} aria-label={t('普通视图')} title={t('普通视图')} onClick={()=>setView('NORMAL')}><LayoutList size={17} aria-hidden/><span>{t('列表')}</span></button></div>
     {zone.members.length>0&&<button type="button" className="management-primary" aria-label={t('添加执行对话')} disabled={locked} onClick={()=>edit({kind:'ADD',zone})}><Plus size={17} aria-hidden/><span>{t('添加对话')}</span></button>}</div>
   </div>}
  </>}
  {loading&&!data&&<p role="status" className="mz-loading">{t('正在读取分工…')}</p>}
  {offline&&!data&&!loading&&<div className="management-empty" role="status"><p>{t('暂时连不上电脑，正在自动重试。')}</p><button type="button" disabled={refreshing} onClick={()=>void refresh()}>{t('重新读取')}</button></div>}
  <div className="mz-toasts">
   {refreshing&&<p className="mz-toast" role="status">{t('正在刷新对话名称…')}</p>}
   {offline&&data&&!refreshing&&<p className="mz-toast" role="status">{t('暂时连不上电脑，正在自动重试。')}</p>}
   {notice&&<p className="mz-toast" role="status"><Check size={16} aria-hidden/>{notice}</p>}
   {error&&!editor&&<div className="mz-toast" role="alert"><span>{error}</span>{pending?<button type="button" disabled={busy} onClick={()=>void apply(pending)}>{t('检查并完成这次操作')}</button>:<button type="button" className="mz-toast-close" aria-label={t('关闭提示')} onClick={()=>setError('')}><X size={16} aria-hidden/></button>}</div>}
  </div>

  {(overview?data&&data.zones.length>0:zone&&graphZone)&&<div className="mz-stage" data-overview={overview||undefined} data-inspecting={Boolean(focused)||undefined} onKeyDown={e=>{if(overview&&focused&&e.key==='Escape')closeInspector();}}>
   {overview?<ManagementOverview changed={changed} data={data!} now={now} locked={locked} selectedThread={focused?.threadId} canDrag={!narrow} narrow={narrow} menu={z=>zoneMenu(z,true)} pageMenu={pageMenu} issues={readings.open} onFoldIssue={readings.fold} onOpenZone={openZone} onFocus={(z,row,role)=>focusRow({zoneId:z.id,threadId:row.threadId,role})} onAdd={z=>edit({kind:'ADD',zone:z})} onCreate={()=>edit({kind:'CREATE'})} onAppoint={z=>edit({kind:'APPOINT',zone:z})} onReport={z=>edit({kind:'REPORTING',zone:z})} onMove={(row,from,to)=>edit({kind:'MOVE',zone:from,source:row,target:to.id})}/>:zone&&graphZone&&<Graph zone={graphZone} checking={staleCount>0} view={view} narrow={narrow} focus={focus} disabled={locked} showAll={showAllMembers} totalMembers={allResolvedMembers.length} onToggleAll={()=>setShowAllMembers(v=>!v)} onFocus={focusRow} onAdd={()=>edit({kind:'ADD',zone})}/>}
   {focused&&focus&&focusZone&&<aside className="mz-inspector" aria-label={t('对话详情')} onKeyDown={e=>{if(e.key==='Escape'){e.stopPropagation();closeInspector();}}}>
    <div className="mz-inspector-head"><Avatar row={focused}/><div><small>{focus.role==='MANAGER'?t('管理对话'):t('执行对话')} · {provider(focused)}</small><h3>{focused.label}</h3><Status row={focused}/></div><button ref={inspectorClose} type="button" className="management-icon" aria-label={t('关闭详情')} onClick={closeInspector}><X size={18} aria-hidden/></button></div>
    {focused.cwd&&<p className="mz-inspector-meta">{t('项目')} · {folder(focused.cwd)}</p>}
    {focused.checkedAt>0&&<p className="mz-inspector-meta">{t('最近同步')} · {relativeCheckedAt(focused.checkedAt,now)}</p>}
    <div className="mz-inspector-actions">
     {watchApi&&<button type="button" className="management-primary" disabled={Boolean(opening)} onClick={()=>void open(focused)}><ExternalLink size={16} aria-hidden/>{t(opening===focused.threadId?'正在打开对话…':'打开对话')}</button>}
     {focus.role==='MANAGER'?<button type="button" disabled={locked} onClick={()=>edit({kind:'APPOINT',zone:focusZone})}><UserRoundCog size={16} aria-hidden/>{t('更换管理对话')}</button>:<>
      <button type="button" disabled={locked||data!.zones.length<2} title={data!.zones.length<2?t('还没有其他管理区'):undefined} onClick={()=>edit({kind:'MOVE',zone:focusZone,source:focused})}><ArrowRightLeft size={16} aria-hidden/>{t('转移')}</button>
      <button type="button" className="mz-quiet" disabled={locked} onClick={()=>edit({kind:'REMOVE',zone:focusZone,source:focused})}>{t('移出')}</button></>}
    </div>
    {openError&&<p className="management-error" role="alert">{openError}</p>}
    {focus.role==='MANAGER'&&<p className="mz-inspector-note">{t('分工不改变原对话权限。管理对话仍须能使用 Starling MCP；通知插件与 MCP 工具是两条独立连接。')}</p>}
   </aside>}
   {focused&&narrow&&<div className="mz-sheet-backdrop" aria-hidden onClick={closeInspector}/>}
  </div>}

  {!loading&&data&&!data.zones.length&&<div className="management-empty"><SetupTeamMap manager={null} members={[]} emptyManager={t('管理对话')}/><h2>{t('搭你的第一支团队')}</h2><p>{t('你只跟管理对话说目标，它去拆活、派活和验收。')}</p><div>{isTauri()&&<button type="button" className="management-primary" onClick={()=>window.dispatchEvent(new Event(OPEN_SETUP_EVENT))}>{t('跟着引导搭')}</button>}<button type="button" className={isTauri()?undefined:'management-primary'} disabled={locked} onClick={()=>edit({kind:'CREATE'})}><Plus size={16} aria-hidden/>{t('新建管理区')}</button></div></div>}

  <Dialog.Root open={patrolOpen} onOpenChange={setPatrolOpen}><Dialog.Portal><Dialog.Overlay className="mz-overlay"/><Dialog.Content className="mz-dialog mz-patrol" aria-describedby={undefined}><div className="management-editor-title"><Dialog.Title asChild><h2>{t('自动巡检')}</h2></Dialog.Title><Dialog.Close asChild><button type="button" className="management-icon" aria-label={t('关闭')}><X size={18}/></button></Dialog.Close></div><PatrolSettings/></Dialog.Content></Dialog.Portal></Dialog.Root>

  <Dialog.Root open={Boolean(editor)} onOpenChange={value=>{if(!value&&!locked)setEditor(null);}}>
   <Dialog.Portal><Dialog.Overlay className="mz-overlay"/><Dialog.Content className="mz-dialog" aria-describedby={undefined} onCloseAutoFocus={event=>{const opener=editorOpener.current;const target=opener?.isConnected?opener:zonesBar.current?.querySelector<HTMLButtonElement>('[aria-pressed=true]');if(target){event.preventDefault();target.focus({preventScroll:true});}}} onPointerDownOutside={e=>{if(locked)e.preventDefault();}} onEscapeKeyDown={e=>{if(locked)e.preventDefault();}}>
    {editor&&<form className="management-editor" onSubmit={e=>void submit(e)} aria-label={title} aria-busy={busy}>
     <div className="management-editor-title"><Dialog.Title asChild><h2>{title}</h2></Dialog.Title><button type="button" className="management-icon" disabled={locked} aria-label={t('关闭')} onClick={()=>setEditor(null)}><X size={18}/></button></div>
     {editor.kind==='REPORTING'&&<div className="mz-report-fields">
      <p>{t('跟随管理区的当前负责人，换对话后不用重新订阅。除 Claude Code 外的负责人都能自动报告；Claude 负责人会暂停此规则。')}</p>
      <label className="management-field">{t('报告方式')}<select value={reportMode} disabled={locked} onChange={e=>setReportMode(e.target.value as typeof reportMode)}><option value="IMPORTANT">{t('只推要事（推荐）')}</option><option value="ALL">{t('每轮完成都报告')}</option><option value="OFF">{t('关闭向上报告')}</option></select></label>
      <label className="management-field">{t('接收管理区')}<select value={choice} disabled={locked||reportMode==='OFF'} onChange={e=>setChoice(e.target.value)}><option value="">{t('选择接收管理区')}</option>{data?.zones.filter(z=>z.id!==editor.zone?.id).map(z=><option key={z.id} value={z.id}>{z.name} · {z.manager?.label??t('还没有管理对话')}</option>)}</select></label>
      <p>{t('提问、失败和不确定状态仍会通知。普通完成回合按空行/消息分段识别：任一段段首以【找总管理】开头时向上报告（成员要事通知支持段首【交付】【待审】【卡住】【找总管理】，另兼容【阻塞】【停…】）；正文中间引用不算，不转发回复正文，同一回合只通知一次。')}</p>
      <p>{t('关闭只停止自动报告；直接消息仍可排队发送。已尝试或送达不明的通知保留原回执，不会重发。')}</p>
     </div>}
     {editor.source&&<div className="mz-editor-source"><Avatar row={editor.source}/><span><strong>{editor.source.label}</strong><small>{t('当前在')} {editor.zone?.name}</small></span></div>}
     {(pickingManager||editor.kind==='ADD')&&<><label className="management-search"><Search size={17} aria-hidden/><input type="search" value={query} disabled={locked} onChange={e=>setQuery(e.target.value)} placeholder={t('搜索对话或项目')} aria-label={t('搜索对话或项目')}/></label><div className="management-picker" role="radiogroup" aria-label={pickingManager?t('选择管理对话'):t('选择执行对话')}>{candidates.map(row=><button key={row.threadId} type="button" role="radio" aria-checked={choice===row.threadId} disabled={locked} onClick={()=>pick(row)}><Avatar row={row}/><span><strong>{row.label}</strong><small>{provider(row)} · {folder(row.cwd)}{!row.watchEnabled?` · ${t('将自动开启监听')}`:''}</small></span>{choice===row.threadId&&<Check size={18} aria-hidden/>}</button>)}{!candidates.length&&<p className="mz-picker-empty">{query.trim()?t('没有匹配的对话，换个关键词试试。'):t('还没有可选对话。先在 Codex、Claude Code 或 Antigravity 里打开要管理的对话，它会出现在这里。')}</p>}</div></>}
     {(['CREATE','RENAME'].includes(editor.kind)||(editor.kind==='ADOPT'&&!editor.zone))&&<label className="management-field">{t('管理区名称')}<input autoFocus={editor.kind!=='CREATE'} maxLength={80} value={name} disabled={locked} onChange={e=>{setName(e.target.value);setNameTouched(true);}} placeholder={t('例如：游戏开发、美术制作')}/></label>}
     {editor.kind==='ADOPT'&&<label className="management-field">{t('选择管理区')}<select aria-label={t('选择管理区')} disabled={locked} value={editor.zone?.id??''} onChange={e=>{const target=data?.zones.find(z=>z.id===e.target.value);setEditor({...editor,zone:target});setName(target?.name??data?.candidates.find(c=>c.threadId===editor.adopt?.managerId)?.label??t('管理区'));}}><option value="">{t('新建管理区')}</option>{data?.zones.filter(z=>z.managerId===editor.adopt?.managerId).map(z=><option key={z.id} value={z.id}>{z.name}</option>)}</select></label>}
     {editor.kind==='MOVE'&&<div className="mz-targets" role="radiogroup" aria-label={t('转移到')}>{data?.zones.filter(z=>z.id!==editor.zone?.id).map(z=><button type="button" role="radio" key={z.id} aria-checked={choice===z.id} disabled={locked} onClick={()=>setChoice(z.id)}>{z.manager?<Avatar row={z.manager}/>:<span className="v6-avatar v6-avatar-empty" aria-hidden/>}<span><strong>{z.name}</strong><small>{z.manager?`${t('管理')} · ${z.manager.label}`:t('还没有管理对话')} · {t('{0} 条执行对话',z.members.length)}</small></span>{choice===z.id&&<Check size={18} aria-hidden/>}</button>)}</div>}
     <p className="mz-editor-note">{editor.kind==='MOVE'?t('一次完成转移，不会先移出再加入。当前任务继续运行，后续提问和结果交给目标管理区，无需重新订阅。'):editor.kind==='APPOINT'?t('原任务和权限保留。尚未发送的通知交给新管理对话；送达未确认的通知先核对，不会重复发送。'):editor.kind==='ADOPT'?`${(editor.zone?t('将这些执行对话并入所选管理区，保留原身份和进度，不会重发任务。'):t('将现有订阅整理为一个管理区，执行对话保留原身份和进度，不会重发任务。'))} ${editor.adopt?.threadIds.length} ${t('条执行对话')}`:editor.kind==='REMOVE'?t('只移除管理归属，不停止任务、不删除原对话。'):editor.kind==='DELETE'?t('删除管理区并移出全部执行对话，取消本区通知订阅。原对话和正在运行的任务保留。'):editor.kind==='CREATE'?t('管理对话负责接收本区执行对话的提问和结果。任命不会扩大它的权限。'):editor.kind==='ADD'?t('加入后，这条对话的提问和结果交给本区管理对话。'):''}</p>
     {error&&<div className="management-error" role="alert"><p>{error}</p>{pending&&<button type="button" className="management-primary" disabled={busy} onClick={()=>void apply(pending)}>{t('检查并完成这次操作')}</button>}</div>}
     <footer><button type="button" disabled={locked} onClick={()=>setEditor(null)}>{t('取消')}</button><button type="submit" className={editor.kind==='DELETE'||editor.kind==='REMOVE'?'management-primary mz-confirm-danger':'management-primary'} disabled={!valid||locked}>{busy?t('正在处理…'):editor.kind==='REPORTING'?t('保存报告设置'):editor.kind==='CREATE'?t('创建管理区'):editor.kind==='APPOINT'?t('确认更换'):editor.kind==='MOVE'?t('确认转移'):editor.kind==='ADD'?t('加入管理区'):editor.kind==='DELETE'?t('删除管理区'):t('确认')}</button></footer>
    </form>}
   </Dialog.Content></Dialog.Portal>
  </Dialog.Root>
 </section>;
}
