#import <CommonCrypto/CommonDigest.h>
#import <ImageIO/ImageIO.h>

@interface AGAnonymousImageRead : NSObject <NSURLSessionDataDelegate>
@property NSMutableData *bytes;
@property NSURLSession *session;
@property void (^done)(NSData *);
@end
@implementation AGAnonymousImageRead
- (void)URLSession:(NSURLSession *)session
              dataTask:(NSURLSessionDataTask *)task
    didReceiveResponse:(NSURLResponse *)response
     completionHandler:(void (^)(NSURLSessionResponseDisposition))done {
  BOOL allowed = [(NSHTTPURLResponse *)response statusCode] == 200 &&
                 response.expectedContentLength <= 12 * 1024 * 1024;
  if (allowed)
    self.bytes = [NSMutableData data];
  done(allowed ? NSURLSessionResponseAllow : NSURLSessionResponseCancel);
}
- (void)URLSession:(NSURLSession *)session
          dataTask:(NSURLSessionDataTask *)task
    didReceiveData:(NSData *)data {
  if (self.bytes.length + data.length > 12 * 1024 * 1024) {
    self.bytes = nil;
    [task cancel];
  } else
    [self.bytes appendData:data];
}
- (void)URLSession:(NSURLSession *)session
                          task:(NSURLSessionTask *)task
    willPerformHTTPRedirection:(NSHTTPURLResponse *)response
                    newRequest:(NSURLRequest *)request
             completionHandler:(void (^)(NSURLRequest *))done {
  done([request.URL.scheme.lowercaseString isEqual:@"https"] ? request : nil);
}
- (void)URLSession:(NSURLSession *)session
                    task:(NSURLSessionTask *)task
    didCompleteWithError:(NSError *)error {
  void (^done)(NSData *) = self.done;
  self.done = nil;
  if (done)
    done(error ? nil : self.bytes);
  self.bytes = nil;
  [session finishTasksAndInvalidate];
  self.session = nil;
}
@end

