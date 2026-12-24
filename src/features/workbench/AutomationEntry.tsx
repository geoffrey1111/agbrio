import {useState,type ReactNode} from 'react';
import * as Dialog from '@radix-ui/react-dialog';
import {Globe,Link2,ScrollText,Terminal,X} from 'lucide-react';
import {t,useLanguage} from '../../i18n';
import {CopyAction} from './NativeReaderActions';
import {cliCommand,cliRule,connectPrompt,useStarlingAccess,type EntryApi} from './starlingAccess';
import '../../styles/automation-entry.css';

/** What it is and what to do with it on the left, its copy button always at the same place on the right. */
function Item({icon,title,note,copy,value,children}:{icon:ReactNode;title:string;note:string;copy:string;value:string|null|undefined;children?:ReactNode}){
 return <section><div className="agbrio-automation-head">{icon}<div><h3>{title}</h3><p>{note}</p></div><CopyAction text={value??null} label={copy} showLabel/></div>{value&&<pre tabIndex={0}><code>{value}</code></pre>}{children}</section>;
}

export function AutomationEntry({onConfigure,className='',api}:{onConfigure?:()=>void;className?:string;api?:EntryApi}){
 useLanguage();
 const [open,setOpen]=useState(false),{endpoint,cli,hasCli}=useStarlingAccess(api,open);
 return <Dialog.Root open={open} onOpenChange={setOpen}>
  <Dialog.Trigger asChild><button type="button" className={`agbrio-automation-trigger ${className}`.trim()}><Terminal size={19} aria-hidden/>MCP &amp; CLI</button></Dialog.Trigger>
  <Dialog.Portal>
   <Dialog.Overlay className="v3-role-dialog-overlay"/>
   <Dialog.Content className="agbrio-automation-dialog">
    <header><div><Dialog.Title>Starling MCP &amp; CLI</Dialog.Title><Dialog.Description>{t('连接 AI 助手用 MCP，本机操作用 CLI。')}</Dialog.Description></div><Dialog.Close asChild><button type="button" className="agbrio-automation-close" aria-label={t('关闭')}><X size={20} aria-hidden/></button></Dialog.Close></header>
    {endpoint===null&&<div className="agbrio-automation-fallback" role="status"><p>{t('暂时没有可用的 MCP 地址。请在 AI 助手设置检查连接。')}</p>{onConfigure&&<button type="button" onClick={()=>{setOpen(false);onConfigure();}}>{t('打开 AI 助手设置')}</button>}</div>}
    <Item icon={<Link2 size={20} aria-hidden/>} title={t('让 AI 连上 Starling')} note={t('发给 Codex、Claude Code 或其他 Agent，它会自己配好。')} copy={t('复制提示词')} value={endpoint&&connectPrompt(endpoint)}/>
    <Item icon={<Globe size={20} aria-hidden/>} title={t('在网页 AI 中添加')} note={t('先在网页中添加自定义 MCP 服务器，再在对话里选择 Starling。')} copy={t('复制 MCP 地址')} value={endpoint}>
     <ol><li>{t('打开网页 AI 的设置、应用或插件，选择「添加自定义 MCP 服务器」。')}</li><li>{t('名称填 Starling，地址填上方 MCP 地址，身份验证选 OAuth，再按提示登录并同意授权。')}</li><li>{t('回到对话，从应用或工具列表选择 Starling；支持 @ 的网页也可以输入 @ 选择。')}</li><li>{t('让它运行 starling_capabilities，看看实际得到了哪些权限。')}</li></ol>
     <p>{t('入口名称可能不同；是否支持自定义 MCP 及读写工具，以当前账号和工作区权限为准。')}</p>
    </Item>
    {hasCli?<>
     <Item icon={<Terminal size={20} aria-hidden/>} title={t('在这台电脑上用命令操作')} note={t(cli===null?'暂时无法读取本机 CLI 路径。':'用 PowerShell 7 运行，会列出全部可用命令。')} copy={t('复制命令')} value={cli&&cliCommand(cli)}/>
     <Item icon={<ScrollText size={20} aria-hidden/>} title={t('写进 AI 的规范')} note={t('放进 CLAUDE.md 或 AGENTS.md，AI 就会自己用 CLI 操作，不会让你去点界面。')} copy={t('复制规范')} value={cli&&cliRule(cli)}/>
    </>:<p className="agbrio-automation-note">{t('请到运行 Starling 的 Windows 电脑上，打开侧边栏的 MCP & CLI 获取本机命令。')}</p>}
   </Dialog.Content>
  </Dialog.Portal>
 </Dialog.Root>;
}
