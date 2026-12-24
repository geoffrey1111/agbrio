import {useRef,useState,type ReactNode} from 'react';
import {ArrowLeft,ArrowRight,Check} from 'lucide-react';
import {t,getLanguage,useLanguage} from '../../i18n';
import {CopyAction} from './NativeReaderActions';
import {ClaudeNativeConnection,type ClaudePolicyControl} from './ClaudeNativeConnection';
import type {ClaudeConnectionResult} from './ClaudeSessionPicker';
import {claudeCodeAddCommand,claudeManualConnectionInstructions} from './claudeConnectionInstructions';
import {assistantMcpConfig} from './assistantClientInstructions';
import {assistantReadOnlyInstructions} from './assistantSetupInstructions';
import {mcpAddressDiscoveryPowerShell} from './claudeConnectionRecovery';
import {AssistantDailyReport,type ReportBridge} from './AssistantDailyReport';
import {ClaudeMcpScopeSetup} from './ClaudeMcpScopeSetup';

export function ClaudeAssistantSetup({mcpUrl,hasGrant,onAddGrant,grantForm,onRefresh,onConfigureConnection,connectClaude,claudePolicy,bridges=[]}:{mcpUrl:string|null;hasGrant:boolean;onAddGrant:()=>void;grantForm?:ReactNode;onRefresh?:()=>Promise<void>;onConfigureConnection?:()=>void;connectClaude?:()=>Promise<ClaudeConnectionResult>;claudePolicy?:ClaudePolicyControl;bridges?:ReportBridge[]}){
 useLanguage();const [step,setStep]=useState(0),[client,setClient]=useState<'desktop'|'terminal'>('desktop'),[error,setError]=useState(''),[refreshing,setRefreshing]=useState(false);const heading=useRef<HTMLHeadingElement>(null),refreshPending=useRef(false);
 const url=assistantMcpConfig(mcpUrl)?mcpUrl:null,labels=['准备连接','添加并授权','验证工具'];
 function navigate(next:number){setStep(next);setError('');requestAnimationFrame(()=>heading.current?.focus());}
 async function refresh(){if(!onRefresh||refreshPending.current)return;refreshPending.current=true;setRefreshing(true);try{await onRefresh();}catch{setError(t('连接信息读取失败，请稍后重试。'));}finally{refreshPending.current=false;setRefreshing(false);}}
 const address=<section className="assistant-setup-address" aria-label={t('当前 MCP 地址')}><span>{t('当前 MCP 地址')}</span>{url?<div><code>{url}</code><CopyAction text={url} label={t('复制 MCP 地址')}/></div>:<p>{t('尚未取得连接地址')}</p>}</section>;
 return <section className="assistant-setup" aria-label={t('Claude Code 完整接入')}>
  <header><h2>{t('连接 Claude Code')}</h2><p>{t('让 Claude 查看电脑上的进度、创建 Codex 对话并跟进任务。')}</p></header>
  <section className="assistant-setup-native" aria-label={t('Claude Code 插件')}><ClaudeNativeConnection connect={connectClaude} policy={claudePolicy} mcpUrl={url}/><p className="assistant-setup-note">{t('MCP 负责读取和派发；本机插件负责通知和手机回复。MCP 已连好时，保留原连接，只补装插件即可。')}</p></section>
  <nav className="assistant-setup-steps" aria-label={t('Claude 连接步骤')}>{labels.map((label,index)=><button key={label} type="button" aria-current={step===index?'step':undefined} onClick={()=>navigate(index)}><span>{index+1}</span>{t(["准备","添加","验证"][index])}</button>)}</nav>
  <div className="assistant-setup-panel">
   <h3 ref={heading} tabIndex={-1}>{t(labels[step])}</h3>
   {step===0&&<>
    {address}
    {!url?<div role="status"><p>{t('先准备真实连接地址，暂时不能复制接入指令。')}</p><p>{t('手机已经能连接这台电脑？刷新即可尝试取得同一个连接地址。')}</p><button className="r2-action" type="button" disabled={refreshing||!onRefresh} onClick={()=>void refresh()}>{t(refreshing?'正在读取…':'刷新连接信息')}</button>{onConfigureConnection&&<button type="button" onClick={onConfigureConnection}>{t('打开设备连接设置')}</button>}<details><summary>{t('仍然没有地址？')}</summary><p>{t('先在设备设置完成手机连接，再回到这里刷新。也可让本机助手只读检查地址。')}</p><CopyAction showLabel text={mcpAddressDiscoveryPowerShell} label={t('复制只读查址命令')}/></details></div>:<p className="assistant-setup-status"><Check size={16} aria-hidden/>{t('连接地址已准备好')}</p>}
    <div className="assistant-setup-access"><h4>{t('允许助手访问 Starling')}</h4>{hasGrant?<p className="assistant-setup-status"><Check size={16} aria-hidden/>{t('已有有效授权，可直接复用')}</p>:<><p>{t('先添加一份可随时撤销的 30 天授权，再到 Claude 中确认连接。')}</p>{grantForm??<button type="button" disabled={!url} onClick={onAddGrant}>{t('创建 30 天授权')}</button>}</>}</div>
    <p className="assistant-setup-note">{t('地址和授权准备好后，仍需在实际使用的 Claude 对话中添加连接。')}</p>
   </>}
   {step===1&&<>
    <ClaudeMcpScopeSetup/>
    <div className="assistant-setup-clients" role="group" aria-label={t('Claude 使用方式')}><button type="button" aria-pressed={client==='desktop'} onClick={()=>setClient('desktop')}>{t('Claude 桌面版 Code')}</button><button type="button" aria-pressed={client==='terminal'} onClick={()=>setClient('terminal')}>{t('终端 / VS Code')}</button></div>
    {client==='desktop'?<ol className="assistant-setup-actions">
     <li><strong>{t('打开 Claude 桌面版的 Code 管理对话')}</strong><p>{t('留在你要用来管理任务的那条 Code 对话中，下面的指令都发给这条对话。')}</p></li>
     <li><strong>{t('把接入指令发给这条 Code 对话')}</strong><p>{t('点击复制，回到上面那条对话粘贴并发送。MCP 已能使用时，直接复用现有连接。')}</p><CopyAction showLabel text={url?claudeManualConnectionInstructions(url,getLanguage()):null} label={t('复制给 Code 对话')}/></li>
     <li><strong>{t('在当前 Code 会话完成授权和工具检查')}</strong><p>{t('按这条对话的 /mcp 或连接控制完成本人授权，再实际调用 starling_read_app。现有工具可用时无需重新添加。')}</p></li>
    </ol>:<><p>{t('下面的命令都在使用 Claude Code 的这台电脑上操作。')}</p><ol className="assistant-setup-actions"><li><strong>{t('在 PowerShell 检查已有连接')}</strong><CopyAction showLabel text="claude mcp get starling" label={t('复制检查命令')}/><code>claude mcp get starling</code><p>{t('复制后粘贴到 PowerShell，按回车执行。已存在且地址正确时直接复用。')}</p></li><li><strong>{t('没有连接时，再添加 starling')}</strong><CopyAction showLabel text={claudeCodeAddCommand(url)} label={t('复制添加命令')}/><p>{t('同样粘贴到 PowerShell 并执行，然后回到你要管理任务的 Claude Code 会话。')}</p><details><summary>{t('查看添加命令')}</summary><pre>{claudeCodeAddCommand(url)??t('请先完成准备连接')}</pre></details></li><li><strong>{t('在目标会话登录')}</strong><p>{t('在 Claude Code 的消息输入框输入 /mcp，选择 starling 完成登录，然后继续下一步验证。')}</p></li></ol></>}

    {(!url||!hasGrant)&&<p role="status">{t('连接地址或授权尚未准备好，请返回第一步。')}</p>}
    <details><summary>{t('复制完整手动步骤')}</summary><CopyAction showLabel text={url?claudeManualConnectionInstructions(url,getLanguage()):null} label={t('复制手动添加步骤')}/></details>
   </>}
   {step===2&&<>
    <p>{t('回到刚才启用 starling 的那条 Claude Code 管理对话。点击下面的复制按钮，把指令粘贴到这条对话的消息输入框，再点击发送。')}</p><CopyAction showLabel text={url?assistantReadOnlyInstructions('claude',getLanguage()):null} label={t('复制只读检查指令')}/><details><summary>{t('查看要发给 Claude 的检查内容')}</summary><pre>{assistantReadOnlyInstructions('claude',getLanguage())}</pre></details>
    <div className="assistant-setup-result"><h4>{t('看到什么才算连上？')}</h4><p>{t('Claude 实际调用 starling_read_app，并返回你的 Starling 状态和权限信息。')}</p><p>{t('只有 codex_wait、插件已安装或“指令已收到”，都还没有完成这一步。')}</p></div>
    <details><summary>{t('没有找到 starling 工具？')}</summary><p>{t('先回到第二步，确认当前 Code 对话的 Connectors 中已打开 starling；提示登录时先完成授权，再让 Claude 重新检查工具。')}</p><p>{t('MCP 连接查看连接器；通知插件列表不能代替这项检查。')}</p></details>
    <p>{t('读取成功后，直接告诉 Claude 要跟进哪些对话，以及哪些事需要先问你。')}</p>
   </>}
   {error&&<p role="alert">{error}</p>}
   <footer className="assistant-setup-footer">{step>0&&<button type="button" onClick={()=>navigate(step-1)}><ArrowLeft size={16}/>{t('上一步')}</button>}{step<2&&<button type="button" className="r2-action" disabled={step===0&&(!url||!hasGrant)} onClick={()=>navigate(step+1)}>{t(step===0?'去 Claude 添加连接':'查看验证方法')}<ArrowRight size={16}/></button>}</footer>
  </div>

  <details className="assistant-setup-extra"><summary>{t('设置日报（可选）')}</summary><AssistantDailyReport bridges={bridges} mcpUrl={url}/></details>
 </section>;
}
