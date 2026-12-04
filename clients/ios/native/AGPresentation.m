// Native rendering of the incumbent PWA structure. These are UIKit views, not
// a second web frontend. All row state comes from the shared presentation
// rules.
static UIColor *AGSurface(void) {
  return
      [UIColor colorWithDynamicProvider:^UIColor *(UITraitCollection *traits) {
        return traits.userInterfaceStyle == UIUserInterfaceStyleDark
                   ? UIColor.systemBackgroundColor
                   : [UIColor colorWithRed:1 green:.996 blue:.988 alpha:1];
      }];
}
static UILabel *AGLabelView(UIFontTextStyle style, NSInteger lines) {
  UILabel *v = [UILabel new];
  v.font = [UIFont preferredFontForTextStyle:style];
  v.adjustsFontForContentSizeCategory = YES;
  v.numberOfLines = lines;
  return v;
}
static NSString *AGWhen(id ms) {
  NSTimeInterval seconds = AGDouble(ms) / 1000;
  if (seconds <= 0)
    return @"";
  NSTimeInterval minutes = (NSDate.date.timeIntervalSince1970 - seconds) / 60;
  if (minutes < 1)
    return AGT(@"刚刚");
  if (minutes < 60)
    return [NSString stringWithFormat:AGT(@"%ld 分钟"), (long)minutes];
  return [NSDateFormatter
      localizedStringFromDate:[NSDate dateWithTimeIntervalSince1970:seconds]
                    dateStyle:minutes < 1440 ? NSDateFormatterNoStyle
                                             : NSDateFormatterShortStyle
                    timeStyle:minutes < 1440 ? NSDateFormatterShortStyle
                                             : NSDateFormatterNoStyle];
}
static UIImage *AGAvatar(NSString *name) {
  static UIImage *atlas;
  static NSArray *names;
  static NSCache *images;
  static dispatch_once_t once;
  dispatch_once(&once, ^{
    atlas = [UIImage imageWithContentsOfFile:[NSBundle.mainBundle
                                                 pathForResource:@"AvatarAtlas"
                                                          ofType:@"png"]];
    names = [NSJSONSerialization
        JSONObjectWithData:
            [NSData dataWithContentsOfFile:[NSBundle.mainBundle
                                               pathForResource:@"AvatarAtlas"
                                                        ofType:@"json"]]
                   options:0
                     error:nil];
    images = [NSCache new];
    images.countLimit = 72;
  });
  UIImage *image = [images objectForKey:name ?: @""];
  if (image)
    return image;
  NSUInteger index = [names indexOfObject:name ?: @""];
  if (index == NSNotFound || !atlas.CGImage)
    return nil;
  CGImageRef crop = CGImageCreateWithImageInRect(
      atlas.CGImage, CGRectMake(index % 8 * 144, index / 8 * 144, 144, 144));
  image = [UIImage imageWithCGImage:crop
                              scale:3
                        orientation:UIImageOrientationUp];
  CGImageRelease(crop);
  if (image)
    [images setObject:image forKey:name];
  return image;
}
static NSString *AGPreferenceKey(NSString *key) {
  return [AGAPI.shared scope:[@"presentation:" stringByAppendingString:key]];
}
static id AGPreference(NSString *key) {
  return
      [NSUserDefaults.standardUserDefaults objectForKey:AGPreferenceKey(key)];
}
static void AGSavePreference(NSString *key, id value) {
  [NSUserDefaults.standardUserDefaults setObject:value
                                          forKey:AGPreferenceKey(key)];
}
static NSDictionary *AGVisualRow(NSDictionary *row, NSDictionary *visual) {
  NSMutableDictionary *value = [row mutableCopy];
  value[@"visual"] = visual;
  return value;
}
static NSDictionary *AGSection(NSString *title) {
  return AGVisualRow(AGRow(title, @"", nil), @{@"type" : @"section"});
}
static NSString *AGProvider(NSString *thread) {
  return [thread hasPrefix:@"claude_code:"]   ? @"Claude Code"
         : [thread hasPrefix:@"antigravity:"] ? @"Antigravity"
         : [thread hasPrefix:@"pi:"]          ? @"Pi"
                                              : @"Codex";
}

