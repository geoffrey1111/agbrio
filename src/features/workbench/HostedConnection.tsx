import {useEffect,useRef,useState} from 'react';
import {Cloud} from 'lucide-react';
import {t,useLanguage} from '../../i18n';
export type HostedStatus={available:boolean;enabled:boolean;state:string;origin:string|null;expiresAt:number|null;kind?:string|null;serverNow?:number;trialAvailable?:boolean};
export type HostedApi={status:()=>Promise<HostedStatus>;connect?:()=>Promise<HostedStatus>;/** Legacy client ABI only; no activation gate. */redeem?:(code:string)=>Promise<HostedStatus>;trial?:()=>Promise<HostedStatus>};
export function HostedConnection({api,onActivated,onAvailable,onBusyChange,hidden=false}:{api:HostedApi;onActivated:()=>Promise<void>;onModeChange?:(editing:boolean)=>void;onAvailable?:(available:boolean)=>void;onBusyChange?:(busy:boolean)=>void;hidden?:boolean}){
 useLanguage();const [status,setStatus]=useState<HostedStatus|null>(null),[busy,setBusy]=useState(false),[error,setError]=useState('');const pending=useRef(false);
 useEffect(()=>{let live=true;const check=()=>{if(document.hidden||pending.current)return;void api.status().then(s=>{if(live){setStatus(s);onAvailable?.(s.available);}}).catch(()=>{});};check();const timer=setInterval(check,15000);return()=>{live=false;clearInterval(timer);};},[api,onAvailable]);
 if(!status?.available)return null;
 async function connect(){if(pending.current)return;pending.current=true;setBusy(true);onBusyChange?.(true);setError('');try{if(!api.connect)throw Error('HOSTED_CLIENT_UPDATE_REQUIRED');setStatus(await api.connect());await onActivated();}catch(e){setError(t(String(e).includes('CAPACITY')?'服务器暂时繁忙，请稍后重试。':'连接尚未完成，原连接已保留，请稍后重试。'));}finally{pending.current=false;setBusy(false);onBusyChange?.(false);}}
 const ready=status.enabled&&status.state==='READY'&&status.kind==='FREE';
 return <section hidden={hidden} className="r2-hosted-connection" aria-label={t('托管连接')} aria-busy={busy}>
  <div className="r2-hosted-heading"><Cloud size={20}/><strong>{t('使用作者服务器')}</strong></div>
  <p className="v4-meta">{t('免费使用，无需激活码。连接后即可配对手机，也可用于 MCP 助手连接。')}</p>
  <p className="r2-hosted-status" role="status">{t(ready?'已连接':status.enabled&&status.kind==='FREE'?'连接中…':'可免费连接')}</p>
  {!ready&&<button type="button" className="r2-action" disabled={busy} onClick={()=>void connect()}>{t(busy?'连接中…':'免费连接')}</button>}
  {error&&<p role="alert">{error}</p>}
 </section>;
}
