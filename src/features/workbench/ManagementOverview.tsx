import {useMemo,useState,type DragEvent,type ReactNode} from 'react';
import {ArrowUpRight,ChevronDown,ChevronRight,LayoutList,Orbit,Plus,Search,X} from 'lucide-react';
import {t} from '../../i18n';
import {Avatar,Status,provider,stateLabel} from './managementParts';
import {groupZones,managerName,memberRows,overviewCounts,shortLabel,shortZoneName,type OverviewFilter,type ZoneIssue} from './managementOverviewModel';
import {tierOf} from './managementPresentation';
import type {ManagedConversation,ManagementSnapshot,ManagementZone} from './managementZoneApi';
import {ManagementMap} from './ManagementMap';
import '../../styles/management-overview.css';

export type Dragging={row:ManagedConversation;from:ManagementZone};
type Props={
 changed?:string; data:ManagementSnapshot;now:number;locked:boolean;selectedThread?:string;canDrag:boolean;narrow:boolean;
 menu:(zone:ManagementZone)=>ReactNode;pageMenu?:ReactNode;issues:ZoneIssue[];onFoldIssue:(issue:ZoneIssue)=>void;
 onOpenZone:(zone:ManagementZone)=>void;onFocus:(zone:ManagementZone,row:ManagedConversation,role:'MANAGER'|'MEMBER')=>void;
 onAdd:(zone:ManagementZone)=>void;onCreate:()=>void;onAppoint:(zone:ManagementZone)=>void;onReport:(zone:ManagementZone)=>void;
 onMove:(row:ManagedConversation,from:ManagementZone,to:ManagementZone)=>void;
};

