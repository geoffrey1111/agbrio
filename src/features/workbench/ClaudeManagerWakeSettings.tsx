import {useEffect,useState} from 'react';
import {invoke,isTauri} from '@tauri-apps/api/core';
import {liveRequest} from '../../mobile/api';
import {t,useLanguage} from '../../i18n';
export type WakeView={enabled:boolean;attempts:{receiverId:string;noticeId:string;at:number;status:string}[]};
export type WakeApi={read:()=>Promise<WakeView>;save:(enabled:boolean)=>Promise<WakeView>};
export const claudeWakeApi:WakeApi={read:()=>isTauri()?invoke('claude_manager_wake_settings'):liveRequest('/claude-manager-wake'),save:enabled=>isTauri()?invoke('claude_manager_wake_save',{enabled}):liveRequest('/claude-manager-wake',{method:'POST',body:JSON.stringify({enabled})})};
const result=(status:string)=>t(({OPEN_REQUESTED:'已请求打开，等待插件心跳',LEASE_RESTORED:'原会话已恢复在线，请核对原通知回执',NO_HEARTBEAT:'仍未收到心跳，请打开原会话并检查插件',LAUNCH_FAILED:'无法打开原会话，请手动打开',ACTIVATION_UNKNOWN:'打开结果待核对，不会重复尝试'} as Record<string,string>)[status]??'恢复状态待核对');
export function ClaudeManagerWakeSettings({api=claudeWakeApi}:{api?:WakeApi}){
 useLanguage();const [view,setView]=useState<WakeView|null>(null),[enabled,setEnabled]=useState(false),[busy,setBusy]=useState(false),[uncertain,setUncertain]=useState(false),[error,setError]=useState('');
 function accept(v:WakeView){if(!v||typeof v.enabled!=='boolean'||!Array.isArray(v.attempts))throw Error('CLAUDE_WAKE_RESPONSE_INVALID');setView(v);setEnabled(v.enabled);setUncertain(false);}
 useEffect(()=>{let alive=true;void api.read().then(v=>{if(alive)accept(v);}).catch(()=>{if(alive)setError(t('暂时无法读取后台接收设置，请刷新状态。'));});return()=>{alive=false;};},[api]);
 async function refresh(){if(busy)return;setBusy(true);setError('');try{accept(await api.read());}catch{setError(t('暂时无法读取后台接收设置，请刷新状态。'));}finally{setBusy(false);}}
 async function save(){if(busy||uncertain||!view)return;setBusy(true);setError('');try{accept(await api.save(enabled));}catch{setUncertain(true);setError(t('保存结果尚未确认，请刷新状态核对。'));}finally{setBusy(false);}}
 return <section className="v4-shared-codex" aria-label={t('Claude 管理通知后台接收')}>
  <p>{t('有通知等待处理、且 Claude Desktop 已回收原管理会话时，自动打开该会话恢复插件接收。自动跟随管理区当前负责人。')}</p>
  {view?<><label><input type="checkbox" checked={enabled} disabled={busy||uncertain} onChange={e=>setEnabled(e.target.checked)}/>{t('允许自动打开原 Claude 管理会话')}</label>
   <p className="claude-wake-note">{t('可能将 Claude 窗口切到前台。同一离线状态只尝试一次，每个会话至少间隔 1 分钟。手动暂停、未知送达或无法确认回收原因时不会自动打开。')}</p>
   <button type="button" className="v3-primary" disabled={busy||uncertain||enabled===view.enabled} onClick={()=>void save()}>{t(busy?'正在保存…':'保存后台接收设置')}</button>
   {!!view.attempts.length&&<details><summary>{t('最近恢复记录')}</summary><ul>{view.attempts.map(a=><li key={`${a.receiverId}-${a.at}`}><p>{new Date(a.at).toLocaleString()} · {result(a.status)}</p><p className="claude-wake-note" style={{overflowWrap:'anywhere'}}>{a.receiverId}</p></li>)}</ul></details>}
  </>:!error&&<p role="status">{t('正在读取后台接收设置…')}</p>}
  <button type="button" disabled={busy} onClick={()=>void refresh()}>{t('刷新状态')}</button>
  <p className="claude-wake-note">{t('打开成功不等于通知送达；通知继续使用原身份和原回执核实。')}</p>
  {error&&<p role="alert">{error}</p>}
 </section>;
}
