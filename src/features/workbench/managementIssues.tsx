import {useEffect,useId,useState} from 'react';
import {ChevronDown,X} from 'lucide-react';
import {t} from '../../i18n';
import {readModels} from './readModelCache';
import {shortZoneName,type ZoneIssue} from './managementOverviewModel';

/** What the owner already read stays folded until the problem goes away and comes back. Display only. */
const key=()=>`agbrio.management.seen-issues:${readModels.presentationScope()??location.origin}`;
const saved=():string[]=>{try{const value=JSON.parse(localStorage.getItem(key())??'[]');return Array.isArray(value)?value.filter(v=>typeof v==='string'):[];}catch{return [];}};
export function useIssueReadings(all:ZoneIssue[],ready:boolean){
 const [seen,setSeen]=useState(saved);
 const store=(next:string[])=>{setSeen(next);try{localStorage.setItem(key(),JSON.stringify(next));}catch{/* Keeps working for this page. */}};
 const present=all.map(issue=>issue.key).join('\n');
 useEffect(()=>{if(!ready)return;const kept=seen.filter(k=>present.split('\n').includes(k));if(kept.length!==seen.length)store(kept);},[present,ready,seen]);
 return {open:all.filter(issue=>!seen.includes(issue.key)),folded:all.filter(issue=>seen.includes(issue.key)),
  fold:(...issues:ZoneIssue[])=>store([...new Set([...seen,...issues.map(issue=>issue.key)])]),
  unfold:(...issues:ZoneIssue[])=>store(seen.filter(k=>!issues.some(issue=>issue.key===k)))};
}

/** One quiet pill for everything wrong in this area. Nothing takes over the page. */
export function IssuePill({issues,onFold,onAppoint}:{issues:ZoneIssue[];onFold:(...issues:ZoneIssue[])=>void;onAppoint:(issue:ZoneIssue)=>void}){
 const [open,setOpen]=useState(false),id=useId();
 if(!issues.length)return null;
 return <div className="mz-issue" onKeyDown={event=>{if(event.key==='Escape'&&open){event.stopPropagation();setOpen(false);}}}>
  <button type="button" className="mz-issue-pill" aria-expanded={open} aria-controls={id} onClick={()=>setOpen(v=>!v)}><i aria-hidden/><span>{issues.length===1?t(issues[0].text,issues[0].count):t('{0} 件事要看一眼',issues.length)}</span><ChevronDown size={15} aria-hidden/></button>
  {open&&<div className="mz-issue-card" id={id} role="region" aria-label={t('要你看一眼')}><ul>{issues.map(issue=><li key={issue.key}>
   <div><strong>{t(issue.text,issue.count)}</strong><p>{t(issue.help)}</p></div>
   {issue.kind==='manager'&&<button type="button" onClick={()=>onAppoint(issue)}>{t('选择管理对话')}</button>}
   <button type="button" className="management-icon" aria-label={t('收起：{0}',t(issue.text,issue.count))} title={t('知道了')} onClick={()=>onFold(issue)}><X size={16} aria-hidden/></button>
  </li>)}</ul></div>}
 </div>;
}
export const issueZoneName=(issue:ZoneIssue)=>shortZoneName(issue.zone.name);
