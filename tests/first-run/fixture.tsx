/** Disposable interactive preview: every connection below is simulated; nothing touches a real account, client, phone or task. */
import {createRoot} from 'react-dom/client';
import {useSyncExternalStore,type ReactNode} from 'react';
import {DesktopFirstRun} from '../../src/features/onboarding/DesktopFirstRun';
import {ACP_AGENTS} from '../../src/features/workbench/acpAgents';
import type {FoundAgent,RulesRow} from '../../src/features/onboarding/agentSetup';
import type {FirstRunApi} from '../../src/features/onboarding/firstRunApi';
import type {ManagedConversation,ManagementSnapshot} from '../../src/features/workbench/managementZoneApi';
import type {SetupSnapshot,SetupStep} from '../../src/features/onboarding/firstRunModel';
import {setLanguagePreference} from '../../src/i18n';
import '../../src/styles/agbrio-v6-theme.css';
import '../../src/styles/agbrio-v7.css';
import '../../src/styles/agbrio-v7-r2.css';
import '../../src/styles/starling-shell.css';import '../../src/styles/scrollbars.css';
import './fixture.css';
const params=new URLSearchParams(location.search);
setLanguagePreference(params.get('lang')==='en'?'en':'zh-CN');
const state:SetupSnapshot={existingUse:false,shared:{enabled:true,ready:true,desktopConnected:false,state:'LIGHT_WAITING'},claudeLoaded:false,hasGrant:false,mcpUrl:null,origin:null,publicReady:false,devices:[],hosted:{available:true,enabled:false,state:'DISABLED',origin:null,expiresAt:null,trialAvailable:true}};
const events:string[]=[],preferences=new Map<string,string>(),watched:{threadId:string;enabled:boolean}[]=[];
const agentsOf=(id:string):ManagedConversation['provider']=>id.startsWith('claude_code:')?'CLAUDE_CODE':id.startsWith('antigravity:')?'ANTIGRAVITY':'CODEX';
const chat=(threadId:string,label:string,folder:string):ManagedConversation=>({threadId,label,provider:agentsOf(threadId),cwd:`D:/work/${folder}`,generation:1,state:'IDLE',checkedAt:0,available:true,watchEnabled:false});
const areas:ManagementSnapshot={zones:[],legacyAssignments:[],candidates:params.get('scenario')==='empty'?[]:[chat('claude_code:demo-manager','我的管理助手','示例项目'),chat('demo-codex-build','写网站首页','示例项目'),chat('demo-codex-data','整理报名表','活动资料'),chat('antigravity:demo-poster','海报配图','活动资料')]};
let claudeOpened=false;
const consent=params.get('scenario')==='consent',wait=(ms:number)=>new Promise(resolve=>setTimeout(resolve,params.has('fast')?0:ms));
const app=(id:string,installed:boolean,source:FoundAgent['source']='NPM',page='https://www.npmjs.com/',version='1.0.0'):FoundAgent=>({id,installed,version:installed?version:null,signedIn:installed&&['CLAUDE_CODE','CODEX'].includes(id)?true:null,installing:false,source,package:source==='PAGE'?null:'demo-package',page});
const empty=params.has('nodetect');
const apps:FoundAgent[]=[app('CLAUDE_CODE',!empty,'WINGET','https://code.claude.com/','2.1.0'),app('CODEX',!empty,'NPM','https://github.com/openai/codex','0.80.0'),{...app('ANTIGRAVITY',false,'WINGET','https://antigravity.google/download'),windowOnly:!empty},app('OPENCODE',!empty,'NPM','https://opencode.ai/'),app('GEMINI',false,'NPM','https://github.com/google-gemini/gemini-cli'),...ACP_AGENTS.filter(agent=>!['ANTIGRAVITY','OPENCODE','GEMINI'].includes(agent.id)).map(agent=>app(agent.id,false)),app('NODE',!empty,'WINGET','https://nodejs.org/')];
const written=new Map<string,string>();
const rulesPath:Record<string,string>={CLAUDE_CODE:'C:/Users/demo/.claude/CLAUDE.md',CODEX:'C:/Users/demo/.codex/AGENTS.md',OPENCODE:'C:/Users/demo/.config/opencode/AGENTS.md'};
const ruleRows=(text:string):RulesRow[]=>apps.filter(row=>row.id!=='NODE').map(row=>({id:row.id,state:row.source==='PAGE'&&row.id!=='ANTIGRAVITY'?'UNSUPPORTED':!written.has(row.id)?'MISSING':written.get(row.id)===text?'CURRENT':'OUTDATED',skills:written.has(row.id)?'CURRENT':'MISSING',path:rulesPath[row.id]??null}));
let lastCode='',mcpStarted=false,authPageOpen=false,oauthAllowed=false,phoneReplied=false,revision=0,issued=0;
const listeners=new Set<()=>void>();function notify(){revision++;listeners.forEach(fn=>fn());}const subscribe=(fn:()=>void)=>{listeners.add(fn);return()=>{listeners.delete(fn);};};
function connect(origin='https://my-computer.fixture.invalid'){state.origin=origin;state.mcpUrl=origin+'/mcp';state.publicReady=true;return state.hosted={available:true,enabled:true,state:'READY',origin,expiresAt:Date.now()+7*86400000,kind:'TRIAL',trialAvailable:false};}
const LOCAL_MCP='http://127.0.0.1:47114/mcp';
const request={requestId:'f'.repeat(64),clientName:'Claude Code · 我的管理助手',redirectUri:'http://127.0.0.1:4567/callback',resource:'',expiresAt:Date.now()+600000};
const api:FirstRunApi={
 setup:{scan:async()=>{await wait(900);events.push('SCAN');return structuredClone(apps);},install:async id=>{await wait(1600);events.push('INSTALL:'+id);const row=apps.find(item=>item.id===id)!;row.installed=true;row.version='1.0.0';return {...row};},open:async(id,page)=>{events.push((page?'SITE:':'OPEN:')+id);},
  rules:async rules=>ruleRows(rules.text),applyRules:async(ids,rules)=>{await wait(700);events.push('RULES_WRITTEN');for(const id of ids)written.set(id,rules.text);return ruleRows(rules.text).filter(row=>ids.includes(row.id));},removeRules:async()=>{written.clear();},addOwn:async(name,command)=>{await wait(900);const id=`ADDED_${name.replace(/ /g,'_')}`;apps.push({id,installed:true,version:null,signedIn:null,installing:false,source:'ADDED',package:null,page:'',command});return id;},removeOwn:async()=>{}},
 setupMcp:async()=>{mcpStarted=true;events.push('MCP_CONFIGURED');if(!consent)void wait(1200).then(()=>{oauthAllowed=true;});notify();return {phase:'AUTHORIZING',endpoint:LOCAL_MCP,automatic:!consent};},
 mcpStatus:async()=>({phase:oauthAllowed?'AUTHORIZED':mcpStarted?'AUTHORIZING':'NOT_STARTED',endpoint:LOCAL_MCP,automatic:!consent}),
 authorizations:async()=>mcpStarted&&!oauthAllowed?[{...request,resource:LOCAL_MCP}]:[],
 openAuthorization:async()=>{authPageOpen=true;events.push('AUTH_PAGE_OPENED');notify();},
 copyText:async()=>{events.push('COPIED');},
 snapshot:async()=>({...state,devices:state.devices?.slice()}),devices:async()=>state.devices?.slice(),
 installClaude:async()=>{await wait(700);events.push('CLAUDE_INSTALL');return {phase:'WAITING_SESSION',writesEnabled:false};},
 connect:async()=>{events.push('CONNECT');return connect();},redeem:async()=>{events.push('REDEEM');return connect();},configure:async origin=>{events.push('CUSTOM_ADDRESS');connect(origin);},retryConnection:async()=>{},
 pairCode:async()=>{events.push('PAIR_CODE');issued++;lastCode=issued===1?'123456':'654321';notify();return {code:lastCode,expiresAt:Date.now()/1000+180};},
 grant:async()=>{events.push('GRANT');state.hasGrant=true;},
 cliPath:async()=>'C:/Program Files/Starling/starling.ps1',
 openLink:()=>{claudeOpened=true;events.push('CLAUDE_LINK');notify();},
 candidates:async()=>areas.candidates.map(row=>({id:row.threadId,label:row.label,projectProvenance:row.cwd})) as Awaited<ReturnType<NonNullable<FirstRunApi['candidates']>>>,
 creation:{options:async()=>({providers:[{id:'CODEX',label:'Codex',available:true},{id:'CLAUDE_CODE',label:'Claude Code',available:false,reason:'CLAUDE_DESKTOP_NATIVE_CREATION_PENDING'},{id:'ANTIGRAVITY',label:'Antigravity',available:true}],projects:['D:/work/示例项目','D:/work/活动资料'],models:[]}),
  create:async input=>{events.push('CREATE_CHAT');const id=input.provider==='ANTIGRAVITY'?'antigravity:demo-new':'demo-codex-new';areas.candidates.push({...chat(id,'我的管理对话','示例项目'),watchEnabled:true});return {requestId:input.requestId,status:'COMPLETE',result:{watch:{threadId:id} as never}};},receipt:async requestId=>({requestId,status:'EXECUTING'})},
 management:{read:async()=>structuredClone(areas),change:async input=>{
  events.push(input.action);
  if(input.action==='CREATE')areas.zones.push({id:'demo-zone',name:input.name!,managerId:input.managerId!,manager:areas.candidates.find(row=>row.threadId===input.managerId)??null,revision:1,updatedAt:0,members:[]});
  if(input.action==='ADD'){const zone=areas.zones[0];zone.revision++;zone.members.push({threadId:input.threadId!,generation:1,conversation:areas.candidates.find(row=>row.threadId===input.threadId)??null});}
  return {};}},
 watches:async()=>watched.slice(),watch:async threadId=>{events.push('WATCH:'+threadId);watched.push({threadId,enabled:true});const row=areas.candidates.find(item=>item.threadId===threadId);if(row)row.watchEnabled=true;},
};
const preview={};
function Demo({title,children}:{title:string;children:ReactNode}){return <section className="demo-companion" aria-label={title}><strong>{title}</strong>{children}</section>;}
function Companion({step}:{step:SetupStep}){
 useSyncExternalStore(subscribe,()=>revision);
 if(step==='PHONE'&&lastCode&&!state.devices?.length)return <Demo title="演示手机 · Starling 登录页"><label>配对码<input readOnly value={lastCode}/></label><button type="button" onClick={()=>{state.devices=[{id:'demo-phone',label:'iPhone · Demo'}];events.push('PHONE_PAIRED');notify();}}>在演示手机登录</button></Demo>;
 if(step==='CONNECT'&&authPageOpen&&!oauthAllowed)return <Demo title="演示浏览器 · Starling 授权页"><p>已自动登录。申请方：{request.clientName}</p><p>授权范围：本机 Starling，可在设置撤销。</p><button type="button" onClick={()=>{oauthAllowed=true;events.push('OAUTH_ALLOWED');notify();}}>允许并连接</button></Demo>;
 if(step==='TEAM'&&claudeOpened&&!areas.zones.length)return <Demo title="演示 Claude Code · 新对话"><p>开场白已经填好。真实使用时，它会先一个一个问你问题，出方案，你同意后再搭。</p><button type="button" onClick={()=>{const lead={...chat('claude_code:demo-new','总管理','示例项目'),watchEnabled:true};areas.candidates.push(lead);areas.zones.push({id:'demo-zone',name:'官网小队',managerId:lead.threadId,manager:lead,revision:3,updatedAt:0,members:[chat('demo-codex-build','写代码','示例项目'),chat('demo-codex-review','审查','示例项目')].map(row=>({threadId:row.threadId,generation:1,conversation:row}))});events.push('TEAM_BUILT_BY_AGENT');notify();}}>演示：聊完并搭好</button></Demo>;
 if(step==='PHONE'&&state.devices?.length)return <Demo title="演示手机 · 对话">{phoneReplied?<p className="demo-result">电脑已收到：连接测试，请回复收到{'\n'}手机已同步回复：收到。</p>:<button type="button" onClick={()=>{phoneReplied=true;events.push('PHONE_REPLY_VERIFIED');notify();}}>从演示手机发送“连接测试”</button>}</Demo>;
 return null;
}
Object.assign(window,{firstRunDemo:{events,preferences,snapshot:()=>state}});
createRoot(document.getElementById('root')!).render(<DesktopFirstRun native api={api} preview={preview} companion={step=><Companion key={step} step={step}/>} storage={{getItem:key=>preferences.get(key)??null,setItem:(key,value)=>{preferences.set(key,value);}}}><main className="demo-finished"><h1>完整引导体验结束</h1><p>真实客户端会在这里打开管理区。本页所有连接均为演示。</p><button onClick={()=>location.reload()}>重新体验完整引导</button></main></DesktopFirstRun>);
