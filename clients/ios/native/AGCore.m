// Included by Agbrio.m. UIKit owns app UI; WKWebView is document/auth content
// only.
#import <JavaScriptCore/JavaScriptCore.h>
#import <QuickLook/QuickLook.h>
#import <UniformTypeIdentifiers/UniformTypeIdentifiers.h>
#include <errno.h>
#import <objc/runtime.h>
#include <stdlib.h>
static NSString *AGT(NSString *source) {
  static NSDictionary *dictionary;
  static NSString *language;
  static NSCache *cache;
  static dispatch_once_t once;
  dispatch_once(&once, ^{
    language =
        [NSUserDefaults.standardUserDefaults stringForKey:@"AGUILanguage"]
            ?: @"SYSTEM";
    if ([language isEqual:@"SYSTEM"]) {
      NSString *system =
          NSLocale.preferredLanguages.firstObject.lowercaseString;
      language = [system hasPrefix:@"zh"]
                     ? ([system containsString:@"hant"] ||
                                [system containsString:@"tw"] ||
                                [system containsString:@"hk"]
                            ? @"zh-TW"
                            : @"zh-CN")
                     : @"en";
    }
    NSString *name =
        [language isEqual:@"en"] ? @"NativeEnglish" : @"NativeTraditional";
    NSData *data = [NSData
        dataWithContentsOfURL:[NSBundle.mainBundle URLForResource:name
                                                    withExtension:@"json"]];
    dictionary = data ? [NSJSONSerialization JSONObjectWithData:data
                                                        options:0
                                                          error:nil]
                      : @{};
    cache = [NSCache new];
    cache.countLimit = 512;
  });
  if ([language isEqual:@"zh-CN"])
    return source;
  NSString *translated = dictionary[source];
  if (translated)
    return translated;
  if ([language isEqual:@"zh-TW"]) {
    translated = [cache objectForKey:source];
    if (!translated) {
      NSMutableString *value = [source mutableCopy];
      CFStringTransform((__bridge CFMutableStringRef)value, NULL,
                        CFSTR("Hans-Hant"), NO);
      translated = value;
      [cache setObject:translated forKey:source];
    }
    return translated;
  }
  return source;
}

