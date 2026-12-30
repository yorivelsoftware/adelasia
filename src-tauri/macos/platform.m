#import <AppKit/AppKit.h>
#import <MapKit/MapKit.h>
#import <PDFKit/PDFKit.h>
#import <objc/runtime.h>

bool adelasia_symbol_rgba(uint8_t *pixels, size_t side) {
    @autoreleasepool {
        if (!pixels || side == 0) return false;
        NSImage *symbol = [NSImage imageWithSystemSymbolName:@"person.fill"
                                   accessibilityDescription:nil];
        NSImageSymbolConfiguration *size = [NSImageSymbolConfiguration
            configurationWithPointSize:(side * 0.79) weight:NSFontWeightRegular];
        NSImageSymbolConfiguration *ink = [NSImageSymbolConfiguration
            configurationWithPaletteColors:@[NSColor.blackColor]];
        symbol = [symbol imageWithSymbolConfiguration:[size configurationByApplyingConfiguration:ink]];
        if (!symbol) return false;

        CGColorSpaceRef colors = CGColorSpaceCreateDeviceRGB();
        CGContextRef render = CGBitmapContextCreate(pixels, side, side, 8, side * 4,
            colors, kCGImageAlphaPremultipliedLast | kCGBitmapByteOrder32Big);
        CGColorSpaceRelease(colors);
        if (!render) return false;
        NSGraphicsContext *context = [NSGraphicsContext graphicsContextWithCGContext:render flipped:NO];
        [NSGraphicsContext saveGraphicsState];
        NSGraphicsContext.currentContext = context;
        NSSize natural = symbol.size;
        CGFloat scale = side / MAX(natural.width, natural.height);
        NSSize actual = NSMakeSize(natural.width * scale, natural.height * scale);
        [symbol drawInRect:NSMakeRect((side - actual.width) / 2, (side - actual.height) / 2,
                                     actual.width, actual.height)
                  fromRect:NSMakeRect(0, 0, natural.width, natural.height)
                 operation:NSCompositingOperationSourceOver fraction:1 respectFlipped:NO hints:nil];
        [NSGraphicsContext restoreGraphicsState];
        CGContextRelease(render);
        for (size_t byte = 3; byte < side * side * 4; byte += 4) {
            if (pixels[byte] != 0) return true;
        }
        return false;
    }
}

@interface AdelasiaMap : NSObject <MKMapViewDelegate>
@property(nonatomic, strong) MKMapView *view;
@property(nonatomic, copy) NSData *dataset;
@property(nonatomic, copy) NSString *selection;
@property(nonatomic) NSInteger mode;
@end

@implementation AdelasiaMap
- (MKAnnotationView *)mapView:(MKMapView *)map viewForAnnotation:(id<MKAnnotation>)annotation {
    MKMarkerAnnotationView *marker = (MKMarkerAnnotationView *)[map
        dequeueReusableAnnotationViewWithIdentifier:@"genealogy"];
    if (!marker) marker = [[MKMarkerAnnotationView alloc] initWithAnnotation:annotation
                                                            reuseIdentifier:@"genealogy"];
    marker.annotation = annotation;
    marker.canShowCallout = YES;
    marker.clusteringIdentifier = @"events";
    marker.glyphImage = [NSImage imageWithSystemSymbolName:@"mappin" accessibilityDescription:nil];
    return marker;
}
- (MKOverlayRenderer *)mapView:(MKMapView *)map rendererForOverlay:(id<MKOverlay>)overlay {
    if ([overlay isKindOfClass:MKCircle.class]) {
        MKCircleRenderer *renderer = [[MKCircleRenderer alloc] initWithOverlay:overlay];
        renderer.fillColor = [NSColor.systemOrangeColor colorWithAlphaComponent:0.19];
        renderer.strokeColor = [NSColor.systemRedColor colorWithAlphaComponent:0.22];
        renderer.lineWidth = 1;
        return renderer;
    }
    return [[MKOverlayRenderer alloc] initWithOverlay:overlay];
}
@end

static const char map_key;

