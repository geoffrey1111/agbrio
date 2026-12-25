import {useEffect,useRef,useState} from 'react';
import {t} from '../../i18n';
import {connectionError} from '../workbench/claudeConnectionErrors';
import type {FirstRunApi,McpLogin,OwnerAuthorizationRequest} from './firstRunApi';
import type {FoundAgent} from './agentSetup';
import type {SetupAgent,SetupSnapshot} from './firstRunModel';

/** OWNER: something only the owner can do is open. Everything else happens without them. */
export type LinkState='TODO'|'RUNNING'|'OWNER'|'DONE'|'FAILED';
export type LinkFix='LOGIN'|'CONSENT'|'MANUAL';
export type Link={state:LinkState;note:string;fix?:LinkFix};
export type Links=Partial<Record<SetupAgent,Link>>;
const wait=(ms:number)=>new Promise(resolve=>setTimeout(resolve,ms));
const LOGIN_SECONDS=320;

function claudeFailure(code:string):Link{
 const failed=(note:string,fix?:LinkFix):Link=>({state:'FAILED',note,...(fix?{fix}:{})});
 if(code.includes('CLAUDE_MCP_DIFFERENT_SERVER_PRESERVED'))return failed(t('已有名为 starling 的其他连接，已保留而未覆盖。'),'MANUAL');
 if(code.includes('UAC_CANCELLED'))return failed(t('你取消了 Windows 授权。需要时再点一次。'));
 if(code.includes('UNCONFIRMED')||code.includes('ACK_UNKNOWN')||code.includes('TIMEOUT'))return failed(t('还不能确认有没有连上，再点一次会先检查结果。'));
 if(code.includes('CLAUDE_DESKTOP_')||code.includes('CLAUDE_PLUGIN_'))return failed(connectionError(code.replace(/^Error: /,'')));
 return failed(t('这次没有连上。可以再试一次，或照下面的办法手动连。'),'MANUAL');
}