// Inline pictures are decoded as thumbnails, only for visible cells, with a
// bounded queue/cache. Exact message media scope remains the Host's authority.
@interface AGThumbnails : NSObject
@property NSCache *cache;
@property NSMutableDictionary *waiting;
@property NSMutableArray *jobs;
@property NSUInteger active;
@property NSMutableDictionary *failedAt;
- (void)drain;
@end
@implementation AGThumbnails
+ (instancetype)shared {
  static AGThumbnails *value;
  static dispatch_once_t once;
  dispatch_once(&once, ^{
    value = [self new];
    value.cache = [NSCache new];
    value.cache.countLimit = 24;
    value.cache.totalCostLimit = 16 * 1024 * 1024;
    value.waiting = [NSMutableDictionary dictionary];
    value.jobs = [NSMutableArray array];
    value.failedAt = [NSMutableDictionary dictionary];
    [NSNotificationCenter.defaultCenter
        addObserver:value
           selector:@selector(drain)
               name:UIApplicationDidBecomeActiveNotification
             object:nil];
  });
  return value;
}
- (void)read:(NSDictionary *)input
           key:(NSString *)key
    completion:(void (^)(UIImage *))done {
  UIImage *cached = [self.cache objectForKey:key];
  if (cached) {
    done(cached);
    return;
  }
  if ([self.failedAt[key] doubleValue] >
      NSDate.date.timeIntervalSince1970 - 60) {
    done(nil);
    return;
  }
  NSMutableArray *waiting = self.waiting[key];
  if (waiting) {
    [waiting addObject:[done copy]];
    return;
  }
  if (self.jobs.count >= 24) {
    done(nil);
    return;
  }
  self.waiting[key] = [NSMutableArray arrayWithObject:[done copy]];
  [self.jobs addObject:@{
    @"input" : input,
    @"key" : key,
    @"origin" : AGAPI.shared.origin
  }];
  [self drain];
}
- (void)finish:(NSDictionary *)job data:(NSData *)data {
  dispatch_async(dispatch_get_global_queue(QOS_CLASS_UTILITY, 0), ^{
    UIImage *image;
    if (data.length && data.length <= 12 * 1024 * 1024) {
      CGImageSourceRef source = CGImageSourceCreateWithData(
          (__bridge CFDataRef)data,
          (__bridge CFDictionaryRef)
              @{(__bridge NSString *)kCGImageSourceShouldCache : @NO});
      if (source) {
        CGImageRef thumbnail = CGImageSourceCreateThumbnailAtIndex(
            source, 0, (__bridge CFDictionaryRef) @{
              (__bridge NSString *)
              kCGImageSourceCreateThumbnailFromImageAlways : @YES,
              (__bridge NSString *)
              kCGImageSourceCreateThumbnailWithTransform : @YES,
              (__bridge NSString *)kCGImageSourceThumbnailMaxPixelSize : @960
            });
        if (thumbnail) {
          image = [UIImage imageWithCGImage:thumbnail];
          CGImageRelease(thumbnail);
        }
        CFRelease(source);
      }
    }
    dispatch_async(dispatch_get_main_queue(), ^{
      BOOL own = AGSameOrigin(job[@"origin"], AGAPI.shared.origin);
      if (!image) {
        if (self.failedAt.count >= 64)
          [self.failedAt removeAllObjects];
        self.failedAt[job[@"key"]] = @(NSDate.date.timeIntervalSince1970);
      }
      if (own && image)
        [self.cache
            setObject:image
               forKey:job[@"key"]
                 cost:(NSUInteger)(image.size.width * image.size.height * 4)];
      NSArray *callbacks = [self.waiting[job[@"key"]] copy];
      [self.waiting removeObjectForKey:job[@"key"]];
      self.active--;
      for (void (^done)(UIImage *) in callbacks)
        done(own ? image : nil);
      [self drain];
    });
  });
}
- (void)drain {
  if (UIApplication.sharedApplication.applicationState !=
      UIApplicationStateActive)
    return;
  while (self.active < 3 && self.jobs.count) {
    NSDictionary *job = self.jobs.firstObject;
    [self.jobs removeObjectAtIndex:0];
    self.active++;
    if (!AGSameOrigin(job[@"origin"], AGAPI.shared.origin)) {
      [self finish:job data:nil];
      continue;
    }
    NSString *source = AGString(AGDict(job[@"input"])[@"source"]);
    if ([source hasPrefix:@"data:image/"]) {
      NSRange comma = [source rangeOfString:@","];
      [self finish:job
              data:comma.location != NSNotFound
                       ? [[NSData alloc]
                             initWithBase64EncodedString:
                                 [source substringFromIndex:comma.location + 1]
                                                 options:0]
                       : nil];
      continue;
    }
    NSURL *url = [NSURL URLWithString:source];
    if ([url.scheme.lowercaseString isEqual:@"https"]) {
      // As in PWA image tags, external images never receive Agbrio auth
      // cookies.
      NSURLSessionConfiguration *config =
          NSURLSessionConfiguration.ephemeralSessionConfiguration;
      config.HTTPCookieStorage = nil;
      config.URLCredentialStorage = nil;
      config.HTTPShouldSetCookies = NO;
      config.timeoutIntervalForRequest = 15;
      config.timeoutIntervalForResource = 20;
      AGAnonymousImageRead *reader = [AGAnonymousImageRead new];
      reader.done = ^(NSData *data) {
        [self finish:job data:data];
      };
      reader.session = [NSURLSession sessionWithConfiguration:config
                                                     delegate:reader
                                                delegateQueue:nil];
      [[reader.session dataTaskWithURL:url] resume];
    } else
      [AGAPI.shared
             request:@"/media"
                body:job[@"input"]
          completion:^(id value, NSError *error) {
            NSDictionary *v = AGDict(value);
            NSData *data =
                !error && [AGString(v[@"mime"]) hasPrefix:@"image/"]
                    ? [[NSData alloc]
                          initWithBase64EncodedString:AGString(v[@"data"])
                                              options:0]
                    : nil;
            [self finish:job data:data];
          }];
  }
}
@end

