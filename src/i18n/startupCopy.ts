import {getLanguage} from "./locale";
import {productText} from "./productName";
// Keep the boot shell independent of React and the full dictionaries. The
// corresponding catalog entries are checked by the localization tests.
const english:Record<string,string>={"Starling 正在连接":"Starling connecting","正在连接…":"Connecting…","重试":"Retry","连接暂时不可用":"Connection unavailable"};
const traditional:Record<string,string>={"Starling 正在连接":"Starling 正在連線","正在连接…":"正在連線…","重试":"重試","连接暂时不可用":"連線暫時不可用"};
export function startupText(source:string){const language=getLanguage();const shown=language==="en"?english[source]??source:language==="zh-TW"?traditional[source]??source:source;return productText(shown);}
