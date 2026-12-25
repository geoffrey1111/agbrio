import {useCallback,useEffect,useRef,useState} from 'react';
import {Clock3,X} from 'lucide-react';
import {t,useLanguage} from '../../i18n';
import type {AssistantSettingsApi} from './AssistantSettings';

const DAY=86_400_000,HIDDEN='starling-grant-notice-hidden';
/** Early enough to be seen by someone who opens Starling once a week. */
export const REMIND_DAYS=7;
export const GRANTS_CHANGED='starling-grants-changed';
type Row={id:string;scope?:string;approvalMode?:string;label:string;createdAt?:number;expiresAt:number;revokedAt:number|null};
export type GrantAlert={kind:'SOON'|'ENDED';rows:Row[]};
export const renewable=(row:Row,now=Date.now())=>row.scope==='INSTANCE'&&row.approvalMode==='CONVERSATION_REVIEW'&&!row.revokedAt&&row.expiresAt>now;
export const daysLeft=(row:{expiresAt:number},now=Date.now())=>Math.max(1,Math.ceil((row.expiresAt-now)/DAY));
/** Only connections an app really uses. One that ended says so for a week, unless a newer one took its place. */
export function grantAlert(grants:Row[],inUse:string[]|undefined,now=Date.now()):GrantAlert|null{
 const used=grants.filter(row=>row.scope==='INSTANCE'&&row.approvalMode==='CONVERSATION_REVIEW'&&!row.revokedAt&&(!inUse||inUse.includes(row.id)));
 const ended=used.filter(row=>row.expiresAt<=now&&row.expiresAt>now-REMIND_DAYS*DAY&&!grants.some(next=>renewable(next,now)&&(next.createdAt??0)>row.expiresAt-REMIND_DAYS*DAY));
 if(ended.length)return {kind:'ENDED',rows:ended};
 const soon=used.filter(row=>renewable(row,now)&&row.expiresAt<=now+REMIND_DAYS*DAY);
 return soon.length?{kind:'SOON',rows:soon}:null;
}
/** "Later" is for today: the reminder returns tomorrow. */
const today=(alert:GrantAlert)=>`${new Date().toDateString()}|${alert.kind}|${alert.rows.map(row=>row.id).join()}`;
const hidden=()=>{try{return localStorage.getItem(HIDDEN);}catch{return null;}};

/** Says a connection is about to run out before the apps drop off, and keeps it with one press. */
export function GrantExpiryNotice({api,onReconnect}:{api:AssistantSettingsApi;onReconnect:()=>void}){
 useLanguage();
 const [alert,setAlert]=useState<GrantAlert|null>(null),[later,setLater]=useState(hidden),[busy,setBusy]=useState(false),[failed,setFailed]=useState(false),alive=useRef(true);
 const read=useCallback(async()=>{const view=await api.view();if(alive.current)setAlert(grantAlert(view.grants,view.grantsInUse));},[api]);
 useEffect(()=>{
  alive.current=true;const quiet=()=>{if(!document.hidden)void read().catch(()=>undefined);};quiet();
  const timer=window.setInterval(quiet,3_600_000);window.addEventListener('focus',quiet);window.addEventListener(GRANTS_CHANGED,quiet);
  return()=>{alive.current=false;window.clearInterval(timer);window.removeEventListener('focus',quiet);window.removeEventListener(GRANTS_CHANGED,quiet);};
 },[read]);
 if(!alert||later===today(alert))return null;
 const names=alert.rows.map(row=>row.label).join(t('、')),left=Math.min(...alert.rows.map(row=>daysLeft(row)));
 async function renew(){
  setBusy(true);setFailed(false);
  try{for(const row of alert!.rows)await api.renew!(row.id);await read();window.dispatchEvent(new Event(GRANTS_CHANGED));}
  catch{if(alive.current)setFailed(true);}
  finally{if(alive.current)setBusy(false);}
 }
 return <div className="grant-notice" data-kind={alert.kind}><Clock3 size={18} aria-hidden/>
  <p role={failed?'alert':'status'}>{failed?t('没有续上，请再点一次。'):alert.kind==='ENDED'?t('“{0}”的授权已到期，用它连接的应用连不上 Starling 了。',names):t('“{0}”的授权还剩 {1} 天，到期后用它连接的应用会断开。',names,left)}</p>
  {alert.kind==='ENDED'?<button type="button" className="r2-action" onClick={onReconnect}>{t('去重新连接')}</button>:api.renew&&<button type="button" className="r2-action" disabled={busy} onClick={()=>void renew()}>{t(busy?'正在续期…':'续期 30 天')}</button>}
  <button type="button" className="r2-icon" aria-label={t('今天不再提醒')} title={t('今天不再提醒')} onClick={()=>{const key=today(alert);try{localStorage.setItem(HIDDEN,key);}catch{/* only this window forgets it */}setLater(key);}}><X size={16}/></button>
 </div>;
}
