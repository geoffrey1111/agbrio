@interface AGZones : AGList
@property NSDictionary *snapshot;
@property UISegmentedControl *zoneTabs;
@property UISegmentedControl *zoneMode;
@property NSInteger zoneIndex;
@property BOOL showsMap;
@end
@implementation AGZones
- (void)viewDidLoad {
  [super viewDidLoad];
  self.title = AGT(@"管理区");
  self.navigationItem.rightBarButtonItem = [[UIBarButtonItem alloc]
      initWithBarButtonSystemItem:UIBarButtonSystemItemAdd
                           target:self
                           action:@selector(createZone)];
}
- (void)reload {
  if (self.loading)
    return;
  self.loading = YES;
  [AGAPI.shared request:@"/management-zones"
                   body:nil
             completion:^(id x, NSError *e) {
               self.loading = NO;
               if (e) {
                 self.statusText = e.localizedDescription;
                 [self render];
                 return;
               }
               self.snapshot = AGDict(x);
               [self buildZones];
             }];
}
- (void)buildZones {
  NSArray *zones = AGArray(self.snapshot[@"zones"]);
  NSMutableArray *rows = [NSMutableArray array];
  if (!zones.count) {
    self.statusText = AGT(@"还没有管理区。点右上角创建。");
    self.rows = @[];
    [self render];
    return;
  }
  self.zoneIndex = MIN(MAX(0, self.zoneIndex), (NSInteger)zones.count - 1);
  self.zoneTabs =
      [[UISegmentedControl alloc] initWithItems:[zones valueForKey:@"name"]];
  self.zoneTabs.selectedSegmentIndex = self.zoneIndex;
  [self.zoneTabs addTarget:self
                    action:@selector(changeZone)
          forControlEvents:UIControlEventValueChanged];
  CGFloat width = MAX(100, self.tableView.bounds.size.width);
  UIScrollView *scroll =
      [[UIScrollView alloc] initWithFrame:CGRectMake(0, 0, width, 56)];
  scroll.autoresizingMask = UIViewAutoresizingFlexibleWidth;
  self.zoneTabs.frame =
      CGRectMake(16, 10, MAX(width - 32, zones.count * 110), 36);
  scroll.contentSize = CGSizeMake(self.zoneTabs.frame.size.width + 32, 56);
  [scroll addSubview:self.zoneTabs];
  UIView *header = [[UIView alloc] initWithFrame:CGRectMake(0, 0, width, 104)];
  [header addSubview:scroll];
  self.zoneMode = [[UISegmentedControl alloc]
      initWithItems:@[ AGT(@"列表"), AGT(@"关系图") ]];
  self.zoneMode.selectedSegmentIndex = self.showsMap ? 1 : 0;
  self.zoneMode.frame = CGRectMake(16, 60, width - 32, 34);
  self.zoneMode.autoresizingMask = UIViewAutoresizingFlexibleWidth;
  [self.zoneMode addTarget:self
                    action:@selector(changeZoneMode)
          forControlEvents:UIControlEventValueChanged];
  [header addSubview:self.zoneMode];
  NSDictionary *zone = zones[self.zoneIndex],
               *manager = AGDict(zone[@"manager"]);
  if (self.showsMap && manager.count) {
    NSMutableArray *nodes = [NSMutableArray array],
                   *actions = [NSMutableArray array],
                   *members = [NSMutableArray array];
    for (NSDictionary *m in AGArray(zone[@"members"]))
      if (AGDict(m[@"conversation"]).count)
        [members addObject:m[@"conversation"]];
    NSMutableDictionary *middle =
        [[self managedRow:manager role:AGT(@"负责人")][@"visual"] mutableCopy];
    middle[@"label"] = manager[@"label"];
    middle[@"x"] = @50;
    middle[@"y"] = @50;
    [nodes addObject:middle];
    [actions addObject:[^{
               AGOpenChat(self, manager);
             } copy]];
    for (NSDictionary *position in AGReduce(@"nativeConstellation",
                                            @[ members ])) {
      NSDictionary *member = AGDict(position[@"row"]);
      NSMutableDictionary *node =
          [[self managedRow:member role:AGT(@"成员")][@"visual"] mutableCopy];
      node[@"label"] = member[@"label"];
      node[@"x"] = position[@"x"];
      node[@"y"] = position[@"y"];
      [nodes addObject:node];
      [actions addObject:[^{
                 AGOpenChat(self, member);
               } copy]];
    }
    NSMutableDictionary *graph =
        [AGVisualRow(AGRow(@"", @"", nil),
                     @{@"type" : @"graph", @"nodes" : nodes}) mutableCopy];
    graph[@"graphActions"] = actions;
    [rows addObject:graph];
  }
  [rows addObject:AGSection(AGT(@"负责人"))];
  if (manager.count)
    [rows addObject:[self managedRow:manager role:AGT(@"负责人")]];
  else
    [rows addObject:AGRow(AGT(@"尚未任命负责人"), @"", ^{
            [self zone:zone];
          })];
  NSDictionary *delivery = AGDict(zone[@"notificationDelivery"]);
  if (AGInteger(delivery[@"pending"]) || AGInteger(delivery[@"unconfirmed"]))
    [rows addObject:AGRow(AGT(@"通知状态"),
                          [NSString
                              stringWithFormat:AGT(@"排队 %@ · 未确认 %@"),
                                               delivery[@"pending"] ?: @0,
                                               delivery[@"unconfirmed"] ?: @0],
                          nil)];
  [rows addObject:AGSection([NSString
                      stringWithFormat:AGT(@"成员 · %lu"),
                                       (unsigned long)AGArray(zone[@"members"])
                                           .count])];
  for (NSDictionary *member in AGArray(zone[@"members"])) {
    NSDictionary *conversation = AGDict(member[@"conversation"]);
    if (conversation.count)
      [rows addObject:[self managedRow:conversation role:AGT(@"执行对话")]];
  }
  [rows addObject:AGRow(AGT(@"管理区设置"),
                        AGT(@"任命、添加、转移、成员通知与汇报设置"), ^{
                          [self zone:zone];
                        })];
  [rows addObject:AGRow(AGT(@"自动巡检"), AGT(@"检查范围和唤醒负责人"), ^{
          AGOpenPatrol(self);
        })];
  NSDictionary *report = AGDict(zone[@"reporting"]);
  NSString *mode = AGString(report[@"mode"]);
  [rows addObject:AGRow(AGT(@"向上汇报"),
                        [mode isEqual:@"IMPORTANT"] ? AGT(@"只报要事")
                        : [mode isEqual:@"ALL"]     ? AGT(@"全部汇报")
                                                    : AGT(@"关闭"),
                        ^{
                          [self zone:zone];
                        })];
  self.rows = rows;
  self.statusText = nil;
  [self render];
  self.tableView.tableHeaderView = header;
}
- (void)changeZoneMode {
  self.showsMap = self.zoneMode.selectedSegmentIndex == 1;
  [self buildZones];
}
- (void)changeZone {
  self.zoneIndex = self.zoneTabs.selectedSegmentIndex;
  [self buildZones];
}
- (NSDictionary *)managedRow:(NSDictionary *)conversation
                        role:(NSString *)role {
  NSMutableDictionary *visual =
      [AGDict(AGReduce(@"nativeManaged", @[ conversation ]).firstObject)
          mutableCopy];
  BOOL stale = AGDouble(conversation[@"checkedAt"]) > 0 &&
               NSDate.date.timeIntervalSince1970 * 1000 -
                       AGDouble(conversation[@"checkedAt"]) >
                   90000;
  visual[@"state"] = !AGBool(conversation[@"available"]) ? AGT(@"暂时无法读取")
                     : stale && [visual[@"tone"] isEqual:@"run"]
                         ? AGT(@"执行状态待确认")
                         : AGState(conversation[@"state"]);
  if (stale)
    visual[@"tone"] = @"done";
  visual[@"preview"] = [NSString
      stringWithFormat:@"%@ · %@", role,
                       AGString(conversation[@"cwd"]).lastPathComponent];
  visual[@"source"] = AGProvider(conversation[@"threadId"]);
  visual[@"at"] = conversation[@"lastActivityAt"] ?: @0;
  return AGVisualRow(AGRow(AGString(conversation[@"label"]), @"",
                           ^{
                             AGOpenChat(self, conversation);
                           }),
                     visual);
}
- (NSArray *)candidates {
  NSMutableArray *choices = [NSMutableArray array];
  for (NSDictionary *c in AGArray(self.snapshot[@"candidates"]))
    [choices addObject:@{
      @"value" : c[@"threadId"],
      @"label" : AGString(c[@"label"]),
      @"detail" : AGString(c[@"cwd"])
    }];
  return choices;
}
- (void)change:(NSDictionary *)input page:(AGList *)page {
  NSMutableDictionary *body = [input mutableCopy];
  body[@"requestId"] = AGID();
  [page mutate:@"/management-zones"
            body:body
      completion:^(id x, NSError *e) {
        if (!e) {
          [self.navigationController popToViewController:self animated:YES];
          [self reload];
        }
      }];
}
- (void)createZone {
  AGPrompt(self, AGT(@"新管理区名称"), @"", NO, ^(NSString *name) {
    if (name.length)
      [self change:@{@"action" : @"CREATE", @"name" : name} page:self];
  });
}
- (void)zone:(NSDictionary *)zone {
  AGList *page = [AGList new];
  page.title = AGString(zone[@"name"]);
  page.interval = 0;
  NSMutableArray *rows = [NSMutableArray array];
  NSDictionary *manager = AGDict(zone[@"manager"]);
  if (manager.count)
    [rows addObject:AGRow(AGT(@"负责人"), AGString(manager[@"label"]), ^{
            AGOpenChat(page, manager);
          })];
  for (NSDictionary *m in AGArray(zone[@"members"]))
    [rows addObject:AGRow(AGString(AGDict(m[@"conversation"])[@"label"]),
                          AGState(AGDict(m[@"conversation"])[@"state"]), ^{
                            [self member:m zone:zone page:page];
                          })];
  [rows addObject:AGRow(AGT(@"任命或换任负责人"), AGT(@"保留原生对话身份。"), ^{
          AGChoose(page, AGT(@"选择负责人"), [self candidates], @[], NO,
                   ^(NSArray *s) {
                     if (s.count)
                       [self change:@{
                         @"action" : @"APPOINT",
                         @"zoneId" : zone[@"id"],
                         @"revision" : zone[@"revision"],
                         @"managerId" : s.firstObject
                       }
                               page:page];
                   });
        })];
  [rows
      addObject:AGRow(AGT(@"添加成员"), AGT(@"只选择现有对话。"), ^{
        AGChoose(
            page, AGT(@"选择成员"), [self candidates], @[], NO, ^(NSArray *s) {
              if (!s.count)
                return;
              for (NSDictionary *c in AGArray(self.snapshot[@"candidates"]))
                if ([c[@"threadId"] isEqual:s.firstObject])
                  [self change:@{
                    @"action" : @"ADD",
                    @"zoneId" : zone[@"id"],
                    @"revision" : zone[@"revision"],
                    @"threadId" : s.firstObject,
                    @"generation" : c[@"generation"]
                  }
                          page:page];
            });
      })];
  [rows addObject:AGRow(AGT(@"汇报设置"), AGT(@"关闭、只报要事或全部汇报。"), ^{
          NSMutableArray *targets = [NSMutableArray array];
          for (NSDictionary *z in AGArray(self.snapshot[@"zones"]))
            if (![z[@"id"] isEqual:zone[@"id"]])
              [targets addObject:AGOption(z[@"id"], z[@"name"])];
          NSDictionary *r = AGDict(zone[@"reporting"]);
          AGForm *f = AGMakeForm(
              AGT(@"管理区汇报"),
              @[
                AGField(@"reportMode", AGT(@"汇报模式"), @"choice",
                        @[
                          AGOption(@"OFF", AGT(@"关闭")),
                          AGOption(@"IMPORTANT", AGT(@"只报要事")),
                          AGOption(@"ALL", AGT(@"全部"))
                        ]),
                AGField(@"reportTargetZoneId", AGT(@"接收管理区"), @"choice",
                        targets)
              ],
              @{
                @"reportMode" : r[@"mode"] ?: @"OFF",
                @"reportTargetZoneId" : AGValue(r[@"targetZoneId"]) ?: @""
              },
              ^(NSDictionary *v, AGForm *form) {
                NSMutableDictionary *body = [v mutableCopy];
                body[@"action"] = @"REPORTING";
                body[@"zoneId"] = zone[@"id"];
                body[@"revision"] = zone[@"revision"];
                [self change:body page:form];
              });
          [page push:f];
        })];
  [rows addObject:AGRow(AGT(@"重命名管理区"), @"", ^{
          AGPrompt(page, AGT(@"管理区名称"), zone[@"name"], NO,
                   ^(NSString *name) {
                     [self change:@{
                       @"action" : @"RENAME",
                       @"zoneId" : zone[@"id"],
                       @"revision" : zone[@"revision"],
                       @"name" : name
                     }
                             page:page];
                   });
        })];
  [rows addObject:AGRow(AGT(@"删除管理区"), AGT(@"不删除任何原生对话。"), ^{
          AGConfirm(page, AGT(@"删除管理区？"), zone[@"name"], ^{
            [self change:@{
              @"action" : @"DELETE",
              @"zoneId" : zone[@"id"],
              @"revision" : zone[@"revision"]
            }
                    page:page];
          });
        })];
  page.rows = rows;
  [self push:page];
}
- (void)member:(NSDictionary *)member
          zone:(NSDictionary *)zone
          page:(AGList *)parent {
  AGList *page = [AGList new];
  page.title = AGString(AGDict(member[@"conversation"])[@"label"]);
  page.interval = 0;
  page.rows = @[
    AGRow(AGT(@"打开原对话"), @"",
          ^{
            AGOpenChat(page, AGDict(member[@"conversation"]));
          }),
    AGRow(AGT(@"成员通知与自动继续"),
          AGT(@"默认关闭自动继续；正常交付后才可能续一次。"),
          ^{
            AGForm *f = AGMakeForm(
                AGT(@"成员通知"),
                @[
                  AGField(@"reportMode", AGT(@"通知模式"), @"choice",
                          @[
                            AGOption(@"OFF", AGT(@"关闭")),
                            AGOption(@"IMPORTANT", AGT(@"只报要事")),
                            AGOption(@"ALL", AGT(@"全部"))
                          ]),
                  AGField(@"autoContinue", AGT(@"交付后自动继续"), @"bool", nil)
                ],
                @{
                  @"reportMode" :
                          AGString(AGDict(AGArray(member[@"subscriptions"])
                                              .firstObject)[@"reportingMode"])
                              .length
                      ? AGDict(AGArray(member[@"subscriptions"])
                                   .firstObject)[@"reportingMode"]
                      : @"ALL",
                  @"autoContinue" : member[@"autoContinue"] ?: @NO
                },
                ^(NSDictionary *v, AGForm *form) {
                  NSMutableDictionary *body = [v mutableCopy];
                  [body addEntriesFromDictionary:@{
                    @"action" : @"MEMBER_REPORTING",
                    @"zoneId" : zone[@"id"],
                    @"revision" : zone[@"revision"],
                    @"threadId" : member[@"threadId"],
                    @"generation" : member[@"generation"]
                  }];
                  [self change:body page:form];
                });
            [page push:f];
          }),
    AGRow(AGT(@"转移到另一管理区"), AGT(@"同时核对两个管理区的版本。"),
          ^{
            NSMutableArray *choices = [NSMutableArray array];
            for (NSDictionary *z in AGArray(self.snapshot[@"zones"]))
              if (![z[@"id"] isEqual:zone[@"id"]])
                [choices addObject:AGOption(z[@"id"], z[@"name"])];
            AGChoose(
                page, AGT(@"选择目标管理区"), choices, @[], NO,
                ^(NSArray *selected) {
                  for (NSDictionary *target in AGArray(self.snapshot[@"zones"]))
                    if ([target[@"id"] isEqual:selected.firstObject])
                      [self change:@{
                        @"action" : @"MOVE",
                        @"zoneId" : target[@"id"],
                        @"revision" : target[@"revision"],
                        @"fromZoneId" : zone[@"id"],
                        @"fromRevision" : zone[@"revision"],
                        @"threadId" : member[@"threadId"],
                        @"generation" : member[@"generation"]
                      }
                              page:page];
                });
          }),
    AGRow(AGT(@"移出管理区"), AGT(@"保留原对话与未确认回执。"),
          ^{
            AGConfirm(page, AGT(@"移出成员？"), page.title, ^{
              [self change:@{
                @"action" : @"REMOVE",
                @"zoneId" : zone[@"id"],
                @"revision" : zone[@"revision"],
                @"threadId" : member[@"threadId"],
                @"generation" : member[@"generation"]
              }
                      page:page];
            });
          })
  ];
  [parent push:page];
}
@end
static void AGOpenZones(UIViewController *vc) {
  [vc.navigationController pushViewController:[AGZones new] animated:YES];
}

