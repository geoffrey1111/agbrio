import {AgentMark} from '../workbench/AgentLogo';
import {useState} from 'react';
import {Check,ChevronDown,Download,ExternalLink,LoaderCircle,LogIn} from 'lucide-react';
import {t} from '../../i18n';
import {AddOwnAgent} from './AddOwnAgent';
import {NODE,isLead,isOwn,nameOf,siteOf,type AgentSetupApi,type FoundAgent} from './agentSetup';
import type {SetupAgent} from './firstRunModel';

/** Starling can hand work to these, so a missing one is offered in plain sight. */
const CORE=['CLAUDE_CODE','CODEX','ANTIGRAVITY','PI'];
const failure=(code:string)=>{
 if(code.includes('RUNNING'))return t('还在安装，装好后点“重新查找”就会出现。');
 if(code.includes('NODE_MISSING'))return t('Node.js 没有装上，这个 Agent 需要它。可以打开官网安装后再试。');
 if(code.includes('WINGET_MISSING'))return t('这台电脑没有 Windows 的安装工具，请打开官网下载。');
 const reason=code.match(/INSTALL_FAILED:([A-Z0-9_]+)/)?.[1];
 return reason?t('没有装上（{0}）。可以再试一次，或打开官网安装。',reason):t('没有装上。可以再试一次，或打开官网安装。');
};
/** Says why an app the owner can see on their computer still counts as missing. */
export const windowOnlyNote=()=>t('桌面版已经装了。Starling 靠它的命令行版派活，再装一个就能用。之后和它的对话在 Starling 里进行，不会出现在桌面版里。');
const method=(row:FoundAgent)=>row.source==='NPM'?t('npm 官方包 {0}',row.package):row.source==='WINGET'?t('Windows 官方安装源 {0}',row.package):t('官网安装');

/** Apps that can be added: download from the maker, or open the maker's page. */
export function AgentOffers({api,found,rows,onFound,onInstalled}:{api:AgentSetupApi;found:FoundAgent[];rows:FoundAgent[];onFound:(rows:FoundAgent[])=>void;onInstalled?:(id:string)=>void}){
 const [asked,setAsked]=useState(''),[busy,setBusy]=useState<string[]>([]),[errors,setErrors]=useState<Record<string,string>>({});
 const needsNode=(row:FoundAgent)=>row.source==='NPM'&&found.find(item=>item.id===NODE)?.installed===false;
 async function install(row:FoundAgent){
  setAsked('');setBusy(old=>[...old,row.id]);setErrors(old=>({...old,[row.id]:''}));
  try{
   if(needsNode(row)&&!(await api.install(NODE)).installed)throw Error('AGENT_SETUP_NODE_MISSING');
   if(!(await api.install(row.id)).installed)throw Error('AGENT_SETUP_INSTALL_FAILED');
   onFound(await api.scan());onInstalled?.(row.id);
   // The app's own sign-in. Starling never sees the account.
   await api.open(row.id,false).catch(()=>{});
  }catch(reason){setErrors(old=>({...old,[row.id]:failure(String(reason))}));}
  finally{setBusy(old=>old.filter(id=>id!==row.id));}
 }
 const offer=(row:FoundAgent)=>{const working=busy.includes(row.id)||row.installing;return <li key={row.id}>
    <div><AgentMark id={row.id}/><strong>{nameOf(row.id)}</strong>{working?<small className="agent-working" role="status"><LoaderCircle size={14} className="v4-progress-spinner" aria-hidden/>{t('正在安装…')}</small>:row.source==='PAGE'?<button type="button" className="agent-get" onClick={()=>void api.open(row.id,true).catch(()=>{})}><ExternalLink size={14} aria-hidden/>{t('打开官网')}</button>:<button type="button" className="agent-get" aria-expanded={asked===row.id} onClick={()=>setAsked(old=>old===row.id?'':row.id)}><Download size={14} aria-hidden/>{t(row.windowOnly?'装命令行版':'下载')}</button>}</div>
    {row.windowOnly&&<p className="agent-window-only">{windowOnlyNote()}</p>}
    {asked===row.id&&!working&&<div className="agent-source"><p>{t('来源：{0}',siteOf(row.page))}<br/>{t('方式：{0}，最新版',method(row))}{needsNode(row)&&<><br/>{t('会先装好它需要的 Node.js，Windows 可能会问你一次是否允许。')}</>}</p><p>{t('装完会打开它自己的登录页。Starling 不经手你的账号密码。')}</p><span><button type="button" className="first-run-copy" onClick={()=>void install(row)}>{t('确认安装')}</button><button type="button" className="first-run-text" onClick={()=>setAsked('')}>{t('取消')}</button></span></div>}
    {errors[row.id]&&<p className="agent-error" role="alert">{errors[row.id]}<button type="button" className="first-run-text" onClick={()=>void api.open(row.id,true).catch(()=>{})}>{t('打开官网')}</button></p>}
   </li>;};
 return <ul>{rows.map(offer)}</ul>;
}

