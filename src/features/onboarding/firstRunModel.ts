import type {CodexConnectionStatus} from '../workbench/CodexConnection';
import type {HostedStatus} from '../workbench/HostedConnection';
import {acpAgent} from '../workbench/acpAgents';
export type SetupAgent='CODEX'|'CLAUDE_CODE'|'ANTIGRAVITY';
export const SETUP_AGENTS:SetupAgent[]=['CLAUDE_CODE','CODEX','ANTIGRAVITY'];
export const agentName:Record<SetupAgent,string>={CODEX:'Codex',CLAUDE_CODE:'Claude Code',ANTIGRAVITY:'Antigravity'};
export const agentOf=(id:string):string|null=>id.startsWith('claude_code:')?'CLAUDE_CODE':acpAgent(id)?.id??(id.includes(':')?null:'CODEX');
/** One screen per user goal; background actions inside a goal run in place. */
export type SetupStep='CHOOSE'|'CONNECT'|'RULES'|'TEAM'|'PHONE'|'DONE';
export type SetupSnapshot={platform?:string;shared?:CodexConnectionStatus;claudeLoaded?:boolean;mcpUrl?:string|null;hasGrant?:boolean;hosted?:HostedStatus;origin?:string|null;publicReady?:boolean;devices?:{id:string;label:string}[];existingUse?:boolean};
export type SetupPreference={version:1;disposition:'PENDING'|'SKIPPED'|'COMPLETED'|'EXISTING';agents:SetupAgent[];/** Other apps the owner uses. They follow the rules and take work, but are not offered as the main agent. */extras?:string[];manager?:SetupAgent;step:SetupStep;needsCheck?:SetupStep};
export const SETUP_STORAGE_KEY='agbrio.desktop-first-run.v1';
export const OPEN_SETUP_EVENT='agbrio:open-first-run';
export const setupStorage:Pick<Storage,'getItem'|'setItem'>={getItem:key=>{try{return window.localStorage.getItem(key);}catch{return null;}},setItem:(key,value)=>{try{window.localStorage.setItem(key,value);}catch{/* A blocked preference store must not block the owner. */}}};
const STEPS:SetupStep[]=['CHOOSE','CONNECT','RULES','TEAM','PHONE','DONE'];
/** Saved progress from the earlier per-action wizard resumes on the goal screen that now owns it. */
const LEGACY:Record<string,SetupStep>={CODEX:'CONNECT',ADDRESS:'CONNECT',CLAUDE:'CONNECT',CODEX_PREPARE:'CONNECT',CODEX_OPEN:'CONNECT',REMOTE:'PHONE',PHONE_CODE:'PHONE',PHONE_PAIR:'PHONE',PHONE_HOME:'PHONE',CLAUDE_INSTALL:'CONNECT',CLAUDE_LOAD:'CONNECT',CLAUDE_GRANT:'CONNECT',CLAUDE_MCP:'CONNECT',CLAUDE_CONNECT:'CONNECT',CLAUDE_AUTH:'CONNECT',CLAUDE_VERIFY:'CONNECT',CODEX_WATCH:'TEAM',CLAUDE_WATCH:'TEAM',WATCH:'TEAM',PHONE_VERIFY:'DONE',VERIFY:'DONE',CLAUDE_USAGE:'DONE'};
const normalize=(step:unknown):SetupStep|null=>typeof step!=='string'?null:STEPS.includes(step as SetupStep)?step as SetupStep:LEGACY[step]??null;
export function readSetupPreference(storage:Pick<Storage,'getItem'>):SetupPreference|null{
 try{const value=JSON.parse(storage.getItem(SETUP_STORAGE_KEY)??'null');const step=normalize(value?.step);if(value?.version!==1||!['PENDING','SKIPPED','COMPLETED','EXISTING'].includes(value.disposition)||!step||!Array.isArray(value.agents)||value.agents.some((a:unknown)=>!SETUP_AGENTS.includes(a as SetupAgent)))return null;const needsCheck=normalize(value.needsCheck);return {version:1,disposition:value.disposition,agents:value.agents,...(Array.isArray(value.extras)?{extras:value.extras.filter((id:unknown)=>typeof id==='string'&&/^(?:[A-Z_]{2,24}|ADDED_[A-Za-z0-9_]{1,32})$/.test(id))}:{}),step,...(value.agents.includes(value.manager)?{manager:value.manager}:{}),...(needsCheck?{needsCheck}:{})};}catch{return null;}
}
export function writeSetupPreference(storage:Pick<Storage,'setItem'>,value:SetupPreference){try{storage.setItem(SETUP_STORAGE_KEY,JSON.stringify(value));}catch{/* Storage failure must never block setup or claim a connection. */}}
/** Pairing a phone stays optional and last; it is the only goal that needs an address. */
export const setupPlan=():SetupStep[]=>STEPS;
export type SetupPhase='CHOOSE'|'CONNECT'|'RULES'|'TEAM'|'PHONE';
export const setupPhases:[SetupPhase,string][]=[['CHOOSE','选 Agent'],['CONNECT','连接'],['RULES','规范'],['TEAM','团队'],['PHONE','手机']];
export const phaseOf=(step:SetupStep):SetupPhase|null=>step==='DONE'?null:step;
/** Where the workbench opens after setup. Kept in memory: a normal start is not affected. */
export const SETUP_LANDING_EVENT='agbrio:setup-landing';
let landing=false;
export function requestSetupLanding(){landing=true;window.dispatchEvent(new Event(SETUP_LANDING_EVENT));}
export function takeSetupLanding(){const value=landing;landing=false;return value;}
export function hostedRenewalRequired(s:SetupSnapshot){const h=s.hosted;return !!h?.origin&&h.origin.replace(/\/$/,'')===s.origin?.replace(/\/$/,'')&&(h.state==='EXPIRED'||h.state==='REVOKED'||!!h.expiresAt&&h.expiresAt<=(h.serverNow??Date.now()));}
export function remoteReady(s:SetupSnapshot){return !!s.origin&&s.publicReady===true&&!hostedRenewalRequired(s);}
/** Work is handed over in the background, so no Codex window has to be open. */
export const codexReady=(s:SetupSnapshot)=>s.shared?.ready===true;
export const phoneReady=(s:SetupSnapshot)=>remoteReady(s)&&(s.devices?.length??0)>0;
/** Progress is presentation only. Only these observed facts allow a whole goal screen to be skipped. */
export function observedStepComplete(step:SetupStep,s:SetupSnapshot){switch(step){case 'PHONE':return phoneReady(s);default:return false;}}
export function nextSetupStep(plan:SetupStep[],after:SetupStep,s:SetupSnapshot):SetupStep{let index=plan.indexOf(after)+1;while(index<plan.length-1&&observedStepComplete(plan[index],s))index++;return plan[index]??'DONE';}
