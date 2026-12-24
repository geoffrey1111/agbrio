import {useEffect,useRef,useState,type CSSProperties,type DragEvent,type ReactNode} from 'react';
import {Plus} from 'lucide-react';
import {t} from '../../i18n';
import {Avatar,provider,stateLabel} from './managementParts';
import {overviewMap,reportTarget,ring,shortLabel,shortZoneName,type MapNode,type OverviewFilter} from './managementOverviewModel';
import type {Dragging} from './ManagementOverview';
import type {ManagedConversation,ManagementZone} from './managementZoneApi';

type Props={
 changed?:string;
 zones:ManagementZone[];now:number;locked:boolean;canDrag:boolean;selectedThread?:string;
 filter:OverviewFilter;matches:(row:ManagedConversation,zone:ManagementZone)=>boolean;
 dragging:Dragging|null;onDragging:(value:Dragging|null)=>void;menu:(zone:ManagementZone)=>ReactNode;
 onOpenZone:(zone:ManagementZone)=>void;onFocus:(zone:ManagementZone,row:ManagedConversation,role:'MANAGER'|'MEMBER')=>void;
 onAppoint:(zone:ManagementZone)=>void;onMove:(row:ManagedConversation,from:ManagementZone,to:ManagementZone)=>void;
};
/** The whole organisation on one chart: managers in the middle of their own ring, lines for who reports to whom. */
export function ManagementMap(props:Props){
 const box=useRef<HTMLDivElement>(null),[width,setWidth]=useState(1100);
 useEffect(()=>{const element=box.current;if(!element||typeof ResizeObserver==='undefined')return;const observer=new ResizeObserver(entries=>{const next=Math.round(entries[0].contentRect.width);if(next)setWidth(next);});observer.observe(element);return()=>observer.disconnect();},[]);
 const {nodes,links,height,separate}=overviewMap(props.zones,props.now,width),compact=width<680;
 const at=(id:string)=>nodes.find(node=>node.zone.id===id)!;
 return <div ref={box} className="mm-map" style={{height}} data-dragging={props.dragging?true:undefined}>
  <svg className="mm-lines" width="100%" height={height} aria-hidden>{links.map(link=>{const a=at(link.from),b=at(link.to);return <line key={link.from} x1={`${a.x}%`} y1={a.y} x2={`${b.x}%`} y2={b.y} data-paused={link.paused||undefined}/>;})}</svg>
  {separate!=null&&<h2 className="mo-heading mm-separate" style={{top:separate}}>{t('不向其他区汇报')}</h2>}
  <ul>{nodes.map(node=><System key={node.zone.id} {...props} node={node} compact={compact}/>)}</ul>
 </div>;
}
function System({node,compact,zones,locked,canDrag,selectedThread,filter,matches,dragging,onDragging,menu,onOpenZone,onFocus,onAppoint,onMove,changed}:Props&{node:MapNode;compact:boolean}){
 const [over,setOver]=useState(false),{zone,members,lead}=node,name=shortZoneName(zone.name),target=reportTarget(zone,zones);
 const accepts=Boolean(dragging&&dragging.from.id!==zone.id&&!locked),radius=lead?122:compact?66:88;
 const {shown,extra,points}=ring(members.length,lead?18:compact?10:13),running=members.filter(m=>m.tone==='RUNNING').length,attention=members.filter(m=>m.tone==='ATTENTION').length;
 const drop=(event:DragEvent)=>{event.preventDefault();setOver(false);if(dragging&&accepts)onMove(dragging.row,dragging.from,zone);onDragging(null);};
 const spot=(i:number):CSSProperties=>({'--x':`${points[i].x*radius}px`,'--y':`${points[i].y*radius}px`} as CSSProperties);
 return <li className="mm-system" data-changed={changed===zone.id||undefined} data-lead={lead||undefined} data-accepts={accepts||undefined} data-over={over&&accepts||undefined} style={{left:`${node.x}%`,top:node.y}} aria-label={target?`${zone.name} · ${t('向 {0} 汇报',shortZoneName(target.name))}`:zone.name}
  onDragOver={event=>{if(!accepts)return;event.preventDefault();event.dataTransfer.dropEffect='move';setOver(true);}} onDragLeave={event=>{if(!event.currentTarget.contains(event.relatedTarget as Node|null))setOver(false);}} onDrop={drop}>
  <div className="mm-core">
   {zone.manager?<button type="button" className="mm-manager" aria-pressed={selectedThread===zone.manager.threadId} title={zone.manager.label} aria-label={`${t('管理对话')} · ${provider(zone.manager)} · ${zone.manager.label} · ${stateLabel(zone.manager)}`} onClick={()=>onFocus(zone,zone.manager!,'MANAGER')}><Avatar row={zone.manager}/></button>
    :<button type="button" className="mm-vacant" disabled={locked} aria-label={`${name} · ${t('选择管理对话')}`} title={t('选择管理对话')} onClick={()=>onAppoint(zone)}><Plus size={20} aria-hidden/></button>}
   <button type="button" className="mm-name" title={zone.name} onClick={()=>onOpenZone(zone)}>{name}</button>
   <small data-tone={attention?'ATTENTION':running?'RUNNING':undefined}>{attention?t('{0} 条要处理',attention):running?t('{0} 条在跑',running):members.length?t('{0} 条空闲',members.length):t('还没有执行对话')}</small>
  </div>
  {members.slice(0,shown).map(({row,tone},i)=><button key={row.threadId} type="button" className="mm-member" data-tone={tone} data-dim={!matches(row,zone)||filter!=='ALL'&&tone!==filter||undefined} style={spot(i)} draggable={canDrag&&!locked&&zones.length>1}
   onDragStart={event=>{event.dataTransfer.effectAllowed='move';event.dataTransfer.setData('text/plain',row.label);onDragging({row,from:zone});}} onDragEnd={()=>onDragging(null)}
   aria-pressed={selectedThread===row.threadId} aria-label={`${t('执行对话')} · ${provider(row)} · ${row.label} · ${stateLabel(tone==='CHECKING'?{...row,state:'UNKNOWN'}:row)}`} onClick={()=>onFocus(zone,row,'MEMBER')}><Avatar row={row}/><span className="mm-tip" aria-hidden>{shortLabel(row.label)}</span></button>)}
  {extra>0&&<button type="button" className="mm-member mm-extra" style={spot(shown)} aria-label={t('查看全部 {0} 条成员',members.length)} onClick={()=>onOpenZone(zone)}>+{extra}</button>}
  <div className="mm-menu">{menu(zone)}</div>
 </li>;
}
