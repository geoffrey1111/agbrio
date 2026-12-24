import {useId,useState,type FormEvent} from 'react';
import {ChevronDown,LoaderCircle,Plus} from 'lucide-react';
import {t} from '../../i18n';
import type {AgentSetupApi,FoundAgent} from './agentSetup';

const failure=(code:string)=>{
 if(code.includes('NAME_INVALID'))return t('名字要 2 到 32 个字符，只用英文字母、数字和空格。');
 if(code.includes('NAME_TAKEN'))return t('已经有叫这个名字的 Agent 了，换一个名字。');
 if(code.includes('COMMAND_INVALID'))return t('启动命令写法不对。先写程序名或完整路径，路径里有空格就用英文双引号包起来。');
 if(code.includes('NOT_INSTALLED'))return t('这台电脑上找不到这个程序。先装好它，或者写完整路径。');
 if(code.includes('NOT_STARTED'))return t('这个程序启动不了。先在终端里确认它能运行。');
 if(code.includes('NOT_ACP'))return t('没有收到 ACP 回应。请检查命令是不是少了开启 ACP 的参数。');
 if(code.includes('LIMIT'))return t('自己添加的 Agent 已经到上限了。');
 return t('没有保存成功，请再试一次。');
};

/** An app outside the catalog: a name and the command its own documentation gives. Kept only once it answers. */
export function AddOwnAgent({api,onFound,onAdded}:{api:AgentSetupApi;onFound:(rows:FoundAgent[])=>void;onAdded?:(id:string)=>void}){
 const [open,setOpen]=useState(false),[name,setName]=useState(''),[command,setCommand]=useState(''),[busy,setBusy]=useState(false),[error,setError]=useState(''),id=useId();
 async function add(event:FormEvent){
  event.preventDefault();if(busy||!name.trim()||!command.trim())return;
  setBusy(true);setError('');
  try{const added=await api.addOwn(name.trim(),command.trim());onFound(await api.scan());onAdded?.(added);setName('');setCommand('');setOpen(false);}
  catch(reason){setError(failure(String(reason)));}
  finally{setBusy(false);}
 }
 return <div className="agent-own">
  <button type="button" className="agent-own-open" aria-expanded={open} aria-controls={`${id}-form`} onClick={()=>setOpen(value=>!value)}><Plus size={16} aria-hidden/><span><strong>{t('自己添加一个')}</strong><small>{t('名单里没有，但支持 ACP 协议的 Agent')}</small></span><ChevronDown size={16} aria-hidden/></button>
  {open&&<form id={`${id}-form`} onSubmit={event=>void add(event)}>
   <label><span>{t('名字')}</span><input value={name} maxLength={32} disabled={busy} placeholder="My Agent" autoComplete="off" spellCheck={false} aria-describedby={`${id}-name`} onChange={event=>setName(event.target.value)}/><small id={`${id}-name`}>{t('用英文字母、数字和空格。')}</small></label>
   <label><span>{t('启动命令')}</span><input value={command} maxLength={1000} disabled={busy} placeholder="my-agent acp" autoComplete="off" autoCapitalize="none" spellCheck={false} aria-describedby={`${id}-command`} onChange={event=>setCommand(event.target.value)}/><small id={`${id}-command`}>{t('在它的官方说明里找 ACP 一节，照抄启动命令。不要写密钥。')}</small></label>
   {error&&<p className="agent-error" role="alert">{error}</p>}
   <div><button type="submit" className="first-run-copy" disabled={busy||!name.trim()||!command.trim()}>{busy&&<LoaderCircle size={14} className="v4-progress-spinner" aria-hidden/>}{t(busy?'正在试着连接…':'试连并添加')}</button><small>{t('会在这台电脑上启动它一次，确认能连上才保存。')}</small></div>
  </form>}
 </div>;
}

/** The command it is started with, and the way to take it off the list. */
export function OwnAgentDetails({api,row,onFound}:{api:AgentSetupApi;row:FoundAgent;onFound:(rows:FoundAgent[])=>void}){
 const [asked,setAsked]=useState(false),[failed,setFailed]=useState(false);
 async function remove(){setFailed(false);try{await api.removeOwn(row.id);onFound(await api.scan());}catch{setFailed(true);}}
 return <><p className="agent-own-command">{t('启动命令')}<code>{row.command}</code></p>
  {asked&&<p>{t('只从 Starling 的名单里拿掉。程序和以前的对话都还在，用同样的名字加回来就能接着用。')}</p>}{failed&&<p role="alert">{t('没有移除成功，请再试一次。')}</p>}
  <div className="agent-actions">{asked?<><button type="button" onClick={()=>void remove()}>{t('确认移除')}</button><button type="button" onClick={()=>setAsked(false)}>{t('取消')}</button></>:<button type="button" onClick={()=>setAsked(true)}>{t('移除')}</button>}</div></>;
}