typedef void (^AGDone)(id value, NSError *error);
static UITableViewCell *AGDecoratedCell(UITableView *, NSDictionary *);
// Pure data reduction shared with the tested PWA. This context has no DOM,
// network, credentials, or exported native objects. All presentation is UIKit.
static NSArray *AGReduce(NSString *name, NSArray *arguments) {
  NSCAssert(NSThread.isMainThread, @"Timeline reducers run on the UI thread");
  static JSContext *context;
  static dispatch_once_t once;
  dispatch_once(&once, ^{
    context = [JSContext new];
    NSString *source = [NSString
        stringWithContentsOfURL:[NSBundle.mainBundle URLForResource:@"Timeline"
                                                      withExtension:@"js"]
                       encoding:NSUTF8StringEncoding
                          error:nil];
    context[@"navigator"] =
        @{@"languages" : @[ @"zh-CN" ],
          @"language" : @"zh-CN"};
    [context evaluateScript:source];
  });
  NSString *pref =
      [NSUserDefaults.standardUserDefaults stringForKey:@"AGUILanguage"]
          ?: @"SYSTEM";
  NSString *lang =
      [pref isEqual:@"SYSTEM"] ? NSLocale.preferredLanguages.firstObject : pref;
  context[@"navigator"] =
      @{@"languages" : @[ lang ?: @"en" ],
        @"language" : lang ?: @"en"};
  context.exception = nil;
  JSValue *value = [context[@"AGTimeline"][name] callWithArguments:arguments];
  return context.exception ? nil : [value toArray];
}
static void AGOpenChat(UIViewController *, NSDictionary *);
static void AGOpenZones(UIViewController *);
static void AGOpenCreation(UIViewController *);
static void AGOpenPatrol(UIViewController *);
static void AGOpenNotificationLog(UIViewController *);
static void AGOpenBridge(UIViewController *, NSDictionary *);
static UIViewController *AGNativeRoot(void);
static BOOL AGNativeShortcut(UIViewController *, NSString *);
static id AGValue(id x) { return x == NSNull.null ? nil : x; }
static NSDictionary *AGDict(id x) {
  return [x isKindOfClass:NSDictionary.class] ? x : @{};
}
static NSArray *AGArray(id x) {
  return [x isKindOfClass:NSArray.class] ? x : @[];
}
static NSString *AGString(id x) {
  return [x isKindOfClass:NSString.class]
             ? x
             : ([x isKindOfClass:NSNumber.class] ? [x stringValue] : @"");
}
#import "AGScalar.h"
static AGScalar AGScalarValue(id value) {
  if (![value isKindOfClass:NSNumber.class])
    return AGFiniteScalar(false, 0);
  return AGFiniteScalar(true, [(NSNumber *)value doubleValue]);
}
static double AGDouble(id value) { return AGScalarValue(value).value; }
static NSInteger AGInteger(id value) {
  AGScalar v = AGScalarValue(value);
  if (!v.known || v.value >= (double)NSIntegerMax ||
      v.value < (double)NSIntegerMin)
    return 0;
  return (NSInteger)v.value;
}
static BOOL AGBool(id value) {
  AGScalar v = AGScalarValue(value);
  return v.known && v.value != 0;
}
static NSString *AGEscape(NSString *x) {
  return [x stringByAddingPercentEncodingWithAllowedCharacters:
                 NSCharacterSet.alphanumericCharacterSet]
             ?: @"";
}
static NSString *AGID(void) { return NSUUID.UUID.UUIDString; }
static NSString *AGExcerpt(NSString *text) {
  if (text.length <= 2400)
    return text;
  NSRange range =
      [text rangeOfComposedCharacterSequencesForRange:NSMakeRange(0, 2400)];
  return [[text substringWithRange:range]
      stringByAppendingFormat:@"\n… %@", AGT(@"阅读")];
}
static UIColor *AGAccent(void) {
  return [UIColor colorWithRed:.70 green:.28 blue:.15 alpha:1];
}
static NSString *AGState(id x) {
  NSString *s = AGString(x);
  return @{
    @"RUNNING" : AGT(@"执行中"),
    @"RESULT_READY" : AGT(@"结果已到达"),
    @"THINKING" : AGT(@"执行中"),
    @"COMPLETE" : AGT(@"本轮已结束"),
    @"TURN_ENDED" : AGT(@"本轮已结束"),
    @"WAITING_DECISION" : AGT(@"等你确认"),
    @"WAITING_REPLY" : AGT(@"等你回答"),
    @"RESULT_PENDING" : AGT(@"正在读取结果"),
    @"IDLE" : AGT(@"空闲"),
    @"ACTION_REQUIRED" : AGT(@"需要你处理"),
    @"INTERRUPTED" : AGT(@"已停止"),
    @"FAILED" : AGT(@"执行失败"),
    @"UNKNOWN" : AGT(@"状态待确认"),
    @"QUEUED" : AGT(@"排队中"),
    @"SENDING" : AGT(@"正在发送"),
    @"SENT" : AGT(@"原生已接收"),
    @"ACKNOWLEDGED" : AGT(@"已确认"),
    @"CANCELLED" : AGT(@"已撤回"),
    @"AVAILABLE" : AGT(@"可用"),
    @"UNAVAILABLE" : AGT(@"暂不可读"),
    @"ON" : AGT(@"已开启"),
    @"OFF" : AGT(@"已关闭"),
    @"PAUSED" : AGT(@"已暂停")
  }[s]
             ?: s;
}
static NSAttributedString *AGMarkdown(NSString *text) {
  static NSCache *rendered;
  static dispatch_once_t once;
  dispatch_once(&once, ^{
    rendered = [NSCache new];
    rendered.countLimit = 48;
    rendered.totalCostLimit = 8 * 1024 * 1024;
  });
  NSString *cacheKey =
      [NSString stringWithFormat:@"%@: %@",
                                 UIApplication.sharedApplication
                                     .preferredContentSizeCategory,
                                 text ?: @""];
  NSAttributedString *cached = [rendered objectForKey:cacheKey];
  if (cached)
    return cached;
  UIFont *body = [UIFont preferredFontForTextStyle:UIFontTextStyleBody];
  NSMutableAttributedString *result = [NSMutableAttributedString new];
  BOOL code = NO;
  for (NSString *raw in [(text ?: @"") componentsSeparatedByString:@"\n"]) {
    NSString *line = raw;
    NSString *trim = [line
        stringByTrimmingCharactersInSet:NSCharacterSet.whitespaceCharacterSet];
    if ([trim hasPrefix:@"```"]) {
      code = !code;
      continue;
    }
    if (!code && !trim.length)
      continue;
    UIFont *font = body;
    NSMutableParagraphStyle *paragraph = [NSMutableParagraphStyle new];
    paragraph.paragraphSpacing = 8;
    if (code || [line hasPrefix:@"|"])
      font = [[UIFontMetrics metricsForTextStyle:UIFontTextStyleBody]
          scaledFontForFont:
              [UIFont monospacedSystemFontOfSize:15
                                          weight:UIFontWeightRegular]];
    else if ([line hasPrefix:@"#"]) {
      NSRange prefix = [line rangeOfString:@"^#{1,6}\\s+"
                                   options:NSRegularExpressionSearch];
      if (prefix.location != NSNotFound) {
        NSUInteger level = prefix.length - 1;
        line = [line substringFromIndex:prefix.length];
        font = [UIFont preferredFontForTextStyle:level < 2
                                                     ? UIFontTextStyleTitle2
                                                     : UIFontTextStyleHeadline];
        paragraph.paragraphSpacingBefore = 12;
      }
    }
    NSMutableDictionary *attrs = [@{
      NSFontAttributeName : font,
      NSForegroundColorAttributeName : UIColor.labelColor,
      NSParagraphStyleAttributeName : paragraph
    } mutableCopy];
    if (code) {
      attrs[@"AGCode"] = @YES;
      attrs[NSBackgroundColorAttributeName] =
          UIColor.secondarySystemBackgroundColor;
    }
    [result appendAttributedString:
                [[NSAttributedString alloc]
                    initWithString:[line stringByAppendingString:@"\n"]
                        attributes:attrs]];
  }
  NSArray *patterns = @[
    @"!?\\[([^\\]]+)\\]\\(([^)]+)\\)", @"\\*\\*([^*\\n]+)\\*\\*",
    @"`([^`\\n]+)`"
  ];
  for (NSUInteger kind = 0; kind < patterns.count; kind++) {
    NSRegularExpression *re =
        [NSRegularExpression regularExpressionWithPattern:patterns[kind]
                                                  options:0
                                                    error:nil];
    for (NSTextCheckingResult *match in
         [[re matchesInString:result.string
                      options:0
                        range:NSMakeRange(0, result.length)]
             reverseObjectEnumerator]) {
      if ([result attribute:@"AGCode"
                     atIndex:match.range.location
              effectiveRange:nil])
        continue;
      NSString *value =
          [result.string substringWithRange:[match rangeAtIndex:1]];
      NSMutableDictionary *attrs =
          [[result attributesAtIndex:match.range.location
                      effectiveRange:nil] mutableCopy];
      if (kind == 0) {
        NSString *path =
            [result.string substringWithRange:[match rangeAtIndex:2]];
        if ([path hasPrefix:@"<"] && [path hasSuffix:@">"])
          path = [path substringWithRange:NSMakeRange(1, path.length - 2)];
        attrs[NSLinkAttributeName] = [@"agbrio-file://open?source="
            stringByAppendingString:AGEscape(path)];
      } else if (kind == 1)
        attrs[NSFontAttributeName] =
            [UIFont boldSystemFontOfSize:body.pointSize];
      else {
        attrs[NSFontAttributeName] =
            [UIFont monospacedSystemFontOfSize:body.pointSize
                                        weight:UIFontWeightRegular];
        attrs[NSBackgroundColorAttributeName] =
            UIColor.secondarySystemBackgroundColor;
      }
      [result replaceCharactersInRange:match.range
                  withAttributedString:[[NSAttributedString alloc]
                                           initWithString:value
                                               attributes:attrs]];
    }
  }
  if (text.length < 200000)
    [rendered setObject:result forKey:cacheKey cost:result.length * 16];
  return result;
}
static void AGAlert(UIViewController *vc, NSString *title, NSString *message) {
  if (vc.presentedViewController)
    return;
  UIAlertController *a =
      [UIAlertController alertControllerWithTitle:title
                                          message:message
                                   preferredStyle:UIAlertControllerStyleAlert];
  [a addAction:[UIAlertAction actionWithTitle:AGT(@"知道了")
                                        style:UIAlertActionStyleCancel
                                      handler:nil]];
  [vc presentViewController:a animated:YES completion:nil];
}
static void AGConfirm(UIViewController *vc, NSString *title, NSString *message,
                      void (^work)(void)) {
  UIAlertController *a =
      [UIAlertController alertControllerWithTitle:title
                                          message:message
                                   preferredStyle:UIAlertControllerStyleAlert];
  [a addAction:[UIAlertAction actionWithTitle:AGT(@"取消")
                                        style:UIAlertActionStyleCancel
                                      handler:nil]];
  [a addAction:[UIAlertAction actionWithTitle:AGT(@"确认")
                                        style:UIAlertActionStyleDefault
                                      handler:^(id _) {
                                        work();
                                      }]];
  [vc presentViewController:a animated:YES completion:nil];
}
static void AGPrompt(UIViewController *vc, NSString *title, NSString *value,
                     BOOL secret, void (^done)(NSString *)) {
  UIAlertController *a =
      [UIAlertController alertControllerWithTitle:title
                                          message:nil
                                   preferredStyle:UIAlertControllerStyleAlert];
  [a addTextFieldWithConfigurationHandler:^(UITextField *f) {
    f.text = value;
    f.secureTextEntry = secret;
    f.autocapitalizationType = UITextAutocapitalizationTypeNone;
    f.autocorrectionType = UITextAutocorrectionTypeNo;
  }];
  [a addAction:[UIAlertAction actionWithTitle:AGT(@"取消")
                                        style:UIAlertActionStyleCancel
                                      handler:nil]];
  [a addAction:[UIAlertAction actionWithTitle:AGT(@"确定")
                                        style:UIAlertActionStyleDefault
                                      handler:^(id _) {
                                        done(a.textFields.firstObject.text
                                                 ?: @"");
                                      }]];
  [vc presentViewController:a animated:YES completion:nil];
}

