import {tierOf} from './managementPresentation';
import {claimsExecution,observationExpired} from './observationFreshness';
import type {ManagedConversation,ManagementSnapshot,ManagementZone} from './managementZoneApi';

/** Read-only projections for the all-areas view. Nothing here routes, sends or grants. */
export type Tone='ATTENTION'|'RUNNING'|'CHECKING'|'QUIET';
export type OverviewFilter='ALL'|'RUNNING'|'ATTENTION';
export type ZoneGroup={lead:ManagementZone;followers:ManagementZone[]};
export type ZoneIssueKind='manager'|'auth'|'offline'|'expiring'|'failed'|'exhausted'|'stalled';
export type ZoneIssue={key:string;kind:ZoneIssueKind;zone:ManagementZone;text:string;help:string;count?:number};
/** One plain sentence: what to do about it. */
const HELP:Record<ZoneIssueKind,string>={
 manager:'选一条对话当管理，执行对话的结果就有人接。',
 auth:'到设置的“连接”里重新连接 Claude Code，再在原管理对话空闲时运行 /reload-plugins。',
 expiring:'到设置的“连接”里重新连接 Claude Code，就能续期。',
 offline:'在 Claude 里打开这条管理对话就会恢复。通知都留着，不会重复发送。',
 failed:'打开管理对话看看它是否还在工作。通知都留着，不会重复发送。',
 exhausted:'打开原对话核对这几条结果，系统不会再自动补发。',
 stalled:'执行对话已经交付或卡住，打开管理对话催一下。',
};

/** Handover notes in a trailing bracket stay in the tooltip; the name itself is never changed. */
export function shortZoneName(name:string){
 const main=name.replace(/\s*[（(][^（）()]*[）)]\s*$/,'').trim();
 return main.length>=2?main:name;
}
/** Drops machine-readable task slugs such as [t-ai-search-1220]; human-written brackets stay. */
export function shortLabel(label:string){
 const main=label.replace(/^(?:\s*\[[A-Za-z0-9_.:-]+\])+\s*/,'').trim();
 return main||label;
}
/** The seat already says who manages, so its name drops the "· 管理" suffix and handover notes. */
export function managerName(label:string){
 return shortZoneName(shortLabel(label).replace(/\s*·\s*管理\s*$/,''));
}
export function toneOf(row:ManagedConversation,now:number):Tone{
 if(row.available&&claimsExecution(row.state)&&observationExpired(row.checkedAt,now))return 'CHECKING';
 return tierOf(row);
}
const rank:Record<Tone,number>={ATTENTION:0,RUNNING:1,CHECKING:2,QUIET:3};
export function memberRows(zone:ManagementZone,now:number){
 return zone.members.flatMap(({conversation})=>conversation?[{row:conversation,tone:toneOf(conversation,now)}]:[]).sort((a,b)=>rank[a.tone]-rank[b.tone]);
}
/** The area this one reports to, only while that area still exists. */
export function reportTarget(zone:ManagementZone,zones:ManagementZone[]){
 const link=zone.reporting;
 return link&&link.mode!=='OFF'&&link.targetZoneId&&link.targetZoneId!==zone.id?zones.find(z=>z.id===link.targetZoneId):undefined;
}
/** Groups areas under the area they finally report to. A malformed loop falls back to standalone areas. */
export function groupZones(zones:ManagementZone[]):{groups:ZoneGroup[];standalone:ManagementZone[]}{
 const rootOf=(zone:ManagementZone)=>{
  const seen=new Set([zone.id]);let current=zone;
  for(;;){const next=reportTarget(current,zones);if(!next)return current;if(seen.has(next.id))return zone;seen.add(next.id);current=next;}
 };
 const followers=new Map<string,ManagementZone[]>();
 for(const zone of zones){const root=rootOf(zone);if(root.id!==zone.id)followers.set(root.id,[...(followers.get(root.id)??[]),zone]);}
 const following=new Set([...followers.values()].flat().map(z=>z.id));
 return {groups:zones.filter(z=>followers.has(z.id)&&!following.has(z.id)).map(lead=>({lead,followers:followers.get(lead.id)!})),standalone:zones.filter(z=>!followers.has(z.id)&&!following.has(z.id))};
}
export function overviewCounts(data:ManagementSnapshot,now:number){
 const tones=data.zones.flatMap(z=>memberRows(z,now).map(m=>m.tone));
 return {all:tones.length,running:tones.filter(tone=>tone==='RUNNING').length,attention:tones.filter(tone=>tone==='ATTENTION').length};
}
/** One short line per real delivery problem. The area page keeps the full explanation. */
export function zoneIssues(zones:ManagementZone[],now:number):ZoneIssue[]{
 return zones.flatMap(zone=>{
  const found:ZoneIssue[]=[],add=(kind:ZoneIssueKind,text:string,count?:number)=>found.push({key:`${zone.id}:${kind}`,kind,zone,text,help:HELP[kind],count});
  const d=zone.notificationDelivery;
  if(!zone.managerId)add('manager','还没有管理对话，执行对话的结果没人接');
  if(d?.blocker==='CLAUDE_CONNECTION_REVOKED')add('auth','Claude 插件授权已撤销，通知送不到');
  else if(['CLAUDE_CONNECTION_EXPIRED','CLAUDE_PUBLISHER_RELOAD_REQUIRED'].includes(d?.blocker??''))add('auth','Claude 插件授权已过期，通知送不到');
  else if(d&&!d.receiverOnline&&d.pending+d.unconfirmed>0)add('offline','通知接收离线，{0} 条在等',d.pending+d.unconfirmed);
  else if(d?.expiresAt!=null&&d.expiresAt>now&&d.expiresAt-now<=86_400_000)add('expiring','Claude 插件授权 24 小时内到期');
  if((zone.failedNoticesCount??0)>0)add('failed','{0} 条通知多次补发仍未送达',zone.failedNoticesCount);
  if(d?.exhausted)add('exhausted','{0} 条上报要核对原对话',d.exhausted);
  if(zone.managerStalled)add('stalled','管理对话超过 10 分钟没有响应交付');
  return found;
 });
}
export type MapNode={zone:ManagementZone;x:number;y:number;lead:boolean;members:ReturnType<typeof memberRows>};
export type MapLink={from:string;to:string;paused:boolean};
/** Places every area as one small system: x is a percentage of the width, y is in pixels.
 * Areas that report to someone circle the area they finally report to; the rest line up below. */
