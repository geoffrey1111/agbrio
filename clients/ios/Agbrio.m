#import <UIKit/UIKit.h>
#import <WebKit/WebKit.h>

static NSString *const AGDefaultOrigin = @"https://router.geoffreygroup.cc";
static NSString *const AGOriginKey = @"AgbrioServerOrigin";
static NSString *const AGLastPageKey = @"AgbrioLastMobilePage";

static NSURL *AGOrigin(NSString *text) {
    NSURLComponents *p = [NSURLComponents componentsWithString:[text stringByTrimmingCharactersInSet:NSCharacterSet.whitespaceAndNewlineCharacterSet]];
    if (![p.scheme.lowercaseString isEqualToString:@"https"] || !p.host.length ||
        p.user.length || p.password.length || p.query.length || p.fragment.length ||
        (p.path.length && ![p.path isEqualToString:@"/"])) return nil;
    p.path = @"";
    return p.URL;
}
static BOOL AGSameOrigin(NSURL *a, NSURL *b) {
    return [a.scheme.lowercaseString isEqualToString:@"https"] &&
        [a.host.lowercaseString isEqualToString:b.host.lowercaseString] &&
        [(a.port ?: @443) isEqual:(b.port ?: @443)];
}
static BOOL AGLocalDocument(NSURL *url, NSURL *origin) {
    if ([url.scheme isEqualToString:@"blob"])
        return AGSameOrigin([NSURL URLWithString:[url.absoluteString substringFromIndex:5]], origin);
    return AGSameOrigin(url, origin);
}

@interface AGBrowser : UIViewController <WKNavigationDelegate, WKUIDelegate, WKDownloadDelegate>
@property(nonatomic, strong) WKWebView *web;
@property(nonatomic, strong) NSURL *origin;
@property(nonatomic, strong) UIProgressView *progress;
@property(nonatomic, strong) UILabel *status;
@property(nonatomic, strong) UIBarButtonItem *backButton;
@property(nonatomic, strong) NSMutableDictionary<NSValue *, NSURL *> *downloads;
@end