@interface AGInlineImageCell : UITableViewCell
@property UIImageView *picture;
@property UILabel *caption;
@property UIButton *openButton;
@property NSString *identity;
@property void (^open)(void);
- (void)apply:(NSDictionary *)visual;
@end
@implementation AGInlineImageCell
- (instancetype)initWithStyle:(UITableViewCellStyle)style
              reuseIdentifier:(NSString *)identifier {
  if (!(self = [super initWithStyle:style reuseIdentifier:identifier]))
    return nil;
  self.backgroundColor = AGSurface();
  self.selectionStyle = UITableViewCellSelectionStyleNone;
  self.picture = [UIImageView new];
  self.picture.contentMode = UIViewContentModeScaleAspectFit;
  self.picture.backgroundColor = UIColor.secondarySystemBackgroundColor;
  self.picture.layer.cornerRadius = 12;
  self.picture.clipsToBounds = YES;
  self.caption = AGLabelView(UIFontTextStyleCaption1, 2);
  self.caption.textColor = UIColor.secondaryLabelColor;
  self.openButton = [UIButton buttonWithType:UIButtonTypeSystem];
  [self.openButton setTitle:AGT(@"打开原图") forState:UIControlStateNormal];
  [self.openButton addTarget:self
                      action:@selector(show)
            forControlEvents:UIControlEventTouchUpInside];
  UIStackView *stack = [[UIStackView alloc] initWithArrangedSubviews:@[
    self.picture, self.caption, self.openButton
  ]];
  stack.axis = UILayoutConstraintAxisVertical;
  stack.spacing = 6;
  stack.translatesAutoresizingMaskIntoConstraints = NO;
  [self.contentView addSubview:stack];
  [NSLayoutConstraint activateConstraints:@[
    [stack.leadingAnchor constraintEqualToAnchor:self.contentView.leadingAnchor
                                        constant:18],
    [stack.trailingAnchor
        constraintEqualToAnchor:self.contentView.trailingAnchor
                       constant:-18],
    [stack.topAnchor constraintEqualToAnchor:self.contentView.topAnchor
                                    constant:8],
    [stack.bottomAnchor constraintEqualToAnchor:self.contentView.bottomAnchor
                                       constant:-8],
    [self.picture.heightAnchor constraintEqualToConstant:240],
    [self.openButton.heightAnchor constraintGreaterThanOrEqualToConstant:44]
  ]];
  return self;
}
- (void)apply:(NSDictionary *)v {
  NSString *source = AGString(v[@"source"]);
  NSDictionary *scope = AGDict(v[@"scope"]);
  NSData *identity = [NSJSONSerialization
      dataWithJSONObject:@[ AGAPI.shared.origin.absoluteString, scope, source ]
                 options:NSJSONWritingSortedKeys
                   error:nil];
  unsigned char digest[CC_SHA256_DIGEST_LENGTH];
  CC_SHA256(identity.bytes, (CC_LONG)identity.length, digest);
  NSMutableString *key = [NSMutableString string];
  for (NSUInteger i = 0; i < sizeof(digest); i++)
    [key appendFormat:@"%02x", digest[i]];
  self.identity = key;
  self.picture.image = nil;
  self.caption.text = AGString(v[@"alt"]).length ? v[@"alt"] : AGT(@"图片");
  __weak AGInlineImageCell *weak = self;
  [AGThumbnails.shared read:@{
    @"source" : source,
    @"scope" : scope,
    @"userRequested" : @NO,
    @"documentSources" : AGArray(v[@"documents"])
  }
                        key:key
                 completion:^(UIImage *image) {
                   AGInlineImageCell *cell = weak;
                   if (![cell.identity isEqual:key])
                     return;
                   cell.picture.image = image;
                   cell.picture.hidden = !image;
                 }];
}
- (void)show {
  if (self.open)
    self.open();
}
@end

