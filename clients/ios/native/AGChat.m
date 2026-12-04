#import <PhotosUI/PhotosUI.h>
@class AGChat;
static void AGOpenChild(AGChat *, NSDictionary *);
@interface AGChat
    : AGList <UITextViewDelegate, UIDocumentPickerDelegate,
              PHPickerViewControllerDelegate, UIImagePickerControllerDelegate,
              UINavigationControllerDelegate>
@property NSDictionary *watch;
@property NSDictionary *state;
@property NSMutableArray *messages;
@property NSMutableArray *attachments;
@property NSString *cursor;
@property NSString *historyRevision;
@property NSString *mode;
@property NSDictionary *mediaScope;
@property NSString *model;
@property NSString *effort;
@property NSString *pendingID;
@property UITextView *composer;
@property UIView *composerBar;
@property UIButton *sendButton;
@property BOOL refreshing;
@property BOOL readReady;
- (void)openFile:(NSString *)source documents:(NSArray *)parents;
@end
@implementation AGChat
- (NSString *)thread {
  return AGString(self.watch[@"threadId"]);
}
- (NSString *)endpoint {
  return [[self thread] hasPrefix:@"claude_code:"] ? @"/claude-code/chat"
                                                   : @"/codex-watches/chat";
}
- (NSString *)localScope:(NSString *)key {
  return [NSString
      stringWithFormat:@"native:%@:%@", self.boundOrigin.absoluteString, key];
}
- (NSString *)draftKey {
  return [self localScope:[@"draft:" stringByAppendingString:[self thread]]];
}
- (NSString *)pendingKey {
  return [self localScope:[@"pending:" stringByAppendingString:[self thread]]];
}
- (void)viewDidLoad {
  [super viewDidLoad];
  self.title = AGString(self.watch[@"label"]);
  self.messages = [NSMutableArray array];
  self.attachments = [AGArray([NSUserDefaults.standardUserDefaults
      arrayForKey:[AGAPI.shared
                      scope:[@"attachments:"
                                stringByAppendingString:self.thread]]])
      mutableCopy];
  self.mode = @"AUTO";
  self.interval = 5;
  self.hidesBottomBarWhenPushed = YES;
  self.pendingID =
      [NSUserDefaults.standardUserDefaults stringForKey:[self pendingKey]];
  self.navigationItem.largeTitleDisplayMode =
      UINavigationItemLargeTitleDisplayModeNever;
  self.navigationItem.rightBarButtonItem = [[UIBarButtonItem alloc]
      initWithImage:[UIImage systemImageNamed:@"ellipsis.circle"]
              style:UIBarButtonItemStylePlain
             target:self
             action:@selector(options)];
  self.composerBar = [[UIView alloc] initWithFrame:CGRectMake(0, 0, 390, 64)];
  self.composerBar.backgroundColor = UIColor.secondarySystemBackgroundColor;
  self.composerBar.autoresizingMask = UIViewAutoresizingFlexibleWidth;
  UIButton *plus = [UIButton buttonWithType:UIButtonTypeSystem];
  [plus setImage:[UIImage systemImageNamed:@"plus"]
        forState:UIControlStateNormal];
  [plus addTarget:self
                action:@selector(addAttachment)
      forControlEvents:UIControlEventTouchUpInside];
  plus.accessibilityLabel = AGT(@"添加附件");
  self.composer = [UITextView new];
  self.composer.font = [UIFont preferredFontForTextStyle:UIFontTextStyleBody];
  self.composer.adjustsFontForContentSizeCategory = YES;
  self.composer.delegate = self;
  self.composer.layer.cornerRadius = 12;
  self.composer.backgroundColor = UIColor.systemBackgroundColor;
  self.composer.accessibilityLabel = AGT(@"消息内容");
  self.composer.text =
      [NSUserDefaults.standardUserDefaults stringForKey:[self draftKey]];
  self.sendButton = [UIButton buttonWithType:UIButtonTypeSystem];
  [self.sendButton setImage:[UIImage systemImageNamed:@"arrow.up.circle.fill"]
                   forState:UIControlStateNormal];
  self.sendButton.accessibilityLabel = AGT(@"发送消息");
  [self.sendButton addTarget:self
                      action:@selector(send)
            forControlEvents:UIControlEventTouchUpInside];
  for (UIView *v in @[ plus, self.composer, self.sendButton ]) {
    v.translatesAutoresizingMaskIntoConstraints = NO;
    [self.composerBar addSubview:v];
  }
  [NSLayoutConstraint activateConstraints:@[
    [plus.leadingAnchor constraintEqualToAnchor:self.composerBar.leadingAnchor
                                       constant:8],
    [plus.widthAnchor constraintEqualToConstant:44],
    [plus.heightAnchor constraintEqualToConstant:44],
    [plus.centerYAnchor constraintEqualToAnchor:self.composerBar.centerYAnchor],
    [self.composer.leadingAnchor constraintEqualToAnchor:plus.trailingAnchor
                                                constant:4],
    [self.composer.topAnchor constraintEqualToAnchor:self.composerBar.topAnchor
                                            constant:8],
    [self.composer.bottomAnchor
        constraintEqualToAnchor:self.composerBar.bottomAnchor
                       constant:-8],
    [self.composer.trailingAnchor
        constraintEqualToAnchor:self.sendButton.leadingAnchor
                       constant:-4],
    [self.sendButton.widthAnchor constraintEqualToConstant:44],
    [self.sendButton.heightAnchor constraintEqualToConstant:44],
    [self.sendButton.trailingAnchor
        constraintEqualToAnchor:self.composerBar.trailingAnchor
                       constant:-8],
    [self.sendButton.centerYAnchor
        constraintEqualToAnchor:self.composerBar.centerYAnchor]
  ]];
  self.tableView.keyboardDismissMode =
      UIScrollViewKeyboardDismissModeInteractive;
}
- (BOOL)canBecomeFirstResponder {
  return YES;
}
- (UIView *)inputAccessoryView {
  return self.composerBar;
}
- (void)viewDidAppear:(BOOL)animated {
  [super viewDidAppear:animated];
  [self becomeFirstResponder];
}
- (void)viewWillDisappear:(BOOL)animated {
  [super viewWillDisappear:animated];
  [self saveDraft];
  [self.composer resignFirstResponder];
  [self resignFirstResponder];
}
- (void)textViewDidChange:(UITextView *)textView {
  [self saveDraft];
}
- (void)saveDraft {
  [NSUserDefaults.standardUserDefaults setObject:self.composer.text ?: @""
                                          forKey:[self draftKey]];
  [NSUserDefaults.standardUserDefaults
      setObject:self.attachments ?: @[]
         forKey:[self localScope:[@"attachments:"
                                     stringByAppendingString:self.thread]]];
}
- (void)command:(NSString *)action
          extra:(NSDictionary *)extra
     completion:(AGDone)done {
  if (!AGSameOrigin(self.boundOrigin, AGAPI.shared.origin)) {
    done(nil, [NSError errorWithDomain:@"Agbrio"
                                  code:2
                              userInfo:@{
                                NSLocalizedDescriptionKey : AGT(
                                    @"服务器已切换，请返回原列表重新打开。")
                              }]);
    return;
  }
  NSMutableDictionary *input =
      [@{@"action" : action, @"threadId" : [self thread]} mutableCopy];
  [input addEntriesFromDictionary:extra ?: @{}];
  [AGAPI.shared request:[self endpoint] body:input completion:done];
}
- (void)reload {
  if (self.refreshing)
    return;
  self.refreshing = YES;
  [AGAPI.shared
         request:[[self endpoint]
                     stringByAppendingFormat:@"/%@", AGEscape([self thread])]
            body:nil
      completion:^(id value, NSError *error) {
        self.refreshing = NO;
        if (error) {
          self.readReady = NO;
          self.sendButton.enabled = NO;
          self.statusText =
              AGT(@"连接暂时中断，保留上次内容与草稿。下次只重读，不重发。");
          [self render];
          return;
        }
        NSDictionary *state = AGDict(value), *watch = AGDict(state[@"watch"]);
        if (![AGString(watch[@"threadId"]) isEqual:[self thread]]) {
          self.statusText = AGT(@"对话身份已变化，请返回列表核对。");
          [self render];
          return;
        }
        self.state = state;
        self.readReady = YES;
        BOOL changed = ![self.historyRevision isEqual:[self revision:state]];
        if (changed || !self.messages.count) {
          self.historyRevision = [self revision:state];
          [self loadHistory:NO];
        } else
          [self buildRows];
        if (self.pendingID.length)
          [self reconcile];
      }];
}
- (NSString *)revision:(NSDictionary *)state {
  NSDictionary *s = AGDict(AGDict(state[@"watch"])[@"snapshot"]);
  return [NSString
      stringWithFormat:@"%@:%@:%@:%@:%lu", AGString(state[@"historyRevision"]),
                       AGString(s[@"turnId"]), AGString(s[@"itemId"]),
                       AGString(s[@"state"]),
                       (unsigned long)AGString(s[@"text"]).hash];
}
- (void)loadHistory:(BOOL)older {
  CGFloat oldHeight = self.tableView.contentSize.height;
  CGPoint oldOffset = self.tableView.contentOffset;
  BOOL nearBottom =
      oldHeight - oldOffset.y - self.tableView.bounds.size.height < 160;
  BOOL first = self.messages.count == 0;
  [self command:@"HISTORY"
           extra:@{
             @"cursor" : older ? (self.cursor ?: (id)NSNull.null)
                               : (id)NSNull.null
           }
      completion:^(id value, NSError *error) {
        if (error) {
          self.statusText = error.localizedDescription;
          [self buildRows];
          return;
        }
        NSArray *incoming = AGReduce(@"chronologicalHistoryPage",
                                     @[ AGArray(AGDict(value)[@"messages"]) ]);
        NSArray *merged = incoming
                              ? AGReduce(@"mergeHistory",
                                         older ? @[ incoming, self.messages ]
                                               : @[ self.messages, incoming ])
                              : nil;
        if (!merged) {
          self.statusText = AGT(@"读取未完成，请检查网络与电脑上的 Agbrio。");
          [self render];
          return;
        }
        self.messages = [merged mutableCopy];
        self.cursor = AGValue(AGDict(value)[@"nextCursor"]);
        [self buildRows];
        [self.tableView layoutIfNeeded];
        if (older)
          self.tableView.contentOffset = CGPointMake(
              oldOffset.x,
              oldOffset.y + self.tableView.contentSize.height - oldHeight);
        else if ((first || nearBottom) && self.rows.count)
          [self.tableView
              scrollToRowAtIndexPath:[NSIndexPath
                                         indexPathForRow:self.rows.count - 1
                                               inSection:0]
                    atScrollPosition:UITableViewScrollPositionBottom
                            animated:NO];
      }];
}
- (void)reconcile {
  NSString *identity = self.pendingID;
  [self command:@"RECEIPT"
           extra:@{@"id" : identity}
      completion:^(id value, NSError *e) {
        if (e || ![AGString(AGDict(value)[@"id"]) isEqual:identity])
          return;
        NSString *status = AGString(value[@"status"]);
        if ([@[ @"SENT", @"ACKNOWLEDGED", @"FAILED", @"CANCELLED" ]
                containsObject:status]) {
          self.pendingID = nil;
          [NSUserDefaults.standardUserDefaults
              removeObjectForKey:[self pendingKey]];
          [self buildRows];
        }
      }];
}
- (void)buildRows {
  NSDictionary *state = self.state ?: @{};
  NSDictionary *snapshot = AGDict(AGDict(state[@"watch"])[@"snapshot"]);
  NSString *activity = AGState(snapshot[@"state"]);
  NSDictionary *progress = AGDict(state[@"progress"]);
  NSString *phase = @{
    @"THINKING" : AGT(@"正在思考"),
    @"TOOL" : AGT(@"正在使用工具"),
    @"PLAN" : AGT(@"正在安排步骤"),
    @"ACCEPTED" : AGT(@"任务已接收")
  }[AGString(progress[@"phase"])];
  if ([activity isEqual:AGT(@"执行中")] &&
      ![state[@"externalBusy"] boolValue] && !AGValue(state[@"ownedTurnId"]) &&
      !phase)
    activity = AGT(@"执行状态待核对");
  self.statusText = [NSString
      stringWithFormat:@"%@%@%@", activity, phase ? @" · " : @"", phase ?: @""];
  NSMutableArray *rows = [NSMutableArray array];
  if (self.cursor)
    [rows addObject:AGRow(AGT(@"加载更早消息"), AGT(@"保留当前对话位置"), ^{
            [self loadHistory:YES];
          })];
  NSArray *all =
      AGReduce(@"mergeHistory",
               @[ self.messages ?: @[], AGArray(state[@"publicMessages"]) ])
          ?: self.messages;
  for (NSDictionary *m in all) {
    NSString *role = @{
      @"user" : AGT(@"你"),
      @"assistant" : AGT(@"助手"),
      @"tool" : AGT(@"工具")
    }[AGString(m[@"role"])]
                         ?: AGT(@"消息");
    NSString *text = AGString(m[@"text"]);
    if (!text.length)
      continue;
    [rows addObject:AGRow(role, AGExcerpt(text), ^{
            [self readMessage:m];
          })];
  }
  if (!all.count && AGString(snapshot[@"text"]).length)
    [rows addObject:AGRow(AGT(@"最新公开回复"),
                          AGExcerpt(AGString(snapshot[@"text"])), ^{
                            [self readMessage:@{@"text" : snapshot[@"text"]}];
                          })];
  for (NSDictionary *r in AGArray(state[@"requests"]))
    if (![r[@"responseSent"] boolValue])
      [rows addObject:AGRow(AGT(@"需要你确认或回答"), AGString(r[@"reason"]), ^{
              [self answer:r asynchronous:NO];
            })];
  for (NSDictionary *r in AGArray(state[@"asyncQuestions"]))
    if (![r[@"responseSent"] boolValue])
      [rows addObject:AGRow(AGT(@"助手提问"), AGString(r[@"reason"]), ^{
              [self answer:r asynchronous:YES];
            })];
  for (NSDictionary *r in AGArray(state[@"ownerRequests"]))
    if ([AGString(r[@"status"]) isEqual:@"OPEN"] ||
        [AGString(r[@"status"]) isEqual:@"PENDING"])
      [rows addObject:AGRow(AGT(@"Claude 提问或权限"), AGString(r[@"kind"]), ^{
              [self claudeAnswer:r];
            })];
  for (NSDictionary *r in AGArray(state[@"replies"]))
    if ([@[ @"QUEUED", @"SENDING", @"UNKNOWN" ]
            containsObject:AGString(r[@"status"])])
      [rows addObject:AGRow([AGT(@"发送记录 · ")
                                stringByAppendingString:AGState(r[@"status"])],
                            AGExcerpt(AGString(r[@"text"])), ^{
                              [self receipt:r];
                            })];
  if (self.pendingID.length)
    [rows addObject:AGRow(AGT(@"上一条发送尚未确认"),
                          AGT(@"仅核对原回执，不会自动重发。"), ^{
                            [self reconcile];
                          })];
  if (self.attachments.count)
    [rows addObject:AGRow(AGT(@"已选附件"),
                          [[self.attachments valueForKey:@"name"]
                              componentsJoinedByString:@"、"],
                          ^{
                            [self editAttachments];
                          })];
  self.rows = rows;
  BOOL uncertain = NO;
  for (NSDictionary *r in AGArray(state[@"replies"]))
    if ([@[ @"UNKNOWN", @"SENDING" ] containsObject:AGString(r[@"status"])])
      uncertain = YES;
  self.sendButton.enabled =
      self.readReady && !self.loading && !self.pendingID.length && !uncertain &&
      (!state[@"inputReady"] || [state[@"inputReady"] boolValue]);
  [self render];
}
- (UITableViewCell *)tableView:(UITableView *)t
         cellForRowAtIndexPath:(NSIndexPath *)p {
  UITableViewCell *c = [super tableView:t cellForRowAtIndexPath:p];
  c.detailTextLabel.numberOfLines = 0;
  c.detailTextLabel.attributedText =
      AGMarkdown(AGString(self.rows[p.row][@"subtitle"]));
  return c;
}
- (void)readMessage:(NSDictionary *)message {
  NSMutableDictionary *scope =
      [@{@"kind" : @"WATCH", @"threadId" : self.thread} mutableCopy];
  if (AGValue(message[@"turnId"]))
    scope[@"turnId"] = message[@"turnId"];
  if (AGValue(message[@"id"]))
    scope[@"itemId"] = AGValue(message[@"nativeMessageId"]) ?: message[@"id"];
  self.mediaScope = scope;
  AGReader *r = [AGReader new];
  r.title = AGT(@"消息");
  r.content = AGString(message[@"text"]);
  r.link = ^(NSString *path) {
    [self openFile:path documents:@[]];
  };
  [self push:r];
}
- (void)send {
  if (!self.readReady || self.loading || self.pendingID.length || !self.state ||
      (!self.composer.text.length && !self.attachments.count))
    return;
  BOOL busy = [self.state[@"externalBusy"] boolValue] ||
              AGValue(self.state[@"ownedTurnId"]) != nil;
  BOOL claude = [self.thread hasPrefix:@"claude_code:"];
  BOOL agy = [self.thread hasPrefix:@"antigravity:"];
  NSString *mode = self.mode;
  if ([mode isEqual:@"AUTO"])
    mode = claude ? @"QUEUE" : busy ? (agy ? @"QUEUE" : @"STEER") : @"SEND";
  if (claude)
    mode = @"QUEUE";
  if ([mode isEqual:@"STEER"] &&
      (agy || !AGValue(self.state[@"controllableTurnId"]))) {
    AGAlert(self, AGT(@"当前轮无法引导"),
            AGT(@"请在对话选项中选择排队；本次尚未发送。"));
    return;
  }
  BOOL inheritModel = claude || agy || [self.thread hasPrefix:@"pi:"] ||
                      [mode isEqual:@"STEER"];
  NSString *id_ = AGID();
  NSDictionary *watch = AGDict(self.state[@"watch"]);
  id expected = [self.thread hasPrefix:@"antigravity:"]
                    ? (id)NSNull.null
                    : ([mode isEqual:@"STEER"]
                           ? (AGValue(self.state[@"controllableTurnId"])
                                  ?: (id)NSNull.null)
                           : (AGValue(AGDict(watch[@"snapshot"])[@"turnId"])
                                  ?: (id)NSNull.null));
  NSDictionary *input = @{
    @"id" : id_,
    @"generation" : watch[@"generation"] ?: @0,
    @"sourceSequence" : NSNull.null,
    @"expectedTurnId" : expected,
    @"mode" : mode,
    @"queueRequested" : @([mode isEqual:@"QUEUE"]),
    @"text" : self.composer.text ?: @"",
    @"options" : @{
      @"model" : !inheritModel && self.model.length ? (id)self.model
                                                    : NSNull.null,
      @"effort" : !inheritModel && self.effort.length ? (id)self.effort
                                                      : NSNull.null,
      @"attachments" : [self.attachments valueForKey:@"id"]
    }
  };
  self.pendingID = id_;
  [NSUserDefaults.standardUserDefaults setObject:id_ forKey:[self pendingKey]];
  self.loading = YES;
  self.sendButton.enabled = NO;
  [self buildRows];
  [self command:@"SEND"
           extra:input
      completion:^(id value, NSError *error) {
        self.loading = NO;
        if (error) {
          AGAlert(self, AGT(@"发送结果未确认"),
                  AGT(@"草稿和本次发送标识已保留。请查看原发送记录，不要重复提"
                      @"交。"));
          [self reload];
          return;
        }
        NSDictionary *r = AGDict(value);
        if (![AGString(r[@"id"]) isEqual:id_] ||
            ![AGString(r[@"threadId"]) isEqual:self.thread]) {
          AGAlert(self, AGT(@"发送身份待核对"),
                  AGT(@"未清除原记录，不会重发。"));
          return;
        }
        NSString *status = AGString(r[@"status"]);
        if ([@[ @"SENT", @"ACKNOWLEDGED", @"QUEUED" ] containsObject:status]) {
          self.composer.text = @"";
          [self.attachments removeAllObjects];
          [self saveDraft];
          if (![status isEqual:@"UNKNOWN"]) {
            self.pendingID = nil;
            [NSUserDefaults.standardUserDefaults
                removeObjectForKey:[self pendingKey]];
          }
        } else if ([status isEqual:@"FAILED"]) {
          self.pendingID = nil;
          [NSUserDefaults.standardUserDefaults
              removeObjectForKey:[self pendingKey]];
          AGAlert(self, AGT(@"本次未发送"), AGString(r[@"errorCode"]));
        }
        [self reload];
      }];
}
- (void)receipt:(NSDictionary *)reply {
  AGList *page = [AGList new];
  page.title = AGT(@"发送记录");
  page.interval = 0;
  NSMutableArray *rows = [NSMutableArray
      arrayWithObjects:AGRow(AGState(reply[@"status"]),
                             AGString(reply[@"errorCode"]), nil),
                       AGRow(AGT(@"原内容"), AGString(reply[@"text"]),
                             ^{
                               [self readMessage:reply];
                             }),
                       nil];
  if ([AGString(reply[@"status"]) isEqual:@"QUEUED"])
    [rows addObject:AGRow(AGT(@"撤回未发送消息"),
                          AGT(@"保留原记录，停止本条排队投递。"), ^{
                            AGConfirm(
                                page, AGT(@"撤回此消息？"),
                                AGT(@"只撤回这一条尚未发出的消息。"), ^{
                                  [self command:@"CANCEL"
                                           extra:@{@"id" : reply[@"id"]}
                                      completion:^(id x, NSError *e) {
                                        if (e)
                                          AGAlert(page, AGT(@"撤回未确认"),
                                                  e.localizedDescription);
                                        else
                                          [self.navigationController
                                              popViewControllerAnimated:YES];
                                        [self reload];
                                      }];
                                });
                          })];
  page.rows = rows;
  [self push:page];
}
- (void)answer:(NSDictionary *)request asynchronous:(BOOL)async {
  NSMutableArray *fields = [NSMutableArray array];
  for (NSDictionary *q in AGArray(request[@"questions"])) {
    NSMutableArray *choices = [NSMutableArray array];
    for (NSDictionary *o in AGArray(q[@"options"]))
      [choices
          addObject:AGOption(
                        AGString(o[@"label"]),
                        AGString(o[@"label"]))]; // Free text always remains
                                                 // possible through the editor.
    [choices addObject:AGOption(@"__ag_freeform__", AGT(@"填写其他回答"))];
    NSMutableDictionary *field = [AGField(
        AGString(q[@"id"]), AGString(q[@"label"]),
        [q[@"isSecret"] boolValue] ? @"secret"
        : choices.count > 1        ? @"choice"
                                   : @"text",
        [q[@"isSecret"] boolValue] || choices.count < 2 ? nil : choices)
        mutableCopy];
    field[@"required"] = q[@"required"] ?: @NO;
    [fields addObject:field];
  }
  if (!fields.count) {
    NSMutableArray *options = [NSMutableArray array];
    for (NSDictionary *c in AGArray(request[@"choices"]))
      [options addObject:AGOption(AGString(c[@"id"]), AGString(c[@"label"]))];
    [fields addObject:AGField(@"decision", AGString(request[@"reason"]),
                              @"choice", options)];
  }
  AGForm *f = AGMakeForm(
      AGT(@"回答助手"), fields, @{}, ^(NSDictionary *answers, AGForm *form) {
        NSMutableDictionary *extra = [@{
          @"requestId" : request[@"requestId"] ?: @"",
          @"revision" : request[@"revision"] ?: @0
        } mutableCopy];
        NSString *action = @"RESPOND";
        if (async) {
          action = @"ASYNC_RESPOND";
          extra[@"id"] = request[@"answerId"] ?: @"";
          extra[@"answers"] = answers;
        } else {
          extra = [@{
            @"requestId" : request[@"requestId"] ?: @"",
            @"input" : @{
              @"revision" : request[@"revision"] ?: @0,
              @"answers" : answers,
              @"decision" : answers[@"decision"] ?: NSNull.null
            }
          } mutableCopy];
        }
        form.loading = YES;
        [self command:action
                 extra:extra
            completion:^(id x, NSError *e) {
              form.loading = NO;
              if (e) {
                form.navigationItem.rightBarButtonItem.enabled = NO;
                AGAlert(form, AGT(@"答复尚未确认"),
                        AGT(@"请返回原对话核对，不会自动重发。"));
              } else
                [self.navigationController popToViewController:self
                                                      animated:YES];
              [self reload];
            }];
      });
  f.statusText = AGString(request[@"reason"]);
  [self push:f];
}
- (void)claudeAnswer:(NSDictionary *)request {
  [self claudeAnswer:request child:nil];
}
- (void)claudeAnswer:(NSDictionary *)request child:(NSString *)child {
  if (![AGString(request[@"status"]) isEqual:@"PENDING"]) {
    AGAlert(self, AGT(@"请核对原请求"),
            AGT(@"请求已提交或状态未确认，不会重复回答。"));
    return;
  }
  void (^send)(NSDictionary *, UIViewController *) = ^(NSDictionary *answer,
                                                       UIViewController *page) {
    [self command:@"CLAUDE_DECISION"
             extra:@{
               @"generation" : AGDict(self.state[@"watch"])[@"generation"]
                   ?: @0,
               @"childId" : child ?: (id)NSNull.null,
               @"id" : request[@"id"],
               @"revision" : request[@"revision"],
               @"answer" : answer
             }
        completion:^(id x, NSError *e) {
          if (e) {
            page.navigationItem.rightBarButtonItem.enabled = NO;
            AGAlert(page, AGT(@"答复未确认"),
                    AGT(@"请返回原对话核对，本页不会再次提交。"));
          } else
            [self.navigationController popToViewController:self animated:YES];
        }];
  };
  if ([AGString(request[@"kind"]) isEqual:@"PERMISSION"]) {
    AGList *page = [AGList new];
    page.interval = 0;
    page.title = AGT(@"Claude 请求本次权限");
    NSDictionary *payload = AGDict(request[@"payload"]);
    page.statusText = AGString(payload[@"tool"]);
    NSData *detail =
        [NSJSONSerialization dataWithJSONObject:payload
                                        options:NSJSONWritingPrettyPrinted
                                          error:nil];
    NSString *details = [[NSString alloc] initWithData:detail
                                              encoding:NSUTF8StringEncoding];
    page.rows = @[
      AGRow(AGT(@"查看请求详情"), AGT(@"核对具体工具与操作内容"),
            ^{
              AGReader *reader = [AGReader new];
              reader.title = AGT(@"权限请求原文");
              reader.content = details;
              [page push:reader];
            }),
      AGRow(AGT(@"拒绝本次请求"), @"",
            ^{
              AGConfirm(page, AGT(@"拒绝本次权限？"), page.statusText, ^{
                send(@{@"action" : @"DENY"}, page);
              });
            }),
      AGRow(AGT(@"仅允许这一次"), AGT(@"不修改全局权限。"),
            ^{
              AGConfirm(page, AGT(@"仅允许这一次？"), page.statusText, ^{
                send(@{@"action" : @"ALLOW_ONCE"}, page);
              });
            }),
      AGRow(AGT(@"在原 Claude 中处理"), @"",
            ^{
              send(@{@"action" : @"NATIVE"}, page);
            })
    ];
    [self.navigationController pushViewController:page animated:YES];
    return;
  }
  NSMutableArray *fields = [NSMutableArray array];
  NSMutableArray *hints = [NSMutableArray array];
  for (NSDictionary *q in AGArray(AGDict(request[@"payload"])[@"questions"])) {
    NSMutableArray *options = [NSMutableArray array];
    for (NSDictionary *o in AGArray(q[@"options"]))
      [options
          addObject:AGOption(
                        AGString(o[@"label"]),
                        [NSString
                            stringWithFormat:@"%@ %@", AGString(o[@"label"]),
                                             AGString(o[@"description"])])];
    [options addObject:AGOption(@"__ag_freeform__", AGT(@"填写其他回答"))];
    NSString *question = AGString(q[@"question"]);
    [fields
        addObject:AGField(question, question,
                          [q[@"multiSelect"] boolValue] ? @"multi" : @"choice",
                          options)];
    [hints addObject:question];
  }
  AGForm *form = AGMakeForm(
      AGT(@"回答 Claude"), fields, @{}, ^(NSDictionary *values, AGForm *page) {
        NSMutableDictionary *answers = [NSMutableDictionary dictionary];
        for (NSString *key in values)
          answers[key] = [values[key] isKindOfClass:NSArray.class]
                             ? [values[key] componentsJoinedByString:@", "]
                             : values[key];
        for (NSDictionary *f in fields)
          if (!AGString(answers[f[@"key"]]).length) {
            AGAlert(page, AGT(@"请回答全部问题"), f[@"label"]);
            return;
          }
        AGConfirm(page, AGT(@"提交这些回答？"),
                  AGT(@"只提交给这一次原生请求。"), ^{
                    page.loading = YES;
                    send(@{@"action" : @"ANSWER", @"answers" : answers}, page);
                  });
      });
  form.statusText = [hints componentsJoinedByString:@"\n"];
  [self.navigationController pushViewController:form animated:YES];
}
- (void)options {
  AGList *p = [AGList new];
  p.title = AGT(@"对话选项");
  p.interval = 0;
  NSMutableArray *rows = [NSMutableArray array];
  [rows addObject:AGRow(AGT(@"发送记录"), @"", ^{
          AGList *records = [AGList new];
          records.interval = 0;
          records.title = AGT(@"发送记录");
          NSMutableArray *items = [NSMutableArray array];
          for (NSDictionary *receipt in AGArray(self.state[@"replies"]))
            [items addObject:AGRow(AGState(receipt[@"status"]),
                                   AGExcerpt(AGString(receipt[@"text"])), ^{
                                     [self receipt:receipt];
                                   })];
          records.rows = items;
          [p push:records];
        })];
  [rows addObject:AGRow(AGT(@"发送方式"),
                        AGT(@"沿用原界面规则：运行中的 Codex 默认引导，Claude "
                            @"排队，AGY 忙时排队。"),
                        ^{
                          AGChoose(p, AGT(@"发送方式"),
                                   @[
                                     AGOption(@"AUTO", AGT(@"自动")),
                                     AGOption(@"QUEUE", AGT(@"排队")),
                                     AGOption(@"STEER", AGT(@"引导当前一轮"))
                                   ],
                                   @[ self.mode ], NO, ^(NSArray *s) {
                                     self.mode = s.firstObject;
                                   });
                        })];
  [rows
      addObject:AGRow(
                    AGT(@"模型与思考强度"),
                    AGT(@"沿用原对话；更改仅作用于之后发送的任务。"), ^{
                      [self command:@"OPTIONS"
                          extra:@{}
                          completion:^(id x, NSError *e) {
                            if (e) {
                              AGAlert(p, AGT(@"模型暂不可读"),
                                      e.localizedDescription);
                              return;
                            }
                            NSArray *models = AGArray(AGDict(x)[@"models"]);
                            if (!models.count)
                              models = AGArray(x);
                            NSMutableArray *choices = [NSMutableArray
                                arrayWithObject:AGOption(@"",
                                                         AGT(@"沿用当前模型"))];
                            for (NSDictionary *m in models)
                              [choices
                                  addObject:AGOption(
                                                AGString(m[@"model"]),
                                                AGString(m[@"displayName"]))];
                            AGChoose(p, AGT(@"选择模型"), choices, @[], NO,
                                     ^(NSArray *s) {
                                       self.model = s.firstObject;
                                       AGChoose(
                                           p, AGT(@"思考强度"),
                                           AGModelEfforts(
                                               models,
                                               self.model.length
                                                   ? self.model
                                                   : AGString(AGDict(
                                                         self.state[@"runtime"])
                                                                  [@"model"])),

                                           @[], NO, ^(NSArray *v) {
                                             self.effort = v.firstObject;
                                           });
                                     });
                          }];
                    })];
  if ([NSUserDefaults.standardUserDefaults
          stringForKey:[AGAPI.shared
                           scope:[@"pending-goal:"
                                     stringByAppendingString:self.thread]]]
          .length)
    [rows addObject:AGRow(AGT(@"核对上次目标操作"), AGT(@"只查询原回执。"), ^{
            [self goalOperation:@"" controls:@{} goal:@{} page:p];
          })];
  NSDictionary *goal = AGDict(self.state[@"goal"]),
               *controls = AGDict(self.state[@"goalControls"]);
  if (goal.count) {
    [rows addObject:AGRow(AGT(@"当前目标"), AGString(goal[@"objective"]), ^{
            [self readMessage:@{@"text" : AGString(goal[@"objective"])}];
          })];
    for (NSString *op in @[ @"PAUSE_GOAL", @"RESUME_GOAL" ]) {
      BOOL pause = [op isEqual:@"PAUSE_GOAL"];
      if ([controls[pause ? @"canPause" : @"canResume"] boolValue])
        [rows addObject:AGRow(pause ? AGT(@"暂停目标") : AGT(@"恢复目标"),
                              AGString(goal[@"status"]), ^{
                                AGConfirm(p,
                                          pause ? AGT(@"暂停目标？")
                                                : AGT(@"恢复目标？"),
                                          AGString(goal[@"objective"]), ^{
                                            [self goalOperation:op
                                                       controls:controls
                                                           goal:goal
                                                           page:p];
                                          });
                              })];
    }
  }
  id turn = AGValue(self.state[@"controllableTurnId"]);
  if (turn)
    [rows
        addObject:AGRow(AGT(@"停止当前一轮"), AGT(@"只中断当前原生轮次。"), ^{
          AGConfirm(p, AGT(@"停止当前一轮？"), AGT(@"不会重发或复制任务。"), ^{
            [self command:@"STOP"
                     extra:@{@"turnId" : turn}
                completion:^(id x, NSError *e) {
                  if (e)
                    AGAlert(p, AGT(@"停止尚未确认"), e.localizedDescription);
                  [self reload];
                }];
          });
        })];
  [rows addObject:AGRow(AGT(@"子对话"),
                        AGT(@"查看 Claude 子任务与跨助手子任务。"), ^{
                          [self children:p];
                        })];
  [rows addObject:AGRow(AGT(@"暂停此对话监听"), AGT(@"不停止原生任务。"), ^{
          [p mutate:@"/codex-watches"
                    body:@{@"action" : @"PAUSE", @"threadId" : self.thread}
              completion:nil];
        })];
  p.rows = rows;
  [self push:p];
}
- (void)goalOperation:(NSString *)operation
             controls:(NSDictionary *)controls
                 goal:(NSDictionary *)goal
                 page:(AGList *)page {
  NSString *key = [AGAPI.shared
      scope:[@"pending-goal:" stringByAppendingString:self.thread]];
  NSString *pending = [NSUserDefaults.standardUserDefaults stringForKey:key];
  NSString *identity = pending ?: AGID();
  AGDone observe = ^(id x, NSError *e) {
    NSDictionary *r = AGDict(x);
    NSString *status = AGString(r[@"status"]);
    if (!e && [AGString(r[@"id"]) isEqual:identity] &&
        [AGString(r[@"threadId"]) isEqual:self.thread] &&
        [@[ @"APPLIED", @"REJECTED" ] containsObject:status]) {
      [NSUserDefaults.standardUserDefaults removeObjectForKey:key];
      [self reload];
      AGAlert(page, AGT(@"目标操作回执"), AGState(status));
    } else
      AGAlert(page, AGT(@"目标操作未确认"),
              AGT(@"原标识已保留，再次操作只查询这一条回执，不会重新执行。"));
  };
  if (pending) {
    [self command:@"GOAL_RECEIPT" extra:@{@"id" : pending} completion:observe];
    return;
  }
  if (!AGDict(controls[@"target"]).count ||
      !AGString(goal[@"fingerprint"]).length) {
    AGAlert(page, AGT(@"目标操作未确认"),
            AGT(@"请返回原对话核对，不会自动重发。"));
    return;
  }
  [NSUserDefaults.standardUserDefaults setObject:identity forKey:key];
  [self command:@"GOAL_CONTROL"
           extra:@{
             @"id" : identity,
             @"operation" : operation,
             @"confirmed" : @YES,
             @"input" : @{
               @"target" : controls[@"target"],
               @"expectedGoalFingerprint" : goal[@"fingerprint"]
             }
           }
      completion:observe];
}
- (void)children:(AGList *)parent {
  AGList *p = [AGList new];
  p.title = AGT(@"子对话");
  p.interval = 0;
  NSMutableArray *r = [NSMutableArray array];
  for (NSDictionary *n in AGArray(AGDict(self.state[@"taskTree"])[@"nodes"]))
    [r addObject:AGRow(AGString(n[@"title"]), AGState(n[@"state"]), ^{
         AGOpenChild(self, n);
       })];
  for (NSDictionary *n in AGArray(self.state[@"piChildren"]))
    [r addObject:AGRow(AGString(AGDict(n[@"watch"])[@"label"]),
                       AGT(@"Pi 子任务"), ^{
                         AGOpenChat(p, AGDict(n[@"watch"]));
                       })];
  [r addObject:AGRow(AGT(@"推送子对话结果"),
                     [self.state[@"childResultsEnabled"] boolValue]
                         ? AGT(@"已开启")
                         : AGT(@"已关闭"),
                     ^{
                       [self command:@"CHILD_NOTIFICATIONS"
                           extra:@{
                             @"generation" :
                                     AGDict(self.state[@"watch"])[@"generation"]
                                 ?: @0,
                             @"enabled" : @(![self.state[@"childResultsEnabled"]
                                 boolValue])
                           }
                           completion:^(id x, NSError *e) {
                             if (e)
                               AGAlert(p, AGT(@"设置未确认"),
                                       e.localizedDescription);
                             else
                               [self reload];
                           }];
                     })];
  p.rows = r;
  p.statusText = r.count ? nil : AGT(@"当前没有可读取的子对话。");
  [parent push:p];
}
- (void)editAttachments {
  AGChoose(self, AGT(@"保留哪些附件"), [self.attachments valueForKey:@"option"],
           [self.attachments valueForKey:@"id"], YES, ^(NSArray *ids) {
             [self.attachments
                 filterUsingPredicate:[NSPredicate predicateWithBlock:^BOOL(
                                                       NSDictionary *r, id _) {
                   return [ids containsObject:r[@"id"]];
                 }]];
             [self buildRows];
           });
}
- (void)upload:(NSData *)data name:(NSString *)name {
  if (!data || data.length > 20 * 1024 * 1024) {
    AGAlert(self, AGT(@"附件过大"), AGT(@"请选择 20 MB 以内的文件。"));
    return;
  }
  [self command:@"UPLOAD"
           extra:@{
             @"name" : name,
             @"data" : [data base64EncodedStringWithOptions:0]
           }
      completion:^(id value, NSError *e) {
        if (e) {
          AGAlert(self, AGT(@"附件未确认"),
                  AGT(@"请查看已选附件，不会自动重复上传。"));
          return;
        }
        NSDictionary *r = AGDict(value);
        if (r[@"id"])
          [self.attachments addObject:@{
            @"id" : r[@"id"],
            @"name" : name,
            @"option" : AGOption(r[@"id"], name)
          }];
        [self saveDraft];
        [self buildRows];
      }];
}
- (void)addAttachment {
  UIAlertController *a = [UIAlertController
      alertControllerWithTitle:AGT(@"添加附件")
                       message:nil
                preferredStyle:UIAlertControllerStyleActionSheet];
  [a addAction:[UIAlertAction
                   actionWithTitle:AGT(@"从文件选择")
                             style:UIAlertActionStyleDefault
                           handler:^(id _) {
                             UIDocumentPickerViewController *p =
                                 [[UIDocumentPickerViewController alloc]
                                     initForOpeningContentTypes:@[ UTTypeData ]
                                                         asCopy:YES];
                             p.delegate = self;
                             p.allowsMultipleSelection = YES;
                             [self presentViewController:p
                                                animated:YES
                                              completion:nil];
                           }]];
  [a addAction:[UIAlertAction actionWithTitle:AGT(@"从照片选择")
                                        style:UIAlertActionStyleDefault
                                      handler:^(id _) {
                                        PHPickerConfiguration *c =
                                            [PHPickerConfiguration new];
                                        c.selectionLimit = 1;
                                        c.filter = PHPickerFilter.imagesFilter;
                                        PHPickerViewController *p =
                                            [[PHPickerViewController alloc]
                                                initWithConfiguration:c];
                                        p.delegate = self;
                                        [self presentViewController:p
                                                           animated:YES
                                                         completion:nil];
                                      }]];
  if ([UIImagePickerController
          isSourceTypeAvailable:UIImagePickerControllerSourceTypeCamera])
    [a addAction:[UIAlertAction
                     actionWithTitle:AGT(@"拍照")
                               style:UIAlertActionStyleDefault
                             handler:^(id _) {
                               UIImagePickerController *p =
                                   [UIImagePickerController new];
                               p.sourceType =
                                   UIImagePickerControllerSourceTypeCamera;
                               p.delegate = self;
                               [self presentViewController:p
                                                  animated:YES
                                                completion:nil];
                             }]];
  [a addAction:[UIAlertAction actionWithTitle:AGT(@"取消")
                                        style:UIAlertActionStyleCancel
                                      handler:nil]];
  a.popoverPresentationController.sourceView = self.composerBar;
  [self presentViewController:a animated:YES completion:nil];
}
- (void)documentPicker:(UIDocumentPickerViewController *)picker
    didPickDocumentsAtURLs:(NSArray<NSURL *> *)urls {
  for (NSURL *u in urls) {
    BOOL access = [u startAccessingSecurityScopedResource];
    NSNumber *size;
    [u getResourceValue:&size forKey:NSURLFileSizeKey error:nil];
    NSData *d = size.unsignedLongLongValue <= 20 * 1024 * 1024
                    ? [NSData dataWithContentsOfURL:u]
                    : nil;
    if (access)
      [u stopAccessingSecurityScopedResource];
    [self upload:d name:u.lastPathComponent];
  }
}
- (void)picker:(PHPickerViewController *)picker
    didFinishPicking:(NSArray<PHPickerResult *> *)results {
  [picker dismissViewControllerAnimated:YES completion:nil];
  NSItemProvider *p = results.firstObject.itemProvider;
  // Preserve screenshots, transparency and animation without JPEG
  // recompression.
  for (NSString *type in @[
         @"public.png", @"public.jpeg", @"com.compuserve.gif",
         @"org.webmproject.webp"
       ]) {
    if (![p hasItemConformingToTypeIdentifier:type])
      continue;
    NSString *ext = [UTType typeWithIdentifier:type].preferredFilenameExtension;
    [p loadDataRepresentationForTypeIdentifier:type
                             completionHandler:^(NSData *data, NSError *error) {
                               dispatch_async(dispatch_get_main_queue(), ^{
                                 [self
                                     upload:data
                                       name:[@"photo"
                                                stringByAppendingPathExtension:
                                                    ext ?: @"png"]];
                               });
                             }];
    return;
  }
  if ([p canLoadObjectOfClass:UIImage.class])
    [p loadObjectOfClass:UIImage.class
        completionHandler:^(id<NSItemProviderReading> image, NSError *e) {
          NSData *d = UIImagePNGRepresentation((UIImage *)image);
          dispatch_async(dispatch_get_main_queue(), ^{
            if (d)
              [self upload:d name:@"photo.png"];
          });
        }];
}
- (void)imagePickerController:(UIImagePickerController *)picker
    didFinishPickingMediaWithInfo:
        (NSDictionary<UIImagePickerControllerInfoKey, id> *)info {
  NSData *d =
      UIImageJPEGRepresentation(info[UIImagePickerControllerOriginalImage], .9);
  [picker dismissViewControllerAnimated:YES
                             completion:^{
                               [self upload:d name:AGT(@"拍照.jpg")];
                             }];
}
- (void)openFile:(NSString *)source documents:(NSArray *)parents {
  if (!AGSameOrigin(self.boundOrigin, AGAPI.shared.origin)) {
    AGAlert(self, AGT(@"服务器已切换"), AGT(@"请返回原列表重新打开文件。"));
    return;
  }
  NSURL *external = [NSURL URLWithString:source];
  if ([external.scheme isEqual:@"https"]) {
    [UIApplication.sharedApplication openURL:external
                                     options:@{}
                           completionHandler:nil];
    return;
  }
  NSDictionary *input = @{
    @"scope" : self.mediaScope
        ?: @{@"kind" : @"WATCH", @"threadId" : self.thread},
    @"source" : source,
    @"userRequested" : @YES,
    @"documentSources" : parents
  };
  [AGAPI.shared
         request:@"/media"
            body:input
      completion:^(id x, NSError *e) {
        if (e) {
          [AGAPI.shared
                 request:@"/media/prepare"
                    body:input
              completion:^(id value, NSError *error) {
                if (error) {
                  AGAlert(self, AGT(@"文件暂不可读"),
                          error.localizedDescription);
                  return;
                }
                NSString *url = AGString(AGDict(value)[@"url"]);
                [AGAPI.shared
                      download:[NSURL URLWithString:url
                                      relativeToURL:AGAPI.shared.origin]
                                   .absoluteURL
                    completion:^(NSURL *file, NSError *err) {
                      if (err) {
                        AGAlert(self, AGT(@"下载未完成"),
                                err.localizedDescription);
                        return;
                      }
                      AGReader *holder = [AGReader new];
                      holder.fileURL = file;
                      QLPreviewController *preview = [QLPreviewController new];
                      preview.dataSource = holder;
                      objc_setAssociatedObject(
                          preview, @selector(openFile:documents:), holder,
                          OBJC_ASSOCIATION_RETAIN_NONATOMIC);
                      [self.navigationController pushViewController:preview
                                                           animated:YES];
                    }];
              }];
          return;
        }
        NSDictionary *v = AGDict(x);
        NSData *data =
            [[NSData alloc] initWithBase64EncodedString:AGString(v[@"data"])
                                                options:0];
        NSString *text = [[NSString alloc] initWithData:data
                                               encoding:NSUTF8StringEncoding];
        if (text) {
          AGReader *r = [AGReader new];
          r.title = AGString(v[@"filename"]);
          r.content = text;
          r.link = ^(NSString *path) {
            [self openFile:path documents:[parents arrayByAddingObject:source]];
          };
          [self.navigationController pushViewController:r animated:YES];
        } else {
          NSURL *dir =
              [NSFileManager.defaultManager URLsForDirectory:NSDocumentDirectory
                                                   inDomains:NSUserDomainMask]
                  .firstObject;
          NSURL *folder = [dir URLByAppendingPathComponent:AGID()
                                               isDirectory:YES];
          [NSFileManager.defaultManager
                     createDirectoryAtURL:folder
              withIntermediateDirectories:YES
                               attributes:@{
                                 NSFileProtectionKey :
                                     NSFileProtectionCompleteUntilFirstUserAuthentication
                               }
                                    error:nil];
          NSURL *file =
              [folder URLByAppendingPathComponent:AGString(v[@"filename"])
                                                      .lastPathComponent];
          [data writeToURL:file options:NSDataWritingAtomic error:nil];
          AGReader *holder = [AGReader new];
          holder.fileURL = file;
          QLPreviewController *preview = [QLPreviewController new];
          preview.dataSource = holder;
          objc_setAssociatedObject(preview, @selector(openFile:documents:),
                                   holder, OBJC_ASSOCIATION_RETAIN_NONATOMIC);
          [self.navigationController pushViewController:preview animated:YES];
        }
      }];
}
@end
static void AGOpenChat(UIViewController *vc, NSDictionary *watch) {
  AGChat *chat = [AGChat new];
  chat.watch = watch;
  chat.hidesBottomBarWhenPushed = YES;
  [vc.navigationController pushViewController:chat animated:YES];
}
@interface AGChildReader : AGList
@property(weak) AGChat *parent;
@property NSDictionary *node;
@property NSMutableArray *messages;
@property NSString *cursor;
@property NSArray *requests;
@end
@implementation AGChildReader
- (void)viewDidLoad {
  [super viewDidLoad];
  self.messages = [NSMutableArray array];
  self.interval = 5;
}
- (void)reload {
  [self loadOlder:NO];
}
- (void)loadOlder:(BOOL)older {
  if (self.loading)
    return;
  self.loading = YES;
  [self.parent
         command:@"CHILD_HISTORY"
           extra:@{
             @"childId" : self.node[@"sessionId"],
             @"generation" : AGDict(self.parent.state[@"watch"])[@"generation"]
                 ?: @0,
             @"cursor" : older ? (self.cursor ?: (id)NSNull.null)
                               : (id)NSNull.null
           }
      completion:^(id x, NSError *e) {
        self.loading = NO;
        if (e) {
          self.statusText = AGT(@"子对话暂不可读，请下拉重读。");
          [self render];
          return;
        }
        NSArray *messages = AGReduce(@"chronologicalHistoryPage",
                                     @[ AGArray(AGDict(x)[@"messages"]) ])
                                ?: @[];
        if (older)
          [self.messages
              insertObjects:messages
                  atIndexes:[NSIndexSet
                                indexSetWithIndexesInRange:NSMakeRange(
                                                               0, messages
                                                                      .count)]];
        else
          self.messages = [messages mutableCopy];
        self.cursor = AGValue(AGDict(x)[@"nextCursor"]);
        self.requests = AGArray(AGDict(x)[@"ownerRequests"]);
        NSMutableArray *rows = [NSMutableArray array];
        if (self.cursor)
          [rows addObject:AGRow(AGT(@"加载更早消息"), @"", ^{
                  [self loadOlder:YES];
                })];
        for (NSDictionary *r in self.requests)
          if ([AGString(r[@"status"]) isEqual:@"PENDING"])
            [rows addObject:AGRow(AGT(@"子对话需要你回答"),
                                  AGString(r[@"kind"]), ^{
                                    [self.parent
                                        claudeAnswer:r
                                               child:self.node[@"sessionId"]];
                                  })];
        for (NSDictionary *m in self.messages)
          [rows addObject:AGRow([AGString(m[@"role"]) isEqual:@"user"]
                                    ? AGT(@"你")
                                    : @"Claude Code",
                                AGString(m[@"text"]), ^{
                                  AGReader *reader = [AGReader new];
                                  reader.title = self.title;
                                  reader.content = AGString(m[@"text"]);
                                  [self push:reader];
                                })];
        self.rows = rows;
        [self render];
      }];
}
@end
static void AGOpenChild(AGChat *parent, NSDictionary *node) {
  AGChildReader *r = [AGChildReader new];
  r.parent = parent;
  r.node = node;
  r.title = AGString(node[@"title"]);
  [parent.navigationController pushViewController:r animated:YES];
}