@interface AGPatrol : AGList
@property NSDictionary *snapshot;
@property NSDictionary *zones;
@end
@implementation AGPatrol
- (void)reload {
  if (self.loading)
    return;
  self.loading = YES;
  [AGAPI.shared request:@"/patrol"
                   body:nil
             completion:^(id x, NSError *e) {
               self.loading = NO;
               if (e) {
                 self.statusText = e.localizedDescription;
                 [self render];
                 return;
               }
               self.snapshot = AGDict(x);
               [AGAPI.shared request:@"/management-zones"
                                body:nil
                          completion:^(id z, NSError *err) {
                            if (!err)
                              self.zones = AGDict(z);
                            [self buildRows];
                          }];
             }];
}
- (void)buildRows {
  NSMutableArray *rows = [NSMutableArray array];
  [rows addObject:AGRow(AGT(@"自动巡检"),
                        AGState(self.snapshot[@"actualState"]), ^{
                          [self edit];
                        })];
  NSString *reason = AGString(self.snapshot[@"pauseReason"]);
  if (reason.length)
    [rows addObject:AGRow(AGT(@"暂停原因"), reason, nil)];
  for (NSDictionary *c in AGArray(self.snapshot[@"recentChecks"]))
    [rows addObject:AGRow(AGT(@"最近检查"), AGString(c[@"decision"]), nil)];
  for (NSDictionary *b in AGArray(self.snapshot[@"blockers"]))
    [rows addObject:AGRow(AGString(b[@"label"]), AGString(b[@"summary"]), ^{
            AGOpenChat(self, @{
              @"threadId" : b[@"threadId"],
              @"label" : AGString(b[@"label"])
            });
          })];
  for (NSDictionary *q in AGArray(self.snapshot[@"undeliveredQuestions"]))
    [rows addObject:AGRow(AGT(@"未送达给管理的提问"),
                          [NSString stringWithFormat:@"%@ · %@",
                                                     AGString(q[@"status"]),
                                                     AGString(q[@"summary"])],
                          nil)];
  self.rows = rows;
  self.statusText = AGT(@"巡检在电脑上执行，手机退出后仍生效。原在途或 UNKNOWN "
                        @"回执不会迁移或重发。");
  [self render];
}
- (void)edit {
  NSDictionary *config = AGDict(self.snapshot[@"config"]);
  NSMutableArray *zones = [NSMutableArray array],
                 *roots = [NSMutableArray array];
  for (NSDictionary *z in AGArray(self.zones[@"zones"])) {
    [zones addObject:AGOption(z[@"id"], z[@"name"])];
    NSString *provider = AGString(AGDict(z[@"manager"])[@"provider"]);
    if ([@[ @"CODEX", @"ANTIGRAVITY" ] containsObject:provider])
      [roots
          addObject:AGOption(
                        z[@"id"],
                        [NSString
                            stringWithFormat:@"%@ · %@", z[@"name"],
                                             AGString(AGDict(
                                                 z[@"manager"])[@"label"])])];
  }
  NSDictionary *values = @{
    @"enabled" : self.snapshot[@"enabled"] ?: @NO,
    @"zoneIds" : AGArray(config[@"zoneIds"]),
    @"rootZoneId" : AGString(config[@"rootZoneId"]),
    @"intervalMinutes" : config[@"intervalMinutes"] ?: @30,
    @"quietMinutes" : config[@"quietMinutes"] ?: @10,
    @"blockedAlertMinutes" : config[@"blockedAlertMinutes"] ?: @30
  };
  AGForm *form = AGMakeForm(
      AGT(@"巡检设置"),
      @[
        AGField(@"enabled", AGT(@"开启自动巡检"), @"bool", nil),
        AGField(@"zoneIds", AGT(@"巡检范围（最多 8 个）"), @"multi", zones),
        AGField(@"rootZoneId", AGT(@"唤醒哪个管理区的负责人"), @"choice",
                roots),
        AGField(@"intervalMinutes", AGT(@"检查间隔（分钟）"), @"number", nil),
        AGField(@"quietMinutes", AGT(@"安静时间（分钟）"), @"number", nil),
        AGField(@"blockedAlertMinutes", AGT(@"被挡多久后提醒（分钟）"),
                @"number", nil)
      ],
      values, ^(NSDictionary *v, AGForm *f) {
        BOOL enabled = AGBool(v[@"enabled"]);
        NSMutableDictionary *next = [v mutableCopy];
        [next removeObjectForKey:@"enabled"];
        NSMutableArray *ids = [AGArray(next[@"zoneIds"]) mutableCopy];
        NSString *root = AGString(next[@"rootZoneId"]);
        if (root.length && ![ids containsObject:root])
          [ids addObject:root];
        if (enabled && (ids.count == 0 || ids.count > 8)) {
          AGAlert(f, AGT(@"请核对巡检范围"),
                  AGT(@"请选择 1 到 8 个管理区，包含接收者。"));
          return;
        }
        next[@"zoneIds"] = ids;
        for (NSDictionary *z in AGArray(self.zones[@"zones"]))
          if ([z[@"id"] isEqual:root])
            next[@"rootThreadId"] = z[@"managerId"] ?: @"";
        [f mutate:@"/patrol"
            body:@{
              @"requestId" : AGID(),
              @"revision" : self.snapshot[@"revision"],
              @"enabled" : @(enabled),
              @"config" : enabled ? (id)next : NSNull.null
            }
            completion:^(id x, NSError *e) {
              if (!e)
                [self.navigationController popToViewController:self
                                                      animated:YES];
            }];
      });
  [self push:form];
}
@end
static void AGOpenPatrol(UIViewController *vc) {
  AGPatrol *p = [AGPatrol new];
  p.title = AGT(@"自动巡检");
  [vc.navigationController pushViewController:p animated:YES];
}

