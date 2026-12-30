#import <AppKit/AppKit.h>

typedef void (*Reply)(void *,const uint8_t *,size_t);
static void finish(void *target,Reply reply,NSDictionary *value){
    NSData *out = [NSJSONSerialization dataWithJSONObject:value options:0 error:nil];
    reply(target,out.bytes,out.length);
}

@interface WikiEditor : NSObject <NSWindowDelegate>
@property(strong) NSTextView *text;
@property(strong) NSPanel *panel;
@property(copy) void (^completion)(NSString *);
@end

static NSFont *bodyFont(void){return [NSFont systemFontOfSize:17];}
static NSFont *sectionFont(void){return [NSFont fontWithName:@"Georgia" size:24] ?: [NSFont systemFontOfSize:24];}
static NSDictionary *style(NSFont *font){
    return @{NSFontAttributeName:font,NSForegroundColorAttributeName:NSColor.textColor};
}
static NSMutableAttributedString *readWiki(NSString *source){
    NSMutableAttributedString *result=[NSMutableAttributedString new];
    NSRegularExpression *runs=[NSRegularExpression regularExpressionWithPattern:@"(\\[\\[)(.+?)\\]\\]|('{5}|'{3}|'{2})(.+?)\\3" options:0 error:nil];
    BOOL first=YES;
    for(NSString *line in [source componentsSeparatedByString:@"\n"]){
        if(!first)[result appendAttributedString:[[NSAttributedString alloc] initWithString:@"\n" attributes:style(bodyFont())]];
        first=NO;
        if(line.length>=4 && [line hasPrefix:@"=="] && [line hasSuffix:@"=="]){
            NSString *title=[[line substringWithRange:NSMakeRange(2,line.length-4)] stringByTrimmingCharactersInSet:NSCharacterSet.whitespaceCharacterSet];
            [result appendAttributedString:[[NSAttributedString alloc] initWithString:title attributes:style(sectionFont())]];
            continue;
        }
        NSUInteger start=0;
        for(NSTextCheckingResult *match in [runs matchesInString:line options:0 range:NSMakeRange(0,line.length)]){
            [result appendAttributedString:[[NSAttributedString alloc] initWithString:[line substringWithRange:NSMakeRange(start,match.range.location-start)] attributes:style(bodyFont())]];
            if([match rangeAtIndex:1].location!=NSNotFound){
                NSArray *parts=[[line substringWithRange:[match rangeAtIndex:2]] componentsSeparatedByString:@"|"];
                NSMutableDictionary *attrs=[style(bodyFont()) mutableCopy];
                attrs[@"AdelasiaLink"]=parts.firstObject;
                attrs[NSForegroundColorAttributeName]=NSColor.linkColor;
                attrs[NSUnderlineStyleAttributeName]=@1;
                [result appendAttributedString:[[NSAttributedString alloc] initWithString:parts.lastObject attributes:attrs]];
            }else{
                NSUInteger length=[match rangeAtIndex:3].length;
                NSFontTraitMask traits=(length!=2?NSBoldFontMask:0)|(length!=3?NSItalicFontMask:0);
                NSFont *font=[NSFontManager.sharedFontManager convertFont:bodyFont() toHaveTrait:traits];
                [result appendAttributedString:[[NSAttributedString alloc] initWithString:[line substringWithRange:[match rangeAtIndex:4]] attributes:style(font)]];
            }
            start=NSMaxRange(match.range);
        }
        [result appendAttributedString:[[NSAttributedString alloc] initWithString:[line substringFromIndex:start] attributes:style(bodyFont())]];
    }
    return result;
}

static NSString *writeWiki(NSAttributedString *text){
    NSMutableString *out=[NSMutableString new];
    NSUInteger pos=0;
    while(pos<text.length){
        NSRange line=[text.string lineRangeForRange:NSMakeRange(pos,0)];
        BOOL newline=[text.string characterAtIndex:NSMaxRange(line)-1]=='\n';
        NSRange content=NSMakeRange(line.location,line.length-newline);
        BOOL section=content.length && [[text attribute:NSFontAttributeName atIndex:pos effectiveRange:nil] pointSize]>=23;
        if(section)[out appendString:@"== "];
        [text enumerateAttributesInRange:content options:0 usingBlock:^(NSDictionary *attrs,NSRange range,BOOL *stop){
            (void)stop;
            NSString *value=[text.string substringWithRange:range];
            NSString *link=attrs[@"AdelasiaLink"];
            NSFont *font=attrs[NSFontAttributeName] ?: bodyFont();
            NSFontTraitMask mask=[NSFontManager.sharedFontManager traitsOfFont:font];
            if(section)[out appendString:value];
            else if(link)[out appendFormat:@"[[%@%@]]",link,[link isEqual:value]?@"":[@"|" stringByAppendingString:value]];
            else{
                NSString *marker=[NSString stringWithFormat:@"%@%@",(mask&NSBoldFontMask)?@"'''":@"",(mask&NSItalicFontMask)?@"''":@""];
                [out appendFormat:@"%@%@%@",marker,value,marker];
            }
        }];
        if(section)[out appendString:@" =="];
        if(newline)[out appendString:@"\n"];
        pos=NSMaxRange(line);
    }
    return out;
}

