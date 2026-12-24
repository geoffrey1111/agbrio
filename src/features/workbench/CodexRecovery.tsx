import {useEffect,useRef,useState} from 'react';
import {invoke} from '@tauri-apps/api/core';
import {t,useLanguage} from '../../i18n';
import {AgentSwitch} from './AgentPage';

type Settings={recoveryEnabled:boolean;[key:string]:unknown};
type Status={settings:Settings;goalRecoveryAvailable?:boolean;recent:{id:string;kind:string;status:string;updatedAt:number}[]};
export type CodexRecoveryApi={read:()=>Promise<Status>;save:(settings:Settings)=>Promise<Status>};
export const codexRecoveryApi:CodexRecoveryApi={read:()=>invoke('local_safety_status'),save:settings=>invoke('local_safety_save',{settings})};
const outcome:Record<string,string>={READY:'等待处理',UNKNOWN:'结果待核对，不会重复发送',APPLIED:'已恢复原目标',REJECTED:'未执行，请查看对话状态'};
/** Resumes a Codex goal that a temporary model failure stopped. The rest of the stored record is passed back untouched. */
export function CodexRecovery({api=codexRecoveryApi}:{api?:CodexRecoveryApi}){
 useLanguage();const [status,setStatus]=useState<Status|null>(null),[busy,setBusy]=useState(false),[error,setError]=useState(''),alive=useRef(true);
 useEffect(()=>{alive.current=true;void api.read().then(value=>{if(alive.current)setStatus(value);},()=>{});return()=>{alive.current=false;};},[api]);
 async function save(on:boolean){if(busy)return;setBusy(true);setError('');try{const latest=await api.read(),next=await api.save({...latest.settings,recoveryEnabled:on});if(alive.current)setStatus(next);}catch{if(alive.current)setError(t('没有保存成功，请再试一次。'));}finally{if(alive.current)setBusy(false);}}
 if(!status||status.goalRecoveryAvailable===false)return null;
 const recent=status.recent.filter(row=>row.kind==='RECOVERY').slice(0,5);
 return <section className="v4-shared-codex" aria-label={t('自动恢复 Codex 模型故障')}>
  <AgentSwitch label={t('自动恢复 Codex 模型故障')} note={t('遇到临时故障会自己接着做；你手动暂停或额度不足时不会动。')} checked={status.settings.recoveryEnabled} disabled={busy} onChange={next=>void save(next)}/>
  {recent.length>0&&<details><summary>{t('最近恢复记录')}</summary><ul>{recent.map(row=><li key={row.id}>{t(outcome[row.status]??'结果待核对，不会重复发送')} · <time>{new Date(row.updatedAt).toLocaleString([],{month:'numeric',day:'numeric',hour:'2-digit',minute:'2-digit'})}</time></li>)}</ul></details>}
  {error&&<p role="alert">{error}</p>}
 </section>;
}