static NSArray *AGQuotaWindowRows(NSDictionary *v) {
  NSMutableArray *rows = [NSMutableArray array];
  for (NSDictionary *bucket in AGArray(v[@"buckets"]))
    for (NSDictionary *window in AGArray(bucket[@"windows"])) {
      NSString *reset =
          AGDouble(window[@"resetsAt"]) > 0
              ? [NSDateFormatter
                    localizedStringFromDate:[NSDate
                                                dateWithTimeIntervalSince1970:
                                                    AGDouble(
                                                        window[@"resetsAt"])]
                                  dateStyle:NSDateFormatterShortStyle
                                  timeStyle:NSDateFormatterShortStyle]
              : AGT(@"未知");
      NSString *remaining =
          AGValue(window[@"usedTokens"])
              ? [NSString stringWithFormat:AGT(@"已用 %@ tokens"),
                                           window[@"usedTokens"]]
          : [window[@"remainingPercent"] isKindOfClass:NSNumber.class]
              ? [NSString
                    stringWithFormat:AGT(@"剩余 %.1f%%"),
                                     AGDouble(window[@"remainingPercent"])]
              : AGT(@"暂不可读取");
      id meter = AGValue(window[@"usedTokens"]) ||
                         [v[@"reason"] isEqual:@"LOCAL_ESTIMATE"]
                     ? NSNull.null
                     : (window[@"remainingPercent"] ?: NSNull.null);
      [rows
          addObject:AGVisualRow(
                        AGRow(
                            [NSString stringWithFormat:@"%@ · %@",
                                                       AGString(bucket[@"id"]),
                                                       AGQuotaPeriod(window)],
                            [NSString stringWithFormat:@"%@ · %@ %@", remaining,
                                                       AGT(@"重置"), reset],
                            nil),
                        @{@"type" : @"quota", @"meter" : meter})];
    }

  return rows;
}
@interface AGQuota : AGList
@property NSString *provider;
@property BOOL forceOnce;
@property NSDictionary *lastSnapshot;
@end
@implementation AGQuota
- (void)viewDidLoad {
  [super viewDidLoad];
  self.navigationItem.rightBarButtonItem = [[UIBarButtonItem alloc]
      initWithBarButtonSystemItem:UIBarButtonSystemItemRefresh
                           target:self
                           action:@selector(forceRefresh)];
  [self.refreshControl removeTarget:self
                             action:@selector(reload)
                   forControlEvents:UIControlEventValueChanged];
  [self.refreshControl addTarget:self
                          action:@selector(forceRefresh)
                forControlEvents:UIControlEventValueChanged];
}
- (void)forceRefresh {
  if (self.loading)
    return;
  self.forceOnce = YES;
  [self reload];
}
- (void)reload {
  if (self.loading)
    return;
  self.loading = YES;
  BOOL force = self.forceOnce;
  self.forceOnce = NO;
  [AGAPI.shared
         request:[NSString stringWithFormat:@"/%@-quota", self.provider]
            body:force && [self.provider isEqual:@"antigravity"] ? @{} : nil
      completion:^(id x, NSError *e) {
        self.loading = NO;
        if (e) {
          self.statusText = e.localizedDescription;
          [self render];
          return;
        }
        NSDictionary *v = AGDict(x);
        BOOL stale = ![v[@"status"] isEqual:@"AVAILABLE"] &&
                     [self.lastSnapshot[@"status"] isEqual:@"AVAILABLE"];
        if (stale)
          v = self.lastSnapshot;
        else
          self.lastSnapshot = v;
        NSArray *rows = AGQuotaWindowRows(v);
        self.rows = rows;
        self.statusText =
            stale ? AGT(@"连接暂不可用，以下为上次读取结果。")
            : [v[@"reason"] isEqual:@"LOCAL_ESTIMATE"]
                ? AGT(@"等待 Claude 更新额度")
            : [v[@"status"] isEqual:@"AVAILABLE"]
                ? AGT(@"自动低频读取电脑端缓存；不会启动模型任务。")
                : AGT(@"电脑端暂时无法读取额度，请稍后下拉重读。");
        [self render];
      }];
}
@end
@interface AGRemoteStatus : AGList
@property NSString *path;
@end
static NSString *AGLabel(NSString *key) {
  return @{
    @"state" : AGT(@"状态"),
    @"status" : AGT(@"状态"),
    @"appVersion" : AGT(@"运行版本"),
    @"hostName" : AGT(@"电脑"),
    @"available" : AGT(@"可用"),
    @"enabled" : AGT(@"已开启"),
    @"bytes" : AGT(@"大小（字节）"),
    @"cacheBytes" : AGT(@"缓存大小"),
    @"retentionDays" : AGT(@"保留天数"),
    @"pending" : AGT(@"待处理"),
    @"unconfirmed" : AGT(@"未确认"),
    @"label" : AGT(@"名称"),
    @"reason" : AGT(@"原因"),
    @"mcpUrl" : AGT(@"MCP 地址"),
    @"windowsStatus" : AGT(@"桌面提醒"),
    @"account" : AGT(@"发件邮箱"),
    @"recipient" : AGT(@"收件邮箱"),
    @"uploadCount" : AGT(@"临时附件数量"),
    @"eligibleBytes" : AGT(@"预计可清理（字节）"),
    @"eligibleCount" : AGT(@"预计可清理数量"),
    @"protectedBytes" : AGT(@"对话附件保留（字节）"),
    @"protectedCount" : AGT(@"对话附件保留数量"),
    @"removedCount" : AGT(@"已清理数量"),
    @"count" : AGT(@"数量")
  }[key];
}
@implementation AGRemoteStatus
- (void)reload {
  if (self.loading)
    return;
  self.loading = YES;
  [AGAPI.shared
         request:self.path
            body:nil
      completion:^(id x, NSError *e) {
        self.loading = NO;
        if (e) {
          self.statusText = e.localizedDescription;
          [self render];
          return;
        }
        NSMutableArray *rows = [NSMutableArray array];
        for (NSString *key in AGDict(x)) {
          NSString *label = AGLabel(key);
          id v = AGValue(x[key]);
          if (label && ([v isKindOfClass:NSString.class] ||
                        [v isKindOfClass:NSNumber.class]))
            [rows addObject:AGRow(label, AGState(v), nil)];
        }
        if ([self.path isEqual:@"/cache"])
          [rows
              addObject:
                  AGRow(AGT(@"清理此设备图片与接口缓存"),
                        AGT(@"只清理可重新读取的预览，不改草稿、登录或回执。"),
                        ^{
                          [AGAPI.shared.cache removeAllObjects];
                          [AGThumbnails.shared.cache removeAllObjects];
                          [self reload];
                        })];
        if ([self.path isEqual:@"/cache"])
          [rows
              addObject:
                  AGRow(AGT(@"按保留策略清理缓存"),
                        AGT(@"仅由电脑端现有缓存规则处理，不改对话与回执。"), ^{
                          AGConfirm(self, AGT(@"按现有规则清理缓存？"),
                                    AGT(@"此操作由电脑端执行。"), ^{
                                      [self mutate:@"/cache/cleanup"
                                                body:@{}
                                          completion:nil];
                                    });
                        })];
        self.rows = rows;
        self.statusText =
            rows.count ? nil : AGT(@"已连接。当前没有需要展示的状态项。");
        [self render];
      }];
}
@end

@interface AGAssistants : AGList
@property NSDictionary *snapshot;
@end
@implementation AGAssistants
- (void)viewDidLoad {
  [super viewDidLoad];
  self.title = AGT(@"MCP 助手连接");
  self.navigationItem.rightBarButtonItem = [[UIBarButtonItem alloc]
      initWithBarButtonSystemItem:UIBarButtonSystemItemAdd
                           target:self
                           action:@selector(add)];
}
- (void)reload {
  if (self.loading)
    return;
  self.loading = YES;
  [AGAPI.shared
         request:@"/assistant/settings"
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
        NSString *url = AGString(self.snapshot[@"mcpUrl"]);
        [rows addObject:AGRow(AGT(@"连接助手"),
                              AGT(@"先添加授权，再到助手中连接 "
                                  @"MCP。原始对话和回执会保留。"),
                              nil)];
        if (url.length)
          [rows addObject:AGRow(AGT(@"复制 MCP 地址"), url, ^{
                  UIPasteboard.generalPasteboard.string = url;
                })];
        for (NSDictionary *g in AGArray(self.snapshot[@"grants"]))
          [rows
              addObject:
                  AGRow(AGString(g[@"label"]),
                        [NSString
                            stringWithFormat:
                                @"%@ · %@\n%@",
                                AGInteger(g[@"revokedAt"]) ? AGT(@"已撤销")
                                                           : AGT(@"已授权"),
                                AGWhen(g[@"expiresAt"]),
                                [g[@"scope"] isEqual:@"INSTANCE"]
                                    ? AGT(@"整个 Agbrio，包含以后新建的 Bridge")
                                    : AGT(@"旧版单 Bridge 授权")],
                        ^{
                          if (AGInteger(g[@"revokedAt"]))
                            return;
                          AGConfirm(
                              self, AGT(@"撤销这个助手授权？"),
                              AGString(g[@"label"]), ^{
                                [self mutate:[NSString stringWithFormat:
                                                           @"/assistant/grants/"
                                                           @"%@/revoke",
                                                           AGEscape(g[@"id"])]
                                          body:@{}
                                    completion:nil];
                              });
                        })];
        self.rows = rows;
        [self render];
      }];
}
- (void)add {
  [self push:AGMakeForm(
                 AGT(@"添加助手授权"),
                 @[
                   AGField(@"label", AGT(@"助手名称"), @"line", nil),
                   AGField(@"days", AGT(@"有效天数"), @"number", nil)
                 ],
                 @{@"label" : AGT(@"网页助手"), @"days" : @30},
                 ^(NSDictionary *v, AGForm *f) {
                   [f mutate:@"/assistant/settings"
                       body:@{
                         @"label" : AGString(v[@"label"]),
                         @"expiresAt" :
                             @((long long)(NSDate.date.timeIntervalSince1970 *
                                           1000) +
                               AGInteger(v[@"days"]) * 86400000)
                       }
                       completion:^(id x, NSError *e) {
                         if (!e)
                           [self.navigationController popToViewController:self
                                                                 animated:YES];
                       }];
                 })];
}
@end

