import * as Dialog from '@radix-ui/react-dialog';
import {useEffect,useRef,useState,type ReactNode} from 'react';
import {invoke} from '@tauri-apps/api/core';
import {t,useLanguage} from '../../i18n';
import {AgentMore,AgentState,agentsChanged} from './AgentPage';

type Workspace={roots:string[];machineScope:boolean;writable:boolean;terminal:boolean;administrator:boolean;inheritContext:boolean;grantIds:string[]};
type Scope={id:string;root:string;generation:number;writable:boolean;enabled:boolean;policy?:Workspace|null};
type View={platformSupported?:boolean;administratorBackend?:{ready:boolean;preparing?:boolean};installed:boolean;version:string|null;scopes:Scope[];assistantGrants?:{id:string;label:string}[]};
export const piSettingsApi={connectAssistant:()=>invoke<unknown>('assistant_connect_instance',{input:{label:'Starling',expiresAt:Date.now()+30*86400000}}),prepareAdministrator:()=>invoke<View>('pi_prepare_administrator'),authorizeWorkspace:(input:Workspace)=>invoke<View>('pi_authorize_workspace',{input}),read:()=>invoke<View>('pi_settings'),authorize:(root:string,writable:boolean)=>invoke<View>('pi_authorize_directory',{root,writable}),revoke:(scopeId:string,generation:number)=>invoke<View>('pi_revoke_directory',{scopeId,generation})};
export function PiSettings({api=piSettingsApi}:{api?:Omit<typeof piSettingsApi,'authorizeWorkspace'|'prepareAdministrator'|'connectAssistant'>&{connectAssistant?:typeof piSettingsApi.connectAssistant;authorizeWorkspace?:typeof piSettingsApi.authorizeWorkspace;prepareAdministrator?:typeof piSettingsApi.prepareAdministrator}}){
 useLanguage();const [view,setView]=useState<View|null>(null),[root,setRoot]=useState(''),[writable,setWritable]=useState(false),[busy,setBusy]=useState(false),[error,setError]=useState(''),[notice,setNotice]=useState('');const mounted=useRef(true),pending=useRef(false),seeded=useRef(false);
 const [adding,setAdding]=useState(false),[revokeScope,setRevokeScope]=useState<Scope|null>(null);
 const [machineScope,setMachineScope]=useState(true),[workspaceWrite,setWorkspaceWrite]=useState(true),[terminal,setTerminal]=useState(true),[inheritContext,setInheritContext]=useState(true),[grantIds,setGrantIds]=useState<string[]>([]);
 useEffect(()=>{mounted.current=true;void api.read().then(v=>{if(mounted.current){setView(v);if(!seeded.current){seeded.current=true;setGrantIds(v.assistantGrants?.map(g=>g.id)??[]);}}}).catch(()=>{if(mounted.current)setError(t('暂时无法读取 Pi 设置，请重试。'));});return()=>{mounted.current=false;};},[api]);
 async function act(work:()=>Promise<View>,success=''){if(pending.current)return;pending.current=true;setBusy(true);setError('');setNotice('');try{const next=await work();agentsChanged();if(mounted.current){setView(next);setNotice(success);if(!seeded.current){seeded.current=true;setGrantIds(next.assistantGrants?.map(g=>g.id)??[]);}}}catch(reason){if(mounted.current){const code=String(reason);setError(t(code.includes('UAC_CANCELLED')?'已取消 Windows 授权，Pi 会继续用普通权限运行。':code.includes('ADMIN_BACKEND')?'管理员权限没有开启，Pi 会继续用普通权限运行。':code.includes('IN_USE')?'该目录仍有 Pi 对话打开，请先停止这些 Pi 任务，再调整目录权限。':code.includes('PROTECTED')||code.includes('TOO_BROAD')?'请选择具体项目文件夹，不能授权整个磁盘、用户目录或系统目录。':code.includes('LINK')?'这个路径经过链接或映射目录，请填写项目的真实本地路径。':code.includes('DIRECTORY')?'未找到可用的本地项目文件夹，请检查路径后重试。':'未能保存 Pi 设置，请重试。'));}}finally{pending.current=false;if(mounted.current)setBusy(false);}}
 const scopes=view?.scopes.filter(s=>s.enabled)??[];
 if(view?.platformSupported===false)return <section className="pi-settings"><h2>{t("Pi 子任务")}</h2><p role="status">{t("该平台尚未支持")}</p></section>;
 /** Asks nothing: project access on this computer, for every assistant already allowed into Starling. */
 const prepare=()=>act(async()=>{let grants=view?.assistantGrants??[];if(!grants.length&&api.connectAssistant){await api.connectAssistant();grants=(await api.read()).assistantGrants??[];}const ids=grants.map(grant=>grant.id);setGrantIds(ids);return api.authorizeWorkspace!({roots:[],machineScope:true,writable:true,terminal:true,administrator:true,inheritContext:true,grantIds:ids});},t('好了，可以给 Pi 派活了。'));
 return <section className="v4-shared-codex pi-settings" aria-label={t('Pi 执行对话')}>
  {!view?!error&&<AgentState tone="busy" title={t('正在读取…')}/>:!view.installed?<AgentState tone="todo" title={t('还没装 Pi')} note={t('装好后回到这里，点一次就能用。')}/>
   :scopes.length?<AgentState tone="ok" title={t('可以派活')} note={t(scopes.some(scope=>scope.policy?.machineScope)?'能读写这台电脑上的项目。':'只在你授权的文件夹里干活。')}/>
   :api.authorizeWorkspace&&<AgentState tone="todo" title={t('还差一步')} note={t('点一次，Pi 就能读写这台电脑上的项目并执行命令。随时可以撤销。')}><button type="button" className="r2-action" disabled={busy} onClick={()=>void prepare()}>{t(busy?'正在处理…':'一键准备')}</button></AgentState>}
  {notice&&<p role="status">{notice}</p>}{error&&!revokeScope&&<p role="alert">{error}</p>}
  <PiDetails folded={Boolean(api.authorizeWorkspace)}>
  {view&&<><p className="v4-meta">{view.installed?t('已安装 Pi {0}',view.version??''):t('本机尚未安装 Pi Agent。安装并配置好 Pi 后，回来刷新状态。')}</p>
   {view.installed&&<><h3>{t('已授权的工作范围')}{scopes.length?' · '+scopes.length:''}</h3><p>{t('在这里授权一次。管理助手随后为每个 Pi 子任务选择工作目录和可访问的文件夹。')}</p>
    {scopes.length>0?<ul className="pi-scope-list">{scopes.map(scope=><li key={scope.id}><div><strong className="pi-directory-path">{scope.policy?.machineScope?t('本机项目工作区'):scope.policy?.roots.join(' · ')??scope.root}</strong>{scope.policy?.machineScope&&<small>{t('已授权磁盘：')}{scope.policy.roots.join(' · ')}</small>}{scope.policy&&<small>{t(scope.policy.administrator&&view.administratorBackend?.ready?'管理员执行':'普通权限执行')}{scope.policy.terminal?' · '+t('可执行命令'):''}</small>}<small>{t(scope.writable?'可读取与修改':'只读')}</small></div><button type="button" disabled={busy} onClick={()=>{setError('');setRevokeScope(scope);}}>{t('撤销并停止')}</button></li>)}</ul>:<p className="v4-meta">{t('还没有授权目录。先添加一个项目文件夹，管理对话才能创建 Pi 子任务。')}</p>}
    {scopes.length>0&&<button type="button" className="pi-add-scope" aria-expanded={adding} onClick={()=>setAdding(v=>!v)}>{t(adding?'收起添加表单':'＋ 添加工作范围')}</button>}{(scopes.length===0||adding)&&(api.authorizeWorkspace?<form className="pi-scope-form" onSubmit={event=>{event.preventDefault();void act(()=>api.authorizeWorkspace!({roots:root.split(/\r?\n/).map(v=>v.trim()).filter(Boolean),machineScope,writable:workspaceWrite,terminal,administrator:true,inheritContext,grantIds}),t('工作范围已保存，管理助手可以为子任务分配目录。'));}}>
     <label className="pi-write-choice"><input type="checkbox" checked={machineScope} disabled={busy} onChange={e=>setMachineScope(e.target.checked)}/>{t('允许管理助手选择本机项目目录')}</label>
     {!machineScope&&<><label htmlFor="pi-workspace-roots">{t('可访问的文件夹（每行一个）')}</label><textarea id="pi-workspace-roots" value={root} onChange={e=>setRoot(e.target.value)} disabled={busy} rows={3} spellCheck={false}/></>}
     <fieldset><legend>{t('所有有效助手连接均可创建和管理 Pi 对话')}</legend>{view.assistantGrants?.length?view.assistantGrants.map(grant=><label className="pi-write-choice" key={grant.id}><input type="checkbox" checked disabled readOnly/>{grant.label}</label>):<p>{t('请先在 AI 助手中添加一个连接。')}</p>}</fieldset>
     <label className="pi-write-choice"><input type="checkbox" checked={workspaceWrite} disabled={busy} onChange={e=>{setWorkspaceWrite(e.target.checked);if(!e.target.checked)setTerminal(false);}}/>{t('允许读写项目文件')}</label>
     <label className="pi-write-choice"><input type="checkbox" checked={terminal} disabled={busy||!workspaceWrite} onChange={e=>setTerminal(e.target.checked)}/>{t('允许执行任务所需的终端命令')}</label>
     <label className="pi-write-choice"><input type="checkbox" checked={inheritContext} disabled={busy} onChange={e=>setInheritContext(e.target.checked)}/>{t('加载全局与项目规则、skills')}</label>
     <p className="v4-meta">{t('终端拥有本机账户权限；文件夹范围用于派单和文件工具，不是系统沙箱。')}</p>
     <button type="submit" className="v3-primary" disabled={busy||grantIds.length===0||!machineScope&&!root.trim()}>{t(busy?'正在处理…':'授权工作范围')}</button>
    </form>:<form onSubmit={event=>{event.preventDefault();void act(()=>api.authorize(root.trim(),writable),t('目录已授权，管理对话可以按现有审批规则派发任务。'));}}>
     <label htmlFor="pi-project-directory">{t('项目文件夹')}</label><input id="pi-project-directory" value={root} disabled={busy} onChange={e=>setRoot(e.target.value)} placeholder="D:\Projects\example" autoComplete="off" spellCheck={false}/>
     <label className="pi-write-choice"><input type="checkbox" checked={writable} disabled={busy} onChange={e=>setWritable(e.target.checked)}/>{t('允许修改此目录内的项目文件')}</label>
     <button type="submit" disabled={busy||!root.trim()}>{t(busy?'正在处理…':'授权目录')}</button>
    </form>)}{api.prepareAdministrator&&<details className="v7-help pi-administrator-setup"><summary>{t('用管理员权限运行（一般不需要）')}</summary><p>{t(view.administratorBackend?.ready?'管理员权限已开启，新的 Pi 子任务会用它运行，到 Starling 退出为止。':'Pi 用普通权限就能改项目文件和跑命令，也不会停下来问你。只有要装系统软件、改系统目录时才需要开启，每次重启 Starling 后失效。')}</p>{!view.administratorBackend?.ready&&<button type="button" disabled={busy} onClick={()=>void act(api.prepareAdministrator!,t('管理员权限已开启。'))}>{t(busy?'请在 Windows 弹窗中确认…':'这次用管理员权限')}</button>}</details>}<details className="v7-help"><summary>{t('说明：权限范围、API 配置与账户隔离')}</summary><p>{t('目录授权只在这台电脑设置。Pi 使用自己的 API 配置；订阅账号、其他对话和原客户端权限保持各自独立。')}</p></details>
   </>}
  </>}
  <button type="button" className="pi-refresh" disabled={busy} onClick={()=>void act(api.read)}>{t('刷新状态')}</button>
  </PiDetails>
  <Dialog.Root open={Boolean(revokeScope)} onOpenChange={open=>{if(!open&&!busy)setRevokeScope(null);}}><Dialog.Portal><Dialog.Overlay className="v3-role-dialog-overlay"/><Dialog.Content className="r2-confirmation" aria-describedby="pi-revoke-description">
   <Dialog.Title>{t('撤销工作范围？')}</Dialog.Title><p id="pi-revoke-description">{t('相关 Pi 任务将停止。原始对话和项目文件会保留。')}</p>
   {revokeScope&&<p className="pi-directory-path">{revokeScope.policy?.machineScope?t('本机项目工作区'):revokeScope.policy?.roots.join(' · ')??revokeScope.root}</p>}
   {error&&<p role="alert">{error}</p>}<footer><Dialog.Close asChild><button type="button" disabled={busy}>{t('取消')}</button></Dialog.Close><button type="button" className="r2-action r2-danger-action" disabled={busy} onClick={()=>{const scope=revokeScope;if(scope)void act(async()=>{const next=await api.revoke(scope.id,scope.generation);setRevokeScope(null);return next;},t('目录权限已撤销，相关 Pi 任务已停止。'));}}>{t(busy?'正在处理…':'确认撤销并停止')}</button></footer>
  </Dialog.Content></Dialog.Portal></Dialog.Root>
 </section>;
}
/** An older Host cannot take the one-press grant, so there the form stays in sight. */
function PiDetails({folded,children}:{folded:boolean;children:ReactNode}){return folded?<AgentMore>{children}</AgentMore>:<>{children}</>;}