@interface AGAPI : NSObject <NSURLSessionTaskDelegate>
@property NSURL *origin;
@property NSURLSession *session;
@property NSMutableDictionary *cache;
@property NSMutableDictionary<NSString *, NSMutableArray *> *inflight;
@property BOOL initialized;
+ (instancetype)shared;
- (void)request:(NSString *)path
           body:(NSDictionary *)body
     completion:(AGDone)done;
- (void)request:(NSString *)path
         method:(NSString *)method
           body:(NSDictionary *)body
     completion:(AGDone)done;
- (void)download:(NSURL *)url completion:(void (^)(NSURL *, NSError *))done;
- (void)importOwnWebSession:(void (^)(void))done;
- (NSString *)scope:(NSString *)key;
@end
@implementation AGAPI
+ (instancetype)shared {
  static AGAPI *api;
  static dispatch_once_t once;
  dispatch_once(&once, ^{
    api = [AGAPI new];
    api.cache = [NSMutableDictionary dictionary];
    api.inflight = [NSMutableDictionary dictionary];
    api.origin =
        AGOrigin([NSUserDefaults.standardUserDefaults stringForKey:AGOriginKey]
                     ?: AGDefaultOrigin);
    NSURLSessionConfiguration *c =
        NSURLSessionConfiguration.defaultSessionConfiguration;
    c.timeoutIntervalForRequest = 20;
    c.timeoutIntervalForResource = 30;
    c.HTTPMaximumConnectionsPerHost = 4;
    c.URLCache = nil;
    api.session = [NSURLSession sessionWithConfiguration:c
                                                delegate:api
                                           delegateQueue:nil];
  });
  return api;
}
- (NSString *)scope:(NSString *)key {
  return [NSString
      stringWithFormat:@"native:%@:%@", self.origin.absoluteString, key];
}
- (void)importOwnWebSession:(void (^)(void))done {
  // Only this installation's own WebKit cookies for this exact origin. No
  // native provider credentials, Safari data, or cross-device session material
  // is read.
  [WKWebsiteDataStore.defaultDataStore
          .httpCookieStore getAllCookies:^(NSArray<NSHTTPCookie *> *cookies) {
    for (NSHTTPCookie *c in cookies) {
      NSString *domain = [c.domain hasPrefix:@"."]
                             ? [c.domain substringFromIndex:1]
                             : c.domain;
      BOOL exact =
          [domain caseInsensitiveCompare:self.origin.host] == NSOrderedSame;
      BOOL parent =
          [c.domain hasPrefix:@"."] &&
          [self.origin.host.lowercaseString
              hasSuffix:[@"." stringByAppendingString:domain.lowercaseString]];
      if (exact || parent)
        [NSHTTPCookieStorage.sharedHTTPCookieStorage setCookie:c];
    }
    done();
  }];
}
- (void)request:(NSString *)path
           body:(NSDictionary *)body
     completion:(AGDone)done {
  [self request:path method:body ? @"POST" : @"GET" body:body completion:done];
}
- (void)request:(NSString *)path
         method:(NSString *)method
           body:(NSDictionary *)body
     completion:(AGDone)done {
  NSAssert(NSThread.isMainThread, @"UI API calls are serialized on main");
  NSAssert(([@[ @"GET", @"POST", @"DELETE" ] containsObject:method]),
           @"Unsupported API method");
  NSURL *origin = self.origin;
  NSURL *url = [NSURL URLWithString:[@"/v1/mobile" stringByAppendingString:path]
                      relativeToURL:origin]
                   .absoluteURL;
  if (!AGSameOrigin(url, origin)) {
    done(nil, [NSError errorWithDomain:@"Agbrio"
                                  code:1
                              userInfo:@{
                                NSLocalizedDescriptionKey :
                                    AGT(@"服务器地址无效")
                              }]);
    return;
  }
  BOOL read = [method isEqual:@"GET"];
  NSString *key = [origin.absoluteString stringByAppendingString:path];
  if (read && self.inflight[key]) {
    [self.inflight[key] addObject:[done copy]];
    return;
  }
  if (read)
    self.inflight[key] = [NSMutableArray arrayWithObject:[done copy]];
  NSMutableURLRequest *r = [NSMutableURLRequest requestWithURL:url];
  r.HTTPMethod = method;
  r.cachePolicy = NSURLRequestReloadIgnoringLocalCacheData;
  [r setValue:@"application/json" forHTTPHeaderField:@"Accept"];
  [r setValue:origin.absoluteString forHTTPHeaderField:@"Origin"];
  if (body) {
    [r setValue:@"application/json" forHTTPHeaderField:@"Content-Type"];
    r.HTTPBody = [NSJSONSerialization dataWithJSONObject:body
                                                 options:0
                                                   error:nil];
  }
  [[self.session
      dataTaskWithRequest:r
        completionHandler:^(NSData *data, NSURLResponse *response,
                            NSError *error) {
          NSHTTPURLResponse *http = (id)response;
          id value = data ? [NSJSONSerialization
                                JSONObjectWithData:data
                                           options:NSJSONReadingFragmentsAllowed
                                             error:nil]
                          : nil;
          if (!error &&
              (http.statusCode < 200 || http.statusCode >= 300 || !value)) {
            NSString *message = AGString(AGDict(value)[@"error"]);
            if (!message.length)
              message = http.statusCode == 401 || http.statusCode == 403
                            ? AGT(@"登录需要核对，请到设置重新连接。")
                            : AGT(@"读取未完成，请检查网络与电脑上的 Agbrio。");
            error = [NSError
                errorWithDomain:@"AgbrioHTTP"
                           code:http.statusCode
                       userInfo:@{NSLocalizedDescriptionKey : message}];
          }
          dispatch_async(dispatch_get_main_queue(), ^{
            NSError *resultError = error;
            id resultValue = value;
            if (!AGSameOrigin(origin, self.origin)) {
              resultError = [NSError
                  errorWithDomain:@"Agbrio"
                             code:2
                         userInfo:@{
                           NSLocalizedDescriptionKey :
                               AGT(@"服务器已切换，旧请求结果已忽略。")
                         }];
              resultValue = nil;
            }
            if (read) {
              NSArray *callbacks = [self.inflight[key] copy];
              [self.inflight removeObjectForKey:key];
              if (!resultError && data.length < 256 * 1024) {
                if (self.cache.count >= 8)
                  [self.cache removeAllObjects];
                self.cache[key] = resultValue;
              }
              for (AGDone callback in callbacks)
                callback(resultValue, resultError);
            } else
              done(resultValue, resultError);
          });
        }] resume];
}
- (void)URLSession:(NSURLSession *)session
                          task:(NSURLSessionTask *)task
    willPerformHTTPRedirection:(NSHTTPURLResponse *)response
                    newRequest:(NSURLRequest *)request
             completionHandler:(void (^)(NSURLRequest *))completionHandler {
  // Mutations are never replayed by a redirect, including same-origin 307/308.
  completionHandler([task.originalRequest.HTTPMethod isEqual:@"GET"] &&
                            AGSameOrigin(request.URL, task.originalRequest.URL)
                        ? request
                        : nil);
}
- (void)download:(NSURL *)url completion:(void (^)(NSURL *, NSError *))done {
  if (!AGSameOrigin(url, self.origin)) {
    done(nil, [NSError errorWithDomain:@"Agbrio" code:1 userInfo:nil]);
    return;
  }
  [[self.session
      downloadTaskWithURL:url
        completionHandler:^(NSURL *temp, NSURLResponse *response,
                            NSError *error) {
          NSURL *target = nil;
          if (!error && [(NSHTTPURLResponse *)response statusCode] == 200) {
            NSURL *dir = [NSFileManager.defaultManager
                             URLsForDirectory:NSDocumentDirectory
                                    inDomains:NSUserDomainMask]
                             .firstObject;
            dir = [dir URLByAppendingPathComponent:AGID() isDirectory:YES];
            [NSFileManager.defaultManager
                       createDirectoryAtURL:dir
                withIntermediateDirectories:YES
                                 attributes:@{
                                   NSFileProtectionKey :
                                       NSFileProtectionCompleteUntilFirstUserAuthentication
                                 }
                                      error:&error];
            [dir setResourceValue:@YES
                           forKey:NSURLIsExcludedFromBackupKey
                            error:nil];
            target = [dir URLByAppendingPathComponent:response.suggestedFilename
                                                              .lastPathComponent
                                                          ?: AGT(@"文件")];
            if (!error)
              [NSFileManager.defaultManager moveItemAtURL:temp
                                                    toURL:target
                                                    error:&error];
          } else if (!error)
            error = [NSError
                errorWithDomain:@"Agbrio"
                           code:1
                       userInfo:@{
                         NSLocalizedDescriptionKey :
                             AGT(@"文件链接已失效，请返回原消息重新打开。")
                       }];
          dispatch_async(dispatch_get_main_queue(), ^{
            done(error ? nil : target, error);
          });
        }] resume];
}
@end

