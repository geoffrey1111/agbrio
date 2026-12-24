import {useEffect,useState,type ReactNode,type RefObject} from 'react';
import {Bell,ChevronDown,Gauge,Plug,SlidersHorizontal,Smartphone} from 'lucide-react';
import {t} from '../../i18n';

/** Five short pages. One is on screen at a time; the others stay mounted so drafts and readings survive. */
export const settingsGroups=[
 ['CONNECTIONS','连接',Plug],
 ['DEVICES','手机',Smartphone],
 ['NOTIFY','通知',Bell],
 ['USAGE','用量',Gauge],
 ['GENERAL','通用',SlidersHorizontal],
] as const;
export type SettingsGroup=typeof settingsGroups[number][0];
export const settingsAnchor=(id:SettingsGroup)=>`settings-${id.toLowerCase()}`;

export function useSettingsIndex(active:boolean,scroller:RefObject<HTMLElement|null>,groups:SettingsGroup[]){
 const [chosen,setChosen]=useState<SettingsGroup|null>(null);
 const [request,setRequest]=useState<{id:SettingsGroup;target?:string}|null>(null);
 const current=chosen&&groups.includes(chosen)?chosen:groups[0];
 useEffect(()=>{if(!active||!request||current!==request.id)return;const root=scroller.current;if(!root)return;
  root.scrollTop=0;
  const target=request.target?root.querySelector<HTMLElement>(`#${request.target}`):null;
  if(target){if(target instanceof HTMLDetailsElement)target.open=true;root.scrollTop+=target.getBoundingClientRect().top-root.getBoundingClientRect().top-16;}
  (target?.querySelector<HTMLElement>('summary,h3')??root.querySelector<HTMLElement>(`#${settingsAnchor(request.id)} h2`))?.focus({preventScroll:true});
  setRequest(null);
 },[active,current,request,scroller]);
 return {current,jump:(id:SettingsGroup,target?:string)=>{setChosen(id);setRequest({id,target});}};
}

export function SettingsJumpNav({groups,current,jump,compact=false,children}:{children?:ReactNode;groups:SettingsGroup[];current:SettingsGroup;jump:(id:SettingsGroup)=>void;compact?:boolean}){
 return <nav className={compact?'settings-jump-compact':'v7-settings-nav settings-jump'} aria-label={t('设置分类')}>
  {!compact&&<div className="settings-jump-title">{t('设置')}</div>}
  {settingsGroups.filter(([id])=>groups.includes(id)).map(([id,label,Icon])=><a key={id} href={`#${settingsAnchor(id)}`} aria-current={current===id?'page':undefined} onClick={e=>{e.preventDefault();jump(id);}}><Icon size={17} aria-hidden/><span>{t(label)}</span></a>)}
  {children}
 </nav>;
}

export function SettingsIndexGroup({id,current,children}:{id:SettingsGroup;current:SettingsGroup;children:ReactNode}){
 const [,label]=settingsGroups.find(([key])=>key===id)!;
 return <section id={settingsAnchor(id)} data-settings-group={id} className="settings-index-group" aria-labelledby={`${settingsAnchor(id)}-title`} hidden={id!==current}>
  <h2 id={`${settingsAnchor(id)}-title`} tabIndex={-1}>{t(label)}</h2>
  <div className="settings-group-body">{children}</div>
 </section>;
}

export type SettingsTone='ok'|'need'|'muted';
/** One line per thing: its name, how it is doing, and everything else behind a click. */
export function SettingsFold({id,label,detail,icon,status,tone='muted',attention=false,children}:{id?:string;label:string;detail?:string;icon:ReactNode;status?:string;tone?:SettingsTone;attention?:boolean;children:ReactNode}){
 const [opened,setOpened]=useState(attention);
 useEffect(()=>{if(attention)setOpened(true);},[attention]);
 return <details id={id} className="settings-fold" open={attention||undefined} onToggle={event=>{if(event.currentTarget.open)setOpened(true);}}>
  <summary>{icon}<strong>{label}</strong>{detail&&<small>{detail}</small>}{status&&<span className="v7-set-status" data-tone={tone}>{status}</span>}<ChevronDown size={18} aria-hidden/></summary>
  {opened&&<div className="settings-fold-body">{children}</div>}
 </details>;
}
