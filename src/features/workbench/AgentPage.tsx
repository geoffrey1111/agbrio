import {useState,type ReactNode} from 'react';
import {ChevronDown,CircleCheck,CircleDashed,LoaderCircle,TriangleAlert} from 'lucide-react';
import {t} from '../../i18n';

/** After a one-press step, the list beside the page reads again at once instead of on its next turn. */
export const AGENTS_CHANGED='starling-agents-changed';
export const agentsChanged=()=>window.dispatchEvent(new Event(AGENTS_CHANGED));

export type AgentTone='ok'|'todo'|'busy'|'bad';
const marks={ok:CircleCheck,todo:CircleDashed,busy:LoaderCircle,bad:TriangleAlert};
/** Every agent page opens with this: whether it works, and the one thing left to press, if any. */
export function AgentState({tone,title,note,children}:{tone:AgentTone;title:string;note?:string;children?:ReactNode}){
 const Mark=marks[tone];
 return <div className="agent-state" data-tone={tone}><Mark size={20} className={tone==='busy'?'v4-progress-spinner':undefined} aria-hidden/><div role={tone==='bad'?'alert':'status'}><h4>{title}</h4>{note&&<p>{note}</p>}</div>{children&&<div className="agent-state-actions">{children}</div>}</div>;
}
/** A choice that is saved by the press itself. */
export function AgentSwitch({label,note,checked,disabled,onChange}:{label:string;note?:string;checked:boolean;disabled?:boolean;onChange:(next:boolean)=>void}){
 return <label className="agent-switch"><span><strong>{label}</strong>{note&&<small>{note}</small>}</span><input type="checkbox" role="switch" aria-label={label} checked={checked} disabled={disabled} onChange={event=>onChange(event.target.checked)}/></label>;
}
/** Everything that works without the owner knowing about it. Nothing in here has to be opened. */
export function AgentMore({label,children}:{label?:string;children:ReactNode}){
 const [opened,setOpened]=useState(false);
 return <details className="agent-page-more" onToggle={event=>{if(event.currentTarget.open)setOpened(true);}}><summary>{label??t('更多')}<ChevronDown size={16} aria-hidden/></summary>{opened&&<div className="agent-page-more-body">{children}</div>}</details>;
}