@interface AGList : UITableViewController
@property BOOL preservesTableHeader;
@property NSArray<NSDictionary *> *rows;
@property NSString *statusText;
@property NSTimer *timer;
@property NSTimeInterval interval;
@property BOOL loading;
@property BOOL retiring;
@property NSArray *renderedRows;
@property NSURL *boundOrigin;
- (void)reload;
- (void)render;
- (void)releaseRows;
- (void)push:(UIViewController *)controller;
- (void)mutate:(NSString *)path
          body:(NSDictionary *)body
    completion:(AGDone)done;
@end
static NSDictionary *AGRow(NSString *title, NSString *subtitle,
                           void (^action)(void)) {
  NSMutableDictionary *r =
      [@{@"title" : title ?: @"", @"subtitle" : subtitle ?: @""} mutableCopy];
  if (action)
    r[@"action"] = [action copy];
  return r;
}
// Compare what is painted, not observation clocks or callback identities.
// This preserves selection/scroll and avoids re-laying out messages every poll.
static NSDictionary *AGVisualSignature(NSDictionary *visual) {
  NSMutableDictionary *signature = [NSMutableDictionary dictionary];
  for (NSString *key in @[
         @"type",      @"key",       @"role",       @"text",      @"preview",
         @"state",     @"tone",      @"model",      @"source",    @"at",
         @"timestamp", @"avatar",    @"avatarKind", @"newResult", @"unread",
         @"delivery",  @"enabled",   @"group",      @"cells",     @"alt",
         @"scope",     @"documents", @"nodes",      @"meter"
       ])
    if (visual[key])
      signature[key] = visual[key];
  NSDictionary *message = AGDict(visual[@"message"]);
  NSMutableDictionary *identity = [NSMutableDictionary dictionary];
  for (NSString *key in
       @[ @"id", @"turnId", @"nativeMessageId", @"revision", @"text" ])
    if (message[key])
      identity[key] = message[key];
  if (identity.count)
    signature[@"message"] = identity;
  if (AGDouble(visual[@"at"]) > 0 || AGDouble(visual[@"timestamp"]) > 0)
    signature[@"minute"] =
        @((long long)(NSDate.date.timeIntervalSince1970 / 60));
  return signature;
}
@implementation AGList
- (instancetype)init {
  return [self initWithStyle:UITableViewStyleInsetGrouped];
}
- (instancetype)initWithStyle:(UITableViewStyle)style {
  if ((self = [super initWithStyle:style])) {
    _rows = @[];
    _boundOrigin = AGAPI.shared.origin;
    _interval = 15;
  }
  return self;
}
- (void)viewDidLoad {
  [super viewDidLoad];
  self.view.backgroundColor = UIColor.systemGroupedBackgroundColor;
  UIActivityIndicatorView *spinner = [[UIActivityIndicatorView alloc]
      initWithActivityIndicatorStyle:UIActivityIndicatorViewStyleMedium];
  [spinner startAnimating];
  self.tableView.backgroundView = spinner;
  self.tableView.estimatedRowHeight = 76;
  self.tableView.rowHeight = UITableViewAutomaticDimension;
  self.refreshControl = [UIRefreshControl new];
  [self.refreshControl addTarget:self
                          action:@selector(reload)
                forControlEvents:UIControlEventValueChanged];
  [NSNotificationCenter.defaultCenter
      addObserver:self
         selector:@selector(suspend)
             name:UIApplicationDidEnterBackgroundNotification
           object:nil];
  [NSNotificationCenter.defaultCenter
      addObserver:self
         selector:@selector(resume)
             name:UIApplicationDidBecomeActiveNotification
           object:nil];
}
- (void)viewWillAppear:(BOOL)animated {
  [super viewWillAppear:animated];
  [self resume];
}
- (void)viewDidAppear:(BOOL)animated {
  [super viewDidAppear:animated];
  self.retiring = NO;
  [self resume];
}
- (void)viewWillDisappear:(BOOL)animated {
  [super viewWillDisappear:animated];
  [self suspend];
  self.retiring = self.isMovingFromParentViewController ||
                  self.navigationController.isBeingDismissed;
}
- (void)viewDidDisappear:(BOOL)animated {
  [super viewDidDisappear:animated];
  if (self.retiring)
    [self releaseRows];
}
- (void)releaseRows {
  // UIKit still asks the outgoing page for cells during a Back transition.
  // Release action closures only after it disappears, without reloading a
  // half-cleared subclass data source into the active navigation animation.
  self.rows = @[];
  self.renderedRows = nil;
}
- (void)dealloc {
  [self.timer invalidate];
  [NSNotificationCenter.defaultCenter removeObserver:self];
}
- (void)suspend {
  [self.timer invalidate];
  self.timer = nil;
}
- (void)resume {
  if (!AGAPI.shared.initialized)
    return;
  if (!AGSameOrigin(self.boundOrigin, AGAPI.shared.origin)) {
    if (self.navigationController.viewControllers.firstObject != self) {
      [self.navigationController popToRootViewControllerAnimated:NO];
      return;
    }
    self.boundOrigin = AGAPI.shared.origin;
    self.rows = @[];
    self.renderedRows = nil;
  }
  if (!self.isViewLoaded || !self.view.window ||
      UIApplication.sharedApplication.applicationState !=
          UIApplicationStateActive)
    return;
  if ((self.navigationController &&
       self.navigationController.topViewController != self) ||
      (self.tabBarController && self.tabBarController.selectedViewController !=
                                    self.navigationController) ||
      self.presentedViewController || self.timer)
    return;
  [self reload];
  if (self.interval > 0)
    self.timer = [NSTimer scheduledTimerWithTimeInterval:self.interval
                                                  target:self
                                                selector:@selector(reload)
                                                userInfo:nil
                                                 repeats:YES];
}
- (void)reload {
  [self.refreshControl endRefreshing];
}
- (void)render {
  if (self.retiring && !self.view.window) {
    [self releaseRows];
    return;
  }
  [self.refreshControl endRefreshing];
  self.tableView.backgroundView = nil;
  NSMutableArray *display =
      [NSMutableArray arrayWithObject:self.statusText ?: @""];
  for (NSDictionary *r in self.rows)
    [display addObject:@[
      r[@"title"] ?: @"", r[@"subtitle"] ?: @"",
      AGVisualSignature(AGDict(r[@"visual"]))
    ]];
  BOOL changed = ![self.renderedRows isEqual:display];
  self.renderedRows = display;
  if (!self.preservesTableHeader && self.statusText.length) {
    UILabel *label = [UILabel new];
    label.text = self.statusText;
    label.numberOfLines = 0;
    label.font = [UIFont preferredFontForTextStyle:UIFontTextStyleFootnote];
    label.adjustsFontForContentSizeCategory = YES;
    label.textColor = UIColor.secondaryLabelColor;
    CGFloat width = MAX(100, self.tableView.bounds.size.width - 40);
    CGFloat height =
        [label sizeThatFits:CGSizeMake(width, CGFLOAT_MAX)].height + 24;
    UIView *wrap = [[UIView alloc]
        initWithFrame:CGRectMake(0, 0, self.tableView.bounds.size.width,
                                 height)];
    label.frame = CGRectInset(wrap.bounds, 20, 12);
    [wrap addSubview:label];
    self.tableView.tableHeaderView = wrap;
  } else if (!self.preservesTableHeader)
    self.tableView.tableHeaderView = nil;
  if (changed)
    [self.tableView reloadData];
}
- (NSInteger)tableView:(UITableView *)table
    numberOfRowsInSection:(NSInteger)section {
  return self.rows.count;
}
- (UITableViewCell *)tableView:(UITableView *)table
         cellForRowAtIndexPath:(NSIndexPath *)index {
  UITableViewCell *decorated = AGDecoratedCell(table, self.rows[index.row]);
  if (decorated)
    return decorated;
  UITableViewCell *c = [table dequeueReusableCellWithIdentifier:@"row"];
  if (!c)
    c = [[UITableViewCell alloc] initWithStyle:UITableViewCellStyleSubtitle
                               reuseIdentifier:@"row"];
  // Form switches share this reuse identifier with ordinary navigation rows.
  // Clear the old view, not only accessoryType, before configuring this row.
  c.accessoryView = nil;
  NSDictionary *r = self.rows[index.row];
  c.textLabel.text = r[@"title"];
  c.textLabel.font = [UIFont preferredFontForTextStyle:UIFontTextStyleBody];
  c.textLabel.adjustsFontForContentSizeCategory = YES;
  c.textLabel.numberOfLines = 0;
  c.detailTextLabel.text = r[@"subtitle"];
  c.detailTextLabel.font =
      [UIFont preferredFontForTextStyle:UIFontTextStyleFootnote];
  c.detailTextLabel.adjustsFontForContentSizeCategory = YES;
  c.detailTextLabel.numberOfLines = 4;
  c.accessoryType = r[@"action"] ? UITableViewCellAccessoryDisclosureIndicator
                                 : UITableViewCellAccessoryNone;
  c.selectionStyle = r[@"action"] ? UITableViewCellSelectionStyleDefault
                                  : UITableViewCellSelectionStyleNone;
  return c;
}
- (void)tableView:(UITableView *)table
    didSelectRowAtIndexPath:(NSIndexPath *)index {
  [table deselectRowAtIndexPath:index animated:YES];
  void (^action)(void) = self.rows[index.row][@"action"];
  if (action)
    action();
}
- (void)push:(UIViewController *)controller {
  [self.navigationController pushViewController:controller animated:YES];
}
- (void)mutate:(NSString *)path
          body:(NSDictionary *)body
    completion:(AGDone)done {
  if (!AGSameOrigin(self.boundOrigin, AGAPI.shared.origin)) {
    AGAlert(self, AGT(@"服务器已切换"),
            AGT(@"请返回列表后重新打开，不会向另一台服务器提交原页面内容。"));
    return;
  }
  if (self.loading)
    return;
  self.loading = YES;
  [AGAPI.shared
         request:path
            body:body
      completion:^(id x, NSError *e) {
        self.loading = NO;
        if (e) {
          if ([self isKindOfClass:NSClassFromString(@"AGForm")])
            self.navigationItem.rightBarButtonItem.enabled = NO;
          AGAlert(self, AGT(@"操作结果需要核对"),
                  [e.localizedDescription
                      stringByAppendingString:
                          AGT(@"\n不会自动重试。请返回原页面刷新核对记录。")]);
        }
        if (done)
          done(x, e);
        else if (!e)
          [self reload];
      }];
}
@end