// One bounded read from this installation's existing WebKit origin. Only named
// display preferences are read; no cookies, session tokens or conversation
// text.
@interface AGPreferenceImporter : NSObject <WKNavigationDelegate>
@property WKWebView *web;
@property NSURL *origin;
@property void (^done)(void);
@property BOOL finished;
- (void)finish;
@end
@implementation AGPreferenceImporter
- (void)finish {
  if (self.finished)
    return;
  self.finished = YES;
  [self.web stopLoading];
  self.web.navigationDelegate = nil;
  self.web = nil;
  void (^done)(void) = self.done;
  self.done = nil;
  if (done)
    done();
}
- (void)webView:(WKWebView *)web
    decidePolicyForNavigationAction:(WKNavigationAction *)navigation
                    decisionHandler:
                        (void (^)(WKNavigationActionPolicy))decision {
  BOOL own = AGSameOrigin(self.origin, navigation.request.URL);
  decision(own ? WKNavigationActionPolicyAllow
               : WKNavigationActionPolicyCancel);
  if (!own)
    [self finish];
}
- (void)webView:(WKWebView *)web
    didFailProvisionalNavigation:(WKNavigation *)navigation
                       withError:(NSError *)error {
  [self finish];
}
- (void)webView:(WKWebView *)web
    didFailNavigation:(WKNavigation *)navigation
            withError:(NSError *)error {
  [self finish];
}
- (void)webView:(WKWebView *)web
    didFinishNavigation:(WKNavigation *)navigation {
  if (!AGSameOrigin(web.URL, self.origin) ||
      !AGSameOrigin(self.origin, AGAPI.shared.origin)) {
    [self finish];
    return;
  }
  NSString *script =
      @"(()=>{const read=k=>{try{return "
      @"JSON.parse(localStorage.getItem(k)||'null')}catch{return null}};const "
      @"keys=Object.keys(localStorage);return "
      @"{avatars:read('agbrio.avatars.v1')||{},expanded:read('agbrio.child-"
      @"tree-expanded.v1')||[],seen:keys.filter(k=>k.startsWith('agbrio.seen-"
      @"results.v1:')).flatMap(k=>read(k)||[]).slice(-512),dismissed:keys."
      @"filter(k=>k.startsWith('agbrio.dismissed-attention.v1:')).flatMap(k=>"
      @"read(k)||[]).slice(-256)}})()";
  [web evaluateJavaScript:script
        completionHandler:^(id value, NSError *error) {
          if (!self.finished && !error &&
              AGSameOrigin(self.origin, AGAPI.shared.origin)) {
            NSDictionary *prefs = AGDict(value);
            NSMutableDictionary *avatars =
                [AGDict(prefs[@"avatars"]) mutableCopy];
            [avatars addEntriesFromDictionary:AGDict(AGPreference(@"avatars"))];
            AGSavePreference(@"avatars", avatars);
            if (!AGPreference(@"expanded"))
              AGSavePreference(@"expanded", AGArray(prefs[@"expanded"]));
            if (!AGPreference(@"seen"))
              AGSavePreference(@"seen", AGArray(prefs[@"seen"]));
            if (!AGPreference(@"dismissed"))
              AGSavePreference(@"dismissed", AGArray(prefs[@"dismissed"]));
            AGSavePreference(@"imported", @YES);
          }
          [self finish];
        }];
}
@end
static void AGImportPreferences(void (^done)(void)) {
  if ([AGPreference(@"imported") boolValue]) {
    done();
    return;
  }
  static AGPreferenceImporter *reader;
  reader = [AGPreferenceImporter new];
  reader.origin = AGAPI.shared.origin;
  reader.done = done;
  reader.web = [[WKWebView alloc] initWithFrame:CGRectZero];
  reader.web.navigationDelegate = reader;
  [reader.web
      loadRequest:
          [NSURLRequest
              requestWithURL:[NSURL URLWithString:@"/v1/mobile/auth/session"
                                    relativeToURL:reader.origin]
                                 .absoluteURL]];
  __weak AGPreferenceImporter *pending = reader;
  dispatch_after(dispatch_time(DISPATCH_TIME_NOW, 5 * NSEC_PER_SEC),
                 dispatch_get_main_queue(), ^{
                   [pending finish];
                 });
}