@interface AGNotifications : AGList
@property NSDictionary *snapshot;
@property BOOL settingsReady;
@end
@implementation AGNotifications
- (void)toggle:(UISwitch *)sender {
  if (self.loading || !self.settingsReady || sender.tag >= self.rows.count)
    return;
  void (^action)(void) = self.rows[sender.tag][@"action"];
  if (action) {
    sender.enabled = NO;
    action();
  }
}
- (UITableViewCell *)tableView:(UITableView *)table
         cellForRowAtIndexPath:(NSIndexPath *)index {
  UITableViewCell *cell = [super tableView:table cellForRowAtIndexPath:index];
  NSDictionary *row = self.rows[index.row];
  if (row[@"toggle"]) {
    UISwitch *toggle = [UISwitch new];
    toggle.on = AGBool(row[@"toggle"]);
    toggle.enabled = !self.loading && self.settingsReady;
    toggle.tag = index.row;
    toggle.accessibilityLabel = row[@"title"];
    [toggle addTarget:self
                  action:@selector(toggle:)
        forControlEvents:UIControlEventValueChanged];
    cell.accessoryView = toggle;
    cell.accessoryType = UITableViewCellAccessoryNone;
  }
  return cell;
}
- (void)render {
  [super render];
  for (NSIndexPath *index in self.tableView.indexPathsForVisibleRows) {
    if (index.row >= self.rows.count || !self.rows[index.row][@"toggle"])
      continue;
    UISwitch *toggle =
        (id)[self.tableView cellForRowAtIndexPath:index].accessoryView;
    if ([toggle isKindOfClass:UISwitch.class]) {
      toggle.on = AGBool(self.rows[index.row][@"toggle"]);
      toggle.enabled = !self.loading && self.settingsReady;
    }
  }
}
- (void)tableView:(UITableView *)table
    didSelectRowAtIndexPath:(NSIndexPath *)index {
  if (!self.loading && self.settingsReady)
    [super tableView:table didSelectRowAtIndexPath:index];
}
- (void)reload {
  if (self.loading)
    return;
  self.loading = YES;
  [AGAPI.shared
         request:@"/codex-watches/delivery"
            body:nil
      completion:^(id x, NSError *e) {
        self.loading = NO;
        if (e) {
          self.settingsReady = NO;
          self.statusText = e.localizedDescription;
          [self render];
          return;
        }
        self.snapshot = AGDict(x);
        self.settingsReady = YES;
        self.statusText = nil;
        NSMutableArray *rows = [NSMutableArray array];
        [rows addObject:AGRow(AGT(@"手机通知"),
                              AGT(@"此免费签名预览尚未接入 APNs；请保留原 PWA "
                                  @"接收系统推送。"),
                              nil)];
        for (NSDictionary *c in AGArray(self.snapshot[@"channels"])) {
          NSString *name = @{
            @"WEB" : AGT(@"浏览器推送"),
            @"WINDOWS" : @"Windows",
            @"EMAIL" : AGT(@"邮件提醒设置")
          }[AGString(c[@"channel"])]
                               ?: AGString(c[@"channel"]);
          NSMutableDictionary *row = [AGRow(
              name, AGBool(c[@"enabled"]) ? AGT(@"已开启") : AGT(@"已关闭"), ^{
                [self mutate:@"/codex-watches/delivery"
                    body:@{
                      @"action" : @"CHANNEL",
                      @"channel" : c[@"channel"],
                      @"enabled" : @(!AGBool(c[@"enabled"]))
                    }
                    completion:^(id value, NSError *error) {
                      [self reload];
                    }];
              }) mutableCopy];
          row[@"toggle"] = @(AGBool(c[@"enabled"]));
          [rows addObject:row];
        }
        NSDictionary *types = AGDict(self.snapshot[@"notificationTypes"]);
        for (NSArray *kind in @[
               @[ @"completed", AGT(@"任务完成") ],
               @[ @"failed", AGT(@"任务执行失败") ],
               @[ @"actionRequired", AGT(@"需要你回答或决策") ]
             ]) {
          if (![types[kind[0]] isKindOfClass:NSNumber.class])
            continue;
          NSMutableDictionary *row = [AGRow(
              kind[1], AGBool(types[kind[0]]) ? AGT(@"已开启") : AGT(@"已关闭"),
              ^{
                NSMutableDictionary *next =
                    [AGDict(self.snapshot[@"notificationTypes"]) mutableCopy];
                next[kind[0]] = @(!AGBool(next[kind[0]]));
                [self mutate:@"/codex-watches/delivery"
                          body:@{
                            @"action" : @"NOTIFICATION_TYPES",
                            @"types" : next
                          }
                    completion:^(id value, NSError *error) {
                      [self reload];
                    }];
              }) mutableCopy];
          row[@"toggle"] = @(AGBool(types[kind[0]]));
          [rows addObject:row];
        }
        [rows addObject:AGRow(AGT(@"Gmail 发件账号"),
                              AGString(self.snapshot[@"account"]), nil)];
        [rows addObject:AGRow(AGT(@"收件邮箱"),
                              AGString(self.snapshot[@"recipient"]), nil)];
        [rows addObject:AGRow(AGT(@"应用专用密码"),
                              AGBool(self.snapshot[@"hasSecret"])
                                  ? AGT(@"已保存；留空保留")
                                  : AGT(@"未填写"),
                              nil)];
        if ([self.snapshot[@"windowsStatus"] isKindOfClass:NSString.class])
          [rows
              addObject:AGRow(AGT(@"桌面提醒"),
                              AGString(self.snapshot[@"windowsStatus"]), nil)];
        [rows
            addObject:
                AGRow(
                    AGT(@"邮件提醒设置"), AGString(self.snapshot[@"recipient"]),
                    ^{
                      [self
                          push:AGMakeForm(
                                   AGT(@"邮件提醒"),
                                   @[
                                     AGField(@"account", AGT(@"Gmail 发件账号"),
                                             @"line", nil),
                                     AGField(@"recipient", AGT(@"收件邮箱"),
                                             @"line", nil),
                                     AGField(@"password",
                                             AGT(@"应用专用密码（留空保留）"),
                                             @"secret", nil)
                                   ],
                                   @{
                                     @"account" :
                                         AGString(self.snapshot[@"account"]),
                                     @"recipient" :
                                         AGString(self.snapshot[@"recipient"]),
                                     @"password" : @""
                                   },
                                   ^(NSDictionary *v, AGForm *f) {
                                     [f mutate:@"/codex-watches/delivery"
                                               body:@{
                                                 @"action" : @"EMAIL",
                                                 @"account" : v[@"account"],
                                                 @"recipient" : v[@"recipient"],
                                                 @"password" : [AGString(
                                                     v[@"password"]) length]
                                                     ? v[@"password"]
                                                     : NSNull.null
                                               }
                                         completion:nil];
                                   })];
                    })];
        if (AGBool(self.snapshot[@"hasSecret"])) {
          [rows addObject:AGRow(AGT(@"发送测试邮件"),
                                AGT(@"只在你点击确认后发送一次。"), ^{
                                  AGConfirm(
                                      self, AGT(@"发送测试邮件"),
                                      AGString(self.snapshot[@"recipient"]), ^{
                                        [self mutate:@"/codex-watches/delivery"
                                                  body:@{
                                                    @"action" : @"TEST",
                                                    @"channel" : @"EMAIL"
                                                  }
                                            completion:^(id value,
                                                         NSError *error) {
                                              [self reload];
                                            }];
                                      });
                                })];
          [rows
              addObject:AGRow(AGT(@"移除保存的密码"),
                              AGT(@"同时关闭邮件提醒，不删除对话。"), ^{
                                AGConfirm(
                                    self, AGT(@"移除保存的密码"),
                                    AGT(@"同时关闭邮件提醒，不删除对话。"), ^{
                                      [self mutate:@"/codex-watches/delivery"
                                                body:@{
                                                  @"action" : @"FORGET_PASSWORD"
                                                }
                                          completion:^(id value,
                                                       NSError *error) {
                                            [self reload];
                                          }];
                                    });
                              })];
        }
        [rows addObject:AGRow(AGT(@"通知记录"),
                              AGT(@"最近 20 条结果和状态变化，不计入待办。"), ^{
                                AGOpenNotificationLog(self);
                              })];
        [rows addObject:AGRow(AGT(@"Dot 与其他助手"),
                              AGT(@"让助手检查通知页并读取原文；仅打开网页不保"
                                  @"证自动唤醒。"),
                              nil)];
        for (NSArray *entry in @[
               @[ AGT(@"复制通知页地址"), @"/mobile/notifications" ],
               @[
                 AGT(@"复制通知读取接口"),
                 @"/v1/mobile/codex-watches/events?after=0&waitSeconds=20"
               ]
             ]) {
          NSString *address = [NSURL URLWithString:entry[1]
                                     relativeToURL:AGAPI.shared.origin]
                                  .absoluteURL.absoluteString;
          [rows addObject:AGRow(entry[0], address, ^{
                  UIPasteboard.generalPasteboard.string = address;
                })];
        }
        for (NSDictionary *h in AGArray(self.snapshot[@"history"]))
          [rows addObject:AGRow([NSString
                                    stringWithFormat:@"#%@ · %@",
                                                     h[@"eventSequence"] ?: @"",
                                                     AGString(h[@"channel"])],
                                [NSString
                                    stringWithFormat:@"%@ · %@ · %@",
                                                     AGState(h[@"status"]),
                                                     h[@"attempts"] ?: @0,
                                                     AGString(h[@"errorCode"])],
                                nil)];
        self.rows = rows;
        [self render];
      }];
}
@end

