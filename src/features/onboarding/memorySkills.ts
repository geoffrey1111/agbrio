import {t} from '../../i18n';
import type {AgentSkill} from './starterHarness';

/** What survives a long conversation: where each role stands, and how the next conversation takes over. */
export const memorySkill=():AgentSkill=>({name:'starling-memory',description:t('保存进度或换新对话时用。你长期负责一摊事，刚做完一件或用户刚拍板；对话被自动压缩过，准备继续之前；压缩太多次、开始忘事，要让新对话接手的时候。'),body:[
  t('# 存进度、换新对话'),
  t('## 放在哪\n团队资料夹默认是 ~/starling-team。搭团队时选了别处的，以 team-router 里写的为准；没有就先建。每个职责一个文件夹：\n- roles/<职责>/CURRENT.md：现在的状态。只留还有效的内容，每次整份更新，控制在一页左右。\n- roles/<职责>/log/<日期时间>-<一句话>.md：每次存档一份，只加不改。\n一个职责同一时间只由一条对话写。没有权限写这个文件夹时告诉用户，由用户决定换位置还是给权限。密码、密钥和令牌不写进去，只写它放在哪。'),
  t('## CURRENT.md 写什么\n1. 管什么、不管什么、向谁汇报。\n2. 正在做的每件事：做到哪一步、下一步是什么、谁在做、怎样算完成。\n3. 用户定过的要求和禁令：照抄原话，写上日期。\n4. 试过但不行的办法，和不行的原因。\n5. 相关的文件、分支和链接；还在等谁回复什么。\n6. 最近一次 HandoffCheck 的结果和时间。'),
  t('## 什么时候存\n做完一件、派出或收回一件、用户拍板或否决、准备停下来的时候。没有变化就不存。'),
  t('## 被压缩之后\n发现上文变成了一段摘要，就是被压缩过。先读 CURRENT.md 和最近一份 log，核对手上的事现在的真实状态，再用 HandoffCheck 看要不要换新对话，然后继续。摘要和文件对不上时，去看实际情况，不靠猜。'),
  t('## 什么时候换新对话\n每做完一件事、每次被压缩之后，用 starling-cli 里的 CLI 跑一次 HandoffCheck，它直接数这条对话的压缩次数和大小。结果是 HANDOFF 就换，OK 就继续。用户另定了次数的，加上 -MaxCompactions <次数>。\n没有这个命令时，用团队资料夹 tools 里的 handoff-check，还没有就照 starling-tools 做一个。结果是 UNKNOWN 时自己数：Claude Code 和 Codex 按 20 次，其他按 5 次。没到次数但开始忘记要求、重复做过的事，也换。做完手上这一小步就换，不拖到整件事做完。'),
  t('## 怎么换\n命令的写法见 starling-cli。\n1. 更新 CURRENT.md，再往 log 里写一份交接，写明新对话要做的第一件事。自查：新对话只看这两份，能不能不问人就接着做。\n2. 开新对话。Codex、Antigravity 等用 CreateConversation 建；Claude Code 的新对话只能由用户打开，把第一句话给用户粘贴。第一句话是：你接手 <旧对话 id> 的 <职责>。先读 <CURRENT.md 的路径> 和 <交接的路径>，再做交接里的第一件事。\n3. 等新对话说清它接了什么、先做什么，再往下。\n4. 换管理区，每次写之前先读最新的 revision。执行对话：用 ChangeManagementZone 的 ADD 加新的，用 SetMemberNotifications 把汇报设成 IMPORTANT，再 REMOVE 旧的。管理对话：用 ReplaceZoneManager 换成新的。\n5. 用 HandoffCheck -SessionId <新对话 id> 读回，确认它已经在原来的管理区、位置没错。旧对话从此只回一句：已换到 <新对话 id>。旧对话不删除。\n哪一步没成功就停在那一步，写明原因，告诉管理对话或用户，不反复重试。'),
 ].join('\n\n')});
/** What survives a project: lessons, found through a one-line index and reviewed before they are trusted. */
export const knowledgeSkill=():AgentSkill=>({name:'starling-knowledge',description:t('查经验或记经验时用。找原因、选方案、定流程、改方向之前；返工、被用户否决、用户定下长期规矩之后；用户说“记一下”或问“以前怎么做的”的时候。'),body:[
  t('# 经验库：先查，再记'),
  t('只放以后还用得上的判断，不放聊天记录和日常进度。现在的要求和实际情况，永远排在旧经验前面。'),
  t('## 放在哪\n默认是 ~/starling-team/knowledge。搭团队时选了别处的，以 team-router 里写的为准，分法一样：\n- INDEX.md：目录。一行一条，写遇到什么情况、看哪一篇。\n- notes/：整理过、可以信的。\n- inbox/：刚记下、还没整理的。\n- projects/<项目>/：只有这个项目会踩的坑。'),
  t('## 什么时候查\n要查：找原因、在几个办法里选、定流程或方向、同一件事第二次没做好、用户问以前怎么做的。不用查：做法已经清楚的小改动。\n先读 INDEX.md，对得上才打开那一篇；没有就继续做，不翻遍整个库。inbox 里的只当线索，并说明还没整理。用上了就告诉用户它改变了什么。'),
  t('## 什么时候记\n先问一句：以后会不会有人因为不知道这件事，再走同样的弯路？不会就不记。\n值得记：代价明显的返工、被用户否决的做法和理由、用户定下的长期规矩、试过确实好用的办法、原来的判断被推翻。\n不记：日常进度、普通小错、没有证据的猜测、库里已经有的。'),
  t('## 怎么记\n一件事一篇，文件名用日期加主题。先放 inbox；只跟一个项目有关的放 projects。记之前先搜有没有类似的，有就补进那一篇。开头用一级标题写主题，下面五个二级标题，每个都要有内容：\n## 发生了什么\n## 为什么会这样\n## 试过但走不通的办法\n## 结论和证据\n## 哪些情况不适用\n密码、密钥和令牌不写。'),
  t('## 怎么整理\ninbox 满 10 篇，或用户说“整理经验库”时做一次。先用 starling-cli 里的 CLI 跑 TeamFolderCheck（资料夹不在默认位置时加 -Folder <位置>；没有这个命令时用 tools 里的 folder-check，做法见 starling-tools），它会列出重复的、缺内容的、没进目录的和可能写进了密码的，逐条处理。然后：重复的合并；站得住的移进 notes，在 INDEX.md 加一行；没用的列出来，问过用户再删。新经验推翻了旧的，在旧的那篇开头写明被哪篇代替。'),
 ].join('\n\n')});