@interface AGConversationCell : UITableViewCell
@property UIImageView *avatar;
@property UILabel *provider;
@property UILabel *heading;
@property UILabel *stamp;
@property UILabel *preview;
@property UILabel *status;
@property UILabel *model;
@property UILabel *dot;
- (void)apply:(NSDictionary *)row;
@end
@implementation AGConversationCell
- (instancetype)initWithStyle:(UITableViewCellStyle)style
              reuseIdentifier:(NSString *)identifier {
  if (!(self = [super initWithStyle:style reuseIdentifier:identifier]))
    return nil;
  self.backgroundColor = AGSurface();
  self.avatar = [UIImageView new];
  self.avatar.contentMode = UIViewContentModeScaleAspectFit;
  self.avatar.layer.cornerRadius = 24;
  self.avatar.clipsToBounds = YES;
  self.provider = AGLabelView(UIFontTextStyleCaption2, 1);
  self.provider.textAlignment = NSTextAlignmentCenter;
  self.provider.textColor = UIColor.whiteColor;
  self.provider.backgroundColor = UIColor.labelColor;
  self.provider.layer.cornerRadius = 5;
  self.provider.clipsToBounds = YES;
  self.heading = AGLabelView(UIFontTextStyleHeadline, 2);
  self.stamp = AGLabelView(UIFontTextStyleCaption1, 1);
  self.stamp.textColor = UIColor.secondaryLabelColor;
  [self.stamp
      setContentCompressionResistancePriority:UILayoutPriorityRequired
                                      forAxis:UILayoutConstraintAxisHorizontal];
  self.preview = AGLabelView(UIFontTextStyleSubheadline, 2);
  self.preview.textColor = UIColor.secondaryLabelColor;
  self.status = AGLabelView(UIFontTextStyleFootnote, 2);
  self.model = AGLabelView(UIFontTextStyleCaption1, 2);
  self.model.textColor = UIColor.secondaryLabelColor;
  self.dot = AGLabelView(UIFontTextStyleCaption1, 1);
  self.dot.text = @"●";
  self.dot.textColor = UIColor.secondaryLabelColor;
  UIStackView *top = [[UIStackView alloc]
      initWithArrangedSubviews:@[ self.heading, self.dot, self.stamp ]];
  top.alignment = UIStackViewAlignmentFirstBaseline;
  top.spacing = 6;
  UIStackView *meta = [[UIStackView alloc]
      initWithArrangedSubviews:@[ self.status, self.model ]];
  meta.spacing = 8;
  meta.alignment = UIStackViewAlignmentFirstBaseline;
  UIStackView *body = [[UIStackView alloc]
      initWithArrangedSubviews:@[ top, self.preview, meta ]];
  body.axis = UILayoutConstraintAxisVertical;
  body.spacing = 5;
  for (UIView *view in @[ self.avatar, self.provider, body ]) {
    view.translatesAutoresizingMaskIntoConstraints = NO;
    [self.contentView addSubview:view];
  }
  [NSLayoutConstraint activateConstraints:@[
    [self.avatar.leadingAnchor
        constraintEqualToAnchor:self.contentView.leadingAnchor
                       constant:18],
    [self.avatar.topAnchor constraintEqualToAnchor:self.contentView.topAnchor
                                          constant:15],
    [self.avatar.widthAnchor constraintEqualToConstant:48],
    [self.avatar.heightAnchor constraintEqualToConstant:48],
    [self.provider.trailingAnchor
        constraintEqualToAnchor:self.avatar.trailingAnchor
                       constant:2],
    [self.provider.bottomAnchor constraintEqualToAnchor:self.avatar.bottomAnchor
                                               constant:2],
    [self.provider.widthAnchor constraintEqualToConstant:18],
    [self.provider.heightAnchor constraintEqualToConstant:18],
    [body.leadingAnchor constraintEqualToAnchor:self.avatar.trailingAnchor
                                       constant:12],
    [body.trailingAnchor constraintEqualToAnchor:self.contentView.trailingAnchor
                                        constant:-18],
    [body.topAnchor constraintEqualToAnchor:self.contentView.topAnchor
                                   constant:14],
    [body.bottomAnchor constraintEqualToAnchor:self.contentView.bottomAnchor
                                      constant:-14],
    [body.heightAnchor constraintGreaterThanOrEqualToConstant:54]
  ]];
  self.separatorInset = UIEdgeInsetsMake(0, 78, 0, 18);
  return self;
}
- (void)apply:(NSDictionary *)row {
  NSDictionary *v = AGDict(row[@"visual"]);
  self.heading.text = row[@"title"];
  self.preview.text = v[@"preview"] ?: row[@"subtitle"];
  self.preview.hidden = !self.preview.text.length;
  self.preview.numberOfLines = v[@"group"] ? 0 : 2;
  self.avatar.image = AGAvatar(v[@"avatar"]);
  NSString *kind = AGString(v[@"avatarKind"]);
  self.provider.text = @{
    @"codex" : @"C",
    @"claude" : @"✳",
    @"pi" : @"π",
    @"antigravity" : @"A",
    @"bridge" : @"↗"
  }[kind]
                           ?: @"C";
  self.provider.backgroundColor =
      [kind isEqual:@"claude"] ? AGAccent() : UIColor.labelColor;
  self.stamp.text = AGWhen(v[@"at"]);
  self.dot.hidden = !AGBool(v[@"newResult"]) && !AGBool(v[@"unread"]);
  NSString *tone = AGString(v[@"tone"]);
  self.status.text =
      [NSString stringWithFormat:@"%@%@", [tone isEqual:@"run"] ? @"● " : @"",
                                 AGString(v[@"state"])];
  self.status.textColor = [tone isEqual:@"run"] ? UIColor.systemGreenColor
                          : [tone isEqual:@"wait"]
                              ? AGAccent()
                              : UIColor.secondaryLabelColor;
  self.model.text = AGString(v[@"model"]).length ? v[@"model"] : v[@"source"];
  self.accessibilityLabel = [@[
    self.heading.text ?: @"", self.preview.text ?: @"", self.status.text ?: @"",
    self.model.text ?: @""
  ] componentsJoinedByString:@"，"];
  self.accessoryType = UITableViewCellAccessoryNone;
}
@end