@interface AGLoginBrowser : AGBrowser
@property BOOL completed;
@end
@implementation AGLoginBrowser
- (void)webView:(WKWebView *)web
    decidePolicyForNavigationAction:(WKNavigationAction *)action
                    decisionHandler:
                        (void (^)(WKNavigationActionPolicy))decision {
  // Explicit browser authorization only. No native task/message bridge is
  // exposed, and normal HTTPS authentication redirects keep their own cookies.
  decision([action.request.URL.scheme.lowercaseString isEqual:@"https"]
               ? WKNavigationActionPolicyAllow
               : WKNavigationActionPolicyCancel);
}
- (void)webView:(WKWebView *)web
    decidePolicyForNavigationResponse:(WKNavigationResponse *)response
                      decisionHandler:
                          (void (^)(WKNavigationResponsePolicy))decision {
  decision([response.response.URL.scheme.lowercaseString isEqual:@"https"]
               ? WKNavigationResponsePolicyAllow
               : WKNavigationResponsePolicyCancel);
}
- (void)webView:(WKWebView *)web
    didFinishNavigation:(WKNavigation *)navigation {
  if (self.completed || !AGSameOrigin(web.URL, self.origin) ||
      ![web.URL.path isEqual:@"/v1/mobile/auth/session"])
    return;
  [AGAPI.shared importOwnWebSession:^{
    AGImportPreferences(^{
      AGAPI.shared.initialized = YES;
      [AGAPI.shared request:@"/auth/session"
                       body:nil
                 completion:^(id x, NSError *e) {
                   if (!e) {
                     self.completed = YES;
                     [self.navigationController popViewControllerAnimated:YES];
                   }
                 }];
    });
  }];
}
@end
@interface AGConnection : AGForm
@end
@implementation AGConnection
- (void)reload {
  [super reload];
  self.rows = [self.rows
      arrayByAddingObject:AGRow(
                              AGT(@"网页登录授权"),
                              AGT(@"仅在网址要求 Cloudflare "
                                  @"等网页登录时使用；完成后返回原生配对页。"),
                              ^{
                                AGLoginBrowser *auth = [AGLoginBrowser new];
                                auth.initialURL =
                                    [NSURL
                                        URLWithString:@"/v1/mobile/auth/session"
                                        relativeToURL:AGAPI.shared.origin]
                                        .absoluteURL;
                                auth.hidesBottomBarWhenPushed = YES;
                                [self push:auth];
                              })];
  [self render];
}
- (void)viewDidLoad {
  self.title = AGT(@"连接与配对");
  self.fields = @[
    AGField(@"origin", AGT(@"电脑端 HTTPS 地址"), @"line", nil),
    AGField(@"name", AGT(@"此设备名称"), @"line", nil),
    AGField(@"code", AGT(@"电脑端生成的配对码"), @"secret", nil),
    AGField(@"remember", AGT(@"记住此设备"), @"bool", nil)
  ];
  self.values = [@{
    @"origin" : AGAPI.shared.origin.absoluteString ?: AGDefaultOrigin,
    @"name" : UIDevice.currentDevice.name,
    @"code" : @"",
    @"remember" : @YES
  } mutableCopy];
  self.statusText = AGT(@"已有登录会保留。只切换地址时，配对码留空。切换服务器"
                        @"不会带走另一个服务器的登录。");
  __weak AGConnection *weak = self;
  self.submit = ^(NSDictionary *v, AGForm *form) {
    NSURL *origin = AGOrigin(AGString(v[@"origin"]));
    if (!origin) {
      AGAlert(form, AGT(@"地址格式有误"),
              AGT(@"请输入完整 HTTPS 主机地址，不包含路径、账号或查询参数。"));
      return;
    }
    AGAPI.shared.origin = origin;
    form.boundOrigin = origin;
    [AGAPI.shared.cache removeAllObjects];
    [NSUserDefaults.standardUserDefaults setObject:origin.absoluteString
                                            forKey:AGOriginKey];
    if (!AGString(v[@"code"]).length) {
      [weak check];
      return;
    }
    form.loading = YES;
    [AGAPI.shared
           request:@"/auth/pair"
              body:@{
                @"code" : v[@"code"],
                @"deviceName" : v[@"name"],
                @"remember" : v[@"remember"]
              }
        completion:^(id x, NSError *e) {
          form.loading = NO;
          form.values[@"code"] = @"";
          if (e)
            AGAlert(form, AGT(@"配对结果需要核对"), e.localizedDescription);
          else {
            for (NSHTTPCookie *c in [NSHTTPCookieStorage.sharedHTTPCookieStorage
                     cookiesForURL:origin])
              [WKWebsiteDataStore.defaultDataStore.httpCookieStore
                          setCookie:c
                  completionHandler:nil];
            [weak check];
          }
        }];
  };
  [super viewDidLoad];
  [self check];
}
- (void)check {
  [AGAPI.shared request:@"/auth/session"
                   body:nil
             completion:^(id x, NSError *e) {
               self.statusText =
                   e ? e.localizedDescription
                   : AGBool(AGDict(x)[@"authenticated"])
                       ? AGT(@"已连接，可返回对话列表。")
                       : AGT(@"需要配对：请在电脑端生成新码后填写。");
               [self render];
             }];
}
@end

@interface AGRecycle : AGList
@end
@implementation AGRecycle
- (void)reload {
  [AGAPI.shared
         request:@"/workstreams"
            body:nil
      completion:^(id x, NSError *e) {
        if (e) {
          self.statusText = e.localizedDescription;
          [self render];
          return;
        }
        NSMutableArray *rows = [NSMutableArray array];
        for (NSDictionary *w in AGArray(x))
          if (AGInteger(w[@"trashedAt"]))
            [rows
                addObject:AGRow(
                              AGString(w[@"name"]),
                              AGT(@"点击恢复；原生对话没有被删除。"), ^{
                                AGConfirm(
                                    self, AGT(@"恢复这个 Bridge？"),
                                    AGString(w[@"name"]), ^{
                                      [self mutate:[NSString
                                                       stringWithFormat:
                                                           @"/workstreams/%@/"
                                                           @"lifecycle/restore",
                                                           AGEscape(w[@"id"])]
                                                body:@{}
                                          completion:nil];
                                    });
                              })];
        self.rows = rows;
        self.statusText = rows.count ? nil : AGT(@"回收站为空。");
        [self render];
      }];
}
@end

