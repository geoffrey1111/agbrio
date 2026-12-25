import {useCallback,useEffect,useState} from 'react';
import {invoke,isTauri} from '@tauri-apps/api/core';
import {SETUP_AGENTS,agentName,type SetupAgent} from './firstRunModel';
import {ACP_AGENTS,addedLabel} from '../workbench/acpAgents';
import {agentRules,readHarness,type AgentRules} from './starterHarness';

/** What is on this computer. Only installation and sign-in are read, never an account or a conversation. */
export type FoundAgent={id:string;installed:boolean;version:string|null;signedIn:boolean|null;installing:boolean;source:'NPM'|'WINGET'|'PAGE'|'ADDED';package:string|null;page:string;/** Its window app is here, but not the command line Starling hands work to. */windowOnly?:boolean;/** Only for an app the owner added. */command?:string};
export const isOwn=(row:FoundAgent)=>row.source==='ADDED';
export type RulesState='CURRENT'|'OUTDATED'|'EDITED'|'MISSING'|'UNSUPPORTED';
/** `state` is one of RulesState, or the reason the file could not be read or written. */
export type RulesRow={id:string;state:RulesState|string;skills:'CURRENT'|'OUTDATED'|'EDITED'|'MISSING';path:string|null};
export type AgentSetupApi={scan:()=>Promise<FoundAgent[]>;install:(id:string)=>Promise<FoundAgent>;open:(id:string,page:boolean)=>Promise<void>;addOwn:(name:string,command:string)=>Promise<string>;removeOwn:(id:string)=>Promise<void>;rules:(rules:AgentRules)=>Promise<RulesRow[]>;applyRules:(agents:string[],rules:AgentRules)=>Promise<RulesRow[]>;removeRules:()=>Promise<void>};
export const desktopAgentSetup:AgentSetupApi={
 scan:()=>invoke('agent_setup_scan'),install:id=>invoke('agent_setup_install',{id}),open:(id,page)=>invoke('agent_setup_open',{id,page}),
 addOwn:(name,command)=>invoke('added_agent_save',{name,command}),removeOwn:id=>invoke('added_agent_remove',{id}),
 rules:rules=>invoke('agent_rules_status',{rules}),applyRules:(agents,rules)=>invoke('agent_rules_apply',{agents,rules}),removeRules:()=>invoke('agent_rules_remove'),
};

export const NODE='NODE';
const names:Record<string,string>={...Object.fromEntries(ACP_AGENTS.map(agent=>[agent.id,agent.label])),...agentName,PI:'Pi'};
export const nameOf=(id:string)=>names[id]??addedLabel(id)??id;
/** Starling is connected to these as a main agent. Every app in the ACP table can be handed work too. */
export const isLead=(id:string):id is SetupAgent=>SETUP_AGENTS.includes(id as SetupAgent);
export const siteOf=(page:string)=>{try{const url=new URL(page);return url.host.replace(/^www\./,'')+url.pathname.replace(/\/$/,'');}catch{return page;}};
export const rulesWritten=(row:RulesRow)=>row.state==='CURRENT';

/** Platforms the owner had the rules written to. They are kept up to date; nobody else is touched. */
const APPLIED='agbrio.harness.applied.v1';
export function appliedAgents():string[]{try{const value=JSON.parse(localStorage.getItem(APPLIED)??'[]');return Array.isArray(value)?value.filter((id:unknown):id is string=>typeof id==='string'&&/^[A-Z_]{2,24}$/.test(id)):[];}catch{return [];}}
export function rememberApplied(ids:string[]){try{localStorage.setItem(APPLIED,JSON.stringify([...new Set(ids)]));}catch{/* The files themselves stay the truth. */}}
/** Rewrites a missing or older copy. A section the owner edited by hand is left for them to decide. */
export async function syncRules(api:AgentSetupApi,cliPath:string|null,choice=readHarness()):Promise<RulesRow[]>{
 const ids=appliedAgents();if(!ids.length)return [];
 const rules=agentRules(choice,cliPath),rows=(await api.rules(rules)).filter(row=>ids.includes(row.id));
 const stale=rows.filter(row=>['MISSING','OUTDATED'].includes(row.state)||row.state==='CURRENT'&&['MISSING','OUTDATED'].includes(row.skills)).map(row=>row.id);
 if(!stale.length)return rows;
 const written=await api.applyRules(stale,rules);return rows.map(row=>written.find(next=>next.id===row.id)??row);
}
export const hasAgentSetup=()=>isTauri();

/** One look at the computer serves every settings page; a second page never scans again on its own. */
const scans=new WeakMap<AgentSetupApi,Promise<FoundAgent[]>>();
export function useFoundAgents(api:AgentSetupApi|undefined,active:boolean){
 const [found,setFound]=useState<FoundAgent[]|null>(null),[failed,setFailed]=useState(false);
 const look=useCallback(async(again:boolean)=>{
  if(!api)return;
  let scan=again?undefined:scans.get(api);
  if(!scan){scan=api.scan();scans.set(api,scan);}
  try{setFound(await scan);setFailed(false);}catch{if(scans.get(api)===scan)scans.delete(api);setFailed(true);}
 },[api]);
 useEffect(()=>{if(active)void look(false);},[active,look]);
 const accept=useCallback((rows:FoundAgent[])=>{if(api)scans.set(api,Promise.resolve(rows));setFound(rows);},[api]);
 return {found,failed,accept,rescan:()=>look(true)};
}
