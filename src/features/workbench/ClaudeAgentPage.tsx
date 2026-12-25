import {useCallback,useEffect,useRef,useState,type ReactNode} from 'react';
import {ExternalLink,Link2} from 'lucide-react';
import {getLanguage,t,useLanguage} from '../../i18n';
import {desktopFirstRunApi,type FirstRunApi} from '../onboarding/firstRunApi';
import type {SetupAgent,SetupSnapshot} from '../onboarding/firstRunModel';
import {useConnectAgents} from '../onboarding/useConnectAgents';
import {AgentMore,AgentState,agentsChanged} from './AgentPage';
import {claudeManualConnectionInstructions} from './claudeConnectionInstructions';
import {CopyAction} from './NativeReaderActions';

const CLAUDE:SetupAgent[]=['CLAUDE_CODE'];
/** The same one-press connection as the first run: plugin, access and sign-in, with nothing to choose. */
export function ClaudeAgentPage({api=desktopFirstRunApi,switches,children}:{api?:FirstRunApi;switches?:ReactNode;children?:ReactNode}){
 useLanguage();
 const [data,setData]=useState<SetupSnapshot|null>(null),[unread,setUnread]=useState(false),[error,setError]=useState(''),alive=useRef(true);
 const read=useCallback(async()=>{const next=await api.snapshot(CLAUDE);if(alive.current){setData(next);setUnread(next.claudeLoaded===undefined);}return next;},[api]);
 const accept=useCallback((next:SetupSnapshot)=>setData(old=>({...old,...next})),[]);
 useEffect(()=>{alive.current=true;void read().catch(()=>{if(alive.current)setUnread(true);});return()=>{alive.current=false;};},[read]);
 const link=useConnectAgents({api,agents:CLAUDE,active:true,read,accept}),row=link.links.CLAUDE_CODE,running=row?.state==='RUNNING'||row?.state==='OWNER';
 const connect=async(again=false)=>{setError('');if(await link.run(again))await read().catch(()=>undefined);agentsChanged();};
 const button=<button type="button" className="r2-action" disabled={running} onClick={()=>void connect()}><Link2 size={16} aria-hidden/>{t(row?.state==='FAILED'?'再连一次':'一键连接')}</button>;
 const ready=Boolean(data?.claudeLoaded&&data.hasGrant);
 const state=running?<AgentState tone={row!.state==='OWNER'?'todo':'busy'} title={t(row!.state==='OWNER'?'等你点一下':'正在连接…')} note={row!.note}/>
  :row?.state==='FAILED'?<AgentState tone="bad" title={t('没有连上')} note={row.note}>{button}</AgentState>
  :ready?<AgentState tone="ok" title={t('已连好')} note={t('可以给它派活，也能收到它的结果。如果 Claude 提示要登录 Starling，点重新连接。')}><button type="button" onClick={()=>void connect(true)}><Link2 size={16} aria-hidden/>{t('重新连接')}</button></AgentState>
  :row?.state==='DONE'?<AgentState tone="todo" title={t('装好了，还差一步')} note={t('新开的 Claude 对话会自己连上。已经开着的，等它空闲时把这条命令发给它。')}><CopyAction showLabel text="/reload-plugins" label={t('复制重载命令')}/></AgentState>
  :unread?<AgentState tone="todo" title={t('暂时读不到连接状态')} note={t('可以直接点一键连接，会先检查再动手。')}>{button}</AgentState>
  :data?<AgentState tone="todo" title={t('还没有连着的 Claude 对话')} note={t('点一次，装插件、授权、登录都会自动做完。')}>{button}</AgentState>
  :<AgentState tone="busy" title={t('正在读取…')}/>;
 return <section className="agent-page" aria-label={t('Claude Code 连接')}>
  {state}
  {row?.fix==='CONSENT'&&link.requests.map(request=><p key={request.requestId} className="agent-request"><span>{request.clientName}</span><button type="button" onClick={()=>void link.openRequest(request.requestId).catch(()=>setError(t('授权页没有打开，请再点一次。')))}><ExternalLink size={14} aria-hidden/>{t('打开授权页')}</button></p>)}
  {row?.fix==='MANUAL'&&<p className="agent-request"><span>{t('把接入指令发给 Claude，它会自己连。')}</span><CopyAction showLabel text={claudeManualConnectionInstructions(link.endpoint??data?.mcpUrl??null,getLanguage())} label={t('复制接入指令')}/></p>}
  {error&&<p role="alert">{error}</p>}
  {switches}
  {children&&<AgentMore>{children}</AgentMore>}
 </section>;
}