@interface AGSettings : AGList
@property NSMutableDictionary *quotas;
@property NSDate *lastQuota;
@property NSArray *settingsGroups;
@property NSString *category;
@property NSDictionary *overview;
@property NSDate *lastOverview;
@property NSDictionary *wakeStatus;
@property NSDate *lastWakeStatus;
@end
@implementation AGSettings
- (void)releaseRows {
  self.settingsGroups = @[];
  [super releaseRows];
}
- (NSInteger)numberOfSectionsInTableView:(UITableView *)table {
  return self.settingsGroups.count;
}
- (NSInteger)tableView:(UITableView *)table
    numberOfRowsInSection:(NSInteger)section {
  return self.category.length
             ? AGArray(self.settingsGroups[section][@"rows"]).count
             : 0;
}
- (UITableViewCell *)tableView:(UITableView *)table
         cellForRowAtIndexPath:(NSIndexPath *)index {
  NSInteger offset = AGInteger(self.settingsGroups[index.section][@"offset"]);
  return [super tableView:table
      cellForRowAtIndexPath:[NSIndexPath indexPathForRow:offset + index.row
                                               inSection:0]];
}
- (void)tableView:(UITableView *)table
    didSelectRowAtIndexPath:(NSIndexPath *)index {
  [table deselectRowAtIndexPath:index animated:YES];
  NSDictionary *row = self.settingsGroups[index.section][@"rows"][index.row];
  void (^action)(void) = row[@"action"];
  if (action)
    action();
}
- (CGFloat)tableView:(UITableView *)table
    heightForHeaderInSection:(NSInteger)section {
  if (self.category.length)
    return 0.01;
  NSDictionary *group = self.settingsGroups[section];
  CGFloat width =
      MAX(80, table.bounds.size.width - table.adjustedContentInset.left -
                  table.adjustedContentInset.right - 134);
  CGFloat height = 35;
  for (NSArray *line in @[
         @[ group[@"title"], UIFontTextStyleBody ],
         @[ group[@"summary"], UIFontTextStyleCaption1 ]
       ]) {
    UIFont *font = [UIFont preferredFontForTextStyle:line[1]];
    CGRect bounds =
        [line[0] boundingRectWithSize:CGSizeMake(width, CGFLOAT_MAX)
                              options:NSStringDrawingUsesLineFragmentOrigin
                           attributes:@{NSFontAttributeName : font}
                              context:nil];
    height += ceil(bounds.size.height);
  }
  return MAX(76, height);
}
- (CGFloat)tableView:(UITableView *)table
    heightForFooterInSection:(NSInteger)section {
  return 8;
}
- (UIView *)tableView:(UITableView *)table
    viewForHeaderInSection:(NSInteger)section {
  if (self.category.length)
    return nil;
  NSDictionary *group = self.settingsGroups[section];
  UIButton *button = [UIButton buttonWithType:UIButtonTypeSystem];
  button.tag = section;
  button.backgroundColor = UIColor.secondarySystemGroupedBackgroundColor;
  button.layer.cornerRadius = 14;
  button.accessibilityLabel = group[@"title"];

  button.accessibilityHint = group[@"summary"];
  [button addTarget:self
                action:@selector(toggleSettingsGroup:)
      forControlEvents:UIControlEventTouchUpInside];
  UIImageView *icon = [[UIImageView alloc]
      initWithImage:[UIImage systemImageNamed:group[@"icon"]]];
  UILabel *title = AGLabelView(UIFontTextStyleBody, 0);
  title.text = group[@"title"];
  title.textColor = UIColor.labelColor;
  UILabel *summary = AGLabelView(UIFontTextStyleCaption1, 0);
  summary.text = group[@"summary"];
  summary.textColor = UIColor.secondaryLabelColor;
  UIStackView *text =
      [[UIStackView alloc] initWithArrangedSubviews:@[ title, summary ]];
  text.axis = UILayoutConstraintAxisVertical;
  text.spacing = 3;
  UIImageView *arrow = [[UIImageView alloc]
      initWithImage:[UIImage systemImageNamed:@"chevron.right"]];
  arrow.tintColor = UIColor.tertiaryLabelColor;
  for (UIView *view in @[ icon, text, arrow ]) {
    view.translatesAutoresizingMaskIntoConstraints = NO;
    view.userInteractionEnabled = NO;
    [button addSubview:view];
  }
  [NSLayoutConstraint activateConstraints:@[
    [icon.leadingAnchor constraintEqualToAnchor:button.leadingAnchor
                                       constant:16],
    [icon.centerYAnchor constraintEqualToAnchor:button.centerYAnchor],
    [icon.widthAnchor constraintEqualToConstant:22],
    [icon.heightAnchor constraintEqualToConstant:22],
    [text.leadingAnchor constraintEqualToAnchor:icon.trailingAnchor
                                       constant:12],
    [text.centerYAnchor constraintEqualToAnchor:button.centerYAnchor],
    [text.trailingAnchor constraintEqualToAnchor:arrow.leadingAnchor
                                        constant:-12],
    [arrow.trailingAnchor constraintEqualToAnchor:button.trailingAnchor
                                         constant:-16],
    [arrow.centerYAnchor constraintEqualToAnchor:button.centerYAnchor],
    [arrow.widthAnchor constraintEqualToConstant:12]
  ]];
  return button;
}
- (void)toggleSettingsGroup:(UIButton *)sender {
  NSString *title = self.settingsGroups[sender.tag][@"title"];
  if ([title isEqual:AGT(@"通知")]) {
    AGNotifications *page = [AGNotifications new];
    page.title = title;
    [self push:page];
    return;
  }
  AGSettings *page = [AGSettings new];
  page.category = self.settingsGroups[sender.tag][@"title"];
  page.quotas = self.quotas;
  page.lastQuota = self.lastQuota;
  [self push:page];
}
- (void)language {
  AGChoose(
      self, AGT(@"语言"),
      @[
        AGOption(@"SYSTEM", AGT(@"跟随系统")),
        AGOption(@"zh-CN", AGT(@"简体中文")),
        AGOption(@"zh-TW", AGT(@"繁體中文")), AGOption(@"en", @"English")
      ],
      @[ [NSUserDefaults.standardUserDefaults stringForKey:@"AGUILanguage"]
             ?: @"SYSTEM" ],
      NO, ^(NSArray *values) {
        NSString *language = values.firstObject ?: @"SYSTEM";
        [NSUserDefaults.standardUserDefaults setObject:language
                                                forKey:@"AGUILanguage"];
        if ([language isEqual:@"SYSTEM"])
          [NSUserDefaults.standardUserDefaults
              removeObjectForKey:@"AppleLanguages"];
        else
          [NSUserDefaults.standardUserDefaults setObject:@[
            [@{@"zh-CN" : @"zh-Hans", @"zh-TW" : @"zh-Hant", @"en" : @"en"}
                objectForKey:language]
          ]
                                                  forKey:@"AppleLanguages"];
        AGAlert(self, AGT(@"语言"),
                AGT(@"关闭并重新打开 App 后生效；草稿和回执会保留。"));
      });
}
- (void)viewDidLoad {
  [super viewDidLoad];
  self.interval = 300;
  if (!self.quotas)
    self.quotas = [NSMutableDictionary dictionary];
  self.title = self.category.length ? self.category : AGT(@"设置");
}
- (void)reload {
  NSMutableArray *rows = [NSMutableArray array];
  [rows addObject:AGRow(AGT(@"连接与配对"), AGAPI.shared.origin.host, ^{
          [self push:[AGConnection new]];
        })];
  [rows addObject:AGRow(AGT(@"运行状态"), AGT(@"查看电脑端与连接状态"), ^{
          AGRemoteStatus *p = [AGRemoteStatus new];
          p.path = @"/app/diagnostics";
          p.title = AGT(@"运行状态");
          [self push:p];
        })];
  [rows addObject:AGRow(AGT(@"自动巡检"), AGT(@"由电脑后台执行"), ^{
          AGOpenPatrol(self);
        })];
  [rows addObject:AGRow(AGT(@"MCP 助手连接"), AGT(@"地址、授权与撤销"), ^{
          [self push:[AGAssistants new]];
        })];
  [rows addObject:AGRow(AGT(@"通知与邮件"), AGT(@"提醒类型和投递记录"), ^{
          AGNotifications *p = [AGNotifications new];
          p.title = AGT(@"通知设置");
          [self push:p];
        })];
  for (NSArray *provider in @[
         @[ @"codex", AGT(@"Codex 额度") ],
         @[ @"claude", AGT(@"Claude Code 额度") ],
         @[ @"antigravity", AGT(@"Antigravity 额度") ]
       ])
    [rows addObject:AGRow(provider[1],
                          AGQuotaSummary(AGDict(self.quotas[provider[0]])), ^{
                            AGQuota *q = [AGQuota new];
                            q.provider = provider[0];
                            q.title = provider[1];
                            q.interval = 300;
                            [self push:q];
                          })];
  [rows
      addObject:AGRow(AGT(@"Claude 管理对话接收"),
                      AGT(@"恢复被 Desktop 回收的管理对话"), ^{
                        [AGAPI.shared
                               request:@"/claude-manager-wake"
                                  body:nil
                            completion:^(id x, NSError *e) {
                              if (e) {
                                AGAlert(self, AGT(@"设置暂不可读"),
                                        e.localizedDescription);
                                return;
                              }
                              [self
                                  push:AGMakeForm(
                                           AGT(@"后台接收"),
                                           @[ AGField(
                                               @"enabled",
                                               AGT(@"允许恢复被回收的管理对话"),
                                               @"bool", nil) ],
                                           @{
                                             @"enabled" : AGDict(x)[@"enabled"]
                                                 ?: @NO
                                           },
                                           ^(NSDictionary *v, AGForm *f) {
                                             [f mutate:@"/claude-manager-wake"
                                                       body:v
                                                 completion:nil];
                                           })];
                            }];
                      })];
  [rows addObject:AGRow(AGT(@"回收站"), AGT(@"恢复移入回收站的 Bridge"), ^{
          AGRecycle *p = [AGRecycle new];
          p.title = AGT(@"回收站");
          [self push:p];
        })];
  [rows addObject:AGRow(AGT(@"缓存状态"), AGT(@"缓存保留策略与用量"), ^{
          AGRemoteStatus *p = [AGRemoteStatus new];
          p.path = @"/cache";
          p.title = AGT(@"缓存状态");
          [self push:p];
        })];
  [rows addObject:AGRow(AGT(@"语言"), AGT(@"跟随系统"), ^{
          [self language];
        })];
  [rows addObject:AGRow(AGT(@"外观"), AGT(@"跟随 iPhone 的深色模式与文字大小"),
                        nil)];
  [rows addObject:AGRow(AGT(@"关于 Agbrio"),
                        [NSString stringWithFormat:
                                      @"%@ %@\n%@", AGT(@"UIKit 原生预览"),
                                      AGString([NSBundle.mainBundle
                                          objectForInfoDictionaryKey:
                                              @"CFBundleShortVersionString"]),
                                      AGT(@"免费签名版本不提供固定频率后台保活"
                                          @"；原生推送尚未接入。")],
                        nil)];
  [rows addObject:AGRow(AGT(@"退出此设备"),
                        AGT(@"只退出当前 Agbrio 服务器的设备会话。"), ^{
                          AGConfirm(
                              self, AGT(@"退出此设备？"),
                              AGT(@"之后需要电脑端生成新配对码。"), ^{
                                [self mutate:@"/auth/logout"
                                    body:@{}
                                    completion:^(id x, NSError *e) {
                                      if (!e) {
                                        [AGAPI.shared.cache removeAllObjects];
                                        [self push:[AGConnection new]];
                                      }
                                    }];
                              });
                        })];
  NSMutableDictionary *byTitle = [NSMutableDictionary dictionary];
  for (NSDictionary *row in rows) {
    NSDictionary *entry = row;
    for (NSArray *p in @[
           @[ @"codex", AGT(@"Codex 额度") ],
           @[ @"claude", AGT(@"Claude Code 额度") ],
           @[ @"antigravity", AGT(@"Antigravity 额度") ]
         ])
      if ([row[@"title"] isEqual:p[1]]) {
        NSDictionary *snapshot = AGDict(self.quotas[p[0]]),
                     *window =
                         AGDict(AGArray(AGDict(AGArray(snapshot[@"buckets"])
                                                   .firstObject)[@"windows"])
                                    .firstObject);
        id meter = [snapshot[@"status"] isEqual:@"AVAILABLE"] &&
                           !AGValue(window[@"usedTokens"]) &&
                           ![snapshot[@"reason"] isEqual:@"LOCAL_ESTIMATE"]
                       ? (window[@"remainingPercent"] ?: NSNull.null)
                       : NSNull.null;
        entry = AGVisualRow(row, @{@"type" : @"quota", @"meter" : meter});
      }
    byTitle[row[@"title"]] = entry;
  }
  [rows removeAllObjects];
  NSArray *groups = @[
    @[ AGT(@"概览"), AGT(@"运行状态") ],
    @[
      AGT(@"用量"), AGT(@"Codex 额度"), AGT(@"Claude Code 额度"),
      AGT(@"Antigravity 额度")
    ],
    @[ AGT(@"连接"), AGT(@"MCP 助手连接"), AGT(@"Claude 管理对话接收") ],
    @[ AGT(@"手机与设备"), AGT(@"连接与配对"), AGT(@"退出此设备") ],
    @[ AGT(@"通知"), AGT(@"通知与邮件") ],
    @[ AGT(@"工作区设置"), AGT(@"自动巡检"), AGT(@"回收站") ],
    @[
      AGT(@"应用维护"), AGT(@"语言"), AGT(@"外观"), AGT(@"缓存状态"),
      AGT(@"关于 Agbrio")
    ]
  ];
  NSArray *icons = @[
    @"gauge.with.dots.needle.50percent", @"chart.bar", @"link", @"iphone",
    @"bell", @"folder", @"gearshape"
  ];
  NSArray *summaries = @[
    AGT(@"运行状态"), @"Codex · Claude Code · Antigravity",
    AGT(@"MCP 助手连接 · Claude 管理对话接收"), AGAPI.shared.origin.host ?: @"",
    AGT(@"提醒类型和投递记录"), AGT(@"自动巡检 · 回收站 · 看板管理"),
    AGT(@"语言 · 外观 · 缓存状态 · 关于 Agbrio")
  ];
  NSMutableArray *sections = [NSMutableArray array];
  for (NSUInteger index = 0; index < groups.count; index++) {
    NSArray *group = groups[index];
    if (self.category.length && ![self.category isEqual:group.firstObject])
      continue;
    NSMutableArray *items = [NSMutableArray array];
    for (NSUInteger i = 1; i < group.count; i++)
      if (byTitle[group[i]])
        [items addObject:byTitle[group[i]]];
    if ([group.firstObject isEqual:AGT(@"通知")])
      [items addObject:AGRow(AGT(@"通知记录"),
                             AGT(@"最近 20 条结果和状态变化，不计入待办。"), ^{
                               AGOpenNotificationLog(self);
                             })];
    if ([group.firstObject isEqual:AGT(@"工作区设置")])
      [items addObject:AGRow(AGT(@"看板管理"), @"", ^{
               AGBoards *page = [AGBoards new];
               page.managementMode = YES;
               page.title = AGT(@"看板管理");
               [self push:page];
             })];
    if ([group.firstObject isEqual:AGT(@"连接")] && self.category.length) {
      [items
          addObject:
              AGRow(
                  AGT(@"后台接收说明"),
                  AGT(@"原管理会话被回收且有通知等待时，按已保存设置恢复原会话"
                      @"。打开成功不等于通知送达；仍按原身份和原回执核对。"),
                  nil)];
      if ([self.wakeStatus[@"enabled"] isKindOfClass:NSNumber.class])
        [items addObject:AGRow(AGT(@"Claude 管理对话接收"),
                               AGBool(self.wakeStatus[@"enabled"])
                                   ? AGT(@"已开启")
                                   : AGT(@"已关闭"),
                               nil)];
      for (NSDictionary *attempt in AGArray(self.wakeStatus[@"attempts"]))
        [items
            addObject:AGRow(AGWhen(attempt[@"at"]),
                            [NSString
                                stringWithFormat:@"%@\n%@",
                                                 AGString(attempt[@"status"]),
                                                 AGString(
                                                     attempt[@"receiverId"])],
                            nil)];
    }
    if ([group.firstObject isEqual:AGT(@"应用维护")] && self.category.length) {
      [items addObject:AGRow(AGT(@"头像来源"),
                             @"DiceBear Sprouts · Critters · CC0 1.0", nil)];
      [items addObject:AGRow(AGT(@"联系作者"), @"geoffreyzjx@qq.com", ^{
               UIActivityViewController *share =
                   [[UIActivityViewController alloc]
                       initWithActivityItems:@[ @"geoffreyzjx@qq.com" ]
                       applicationActivities:nil];
               share.popoverPresentationController.sourceView = self.view;
               share.popoverPresentationController.sourceRect =
                   CGRectMake(self.view.bounds.size.width / 2,
                              self.view.bounds.size.height / 2, 1, 1);
               [self presentViewController:share animated:YES completion:nil];
             })];
    }
    [sections addObject:@{
      @"title" : group.firstObject,
      @"rows" : items,
      @"offset" : @(rows.count),
      @"icon" : icons[index],
      @"summary" : summaries[index]
    }];
    [rows addObjectsFromArray:items];
  }
  if ([self.category isEqual:AGT(@"概览")]) {
    [rows removeAllObjects];
    [rows addObject:AGRow(AGT(@"连接与配对"), AGAPI.shared.origin.host, nil)];
    [rows addObject:AGRow(AGT(@"关于 Agbrio"),
                          AGString([NSBundle.mainBundle
                              objectForInfoDictionaryKey:
                                  @"CFBundleShortVersionString"]),
                          nil)];
    for (NSString *key in @[
           @"appVersion", @"hostName", @"state", @"status", @"available",
           @"enabled"
         ]) {
      id value = AGValue(self.overview[key]);
      if ([value isKindOfClass:NSString.class] ||
          [value isKindOfClass:NSNumber.class])
        [rows addObject:AGRow(AGLabel(key), AGState(value), nil)];
    }
    NSDictionary *host = AGDict(self.overview[@"host"]),
                 *web = AGDict(host[@"web"]),
                 *codex = AGDict(self.overview[@"codex"]),
                 *watches = AGDict(self.overview[@"watches"]);
    for (NSArray *reading in @[
           @[ AGT(@"手机连接服务"), host[@"mobileListening"] ?: NSNull.null ],
           @[ AGT(@"本机网页服务"), web[@"localReady"] ?: NSNull.null ],
           @[ AGT(@"公网连接"), web[@"publicReady"] ?: NSNull.null ],
           @[ AGT(@"Codex 连接"), codex[@"connected"] ?: NSNull.null ]
         ]) {
      if ([reading[1] isKindOfClass:NSNumber.class])
        [rows addObject:AGRow(reading[0],
                              AGBool(reading[1]) ? AGT(@"已连接")
                                                 : AGT(@"未连接"),
                              nil)];
    }
    if (AGValue(watches[@"enabled"]) && AGValue(watches[@"total"]))
      [rows addObject:AGRow(AGT(@"对话监听"),
                            [NSString stringWithFormat:@"%@ / %@",
                                                       watches[@"enabled"],
                                                       watches[@"total"]],
                            nil)];
    // Provider windows belong to Usage. Keep Overview for connection/runtime
    // readings rather than presenting the same quota controls twice.
    sections = [NSMutableArray arrayWithObject:@{
      @"title" : self.category,
      @"rows" : [rows copy],
      @"offset" : @0
    }];
    if (!self.lastOverview ||
        [NSDate.date timeIntervalSinceDate:self.lastOverview] >= 60) {
      self.lastOverview = NSDate.date;
      [AGAPI.shared request:@"/app/diagnostics"
                       body:nil
                 completion:^(id value, NSError *error) {
                   if (!error) {
                     self.overview = AGDict(value);
                     self.statusText = nil;
                     [self reload];
                   } else {
                     self.statusText = error.localizedDescription;
                     [self render];
                   }
                 }];
    }
  }
  if ([self.category isEqual:AGT(@"用量")]) {
    [rows removeAllObjects];
    NSArray *providers = @[
      @[ @"codex", AGT(@"Codex 额度") ],
      @[ @"claude", AGT(@"Claude Code 额度") ],
      @[ @"antigravity", AGT(@"Antigravity 额度") ]
    ];
    for (NSArray *provider in providers) {
      [rows addObject:AGSection(provider[1])];
      NSArray *windows = AGQuotaWindowRows(AGDict(self.quotas[provider[0]]));
      if (windows.count)
        [rows addObjectsFromArray:windows];
      else
        [rows addObject:AGRow(provider[1],
                              AGQuotaSummary(AGDict(self.quotas[provider[0]])),
                              nil)];
    }
    sections = [NSMutableArray arrayWithObject:@{
      @"title" : self.category,
      @"rows" : [rows copy],
      @"offset" : @0
    }];
  }
  self.settingsGroups = sections;
  self.rows = rows;
  [self render];
  if ([self.category isEqual:AGT(@"连接")] &&
      (!self.lastWakeStatus ||
       [NSDate.date timeIntervalSinceDate:self.lastWakeStatus] >= 60)) {
    self.lastWakeStatus = NSDate.date;
    [AGAPI.shared request:@"/claude-manager-wake"
                     body:nil
               completion:^(id value, NSError *error) {
                 if (!error) {
                   self.wakeStatus = AGDict(value);
                   [self reload];
                 } else {
                   self.statusText = error.localizedDescription;
                   [self render];
                 }
               }];
  }
  if ([self.category isEqual:AGT(@"用量")] &&
      (!self.lastQuota ||
       [NSDate.date timeIntervalSinceDate:self.lastQuota] >= 60)) {
    self.lastQuota = NSDate.date;
    for (NSString *provider in @[ @"codex", @"claude", @"antigravity" ])
      [AGAPI.shared
             request:[NSString stringWithFormat:@"/%@-quota", provider]
                body:nil
          completion:^(id x, NSError *e) {
            if (!e) {
              NSDictionary *next = AGDict(x),
                           *prior = AGDict(self.quotas[provider]);
              BOOL unavailable = ![next[@"status"] isEqual:@"AVAILABLE"];
              if (!unavailable || ![prior[@"status"] isEqual:@"AVAILABLE"])
                self.quotas[provider] = next;
              [self reload];
            }
          }];
  }
}
@end

