import {t} from '../../i18n';
import type {AgentSkill} from './starterHarness';

/** Tools that are too heavy, too personal or too tied to one system to ship. The owner's own first
 * conversation writes them for this computer, from what each must do and how to prove it works. */
export const toolGuide=()=>[
 t('# 准备小工具\nStarling 只自带通用的检查。跟电脑系统、个人习惯有关的，由你按下面的说明在这台电脑上现写。'),
 t('## 都要守的\n- 先看团队资料夹里的 tools/README.md，已经有的直接用。Starling 的 CLI 里有的（先运行 Capabilities 看）不重做。\n- 放在 ~/starling-team/tools/，一个工具一个文件，能带参数直接运行。用这台电脑已经有的语言写，要装新软件先问用户。\n- 只读。不联网，不上传，不改别的程序的文件。\n- 只输出结论、数字和文件位置，不输出对话内容；疑似密码只报在哪个文件。\n- 读不到就写查不到，不当成 0，也不猜。大文件一行一行读，不整个放进内存。\n- 写完先试两次：一次用真实的例子，一次用故意做错的例子，两次结果都对才算好。试用的例子放临时文件夹，试完删掉。然后在 tools/README.md 写一行：什么时候用、怎么运行、结果怎么看。'),
 t('## handoff-check：该不该换新对话\n没有 HandoffCheck 命令时做。输入一条对话的 id，数它被压缩过几次、记录有多大。\n- Claude Code：~/.claude/projects/*/<id>.jsonl，数 type 是 system 且 subtype 是 compact_boundary 的行。满 20 次就换。\n- Codex：~/.codex/sessions 里文件名以 <id>.jsonl 结尾的，没有再看 ~/.codex/archived_sessions。数最外层 type 是 compacted 的行。满 20 次或超过 500 MB 就换。\n- Antigravity：~/.gemini/antigravity-cli/conversations/<id>.db，用 SQLite 的 mode=ro 打开，对话正在用也能读，数 steps 表里 step_type 是 23 的行。满 5 次或超过 150 MB 就换。\n要把每行当 JSON 解析后再判断，正文里提到这些词的不算；没写完的半行跳过。只给了 id、没说平台的，三处都找；找到好几个文件时用最近改过的。1 MB 按 100 万字节算。环境变量 CLAUDE_CONFIG_DIR、CODEX_HOME 改过位置的，按改过的找。\n结果三选一：HANDOFF 该换，OK 继续，UNKNOWN 查不到。用户另定了次数的，可以用参数传进去。'),
 t('## folder-check：团队资料夹有没有乱\n没有 TeamFolderCheck 命令时做。资料夹里 roles/<职责>/ 放 CURRENT.md 和 log 文件夹；knowledge/ 放 INDEX.md、notes、inbox 和 projects，都是 .md 文件。没有的部分就跳过，不算错。检查：\n- roles 里每个职责有没有 CURRENT.md，有没有比 log 里最新的一份旧两分钟以上，有没有超过 6000 字。\n- knowledge 里 INDEX.md 指向的文件在不在；notes 里的有没有都写进目录；每篇有没有一级标题和五个有内容的二级标题；有没有两篇内容大半相同；inbox 是不是满了 10 篇。\n- 有没有疑似密码、密钥或令牌，例如 sk-、ghp_、AKIA 开头的长串，或 PRIVATE KEY 字样。\n每个问题写清是哪一类、在哪个文件；没有问题就说 OK。'),
 t('## 问过用户再做的\n- disk-report：电脑空间不够时用。列出最占地方的文件夹，分成能重新生成的缓存、旧的安装包和下载、用户自己的东西三类。只列清单；要清理先给用户看，同意后移到回收站，不直接删。\n- language-check：用户嫌回复总变成别的语言时用。抽查最近的回复，报每个平台有几条不是用户用的语言、在哪几天。代码、命令和专有名词不算。\n- 同一件手工活做到第三次，也可以提议做成工具。先说清它省什么、多久用一次，用户同意再做。'),
];
export const toolsSkill=():AgentSkill=>({name:'starling-tools',description:t('准备或使用检查小工具时用。Starling 的 CLI 没有要用的检查命令（例如在 Mac 上），要看电脑空间被什么占了，要抽查回复的语言，或同一件手工活重复做了三次的时候。'),body:toolGuide().join('\n\n')});