@interface AGChoice : AGList <UISearchResultsUpdating>
@property NSArray *choices;
@property UISearchController *choiceSearch;
@property NSMutableSet *selected;
@property BOOL multiple;
@property(copy) void (^done)(NSArray *);
@end
@implementation AGChoice
- (void)viewDidLoad {
  [super viewDidLoad];
  self.interval = 0;
  self.choiceSearch =
      [[UISearchController alloc] initWithSearchResultsController:nil];
  self.choiceSearch.searchResultsUpdater = self;
  self.choiceSearch.obscuresBackgroundDuringPresentation = NO;
  self.navigationItem.searchController = self.choiceSearch;
  self.navigationItem.hidesSearchBarWhenScrolling = NO;
  self.definesPresentationContext = YES;
  self.navigationItem.rightBarButtonItem =
      [[UIBarButtonItem alloc] initWithTitle:AGT(@"完成")
                                       style:UIBarButtonItemStyleDone
                                      target:self
                                      action:@selector(finish)];
  [self reload];
}
- (void)updateSearchResultsForSearchController:
    (UISearchController *)controller {
  [self reload];
}
- (void)reload {
  NSMutableArray *rows = [NSMutableArray array];
  for (NSDictionary *c in self.choices) {
    NSString *query = self.choiceSearch.searchBar.text.lowercaseString ?: @"";
    if (query.length &&
        ![[NSString stringWithFormat:@"%@ %@ %@", AGString(c[@"label"]),
                                     AGString(c[@"detail"]),
                                     AGString(c[@"value"])]
                .lowercaseString containsString:query])
      continue;
    NSString *value = AGString(c[@"value"]);
    [rows addObject:AGRow([NSString stringWithFormat:@"%@%@",
                                                     [self.selected
                                                         containsObject:value]
                                                         ? @"✓ "
                                                         : @"",
                                                     AGString(c[@"label"])],
                          AGString(c[@"detail"]), ^{
                            if (!self.multiple) {
                              [self.selected removeAllObjects];
                              [self.selected addObject:value];
                              [self finish];
                            } else {
                              if ([self.selected containsObject:value])
                                [self.selected removeObject:value];
                              else
                                [self.selected addObject:value];
                              [self reload];
                            }
                          })];
  }
  self.rows = rows;
  [self render];
}
- (void)finish {
  NSArray *selected = self.selected.allObjects;
  void (^done)(NSArray *) = self.done;
  [self.navigationController popViewControllerAnimated:NO];
  done(selected);
}
@end
static void AGChoose(UIViewController *vc, NSString *title, NSArray *choices,
                     NSArray *selected, BOOL multiple,
                     void (^done)(NSArray *)) {
  AGChoice *c = [AGChoice new];
  c.title = title;
  c.choices = choices;
  c.selected = [NSMutableSet setWithArray:selected ?: @[]];
  c.multiple = multiple;
  c.done = done;
  [vc.navigationController pushViewController:c animated:YES];
}
static NSDictionary *AGOption(NSString *value, NSString *label) {
  return @{@"value" : value ?: @"", @"label" : label ?: value ?: @""};
}
static NSArray *AGModelEfforts(NSArray *models, NSString *selected) {
  NSMutableArray *choices =
      [NSMutableArray arrayWithObject:AGOption(@"", AGT(@"沿用默认"))];
  for (NSDictionary *model in models)
    if ([AGString(model[@"model"]) isEqual:selected] ||
        [AGString(model[@"id"]) isEqual:selected])
      for (NSDictionary *effort in AGArray(
               model[@"supportedReasoningEfforts"])) {
        NSString *value = AGString(effort[@"reasoningEffort"]);
        if (value.length)
          [choices
              addObject:AGOption(value, AGString(effort[@"description"]).length
                                            ? effort[@"description"]
                                            : value)];
      }
  return choices;
}

