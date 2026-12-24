import type {ManagementApi,ManagementSnapshot} from '../workbench/managementZoneApi';
import {SETUP_AGENTS,agentOf,type SetupAgent} from './firstRunModel';
import type {FirstRunApi} from './firstRunApi';

export type TeamRow={id:string;label:string;agent:string;folder:string;at:number};
export type TeamDirectory={rows:TeamRow[];zones:{id:string;name:string}[]};
const folderName=(path?:string|null)=>path?.split(/[\\/]/).filter(Boolean).at(-1)??'';

/** Native lists use seconds, watched conversations milliseconds. */
const millis=(value?:number|null)=>!value?0:value<1e11?value*1000:value;

/** Everything that could join a new team. Conversations that already have an area stay where they are. */
export async function readTeamDirectory(api:FirstRunApi,agents:SetupAgent[]):Promise<TeamDirectory>{
 const [found,areas]=await Promise.allSettled([api.candidates?.(agents)??Promise.resolve([]),api.management?.read()??Promise.resolve(null)]);
 if(found.status==='rejected'&&(areas.status==='rejected'||!areas.value))throw found.reason;
 const snapshot=areas.status==='fulfilled'?areas.value:null;
 const taken=new Set(snapshot?.zones.flatMap(zone=>[zone.managerId??'',...zone.members.map(m=>m.threadId)])??[]);
 const rows=new Map<string,TeamRow>();
 for(const row of found.status==='fulfilled'?found.value:[]){const agent=agentOf(row.id);if(agent)rows.set(row.id,{id:row.id,label:row.label,agent,folder:row.projectLabel??folderName(row.projectProvenance),at:millis(row.recencyAt)});}
 for(const row of snapshot?.candidates??[]){const agent=agentOf(row.threadId);if(agent&&!rows.has(row.threadId))rows.set(row.threadId,{id:row.threadId,label:row.label,agent,folder:folderName(row.cwd),at:millis(row.lastActivityAt)});}
 return {rows:[...rows.values()].filter(row=>((agents as string[]).includes(row.agent)||!(SETUP_AGENTS as string[]).includes(row.agent))&&!taken.has(row.id)).sort((a,b)=>b.at-a.at),zones:snapshot?.zones.map(zone=>({id:zone.id,name:zone.name}))??[]};
}

export type TeamPlan={name:string;managerId:string;memberIds:string[]};
/** Creates the area, then adds one conversation at a time. Every write keeps its request id, and each
 * attempt first reads what already exists, so pressing the button again finishes the rest instead of repeating it. */
export async function buildTeam(api:FirstRunApi,plan:TeamPlan,requests:Map<string,string>,review:boolean):Promise<{zoneId:string}>{
 const management=api.management;if(!management)throw Error('SETUP_READ_UNAVAILABLE');
 const request=(key:string)=>{let id=requests.get(key);if(!id){id=crypto.randomUUID();requests.set(key,id);}return id;};
 const known=(snapshot:ManagementSnapshot,id:string)=>snapshot.candidates.find(row=>row.threadId===id);
 async function follow(id:string){
  if((await api.watches?.()??[]).some(row=>row.threadId===id&&row.enabled))return;
  if(review)throw Error('SETUP_WATCH_UNCONFIRMED');
  await api.watch!(id);
 }
 let snapshot=await management.read(),zone=snapshot.zones.find(row=>row.managerId===plan.managerId);
 if(!zone){
  if(!known(snapshot,plan.managerId))await follow(plan.managerId);
  await management.change({requestId:request(`CREATE:${plan.managerId}:${plan.name}`),action:'CREATE',name:plan.name,managerId:plan.managerId});
  snapshot=await management.read();zone=snapshot.zones.find(row=>row.managerId===plan.managerId);
  if(!zone)throw Error('SETUP_TEAM_UNCONFIRMED');
 }
 const zoneId=zone.id;
 for(const id of plan.memberIds){
  if(zone!.members.some(row=>row.threadId===id))continue;
  if(!known(snapshot,id)?.watchEnabled){await follow(id);snapshot=await management.read();zone=snapshot.zones.find(row=>row.id===zoneId);}
  const row=known(snapshot,id);if(!zone||!row)throw Error('SETUP_TEAM_UNCONFIRMED');
  await management.change({requestId:request(`ADD:${zoneId}:${id}:${zone.revision}`),action:'ADD',zoneId,revision:zone.revision,threadId:id,generation:row.generation});
  snapshot=await management.read();zone=snapshot.zones.find(item=>item.id===zoneId);
  if(!zone?.members.some(item=>item.threadId===id))throw Error('SETUP_TEAM_UNCONFIRMED');
 }
 return {zoneId};
}
export type {ManagementApi};

/** A new manager conversation is requested once. Its id is saved first so a restart can only look it up. */
const CREATION_KEY='agbrio.setup-manager-creation.v1';
export const readManagerCreation=()=>{try{const id=localStorage.getItem(CREATION_KEY);return id&&/^[\w-]{8,64}$/.test(id)?id:null;}catch{return null;}};
export const writeManagerCreation=(id:string|null)=>{if(id)localStorage.setItem(CREATION_KEY,id);else try{localStorage.removeItem(CREATION_KEY);}catch{/* Nothing left to clear. */}};
