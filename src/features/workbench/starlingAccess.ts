import {useEffect,useState} from 'react';
import {invoke,isTauri} from '@tauri-apps/api/core';
import {t} from '../../i18n';
import {request} from '../../mobile/api';
import {assistantMcpConfig} from './assistantClientInstructions';

export type EntryApi={mcp:()=>Promise<string|null>;cli?:()=>Promise<string|null>};
const desktop:EntryApi={
 mcp:()=>invoke<{mcpUrl:string|null}>('assistant_settings').then(value=>value.mcpUrl),
 cli:()=>invoke<{localMaintenance:{cliPath:string|null}}>('app_capabilities').then(value=>value.localMaintenance.cliPath),
};
const phone:EntryApi={mcp:()=>request<{mcpUrl:string|null}>('/assistant/settings').then(value=>value.mcpUrl)};
export const starlingAccess=():EntryApi=>isTauri()?desktop:phone;

/** The real address and command of this computer. `undefined` while reading, `null` when there is none. */
export function useStarlingAccess(given:EntryApi|undefined,active:boolean){
 const [api]=useState(()=>given??starlingAccess()),[endpoint,setEndpoint]=useState<string|null>(),[cli,setCli]=useState<string|null>();
 useEffect(()=>{
  if(!active)return;
  let current=true;setEndpoint(undefined);setCli(undefined);
  void api.mcp().then(url=>{if(current)setEndpoint(assistantMcpConfig(url)?url:null);},()=>{if(current)setEndpoint(null);});
  void api.cli?.().then(path=>{if(current)setCli(path??null);},()=>{if(current)setCli(null);});
  return()=>{current=false;};
 },[api,active]);
 return {endpoint,cli,hasCli:Boolean(api.cli)};
}
export const connectPrompt=(endpoint:string)=>t('请为当前客户端连接 Starling MCP：服务名 starling，Streamable HTTP 地址 {0}，使用 OAuth。先检查并复用已有配置，保留其他连接和授权；引导我完成登录和同意。连接后运行 starling_capabilities，列出实际授权的能力，不发送测试消息。若需要重连或重启客户端，请先告知我。',endpoint);
export const cliCommand=(path:string)=>`pwsh -NoProfile -File '${path.replace(/'/g,"''")}' -Command Capabilities`;
export const cliRule=(path:string)=>t('操作 Starling（查状态和报错、建区改名、换经理、移动成员、归档或继续对话）一律用本机 CLI，不截图、不点界面，也不要让用户代点。\n先运行：{0}\n以它列出的命令为准。写操作先生成并记下 RequestId；返回 UNKNOWN 或 UNCONFIRMED 时，用原来的 RequestId 查回执，不重发。',cliCommand(path));