@implementation WikiEditor
- (void)format:(NSButton *)button {
    NSTextView *v=self.text;
    NSRange selection=v.selectedRange;
    if(button.tag==3 || button.tag==4)selection=[v.string lineRangeForRange:selection];
    if(button.tag==5 && !selection.length){NSBeep();return;}
    NSMutableDictionary *attrs=[v.typingAttributes mutableCopy];
    if(selection.length)attrs=[[v.textStorage attributesAtIndex:selection.location effectiveRange:nil] mutableCopy];
    NSFont *font=attrs[NSFontAttributeName] ?: bodyFont();
    if(button.tag<=2){
        NSFontManager *manager=NSFontManager.sharedFontManager;
        NSFontTraitMask mask=button.tag==1?NSBoldFontMask:NSItalicFontMask;
        attrs[NSFontAttributeName]=([manager traitsOfFont:font]&mask)?[manager convertFont:font toNotHaveTrait:mask]:[manager convertFont:font toHaveTrait:mask];
    }else if(button.tag==5){
        if(attrs[@"AdelasiaLink"]){[attrs removeObjectForKey:@"AdelasiaLink"];[attrs removeObjectForKey:NSUnderlineStyleAttributeName];attrs[NSForegroundColorAttributeName]=NSColor.textColor;}
        else{attrs[@"AdelasiaLink"]=[v.string substringWithRange:selection];attrs[NSUnderlineStyleAttributeName]=@1;attrs[NSForegroundColorAttributeName]=NSColor.linkColor;}
    }else attrs=[style(button.tag==3?sectionFont():bodyFont()) mutableCopy];
    if(selection.length && [v shouldChangeTextInRange:selection replacementString:nil]){
        [v.textStorage setAttributes:attrs range:selection];
        [v didChangeText];
        v.selectedRange=selection;
    }else v.typingAttributes=attrs;
    [self.panel makeFirstResponder:v];
}
- (void)done:(NSButton *)button {
    if(button.tag==1)self.completion(writeWiki(self.text.textStorage));
    else self.completion(nil);
    self.completion=nil;
    [self.panel.sheetParent endSheet:self.panel];
}
- (BOOL)windowShouldClose:(id)sender{[self done:nil];return NO;}
@end

