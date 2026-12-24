import '../../styles/agent-logo.css';
import antigravity from '../../assets/agents/antigravity.svg?inline';
import claude from '../../assets/agents/claude.svg?inline';
import codebuddy from '../../assets/agents/codebuddy.svg?inline';
import codex from '../../assets/agents/codex.svg?inline';
import copilot from '../../assets/agents/copilot.svg?inline';
import cursor from '../../assets/agents/cursor.svg?inline';
import gemini from '../../assets/agents/gemini.svg?inline';
import goose from '../../assets/agents/goose.svg?inline';
import grok from '../../assets/agents/grok.svg?inline';
import hermes from '../../assets/agents/hermes.svg?inline';
import kimi from '../../assets/agents/kimi.svg?inline';
import kiro from '../../assets/agents/kiro.svg?inline';
import opencode from '../../assets/agents/opencode.svg?inline';
import pi from '../../assets/agents/pi.svg?inline';
import qwen from '../../assets/agents/qwen.svg?inline';

/** Each app's own mark, on white because that is how every one of them is drawn. The marks belong to their owners. */
const logos:Record<string,string>={CLAUDE_CODE:claude,CODEX:codex,ANTIGRAVITY:antigravity,PI:pi,OPENCODE:opencode,GEMINI:gemini,COPILOT:copilot,QWEN:qwen,KIMI:kimi,CODEBUDDY:codebuddy,GROK:grok,CURSOR:cursor,GOOSE:goose,KIRO:kiro,HERMES:hermes};
export type AvatarKind='bridge'|'codex'|'claude'|'pi'|'antigravity';
const byKind:Record<Exclude<AvatarKind,'bridge'>,string>={codex,claude,pi,antigravity};
/** A background, not an image: the avatar's own picture rules would otherwise reach the badge too. */
const paint=(url:string)=>({backgroundImage:`url("${url}")`});
export const badgeLogo=(kind:AvatarKind)=>kind==='bridge'?undefined:paint(byKind[kind]);
export function AgentMark({id}:{id:string}){const logo=logos[id];return <span className="agent-mark" data-logo={Boolean(logo)} style={logo?paint(logo):undefined} aria-hidden>{logo?null:id.slice(0,2)}</span>;}