@interface AGEditor : UIViewController
@property NSString *value;
@property UITextView *text;
@property(copy) void (^done)(NSString *);
@end
@implementation AGEditor
- (void)viewDidLoad {
  [super viewDidLoad];
  self.view.backgroundColor = UIColor.systemBackgroundColor;
  self.text = [UITextView new];
  self.text.font = [UIFont preferredFontForTextStyle:UIFontTextStyleBody];
  self.text.adjustsFontForContentSizeCategory = YES;
  self.text.text = self.value;
  self.text.translatesAutoresizingMaskIntoConstraints = NO;
  self.text.textContainerInset = UIEdgeInsetsMake(16, 16, 16, 16);
  [self.view addSubview:self.text];
  [NSLayoutConstraint activateConstraints:@[
    [self.text.topAnchor
        constraintEqualToAnchor:self.view.safeAreaLayoutGuide.topAnchor],
    [self.text.leadingAnchor constraintEqualToAnchor:self.view.leadingAnchor],
    [self.text.trailingAnchor constraintEqualToAnchor:self.view.trailingAnchor],
    [self.text.bottomAnchor
        constraintEqualToAnchor:self.view.keyboardLayoutGuide.topAnchor]
  ]];
  self.navigationItem.rightBarButtonItem =
      [[UIBarButtonItem alloc] initWithTitle:AGT(@"完成")
                                       style:UIBarButtonItemStyleDone
                                      target:self
                                      action:@selector(finish)];
}
- (void)finish {
  self.done(self.text.text);
  [self.navigationController popViewControllerAnimated:YES];
}
@end
@interface AGInputCell : UITableViewCell
@property UILabel *fieldLabel;
@property UITextField *input;
@end
@implementation AGInputCell
- (instancetype)initWithStyle:(UITableViewCellStyle)style
              reuseIdentifier:(NSString *)identifier {
  if ((self = [super initWithStyle:style reuseIdentifier:identifier])) {
    self.selectionStyle = UITableViewCellSelectionStyleNone;
    self.fieldLabel = [UILabel new];
    self.fieldLabel.font =
        [UIFont preferredFontForTextStyle:UIFontTextStyleFootnote];
    self.fieldLabel.adjustsFontForContentSizeCategory = YES;
    self.fieldLabel.textColor = UIColor.secondaryLabelColor;
    self.fieldLabel.numberOfLines = 0;
    self.input = [UITextField new];
    self.input.font = [UIFont preferredFontForTextStyle:UIFontTextStyleBody];
    self.input.adjustsFontForContentSizeCategory = YES;
    self.input.clearButtonMode = UITextFieldViewModeWhileEditing;
    UIStackView *stack = [[UIStackView alloc]
        initWithArrangedSubviews:@[ self.fieldLabel, self.input ]];
    stack.axis = UILayoutConstraintAxisVertical;
    stack.spacing = 2;
    stack.translatesAutoresizingMaskIntoConstraints = NO;
    [self.contentView addSubview:stack];
    [NSLayoutConstraint activateConstraints:@[
      [stack.leadingAnchor
          constraintEqualToAnchor:self.contentView.layoutMarginsGuide
                                      .leadingAnchor],
      [stack.trailingAnchor
          constraintEqualToAnchor:self.contentView.layoutMarginsGuide
                                      .trailingAnchor],
      [stack.topAnchor constraintEqualToAnchor:self.contentView.topAnchor
                                      constant:10],
      [stack.bottomAnchor constraintEqualToAnchor:self.contentView.bottomAnchor
                                         constant:-10],
      [self.input.heightAnchor constraintGreaterThanOrEqualToConstant:44]
    ]];
  }
  return self;
}
@end
@interface AGForm : AGList <UITextFieldDelegate>
@property NSArray *fields;
@property NSMutableDictionary *values;
@property(copy) void (^submit)(NSDictionary *, AGForm *);
@property NSString *submitTitle;
@end
@implementation AGForm
- (void)viewDidLoad {
  [super viewDidLoad];
  self.interval = 0;
  if (!self.values)
    self.values = [NSMutableDictionary dictionary];
  self.tableView.keyboardDismissMode =
      UIScrollViewKeyboardDismissModeInteractive;
  self.navigationItem.rightBarButtonItem =
      [[UIBarButtonItem alloc] initWithTitle:self.submitTitle ?: AGT(@"保存")
                                       style:UIBarButtonItemStyleDone
                                      target:self
                                      action:@selector(save)];
  [self reload];
}
- (void)save {
  [self.view endEditing:YES];
  if (!AGSameOrigin(self.boundOrigin, AGAPI.shared.origin)) {
    AGAlert(self, AGT(@"服务器已切换"), AGT(@"请返回后重新打开此表单。"));
    return;
  }
  if (self.loading)
    return;
  for (NSDictionary *field in self.fields) {
    if (![field[@"type"] isEqual:@"number"] || field[@"options"])
      continue;
    NSString *text = [AGString(self.values[field[@"key"]])
        stringByTrimmingCharactersInSet:NSCharacterSet
                                            .whitespaceAndNewlineCharacterSet];
    const char *start = text.UTF8String;
    char *end = NULL;
    errno = 0;
    long long value = strtoll(start, &end, 10);
    if (errno == ERANGE || end == start || *end != '\0') {
      AGAlert(self, AGT(@"请输入有效整数"), field[@"label"]);
      return;
    }
    self.values[field[@"key"]] = @(value);
  }
  for (NSDictionary *f in self.fields)
    if (AGBool(f[@"required"]) && !AGString(self.values[f[@"key"]]).length) {
      AGAlert(self, AGT(@"请填写完整"), f[@"label"]);
      return;
    }
  if (self.submit)
    self.submit([self.values copy], self);
}
- (void)reload {
  NSMutableArray *rows = [NSMutableArray array];
  for (NSDictionary *field in self.fields) {
    NSString *key = field[@"key"], *label = field[@"label"],
             *kind = field[@"type"];
    id value = self.values[key];
    NSString *detail =
        [kind isEqual:@"secret"]
            ? ([AGString(value) length] ? AGT(@"已填写") : AGT(@"未填写"))
        : [value isKindOfClass:NSArray.class]
            ? [value componentsJoinedByString:@"、"]
        : [kind isEqual:@"bool"]
            ? (AGBool(value) ? AGT(@"已开启") : AGT(@"已关闭"))
            : AGString(value);
    if (!field[@"options"] &&
        [@[ @"line", @"secret", @"number" ] containsObject:kind]) {
      [rows addObject:AGRow(label, detail, nil)];
      continue;
    }
    [rows addObject:AGRow(label, detail, ^{
            if ([kind isEqual:@"bool"]) {
              self.values[key] = @(!AGBool(value));
              [self reload];
            } else if (field[@"options"]) {
              AGChoose(self, label, field[@"options"],
                       [value isKindOfClass:NSArray.class]
                           ? value
                           : (value ? @[ value ] : @[]),
                       [kind isEqual:@"multi"], ^(NSArray *s) {
                         if ([s containsObject:@"__ag_freeform__"]) {
                           AGPrompt(self, label, @"", NO, ^(NSString *text) {
                             NSMutableArray *answers = [s mutableCopy];
                             [answers removeObject:@"__ag_freeform__"];
                             if (text.length)
                               [answers addObject:text];
                             self.values[key] = [kind isEqual:@"multi"]
                                                    ? (id)answers
                                                    : (id)text;
                             [self reload];
                           });
                         } else {
                           self.values[key] = [kind isEqual:@"multi"]
                                                  ? (id)s
                                                  : (s.firstObject ?: @"");
                           [self reload];
                         }
                       });
            } else if ([kind isEqual:@"text"]) {
              AGEditor *e = [AGEditor new];
              e.title = label;
              e.value = AGString(value);
              e.done = ^(NSString *text) {
                self.values[key] = text;
                [self reload];
              };
              [self push:e];
            } else
              AGPrompt(self, label, AGString(value), [kind isEqual:@"secret"],
                       ^(NSString *text) {
                         self.values[key] = [kind isEqual:@"number"]
                                                ? @([text integerValue])
                                                : (id)text;
                         [self reload];
                       });
          })];
  }
  self.rows = rows;
  [self render];
}
- (UITableViewCell *)tableView:(UITableView *)table
         cellForRowAtIndexPath:(NSIndexPath *)index {
  if (index.row >= self.fields.count)
    return [super tableView:table cellForRowAtIndexPath:index];
  NSDictionary *field = self.fields[index.row];
  NSString *kind = field[@"type"], *key = field[@"key"];
  if (!field[@"options"] &&
      [@[ @"line", @"secret", @"number" ] containsObject:kind]) {
    // Field identity is stable even when dynamic forms insert another row.
    NSString *identifier = [@"input:" stringByAppendingString:key];
    AGInputCell *cell = [table dequeueReusableCellWithIdentifier:identifier];
    if (!cell) {
      cell = [[AGInputCell alloc] initWithStyle:UITableViewCellStyleDefault
                                reuseIdentifier:identifier];
      __weak AGForm *weak = self;
      [cell.input addAction:[UIAction actionWithHandler:^(UIAction *action) {
                    AGForm *form = weak;
                    if (form)
                      form.values[key] =
                          ((UITextField *)action.sender).text ?: @"";
                  }]
           forControlEvents:UIControlEventEditingChanged];
    }
    cell.fieldLabel.text = field[@"label"];
    cell.input.accessibilityLabel = field[@"label"];
    cell.input.delegate = self;
    cell.input.secureTextEntry = [kind isEqual:@"secret"];
    cell.input.autocorrectionType = UITextAutocorrectionTypeNo;
    cell.input.autocapitalizationType = UITextAutocapitalizationTypeNone;
    cell.input.smartQuotesType = UITextSmartQuotesTypeNo;
    cell.input.smartDashesType = UITextSmartDashesTypeNo;
    cell.input.spellCheckingType = UITextSpellCheckingTypeNo;
    cell.input.keyboardType = [kind isEqual:@"number"]
                                  ? UIKeyboardTypeNumbersAndPunctuation
                                  : UIKeyboardTypeDefault;
    cell.input.returnKeyType = UIReturnKeyDone;
    if (!cell.input.isFirstResponder)
      cell.input.text = AGString(self.values[key]);
    return cell;
  }
  UITableViewCell *cell = [super tableView:table cellForRowAtIndexPath:index];
  cell.accessoryView = nil;
  if ([field[@"type"] isEqual:@"bool"]) {
    UISwitch *toggle = [UISwitch new];
    toggle.on = AGBool(self.values[field[@"key"]]);
    toggle.accessibilityLabel = field[@"label"];
    __weak AGForm *weak = self;
    [toggle addAction:[UIAction actionWithHandler:^(UIAction *action) {
              AGForm *form = weak;
              form.values[field[@"key"]] = @(((UISwitch *)action.sender).on);
              [form reload];
            }]
        forControlEvents:UIControlEventValueChanged];
    cell.accessoryView = toggle;
    cell.accessoryType = UITableViewCellAccessoryNone;
  }
  return cell;
}
- (BOOL)textFieldShouldReturn:(UITextField *)field {
  [field resignFirstResponder];
  return YES;
}
- (void)tableView:(UITableView *)table
    didSelectRowAtIndexPath:(NSIndexPath *)index {
  if (index.row < self.fields.count) {
    NSDictionary *field = self.fields[index.row];
    if (!field[@"options"] &&
        [@[ @"line", @"secret", @"number" ] containsObject:field[@"type"]]) {
      [((AGInputCell *)[table
            cellForRowAtIndexPath:index]).input becomeFirstResponder];
      return;
    }
  }
  [super tableView:table didSelectRowAtIndexPath:index];
}
@end
static NSDictionary *AGField(NSString *key, NSString *label, NSString *type,
                             NSArray *options) {
  NSMutableDictionary *f =
      [@{@"key" : key, @"label" : label, @"type" : type ?: @"line"}
          mutableCopy];
  if (options)
    f[@"options"] = options;
  return f;
}
static AGForm *AGMakeForm(NSString *title, NSArray *fields,
                          NSDictionary *values,
                          void (^submit)(NSDictionary *, AGForm *)) {
  AGForm *f = [AGForm new];
  f.title = title;
  f.fields = fields;
  f.values = [values mutableCopy];
  f.submit = submit;
  return f;
}

