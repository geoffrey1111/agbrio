import {useEffect,useState} from 'react';
import {invoke} from '@tauri-apps/api/core';
import {t,useLanguage} from '../../i18n';
import {AgentState,AgentSwitch} from './AgentPage';
export type QueuedMessagesMode='queue'|'send-immediately';
export type PermissionView={defaultMode:'ASK'|'FULL_ACCESS';runningMode:'ASK'|'FULL_ACCESS'|null;pendingNextLaunch:boolean;queuedMessages?:QueuedMessagesMode};
export type PermissionApi={read:()=>Promise<PermissionView>;save:(mode:PermissionView['defaultMode'])=>Promise<PermissionView>;saveQueuedMessages?:(mode:QueuedMessagesMode)=>Promise<PermissionView>};
export const antigravityPermissionApi:PermissionApi={read:()=>invoke('antigravity_permissions'),save:mode=>invoke('antigravity_permissions_save',{mode}),saveQueuedMessages:mode=>invoke('antigravity_queued_messages_save',{mode})};
export function AntigravitySettings({api=antigravityPermissionApi}:{api?:PermissionApi}){
 useLanguage();const [view,setView]=useState<PermissionView|null>(null),[mode,setMode]=useState<PermissionView['defaultMode']>('ASK'),[queued,setQueued]=useState<QueuedMessagesMode>('queue'),[busy,setBusy]=useState(false),[error,setError]=useState(''),[saved,setSaved]=useState(false),[uncertain,setUncertain]=useState(false);
 useEffect(()=>{let alive=true;void api.read().then(v=>{if(alive){setView(v);setMode(v.defaultMode);setQueued(v.queuedMessages??'queue');}},()=>{if(alive)setError(t('暂时无法读取 AGY 权限，请刷新状态。'));});return()=>{alive=false;};},[api]);
 async function refresh(){if(busy)return;setBusy(true);setError('');try{const v=await api.read();setView(v);setMode(v.defaultMode);setQueued(v.queuedMessages??'queue');setUncertain(false);}catch{setError(t('暂时无法读取 AGY 权限，请刷新状态。'));}finally{setBusy(false);}}
 async function save(next:PermissionView['defaultMode']){if(busy||uncertain||!view)return;setMode(next);setBusy(true);setError('');setSaved(false);try{const v=await api.save(next);setView(v);setMode(v.defaultMode);setQueued(v.queuedMessages??queued);setSaved(true);}catch{setUncertain(true);setError(t('保存结果尚未确认，请刷新状态核实。不会自动重试或重启 AGY。'));}finally{setBusy(false);}}
 async function saveQueued(next:QueuedMessagesMode){if(busy||uncertain||!view||!api.saveQueuedMessages)return;setBusy(true);setError('');setSaved(false);try{const v=await api.saveQueuedMessages(next);setView(v);setQueued(v.queuedMessages??next);setSaved(true);}catch{setUncertain(true);setError(t('保存结果尚未确认，请刷新状态核实。不会自动重试或重启 AGY。'));}finally{setBusy(false);}}
 return <section className="v4-shared-codex" aria-label={t('AGY 默认权限')}>
  <AgentState tone="ok" title={t('不用设置，直接能派活')}/>
  {view?<><AgentSwitch label={t('默认完全访问，不逐次询问')} note={t(view.pendingNextLaunch?'已保存，下次启动 Antigravity 时生效。':'开着时它做事不停下来问你；关掉后每一步都要你点头。')} checked={mode==='FULL_ACCESS'} disabled={busy||uncertain} onChange={next=>void save(next?'FULL_ACCESS':'ASK')}/>
   {api.saveQueuedMessages&&<AgentSwitch label={t('运行中发消息时立刻插话，不排队')} note={t('关掉时，新消息等它做完这一轮再送。')} checked={queued==='send-immediately'} disabled={busy||uncertain} onChange={next=>void saveQueued(next?'send-immediately':'queue')}/>}
   {uncertain&&<div className="agy-setting-actions"><button type="button" disabled={busy} onClick={()=>void refresh()}>{t('刷新状态')}</button></div>}
  </>:!error&&<p role="status">{t('正在读取权限…')}</p>}
  {!view&&<div className="agy-setting-actions"><button type="button" disabled={busy} onClick={()=>void refresh()}>{t('刷新状态')}</button></div>}
  {saved&&<p role="status" className="r2-sr-only">{t('默认权限已保存。')}</p>}{error&&<p role="alert">{error}</p>}
 </section>;
}
