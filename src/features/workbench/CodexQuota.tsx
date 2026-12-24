import {useCallback,useEffect,useRef,useState,type ReactNode} from 'react';
import * as Dialog from '@radix-ui/react-dialog';
import {ChevronRight,RefreshCw,X} from 'lucide-react';
import {invoke} from '@tauri-apps/api/core';
import {request} from '../../mobile/api';
import {getLanguage,t,useLanguage} from '../../i18n';
import '../../styles/codex-quota.css';

export type QuotaWindow={slot:string;usedPercent:number;remainingPercent:number;windowDurationMins:number|null;resetsAt:number|null;usedTokens?:number};
export type CodexQuotaSnapshot={status:'AVAILABLE'|'UNAVAILABLE';reason:string|null;observedAt:number;buckets:{id:string;windows:QuotaWindow[]}[]};
export type CodexQuotaApi={read:()=>Promise<CodexQuotaSnapshot>;refresh?:()=>Promise<CodexQuotaSnapshot>};
export const desktopQuotaApi:CodexQuotaApi={read:()=>invoke('codex_quota_read')};
export const mobileQuotaApi:CodexQuotaApi={read:()=>request('/codex-quota')};
export const desktopClaudeQuotaApi:CodexQuotaApi={read:()=>invoke('claude_quota_read')};
export const mobileClaudeQuotaApi:CodexQuotaApi={read:()=>request('/claude-quota')};
export const desktopAntigravityQuotaApi:CodexQuotaApi={read:()=>invoke('antigravity_quota_read'),refresh:()=>invoke('antigravity_quota_refresh')};
export const mobileAntigravityQuotaApi:CodexQuotaApi={read:()=>request('/antigravity-quota'),refresh:()=>request('/antigravity-quota',{method:'POST'})};
export type QuotaProvider='Codex'|'Claude Code'|'Antigravity';
export function quotaPeriod(minutes:number|null){
 if(minutes===10080)return t('每周');if(minutes===300)return t('5 小时');
 if(minutes===1440)return t('每日');if(minutes&&minutes%60===0)return t('{0} 小时',minutes/60);
 return minutes?t('{0} 分钟',minutes):t('当前周期');
}
const tokens=(value:number)=>new Intl.NumberFormat(getLanguage(),{notation:'compact',maximumFractionDigits:1}).format(value);
const percent=(value:number)=>new Intl.NumberFormat(getLanguage(),{maximumFractionDigits:1}).format(value);
const timestamp=(ms:number)=>new Intl.DateTimeFormat(getLanguage(),{month:'numeric',day:'numeric',hour:'2-digit',minute:'2-digit'}).format(ms);
const AGY_STALE_REASONS=['CACHED_STALE','REFRESH_FAILED','REFRESH_IN_PROGRESS','REFRESH_COOLDOWN','CLI_NETWORK_EOF','CLI_USAGE_TIMEOUT','CLI_AUTH_REQUIRED','CLI_USAGE_UNAVAILABLE','CLI_UNAVAILABLE','QUOTA_PROFILE_UNSAFE','QUOTA_PROFILE_CHECK_LIMIT','QUOTA_PROFILE_CHECK_TIMEOUT','QUOTA_CACHE_UNAVAILABLE','INVALID_USAGE_RESPONSE'];
function antigravityReasonText(reason:string|null|undefined,hasSnapshot:boolean){
 if(reason==='QUOTA_PROFILE_UNSAFE')return t('AGY 额度查询环境未通过安全检查，请联系维护；无需重新登录。');
 if(reason==='QUOTA_PROFILE_CHECK_LIMIT'||reason==='QUOTA_PROFILE_CHECK_TIMEOUT')return t('AGY 额度查询准备未完成，可稍后重试；若持续出现，请联系维护。');
 if(reason==='CLI_NETWORK_EOF')return t(hasSnapshot?'代理或网络波动（EOF），以下为上次读取结果，可稍后重试。':'代理或网络波动（EOF），暂时无法查询 AGY 额度，请稍后重试。');
 if(reason==='CLI_USAGE_TIMEOUT')return t(hasSnapshot?'查询 AGY 额度超时，以下为上次读取结果，可稍后重试。':'查询 AGY 额度超时，请检查代理或网络后重试。');
 if(reason==='CLI_AUTH_REQUIRED')return t('本机 agy CLI 登录状态不可用，请在终端确认 agy 登录状态后刷新。');
 if(reason==='CLI_UNAVAILABLE')return t('未找到本机 agy CLI，请先安装或配置路径后刷新。');
 if(reason==='REFRESH_IN_PROGRESS')return t(hasSnapshot?'正在后台刷新 AGY 额度，以下为上次读取结果。':'正在后台刷新 AGY 额度，请稍候…');
 if(reason==='REFRESH_COOLDOWN')return t(hasSnapshot?'刷新过于频繁，请稍候再试；以下为上次读取结果。':'刷新过于频繁，请几秒后再试。');
 return hasSnapshot?t('以下为上次读取结果，可手动刷新。'):t('点击刷新读取本机 AGY 额度。自动检查只读缓存；查询失败不代表登录失效。');
}
const recentQuotas=new WeakMap<CodexQuotaApi,CodexQuotaSnapshot>();
const transientReasons=['BACKEND_BUSY','BACKEND_OFFLINE','ACCOUNT_UNAVAILABLE','USAGE_UNAVAILABLE','NO_USAGE_WINDOWS'];
/** One provider's subscription windows. Codex reads its adapter; Claude Code reads its status line file. */
export function CodexQuota({api,active=true,provider='Codex',mark}:{api:CodexQuotaApi;active?:boolean;provider?:QuotaProvider;mark?:ReactNode}){
 useLanguage();const [data,setData]=useState<CodexQuotaSnapshot|null>(null),[offline,setOffline]=useState(false),[stale,setStale]=useState(false),[busy,setBusy]=useState(false),[open,setOpen]=useState(false);
 const pending=useRef(false),last=useRef(0),retry=useRef(false),mounted=useRef(true),epoch=useRef(0);
 useEffect(()=>{if(!active)setOpen(false);},[active]);
 const refresh=useCallback(async(force=false)=>{
  if(pending.current||(!force&&Date.now()-last.current<(retry.current?15000:60000))||document.visibilityState==='hidden')return;
  pending.current=true;last.current=Date.now();setBusy(true);const generation=epoch.current;
  try{const next=await (force&&api.refresh?api.refresh():api.read());if(!mounted.current||generation!==epoch.current)return;
   retry.current=provider==='Codex'&&next.status==='UNAVAILABLE'&&transientReasons.includes(next.reason??'');
   if(next.status==='AVAILABLE')recentQuotas.set(api,next);
   else if(!retry.current&&provider==='Codex')recentQuotas.delete(api);
   if(retry.current){setData(prior=>prior?.status==='AVAILABLE'?{...prior,reason:next.reason}:next);setStale(true);setOffline(next.reason==='BACKEND_OFFLINE');}
   else if(next.status==='UNAVAILABLE'&&['BACKEND_BUSY','BACKEND_OFFLINE'].includes(next.reason??'')){setStale(true);setOffline(next.reason==='BACKEND_OFFLINE');}
   else if(provider==='Antigravity'&&next.status==='UNAVAILABLE'&&AGY_STALE_REASONS.includes(next.reason??'')){setData(prior=>prior?.status==='AVAILABLE'?{...prior,reason:next.reason}:next);setStale(true);setOffline(false);}
   else {setData(next);setStale(provider==='Antigravity'&&AGY_STALE_REASONS.includes(next.reason??''));setOffline(false);}
  }catch{if(mounted.current&&generation===epoch.current){retry.current=provider==='Codex';setStale(true);setData(prior=>prior?.status==='AVAILABLE'?{...prior,reason:'READ_FAILED'}:{status:'UNAVAILABLE',reason:'READ_FAILED',observedAt:Date.now(),buckets:[]});}}
  finally{if(generation===epoch.current){pending.current=false;if(mounted.current)setBusy(false);}}
 },[api,provider]);
 useEffect(()=>{
  mounted.current=true;pending.current=false;setData(provider==='Codex'?recentQuotas.get(api)??null:null);setStale(Boolean(recentQuotas.get(api)));retry.current=false;last.current=0;void refresh();
  const foreground=()=>{if(document.visibilityState==='visible')void refresh();};
  const offline=()=>setStale(true);document.addEventListener('visibilitychange',foreground);window.addEventListener('pageshow',foreground);window.addEventListener('online',foreground);window.addEventListener('offline',offline);
  const timer=setInterval(foreground,provider==='Codex'?15000:300000);
  return()=>{mounted.current=false;epoch.current++;clearInterval(timer);document.removeEventListener('visibilitychange',foreground);window.removeEventListener('pageshow',foreground);window.removeEventListener('online',foreground);window.removeEventListener('offline',offline);};
 },[refresh]);
 const first=data?.status==='AVAILABLE'?data.buckets.find(b=>b.id==='codex'||b.id==='claude')??data.buckets[0]:null;
 const notEnabled=data?.status==='UNAVAILABLE'&&data.reason==='NOT_ENABLED';
 const unsupported=provider==='Antigravity'&&data?.status==='UNAVAILABLE'&&data.reason==='NATIVE_USAGE_PROBE_DISABLED';
 const firstWindow=first?.windows[0];
 const estimate=provider==='Claude Code'&&data?.reason==='LOCAL_ESTIMATE';
 const empty=busy?t('读取中…'):unsupported?t('暂未支持'):notEnabled?t('未开启'):offline?t('等待连接'):t('暂不可读取');
 return <Dialog.Root open={open} onOpenChange={value=>{setOpen(value);if(value)void refresh();}}>
  <Dialog.Trigger asChild><button type="button" className="usage-card" data-stale={stale&&firstWindow?true:undefined} aria-label={t('查看 {0} 额度',provider)}>
   <span className="usage-head">{mark}<strong>{provider}</strong><ChevronRight size={18} aria-hidden/></span>
   {estimate||!firstWindow?<span className="usage-none">{estimate?t('等待 Claude 更新额度'):empty}</span>:data!.buckets.map(bucket=><span className="usage-bucket" key={bucket.id}>{data!.buckets.length>1&&<b>{bucket.id}</b>}{bucket.windows.map(w=>w.usedTokens!==undefined?<span key={w.slot} className="usage-window">{t('{0}已用 {1} tokens',quotaPeriod(w.windowDurationMins),tokens(w.usedTokens))}</span>:<span key={w.slot} className="usage-window" data-low={w.remainingPercent<=15||undefined}><span>{t('{0}剩余 {1}%',quotaPeriod(w.windowDurationMins),percent(w.remainingPercent))}</span>{w.resetsAt?<small>{t('{0} 重置',timestamp(w.resetsAt*1000))}</small>:null}<i aria-hidden><i style={{width:`${Math.max(0,Math.min(100,w.remainingPercent))}%`}}/></i></span>)}</span>)}
   {data?.status==='AVAILABLE'&&!estimate&&<small className="usage-read">{t('上次读取 {0}',timestamp(data.observedAt))}{stale?` · ${t('暂时没能更新')}`:''}</small>}
  </button></Dialog.Trigger>
  <Dialog.Portal><Dialog.Overlay className="r2-quota-overlay"/><Dialog.Content className="r2-quota-sheet r2-sheet" aria-describedby="quota-description">
   <div className="r2-quota-handle" aria-hidden="true"/><header><Dialog.Title>{t('{0} 额度',provider)}</Dialog.Title><Dialog.Close asChild><button type="button" className="r2-icon" aria-label={t('关闭')}><X size={20}/></button></Dialog.Close></header>
   <Dialog.Description id="quota-description">{provider==='Antigravity'?(unsupported?t('此状态不表示登录失效或额度用尽。'):t('来自本机已登录的 agy CLI；同组模型共享额度，显示剩余比例和重置时间。')):provider==='Codex'?t('当前电脑连接的 Codex 账户额度。'):data?.reason==='NATIVE_DESKTOP'?t('来自当前已登录的 Claude 桌面对话；显示订阅额度剩余比例，无需另行登录。'):data?.reason==='DESKTOP_APP'?t('Claude 订阅额度，与 Claude 桌面 App「使用情况」一致；显示剩余比例。'):data?.reason==='LOCAL_ESTIMATE'?t('Claude Code 订阅用量。'):t('Claude 订阅额度，来自电脑上 Claude Code 的状态栏；显示剩余比例。')}</Dialog.Description>
   {data?.reason==='LOCAL_ESTIMATE'&&<p role="status">{t('尚未读到 Claude 的最新额度。以下仅为本机 token 统计，不代表剩余百分比；请在 Claude 桌面 App 的「使用情况」更新后，再刷新这里。')}</p>}
   {notEnabled&&<p role="status">{t('还没有读到用量。请打开 Claude 桌面 App 的「使用情况」后刷新；只有本机取得真实额度时才显示百分比。')}</p>}
   {stale&&<p role="status">{provider==='Antigravity'?antigravityReasonText(data?.reason,Boolean(firstWindow)):firstWindow?t('连接暂不可用，以下为上次读取结果。'):offline?t('Starling 还没有连上 Codex（例如刚重启）。打开任意 Codex 对话后会自动读取。'):t('暂时无法读取，请检查电脑连接后重试。')}</p>}
   {data?.status==='AVAILABLE'?data.buckets.map(bucket=><section key={bucket.id} aria-label={bucket.id}>{data.buckets.length>1&&<h3>{bucket.id}</h3>}{bucket.windows.map(w=>w.usedTokens!==undefined?<div className="r2-quota-window" key={w.slot}><div><strong>{w.windowDurationMins===10080?t('近 7 天'):t('当前 5 小时')}</strong><span>{t('已用 {0} tokens',tokens(w.usedTokens))}</span></div><p>{w.resetsAt?t('重置于 {0}',timestamp(w.resetsAt*1000)):w.windowDurationMins===300?t('当前没有进行中的 5 小时窗口'):t('滚动统计')}</p></div>:<div className="r2-quota-window" key={w.slot}><div><strong>{quotaPeriod(w.windowDurationMins)}</strong><span>{t('剩余 {0}%',percent(w.remainingPercent))}</span></div><div className="r2-quota-track" role="meter" aria-label={quotaPeriod(w.windowDurationMins)} aria-valuemin={0} aria-valuemax={100} aria-valuenow={w.remainingPercent}><i style={{width:`${w.remainingPercent}%`}}/></div><p>{w.resetsAt?t('重置于 {0}',timestamp(w.resetsAt*1000)):t('重置时间暂不可用')}</p></div>)}</section>):!busy&&!notEnabled&&!stale&&<p role="status">{provider==='Antigravity'?(unsupported?t('当前版本暂不支持读取 Antigravity 额度。无需重新登录，刷新也无法恢复。'):antigravityReasonText(data?.reason,false)):provider==='Codex'?t('暂不可读取。部分登录方式不提供 Codex 额度。'):t('暂不可读取。Claude Code 订阅（Pro/Max）在回复后才会提供用量。')}</p>}
   <div className="r2-quota-freshness">{data?.status==='AVAILABLE'&&<p className="r2-quota-read-at">{t('上次读取 {0}',timestamp(data.observedAt))}</p>}
   <button type="button" className="r2-quota-refresh" aria-label={t(busy?'读取中…':'刷新额度')} title={t(busy?'读取中…':'刷新额度')} disabled={busy||unsupported} onClick={()=>void refresh(true)}><RefreshCw size={20} className={busy?'r2-quota-spinning':''}/></button></div>
   {!unsupported&&<p>{provider==='Antigravity'?t('自动低频刷新（15 分钟缓存），失败后冷却 5 分钟；查看只读缓存，也可手动刷新。'):t('查看和刷新额度，不会打断正在执行的任务。')}</p>}
  </Dialog.Content></Dialog.Portal>
 </Dialog.Root>;
}
