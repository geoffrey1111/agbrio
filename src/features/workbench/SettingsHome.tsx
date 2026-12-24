import {useEffect,useState} from 'react';
import {invoke} from '@tauri-apps/api/core';
import {AGENTS_CHANGED} from './AgentPage';
import {ChevronRight,Monitor} from 'lucide-react';
import {t,tc,useLanguage} from '../../i18n';
import type {CodexConnectionStatus} from './CodexConnection';
import type {UpdateView} from './DesktopUpdateSettings';
import type {RuntimePresentation} from './models';
import type {SettingsTone} from './SettingsIndex';

/** Settings reads only existing interfaces, in parallel, and shows the
 * backend's actual readiness, never a saved preference. */
export type OverviewApi={
 shared:()=>Promise<CodexConnectionStatus>;
 claude?:()=>Promise<{sessions:{leaseUntil:number;state:string}[]}>;
 pi:()=>Promise<{platformSupported?:boolean;installed:boolean;scopes?:{enabled:boolean}[]}>;
 devices:()=>Promise<unknown[]>;
 update:()=>Promise<UpdateView>;
};
export const desktopOverviewApi:OverviewApi={claude:()=>invoke('claude_code_sessions'),shared:()=>invoke('codex_connection_status'),pi:()=>invoke('pi_settings'),devices:()=>invoke('web_paired_devices'),update:()=>invoke('desktop_update_status')};
export const desktopComputerIdentity=()=>invoke<import('./HostPiAvailability').ComputerIdentity>('computer_identity');
type Read<T>={value?:T;failed?:boolean};
type Snapshot={claude:Read<{sessions:{leaseUntil:number;state:string}[]}>;shared:Read<CodexConnectionStatus>;pi:Read<Awaited<ReturnType<OverviewApi['pi']>>>;devices:Read<unknown[]>;update:Read<UpdateView>};
const settle=<T,>(r:PromiseSettledResult<T>):Read<T>=>r.status==='fulfilled'?{value:r.value}:{failed:true};

export type SettingsReading={text:string;tone:SettingsTone;attention?:boolean};
/** Real readiness from existing reads, refreshed only while settings are on screen. */
export function useSettingsReadings(api:OverviewApi|undefined,active:boolean,piAvailable=true){
 useLanguage();
 const [snap,setSnap]=useState<Snapshot|null>(null);
 useEffect(()=>{if(!api||!active)return;let alive=true;
  const load=async()=>{const [shared,pi,devices,update,claude]=await Promise.allSettled([api.shared(),piAvailable?api.pi():Promise.reject(Error('UNSUPPORTED')),api.devices(),api.update(),api.claude?.()??Promise.reject(Error('UNSUPPORTED'))]);if(alive)setSnap({claude:settle(claude),shared:settle(shared),pi:settle(pi),devices:settle(devices),update:settle(update)});};
  void load();const timer=setInterval(()=>{if(document.visibilityState!=='hidden')void load();},15000),now=()=>void load();window.addEventListener(AGENTS_CHANGED,now);return()=>{alive=false;clearInterval(timer);window.removeEventListener(AGENTS_CHANGED,now);};
 },[api,active,piAvailable]);
 if(!api)return null;
 const reading=<T,>(value:Read<T>|undefined,read:(v:T)=>SettingsReading):SettingsReading=>!snap?{text:t('正在读取…'),tone:'muted'}:value?.value===undefined?{text:t('暂时无法读取'),tone:'muted'}:read(value.value);
 return {
  claude:api.claude?reading(snap?.claude,v=>v.sessions.some(s=>s.leaseUntil>Date.now()&&s.state!=='SESSION_END')?{text:t('已连接'),tone:'ok'}:{text:t('还没连上'),tone:'need'}):undefined,
  codex:reading(snap?.shared,v=>v.state==='UNSUPPORTED'?{text:t('不需要设置'),tone:'muted'}:v.state==='SHARED_RETIRING'||v.state==='SHARED_RETIREMENT_BLOCKED'?{text:t('需要处理'),tone:'need',attention:true}:v.state==='SHARED_STOPPING'?{text:t('正在切换'),tone:'muted'}:v.ready&&(v.desktopConnected||v.codexAnswered)?{text:t('已连接'),tone:'ok'}:v.ready?{text:t('等待打开 Codex'),tone:'muted'}:{text:t('未就绪'),tone:'need'}),
  pi:reading(snap?.pi,v=>!v.installed?{text:t('未安装'),tone:'muted'}:v.scopes?.some(s=>s.enabled)?{text:t('已就绪'),tone:'ok'}:{text:t('还没授权目录'),tone:'muted'}),
  devices:reading(snap?.devices,v=>v.length?{text:tc('{0} 台已登录',v.length),tone:'ok'}:{text:t('还没有配对的手机'),tone:'muted'}),
  update:reading(snap?.update,v=>v.state==='UP_TO_DATE'?{text:t('已是最新'),tone:'ok'}:v.state==='AVAILABLE'||v.state==='MANUAL_AVAILABLE'?{text:t('有新版本 {0}',v.version??''),tone:'need'}:v.state==='READY'?{text:t('可以安装更新'),tone:'need'}:{text:v.currentVersion??'',tone:'muted'}),
 };
}
/** Phone: the computer this phone is paired with, from existing runtime checks. */
export function ComputerStatusCard({runtime,identity,onOpen}:{runtime?:RuntimePresentation|null;identity?:()=>Promise<{hostName:string|null}>;onOpen?:()=>void}){
 useLanguage();
 // Transport T7: an older Host has no identity read; the card then says "电脑".
 const [hostName,setHostName]=useState<string|null>(null);
 useEffect(()=>{let alive=true;void identity?.().then(r=>{if(alive&&typeof r?.hostName==='string')setHostName(r.hostName.slice(0,64));},()=>undefined);return()=>{alive=false;};},[identity]);
 const check=(id:string)=>runtime?.checks.find(c=>c.id===id)?.state;
 // The phone reports router-core. Missing/checking fields are not proof of a disconnect.
 const host=check('router-core')??check('router-host'),codex=check('codex');
 const hostUnavailable=host==='UNAVAILABLE',codexUnavailable=codex==='UNAVAILABLE';
 if(!hostUnavailable&&!codexUnavailable)return null;
 const text=hostUnavailable?t('暂时连不上'):`${t('Codex 连接')} · ${t('未就绪')}`;
 const body=<><span className="v7-set-icon"><Monitor size={18} aria-hidden/></span><span className="v7-set-main"><strong>{hostName||t('电脑')}</strong><small><span className="v7-set-status" data-tone="muted">{text}</span></small></span>{onOpen&&<ChevronRight size={18} aria-hidden/>}</>;
 return onOpen?<button type="button" className="v7-computer-card" onClick={onOpen} aria-label={t('电脑连接状态')}>{body}</button>:<div className="v7-computer-card">{body}</div>;
}