// Virtualized native grid: long tables retain all cells, while only visible
// text views are allocated. Small tables expand; large ones can scroll both
// ways.
@interface AGGridLayout : UICollectionViewLayout
@property NSArray<NSNumber *> *offsets;
@property NSInteger columns;
@end
@implementation AGGridLayout
- (CGSize)collectionViewContentSize {
  return CGSizeMake(self.columns * 170, self.offsets.lastObject.doubleValue);
}
- (UICollectionViewLayoutAttributes *)layoutAttributesForItemAtIndexPath:
    (NSIndexPath *)p {
  NSInteger row = p.item / self.columns, column = p.item % self.columns;
  UICollectionViewLayoutAttributes *a =
      [UICollectionViewLayoutAttributes layoutAttributesForCellWithIndexPath:p];
  a.frame = CGRectMake(column * 170, self.offsets[row].doubleValue, 170,
                       self.offsets[row + 1].doubleValue -
                           self.offsets[row].doubleValue);
  return a;
}
- (NSArray *)layoutAttributesForElementsInRect:(CGRect)rect {
  NSMutableArray *attributes = [NSMutableArray array];
  for (NSInteger row = 0; row < (NSInteger)self.offsets.count - 1; row++) {
    if (self.offsets[row + 1].doubleValue < CGRectGetMinY(rect))
      continue;
    if (self.offsets[row].doubleValue > CGRectGetMaxY(rect))
      break;
    for (NSInteger col = MAX(0, (NSInteger)floor(CGRectGetMinX(rect) / 170));
         col < MIN(self.columns, (NSInteger)ceil(CGRectGetMaxX(rect) / 170));
         col++)
      [attributes
          addObject:[self layoutAttributesForItemAtIndexPath:
                              [NSIndexPath
                                  indexPathForItem:row * self.columns + col
                                         inSection:0]]];
  }
  return attributes;
}
@end
@interface AGGridTextCell : UICollectionViewCell
@property UITextView *text;
@end
@implementation AGGridTextCell
- (instancetype)initWithFrame:(CGRect)frame {
  if ((self = [super initWithFrame:frame])) {
    self.text = [UITextView new];
    self.text.editable = NO;
    self.text.scrollEnabled = NO;
    self.text.backgroundColor = UIColor.clearColor;
    self.text.frame = self.contentView.bounds;
    self.text.autoresizingMask =
        UIViewAutoresizingFlexibleWidth | UIViewAutoresizingFlexibleHeight;
    self.text.textContainerInset = UIEdgeInsetsMake(8, 10, 8, 10);
    [self.contentView addSubview:self.text];
    self.layer.borderWidth = .5;
    self.layer.borderColor = UIColor.separatorColor.CGColor;
  }
  return self;
}
@end
@interface AGTableCell
    : UITableViewCell <UICollectionViewDataSource, UITextViewDelegate>
