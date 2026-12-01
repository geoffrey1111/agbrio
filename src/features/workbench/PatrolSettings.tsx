import {useEffect,useRef,useState} from 'react';
import {invoke,isTauri} from '@tauri-apps/api/core';
import {liveRequest} from '../../mobile/api';
import {managementZoneApi,type ManagementSnapshot} from './managementZoneApi';
import {t} from '../../i18n';
import '../../styles/patrol-settings.css';
export type PatrolConfig={rootThreadId:string;rootZoneId?:string;zoneIds:string[];intervalMinutes:number;quietMinutes:number;blockedAlertMinutes?:number};
export type PatrolBlocker={threadId:string;label:string;kind:string;identity:string;summary:string};
export type PatrolView={revision:number;enabled:boolean;blockers?:PatrolBlocker[];undeliveredQuestions?:{noticeId:string;threadId:string;receiverId:string;requestId:string;summary?:string;status:string}[];wakeInstruction?:string;actualState:'OFF'|'ON'|'PAUSED';pauseReason?:string|null;resolvedRootThreadId?:string|null;config:PatrolConfig|null;nextCheckAt?:number|null;state:{lastCheckAt:number;wake?:{id:string;status:string}|null};recentChecks:{at:number;decision:string;errorCode?:string|null;zones?:{observation?:string;zones?:{id:string;states:Record<string,number>}[]}}[];alerts:{at:number;line:string}[];lastChange?:{requestId:string}|null};
export type PatrolChange={requestId:string;revision:number;enabled:boolean;config:PatrolConfig|null};
export type PatrolApi={read:()=>Promise<PatrolView>;save:(input:PatrolChange)=>Promise<PatrolView>;zones:()=>Promise<ManagementSnapshot>};
export const patrolApi:PatrolApi={read:()=>isTauri()?invoke('patrol_status'):liveRequest('/patrol'),save:input=>isTauri()?invoke('patrol_change',{input}):liveRequest('/patrol',{method:'POST',body:JSON.stringify(input)}),zones:()=>managementZoneApi.read()};
const blockerKind=(kind:string)=>t(({QUESTION:'提问卡',PERMISSION:'权限请求',UNKNOWN_RECEIPT:'未确认回执',OWNER_REQUEST:'待答请求',STATE:'其它待核对状态',UNDELIVERED_QUESTION:'未送达给管理的提问'} as Record<string,string>)[kind]??kind);
const date=(at?:number|null)=>at?new Date(at).toLocaleString():t('尚无记录');
export function patrolReason(code?:string|null){const labels:Record<string,string>={PATROL_CODEX_MANAGER_REQUIRED:'负责人不是 Codex 或 Antigravity，巡检已暂停；不会向 Claude 发指令。',PATROL_HANDOVER_EXISTING_WAKE:'负责人已换任，原唤醒回执仍保留；不会转发或重复唤醒。',PATROL_EXISTING_WAKE_REQUIRES_ORIGINAL_CONFIG:'原唤醒尚在核对，本次不能更改巡检范围或接收者；仍可关闭巡检。',PATROL_STATE_CHANGED:'状态已有变化，请刷新后核对再保存。',PATROL_BUSY:'巡检正在核对，请稍后刷新。',PATROL_ROOT_NOT_ZONE_MANAGER:'原接收对话已不是管理区负责人，请核对接收管理区。',PATROL_ZONE_NOT_FOUND:'原管理区已不存在，请核对巡检范围。',QUIET_THRESHOLD:'尚未达到安静时间',HOURLY_LIMIT:'已达到每小时 2 次的上限',SAME_IDLE_EPISODE:'同一段空闲已处理，不重复唤醒',PENDING_REQUEST_OR_RECEIPT:'有待答问题或未确认回执，暂不唤醒'};return code?t(labels[code]??labels[Object.keys(labels).find(key=>code.includes(key))??'']??'巡检暂不可用，请刷新状态核对。'):'';}
export function PatrolSettings({api=patrolApi}:{api?:PatrolApi}){
 const [view,setView]=useState<PatrolView|null>(null),[draftRevision,setDraftRevision]=useState(0),[zones,setZones]=useState<ManagementSnapshot|null>(null),[enabled,setEnabled]=useState(false),[selected,setSelected]=useState<string[]>([]),[root,setRoot]=useState(''),[interval,setIntervalMinutes]=useState(30),[quiet,setQuiet]=useState(10),[blockedAlert,setBlockedAlert]=useState(30),[busy,setBusy]=useState(false),[error,setError]=useState(''),[notice,setNotice]=useState(''),[uncertain,setUncertain]=useState(false);
 const lock=useRef(false),alive=useRef(true);
 async function load(){const [v,z]=await Promise.all([api.read(),api.zones()]);if(!alive.current)return;setView(v);setDraftRevision(v.revision);setZones(z);setEnabled(v.enabled);setSelected(v.config?.zoneIds??[]);setRoot(v.config?.rootZoneId??z.zones.find(row=>row.managerId===v.config?.rootThreadId)?.id??'');setIntervalMinutes(v.config?.intervalMinutes??30);setQuiet(v.config?.quietMinutes??10);setBlockedAlert(v.config?.blockedAlertMinutes??30);setUncertain(false);}
 useEffect(()=>{alive.current=true;void load().catch(()=>{if(alive.current)setError(t('无法读取巡检状态，请刷新；尚未修改配置。'));});return()=>{alive.current=false;};},[api]);
 async function refresh(){if(lock.current)return;lock.current=true;setBusy(true);setError('');try{await load();}catch{setError(t('无法读取巡检状态，请刷新；尚未修改配置。'));}finally{lock.current=false;setBusy(false);}}
 useEffect(()=>{let disposed=false;const poll=()=>{if(disposed||document.hidden||lock.current)return;void Promise.all([api.read(),api.zones()]).then(([v,z])=>{if(!disposed&&!lock.current){setView(v);setZones(z);}},()=>{if(!disposed)setError(t('状态更新失败，请刷新核对；显示的是上次读取的状态。'));});};const timer=setInterval(poll,15000);window.addEventListener('focus',poll);window.addEventListener('online',poll);return()=>{disposed=true;clearInterval(timer);window.removeEventListener('focus',poll);window.removeEventListener('online',poll);};},[api]);
 const target=zones?.zones.find(z=>z.id===root),manager=target?.manager;
 const valid=!enabled||(selected.length>0&&selected.length<=8&&selected.includes(root)&&(manager?.provider==='CODEX'||manager?.provider==='ANTIGRAVITY')&&interval>=1&&interval<=1440&&quiet>=1&&quiet<=1440&&blockedAlert>=1&&blockedAlert<=1440);
 async function save(){if(lock.current||!view||uncertain||!valid)return;lock.current=true;setBusy(true);setError('');setNotice('');
  // Turning off preserves the original scope, wake and counters, even after handover.
  const config=enabled?{rootThreadId:manager!.threadId,rootZoneId:root,zoneIds:selected,intervalMinutes:interval,quietMinutes:quiet,blockedAlertMinutes:blockedAlert}:null;
  const input:PatrolChange={requestId:crypto.randomUUID(),revision:draftRevision,enabled,config};
  try{const v=await api.save(input);if(alive.current){setView(v);setDraftRevision(v.revision);setNotice(t('巡检设置已保存'));}}
  catch(reason){if(alive.current){setUncertain(true);setError(patrolReason(String(reason))||t('保存结果未确认，请刷新状态核实；不会自动重试。'));}}
  finally{lock.current=false;if(alive.current)setBusy(false);}
 }
 const resolved=zones?.zones.flatMap(z=>z.manager?[z.manager]:[]).find(m=>m.threadId===view?.resolvedRootThreadId);
 return <section className="patrol-settings" aria-label={t('自动巡检')}>
  <p>{t('管理区都空闲后，提醒 Codex 或 Antigravity 负责人检查可推进的任务。由电脑后台执行，手机关闭后仍生效。')}</p>
  <div className="patrol-actions"><button type="button" disabled={busy} onClick={()=>void refresh()}>{t('刷新巡检状态')}</button>{view&&<strong role="status">{t(view.actualState==='OFF'?'巡检已关闭':view.actualState==='PAUSED'?'巡检已暂停':'巡检已开启')}</strong>}</div>
  {error&&<p role="alert">{error}</p>}{notice&&<p role="status">{notice}</p>}
  {view&&zones&&<><dl className="patrol-status"><dt>{t('当前接收者')}</dt><dd>{resolved?.label??t('暂不可用')}</dd><dt>{t('上次检查')}</dt><dd>{date(view.state.lastCheckAt)}</dd><dt>{t('下次检查')}</dt><dd>{view.enabled?date(view.nextCheckAt):t('关闭期间不检查')}</dd><dt>{t('最近判断')}</dt><dd>{view.recentChecks[0]?.zones?.observation==='FRESH_BUSY'||view.recentChecks[0]?.zones?.zones?.some(z=>(z.states.RUNNING??0)>0)?t('有对话正在执行，本次不唤醒'):view.recentChecks[0]?.decision??t('尚无记录')}{view.recentChecks[0]?.errorCode?` · ${patrolReason(view.recentChecks[0].errorCode)}`:''}</dd>{view.state.wake&&<><dt>{t('原唤醒回执')}</dt><dd>{view.state.wake.status} · {view.state.wake.id}</dd></>}</dl>
   {view.pauseReason&&<p role="status">{patrolReason(view.pauseReason)}</p>}
   {!!view.blockers?.some(b=>b.kind!=='UNDELIVERED_QUESTION')&&<section aria-label={t('当前挡住项')}><h3>{t('当前挡住项')}</h3><ul>{view.blockers.filter(b=>b.kind!=='UNDELIVERED_QUESTION').map(b=><li key={`${b.threadId}-${b.kind}-${b.identity}`}><strong>{b.label}</strong> · {blockerKind(b.kind)}<p>{b.threadId} · {b.identity}</p><p>{b.summary}</p></li>)}</ul></section>}
   {!!view.undeliveredQuestions?.length&&<section aria-label={t('未送达给管理的提问')}><h3>{t('未送达给管理的提问')}</h3><ul>{view.undeliveredQuestions.map(q=><li key={q.noticeId}><strong>{q.threadId} → {q.receiverId}</strong><p>{q.requestId} · {q.status}</p><p>{q.summary??t('请在原对话核对')}</p></li>)}</ul></section>}
   <form onSubmit={e=>{e.preventDefault();void save();}}><fieldset disabled={busy||uncertain}><label className="patrol-switch"><input type="checkbox" checked={enabled} onChange={e=>setEnabled(e.target.checked)}/>{t('开启自动巡检')}</label>
   <fieldset disabled={!enabled}><legend>{t('巡检范围')}</legend><p>{t('所选管理区联合检查，最多 8 个；包含负责人和执行对话。')}</p>{zones.zones.map(z=><label key={z.id} className="patrol-switch"><input type="checkbox" checked={selected.includes(z.id)} onChange={e=>setSelected(old=>e.target.checked?[...old,z.id]:old.filter(id=>id!==z.id))}/><span>{z.name}<small>{z.manager?.label??t('还没有管理对话')}</small></span></label>)}
   {selected.filter(id=>!zones.zones.some(z=>z.id===id)).map(id=><label key={id} className="patrol-switch"><input type="checkbox" checked onChange={()=>setSelected(old=>old.filter(v=>v!==id))}/>{t('已删除的管理区')} · {id}</label>)}
   <label className="patrol-field">{t('唤醒哪个管理区的负责人')}<select value={root} onChange={e=>{const id=e.target.value;setRoot(id);if(id)setSelected(old=>old.includes(id)?old:[...old,id]);}}><option value="">{t('选择管理区')}</option>{root&&!zones.zones.some(z=>z.id===root)&&<option value={root} disabled>{t('已删除的管理区')} · {root}</option>}{zones.zones.map(z=><option key={z.id} value={z.id} disabled={z.manager?.provider!=='CODEX'&&z.manager?.provider!=='ANTIGRAVITY'}>{z.name} · {z.manager?.label??t('还没有管理对话')}{z.manager&&z.manager.provider!=='CODEX'&&z.manager.provider!=='ANTIGRAVITY'?` · ${t('巡检只可唤醒 Codex 或 Antigravity')}`:''}</option>)}</select></label>
   {manager&&<p>{t('当前负责人')}：{manager.label} · {manager.provider}</p>}{manager?.provider!=='CODEX'&&manager?.provider!=='ANTIGRAVITY'&&root&&<p>{t('巡检只可唤醒 Codex 或 Antigravity；换任为 Claude 时会暂停。')}</p>}
   <p>{t('选择接收管理区时，会将其加入巡检范围。')}</p><p>{t('跟随管理区负责人换任。原在途或未确认回执保留，不迁移、不重发。')}</p>
   <details><summary>{t('检查间隔与安静期')}</summary><label className="patrol-field">{t('检查间隔（分钟）')}<input type="number" min="1" max="1440" required value={interval} onChange={e=>setIntervalMinutes(Number(e.target.value))}/></label><label className="patrol-field">{t('安静时间（分钟）')}<input type="number" min="1" max="1440" required value={quiet} onChange={e=>setQuiet(Number(e.target.value))}/></label><label className="patrol-field">{t('被挡多久后提醒（分钟）')}<input type="number" min="1" max="1440" required value={blockedAlert} onChange={e=>setBlockedAlert(Number(e.target.value))}/></label></details><p>{t('Root 自己待答时只提醒你；成员线待答时可唤醒 Root 处理。空闲的 active Goal 不算待答。')}</p></fieldset>
   <p>{t('每段空闲最多唤醒一次，每小时最多 2 次；30 分钟后复查。停止标记只提醒一次。不调用 Claude API。')}</p>
   {view.wakeInstruction&&<details><summary>{t('唤醒指令（固定）')}</summary><p>{view.wakeInstruction}</p></details>}
   <footer><button type="submit" disabled={!valid||busy||uncertain}>{t(busy?'正在保存…':'保存巡检设置')}</button></footer></fieldset></form>
   {view.alerts.length>0&&<details><summary>{t('最近巡检提醒')}</summary>{view.alerts.map((a,i)=><p key={`${a.at}-${i}`}>{date(a.at)} · {a.line}</p>)}</details>}
  </>}
 </section>;
}
