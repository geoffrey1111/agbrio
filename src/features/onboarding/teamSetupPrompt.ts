import {t} from '../../i18n';
import {cliRule,harnessText,type AgentSkill,type HarnessChoice} from './starterHarness';
import {toolGuide} from './toolsSkill';

/** The interview happens in the owner's own AI app, never inside Starling. The same text is a skill
 * there and, for a conversation that has no skills yet, a prompt that stands on its own. */
const interview=()=>[
 t('# 搭团队：先聊清楚，再动手'),
 t('你现在是我的管理对话，也负责把团队搭起来。整个过程就在这条对话里进行，我不用去别的窗口。先确认你能用 Starling 的 CLI；用不了就告诉我卡在哪，先别往下问。'),
 t('## 一、问我五件事\n一次只问一个，给两到四个选项，我也可以自己说。我说“你定”就按常见做法定，并告诉我定了什么。已经知道的不重复问。\n1. 平时主要让 Agent 做什么？（写软件 / 做内容和设计 / 做研究写报告 / 都有）\n2. 有没有已经在用的规范、流程或 Skill？有就让我给位置，你先读完，再告诉我哪些直接用、哪些重复、哪些冲突。冲突的由我选，不改我的原文件。\n3. 哪个平台做哪类事？先看 Starling 里有哪些平台能派活，给我填好一版，我来改。\n4. 经验记在哪？（只放这台电脑，先这样最省事 / GitHub 私有仓库，换电脑也在 / 我已有的 Notion 或 Obsidian / 先不要）\n5. 什么时候来找我？（只在要我拍板时 / 每件做完都说一声 / 每天汇总一次）'),
 t('## 二、给我一份方案，等我点头\n用一张表写清：\n- 职责：叫什么、管什么、不管什么、用哪个平台。先从两三个开始，忙不过来再加。\n- 每个职责对应的 Skill：什么时候用、步骤、必须守的几条、怎样算做完。\n- 路由：哪类事归哪个职责、先读哪个 Skill。\n- 谁向谁汇报，什么情况来找我。\n- 团队资料夹放在哪：里面有每个职责的进度，和大家共用的经验库。\n- 准备哪些小工具：Starling 的 CLI 已经有的不用做，缺的检查按「准备小工具」补上，其余的问我要不要。\n- 会新建哪些对话，会写哪些文件。\n我说“可以”之前，什么都不要创建。'),
];
const build=()=>[
 t('## 三、照方案搭\n每做完一步先核对，再做下一步。卡住就说明原因，不跳过。\n1. 写 Skill。每个职责一个，放在 ~/.claude/skills/<名字>/SKILL.md，同样的一份放 ~/.agents/skills/<名字>/SKILL.md，这样各平台都读得到。已有同名文件时先问我。\n2. 写路由。用同样的办法写一个叫 team-router 的 Skill，内容是方案里的路由表，说明写“开工前先读，查这件事归哪个职责、用哪个 Skill”。以后改分工只改它。\n3. 建管理区，由你当管理。你自己的对话 id：Claude Code 是 claude_code: 加环境变量 CLAUDE_CODE_SESSION_ID，Codex 是环境变量 CODEX_THREAD_ID，Antigravity 是 antigravity: 加会话 id。读不到就在 ListManagementZones 和对话列表里找，并和我核对。命令是 ChangeManagementZone，内容 {"action":"CREATE","name":"团队名","managerId":"你的 id"}。已经有你当管理的区就直接用它。\n4. 建执行对话。Codex 和 Antigravity 用 CreateConversation 直接建，第一条消息写清它的职责、要读的 Skill、自己的进度文件和汇报格式。Claude Code 的新对话只能由我打开，你把要粘贴的第一句话给我。\n5. 加进管理区。每次先读最新的 revision，再用 ChangeManagementZone 的 ADD；然后用 SetMemberNotifications 把汇报设成 IMPORTANT。\n6. 建团队资料夹，默认 ~/starling-team，并把位置写进 team-router。\n   - roles/<职责>/CURRENT.md：每个职责一份，写它管什么、正在做什么、下一步、我定过的要求。压缩或换对话后靠它接着干。\n   - knowledge/：经验库。INDEX.md 是目录，notes 放整理过的，inbox 放刚记下的，projects 放只跟一个项目有关的。我在第 4 问选了别处的，就建在那里，分法一样；我选先不要的，不建，并提醒我在 Starling 的协作规范里关掉「攒一个经验库」。\n   经验库建好后试写一条，再读回来确认。\n7. 照「准备小工具」（Skill 名是 starling-tools）写好方案里定的小工具，试过再登记，并把 tools 的位置写进 team-router。'),
 t('## 四、跑通一件小事\n挑一件几分钟能做完的真事，派给一个执行对话，等它交付，你验收，再告诉我结果。最后用几行话说明：团队有谁、规则写在哪些文件、以后怎么改分工。\n以后我说“调整团队”，就回到第二步，只改要变的部分。'),
];
export const teamSetupSkill=():AgentSkill=>({name:'starling-setup',description:t('搭团队或调整团队时用。用户说要搭团队、定分工、加减职责、整理 Skill 路由，或第一次用 Starling 时，先问清楚，再建职责、Skill 和管理区。'),body:[...interview(),...build()].join('\n\n')});
/** Short enough for a Claude link. It relies on the skill already being on this computer. */
export const teamSetupOpening=()=>t('你是我的管理对话。请用 starling-setup 这个 Skill 帮我搭团队：先一个一个问我问题，出方案，我同意后再建。');
/** Complete on its own: paste it into any conversation of any app that can run commands here. */
export const teamSetupPrompt=(choice:HarnessChoice,cliPath:string|null)=>[...interview(),t('## Starling 的 CLI'),cliRule(cliPath),...build(),...toolGuide(),t('## 团队都要守的规范'),harnessText(choice,cliPath)].join('\n\n');
