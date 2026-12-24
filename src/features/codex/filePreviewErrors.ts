import {t} from '../../i18n';
/** One plain reason per known failure, so the reader knows whether retrying can help. */
export function previewProblem(error:unknown){
 const text=String(error instanceof Error?error.message:error);
 if(text.includes('MEDIA_FILE_UNAVAILABLE'))return t('电脑上找不到这个文件，可能已经移动、改名或删除。');
 if(text.includes('MEDIA_ROOT_UNAVAILABLE'))return t('这条对话的工作文件夹已经不在，找不到里面的文件。');
 if(text.includes('MEDIA_SOURCE_EXPIRED')||text.includes('MEDIA_SOURCE_MISMATCH'))return t('暂时读不到这条消息的原始记录，无法确认文件位置。可以稍后重试，或复制路径到电脑上打开。');
 if(text.includes('MEDIA_NONLOCAL_REFERENCE'))return t('这是网络路径，不会自动打开。请复制路径，在电脑上自行打开。');
 if(text.includes('MEDIA_OUTSIDE_PROJECT'))return t('这个路径不是可以打开的文件。');
 if(text.includes('MEDIA_FILE_CHANGED'))return t('文件刚刚被改动过，请重新读取。');
 if(text.includes('MEDIA_EXPLORER_UNAVAILABLE'))return t('没能打开文件夹窗口，请再试一次。');
 if(text.includes('MEDIA_REPARSE_REFERENCE_REQUIRES_LOCAL_PATH'))return t('这个路径经过一个快捷跳转的文件夹，不会自动打开。请复制路径，在电脑上自行打开。');
 if(text.includes('MEDIA_BUSY'))return t('打开的文件太多，请稍等再试。');
 return t('文件暂不可用，请确认文件仍存在，或重新读取链接。');
}