/** One press connects every chosen app. Each app is independent, so one that fails never undoes another. */
export function useConnectAgents({api,agents,active,read,accept}:{api:FirstRunApi;agents:SetupAgent[];active:boolean;read:()=>Promise<SetupSnapshot>;accept:(next:SetupSnapshot)=>void}){
 const [links,setLinks]=useState<Links>({}),[requests,setRequests]=useState<OwnerAuthorizationRequest[]>([]),[endpoint,setEndpoint]=useState<string|null>(null);
 const alive=useRef(true),opened=useRef('');
 useEffect(()=>{alive.current=active;return()=>{alive.current=false;};},[active]);
 const put=(agent:SetupAgent,link:Link)=>{if(alive.current)setLinks(old=>({...old,[agent]:link}));return link.state==='DONE';};
 const running=(agent:SetupAgent,note:string)=>put(agent,{state:'RUNNING',note});

 async function openRequest(id:string){opened.current=id;await api.openAuthorization!(id);}
 /** Follows a sign-in that is already running. It never starts a second one. */
 async function followLogin():Promise<boolean>{
  for(let second=0;second<LOGIN_SECONDS&&alive.current;second++){
   const login:McpLogin=await api.mcpStatus!();setEndpoint(login.endpoint||null);
   if(login.phase==='AUTHORIZED')return true;
   if(login.phase==='MANUAL_AUTH_REQUIRED')throw Error('CLAUDE_MCP_MANUAL');
   if(login.phase!=='AUTHORIZING')throw Error('CLAUDE_MCP_AUTHORIZATION_UNCONFIRMED');
   // Only when Starling could not finish it alone: the consent page, opened once.
   if(login.automatic===false&&api.authorizations&&api.openAuthorization){
    const rows=await api.authorizations();if(alive.current)setRequests(rows);
    if(rows.length===1&&!opened.current)await openRequest(rows[0].requestId).catch(()=>{});
    if(rows.length)put('CLAUDE_CODE',{state:'OWNER',note:t(rows.length>1?'有几个连接在等同意，请打开刚发起的那个。':'到浏览器里点一次“允许并连接”。'),fix:'CONSENT'});
   }
   await wait(1000);
  }
  throw Error('CLAUDE_MCP_AUTHORIZATION_UNCONFIRMED');
 }
 async function connectClaude(snapshot:SetupSnapshot){
  opened.current='';setRequests([]);
  try{
   // Automatic plug-in setup is Windows-only; on a Mac the owner signs in from the app itself.
   if(snapshot.platform==='macos'){if(!snapshot.hasGrant)await api.grant();return put('CLAUDE_CODE',{state:'OWNER',note:t('Mac 上要自己连一次，步骤在下面。'),fix:'MANUAL'});}
   if(!snapshot.claudeLoaded){
    running('CLAUDE_CODE',t('正在装连接插件…'));
    const result=await api.installClaude();if(!['CONNECTED','WAITING_SESSION'].includes(result.phase))throw Error('SETUP_NOT_READY');
    if(result.phase==='CONNECTED')accept({claudeLoaded:true});
   }
   running('CLAUDE_CODE',t('正在登录 Starling，不用你操作…'));
   const before=await api.mcpStatus?.();
   // A sign-in from earlier may have run out since; the setup asks Claude itself and repeats nothing that still works.
   if(!snapshot.hasGrant){await api.grant();const next=await read();if(!next.hasGrant)throw Error('SETUP_NOT_READY');}
   if(!api.setupMcp)throw Error('CLAUDE_MCP_MANUAL');
   if(before?.phase!=='AUTHORIZING'){const started=await api.setupMcp();setEndpoint(started.endpoint);}
   await followLogin();
   setRequests([]);return put('CLAUDE_CODE',{state:'DONE',note:t('插件和登录都好了，新开的对话会自动带上')});
  }catch(reason){return put('CLAUDE_CODE',claudeFailure(String(reason)));}
 }
 async function connectCodex(snapshot:SetupSnapshot,found:FoundAgent[]){
  const codex=found.find(row=>row.id==='CODEX'),state=snapshot.shared?.state;
  if(codex?.signedIn===false)return put('CODEX',{state:'OWNER',note:t('Codex 还没登录。登录完再点一次。'),fix:'LOGIN'});
  if(state==='UNSUPPORTED')return put('CODEX',{state:'FAILED',note:t('这台电脑的系统暂时不支持。')});
  if(state==='SHARED_RETIRING'||state==='SHARED_STOPPING')return put('CODEX',{state:'FAILED',note:t('旧的共享后台还在关闭，关好后再点一次。')});
  if(state==='SHARED_RETIREMENT_BLOCKED')return put('CODEX',{state:'FAILED',note:t('旧的共享后台没能关闭，详情在“设置 → 连接”。')});
  if(!snapshot.shared?.ready)return put('CODEX',{state:'FAILED',note:t('Codex 的连接还没准备好，稍等再点一次。')});
  return put('CODEX',{state:'DONE',note:t('可以派活，不用打开它的窗口')});
 }
 async function connectAntigravity(){
  try{
   const row=(await api.creation?.options())?.providers.find(item=>item.id==='ANTIGRAVITY');
   if(row&&!row.available)return put('ANTIGRAVITY',{state:'OWNER',note:t('还不能用。先打开它登录一次，再点一次。'),fix:'LOGIN'});
   return put('ANTIGRAVITY',{state:'DONE',note:t('可以派活，不用打开它的窗口')});
  }catch{return put('ANTIGRAVITY',{state:'FAILED',note:t('暂时读不到它的状态，请再试一次。')});}
 }
 /** True when every chosen app is connected. Apps that already are stay as they are, unless the owner asks again. */
 async function run(again=false):Promise<boolean>{
  const todo=agents.filter(agent=>again||links[agent]?.state!=='DONE');
  for(const agent of todo)running(agent,t('正在检查…'));
  try{
   const [snapshot,found]=await Promise.all([read(),todo.includes('CODEX')?api.setup?.scan().catch(()=>[])??[]:[]]);
   return (await Promise.all(todo.map(agent=>agent==='CLAUDE_CODE'?connectClaude(snapshot):agent==='CODEX'?connectCodex(snapshot,found):connectAntigravity()))).every(Boolean);
  }catch{for(const agent of todo)put(agent,{state:'FAILED',note:t('暂时读不到它的状态，请再试一次。')});return false;}
 }
 return {links,requests,endpoint,openRequest,run,done:agents.every(agent=>links[agent]?.state==='DONE'),tried:agents.some(agent=>links[agent]?.state!==undefined)};
}