void adelasia_map_hide(void *hostPtr) {
    if (!hostPtr || !NSThread.isMainThread) return;
    NSView *host = (__bridge NSView *)hostPtr;
    AdelasiaMap *controller = objc_getAssociatedObject(host, &map_key);
    controller.view.hidden = YES;
}

void adelasia_map_update(void *hostPtr, double x, double y, double w, double h,
                         const uint8_t *json, size_t length, int mode, const char *selected) {
    if (!hostPtr || !NSThread.isMainThread || w < 1 || h < 1) return;
    @autoreleasepool {
        NSView *host = (__bridge NSView *)hostPtr;
        AdelasiaMap *controller = objc_getAssociatedObject(host, &map_key);
        if (!controller) {
            controller = [AdelasiaMap new];
            controller.mode = -1;
            controller.view = [[MKMapView alloc] initWithFrame:NSZeroRect];
            controller.view.delegate = controller;
            controller.view.showsZoomControls = YES;
            controller.view.showsCompass = YES;
            controller.view.showsScale = YES;
            controller.view.pointOfInterestFilter = MKPointOfInterestFilter.filterExcludingAllCategories;
            controller.view.accessibilityLabel = @"Mappa Apple degli eventi";
            [host addSubview:controller.view positioned:NSWindowAbove relativeTo:nil];
            objc_setAssociatedObject(host, &map_key, controller, OBJC_ASSOCIATION_RETAIN_NONATOMIC);
        }
        MKMapView *map = controller.view;
        NSRect rect = NSMakeRect(x, host.isFlipped ? y : NSHeight(host.bounds) - y - h, w, h);
        if (!NSEqualRects(map.frame, rect)) map.frame = rect;
        map.hidden = NO;
        NSData *bytes = [NSData dataWithBytes:json length:length];
        NSString *selection = selected ? [NSString stringWithUTF8String:selected] : @"";
        if (controller.mode == mode && [controller.dataset isEqual:bytes] &&
            [controller.selection isEqualToString:selection]) return;
        BOOL dataChanged = controller.mode != mode || ![controller.dataset isEqual:bytes];
        controller.dataset = [bytes copy];
        controller.selection = selection;
        if (controller.mode != mode) {
            controller.mode = mode;
            if (mode == 2) {
                map.preferredConfiguration = [[MKHybridMapConfiguration alloc]
                    initWithElevationStyle:MKMapElevationStyleRealistic];
            } else {
                map.preferredConfiguration = [[MKStandardMapConfiguration alloc]
                    initWithElevationStyle:MKMapElevationStyleFlat];
            }
        }
        NSArray *rows = [NSJSONSerialization JSONObjectWithData:bytes options:0 error:NULL];
        if (![rows isKindOfClass:NSArray.class]) return;
        if (dataChanged) {
            [map removeAnnotations:map.annotations];
            [map removeOverlays:map.overlays];
        }
        NSMutableArray *pins = [NSMutableArray array];
        for (NSDictionary *row in rows) {
            CLLocationCoordinate2D coordinate = CLLocationCoordinate2DMake(
                [row[@"lat"] doubleValue], [row[@"lon"] doubleValue]);
            if (!CLLocationCoordinate2DIsValid(coordinate)) continue;
            if (dataChanged) {
                MKPointAnnotation *pin = [MKPointAnnotation new];
                pin.coordinate = coordinate;
                pin.title = row[@"name"];
                pin.subtitle = row[@"summary"];
                [pins addObject:pin];
                if (mode == 1) {
                    double radius = MAX(8000.0, 13000 * sqrt([row[@"weight"] doubleValue]));
                    [map addOverlay:[MKCircle circleWithCenterCoordinate:coordinate radius:radius]];
                }
            }
            if (selection.length && [row[@"id"] isEqualToString:selection]) {
                [map setRegion:MKCoordinateRegionMakeWithDistance(coordinate, 65000, 65000)
                       animated:!dataChanged];
            }
        }
        if (dataChanged) [map addAnnotations:pins];
        if (mode == 2 && !selection.length) {
            map.camera = [MKMapCamera cameraLookingAtCenterCoordinate:CLLocationCoordinate2DMake(25, 10)
                                              fromDistance:29000000 pitch:0 heading:0];
        } else if (!selection.length && dataChanged && pins.count) {
            [map showAnnotations:pins animated:NO];
        } else if (!selection.length && dataChanged) {
            [map setRegion:MKCoordinateRegionMake(CLLocationCoordinate2DMake(30, 0),
                                                   MKCoordinateSpanMake(105, 150)) animated:NO];
        }
    }
}