void adelasia_visual(const uint8_t *input,size_t length,void *target,Reply reply){
    NSDictionary *params=[NSJSONSerialization JSONObjectWithData:[NSData dataWithBytes:input length:length] options:0 error:nil];
    NSWindow *host=NSApp.keyWindow;
    dispatch_async(dispatch_get_main_queue(),^{
        if(!host||host.attachedSheet){finish(target,reply,@{@"error":@"Editor"});return;}
        WikiEditor *editor=[WikiEditor new];
        editor.completion=^(NSString *text){finish(target,reply,text?@{@"text":text}:@{});};
        NSPanel *panel=[[NSPanel alloc] initWithContentRect:NSMakeRect(0,0,735,494) styleMask:NSWindowStyleMaskTitled backing:NSBackingStoreBuffered defer:NO];
        panel.title=params[@"title"];editor.panel=panel;panel.delegate=editor;
        NSArray *labels=params[@"labels"];
        CGFloat x=12;
        for(int i=0;i<5;i++){
            NSButton *btn=[NSButton buttonWithTitle:labels[i] target:editor action:@selector(format:)];
            btn.tag=i+1;[btn sizeToFit];
            btn.frame=NSMakeRect(x,451,MAX(38,btn.frame.size.width+8),32);
            x=NSMaxX(btn.frame)+4;
            [panel.contentView addSubview:btn];
        }
        NSScrollView *scroll=[[NSScrollView alloc] initWithFrame:NSMakeRect(14,56,707,384)];
        scroll.hasVerticalScroller=YES;scroll.borderType=NSBezelBorder;
        NSTextView *v=[[NSTextView alloc] initWithFrame:scroll.contentView.bounds];
        v.richText=YES;v.importsGraphics=NO;v.allowsUndo=YES;
        v.automaticQuoteSubstitutionEnabled=NO;v.textContainerInset=NSMakeSize(16,12);
        v.minSize=NSMakeSize(0,scroll.contentSize.height);v.maxSize=NSMakeSize(CGFLOAT_MAX,CGFLOAT_MAX);
        v.verticallyResizable=YES;v.horizontallyResizable=NO;v.autoresizingMask=NSViewWidthSizable;
        v.textContainer.containerSize=NSMakeSize(scroll.contentSize.width,CGFLOAT_MAX);v.textContainer.widthTracksTextView=YES;
        [v.textStorage setAttributedString:readWiki(params[@"text"])];v.typingAttributes=style(bodyFont());
        scroll.documentView=v;editor.text=v;[panel.contentView addSubview:scroll];
        for(int i=0;i<2;i++){
            NSButton *btn=[NSButton buttonWithTitle:labels[5+i] target:editor action:@selector(done:)];
            btn.tag=i;btn.frame=NSMakeRect(457+i*130,12,128,32);btn.keyEquivalent=i?@"\r":@"\033";
            [panel.contentView addSubview:btn];
        }
        [host beginSheet:panel completionHandler:^(NSModalResponse result){
            (void)result;
            if(editor.completion)editor.completion(nil);
            editor.completion=nil;
        }];
        [panel makeFirstResponder:v];
    });
}

// Never forward a user-supplied key through a redirect.
@interface AdelasiaTransport:NSObject<NSURLSessionTaskDelegate>
@end
@implementation AdelasiaTransport
- (void)URLSession:(NSURLSession *)session task:(NSURLSessionTask *)task willPerformHTTPRedirection:(NSHTTPURLResponse *)response newRequest:(NSURLRequest *)request completionHandler:(void (^)(NSURLRequest *))completionHandler{
    completionHandler(nil);
}
@end

void adelasia_generate(const uint8_t *input,size_t length,void *target,Reply reply){
    NSDictionary *p=[NSJSONSerialization JSONObjectWithData:[NSData dataWithBytes:input length:length] options:0 error:nil];
    NSURL *url=[NSURL URLWithString:p[@"url"]];
    BOOL local=[@[@"localhost",@"127.0.0.1",@"::1",@"[::1]"] containsObject:url.host.lowercaseString];
    if(!url.host.length||url.user||url.password||url.fragment||(![url.scheme isEqual:@"https"]&&!(local&&[url.scheme isEqual:@"http"]))){
        finish(target,reply,@{@"error":@"HTTPS / localhost"});return;
    }
    NSMutableURLRequest *request=[NSMutableURLRequest requestWithURL:url];
    request.HTTPMethod=@"POST";request.timeoutInterval=90;
    [request setValue:@"application/json" forHTTPHeaderField:@"Content-Type"];
    NSString *key=p[@"key"];
    if(key.length){
        BOOL google=[p[@"google"] boolValue];
        [request setValue:google?key:[@"Bearer " stringByAppendingString:key] forHTTPHeaderField:google?@"x-goog-api-key":@"Authorization"];
    }
    request.HTTPBody=[NSJSONSerialization dataWithJSONObject:p[@"body"] options:0 error:nil];
    NSURLSessionConfiguration *cfg=NSURLSessionConfiguration.ephemeralSessionConfiguration;
    cfg.HTTPCookieStorage=nil;cfg.URLCredentialStorage=nil;cfg.URLCache=nil;
    NSURLSession *session=[NSURLSession sessionWithConfiguration:cfg delegate:[AdelasiaTransport new] delegateQueue:nil];
    [[session dataTaskWithRequest:request completionHandler:^(NSData *data, NSURLResponse *res,NSError *error){
        NSInteger code=[(NSHTTPURLResponse *)res statusCode];
        if(error||code<200||code>=300||data.length>4*1024*1024){
            finish(target,reply,@{@"error":error?error.localizedDescription:[NSString stringWithFormat:@"HTTP %ld",(long)code]});
        }else reply(target,data.bytes,data.length);
    }] resume];
    [session finishTasksAndInvalidate];
}
