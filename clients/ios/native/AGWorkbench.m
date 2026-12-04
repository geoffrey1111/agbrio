@interface AGHome : AGList <UISearchBarDelegate>
@property NSString *kind;
@property NSArray *watches;
@property NSArray *bridges;
@property UISearchBar *search;
@property UIView *directoryHeader;
@property UILabel *readStatus;
@property NSMutableSet *expanded;
@property BOOL quietExpanded;
@property NSDictionary *activity;
@property UISegmentedControl *filter;
@property BOOL watchReadFailed;
@property BOOL bridgeReadFailed;
@property BOOL activityReadFailed;
- (void)buildRows;
@end
@implementation AGHome
- (void)resume {
  if (!AGSameOrigin(self.boundOrigin, AGAPI.shared.origin)) {
    self.watches = nil;
    self.bridges = nil;
    self.activity = nil;
    self.watchReadFailed = self.bridgeReadFailed = self.activityReadFailed = NO;
  }
  [super resume];
}
- (instancetype)init {
  return [super initWithStyle:UITableViewStylePlain];
}
- (void)viewDidLoad {
  [super viewDidLoad];
  self.tableView.backgroundColor = AGSurface();
  self.tableView.separatorStyle = UITableViewCellSeparatorStyleNone;
  self.navigationItem.largeTitleDisplayMode =
      UINavigationItemLargeTitleDisplayModeNever;
  self.expanded =
      [NSMutableSet setWithArray:AGArray(AGPreference(@"expanded"))];
  if (![self.kind isEqual:@"conversations"])
    return;
  self.navigationItem.rightBarButtonItem = [[UIBarButtonItem alloc]
      initWithBarButtonSystemItem:UIBarButtonSystemItemAdd
                           target:self
                           action:@selector(create)];
  self.search = [UISearchBar new];
  self.search.delegate = (id)self;
  self.search.placeholder = AGT(@"搜索对话、子对话或项目");
  self.search.searchBarStyle = UISearchBarStyleMinimal;
  self.filter = [[UISegmentedControl alloc]
      initWithItems:@[ AGT(@"全部"), AGT(@"执行中"), @"Bridge" ]];
  self.filter.selectedSegmentIndex = 0;
  [self.filter addTarget:self
                  action:@selector(buildRows)
        forControlEvents:UIControlEventValueChanged];
  UIButton *management = [UIButton buttonWithType:UIButtonTypeSystem];
  UIButtonConfiguration *config =
      [UIButtonConfiguration tintedButtonConfiguration];
  config.title = AGT(@"管理区");
  config.image =
      [UIImage systemImageNamed:@"point.3.connected.trianglepath.dotted"];
  config.imagePadding = 10;
  config.contentInsets = NSDirectionalEdgeInsetsMake(12, 14, 12, 14);
  management.configuration = config;
  management.contentHorizontalAlignment =
      UIControlContentHorizontalAlignmentLeading;
  [management addTarget:self
                 action:@selector(openManagement)
       forControlEvents:UIControlEventTouchUpInside];
  self.readStatus = AGLabelView(UIFontTextStyleFootnote, 0);
  self.readStatus.textColor = UIColor.secondaryLabelColor;
  self.readStatus.hidden = YES;
  UIStackView *stack = [[UIStackView alloc] initWithArrangedSubviews:@[
    management, self.search, self.filter, self.readStatus
  ]];
  stack.axis = UILayoutConstraintAxisVertical;
  stack.spacing = 10;
  stack.translatesAutoresizingMaskIntoConstraints = NO;
  self.directoryHeader = [UIView new];
  self.preservesTableHeader = YES;
  [self.directoryHeader addSubview:stack];
  [NSLayoutConstraint activateConstraints:@[
    [stack.leadingAnchor
        constraintEqualToAnchor:self.directoryHeader.leadingAnchor
                       constant:18],
    [stack.trailingAnchor
        constraintEqualToAnchor:self.directoryHeader.trailingAnchor
                       constant:-18],
    [stack.topAnchor constraintEqualToAnchor:self.directoryHeader.topAnchor
                                    constant:12],
    [stack.bottomAnchor
        constraintEqualToAnchor:self.directoryHeader.bottomAnchor
                       constant:-12],
    [management.heightAnchor constraintGreaterThanOrEqualToConstant:44],
    [self.filter.heightAnchor constraintGreaterThanOrEqualToConstant:36]
  ]];
  self.tableView.tableHeaderView = self.directoryHeader;
}
- (void)openManagement {
  AGOpenZones(self);
}
- (void)searchBar:(UISearchBar *)bar textDidChange:(NSString *)text {
  [self buildRows];
}
- (void)viewDidLayoutSubviews {
  [super viewDidLayoutSubviews];
  if (!self.directoryHeader)
    return;
  CGFloat width = self.tableView.bounds.size.width;
  CGFloat height =
      [self.directoryHeader
            systemLayoutSizeFittingSize:CGSizeMake(width,
                                                   UILayoutFittingCompressedSize
                                                       .height)
          withHorizontalFittingPriority:UILayoutPriorityRequired
                verticalFittingPriority:UILayoutPriorityFittingSizeLevel]
          .height;
  if (width > 0 && (!CGSizeEqualToSize(self.directoryHeader.frame.size,
                                       CGSizeMake(width, height)))) {
    self.directoryHeader.frame = CGRectMake(0, 0, width, height);
    self.tableView.tableHeaderView = self.directoryHeader;
  }
}
- (void)render {
  [super render];
  if (self.directoryHeader) {
    self.readStatus.text = self.statusText;
    self.readStatus.hidden = !self.statusText.length;
    [self.view setNeedsLayout];
  }
}
- (void)create {
  UIAlertController *a = [UIAlertController
      alertControllerWithTitle:AGT(@"添加对话")
                       message:nil
                preferredStyle:UIAlertControllerStyleActionSheet];
  [a addAction:[UIAlertAction actionWithTitle:AGT(@"新建助手对话")
                                        style:UIAlertActionStyleDefault
                                      handler:^(id _) {
                                        AGOpenCreation(self);
                                      }]];
  [a addAction:
          [UIAlertAction
              actionWithTitle:AGT(@"连接已有对话")
                        style:UIAlertActionStyleDefault
                      handler:^(id _) {
                        [AGAPI.shared
                               request:@"/codex-watches"
                                  body:@{@"action" : @"THREADS"}
                            completion:^(id x, NSError *e) {
                              if (e) {
                                AGAlert(self, AGT(@"对话目录暂不可读"),
                                        e.localizedDescription);
                                return;
                              }
                              NSArray *items = AGArray(AGDict(x)[@"threads"]);
                              if (!items.count)
                                items = AGArray(x);
                              NSMutableArray *choices = [NSMutableArray array];
                              for (NSDictionary *t in items)
                                [choices
                                    addObject:AGOption(
                                                  AGString(t[@"id"]).length
                                                      ? t[@"id"]
                                                      : t[@"threadId"],
                                                  AGString(t[@"label"]).length
                                                      ? t[@"label"]
                                                      : AGString(
                                                            t[@"preview"]))];
                              AGChoose(
                                  self, AGT(@"选择原对话"), choices, @[], NO,
                                  ^(NSArray *v) {
                                    if (v.count)
                                      [self mutate:@"/codex-watches"
                                                body:@{
                                                  @"action" : @"ENABLE",
                                                  @"threadId" : v.firstObject
                                                }
                                          completion:nil];
                                  });
                            }];
                      }]];
  [a addAction:[UIAlertAction
                   actionWithTitle:AGT(@"新建 Bridge")
                             style:UIAlertActionStyleDefault
                           handler:^(id _) {
                             AGPrompt(self, AGT(@"Bridge 名称"), @"", NO,
                                      ^(NSString *name) {
                                        if (name.length)
                                          [self mutate:@"/bridges"
                                                    body:@{@"name" : name}
                                              completion:nil];
                                      });
                           }]];
  [a addAction:[UIAlertAction actionWithTitle:AGT(@"取消")
                                        style:UIAlertActionStyleCancel
                                      handler:nil]];
  a.popoverPresentationController.barButtonItem =
      self.navigationItem.rightBarButtonItem;
  [self presentViewController:a animated:YES completion:nil];
}
- (void)reload {
  if (self.loading)
    return;
  self.loading = YES;
  [AGAPI.shared request:@"/codex-watches"
                   body:nil
             completion:^(id x, NSError *e) {
               self.loading = NO;
               if (!e) {
                 self.watches = AGArray(x);
               }
               self.watchReadFailed = e != nil;
               [self buildRows];
             }];
  [AGAPI.shared
         request:@"/workstreams"
            body:nil
      completion:^(id x, NSError *e) {
        self.bridgeReadFailed = e != nil;
        if (e) {
          [self buildRows];
          return;
        }
        NSMutableArray *bridges = [NSMutableArray array];
        for (NSDictionary *raw in AGArray(x)) {
          NSMutableDictionary *bridge = [raw mutableCopy];
          bridge[@"lifecycle"] = AGInteger(raw[@"trashedAt"]) ? @"TRASHED"
                                 : [raw[@"status"] isEqual:@"ARCHIVED"]
                                     ? @"ARCHIVED"
                                     : @"ACTIVE";
          if ([bridge[@"lifecycle"] isEqual:@"ACTIVE"])
            [bridges addObject:bridge];
        }
        self.bridges = bridges;
        [self buildRows];
        // Read-only activity API, restricted to displayed active Bridge
        // identities.
        NSArray *ids = [bridges valueForKey:@"id"];
        if (!ids.count) {
          self.activityReadFailed = NO;
          [self buildRows];
          return;
        }
        [AGAPI.shared
               request:@"/bridge-activity"
                  body:@{@"workstreamIds" : ids}
            completion:^(id result, NSError *error) {
              self.activityReadFailed = error != nil;
              if (error) {
                [self buildRows];
                return;
              }
              NSMutableDictionary *activity = [NSMutableDictionary dictionary];
              for (NSDictionary *row in AGArray(result))
                activity[AGString(row[@"workstreamId"])] = @{
                  @"row" : row,
                  @"receivedAt" : @(NSDate.date.timeIntervalSince1970 * 1000)
                };
              self.activity = activity;
              [self buildRows];
            }];
      }];
}
- (void)openWatch:(NSDictionary *)watch child:(NSDictionary *)child {
  NSString *thread = AGString(watch[@"threadId"]);
  NSMutableArray *seen = [AGArray(AGPreference(@"seen")) mutableCopy];
  NSIndexSet *prior = [seen
      indexesOfObjectsPassingTest:^BOOL(id row, NSUInteger index, BOOL *stop) {
        return [AGArray(row).firstObject isEqual:thread];
      }];
  [seen removeObjectsAtIndexes:prior];
  [seen addObject:@[
    thread,
    watch[@"lastMessageAt"] ?: @(NSDate.date.timeIntervalSince1970 * 1000)
  ]];
  if (seen.count > 512)
    [seen removeObjectsInRange:NSMakeRange(0, seen.count - 512)];
  AGSavePreference(@"seen", seen);
  // Mark-read is presentation only, never an answer or a delivery
  // acknowledgment.
  if (watch[@"unreadResult"] && !child)
    [AGAPI.shared
           request:@"/codex-watches"
              body:@{@"action" : @"MARK_THREAD_READ", @"threadId" : thread}
        completion:^(id x, NSError *e){
        }];
  NSMutableDictionary *original = [watch mutableCopy];
  if (child)
    original[@"nativeInitialChild"] = child;
  AGOpenChat(self, original);
}
- (void)appendConversation:(NSDictionary *)r to:(NSMutableArray *)rows {
  NSDictionary *watch = AGDict(r[@"watch"]), *bridge = AGDict(r[@"bridge"]);
  NSDictionary *row = AGRow(AGString(r[@"title"]), AGString(r[@"preview"]), ^{
    if (watch.count)
      [self openWatch:watch child:nil];
    else
      AGOpenBridge(self, bridge);
  });
  [rows addObject:AGVisualRow(row, r)];
  NSArray *children = AGArray(r[@"children"]);
  if (!children.count)
    return;
  NSString *key = r[@"key"];
  BOOL open = [self.expanded containsObject:key] || AGBool(r[@"childHit"]);
  [rows
      addObject:AGRow([NSString stringWithFormat:@"%@ %@", open ? @"⌄" : @"›",
                                                 r[@"treeSummary"]],
                      @"", ^{
                        if ([self.expanded containsObject:key])
                          [self.expanded removeObject:key];
                        else
                          [self.expanded addObject:key];
                        AGSavePreference(@"expanded", self.expanded.allObjects);
                        [self buildRows];
                      })];
  if (open)
    for (NSDictionary *child in children) {
      NSDictionary *node = AGDict(child[@"node"]),
                   *pi = AGDict(child[@"watch"]);
      [rows addObject:AGRow([@"    "
                                stringByAppendingString:AGString(
                                                            child[@"title"])],
                            AGString(child[@"label"]), ^{
                              if (pi.count)
                                [self openWatch:pi child:nil];
                              else
                                [self openWatch:watch child:node];
                            })];
    }
}
- (void)buildRows {
  BOOL failed =
      self.watchReadFailed || self.bridgeReadFailed || self.activityReadFailed;
  self.statusText = failed ? AGT(@"列表暂不可读取，请稍后刷新。") : nil;
  NSDictionary *input = @{
    @"watches" : self.watches ?: @[],
    @"bridges" : self.bridges ?: @[],
    @"activity" : self.activity ?: @{},
    @"now" : @(NSDate.date.timeIntervalSince1970 * 1000),
    @"filter" : @(self.filter.selectedSegmentIndex),
    @"query" : self.search.text ?: @"",
    @"seen" : AGPreference(@"seen") ?: @[],
    @"dismissed" : AGPreference(@"dismissed") ?: @[],
    @"avatars" : AGPreference(@"avatars") ?: @{},
    @"language" :
            [NSUserDefaults.standardUserDefaults stringForKey:@"AGUILanguage"]
        ?: @"zh-CN"
  };
  NSDictionary *view =
      AGDict(AGReduce(@"nativeDirectory", @[ input ]).firstObject);
  if (!view.count) {
    self.statusText = AGT(@"对话目录暂不可读，请下拉重新读取。");
    [self render];
    return;
  }
  AGSavePreference(@"avatars",
                   AGDict(AGReduce(@"avatarAssignments", @[]).firstObject));
  NSMutableArray *rows = [NSMutableArray array];
  BOOL inbox = [self.kind isEqual:@"inbox"];
  NSArray *todos = AGArray(view[@"todos"]);
  UINavigationController *inboxNav =
      self.tabBarController.viewControllers.count > 2
          ? self.tabBarController.viewControllers[2]
          : nil;
  BOOL directoryReady =
      self.watches && self.bridges && (!self.bridges.count || self.activity);
  if (directoryReady && !failed)
    inboxNav.tabBarItem.badgeValue =
        todos.count
            ? [NSString stringWithFormat:@"%lu", (unsigned long)todos.count]
            : nil;
  if (inbox) {
    NSString *group;
    for (NSDictionary *card in todos) {
      if (![group isEqual:card[@"group"]]) {
        group = card[@"group"];
        [rows addObject:AGSection(@{
                @"OWNER" : AGT(@"需要你处理"),
                @"ANSWER" : AGT(@"等你回答"),
                @"SEND" : AGT(@"待确认的发送"),
                @"FAILED" : AGT(@"执行失败")
              }[group]
                                      ?: group)];
      }
      NSString *detail = [@[
        AGString(card[@"text"]), AGString(card[@"detail"]),
        AGString(card[@"next"])
      ] componentsJoinedByString:@"\n"];
      NSMutableDictionary *visual = [card mutableCopy];
      visual[@"type"] = @"todo";
      if (card[@"dismissKey"])
        visual[@"dismissAction"] = [^{
          NSMutableArray *dismissed =
              [AGArray(AGPreference(@"dismissed")) mutableCopy];
          if (![dismissed containsObject:card[@"dismissKey"]])
            [dismissed addObject:card[@"dismissKey"]];
          AGSavePreference(@"dismissed", dismissed);
          [self buildRows];
        } copy];
      visual[@"avatar"] = card[@"avatarName"];
      visual[@"avatarKind"] = AGDict(card[@"avatar"])[@"kind"];
      visual[@"tone"] = @"wait";
      visual[@"state"] = card[@"action"];
      visual[@"preview"] = detail;
      [rows addObject:
                AGVisualRow(
                    AGRow(card[@"title"], detail,
                          ^{
                            if (AGString(card[@"bridgeId"]).length) {
                              for (NSDictionary *bridge in self.bridges)
                                if ([bridge[@"id"] isEqual:card[@"bridgeId"]])
                                  AGOpenBridge(self, bridge);
                            } else {
                              NSDictionary *node;
                              for (NSDictionary *n in AGArray(AGDict(AGDict(
                                       card[@"watch"])[@"taskTree"])[@"nodes"]))
                                if ([n[@"sessionId"] isEqual:card[@"childId"]])
                                  node = n;
                              [self openWatch:AGDict(card[@"watch"])
                                        child:node];
                            }
                          }),
                    visual)];
    }
    if (!todos.count && directoryReady && !failed)
      [rows addObject:
                AGRow(AGT(@"没有等你处理的事"),
                      AGT(@"有提问、待确认的发送或执行失败时，会出现在这里。"),
                      nil)];
    else if (!todos.count && !failed)
      [rows addObject:AGRow(AGT(@"正在读取待办…"), @"", nil)];
    [rows addObject:AGRow(AGT(@"看板审批"), @"", ^{
            self.tabBarController.selectedIndex = 1;
          })];
    [rows addObject:AGRow(AGT(@"通知记录"), @"", ^{
            AGOpenNotificationLog(self);
          })];
  } else {
    [self.filter setTitle:[NSString
                              stringWithFormat:AGT(@"执行中 %@"),
                                               AGInteger(view[@"runCount"])
                                                   ? AGString(view[@"runCount"])
                                                   : @""]
        forSegmentAtIndex:1];
    for (NSDictionary *r in AGArray(view[@"active"]))
      [self appendConversation:r to:rows];
    if (AGArray(view[@"rest"]).count)
      [rows addObject:AGSection(AGArray(view[@"active"]).count ? AGT(@"其他")
                                                               : AGT(@"最近"))];
    for (NSDictionary *r in AGArray(view[@"rest"]))
      [self appendConversation:r to:rows];
    NSArray *quiet = AGArray(view[@"quiet"]);
    if (quiet.count) {
      [rows addObject:AGRow([NSString
                                stringWithFormat:AGT(@"较早的对话 · %lu"),
                                                 (unsigned long)quiet.count],
                            AGT(@"三天未更新的对话收在这里，仍会继续监听。"), ^{
                              self.quietExpanded = !self.quietExpanded;
                              [self buildRows];
                            })];
      if (self.quietExpanded)
        for (NSDictionary *r in quiet) {
          [self appendConversation:r to:rows];
          [rows addObject:AGRow(AGT(@"移回最近"), @"", ^{
                  [self mutate:@"/codex-watches"
                            body:@{
                              @"action" : @"SHOW",
                              @"threadId" : AGDict(r[@"watch"])[@"threadId"]
                            }
                      completion:nil];
                })];
        }
    }
    if (!rows.count && directoryReady && !failed)
      [rows addObject:AGRow(AGT(@"没有找到对话"),
                            AGT(@"尝试其他搜索，或点右上角添加对话。"), nil)];
  }
  self.rows = rows;
  [self render];
}
- (UITableViewCell *)tableView:(UITableView *)table
         cellForRowAtIndexPath:(NSIndexPath *)index {
  NSDictionary *row = self.rows[index.row], *visual = AGDict(row[@"visual"]);
  if ([visual[@"type"] isEqual:@"section"])
    return AGHeadingCell(table, row);
  if ([visual[@"type"] isEqual:@"todo"]) {
    AGTodoCell *cell =
        [table dequeueReusableCellWithIdentifier:@"todo"]
            ?: [[AGTodoCell alloc] initWithStyle:UITableViewCellStyleDefault
                                 reuseIdentifier:@"todo"];
    [cell apply:row];
    return cell;
  }
  if (visual[@"avatar"]) {
    AGConversationCell *cell =
        [table dequeueReusableCellWithIdentifier:@"conversation"]
            ?: [[AGConversationCell alloc]
                     initWithStyle:UITableViewCellStyleDefault
                   reuseIdentifier:@"conversation"];
    [cell apply:row];
    return cell;
  }
  UITableViewCell *cell = [super tableView:table cellForRowAtIndexPath:index];
  cell.backgroundColor = AGSurface();
  return cell;
}
- (UISwipeActionsConfiguration *)tableView:(UITableView *)table
    trailingSwipeActionsConfigurationForRowAtIndexPath:(NSIndexPath *)index {
  NSDictionary *v = AGDict(self.rows[index.row][@"visual"]),
               *watch = AGDict(v[@"watch"]), *bridge = AGDict(v[@"bridge"]);
  if (!watch.count && !bridge.count)
    return nil;
  UIContextualAction *remove = [UIContextualAction
      contextualActionWithStyle:UIContextualActionStyleDestructive
                          title:AGT(@"停止监听")
                        handler:^(UIContextualAction *a, UIView *view,
                                  void (^done)(BOOL)) {
                          if (watch.count)
                            [self mutate:@"/codex-watches"
                                body:@{
                                  @"action" : @"REMOVE",
                                  @"kind" : @"WATCH",
                                  @"id" : watch[@"threadId"],
                                  @"removed" : @YES
                                }
                                completion:^(id x, NSError *e) {
                                  done(!e);
                                  [self reload];
                                }];
                          else
                            [self
                                mutate:[NSString
                                           stringWithFormat:@"/workstreams/%@/"
                                                            @"lifecycle/trash",
                                                            AGEscape(
                                                                bridge[@"id"])]
                                body:@{}
                                completion:^(id x, NSError *e) {
                                  done(!e);
                                  [self reload];
                                }];
                        }];
  if (bridge.count)
    remove.title = AGT(@"移入回收站");
  UISwipeActionsConfiguration *configuration =
      [UISwipeActionsConfiguration configurationWithActions:@[ remove ]];
  configuration.performsFirstActionWithFullSwipe = NO;
  return configuration;
}
@end

