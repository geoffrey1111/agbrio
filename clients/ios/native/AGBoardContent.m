@interface AGBoardMessageProxy : NSObject <WKScriptMessageHandler>
@property(weak) id<WKScriptMessageHandler> target;
@end
@implementation AGBoardMessageProxy
- (void)userContentController:(WKUserContentController *)c
      didReceiveScriptMessage:(WKScriptMessage *)m {
  [self.target userContentController:c didReceiveScriptMessage:m];
}
@end
@interface AGPublishedDocument
    : UIViewController <WKScriptMessageHandler, WKNavigationDelegate>
@property WKWebView *web;
@property NSDictionary *snapshot;
@property NSString *boardID;
@property BOOL legacy;
@property BOOL injected;
@property NSURL *boundOrigin;
@property NSMutableSet *assetRequests;
@end
@implementation AGPublishedDocument
- (void)viewDidLoad {
  [super viewDidLoad];
  self.boundOrigin = AGAPI.shared.origin;
  self.view.backgroundColor = UIColor.systemBackgroundColor;
  self.assetRequests = [NSMutableSet set];
  WKWebViewConfiguration *config = [WKWebViewConfiguration new];
  config.websiteDataStore = WKWebsiteDataStore.nonPersistentDataStore;
  AGBoardMessageProxy *proxy = [AGBoardMessageProxy new];
  proxy.target = self;
  [config.userContentController addScriptMessageHandler:proxy
                                                   name:@"boardAsset"];
  self.web = [[WKWebView alloc] initWithFrame:self.view.bounds
                                configuration:config];
  self.web.navigationDelegate = self;
  self.web.autoresizingMask =
      UIViewAutoresizingFlexibleWidth | UIViewAutoresizingFlexibleHeight;
  [self.view addSubview:self.web];
  NSString *host = [NSString
      stringWithContentsOfURL:[NSBundle.mainBundle URLForResource:@"BoardHost"
                                                    withExtension:@"js"]
                     encoding:NSUTF8StringEncoding
                        error:nil];
  NSString *shell = [NSString
      stringWithContentsOfURL:[NSBundle.mainBundle URLForResource:@"BoardShell"
                                                    withExtension:@"html"]
                     encoding:NSUTF8StringEncoding
                        error:nil];
  NSString *html = [shell stringByReplacingOccurrencesOfString:@"/* AG_HOST */"
                                                    withString:host ?: @""];
  [self.web loadHTMLString:html baseURL:nil];
}
- (void)viewDidDisappear:(BOOL)animated {
  [super viewDidDisappear:animated];
  if (!self.navigationController)
    [self.web.configuration.userContentController
        removeScriptMessageHandlerForName:@"boardAsset"];
}
- (void)webView:(WKWebView *)web
    didFinishNavigation:(WKNavigation *)navigation {
  if (self.injected || !AGString(self.snapshot[@"html"]).length)
    return;
  self.injected = YES;
  NSString *bridge = [NSString
      stringWithContentsOfURL:[NSBundle.mainBundle
                                  URLForResource:self.legacy ? @"LegacyFrame"
                                                             : @"PublishedFrame"
                                   withExtension:@"js"]
                     encoding:NSUTF8StringEncoding
                        error:nil];
  NSString *css =
      [NSString stringWithContentsOfURL:[NSBundle.mainBundle
                                            URLForResource:@"MobileInputs"
                                             withExtension:@"css"]
                               encoding:NSUTF8StringEncoding
                                  error:nil];
  NSData *data =
      [NSJSONSerialization dataWithJSONObject:@[
        self.snapshot, bridge ?: @"", css ?: @"", @(self.legacy), AGID()
      ]
                                      options:NSJSONWritingFragmentsAllowed
                                        error:nil];
  NSString *json = [[NSString alloc] initWithData:data
                                         encoding:NSUTF8StringEncoding];
  [web evaluateJavaScript:[NSString
                              stringWithFormat:@"window.AGLoad(...%@)", json]
        completionHandler:nil];
}
- (void)respond:(NSString *)function
        request:(NSString *)request
          value:(id)value {
  NSData *data = [NSJSONSerialization
      dataWithJSONObject:@[ request, value ?: (id)NSNull.null ]
                 options:0
                   error:nil];
  NSString *json = [[NSString alloc] initWithData:data
                                         encoding:NSUTF8StringEncoding];
  [self.web evaluateJavaScript:[NSString stringWithFormat:@"window.%@(...%@)",
                                                          function, json]
             completionHandler:nil];
}
- (void)userContentController:(WKUserContentController *)controller
      didReceiveScriptMessage:(WKScriptMessage *)message {
  if (!AGSameOrigin(self.boundOrigin, AGAPI.shared.origin))
    return;
  if (!message.frameInfo.mainFrame)
    return;
  NSDictionary *m = AGDict(message.body);
  NSString *request = AGString(m[@"request"]), *asset = AGString(m[@"id"]);
  if (!request.length || request.length > 64 ||
      [self.assetRequests containsObject:request] ||
      self.assetRequests.count >= 32)
    return;
  NSString *revision =
      self.legacy ? AGString(self.snapshot[@"revision"])
                  : AGString(AGDict(self.snapshot[@"board"])[@"revision"]);
  if ([AGString(m[@"kind"]) isEqual:@"review"] && self.legacy) {
    NSDictionary *input = AGDict(m[@"input"]);
    NSString *method = AGString(input[@"method"]),
             *route = AGString(input[@"route"]);
    BOOL allowed =
        ([method isEqual:@"GET"] && [route isEqual:@"/api/reviews"]) ||
        ([method isEqual:@"POST"] &&
         ([route isEqual:@"/api/draft"] || [route isEqual:@"/api/submit"] ||
          [route rangeOfString:@"^/api/notify/"
                               @"[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-["
                               @"0-9a-fA-F]{4}-[0-9a-fA-F]{12}$"
                       options:NSRegularExpressionSearch]
                  .location != NSNotFound));
    NSData *bytes = [NSJSONSerialization dataWithJSONObject:input
                                                    options:0
                                                      error:nil];
    if (!allowed || bytes.length > 65536)
      return;
    [self.assetRequests addObject:request];
    [AGAPI.shared
           request:@"/character-board/review"
              body:@{@"revision" : revision, @"input" : input}
        completion:^(id x, NSError *e) {
          [self.assetRequests removeObject:request];
          [self respond:@"AGReviewResult"
                request:request
                  value:e ? @{
                    @"status" : @503,
                    @"json" :
                        @{@"error" : AGT(@"连接中断，请核对原回执；不会重发。")}
                  }
                          : x];
        }];
    return;
  }
  BOOL allowed = NO;
  for (NSDictionary *a in AGArray(self.snapshot[@"assets"]))
    if ([AGString(a[@"id"]) isEqual:asset])
      allowed = YES;
  if (!allowed)
    return;
  NSString *variant = AGString(m[@"variant"]);
  if (![@[ @"original", @"preview", @"thumbnail" ] containsObject:variant])
    return;
  [self.assetRequests addObject:request];
  NSString *path =
      self.legacy
          ? [NSString stringWithFormat:
                          @"/character-board/assets/%@?revision=%@&variant=%@",
                          AGEscape(asset), AGEscape(revision), variant]
          : [NSString stringWithFormat:@"/boards/%@/assets/%@?revision=%@",
                                       AGEscape(self.boardID), AGEscape(asset),
                                       AGEscape(revision)];
  [AGAPI.shared request:path
                   body:nil
             completion:^(id x, NSError *e) {
               [self.assetRequests removeObject:request];
               [self respond:@"AGAssetResult"
                     request:request
                       value:e ? nil : x];
             }];
}
- (void)webView:(WKWebView *)web
    decidePolicyForNavigationAction:(WKNavigationAction *)action
                    decisionHandler:
                        (void (^)(WKNavigationActionPolicy))decision {
  NSString *scheme = action.request.URL.scheme;
  decision([scheme isEqual:@"about"] ? WKNavigationActionPolicyAllow
                                     : WKNavigationActionPolicyCancel);
}
@end