// A to-do is a card with its own source, body, context, next step and actions;
// it must not inherit the compact conversation-row presentation.
@interface AGTodoCell : UITableViewCell
@property UIImageView *avatar;
@property UILabel *heading;
@property UILabel *source;
@property UILabel *stamp;
@property UILabel *body;
@property UILabel *detail;
@property UILabel *next;
@property UIButton *openButton;
@property UIButton *dismissButton;
@property(copy) void (^openAction)(void);
@property(copy) void (^dismissAction)(void);
- (void)apply:(NSDictionary *)row;
@end
@implementation AGTodoCell
- (instancetype)initWithStyle:(UITableViewCellStyle)style
              reuseIdentifier:(NSString *)identifier {
  if (!(self = [super initWithStyle:style reuseIdentifier:identifier]))
    return nil;
  self.backgroundColor = AGSurface();
  self.selectionStyle = UITableViewCellSelectionStyleNone;
  UIView *card = [UIView new];
  card.backgroundColor = UIColor.secondarySystemGroupedBackgroundColor;
  card.layer.cornerRadius = 16;
  card.layer.borderWidth = 0.5;
  card.layer.borderColor = UIColor.separatorColor.CGColor;
  self.avatar = [UIImageView new];
  self.avatar.contentMode = UIViewContentModeScaleAspectFit;
  self.heading = AGLabelView(UIFontTextStyleHeadline, 0);
  self.source = AGLabelView(UIFontTextStyleCaption1, 0);
  self.source.textColor = UIColor.secondaryLabelColor;
  self.stamp = AGLabelView(UIFontTextStyleCaption1, 1);
  self.stamp.textColor = UIColor.secondaryLabelColor;
  [self.stamp
      setContentCompressionResistancePriority:UILayoutPriorityRequired
                                      forAxis:UILayoutConstraintAxisHorizontal];
  UIStackView *identity = [[UIStackView alloc]
      initWithArrangedSubviews:@[ self.heading, self.source ]];
  identity.axis = UILayoutConstraintAxisVertical;
  identity.spacing = 3;
  UIStackView *header = [[UIStackView alloc]
      initWithArrangedSubviews:@[ self.avatar, identity, self.stamp ]];
  header.spacing = 10;
  header.alignment = UIStackViewAlignmentTop;
  self.body = AGLabelView(UIFontTextStyleBody, 3);
  self.detail = AGLabelView(UIFontTextStyleSubheadline, 0);
  self.detail.textColor = UIColor.secondaryLabelColor;
  self.next = AGLabelView(UIFontTextStyleSubheadline, 0);
  self.openButton = [UIButton buttonWithType:UIButtonTypeSystem];
  self.openButton.configuration =
      [UIButtonConfiguration tintedButtonConfiguration];
  [self.openButton addTarget:self
                      action:@selector(open)
            forControlEvents:UIControlEventTouchUpInside];
  self.dismissButton = [UIButton buttonWithType:UIButtonTypeSystem];
  for (UIButton *button in @[ self.openButton, self.dismissButton ]) {
    [button setContentHuggingPriority:UILayoutPriorityRequired
                              forAxis:UILayoutConstraintAxisHorizontal];
    [button
        setContentCompressionResistancePriority:UILayoutPriorityRequired
                                        forAxis:
                                            UILayoutConstraintAxisHorizontal];
  }
  [self.dismissButton setTitle:AGT(@"知道了") forState:UIControlStateNormal];
  [self.dismissButton addTarget:self
                         action:@selector(dismiss)
               forControlEvents:UIControlEventTouchUpInside];
  UIStackView *footer = [[UIStackView alloc]
      initWithArrangedSubviews:@[ self.dismissButton, self.openButton ]];
  footer.spacing = 8;
  [footer setContentHuggingPriority:UILayoutPriorityRequired
                            forAxis:UILayoutConstraintAxisHorizontal];
  UIStackView *bodyRow =
      [[UIStackView alloc] initWithArrangedSubviews:@[ self.body, footer ]];
  bodyRow.alignment = UIStackViewAlignmentCenter;
  bodyRow.spacing = 12;
  UIStackView *content = [[UIStackView alloc]
      initWithArrangedSubviews:@[ header, bodyRow, self.detail, self.next ]];
  content.axis = UILayoutConstraintAxisVertical;
  content.spacing = 8;
  for (UIView *v in @[ card, content ])
    v.translatesAutoresizingMaskIntoConstraints = NO;
  [self.contentView addSubview:card];
  [card addSubview:content];
  [NSLayoutConstraint activateConstraints:@[
    [card.leadingAnchor constraintEqualToAnchor:self.contentView.leadingAnchor
                                       constant:18],
    [card.trailingAnchor constraintEqualToAnchor:self.contentView.trailingAnchor
                                        constant:-18],
    [card.topAnchor constraintEqualToAnchor:self.contentView.topAnchor
                                   constant:6],
    [card.bottomAnchor constraintEqualToAnchor:self.contentView.bottomAnchor
                                      constant:-6],
    [content.leadingAnchor constraintEqualToAnchor:card.leadingAnchor
                                          constant:16],
    [content.trailingAnchor constraintEqualToAnchor:card.trailingAnchor
                                           constant:-16],
    [content.topAnchor constraintEqualToAnchor:card.topAnchor constant:16],
    [content.bottomAnchor constraintEqualToAnchor:card.bottomAnchor
                                         constant:-16],
    [self.avatar.widthAnchor constraintEqualToConstant:36],
    [self.avatar.heightAnchor constraintEqualToConstant:36],
    [self.openButton.heightAnchor constraintGreaterThanOrEqualToConstant:44],
    [self.dismissButton.heightAnchor constraintGreaterThanOrEqualToConstant:44]
  ]];
  return self;
}
- (void)open {
  if (self.openAction)
    self.openAction();
}
- (void)dismiss {
  if (self.dismissAction)
    self.dismissAction();
}
- (void)apply:(NSDictionary *)row {
  NSDictionary *v = AGDict(row[@"visual"]);
  self.avatar.image = AGAvatar(v[@"avatar"]);
  self.heading.text = AGString(row[@"title"]);
  self.source.text = AGString(v[@"source"]);
  self.stamp.text = AGWhen(v[@"at"]);
  self.body.text = AGString(v[@"text"]);
  self.detail.text = [NSString
      stringWithFormat:@"%@%@", AGT(@"上游原话："), AGString(v[@"detail"])];
  self.detail.hidden = !AGString(v[@"detail"]).length;
  self.next.text = [NSString
      stringWithFormat:@"%@%@", AGT(@"下一步："), AGString(v[@"next"])];
  self.next.hidden = !AGString(v[@"next"]).length;
  [self.openButton setTitle:AGString(v[@"action"])
                   forState:UIControlStateNormal];
  self.openAction = row[@"action"];
  self.dismissAction = v[@"dismissAction"];
  self.dismissButton.hidden = !self.dismissAction;
}
@end

