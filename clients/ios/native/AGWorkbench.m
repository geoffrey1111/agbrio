@interface AGHome : AGList <UISearchResultsUpdating>
@property NSString *kind;
@property NSArray *watches;
@property NSArray *bridges;
@property UISearchController *search;
@property UISegmentedControl *filter;
- (void)buildRows;
@end
@implementation AGHome
- (void)resume {
  if (!AGSameOrigin(self.boundOrigin, AGAPI.shared.origin)) {
    self.watches = nil;
    self.bridges = nil;
  }
  [super resume];
}
- (void)viewDidLoad {
  [super viewDidLoad];
  if ([self.kind isEqual:@"conversations"]) {
    self.search =
        [[UISearchController alloc] initWithSearchResultsController:nil];
    self.search.searchResultsUpdater = self;
    self.search.obscuresBackgroundDuringPresentation = NO;
    self.search.searchBar.placeholder = AGT(@"搜索对话、子对话或项目");
    self.navigationItem.searchController = self.search;
    self.definesPresentationContext = YES;
    self.navigationItem.rightBarButtonItem = [[UIBarButtonItem alloc]
        initWithBarButtonSystemItem:UIBarButtonSystemItemAdd
                             target:self
                             action:@selector(create)];
    self.filter = [[UISegmentedControl alloc]
        initWithItems:@[ AGT(@"全部"), AGT(@"执行中"), @"Bridge" ]];
    self.filter.selectedSegmentIndex = 0;
    [self.filter addTarget:self
                    action:@selector(buildRows)
          forControlEvents:UIControlEventValueChanged];
    self.filter.frame =
        CGRectMake(16, 8, self.tableView.bounds.size.width - 32, 36);
    self.filter.autoresizingMask = UIViewAutoresizingFlexibleWidth;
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
- (void)updateSearchResultsForSearchController:
    (UISearchController *)controller {
  [self buildRows];
}
- (void)reload {
  if (self.loading)
    return;
  self.loading = YES;
  [AGAPI.shared request:@"/codex-watches"
                   body:nil
             completion:^(id x, NSError *e) {
               self.loading = NO;
               if (e) {
                 self.statusText = AGT(@"暂时无法更新，保留上次列表。");
                 [self render];
                 return;
               }
               self.watches = AGArray(x);
               self.statusText = nil;
               [self buildRows];
             }];
  if ([self.kind isEqual:@"conversations"])
    [AGAPI.shared request:@"/workstreams"
                     body:nil
               completion:^(id x, NSError *e) {
                 if (!e) {
                   self.bridges = AGArray(x);
                   [self buildRows];
                 }
               }];
}
- (void)buildRows {
  NSMutableArray *rows = [NSMutableArray array];
  BOOL inbox = [self.kind isEqual:@"inbox"];
  if (!inbox)
    [rows addObject:AGRow(AGT(@"管理区"), AGT(@"负责人、成员和汇报设置"), ^{
            AGOpenZones(self);
          })];
  NSString *query = self.search.searchBar.text.lowercaseString ?: @"";
  for (NSDictionary *watch in self.watches) {
    NSDictionary *s = AGDict(watch[@"snapshot"]);
    NSString *label = AGString(watch[@"label"]),
             *summary = AGString(s[@"text"]);
    BOOL attention =
        [@[ @"ACTION_REQUIRED", @"FAILED", @"UNKNOWN", @"INCOMPLETE" ]
            containsObject:AGString(s[@"state"])];
    if (inbox && !attention)
      continue;
    if (!inbox && self.filter.selectedSegmentIndex == 2)
      continue;
    if (!inbox && self.filter.selectedSegmentIndex == 1 &&
        ![AGString(s[@"state"]) isEqual:@"RUNNING"])
      continue;
    if (query.length &&
        ![[NSString
              stringWithFormat:@"%@ %@ %@", label, AGString(watch[@"cwd"]),
                               summary].lowercaseString containsString:query])
      continue;
    if ([watch[@"removedAt"] longLongValue])
      continue;
    NSDictionary *runtime = AGDict(watch[@"runtime"]);
    NSString *detail =
        [NSString stringWithFormat:@"%@ · %@\n%@", AGState(s[@"state"]),
                                   AGString(runtime[@"modelLabel"]), summary];
    [rows addObject:AGRow(label, detail, ^{
            AGOpenChat(self, watch);
          })];
  }
  if (!inbox && self.filter.selectedSegmentIndex != 1)
    for (NSDictionary *bridge in self.bridges) {
      NSString *name = AGString(bridge[@"name"]);
      if (query.length && ![name.lowercaseString containsString:query])
        continue;
      if ([bridge[@"trashedAt"] longLongValue])
        continue;
      [rows addObject:AGRow(name,
                            [@"Bridge · "
                                stringByAppendingString:
                                    AGString(bridge[@"bindingSummary"])],
                            ^{
                              AGOpenBridge(self, bridge);
                            })];
    }
  if (inbox && !rows.count)
    self.statusText = AGT(@"当前没有需要你处理的对话。");
  self.rows = rows;
  [self render];
  if (!inbox) {
    UIView *header = [[UIView alloc]
        initWithFrame:CGRectMake(0, 0, self.tableView.bounds.size.width, 52)];
    [header addSubview:self.filter];
    self.tableView.tableHeaderView = header;
  }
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
          if ([p[@"available"] boolValue])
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
@end
@implementation AGBoards
- (void)reload {
  if (self.loading)
    return;
  self.loading = YES;
  [AGAPI.shared
         request:@"/boards"
            body:nil
      completion:^(id x, NSError *e) {
        self.loading = NO;
        if (e) {
          self.statusText = e.localizedDescription;
          [self render];
          return;
        }
        NSMutableArray *rows = [NSMutableArray array];
        for (NSDictionary *b in AGArray(x))
          [rows
              addObject:AGRow(
                            AGString(b[@"title"]),
                            [b[@"available"] boolValue] ? AGT(@"打开看板")
                                                        : AGT(@"来源暂不可用"),
                            ^{
                              if ([AGString(b[@"kind"]) isEqual:@"REVIEW"]) {
                                AGBrowser *p = [AGBrowser new];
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
        [rows addObject:AGRow(AGT(@"角色与美术看板"),
                              AGT(@"原看板内容与批复记录"), ^{
                                [AGAPI.shared
                                       request:@"/character-board"
                                          body:nil
                                    completion:^(id value, NSError *error) {
                                      if (error) {
                                        AGAlert(self, AGT(@"看板暂不可读"),
                                                error.localizedDescription);
                                        return;
                                      }
                                      AGPublishedDocument *p =
                                          [AGPublishedDocument new];
                                      p.title = AGT(@"角色与美术看板");
                                      p.snapshot = AGDict(value);
                                      p.legacy = YES;
                                      p.hidesBottomBarWhenPushed = YES;
                                      [self push:p];
                                    }];
                              })];
        self.rows = rows;
        self.statusText =
            AGT(@"看板列表与导航为原生界面；发布的 HTML 内容保持原样。");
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