@interface AGCreation : AGForm
@property NSDictionary *options;
@property NSString *creationID;
@property NSString *selectedProvider;
@end
@implementation AGCreation
- (void)viewDidLoad {
  NSDictionary *pending = AGDict([NSUserDefaults.standardUserDefaults
      dictionaryForKey:[AGAPI.shared scope:@"pending-creation"]]);
  self.creationID = AGValue(pending[@"requestId"]);
  if (pending.count)
    self.values = [AGDict(pending[@"values"]) mutableCopy];
  [super viewDidLoad];
  self.title = AGT(@"新建对话");
  self.submitTitle = AGT(@"创建");
  self.navigationItem.rightBarButtonItem.title = AGT(@"创建");
  self.statusText = AGT(@"默认沿用电脑端设置。AGY 未指定模型时使用 "
                        @"Orchestrator；也可明确选择普通 Neon High。");
  [AGAPI.shared
         request:@"/conversation-creation"
            body:@{@"action" : @"OPTIONS"}
      completion:^(id x, NSError *e) {
        if (e) {
          self.statusText = e.localizedDescription;
          [self render];
          return;
        }
        self.options = AGDict(x);
        NSMutableArray *providers = [NSMutableArray array];
        for (NSDictionary *p in AGArray(self.options[@"providers"]))
          if (AGBool(p[@"available"]))
            [providers addObject:AGOption(p[@"id"], p[@"label"])];
        NSMutableArray *dirs = [NSMutableArray array];
        for (NSString *p in AGArray(self.options[@"projects"]))
          [dirs addObject:AGOption(p, p)];
        self.fields = @[
          AGField(@"provider", AGT(@"助手"), @"choice", providers),
          AGField(@"directory", AGT(@"工作目录"), @"line", nil),
          AGField(@"model", AGT(@"模型"), @"choice", @[]),
          AGField(
              @"effort", AGT(@"思考强度"), @"choice",
              @[
                AGOption(@"", AGT(@"沿用默认")), AGOption(@"high", AGT(@"高")),
                AGOption(@"medium", AGT(@"中")), AGOption(@"low", AGT(@"低"))
              ]),
          AGField(@"text", AGT(@"初始任务"), @"text", nil)
        ];
        if (!self.values.count)
          self.values = [@{
            @"provider" : AGString(
                AGDict(AGArray(self.options[@"providers"]).firstObject)[@"id"]),
            @"directory" :
                AGString(AGArray(self.options[@"projects"]).firstObject),
            @"model" : @"",
            @"effort" : @"",
            @"text" : @""
          } mutableCopy];
        [self reload];
      }];
  __weak AGCreation *weak = self;
  self.submit = ^(NSDictionary *v, AGForm *form) {
    AGCreation *self = weak;
    if (!self.options || self.loading)
      return;
    if (!AGString(v[@"text"]).length || !AGString(v[@"directory"]).length) {
      AGAlert(form, AGT(@"还缺少内容"), AGT(@"请选择工作目录并填写初始任务。"));
      return;
    }
    if (self.creationID) {
      [AGAPI.shared
             request:@"/conversation-creation"
                body:@{@"action" : @"RECEIPT", @"requestId" : self.creationID}
          completion:^(id x, NSError *e) {
            [self showReceipt:x error:e];
          }];
      return;
    }
    self.creationID = AGID();
    [NSUserDefaults.standardUserDefaults
        setObject:@{@"requestId" : self.creationID, @"values" : v}
           forKey:[AGAPI.shared scope:@"pending-creation"]];
    NSMutableDictionary *input = [v mutableCopy];
    input[@"requestId"] = self.creationID;
    if (!AGString(input[@"model"]).length)
      input[@"model"] = NSNull.null;
    if (!AGString(input[@"effort"]).length)
      input[@"effort"] = NSNull.null;
    self.loading = YES;
    [AGAPI.shared request:@"/conversation-creation"
                     body:@{@"action" : @"CREATE", @"input" : input}
               completion:^(id x, NSError *e) {
                 self.loading = NO;
                 [self showReceipt:x error:e];
               }];
  };
}
- (void)reload {
  if (self.options) {
    NSString *provider = AGString(self.values[@"provider"]);
    if (self.selectedProvider && ![provider isEqual:self.selectedProvider])
      self.values[@"model"] = @"";
    self.selectedProvider = provider;
    NSMutableArray *models = [NSMutableArray
        arrayWithObject:AGOption(@"", AGT(@"沿用该助手默认模型"))];
    NSArray *catalog = @[];
    for (NSDictionary *p in AGArray(self.options[@"providers"]))
      if ([AGString(p[@"id"]) isEqual:provider])
        catalog = AGArray(p[@"models"]);
    if (!catalog.count && [provider isEqual:@"CODEX"])
      catalog = AGArray(self.options[@"models"]);
    for (NSDictionary *m in catalog)
      [models addObject:AGOption(AGString(m[@"model"]),
                                 AGString(m[@"displayName"]).length
                                     ? m[@"displayName"]
                                     : m[@"model"])];
    NSMutableArray *fields = [self.fields mutableCopy];
    if (fields.count > 2)
      fields[2] = AGField(@"model", AGT(@"模型"), @"choice", models);
    if (fields.count > 3)
      fields[3] =
          AGField(@"effort", AGT(@"思考强度"), @"choice",
                  AGModelEfforts(catalog, AGString(self.values[@"model"])));
    self.fields = fields;
  }
  [super reload];
}
- (void)showReceipt:(id)x error:(NSError *)e {
  if (e) {
    self.statusText =
        AGT(@"创建结果尚未确认。再次点创建只查询原回执，不会再创建一次。");
    [self render];
    return;
  }
  NSDictionary *r = AGDict(x), *result = AGDict(r[@"result"]);
  NSDictionary *watch = AGDict(result[@"watch"]);
  if (AGString(watch[@"threadId"]).length) {
    [NSUserDefaults.standardUserDefaults
        removeObjectForKey:[AGAPI.shared scope:@"pending-creation"]];
    UINavigationController *nav = self.navigationController;
    [nav popViewControllerAnimated:NO];
    AGOpenChat(nav.topViewController, watch);
  } else {
    if ([AGString(r[@"status"]) isEqual:@"FAILED"]) {
      [NSUserDefaults.standardUserDefaults
          removeObjectForKey:[AGAPI.shared scope:@"pending-creation"]];
      self.creationID = nil;
    }
    self.statusText = [NSString stringWithFormat:AGT(@"创建状态：%@。%@"),
                                                 AGState(r[@"status"]),
                                                 AGString(result[@"error"])];
    [self render];
  }
}
@end
static void AGOpenCreation(UIViewController *vc) {
  AGCreation *c = [AGCreation new];
  c.values = [NSMutableDictionary dictionary];
  c.fields = @[];
  [vc.navigationController pushViewController:c animated:YES];
}