/** The AI apps on this computer, the ones that can still be added, and which one the owner talks to. */
export function AgentPicker({api,found,onFound,picked,onToggle,lead,onLead}:{api:AgentSetupApi;found:FoundAgent[];onFound:(rows:FoundAgent[])=>void;picked:string[];onToggle:(id:string,on:boolean)=>void;lead:SetupAgent|null;onLead:(id:SetupAgent)=>void}){
 const apps=found.filter(row=>row.id!==NODE),ready=apps.filter(row=>row.installed),missing=apps.filter(row=>!row.installed&&!isOwn(row));
 const [open,setOpen]=useState(!ready.length),[find,setFind]=useState(''),[looking,setLooking]=useState(false);
 const almost=missing.filter(row=>row.windowOnly),core=missing.filter(row=>CORE.includes(row.id)&&!row.windowOnly),more=missing.filter(row=>!CORE.includes(row.id)&&!row.windowOnly);
 const listed=(find.trim()?missing:more).filter(row=>nameOf(row.id).toLowerCase().includes(find.trim().toLowerCase()));
 async function rescan(){setLooking(true);try{onFound(await api.scan());}catch{/* The last list stays. */}finally{setLooking(false);}}
 return <div className="agent-picker">
  {ready.length>0&&<div className="first-run-agent-options" role="group" aria-label={t('你有哪些 Agent')}>{ready.map(row=>{const on=picked.includes(row.id),main=lead===row.id,signedOut=row.signedIn===false;return <div key={row.id} className="first-run-agent" data-on={on||undefined}>
   <label><input type="checkbox" checked={on} onChange={()=>onToggle(row.id,!on)}/><span className="first-run-tick" aria-hidden><Check size={14}/></span><AgentMark id={row.id}/><span><strong>{nameOf(row.id)}</strong><small>{[row.version,signedOut?t('还没登录'):isLead(row.id)?t('可以用'):t(row.id==='PI'?'能接子任务，先在设置里选好它能动的文件夹':'可以派活')].filter(Boolean).join(' · ')}</small></span></label>
   {signedOut?<button type="button" className="first-run-lead" onClick={()=>void api.open(row.id,false).catch(()=>{})}><LogIn size={14} aria-hidden/>{t('登录')}</button>:null}
   {on&&isLead(row.id)&&<button type="button" role="radio" aria-checked={main} className="first-run-lead" onClick={()=>onLead(row.id as SetupAgent)}>{t(main?'主 Agent':'设为主 Agent')}</button>}
  </div>;})}</div>}
  {almost.length>0&&!find.trim()&&<section className="agent-catalog" aria-label={t('差一步就能用')}><p className="agent-core">{t('差一步就能用')}</p><AgentOffers api={api} found={found} rows={almost} onFound={onFound} onInstalled={id=>onToggle(id,true)}/></section>}
  {core.length>0&&!find.trim()&&<section className="agent-catalog" aria-label={t('还没装，可以直接下载')}><p className="agent-core">{t('还没装，可以直接下载')}</p><AgentOffers api={api} found={found} rows={core} onFound={onFound} onInstalled={id=>onToggle(id,true)}/></section>}
  <div className="agent-more">
   <button type="button" className="first-run-text" aria-expanded={open} onClick={()=>setOpen(value=>!value)}><ChevronDown size={16} aria-hidden/>{t('添加别的 Agent')}</button>
   <button type="button" className="first-run-text" disabled={looking} onClick={()=>void rescan()}>{t(looking?'正在查找…':'重新查找')}</button>
  </div>
  {open&&<div className="agent-catalog"><input type="search" aria-label={t('搜索 Agent')} placeholder={t('搜索 Agent 名称')} value={find} onChange={event=>setFind(event.target.value)}/>
   <AgentOffers api={api} found={found} rows={listed} onFound={onFound} onInstalled={id=>onToggle(id,true)}/>{!listed.length&&<p className="agent-none">{t(find.trim()?'没有找到这个名字。':'目录里的都已经装好了。')}</p>}
   {(!find.trim()||!listed.length)&&<AddOwnAgent api={api} onFound={onFound} onAdded={id=>onToggle(id,true)}/>}</div>}
 </div>;
}