// A readable native message, preserving user/assistant alignment, original rich
// text, selection, links, and the current receipt. No settings-cell truncation.
@interface AGMessageCell : UITableViewCell <UITextViewDelegate>
@property UITextView *message;
@property UILabel *delivery;
@property UIButton *more;
@property NSLayoutConstraint *moreHeight;
@property UIView *bubble;
@property NSLayoutConstraint *leading;
@property NSLayoutConstraint *trailing;
@property void (^link)(NSString *);
@property void (^open)(void);
- (void)apply:(NSDictionary *)row;
@end
@implementation AGMessageCell
- (instancetype)initWithStyle:(UITableViewCellStyle)style
              reuseIdentifier:(NSString *)identifier {
  if (!(self = [super initWithStyle:style reuseIdentifier:identifier]))
    return nil;
  self.backgroundColor = AGSurface();
  self.selectionStyle = UITableViewCellSelectionStyleNone;
  self.bubble = [UIView new];
  self.bubble.layer.cornerRadius = 18;
  self.message = [UITextView new];
  self.message.editable = NO;
  self.message.scrollEnabled = NO;
  self.message.delegate = self;
  self.message.backgroundColor = UIColor.clearColor;
  self.message.textContainerInset = UIEdgeInsetsMake(10, 10, 6, 10);
  self.message.textContainer.lineFragmentPadding = 0;
  self.message.adjustsFontForContentSizeCategory = YES;
  self.message.linkTextAttributes = @{
    NSForegroundColorAttributeName : AGAccent(),
    NSUnderlineStyleAttributeName : @1
  };
  self.delivery = AGLabelView(UIFontTextStyleCaption1, 0);
  self.delivery.textColor = UIColor.secondaryLabelColor;
  self.more = [UIButton buttonWithType:UIButtonTypeSystem];
  [self.more setImage:[UIImage systemImageNamed:@"ellipsis"]
             forState:UIControlStateNormal];
  self.more.accessibilityLabel = AGT(@"消息操作");
  [self.more addTarget:self
                action:@selector(showMore)
      forControlEvents:UIControlEventTouchUpInside];
  for (UIView *v in @[ self.bubble, self.message, self.delivery, self.more ])
    v.translatesAutoresizingMaskIntoConstraints = NO;
  [self.contentView addSubview:self.bubble];
  [self.bubble addSubview:self.message];
  [self.contentView addSubview:self.delivery];
  [self.contentView addSubview:self.more];
  self.leading = [self.bubble.leadingAnchor
      constraintEqualToAnchor:self.contentView.leadingAnchor
                     constant:14];
  self.trailing = [self.bubble.trailingAnchor
      constraintEqualToAnchor:self.contentView.trailingAnchor
                     constant:-14];
  self.moreHeight = [self.more.heightAnchor constraintEqualToConstant:36];
  [NSLayoutConstraint activateConstraints:@[
    self.leading, self.trailing,
    [self.bubble.topAnchor constraintEqualToAnchor:self.contentView.topAnchor
                                          constant:8],
    [self.message.leadingAnchor
        constraintEqualToAnchor:self.bubble.leadingAnchor
                       constant:4],
    [self.message.trailingAnchor
        constraintEqualToAnchor:self.bubble.trailingAnchor
                       constant:-4],
    [self.message.topAnchor constraintEqualToAnchor:self.bubble.topAnchor],
    [self.message.bottomAnchor
        constraintEqualToAnchor:self.bubble.bottomAnchor],
    [self.delivery.topAnchor constraintEqualToAnchor:self.bubble.bottomAnchor
                                            constant:4],
    [self.delivery.leadingAnchor
        constraintEqualToAnchor:self.bubble.leadingAnchor
                       constant:10],
    [self.delivery.trailingAnchor
        constraintEqualToAnchor:self.more.leadingAnchor
                       constant:-4],
    [self.more.trailingAnchor
        constraintEqualToAnchor:self.bubble.trailingAnchor],
    [self.more.topAnchor constraintEqualToAnchor:self.bubble.bottomAnchor],
    [self.more.widthAnchor constraintEqualToConstant:44], self.moreHeight,
    [self.more.bottomAnchor
        constraintEqualToAnchor:self.contentView.bottomAnchor
                       constant:-4],
    [self.delivery.bottomAnchor
        constraintLessThanOrEqualToAnchor:self.contentView.bottomAnchor
                                 constant:-8]
  ]];
  return self;
}
- (void)apply:(NSDictionary *)row {
  NSDictionary *v = AGDict(row[@"visual"]);
  BOOL owner = [v[@"role"] isEqual:@"user"];
  self.leading.constant = owner ? 48 : 14;
  self.trailing.constant = -14;
  self.bubble.backgroundColor =
      owner ? UIColor.secondarySystemBackgroundColor : UIColor.clearColor;
  NSAttributedString *body = AGMarkdown(AGString(v[@"text"]));
  if (![self.message.attributedText isEqual:body])
    self.message.attributedText = body;
  self.delivery.text = [@[ AGString(v[@"delivery"]), AGWhen(v[@"timestamp"]) ]
      componentsJoinedByString:@" "];
  self.open = row[@"action"];
  self.more.hidden = !self.open;
  self.moreHeight.constant = self.open ? 36 : 0;
}
- (void)showMore {
  if (self.open)
    self.open();
}
- (UIAction *)textView:(UITextView *)textView
    primaryActionForTextItem:(UITextItem *)item
               defaultAction:(UIAction *)action API_AVAILABLE(ios(17.0)) {
  if (item.contentType != UITextItemContentTypeLink)
    return action;
  NSURLComponents *c = [NSURLComponents componentsWithURL:item.link
                                  resolvingAgainstBaseURL:NO];
  if (![c.scheme isEqual:@"agbrio-file"])
    return action;
  NSString *source;
  for (NSURLQueryItem *q in c.queryItems)
    if ([q.name isEqual:@"source"])
      source = q.value;
  return [UIAction actionWithTitle:AGT(@"打开链接")
                             image:nil
                        identifier:nil
                           handler:^(UIAction *a) {
                             if (self.link && source)
                               self.link(source);
                           }];
}
@end