/** The star map is the default on a computer; phones start with cards. The choice stays on this device. */
const LAYOUT_KEY='agbrio.management.overview';
function initialLayout(narrow:boolean):'MAP'|'CARDS'{try{const saved=localStorage.getItem(LAYOUT_KEY);if(saved==='MAP'||saved==='CARDS')return saved;}catch{/* Use the default. */}return narrow?'CARDS':'MAP';}
/** Every area at once, arranged by who reports to whom. Dropping a chat only opens the usual confirmation. */
export function ManagementOverview(props:Props){
 const {data,now,locked,onCreate}=props;
 const [query,setQuery]=useState(''),[filter,setFilter]=useState<OverviewFilter>('ALL'),[dragging,setDragging]=useState<Dragging|null>(null);
 const [layout,setLayoutState]=useState(()=>initialLayout(props.narrow)),[allIssues,setAllIssues]=useState(false);
 const setLayout=(next:'MAP'|'CARDS')=>{setLayoutState(next);try{localStorage.setItem(LAYOUT_KEY,next);}catch{/* Keeps working for this page. */}};
 const {groups,standalone}=useMemo(()=>groupZones(data.zones),[data]);
 const counts=overviewCounts(data,now),issues=props.issues,few=props.narrow?1:3;
 const q=query.trim().toLocaleLowerCase(),narrowing=Boolean(q)||filter!=='ALL';
 const hit=(row:ManagedConversation)=>`${row.label} ${provider(row)} ${row.cwd} ${row.threadId}`.toLocaleLowerCase().includes(q);
 const view=(zone:ManagementZone)=>{
  const whole=!q||zone.name.toLocaleLowerCase().includes(q)||Boolean(zone.manager&&hit(zone.manager));
  const rows=memberRows(zone,now).filter(({row,tone})=>(whole||hit(row))&&(filter==='ALL'||tone===filter));
  return {rows,visible:!narrowing||rows.length>0||(whole&&filter==='ALL')};
 };
 const card=(zone:ManagementZone,lead=false)=>{const {rows,visible}=view(zone);return visible?<ZoneCard key={zone.id} {...props} zone={zone} rows={rows} narrowing={narrowing} lead={lead} dragging={dragging} onDragging={setDragging}/>:null;};
 const shownGroups=groups.map(group=>({group,lead:card(group.lead,true),followers:group.followers.map(z=>card(z)).filter(Boolean)})).filter(g=>g.lead||g.followers.length);
 const shownStandalone=standalone.map(z=>card(z)).filter(Boolean);
 const chips:[OverviewFilter,string,number][]=[['ALL',t('全部'),counts.all],['RUNNING',t('执行中'),counts.running],['ATTENTION',t('要处理'),counts.attention]];
 return <div className="mo-overview" data-dragging={dragging?true:undefined}>
  <div className="mo-tools">
   <div className="mo-chips" role="group" aria-label={t('筛选执行对话')}>{chips.map(([id,label,n])=><button key={id} type="button" aria-pressed={filter===id} data-warn={id==='ATTENTION'&&n>0||undefined} onClick={()=>setFilter(id)}>{label}<b>{n}</b></button>)}</div>
   <label className="management-search mo-search"><Search size={17} aria-hidden/><input type="search" value={query} onChange={e=>setQuery(e.target.value)} placeholder={t('搜索管理区、对话或项目')} aria-label={t('搜索管理区、对话或项目')}/></label>
   <div className="mo-actions"><div className="mz-view" role="group" aria-label={t('显示方式')}><button type="button" aria-pressed={layout==='MAP'} onClick={()=>setLayout('MAP')}><Orbit size={17} aria-hidden/><span>{t('星图')}</span></button><button type="button" aria-pressed={layout==='CARDS'} onClick={()=>setLayout('CARDS')}><LayoutList size={17} aria-hidden/><span>{t('卡片')}</span></button></div>
   <button type="button" className="management-primary" disabled={locked} onClick={onCreate}><Plus size={17} aria-hidden/><span>{t('新建管理区')}</span></button>{props.pageMenu}</div>
  </div>
  {issues.length>0&&<section className="mo-issues" aria-label={t('要你看一眼')}><ul>{(allIssues?issues:issues.slice(0,few)).map(issue=><li key={issue.key}><button type="button" onClick={()=>props.onOpenZone(issue.zone)}><strong title={issue.zone.name}>{shortZoneName(issue.zone.name)}</strong><span>{t(issue.text,issue.count)}</span><ChevronRight size={16} aria-hidden/></button><button type="button" className="mo-fold" aria-label={t('收起：{0}',t(issue.text,issue.count))} title={t('知道了')} onClick={()=>props.onFoldIssue(issue)}><X size={15} aria-hidden/></button></li>)}</ul>{issues.length>few&&<button type="button" className="mo-more" aria-expanded={allIssues} onClick={()=>setAllIssues(v=>!v)}>{allIssues?t('收起'):t('还有 {0} 处',issues.length-few)}</button>}</section>}
  {layout==='MAP'?<ManagementMap {...props} zones={data.zones} filter={filter} matches={(row,zone)=>!q||zone.name.toLocaleLowerCase().includes(q)||hit(row)} dragging={dragging} onDragging={setDragging}/>:<>
  {shownGroups.map(({group,lead,followers})=><section key={group.lead.id} className="mo-group" aria-label={t('{0} 和向它汇报的管理区',shortZoneName(group.lead.name))}>
   {lead}{followers.length>0&&<div className="mo-followers" data-linked={lead?true:undefined}>{followers}</div>}
  </section>)}
  {shownStandalone.length>0&&<section className="mo-group">{shownGroups.length>0&&<h2 className="mo-heading">{t('不向其他区汇报')}</h2>}<div className="mo-followers">{shownStandalone}</div></section>}
  {!shownGroups.length&&!shownStandalone.length&&<div className="mo-none" role="status"><p>{q?t('没有匹配的管理区或对话。'):filter==='RUNNING'?t('当前没有正在执行的对话'):t('没有需要处理的对话。')}</p><button type="button" onClick={()=>{setQuery('');setFilter('ALL');}}>{t('显示全部')}</button></div>}
  </>}
 </div>;
}

