import {useRef,useState,type ReactNode} from 'react';
import {MoreHorizontal} from 'lucide-react';
import {FloatingMenu} from '../../components/FloatingMenu';
import {t} from '../../i18n';
import {ConversationAvatar} from './ConversationHome';
import {tierOf} from './managementPresentation';
import {threadProviderLabel,threadAvatarKind} from './watchPresentation';
import type {ManagedConversation} from './managementZoneApi';

export const provider=(row:ManagedConversation)=>threadProviderLabel(row.threadId);
export const stateLabel=(row:ManagedConversation)=>!row.available?(row.provider==='CLAUDE_CODE'?t('窗口未连接'):t('暂时无法读取')):['RUNNING','THINKING'].includes(row.state)?t('执行中'):['ACTION_REQUIRED','WAITING_DECISION'].includes(row.state)?t('等你确认'):row.state==='INTERRUPTED'?t('执行中断'):['INCOMPLETE','UNKNOWN'].includes(row.state)?t('执行状态待确认'):['FAILED','CANCELLED'].includes(row.state)?t('需要处理'):['RESULT_READY','COMPLETE'].includes(row.state)?t('本轮已结束'):t('空闲');
export function Avatar({row}:{row:ManagedConversation}){return <ConversationAvatar id={row.threadId} kind={threadAvatarKind(row.threadId)}/>;}
export function Status({row}:{row:ManagedConversation}){return <span className="mz-status" data-tier={tierOf(row)}><i aria-hidden/>{stateLabel(row)}</span>;}
export function Menu({label,children}:{label:string;children:(close:()=>void)=>ReactNode}){
 const [open,setOpen]=useState(false),[startAtEnd,setStartAtEnd]=useState(false),trigger=useRef<HTMLButtonElement>(null);
 const close=()=>{setOpen(false);trigger.current?.focus({preventScroll:true});};
 return <div className="mz-menu"><button ref={trigger} type="button" className="management-icon" aria-label={label} aria-expanded={open} aria-haspopup="menu" onClick={()=>{setStartAtEnd(false);setOpen(v=>!v);}} onKeyDown={event=>{if(!open&&['ArrowDown','ArrowUp'].includes(event.key)){event.preventDefault();setStartAtEnd(event.key==='ArrowUp');setOpen(true);}}}><MoreHorizontal size={19} aria-hidden/></button><FloatingMenu open={open} label={label} anchor={()=>trigger.current?.getBoundingClientRect()??null} align="end" startAtEnd={startAtEnd} focusTarget={trigger} onClose={()=>setOpen(false)}>{children(close)}</FloatingMenu></div>;
}