@interface AGBoards : AGList
@property BOOL managementMode;
@property UIViewController *legacyPage;
@property NSURL *legacyOrigin;
@end
@implementation AGBoards
- (void)removeBoard:(NSDictionary *)board {
  AGConfirm(self, AGT(@"取消接入"),
            AGT(@"只取消 Agbrio 接入，不删除电脑上的文件。"), ^{
              if (self.loading ||
                  !AGSameOrigin(self.boundOrigin, AGAPI.shared.origin))
                return;
              self.loading = YES;
              [AGAPI.shared
                     request:[@"/boards/"
                                 stringByAppendingString:AGEscape(board[@"id"])]
                      method:@"DELETE"
                        body:nil
                  completion:^(id value, NSError *error) {
                    self.loading = NO;
                    if (error)
                      AGAlert(self, AGT(@"操作结果需要核对"),
                              AGT(@"不会自动重试。请刷新看板列表核对原接入。"));
                    [self reload];
                  }];
            });
}
- (void)openLegacyBoard {
  if (self.legacyPage && AGSameOrigin(self.legacyOrigin, AGAPI.shared.origin)) {
    [self push:self.legacyPage];
    return;
  }
  self.legacyPage = nil;
  self.legacyOrigin = AGAPI.shared.origin;
  [AGAPI.shared
         request:@"/board-source"
            body:nil
      completion:^(id source, NSError *error) {
        if (error) {
          AGAlert(self, AGT(@"看板暂不可读"), error.localizedDescription);
          return;
        }
        if ([AGString(AGDict(source)[@"kind"]) isEqual:@"URL"]) {
          NSURLComponents *url = [NSURLComponents
              componentsWithString:AGString(AGDict(source)[@"url"])];
          if (![url.scheme isEqual:@"https"] || !url.host.length ||
              url.user.length || url.password.length) {
            AGAlert(self, AGT(@"看板暂不可读"), AGT(@"来源暂不可用"));
            return;
          }
          AGBrowser *page = [AGBrowser new];
          page.documentMode = YES;
          page.title = AGT(@"角色与美术看板");
          page.initialURL = url.URL;
          page.hidesBottomBarWhenPushed = YES;
          self.legacyPage = page;
          [self push:page];
          return;
        }
        [AGAPI.shared
               request:@"/character-board"
                  body:nil
            completion:^(id value, NSError *error) {
              if (error) {
                AGAlert(self, AGT(@"看板暂不可读"), error.localizedDescription);
                return;
              }
              AGPublishedDocument *p = [AGPublishedDocument new];
              p.title = AGT(@"角色与美术看板");
              p.snapshot = AGDict(value);
              p.legacy = YES;
              p.hidesBottomBarWhenPushed = YES;
              self.legacyPage = p;
              [self push:p];
            }];
      }];
}
- (void)reload {
  if (self.loading)
    return;
  self.loading = YES;
  [AGAPI.shared
         request:@"/boards"
            body:nil
      completion:^(id x, NSError *e) {
        self.loading = NO;
        NSMutableArray *rows = [NSMutableArray array];
        for (NSDictionary *b in AGArray(x)) {
          [rows
              addObject:AGRow(
                            AGString(b[@"title"]),
                            AGBool(b[@"available"]) ? AGT(@"打开看板")
                                                    : AGT(@"来源暂不可用"),
                            ^{
                              if ([AGString(b[@"kind"]) isEqual:@"REVIEW"]) {
                                AGBrowser *p = [AGBrowser new];
                                p.documentMode = YES;
                                p.title = AGString(b[@"title"]);
                                p.initialURL =
                                    [NSURL
                                        URLWithString:
                                            [NSString
                                                stringWithFormat:
                                                    @"/v1/mobile/review-boards/"
                                                    @"%@/frame/",
                                                    AGEscape(b[@"id"])]
                                        relativeToURL:AGAPI.shared.origin]
                                        .absoluteURL;
                                p.hidesBottomBarWhenPushed = YES;
                                [self push:p];
                              } else
                                [AGAPI.shared
                                       request:[@"/boards/"
                                                   stringByAppendingString:
                                                       AGEscape(b[@"id"])]
                                          body:nil
                                    completion:^(id snapshot, NSError *err) {
                                      if (err) {
                                        AGAlert(self, AGT(@"看板暂不可读"),
                                                err.localizedDescription);
                                        return;
                                      }
                                      AGPublishedDocument *p =
                                          [AGPublishedDocument new];
                                      p.title = AGString(b[@"title"]);
                                      p.snapshot = AGDict(snapshot);
                                      p.boardID = AGString(b[@"id"]);
                                      p.hidesBottomBarWhenPushed = YES;
                                      [self push:p];
                                    }];
                            })];
          if (self.managementMode)
            [rows addObject:AGRow(AGT(@"取消接入"), AGString(b[@"title"]), ^{
                    [self removeBoard:b];
                  })];
        }
        [rows addObject:AGRow(AGT(@"角色与美术看板"),
                              AGT(@"原看板内容与批复记录"), ^{
                                [self openLegacyBoard];
                              })];
        self.rows = rows;
        self.statusText =
            e ? AGT(@"看板目录暂不可读取，请在电脑端检查看板来源后重试。")
              : AGT(@"看板列表与导航为原生界面；发布的 HTML 内容保持原样。");
        [self render];
      }];
}
@end