function ZoneCard({zone,rows,narrowing,lead,data,now,locked,selectedThread,canDrag,dragging,onDragging,menu,onOpenZone,onFocus,onAdd,onAppoint,onReport,onMove,changed}:Props&{zone:ManagementZone;rows:ReturnType<typeof memberRows>;narrowing:boolean;lead:boolean;dragging:Dragging|null;onDragging:(value:Dragging|null)=>void}){
 const [expanded,setExpanded]=useState(false),[over,setOver]=useState(false);
 const name=shortZoneName(zone.name),active=rows.filter(m=>m.tone!=='QUIET'),quiet=rows.filter(m=>m.tone==='QUIET');
 const showQuiet=expanded||narrowing,accepts=Boolean(dragging&&dragging.from.id!==zone.id&&!locked);
 const paused=zone.reporting?.state==='PAUSED',backlog=zone.notificationDelivery?.receiverOnline?zone.notificationDelivery.pending:0;
 const drop=(event:DragEvent)=>{event.preventDefault();setOver(false);if(dragging&&accepts)onMove(dragging.row,dragging.from,zone);onDragging(null);};
 const member=({row,tone}:(typeof rows)[number])=>{const shown=tone==='CHECKING'?{...row,state:'UNKNOWN'}:row;return <li key={row.threadId}><button type="button" className="mo-member" data-tone={tone} draggable={canDrag&&!locked&&data.zones.length>1} onDragStart={event=>{event.dataTransfer.effectAllowed='move';event.dataTransfer.setData('text/plain',row.label);onDragging({row,from:zone});}} onDragEnd={()=>onDragging(null)} aria-pressed={selectedThread===row.threadId} title={`${row.label} · ${provider(row)}`} aria-label={`${t('执行对话')} · ${provider(row)} · ${row.label} · ${stateLabel(shown)}`} onClick={()=>onFocus(zone,row,'MEMBER')}><Avatar row={row}/><span className="mo-member-name">{shortLabel(row.label)}</span>{tone!=='QUIET'&&<Status row={shown}/>}</button></li>;};
 return <article className="mo-zone" data-changed={changed===zone.id||undefined} data-lead={lead||undefined} data-over={over&&accepts||undefined} data-accepts={accepts||undefined} aria-label={zone.name}
  onDragOver={event=>{if(!accepts)return;event.preventDefault();event.dataTransfer.dropEffect='move';setOver(true);}} onDragLeave={event=>{if(!event.currentTarget.contains(event.relatedTarget as Node|null))setOver(false);}} onDrop={drop}>
  <header><h3><button type="button" title={zone.name} onClick={()=>onOpenZone(zone)}>{name}<ChevronRight size={17} aria-hidden/></button></h3>{menu(zone)}</header>
  <div className="mo-seat">
   {zone.manager?<button type="button" className="mo-manager" aria-pressed={selectedThread===zone.manager.threadId} title={zone.manager.label} aria-label={`${t('管理对话')} · ${provider(zone.manager)} · ${zone.manager.label} · ${stateLabel(zone.manager)}`} onClick={()=>onFocus(zone,zone.manager!,'MANAGER')}><Avatar row={zone.manager}/><span>{managerName(zone.manager.label)===name?<strong>{t('管理对话')}</strong>:<><strong>{managerName(zone.manager.label)}</strong><small>{t('管理对话')}</small></>}</span>{tierOf(zone.manager)!=='QUIET'&&<Status row={zone.manager}/>}</button>
    :<button type="button" className="mo-vacant" disabled={locked} onClick={()=>onAppoint(zone)}><Plus size={17} aria-hidden/>{t('选择管理对话')}</button>}
   {backlog>0&&<p className="mo-note">{t('{0} 条通知排队等它接收',backlog)}</p>}
   {paused&&<button type="button" className="mo-report" data-paused disabled={locked} onClick={()=>onReport(zone)}><ArrowUpRight size={15} aria-hidden/>{t('向上报告已暂停')}</button>}
  </div>
  <div className="mo-work">
   {accepts?<p className="mo-drop">{t('松手，转到{0}',name)}</p>:null}
   {active.length>0&&<ul>{active.map(member)}</ul>}
   {showQuiet&&quiet.length>0&&<ul>{quiet.map(member)}</ul>}
   {!rows.length&&<p className="mo-note">{t('还没有执行对话')}</p>}
   <div className="mo-foot">{quiet.length>0&&!narrowing&&<button type="button" aria-expanded={expanded} onClick={()=>setExpanded(v=>!v)}><ChevronDown size={16} aria-hidden/>{expanded?t('收起空闲对话'):t('{0} 条空闲',quiet.length)}</button>}<button type="button" className="mo-add" disabled={locked||!zone.managerId} aria-label={t('给{0}添加执行对话',name)} onClick={()=>onAdd(zone)}><Plus size={16} aria-hidden/>{t('添加')}</button></div>
  </div>
 </article>;
}