@property UICollectionView *grid;
@property NSArray *cells;
@property NSInteger columns;
@property NSLayoutConstraint *height;
@property void (^link)(NSString *);
- (void)apply:(NSDictionary *)visual;
@end
@implementation AGTableCell
- (instancetype)initWithStyle:(UITableViewCellStyle)style
              reuseIdentifier:(NSString *)identifier {
  if (!(self = [super initWithStyle:style reuseIdentifier:identifier]))
    return nil;
  self.selectionStyle = UITableViewCellSelectionStyleNone;
  self.backgroundColor = AGSurface();
  self.grid = [[UICollectionView alloc] initWithFrame:CGRectZero
                                 collectionViewLayout:[AGGridLayout new]];
  self.grid.dataSource = self;
  self.grid.backgroundColor = UIColor.clearColor;
  [self.grid registerClass:AGGridTextCell.class
      forCellWithReuseIdentifier:@"text"];
  self.grid.translatesAutoresizingMaskIntoConstraints = NO;
  [self.contentView addSubview:self.grid];
  self.height = [self.grid.heightAnchor constraintEqualToConstant:100];
  [NSLayoutConstraint activateConstraints:@[
    self.height,
    [self.grid.leadingAnchor
        constraintEqualToAnchor:self.contentView.leadingAnchor
                       constant:14],
    [self.grid.trailingAnchor
        constraintEqualToAnchor:self.contentView.trailingAnchor
                       constant:-14],
    [self.grid.topAnchor constraintEqualToAnchor:self.contentView.topAnchor
                                        constant:8],
    [self.grid.bottomAnchor
        constraintEqualToAnchor:self.contentView.bottomAnchor
                       constant:-8]
  ]];
  return self;
}
- (void)apply:(NSDictionary *)visual {
  NSArray *cells = AGArray(visual[@"cells"]);
  if ([self.cells isEqual:cells])
    return;
  self.cells = cells;
  self.columns = MAX(1, AGArray(self.cells.firstObject).count);
  NSMutableArray *offsets = [NSMutableArray arrayWithObject:@0];
  CGFloat total = 0;
  for (NSArray *row in self.cells) {
    CGFloat height = 44;
    for (NSString *text in row) {
      NSAttributedString *rich = AGMarkdown(text);
      height = MAX(
          height,
          ceil([rich
                   boundingRectWithSize:CGSizeMake(144, CGFLOAT_MAX)
                                options:NSStringDrawingUsesLineFragmentOrigin |
                                        NSStringDrawingUsesFontLeading
                                context:nil]
                   .size.height) +
              24);
    }
    total += height;
    [offsets addObject:@(total)];
  }
  AGGridLayout *layout = (id)self.grid.collectionViewLayout;
  layout.columns = self.columns;
  layout.offsets = offsets;
  [layout invalidateLayout];
  self.height.constant = MIN(500, MAX(44, total));
  [self.grid reloadData];
}
- (NSInteger)collectionView:(UICollectionView *)grid
     numberOfItemsInSection:(NSInteger)section {
  return self.cells.count * self.columns;
}
- (UICollectionViewCell *)collectionView:(UICollectionView *)grid
                  cellForItemAtIndexPath:(NSIndexPath *)p {
  AGGridTextCell *c = [grid dequeueReusableCellWithReuseIdentifier:@"text"
                                                      forIndexPath:p];
  NSArray *row = AGArray(self.cells[p.item / self.columns]);
  c.text.attributedText = AGMarkdown(p.item % self.columns < row.count
                                         ? AGString(row[p.item % self.columns])
                                         : @"");
  c.text.delegate = self;
  c.backgroundColor = p.item < self.columns
                          ? UIColor.secondarySystemBackgroundColor
                          : AGSurface();
  return c;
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

@interface AGDocumentReader : AGList
@property NSString *content;
@property NSDictionary *scope;
@property NSArray *documents;
@property void (^link)(NSString *);
@end
@implementation AGDocumentReader
- (instancetype)init {
  return [super initWithStyle:UITableViewStylePlain];
}
- (void)viewDidLoad {
  [super viewDidLoad];
  self.interval = 0;
  self.tableView.separatorStyle = UITableViewCellSeparatorStyleNone;
  self.tableView.backgroundColor = AGSurface();
  self.navigationItem.largeTitleDisplayMode =
      UINavigationItemLargeTitleDisplayModeNever;
  self.navigationItem.rightBarButtonItem = [[UIBarButtonItem alloc]
      initWithBarButtonSystemItem:UIBarButtonSystemItemAction
                           target:self
                           action:@selector(share)];
  NSMutableArray *rows = [NSMutableArray array];
  for (NSDictionary *block in AGReduce(@"nativeMessageBlocks",
                                       @[ self.content ?: @"" ])) {
    NSMutableDictionary *v = [block mutableCopy];
    v[@"scope"] = self.scope ?: @{};
    v[@"documents"] = self.documents ?: @[];
    if ([v[@"type"] isEqual:@"text"])
      v[@"type"] = @"message";
    [rows addObject:AGVisualRow(AGRow(@"", @"", nil), v)];
  }
  self.rows = rows;
  [self render];
}
- (UITableViewCell *)tableView:(UITableView *)table
         cellForRowAtIndexPath:(NSIndexPath *)index {
  NSDictionary *row = self.rows[index.row], *v = AGDict(row[@"visual"]);
  __weak AGDocumentReader *weak = self;
  void (^link)(NSString *) = ^(NSString *path) {
    AGDocumentReader *page = weak;
    if (page.link)
      page.link(path);
  };
  if ([v[@"type"] isEqual:@"table"]) {
    AGTableCell *cell =
        [table dequeueReusableCellWithIdentifier:@"table"]
            ?: [[AGTableCell alloc] initWithStyle:UITableViewCellStyleDefault
                                  reuseIdentifier:@"table"];
    [cell apply:v];
    cell.link = link;
    return cell;
  }
  if ([v[@"type"] isEqual:@"image"]) {
    AGInlineImageCell *cell =
        [table dequeueReusableCellWithIdentifier:@"image"]
            ?: [[AGInlineImageCell alloc]
                     initWithStyle:UITableViewCellStyleDefault
                   reuseIdentifier:@"image"];
    [cell apply:v];
    cell.open = ^{
      link(AGString(v[@"source"]));
    };
    return cell;
  }
  AGMessageCell *cell =
      [table dequeueReusableCellWithIdentifier:@"text"]
          ?: [[AGMessageCell alloc] initWithStyle:UITableViewCellStyleDefault
                                  reuseIdentifier:@"text"];
  [cell apply:row];
  cell.open = ^{
    [weak share];
  };
  cell.link = link;
  return cell;
}
- (void)share {
  UIActivityViewController *share = [[UIActivityViewController alloc]
      initWithActivityItems:@[ self.content ?: @"" ]
      applicationActivities:nil];
  share.popoverPresentationController.barButtonItem =
      self.navigationItem.rightBarButtonItem;
  [self presentViewController:share animated:YES completion:nil];
}
@end
