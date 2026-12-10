import type {ClaudeTaskTree} from './watchChatApi';
import {t} from '../../i18n';
export function claudeTaskSummary(tree:ClaudeTaskTree){
 if(tree.attention)return t('子对话有 {0} 项需要处理',tree.attention);
 if(tree.running)return t('子对话执行中 · {0} 项',tree.running);
 if(tree.unknown||tree.limited)return t('子对话状态尚未全部确认');
 return tree.nodes.length?t('子对话本轮均已结束'):null;
}