typedef void (*AdelasiaSearchCallback)(void *, const uint8_t *, size_t);
void adelasia_search_place(const char *query, void *target, AdelasiaSearchCallback done) {
    @autoreleasepool {
        MKLocalSearchRequest *request = [MKLocalSearchRequest new];
        request.naturalLanguageQuery = [NSString stringWithUTF8String:query];
        request.resultTypes = MKLocalSearchResultTypeAddress | MKLocalSearchResultTypePointOfInterest;
        MKLocalSearch *search = [[MKLocalSearch alloc] initWithRequest:request];
        [search startWithCompletionHandler:^(MKLocalSearchResponse *response, NSError *error) {
            NSMutableArray *rows = [NSMutableArray array];
            for (MKMapItem *item in response.mapItems) {
                CLLocationCoordinate2D position = item.placemark.coordinate;
                NSString *address = item.placemark.title ?: item.name ?: @"";
                [rows addObject:@{@"name": item.name ?: address, @"summary": address,
                    @"lat": @(position.latitude), @"lon": @(position.longitude)}];
                if (rows.count >= 20) break;
            }
            NSData *json = [NSJSONSerialization dataWithJSONObject:@{
                @"rows": rows, @"error": error.localizedDescription ?: @""
            } options:0 error:NULL];
            done(target, json.bytes, json.length);
        }];
    }
}

bool adelasia_print_pdf(const uint8_t *bytes, size_t length) {
    if (!NSThread.isMainThread) return false;
    @autoreleasepool {
        NSData *data = [NSData dataWithBytes:bytes length:length];
        PDFDocument *document = [[PDFDocument alloc] initWithData:data];
        if (!document) return false;
        NSPrintOperation *printer = [document printOperationForPrintInfo:NSPrintInfo.sharedPrintInfo
            scalingMode:kPDFPrintPageScaleToFit autoRotate:YES];
        return printer && [printer runOperation];
    }
}

#import <CoreText/CoreText.h>
#import <ImageIO/ImageIO.h>

static void report_line(CGContextRef context, NSString *line, NSFont *font, NSColor *color, CGFloat x, CGFloat y) {
    NSAttributedString *text = [[NSAttributedString alloc] initWithString:line attributes:@{
        NSFontAttributeName:font, NSForegroundColorAttributeName:color,
    }];
    CTLineRef shape = CTLineCreateWithAttributedString((__bridge CFAttributedStringRef)text);
    CGContextSetTextMatrix(context, CGAffineTransformIdentity);
    CGContextSetTextPosition(context, x, y);
    CTLineDraw(shape, context);
    CFRelease(shape);
}

