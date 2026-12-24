import {t,useLanguage} from "../../i18n";
import {CopyAction} from "./NativeReaderActions";

const examples=[
 {title:"汇总进度",description:"把多个执行对话的进展、阻塞和待决策事项，整理到一个管理对话里。",prompt:"先发现 Starling 的实际工具和权限，只读查看我指定的管理区或对话，汇总进度、阻塞和需要我决定的事项。先问我要跟进哪些任务，不发送任何消息，不创建订阅或定时任务。"},
 {title:"交接任务",description:"把规划对话的要求交给执行对话，再把结果带回来；具体方向以实际工具权限为准。",prompt:"我想用 Starling 协调规划和执行。先读取实际能力，问我要用哪个管理区、谁规划、谁执行，以及哪些情况必须问我。确认精确对话和授权范围后再提出交接方案；不要仅凭这段示例发送消息。"},
 {title:"集中处理决策",description:"让助手整理要你拍板的问题，等你回答后，再按授权继续跟进。",prompt:"先只读整理我指定任务里需要本人决定的问题，附上来源和可选方案。收到我的实际回答后，再按现有权限提出下一步；不要替我选择、提交原生决策或自动扩大接管范围。"},
];

export function AssistantOverview(){
 useLanguage();
 return <section className="assistant-overview" aria-label={t("可以让助手做什么？")}>
  <details className="assistant-examples"><summary>{t("可以让助手做什么？")}</summary><ul>{examples.map(example=><li key={example.title}><div><strong>{t(example.title)}</strong><p>{t(example.description)}</p></div><CopyAction text={t(example.prompt)} label={t("复制{0}示例",t(example.title))}/></li>)}</ul></details>
 </section>;
}