@interface AGBridge : AGList
@property NSDictionary *bridge;
@property NSDictionary *snapshot;
@end
@implementation AGBridge
- (NSString *)base {
  return [NSString stringWithFormat:@"/workstreams/%@",
                                    AGEscape(AGString(self.bridge[@"id"]))];
}
- (NSString *)endpoint {
  return [[self base] stringByAppendingString:@"/role-bridge"];
}
- (void)reload {
  if (self.loading)
    return;
  self.loading = YES;
  [AGAPI.shared
         request:[self endpoint]
            body:nil
      completion:^(id x, NSError *e) {
        self.loading = NO;
        if (e) {
          self.statusText = e.localizedDescription;
          [self render];
          return;
        }
        self.snapshot = AGDict(x);
        NSMutableArray *rows = [NSMutableArray array];
        NSDictionary *bindings = AGDict(self.snapshot[@"bindings"]);
        for (NSString *role in @[ @"decision", @"execution" ]) {
          NSDictionary *side = AGDict(bindings[role]),
                       *endpoint = AGDict(side[@"endpoint"]);
          NSString *label = AGString(endpoint[@"label"]);
          NSString *thread = AGString(endpoint[@"externalId"]);
          if ([AGString(endpoint[@"provider"]) isEqual:@"CLAUDE_CODE"] &&
              ![thread hasPrefix:@"claude_code:"])
            thread = [@"claude_code:" stringByAppendingString:thread];
          [rows
              addObject:AGRow([role isEqual:@"decision"] ? AGT(@"控制端")
                                                         : AGT(@"执行端"),
                              label.length ? label : AGT(@"尚未绑定"), ^{
                                if (thread.length) {
                                  NSString *path =
                                      [thread hasPrefix:@"claude_code:"]
                                          ? @"/claude-code/chat/"
                                          : @"/codex-watches/chat/";
                                  [AGAPI.shared
                                         request:[path stringByAppendingString:
                                                           AGEscape(thread)]
                                            body:nil
                                      completion:^(id v, NSError *err) {
                                        if (err)
                                          AGAlert(self, AGT(@"对话暂不可读"),
                                                  err.localizedDescription);
                                        else
                                          AGOpenChat(self, AGDict(AGDict(
                                                               v)[@"watch"]));
                                      }];
                                } else
                                  [self bindings];
                              })];
        }
        for (NSDictionary *reply in AGArray(self.snapshot[@"replies"]))
          [rows addObject:AGRow(AGT(@"原对话回复"), AGString(reply[@"text"]), ^{
                  [self reviewReply:reply];
                })];
        for (NSDictionary *h in AGArray(self.snapshot[@"handoffs"]))
          [rows addObject:AGRow([AGT(@"转交 · ")
                                    stringByAppendingString:AGState(
                                                                h[@"status"])],
                                AGString(h[@"approvedText"]), ^{
                                  [self handoff:h];
                                })];
        [rows addObject:AGRow(AGT(@"绑定控制端与执行端"),
                              AGT(@"使用当前绑定版本核对后保存。"), ^{
                                [self bindings];
                              })];
        [rows addObject:AGRow(AGT(@"同步原对话状态"),
                              AGT(@"只读取已绑定的原对话。"), ^{
                                [self mutate:[self endpoint]
                                          body:@{@"action" : @"SYNC"}
                                    completion:nil];
                              })];
        [rows addObject:AGRow(AGT(@"Bridge 设置"),
                              AGT(@"名称、置顶、归档与回收站"), ^{
                                [self lifecycle];
                              })];
        self.rows = rows;
        [self render];
      }];
}
- (void)bindings {
  NSMutableArray *fields = [NSMutableArray array];
  NSMutableDictionary *values = [NSMutableDictionary dictionary];
  for (NSString *role in @[ @"decision", @"execution" ]) {
    NSDictionary *side = AGDict(AGDict(self.snapshot[@"bindings"])[role]),
                 *e = AGDict(side[@"endpoint"]);
    for (NSString *key in @[ @"provider", @"externalId", @"label", @"cwd" ]) {
      NSString *k = [role stringByAppendingFormat:@".%@", key];
      [fields addObject:AGField(k,[NSString stringWithFormat:@"%@ · %@",[role isEqual:@"decision"]?AGT(@"控制端"):AGT(@"执行端"),@{@"provider":AGT(@"助手"),@"externalId":AGT(@"原对话 ID"),@"label":AGT(@"名称"),@"cwd":AGT(@"工作目录")}[key]],@"line",[key isEqual:@"provider"]?@[AGOption(@"CODEX",@"Codex"),AGOption(@"CLAUDE_CODE",@"Claude Code")]:nil)];
      values[k] = AGString([key isEqual:@"cwd"] ? side[key] : e[key]);
    }
  }
  [self push:AGMakeForm(
                 AGT(@"绑定原对话"), fields, values,
                 ^(NSDictionary *v, AGForm *form) {
                   NSMutableDictionary *body = [@{
                     @"action" : @"BIND",
                     @"revision" : AGDict(
                         self.snapshot[@"bindings"])[@"bindingRevision"]
                         ?: @0
                   } mutableCopy];
                   for (NSString *role in @[ @"decision", @"execution" ]) {
                     NSMutableDictionary *s = [NSMutableDictionary dictionary];
                     for (NSString *key in
                          @[ @"provider", @"externalId", @"label", @"cwd" ])
                       s[key] =
                           v[[role stringByAppendingFormat:@".%@", key]] ?: @"";
                     body[role] = s;
                   }
                   [form mutate:self.endpoint
                             body:body
                       completion:^(id x, NSError *e) {
                         if (!e)
                           [self.navigationController popToViewController:self
                                                                 animated:YES];
                       }];
                 })];
}
- (void)reviewReply:(NSDictionary *)reply {
  AGReader *r = [AGReader new];
  r.title = AGT(@"回复原文");
  r.content = AGString(reply[@"text"]);
  [self push:r];
  UIAlertController *a = [UIAlertController
      alertControllerWithTitle:AGT(@"回复操作")
                       message:nil
                preferredStyle:UIAlertControllerStyleActionSheet];
  [a addAction:[UIAlertAction actionWithTitle:AGT(@"阅读")
                                        style:UIAlertActionStyleCancel
                                      handler:nil]];
  [a addAction:[UIAlertAction
                   actionWithTitle:AGT(@"编辑后准备转交")
                             style:UIAlertActionStyleDefault
                           handler:^(id _) {
                             NSString *role = @"";
                             NSDictionary *b =
                                 AGDict(self.snapshot[@"bindings"]);
                             if ([AGString(AGDict(AGDict(
                                     b[@"decision"])[@"endpoint"])[@"id"])
                                     isEqual:AGString(reply[@"endpointId"])])
                               role = @"DECISION";
                             else
                               role = @"EXECUTION";
                             AGForm *f = AGMakeForm(
                                 AGT(@"准备转交"),
                                 @[ AGField(@"text", AGT(@"转交内容"), @"text",
                                            nil) ],
                                 @{@"text" : AGString(reply[@"text"])},
                                 ^(NSDictionary *v, AGForm *form) {
                                   [form mutate:self.endpoint
                                             body:@{
                                               @"action" : @"PREPARE",
                                               @"role" : role,
                                               @"observationId" : reply[@"id"],
                                               @"text" : v[@"text"],
                                               @"attachmentIds" :
                                                   AGArray(v[@"attachmentIds"])
                                             }
                                       completion:^(id x, NSError *e) {
                                         if (!e) {
                                           [self.navigationController
                                               popToViewController:self
                                                          animated:NO];
                                           [self handoff:AGDict(x)];
                                         }
                                       }];
                                 });
                             [self push:f];
                             [AGAPI.shared
                                    request:self.endpoint
                                       body:@{
                                         @"action" : @"ATTACHMENTS",
                                         @"role" : role,
                                         @"observationId" : reply[@"id"]
                                       }
                                 completion:^(id value, NSError *error) {
                                   if (error)
                                     return;
                                   NSMutableArray *choices =
                                       [NSMutableArray array];
                                   for (NSDictionary *file in AGArray(value))
                                     [choices
                                         addObject:AGOption(
                                                       file[@"id"],
                                                       AGString(
                                                           file[@"filename"]))];
                                   if (choices.count) {
                                     f.fields = [f.fields
                                         arrayByAddingObject:
                                             AGField(@"attachmentIds",
                                                     AGT(@"一并转交的附件"),
                                                     @"multi", choices)];
                                     f.values[@"attachmentIds"] = @[];
                                     [f reload];
                                   }
                                 }];
                           }]];
  a.popoverPresentationController.sourceView = r.view;
  [r presentViewController:a animated:YES completion:nil];
}
- (void)handoff:(NSDictionary *)h {
  AGList *p = [AGList new];
  p.interval = 0;
  p.title = AGT(@"核对转交");
  NSMutableArray *rows = [NSMutableArray
      arrayWithObject:AGRow(AGT(@"转交原文"), AGString(h[@"approvedText"]), ^{
        AGReader *r = [AGReader new];
        r.content = AGString(h[@"approvedText"]);
        r.title = AGT(@"转交原文");
        [p push:r];
      })];
  NSString *status = AGString(h[@"status"]);
  if ([@[ @"READY", @"APPROVED" ] containsObject:status])
    [rows addObject:AGRow(AGT(@"编辑转交内容"), AGT(@"修改后重新核对批准。"), ^{
            AGForm *f = AGMakeForm(
                AGT(@"编辑转交"),
                @[ AGField(@"text", AGT(@"转交内容"), @"text", nil) ],
                @{@"text" : AGString(h[@"approvedText"])},
                ^(NSDictionary *values, AGForm *form) {
                  [form mutate:self.endpoint
                            body:@{
                              @"action" : @"EDIT",
                              @"handoffId" : h[@"id"],
                              @"expectedHash" : h[@"approvedHash"],
                              @"text" : values[@"text"]
                            }
                      completion:^(id x, NSError *e) {
                        if (!e) {
                          [self.navigationController popToViewController:self
                                                                animated:NO];
                          [self handoff:AGDict(x)];
                        }
                      }];
                });
            [p push:f];
          })];
  if ([status isEqual:@"READY"])
    [rows addObject:AGRow(AGT(@"批准这份内容"),
                          AGT(@"绑定原内容哈希，尚不发送。"), ^{
                            [p mutate:self.endpoint
                                      body:@{
                                        @"action" : @"APPROVE",
                                        @"handoffId" : h[@"id"],
                                        @"expectedHash" : h[@"approvedHash"]
                                      }
                                completion:^(id x, NSError *e) {
                                  if (!e) {
                                    [self.navigationController
                                        popToViewController:self
                                                   animated:NO];
                                    [self handoff:AGDict(x)];
                                  }
                                }];
                          })];
  if ([status isEqual:@"APPROVED"])
    [rows addObject:AGRow(AGT(@"发送一次"),
                          AGT(@"发到已绑定的原对话；未确认时不重发。"), ^{
                            AGConfirm(p, AGT(@"发送这次转交？"),
                                      AGString(h[@"approvedText"]), ^{
                                        [p mutate:self.endpoint
                                                  body:@{
                                                    @"action" : @"SEND",
                                                    @"handoffId" : h[@"id"]
                                                  }
                                            completion:^(id x, NSError *e) {
                                              if (!e)
                                                [self.navigationController
                                                    popToViewController:self
                                                               animated:YES];
                                            }];
                                      });
                          })];
  p.rows = rows;
  p.statusText = AGState(status);
  [self push:p];
}
- (void)lifecycle {
  AGList *p = [AGList new];
  p.title = AGT(@"Bridge 设置");
  p.interval = 0;
  p.rows = @[
    AGRow(AGT(@"重命名"), self.title,
          ^{
            AGPrompt(p, AGT(@"Bridge 名称"), self.title, NO, ^(NSString *name) {
              [p mutate:[NSString stringWithFormat:@"/bridges/%@/rename",
                                                   AGEscape(self.bridge[@"id"])]
                        body:@{@"name" : name}
                  completion:nil];
            });
          }),
    AGRow(AGT(@"置顶"), AGT(@"让它显示在列表前方。"),
          ^{
            [p mutate:[self.base stringByAppendingString:@"/lifecycle/pin"]
                      body:@{
                        @"pinned" : @YES
                      }
                completion:nil];
          }),
    AGRow(AGT(@"归档"), AGT(@"保留对话与原记录。"),
          ^{
            [p mutate:[self.base stringByAppendingString:@"/lifecycle/archive"]
                      body:@{}
                completion:nil];
          }),
    AGRow(AGT(@"移入回收站"), AGT(@"不删除原生对话。"),
          ^{
            AGConfirm(p, AGT(@"移入回收站？"), self.title, ^{
              [p mutate:[self.base stringByAppendingString:@"/lifecycle/trash"]
                        body:@{}
                  completion:nil];
            });
          })
  ];
  [self push:p];
}
@end
static void AGOpenBridge(UIViewController *vc, NSDictionary *bridge) {
  AGBridge *p = [AGBridge new];
  p.bridge = bridge;
  p.title = AGString(bridge[@"name"]);
  [vc.navigationController pushViewController:p animated:YES];
}
