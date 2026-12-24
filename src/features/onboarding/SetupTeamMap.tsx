import type {CSSProperties} from 'react';
import {t} from '../../i18n';
import {ConversationAvatar} from '../workbench/ConversationHome';
import type {SetupAgent} from './firstRunModel';
import './setup-map.css';

export type TeamNode={id:string;label:string;agent:SetupAgent};
const kind={CODEX:'codex',CLAUDE_CODE:'claude',ANTIGRAVITY:'antigravity'} as const;
const SHOWN=8;
/** Members sit evenly on one ring and mirror each other left to right. */
export function ring(count:number){return Array.from({length:count},(_,index)=>{const angle=(count%2?-90:-90+180/count)+index*360/count;return {x:50+38*Math.cos(angle*Math.PI/180),y:50+37*Math.sin(angle*Math.PI/180)};}).map(p=>({x:Math.round(p.x*100)/100,y:Math.round(p.y*100)/100}));}

export function SetupTeamMap({manager,members,emptyManager,complete=false}:{complete?:boolean;manager:TeamNode|null;members:TeamNode[];emptyManager:string}){
 const shown=members.slice(0,SHOWN),places=ring(shown.length||2);
 return <figure className="setup-map" data-complete={complete||undefined} aria-label={t('团队预览')}>
  <svg viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden><ellipse cx="50" cy="50" rx="38" ry="37"/>{places.map((p,index)=><line key={index} x1="50" y1="50" x2={p.x} y2={p.y} data-empty={!shown.length||undefined}/>)}</svg>
  <div className="setup-node" data-lead data-empty={!manager||undefined} style={{left:'50%',top:'50%'}}>{manager?<ConversationAvatar key={manager.id} id={manager.id} kind={kind[manager.agent]}/>:<i aria-hidden/>}<strong title={manager?.label}>{manager?.label??emptyManager}</strong>{manager&&<small>{t("管理")}</small>}</div>
  {shown.length?shown.map((node,index)=><div key={node.id} className="setup-node" style={{left:`${places[index].x}%`,top:`${places[index].y}%`,'--i':complete?index:0} as CSSProperties}><ConversationAvatar id={node.id} kind={kind[node.agent]}/><span title={node.label}>{node.label}</span></div>):places.map((p,index)=><div key={index} className="setup-node" data-empty style={{left:`${p.x}%`,top:`${p.y}%`}} aria-hidden><i/><span>{t('执行')}</span></div>)}
  {members.length>SHOWN&&<figcaption>{t('还有 {0} 条',members.length-SHOWN)}</figcaption>}
 </figure>;
}
