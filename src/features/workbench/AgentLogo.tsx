import '../../styles/agent-logo.css';
import {addedLabel} from './acpAgents';

/** Each app's own mark, on white because that is how every one of them is drawn. The marks belong to their owners. */
const files=import.meta.glob<string>('../../assets/agents/*.svg',{eager:true,query:'?inline',import:'default'});
/** `kilo.svg` is the mark of KILO. Claude Code's file carries the shorter name. */
const logos:Record<string,string>=Object.fromEntries(Object.entries(files).map(([path,url])=>{const name=path.slice(path.lastIndexOf('/')+1,-4);return [name==='claude'?'CLAUDE_CODE':name.toUpperCase(),url];}));
/** A conversation's app: one of the three with their own connection, or the id of an ACP app. */
export type AvatarKind='bridge'|'codex'|'claude'|'pi'|(string&{});
const byKind:Record<string,string>={codex:logos.CODEX,claude:logos.CLAUDE_CODE,pi:logos.PI};
/** A background, not an image: the avatar's own picture rules would otherwise reach the badge too. */
const paint=(url:string)=>({backgroundImage:`url("${url}")`});
export const badgeLogo=(kind:AvatarKind)=>{const logo=kind==='bridge'?undefined:byKind[kind]??logos[kind];return logo?paint(logo):undefined;};
/** An app without a mark of its own is known by its first letters. */
export const initials=(id:string,length=2)=>(addedLabel(id)??id).slice(0,length).toUpperCase();
export function AgentMark({id}:{id:string}){const logo=logos[id];return <span className="agent-mark" data-logo={Boolean(logo)} style={logo?paint(logo):undefined} aria-hidden>{logo?null:initials(id)}</span>;}