@interface AGReader
    : UIViewController <UITextViewDelegate, QLPreviewControllerDataSource>
@property NSString *content;
@property(copy) void (^link)(NSString *);
@property NSURL *fileURL;
@end
@implementation AGReader
- (void)viewDidLoad {
  [super viewDidLoad];
  self.view.backgroundColor = UIColor.systemBackgroundColor;
  UITextView *v = [UITextView new];
  v.editable = NO;
  v.delegate = self;
  v.font = [UIFont preferredFontForTextStyle:UIFontTextStyleBody];
  v.adjustsFontForContentSizeCategory = YES;
  v.textContainerInset = UIEdgeInsetsMake(16, 16, 24, 16);
  v.autoresizingMask =
      UIViewAutoresizingFlexibleWidth | UIViewAutoresizingFlexibleHeight;
  v.frame = self.view.bounds;
  v.dataDetectorTypes = UIDataDetectorTypeLink;
  v.attributedText = AGMarkdown(self.content);
  [self.view addSubview:v];
  self.navigationItem.rightBarButtonItem = [[UIBarButtonItem alloc]
      initWithImage:[UIImage systemImageNamed:@"square.and.arrow.up"]
              style:UIBarButtonItemStylePlain
             target:self
             action:@selector(share)];
}
- (UIAction *)textView:(UITextView *)textView
    primaryActionForTextItem:(UITextItem *)item
               defaultAction:(UIAction *)defaultAction {
  if (item.contentType != UITextItemContentTypeLink || !self.link)
    return defaultAction;
  NSURL *url = item.link;
  return [UIAction actionWithHandler:^(UIAction *action) {
    if ([url.scheme isEqual:@"agbrio-file"]) {
      NSURLComponents *p = [NSURLComponents componentsWithURL:url
                                      resolvingAgainstBaseURL:NO];
      self.link(p.queryItems.firstObject.value ?: @"");
    } else
      self.link(url.absoluteString);
  }];
}
- (void)share {
  UIActivityViewController *s=[[UIActivityViewController alloc]initWithActivityItems:@[self.fileURL?:self.content?:@""] applicationActivities:nil];
  s.popoverPresentationController.barButtonItem =
      self.navigationItem.rightBarButtonItem;
  [self presentViewController:s animated:YES completion:nil];
}
- (NSInteger)numberOfPreviewItemsInPreviewController:(QLPreviewController *)c {
  return self.fileURL ? 1 : 0;
}
- (id<QLPreviewItem>)previewController:(QLPreviewController *)c
                    previewItemAtIndex:(NSInteger)i {
  return self.fileURL;
}
@end