export function overviewMap(zones:ManagementZone[],now:number,width:number){
 const {groups,standalone}=groupZones(zones),nodes:MapNode[]=[],narrow=width<680,columns=narrow?2:Math.min(4,Math.floor(width/232));
 const lead={h:300},tile=narrow?{h:206}:{h:236};
 const put=(zone:ManagementZone,x:number,y:number,isLead=false)=>nodes.push({zone,x,y,lead:isLead,members:memberRows(zone,now)});
 const rows=(list:ManagementZone[],top:number)=>{list.forEach((zone,i)=>{const row=Math.floor(i/columns),inRow=Math.min(columns,list.length-row*columns);put(zone,(i%columns+.5)*100/inRow,top+row*tile.h+tile.h/2);});return top+Math.ceil(list.length/columns)*tile.h;};
 let y=0;
 for(const group of groups){
  const n=group.followers.length;
  // Below full width, or past eight followers, plain rows stay readable.
  if(width<840||n>8){put(group.lead,50,y+lead.h/2,true);y=rows(group.followers,y+lead.h+16)+24;continue;}
  // One or two sit beside the lead; more form a ring tall enough that nobody touches the lead.
  const ry=[0,0,0,254,172,254,232,270,286][n];
  const spots=group.followers.map((_,i)=>{const angle=n===1?0:n===2?(i?0:Math.PI):-Math.PI/2+Math.PI/n+i*2*Math.PI/n;return {x:50+36*Math.cos(angle),y:ry*Math.sin(angle)};});
  const top=Math.max(lead.h/2,...spots.map(p=>tile.h/2-p.y)),height=top+Math.max(lead.h/2,...spots.map(p=>p.y+tile.h/2));
  put(group.lead,50,y+top,true);group.followers.forEach((zone,i)=>put(zone,spots[i].x,y+top+spots[i].y));
  y+=height+24;
 }
 const separate=groups.length>0&&standalone.length>0?y:null;
 if(standalone.length)y=rows(standalone,y+(separate==null?0:40));
 const links:MapLink[]=zones.flatMap(zone=>{const to=reportTarget(zone,zones);return to&&nodes.some(n=>n.zone.id===to.id)?[{from:zone.id,to:to.id,paused:zone.reporting?.state==='PAUSED'}]:[];});
 return {nodes,links,height:Math.max(y,tile.h),separate};
}
/** Members sit on one ring around their manager; overflow is counted instead of shrinking faces. */
export function ring(count:number,limit:number){
 const shown=count>limit?limit-1:count,slots=shown+(count>shown?1:0);
 return {shown,extra:count-shown,points:Array.from({length:slots},(_,i)=>{const angle=-Math.PI/2+i*2*Math.PI/Math.max(slots,1);return {x:Math.cos(angle),y:Math.sin(angle)};})};
}