@interface AGNotificationLog : AGList
@end
@implementation AGNotificationLog
- (void)reload {
  [AGAPI.shared
         request:@"/codex-watches/events?after=0"
            body:nil
      completion:^(id x, NSError *e) {
        if (e) {
          self.statusText = e.localizedDescription;
          [self render];
          return;
        }
        NSMutableArray *rows = [NSMutableArray array];
        NSArray *events =
            [x isKindOfClass:NSArray.class] ? x : AGArray(AGDict(x)[@"events"]);
        for (NSDictionary *event in [events reverseObjectEnumerator]) {
          if (rows.count >= 20)
            break;
          [rows
              addObject:AGRow(AGString(event[@"label"]),
                              [NSString stringWithFormat:
                                            @"%@ · %@",
                                            AGState(AGDict(
                                                event[@"snapshot"])[@"state"]),
                                            AGWhen(event[@"observedAt"])],
                              ^{
                                [AGAPI.shared
                                       request:@"/codex-watches"
                                          body:nil
                                    completion:^(id watches, NSError *error) {
                                      for (NSDictionary *w in AGArray(watches))
                                        if ([w[@"threadId"]
                                                isEqual:event[@"threadId"]]) {
                                          AGOpenChat(self, w);
                                          break;
                                        }
                                    }];
                              })];
        }
        self.rows = rows;
        self.statusText = AGT(@"最近 20 条结果和状态变化，不计入待办。");
        [self render];
      }];
}
@end
static void AGOpenNotificationLog(UIViewController *vc) {
  AGNotificationLog *p = [AGNotificationLog new];
  p.title = AGT(@"通知记录");
  [vc.navigationController pushViewController:p animated:YES];
}