void adelasia_report_pdf(const uint8_t *json, size_t length, void *target, AdelasiaSearchCallback done) {
    @autoreleasepool {
        NSData *bytes = [NSData dataWithBytesNoCopy:(void *)json length:length freeWhenDone:NO];
        NSDictionary *input = [NSJSONSerialization JSONObjectWithData:bytes options:0 error:NULL];
        if (![input isKindOfClass:NSDictionary.class]) { done(target, NULL, 0); return; }
        NSMutableData *pdf = [NSMutableData data];
        CGRect a4 = CGRectMake(0,0,595,842);
        CGDataConsumerRef consumer = CGDataConsumerCreateWithCFData((__bridge CFMutableDataRef)pdf);
        CGContextRef context = CGPDFContextCreate(consumer, &a4, NULL);
        CGDataConsumerRelease(consumer);
        if (!context) { done(target, NULL, 0); return; }
        unsigned rgb = [input[@"accent"] unsignedIntValue];
        NSColor *accent = [NSColor colorWithSRGBRed:((rgb >> 16)&255)/255. green:((rgb >> 8)&255)/255.
                                                blue:(rgb&255)/255. alpha:1];
        NSColor *ink = [NSColor colorWithSRGBRed:0.11 green:0.18 blue:0.25 alpha:1];
        NSFont *labelFont = [NSFont boldSystemFontOfSize:11];
        NSFont *contentFont = [NSFont systemFontOfSize:10.5];
        __block size_t page = 0;
        void (^header)(void) = ^{
            CGPDFContextBeginPage(context, NULL);
            page++;
            report_line(context, input[@"title"], [NSFont boldSystemFontOfSize:21], accent, 43, 786);
            report_line(context, [NSString stringWithFormat:@"Adelasia · %zu", page], contentFont, ink, 43, 25);
        };
        header();
        CGFloat y = 752;
        if ([input[@"photos"] count] > 0) {
            CGFloat x = 43;
            for (NSString *base64 in input[@"photos"]) {
                NSData *encoded = [[NSData alloc] initWithBase64EncodedString:base64 options:0];
                if (!encoded) continue;
                CGImageSourceRef source = CGImageSourceCreateWithData((__bridge CFDataRef)encoded, NULL);
                if (!source) continue;
                CGImageRef image = CGImageSourceCreateImageAtIndex(source, 0, NULL);
                CFRelease(source);
                if (!image) continue;
                CGFloat scale = 66. / MAX(CGImageGetWidth(image), CGImageGetHeight(image));
                CGContextDrawImage(context, CGRectMake(x, y-66, scale*CGImageGetWidth(image),
                                                     scale*CGImageGetHeight(image)), image);
                x += 78;
                CGImageRelease(image);
            }
            y -= 86;
        }
        NSDictionary *attrib = @{NSFontAttributeName:contentFont, NSForegroundColorAttributeName:ink};
        for (NSArray *row in input[@"rows"]) {
            NSString *key = [row firstObject] ?: @"";
            NSString *value = [row count] > 1 ? row[1] : @"";
            if (y < 65) { CGPDFContextEndPage(context); header(); y = 752; }
            report_line(context, key, labelFont, ink, 43, y);
            y -= 15;
            if (value.length) {
                NSAttributedString *text = [[NSAttributedString alloc] initWithString:value attributes:attrib];
                CTTypesetterRef type = CTTypesetterCreateWithAttributedString((__bridge CFAttributedStringRef)text);
                for (CFIndex offset = 0; offset < (CFIndex)value.length;) {
                    if (y < 50) { CGPDFContextEndPage(context); header(); y = 752; }
                    CFIndex count = CTTypesetterSuggestLineBreak(type, offset, 508);
                    if (count < 1) break;
                    CTLineRef line = CTTypesetterCreateLine(type, CFRangeMake(offset, count));
                    CGContextSetTextMatrix(context, CGAffineTransformIdentity);
                    CGContextSetTextPosition(context, 43, y);
                    CTLineDraw(line, context);
                    CFRelease(line);
                    offset += count;
                    y -= 14;
                }
                CFRelease(type);
            }
            y -= 8;
        }
        CGPDFContextEndPage(context);
        if ([input[@"chart"] length] > 0) {
            NSData *chartData = [[NSData alloc] initWithBase64EncodedString:input[@"chart"] options:0];
            CGDataProviderRef data = chartData ? CGDataProviderCreateWithCFData((__bridge CFDataRef)chartData) : NULL;
            CGPDFDocumentRef chart = data ? CGPDFDocumentCreateWithProvider(data) : NULL;
            for (size_t number = 1; chart && number <= CGPDFDocumentGetNumberOfPages(chart); number++) {
                CGPDFPageRef sheet = CGPDFDocumentGetPage(chart, number);
                CGRect size = CGPDFPageGetBoxRect(sheet, kCGPDFMediaBox);
                NSData *dimensions = [NSData dataWithBytes:&size length:sizeof(size)];
                CGPDFContextBeginPage(context, (__bridge CFDictionaryRef)@{(__bridge NSString *)kCGPDFContextMediaBox:dimensions});
                CGContextDrawPDFPage(context, sheet);
                CGPDFContextEndPage(context);
            }
            if (chart) CGPDFDocumentRelease(chart);
            if (data) CGDataProviderRelease(data);
        }
        CGPDFContextClose(context);
        CGContextRelease(context);
        done(target, pdf.bytes, pdf.length);
    }
}