static UITableViewCell *AGHeadingCell(UITableView *table, NSDictionary *row) {
  UITableViewCell *cell =
      [table dequeueReusableCellWithIdentifier:@"section"]
          ?: [[UITableViewCell alloc] initWithStyle:UITableViewCellStyleDefault
                                    reuseIdentifier:@"section"];
  cell.textLabel.text = row[@"title"];
  cell.textLabel.font =
      [UIFont preferredFontForTextStyle:UIFontTextStyleFootnote];
  cell.textLabel.textColor = UIColor.secondaryLabelColor;
  cell.backgroundColor = AGSurface();
  cell.selectionStyle = UITableViewCellSelectionStyleNone;
  cell.accessoryType = UITableViewCellAccessoryNone;
  return cell;
}

@interface AGToggleCell : UITableViewCell
@property UISwitch *toggle;
@property void (^changed)(void);
@end
@implementation AGToggleCell
- (instancetype)initWithStyle:(UITableViewCellStyle)style
              reuseIdentifier:(NSString *)identifier {
  if ((self = [super initWithStyle:UITableViewCellStyleSubtitle
                   reuseIdentifier:identifier])) {
    self.toggle = [UISwitch new];
    [self.toggle addTarget:self
                    action:@selector(change)
          forControlEvents:UIControlEventValueChanged];
    self.accessoryView = self.toggle;
    self.selectionStyle = UITableViewCellSelectionStyleNone;
  }
  return self;
}
- (void)change {
  self.toggle.enabled = NO;
  if (self.changed)
    self.changed();
}
@end
@interface AGZoneGraphCell : UITableViewCell <UIScrollViewDelegate>
@property UIScrollView *scroll;
@property UIView *map;
- (void)apply:(NSDictionary *)row;
@end
@implementation AGZoneGraphCell
- (instancetype)initWithStyle:(UITableViewCellStyle)style
              reuseIdentifier:(NSString *)identifier {
  if ((self = [super initWithStyle:style reuseIdentifier:identifier])) {
    self.selectionStyle = UITableViewCellSelectionStyleNone;
    self.scroll = [UIScrollView new];
    self.scroll.delegate = self;
    self.scroll.minimumZoomScale = 1;
    self.scroll.maximumZoomScale = 2;
    self.scroll.translatesAutoresizingMaskIntoConstraints = NO;
    [self.contentView addSubview:self.scroll];
    [NSLayoutConstraint activateConstraints:@[
      [self.scroll.leadingAnchor
          constraintEqualToAnchor:self.contentView.leadingAnchor],
      [self.scroll.trailingAnchor
          constraintEqualToAnchor:self.contentView.trailingAnchor],
      [self.scroll.topAnchor
          constraintEqualToAnchor:self.contentView.topAnchor],
      [self.scroll.bottomAnchor
          constraintEqualToAnchor:self.contentView.bottomAnchor],
      [self.scroll.heightAnchor constraintEqualToConstant:340]
    ]];
  }
  return self;
}
- (UIView *)viewForZoomingInScrollView:(UIScrollView *)scroll {
  return self.map;
}
- (void)apply:(NSDictionary *)row {
  [self.map removeFromSuperview];
  NSDictionary *visual = AGDict(row[@"visual"]);
  NSArray *nodes = AGArray(visual[@"nodes"]),
          *actions = AGArray(row[@"graphActions"]);
  CGFloat width = MAX(340, MIN(900, nodes.count * 25));
  self.map = [[UIView alloc] initWithFrame:CGRectMake(0, 0, width, 340)];
  [self.scroll addSubview:self.map];
  self.scroll.contentSize = self.map.bounds.size;
  UIBezierPath *lines = [UIBezierPath bezierPath];
  CGPoint center = CGPointMake(width / 2, 170);
  for (NSUInteger index = 0; index < nodes.count; index++) {
    NSDictionary *node = nodes[index];
    CGFloat x = AGDouble(node[@"x"]) * width / 100,
            y = AGDouble(node[@"y"]) * 3.4;
    if (index > 0) {
      [lines moveToPoint:center];
      [lines addLineToPoint:CGPointMake(x, y)];
    }
    UIButton *button = [UIButton buttonWithType:UIButtonTypeSystem];
    button.frame = CGRectMake(x - 36, y - 34, 72, 68);
    UIButtonConfiguration *config =
        [UIButtonConfiguration plainButtonConfiguration];
    config.title = AGString(node[@"label"]);
    config.image = AGAvatar(node[@"avatar"]);
    config.imagePlacement = NSDirectionalRectEdgeTop;
    config.imagePadding = 2;
    config.titleLineBreakMode = NSLineBreakByTruncatingTail;
    config.titleTextAttributesTransformer =
        ^NSDictionary *(NSDictionary *input) {
          NSMutableDictionary *a = [input mutableCopy];
          a[NSFontAttributeName] =
              [UIFont preferredFontForTextStyle:UIFontTextStyleCaption2];
          return a;
        };
    button.configuration = config;
    button.accessibilityLabel =
        [NSString stringWithFormat:@"%@ · %@", AGString(node[@"label"]),
                                   AGString(node[@"state"])];
    if (index < actions.count) {
      void (^action)(void) = actions[index];
      [button addAction:[UIAction actionWithHandler:^(UIAction *a) {
                action();
              }]
          forControlEvents:UIControlEventTouchUpInside];
    }
    [self.map addSubview:button];
  }
  CAShapeLayer *layer = [CAShapeLayer layer];
  layer.path = lines.CGPath;
  layer.strokeColor = UIColor.separatorColor.CGColor;
  layer.lineWidth = 1;
  layer.fillColor = UIColor.clearColor.CGColor;
  [self.map.layer insertSublayer:layer atIndex:0];
}
@end
@interface AGQuotaMeterCell : UITableViewCell
@property UIProgressView *meter;
@property UIImageView *arrow;
@end
@implementation AGQuotaMeterCell
- (instancetype)initWithStyle:(UITableViewCellStyle)style
              reuseIdentifier:(NSString *)identifier {
  if ((self = [super initWithStyle:UITableViewCellStyleSubtitle
                   reuseIdentifier:identifier])) {
    self.meter = [[UIProgressView alloc]
        initWithProgressViewStyle:UIProgressViewStyleDefault];
    UIView *accessory = [[UIView alloc] initWithFrame:CGRectMake(0, 0, 96, 28)];
    self.meter.frame = CGRectMake(0, 13, 76, 2);
    [accessory addSubview:self.meter];
    UIImageView *arrow = [[UIImageView alloc]
        initWithImage:[UIImage systemImageNamed:@"chevron.right"]];
    arrow.tintColor = UIColor.tertiaryLabelColor;
    arrow.frame = CGRectMake(84, 7, 10, 14);
    arrow.contentMode = UIViewContentModeScaleAspectFit;
    [accessory addSubview:arrow];
    self.arrow = arrow;
    self.accessoryView = accessory;
  }
  return self;
}
@end
static UITableViewCell *AGDecoratedCell(UITableView *table, NSDictionary *row) {
  NSDictionary *visual = AGDict(row[@"visual"]);
  if ([visual[@"type"] isEqual:@"todo"]) {
    AGTodoCell *cell =
        [table dequeueReusableCellWithIdentifier:@"todo"]
            ?: [[AGTodoCell alloc] initWithStyle:UITableViewCellStyleDefault
                                 reuseIdentifier:@"todo"];
    [cell apply:row];
    return cell;
  }
  if ([visual[@"type"] isEqual:@"quota"]) {
    AGQuotaMeterCell *c =
        [table dequeueReusableCellWithIdentifier:@"quotaMeter"]
            ?: [[AGQuotaMeterCell alloc]
                     initWithStyle:UITableViewCellStyleSubtitle
                   reuseIdentifier:@"quotaMeter"];
    c.textLabel.text = row[@"title"];
    c.textLabel.font = [UIFont preferredFontForTextStyle:UIFontTextStyleBody];
    c.detailTextLabel.text = row[@"subtitle"];
    c.detailTextLabel.numberOfLines = 0;
    c.detailTextLabel.font =
        [UIFont preferredFontForTextStyle:UIFontTextStyleFootnote];
    AGScalar meter = AGPercentFraction(AGScalarValue(visual[@"meter"]));
    c.meter.hidden = !meter.known;
    c.meter.progress = meter.value;
    c.arrow.hidden = !row[@"action"];
    c.accessoryType = row[@"action"]
                          ? UITableViewCellAccessoryDisclosureIndicator
                          : UITableViewCellAccessoryNone;
    c.selectionStyle = row[@"action"] ? UITableViewCellSelectionStyleDefault
                                      : UITableViewCellSelectionStyleNone;
    return c;
  }
  if ([visual[@"type"] isEqual:@"graph"]) {
    AGZoneGraphCell *c = [table dequeueReusableCellWithIdentifier:@"zonegraph"]
                             ?: [[AGZoneGraphCell alloc]
                                      initWithStyle:UITableViewCellStyleDefault
                                    reuseIdentifier:@"zonegraph"];
    [c apply:row];
    return c;
  }
  if ([visual[@"type"] isEqual:@"section"])
    return AGHeadingCell(table, row);
  if ([visual[@"type"] isEqual:@"toggle"]) {
    AGToggleCell *c =
        [table dequeueReusableCellWithIdentifier:@"toggle"]
            ?: [[AGToggleCell alloc] initWithStyle:UITableViewCellStyleSubtitle
                                   reuseIdentifier:@"toggle"];
    c.textLabel.text = row[@"title"];
    c.textLabel.font = [UIFont preferredFontForTextStyle:UIFontTextStyleBody];
    c.textLabel.numberOfLines = 0;
    c.detailTextLabel.text = row[@"subtitle"];
    c.detailTextLabel.numberOfLines = 0;
    c.toggle.on = AGBool(visual[@"enabled"]);
    c.toggle.enabled = YES;
    c.changed = row[@"action"];
    return c;
  }
  if (visual[@"avatar"]) {
    AGConversationCell *c =
        [table dequeueReusableCellWithIdentifier:@"conversation"]
            ?: [[AGConversationCell alloc]
                     initWithStyle:UITableViewCellStyleDefault
                   reuseIdentifier:@"conversation"];
    [c apply:row];
    return c;
  }
  return nil;
}
static NSString *AGQuotaPeriod(NSDictionary *window);
static NSString *AGQuotaSummary(NSDictionary *snapshot) {
  if (![snapshot[@"status"] isEqual:@"AVAILABLE"])
    return AGT(@"暂不可读取");
  if ([snapshot[@"reason"] isEqual:@"LOCAL_ESTIMATE"])
    return AGT(@"等待 Claude 更新额度");
  NSDictionary *first = AGDict(AGArray(snapshot[@"buckets"]).firstObject),
               *window = AGDict(AGArray(first[@"windows"]).firstObject);
  if (!window.count)
    return AGT(@"暂不可读取");
  if (AGValue(window[@"usedTokens"]))
    return [NSString
        stringWithFormat:AGT(@"已用 %@ tokens"), window[@"usedTokens"]];
  if (![window[@"remainingPercent"] isKindOfClass:NSNumber.class])
    return AGT(@"暂不可读取");
  NSString *summary = [NSString
      stringWithFormat:@"%@ %@", AGQuotaPeriod(window),
                       [NSString
                           stringWithFormat:AGT(@"剩余 %.1f%%"),
                                            AGDouble(
                                                window[@"remainingPercent"])]];
  BOOL stale = AGBool(snapshot[@"nativeStale"]) || [@[
                 @"CACHED_STALE", @"REFRESH_FAILED", @"REFRESH_IN_PROGRESS",
                 @"REFRESH_COOLDOWN"
               ] containsObject:AGString(snapshot[@"reason"])];
  return stale ? [NSString stringWithFormat:AGT(@"上次读取 · %@"), summary]
               : summary;
}
static NSString *AGQuotaPeriod(NSDictionary *window) {
  NSInteger minutes = AGInteger(window[@"windowDurationMins"]);
  if (minutes == 10080)
    return AGT(@"每周");
  if (minutes == 300)
    return AGT(@"5 小时");
  if (minutes == 1440)
    return AGT(@"每日");
  if (minutes > 0)
    return [NSString stringWithFormat:AGT(@"%ld 分钟"), (long)minutes];
  return AGT(@"当前周期");
}