@interface AGTabs : UITabBarController
@property BOOL checkedSession;
@property BOOL navigationReading;
@property NSUInteger navigationRetries;
@property NSString *navigationRetryID;
- (void)consumeNavigation;
- (void)retryNavigation:(NSDictionary *)intent;
@end
@implementation AGTabs
- (void)viewDidLoad {
  [super viewDidLoad];
  [NSNotificationCenter.defaultCenter
      addObserver:self
         selector:@selector(consumeNavigation)
             name:UIApplicationDidBecomeActiveNotification
           object:nil];
}
- (void)dealloc {
  [NSNotificationCenter.defaultCenter removeObserver:self];
}
- (void)retryNavigation:(NSDictionary *)intent {
  if (self.navigationRetries >= 2)
    return;
  self.navigationRetries++;
  __weak AGTabs *weak = self;
  dispatch_after(
      dispatch_time(DISPATCH_TIME_NOW,
                    (int64_t)(self.navigationRetries * 2 * NSEC_PER_SEC)),
      dispatch_get_main_queue(), ^{
        AGTabs *tabs = weak;
        if (tabs && tabs.view.window &&
            UIApplication.sharedApplication.applicationState ==
                UIApplicationStateActive &&
            [AGString([NSUserDefaults.standardUserDefaults
                dictionaryForKey:@"AGNavigationIntent"][@"id"])
                isEqual:intent[@"id"]])
          [tabs consumeNavigation];
      });
}
- (void)openNavigationTarget:(NSDictionary *)target
                      intent:(NSDictionary *)intent {
  if (![AGAPI.shared.origin.absoluteString isEqual:intent[@"origin"]]) {
    self.navigationReading = NO;
    return;
  }
  NSString *thread = AGString(target[@"thread"]);
  if (!thread.length) {
    self.navigationReading = NO;
    return;
  }
  NSString *endpoint = [thread hasPrefix:@"claude_code:"]
                           ? @"/claude-code/chat/"
                           : @"/codex-watches/chat/";
  [AGAPI.shared
         request:[endpoint stringByAppendingString:AGEscape(thread)]
            body:nil
      completion:^(id value, NSError *error) {
        self.navigationReading = NO;
        if (![AGString([NSUserDefaults.standardUserDefaults
                dictionaryForKey:@"AGNavigationIntent"][@"id"])
                isEqual:intent[@"id"]] ||
            ![AGAPI.shared.origin.absoluteString isEqual:intent[@"origin"]])
          return;
        if (error) {
          [self retryNavigation:intent];
          return;
        }
        NSDictionary *watch = AGDict(AGDict(value)[@"watch"]);
        if ([AGString(watch[@"threadId"]) isEqual:thread]) {
          UINavigationController *navigation = self.viewControllers.firstObject;
          UINavigationController *current = self.selectedViewController;
          if (current.topViewController.presentedViewController ||
              navigation.topViewController.presentedViewController)
            return;
          [NSUserDefaults.standardUserDefaults
              removeObjectForKey:@"AGNavigationIntent"];
          self.selectedIndex = 0;
          [navigation popToRootViewControllerAnimated:NO];
          AGChat *chat = [AGChat new];
          chat.watch = watch;
          chat.navigationItemID = AGString(target[@"item"]);
          chat.navigationTurnID = AGString(target[@"turn"]);
          chat.hidesBottomBarWhenPushed = YES;
          [navigation pushViewController:chat animated:YES];
          return;
        }
        [NSUserDefaults.standardUserDefaults
            removeObjectForKey:@"AGNavigationIntent"];
        AGAlert(self, AGT(@"原对话暂不可用"),
                AGT(@"请在 PWA 中打开原通知核对。"));
      }];
}
- (void)consumeNavigation {
  if (!AGAPI.shared.initialized || self.navigationReading ||
      self.presentedViewController)
    return;
  NSDictionary *intent = [NSUserDefaults.standardUserDefaults
      dictionaryForKey:@"AGNavigationIntent"];
  if (!intent.count)
    return;
  if (![self.navigationRetryID isEqual:intent[@"id"]]) {
    self.navigationRetryID = intent[@"id"];
    self.navigationRetries = 0;
  }
  if (![AGString(intent[@"origin"])
          isEqual:AGAPI.shared.origin.absoluteString] ||
      NSDate.date.timeIntervalSince1970 - AGDouble(intent[@"at"]) > 600) {
    [NSUserDefaults.standardUserDefaults
        removeObjectForKey:@"AGNavigationIntent"];
    return;
  }
  self.navigationReading = YES;
  [AGAPI.shared
         request:@"/auth/session"
            body:nil
      completion:^(id session, NSError *error) {
        if (error || !AGBool(AGDict(session)[@"authenticated"])) {
          self.navigationReading = NO;
          if (error)
            [self retryNavigation:intent];
          return;
        }
        if (![AGAPI.shared.origin.absoluteString isEqual:intent[@"origin"]]) {
          self.navigationReading = NO;
          return;
        }
        if (intent[@"event"]) {
          [AGAPI.shared request:[@"/codex-watches/events/"
                                    stringByAppendingString:intent[@"event"]]
                           body:nil
                     completion:^(id value, NSError *failure) {
                       if (failure) {
                         self.navigationReading = NO;
                         [self retryNavigation:intent];
                         return;
                       }
                       NSDictionary *event = AGDict(value),
                                    *snapshot = AGDict(event[@"snapshot"]);
                       [self openNavigationTarget:@{
                         @"thread" : AGString(event[@"threadId"]),
                         @"item" : AGString(snapshot[@"itemId"]),
                         @"turn" : AGString(snapshot[@"turnId"])
                       }
                                           intent:intent];
                     }];
        } else
          [self openNavigationTarget:intent intent:intent];
      }];
}
- (void)viewDidAppear:(BOOL)animated {
  [super viewDidAppear:animated];
  if (self.checkedSession) {
    [self consumeNavigation];
    return;
  }
  self.checkedSession = YES;
  [AGAPI.shared importOwnWebSession:^{
    AGImportPreferences(^{
      AGAPI.shared.initialized = YES;
      [AGAPI.shared request:@"/auth/session"
                       body:nil
                 completion:^(id x, NSError *e) {
                   if (!e && !AGBool(AGDict(x)[@"authenticated"])) {
                     UINavigationController *nav =
                         self.viewControllers.lastObject;
                     self.selectedIndex = 3;
                     [nav pushViewController:[AGConnection new] animated:YES];
                   } else {
                     UINavigationController *nav = self.selectedViewController;
                     AGList *p = (id)nav.topViewController;
                     if ([p isKindOfClass:AGList.class])
                       [p resume];
                     if (e || AGBool(AGDict(x)[@"authenticated"]))
                       [self consumeNavigation];
                   }
                 }];
    });
  }];
}
@end
static BOOL AGNativeOpenURL(UIViewController *root, NSURL *url) {
  if (![root isKindOfClass:AGTabs.class] || url.absoluteString.length > 2048)
    return NO;
  NSURLComponents *c = [NSURLComponents componentsWithURL:url
                                  resolvingAgainstBaseURL:NO];
  if (![c.scheme.lowercaseString isEqual:@"agbrio"] || c.user.length ||
      c.password.length || c.port || c.query.length || c.fragment.length)
    return NO;
  NSArray *parts = [c.percentEncodedPath componentsSeparatedByString:@"/"];
  NSMutableDictionary *intent = [@{
    @"id" : AGID(),
    @"at" : @(NSDate.date.timeIntervalSince1970),
    @"origin" : AGAPI.shared.origin.absoluteString ?: @""
  } mutableCopy];
  if ([c.host isEqual:@"sessions"] && (parts.count == 2 || parts.count == 4)) {
    NSString *thread = [parts[1] stringByRemovingPercentEncoding];
    if (!thread.length || thread.length > 512 || [thread containsString:@"/"])
      return NO;
    intent[@"thread"] = thread;
    if (parts.count == 4) {
      NSString *item = [parts[3] stringByRemovingPercentEncoding];
      if (![parts[2] isEqual:@"messages"] || !item.length ||
          item.length > 512 || [item containsString:@"/"])
        return NO;
      intent[@"item"] = item;
    }
  } else if ([c.host isEqual:@"notifications"] && parts.count == 2) {
    NSString *sequence = parts[1];
    NSRegularExpression *valid =
        [NSRegularExpression regularExpressionWithPattern:@"^[1-9][0-9]{0,15}$"
                                                  options:0
                                                    error:nil];
    if ([valid numberOfMatchesInString:sequence
                               options:0
                                 range:NSMakeRange(0, sequence.length)] != 1)
      return NO;
    intent[@"event"] = sequence;
  } else
    return NO;
  [NSUserDefaults.standardUserDefaults setObject:intent
                                          forKey:@"AGNavigationIntent"];
  [(AGTabs *)root consumeNavigation];
  return YES;
}
static UIViewController *AGNativeRoot(void) {
  if ([NSProcessInfo.processInfo.environment[@"AGBRIO_IOS_UI_FIXTURE"]
          isEqual:@"todo"]) {
    // Exercise the production UIKit cell with static edge data. No account,
    // watch, send, dismissal preference or server route is read or changed.
    AGList *page = [[AGList alloc] initWithStyle:UITableViewStylePlain];
    page.title = @"UI fixture · pending cards";
    page.interval = 0;
    [page loadViewIfNeeded];
    page.tableView.backgroundColor = AGSurface();
    page.tableView.separatorStyle = UITableViewCellSeparatorStyleNone;
    __weak AGList *weakPage = page;
    void (^inspect)(void) = ^{
      AGAlert(weakPage, @"UI fixture",
              @"Local interaction only; no production action.");
    };
    page.statusText =
        @"Developer fixture · actual UIKit cell · no server calls";
    page.rows = @[
      AGVisualRow(
          AGRow(@"很长的对话标题：原生待办卡片的正文、上下文和操作不能相互遮挡",
                @"", inspect),
          @{
            @"type" : @"todo",
            @"avatar" : @"sprouts-01",
            @"source" : @"Codex",
            @"text" : @"这是用于检查三行摘要的长文本。实际正文必须能够换行，操"
                      @"作按钮不能挤掉文字。更多内容通过原始对话查看，不能把未"
                      @"读取的数据显示成没有待办。",
            @"detail" : @"这段上游原话需要保留，并且能够在窄屏中正常换行。",
            @"next" : @"核对原始提问后再决定，不会因为打开卡片自动发送或审批。",
            @"action" : @"去回答",
            @"dismissAction" : inspect,
            @"at" : @(NSDate.date.timeIntervalSince1970 * 1000)
          }),
      AGVisualRow(AGRow(@"待确认的发送", @"", inspect), @{
        @"type" : @"todo",
        @"avatar" : @"critters-01",
        @"source" : @"Antigravity",
        @"text" : @"原回执仍然需要核对。打开只导航，不会重发。",
        @"action" : @"核对发送"
      })
    ];
    [page render];
    return [[UINavigationController alloc] initWithRootViewController:page];
  }
  if ([NSProcessInfo.processInfo.environment[@"AGBRIO_IOS_UI_FIXTURE"]
          isEqual:@"route-validation"]) {
    // Run the actual NSURL parser on the phone, without starting authenticated
    // app UI or network services. Preserve any pre-existing navigation intent.
    NSDictionary *saved = [NSUserDefaults.standardUserDefaults
        dictionaryForKey:@"AGNavigationIntent"];
    AGTabs *target = [AGTabs new];
    NSMutableString *results = [NSMutableString string];
    for (NSArray *test in @[
           @[ @"agbrio://sessions/test-thread", @YES ],
           @[ @"agbrio://sessions/test-thread/messages/test-item", @YES ],
           @[ @"agbrio://notifications/123", @YES ],
           @[ @"agbrio://notifications/0", @NO ],
           @[ @"agbrio://sessions/test/messages/", @NO ],
           @[ @"agbrio://sessions/test?command=SEND", @NO ],
           @[ @"agbrio://commands/send", @NO ],
           @[ @"https://sessions/test", @NO ],
           @[ @"agbrio://owner@sessions/test", @NO ],
           @[ @"agbrio://sessions/test%2Fescape", @NO ]
         ]) {
      NSDictionary *before = [NSUserDefaults.standardUserDefaults
          dictionaryForKey:@"AGNavigationIntent"];
      BOOL accepted = AGNativeOpenURL(target, [NSURL URLWithString:test[0]]);
      NSDictionary *after = [NSUserDefaults.standardUserDefaults
          dictionaryForKey:@"AGNavigationIntent"];
      BOOL intact = accepted || [before isEqual:after] || (!before && !after);
      [results appendFormat:@"%@  %@\n",
                            (accepted == [test[1] boolValue] && intact)
                                ? @"PASS"
                                : @"FAIL",
                            test[0]];
    }
    if (saved)
      [NSUserDefaults.standardUserDefaults setObject:saved
                                              forKey:@"AGNavigationIntent"];
    else
      [NSUserDefaults.standardUserDefaults
          removeObjectForKey:@"AGNavigationIntent"];
    AGReader *reader = [AGReader new];
    reader.title = @"Native route validation";
    reader.content = results;
    return [[UINavigationController alloc] initWithRootViewController:reader];
  }
  // Developer launch argument only: exercise the real reader/navigation with
  // static data, without pairing, network requests or production chat writes.
  if ([NSProcessInfo.processInfo.environment[@"AGBRIO_IOS_UI_FIXTURE"]
          isEqual:@"document"]) {
    AGDocumentReader *parent = [AGDocumentReader new];
    parent.title = @"UI fixture · parent.md";
    parent.content = @"# Native reader\n\n**Bold text** and `inline code`.\n\n"
                     @"[Open nested document](fixture-child.md)\n\n"
                     @"| Column | Long content |\n|---|---|\n| A | A long cell "
                     @"that wraps onto several lines on a narrow phone. |\n"
                     @"\n```text\n0123456789 abcdefghijklmnopqrstuvwxyz "
                     @"0123456789 abcdefghijklmnopqrstuvwxyz\n```\n"
                     @"\nA final paragraph verifies that the table and code "
                     @"remain separate readable blocks.";
    UINavigationController *navigation =
        [[UINavigationController alloc] initWithRootViewController:parent];
    __weak UINavigationController *weakNavigation = navigation;
    parent.link = ^(NSString *path) {
      if (![path isEqual:@"fixture-child.md"])
        return;
      AGDocumentReader *child = [AGDocumentReader new];
      child.title = @"UI fixture · child.md";
      child.content =
          @"# Nested document\n\nNative Back must return to the parent "
          @"document, preserving the original navigation stack.";
      [weakNavigation pushViewController:child animated:YES];
    };
    return navigation;
  }
  if (![NSUserDefaults.standardUserDefaults stringForKey:AGOriginKey])
    [NSUserDefaults.standardUserDefaults setObject:AGDefaultOrigin
                                            forKey:AGOriginKey];
  AGTabs *tabs = [AGTabs new];
  NSMutableArray *controllers = [NSMutableArray array];
  for (NSArray *spec in @[
         @[ @"conversations", AGT(@"对话"), @"bubble.left.and.bubble.right" ],
         @[ @"boards", AGT(@"看板"), @"square.grid.2x2" ],
         @[ @"inbox", AGT(@"待办"), @"checklist" ],
         @[ @"settings", AGT(@"设置"), @"gearshape" ]
       ]) {
    AGList *page;
    if ([spec[0] isEqual:@"boards"])
      page = [AGBoards new];
    else if ([spec[0] isEqual:@"settings"])
      page = [AGSettings new];
    else {
      AGHome *home = [AGHome new];
      home.kind = spec[0];
      page = home;
    }
    page.title = spec[1];
    UINavigationController *nav =
        [[UINavigationController alloc] initWithRootViewController:page];
    nav.navigationBar.prefersLargeTitles = NO;
    nav.tabBarItem =
        [[UITabBarItem alloc] initWithTitle:spec[1]
                                      image:[UIImage systemImageNamed:spec[2]]
                                        tag:controllers.count];
    [controllers addObject:nav];
  }
  tabs.viewControllers = controllers;
  tabs.view.tintColor = AGAccent();
  return tabs;
}
static BOOL AGNativeShortcut(UIViewController *root, NSString *type) {
  if (![root isKindOfClass:AGTabs.class])
    return NO;
  AGTabs *tabs = (id)root;
  UINavigationController *nav = (id)tabs.selectedViewController;
  if ([type isEqual:@"agbrio.connection"]) {
    tabs.selectedIndex = 3;
    [(UINavigationController *)tabs.selectedViewController
        pushViewController:[AGConnection new]
                  animated:YES];
    return YES;
  }
  if ([type isEqual:@"agbrio.reload"] &&
      [nav.topViewController isKindOfClass:AGList.class]) {
    [(AGList *)nav.topViewController reload];
    return YES;
  }
  return NO;
}