@implementation AGBrowser
- (void)viewDidLoad {
    [super viewDidLoad];
    self.title = @"Agbrio";
    self.view.backgroundColor = UIColor.systemBackgroundColor;
    self.downloads = [NSMutableDictionary dictionary];
    WKWebViewConfiguration *configuration = [WKWebViewConfiguration new];
    configuration.websiteDataStore = WKWebsiteDataStore.defaultDataStore;
    configuration.allowsInlineMediaPlayback = YES;
    self.web = [[WKWebView alloc] initWithFrame:CGRectZero configuration:configuration];
    self.web.navigationDelegate = self;
    self.web.UIDelegate = self;
    self.web.allowsBackForwardNavigationGestures = YES;
    self.web.scrollView.contentInsetAdjustmentBehavior = UIScrollViewContentInsetAdjustmentNever;
    self.web.translatesAutoresizingMaskIntoConstraints = NO;
    [self.view addSubview:self.web];
    self.status = [UILabel new];
    self.status.font = [UIFont preferredFontForTextStyle:UIFontTextStyleFootnote];
    self.status.adjustsFontForContentSizeCategory = YES;
    self.status.numberOfLines = 0;
    self.status.textColor = UIColor.secondaryLabelColor;
    self.status.translatesAutoresizingMaskIntoConstraints = NO;
    [self.view addSubview:self.status];
    self.progress = [[UIProgressView alloc] initWithProgressViewStyle:UIProgressViewStyleBar];
    self.progress.translatesAutoresizingMaskIntoConstraints = NO;
    [self.view addSubview:self.progress];
    UILayoutGuide *safe = self.view.safeAreaLayoutGuide;
    [NSLayoutConstraint activateConstraints:@[
        [self.progress.topAnchor constraintEqualToAnchor:safe.topAnchor],
        [self.progress.leadingAnchor constraintEqualToAnchor:safe.leadingAnchor],
        [self.progress.trailingAnchor constraintEqualToAnchor:safe.trailingAnchor],
        [self.status.topAnchor constraintEqualToAnchor:self.progress.bottomAnchor constant:4],
        [self.status.leadingAnchor constraintEqualToAnchor:safe.leadingAnchor constant:16],
        [self.status.trailingAnchor constraintEqualToAnchor:safe.trailingAnchor constant:-16],
        [self.web.topAnchor constraintEqualToAnchor:self.status.bottomAnchor constant:4],
        [self.web.leadingAnchor constraintEqualToAnchor:safe.leadingAnchor],
        [self.web.trailingAnchor constraintEqualToAnchor:safe.trailingAnchor],
        [self.web.bottomAnchor constraintEqualToAnchor:safe.bottomAnchor]
    ]];
    self.backButton = [[UIBarButtonItem alloc] initWithImage:[UIImage systemImageNamed:@"chevron.left"] style:UIBarButtonItemStylePlain target:self action:@selector(back)];
    self.backButton.accessibilityLabel = @"返回";
    self.backButton.enabled = NO;
    self.navigationItem.leftBarButtonItem = self.backButton;
    UIBarButtonItem *settings = [[UIBarButtonItem alloc] initWithImage:[UIImage systemImageNamed:@"gearshape"] style:UIBarButtonItemStylePlain target:self action:@selector(settings)];
    settings.accessibilityLabel = @"连接设置";
    UIBarButtonItem *reload = [[UIBarButtonItem alloc] initWithImage:[UIImage systemImageNamed:@"arrow.clockwise"] style:UIBarButtonItemStylePlain target:self action:@selector(confirmReload)];
    reload.accessibilityLabel = @"重新加载";
    self.navigationItem.rightBarButtonItems = @[settings, reload];
    [self.web addObserver:self forKeyPath:@"estimatedProgress" options:NSKeyValueObservingOptionNew context:NULL];
    [self.web addObserver:self forKeyPath:@"canGoBack" options:NSKeyValueObservingOptionNew context:NULL];
    [NSNotificationCenter.defaultCenter addObserver:self selector:@selector(foreground) name:UIApplicationDidBecomeActiveNotification object:nil];
    NSString *saved = [NSUserDefaults.standardUserDefaults stringForKey:AGOriginKey];
    self.origin = AGOrigin(saved ?: AGDefaultOrigin);
    if (saved && self.origin) [self openHome];
    else dispatch_async(dispatch_get_main_queue(), ^{ [self settings]; });
}
- (void)dealloc {
    [NSNotificationCenter.defaultCenter removeObserver:self];
    [self.web removeObserver:self forKeyPath:@"estimatedProgress"];
    [self.web removeObserver:self forKeyPath:@"canGoBack"];
}
- (void)observeValueForKeyPath:(NSString *)key ofObject:(id)object change:(NSDictionary *)change context:(void *)context {
    if ([key isEqualToString:@"estimatedProgress"]) {
        self.progress.progress = self.web.estimatedProgress;
        self.progress.hidden = self.web.estimatedProgress >= 1;
    } else if ([key isEqualToString:@"canGoBack"]) self.backButton.enabled = self.web.canGoBack;
    else [super observeValueForKeyPath:key ofObject:object change:change context:context];
}
- (void)openHome {
    self.status.text = @"";
    NSURL *url = [NSURL URLWithString:@"/mobile" relativeToURL:self.origin].absoluteURL;
    NSString *last = [NSUserDefaults.standardUserDefaults stringForKey:AGLastPageKey];
    NSURL *resume = last ? [NSURL URLWithString:last] : nil;
    if (AGSameOrigin(resume, self.origin) && [resume.path hasPrefix:@"/mobile"]) url = resume;
    [self.web loadRequest:[NSURLRequest requestWithURL:url cachePolicy:NSURLRequestUseProtocolCachePolicy timeoutInterval:30]];
}
- (void)back { if (self.web.canGoBack) [self.web goBack]; }
- (void)confirmReload {
    UIAlertController *a = [UIAlertController alertControllerWithTitle:@"重新加载 Agbrio？" message:@"页面会重新读取。尚未确认送达的消息不会自动重发；草稿沿用现有保存机制。" preferredStyle:UIAlertControllerStyleAlert];
    [a addAction:[UIAlertAction actionWithTitle:@"取消" style:UIAlertActionStyleCancel handler:nil]];
    [a addAction:[UIAlertAction actionWithTitle:@"重新加载" style:UIAlertActionStyleDefault handler:^(UIAlertAction *action) {
        if (self.web.URL) [self.web reload]; else [self openHome];
    }]];
    [self presentViewController:a animated:YES completion:nil];
}
- (void)settings {
    if (self.presentedViewController) return;
    UIAlertController *a = [UIAlertController alertControllerWithTitle:@"连接 Agbrio" message:@"输入电脑端提供的 HTTPS 地址。首次进入后，用电脑端的手机配对码登录。\n\n这是安装预览版。界面沿用现有 PWA；App 原生推送尚未接入，请保留原 PWA 接收通知。" preferredStyle:UIAlertControllerStyleAlert];
    [a addTextFieldWithConfigurationHandler:^(UITextField *field) {
        field.text = self.origin.absoluteString ?: AGDefaultOrigin;
        field.placeholder = @"https://你的 Agbrio 地址";
        field.keyboardType = UIKeyboardTypeURL;
        field.autocapitalizationType = UITextAutocapitalizationTypeNone;
        field.autocorrectionType = UITextAutocorrectionTypeNo;
        field.accessibilityLabel = @"Agbrio HTTPS 地址";
    }];
    [a addAction:[UIAlertAction actionWithTitle:@"连接" style:UIAlertActionStyleDefault handler:^(UIAlertAction *action) {
        NSURL *origin = AGOrigin(a.textFields.firstObject.text);
        if (!origin) { [self showError:@"请输入完整 HTTPS 主机地址，不含路径、账号或查询参数。"]; return; }
        BOOL changed = !AGSameOrigin(origin, self.origin);
        self.origin = origin;
        [NSUserDefaults.standardUserDefaults setObject:origin.absoluteString forKey:AGOriginKey];
        if (changed) [NSUserDefaults.standardUserDefaults setObject:@"" forKey:AGLastPageKey];
        [self openHome];
    }]];
    [a addAction:[UIAlertAction actionWithTitle:@"在 Safari 打开" style:UIAlertActionStyleDefault handler:^(UIAlertAction *action) {
        NSURL *origin = AGOrigin(a.textFields.firstObject.text);
        if (origin) [UIApplication.sharedApplication openURL:[NSURL URLWithString:@"/mobile" relativeToURL:origin].absoluteURL options:@{} completionHandler:nil];
    }]];
    [a addAction:[UIAlertAction actionWithTitle:@"取消" style:UIAlertActionStyleCancel handler:nil]];
    [self presentViewController:a animated:YES completion:nil];
}
- (void)showError:(NSString *)message {
    self.status.text = message;
    UIAccessibilityPostNotification(UIAccessibilityAnnouncementNotification, message);
}
- (void)foreground {
    // Notify the incumbent passive-read lifecycle. Never reload, submit a task,
    // mutate credentials, or replay a pending write on foreground entry.
    if (AGSameOrigin(self.web.URL, self.origin))
        [self.web evaluateJavaScript:@"window.dispatchEvent(new Event('pageshow'))" completionHandler:nil];
}
- (void)webView:(WKWebView *)webView didFinishNavigation:(WKNavigation *)navigation {
    self.status.text = @"";
    if (AGSameOrigin(webView.URL, self.origin) && [webView.URL.path hasPrefix:@"/mobile"])
        [NSUserDefaults.standardUserDefaults setObject:webView.URL.absoluteString forKey:AGLastPageKey];
}
- (void)webView:(WKWebView *)webView didFailProvisionalNavigation:(WKNavigation *)navigation withError:(NSError *)error {
    if (error.code != NSURLErrorCancelled) [self showError:@"暂时无法连接。请检查电脑端 Agbrio 和网络，再点重新加载。"];
}
- (void)webView:(WKWebView *)webView didFailNavigation:(WKNavigation *)navigation withError:(NSError *)error {
    if (error.code != NSURLErrorCancelled) [self showError:@"页面读取未完成。原发送记录不会被自动重试。"];
}
- (void)webViewWebContentProcessDidTerminate:(WKWebView *)webView {
    [self showError:@"页面已被系统回收。点重新加载恢复，并核对未确认的发送记录。"];
}
- (void)webView:(WKWebView *)webView decidePolicyForNavigationAction:(WKNavigationAction *)action decisionHandler:(void (^)(WKNavigationActionPolicy))decision {
    NSURL *url = action.request.URL;
    if (!AGLocalDocument(url, self.origin)) {
        decision(WKNavigationActionPolicyCancel);
        if (action.navigationType == WKNavigationTypeLinkActivated && [url.scheme.lowercaseString isEqualToString:@"https"])
            [UIApplication.sharedApplication openURL:url options:@{} completionHandler:nil];
        else if (action.targetFrame.isMainFrame) [self showError:@"此跳转不属于当前 Agbrio。需要网页登录时，可从设置在 Safari 打开。"];
        return;
    }
    decision(action.shouldPerformDownload ? WKNavigationActionPolicyDownload : WKNavigationActionPolicyAllow);
}
- (void)webView:(WKWebView *)webView decidePolicyForNavigationResponse:(WKNavigationResponse *)response decisionHandler:(void (^)(WKNavigationResponsePolicy))decision {
    if (!AGLocalDocument(response.response.URL, self.origin)) { decision(WKNavigationResponsePolicyCancel); return; }
    decision(response.canShowMIMEType ? WKNavigationResponsePolicyAllow : WKNavigationResponsePolicyDownload);
}
- (WKWebView *)webView:(WKWebView *)webView createWebViewWithConfiguration:(WKWebViewConfiguration *)configuration forNavigationAction:(WKNavigationAction *)action windowFeatures:(WKWindowFeatures *)features {
    if (!action.targetFrame && AGLocalDocument(action.request.URL, self.origin)) [self.web loadRequest:action.request];
    return nil;
}
- (void)webView:(WKWebView *)webView runJavaScriptAlertPanelWithMessage:(NSString *)message initiatedByFrame:(WKFrameInfo *)frame completionHandler:(void (^)(void))completion {
    if (self.presentedViewController) { completion(); return; }
    UIAlertController *a = [UIAlertController alertControllerWithTitle:@"Agbrio" message:message preferredStyle:UIAlertControllerStyleAlert];
    [a addAction:[UIAlertAction actionWithTitle:@"好" style:UIAlertActionStyleDefault handler:^(UIAlertAction *action) { completion(); }]];
    [self presentViewController:a animated:YES completion:nil];
}
- (void)webView:(WKWebView *)webView runJavaScriptConfirmPanelWithMessage:(NSString *)message initiatedByFrame:(WKFrameInfo *)frame completionHandler:(void (^)(BOOL))completion {
    if (self.presentedViewController) { completion(NO); return; }
    UIAlertController *a = [UIAlertController alertControllerWithTitle:@"Agbrio" message:message preferredStyle:UIAlertControllerStyleAlert];
    [a addAction:[UIAlertAction actionWithTitle:@"取消" style:UIAlertActionStyleCancel handler:^(UIAlertAction *action) { completion(NO); }]];
    [a addAction:[UIAlertAction actionWithTitle:@"确认" style:UIAlertActionStyleDefault handler:^(UIAlertAction *action) { completion(YES); }]];
    [self presentViewController:a animated:YES completion:nil];
}
- (void)webView:(WKWebView *)webView runJavaScriptTextInputPanelWithPrompt:(NSString *)prompt defaultText:(NSString *)text initiatedByFrame:(WKFrameInfo *)frame completionHandler:(void (^)(NSString *))completion {
    if (self.presentedViewController) { completion(nil); return; }
    UIAlertController *a = [UIAlertController alertControllerWithTitle:@"Agbrio" message:prompt preferredStyle:UIAlertControllerStyleAlert];
    [a addTextFieldWithConfigurationHandler:^(UITextField *field) { field.text = text; }];
    [a addAction:[UIAlertAction actionWithTitle:@"取消" style:UIAlertActionStyleCancel handler:^(UIAlertAction *action) { completion(nil); }]];
    [a addAction:[UIAlertAction actionWithTitle:@"确认" style:UIAlertActionStyleDefault handler:^(UIAlertAction *action) { completion(a.textFields.firstObject.text); }]];
    [self presentViewController:a animated:YES completion:nil];
}
- (void)webView:(WKWebView *)webView navigationAction:(WKNavigationAction *)action didBecomeDownload:(WKDownload *)download { download.delegate = self; }
- (void)webView:(WKWebView *)webView navigationResponse:(WKNavigationResponse *)response didBecomeDownload:(WKDownload *)download { download.delegate = self; }
- (void)download:(WKDownload *)download willPerformHTTPRedirection:(NSHTTPURLResponse *)response newRequest:(NSURLRequest *)request decisionHandler:(void (^)(WKDownloadRedirectPolicy))decision {
    decision(AGLocalDocument(request.URL, self.origin) ? WKDownloadRedirectPolicyAllow : WKDownloadRedirectPolicyCancel);
}
- (void)download:(WKDownload *)download decideDestinationUsingResponse:(NSURLResponse *)response suggestedFilename:(NSString *)filename completionHandler:(void (^)(NSURL *))completion {
    if (!AGLocalDocument(response.URL, self.origin)) { completion(nil); return; }
    NSString *safe = filename.lastPathComponent;
    if (!safe.length || [safe isEqualToString:@"."] || [safe isEqualToString:@".."]) safe = @"Agbrio文件";
    NSURL *root = [NSFileManager.defaultManager URLsForDirectory:NSDocumentDirectory inDomains:NSUserDomainMask].firstObject;
    NSURL *folder = [root URLByAppendingPathComponent:NSUUID.UUID.UUIDString isDirectory:YES];
    NSError *error;
    [NSFileManager.defaultManager createDirectoryAtURL:folder withIntermediateDirectories:YES attributes:@{NSFileProtectionKey:NSFileProtectionCompleteUntilFirstUserAuthentication} error:&error];
    if (error) { completion(nil); [self showError:@"文件无法保存，请检查手机存储空间。"]; return; }
    [folder setResourceValue:@YES forKey:NSURLIsExcludedFromBackupKey error:nil];
    NSURL *destination = [folder URLByAppendingPathComponent:safe];
    self.downloads[[NSValue valueWithNonretainedObject:download]] = destination;
    completion(destination);
}
- (void)downloadDidFinish:(WKDownload *)download {
    NSValue *key = [NSValue valueWithNonretainedObject:download];
    NSURL *url = self.downloads[key];
    [self.downloads removeObjectForKey:key];
    if (!url) return;
    UIActivityViewController *sheet = [[UIActivityViewController alloc] initWithActivityItems:@[url] applicationActivities:nil];
    sheet.popoverPresentationController.sourceView = self.view;
    sheet.popoverPresentationController.sourceRect = CGRectMake(CGRectGetMidX(self.view.bounds), CGRectGetMidY(self.view.bounds), 1, 1);
    if (!self.presentedViewController) [self presentViewController:sheet animated:YES completion:nil];
    else [self showError:@"文件已保存，可在“文件”App 的 Agbrio 目录中找到。"];
}
- (void)download:(WKDownload *)download didFailWithError:(NSError *)error resumeData:(NSData *)resumeData {
    [self.downloads removeObjectForKey:[NSValue valueWithNonretainedObject:download]];
    [self showError:@"文件下载未完成。请在原对话核对后重新打开文件。"];
}
@end

@interface AGSceneDelegate : UIResponder <UIWindowSceneDelegate>
@property(nonatomic, strong) UIWindow *window;
@end
@implementation AGSceneDelegate
- (void)scene:(UIScene *)scene willConnectToSession:(UISceneSession *)session options:(UISceneConnectionOptions *)options {
    if (![scene isKindOfClass:UIWindowScene.class]) return;
    self.window = [[UIWindow alloc] initWithWindowScene:(UIWindowScene *)scene];
    UINavigationController *navigation = [[UINavigationController alloc] initWithRootViewController:[AGBrowser new]];
    navigation.navigationBar.tintColor = [UIColor colorWithRed:0.72 green:0.27 blue:0.14 alpha:1];
    self.window.rootViewController = navigation;
    [self.window makeKeyAndVisible];
}
@end
@interface AGAppDelegate : UIResponder <UIApplicationDelegate>
@end
@implementation AGAppDelegate
- (UISceneConfiguration *)application:(UIApplication *)application configurationForConnectingSceneSession:(UISceneSession *)session options:(UISceneConnectionOptions *)options {
    UISceneConfiguration *configuration = [[UISceneConfiguration alloc] initWithName:@"Agbrio" sessionRole:session.role];
    configuration.delegateClass = AGSceneDelegate.class;
    return configuration;
}
@end
int main(int argc, char **argv) {
    @autoreleasepool { return UIApplicationMain(argc, argv, nil, NSStringFromClass(AGAppDelegate.class)); }
}
